# 08 - Pipeline from first principles: architectures, optimizations, what to measure

Design input for the owner. Built only on reports 01-07; no new research.
Evidence tags: **[M]** measured elsewhere (a number in 01-07 from a real run, log, probe or listing), **[P]** published claim, **[R]** reasoning or estimate made here. Every **[R]** number is an order of magnitude to be checked by section 6.

## 0. Summary

- The work at planet scale is **rendering billions of tiny buildings** (decode, simplify, slice, snap, repair, encode) plus **grouping the results by tile**. At city scale the bake is seconds of CPU; the loop is dominated by **fixed costs around the bake** (profile compile, staging, process start, re-decoding Parquet, compression, the viewer).
- Recommended shape: **architecture B**. Ingest each Overture release once into a block-partitioned columnar store. Then bake block by block, using the fact that every quadtree block maps to a **contiguous Hilbert range at every zoom**. That gives PMTiles order without a global sort of tile-features. City and planet run the same code over a different set of blocks.
- The biggest local-loop wins have nothing to do with the GPU. They are: a hot-reloaded profile, per-layer tile caching, baking the viewport first into a live viewer, and no compression in the loop. The GPU stays an optional accelerator for one device-resident chain, decided after the CPU baseline (05, E0).

## 1. Where the work really is

### 1.1 Planet, our 12 layers

| Quantity | Value | Tag |
|---|---|---|
| Overture bytes for the 7 types we read (connector excluded) | ~415 GiB, ~3.2 B rows. Buildings are 258 GiB (62 %) and 2.53 B rows (79 %) | [M] 03 §2 |
| Bytes after column projection | ~60-75 % of that. Geometry is ~60 % of building bytes; id+sources ~27 % can be dropped | [M] 03 §3, [R] share |
| Tile-features (one per feature per tile it touches) | **~4-5 B non-fill**, of which buildings ~3-3.5 B (z15 for all, z14 for >= 400 m2). Up to **~1 B ocean fill records** if fills are emitted per tile (z15 alone has 1.07 B tile slots, ~70 % ocean) | [R] |
| Planetiler OSM planet, for scale | 3.82 B tile-features, 275.5 M tiles, 305 GB temp, 38 CPU-h on 192 vCPU | [M] 02 §4.3, §6.1 |
| Archive | "roughly a hundred gigabytes" | [M] 01 §1 (stated, not measured) |

Stage ranking at planet [R, unless noted]:
1. **Render** (per zoom: scale, simplify, slice, snap, repair) dominates CPU. Planetiler calls polygon snap/fix "very expensive", and the slow path ran 25.4 M times on OSM [M]. Our feature count is building-heavy, and almost every building is a polygon of under 20 vertices that sits in one tile.
2. **Grouping by tile.** In a Planetiler shape this is ~400-500 GB of temp writes and reads at our record count. Planetiler's sort was 2h21m CPU, and its single merge thread was 64 % busy, the nearest serial bottleneck [M]. On cloud NVMe without tmpfs this is IO-bound, tens of minutes [R].
3. **Per-tile post-process.** We merge nearby polygons (buffer, union, unbuffer) on water/landuse/landcover/earth at all zooms, and merge lines on roads/waterways/transit. Planetiler's z13 building merge was 28 % of planet CPU [M]. Ours targets different layers, so its **cost is unknown** and could be large.
4. **Ingest** (zstd, Arrow nested decode, WKB, projection) is network-bound on first download (minutes) and cheap on CPU: zstd decodes at ~1.5 GB/s per core [P]. It runs once per release if cached.
5. **Encode + gzip + write**: small next to render. Gzip level 1 on ~150-200 GB of raw tiles is about a core-hour.

### 1.2 City (Paris 552 MB extract -> 82 MB archive; Turkey 6.7 GB -> 1.6 GB) [M 01 §1]

- **No bake time is recorded** for any coverage; only caps exist (1 h / 2 h) [M]. Planetiler small runs are dominated by startup and bundled sources (Andorra 33 s wall, ~23 s of it NE and water-polygon loading) [M 02 §6.3].
- Estimate for a Rust CPU pipeline on the M4 from a warm store: Paris ~1-5 s, Turkey ~20-60 s [R]. The loop around the bake then dominates:
  - recompiling the profile (Gradle today; cargo+link in Rust, several seconds) [R];
  - re-reading and decoding Parquet every run;
  - DuckDB staging when the extract is cold (7-20 s per type, >2 min for 10 types) [M 03 §6];
  - gzip;
  - reloading the viewer.
- Many design edits are style-only and need no rebake. **How many edits need the baker is unknown** (M7).

### 1.3 Evidence that is missing (stated plainly)

- No end-to-end Overture timing exists anywhere, for Planetiler or anyone else, at any scale.
- No per-stage profile exists for our profile.
- Tile-feature and tile counts for our profile are not known. The `.layerstats.tsv.gz` and `.tally.tsv` files from the Paris/Turkey bakes already contain them but were never analysed.
- The cost of our merges is not known.
- Segment (roads) density was never probed.
- At planet scale, the large polygons (oceans, coastlines), the antimeridian handling and cross-file duplicates were never probed.

## 2. Three whole-pipeline architectures

### A. Planetiler-shaped baseline: render everything, sort the products

Every feature is rendered at every zoom into (tile key, encoded geometry) records. Records are written to disk, externally sorted by (tile, layer, sort key), merge-read per tile, post-processed, encoded, and written in order. The better variant **A'** adds an ingest store (decode once) and replaces the merge sort with a one-pass **bucket distribution** into ~10^3-10^4 coarse Hilbert buckets, each then sorted in RAM. That halves the temp IO.

```
Parquet -> decode -> profile -> render z15..z0 -> [records to disk ~400-500 GB] -> sort/merge
        -> per tile: post-process -> encode -> gzip -> PMTiles (single ordered writer)
```

| Aspect | A / A' |
|---|---|
| City to planet | Same code. Disk scales with tile-feature count (~10x the input) |
| Memory | Bounded by sort chunk size; RAM is cheap, disk volume is the cost |
| Cache / invalidation | Nothing reusable except a "reuse-featuredb" of rendered records, which only post-process or encode edits can reuse. **Any profile edit re-renders everything** |
| SIMD / GPU | Render stage on CPU SIMD; a GPU could render and sort chunks but still writes to disk |
| Main risk | Temp IO and the serial merge at planet; local loop always pays full render |

### B. Ingest once, bake by Hilbert block (recommended)

**Phase 1, once per release.** Range-read only the needed columns and row groups and decode them once:
- Geometry is projected to u32 Web Mercator, stored as coordinate arrays (SoA, structure of arrays).
- Typed attribute columns use dictionary codes; geodesic area is precomputed.
- Each feature is routed to every quadtree **block** its bbox touches, at block level *p* (≈ z9-z11, set by data density), and sorted in Hilbert order inside each block.
- Very large features (oceans, coastlines, long rivers) also get a per-zoom simplified geometry, stored once (an "LOD cache").

The store is profile-independent: a superset of columns, one file per column. A city store is just the subset of planet blocks that touch its bbox.

**Phase 2, per bake.** Workers take blocks. For each block:
- run the profile over columns;
- render zooms *p*..15, simplifying the whole feature before slicing;
- group by tile in RAM with a radix sort, then post-process, encode and compress;
- emit results through an ordered per-zoom writer.

Zooms below *p* come from the **same kernel at coarser levels**: a z4-ish tier for z4..*p*-1 and a root tier for z0-3. Each tier reads only features whose minzoom falls in its range.

Why output order is free: a block at level *p* covers a contiguous range of tile IDs at every zoom z >= *p*. Blocks committed in level-*p* Hilbert order fill each zoom's ID space in order. Per-zoom spill files are concatenated at the end (one sequential copy of ~100 GB, or a filesystem clone). Directory offsets are computed after the copy.

```
Overture S3 --range reads--> ingest (project, decode, u32, area, block-route, Hilbert sort, LOD for big features)
            --> STORE (per release; mmap; column files; block index)
STORE --blocks in Hilbert order, N workers-->
   tier z>=p : block -> profile -> simplify(whole feature) -> slice/snap/repair -> RAM radix by tile
             -> post-process -> encode -> (gzip) -> ordered commit -> per-zoom spill
   tier z4..p-1 and root z0-3 : same kernel, coarser blocks, minzoom-filtered input
per-zoom spills --concat--> tile data; directories from (tile id, offset, len, run) -> PMTiles
```

| Aspect | B |
|---|---|
| City to planet | Identical: bake the blocks that intersect the coverage. Planet = all blocks, and can be sharded across machines by Hilbert range with no change of algorithm |
| Memory | One block working set per worker (dense z9 block ~1-2 GB [R]); the store is page-cached mmap; the directory holds ~24 B per non-run entry. Dense blocks stream sub-blocks in Hilbert order |
| Cache / invalidation | Store: invalidated by a new release or an ingest-code change; a new column costs one column file. LOD cache: keyed by simplification parameters. Profile edit: re-bakes blocks; with per-layer caching (§3 #6) only the edited layers re-render and other layers' encoded bytes are reused |
| SIMD / GPU | SIMD: projection, bbox to tile range, Hilbert IDs, snapping, small-polygon validity, delta/zigzag, hashing. GPU: a block is a natural device-resident batch for snap + simplify + bin + clip + sort (05's chain), with one readback per block |
| Ocean | Quadtree **fill elision**: a block or sub-quadrant covered only by one fill polygon becomes one run-length directory entry per zoom. Work is O(coastline), not O(ocean area) |
| Main risk | Features that straddle blocks: seams depend on every block computing identical whole-feature simplification, or reading it from the LOD cache. Also tier boundaries, and the fact that B's planet advantage over A' is reasoned, not measured |

### C. Tile-pull: a tile function over a spatial index

`tile(z,x,y)` queries the store for features whose zoom range and buffered bbox hit the tile, then renders, encodes and returns. A planet bake enumerates every tile in Hilbert order, with memoised simplification; the local loop calls it only for tiles the viewer requests.

```
viewer / enumerator --(z,x,y)--> index lookup (block, minzoom) -> per-tile render -> encode -> (archive | HTTP)
```

| Aspect | C |
|---|---|
| City to planet | Same code; ideal for the loop (work ∝ tiles viewed) |
| Memory | Per tile, plus memo caches |
| Cache / invalidation | Natural per-tile cache; perfect incrementality |
| SIMD / GPU | Batches too small for a GPU |
| Main risk | At planet, every feature is re-fetched and re-sliced per tile it touches, and low-zoom tiles pull huge candidate sets. Without B's block memoisation it does far more work. **B with block size → 1 tile is C**; B's viewport-first scheduler (§3 #7) captures C's loop benefit without this cost |

**Preference: B.** It is the only one that uses all four fixed facts at once: spatially partitioned input (cheap block routing), one known profile (feature-local, static layer set, known max buffer), known archive order (Hilbert contiguity), and a persistent intermediate. It removes the product sort, the ocean records and repeated decoding, and it keeps one code path for city and planet.

## 3. Ranked optimizations and structural choices

Payoff is a multiplier on that stage, or on the whole job where noted. "Local" means the edit-bake-view latency on the M4.

| # | Choice | Stage | Planet payoff | Local payoff | Cost / risk | Depends on | Evidence |
|---|---|---|---|---|---|---|---|
| 1 | **Persistent ingest store** (decode once, projected columns, u32 coords, precomputed area, dictionary codes) | ingest | ~1.2x alone; enables 2, 3, 6, 7 | 1.3-3x on warm runs (removes Parquet/WKB/nested decode and staging) | Medium; stale-cache risk, so key it by release + schema version + ingest version | none | [R]; Planetiler built reuse-featuredb for the same reason [M] |
| 2 | **Data-driven, hot-reloaded profile** (class maps, zoom/area thresholds, attribute rules as hot-reloaded data, with Rust escape hatches) | profile | none | **Large**: removes the compile+link step from most edits (seconds to tens of seconds) | Medium; expressiveness risk. Not a general engine like Planetiler's custommap; only our rule shapes | none | [R]; rebuild time not measured (M8) |
| 3 | **Block decomposition with Hilbert-contiguous ordered output** (no external sort of tile-features) | grouping, write | 1.5-3x wall, ~10x less temp disk | ~1x (fits in RAM anyway); the same path enables 7 | High; it is the core | 1 | Hilbert property [R], to verify with a 20-line test; sort cost [M] 02 §6 |
| 4 | **Small-feature fast path**: single-tile polygons/lines skip the slicer; snap, brute-force validity, orient, encode | render | 2-5x on building render, plausibly the largest planet stage | Same ratio on render | Low-medium; must fall back to the full ladder on any doubt | integer coords | [R]; 25.4 M fix fallbacks [M] |
| 5 | **Quadtree fill elision** (pure-fill quadrants become run entries) | render, write | Removes ~10^9 trivial records, encodes and hashes (~5-15 % of the job) | ~0 inland; small on coasts | Low-medium; the edge-free test must include the buffer (#546) | 3 | [R]; 275.5 M tiles in OSM planet at z14 [M] |
| 6 | **Per-layer encoded-bytes cache**: a tile is the concatenation of per-layer blobs (MVT `repeated Layer` permits it); re-encode only edited layers | encode | none | 3-20x for edits that avoid buildings and roads | Medium; invalidation keyed by layer-rule hash; gzip must re-run per tile (or be off, see 8) | 1, 2 | [R]; MVT spec [P]; MLT layer independence [P 04 §3b], concatenation [I] |
| 7 | **Viewport-first scheduling into a live viewer** (dev server serves tiles as blocks finish) | scheduling | none | Perceived latency ≈ one block (sub-second), independent of coverage size | Medium; a small dev server | 3 | [R] |
| 8 | **No tile compression in the loop**; libdeflate for releases | compress | libdeflate ~2x faster than zlib-class gzip (small share) | 10-30 % of bake | Trivial; PMTiles allows `none` | none | [P] 05 §10, [R] share |
| 9 | **Ingest straight from S3 range reads**, dropping the DuckDB extract stage | ingest | Removes one full extract write+read (Europe staging took 22 min) | Cold start only | Medium; HTTP dependency weight (object_store pulls 157 crates; a plain range GET is lighter) | 1 | [M] 01 §6, 03 §8 |
| 10 | **Merge policy**: limit buffer-union merges to the zooms where they change pixels; replace buffer-union with same-attribute union where equivalent | post-process | Unknown, potentially 1.2-2x | Unknown | Low code, but changes visuals, so needs owner approval | M3 | [R]; building merge was 28 % of Planetiler planet CPU [M] |
| 11 | **Drop unstyled attributes, prune merge keys** (`name:en`, `subclass`, ...) | profile, post | Smaller tiles, more line merging (~5-15 % tile bytes, guess) | Same | Trivial code; owner decision (06 Q2/Q4) | none | [R] |
| 12 | **LOD cache for very large features** (per-zoom simplified geometry, plus block-clipped pieces with margin) | render | Avoids repeating megavertex simplification per block and per zoom | Small (few such features per city) | Medium; must equal what a block would compute | 1, 3 | [R]; 224k-vertex polygon in the Paris pull [M] |
| 13 | **Integer coordinates end to end** (u32 world, i32/i16 tile-local, exact i64 intersections) | all geometry | Enables determinism, SIMD, GPU parity; ~1.1-1.3x by itself | Same | Low if decided now, costly later | none | [R] 05 §3 |
| 14 | **Profile evaluated per dictionary value**, not per row (class/subtype codes become lookup tables) | profile | Small (profile is cheap next to geometry) | Small | Low | 1 | [R] |
| 15 | **SIMD kernels** (projection, Hilbert, snap, delta/zigzag, varint, hashing) | various | 1.2-2x on those kernels, ~10-20 % of the whole job | Same | Low-medium; mostly portable `std::simd`/`wide` | 13 | [R] |
| 16 | **GPU chain per block** (snap + simplify + bin + clip + radix sort on device) | render, grouping | Maybe 2-5x on that chain, **only on a GPU production host**; nothing on CPU-only cloud | **None expected** (city bake is seconds on CPU) | High; dual CPU/GPU implementation, parity tests, wgpu limits | 3, 13, E0 result | [P] sort numbers 05 §8, [R] |
| 17 | **Multi-machine planet** by Hilbert ranges | all | Elastic wall time | none | Medium; only after single-node numbers exist | 3 | [R] |

### Attractive ideas that probably will not show up

| Idea | Why not | What would change it |
|---|---|---|
| GPU for the local loop | City bake from cache is seconds on 10 cores; the M4 GPU shares the same 120 GB/s bus | E0 showing render >40 % of a >5 s warm bake (05 kill rule) |
| GPU Parquet/zstd decode, GPU encode, GPU gzip | No Metal/wgpu implementation; runs once per release (decode) or is cheap and serial per tile (encode) | A CUDA-only production host plus willingness to take on libcudf/nvCOMP (against the supply-chain motive) |
| Standalone GPU sort on M4 | 2-5x on a kernel that B removes or shrinks to RAM-sized blocks | Architecture A on a discrete GPU |
| Owning Parquet or zstd **for speed** | arrow-rs is already fast; owning it is a supply-chain argument, not a performance one | None for speed |
| SIMD WKB decode / projection | Runs once per release inside ingest | No store (architecture A without caching) |
| MLT as a bake speed-up | Encoding is ~15 % slower; tiles 5-10 % smaller; the gain is client decode (2-4x) [P] | Valued as a client and bandwidth win, which is a product decision |
| MLT pre-tessellation | Tiles +22-36 % larger; renderer use unverified [P] | Proof that MapLibre consumes stored triangles with a measured frame-time win |
| Brotli/zstd tiles | MapLibre Native PMTiles reader throws on them [P]; ~10 % size gain | A Native patch we are willing to carry |
| Tuning the external sort | B removes it; in A it is ~6 % of Planetiler CPU [M] | Choosing A |
| Month-to-month incremental rebakes | Base IDs churned 100 % in 2026-09 [P]; diff machinery for a monthly job | M9 showing most blocks unchanged after projection |
| Hand-SIMD protobuf/varints | Encode is a small share | Profiling showing otherwise |
| Reusing coarser simplification from the zoom above | Helps only megavertex features; the LOD cache (#12) covers them | n/a |

## 4. Data representation

Goal: decode once, keep later stages cache- and SIMD-friendly, and let a GPU stage take buffers without reshaping. Options, not a schema.

**On disk (the store).**

| Choice | Options | Trade-off |
|---|---|---|
| Container | (a) Arrow IPC / Feather, GeoArrow-native layout; (b) custom mmap SoA with our own block index | (a) is inspectable with DuckDB/pyarrow and handles nested types, at the cost of the arrow-ipc dependency and less control over packing. (b) is the fastest and smallest, but we own the tooling and versioning. **A middle path:** Arrow IPC per block segment plus our own block index file |
| Partitioning | By quadtree block at level *p*, Hilbert-sorted inside; one file per column per tier | Column files make unused columns free on the hot path, so "nothing dropped" costs disk, not time. Straddling features are replicated by reference (feature ordinal) rather than by geometry copy |
| Coordinates | u32 world (8 B/vertex) vs **per-feature anchor + i16 offsets with an i32 escape** | i16 covers ~600 m at 9 mm units (almost every building) and halves storage, but needs one SIMD prefix step. Raw u32 is zero-decode and GPU-direct. Interleaved xy suits per-segment geometry work; split x[]/y[] suits bbox/projection SIMD. Choose interleaved for geometry |
| Topology | GeoArrow-style nested offsets: feature -> part -> ring -> vertex, the same for all geometry types | Uniform kernels; GPU takes offset arrays directly |
| Attributes | Enum codes (u8/u16) for class/subtype/flags; a per-release string table for names (cleaned at ingest); typed numeric columns; segment `between`-scoped flags flattened into per-range rows or bitsets | Profile rules become table lookups. Raw `names.common`, `sources` and ids are kept as cold columns (ids as 16-byte binary) |
| Compression | none vs LZ4 per column chunk vs zstd | none: mmap and GPU-direct, ~2-3x larger. LZ4: GB/s decode, still cheap. Decide from M1's store size; one per-chunk codec flag, not two modes |
| Derived, release-scoped | Geodesic area, bbox, vertex count, per-zoom tile range, LOD geometry for large features | Moves per-feature work out of every bake |

**In memory (inside a block bake).**
- Tile-feature = a sortable u64 key `(zoom, Hilbert id, layer, sort key)` + u32 feature ordinal + an offset into a per-worker arena holding tile-local integer geometry. The ordinal comes from the ingest order, so tie-breaks are deterministic.
- Radix-sort keys with indices; never move geometry. Encoders read arenas directly (no object graph, no msgpack round trip).
- Keep lines at extra precision until line merge finishes (G7). Polygons snap to the 1/16 px grid before validity checks.
- An MLT encoder wants columns per layer per tile. The same arena plus sorted index can feed either MVT or MLT, so do not build an MVT-shaped tile model first (Planetiler converts MVT to MLT, 07 §6).

## 5. Correctness constraints

| Constraint | What must hold | Threatened by | Guard |
|---|---|---|---|
| Tile seams | A feature's geometry at zoom z is identical on both sides of every tile edge | Simplifying after clipping; block-local simplification of straddling features; LOD cache drift; nested clips (block margin, then tile) moving buffer-edge vertices | Simplify the whole feature in world coordinates before slicing; the LOD cache is computed by the same function; block margin >= max buffer at zoom *p*; exact integer intersection rule; seam test corpus |
| Shared edges between features | Adjacent polygons (landuse/landcover/water) and connecting roads do not visibly gap | Any per-feature simplification (#324); merge-then-simplify ordering (#1633) | Endpoints are fixed by DP; tolerance 0.1 px keeps drift sub-pixel; topology-aware simplification only if the owner requires it (06 Q5) |
| Zoom consistency | A feature does not flicker or jump between adjacent zooms | Changing simplifiers per zoom; using a progressive simplification for some features but not others | One simplifier, tolerance a pure function of zoom |
| Polygon validity and render safety | Valid, correctly wound output that MapLibre earcut renders | Small-feature fast path (#4); fill elision; GPU snapping | Fast path only when a brute-force check proves validity, otherwise the full ladder; "drop and count" last resort; render tests on GL JS and Native |
| Filled tiles | No missing islands, no wrongly filled tiles | Fill elision without buffer-aware edge tests (#546) | Quadrant is fill only if no edge enters quadrant + buffer; island corpus |
| Determinism | Same inputs, same bytes | Thread scheduling, hash-map iteration, float atomics, GPU FMA contraction, cache reuse | Ordered commit by Hilbert; ordinal tie-breaks; insertion-ordered key/value tables; integer GPU math; **clean bake reproduces the cached bake byte-for-byte** (CI check) |
| Dedupe | Shared offsets only for identical bytes | 64-bit hash without equality check | Compare bytes on hash match |
| Feature-locality | The profile's per-feature output depends only on that feature | Future global logic (world-wide dissolve, cross-tile label ranking) | Express such logic as release-scoped precompute passes, never inside the block bake |
| Ranges and wrap | Keys valid to z16; antimeridian and pole handling defined | Key packing chosen for z15 only (#1541); planet data at ±180 (#1588) | Size keys for z16 now; decide wrap policy before the planet bake |

## 6. What to measure first (priority order)

1. **M0 - Mine what already exists (hours).** Run `pmtiles show` on the Turkey/Paris archives to get addressed tiles vs entries vs contents (the fill and dedupe share). Parse `.layerstats.tsv.gz` and `.tally.tsv` for tile-features per layer per zoom and tile-size distributions. This settles the record counts and the fill payoff (#3, #5) at country scale.
2. **M1 - Planet census from a 1-2 % random row-group sample (a day).** Run a counting-only version of our profile and extrapolate: tile-features per zoom and layer, vertex distributions, the share of single-tile features, the large-feature list, projected store size, densest-block load at z9-z11. This sizes temp disk for A, block memory and level *p* for B, and #4's coverage.
3. **M2 - Planetiler on the same extracts on the M4 (hours).** Record wall time, peak RSS and per-phase log times for Paris and Turkey, with merges on and off (M3). This is the baseline to beat, and it measures merge cost (#10).
4. **M4 - E0 CPU baseline in Rust on Paris/Turkey (3-5 days, 05).** Per-stage wall time from a warm store: profile, simplify, slice, snap/fix (with fallback counts), merge, encode, gzip, write. Decides the GPU question with 05's kill rule, and how much #4 and #8 matter.
5. **M7/M8 - Loop anatomy (hours).** From git history, classify recent edits as style-only, profile tables, or profile logic, and by layer. Time an incremental cargo rebuild for a profile-only change. Settles #2, #6 and #7.
6. **Hilbert contiguity check (an hour).** Confirm with the PMTiles ID function that every level-*p* block is one contiguous ID run per zoom, and that runs follow level-*p* Hilbert order. B rests on this.
7. **M5 - Large features at planet (a day).** Oceans, coastlines, countries, antimeridian splitting in Overture. Sizes the LOD cache and the seam risk.
8. **M6 - MLT vs MVT on our tiles (hours, optional now).** Size and encode time via the `mlt` CLI on sampled tiles.
9. **M9 - Release-to-release block stability (optional).** Fraction of blocks byte-identical after projection between two releases; only if planet cost matters.
10. **E1/E2 GPU spikes**, only if M4 shows render >= 40 % and production may have GPUs.

## 7. Questions only the owner can answer (priority order)

1. What is the production bake hardware (CPU-only cloud, Apple Silicon, NVIDIA), and the planet budget in wall time and/or cost per bake?
2. What save-to-view latency do you want in the design loop, and is a live viewer fed directly by the baker (archive written only for releases) acceptable?
3. Must output match today's Planetiler tiles exactly, or is "same layers, attributes and visual result" enough, leaving us free to change simplification, repair and merge details?
4. In the design loop, which edits are most common: style JSON only, profile thresholds and class maps, or profile logic?
5. May unstyled attributes be dropped and merge keys pruned (06 Q2/Q4)?
6. May release archives come from cached or incremental bakes, or must every release be a clean bake (with cached bakes allowed only in dev)?
7. Is a persistent planet store between runs (estimated hundreds of GB on disk or object storage) acceptable, and may dev Macs pull store blocks from the cloud instead of reading Parquet?
8. Is MLT output planned within a year (are deployed clients at least GL JS 5.12 / Android 12.1 / iOS 6.20)?
9. Is maxzoom permanently 15 at 256 px nominal, or must keys and blocks allow z16 / 512 px?
10. Is plain per-feature simplification acceptable for shared polygon edges (06 Q5), or do you require topology-aware handling?
