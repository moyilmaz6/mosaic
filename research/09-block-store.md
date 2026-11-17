# 09 - The block store: design options and recommendations

Design input for the owner. High-level architecture only: no code, no byte format.
Builds on 08 (architecture B) and 06 (47 capabilities). Tags: **[V]** verified for this report, **[M]** measured in 01-08, **[P]** published claim, **[R]** reasoning or estimate (to be measured, see section 11).
Judging rule (owner): count **distinct code paths**. A setting should change a number, not select an algorithm. Every option below says how many branches it adds and whether the branch can be folded into the single mechanism.

## 0. Summary

- **One idea carries the design: a locality contract.** Every tile is a pure function of (a) the stored geometry that lies within the tile plus its buffer and (b) per-feature scalars computed once at ingest from the whole feature (area, length, bbox, size class, interior coverage, tie-break key). If every operation honours it, any block size, margin at least the buffer, thread count or machine gives byte-identical tiles. City, planet, low zoom, high zoom, small and huge features then all run one path.
- **Store**: features are cut (without moving or adding a vertex) at a fixed fine quadtree grid, the *store cell* (default z13). Each piece is stored in its cell and attributes once per feature. One sorted sequence in Hilbert order, one sparse index, memory-mapped column files. The store has **no block size**.
- **Bake**: a *work item* is (quadtree cell, zoom range). A planner splits the world recursively against a **memory budget**, using per-cell statistics. Low zooms come out of the same recursion as single-tile items; there is no low-zoom tier.
- **One change of algorithm is needed**: simplification **anchored at buffer lines** (Douglas-Peucker run between fixed cut points at each tile's buffer lines). Plain whole-feature DP is not local. It is the only reason huge features would need a separate path. The change keeps at most 2 extra vertices per tile-edge crossing. Owner question 1.
- **Weakest point**: cutting very large polygons into cell pieces and computing interior coverage at ingest is the hardest code, and Overture's large polygons (ocean, land, countries, antimeridian) have never been probed (08 M5).

## 1. What a block is

| Option | Shape | Fits PMTiles order | Density handling | Branches | Verdict |
|---|---|---|---|---|---|
| Quadtree cell at fixed zoom *p* | aligned square | yes, see below | none: an ocean block costs as much as a Paris one to schedule, and a dense block may not fit memory | 1 (plus a separate low-zoom tier for z < *p*) | Rejected as the unit of work; kept as the **store cell** |
| Adaptive quadtree (cells of mixed level, leaves in Hilbert order) | aligned squares | yes: consecutive leaves map to consecutive ID ranges at every zoom >= leaf level [V] | splits where dense | 1 | **Recommended for work items** |
| Ranges along the Hilbert curve of fine cells, cut to equal cost | contiguous, not square | yes: any range at level *p* maps to one range at each z >= *p* [V] | equal cost by construction | 1 | Close second. Simpler balancing, but non-square shapes have more perimeter, so more halo reads, and the low-zoom zooms still need cells |
| S2 cells | sphere cube faces | **no**: not aligned with Mercator tiles | adaptive | adds a cell-to-tile mapping layer | Rejected |
| H3 hexagons | hexagons, inexact nesting | **no** | fixed resolution | same, and children do not tile parents | Rejected |

**Hilbert check [V].** In the PMTiles reference implementation, TileID = (4^z - 1)/3 + Hilbert index at zoom z. The (4^z - 1)/3 offset counts all tiles of lower zooms, and the index is walked from the top bit with a rotate inside the current sub-square. An exhaustive check of that algorithm for p <= 5, z <= 8 (scratch script, not in repo) confirms both claims:
- the tiles of a level-*p* cell are exactly one contiguous run at every zoom z >= *p*, starting at h_p x 4^(z-p);
- the index is prefix-consistent: cells in level-*p* Hilbert order produce ascending runs at every zoom.

What this **gives**:
- Assembling the archive is a pure concatenation: for each zoom, the per-item tile blobs in item order. Directory entries come out already sorted. Runs and dedupe across item boundaries are handled at assembly. No sort.
- A clustered archive ("tile data ordered by TileID", spec) without a global sort.

What it **does not give**:
- A block's tiles are **not one range overall**. Zoom sections are disjoint in ID space (all of z occurs before z+1), so the output is one run *per zoom*. Writing in order needs per-zoom outputs and one final sequential copy, or an unclustered archive.
- Nothing for zooms below the block's level. A z < *p* tile spans 4^(p-z) blocks, so its data is not block-local. Section 4 handles this.
- No order of *completion*. Items finish out of order, so they write to per-item outputs and assembly happens at the end. That avoids a head-of-line reorder buffer that would otherwise hold finished items in memory.
- Nothing for dedupe in itself: a run-length entry needs equal consecutive tiles, and the hash table must span items.

The spec also allows `clustered = false` with directories sorted by TileID, so contiguity is a convenience, not a necessity. **Pick one path: always assemble clustered.** The copy costs ~1 min per 100 GB on NVMe [R], and city archives are small.

## 2. Where block size is configured

| Option | Store unit vs work unit | One store for laptop and cloud? | Branches |
|---|---|---|---|
| Same unit (store block = work block, level *p*) | identical | **no**: the store must be rebuilt to change memory use | 1 |
| **Fine fixed store cell + work items built from cells against a budget** | separate | **yes** | 1 |

**Recommendation: separate them.**
- The store cell is a fixed fine grid (default z13, ~4.9 km at the equator). It exists for I/O granularity and for cutting large features, not for memory.
- Work items are groups of cells, or parts of one cell. The planner sizes them from the store's per-cell statistics (record and vertex counts per size class), summed in a small pyramid.
- Within a cell, records are sorted by (size class, Hilbert position), so an item smaller than a cell reads sub-ranges.

**What a memory budget controls**:
- (in-flight items) x (per-item working set: input records, per-zoom arenas, output blobs) plus the dedupe table;
- **not** the mmap page cache, which the OS manages.

Per-item budget = total / threads. The working set is an estimate (profile-blind), so it is a soft bound. An item streams feature by feature within a tile, so a single huge tile (z0) holds one feature's run at a time, not the whole world.

## 3. Features that cross block borders

| Mechanism | Store depends on block size? | Huge features | Branches | Verdict |
|---|---|---|---|---|
| Margin stored with each block (replicated halo) | **yes** | still need the whole feature for DP | 1, but the store is rebuilt per setting | Rejected |
| **Margin read at bake time** (item reads neighbour cells within the buffer) | no | needs the locality contract | 0 extra | **Recommended** (it is just the query) |
| Store once, referenced from every block it touches (or XZ-ordering [P: Böhm et al. 1999; GeoMesa XZ2], one record at a size-chosen enlarged cell) | no | an ocean polygon is read **whole** by every item under it | 0, but huge features cost O(items x vertices) or need an LOD cache (second path) | Rejected for geometry; **kept for attributes and scalars** (feature table) |
| **Cut at ingest at store-cell lines**, no new vertices: each cell keeps the vertices of every segment that crosses it, so neighbouring pieces overlap by one segment | no; output is independent of the cell level, because pieces reassemble to the original exactly | pieces plus interior-coverage records; no special path | 0 if **every** feature is cut (a small feature is just one piece) | **Recommended for geometry** |
| Stitching pass after bake | no | fixes seams after the fact | +1 pass | Not needed under the contract; rejected |

Units: buffers are in pixels at zoom z. At 256 px tiles on a u32 world grid, 1 px = 2^(24-z) units. An item covering zooms z_lo..15 needs the halo of z_lo, because the buffer is widest there in world units. The halo is taken per record kind: lines and polygons 8 px (earth's buffer is the widest), points 96 px. Halo reads scan only the bbox column of neighbouring cells, then fetch geometry for hits [R].

### 3.1 Per operation: is a margin exact?

"Exact" means the same bytes a single whole-world computation of *our* definition would give.

| Operation (06) | Depends on | Margin needed | Exact with margin? | Where it breaks / fix |
|---|---|---|---|---|
| Clip with buffer (G4) | geometry in tile + buffer | max buffer at z: 4 px, earth 8, labels 64/96 | yes | - |
| Simplification, plain whole-feature DP (G2) | the **whole** feature (DP is global) | unbounded | **no** for any feature larger than item + margin | Fix: **anchored DP**. Cut each line or ring at its crossings of every tile's buffer lines at zoom z (x, y = k * tile ± buffer), then DP each run with its ends fixed. Pieces touching tile + buffer then lie inside it, so margin = buffer, exactly. Features inside one tile are untouched (identical to today). Cost: <= 2 extra vertices per edge crossing per tile. Only remaining alternative: an LOD cache of whole-feature DP (a second path) |
| Min-size filter (G3) | whole ring area / whole line length | 0, using ingest scalars | yes if measured **before** simplification | DP keeps a vertex subset, so simplified length <= original; ring area <= bbox area. If Planetiler measures after simplification (to confirm in source), we differ only on rings at the threshold |
| Area minzoom and attributes (P4, P5) | whole-feature geodesic area | 0 (ingest scalar) | yes | - |
| Line merge (T4) | clipped lines in tile + 4 px | 4 px | yes. Planetiler's merge is per tile already | Requires G7 precision kept until merge |
| Nearby-polygon merge (T5: wa lu lc ea) | clipped polygons in tile + buffer | buffer (0.5 px merge buffer < 4 px clip buffer) | yes, per tile | Buildings are not merged in our profile (06); if added, the same holds |
| Label grid and de-dup (T3) | points in tile + 64/96 px; grid cells from world coordinates, limit counted per tile | 96 px | yes (per-tile semantics). A world-unique "one label per cell" rule would need margin = grid size, still local | Order must use the global tie-break key, never arrival order |
| Sort order, feature limits (T2, T7) | contents of one tile | buffer | yes, with tie-break by (fine Hilbert of representative point, GERS id), identical in city and planet stores | Not by ingest ordinal, which differs between a city store and a planet store |
| Filled tiles (G5, fill elision) | "inside the polygon" for a tile with no edges | buffer for "no edges"; inside needs **global** winding | yes, with **interior coverage** precomputed at ingest (quadtree cells fully inside each polygon) | Without it: a point-in-polygon test against the whole feature |

### 3.2 Very large features

| Feature | Behaviour under the recommendation |
|---|---|
| Ocean, land (base/water, base/land) | Cut into cell pieces along the coast. Inland or open-sea cells get one interior-coverage record, not geometry, so work is O(coastline). Whether Overture already splits these polygons is unknown (M5) |
| Countries, regions (division_area, 224k vertices [M]) | Pieces where the boundary passes; interior coverage elsewhere. Only `is_land` rendering is relevant (borders come from division_boundary lines, 06 §0) |
| Land cover (ESA, up to 23k vertices [M]) | Same as any polygon |
| Long roads, rivers, borders | Cut into pieces per cell they cross, including cells crossed by a single long straight segment. Overture segments are split at intersections, so most are short [R] |
| Antimeridian | Halo queries wrap in x. Features that cross ±180 must be split at ingest; Overture's behaviour is unverified (03 §7) |

**Branch count: zero.** The bake never asks "is this big?". A record is always a piece of a feature, a closed ring being a piece with no cut ends, plus a reference to the feature's scalars. The clipper treats closed rings and open runs the same way, as Planetiler's stripe clipper already does between crossings.

## 4. Low zooms

| Option | Branches | Exact vs our definition? | Verdict |
|---|---|---|---|
| Pyramid of coarser blocks holding generalized data | +1 store tier per band; LOD data keyed by tolerance | **no** (DP of DP is not DP) | Rejected |
| Derive each zoom from the zoom below | +1 (a different render path) | no; error compounds, merges do not compose | Rejected |
| Fixed tiers (z0-3 root, z4..*p*-1, z>=*p*: 08) | +2 tiers with their own limits | yes | Rejected: three configurations of one kernel, with tier edges as settings |
| **Same planner, recursive** | 0 | yes | **Recommended** |

The planner. A work item is (cell c, zooms z_lo..15), where c's level <= z_lo. Start from (world, 0):
1. If the estimate fits the budget, emit the item.
2. Otherwise, if c's level < z_lo, recurse on the 4 children.
3. Otherwise (c is exactly one z_lo tile), emit (c, z_lo only) and recurse on the children with z_lo + 1.

Ocean and sparse land collapse to a few big items; dense land produces single-tile items down to ~z9-11 and full items below. Every tile belongs to exactly one item.

What keeps low zooms cheap is the **min-size filter itself**, not a special path:
- Each record carries its feature's size class (log2 of its world extent, from the ingest scalars).
- At zoom z a polygon or line can survive only if its extent is >= 1 px, that is size class <= z + 8. Exact, because area <= bbox and simplified length <= length.
- Within a cell, records are sorted by size class first, so a zoom-z read is a **prefix**.
- Points have no size. The profile's minimum minzoom per (source type, class code) is a lookup table, used to skip whole type sections (e.g. `places/place` before z12).

**How much data the low zooms involve** (from P3 minzooms; candidates before rendering) [R]:

| Zooms | Eligible input | Rough candidates |
|---|---|---|
| z0-3 (85 tiles) | country borders (division_boundary, 0.09 M rows total [M]), country places, earth; size class <= z+8 means features >= ~20-150 km | 10^4 features, but large polygons bring 10^7-10^8 input vertices |
| z4-5 (1,280 tiles) | + region borders and places, water (>= ~5-10 km), localities with prominence >= 90 | 10^4-10^5 |
| z6-7 (20,480 tiles) | + motorway/trunk (2-5 % of 353 M segments ≈ 10^7), landcover (>= ~1-2 km of 123 M rows), localities >= 70 | 10^7 |
| z8+ | everything else; buildings only at z14-15 | ~99 % of rows |

Low zooms are on the order of 1 % of rows. Their cost is reading the vertices of large polygons once per zoom, ~8 passes over the coastline and land cover [R]. If M5 shows that this dominates, add a **cache** of per-(feature, zoom) anchored simplification keyed by the profile hash. That is memoization of the same function, not a second path.

A city bake's low-zoom tiles contain only the city store's data, as with Planetiler bounds today. City and planet tiles are identical only for tiles whose buffered area is inside the city coverage.

## 5. The stored form

| Decision | Recommendation | Why |
|---|---|---|
| Projection, quantization | At ingest: u32 Web Mercator, latitude clamp at ±85.0511 | Removes per-bake trigonometry; integer coordinates end to end (08 #13) |
| Organisation | By **source type**, not output layer; profile-independent | Layers are a bake decision; the store survives profile edits |
| Geometry | Pieces per cell; GeoArrow-like offsets (feature, part, ring, vertex); coordinates as cell-anchor + delta (choice from 08 §4) | Uniform kernels; GPU-ready slices |
| Feature table (once per feature) | attributes (dictionary codes, string table, raw names), geodesic area, length, bbox, size class, vertex count, tie-break key, interior coverage, flattened segment `between` ranges | Everything whole-feature lives here and nowhere else |
| Order | (store cell in Hilbert order, size class, fine Hilbert of piece, GERS id); duplicates across Overture files removed by id | A cell is one contiguous range; low zooms read a prefix; items smaller than a cell read sub-ranges |
| Files | One file per (source type, column), cells concatenated in the same order; one index (cell → first record per type, plus per-cell statistics); one manifest (release, schema, ingest version, cell level) | Unused columns cost nothing; ~10^6-10^7 index entries (~0.1-1 GB) [R]. Not one file per cell (millions of files) |
| Access | mmap, read-only, page cache shared by all workers | Zero parse; laptop and cloud identical |
| Compression | Decide from M1 (none vs LZ4 per column chunk); one codec flag | 08 §4 |

**Ingest** (one path for any coverage):
1. Parallel map over (file, row group), selected via STAC and row-group bbox stats: decode, project, compute the scalars on the whole feature (each Overture row holds a whole feature), cut into pieces, compute interior coverage.
2. Distribute records into K buckets by Hilbert range of cells.
3. Sort each bucket, dedupe, and write its slice of every column file.

K is derived from the budget (city: K = 1, all in RAM). The cost is one temp write and read of the store, once per release [R].

**City vs planet**: the same format over fewer cells. A city store is either ingested directly from Overture with a bbox (whole features kept, so the scalars are identical) or copied as a cell range from a planet store. Both must give the same bytes for shared cells, a CI check.

**Size** [R, to replace by M1]: ~20-25 B vertices (buildings ~19 B, inferred from 155 GiB of zstd WKB [M]) at ~4-8 B each, plus ~30-40 B per feature for scalars and attributes over ~3 B features. That gives **~150-350 GB planet**, against ~415 GiB of compressed release bytes read [M]. Paris: tens of MB.

## 6. Determinism

Yes. Tiles can be byte-identical across store cell level, budget (block size), margin (at least the derived value), thread count and machine. What it takes:

| Requirement | Cost |
|---|---|
| The locality contract (anchored DP; whole-feature scalars precomputed) | One algorithm change; <= 2 vertices per crossing |
| Margin >= the profile's buffer at each zoom, derived, never guessed | Halo reads, small with bbox-column scans [R] |
| Cutting without new vertices (overlap by one segment) | Duplicate segment at cell edges, removed on reassembly by (feature, vertex index) |
| Global tie-break (fine Hilbert, GERS id) in every sort; insertion-ordered dictionaries | 16 B id in the feature table (cold) |
| Integer arithmetic, exact intersections; no float reductions; GPU integer-only | Already chosen (08 #13) |
| Assembly in TileID order; dedupe by hash **and** byte equality | Final copy |
| CI: bake one city with two budgets and two thread counts, compare bytes | Minutes per run |

One caveat: city and planet differ near the coverage edge because their *inputs* differ, not their settings.

## 7. Configuration surface

All values feed the one path; none selects an algorithm.

| Setting | Scope | Default | Effect |
|---|---|---|---|
| `release` | ingest | latest pinned | input identity |
| `coverage` | ingest and bake | planet, or a bbox | which cells exist / are baked |
| `memory` | ingest and bake | 50 % of RAM (M4: 12 GB; cloud: per host) | ingest bucket count K, work item size (= "block size"), dedupe table |
| `threads` | bake | all cores | parallel items |
| `store_cell_level` | ingest | z13 (M1 picks z12-z14) | I/O granularity and cut grid; speed only |

**Derived, not settings**:
- margin per zoom and record kind (max buffer from the profile; printed in the bake report);
- the work item plan;
- per-item budget;
- size-class pruning;
- type-section skipping.

**Margin as a setting**: the owner asked for it. Under the contract, a margin below the derived value gives wrong tiles and a larger one only costs. Recommendation: do not expose it; report it. If exposed, accept only values >= derived.

**Block size as a fixed level** (instead of a budget) is the same planner with a level cap. It adds nothing, so do not expose it.

## 8. SIMD and GPU

- **SIMD** (CPU, where data is already columnar):
  - ingest: projection, scalars, Hilbert keys;
  - bake: bbox-column halo scans and size-class prefix filters, buffer-line crossing detection for anchored DP, snapping, delta/zigzag, hashing.
- **GPU**: a work item is the natural device batch (08 #16). Its pieces are contiguous column slices, so the upload is a slice. Possible chain: anchored DP, slice, snap, bin, radix sort. Anchored DP helps the GPU: runs are independent, unlike whole-feature recursion. The decision still waits for E0.

## 9. Recommended design (one paragraph)

Ingest each release once into a profile-independent store:
- every feature is cut, with no new vertices, at a fixed z13 grid;
- the pieces are stored per cell, ordered by (cell Hilbert, size class, position, id);
- whole-feature scalars, attributes and interior coverage go once into a feature table;
- the files are mmap'd column files plus one index.

To bake, a recursive planner turns (coverage, memory budget) into work items (cell, zoom range), with single-tile items above the density frontier. Each item:
- reads its cells plus a derived halo, taking only the size-class prefix visible at each zoom;
- applies the profile;
- renders with anchored simplification;
- groups by tile in RAM, post-processes per tile, encodes, and writes per-zoom blobs.

Assembly concatenates the blobs per zoom in item Hilbert order into a clustered PMTiles archive. One code path covers city and planet, all zooms, and all feature sizes. Settings change performance only.

## 10. Rejected alternatives

| Alternative | Why rejected |
|---|---|
| Fixed-level blocks as the store unit (08) | The store would be tied to memory, and low zooms would need tiers |
| Tiers z0-3 / z4..*p*-1 / z>=*p* (08) | Two extra configurations and tier boundaries; the recursive planner subsumes them |
| LOD cache of whole-feature DP for big features (08 #12) | A second geometry path that must match the first bit for bit; unneeded with anchored DP |
| S2 / H3 | Not aligned with Mercator tiles |
| XZ / store-once without cutting | Huge features read whole by every item |
| Replicated halo in the store | Store depends on block size |
| Stitching pass | A second pass; unneeded under the contract |
| Unclustered archive | Saves one copy; picking one path (clustered) is simpler |

## 11. Measure before committing

1. **M5, large features (a day)**: vertex counts and splitting of Overture ocean, land, division_area and land_cover, and antimeridian behaviour. Sizes the cut and coverage work and the low-zoom reads.
2. **Anchored vs plain DP on Paris/Turkey (1-2 days)**: vertex delta and visual diff at z4-15. Settles owner question 1.
3. **M1, census (a day)**: per-cell record and vertex counts at z12-z14, densest cells, store size with and without LZ4, share of features cut at each candidate level. Picks `store_cell_level` and validates the size estimate.
4. **Halo overhead**: extra bytes read per item at realistic budgets (1 GB laptop, 4-8 GB cloud) in Paris and in open ocean.
5. **Planetiler min-size semantics**: before or after simplification (source check, an hour).
6. **Determinism CI**: prototype bake of one city at two budgets and two thread counts, byte compare.

## 12. Questions only the owner can answer (priority order)

1. May simplification be anchored at tile-buffer lines (tiny vertex differences at tile edges, no visual change expected), instead of Planetiler's whole-feature DP?
2. Should settings be guaranteed to change speed only, never tile bytes (enforced in CI)?
3. Is a persistent planet store of ~150-350 GB acceptable, and may Macs copy city cell ranges from it instead of ingesting from Overture?
4. May min-size filters use the feature's unsimplified area and length?
5. Is the margin fine as a derived value printed in the report, rather than a setting?
6. Does `earth` at z0-7 come from Overture land (large polygons through this store) or from vendored Natural Earth (06 Q1)?
7. Is maxzoom permanently 15? It fixes the size-class range and key widths.
8. How should the antimeridian be handled: split features at ±180 at ingest?

Sources: PMTiles v3 spec (github.com/protomaps/PMTiles, spec/v3/spec.md); go-pmtiles `tile_id.go`; Böhm, Klump, Kriegel, "XZ-Ordering", SSD 1999; GeoMesa index overview (geomesa.org).
