# 12 - Data profile of the Paris extract (shape of the geometry work)

Tags: **[M]** measured on the Paris extract, **[E]** measured with a stated approximation, **[R]** reasoning, not measured. Code: scratchpad `profile/` (Rust, release, 0.7 s for the whole extract on 10 cores). Extract: `2026-10-21.0/paris`, 4,050,290 features read, 2,205,585 routed to a layer.

## 0. Method and limits

- **Routing [M]**: report 01/06 rules re-implemented: class maps, drop lists, per-class minzoom, building area window [2, 300,000] m2 and z14/z15 split, division point minzoom by prominence, place allowlist. Not applied: Natural Earth `earth` (not in the extract, so 11 of 12 layers), `road_flags`, script filter on places (civic count may be slightly high), name-by-area attribute zooms. Features whose class the profile drops are excluded everywhere.
- **Zoom range [M]**: a feature is profiled only at zoom >= its minzoom up to z15. Layer-zoom cells below a layer's first zoom are blank. z0-3 are empty for Paris (no country border or country point inside the extract; the two region lines start at z4).
- **Min-size drop [M]**: polygon part dropped if outer ring area < size^2 px, line part if length < size px (size 1 px below z15, 0.0625 at z15, buildings 0.6 at z14). Points never dropped. All counts below are after this drop ("alive").
- **Tile counts [E]**: tiles touched = bbox of each part expanded by the layer buffer (4 px; 64 px for place_labels and civic_landmarks), world = 2^32, tile = 2^(32-z). "Boundary tiles" B = min(bbox tiles, 1 + tile-edge crossings of the rings); the rest of a polygon's bbox tiles are interior "fill" tiles (no vertices to process). Crossings count |dx|+|dy| tile steps per segment, so diagonals are slightly overcounted.
- **Work units [E]**: vertex-tile work "sweep" = vertices + 2 x tile-edge crossings, summed per zoom over alive parts, original (unsimplified) vertices. "Scan" = vertices x boundary tiles, i.e. a tile-major kernel that rereads the whole feature for each tile it touches. Douglas-Peucker output size was **not** measured.
- Multi-part features are counted per part for tiles, per feature for "single-tile" (union bbox). Only 455 of 2.2 M features have more than one part, so this barely matters for Paris.

## 1. Counts, kinds, vertices per feature [M]

| layer (Overture type) | features | pt/line/poly | multi | verts min/p50/p90/p99/max | total verts | rings (holes) |
|---|---|---|---|---|---|---|
| water (base/water) | 3,613 | 0/0/3,613 | 9 | 4 / 16 / 60 / 310 / 1,989 | 116,083 | 3,968 (336 holes, 190 feats; max 23 rings) |
| waterways (base/water) | 3,630 | 0/3,630/0 | 0 | 2 / 3 / 21 / 85 / 431 | 33,700 | - |
| landcover (base/land) | 16,022 | 0/0/16,022 | 69 | 4 / 14 / 45 / 167 / 3,958 | 380,119 | 17,042 (695 holes; max 52) |
| landuse (base/land_use) | 68,700 | 0/0/68,700 | 205 | 4 / 10 / 33 / 111 / 5,166 | 1,208,454 | 74,651 (4,874 holes, 2,061 feats; max 175) |
| roads (transportation/segment) | 371,191 | 0/371,191/0 | 0 | 2 / 4 / 11 / 28 / 197 | 2,158,030 | - |
| transit (transportation/segment) | 9,277 | 0/9,277/0 | 0 | 2 / 9 / 37 / 215 / 1,365 | 186,846 | - |
| borders (division_boundary) | 2 | 0/2/0 | 0 | 5,396 / 5,677 / - / - / 5,677 | 11,073 | - |
| place_labels (division) | 1,404 | 1,404/0/0 | 0 | 1 | 1,404 | - |
| buildings (buildings/building) | 1,698,956 | 0/0/1,698,956 | 172 | 4 / 6 / 14 / 36 / 2,309 | 14,430,338 | 1,715,908 (16,618 holes, 13,904 feats; max 50) |
| civic_landmarks (place) | 31,463 | all points | 0 | 1 | 31,463 | - |
| transit_stations (place) | 1,327 | all points | 0 | 1 | 1,327 | - |
| **all layers** | **2,205,585** | | | | **18,558,837** | |

Types read but producing no layer feature: connector 835,060 (not used by the profile), division_area 1,274, plus the dropped classes (base/land 340,024 of 356,046; place 482,437 of 515,227; segment 138,627 of 519,095; water 4,040 of 11,283; land_use 17,405 of 86,105; building 25,072 outside the area window). Polygons carry few holes (buildings: 0.8% have any).

## 2. Concentration of vertices [M]

Share of a layer's vertices that sit in features with at most N vertices, and in the largest 0.1% of features.

| layer | <=16 | <=64 | <=256 | <=1024 | top 0.1% of features |
|---|---|---|---|---|---|
| water | 14.4% | 50.7% | 77.8% | 93.5% | 5.6% |
| waterways | 41.4% | 77.7% | 95.2% | 100% | 4.0% |
| landcover | 22.8% | 66.7% | 89.7% | 96.5% | 5.4% |
| landuse | 32.2% | 76.7% | 93.7% | 97.2% | 5.0% |
| roads | 81.2% | 99.2% | 100% | 100% | 1.3% |
| transit | 23.5% | 58.4% | 85.0% | 97.3% | 5.1% |
| buildings | 79.5% | 97.2% | 99.8% | 100% | 1.6% |
| points, borders | points 100% (1 vertex); borders: 2 lines of 5.4-5.7 k vertices | | | | |
| **all layers (vertex-weighted)** | **74.4%** | **94.7%** | **98.9%** | **99.6%** | **1.9%** |

Buildings are 78% of all vertices and 77% of features. Only the polygon layers other than buildings (water, landcover, landuse, transit) have a real tail: 3-22% of their vertices sit in features above 256 vertices.

## 3. Tiles and work per zoom

### 3a. Vertex-tile work "sweep" by layer and zoom, thousands of vertex-visits [E]

| z | wa | ww | lc | lu | ro | tr | bo | pl | bu | cl | ts | all | share |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 4-5 | 0 | - | - | - | - | - | 11 | 0 | - | - | - | 11 | 0.0% |
| 6 | 6 | - | - | - | 5 | - | 11 | 0 | - | - | - | 22 | 0.1% |
| 7 | 12 | - | 21 | - | 11 | - | 11 | 0 | - | - | - | 55 | 0.2% |
| 8 | 17 | 4 | 40 | - | 20 | - | 11 | 0 | - | - | - | 92 | 0.3% |
| 9 | 25 | 4 | 82 | - | 54 | - | 11 | 0 | - | - | - | 178 | 0.6% |
| 10 | 38 | 5 | 143 | 174 | 77 | - | 11 | 0 | - | - | - | 449 | 1.5% |
| 11 | 58 | 12 | 222 | 373 | 95 | 182 | 11 | 0 | - | - | - | 954 | 3.2% |
| 12 | 86 | 13 | 292 | 668 | 286 | 187 | 11 | 0 | - | - | 1 | 1,545 | 5.2% |
| 13 | 103 | 33 | 340 | 966 | 326 | 191 | 12 | 1 | - | 31 | 1 | 2,006 | 6.8% |
| 14 | 113 | 35 | 373 | 1,156 | 968 | 196 | 12 | 1 | 2,253 | 31 | 1 | 5,140 | 17.5% |
| 15 | 121 | 37 | 403 | 1,251 | 2,256 | 205 | 13 | 1 | 14,662 | 31 | 1 | 18,982 | 64.5% |
| **all** | 579 | 143 | 1,917 | 4,589 | 4,098 | 961 | 137 | 5 | 16,915 | 94 | 5 | **29,444** | 100% |

z15 buildings alone are 49.8% of all work, z14+z15 are 82%. Below z10 the whole bake is under 1% of the work.

### 3b. All layers pooled, per zoom [E]

| z | feature-zoom present | alive (dropped by min size) | single-tile (no clip) | fits one buffered tile | tile pairs | fill pairs | pairs needing no clip | sweep k | share of work in parts that need real clip |
|---|---|---|---|---|---|---|---|---|---|
| 11 | 116,960 | 33,726 (71%) | 89.3% | 98.4% | 37,046 | 983 | 92.6% | 954 | 11.2% |
| 12 | 157,540 | 84,500 (46%) | 90.2% | 98.5% | 91,749 | 2,123 | 93.0% | 1,545 | 10.7% |
| 13 | 191,923 | 153,147 (20%) | 74.7% | 97.9% | 209,003 | 3,973 | 92.9% | 2,006 | 12.8% |
| 14 | 404,406 | 388,749 (4%) | 81.4% | 96.7% | 476,949 | 11,969 | 88.5% | 5,140 | 10.0% |
| 15 | 2,205,585 | 2,205,568 (0%) | 88.0% | 97.9% | 2,500,782 | 118,533 | 89.5% | 18,982 | 6.5% |
| **z4-15** | 3,279,186 | 2,885,491 (12%) | 86.5% | 97.8% | 3,337,121 | 137,963 (4.1%) | 89.7% | 29,444 | 8.0% |

Of 3.34 M feature-tile pairs: 4.1% are interior fill, 89.7% need no clipping (feature inside the buffered tile), 6.2% need real clipping. The 2.9 M alive feature-zoom items carry 28.9 M vertices, about 10 vertices per item and 8.7 per tile pair.

### 3c. Per layer over z0-15 [E]

| layer | feature-zoom present | dropped by min size | single-tile | fits | pairs | fill pairs | pairs no-clip | sweep k | scan k | scan/sweep | work needing clip |
|---|---|---|---|---|---|---|---|---|---|---|---|
| water | 43,356 | 71.6% | 84.2% | 94.0% | 16,073 | 942 | 73.4% | 579 | 2,104 | 3.6 | 24.1% |
| waterways | 15,273 | 17.6% | 80.1% | 89.1% | 15,444 | 0 | 73.3% | 143 | 291 | 2.0 | 34.1% |
| landcover | 144,198 | 59.4% | 82.2% | 92.0% | 75,128 | 3,934 | 74.2% | 1,917 | 3,285 | 1.7 | 18.1% |
| landuse | 412,200 | 49.6% | 87.3% | 96.7% | 250,919 | 19,593 | 82.3% | 4,589 | 15,971 | 3.5 | 9.7% |
| roads | 716,394 | 9.3% | 85.2% | 94.7% | 713,228 | 0 | 87.0% | 4,098 | 4,660 | 1.1 | 12.0% |
| transit | 46,385 | 6.0% | 75.5% | 83.1% | 61,157 | 0 | 59.6% | 961 | 4,232 | 4.4 | 51.5% |
| borders | 24 | 0% | 8.3% | 20.8% | 1,943 | 0 | 0.3% | 137 | 10,776 | 78.8 | 79.6% |
| place_labels (64 px buf) | 5,302 | 0% | 25.4% | 100% | 11,828 | 0 | 100% | 5 | 12 | 2.2 | 0% |
| buildings | 1,796,357 | 0% | 90.7% | 99.6% | 1,973,031 | 113,494 | 92.3% | 16,915 | 17,586 | 1.0 | 1.6% |
| civic_landmarks (64 px buf) | 94,389 | 0% | 25.0% | 100% | 212,705 | 0 | 100% | 94 | 213 | 2.3 | 0% |
| transit_stations | 5,308 | 0% | 93.7% | 100% | 5,665 | 0 | 100% | 5 | 6 | 1.1 | 0% |

Points with a 64 px buffer touch 2-4 tiles (about 75% of labels) but never need clipping. Scan work is 2.0x the sweep work overall, driven by the few long features (borders 79x, transit 4x).

### 3d. Tiles touched per alive feature, share of features [E]

| layer | z | alive | N=1 | 2-4 | 5-16 | 17-256 | 257-4096 | max N |
|---|---|---|---|---|---|---|---|---|
| landuse | 15 | 68,700 | 83.1% | 16.7% | 0.2% | 0.0% | 0 | 2,232 |
| roads | 15 | 371,175 | 88.6% | 11.3% | 0.0% | 0 | 0 | 20 |
| transit | 15 | 9,277 | 60.2% | 34.9% | 4.1% | 0.8% | 0 | 192 |
| water | 15 | 3,613 | 78.8% | 20.0% | 0.8% | 0.4% | 0 | 190 |
| buildings | 15 | 1,698,956 | 90.8% | 9.2% | 0.0% | 0 | 0 | 12 |

Almost every feature touches 1-4 tiles at every zoom; the maximum single polygon (a landuse feature spanning the extract) touches 2,232 tiles at z15, and features touching more than 16 tiles are rare (under 1% in every layer except borders).

## 4. Bytes: geometry versus attributes [M]

Geometry = WKB as staged (two f64 per vertex). Attributes = payload of the columns the profile reads (class, subtype, subclass, type, names.primary, taxonomy.primary, prominence, height), not what finally lands in tiles.

| layer | WKB MB | attr MB | geometry share | as u32 x/y MB | bytes per feature geom / attr |
|---|---|---|---|---|---|
| water | 1.91 | 0.05 | 97.5% | 0.93 | 528 / 13 |
| waterways | 0.57 | 0.07 | 89.6% | 0.27 | 158 / 18 |
| landcover | 6.30 | 0.18 | 97.2% | 3.04 | 393 / 11 |
| landuse | 20.26 | 1.10 | 94.9% | 9.67 | 295 / 16 |
| roads | 37.87 | 10.43 | 78.4% | 17.26 | 102 / 28 |
| transit | 3.07 | 0.30 | 91.2% | 1.49 | 331 / 32 |
| borders | 0.18 | 0.00 | 100% | 0.09 | 88,593 / 27 |
| place_labels, civic_landmarks, transit_stations (points) | 0.72 | 1.35 | 35% | 0.27 | 21 / 36-40 |
| buildings | 253.04 | 3.93 | 98.5% | 115.44 | 149 / 2 |
| **total** | **323.9** | **17.4** | **94.9%** | 148.5 | |

On disk (compressed Parquet column chunks, geometry column over the whole file): base/land 38% of 30.2 MB, land_use 81% of 27.5, water 80% of 3.4, building 65% of 263, segment 57% of 72, division_area 99% of 18.3, place 8% of 75 (names, sources, addresses dominate), connector 23% of 57 (unused). Geometry is the byte-dominant part of every polygon layer; places are attribute-dominant but carry one vertex.

## 5. Contrast: giant-polygon samples [M] and other regions [R]

Sample from the spike (`spike-data/q1`): polygons with WKB >= 2,000 B from the heaviest row groups found by footer stats, not a proven global top list. This run yields 17,120 polygons (the spike reported 20,129; the difference was not investigated). Selection bias: nothing under about 120 vertices is in it.

| group | polygons | verts min/p50/p90/p99/max | total verts | <=256 / <=1024 | top 0.1% | rings (holes), max rings | WKB MB |
|---|---|---|---|---|---|---|---|
| land (base/land) | 5,004 | 124 / 346 / 2,645 / 22,450 / 201,200 | 7.41 M | 4.7% / 17.6% | 8.9% | 49,586 (24,713), 1,611 | 119 |
| water (base/water) | 2,150 | 125 / 297 / 2,974 / 42,811 / 1,074,219 | 7.24 M | 2.3% / 7.3% | 33.6% | 46,803 (44,588), 7,803 | 116 |
| division_area | 9,966 | 122 / 607 / 4,037 / 17,540 / 228,895 | 18.61 M | 1.6% / 16.4% | 8.2% | 32,581 (938), 6,122 | 298 |

Tiles per feature and work for the same sample, using the layer zooms (land z7+, water z4+, division_area z0+ for illustration):

| group | z | alive | single-tile | pairs | fill share of pairs | sweep k | scan k | max N |
|---|---|---|---|---|---|---|---|---|
| land | 10 | 4,802 | 74.8% | 13.4 k | 13% | 6,842 | 31,500 | 812 |
| land | 15 | 4,980 | 6.4% | 2.95 M | 91.5% | 7,932 | 3.4 M | 768 k |
| water | 10 | 1,987 | 71.9% | 19.2 k | 68% | 7,221 | 166,000 | 9.3 k |
| water | 15 | 2,150 | 12.5% | 15.7 M | 98% | 7,720 | 46 M | 9.2 M |
| division_area | 10 | 9,954 | 39.8% | 1.08 M | 91% | 18,760 | 2.5 M | 305 k |
| division_area | 15 | 9,966 | 0.1% | 1.04 G | ~100% | 24,080 | 80.8 M | 312 M |

Contrast with Paris: 17 k polygons hold 33 M vertices, 1.8x all of Paris. Median feature is 297-607 vertices (Paris 4-16), the top 0.1% of features hold 8-34% of the vertices (Paris 1-6%), single features exceed 1 M vertices. Vertex-visits stay flat across zooms (about 7-24 M per zoom for the whole sample) while tile pairs explode (up to 1 billion at z15, 98-100% of them fill tiles needing no vertices); a scan kernel would do 46-81 billion vertex-visits at z15 where a sweep does 8-24 million.

Reasoning [R], not measured:
- **Rural area**: far fewer buildings per tile, so the z15 building mass (50% of Paris work) shrinks by one to two orders; landcover, landuse, water and long roads dominate. Features are larger and more irregular (forest and field polygons with hundreds to thousands of vertices, many holes), more of them cross tiles, and the share of work needing real clipping rises well above Paris's 8%. The distribution looks more like the giant sample.
- **Open ocean**: a handful of polygons (1-degree ocean pieces up to 760 k vertices in the spike data) and nothing else. Work is almost all fill tiles at high zoom (98%+ of pairs in the sample), so vertex work is flat while tile count explodes; dedupe of identical tiles matters more than geometry kernels. Features per tile are about 1.
- **Planet**: urban cells look like Paris (tiny, uniform, mostly single-tile), but the planet has about 1000x the features (order 10^9 buildings from public Overture figures, unchecked) plus a heavy tail of giants like the sample. The tail adds a separate class of work (millions of vertices per feature, thousands of boundary tiles each) that is small in count and large in vertices and cost per feature.

## 6. What this implies for batching [R, from the measurements]

The work is many small variable-length items: 74% of vertices sit in features of at most 16 vertices and 99% in features of at most 256 (buildings median 6, roads 4), so per-feature overhead and memory traffic, not arithmetic (29 M vertex-visits for the whole Paris bake, about 10 vertices per feature-zoom), will decide the cost; fixed-size slots of 16 or 64 vertices would hold 74-95% of vertices but waste lanes on the rest, so batches should be variable length with offset arrays and bucketed by size. The tail is thin in Paris (top 0.1% of features hold 1.9% of vertices, 0.4% of vertices above 1,024) but heavy in the giants (single features of 10^5 to 10^6 vertices, 10^3 to 10^8 tiles), so a separate path per feature size class is needed rather than one kernel for all. A large share is trivially skippable or copyable: 12% of feature-zoom items drop by min size (94-100% below z9), 89.7% of tile pairs need no clipping and 4.1% are fill, so only about 6% of pairs and 8% of vertex work need real clip; most of the cost is z15 buildings (50%) and roads, where the right kernel is copy, snap and encode, not clip.

## 7. Workload file for the kernel experiment

Directory `/private/tmp/claude-501/-Users-moguzy--claude-spares-spare-CtHFks/6d80b802-33a0-4019-a425-ec38a6b36fe8/scratchpad/kernel-data/` (177 MB). Flat little-endian arrays, no headers, element count = file size / element size. F = 2,205,585 features, R = 2,229,863 rings, V = 18,558,837 vertices. Only features the profile routes to a layer are present (dropped classes excluded), in file, row group, row order.

| file | type | length | meaning |
|---|---|---|---|
| `x.u32`, `y.u32` | u32 | V | world coordinates, world = 2^32 units (x = (lon+180)/360 x 2^32, y = Web Mercator with north at 0, latitude clamped to 85.0511). Tile at zoom z = coord >> (32-z). |
| `feat_voff.u32` | u32 | F+1 | feature i owns vertices [voff[i], voff[i+1]) |
| `feat_roff.u32` | u32 | F+1 | feature i owns rings [roff[i], roff[i+1]) |
| `ring_voff.u32` | u32 | R+1 | ring j owns vertices [ring_voff[j], ring_voff[j+1]) (absolute vertex index) |
| `ring_newpart.u8` | u8 | R | 1 = ring starts a new part (outer ring or a line), 0 = hole of the previous outer ring |
| `feat_layer.u8` | u8 | F | 0 water, 1 waterways, 2 landcover, 3 landuse, 4 roads, 5 transit, 6 borders, 7 place_labels, 8 buildings, 9 civic_landmarks, 10 transit_stations |
| `feat_kind.u8` | u8 | F | 0 point, 1 line, 2 polygon (kind of the first part) |
| `feat_minzoom.u8`, `feat_maxzoom.u8` | u8 | F | profile minzoom per feature (including class, prominence and building-area rules); maxzoom is 15 for all |

Notes: polygon rings are closed (first vertex repeated as the last, as in WKB). Lines are one ring each with `newpart` 1; points are one ring of one vertex. Multi-part features have several `newpart` = 1 rings. Per-layer buffers for the experiment: 4 px, except place_labels and civic_landmarks 64 px; min size 1 px (z<15), 0.0625 px (z15), buildings 0.6 px at z14. Vertex counts reconcile with section 1 (18,558,837).
