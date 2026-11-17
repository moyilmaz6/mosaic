# 04 - Output side: tile encodings, compression, archives

Date: 2026-11-16. Scope: what a Rust baker (Overture in, archive out) should emit. Evidence and options only; no decisions.

Legend: **[V]** verified against a primary source this session (link given). **[I]** inferred or from memory; check before relying on it. **[?]** open.

## 0. Headlines

1. PMTiles v3 stays the sensible archive. The spec is small and stable, and it is consumed by MapLibre GL JS (via the `pmtiles` JS package) and by MapLibre Native on iOS (from 6.10.0) and Android (from 11.7.0). A writer is a few hundred lines of core logic. [V]
2. MLT is real and shipped: stable v1, with renderer support since Nov 2025 in GL JS, Native iOS and Native Android, and PMTiles reserves tile type `0x06` for it. [V] The Rust library (`mlt-core`) can encode, but it is pre-1.0 and its version number moves roughly weekly. [V] MLT v2 is still behind an `unstable-v2` flag. [V]
3. Biggest compatibility trap: **MapLibre Native's PMTiles reader accepts only gzip or no compression** (for both tiles and internal directories). It throws "Compression method not supported" for brotli or zstd. [V, source at `main` today]. The JS `pmtiles` client likewise decompresses gzip natively and needs a custom decompress hook for others. [V, partly]
4. MLT gains are modest on real planets: roughly 5-10% smaller than gzipped MVT, and 2.3-3.8x faster to decode. The "up to 6x" headline applies to the largest tiles only. [V]
5. Local-file use on mobile is workable with PMTiles on both platforms, but Native PMTiles sources have no offline-pack or caching support. [V]

## 1. PMTiles v3

Source: [spec v3](https://github.com/protomaps/PMTiles/blob/main/spec/v3/spec.md) [V].

### Layout
Order is: header, root directory, JSON metadata, leaf directories (optional), tile data. Only the header is pinned (offset 0); everything else is located by offset/length pairs in the header. Header plus compressed root directory must fit in the first 16,384 bytes (max compressed root = 16,257 bytes).

### Header (127 bytes, little-endian)
| Field | Notes |
|---|---|
| magic `PMTiles`, version `3` | 7 + 1 bytes |
| root dir, metadata, leaf dirs, tile data | each an (offset u64, length u64) pair; leaf length 0 = no leaves |
| addressed tiles, tile entries, tile contents | u64 counts; 0 = unknown |
| clustered | 0x01 if tile data offsets are contiguous or point back to an earlier offset, and first offset is 0 |
| internal compression | applies to root dir, leaf dirs, metadata |
| tile compression | applies to tile blobs |
| tile type | 0 unknown, 1 MVT, 2 PNG, 3 JPEG, 4 WebP, 5 AVIF, **6 MapLibre vector tile (MLT)** |
| min/max zoom, min/max/center position (lon,lat as i32 x 1e7), center zoom | |

Compression enum: 0 unknown, 1 none, 2 gzip, 3 brotli, 4 zstd.

### Tile ID
Hilbert-curve position, cumulative across zooms (z0 = 0; z1 = 1..4; z2 starts at 5; z12/3423/1763 = 19078479). Zoom-major, then Hilbert within the zoom. A writer needs `zxy -> id` (and the inverse only for tooling). The `pmtiles` crate depends on `fast_hilbert` for this. [V]

### Directories
- Entry = (TileID, Offset, Length, RunLength). RunLength 0 means "pointer to a leaf directory"; otherwise the same blob serves RunLength consecutive tile IDs (run-length dedupe of adjacent identical tiles, e.g. ocean).
- Encoded as one unit, all protobuf-style varints, column-wise: entry count; delta-coded TileIDs; RunLengths; Lengths; Offsets as `offset+1`, or 0 when equal to previous offset + previous length. The whole directory is then compressed with the internal compression. Each leaf is compressed on its own.
- Writer guidance: entries per directory are the writer's choice; leaves sorted by starting TileID; more than one leaf level is discouraged. The only hard constraint is the 16 KB root.
- Content dedupe: two non-adjacent tiles with identical bytes may point to the same offset. This requires hashing tile contents (the Rust crate uses xxh3 and offers caller-supplied keys). [V: [pmtiles-rs writer](https://github.com/stadiamaps/pmtiles-rs/tree/main/src/writer)]

### Metadata
UTF-8 JSON object. If tile type is MVT it must include TileJSON `vector_layers`. Optional: `name`, `description`, `attribution`, `type`, `version`, `encoding` (raster terrarium). The spec text I fetched does not say what `vector_layers` should be for MLT (type 6); **[?]** check what clients expect. Native has a code path for type 6. [V]

### Clustering
Clustered = tile data written in TileID order, so a directory entry's byte range is contiguous and `pmtiles extract`/`merge` work. Required for `extract`, `merge` ([CLI docs](https://docs.protomaps.com/pmtiles/cli) [V]). Planetiler, tippecanoe and the pmtiles CLI emit clustered archives. [V]

### Serving via range requests
Client reads the first 16 KB (header + root), binary-searches the root for the tile ID, optionally fetches one leaf, then fetches the tile bytes with `Range:`. So at most 2 cacheable intermediate requests plus the tile. [V: [docs](https://docs.protomaps.com/pmtiles/)] Works from any object store/CDN/static server supporting ranges; no tile server needed. `pmtiles serve` can expose a z/x/y endpoint but does not itself serve raw range requests. [V]

### What a writer must get right
1. Compute Hilbert IDs; emit tiles in ID order (to be clustered; out-of-order input must be sorted or the archive marked unclustered, which loses `extract`/`merge`).
2. Dedupe by content hash; run-length merge adjacent identical tiles.
3. Build directories: pick a leaf size (e.g. a few thousand entries) so the compressed root stays <= 16,257 bytes; handle the case where the root fits without leaves.
4. Varint column encoding exactly as specified, including the offset+1/0 contiguity trick.
5. Header fields: counts, clustered flag, compression enums, tile type, bounds, zoom range, then back-patch offsets after writing.
6. Correct `length > 0` (empty tiles must be omitted, not zero-length).
7. Metadata with `vector_layers` (MVT).

### Cost of owning a writer
Inferred estimate **[I]**: about 500-800 lines of Rust for header, Hilbert, directory codec, leaf splitting, dedupe, back-patching, plus fuzz/round-trip tests. The reference Rust writer is split into `mod.rs` (~54 KB, includes a sizeable test module), `dedup.rs`, `compressor.rs`. [V sizes]. Main design work is not the format but the pipeline: tiles are produced out of order by parallel workers, so you need a sort/spill or an ordered-commit scheme, plus a hash index that grows with distinct tile count (planet scale: ~136M distinct tiles in the Protomaps build, per [MLT benchmarks](https://maplibre.org/maplibre-tile-spec/benchmarks/) [V]). Since the spec and reference implementations (Go, JS, Rust, C++ in Native) are all open, owning this is low risk. Alternative: depend on the `pmtiles` crate with the `write` feature (section 7).

## 2. Archive alternatives

| Format | Serving model | Local file on mobile | Write speed / shape | Ecosystem |
|---|---|---|---|---|
| **PMTiles v3** | Single file, HTTP range requests, no server; or local file | Native: iOS 6.10.0+, Android 11.7.0+ (`pmtiles://file://...`, assets) [V]; no offline packs/caching [V]; gzip only [V] | Append-only, streaming; needs sorted order for clustering | Broad: MapLibre GL JS, Native, Leaflet, OpenLayers, Martin, CLI, Planetiler, tippecanoe |
| **MBTiles** (1.3) | SQLite file; needs a server (or sql.js/ native SQLite) to serve over HTTP | Easy on-device (SQLite everywhere) but MapLibre Native consumes it via `mbtiles://` or a server **[I]** | SQLite inserts; TMS y-flip; transactional, simple; slower bulk than append-only **[I]** | Very broad (Martin, tileserver-gl, QGIS). Spec: `pbf` = gzip MVT; no compression metadata key defined; no built-in dedupe [V: [spec 1.3](https://github.com/mapbox/mbtiles-spec/blob/master/1.3/spec.md)] |
| **z/x/y directory** | Static files on any CDN | Trivial but millions of files; poor for bundling | Fast to write, awful to move/upload; no dedupe (unless symlinks) | Universal; every renderer |
| **VersaTiles container v02** | Single file, blocks of 256x256 tiles + brotli index; designed for range requests (inference by spec reader) | No MapLibre Native support known **[I]** | Blobs in any order; block index; big-endian | Own Rust/Node tooling; supports tile formats mvt and mlt; precompression none/gzip/brotli/zstd [V: [v02 spec](https://github.com/versatiles-org/versatiles-spec/blob/main/v02/readme.md)]. `versatiles-rs` active (v5.13.0, 2026-11-16) [V] |
| **COMTiles** | Cloud-optimized, range requests, fragment index | Not checked | Not checked | I could not retrieve its repo this session; treat as niche and unverified **[?]** |
| **TileJSON + CDN z/x/y** | URL template; TileJSON describes it | Needs network | Same as directory | Universal |
| **Newer** | None found with real renderer support. Martin 2.0 beta serves MBTiles/PMTiles on non-Web-Mercator OGC grids [V: [Sept 2026 newsletter](https://maplibre.org/news/2026-10-01-maplibre-newsletter-september-2026/)], which matters only if you leave Web Mercator. | | | |

Take-away **[I]**: the only candidate with first-class MapLibre Native and JS support plus mobile local files is PMTiles; MBTiles is the fallback if you need transactional updates or SQLite on device.

## 3. Tile encodings

### 3a. MVT 2.1
Source: [spec 2.1](https://github.com/mapbox/vector-tile-spec/blob/master/2.1/README.md) [V]. Protobuf message `Tile` with repeated `Layer`.
- **Layer**: `version` (should be first field), `name` (unique per tile), `extent` (required; no default in the spec text, 4096 typical), shared `keys` (strings) and `values` (typed message, exactly one of string/float/double/int/uint/sint/bool) tables, `features`.
- **Feature**: optional `id`, `tags` (even-length list of key index, value index pairs, unique key per feature), `type` (POINT/LINESTRING/POLYGON), `geometry` (packed uint32).
- **Geometry commands**: `CommandInteger = id | (count << 3)`. MoveTo=1 (2 params per count), LineTo=2, ClosePath=7 (count 1, no params). Params are zigzag deltas from the cursor, so geometry is a sequential delta stream. Cursor starts at (0,0) per feature.
- **Polygons**: exterior ring positive shoelace area (clockwise with y down), interior rings negative; rings follow their exterior; ClosePath ends each ring. Winding is a hard validity rule.
- **Coordinates**: tile-local integers; geometry may extend beyond [0, extent] (buffers).
- **Limits**: count up to 2^29-1, parameter magnitude up to 2^31-1; no spec limit on tile size, feature count or table length. Practical limits are renderer memory and tile fetch size.
- **Known weaknesses** **[I]**: row-oriented features, string-keyed tags per feature, no native 3D/lists/maps, value type may differ per feature, no pre-triangulation (renderer must tessellate polygons per tile), generic compression carries most of the size reduction.

### 3b. MLT (MapLibre Tile)
Sources: [spec site](https://maplibre.org/maplibre-tile-spec/), [encodings](https://maplibre.org/maplibre-tile-spec/encodings/), [benchmarks](https://maplibre.org/maplibre-tile-spec/benchmarks/), [announcement 2026-01-23](https://maplibre.org/news/2026-01-23-mlt-release/), [paper](https://arxiv.org/abs/2508.10791) [V unless stated].

**Layout.** Columnar: each geometry and each attribute column is a separate stream with its own encoding, so decoding can be vectorised and streams can map into GPU buffers. Each layer carries its own format version (tag 0x01 is the only one defined), so a tile can mix layer versions. Unlike MVT, a column cannot change value type between features.

**Encodings** (physical then logical):
- Physical: none, varint, bit-packing, FastPFOR (block of 256 values in v1, 128 in v2).
- Logical: delta, delta-of-delta, RLE, delta-RLE, dictionary; zigzag for signed values.
- Booleans: bitmap/runs/sparse. Floats: plain, ALP (v2), float dictionary.
- Strings: plain, front coding, dictionary, **shared dictionary** across columns, FSST.
- Vertices: component-wise delta/delta2, vertex dictionary (Hilbert-sorted), Morton, rANS (v2 candidate).

**Versions.**
- v1: stable, 2D features with scalar properties, MVT-compatible semantics. [V]
- v2: experimental; adds Z/M values, per-vertex values, nested properties, front-coded shared dictionaries and ALP floats; gated behind `unstable-v2` in the Rust crate as of the Sept 2026 newsletter, with open questions (rANS for vertices, z-coordinate system, removing unused Morton variants). [V]

**Claimed gains** (whole-planet benchmark, single core Ryzen 9 3900, zlib level 6; datasets: Protomaps basemap 2026-10-02 z0-15 with 136M distinct tiles, and 2020 OpenMapTiles z0-14 with 34M) [V]:

| Variant (vs gzipped MVT) | Size, OpenMapTiles | Size, Protomaps | Decode time, OMT | Decode time, Protomaps |
|---|---|---|---|---|
| MLT v1, no gzip | 102% | 106% | 40% (2.5x faster) | 27% (3.8x) |
| MLT v1 + gzip | 85% | 95% | 65% | 55% |
| MLT v2, no gzip | 92% | 96% | 44% | 27% |
| MLT v2 + gzip | 82% | 90% | 68% | 55% |
| MVT, no gzip (reference) | n/a | n/a | 64% | 55% |

Note the honest reading: against gzipped MVT, size wins are 5-18% for the full planet; "up to 6x" is for the largest tiles (largest 1% of tiles are 1.05x-1.27x smaller). Decode speed is the clearer win. Planetiler's own release note says MLT encoding takes ~15% longer than MVT with 5-10% smaller output at defaults [V: [planetiler v0.10.0](https://github.com/onthegomap/planetiler/releases/tag/v0.10.0)]; FastPFOR and FSST make encoding "much slower".

**Pre-tessellation.** Supported: encoders can store precomputed polygon triangulations (Planetiler `--mlt-tessellate-polygons`; benchmark `--tessellate=always`). Cost per benchmarks: size +22-25% (OMT) or +32-36% (Protomaps), and decoder time rises (+27%/+145% for v1) because the data is larger; the benefit is skipping client tessellation, which this benchmark does not measure. [V] Whether GL JS / Native actually use stored triangles today is **[?]**; I did not verify renderer consumption.

**GPU-friendly buffers.** Columnar streams plus Morton/Hilbert vertex ordering are designed for direct upload; the announcement lists "GPU-oriented processing" as a future goal, not a current feature. [V] Treat "GPU-friendly" as design intent, not shipped behaviour.

### 3c. MLT renderer and tool support (as of 2026-11-16)

| Component | Support | Version / date | Evidence |
|---|---|---|---|
| MapLibre GL JS | Decode, `encoding: "mlt"` on vector source | **5.12.0**, 2025-11-09. Latest is 6.18.0 (2026-11-11); 6.16.0 sends MLT Accept headers; 5.21.0 fixed queryRenderedFeatures for MLT; 6.0.0 (2026-07-22) fixed overzoom bug | [CHANGELOG](https://github.com/maplibre/maplibre-gl-js/blob/main/CHANGELOG.md) [V] |
| MapLibre Native Android | Decode | **12.1.0**, 2025-11-11; FastPFOR enabled in **13.4.0**, 2026-07-21 | [CHANGELOG](https://github.com/maplibre/maplibre-native/blob/main/platform/android/CHANGELOG.md), releases API [V] |
| MapLibre Native iOS | Decode | **6.20.0**, 2025-11-05; FastPFOR enabled in **6.28.0**, 2026-07-23 | [CHANGELOG](https://github.com/maplibre/maplibre-native/blob/main/platform/ios/CHANGELOG.md) [V] |
| Native PMTiles reader | Recognises tile type 6 (MLT) | `main` | [pmtiles_file_source.cpp](https://github.com/maplibre/maplibre-native/blob/main/platform/default/src/mln/storage/pmtiles_file_source.cpp) [V] |
| Planetiler (Java) | Encode | 0.10.0, 2026-02-11 (latest 0.10.2, 2026-03-29) | release notes [V] |
| Martin | Serve; on-the-fly MVT<->MLT by Accept header | serving 1.3.0, conversion 1.9.0 per status page; 2.0 in beta | [implementation status](https://maplibre.org/maplibre-tile-spec/implementation-status/) [V] |
| Rust `mlt-core` / `mlt` CLI / wasm / py / ffi | Decode + encode | mlt-core 0.22.2 (2026-11-16) | crates.io [V] |
| Java encoder | Encode | java-v0.0.12 (2026-10-30) | GitHub releases [V] |
| Tippecanoe, Tilemaker | "Landing soon?" | not shipped | status page [V] |

Discrepancy to note: the status page lists GL JS 5.12.0, Android 12.1.0, iOS "6.2.0" (typo for 6.20.0 per the changelog). I used the changelogs. A mixed fleet matters: pre-12.1.0 / pre-6.20.0 apps cannot read MLT at all, and pre-13.4.0 / pre-6.28.0 Native apps cannot read FastPFOR streams **[I, from changelog wording]**. GL JS support for FastPFOR and shared dictionaries: Planetiler says shared dict needs GL JS >= 5.18.0 [V]; FastPFOR in GL JS **[?]**.

## 4. Other encodings

| Encoding | What | Could a MapLibre renderer consume it? |
|---|---|---|
| Mapbox "new format" | Searched; found no Mapbox-issued successor to MVT; MLT is community-governed [V: search results incl. announcement] | n/a |
| Geobuf | Protobuf GeoJSON codec, row-oriented, whole-file, precision-based | Not as a tile source in MapLibre; would need a custom protocol handler plus conversion to GeoJSON-like features **[I]** |
| FlatGeobuf per tile | Zero-copy row format with optional spatial index | No renderer path; huge custom work **[I]** |
| GeoJSON/TopoJSON per tile | Text; large | MapLibre consumes GeoJSON sources, not as per-tile vector sources **[I]** |
| Custom binary (pre-triangulated GPU buffers) | Own format | GL JS and Native would need forks; the MLT pre-tessellation option covers most of this idea with no fork [V partly] |
| 3D Tiles vector data | Cesium is surveying options (MVT supported, MLT and GeoJSON under consideration) [V: [Cesium blog](https://cesium.com/blog/2026/06/29/help-shape-vector-data-support-in-3d-tiles/) via search] | Not a MapLibre path |

Conclusion **[I]**: MVT and MLT are the only formats the MapLibre family consumes as vector tiles. A MapLibre custom protocol in GL JS (`addProtocol`) could return MVT or MLT bytes from any source, so the archive and the wire format are separable on the web; Native has no equivalent hook without C++/platform work.

## 5. Compression

| | gzip | brotli | zstd |
|---|---|---|---|
| Ratio on MVT | baseline | one MVT test: brotli-9 at ~89% of gzip-9 size [V: [Qwant issue](https://github.com/Qwant/qwantmaps/issues/14)] | typically between gzip and brotli on text/binary **[I]**, no MVT-specific number found |
| Decode speed | ~400 MB/s single core (figure quoted in the MLT compression proposal repo) | similar to gzip (~400 MB/s, same source) | >1,000 MB/s (same source) [V secondhand: [mlt-compression](https://github.com/mactrem/mlt-compression)] |
| Encode speed | fast; levels 1-9 | slow at high levels (levels 10-11 very slow) **[I]** | fast, good at high levels **[I]** |
| PMTiles spec | enum 2 | enum 3 | enum 4 |
| MapLibre Native PMTiles reader | **yes** | **no (throws)** | **no (throws)** [V, `main` source] |
| `pmtiles` JS client | built in via `DecompressionStream("gzip")` | needs custom decompress hook | needs custom decompress hook [V code read, hook documented in source] |
| Browser native (HTTP Content-Encoding) | all | all | Chrome/Edge 123, Firefox 126, Safari 26.3 (secondhand claim) [V secondhand] |
| Rust crates | `flate2` 1.1.11 | `brotli` 9.1.3 | `zstd` 0.14.4 [V] |

Take-aways:
- If PMTiles must be read by MapLibre Native, **tiles and directories must be gzip or uncompressed today**. Brotli/zstd would need a Native patch (C++ change in `pmtiles_file_source.cpp`, plus library vendoring) **[I]**.
- MLT with its own lightweight encodings can run **uncompressed** (Planetiler documents `--tile-compression=none` for FastPFOR/FSST) and still match or beat gzipped MVT size on decode speed grounds. [V] The planetary numbers above show gzip on top of MLT still buys 10-15% size.
- Uncompressed tiles over a CDN that applies its own `Content-Encoding` are also an option but that does not apply to PMTiles range reads (bytes are served as-is).
- No MVT-specific zstd benchmark found; if compression choice matters, measure your own tiles. **[?]**

## 6. Encoder-side parallelism

All **[I]** except where cited.

| Stage | Nature |
|---|---|
| Clip/simplify/snap geometry to tile grid | Per-feature, data-parallel across tiles and features; branchy geometry predicates (clipping, winding, validity) |
| Quantise to extent, delta | Data-parallel (SIMD/GPU friendly) |
| MVT geometry command stream | Sequential per feature: cursor-relative deltas, run detection for LineTo counts, zigzag; parallel only across features. Output is variable length, so needs a prefix-sum offset pass to assemble |
| MVT key/value tables | Hash-based dedupe, sequential per layer (or sort-based) |
| Protobuf framing | Varint length prefixes; length of nested messages needed before writing the outer one; cheap but serial per tile |
| MLT columns | Each column independent, so column encoders parallelise trivially; delta, zigzag, bit-packing, FastPFOR blocks, dictionary building and RLE detection are SIMD-friendly; the Rust crate pulls in `wide` for SIMD [V deps]. Feature reordering (Hilbert sort) and shared-dictionary construction are global per-layer steps |
| Pre-tessellation (MLT) | Ear clipping/earcut is branchy and sequential per polygon; parallel across polygons |
| Compression (gzip/brotli/zstd) | Sequential per tile, parallel across tiles; the dominant CPU cost for MVT at planet scale |
| PMTiles assembly (Hilbert id, sort, hash, directory build) | Hilbert id and hashing data-parallel; sort and directory build sequential, I/O bound |

Which format is friendlier to a parallel encoder: MLT's columnar layout is. Fixed-width streams (positions, offsets, ids) can be produced by data-parallel kernels, whereas MVT's command stream interleaves variable-length commands and parameters and a nested protobuf framing. For GPU work the realistic scope is clip, quantise and sort (spatial binning), with serialisation and compression on CPU. The realistic bottleneck is tile count (136M distinct tiles for a full planet at z0-15 per the benchmark) rather than per-tile arithmetic, so parallelism across tiles on CPU cores is the baseline to beat. The MLT team and benchmark do not discuss GPU encoding; I found no evidence of one. **[?]**

## 7. Rust ecosystem

Data from crates.io API and GitHub on 2026-11-16 [V]. "Maint." = last push/release.

| Crate | Purpose | Version / maint. | Pure Rust? | Weight | Own-vs-use estimate |
|---|---|---|---|---|---|
| [`pmtiles`](https://github.com/stadiamaps/pmtiles-rs) | PMTiles v3 read + write (feature `write`) | 0.28.1, 2026-11-13; 420k downloads; repo pushed daily (Stadia Maps) | Yes (optional `zstd` feature pulls C `zstd`, `brotli` crate is pure Rust) | Core deps: `bytes`, `fast_hilbert`, `flate2`, `integer-encoding`, `thiserror`; writer adds `twox-hash`; many optional async/S3 backends | Writer: streaming, content-hash dedupe, auto root/leaf splitting, marks unclustered if out of order, leaves written at end of file. Using it is cheap. Owning an equivalent writer: ~500-800 lines **[I]** plus tests. Reasonable path: use first, own only if dedupe memory or leaf strategy needs control |
| [`mvt`](https://github.com/DougLau/mvt) | MVT encoder | 0.15.0, 2026-08-01 | Yes (uses `prost`) | `prost`, `pointy`, `num-traits`, `log`, `thiserror` | Single maintainer; encoder-oriented. Owning MVT encoding yourself: ~400-700 lines over `prost` or hand-rolled protobuf **[I]**; a hand-rolled one is attractive for performance (write directly to a buffer; avoid object graph) |
| [`geozero`](https://github.com/georust/geozero) | Geo conversion incl. MVT | 0.15.1, 2025-12-11 | Mostly | Heavier, many features | Possible helper, not necessary |
| `prost` | protobuf | mature (tokio-rs) | Yes | codegen optional | Only needed if you generate MVT structs from `.proto` |
| [`mlt-core`](https://github.com/maplibre/maplibre-tile-spec) | MLT encode + decode | 0.22.2, 2026-11-16 (0.12.7 to 0.16.0 during Sept 2026 alone) | Yes | Fairly heavy: `fastpfor`, `fsst-rs`, `geo`, `wide`, `bitvec`, `compact_str`, `hilbert_2d`, `zstd` dev only, `flate2` dev only | Pre-1.0 with fast API churn **[V version history]**; v2 behind `unstable-v2`. Owning a v1 encoder yourself: large (FastPFOR, FSST, shared dictionaries, vertex dictionary, tessellation), months of work **[I]**; a minimal v1 subset (plain/delta/varint, no FastPFOR/FSST) is much smaller but also gives up the gains. Strong argument for depending on `mlt-core` and pinning a version |
| `flate2` | gzip/deflate | 1.1.11, 2026-11-06 | Backends: miniz_oxide (pure Rust, default), zlib-ng, zlib-rs | Light | Use. No reason to own |
| `brotli` | brotli | 9.1.3, 2026-11-15 | Pure Rust | Moderate | Use. Only useful if renderers accept brotli |
| `zstd` / `zstd-safe` | zstd | 0.14.4 / 8.3.0, 2026-11-12 | **C bindings** (libzstd) | Needs C toolchain | Use if needed; pure-Rust decoder (`ruzstd`) exists but I did not evaluate it |
| `fast_hilbert` | Hilbert xy to d | 2.1.0, 2026-02-12 | Yes | Tiny | Use; or own, ~30 lines **[I]** |
| `hilbert_2d` | Hilbert (used by mlt-core) | 1.1.0, 2023-01-06 | Yes | Tiny | Not recently maintained |
| VersaTiles (`versatiles-rs`) | Rust tile tooling / container | v5.13.0, 2026-11-16 | Mixed | Large | Reference only for alternative container |

Spec-compliance concern: none of these Rust crates is written by Protomaps; the canonical writers are in Go (`go-pmtiles`) and Java (Planetiler). The Rust writer's output must be validated with the Go CLI (section 8). **[I]**

## 8. Validation tooling

| Check | Tool | Notes |
|---|---|---|
| Archive structure | `pmtiles verify <file>` | Checks ordering and header correctness [V: [CLI docs](https://docs.protomaps.com/pmtiles/cli)] |
| Header and metadata | `pmtiles show <file>` (`--header-json`, `--metadata`) | [V] |
| Single tile | `pmtiles tile <file> z x y` writes bytes to stdout | Then decode: MVT with any decoder, MLT with `mlt` CLI [V: listed in implementation status] |
| Round-trip behaviour | `pmtiles extract`, `merge`, `convert` | Fail on unclustered archives; a good smoke test for clustering [V] |
| Local serving | `pmtiles serve <dir> --cors`; or any static server with Range support | [V] |
| Visual | [PMTiles Viewer](https://pmtiles.io) (browser), MapLibre GL JS demo style | Tile inspection and debug [V: docs mention viewer] |
| MLT decode and inspect | `mlt` Rust CLI/TUI, `mlt-wasm`, browser tile inspector (Sept 2026 newsletter) | [V] |
| Cross-implementation | Read the same archive with `pmtiles` crate, Go CLI, and Native `pmtiles://` on a simulator | Catches writer bugs one implementation tolerates **[I]** |
| MVT validity | Decode with `mvt`/prost or vector-tile libraries and re-check winding and command counts | Spec validity rules in section 3a **[I]** |
| Fuzzing | `pmtiles-rs` fuzzes invalid archives (README claim) | [V secondhand] |

Cheap CI sketch **[I]**: after each build run `pmtiles verify`, `pmtiles show`, tile-count and size assertions vs. the previous release, decode a sample of tiles per zoom with the decoder for your format, and open in a headless MapLibre instance for a golden-image diff at a few locations.

## 9. Open questions

1. Which renderer versions are really deployed? MLT needs GL JS >= 5.12.0, Native Android >= 12.1.0, iOS >= 6.20.0; FastPFOR on Native needs 13.4.0 / 6.28.0; shared dictionaries need GL JS >= 5.18.0. [V]
2. Does GL JS decode FastPFOR/FSST today? Does any renderer consume stored pre-tessellated triangles, and what is the measured end-to-end win? Not verified here.
3. Do we need brotli/zstd? Native would need a patch (gzip only today). Worth measuring on Overture-derived tiles: gzip vs brotli vs zstd, MVT vs MLT with and without gzip.
4. MLT `vector_layers` metadata convention in PMTiles for type 6. Not found in the spec text I read.
5. COMTiles status and the MBTiles-on-Native story were not verified.
6. MLT v2 stabilisation timing; `mlt-core` API churn risk if emitted tiles must stay readable by apps in the field for years.

## Sources
- PMTiles v3 spec: https://github.com/protomaps/PMTiles/blob/main/spec/v3/spec.md
- PMTiles docs and CLI: https://docs.protomaps.com/pmtiles/ , https://docs.protomaps.com/pmtiles/cli
- MVT 2.1: https://github.com/mapbox/vector-tile-spec/blob/master/2.1/README.md
- MBTiles 1.3: https://github.com/mapbox/mbtiles-spec/blob/master/1.3/spec.md
- MLT: https://maplibre.org/maplibre-tile-spec/ (encodings, benchmarks, implementation-status), https://maplibre.org/news/2026-01-23-mlt-release/ , https://maplibre.org/news/2026-10-01-maplibre-newsletter-september-2026/ , https://arxiv.org/abs/2508.10791
- Renderer changelogs: maplibre-gl-js CHANGELOG, maplibre-native Android/iOS CHANGELOG, `platform/default/src/mln/storage/pmtiles_file_source.cpp`; MapLibre Native PMTiles docs (Android) https://maplibre.org/maplibre-native/android/examples/data/PMTiles/
- Planetiler v0.10.0 notes: https://github.com/onthegomap/planetiler/releases/tag/v0.10.0
- VersaTiles spec: https://github.com/versatiles-org/versatiles-spec
- crates.io API for pmtiles, mvt, mlt-core, geozero, flate2, brotli, zstd, fast_hilbert, hilbert_2d
