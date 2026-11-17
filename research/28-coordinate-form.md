# 28 - How the store keeps vertex coordinates

Question: should the store keep vertices as packed deltas (form 2) or as fixed-width cell-local 16-bit numbers (form 3)? Does form 3 survive the design's exactness rules, and what does it cost?

Tags: **[M]** measured here, **[S]** sourced (research files, PLAN.md), **[R]** reasoning.
Scratch: `/private/tmp/claude-501/-Users-moguzy-Projects-map-baker/6d80b802-33a0-4019-a425-ec38a6b36fe8/scratchpad/coords/` (`src/main.rs`, about 700 throwaway lines of Rust; `exp_*.sql` and `attr.sql` for DuckDB; outputs `out_small.txt`, `out_building.txt`). Input: the Paris extract of release 2026-10-21.0 (read only). Single run on the M4, one core, machine not checked for quiet; timings are best of 5.

Grid names used below. World units are PLAN's `WorldXY`: 2^32 across the world. A z13 cell is 2^19 units.

| Grid | Step in world units | Step at the equator | Step in Paris (48.8° N) |
|---|---|---|---|
| plain u32 world | 1 | 0.93 cm | 0.61 cm |
| 2^16 steps per z13 cell | 8 | 7.5 cm | 4.9 cm |
| 2^15 steps per z13 cell | 16 | 14.9 cm | 9.8 cm |
| one z15 pixel at extent 4096 | 32 | 29.9 cm | 19.7 cm |

---

## 1. Verdict

1. **Form 3 works, with four rules and one change to the brief's premise.** The premise "every stored vertex lies inside its cell" is false in this design: a piece carries the vertices of every segment that touches the cell, and a staircase at each cut end, and the cut adds no vertex [S PLAN 2.5, 26 §1]. So every cut piece starts and ends outside its cell. Measured: 0.7% (buildings) to 4.4% (water) of stored vertices lie outside their cell [M]. Form 3 needs a representation for those.
2. **The grid is 2^15 steps per z13 cell, stored as i16 relative to the cell centre.** The cell is then -16384..=16384 on each axis, both borders included. The rest of the i16 range covers half a cell beyond each border, which holds 93-99% of the outside vertices [M]. The value -32768 is an escape: the vertex is in a side column as world u32. 2^16 has no spare range: the far border (65536) does not fit, and every outside vertex would need the escape.
3. **The low levels cannot be 16-bit at base precision, so they keep wider coordinates.** A level-L cell is 2^(13-L) z13 cells wide. Base precision there needs 15 + (13-L) bits a coordinate. 16-bit level coordinates would be coarser than the base, and a bake from a level would no longer equal a bake from the base. What gives: level vertices are stored as i32 relative to the level cell (8 B a vertex). Levels are a few percent of vertices, so this costs about 0.1-0.3 B per base vertex [R from S 24]. A zoom-dependent quantisation that keeps levels at 16 bits is possible but changes the exactness contract (§2.3).
4. **Bytes, all five sample datasets together** (coordinates, keep byte and any offsets needed, per stored vertex) [M]: plain 8.98 B; packed at full precision 5.24 B; packed on the 2^15 grid 4.07 B; **form 3 on the 2^15 grid 4.99 B**. Form 3 costs about 0.9 B a vertex more than packing on the same grid, and about 0.25 B less than the packed form the earlier estimates assumed (4.2 B at full precision) [S 24].
5. **Time** [M]: packed decode 3.0-5.4 ns a vertex; form 3 rebase into a unit frame 1.0-1.8 ns (1.4-2.2 ns with the escape branch); plain 0.9-1.8 ns. The bake kernel of report 13 spent about 26 ns per input vertex, or 16.7 ns per vertex-zoom visit, on one core [S 13]. Decoding at every read would add roughly 15-25% to that kernel; form 3 adds about what plain does.
6. **Snapping at 2^15 does little damage** [M]: 0.002-0.09% of vertices become duplicates, 5 rings of 1.83 M collapse, and polygons with a self-intersection or touch rise from 23 to 124 of 1.83 M. Snapping to the z15 pixel grid, which the bake already does, makes 354.
7. **Recommendation: form 3, 2^15 grid, centre-relative i16 with an escape, keep byte in its own column, levels in i32.** The reason is the design, not the bytes: the store is flat columns read through `bytemuck` from mmaps, pieces point at vertex indices, and the keep column runs parallel to the vertex column. Form 3 keeps all of that, needs no decode buffer and no per-cell decode before a unit can start, and reads 3x faster. The price is about 0.9 B a vertex against snapped packing: about 22 GB on a 24 G-vertex planet, against about 96 GB saved over plain [R, vertex count from S 24].

---

## 2. Exactness rules, worked through

### 2.1 The grid

- **The grid is global.** Snapping rounds the world coordinate to a multiple of 16 (2^15) in the world frame, not in the cell frame. A cell-local value is `(world - cell_origin) / 16`, exact because both are multiples of 16. Decode is `cell_origin + 16 * local`, exact.
- **Far border.** A z13 cell is 32768 steps wide at 2^15. Local values 0..=32768 (or -16384..=16384 around the centre) need 32769 values a coordinate; u16 and i16 both hold them. At 2^16 the cell needs 65537 values; the far border does not fit. Measured: 7 to 784 run vertices a dataset lie exactly on a far border (up to 0.007%), so this is not hypothetical [M].
- **A shared border vertex** is the same snapped world value in both cells, so both neighbours decode it to the same number by construction. Nothing extra is needed.
- **Tile edges.** A z-tile is 2^(32-z) units, a whole number of 16-unit steps for z ≤ 28. The z15 pixel at extent 4096 is 32 units = 2 steps; z16's pixel is 1 step; z17's (8 units) falls between 2^15 steps. So 2^15 keeps extent-4096 pixel corners on the grid up to z16, 2^16 up to z17. The plan's max is z15; both suffice.
- **Rule:** `project()` returns 2^28-grid coordinates (world u32 multiples of 16), x wrapped mod 2^32, y clamped to 0..=2^32-16. The z13 cell is fixed at 2^15 steps.

### 2.2 Snapping at ingest

- **Where:** inside `project()`, before everything else in the map pass: before unclosing, deduplication, orientation, facts, Douglas-Peucker and the cut.
- **Why before Douglas-Peucker:** the keep-zoom filter is exact against DP run on the geometry that is stored [S 26 §2.1]. If DP ran on unsnapped coordinates, the stored vertices would differ from the ones DP measured, and `mb-check exact` would have to reproduce a two-step definition. Snapping first means there is one geometry. The snap error (at most 8 units an axis, 11.3 units in all) is a third of the z15 never-kept floor (32 units), so the effect on keep-zooms is small [R].
- **Why before the cut:** the cut must not move vertices. With snapped input it never does.
- **After the snap:** remove consecutive duplicates, drop rings with fewer than 3 distinct vertices and lines with fewer than 2, then orient and compute facts on the snapped ring. Interior nodes and the piece rule are then computed on the snapped geometry; "original boundary" in the piece rule means the snapped one.
- **Shared edges between neighbouring features** stay identical: snapping is a pure function of one coordinate, so equal source coordinates give equal stored coordinates. Near-equal coordinates may become equal (never the reverse). This also applies to stroke pairing (phase 4): ends that were a few centimetres apart may now pair. Not measured.
- **Measured effect** (whole features, before DP) [M]:

| Dataset | features | raw vertices | duplicates at 2^16 | at 2^15 | at z15 px | rings or lines collapsed (2^16 / 2^15 / z15 px) | polygons self-intersecting or touching (u32 / 2^16 / 2^15 / z15 px) |
|---|---|---|---|---|---|---|---|
| building | 1,724,028 | 14,563,446 | 1,925 (0.013%) | 7,448 (0.051%) | 31,553 (0.22%) | 1 / 3 / 16 | 7 / 35 / 86 / 291 |
| land_use | 86,105 | 1,623,264 | 36 | 143 (0.009%) | 870 | 1 / 2 / 3 | 15 / 24 / 36 / 60 |
| land | 356,046 | 755,106 | 4 | 13 | 93 | 0 / 0 / 1 | 1 / 1 / 2 / 3 |
| water | 11,283 | 183,915 | 11 | 164 (0.089%) | 619 | 0 / 0 / 0 | 0 / 0 / 0 / 0 |
| segment | 519,095 | 3,188,787 | 30 | 64 | 188 | 0 / 0 / 5 lines | n/a |

  The self-intersection count is a simple test: any two non-adjacent segments of a polygon's rings that cross or touch, plus spikes. The extra invalid polygons are 0.006% of buildings and 0.04% of land use. They go to the bake's existing repair: dropped and counted until phase 5, then through union [S PLAN phase 2, 5].

### 2.3 Low levels

- A level-L cell is one z_L tile: 2^(32-L) units, 2^(28-L) steps of 16. Holding base precision needs 28-L+1 bits: 17 bits at L=12, 21 at L=8, 29 at L=0. 16 bits fit only at L=13.
- "Cell-local 16-bit" at level L would mean steps of 2^(17-L) units: 32 units at L=12, 512 at L=8. A bake at zoom L from that level reads coarser vertices than a bake from the base. The tile snap (pixel 2^(20-L) units) rounds them differently at ties, and clip intersections move. **Byte identity fails.**
- **Option A, recommended:** level vertices are i32 relative to the level cell, in 2^28-grid steps (8 B a vertex). Byte identity holds trivially. The read path is the same rebase with a wider type. Levels hold about 4-8% extra vertices for polygons and points and 2% for roads [S 24], so the cost is about 0.1-0.3 B per base vertex, before counting that levels already drop most vertices.
- **Option B, possible:** define a read quantisation q_z for every zoom z < 13, rounding to 2^(17-z) units (8x finer than that zoom's pixel), and apply it to every vertex the bake reads at that zoom, from the base or from a level. It must apply at every z < 13 whatever P is, or changing P changes the tiles at zoom P+1. Levels can then be 16-bit. Byte identity holds by definition, but the exactness contract becomes "simplify, quantise at z, clip", and `mb-check exact` must apply the same q_z. One forgotten call breaks C3. Not worth 0.1-0.3 B a vertex now.

### 2.4 The margin read

- A unit reads its cells plus a margin and works in one frame: for example its tile's origin in 16-unit steps.
- **Rule:** per cell, compute once `delta = wrap(cell_origin - frame_origin) / 16` as i32. Per vertex: `x = local_x + delta_x`, `y = local_y + delta_y`. For an escaped vertex: `(world.wrapping_sub(frame_origin) as i32) / 16`.
- Range: a unit at zoom z reading the base spans at most 2^(28-z) steps plus the margin, which fits i32 for every z ≥ 0.
- **Cost** [M]: 1.0-1.8 ns a vertex, the same as plain's subtraction; 1.4-2.2 ns with the escape branch. Placing staircases by the piece's `left`/`right` counts instead of a sentinel would keep the run loop branch-free, at 8 B per staircase vertex (4.03-4.18 B a vertex instead of 4.00-4.02) [M].

### 2.5 The keep-zoom byte

- **Own u8 column**, index-parallel to the vertex column, as PLAN already has it.
- Reasons: points have no keep byte; the filter at low zoom touches only keep bytes for vertices it drops; a 5-byte record breaks alignment, `bytemuck` casts and vectorised rebasing; at 2^16 there are no spare bits, and at 2^15 the spare range is used for outside vertices.

### 2.6 The 180° line

- Cell-local values never wrap: a cell lies wholly on one side.
- Neighbour cells across the line are rebased with a wrapped delta (`wrap_x` on the cell column difference), so the cell at x = 2^32 - C reads as -C.
- Escaped values are world u32 and use `wrapping_sub` before the cast to i32.
- Lon +180 projects to x = 2^32 and must wrap to 0 in `project()`. Then the last column's far border and column 0's near border are the same value.
- Features that cross the line as one geometry with jumping longitudes are a problem for every form equally, and are out of scope.

---

## 3. Measurements

### 3.1 What was built

Throwaway, good enough for counting [M]:

- DuckDB exports WKB as hex; Rust decodes it and projects to the f64 world.
- It snaps on each grid, unclosing rings and removing duplicates.
- It runs hierarchical Douglas-Peucker per part, with ring anchors as PLAN phase 1 has them, and approximate keep-zooms (0.1 px floor, 1/16 zoom). It drops vertices never kept at z15 (DP distance ≤ 32 units).
- It cuts at z13 with closed cells and a cell walk per segment. Pieces are runs of touching segments plus staircases at each open end.
- Form 2 encodes each piece from its cell origin: zigzag, then LEB128 per coordinate.
- Form 3 counts 4 B for inside vertices, 4 B for outside vertices within half a cell, and 8 B (plus a 4 B sentinel) for the rest.

### 3.2 Bytes per stored vertex (2^15 grid unless named)

"Stored vertex" = a vertex in a piece, staircases included (replication 1.007x for buildings to 1.046x for water over the deduplicated part vertices). Points are pieces of one vertex with no keep byte.

| Dataset | piece vertices | pieces | outside cell | beyond half a cell | F1 plain | F2 u32 world | F2 2^16 | F2 2^15 | F3 2^15, i16 + escape | F3, staircases in own 8 B column | keep byte |
|---|---|---|---|---|---|---|---|---|---|---|---|
| building | 11,036,921 | 1,755,551 | 0.73% | 0.010% | 8 | 4.163 | 3.341 | 2.905 | 4.000 | 4.029 | 1.000 |
| segment | 2,544,785 | 538,872 | 3.57% | 0.20% | 8 | 4.494 | 3.931 | 3.586 | 4.008 | 4.143 | 1.000 |
| land_use | 1,268,585 | 98,765 | 4.02% | 0.37% | 8 | 4.170 | 3.370 | 3.038 | 4.015 | 4.161 | 1.000 |
| land (mostly points) | 712,581 | 359,424 | 2.43% | 0.20% | 8 | 5.032 | 4.576 | 4.260 | 4.008 | 4.097 | 0.544 |
| water | 151,681 | 12,451 | 4.42% | 0.47% | 8 | 4.164 | 3.375 | 2.989 | 4.019 | 4.177 | 0.999 |
| **all five** | **15,714,553** | **2,765,063** | 1.56% | 0.08% | **8** | **4.257** | **3.495** | **3.088** | **4.003** | **4.063** | **0.979** |

Overheads:

- F1 and F3 need nothing beyond PLAN's `vertex_start` (a vertex index).
- F2 as briefed decodes a whole cell, so it needs only a byte offset per (cell, dataset) index row: negligible.
- If F2 pieces must be found without decoding the cell, a u32 byte offset per piece adds 0.70 B a vertex over the five (0.31 for land use, 2.02 for land, which is mostly points).
- The F3 escape sentinel adds 0.003 B a vertex.

Totals per stored vertex (coordinates, offsets, keep byte), all five:

| Form | B / vertex |
|---|---|
| F1 plain | 8.98 |
| F2 packed, u32 world precision, cell decode | 5.24 |
| F2 packed, 2^15 grid, cell decode | 4.07 |
| F2 packed, 2^15 grid, per-piece offsets | 4.77 |
| **F3 cell-local, 2^15 grid** | **4.99** |

Polygons gain most from packing (buildings 2.9 B against 4.0). Lines (segments 3.6) and points (land 4.3) gain less, because short pieces pay for their first, cell-relative vertex.

### 3.3 Time per vertex, one core [M]

Each figure is one pass over all pieces of the dataset, writing i32 pairs into a buffer.

| Dataset | F2 decode, 2^15 (to unit frame) | F2 decode, u32 world | F3 rebase, no escapes | F3 rebase with sentinel escapes | F1 rebase |
|---|---|---|---|---|---|
| building | 3.82 ns | 3.25 | 1.44 | 1.71 | 1.43 |
| segment | 5.29 | 4.10 | 1.73 | 2.12 | 1.76 |
| land_use | 4.23 | 3.42 | 1.05 | 1.51 | 1.05 |
| land | 3.82 | 3.30 | 1.36 | 1.80 | 1.43 |
| water | 3.42 | 3.04 | 1.29 | 1.43 | 0.92 |

**Against the bake** [S 13, R]:

- Report 13's kernel took 0.48 s on one core for 18.56 M Paris vertices over zooms 4-15. That is 26 ns per input vertex, or 16.7 ns per vertex-zoom visit.
- A vertex is read once per zoom from P+1 to 15, and again by every neighbouring unit whose margin covers its cell. If F2 decodes at every read, it adds about 2.5-3.5 ns a visit over F3: **roughly 15-25% of the kernel's per-vertex work**. F3's own rebase costs about what plain does.
- A per-item cache of decoded cells would amortise F2's decode, at 8 B a vertex of scratch memory and an extra structure in the unit path.
- Report 26 S10 already notes that the measured kernel is not the designed one, so this ratio is indicative only.

---

## 4. Other layout savings (secondary, ranked by share of store bytes on the sample)

Store bytes on the five datasets at PLAN 2.5 widths (plain coordinates), about 446 MB [M counts × PLAN widths; attributes R]:

| Part | MB | share |
|---|---|---|
| feature table (54 B a row, without attributes) | 145.5 | 33% |
| vertex coordinates | 125.7 | 28% |
| piece table (30 B a row) | 83.1 | 19% |
| attributes (offsets and payload, rough) | ~60 | ~13% |
| part table, keep bytes, index | 16.3 + 15.4 + <0.1 | 7% |

Paris has 1.0-1.15 pieces per feature and 6.3 vertices per building, so fixed per-row widths weigh as much as coordinates.

Ranked savings, one line each [R]:

1. **Feature table, about -11% of the store.** Drop `tiebreak`: rows are already sorted by (tiebreak, id), so `FeatureRef` order is the tie-break order (-8 B). Keep one size fact per kind (area for polygons, length for lines, none for points) instead of both f64s (-8 B). Derive `part_count` from the next row's `first_part` (-4 B). Make `first_part` u32 if the planet's largest dataset fits (-4 B).
2. **Piece table, about -9%.**
   - `feature` u64 → u32 (-4 B);
   - `vertex_start` u64 → u32 relative to the cell, with the base in the index row (-4 B);
   - `part` u32 → u16, or reference the part only (-2 to -4 B);
   - drop `class`, since pieces are sorted by class first and the index can hold class ranges per cell (-2 B);
   - `left`/`right` u16 → u8 with an escape (-2 B).
3. **Coordinates, the subject of this report, about -13%** (8 → 4 B).
4. **Attribute offsets, about -3 to -5%.** A u64 offset per row per string column, mostly null for buildings and land use, becomes u32 offsets per dataset heap or a sparse non-null list.
5. **Part table, under 1%.** `role` is implied by the dataset kind and ring order; `polygon` is needed only for multipolygons.

The u32 limits must be checked against planet row counts (buildings about 2.5 G rows, under 2^32).

---

## 5. What stays unknown

- **Planet outside-vertex distribution.** Paris is dense. Rural roads, coastlines and large polygons have long segments, so more staircase vertices lie beyond half a cell and take the 8 B escape. The escape share (0.01-0.47% here) is the number to re-measure on Turkey.
- **Level share of vertices**, which sets option A's cost. It is estimated from 24, not measured.
- **Snap-created invalid polygons at planet scale**, and whether union repairs all of them.
- **Effect of snapping on stroke pairing**, not measured.
- **Bake-loop cost.** Timings are tight loops on one core, not the real unit function, and the machine was not checked for quiet. The kernel comparison crosses two different kernels.
- **Approximations in the scratch code.** Keep-zooms use an approximate schedule. The cell walk per segment is approximate. Feature order within a cell is source order rather than tiebreak, which affects nothing measured here but could shift F2 bytes slightly if pieces were delta-chained.
