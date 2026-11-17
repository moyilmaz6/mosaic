# 07 - How much of Planetiler is on our path, and what that means for Rust

Legend: **[M]** measured by tool, **[C]** classified by reading imports/callers (judgement), **[E]** estimate.

## 1. Method

- Repo: `onthegomap/planetiler`, shallow clone, commit `588d54f902ca35f34f51095a2c618a76ea310dbe` (2026-11-14). Read only; nothing built or run.
- Tool: `cloc` 2.12, Java only, `src/main` only, `--by-file`. Excludes blank lines, comments, Javadoc, licence headers, tests, benchmarks. Generated protobuf is not in the tree (only `.proto` files). [M]
- Helper scripts: `scratchpad/loc-tools/{pkg,reach,classify}.py`; per-file counts in `loc-tools/core.csv`.
- `planetiler-openmaptiles` is a git submodule and is **not checked out** (empty dir). It is an OpenMapTiles profile, so category (e) anyway. Not counted.
- Classification was done per file. `reach.py` (class-name import graph from Parquet and writer seeds) over-reaches: almost everything is reachable through `Profile`, `TileArchives` and `Planetiler`. So it was only a sanity check, and the table below uses manual per-file calls after checking callers (grep of each hub class). [C]

## 2. Totals by module [M]

| Module | Code lines | Note |
|---|---:|---|
| planetiler-core | 31,809 | 238 files |
| planetiler-custommap | 2,624 | YAML-driven profiles |
| planetiler-examples | 631 | |
| planetiler-fuzz | 138 | |
| planetiler-dist | 92 | |
| **Main total (excl. benchmarks)** | **35,294** | |
| planetiler-benchmarks | 1,143 | excluded by brief |

## 3. planetiler-core per package [M]

| Package | Lines | Files | Package | Lines | Files |
|---|---:|---:|---|---:|---:|
| (root) | 3,383 | 7 | reader/ (top) | 1,389 | 15 |
| util | 6,227 | 59 | reader/parquet | 1,877 | 11 |
| collection | 3,324 | 25 | reader/osm | 2,327 | 16 |
| geo | 2,283 | 19 | reader/shapefile | 976 | 8 |
| archive | 1,383 | 14 | reader/remote | 667 | 5 |
| stats | 1,210 | 9 | reader/geojson | 403 | 5 |
| mbtiles | 970 | 3 | render | 947 | 4 |
| expression | 934 | 5 | worker | 636 | 7 |
| pmtiles | 801 | 3 | stream | 549 | 6 |
| config | 732 | 3 | files | 386 | 4 |
| validator | 351 | 3 | hadoop/parquet stubs, log4j | 54 | 8 |

Mixed or large files (per file) [M]: `VectorTile` 971, `Planetiler` 932, `OsmReader` 767, `Mbtiles` 676, `FeatureCollector` 662, `Downloader` 618, `ExternalMergeSort` 580, `TiledGeometry` 563, `FeatureGroup` 537, `GeoUtils` 537, `Expression` 511, `ParquetRecordConverter` 508, `LoopLineMerger` 493, `FeatureMerge` 482, `Struct` 424, `CompareArchives` 422, `Arguments` 372, `TileArchiveWriter` 369, `TileSizeStats` 368, `PrometheusStats` 293.

## 4. Classification of all 35,294 lines [M for sums of files, C/E for the split]

| Cat | Meaning | Lines | Share |
|---|---|---:|---:|
| a | on our path | 15,123 | 42.9% |
| fn | support code our path needs | 1,874 | 5.3% |
| b | OSM only | 4,278 | 12.1% |
| c | other inputs | 2,152 | 6.1% |
| d | other outputs / archive readers / compare | 2,958 | 8.4% |
| e | generality (custommap, expression, validator, profiles, wikidata, translations, downloads, examples, yaml) | 6,661 | 18.9% |
| fr | support code the path does not need | 2,248 | 6.4% |
| | **Total** | **35,294** | |

**Retained = a + fn = 16,997 lines (48% of main source; 53% of planetiler-core).** [M sums, C/E split]

What is in each cut category (largest items):

| Cat | Contents |
|---|---|
| b 4,278 | `reader/osm` 2,327 (PBF, multipolygon assembly, way splitter, phaser); node-location maps in `collection` 1,314 (`LongLong*`, `AppendStore*`, `Sparse*`); `Geofabrik`, `AwsOsm`, `TopOsmTiles`, `Imposm3Parsers`; OSM parts of `Planetiler` (~130) and `Profile` (~25) |
| c 2,152 | `reader/shapefile` 976, `reader/geojson` 403, `SimpleFeature`/`GeoPackageReader`/`NaturalEarthReader` etc. 543, source adders in `Planetiler` (~190), `Glob` |
| d 2,958 | `mbtiles` 970, `stream` 549 (csv/json/proto), `files` 386, `ReadablePmtiles` 181, `CompareArchives` 422, archive URI/factory 344, output stream wrappers |
| e 6,661 | custommap 2,624, `expression` 934, `util` generality 1,249 (`Wikidata`, `Translations`, `Downloader` 75%, `YAML`, language utils), `validator` 351, `ForwardingProfile` 245, `PointIndex`/`PolygonIndex` 188, examples/fuzz/dist 861, bits of `Planetiler`/`FeatureCollector` |
| fr 2,248 | `PrometheusStats` 293, `TilesetSummaryStatistics` 340, `ResourceUsage`, `TileWeights`, half of `TileSizeStats`/`ProgressLoggers`/`ProcessInfo`, 60% of `Arguments`, rest of `Parse`/`FileUtils` |

Borderline calls to know about [C]:
- `expression/` (934) is cut, but `Profile.caresAbout(Expression.PartialInput)` is used by `ParquetInputFile` to skip files by layer and geometry type. A Rust engine needs only a tiny equivalent (~100-150 lines, not in the retained figure).
- `reader/remote` + `RequestPlanner` + 25% of `Downloader` (889 total) are kept because `ParquetReader` reads Overture from S3 by HTTP range. If we only ever read local files, that block goes away.
- `FeatureMerge` (482) and `LoopLineMerger` (493) are kept because Overture road and building layers will plausibly need merging. They are called by the profile, not the core path.

## 5. Category (a) plus needed (f): the retained table [M sums, C split]

| Group | Java lines | Basis |
|---|---:|---|
| `geo/` (GeoUtils, simplifiers, smoothers, TileCoord, WithGeometry...) | 2,095 | all of `geo/` minus the two index classes |
| `collection/` (ExternalMergeSort, FeatureGroup, LongMerger, heaps, FeatureSort) | 2,010 | node maps cut |
| `reader/parquet` (record converter, GeoParquet metadata, input file, reader) | 1,877 | all |
| `archive/` (writer, encoders, metadata, formats) | 1,038 | |
| `VectorTile` (MVT encode, geometry codec, tile model) | 971 | the tile model is also the input to the MLT encoder |
| `render/` (TiledGeometry, FeatureRenderer: own clip/slice, no JTS overlay) | 947 | |
| `util/` misc (varint, hilbert, bytebuffer, gzip, seekable channel...) | 924 | |
| remote range read | 889 | optional, see above |
| `reader/` core (Struct, SourceFeature, WithTags, SourceFeatureProcessor) | 846 | |
| `worker/` | 636 | |
| profile API + `FeatureCollector` | 629 | `FeatureCollector` 85% kept [E] |
| `pmtiles/` (Pmtiles, WriteablePmtiles) | 620 | reader cut |
| `LoopLineMerger` | 493 | optional |
| `FeatureMerge` | 482 | optional |
| `Planetiler.java` driver | 430 | ~460 of 932 lines cut [E] |
| `OvertureStac` | 197 | release lookup |
| hadoop/parquet stubs | 38 | |
| **Subtotal (a)** | **15,122** | |
| fn: config/args/bounds | 391 | `Arguments` 40%, `PlanetilerConfig` 60%, `Bounds` [E] |
| fn: stats/progress/timers | 709 | |
| fn: util (Format, FileUtils, CompletableFutures, TileSizeStats half...) | 774 | |
| **Subtotal (fn)** | **1,874** | |
| **Retained** | **16,996** | |

Lean variant [E]: drop optional merge (975), remote (889), VW/midpoint smoothers (~324), half of `Struct` (~210), a quarter of fn (~470). Result about **14,100 lines**. The retained figure is therefore **14k to 17k Java lines**.

## 6. Where MLT and MVT live

- **MLT is not in the repo.** `JavaMltTileEncoder` (137 lines) is a thin adapter over the external `org.maplibre:mlt` 0.0.10 (`MltConverter`, `ConversionConfig`, FastPFOR, FSST, Morton encoding, polygon pre-tessellation, shared string dictionaries). The adapter converts `VectorTile` into the library's `MapboxVectorTile`, then calls `MltConverter.convertMvt`. **The MLT library's size is not measured** (not in the clone, and nothing was fetched or built). From the config knobs it is the largest hidden piece on our path. [M for the 137; size of the lib unknown]
- The pipeline is: features, then `VectorTile` (MVT-shaped tile model with its own geometry command codec), then either encoder. MLT is produced by converting from the MVT-shaped model, not natively. A Rust design that skips that intermediate step would not match Planetiler's structure.
- **MVT encoder is small**: `MvtTileEncoder` is 10 lines. The work is in `VectorTile.java` (971 lines: geometry command encode/decode, layer/key/value tables, proto building via generated protobuf-java classes from `vector_tile_proto.proto`). Roughly 450-600 of those lines are encode-side. [E]
- `TileSizeStats` (368) computes per-layer stats from the encoded tile for both formats.

## 7. Runtime dependencies on our path

| Dependency | What it does for us | Rust side |
|---|---|---|
| JTS 1.21.0 (snapshot) | Geometry types, WKB decode, repair, buffer, union, precision reduction, STRtree, line merge, inscribed circle. Detail in section 8 | `geo`/`geo-types`, `i_overlay`, `wkb`; see scenarios |
| parquet-floor 2.3 | Parquet reading without Hadoop (repo adds 38 lines of Hadoop stubs). Transitive tree not resolved (no build) | `parquet`/`arrow` crates or own |
| snappy-java | Temp-chunk compression in `ExternalMergeSort`; also a Parquet codec | `snap` |
| lz4-java | Used in repo only by OSM `PbfDecoder`; likely a Parquet codec too | `lz4_flex` |
| org.maplibre:mlt 0.0.10 | MLT encoder (FastPFOR, FSST, tessellation, Morton) | unverified crate availability |
| protobuf-java | MVT messages (also OSM PBF, stream archive; both cut) | `prost` |
| hppc | Primitive collections, heaps | std / `rustc-hash` |
| RoaringBitmap | Filled-tile sets in `TiledGeometry` | `roaring` |
| msgpack-core | Attribute serialisation in `FeatureGroup` sort records | `rmp`, or own binary |
| jackson | PMTiles metadata JSON, JSON values in `Struct` | `serde_json` |
| guava | Collections, range maps, caches | std |
| jnr-ffi | `madvise` on mmap | `memmap2`/`libc` |
| slf4j + log4j | Logging | `tracing` |

Cut dependencies (not on path): GeoTools (`gt-main`, `gt-epsg-hsql`), sqlite-jdbc, geopackage, snakeyaml-engine, Prometheus client (4 artifacts), icu4j, xz, commons-text, jackson xml/csv, jcip.

## 8. JTS operations Planetiler calls on our path [M by grep; excludes OSM, shapefile, GeoPackage, NaturalEarth]

| Operation | Where | Purpose |
|---|---|---|
| `Geometry.buffer(0)` | `GeoUtils.fixPolygon` | Repair self-intersections |
| `buffer(d).buffer(-d)`, `BufferParameters`/`BufferOp` | `GeoUtils.fixPolygon(geom,d)`, `FeatureMerge.mergeNearbyPolygons` | Aggressive repair; merge nearby polygons (round/mitred joins) |
| `Geometry.union()` (cascaded/unary union via OverlayNG) | `FeatureMerge` (bufferUnionUnbuffer, mergeOverlappingPolygons) | Polygon merge |
| `GeometryFixer.fix` | `GeoUtils.snapAndFixPolygon`, `FeatureMerge` | Validity repair |
| `GeometryPrecisionReducer.reduce` | `GeoUtils.snapAndFixPolygon` (4 call sites, 3-stage retry) | Snap to the tile grid, topology safe |
| `isValid` (IsValidOp) | `GeoUtils`, `WithGeometry` | Pre-checks |
| `Orientation.isCCW`, `Area`, `reverse()` | `GeoUtils`, `FeatureRenderer`, `FeatureMerge` | Winding for MVT |
| `LineMerger` (+ repo's own `LoopLineMerger` 493) | `FeatureMerge` | Line merge |
| `STRtree` | `FeatureMerge` (proximity grouping) | Spatial index |
| `MaximumInscribedCircle`, `getInteriorPoint`, `getCentroid` | `WithGeometry`, `FeatureCollector` | Label points (profile-called) |
| `GeometryTransformer`, `AffineTransformation` | `GeoUtils`, `TileExtents`, `FeatureRenderer` | Coordinate transforms |
| `WKBReader` | `GeoUtils` | Overture WKB geometry decode (GeoArrow native types are read by repo code) |
| `PackedCoordinateSequence`, `GeometryFactory`, `Envelope`, `PrecisionModel` | everywhere | Core types |

Not delegated to JTS: **tile clipping and slicing** (`TiledGeometry` 563 + `FeatureRenderer` 258, scanline style with no `intersection()` call in `render/`), and **Douglas-Peucker and Visvalingam-Whyatt simplifiers** (repo's own, 152 + 130 lines). These are Planetiler code that a Rust port must carry regardless of crates. Overlay-class operations (union, buffer, fixer, precision reducer) are the heavy hidden capability.

## 9. Java to Rust conversion reasoning [E]

Base ratio for ported logic: **0.6x to 0.9x** Java code lines (cloc-style), applied per group.

| Effect | Direction |
|---|---|
| Records/builders/getters, checked-exception plumbing, anonymous classes, null checks, `Try`/functional-interface helpers | shrinks (derive macros, `?`, enums, iterators) |
| Hppc/Guava/Commons wrappers, `Struct`'s generic dynamic value | shrinks (std, `serde_json::Value`/own enum) |
| `rustfmt` vertical style, explicit lifetimes, trait impls, error enums, `unsafe` for mmap | grows (~10-20%) |
| Thread machinery (`WorkQueue`, `Worker`, handoff queue) | roughly equal; channels help, backpressure and memory accounting are still hand-written |
| Parquet reader, S3 range reads, compression, PMTiles gzip, `prost` MVT, `roaring`, `snap`, `serde_json`, CLI/logging/progress | absorbed by crates (glue only) |
| Overlay, buffer, validity repair, precision reduction | absorbed only partly: crates exist but do not match JTS robustness or semantics (see scenarios) |
| Things Planetiler gets for free from the JVM (GC, `ByteBuffer`, HTTP client, threads) | no cost in Rust, small glue |
| Test-driven robustness code for degenerate geometry (retry ladders, data-error counters) | stays; it is part of why polygon tiles are correct |

Out of scope of these numbers: GPU/wgpu work and any redesign that departs from Planetiler's structure. Tests, comments and docs are not counted.

## 10. Rust estimates

Per-group Rust lines (code only), scenario 1 = established crates [E]:

| Group | Java | Rust, scen. 1 | What absorbs / what stays |
|---|---:|---:|---|
| Parquet + GeoParquet + S3 ranges | 2,766 | 550-1,200 | `parquet`/`arrow`, `object_store`, WKB crate absorb decode and I/O; we write bbox pushdown, nested-attribute flattening, Overture schema handling |
| PMTiles v3 writer | 620 | 350-600 | Own: dir/leaf packing, dedup, Hilbert order; gzip crate |
| MVT encode + tile model | 971 | 500-800 | `prost` absorbs messages; geometry command codec stays |
| MLT encode, **glue only** | 137 | 500-1,500 | Assumes an encoder crate exists (unverified). Own encoder is a separate item below |
| Geometry (geo, render, merge, loop-merge, simplify, repair glue) | ~4,400 | 2,800-4,500 | Clip/slice and simplifiers are ported; `geo`/`i_overlay` supply boolean ops, buffer-like offset, basic repair |
| Sort, group, worker pipeline | 2,650 | 1,600-2,600 | Port; `rayon`/`crossbeam`/`memmap2` help |
| Profile API, driver, config, stats, util | ~3,500 | 1,500-2,500 | `clap`, `tracing`, `indicatif`, `serde` absorb a lot |
| **Scenario 1 total** | | **~7,800-13,700** | |

Scenario ranges:

| Scenario | Rust lines | Dominant parts |
|---|---:|---|
| **1: crates for Parquet, compression, polygon boolean/repair; MLT encoder crate assumed** | **8,000-14,000** | Geometry port (~30-35%), pipeline and driver (~30%), Parquet glue |
| 1b: same, but we write the MLT encoder | add 4,000-10,000, so **12,000-24,000** | MLT encoder (FastPFOR, FSST, dictionary, Morton, tessellation) becomes the largest single block. Size is a guess because the Java library was not measured |
| **2: own Parquet, own compression, own robust polygon ops** (MLT as in 1) | **18,000-36,000** | See below |

Scenario 2 additions on top of scenario 1 (minus about 1,000 lines of glue they replace) [E, no measured basis in this repo]:

| Owned block | Rust lines | Why |
|---|---:|---|
| Parquet decoder subset (thrift footer, page headers, RLE/bit-packed, dictionary, delta, nested structs/lists/maps, row-group and bbox pruning, range-read planner) | 3,000-6,000 | Overture uses nested structs, lists and maps; only the encodings Overture writes are needed |
| Compression (zstd, snappy, gzip/deflate; lz4 optional) | 3,000-8,000 | Zstd decode alone is a few thousand lines; encode for PMTiles tile compression is more. Highly uncertain; gzip-only output would be the low end |
| Robust polygon ops: overlay/union, buffer with joins, validity repair equivalent to `GeometryFixer`, snap-rounding precision reducer | 5,000-12,000 | JTS equivalents (OverlayNG, buffer, fixer, precision) are the capability; the long tail is robustness on degenerate input, which is why the range is wide. JTS size was not measured |

So **scenario 2 dominates by owning compression and polygon operations**, with a smaller Parquet share. Scenario 1 is dominated by the geometry port and the pipeline.

## 11. Honest uncertainty

1. **MLT encoder size is unknown** (hidden in a dependency we did not measure). This is the largest single swing, up to +10k Rust lines in either scenario.
2. Whether a mature Rust MLT encoder and a JTS-grade polygon repair crate exist was **not verified** here. Scenario 1 assumes the first and a partial answer on the second.
3. The a/e/f split rests on per-file judgement; mixed files (`Planetiler`, `FeatureCollector`, `Profile`, `Arguments`, `PlanetilerConfig`) use stated fractions. Moving the optional blocks (remote, merge, smoothers) shifts retained Java lines by about 2.5k either way.
4. The 0.6-0.9 conversion ratio is a rule of thumb, not measured on this code. Crate absorption figures are judgement.
5. Line count is a weak proxy for effort. Geometry robustness and Parquet edge cases cost far more per line than pipeline plumbing.
6. Planetiler's geometry behaviour (3-stage precision-reduction retry, buffer-union-unbuffer choice for dense tiles) is encoded from production bug reports. A Rust port that reproduces the structure but not the retry ladders will pass easy tiles and fail on planet data.
