# 23 - Low zooms: one view of everything

Design study for the open gap: what a zoom 0-12 work item reads, so that it stays bounded, pure and cheap to distribute.
Tags: **[M]** measured here, **[S]** sourced (research files, Planetiler source), **[R]** reasoning or estimate.
Scratch: `scratchpad/ideas-lowzoom/` (`lz_counts.py`, `lz_lines.py`, `lz_geomvis.py`, `lz_layerstats.py`, their `turkey_*.txt` outputs, and `curve.txt` with the arithmetic). Only short structural counts were run, at `nice -n 19`, about 15 CPU-s in total. No timings.

## 0. Summary

1. **The low zooms are small in output and large in input.** In Turkey, what the profile shows at z<=8 is under 5 k output features and 2.8 MB [M]. The vertices that survive simplification are about 16 k at z4, 90 k at z6, 1.1 M at z7 and 2.5 M at z8 [M+R]. But the features alive at those zooms carry **18x (z7) to 190x (z4)** more raw vertices than survive [M], and about 10^4x for a planet z0 tile [R]. Every design that reads the base store at low zoom pays that ratio, and reads it scattered over millions of cells.
2. **Recommendation: generalization levels.** The store becomes a short stack of levels in one format. Level L (for L = 0..P, P about 8-9) holds every feature that is geometrically visible at zoom L, with only the vertices whose keep-zoom is <= L, cut at the level-L grid. The z13 base is the deepest level and holds everything. **A tile at zoom z reads one cell: its own cell at level z when z <= P, otherwise the base cells under it.** There is no low-zoom mode: the base-only store is the same design with the empty level set. Tiles are byte-identical whatever the level set is, so P changes speed only.
3. **Cost: about +4-8% of store vertices** (Turkey estimate). The levels form a geometric series, so their sum is about twice the top level [R on M]. 18's 3.2x came from storing levels up to z14. Memory per low-zoom item becomes proportional to its output; a planet z0 tile reads about 30-50 k vertices [R].
4. **Profile independence:** a feature's level comes from geometry only: size against a fixed 1 px floor, and keep-zoom against a fixed tolerance floor. Points get a rank-thinning keep-zoom instead. Storing the keep-zoom at 1/16-zoom resolution lets the profile choose **any** tolerance at or above the floor, exactly. No profile edit invalidates the store.
5. **Kinds of geometry.** `earth` z0-7 comes from Overture `division_area` country land polygons, dissolved at bake by twin cancellation. Overture's 1-degree land tiles fail the size test at z0-1. Roads and rivers become **attribute-identical chains at ingest**: Planetiler drops 93.5% of Turkish motorway and trunk segments at z6 one by one [M, S]. Points get a keep-zoom from rank thinning on a world grid.
6. **Weakest point:** profile-blind visibility fills the low levels with features the profile never shows. That is about 3x in vertices, and 10-40x in road feature count at z6-8 [M+R]. Sorting by class inside each cell limits what a bake reads, but the extra still costs store bytes. Second risk: `earth` depends on Overture country coverage being complete worldwide.

## 1. How much data the low zooms involve

**Turkey, profile-visible, per zoom** [M unless marked]. "Kept" means whole-feature DP at 0.1 px, i.e. vertices with keep-zoom <= z.

| z | Planetiler output features (all layers) | alive raw vertices (profile layers) | kept vertices | raw / kept |
|---|---|---|---|---|
| 0-3 | 15-32 (borders, earth, 3-6 places) | country borders 0.11 M + countries | ~2-7 k [R] | ~100x |
| 4 | 438 | ~3.0 M (water 2.06 M, borders 0.28 M, countries 0.67 M) | ~16 k (water 5.3 k [M], rest [R]) | ~190x |
| 6 | 1,003 | ~3.5 M + roads | ~90 k [R] | ~40x |
| 7 | 1,574 | ~19.5 M (landcover 15.5 M, water 3.3 M) | ~1.1 M (landcover 935 k, water 87 k [M]) | **18x** |
| 8 | 4,985 | ~22 M | ~2.5 M | 9x |
| 9 | 9,766 | ~25 M | ~4.8 M (landcover 3.97 M [M]) | 5x |
| 10 | 30,820 | ~30 M | ~8.7 M | 3.5x |
| 12 | (3.2% of bytes) | | landcover 14.6 M of 23.4 M alive [M] | 1.6x |

- Kept vertices grow about 2-2.5x per zoom from z4 to z10, with new layers entering at z7 and z10. Per tile that is roughly flat: about 25 k kept vertices in a z7 land tile [R]. Raw alive vertices are near their full mass by z7, because the big polygons are alive early: 64% of landcover vertices are alive at z7 [S 18].
- **Planet** [R]: Turkey x 100-200 (extract bytes, land area) gives about 150-500 M kept vertices at z8 and about 0.3-0.7 G summed over z0-8. z0 is not a multiple of Turkey. It holds countries, landmasses and country borders: ~30-50 k kept vertices.
- **Geometric visibility, all classes** (what a profile-free store must file) [M, bbox side >= 1 px]: 19 M raw vertices at z4, 47 M at z6, 76 M at z8 and 90 M at z9, out of ~123 M non-building vertices (~325 M with buildings [R]). Roads dominate the extra: 91 k segments are geometrically visible at z6, against 8.9 k motorway and trunk segments the profile can show, and 558 k at z8. Applying the kept ratios from 18 gives level sizes of ~0.1 M (z4), ~1.2 M (z6) and ~6.8 M (z8) kept vertices. **Levels 0..8 sum to ~12 M = ~3.6% of the store's vertices, and levels 0..9 to ~25 M = ~7.7%** [R on M]. That is about 3x the profile-visible volume.
- **Points** [M]: Turkey has 1,262 division points the profile can show at z <= 9: 3 from z2, 12 from z4, 111 from z5, then 40, 53, 362 and 681 from z6 to z9. Another 5,635 localities join at z10. POIs (2.0 M places) are shown only from z12.

The shape decides the design. The total output is a geometric series dominated by its deepest zooms, so **materialising every zoom up to P costs about 2x level P**. Below z~9 that is a few percent of the store, and the read it replaces is 5-10^4x larger. Above z~10 the level would nearly equal the base (kept/alive -> 1), so storing it buys nothing. That is the knee.

## 2. Candidate designs

| | (a) per-vertex quadtree | **(b) generalization levels** | (c) derive z from z+1 output | (d1) base, band-major order | (d0) base + recursive planner (09) |
|---|---|---|---|---|---|
| Ingest computes | keep-zoom; files each vertex once at node level = keep-zoom | keep-zoom + visibility; emits each vertex into levels keep..P, cut per level | nothing extra | nothing extra (another sort key) | nothing extra |
| Stored, vs base | base + order/adjacency tags on **every** vertex (est. +15-30%) | base **+4-8%** | 0 | 0 | 0 |
| Work item reads | z+1 ancestor nodes, then a k-way merge to rebuild runs | **one cell** at its level (+ margin) | 4 children's outputs | z+1 contiguous ranges, raw vertices | size-class prefix of 4^(13-z) cells |
| Read volume at z0 (planet) | ~output | ~output (30-50 k vertices) | ~output | ~10^8 raw vertices | same as d1, scattered over ~10^6 cells |
| Memory bounded at z0 | yes | yes, proportional to output | yes | streaming only; time is O(planet coastline) | same |
| Pure, independent items | yes | **yes** | **no**: a DAG of items | yes | yes, but z0 hashes the whole store |
| Code paths | 1, with run reconstruction everywhere | **1** (a level is a number) | +1, and merges, labels and clipping do not compose | 1 | 1 |

- **(a) Per-vertex quadtree** (each vertex at the coarsest level where it is kept; a tile reads its node and ancestors). It looks the most frugal, but it is not. A vertex's neighbours live in other nodes, so a tile cannot tell, from the vertices it gathers, whether two of them are adjacent at zoom z. A kept vertex outside the tile may lie between them. Every vertex must therefore carry its index and per-side "gap" data (the minimum keep-zoom between it and its next coarser neighbour). That costs more than the duplication it avoids, and every high-zoom tile becomes a 14-way merge over its ancestor chain. **Rejected.**
- **(b) Generalization levels.** This is 18's "materialised filter" taken to its clean limit: one self-contained level per low zoom, in the base format. Each level is a complete, valid input for its zoom. **Recommended (section 7).**
- **(c) Low zooms from high-zoom outputs.** This is rejected for the reasons 18 and 20 give. Low-zoom items depend on other items, so they are no longer pure and the cold bake must run bottom-up. Clipped and snapped output is not valid input for DP. Merges are keyed by attributes whose minzooms differ by zoom. Label grids do not compose. A z12 edit would cascade to z0-11.
- **(d1) Base store ordered band-major** (visibility band, then Hilbert). It fixes contiguity at zero store cost: a z-tile reads z+1 ranges. But it still reads every raw vertex of every visible large feature. A planet z0 item would then cost O(planet coastline) for O(1) output, which is against "the design must not depend on input size". **Rejected as the main design.** Inside each level cell, its idea survives as the class-sorted order (section 3).
- **(d0) Status quo** (09 §4). The min-size prefix bounds which *features* are read, but not their vertices. It is the access pattern 20 found impractical to distribute.

## 3. The profile problem

**What the store files on** (data plus engine constants written in the store manifest):

| Property | Rule | Profile can |
|---|---|---|
| Feature or ring visibility zoom (lines, polygons) | lowest z at which the ring's area >= (1 px)^2 or the line's length >= 1 px, measured unsimplified (09 Q4) | raise min size, delay minzoom, filter classes. It cannot show a sub-pixel feature: Planetiler drops those too [S 06 G3] |
| Vertex keep-zoom | whole-feature DP importance (18), stored as **log2 tolerance at 1/16-zoom steps** in one byte | use any tolerance >= the floor, exactly: DP at t = keep where importance > t (18 §2.3). A per-layer factor of 2 is a shift of 16 |
| Point keep-zoom | lowest z at which the point is among the top K (e.g. 16) of its type in a world grid cell of g px (e.g. 64), ranked by data (Overture `cartography.prominence`, `population`, `sort_key`, GERS id) | apply its own minzoom, sort key and label grid, as long as it wants fewer than K per g px. Today's grids are 4-6 per 64 px [S 06 T3] |
| Order inside a cell | (type, class code, Hilbert, id) | read only the class runs it selects. A class filter is a range selection, so low-level reads stay proportional to what the profile shows |

**What stays profile-dependent:** the set of Overture types ingested (a type is its own column files, so adding one ingests that type only), and the engine floors (tolerance, 1 px size, K, g, P, cell level). Changing a floor re-derives levels from the base store in one pass, with no Parquet decode. **A profile edit invalidates nothing in the store.** It only changes memo keys (20). Better still for the memo: a low-zoom tile's key hashes only its level cell, so edits and release changes to small features (buildings, short roads) never invalidate z0-P tiles. Hashing the whole base would invalidate them on every change.

## 4. Each kind of geometry at low zoom

**Large polygons and coverages.**
- Water, landcover and landuse go through the levels unchanged. Interior cells of a level are recorded as "full" runs exactly as in the base (18 §3), so ocean interiors cost nothing at any level.
- **`earth` z0-7 from Overture alone.** Three sources are possible:
  - (i) base/land `land` tiles: Overture splits land into ~1-degree pieces [S 19]. A 1-degree piece is smaller than 1 px at z0-1, so per-feature size **drops all land at z0-1**. Every coastline crossing of the degree grid would also have to be pinned.
  - (ii) Dissolving land into landmasses at ingest gives one Eurasia-Africa ring of ~10^7-10^8 vertices, built by a global union.
  - (iii) **`division_area` (subtype country, `is_land` true)**: whole features, with borders exactly shared on 77-86% of length at one admin level [S 19]. **Recommended.**
- For (iii), ingest marks junction anchors (19) and runs orientation-symmetric DP per run between anchors. A border shared by two countries then gets identical keep-zooms on both sides. At bake, the `earth` merge cancels twin segments, so countries dissolve into land at every zoom. That is the touching-merge already adopted, not a new path.
- The ocean (water layer, z4+) is base/water 1-degree pieces, normalised to their nominal squares at ingest (19 §3). They are visible from z2 by size and dissolve by the same twin cancellation.

**Long lines.**
- Overture splits roads at every connector. Planetiler drops a line shorter than its min pixel size **per source feature, before merging** [S `FeatureRenderer.java:90`]. In Turkey only **8,928 of 137,246 motorway and trunk segments (6.5%) are >= 1 px at z6**, and 25% at z8 [M]. Today's z6-8 roads are therefore probably fragmentary [R; check visually]. Planetiler's z6 output for Turkey has 38 merged road features [M].
- Fix at ingest, profile-free: **chain** segments into maximal runs whose Overture attributes are all identical, splitting first at `between` ranges. Chain through a connector where exactly two such segments meet, or where the straightest pair meets (ids break ties).
- A chain is the line feature. Its length decides visibility and its DP gives keep-zooms. Any profile merge key is a subset of all attributes, so the bake's line merge only joins chains. The same applies to waterways. `division_boundary` lines are already long (19 country lines carry 113 k vertices in Turkey [M]).
- Building chains needs a connector-to-segment join: a sort by connector id at ingest.

**Points and labels.**
- Points go into levels by their rank-thinning keep-zoom. The rule is monotone: being in the top K of a cell implies being in the top K of each sub-cell, so a point never disappears going up in zoom.
- Thinning uses a **world** grid, so it is identical across tile borders.
- The profile's label grid stays per tile with its 64/96 px margin, read from the margin cells of the same level (09 §3.1). Place ranking by prominence or population is the profile's sort key, applied to what the level holds.
- POIs (shown from z12 today) are thinned like everything else, to at most K per cell. That is cheap and needs no special case.

## 5. Consistency

- **Across zooms:** visibility, DP keep-zoom and point thinning are all monotone in z, and DP nests (18 §2.2). Going from z to z+1 therefore only adds features and vertices. Nothing pops out except what the profile itself removes (for example an area-gated attribute).
- **Levels vs base:** level L is by definition `filter(base, visibility <= L, keep <= L)` re-cut at the level-L grid. A tile baked from level z equals the same tile baked from the base. **The level set changes speed, never bytes.** CI check: bake a city with levels {13} and with {0..P, 13}, then byte-compare.
- **Across tiles:** each level is cut with 09's no-new-vertex, one-segment-overlap rule. Because the cut is applied to the already-simplified geometry, tiles at z <= P need **no straddle entries**. 18's straddle staircase remains only for zooms P+1..12 read from the base. Margins come from the same level's neighbour cells.
- **Across work groupings:** every tile is a function of one level's cells plus margin. Grouping changes nothing.

## 6. Is z13 still the right cell level?

Yes, as a default, but for a narrower reason. With levels, the base cell level only serves zooms P+1..15: a z10 tile reads a run of 64 z13 cells and a z12 tile reads 4. Its choice is about high-zoom I/O granularity and cut overhead (09 M1, z12-14), and no longer about low zooms. What changes is the notion of a cell: it is **(level, x, y)**, with one index over all levels. The base is level 13 and holds keep-zooms up to 15.

## 7. Recommendation

**Design.**
- Ingest computes, per feature: ring visibility, keep-zoom bytes (DP with junction anchors), chains for line types and rank thinning for points.
- It writes the base (level 13) and levels 0..P in one format, cut per level and ordered (cell Hilbert, type, class, position, id).
- A work item is (cell, zoom range) as in 09's planner. A tile at z <= P reads its own level-z cell plus margin; deeper tiles read base cells. One rule: **read the shallowest stored level at or below your zoom.**
- P is a store constant chosen by measurement (likely 8 or 9). The dial is "store bytes vs low-zoom read amplification". Levels at every other zoom would halve the cost and double the amplification.

**Rejected:**
- (a) It needs adjacency data on every vertex and an ancestor merge for every tile.
- (c) It creates a cross-item DAG, and its steps do not compose.
- (d1) Its z0 cost is O(planet coastline).
- A full pyramid to z12-14 costs 3.2x [S 18].
- Natural Earth is ruled out by the brief.
- `earth` from 1-degree land tiles fails the size test at z0-1.

**Effect:**

| Measure | Effect [R] |
|---|---|
| Ingest | + level emission (~4-8% more records written), + chaining (one sort of segments by connector), + junction anchors on `division_area` (19). Estimated <10% of ingest |
| Cold bake | Low zooms (<= 1-2% of work today) read about their output instead of 5-10^4x more. Their items become small, contiguous and remotely readable. The total bake changes little; the gain is structural |
| Warm re-bake | Low-zoom memo keys hash only level cells, so fewer invalidations. Chains also cut line-merge work at every zoom |
| Store | +4-8% (Turkey estimate; planet ~+15-30 GB on 320-400 GB) |
| Memory | Per item proportional to the kept content of its cells. Planet z0 is ~30-50 k vertices. The largest cell is a dense level-P tile, estimated 10^5 vertices |
| Code paths | 1. The base-only store is the special case with no levels |

**Weakest point.**
- Profile-blind filing carries everything visible into the levels: all road classes, all `division_area` levels and `base/land` physical features. That is ~3x the profile-visible vertices and 10-40x the road features at z6-8.
- The class-sorted order keeps reads proportional to the profile, but not store bytes. If the levels prove larger than estimated, the fallback is a lower P, not a second mechanism.
- Second: `earth` relies on country polygons covering all land (Antarctica, disputed areas) and sharing borders exactly worldwide. That was measured only in Paris and Turkey.

## 8. Better ideas found along the way

1. **Keep-zoom at 1/16-zoom resolution**: the same byte makes tolerance a profile value again, exact and with no re-ingest. This replaces 18's "fixed schedule" option.
2. **Attribute-identical chains at ingest**: they fix probable z6-8 road fragmentation and move most line merging out of the bake.
3. **`earth` from country polygons with junction anchors and twin cancellation**: Overture-only low-zoom land with no global dissolve.
4. **Rank-thinning keep-zoom for points**: the point analogue of DP. One mechanism (keep-zoom <= L) covers every geometry kind.
5. **Level-scoped Merkle hashes**: low-zoom tiles are invalidated only by changes visible at their zoom.

## 9. Measurements that would settle it (proposed, not run)

- **L1 Level census, Turkey (15-25 CPU-min).** Run ingest-style keep-zoom DP on every line and polygon type, plus ring visibility. Cut levels 0..12 at their grids. Report per level and type: pieces, kept vertices, bytes and full runs; total store bytes for P = 6..10; base-read amplification at z = P+1. Picks P and tests the +4-8% estimate.
- **L2 Planet low levels (needs planet data for base/water, base/land, division_area and division_boundary; a download decision; ~1 h).** Report the level 0..P sizes, the largest level cell (the memory bound), the z0 cell, and Overture country coverage, Antarctica included.
- **L3 `earth` from countries (~10 CPU-min on a Europe-Asia sample).** Junction-anchored DP, twin cancellation and snapping at z0-7. Count slivers and gaps above 0.25 px, and do a visual check against the current Natural Earth map.
- **L4 Chains, Turkey (~5 CPU-min).** Chain length distribution per class. Visible motorway and trunk length at z6-8 per segment vs per chain. A visual A/B against the Planetiler archive at z6-8.
- **L5 Point thinning (~1 CPU-min).** For K in {4, 8, 16, 32} and g = 64 px, count the points the current profile shows at z <= P that thinning would remove (target 0) and the level point counts.
- **L6 Identity CI (on the prototype).** Bake a city with levels {13} and with {0..P, 13}, then byte-compare. Time the low-zoom items on a quiet machine.
