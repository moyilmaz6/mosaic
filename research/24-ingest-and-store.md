# 24 - Ingest and the store, as one design

Design study. It checks that the ideas assigned to ingest by studies 09, 10, 18-23 and 25 compose, puts them in order and costs them, and fixes the store's final shape.
Tags: **[M]** measured here, **[S]** sourced (research files), **[R]** reasoning or estimate.
Scratch: `scratchpad/ideas-ingest/` (`seglen.sql`, `chains.py`, `chains2.py`, `thin*.sql`, outputs `*.txt`). DuckDB 2.0 with its already-installed spatial extension, plus plain Python, on the Turkey extract. About 4 CPU-min in total, all structural, no timings.

## 0. Summary

1. **As stated, the ideas do not compose. With four removals and two changes of rule, they do.** The blocking conflict: junction markers need neighbours from other cells and files, but the keep-zoom byte needs whole-feature simplification *before* the cut. The two cannot both hold without a second shuffle. **Drop junction markers.** The other removals: ocean-square clipping (the bake's union handles the 55 m overlaps), the corner-inside bit (it can be derived from oriented runs) and all-attribute chains (replaced by 25's class strokes). Defer repair at ingest. Every item that remains is one of three kinds: a function of one whole feature (or one stroke), a function of one cell after the sort, or a bottom-up reduction over the Hilbert-ordered stream.
2. **Two rule changes make the levels exact and local.**
   - (a) **A piece exists in a cell exactly when the original boundary touches the cell, at every grid.** What it stores is filtered by keep-zoom and extended by a *staircase*: the record-setting kept vertices beyond each end. This one structure replaces both 09's one-segment overlap and 18's straddle entries.
   - (b) **Visibility is a store property.** The floors are written into the manifest and the bake applies them at every zoom, so a level is by definition `filter(base)`. Levels then change speed, never bytes.
3. **Strokes (25) compose if their joins are bounded to a grid.** A stroke may only join segments whose first vertex lies in the same z8 cell. Features themselves stay whole. This turns 25's planet-wide "global end sort" into a sort by z8 cell over line data only, which is bounded and partitionable. It also keeps a city store identical to the planet store, because a city ingest widens its line coverage to the z8 cells it touches. Without the bound, a stroke truncated at a city edge changes keep-zooms along its whole length (rail strokes reach 900 km).
4. **The pipeline has five passes.** One sort engine serves all of them. Every work item is pure and idempotent, with "done = output exists", exactly as in the bake.
   - P0 plan.
   - PA map: whole features → pieces.
   - PS strokes: line data only.
   - PB merge into the base store.
   - PD derive: levels, thinning, summaries, Merkle tree. PD can be re-run alone when an engine floor changes.
5. **Store, today's 8 types: about 270 GB for the planet (range 240-320 GB).** With every Overture type it is 330-400 GB; land_cover alone is about +60 GB. The new annotations cost about +35-45 GB: the keep byte 24, levels 15-25, index and hashes 4, staircases 1. Three savings offset them:
   - dropping the redundant ring-closing vertex: about -12 GB;
   - dropping vertices never kept at z15: about -5 GB;
   - dropping the stored bbox: about -50 GB.
6. **Cost.**
   - Planet: about 2-3.5 CPU-h. Wall time is 15-30 min on one 64-vCPU machine in-region, bound by network and disk. Disk peaks around 550-650 GB.
   - Turkey: about 1-2 CPU-min, 20-40 s on the M4 from a local extract.
   - Paris: 2-3 s.
   - The spike (0.44 s Paris) covers about half of PA. It does not cover simplification, sort/merge, strokes, levels or hashing.
7. **Weakest point: the low-zoom filing rules.** Each geometry kind needs its own profile-free floor:
   - polygons: area;
   - lines: stroke length;
   - points: per-subtype quota.
   These are the only places where profile independence is approximate. They also carry most of the level bytes for classes the profile does not show (roads: 80% [S 25]).

## 1. Inventory: what ingest is asked to compute

The "Needs" column gives the input: F = one whole feature, S = one whole stroke, C = one cell after the sort, H = a bottom-up reduction over the Hilbert stream, G = global.

| # | Item | Needs | Writes | Verdict |
|---|---|---|---|---|
| 1 | File selection (STAC), footers, row-group pruning | G (release index) | plan | ingest |
| 2 | Range reads, column projection, streaming decode | per row group | records | ingest |
| 3 | WKB decode, u32 projection, ring orientation, unclose rings | F | geometry | ingest |
| 4 | Whole-feature facts: geodesic area m², per-part planar size, length, tie-break key (fine Hilbert, id) | F / S | feature row | ingest |
| 5 | Attribute superset; `between` ranges as range records | F / S | rows, ranges, per-cell tuple table | ingest |
| 6 | Strokes: join same-class segment ends | z8 cell of lines | stroke = line feature | ingest (PS), bounded |
| 7 | DP importance → keep byte (1/16 zoom); drop never-kept vertices | F / S | vertex byte | ingest |
| 8 | Cut at z13 with staircases | F / S | pieces | ingest |
| 9 | Full coverage as maximal quadtree nodes | F | coverage records at their level cell | ingest |
| 10 | Dedupe by GERS id | C (duplicates sort adjacent) | - | ingest |
| 11 | Point thinning (top-K per world grid cell) | H (top-K composes) | level membership | ingest (PD) |
| 12 | Levels 0..P | H (filter and stitch of the base) | level cells | ingest (PD) |
| 13 | Content hashes, Merkle quadtree, per-cell stats and class bitset | H, last | summaries | ingest (PD) |
| 14 | Junction markers (19, 23) | neighbours across cells and files *before* DP | - | **drop** (§2.1) |
| 15 | Repair by raising keep-zooms (18) | F | keep bytes | **defer**; no format change |
| 16 | Ocean pieces clipped to nominal squares (19) | F + a data quirk | - | **drop**; the bake's merge unions the overlap |
| 17 | Corner-inside bit per piece (18) | F | - | **drop**; derivable at bake (§2.4) |
| 18 | All-attribute chains (23) | G | - | **replaced** by strokes (25) |
| 19 | Low-zoom land from dissolved countries | tile | - | **bake** (union with closing, as decided); nothing at ingest |
| 20 | Merge keys, class groupings | profile | - | **bake** only |

## 2. Composition

### 2.1 Conflicts and how each is resolved

| Combination | Problem | Resolution | Kind |
|---|---|---|---|
| Whole-feature DP vs cutting | DP must see the whole feature, and cutting must not move vertices | DP runs in PA before the cut. The cut adds no vertices; staircase vertices are existing vertices | clean |
| DP vs junction markers | Markers need every feature sharing a segment, which lives in other cells and files and is only known after the sort. DP must finish before the sort. Satisfying both needs a second shuffle | **Drop markers.** Their benefits: (a) ≤0.1 px drift between neighbours, which is invisible; (b) `earth` dissolve at z0-7, now done by the decided union-with-closing at low zoom (tiny work: 87 k vertices for Turkey [S 21]); (c) twin cancellation on drifted edges, which falls back to plain union, cheap at 12.5 CPU-s for Turkey [S 21] | removes a mechanism |
| DP vs strokes | A stroke is not whole until segments from many files are joined | PS assembles strokes before DP and the cut, bounded by z8 joins (§2.2) | rule |
| Cut vs levels | Level L must hold the L-simplified geometry, cut at the L grid | Built in PD as the union of the base pieces in the level cell, filtered to keep ≤ L and stitched by vertex index. The staircases at the base piece ends supply the outside neighbours | clean, given rule (a) |
| Keep byte vs cells crossed only by a shortcut | A simplified segment can cut into a cell that the original boundary does not touch | Rule (a): such cells get no piece. The error is ≤ the tolerance (0.1 px), the same bound DP already accepts. The rest stays exact | rule |
| Full coverage vs simplified geometry | A cell full under the original geometry can have a simplified edge poke in, and vice versa | Coverage is computed once on the original geometry. Rule (a) makes "no piece ⇔ boundary absent ⇔ coverage decides" hold at every grid | clean, given rule (a) |
| Levels vs visibility | If the bake re-derives visibility under the profile, level-backed and base-backed bakes differ | Rule (b): floors live in the manifest; the profile can only raise them | rule |
| Rank thinning vs a global ranking | It looks global | Top-K of a node is the top-K of its children's top-K lists, so it is a stack reduction in PD | clean |
| Hashes vs final content | Must come after every annotation | PD runs last. Thinning changes only level membership, never base cells, so base hashes do not wait on it | clean |
| Strokes vs hashes | Stroke ranges and tuples must be inside the cell | Ranges are replicated per piece; tuples go in a per-cell table (self-contained cells, §5) | clean |
| Strokes vs levels | A range boundary vertex can be dropped at level L, yet the bake needs its position to place runs (25 §3) | Boundary vertices are stored in every level that holds the stroke, as position markers. Ranges shorter than 1/16 px at the zoom are folded into their neighbour, as a store rule applied at every zoom. This keeps rule (b) and bounds marker count | rule |
| Never-kept drop vs ranges | A range boundary might be a never-kept vertex | Boundary vertices are always stored | rule |
| Dictionaries vs city/planet identity | A city store's class codes differ from the planet's | Per-store sorted dictionaries for storage; cell hashes are taken over values, not codes. Bake output order never depends on storage order (the 09 tie-break) | rule |

### 2.2 Strokes (study 25) under this design

- **Unbounded strokes break three properties.** (1) Memory: PS must hold a whole stroke, and the longest are 900 km. (2) Locality: the end sort is planet-wide. (3) City = planet: DP of a truncated stroke differs along its whole length, not just near the edge.
- **One rule restores all three:** *two segments may be joined only if their first vertices lie in the same z8 cell (156 km).*
  - Features stay whole; only joins stop at the grid. Country borders, already single long features, stay intact at z0.
  - Strokes cut by the grid lose little. Turkey's motorway strokes have median 0.51 km and p99 72 km [S 25], and 1 px at z6 is about 1.9 km.
  - PS then groups line records by z8 cell. Each group is paired, walked, simplified and cut independently. The densest z8 group is about 10^6 segments, roughly 150 MB [R].
  - A city ingest widens its *line* coverage to whole z8 cells. Paris lies in 1-2 such cells, so it reads about 10x Paris's lines, a second or two [R].
- **My own Turkey measurements agree with 25 on the stroke key** [M, `chains*.txt`]:
  - Topological chains through degree-2 nodes give 1.04 segments per chain and change nothing. Overture already splits at real junctions: 2.48 M degree-3 nodes against 0.28 M degree-2.
  - Same-class end-to-end joins raise trunk from 45% to 76% of length visible at z6, but motorway only from 67% to 69%.
  - So 25's straightest-continuation pairing at nodes of degree ≥3 is what does the work.
- **Planet cost of PS** [R]:
  - Line data is about 2.2 G vertices and 0.45 G segments plus waterways: a 40-60 GB re-sort of records, against about 300 GB for the main sort.
  - The end pairing runs in memory per group, so there is no separate end sort.
  - About 5-10 CPU-min in total.
- **Sharing a pass with other global needs.** The rest of ingest has no other pre-cut global need. Dictionaries come from PA's sidecars; thinning and hashes are stream reductions. So PS cannot fold into another pass. It reuses the same run/merge code with a different key (z8 cell instead of z13 cell), and its output runs merge into PB with the main runs.

### 2.3 The staircase, one structure

- A piece's vertex list is: `[left staircase] [vertices inside the cell] [right staircase]`, with a header of `(n_left, n_right)`.
- A staircase is the sequence of outside vertices whose importance strictly increases going outward. Its first element is the adjacent vertex, which is 09's overlap; the rest is 18's straddles.
- At zoom z the bake keeps inside vertices with keep ≤ z, plus the innermost staircase vertex with keep ≤ z on each side.
- This covers every threshold, so a profile tolerance factor of 1 or more stays exact (23's 1/16-zoom byte).
- Levels are cut with the same function, at grid L and thresholds ≤ L.
- Cost: 0.7-4.6 entries per *cut* piece [S 18]. About 3% of pieces are cut, so about 1 GB on the planet [R].

### 2.4 The corner bit is derivable

For an edge-free sub-tile of a cell that has pieces, coverage is fixed by the runs crossing the cell border. Between an exit and the next entry, in ring orientation, the border is inside. Two cases have no crossing run:
- only closed rings inside the cell: the orientation of the outermost ring decides;
- only staircase segments just outside the cell: their orientation decides.

PA normalises orientation anyway, since MLT needs it. Computing the bit at the cell corner from the original geometry could even disagree with the simplified geometry the bake renders, so the stored bit is worse than the derivation. **Drop it** (to confirm in prototype code).

## 3. Profile independence

| Coupling | Resolution | Cost |
|---|---|---|
| Which attributes exist | An engine-defined superset of cartographic columns per type, listed in the manifest. `names.common` in all languages is cheap: Turkey segments carry 10.8 MB of it against 25.3 MB of primary names, divisions 2.0 against 1.3 MB, places 0 [M] | about +5-10% of row bytes; a new column needs an engine change and a re-ingest of that type |
| Which types | One column-file set per type; adding a type later ingests that type alone, then re-runs PD | none |
| Chain key (all-attribute, 23) | Strokes on Overture subtype+class, which is data. All other attributes are ranges projected by the profile at bake [S 25] | a profile that groups classes gets abutting strokes (8.6 k in Turkey, all z14+) |
| Merge keys, class groupings | Bake only; ingest never sees them | none |
| Tolerance schedule | Keep byte at 1/16-zoom resolution on a fixed floor (0.1 px; z15 0.0625 px = continuous zoom 15.68). Staircases cover all thresholds. The profile may use any factor of 1 or more, exactly | floor in the manifest; vertices below the z15 floor are dropped from the store |
| Visibility floors | Fixed in the manifest: polygons 1 px²; lines stroke length 1 px; points a quota per (type, subtype) of K = 16 per 64 px world grid cell, ranked by (prominence, population, id). The profile can only raise them | level bytes for classes the profile does not show at those zooms |
| Point ranking | Measured on Turkey division points for z2-9 [M, `thin*.txt`]: | per-subtype quotas multiply level points by the subtype count; Turkey z6 holds 6 k points, z9 76 k |
| | - one global rank by prominence: misses all 3 countries and 114 regions, because their prominence is 0 | |
| | - admin order then prominence: misses 12 big localities at z4, because counties outrank them | |
| | - **per-subtype quota, K = 16: zero misses at every zoom** (K = 8: 3-5 misses) | |
| Snap grid | Matters only if repair at ingest is adopted (extent 4096, an engine constant) | none now |
| P, cell level, z8 join grid | Manifest constants. Changing P or a floor re-runs PD only, with no Parquet | minutes |

## 4. The ingest pipeline

**Acquisition.**
- Sources: STAC `collection.json` per type gives the file bounding boxes. Each selected file's footer is fetched by two range GETs: the last 8 bytes, then the footer. Row groups are chosen by their `bbox.*` statistics.
- Columns: `id`, `geometry` and the attribute superset. The `bbox` column is never read: the row filter decodes WKB (row groups hit at most about 2x the coverage's rows [S 03]). That saves about 10% of building bytes on the planet.
- Types: only those in the engine's type list are read. For today's map, `connector` is not needed [S 25], and neither are `address`, `infrastructure`, `land_cover`, `bathymetry` or `building_part`. Reading the rest is about 330 GB of projected column chunks from roughly 415 GB of Parquet.
- Streaming: column chunks are fetched into memory, decoded and discarded. No raw Parquet is stored.
- The **store is the release archive**. Overture keeps only 60 days [S 03], so an old release cannot be re-ingested with a newer engine. That is acceptable while we always move to the latest release (owner decision).
- Client: blocking HTTP range reads from a thread pool, and `parquet` without its async feature (39 crates, not 157 [S 03]).

**Passes.** All are pure functions of their inputs, and "done = output exists".

| Pass | Item | Reads | Does | Writes |
|---|---|---|---|---|
| P0 plan | one | STAC, footers | selects files, row groups and columns; sizes items to the memory budget | plan file |
| PA map | row-group batch (memory / threads) | column chunks over HTTP | decode; project; orient; unclose rings; whole-feature facts. Non-line types: DP → keep byte; drop never-kept; cut with staircases; coverage nodes by one scanline per level. Line types: insert `between` boundaries, then emit to line runs keyed by z8 cell | one sorted run per item, key (level, cell Hilbert, type, fine Hilbert, id); line runs; sidecar with distinct dictionary values and a z6 histogram |
| (barrier) | | sidecars | freezes dictionaries; picks merge ranges at z6-node boundaries from the histogram (independent of grouping) | manifest draft |
| PS strokes | z8 cell group | line runs (k-way merge) | pair ends (25's rule) and walk strokes; coalesce tuples into ranges; DP per stroke; cut with staircases | stroke runs, same key as PA |
| PB merge | key range | PA runs + stroke runs | k-way merge; per cell: dedupe by id, sort by (class code, fine Hilbert, id), build self-contained cell rows, encode delta-varint coordinates | base column segments + coverage records |
| PD derive | quadtree-aligned range (+ carry merge for the top levels) | base, sequential mmap | stack over the Hilbert stream: levels 0..P by filter and stitch; point quotas; level coverage = coverage records at that level; content hashes, Merkle nodes, per-cell stats and class bitsets | level cells, summaries, index |
| join | one | segments, carries | concatenates segments, finishes the top of the Merkle tree, writes the manifest | final store |

- **Bounded memory.** PA holds one item. PS holds one z8 group. PB holds merge buffers plus one cell; the densest z13 cell is about 10 MB [R]. PD holds one level cell per level, about 100 MB for a dense level-P cell. None of these grows with the input.
- **City and country.** The same passes on a bounding box: P0 selects fewer files, PA filters rows (keeping whole features), PS widens to whole z8 cells. A city has a single run and the merge degenerates, but the code path is the same.
- **Determinism.** Cell content depends only on the whole features overlapping the cell. Merge ranges come from data histograms, not from the budget. Stroke joins break ties by GERS id. The store's logical identity is its Merkle root; the physical file split may differ.

## 5. The store's final shape

- **Grid.**
  - Cell = (level, x, y), with one index over all levels.
  - Level 13 is the base and holds every feature at the z15 floor.
  - Levels 0..P (P = 8, following 25's level sizes) hold simplified geometry, cut at their own grid.
  - Levels 9-12 hold coverage records only.
  - Every level holds the maximal coverage nodes at that level.
- **Self-contained cells.** A cell carries its own copy of the feature rows, ranges and tuples it references. This costs about +5 GB on the planet: cut pieces are 1-6% of pieces [S 10], and division_area giants replicate more. In return, one range read per column serves a cell, and the cell hash covers everything a tile reads.
- **Columns per type:** feature table, part table, piece table and vertex table.

| table | columns |
|---|---|
| feature | id (16 B, also the tie-break), geodesic area m² (f32), length, class codes (store dictionary), typed attribute superset with validity bitmaps, name references into a per-cell string heap |
| part | planar size f32 (area, or stroke length) for the size test |
| piece | header: feature-in-cell, part, `n_left`, `n_right`, vertex count |
| vertex | delta-varint i32 relative to the cell, plus the keep byte (not for points) |
| line types only | `range_start` and `range_tuple`, with a per-cell tuple table [S 25] |

- **Not stored:** bbox (derivable), ring-closing vertices, never-kept vertices, corner bits, junction markers, connectors.
- **Index:** per (cell, type), the first rows in the feature, piece, vertex and heap tables: about 2-3 GB [R].
- **Summary per cell:** content hash (128-bit, over values), Merkle node hash, record and vertex counts, class bitset. About 50 B per cell.
- **Manifest:**
  - release, plus each source file's URL, ETag and size and its `schema_versions`;
  - engine build id;
  - constants: cell level 13, P, z8 join grid, keep schedule and floor, visibility floors, K and g, per-type rank keys, and the 1/16 px range floor;
  - column list per type, dictionaries, coverage bbox, Merkle root.
- **Access.**
  - Locally the store is memory-mapped and uncompressed: its encodings are its compression.
  - In object storage the same files are kept as zstd blocks. The bake's *fetch* step (20) is the only codec user: it range-reads an item's contiguous Hilbert ranges (one per column) and writes a local sparse copy.

**Size, planet, today's 8 types** [R; vertex counts derived from Parquet geometry bytes, ±30% for the polygon themes]:

| part | reasoning | GB |
|---|---|---|
| vertices | 28.1 G (buildings 19.0, water 2.9, segments 2.15, land_use 1.9, land 1.45, division_area 0.57) − 2.8 G closing vertices − 1.0 G never kept at z15 − 0.15 G shared at stroke joins ≈ 24.1 G × 4.2 B (Paris delta-varint measure [S 10]) | 101 |
| keep byte | 1 B × 24 G non-point vertices | 24 |
| feature rows | buildings 2.53 G × ~32 B; strokes 0.17 G and other features 0.4 G × ~45-60 B; places 88 M × ~60 B | 110 |
| replication, ranges, coverage, staircases | | 8 |
| levels 0..8 | polygons and points +4-8% of vertices [S 23]; roads about 2% [S 25]; rows replicated per level cell | 15-25 |
| index, summaries | | 4 |
| **total** | earlier layout: 385 GB with all types [S 10] | **≈ 265-275 (240-320)** |

Against 10's layout, the bbox (−16 B per feature, about −50 GB) and unclosed rings pay for the keep byte, the levels and the hashes. All Overture types would add land_cover (101.6 GiB of Parquet, about 11 G vertices, +60 GB), addresses (+21), infrastructure (+10) and connectors (+11, not needed): 330-400 GB in all.

## 6. Cost [R, scaled from the spike's measured rates unless marked]

| | PA | PS | PB | PD | Total CPU | Wall | Peak memory | Disk |
|---|---|---|---|---|---|---|---|---|
| Paris | ~5 CPU-s | <1 | <1 | <1 | ~8 CPU-s | 2-3 s (10 cores) | ~1.5 GB | store ~0.3 GB |
| Turkey (~14x Paris) | 60-100 CPU-s | ~3 | ~5 | ~5 | 1-2 CPU-min | 20-40 s local; +1.5-3 min fetching ~10 GB at 100 MB/s | ~3 GB | store 3-4 GB, runs about the same |
| Planet | 1.5-3 CPU-h | 5-10 CPU-min | ~0.2 CPU-h | ~0.2 CPU-h | 2-3.5 CPU-h | 15-30 min on c8g.16xlarge in-region | set by the budget (32-64 GB fits) | runs ~250-300 GB + store ~270 GB, peak ~550-650 GB |

**What dominates:**
- PA decode of nested Parquet. The spike rate is 2.18 M features/s/thread [M 10]; doubled for the superset's nested columns and Spark-written planet files, it gives about 4,000 CPU-s.
- The DP importance pass: about 40 ns/vertex × 28 G ≈ 1,100 CPU-s.
- Network: 330 GB at 1-3 GB/s is 2-6 min in-region, and about 1 h at 100 MB/s.
- PB and PD are disk-bound: they read about 300 GB and 270 GB sequentially.

**What the spike covers** (Paris, 0.44 s on 10 threads): Parquet decode of about 6 columns, WKB, projection, the cut with row-run full cells, simple scalars, and writing raw columns.

**What it does not cover:**
- the attribute superset (nested maps, `between` lists);
- DP and keep bytes, staircases, coverage nodes per level;
- the external sort and merge, dedupe, delta encoding;
- strokes;
- PD (levels, quotas, hashing);
- the network;
- planet file shapes and the planet's giant-feature tail.

## 7. Simplify: what merges, what goes

**Merged:**
- One-segment overlap and straddles → the staircase.
- Row runs, corner bits and level coverage → maximal coverage nodes at level cells.
- Line visibility, line merging and chains → strokes plus visibility as a store property [25].
- Building the levels, thinning, statistics and hashing → one stack over the Hilbert stream (PD).
- Bake fetch and object-storage compression → one fetch step.

**Dropped:**
- junction markers;
- ocean-square clipping;
- corner bits;
- bbox column and stored bbox;
- the connector type;
- all-attribute chains.

**Deferred:**
- Repair at ingest. Measure first (18's H3); it changes keep bytes, not the format.
- A class floor for levels [S 25 §6].

**Kept but questioned:**
- Per-subtype point quotas (measured, work).
- P = 8 rather than 9: level 9 doubles the road level bytes [S 25].

## 8. Recommendation

**The design is P0 → PA → PS → PB → PD → join, as in §4. It writes the store of §5:** one index over (level, cell); self-contained cells; staircased pieces; keep bytes; coverage nodes; levels 0..8 derived from the base; a Merkle tree over values; a manifest that fixes every floor.

**Rejected:**
- Junction markers. They would need a second shuffle that feeds neighbour data back to whole-feature DP.
- Building levels inside PA. PA does not yet know stroke or quota visibility; PD is also re-runnable on its own.
- Strokes without a join bound. They give unbounded memory, a global sort and break city = planet.
- A global attribute dictionary for names. It would need scattered reads; per-cell heaps avoid them.
- Feature rows referenced across cells. They would break range reads and the meaning of cell hashes.
- Storing raw Parquet.
- A distributed ingest.

**Weakest point.** Profile-blind low-level filing.
- Lines (stroke length) and points (quotas) are filed by rules that are exact only in the common case.
- Levels carry classes the profile does not show: about 80% of the road level strokes [S 25], and about 3x the vertices for polygons [S 23].
- Second: every planet byte figure rests on geometry bytes from Parquet and on Paris's encoding rates, ±30%.

**Measurements proposed (not run):**
1. **I1 Ingest prototype on Turkey** (about 2 k throwaway lines; then 2-5 CPU-min per run, on a quiet machine for the timings). Run PA+PS+PB+PD. Record CPU per pass, peak RSS, run and store bytes per type per feature, level bytes for P = 6..10, staircase entries, shortcut-only cells and the never-kept share. This settles §5 and §6.
2. **I2 Planet census from footers** (a download decision: about 1 GB of footers, minutes of CPU). Use `total_uncompressed_size` of the geometry chunks per type to bound vertex counts. This narrows the ±30%.
3. **I3 Determinism CI.** Ingest Paris at two budgets and two thread counts and require equal Merkle roots. Then ingest Paris standalone and inside an Île-de-France store, and compare interior cell hashes, lines included.
4. **I4 Network rate** (once the engine exists, about $1-2). PA in-region on c8g.16xlarge: GB/s achieved against the number of parallel range GETs.
5. **I5 Join-grid sensitivity** (about 2 CPU-min on Turkey). Visible motorway and trunk length at z6-8 with joins bounded at z6, z7, z8 and unbounded.
6. **I6 Corner derivation.** In prototype code, check the orientation rule on Turkey water and landcover edge-free sub-tiles against an exact point-in-polygon test.

**Run here** [M]:
- Road level counts by floor: 1/16 px instead of 1 px would put 2.4 M of Turkey's 6.6 M segments into level 6. That rejects a lower floor as an alternative to strokes.
- Chain variants (§2.2).
- Point quotas (§3).
- Name column sizes (§3).

## 9. Better ideas found

1. **Visibility as a store property.** The manifest fixes the floors, the bake obeys them, and levels become a pure cache of the base.
2. **The staircase**, one structure for overlap and straddles.
3. **The z15 floor as the store's "original"**, with unclosed rings. It drops vertices no tile can ever use, which nearly pays for the keep byte.
4. **Coverage as maximal quadtree nodes stored in level cells**, read by ancestors. It is aligned, self-contained and needs no runs or bits.
5. **A join grid for strokes**: bounded memory, partitionable, and city = planet.
6. **PD as a re-runnable derive pass**: engine floors, P or K change in minutes without Parquet.
7. **Compression at rest only in object storage**, applied by the fetch step. The bake always reads raw mmapped files.
8. **Never read `bbox`**, and never ingest connectors.
