# 19 - Shared edges for area layers: does the data allow it, and what to build instead

Tags: **[M]** measured here, **[S]** sourced (research files, Overture docs), **[R]** reasoned. Scratch: `scratchpad/ideas-edges/` (Rust tool `rs/`, ~250 lines; raw outputs `paris_g*.txt`, `turkey_g*.txt`, `giants_g1.txt`; Python probe `py/ocean.py`). Structural measurements only; no timings. Runs were 4-23 s wall each, under 1.2 GB RSS (one early unwindowed Paris run: 3.2 GB).

## 0. Bottom line

1. **The data is not a coverage for the layers that cost us.** In Overture water, land and land_use, the boundary between two polygons of the same group is exactly shared on only **2-12%** of boundary length. The boundary is bimodal. Either it is exactly shared, vertex for vertex (OSM "glued" ways), or it lies more than about 1 m away from any other boundary. Snapping to the z15, z13 or z10 grid adds at most 2 points of exact sharing [M].
2. **Most exact sharing is between different classes.** For example, forest is glued to residential and rivers to landuse. Over any neighbour, 38-45% of boundary is exactly shared in Paris and 16-38% in Turkey. By segment count it is 25-31% [M]. Merging same-class neighbours, which is what this idea speeds up, is a small part of that.
3. **Overlap is by design and large.** park lies over residential (46% of park area) and forest (30%). water:physical lies over 100% of ocean. land:land lies under everything. Same-class self-overlap reaches 7% for forest, 13% for park and 20% for golf (Paris raster) [M]. A topological model would first have to resolve all of this with a priority rule, at ingest, using the full robust overlay we are trying to avoid.
4. **Where the idea does hold:** division_area within one admin level (exact same-level sharing of 86% in Paris and 77% in Turkey; the rest is mostly the outer edge of the extract or the coast), and Overture's own tiling of land and ocean. The coastline between land:land and water:ocean is exactly shared (97% of coastline segments in the Turkey sample). The non-shared part is the tiling cut lines: ocean tiles overlap their neighbours by about 0.0006° (~55 m) [M].
5. **Verdict: reject the topological (arc) model. Adopt three small parts of it** that keep its benefit without a second representation: (a) a per-vertex **junction-anchor bit** computed at ingest, so anchored DP simplifies every shared run identically in both neighbours (fixes Planetiler #324 drift/slivers on 25-31% of area segments); (b) **twin-segment cancellation** as the merge for touching same-class pieces, sharing code with the bridge-free clipper's cancel pass; (c) **check-first merge**: isolated pieces pass through, touching pieces are twin-cancelled, and only overlapping residue reaches the union. Separately, the failure shows that the large merge cost is **gap closing** (buffer-union-unbuffer), not shared edges. A **raster closing** variant (rasterize, morphological close, trace contours) is the better idea to test for low zooms.

## 1. Method [M]

- Input: Paris extract (water 8.5 k, land 16.3 k, land_use 87.5 k polygon features in the bbox windows; division_area), Turkey extract (965 k polygon features, 56.9 M vertices), giant sample (`spike-data/q1/sel_base_land.parquet`, `sel_base_water.parquet`: 50 k features, 15.5 M vertices, whole heavy row groups). base/land_cover and bathymetry are **not** in either extract (not measured).
- Projection to u32 world (1 unit = 9.3 mm × cos lat: 6.1 mm in Paris, 7.2 mm in Turkey). Group = Overture `type:subtype` (division_area adds `is_land`).
- Windows: Paris uses all 195 z13 cells of the extract bbox. Turkey uses 600 z13 cells sampled uniformly over the bbox (fixed seed; includes sea). Giants use 400 cells at randomly chosen vertices. Every polygon whose bbox reaches a window is loaded, so neighbours outside a window are seen.
- Boundary classification: each segment is split into pieces of 1,024 units or less, and each piece is weighted by length. **exact**: the identical undirected segment exists in another feature. Otherwise the piece is binned by the distance from its midpoint to the nearest boundary of another feature: ≤2 u (collinear, T-junction), ≤32 (z15 grid), ≤128 (z13 grid), ≤1,024 (0.5 px at z13), ≤4,096, or free. Each piece is binned three times, against any feature, the same type, and the same group.
- Overlap: even-odd scanline raster per feature, 512×512 per z13 cell (1,024 u ≈ 6-7 m per pixel), over the windows (Turkey 300 cells, giants 200); depth per group per pixel.
- Snapping: vertices rounded to grids of 32, 128 and 1,024 u before the whole classification is rerun.
- Junction anchors: the vertices where a ring's "partner feature" (the other feature sharing the segment) changes, counted over water+land+land_use.

## 2. Measurements [M]

### 2.1 Boundary length share, per type (exact / ≤128 u / ≤4,096 u / free, in %)

| Data | Type | vs any feature | vs same type | vs same group | Raster: area with depth ≥2 |
|---|---|---|---|---|---|
| Paris | water | 43.6 / 2.3 / 34.0 / 20.0 | 2.6 / 0.2 / 10.3 / 86.9 | **1.7** / 0.0 / 7.7 / 90.5 | 1.0% |
| Paris | land | 44.5 / 3.1 / 36.3 / 16.0 | 11.9 / 0.8 / 26.6 / 60.7 | **5.7** / 0.6 / 21.5 / 72.3 | 17.6% (incl. land:land under all) |
| Paris | land_use | 38.0 / 3.1 / 41.5 / 17.4 | 27.8 / 2.3 / 40.9 / 29.0 | **7.1** / 0.5 / 26.6 / 65.8 | 15.8% |
| Paris | division_area | 97.1 / 0.2 / 1.4 / 1.3 | 95.5 / 0.1 / 0.6 / 3.8 | **85.9** / 0.0 / 0.6 / 13.4 | 100% (nested levels) |
| Turkey | water | 38.1 / 0.2 / 9.8 / 51.9 | 33.3 / 0.2 / 2.2 / 64.2 | **11.6** / 0.2 / 1.3 / 87.0 | 95.8% (physical over ocean) |
| Turkey | land | 25.5 / 2.8 / 8.9 / 62.8 | 20.9 / 2.5 / 5.9 / 70.6 | **9.5** / 2.2 / 4.8 / 83.5 | 35.1% |
| Turkey | land_use | 15.8 / 0.8 / 23.5 / 59.9 | 8.8 / 0.7 / 19.3 / 71.2 | **3.9** / 0.3 / 13.3 / 82.5 | 2.0% |
| Turkey | division_area | 97.1 / 0.1 / 0.8 / 1.9 | 93.2 / 0.1 / 0.9 / 5.8 | **76.8** / 0.0 / 0.2 / 22.9 | 98.9% |
| Giants | land:land | 89.2 / 0.5 / 2.8 / 7.5 | | **74.4** / 0.3 / 1.3 / 24.1 | 15% self (islands over land) |
| Giants | water:ocean | 2.3 / 0.1 / 0.1 / 97.4 | | 0.3 / 0 / 0.1 / 99.5 | 0.1% |

(Columns for the ≤128 u and ≤4,096 u bins are cumulative over the finer bins. Giants: the neighbours of a row group are missing, so their sharing is understated.)

### 2.2 Per-group highlights (exact same-group share; self-overlap from the raster)

| Group (profile layer) | Paris exact same-group | Turkey exact same-group | Self-overlap Paris / Turkey | Main exact partner (any type) |
|---|---|---|---|---|
| land:forest (landcover) | 6.9% | 7.7% | 7.0% / 0.1% | residential, agriculture (Paris); forest, grass (Turkey) |
| land:grass, shrub (landcover) | 3.6%, 0.9% | 13.1%, 9.4% | ~0.1% | forest |
| land_use:residential | 16.6% | 0.6% | 1.4% / 0.8% | residential, forest, transportation |
| land_use:park | 5.3% | 0.0% | 13.0% / 0% | forest, residential |
| land_use:golf / developed | 4.3% / 9.5% | 0.2% / 4.0% | 19.6% / 5.9% | |
| land_use:agriculture | 10.4% | 8.3% | 0.4% / 0.2% | forest |
| water:river / lake / water | 1.9 / 0 / 0.5% | 1.3 / 0 / 0% | ~0% | residential, forest (Paris) |
| water:physical (dropped from fills) | - | 56.1% | 8.9% (Turkey) | ocean (coastline) |
| land:physical (dropped) | 0% | 22.4% | 15.0% (Turkey) | water:physical |

### 2.3 Snapping, anchors, Overture tiling

- **Snapping barely helps.** At grids of 32 / 128 / 1,024 u, exact sharing against any feature moves 44.5 → 44.5 / 44.6 / 45.3% (Paris land) and 25.5 → 26.0 / 26.4 / 27.2% (Turkey land). Same group stays within +1.5 points everywhere. The ≤2 u "collinear but different vertices" bin is 0.0-0.7%, so shared runs almost always carry identical vertices: twin segments can be found by hashing, with no noding.
- **The 128-4,096 u bin is large in towns** (Paris same-group 26.6% for land_use). These are blocks separated by streets: gaps of 1-25 m. That is what `mergeNearbyPolygons(minDist 0.5 px)` and the buffer close at z ≤ 13, and it is not a shared-edge problem.
- **Junction anchors** (water+land+land_use): Paris has 30.8% of segments shared and junction vertices equal to **7.0% of vertices** (mean shared run of 7 segments). Turkey has 24.6% shared and **2.1%** junctions (mean run of 17.5).
- **Overture tiling** [M, `py/ocean.py`]: Turkey ocean has 128 pieces, about 1° tiles extended ~0.0006° beyond the degree lines (for example x 24.99937..26.00063). Cut lines are 51% of ocean boundary length, and only 1,287 of 734 k segments are shared between pieces. Land: 5,770 pieces (land 4,414, islet 907, island 439), 66% of their length axis-aligned, and 41% of unique segments occurring twice (tile seams plus island polygons duplicating the coastline). With only ocean and land:land loaded, **96.6% of segments are shared** (the coastline is exact) and the unshared length is the long straight cut lines.

## 3. Cleanest form where the data is a coverage (division_area, land/ocean tiling)

Only two inputs qualify, and neither is in today's 12-layer map as an area fill. Future candidates are `earth` at z0-7 (generalized land from land:land or from division_area `is_land`, 06 Q1) and admin fills. For them the cleanest form is still **not** an arc store. It is plain polygons in the block store and a bake-time twin cancellation, because twins are found by hashing identical segments:
- Ingest: cut at cells without new vertices (09), so a shared segment lands in the same cells for both features and each cell finds its twins locally. Memory is bounded per cell, and nothing global is built.
- **Normalize Overture tiling at ingest**: clip each ocean and land piece to its nominal tile square (axis-aligned in u32, so the clip is exact on integer lines). The 55 m overlaps disappear, cut lines become twins, and the crossing points come from the same coastline segment on both sides. This costs one rectangle clip per piece. An alternative is to drop cut lines entirely, since cells fully inside become "full" runs anyway.
- Bake: group by profile class, concatenate rings, cancel opposite twin segments, re-link rings at the nodes (≤ 300 lines; the same pass the bridge-free clipper needs on buffer lines, 14 §1). A class change in the profile only changes which twins cancel; nothing is rebuilt.

## 4. Obstacles for the costly layers, and how far each can be removed

| Obstacle [M] | Removable? | How / cost [R] |
|---|---|---|
| Same-class sharing is only 2-12% of boundary | No, it is the data | Use twins where they exist; do not build a model for 5% |
| Gaps of 1-25 m between same-class blocks (the real merge workload at z ≤ 13) | Not by topology | Policy: plain union (10x cheaper than buffer, 14 §0), or **raster closing** (§6) |
| Painter-style overlaps (park/forest/residential, physical/ocean, island/land, protected over everything) | Only by an ingest priority overlay that resolves every overlap | Rejected. It needs the full snap-rounding overlay at planet scale on 250 M+ polygons, faces explode under land:land and protected areas, and the priority rule is profile knowledge baked into ingest (a profile edit could force a re-ingest) |
| Same-class self-overlap (forest 7%, park 13%, golf 20% Paris) | No | Gate: cancel twins, run the 0.15 µs validity check, union only on failure (the existing check→repair ladder, not a new branch) |
| T-junction shared lines (0.0-0.7%) | Yes, cheaply | They fail the validity check after cancellation and fall to union |
| Ocean tile overlap (55 m) | Yes | Ingest clip to the nominal square (§3) |

**The weaker variant that keeps the main benefit: junction anchors.** At ingest, hash all polygon segments of the area types per cell and set an anchor bit on every vertex where the partner feature changes. Bake DP already pins vertices at tile-buffer lines (09 §3.1); anchors are more pins in the same code. DP must be orientation-symmetric: integer distances and a tie-break on (x, y), so a run and its reverse simplify identically. Then the two sides of every shared run stay identical through DP, quantization and clipping, so no slivers or hairline gaps appear between neighbours (Planetiler #324, 06 Q5). A touching same-class merge then reduces to twin cancellation. Anchors depend only on the data, never on the profile, so they survive profile edits (warm re-bake).

## 5. What it replaces of the union / repair machinery (3-3.5 k lines, 16)

- **Still needed, unchanged:** the union engine (overlapping same-class pieces, painter overlaps inside one class group), repair after clipping and DP (14: clipping makes 5.6% of clipped pieces invalid, DP and snapping 0.15-0.4%; anchors fix neither), and the validity checker. The owned overlay or vendored i_overlay decision (14 option B) does not move.
- **Called less often:** union only sees groups that fail the check after twin cancellation. Isolated pieces (no same-class bbox neighbour) never reach it. The share is unknown: proposal H1.
- **Added:** anchor marking about 120 lines at ingest; symmetric DP tie-break about 20 lines; twin cancellation and ring re-link about 200-300 lines, shared with the bridge-free clipper. No second geometry representation: one bit column, or a sparse index list (2-7% of vertices × 4 B).
- **Not touched:** buffer-union-unbuffer (1-2 k lines of offset code if kept). That is where the money is (14 §5: 15-50 CPU-h planet against 2-5 for plain union).

## 6. Better idea the failure points to: raster closing for gap-closing merges [R]

What the merge actually does at low and mid zoom is close sub-pixel gaps between same-class pieces and absorb small pieces into blobs. That is morphological closing, which buffer-union-unbuffer computes with vectors at high cost (14: 2.9 s per Paris zoom on one thread with i_overlay, against 0.30 s for a plain union). On a grid it is direct. For each (tile, class) with merge enabled:
1. Scanline-rasterize the class's pieces (tile plus buffer) at 1/4 px, a 1,088² grid for 4096 extent with a 4 px buffer.
2. Dilate then erode by the minDist radius (separable, O(pixels)).
3. Trace contours with a fixed connectivity rule (valid simple rings by construction; no repair).
4. Run DP at ≥ 1 px.

The cost is bounded by pixels, not by vertex complexity. It is deterministic and local (margin = buffer + radius), so tiles stay identical across work grouping. It is the most GPU-friendly stage in the pipeline (05). It would replace the 1-2 k lines of offset code and most union calls at z ≤ 12, in roughly 400-600 lines. The trade-off: output vertices sit on a 1/4 px lattice before DP, so it is a generalization, acceptable where minDist ≥ 0.5 px matters (low zoom) and not used at z14-15, where 01 note 6 already doubts merging pays. It needs a visual check (H2).

Also cheap and independent: **check-first merge** (pass isolated pieces through; most same-class pieces in a tile have no bbox-overlapping same-class neighbour) and **ocean-tile normalization** (§3).

## 7. Cost and risk [R]

- **Ingest:** one sort of the polygon segments per cell for the area types. Paris has 2.2 M area segments, against the 0.44 s ingest of all 18.6 M vertices (10). Estimated at +5-15% of ingest geometry CPU; memory per cell. Store: +1 bit per area vertex (~1.5% of coordinate bytes), or a sparse list.
- **Cold bake:** DP gains pins (2-7% of vertices). At low zoom pinned junctions inside one grid cell collapse in quantization, but mosaics (Paris landuse) will keep more vertices at z8-12 than unanchored DP: H4. The merge saves union calls on touching groups (size unknown, H1).
- **Warm re-bake:** same as cold for geometry. Anchors are profile-independent, so no store rebuild.
- **Code paths:** one. No arc store, no second representation, and the union fallback is the existing check→repair ladder.
- **Most likely to break:** non-symmetric DP (floating point, tie order) silently breaks identity, so integers are needed; overlaps that pass twin cancellation but leave zero-area slivers (the validity check must catch collinear overlap; 14's checker does); duplicates of the same polygon in two features (island over land: 41% of land segments occur twice) cancel each other to nothing within one class. Detect exact duplicate rings at ingest and drop one: a duplicate ring is a data defect for our purposes.

## 8. Effect on the judged measures [R]

| Measure | Topological arc model (as stated) | Recommended form |
|---|---|---|
| Ingest | large: planet-scale overlay plus priority resolution plus arc store | small: +5-15% of geometry CPU |
| Cold bake | could remove union only for 2-12% of boundary; repair unchanged | fewer union calls (H1); no repair change; raster closing (§6) is the large lever |
| Warm re-bake | class regrouping is cheap, but any change to priority rules forces a re-ingest | unchanged path; anchors survive profile edits |
| Map quality | no slivers | no slivers between neighbours (the real win) |

## 9. Couplings with the parallel studies [R]

- **Interior coverage (work follows the boundary):** compatible. Anchors live on boundary vertices only. Per-feature "full" runs miss cells that two same-class neighbours fill together; twin cancellation at bake handles those tiles correctly but not cheaply. A class-level full-run pass would be a coupling to discuss.
- **Zoom pyramid:** a strong coupling. Any pre-simplified level must use the same anchored, symmetric DP, or neighbours drift at pyramid levels. Raster closing could produce the low pyramid levels for merged classes.
- **Cache between geometry and encoding:** neutral; merge output is cached like any geometry.
- **Pure resumable bakes per block:** compatible. Anchors are ingest data inside a cell, and twin cancellation and raster closing are per-tile pure functions with a fixed margin.

## 10. Heavy measurements proposed (not run)

- **H1, merge-group census (most important).** Turkey, z6-15, layers water/landcover/landuse with profile classes. Per (tile, class): pieces that are isolated, touching only by twins, within minDist, or overlapping (exact segment hash plus i_overlay intersection on bbox-overlapping pairs). Output: the share of union calls that check-first plus twin cancellation removes, and how much of the work is gap closing. About 15-30 CPU-min.
- **H2, visual A/B (owner).** MapLibre at z6-13 on Turkey and Paris: buffer-union-unbuffer, plain union with twins, and raster closing at 1/4 px. Judge seams, blobs and shapes.
- **H3, raster-closing cost and size.** Same tiles: time, output vertices and tile bytes against buffer-union-unbuffer (needs a quiet machine).
- **H4, anchor cost.** Vertices per tile at z6-12 with and without junction anchors, plus sliver area between neighbours without them (Turkey).
- **H5, land_cover and bathymetry.** One planet row group of each (a download; needs approval). land_cover is vectorized ESA WorldCover and may be an exact coverage per LOD row, which is the one place a dissolve-by-twins could carry a whole layer.

## 11. Recommendation

**Reject the shared-edge topological model** for water, landcover and landuse. Overture's OSM-derived area types are painter-style layers: about 5% same-class shared boundary, big designed overlaps, gaps rather than seams. A coverage would have to be manufactured at ingest with the very overlay we want to avoid. **Adopt the changed form:** junction-anchor bits plus symmetric anchored DP (quality: no drift on 25-31% of area segments), twin-segment cancellation as the touching-merge (shared with the bridge-free clipper), check-first merge, and ocean/land tile normalization at ingest. Use full dissolve-by-twins only where the data is a coverage: division_area per level and normalized land/ocean tiles, the likely source of z0-7 `earth`. **Study raster closing next** (H1-H3). It targets the cost that actually dominates (gap closing by buffer-union-unbuffer, part of the 29-45% merge share) and is valid by construction.
