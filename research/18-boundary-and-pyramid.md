# 18 - Work follows the boundary; a zoom pyramid

Design study for the polygon-cost question. Tags: **[M]** measured here, **[S]** sourced from research files 02/09/12/14/17, **[R]** reasoning. Scratch: `scratchpad/ideas-pyramid/` (`pyr/` Rust tool, `prof/` copy of the 12 profiler, `tk_flat/` Turkey base polygons as flat arrays, `*_pyr.tsv`, `*_imp.tsv`, `*_int.tsv` raw results). Only structural counts: no timings were taken.

Data: Paris (`kernel-data`, routed layers), Turkey `base/land`, `base/land_use`, `base/water` routed with the 12 rules (588 k features, 40.4 M vertices) [M], and the giant-polygon sample (`kernel/giant-data`: land, water, division_area; 33 M vertices) [M]. Tolerance 0.1 px (z15: 0.0625 px), min size 1 px (z15: 1/16 px), buffer 4 px, as in 06.

## 0. Summary

1. **The 29x was measured against the wrong denominator.** Planetiler's `overture_base_land` grew 29x in CPU for 1.4x Parquet rows. Turkey's routed landcover has 12x Paris's features, **64x its vertices**, 104x its vertex-zoom work, and **27x its boundary tile pairs** [M]. Planetiler's land cost follows the number of boundary tile-pieces almost exactly: 144 of its 174 s is snap/fix per piece [S 17]. Nothing here grows faster than the data once the data is counted as boundary pieces per zoom.
2. **Idea 1 is mostly in the design already, and it does not touch landcover.** Exact counts show interior (fill) tiles are 0-7% of landcover tile pairs and 0-26% of landuse at any zoom. For water they are 35-81% at z13-15, and 65-97% for the giants [M]. Interior tiles below z11 are close to zero everywhere. Hilbert-ordered full-cell runs already form the coverage quadtree for z <= 13. Only z14-15 needs one extra bit per cut piece. **Adopt it in that minimal form. It is not the polygon-cost lever.**
3. **Idea 2 as stated (stored generalized levels) fails on size.** Keeping z7-z14 levels costs **3.2x** the base vertices for Turkey landcover, and 1.9-2.1x for water [M]. A bake-time cascade works, but it saves only 33-67% of simplification input, and simplification is already seconds in our design.
4. **The failure points to a stronger variant: compute Douglas-Peucker once per feature at ingest.** A DP pyramid is exact. DP at a coarser tolerance is a prefix of the same split tree, so cascading changes nothing: **identical vertex counts at every zoom, maximum deviation 1.00 tolerance** [M, proof in §2.2]. Ingest stores one *keep-zoom* byte per vertex. At each cut-piece end it also stores a few *straddle* vertices: the nearest kept vertex outside the piece, per zoom. Measured: **0.7-3.3 per piece** on Turkey, 4.6 on country polygons [M]. The bake then simplifies by filtering one byte per vertex. Every zoom gets exactly whole-feature DP, with no anchoring. **The pinned-simplification rule (09 owner question 1) goes away**, and so do its +0.5-8% extra vertices [M].
5. **In our design the polygon cost is union and merge**, not simplification and not interior tiles (14 §5: plain union 2-5 CPU-h for the planet, buffer-union-unbuffer 15-50). Neither idea reduces union work much. The levers are merge policy, shared edges (another study) and the "fill absorbs" rule (§3). A further idea: **repair at ingest by raising importance** (§5).

## 1. What the measured growth actually tracks [M]

| Turkey / Paris, routed layer | features | vertices | vertex-zoom sweep | boundary tile pairs (exact) | Planetiler CPU |
|---|---|---|---|---|---|
| landcover (base/land) | 197 k / 16.0 k = 12x | 24.3 M / 0.38 M = **64x** | 199 M / 1.92 M = 104x | 1.97 M / 72 k = **27x** | land stage 29x [S 17] |
| water (polygons) | 36.8 k / 3.6 k = 10x | 4.59 M / 0.12 M = 40x | 45.2 M / 0.58 M = 78x | 0.31 M / 15 k = 21x | water stage 10.8x |
| landuse | 163 k / 68.7 k = 2.4x | 2.50 M / 1.21 M = 2.1x | 11.7 M / 4.59 M = 2.5x | 1.0 M / 0.24 M = 4.2x | 1.1x |

- Raw `base/land` rows grow only 1.4x, but the profile keeps 197 k Turkish rows against 16 k Parisian ones. Those rows are big rural polygons: median 24 vertices against 14, and p99 1,774.
- 64% of landcover vertices are already alive at z7. 11.0 of 24.3 M survive the z7 min-size filter, so the full vertex mass is processed at about 9 zooms.

## 2. Idea 2: a zoom pyramid

### 2.1 Shrink per zoom and the cost of stored levels [M]

Output of whole-ring DP as a share of the alive input vertices:

| zoom | Turkey landcover | Turkey water | giant water | giant division_area |
|---|---|---|---|---|
| z4 | - | 0.31% | 0.53% | 2.2% |
| z7 | 8.5% | 3.0% | 3.5% | 7.3% |
| z10 | 35% | 17% | 15% | 24% |
| z13 | 74% | 52% | 47% | 56% |
| z15 | 96% | 89% | 83% | 81% |

- At 0.1 px, DP keeps most vertices from z12 up. Overture outlines are only a little denser than z15 pixels. The pyramid therefore pays at low zoom and hardly at all at high zoom.
- **Storing every level** (z_min..14) costs **3.23x** the base for landcover, 2.07x for water, 1.91x for giant water [M]. Rejected.
- **Storing only coarse levels** (z <= 8) costs 12% for landcover, 7.3% for water and 8% for giant water [M].
- **A bake-time cascade** (z from z+1) cuts total DP input to 0.67 of direct for landcover, 0.42 for water and 0.33 for division_area [M]. In our kernel that is roughly 3 of about 5 CPU-s of Turkish polygon clip+simplify (16 ns per vertex-visit, 13) [R]. That is a small win.

### 2.2 Accumulated error: there is none for plain DP [M + proof]

Cascaded DP gave **identical counts to direct DP at every zoom, layer and dataset**: 120 rows. Maximum deviation of original vertices was **1.00 tolerance** [M].

Why:
- DP on a range [a, b] splits at the farthest vertex m. That vertex is the same for every tolerance.
- At z+1 (smaller tolerance) it is kept whenever its distance exceeds tol(z+1), so it is a candidate at z. When nothing in the range survives z+1, the range's maximum distance is at most tol(z+1) < tol(z), so z stops too.
- By induction, the split tree at z is a prefix of the tree at z+1. This needs non-increasing tolerance in world units going up in zoom: 0.1 px halves per zoom, and z15's 0.0625 px is smaller still. It also needs the same top anchors and lowest-index tie-breaking.
- 09 §4 rejected pyramids because "DP of DP is not DP". That holds for anchored DP, not for plain DP.

**The anchoring breaks it.** 09's pinned rule anchors DP at each zoom's buffer lines. Those lines are not nested across zooms, so the trees differ.
- I tried anchors that are nested: grid lines of level z+k, a subset of z+1's. The cascade then stays exactly local: a run never leaves its grid cell. But the error rises to **1.3-1.5 tol** (theory: at most 2 tol, from the geometric sum), with 0.1-0.3% of segments over tol.
- It also adds vertices against plain DP [M]:

| Turkey landcover | z10 | z13 | z15 |
|---|---|---|---|
| nested grid, k=3 | +1.8% | +9% | +34% |
| nested grid, k=1 (Paris) | +2.3% | +2.6% | +6% |
| 09 buffer-line rule | +0.4% | +2.2% | +8.4% |

### 2.3 The stronger variant: compute DP once per feature at ingest

**Form.** At ingest each feature is whole (12 §1, 09 §5), so:
- Run DP once per ring or line with tolerance 0. Record each vertex's split distance, clamped to its parent's: `imp = min(own, parent)`.
- Keeping `imp > t` is then exactly DP at tolerance t. Measured: the filter count equals the direct DP count at every zoom on Paris, Turkey and the giants, 100+ rows, no exception [M].
- With the engine's fixed tolerance schedule, `imp` reduces to a **keep-zoom byte**: the lowest zoom at which the vertex survives.

**The locality obstacle, and its removal.**
- Pieces are cut at z13 cells. At a coarse zoom, a simplified segment can cross a cell in which none of its vertices is kept.
- Fix: for each piece end, store the nearest kept vertex outside the piece, at each zoom where it differs. These are the *straddle entries*. Cut pieces already keep one overlap vertex at each end (09 §3).
- Measured per cut piece [M]: Turkey landcover **1.90**, water 3.34, landuse 0.68, waterways 0.77; giant land 2.44, giant water 3.44, division_area 4.56.
- Turkey landcover in numbers: 57.8 k cut rings, holding 57% of the layer's vertices, produce 316 k pieces and 600 k entries. At about 12 B per entry (zoom byte plus 8 B of coordinates) that is ~7 MB against ~146 MB of vertices: **+5%**. Uncut features (most features: 90% of Paris pairs need no clip, 12) need no entries.

**What the bake does.** For every zoom, line or polygon:
1. read the cell's pieces (size-class prefix, as in 09);
2. keep vertices whose keep-zoom is at most z;
3. add the straddle endpoint for z at each end;
4. clip, check, encode.

There is **no DP at bake time, no anchoring, no pinned rule**. Output is exactly whole-feature DP, the definition Planetiler uses and 09 had to depart from. It is deterministic for any grouping, because it is a per-vertex predicate fixed at ingest.

**Profile dependence.**
- Filters, zoom ranges, attributes and merge rules do not touch keep-zoom: it is per feature and geometric.
- **Tolerance does.** Two clean options:
  - (a) Make the schedule an engine constant recorded in the store manifest. That is opinionated, and the profile never changed it (06 G2).
  - (b) Store `imp` as f32 (+4 B per vertex) and the straddle staircase per tolerance threshold. Size not measured.
- Recommend (a). A tolerance change re-derives two columns from stored geometry: one DP per feature, no Parquet decode.

**Lines and points.**
- Lines get the same benefit: rivers, borders, long transit. Roads are mostly 2-4 vertices and uncut, so for them it is one byte and a compare.
- Points: nothing to do.

### 2.4 Effect on the measures [R unless marked]

| | Stored levels | Bake cascade | **Ingest DP (keep-zoom)** |
|---|---|---|---|
| Ingest | + DP per level | 0 | + one DP pass per feature, about one zoom's worth of today's 9-16 passes |
| Cold bake | small win | -33..67% of DP input [M] | DP input → 0; clip input = kept vertices only |
| Warm re-bake | same | same | same as cold, minus all DP |
| Store | +191-323% [M] | 0 | +1 B per vertex (planet ~+6%) + straddle (~+5% on cut layers) [M] |
| Memory per item | bounded | holds the z+1 result | bounded by kept vertices |
| Code paths | +1 level selector | +1 (needs children's output: low-zoom items depend on other items) | **-1**: removes anchored DP and its cut-point logic |
| One path? | a level tier | a cross-item DAG | yes |

Low zooms still *read* every vertex byte of large features in order to filter them. At planet scale z0-8 touch the coastline bytes about 8 times. If that ever shows in a profile, the remedy is a materialised filter: a column holding only vertices with keep-zoom <= 8 (+7-12% [M]), giving identical output from a smaller read. It is a data placement, not a second algorithm. Gate it on H2.

## 3. Idea 1: work follows the boundary

### 3.1 How much is interior? [M] (exact counts: buffered tile, even-odd over all rings)

| interior share of tile pairs | z7 | z10 | z12 | z13 | z14 | z15 |
|---|---|---|---|---|---|---|
| Turkey landcover | 0 | 0 | 0.0% | 0.1% | 1.3% | **6.9%** |
| Turkey landuse | - | 0.1% | 0.7% | 2.3% | 8.7% | 26% |
| Turkey water | 0 | 1.4% | 15% | 35% | 61% | 81% |
| giant land | 0 | 5% | 43% | 65% | 79% | 88% |
| giant water | 2% | 41% | 81% | 89% | 94% | 97% |
| Paris landcover / landuse | - | 0 | 0 | 0 / 0.2% | 0 / 0.8% | 0.1% / 3% |

(The 12 bbox method overstated fill because it counted exterior bbox tiles: giant water z15 was 15.7 M pairs there, about 4.5 M exact here.)

- Interior tiles matter for oceans, big lakes and giant land, mostly at z12-15. They do not matter for the layer whose cost grew 29x.
- Planetiler already skips them in its slicer (`filledRanges`, 02 §3.7). In our store, interior cells carry no geometry (09). So the vertex work is boundary-bound in both before this idea is applied.

### 3.2 Cleanest form: no new structure

- **z <= 13: the full-cell runs already are the hierarchy.** In Hilbert order, a z(13-j) tile is one aligned run of 4^j z13 cells (09 §1). "Tile fully inside" means a run covers the tile's range and its buffer neighbours. Where a neighbour is partial, the bake falls back to clipping the neighbour's pieces: still exact, still one path, since a clip with no edges in the tile yields a fill.
- **z14-15 inside a partial cell** needs to know whether an edge-free sub-tile is inside. That was **86%** of z15 interior tiles for landcover and 10% for water [M].
  - Store **one bit per cut piece**: is the cell's south-west corner inside the feature.
  - Every segment crossing the cell border is present, because of the one-segment overlap. So parity along the cell edge from the corner decides any point in the cell exactly. No whole-feature point-in-polygon test is needed.
  - Ingest computes the bit with the same scanline that finds full cells.
- Cost: 1 bit per cut piece; ingest already computes coverage. Bake: fill tiles are emitted from runs, and dedupe makes them free in the archive.

### 3.3 Obstacles

| Obstacle | Verdict |
|---|---|
| Profile | None. Coverage is per feature and geometric; filters and zoom ranges only select it |
| Merging changes interiors | Real. A mosaic of adjacent same-class polygons can cover a tile that no single polygon covers; each polygon still costs boundary work, and only the union shows the fill. Removed by **"fill absorbs"**: in a merge group that holds a fill, drop every other piece (exact: union = the tile rectangle). Mosaic interiors need shared edges (other study) or the union itself. Size them with H1 |
| Buffer and neighbour consistency | Handled by checking buffer neighbours (§3.2); exact and local |
| Holes, multipolygons | Even-odd over all rings at ingest; a cell inside a hole is not full |
| Determinism | Pure function of the store |
| Lines, points | No help |
| Store, ingest | Negligible |

## 4. The two ideas combined

The per-zoom recipe for any polygon is:
- full-cell runs give fill tiles, with no geometry read;
- cut pieces are filtered by keep-zoom, given straddle endpoints, clipped and checked;
- the corner bit resolves edge-free sub-tiles.

It is one path for all zooms and sizes, with zero DP, zero point-in-polygon tests and zero anchoring at bake time. Ingest adds one DP pass, a byte per vertex, about 2 entries per cut piece and a bit per piece.

The two parts are independent: each works without the other. Combined they make polygon geometry cost about vertices-kept plus boundary pieces per zoom. That leaves union and merge as the only superlinear polygon cost.

## 5. Better ideas found on the way

1. **Repair at ingest by raising importance** [R]. 14 measured that DP plus quantisation alone makes 0.15% of pieces invalid (0.35-4.1% on giants); clipping is separate.
   - The engine's grid and tolerance schedule are constants, and ingest sees whole features. So ingest can build each zoom's simplified, snapped feature and check it (0.15 µs per piece, 14).
   - Wherever it is invalid, raise the keep-zoom of the offending vertices until it is valid. A rare residue, where snapping itself collapses a ring, is flagged per (feature, zoom) for bake-time repair.
   - Simplification-caused repair then leaves the bake, and every warm re-bake, entirely. With the bridge-free clipper (14 §1), bake-time repair becomes the flagged rare case.
   - Gate on H3.
2. **Fill absorbs** (§3.3): a one-line, exact rule. It cuts union work in water and landcover tiles that hold a fill.
3. **Keep the merge key aligned with zoom ranges.** A merged pyramid, where z is built from z+1's *union*, would compose exactly for plain union. It breaks because pieces of features with different minzooms are merged into one blob (water and landuse names by area, per-class minzooms). If the merge key included the zoom range, union results could cascade. That is only worth pursuing if H1 shows union dominates after the cheaper levers.

## 6. Couplings with the parallel studies

- **Shared edges for area layers: strong synergy.** Compute importance per shared edge, with nodes as permanent anchors. Neighbours then simplify identically: no slivers or gaps (Planetiler #324), fewer invalid pieces, and same-key union becomes edge cancellation instead of overlay. Straddle entries apply per edge. This departs from exact per-ring DP at nodes, which is acceptable. Both studies should agree that "the simplification unit is an edge between nodes".
- **Cache between geometry and encoding.** With ingest DP, cached simplified geometry is worth little. The cache's value moves to merge and union results and to per-tile encoded layers.
- **Bakes as pure resumable functions per block.** Ingest DP and the corner bit keep every item a pure function of its cells plus margin. A bake-time cascade would conflict, because low-zoom items would need other items' output. This is a further reason to prefer ingest DP.

## 7. Heavy measurements proposed (not run)

- **H1, union reality on Turkey (about 20-40 CPU-min).** Clip and simplify water, landcover and landuse at z10-15 with keep-zoom DP. Per (tile, merge key), count groups, pieces, pieces absorbed by a fill, groups whose union becomes a fill (mosaic interiors), and union vertex mass, using i_overlay plain union. This sizes the real polygon cost and the gains from fill-absorbs and shared edges.
- **H2, planet low-zoom read volume (needs footers or data for planet `base/*` and `division_area`; a few hours).** Measure the vertex bytes of features alive at z0-8, per size class. This decides whether the z <= 8 materialised filter column is needed.
- **H3, ingest-time validity on Turkey and the giants (5-10 CPU-min).** For each zoom, snap the keep-zoom-filtered whole feature to the zoom's 1/16 px grid and run the 14 checker. Report the invalid share, the vertices raised to fix it, and the residue still invalid.
- **H4, planet straddle and keep-zoom store cost (part of 09 M1).** Count cut pieces and entries per type to firm up the +5-6% estimates.

## 8. Recommendation

| Idea | Verdict | Form |
|---|---|---|
| 1. Boundary, not area | **Adopt, minimal form** | Hilbert full-cell runs as the coverage quadtree, plus a corner-inside bit per cut piece, plus fill-absorbs in merges. No new hierarchy. Small effect on cost (interior tiles were already almost free); its real value is exact local fill without whole-feature tests |
| 2. Zoom pyramid as stated | **Reject** stored levels (3.2x store) and the bake-time cascade (cross-item DAG, inexact when anchored, saves only seconds) | - |
| 2'. Ingest DP: keep-zoom byte + straddle entries | **Adopt** | Exact whole-feature DP at every zoom from one ingest pass. Removes the pinned-simplification rule, all bake-time DP and one code path. Costs ~+6% store and one DP per feature at ingest. Tolerance schedule fixed in the store manifest |
| Polygon cost overall | Not solved by either idea | Merge policy, shared edges, fill-absorbs, repair-at-ingest; size with H1 and H3 |
