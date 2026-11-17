# 22 - Encoding MLT, compressing, writing PMTiles v3: the last stage of the bake

Design study, architecture only. Date 2026-11-16.
Tags: **[M]** measured here (structural only, no timing), **[S]** sourced (spec, renderer source, research file), **[E]** estimate with stated assumptions, **[R]** reasoning.
Scratch: `scratchpad/ideas-encode/` (`dirstats.py`, `turkey-dirstats.txt`: a census of the directories of Planetiler's Turkey archive, run at `nice 19` in a few seconds). No benchmarks were run.

## 0. Verdicts

1. **Target MLT v1 with a small, fixed set of encodings**: RLE for geometry types and near-constant topology counts, varint for the other lengths, componentwise delta for vertices, a dictionary for every string column, plain varint for ints. **No FastPFOR, no FSST, no vertex dictionary or Morton, no pre-tessellation, no v2.** Every MapLibre decoder we ship reads this set by default. The options we leave out either need a client opt-in (FastPFOR on Native), are ignored by GL JS (triangles), or gain little on our data.
2. **The encoder is a column-to-stream transcription.** A (tile, layer) result held as flat columns (features, part/ring/vertex offsets, i32 vertices, typed attribute columns) maps one-to-one onto MLT streams. No per-feature objects are built. Per unit it is one pass per column into a per-thread arena. The cost is in deflate, not in MLT.
3. **The per-layer cut is exact.** The v1 spec says a tile is `frame*` and that layers "can be concatenated without re-encoding" [S]. **Better idea:** compress each layer frame as its own sync-flushed deflate segment. A tile is then a gzip header, the layer segments, an empty final block and a CRC32 combined from the per-segment CRCs. That is one valid single-member gzip stream. **The cached unit becomes the final archive bytes**: a warm re-bake copies segments and never inflates or recompresses. The cost is about 5 B per layer plus the lost cross-layer window, roughly 1-2 % of size [E]. To be measured (M6).
4. **Store gzip (segments), level fixed by M2.** Our Go service passes the gzip bytes through with `Content-Encoding: gzip` at zero CPU, which every client accepts. It already inflates for the rare client that lacks gzip. The archive also stays readable by the Native PMTiles reader, which supports only gzip or none [S 04]. Brotli or zstd would need the service to transcode for Android, Native and older clients, for an unmeasured gain on MLT.
5. **The writer is a two-pass streaming join.** Pass 1 reads only the per-item entry lists (16-24 B per entry). It merges runs across item boundaries, places deduplicated fill tiles, assigns offsets and streams leaf directories, all in bounded memory. Pass 2 writes header, root, metadata, leaves and tile data sequentially to one sink. Content dedupe is limited to **all-fill tiles**, keyed through a table of a few thousand entries. Turkey evidence shows that this captures every non-adjacent duplicate [M].
6. **Object-storage assembly: don't.** R2 (our host) requires equal-sized multipart parts [S], so variable-size item outputs cannot be composed server-side. The join writes a local file, and publishing stays the pipeline's upload step.
7. **Owned code ~1.4-1.8 k lines** (encoder ~800, compression ~100, writer ~600-800). Shipped dependencies: `flate2` (pure-Rust backend) and `crc32fast`. `mlt-core`, `@maplibre/mlt`, the C++ decoder and the Go `pmtiles` CLI are development-time judges only.

## 1. MLT as a target (versions as of 2026-11-16)

**Clients we serve [S 01]:** GL JS 6.16.0 (latest is 6.18.0, depending on `@maplibre/mlt ^1.3.0`), Native iOS 7.0.0, Android `2026.11.2`. MLT decoding has been in GL JS since 5.12.0, iOS since 6.20.0 and Android since 12.1.0 [S 04 and changelogs]. All our clients have it.

**What a v1 writer must produce** [S, spec v1 page]:
- Tile = `frame*`. A frame is `varint size, u8 tag (0x01 = v1), body`. Decoders skip unknown tags, so v2 layers can arrive later, layer by layer.
- Layer body = `name, varint extent, varint column_count, column_meta*, column_data*`. Exactly one Geometry column, at most one Id column. Column types are coded (Int32 16, String 28, ...), and odd codes are the nullable variants, which carry a Present stream.
- Stream header = `u8 stream_type (category/subtype), u8 encoding (logical1/logical2/physical), varint num_values, varint byte_length`, plus `runs, num_rle_values` for RLE. Physical encodings: fixed LE, FastPFOR (256-value blocks), varint. Logical: None, Delta, DeltaRle, ComponentwiseDelta, Rle, MortonDelta. Any other combination is invalid.
- Geometry streams: `GeometryType` (always), then `NumGeometries`, `NumParts`, `NumRings` as needed by type, then `VertexBuffer`. Lengths are explicit only above a type threshold and implicitly 1 otherwise. Rings are not closed. Exterior rings have positive area in y-down coordinates, as in MVT. Optional streams: `NumTriangles` + `IndexBuffer` (pre-tessellation) and `VertexOffsets` (vertex dictionary).
- Strings: plain (2 streams), dictionary (3), FSST (4) or FSST dictionary (5). Shared dictionaries across columns are also allowed.

**Decoder support we checked in source [S]:**

| Feature | GL JS (`@maplibre/mlt` TS) | Native (C++ `mlt`) | Note |
|---|---|---|---|
| v1 core: varint, RLE, delta, dictionary | yes | yes | |
| FastPFOR | decoder present (`fastPforDecoder.ts`) | present, but **`fastPFOREnabled` defaults to NO** (MLNMapOptions.h, Android MapOptions) | an app opt-in, so excluded |
| FSST | present | present | encode cost "much slower" [S 04 Planetiler]; strings are a minor share of our bytes |
| Pre-tessellation | **ignored**: `vector_tile_mlt.ts` converts MLT into MVT-like per-feature objects and re-tessellates | **used**: `vector_mlt_tile_data.cpp` calls `setTriangles` when present | +22-36 % size [S 04 benchmarks] |
| v2 (tag 0x02) | experimental | experimental | `unstable-v2` [S 04] |

Consequences:
- GL JS gets MLT's compactness but not its decode-layout advantage, because its adapter rebuilds feature objects [S, read in source].
- Native benefits more.
- The size evidence is modest: v1 is 5-15 % smaller than gzipped MVT on full planets, and "up to 6x" applies to the largest tiles only [S 04].
- The spec prose has gaps: it does not pin the boolean/Present encoding beyond an annotated hexdump (`0x60`, ORC byte RLE), it defines `num_rle_values` loosely, it does not say whether signed int columns are zigzagged, and it notes an off-by-one `stream_count` bug "in the wild". **The reference decoders, not the prose, define correctness** [S].

**What gains for our data** [R, from S 04 and S 15/17 shares]:
- Buildings are 52-67 % of layer bytes, mostly 4-16-vertex rings. MVT spends about 5-8 B per feature on protobuf framing and command integers. MLT spends 1 B on the ring length plus RLE'd types and part counts. Expect the saving to come from geometry framing (about 25-35 % of building bytes before gzip, much less after).
- Roads and attribute layers gain from per-layer column dictionaries.
- Large fills are a few vertices and do not matter.
- Vertex dictionary or Morton only pay where neighbours share vertices. Our junction-marked shared edges [S brief] are only 2-12 % of boundaries, so they are not worth a second vertex path.

## 2. Encoder structure

**Input contract (from the bake, per (tile, layer), after merge, sort and limits):**
- `n` features, already in final order: sort key, then global tie-break (fine Hilbert of the representative point, GERS id) [S 09].
- `geom_type[n]`, plus GeoArrow-style offsets: feature → polygons → rings → vertices.
- Vertices as tile-local i32, snapped to extent 4096 (negative values in the buffer are fine), with rings unclosed and wound correctly.
- For each attribute active at this zoom: a typed column with a validity bitmap. Strings are store dictionary codes or string-table slices.

**Fixed encoding table (one path, no per-tile size contests):**

| Stream | Encoding | Why fixed is fine |
|---|---|---|
| GeometryType | Rle + varint | a layer is almost single-type; worst case ~2 B per feature |
| NumGeometries, NumParts | Rle + varint | almost all 1 (few multipolygons, few holes) |
| NumRings (vertices per ring or line) | varint | small distinct values; 1 B each for ≤127 |
| VertexBuffer | ComponentwiseDelta + zigzag + varint, continuous across features | Hilbert-ordered features keep deltas small (the order comes from the tie-break) |
| Int columns | varint (zigzag if signed) | values like prominence and population; profile emits `height` as int decimetres, so there are no floats |
| String columns | Dictionary: dictionary built in first-occurrence order, codes varint | class-like columns collapse; mostly-distinct names cost ~1 B per code extra |
| Present (every attribute column is declared nullable) | bitmap, ORC byte RLE as in the reference hexdump | always the same column type; ~2-3 B when all present |
| Id | omitted | no feature ids today [S 06] |

- Layer frames are emitted in profile order. Empty layers are omitted. An empty tile is omitted entirely, since PMTiles lengths must be > 0 [S spec].
- Determinism: dictionaries are built in insertion order, there are no hash-order iterations, and nothing depends on the thread.

**Pipeline per unit** (all into one per-thread reusable arena):
1. Write each stream body into the arena and record its offset and length.
2. Write the column metas and stream headers once the lengths are known. Headers are a few bytes, so they go into a small header buffer.
3. Lay out frame = header + bodies.
4. Deflate the frame as one segment (section 4).
5. Hand `(segment bytes, crc32, ulen)` to the tile assembler.

No intermediate feature structs and no second copy of vertices are made. **Parallelism**: the work item is the parallel unit, as items outnumber cores. Inside an item, units are encoded sequentially by the item's thread. Single-tile low-zoom items are tiny in encode terms. Nothing global is shared.

**Cost [E]**:
- Turkey has ~2 GB of uncompressed layer bytes [M 20] and ~0.5-1 G vertex values. Column transcription at ≥1 GB/s/core is ~2-3 core-s.
- Deflate at level 1 runs at ~200-400 MB/s/core and level 6 at ~50-100 MB/s/core, so ~5-40 core-s.
- Planetiler spent 69.5 s in MVT encoding plus 2-45 s in gzip on Turkey [M 17].
- If the rest of our bake lands at 3-10x below Planetiler (140-470 core-s), encode+compress is 2-25 % of it. **Compression level is the largest single knob in this stage**, and M2 must set it.

## 3. The cut for the cache

- **Exact**: an MLT tile is the concatenation of independently encoded layer frames [S spec]. No cross-layer table exists: no shared tile dictionary, no tile header, no ordering rule ("MUST NOT assume layer names are unique or ordered"). One caveat: GL JS keys layers by name in an object, so names must stay unique per tile. They do.
- **Cached unit = one layer's compressed segment.** The sidecar row per (tile, layer) holds: `layer id, 128-bit key [S 20], offset and length of the segment inside the tile blob, crc32, uncompressed length`, about 32 B. Fill runs are one row per run.
- **Tile = gzip header (10 B, fixed: mtime 0, fixed OS byte) ‖ segment₁ ‖ … ‖ segmentₖ ‖ `03 00` (empty final fixed block) ‖ crc32_combine(…) ‖ Σulen.** Cold and warm bakes run this same assembler. A reused segment is a byte copy from the previous archive (mmap), and a new one is fresh output. A tile whose layers all match comes out byte-identical to the old blob.
- Why this is valid: a sync flush ends each segment byte-aligned with no final bit set, and each segment is compressed by a fresh deflater, so nothing refers back past its start. Any inflater sees one ordinary multi-block deflate stream, which is the technique `pigz` uses [R; RFC 1951/1952].
- Alternative if M6 shows a penalty above ~2 %: whole-tile gzip. A warm re-bake must then inflate reused layers (~400 MB/s) and recompress every touched tile: Turkey ~10-15 core-s [E], planet minutes on 64 cores. That is acceptable, but it puts a decompress/recompress step on the warm path, and the segment form avoids it.

## 4. Compression

| Stored form | Archive (Turkey MVT basis: 1.59 GB gz) | Bake CPU | Service CPU | Clients over HTTP |
|---|---|---|---|---|
| none | MLT without gzip is 102-106 % of gzipped MVT [S 04]; ours (varint, no FastPFOR) likely more | 0 | compress per request, or ship ~15-30 % bigger [E] | all |
| **gzip (segments)** | MLT+gzip is 85-95 % of gzipped MVT [S 04] | deflate (section 2) | **0**: pass-through `Content-Encoding: gzip` | **all**: browsers, NSURLSession, OkHttp |
| brotli | maybe ~10 % below gzip (MVT evidence only [S 04]) | high at good levels | transcode for clients without br (OkHttp default) | browsers, iOS; Android needs work |
| zstd | between gzip and brotli [S 04] | low | transcode for iOS and Android Native HTTP | Chrome 123+, Firefox 126+, Safari 26.3+ |

- **Recommendation: gzip, as layer segments, internal compression gzip too.** Pick the level from M2 (likely 6, or 9 if it costs little). It costs the service nothing. Tiles are immutable with year-long cache headers [S 01], so the CDN serves repeats. The Native PMTiles reader (gzip or none only) stays an option for future offline files.
- **What would change it**: M2 showing zstd or brotli ≥ 15 % below gzip on *our* MLT tiles while CDN egress cost matters. Then store zstd: frames concatenate natively, so the segment design carries over unchanged, and the Go service transcodes to gzip for clients that lack zstd. If M2 shows gzip gaining < 5 % on MLT, store none and drop deflate from the bake.

## 5. Our PMTiles v3 writer

**Item outputs** (written per zoom by each work item, temp + rename, "exists = done" [S 20]):
- `data`: concatenated tile blobs in TileID order, with runs already collapsed (one blob per maximal run inside the item) and **all-fill tiles left out**.
- `entries`: `(tile_id, run, len, kind)`, where `kind` is Data or Fill(content hash), plus the content hashes of the item's first and last tiles.
- `fills`: the distinct fill blobs the item used, keyed by hash. An all-fill tile is one whose every layer unit came from coverage records; the bake knows this structurally.
- `sidecar`: rows as in section 3.

**Join, pass 1 (entries only, sequential, bounded memory):**
- Stream the entry lists in (zoom, item Hilbert) order. Item order is TileID order [S 09 §1].
- Merge a run across an item boundary when the last tile of item k and the first tile of item k+1 have equal hashes. Maximal runs are then independent of how items were grouped.
- Assign offsets. Data tiles get contiguous offsets. For a fill tile, the first occurrence in TileID order gets the next offset and is marked "insert blob here", and later occurrences point back to it, which the `clustered` rule allows.
- The global fill table holds a few thousand entries (Turkey: 3,365 distinct shared contents [M]).
- Emit entries into fixed-count leaves. The leaf size is `4096 · 2^k`, with the smallest k whose root compresses to ≤ 16,257 B. The total entry count is known before pass 1 as the sum of item counts. If the compressed root overflows, k+1 and replay.
- Leaves are compressed individually and streamed to a temp file. Memory: one leaf + the root + the fill table.
- **The archive bytes are independent of grouping** (runs merged at boundaries, a global fill table, insertion at the first occurrence), not just the tiles.

**Join, pass 2 (bytes):** write `header | root | metadata | leaves | tile data`. All offsets are known after pass 1, so the canonical order needs no back-patching. Tile data is the item `data` files copied in order, with fill blobs inserted at their marks.
- Laptop: one sequential copy (Turkey ~1.6 GB, seconds).
- Planet: ~100-150 GB, ~1-2.5 min on NVMe [E].

**Turkey evidence on dedupe** (Planetiler's archive, directories only) [M]:
- 1,716,544 addressed tiles in 1,274,522 entries and 1,235,858 contents.
- Runs save 44.4 MB (2.8 % of the 1.586 GB of data).
- Non-adjacent content dedupe saves only 4.45 MB (0.28 %), in 38,664 extra references. **Every shared blob is ≤ 512 B** (≤128 B: 29,613; ≤256 B: 8,885; ≤512 B: 164), which means fills.
- Directories: root 1,266 B, 312 leaves of 2.44 MB in total (~1.9 B per entry).
- So "runs + all-fill table" captures what a global content hash table would, without one. Planet [E]: ~0.3-1 G entries make 0.6-2 GB of leaves. A leaf is then ~150-500 k entries, about 0.3-1 MB compressed. That is fine for the Go service's 64 MiB directory cache, but a cold request fetches one such leaf first.

**Header and metadata**:
- Header: tile type `0x06`, tile compression 2 and internal compression 2, clustered 1, the three counts, zoom range, bounds and center from coverage.
- Metadata JSON (deterministic, no timestamps): `vector_layers` (id, fields and types, min/max zoom, from the profile), `name`, `attribution`, `gm:tilesetSchema`, plus the engine build id and profile hash for traceability. The spec requires `vector_layers` only for MVT [S]. We keep it because the inspectors and viewers use it.
- MLT v1 needs no external tileset metadata, because each layer is self-describing [S].

**Object storage**:
- R2 requires every part except the last to have the same size [S, Cloudflare release notes / limits]. Server-side `UploadPartCopy` of variable-size item outputs is therefore impossible there.
- On S3 it would also need re-uploads around every fill insertion and around small low-zoom sections.
- So the engine always writes a local file, and the pipeline uploads it, as `mapctl publish` does today. A cloud bake keeps item outputs on its EBS or NVMe volume, where resumability lives [S 20]. Streaming pass 2 straight into an equal-part multipart upload is a later optimisation. It would save one local write, and it is not a second format.

**Integration with the cache**: the previous archive is mmap'd read-only. Items copy matching segments from it by sidecar range. The new archive goes to a new path, followed by an atomic rename. Keeping the last N archives gives undo.

## 6. Verification at minimum cost

- **Development-time judges** (not shipped):
  - Decode every tile of a Paris bake with `@maplibre/mlt` 1.3.x (what GL JS uses), the C++ decoder (what Native uses) and `mlt-core`.
  - Compare the decoded features with the pre-encode columns: geometry, types and attributes exactly.
  - Run `pmtiles verify` and `show`, `extract` (tests clustering) on the archive.
  - Render once in GL JS (Chrome, Safari, Firefox) and in the iOS and Android simulators through the Go service. This also checks that sync-flushed gzip inflates everywhere.
- **Built-in, every bake (cheap):**
  - A read-back self-check of our own directories: sorted ids, offsets contiguous or pointing back, lengths > 0, root ≤ 16,257 B, counts consistent.
  - Inflate a sample of tiles per zoom with flate2 and check CRCs.
- **Regression (CI):**
  - Paris archive hash per engine build.
  - Determinism: two budgets and two thread counts must give identical archive bytes.
  - A memo bake must equal a clean bake byte for byte [S 20].
  - Round-trip decode of a fixed tile corpus by `mlt-core` (dev-dependency), including pathological tiles: empty attribute columns, all-null columns, multipolygons with holes, negative buffer coordinates, a single-feature layer, >127 distinct strings.
  - The decoder version is a pinned input. Re-run the judges when GL JS or Native bump `mlt`.

## 7. Size, risk, dependencies

**Owned code [E]**:

| Part | Lines |
|---|---|
| Stream primitives (varint, zigzag, delta, RLE, bool byte-RLE) | 200 |
| Frame, layer and column meta | 120 |
| Geometry column | 200 |
| Property columns and dictionaries | 200 |
| Deflate segments and gzip framing | 100 |
| Tile ID (Hilbert) | 40 |
| Header and directory codec | 160 |
| Join pass 1 | 250 |
| Join pass 2 and sinks | 120 |
| Sidecar | 100 |
| Metadata | 60 |
| Self-check | 100 |
| **Total** | **≈ 1.6 k ± 0.2 k** |

**Most likely wrong:**
1. Spec corners the prose leaves open (Present encoding, RLE header counts, zigzag on signed columns, `stream_count` rules). Mitigated by testing against the decoders actually deployed.
2. Topology implicit-length thresholds for mixed Polygon/MultiPolygon layers.
3. Root fitting and run merging at item boundaries.
4. Clustered offset rules once fill blobs are inserted.
5. Ring winding and closing after merge.
6. Service-side changes: the `.mvt` route and content type, accepting tile type 6, styles declaring `encoding: "mlt"`.

**Dependencies (rubric of 14 §7):**
- `flate2` 1.1.11 with the pure-Rust backend (`miniz_oxide` 0.9.1 or `zlib-rs` 0.6.8; M1 picks the faster), and `crc32fast` 1.5.5. Both are rust-lang or org-maintained, have very high adoption, are pure Rust and sit behind a 3-function interface. They pass the rubric. The deflate version is part of the engine build id, since its output bytes feed the keys.
- **`mlt-core` 0.22.2: not as a shipped dependency.** It is pre-1.0 with weekly releases (fails item 6) and heavy (fastpfor, fsst, geo, wide). Our subset is ~800 lines. Use it as a test judge.
- **`pmtiles` 0.28.1: not used.** Its writer hashes every tile in memory and writes leaves at the end. It has no notion of item outputs, fill insertion or a sidecar. Ours is ~700 lines and fits the join. Go `pmtiles` serves as a judge.

**Open risks:**
- Our segment-gzip trick is standard deflate but untested on our clients (M5).
- Native pre-tessellation might give a real device-side win for z15 buildings. That is unmeasured (M5). If it pays, it is one extra stream pair per polygon layer plus an owned deterministic earcut (~400 lines).

## 8. Measurements proposed (not run)

- **M1 encoder throughput** (quiet machine, ~5 min). Prototype the column-to-MLT transcription on `kernel-data` Paris (2.2 M features, 18.6 M vertices) cut into z14-15 tiles. Measure ns per vertex and MB/s on 1 and 10 threads. Repeat with deflate segments at levels 1, 6 and 9 on the `miniz_oxide` and `zlib-rs` backends.
- **M2 compression gain on real tiles** (~10 min).
  - Sample: 50 k Turkey tiles stratified by zoom, converted MVT→MLT with the `mlt` CLI and the encoding set of section 2 (or with M1's prototype once it bakes).
  - Variants: total bytes for none, gzip 1/6/9, brotli 5/9/11, zstd 3/9/19, whole-tile against segment, reported per zoom and per layer. Include MVT+gzip as the baseline.
  - Also measure decode time in Node with `@maplibre/mlt`.
- **M3 dedupe on our bake** (Turkey, during E0). Count runs, all-fill tiles, distinct fill blobs (the size of the table) and residual non-fill duplicates against the Planetiler figures above. Repeat on a Europe-sized coverage to check that the table stays in the thousands.
- **M4 join** (Turkey). Measure pass-1 time and peak RSS, and pass-2 MB/s. Extrapolate to planet entry counts; confirm leaf sizes and root fit.
- **M5 clients**: segment-gzip tiles through the Go service on GL JS (3 browsers), iOS 7.0 and Android (one session). On a mid-range phone, measure Native tile parse+layout time for z15 building tiles with and without `NumTriangles`/`IndexBuffer`.
- **M6 segment penalty**: from M2, segment against whole-tile gzip on Turkey. Adopt segments if the penalty is ≤ 2 %.
