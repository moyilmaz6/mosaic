# Planetiler: how source data becomes a tile archive

Evidence only, no architecture recommendations. Source: shallow clone of `onthegomap/planetiler` at commit `588d54f` (2026-11-14, Java 25, "0.10.x" line). Repo root: <https://github.com/onthegomap/planetiler>.

Legend: **[V]** verified by reading source or logs in the clone; **[I]** inferred from reading, not confirmed by running; **[W]** from GitHub issues/web. Nothing was built or run. Paths below are relative to `planetiler-core/src/main/java/com/onthegomap/planetiler/` unless stated.

---

## 0. One-paragraph model

Three phases ([ARCHITECTURE.md](https://github.com/onthegomap/planetiler/blob/main/ARCHITECTURE.md)) **[V]**:

1. **Read + render**: for every source feature, a user "profile" (Java callback) decides which output layers/zooms/attributes it becomes. For each zoom the geometry is scaled, simplified, sliced into every tile it touches, snapped to the 4096 grid, encoded, and appended to a disk file as `(64-bit sort key, msgpack value)`.
2. **Sort**: external merge sort of those records by key (tile, layer, sort order).
3. **Emit**: iterate sorted records, group per tile, run profile post-processing (merging, filtering), encode MVT, gzip, dedupe identical tiles, append to MBTiles/PMTiles.

The design bet: *spatial indexing is replaced by a global sort*. Nothing ever asks "which features are in tile X"; features are emitted once per tile they touch, and sorting puts them next to each other.

---

## 1. Pipeline stages

Timings are from the planet log `planet-logs/v0.10.1-planet-h4d-standard-192-with-building-merge.txt` (OSM planet, 192 vCPU, 720 GB, tmpfs temp disk, total 19m25s, 38 CPU-hours) **[V]**. These are OSM numbers; Overture has no published equivalent in the repo.

| # | Stage | Purpose | Core algorithm / data structure | Bound by | Parallelism |
|---|---|---|---|---|---|
| 0 | Config, download, bounds | Resolve inputs, tile extents, STAC lookup for Overture | `OvertureStac` walks the STAC catalog and keeps items whose bbox intersects `--bounds` [V `util/OvertureStac.java`] | IO (network) | Async downloads, chunked HTTP |
| 1 | Source read (per source) | Produce `SourceFeature`s (tags + lat/lon geometry) | Reader specific (OSM two-pass, Parquet row groups, shapefile, NE sqlite) | IO + decode; OSM pass 2 is CPU (geometry building) | 1 reader thread (or block fetcher) feeding N process threads (`WorkerPipeline`, default 1/core) |
| 2 | Profile `processFeature` | Decide layers, zoom ranges, attributes, min size, simplify params | User Java code populating a `FeatureCollector` [V `FeatureCollector.java`] | CPU (profile-dependent) | Per-feature, embarrassingly parallel |
| 3 | `FeatureRenderer` | Per zoom: scale, simplify, slice into tiles, snap, fix, encode | See section 3 | **CPU** (the dominant cost; polygon snap/fix is called out as "very expensive" in ARCHITECTURE.md) | Same worker threads as 2 |
| 4 | Feature write | Append `(key, value)` to chunk files | `FeatureGroup.newRenderedFeatureEncoder` builds the key + msgpack value; `ExternalMergeSort.add` appends | IO (disk write) | Writer threads (`--write-threads`), per-thread chunk writers |
| 5 | Sort | Sort each chunk by key | Chunks sized to `min(2 GB, maxHeap/3)`, loaded into RAM, sorted, written back [V `collection/ExternalMergeSort.java`] | CPU + disk IO; planet log: `read:1065s write:528s sort:2113s` summed thread time, 1m51s wall | Parallel per chunk, capped by RAM and `sort_max_readers/writers` |
| 6 | Merge-read + group | k-way merge across sorted chunks, group by tile | Priority queue of per-chunk iterators; `FeatureGroup.TileFeatures` | CPU (single thread) + IO; planet log shows the merge thread at 64% busy and the *write* thread mostly waiting | 1 reader thread (the log shows `read 2x`, `merge 1x`) |
| 7 | Tile post-process + encode | Per-tile profile hooks, MVT encode, gzip | `VectorTile`, protobuf, `Deflater` level 1 | CPU | ~1 thread/core on batches of tiles (see 4) |
| 8 | Archive write | Append tiles in order, build directory | Single writer thread; PMTiles dedupes by hash and run-length entries | IO (1 thread, 14% busy in planet log) | Single-threaded by design (needs order) |

Per-zoom planet wall time (same log, **[V]**): z0-z12 total about 2 minutes; **z13: 3m50s (10h42m CPU)** because of building merging; z14: 2m58s. Zooms are processed in order in the writer because the archive is tile-ordered.

---

## 2. Parquet / GeoParquet (Overture) read path vs. OSM path

### 2.1 Parquet path **[V]** (`reader/parquet/*`, `util/OvertureStac.java`, `Planetiler.addOvertureSource`)

1. **Discover files.** `OvertureStac.getParquetUrls(theme, type, bounds)`: catalog.json, then latest release, theme, type collection, then per-item bbox test. Downloads go to `.../theme=<t>/type=<t>/*.parquet` (hive-style). A `ParquetReader` is built with `id = fields.get("id")`, `layer = fields.get("type")`, `hivePartitioning = true`.
2. **Open footers.** Each file: check `PAR1` magic, read the footer (remote files prefetch the last 1 MiB to save round trips), parse GeoParquet metadata from the file's key-value metadata (`GeoParquetMetadata`).
3. **Spatial pruning, no spatial index.** Two levels:
   - file level: GeoParquet `bbox` vs requested bounds;
   - row-group level: uses the `covering` bbox columns (`bbox.xmin/xmax/ymin/ymax`, Overture's struct) statistics. Planetiler computes the envelope of a row group from the min/max statistics itself, because parquet-java ignores float stats unless NaN counts are recorded, which Overture omits (comment in `ParquetInputFile.mayIntersect`).
   - row level: a pushed-down `FilterPredicate` on the same covering columns. If no covering columns exist it falls back to decoding every geometry and post-filtering (logs a warning).
4. **Fetch row groups whole.** Per row group the byte span (min column-chunk start to max end) is fetched in one read; for remote files a `RequestPlanner` batches HTTP range requests, with look-ahead bounded by 1/8 of heap. Blocks are processed *in completion order*, not file order.
5. **Decode.** One Parquet row group is one unit of work for a worker thread. `ParquetRecordConverter` materializes each row into a `Map<String,Object>` (nested structs/lists/maps become Java maps; `Struct` wrapper for path access like `names.primary`). The geometry column is left raw (WKB bytes, WKT string, or GeoArrow coordinate lists) and parsed lazily (`GeometryReader`): WKB via JTS `WKBReader`. Geometry type is sniffed from the WKB header to avoid parsing when a profile just wants to filter.
6. **Feature identity.** If the caller provides an id function it is hashed (FNV-1a 64). Otherwise id = hash(file path, row group index, row index).
7. **Skip whole sources early.** `profile.caresAbout(source, layer, extraFields, geometryTypes)` lets a profile skip a file before any row group is read.
8. Reading is column-complete: the row converter materializes **all** columns of the schema, not a projection **[I]** (no column projection code seen in `ParquetInputFile.get()`; it passes the full schema to the record reader).

Dependency note: `blue.strategic.parquet:parquet-floor:2.3` (a slimmed parquet-java without the Hadoop stack) plus `snappy-java`, `lz4-java`, `xz` for codecs **[V pom.xml]**. Overture ships zstd; the benchmark class defaults to `locality.zstd.parquet` [V `planetiler-benchmarks/.../BenchmarkParquetRead.java`]. Which zstd decoder is used was **not** traced **[unverified]**.

Known Parquet bugs: decimal scale negated, so `173.249...` read as `1.73e24` ([#1107](https://github.com/onthegomap/planetiler/issues/1107), open at time of reading **[W]**); STAC-based download stale file / empty bounds crash ([#1542](https://github.com/onthegomap/planetiler/issues/1542), closed **[W]**).

The in-repo Overture example (`planetiler-examples/.../overture/OvertureBasemap.java`, 61 lines) maps only `building` at z13+ with two inherited attributes. There is no maintained full Overture profile in this repo **[V]**.

### 2.2 OSM path (for contrast) **[V]** (ARCHITECTURE.md, `reader/osm/*`)

- Two passes over the `.osm.pbf`. Pass 1: nodes into a location map (`LongLongMap`: sparse array / sorted table / dense array, RAM or mmap), relations of interest recorded. Pass 2: build way geometries from node locations; multipolygon relations reassembled (`OsmMultipolygon`); emit features.
- Planet numbers (v0.10.1 log): pass 1 = 1m, pass 2 = 7m29s of 19m25s total; pass 2 CPU = 19h24m. Pass 2 ways = 13h39m CPU for 1.17 B ways.
- The Parquet path has none of this: geometry arrives complete per row, no node table, no relation assembly, no two-pass. Reading is a one-pass streaming decode.

### 2.3 What differs for the renderer

Both paths hand the renderer a `SourceFeature` with `latLonGeometry()` and `worldGeometry()` (lat/lon projected to world-mercator 0..1 and polygons sorted by area descending [V `ParquetFeature.worldGeometry`]). Everything after that is source-agnostic.

---

## 3. Geometry processing per zoom (`render/FeatureRenderer.java`, `render/TiledGeometry.java`, `geo/*`) **[V]**

### 3.1 Per-feature loop

```
for zoom = maxZoom downto minZoom:                       # high to low
    cheap pre-filter: skip lines whose total length < minSize, skip points if the source polygon/line was too small
    scale world coords (0..1) by 2^zoom                  # AffineTransformation
    simplify in tile-pixel space (unless profile pipeline overrides)
    drop sub-minSize pieces, slice into tiles, snap, fix, encode, emit
```

### 3.2 Projection, precision, extent

- Web Mercator, world normalized to (0,0)-(1,1), scaled by 2^zoom. Latitude clamped near the poles (`GeoUtils.MAX_LAT/MIN_LAT`, a small margin past the square).
- Tile: 256 "pixel" nominal tile; MVT extent **4096** (`VectorTile.EXTENT`), i.e. 16 units per pixel. `GeoUtils.TILE_PRECISION = PrecisionModel(4096/256)` = a grid of 1/16 px.
- Max zoom config: default 14, hard cap 16 (`PlanetilerConfig.MAX_MAXZOOM`). Zoom 16 support is recent and had overflow bugs (see section 9).
- The extent is fixed at 4096; per-zoom configurable extent is an open feature request ([#1286](https://github.com/onthegomap/planetiler/issues/1286) **[W]**).

### 3.3 Simplification (before slicing, in pixel space)

| Aspect | Value | Source |
|---|---|---|
| Default method | Douglas-Peucker, custom copy of JTS's, mutable primitive-array output, **does not collapse small polygons** (area filter does that later) | `geo/DouglasPeuckerSimplifier.java` |
| Alternatives | Visvalingam-Whyatt (`RETAIN_EFFECTIVE_AREAS`), weighted VW with k=0.7; tolerance squared to convert DP distance to VW area | `GeometryPipeline.defaultSimplify` |
| Default tolerance | **0.1 px** below max zoom; **256/4096 = 0.0625 px** (one tile unit) at max zoom | `PlanetilerConfig`, `FeatureCollector` |
| Not topology preserving | Explicit in class docs: "without any attempt to repair geometries that become invalid due to simplification". Shared boundaries between neighbours can drift apart (issue [#324](https://github.com/onthegomap/planetiler/issues/324) **[W]**) | |
| Extra smoothing | Midpoint and Chaikin smoothers exist as optional pipeline steps | `geo/*Smoother.java` |
| Points | Not simplified | `FeatureRenderer.accept` |

### 3.4 Min-size filtering

- `minPixelSize` default **1 px** below max zoom, **1/16 px** at max zoom. Lines: minimum length in pixels. Polygons: minimum **area** = (minSize)^2 px^2, applied per ring (`GeometryCoordinateSequences.extractGroups`, so small holes and small islands drop individually).
- A point derived from a polygon/line is suppressed when the source feature is under the threshold.
- Features are also cut by per-feature zoom range (`minZoom/maxZoom`), so what appears at which zoom is entirely profile-driven.

### 3.5 Clipping and buffers

- Algorithm: stripe clipping derived from **geojson-vt** (ARCHITECTURE.md). `sliceX` splits segments into vertical columns by edge crossings, `sliceY` splits each column into rows. Works on segment lists, not on JTS overlay ops, so no robust boolean geometry is needed for clipping.
- Buffer: default **4 px** (`defaultBufferPixels = 4`) beyond each tile edge, per-layer/zoom overridable. Points use a separate buffer and an optional global `--max-point-buffer`.
- `neighborBuffer = buffer + eps` is used to decide which neighbour tiles an edge touches.
- Antimeridian: the slicer returns `LEFT/RIGHT` to indicate more content past +-180 and is re-run with `xOffset = +-2^z`. Open bug: geometry wholly beyond the antimeridian is dropped (**[#1588](https://github.com/onthegomap/planetiler/issues/1588) [W]**).
- Output of slicing is per-tile lists of coordinate sequences; they are then reassembled into JTS Polygon/MultiPolygon/LineString objects (`GeometryCoordinateSequences`).

### 3.6 Polygon validity and snapping (the expensive part)

`GeoUtils.snapAndFixPolygon` **[V]**:

1. Round each ring pointwise to the 1/16 px grid (custom `PointwiseRounder`, drops consecutive duplicates, rejects rings < 4 points).
2. If the result `isValid()`: only fix ring orientation, done (fast path).
3. Else if the input was invalid: `buffer(0)`.
4. Then `GeometryPrecisionReducer.reduce(geom, precision)` (JTS snap-rounding based).
5. On exceptions: `GeometryFixer.fix`, retry; then `buffer(+g/2).buffer(-g/2)`, retry; else drop the feature in that tile with a `snap_third_time_failed` data error.
6. Final: `geom.reverse()` because MVT has Y down and wants the opposite winding.

Planet log, **[V]**: `render_snap_fix_input` = **25,374,712** events, i.e. the fallback path ran 25 M times; `snap_fix_input2/3` were 2 and 1. The fast path is not always enough; the JTS fallback is the bulk of polygon CPU cost per ARCHITECTURE.md.

Before slicing, if `sliceIntoTiles` throws a `GeometryException`, the whole geometry gets `buffer(0)` and one retry (`FeatureRenderer.renderLineOrPolygon`).

### 3.7 Filled-tile optimization

- Geometry edges inside a column are only *produced* for tiles an edge crosses. Tiles fully inside a polygon get no geometry; instead `sliceY` tracks them in an `IntRangeSet` per X column (`filledRanges`) and skips over runs of tiles, remembering skipped ranges in case a later edge intersects them.
- `FeatureRenderer.emitFilledTiles` then emits **one shared `VectorTile.Feature`** (a rectangle `-buffer..4096+buffer`, `VectorTile.encodeFill`) for each filled tile, and the encoder reuses the previous encoding when the feature object is the same (ocean case).
- At write time `VectorTile.containsOnlyFillsOrEdges()` is the heuristic used to decide whether hashing the tile bytes for dedupe is worth the CPU (see 5.4). `--skip-filled-tiles` omits them (default false; [#1292](https://github.com/onthegomap/planetiler/issues/1292) reported it not working, closed **[W]**).

### 3.8 Lines

- Lines are stored in the intermediate file with extra precision: `scale = min(31-14, max(maxzoom,14) - zoom)` (extra bits; "need 14 bits ... 4096*2 buffer*2 zigzag"). Reason: rounding to the final grid early would create artificial endpoint coincidences that confuse merge post-processing. They are **unscaled** in `FeatureGroup` after line merging and before MVT encoding **[V]**.
- Merging (`FeatureMerge.mergeLineStrings`, `util/LoopLineMerger`): group by identical attributes, snap to grid, split at midpoint intersections, remove short loops (`loopMinLength`) and stub "hairs" (`stubMinLength`), simplify without moving shared nodes, de-duplicate edges, connect straightest pairs at 3+ way nodes, drop under `minLength`. Older path uses JTS `LineMerger`. Both are profile opt-ins, run at tile-emit time, per tile.

### 3.9 Polygon merging (post-process, per tile, opt-in)

- `FeatureMerge.mergeMultiPolygon`: just collect same-attribute polygons into one multipolygon.
- `mergeOverlappingPolygons(minArea)`: JTS union of same-attribute polygons, drop small rings.
- `mergeNearbyPolygons(minArea, minHoleArea, minDist, buffer)`: group by proximity (`groupPolygonsByProximity`), `buffer(+b)` union then `buffer(-b)` to close near-touching gaps; guarded by data-error counters `buffer_union_unbuffer_too_small`.
- Cost: z13 building merge adds ~**10h42m CPU** to the planet run (z13 row in log) and is documented as "about 14 CPU hours", disableable (`PLANET.md`). Open issue to evaluate Clipper2 for these ops ([#439](https://github.com/onthegomap/planetiler/issues/439) **[W]**).

### 3.10 Label / representative points

All via JTS, in `FeatureCollector`/`GeoUtils` **[V by grep, algorithms [I]]**: `centroid`, `centroidIfConvex`, `pointOnSurface`, `innermostPoint(tolerance)` (maximum inscribed circle; tolerance as fraction of sqrt(area), default 10%, doc warns small tolerances get expensive), `lineMidpoint`/`lineCenter`-style helpers.
- Point density control: **label grid** (`GeoUtils.labelGridId`): each point gets a `(group id, limit)`; at tile-emit time `TileFeatures.add` counts per group per layer and drops features over `limit`. This is the only density/culling mechanism in the core; a general "max feature count by density" feature is an open request ([#993](https://github.com/onthegomap/planetiler/issues/993) **[W]**).

### 3.11 Cost drivers inside the renderer **[I]**

Geometry is converted JTS-object to coordinate sequences (`GeometryCoordinateSequences`) and back per tile; JTS object churn is mitigated by `MutableCoordinateSequence` backed by primitive arrays, a tell that allocation was a measured problem.

---

## 4. Feature-to-tile grouping (`collection/FeatureGroup.java`, `ExternalMergeSort.java`) **[V]**

### 4.1 Record format

Each emitted (feature, tile) pair is one `SortableFeature(long key, byte[] value)`.

**Key, 64 bits** (`FeatureGroup.encodeKey`):

```
| tile id: 33 bits | layer id: 8 bits | sort key: 22 bits (signed, offset-binary) | hasGroup: 1 bit |
```

- tile id: `TileOrder` encoding of (z, x, y). Two orders exist: `TMS` (z, then x, y row order) and `HILBERT` (PMTiles' native order); chosen by the archive writer.
- sort key: profile-supplied ordering within a layer (-2^21..2^21-1). Range-checked by `assert` only, [#398](https://github.com/onthegomap/planetiler/issues/398) **[W]**.
- layer id: layer name interned to one byte via `CommonStringEncoder.AsByte`, **max ~250 layers**.

**Value**: MessagePack: `[group, limit]?`, feature id, `geomType | scale<<3` byte, attribute map (key interned to int through a global `CommonStringEncoder`, values as msgpack), then the MVT geometry **command array as ints**. So geometry is already MVT-command-encoded (zigzag deltas) at write time; not re-projected later.

Attribute keys/strings are interned via global in-memory dictionaries (value dictionary capped at 100,000 entries per `CommonStringEncoder(100_000)`).

### 4.2 Sort and merge

- Writes append to a chunk file until `chunkSizeLimit = min(2 GB, maxHeap/3)`; chunks are then sorted in RAM (array of key + byte[]; per-item RAM estimated at ~64 B + payload) and rewritten sorted.
- Workers for sorting are bounded by `min(cores, (heap/3)/chunkSize)`. Optional mmap IO (default on) or buffered IO with optional compression (`compress_temp`; incompatible with mmap).
- Read side: **k-way merge with a min-heap** over per-chunk iterators (`LongMinHeap`). Tile boundary detection is just "key's high 33 bits changed".
- One writer reading, one merge thread, then batches for encode workers (see 5). Chunks are merged lazily; no second full pass writing a merged file.
- Reuse: `--reuse-featuredb` saves a manifest + string encoder tables so post-processing logic can be iterated without re-rendering (design-loop relevant) **[V]**.

### 4.3 Memory/disk model

- Temp disk is large: planet needs ~305 GB for features (192 GB in the older v0.1 run) plus archive; the tool warns when requested > available (log: "305G ... for temporary feature storage", "152G used for archive output") **[V]**. PLANET.md: needs "at least 10x as much disk space and at least 0.5x as much RAM as the planet.osm.pbf".
- Feature count planet: **3.82 billion** tile-features into **275.5 M tiles**, avg ~14 features per tile record **[V log]**.
- Small-memory runs work but slow: 8 CPU/16 GB ~3h35m; 2 CPU/8 GB 18h18m for planet (README benchmarks table) **[V]**.

---

## 5. Tile encoding, compression, dedupe, archive writers

### 5.1 Tile assembly (`FeatureGroup.TileFeatures.getVectorTile`)

1. Decode each entry (msgpack back to `VectorTile.Feature`).
2. Stable-order ties by attribute-key sets (determinism fix, `orderTiesByAttributeKeys`).
3. Group by layer in sorted-key order into a `TreeMap<layer, features>`.
4. `profile.postProcessTileFeatures` (cross-layer), then `postProcessLayerFeatures` per layer (this is where merging/filtering/clipping live). Failures are logged and the feature set kept, not fatal, except `Error`s.
5. Unscale lines, drop points beyond max point buffer.

### 5.2 MVT specifics (`VectorTile.java`)

- Protobuf via `protobuf-java` generated classes (`vector_tile.proto`); a copy of `java-vector-tile` code (header says copied from another project) **[V]**.
- Geometry: command integers `(id | count<<3)` with MoveTo/LineTo/ClosePath, zigzag deltas, **extent 4096**; `CommandEncoder` writes into int arrays; decoding also exists (used for merging/post-processing and tests). Feature-level geometry is validated for edge/fill detection (`isFillOrEdge`).
- Per-layer dictionaries: `keys` and `values` are `LinkedHashMap` (insertion-order index), each tag pair is `(keyIdx, valueIdx)`. Values typed: string, int/sint/uint, float, double, bool. Null attribute values are skipped.
- Feature ids optional (`--exclude-ids`). Layer extent is asserted 4096 on decode.
- Layers emitted alphabetically (TreeMap).
- No limit logic on number of features per tile in the core. Tile size is only **warned** at `--tile-warning-size-mb` (default 1 MB) and reported in per-layer size tables.
- Newer: **MLT** (MapLibre Tiles) encoder behind `--tile-format=mlt` using `org.maplibre:mlt` 0.0.10, with FSST/FastPFOR options; PMTiles output with MLT had a MapLibre compatibility bug ([#1491](https://github.com/onthegomap/planetiler/issues/1491) **[W]**).

### 5.3 Compression

- Default gzip (`Deflater.BEST_SPEED`, level 1, `util/FastGzipOutputStream`) for tiles; PMTiles directories use standard gzip. Also `none`. [V]
- Planet sample: avg tile 110k raw / 70k gzipped (traffic-weighted), max 1.4M / 812k.

### 5.4 Tile dedupe

- Cheap pre-check: if a tile's feature list is identical to the previous tile's (same objects) it re-uses encoded bytes (`lastBytes`) rather than re-encoding. [V `TileArchiveWriter.encodeTiles`]
- Hash dedupe: only when the archive says it deduplicates and `tile.likelyToBeDuplicated()` (empty layers, or only fills/edges). Hash = FNV-1a 64 of compressed bytes (`generateContentHash`). **Collision handling is not visible** in the code read; the hash alone gates sharing in PMTiles **[unverified]**.

### 5.5 PMTiles writer (`pmtiles/WriteablePmtiles.java`)

- Spec v3. Header 127 B; tile data region begins at a **16384-byte reserved front section** so header + root directory fit, then tiles appended sequentially in tile-id order; metadata JSON, leaf directories, finalised at the end by writing header+root at the front.
- Dedupe: `LongLongHashMap hashToOffset`; identical content points at the earlier offset; consecutive identical tiles collapse into one directory entry with `runLength++`.
- Directory construction: if all entries fit with gzip into root (<16 KB), single-level; else leaves sized from `max(entries/3500, 4096)` and enlarged x1.2 until the root fits; entries delta-varint encoded (`VarInt`), gzip'd.
- Tile-id ordering must be **Hilbert**; hence `TileOrder.HILBERT` exists. Hilbert ids computed via `util/Hilbert`.
- Needs a seekable file (it writes the header last), single-threaded writer.

### 5.6 MBTiles writer (`mbtiles/Mbtiles.java`)

SQLite via `sqlite-jdbc`; batched multi-row `INSERT` limited to 999 bound parameters; optional "compact" mode splits `tiles_shallow` / `tiles_data` for dedupe. Output in TMS row order. (Not needed for a PMTiles-only baker; listed for completeness.)

### 5.7 Writer pipeline shape (`archive/TileArchiveWriter.java`)

Reader thread batches tiles (a batch closes at **1,000 tiles or 10,000 features**, so a huge tile can be a batch of 1); batches go both to the encoder pool and, in order, to the writer, which waits on each batch's future. Writer thread is single so output order = tile order.

---

## 6. Where the time goes

All from files in the repo **[V]**, unless marked.

### 6.1 Planet, OSM, v0.10.1, 192 vCPU / 720 GB (19m25s wall, 37h59m CPU)

| Stage | Wall | CPU |
|---|---|---|
| water_polygons (shapefile, whole planet even for small areas) | 24 s | 31m |
| osm_pass1 | 1m1s | 1h31m |
| osm_pass2 (nodes 1m13s, ways 4m45s, relations 1m30s) | 7m29s | 19h24m |
| sort | 1m51s | 2h21m |
| archive (merge + encode + write) | 8m13s | 14h10m |
| of which z13 alone (building merge) | 3m50s | 10h42m |

Archive thread utilisation (same log): `merge 1x 64%`, `encode 190x 49%`, `write 1x 14%`: the single merge thread is the closest thing to a serial bottleneck, and encoders are about half idle.

### 6.2 Scaling with cores/RAM (README benchmark table **[V]**)

| Machine | Wall | Notes |
|---|---|---|
| 64 CPU / 128 GB, v0.7.0 | 42 m (29 m without z13 building merge) | |
| 8 CPU / 16 GB, v0.7.0 | 3h35m (no z13 merge) | CPU hours (~20) are *lower* than the big box: parallel overhead is real |
| 2 CPU / 8 GB, v0.7.0 | 18h18m | |
| 192 CPU, v0.10.1 | 19 m | 38 CPU-hours |

CPU-hours rise from ~20 to ~38 between the 8-core and 192-core runs, though versions and data differ (so **[I]** only, not a clean comparison).

### 6.3 Maintainer statements

- ARCHITECTURE.md: polygon snap-and-fix is "very expensive, but necessary since clients like MapLibre GL JS produce rendering artifacts for invalid polygons".
- PLANET.md: building merge at z13 "adds about 14 CPU hours".
- Small extracts: issue [#478](https://github.com/onthegomap/planetiler/issues/478) **[W]**: Andorra took **33 s wall, 1m12s CPU**; of that, water polygons ~12 s and Natural Earth ~11 s because they "deserialize every feature for the whole planet"; OSM read itself 0.4 s + 1 s. That is a startup-cost issue from bundled sources, not a rendering cost.
- Changelog/benchmarks for Parquet read speed: only a micro-benchmark harness (`BenchmarkParquetRead`), no published numbers **[V]**. No Overture end-to-end timing was found in the repo. [Open question.]

### 6.4 Profiles in the repo

`planetiler-benchmarks` has micro benchmarks for line merge, line splitter, simplify, tile coord, varint, pmtiles, mbtiles, OSM reads. Saved VisualVM profiles (`planet-logs/*.nps`) exist but were not opened.

---

## 7. General-purpose machinery vs essential

Classification is an *opinion on the input/output constraint you gave* (Overture GeoParquet in, PMTiles out), not a recommendation.

| Component | Where | Needed given fixed input/output? |
|---|---|---|
| OSM PBF reader, node location maps (`LongLongMap`, sparse/array/sorted table, mmap, madvise), way splitter, `OsmReader`, `OsmMultipolygon`, relation info, Wikidata/Geofabrik/AWS-OSM downloaders, `PolyFileReader`, `LanguageUtils`, `Translations`, `Imposm3Parsers` | `reader/osm/`, `collection/*LongLong*`, `util/` | Not needed. This is the bulk of OSM complexity. Overture already ships assembled polygons, with its own relations resolved. |
| Natural Earth, shapefile (`DbfReader`, `Shp*`), GeoPackage, GeoJSON readers, GeoTools CRS transform | `reader/*`, `gt-main`, `gt-epsg-hsql` | Not needed. Ocean from OSM water polygons is the case where shapefile was needed; Overture has `base/water`, `land`, etc. |
| MBTiles + SQLite JDBC, `Compare`, `Verify`, stream/CSV/JSON/proto archive writers, files (directory) archive | `mbtiles/`, `stream/`, `files/` | Not needed if PMTiles only. |
| YAML profile engine (`planetiler-custommap`), `Expression`, `MultiExpression`, `ForwardingProfile`, schema validator | other modules | Not needed. Replaced by whatever your own fixed schema/styling logic is. |
| Multiple profile support, OpenMapTiles profile, examples | `planetiler-openmaptiles`, `planetiler-examples` | Not needed. |
| Prometheus stats, progress loggers, ANSI colors, log4j | `stats/`, `util/` | Cosmetic. Needed in some form for long runs. |
| `FeatureCollector` API (many zoom/size/attr overrides per feature) | `FeatureCollector.java`, 1000+ lines | The *concept* (per-feature min/max zoom, min size, simplify tolerance, attribute zoom ranges) is the interface to styling; the generality is optional. |
| Downloader, HTTP range file, cached range file, `RequestPlanner` | `reader/remote`, `util/Downloader` | Needed only if reading Overture remotely; local files do not need it. |
| Layer stats, tile weights, top OSM tiles | `util/*Stats*`, `TopOsmTiles` | Diagnostics. |
| MLT encoder | `archive/*Mlt*` | Optional output encoding. |

**Essential regardless of schema** (each is a problem you must solve, not necessarily Planetiler's way):

1. Parquet row-group IO with bbox covering pruning, and WKB/GeoArrow decode.
2. Mercator projection and zoom scaling at 4096 extent.
3. Simplification at each zoom with a pixel tolerance.
4. Clipping/slicing a geometry into all tiles it touches, with buffer, including wrap handling, and "filled tile" handling for large polygons.
5. Polygon repair after snapping to the integer grid (the single most expensive and trap-prone step).
6. Min-size filtering per ring/line.
7. Large-scale grouping of (tile, layer, order) records (an external sort or equivalent) when it does not fit in RAM.
8. Post-grouping per-tile passes (line merge, polygon merge, label density limiting) if the map style depends on them.
9. MVT encoding with key/value dedupe, gzip, tile dedupe, PMTiles Hilbert-ordered directory building.

---

## 8. Runtime dependency list (`planetiler-core/pom.xml`) **[V]**

| Dependency (version) | Work it does | Rust-side equivalent must be owned or sourced |
|---|---|---|
| `org.locationtech.jts:jts-core` | **All geometry**: types, WKB/WKT IO, `buffer`, `union`, `isValid`, `GeometryFixer`, `GeometryPrecisionReducer`, `LineMerger`, `PointOnSurface`/centroid/max-inscribed-circle, coordinate sequences, affine transform, `Orientation`, `GeometryTransformer` | Robust polygon validity, snap rounding, overlay/union/buffer, WKB. Largest gap. (Planetiler itself reimplements simplification, line merging, clipping outside JTS.) |
| `org.geotools:gt-main`, `gt-epsg-hsql` | CRS transforms for shapefile/GeoPackage inputs | Not needed for Overture (already EPSG:4326). |
| `blue.strategic.parquet:parquet-floor` (2.3) + `snappy-java`, `lz4-java`, `xz` | Parquet decode, codecs | Parquet reader with row-group stats, predicate pushdown on struct fields, nested decode, zstd. |
| `com.google.protobuf:protobuf-java` (4.36.2) | MVT protobuf, PMTiles-adjacent stats | MVT encoder. |
| `org.msgpack:msgpack-core` | Intermediate feature value serialization | Any compact record format. |
| `com.carrotsearch:hppc`, `RoaringBitmap` | Primitive hash maps and bitmaps (dedupe map, ranges, counters) | Standard collections. |
| `org.xerial:sqlite-jdbc` | MBTiles, Natural Earth sqlite | Only for MBTiles. |
| `com.github.jnr:jnr-ffi` | `madvise` calls for mmap tuning | Direct syscalls. |
| `guava`, `commons-text`, `icu4j` | Utilities; ICU for transliteration | Not required for geometry. |
| `jackson-*` (core, databind, xml, csv, jdk8, jsr310), `snakeyaml-engine` | Config/JSON/YAML/STAC parsing, TileJSON | JSON for STAC + PMTiles metadata. |
| `prometheus simpleclient*`, `slf4j`, `log4j` | Metrics/logging | Optional. |
| `geopackage` (mil.nga) | GeoPackage reader | Not needed. |
| `org.maplibre:mlt` (0.0.10) | MLT encoding | Only if MLT output wanted. |

The pom also pulls several Maven build plugins (protobuf, os-detector, reproducible-build); no transitive dependency count was made **[V pom, count not done]**.

Planetiler-owned algorithms (not delegated to a library) **[V]**: stripe clipper (`TiledGeometry`), DP/VW simplifiers, `LoopLineMerger`, `IntRangeSet`, external merge sort, Hilbert, PMTiles read/write, MVT command encoding, label-grid, `PolygonIndex`/`PointIndex`.

---

## 9. Correctness traps the maintainers hit

Issue numbers refer to <https://github.com/onthegomap/planetiler/issues/N> **[W]** unless the trap is also visible in code **[V]**.

| Trap | Evidence | Lesson for a reimplementation |
|---|---|---|
| Rounding to the integer grid creates self-intersecting/invalid polygons; naive rounding fails | `snapAndFixPolygon` has a 4-step ladder; planet log shows 25.4 M invocations of the slow path; #511 "Error reducing precision" on a real polygon; #496 | You need a robust snap-and-repair, with an explicit last-resort "drop this feature in this tile" outcome and a counter. |
| Simplification can invalidate polygons or turn an edge into a spike | #496: tolerance 0.5 px + tiny min size produced a polygon whose clipped result filled the whole tile (`POLYGON ((-4 -4, 100.375 -4, 100.5 -3.875 ...` ) | Validate or repair *after* simplify, not before. |
| Clipping + fill logic yields incorrectly *filled* tile | #546 (Dutch island disappearing at z6); the `skipped` segment replay in `sliceY` exists for this class | Filled-tile skipping must replay edges that touch skipped tiles. |
| Seams along tile borders in merged polygons | #1633 thin ocean seam at z6: simplify-then-merge leaves a 1-unit wedge; maintainers considered reordering to merge-then-simplify | Order of simplify vs merge matters; seams show up at tile boundaries. |
| JTS buffer/union dropping holes | #1622: islands lost in `mergeOverlappingPolygons` due to a JTS bug; workaround ideas `union()` or tiny `buffer` | Boolean ops on polygons are a bug source; keep a test corpus of real failures. |
| Shared edges drift apart under simplification | #324 (ramp disconnects from highway; building gaps); mitigation: split OSM ways at shared nodes (#1438) | If features must stay topologically connected (roads, adjacent polygons), simplification per feature breaks it. |
| Simplifier emits degenerate output | #1262 DouglasPeucker emits a length-1 linestring | Reject < 2-point lines after simplify. |
| `simplify_tolerance_at_max_zoom=0` still simplifies | #1092 | Rounding to the grid is itself a simplification. |
| Tile ID overflow at high zoom | #1541: `TiledGeometry.encode()` returned `int`, `65536*x` overflowed at z16; sort key bit range reduced 23 to 22 bits and only `assert`-checked (#398) | Choose key widths with the max zoom in hand; validate ranges at runtime. 33 bits for tile id supports up to z16 only (4^16 = 2^32 + offsets). |
| Antimeridian | #1588 geometry beyond 180 dropped; code replays with +-2^z offsets | Decide up front how data past +-180 is handled. |
| Line merging needs unrounded endpoints | `scale = min(17, max(maxzoom,14)-zoom)` in `FeatureRenderer` and unscale in `FeatureGroup` [V] | Do not snap lines to the final grid before merge. |
| MapLibre rendering of valid-but-odd polygons | #1192 broken polygon was initially thought to be output corruption; root cause was `earcut` in MapLibre | Client triangulation is part of the contract; vector tile validity != render safety. |
| Layer count limit of ~250 | `CommonStringEncoder.AsByte` in `FeatureGroup` [V] | Hard limit baked into the sort key layout. |
| Attribute value dictionary cap | `CommonStringEncoder(100_000)` [V] | Check what happens beyond the cap **[unverified]**. |
| Deterministic output | `orderTiesByAttributeKeys` fixed order for ties [V] | Same-key records from different threads arrive in nondeterministic order unless you tie-break. |
| Parquet decimal scale bug | #1107 (value 173.249 read as 1.73e24) | Test decimal/fixed-len byte array columns on real Overture data. |
| Overture-specific: stale parquet files in the download dir, empty bounds crash | #1542 | Release-switch hygiene matters (files from an older release must not mix in). |
| Parquet NaN stats | Code comment in `ParquetInputFile.mayIntersect` [V] | Bbox statistics from Overture lack NaN counts, so row-group pruning on float stats may be silently disabled in generic readers. |
| Memory-leak / long run reports | #946, #1464 (user reports; causes not investigated here) | Not analysed. |

---

## 10. Open questions this research did not settle

1. **Overture end-to-end cost.** No Overture benchmark exists in the repo; BenchmarkParquetRead only measures decode. How fast Planetiler turns Overture buildings/transportation/etc. into tiles is unknown from the evidence read.
2. **Share of render time spent in JTS fallback** (`buffer(0)`, `GeometryPrecisionReducer`) versus slicing/simplify. The log gives the *count* of fallbacks (25.4 M), not their time. A VisualVM profile (`planet-logs/v0.5.0-planet-c6gd-128gb.nps`) exists but was not opened.
3. **Dedupe hash collisions**: FNV-1a 64 over bytes, with no equality verification seen in the PMTiles writer path read.
4. Whether Parquet reading projects columns (inferred no; not confirmed).
5. Whether tile clipping on very large polygons (e.g. Overture land/water, countries) scales: Planetiler's answer is `IntRangeSet` filled-tile skipping; behaviour on a single 10M-vertex polygon at z14 was not measured.
6. The z13 building-merge cost (10h42m CPU of 38) is the biggest single post-process item in the planet run, specific to the OpenMapTiles profile; Overture building density may be similar but unmeasured.
7. How a GPU would fit: nothing in Planetiler is GPU-shaped; all clipping/simplify/snap runs per-feature on CPU with JTS objects **[V by absence]**. Stages with regular structure (stripe clipping, per-vertex rounding, DP/VW simplification) are the candidates, but the repair step is irregular. **[I]**
