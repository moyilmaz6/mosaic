> Kiln history. It says nothing about Mosaic; `plans/mosaic.md` is the north star for the renderer.

> Kiln history. Mosaic agents do not read this file; `plans/pipeline.md` is the index.

Base: `main` at 026b4a3. Read `AGENTS.md` (Principles, Trade-offs) and `plans/profile-engine.md` (Hard constraints,
Architecture) first. Decisions and measurements: `plans/issues-wave1.md` sections "Decisions", "Italy measurement",
"Union investigation".

## Rules for every piece

- Principles hold (own the code, no new crates, small and specialized, modern Rust); follow the surrounding style.
- One pipeline, one build: anything optional is a config switch, never a debug/release difference.
- Determinism: each tile is a pure function of store + profile; ingest output does not depend on thread count.
- Byte-identical output is never a goal; output may change wherever accuracy holds.
- Comments: at most one line at an API boundary whose behaviour isn't obvious. No new tests, no docs.
- Done when `cargo build --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check` and
  `cargo test --workspace` pass.

## Shared names (fixed; every piece builds to these)

- Job `[ingest]`: `cache = false` (bool, default false) keeps downloaded byte ranges on disk; `columns = "profile"`
  (default) or `"all"`.
- Job `[resources]`: `cache_dir` (path) where the byte-range cache lives.
- Job `[bake]`: `check_union = true` (bool, default true) runs the post-union validity check.
- Store column `country`: ISO 3166-1 alpha-2 code of the feature's country, for every feature of a dataset whose
  profile reads it. Hierarchy columns (`division` only): `country_name`, `country_id`, `region_name`,
  `region_id`, `county_name`, `county_id`, `locality_name`, `locality_id`; Overture's own `region` (ISO 3166-2
  code) keeps its name and meaning.
- Profile: `languages = [...]` (top level); `[transliteration]` holds the tables and the country -> table map;
  expression built-in `transliterate(text, country)`; output columns `name`, `name:en`, `name_script`.
- Dataset ingest setting `simplify = "dp" | "vw"`.
- Layer setting `smooth` (off by default).

## B. Byte-range cache and profile-aware ingest (decisions 4, 5; issues #7 rest, #9)

Goal: `columns = "profile"` ingests only the datasets/columns the bound profile can read (+ key columns); `cache = true`
keeps every downloaded byte so the next ingest of the same files reads it locally, footers included, with no request.
Adding one column re-ingests and downloads only that column's chunks. An interrupted ingest reruns cleanly. Plus four
stage guards to measure held-type phase barriers on a fully warm re-ingest.

Findings: ingest settings already hold the column list; `DatasetManifest.attributes`/`absent` record what was
ingested; `IngestSettings::canonical()` feeds the fingerprint (`cli/src/run.rs` `ingest_fingerprint`). So profile-aware
ingest is one pure function: settings ∩ profile reads -> narrowed `IngestSettings`; no store format bump. Bind compiles
every layer `let` (`expr/src/compile.rs` `ensure_let`) and fails on a name the store lacks, so the derivation records
the names the compiler *resolves* per dataset (like bake's `used` cells), unused lets included. Settings paths, store
names and profile names are the same dotted leaf paths (`names.common.en` resolves to slot `names.common`). A parquet
leaf is one column chunk per row group (`ColumnChunkMetaData::byte_range()`, dictionary page included), so the cache
unit is the column chunk; coalescing only decides how chunks are requested, and partial overlaps can't happen.
Parquet 60.1.0 opens a file with `get_read(len − 8)` (the footer tail: metadata length + magic) and then
`get_bytes(metadata)`; today `Handle::Remote::get_read` streams through the uncached `RangeReader`, so both footer
reads must go through the cache or a warm re-ingest still makes one request per file.
Range attributes shape line geometry: `strokes.rs` `prepare` inserts a grid vertex at every boundary of every stored
range attribute (`insert_boundaries`) before it takes the end directions (`away`) that pair ends at junctions, and
centre lines inherit those tuples. So a "profile" store, which drops unread range attributes, differs from an "all"
store on line datasets with such boundaries: stored boundary vertices, and through them `length_m`, part size and DP
keep-zooms by sub-grid amounts. Stroke choice does not differ, because A step 0 takes `away` from source vertices.
Every other dataset stores the same.
`StoreBuilder::create` makes `base/`, `derived/` before the manifest, which `run` writes last, so a killed ingest
leaves a directory that `clear_store` refuses ("not empty and not a store").

New names:
- `kiln_core::Resources.cache_dir: Option<PathBuf>`; counters `SourceBytesNetwork` "source.bytes.network",
  `SourceBytesCache` "source.bytes.cache".
- `kiln::job::JobIngest.cache: bool` (default false), `JobIngest.columns: IngestColumns { #[default] Profile, All }`
  (serde lowercase).
- `kiln_ingest::IngestOptions.settings: IngestSettings` (replaces `Option<PathBuf>`; checked, possibly narrowed) and
  `cache: bool`.
- `kiln_overture::LogicalSchema::stored(&self, slot) -> Option<&'static str>` (None for zoom, roles, fact, scale).
- `kiln_profile::Profile::reads(&self, registry: &Registry, keys: &Keys) -> Result<BTreeMap<DatasetId,
  BTreeSet<String>>, ProfileError>` (every dataset in any `from`, even if empty); computed, never stored on `Profile`.
  `typed::Compiled.reads: BTreeSet<&'static str>`.
- `kiln_settings::IngestSettings::for_profile(&self, reads) -> IngestSettings`.
- `crates/ingest/src/cache.rs` (new): `pub(crate) struct Cache` with `open(root, release)`, `get(file, range) ->
  Option<Bytes>`, `put(file, start, bytes)`, `etag(file, seen) -> Result<()>`, `json(url)`/`put_json`, `size()`.
- `remote::Remote { cache: Option<Cache>, network: AtomicU64, cached: AtomicU64 }`, held as `Arc<Remote>` in
  `IngestCtx`, `OpenFile`, `HttpFile`; no global state.
- `plan::release`, `plan::is_release` become `pub(crate)`.
- `kiln_store` private const `PARTIAL = ".partial"`: marker of a store being written.
- Stages `ingest.held.map`, `ingest.held.twins`, `ingest.held.write`, `ingest.held.verify`.

Cache layout:
```
<cache_dir>/<release>/stac/<blake3(url)>.json          collection and item documents (never catalog.json)
<cache_dir>/<release>/<blake3(url ‖ len), 32 hex>/url  source URL
                                                 /etag   first ETag seen (linked into place, never replaced)
                                                 /<start>-<len>             one column chunk or footer read
                                                 /.<start>-<len>.<pid>.<n>  temp, renamed into place
```

Steps:
1. core: `Resources.cache_dir`, two counters.
2. overture: `LogicalSchema::stored(slot)` maps `COLUMNS + i` to `spec.columns[i].path` and derived slots to names.
3. profile: in `typed::compile`, wrap each `UnionSchema::new(&members, at)` in a private `Recording { schema, own,
   read: RefCell<BTreeSet<&'static str>> }`; `slot()` delegates and records `own.stored(slot)` unless NULL/role;
   return the names in `Compiled.reads`. `Profile::reads` runs `typed::compile` over `self.layers` with `self.tables`,
   `self.lets` and the given keys and unions `Compiled.reads` per dataset; `compile_with` ignores them. Nothing is
   cached on `Profile`, so a `BakeProfile::Compiled` compiled against other keys, or whose public layers were edited
   after compiling, yields the reads of what is baked, against the job's keys. Knob units need nothing.
4. settings `for_profile`: per native dataset `id`, R = union of `reads[d]` for reads with `d.source() == id`. Keep
   the dataset iff some such read exists. Filter `attributes`/`range_attributes` to R keeping order; `label` only if
   `id.label()` is read; `centre` only if `id.centre()` is read or R has `split_zoom`/`gap_m`. Build with
   `..ds.clone()` so fields added by other pieces carry through. `store`, `limits` (incl. `shared_stretches`), `key`,
   `where` unchanged.
5. ingest cache: `Cache::open` checks `plan::is_release(release)` (else error "`cache = true` needs a source whose last
   URL segment is a release id, e.g. 2026-11-18.0"; this also rules out an empty or `..` segment), creates
   `<root>/<release>` and fails early if unwritable. `get` = `fs::read`, length mismatch is a miss (the re-fetched
   piece is renamed over it). `put` = temp file next to the target then `rename`; on write error one note, set
   `failed`, stop caching, ingest goes on. `etag(file, seen)`: write a temp, `fs::hard_link` it to `etag` (atomic,
   never replaces); on `AlreadyExists` read the winner; a different value errors ("source file changed since it was
   cached; remove <dir>"). `size` walks the dir and
   removes dot-temps (`.<start>-<len>.<pid>.<n>` only) older than one hour. A local `Source::Dir` never caches (one
   note).
6. `remote.rs`: `HttpFile { url, len, remote }`; `read` is network-only and adds to `network`. Before returning
   bytes it requires status 206 with `Content-Range: bytes {start}-{end}/{len}` exactly (`len` = the listing's
   `file:size`; else error "range response does not match <range> of <len> bytes") and the body length check as
   today, then `cache.etag` when the response has an ETag; nothing reaches `put` before these pass. `read_cached(start,
   len)` = `get` or `read` + `put` (footers). `Fetch::new(file, wanted, pieces)` with `pieces` = every column chunk of
   the row group: look up wanted chunks (count `cached`), coalesce only misses with `COALESCE_GAP`, store every piece
   wholly inside a response, return one `(start, Bytes)` per wanted chunk in start order (misses are zero-copy slices).
   Cache off = same path with no lookups/puts. STAC collection/item JSON via `cache.json`.
7. `source.rs`/`plan.rs`: `OpenFile.remote`; `Handle::Remote::get_read(len − 8)` (the footer tail) and `get_bytes`
   use `read_cached`, so opening a file on a warm cache makes no request; `OpenFile::read(rg, mask, None)` on a
   remote file runs that row group's `Fetch` on the caller's thread, so a direct read (C's `country.rs`) goes through
   the cache like a prefetched one. `RangeReader` stays only as the network fallback for an offset no fetched chunk
   holds. `Prefetcher::new` passes `open.chunks(rg, &file.mask)` and `open.chunks(rg, &ProjectionMask::all(..))`;
   `list_files` takes `&Remote`.
8. `ingest/src/lib.rs`: `run` uses `opts.settings` (no `load_settings`); build `Remote` before the plan; after
   `write_store` set the two counters and `run.add_disk(cache_dir, cache.size())`; wrap each of the four
   `write_held_types` phases in `run.stage("ingest.held.<phase>")`.
9. cli: `job.rs` new fields; `validate`: `cache = true` without `cache_dir` is an error; resolve `cache_dir` against
   the job file like `work_dir`; after resolving, `cache_dir` and `store` may not contain one another (lexical, on
   `std::path::absolute`), so a rebuild can't delete the cache and a first run can't refuse its own store. `run.rs`
   `execute`: `reads = profile.reads(registry, &keys(settings))` for every `BakeProfile` variant; `settings = match
   columns { Profile => loaded.for_profile(&reads), All => loaded }`; the fingerprint hashes these effective settings
   (reuse only on equality; B1 settled). `explain_with`: with `[ingest]`, print an "ingest columns" header (the
   effective settings per dataset); a read name the effective settings list but the manifest lacks and its `absent`
   doesn't cover prints "store lacks …; `kiln run` re-ingests" and stops before bind; a name in `absent` keeps bind's
   "the release has none" error (another ingest can't fix it); a name the settings don't list keeps bind's "add it to
   the attributes" error.
10. store: `StoreBuilder::create` checks ownership as today (non-dot entries need `manifest.toml` or `PARTIAL`), then
   writes `PARTIAL` before removing or creating anything; `finish` removes it after the manifest is written. So an
   interrupted ingest (cold or rebuild, at any point) leaves a directory the next `create` clears, and a directory that
   was never a store is still refused.

Determinism: cached pieces are exact, length-checked bytes of immutable ranges whose response named the exact range,
file length and first ETag; narrowed settings keep order; `Fetch` returns start order. The store is a pure function of
the effective settings, source and bbox, and reuse needs the same fingerprint, so a job's output never depends on
which store existed before. A "profile" store bakes the same tiles as an "all" store except on line datasets where an
unread range attribute has boundaries (inserted vertices, and through them `length_m`, part size and DP keep-zooms by
sub-grid amounts; stroke choice is the same, by A step 0); a profile
that reads every listed range attribute bakes the same tiles from both (metadata `store_root` differs).

Edge cases: a read name not in settings -> bind error as today; a listed column the release lacks is recorded `absent`
(no re-ingest loop); a layer reading only `water.polygon.label` keeps `water.polygon` with `label = true`; a dataset
the profile reads but settings omit is not ingested (explain shows it); bake-only jobs unchanged; the cache flag is not
in the fingerprint; "latest" resolves to a release URL, so it caches, but a moved "latest" is a cold cache and
`catalog.json` always needs the network (pin `source` to run offline); a source whose last URL segment isn't a release
id can't cache; concurrent runs may download a piece twice (atomic renames, identical bytes) and agree on one ETag
(hard link); a crash leaves only dot-temps in the cache and a `PARTIAL` store; power loss can leave an unsynced piece
empty or short, which the length check treats as a miss; disk full -> note, caching stops; coalescing across cached
gaps may re-download up to `COALESCE_GAP` per gap; a server that ignores `Range` (200) is an error, not a cached
file; no eviction (remove an old release dir; the report shows size).

Verification: static checks. Runs (1)–(4) on B's branch before the stage-1 merge, on the home server, Italy, `source`
pinned, `cache = true`, `columns = "profile"`, `cache_dir = ~/kiln-measure/cache`; they compare only same-build
outputs or B against main's Italy store (B changes no ingest bytes for the same settings). (1) cold run, `kill -9`
once its first shard file appears under `base/`, rerun to completion: no refusal; record `source.bytes.network` (both
runs) vs `/proc/net/dev` delta and vs the 21.7 GB "all" figure, cache size, ingest wall/CPU, store size vs 16 GB.
(2) same job: "ingest skipped". (3) same job with `store` set to a new empty dir (a forced, fully warm re-ingest):
`source.bytes.network` = 0; `kiln-check same` store (1) vs store (3): zero findings (same build, so equal
`engine_build`; checks the cache bytes and the crash recovery). This run measures the barriers: `ingest.held.*`
stages (wall, cores) with `vmstat 1`. (4) a probe profile = default + one roads attribute per segment range
attribute the default doesn't read (`subclass_rules`, `road_surface`, `level_rules`, `names.rules`): re-ingest;
network bytes ≤ those leaves' chunk bytes in the planned row groups (DuckDB `parquet_metadata`), cache ≈ (1) plus
them; bake it, and bake main's Italy store with B's build and the probe profile (bake-only job); `kiln-check same`
on the two archives: the only finding is `metadata store_root`. After the merge, the stage's integrated Italy run
uses these settings.

Decision 4 follow-up: run (3) is network-free, so its held-phase numbers answer decision 4. A phase's cores are the
process's (plain shards overlap it), which is the idle-core measure itself. If any `ingest.held.*` phase longer than
5% of ingest wall runs below threads − 1 cores, or `vmstat` shows a one-core tail in the phase that runs strokes
(dataset `strokes.cpu_s` close to that tail's wall), phase overlap / parallel `match_cell` goes into wave 3;
otherwise the rest of #7 is closed with the numbers recorded in `plans/issues-wave1.md` "Italy measurement".

Files: `core/src/resources.rs`, `core/src/counts.rs`, `overture/src/schema.rs` (C adds derived names; `stored` must
return them), `profile/src/typed.rs`, `profile/src/profile.rs` (D changes `Profile`), `settings/src/ingest.rs` (C adds
a `for_profile` rule; E adds a `DatasetSettings` field), `ingest/src/cache.rs` (new), `ingest/src/remote.rs`,
`ingest/src/source.rs`, `ingest/src/plan.rs` (C), `ingest/src/lib.rs` (A adds `ingest.held.chain`; C manifest; E simplify),
`ingest/Cargo.toml` (`blake3.workspace = true`, already in the lockfile), `store/src/build.rs` (A), `cli/src/job.rs`
(F adds `check_union`), `cli/src/run.rs`.

Decided in planning: `cache_dir` required when `cache = true` (no platform default); STAC docs cached (pinned cached
ingest runs offline); ETag checked on every response; phase barriers get only the four stage guards. Decided in
revision: pieces wholly inside a response are stored (B2; decision 4 keeps downloaded bytes); durability is the length
check alone, no fsync or hash (B3); range boundaries come only from stored range attributes (inserting boundaries of
unread ones would download their value, variant and `between` leaves). B1 settled by the owner: reuse on
equality (step 9).

## H. MLT size, the rest (decision 8: FSST, FastPFOR, f32)

Goal: smaller tiles on the wire (tiles are stored uncompressed). Our own FSST and FastPFOR encoders, each chosen per
column/stream only when strictly smaller (like wave 1's plain/dictionary and varint/RLE choice); an explicit f32 column
type. Every tile still decodes with `@maplibre/mlt` 1.3.0 and `kiln-check same` (mlt-core 0.22.2). Shared dictionaries
are not built; `name:en`-only-when-different is piece D.

Decoder facts (1.3.0 dist and mlt-core 0.22.2):
- FSST decodes in 1.3.0 **only combined with a dictionary** (missing codes stream -> "Incomplete FSST dictionary").
  Layout, fixed order (mlt-core `root01.rs` `parse_str_column` is positional), plus present stream when nullable:

  | # | stream | kind | encoding | numValues | payload |
  |---|---|---|---|---|---|
  | 1 | symbol lengths | `0x35` | `int_stream` | symbol count | 1..=8 per symbol |
  | 2 | symbol table | `0x15` | raw | symbol count | symbol bytes concatenated |
  | 3 | dictionary lengths | `0x36` | `int_stream` | entries | uncompressed byte length per distinct string |
  | 4 | compressed corpus | `0x11` | raw | entries | FSST codes; 255 = next byte literal |
  | 5 | codes | `0x22` | `int_stream` | values | dictionary index per present feature |

  At most 255 symbols (codes 0..254), each 1..=8 bytes. Stream count varint `!full + 5`. Plain stays `0x30, 0x10`,
  dictionary stays `0x36, 0x22, 0x11`.
- 1.3.0 decodes an FSST dictionary lazily, on the first value read (`stringFsstDictionaryVector.js`
  `getValueFromBuffer`): a tile that parses proves nothing about its FSST strings until every value is read.
- FastPFOR: encoding byte `0x01` (plain), `0x41` (componentwise delta) or `0x61` (RLE). 1.3.0 reads it only for 32-bit
  streams. Can use it: geometry types, geometry/part/ring lengths, string lengths and codes, INT_32 data, vertices.
  Cannot: `COL_LONG_ID` ids (UINT_64), INT_64 columns, booleans, present streams.
- RLE + FastPFOR (`0x61`): header as `0x62` (runs and expanded count after the byte length); payload = FastPFOR of the
  run lengths then the run values, numValues = 2 × runs. Both decoders run the logical step after any physical one:
  1.3.0 `integerStreamDecoder.js` `decodePhysicalLevelTechnique`, then the RLE arms of `decodeUnsignedInt32`,
  `decodeSignedInt32` and `decodeLengthToOffsetBuffer`; mlt-core `decode_ints` (`decode_bits`, then `logical_decode`).
- Vertices: the values are the zigzag componentwise deltas `(dx, dy)` carried across every ring, line, part and feature
  in `order`, never reset (today's loops in `point_geometry`, `line_geometry`, `polygon_geometry`). `0x42` writes them
  as varints, `0x41` as FastPFOR over the same u32 sequence; numValues = 2 × vertices either way. No RLE for vertices.
- FastPFOR wire format = `Composition(FastPFOR<256>, VariableByte)` as u32 words, **big-endian** on the wire, byte
  length a multiple of 4. `w[0]` = `aligned = n - n % 256` (written even if 0). Then pages of ≤ 65,536 values: `whereMeta`
  (1 + packed word count); packed blocks (256 values, low `b` bits LSB-first into `8*b` words; `b = 0` nothing,
  `b = 32` copy); `byteSize`; byte container zero-padded to 4, little-endian within each word, per block `b`,
  `exceptionCount` (≤ 255) and if > 0 `maxBits` then one position byte per exception; a bitmap word (bit `w-1` per
  exception width `w` in 2..=32 used); per width ascending a `size` word then `ceil(size*w/32)` words of `v >> b`
  LSB-first. Width `maxBits - b == 1` is stored nowhere (decoder ORs `1 << b`). Tail `aligned..n` as VariableByte
  (7 bits per byte LSB first, the **last** byte of each value has 0x80), packed little-endian into words, zero-padded.
  numValues = n.
- f32: column type `0x18`, nullable `0x19`; data stream `0x10`, raw, 4-byte little-endian f32s.

Files and names:
- `crates/mlt/src/pfor.rs` (new): `pub(crate) struct Pfor { words: Vec<u32>, container: Vec<u8>, exceptions: [Vec<u32>;
  33] }`, `encode(&mut self, values: &[u32]) -> &[u32]`. Per block, `b` by Lemire's exact cost: from `maxb` down to 0
  (stop past 255 exceptions), bits = `256*b + (exc>0 ? 8 + exc*(8 + maxb-b) - (maxb-b==1 ? exc : 0) : 0)`; first minimum
  (ties to larger `b`).
- `crates/mlt/src/fsst.rs` (new): `pub(crate) struct Fsst` (symbols `Vec<u64>` LE, `lens: Vec<u8>`, first-byte code
  index longest first, `counts: [u32; 512]`, `pairs: Vec<u32>`, `cands: Vec<(u64, u8, u64)>`, sample, `corpus`);
  `build(&mut self, bytes, strings: impl Iterator<Item = Range<u32>>)`; accessors `symbol_lens()`, `symbol_bytes()`,
  `corpus()`.
- `crates/mlt/src/encode.rs`:
  - Constants `COL_F32 = 0x19`, `SYMBOL_LENGTHS = 0x35`, `FSST_TABLE = 0x15`, `FASTPFOR = 0x01`,
    `COMPONENTWISE_DELTA_PFOR = 0x41`, `RLE_FASTPFOR = 0x61`. `EncodeScratch` gains `pfor: Pfor`, `fsst: Fsst`,
    `layouts: [Vec<u8>; 3]`, `lens: Vec<u32>`, `deltas: Vec<u32>` (vertex deltas), `runs: Vec<u32>` (run lengths then
    run values).
  - `int_stream(out, buf, pfor, runs, kind, &[u32])`: the candidates are {plain, RLE} × {varint, FastPFOR}: `0x02`,
    `0x62`, `0x01` (from 256 values), `0x61` (from 2 × runs ≥ 256; `runs` filled only then). Each is sized as the whole
    stream (header with RLE counts, payload; FastPFOR payload = 4 × words); smallest wins, ties in that order.
    FastPFOR below 256 values provably loses: `aligned = 0`, so its payload is the VariableByte tail (as many bytes as
    the varints) plus the header word, rounded up to 4.
  - `vertex_stream(out, buf, pfor, &[u32])`: `0x42` varint vs `0x41` FastPFOR (from 256 values) over the one `deltas`
    slice; ties varint. The three geometry functions fill `deltas` with the loop they have today, then call it.
  - `long_stream(out, buf, kind, &[u64])`: varint or RLE as today, for ids and INT_64 data.
  - Types, lengths, codes and INT_32 data move to u32 (INT_32: zigzag32 of the narrowed value, the same number as
    today's zigzag64).
  - `property` Str writes each layout (plain, dictionary, FSST) into its own `layouts` buffer and appends the shortest
    (ties plain, dictionary, FSST); `STREAM_HEADER` estimate deleted. FSST is not trained when the dictionary corpus is
    empty or `corpus - corpus.div_ceil(8) <= 10`: codes take ≥ 1 byte per ≤ 8 input bytes, the two extra streams cost
    ≥ 5 bytes each, and at that corpus size every header varint is one byte in both layouts, so FSST cannot be smaller.
    The bound is exact; there is no tuned cutoff.
  - F32: presence, then the f32 stream: `(f64::from_bits(x) as f32).to_le_bytes()` (exact: values arrive rounded).
- `crates/mlt/src/lib.rs`: `mod fsst; mod pfor;`, `OutType::F32` (values are f64 bits of a value already rounded to
  f32), `field_type` F32 = "Number".

f32 in the profile, one attribute model from source to bind:
- `crates/profile/src/source.rs`: `pub struct Attribute { pub expr: String, pub ty: Option<ColumnType> }`,
  `#[serde(rename_all = "lowercase")] pub enum ColumnType { F32 }`; `LayerSource.attributes: Vec<(String, Attribute)>`.
  TOML: `height = "height_m"` or `height = { expr = "height_m", type = "f32" }`. Both load into the one struct (a string
  is `ty: None`; a table needs `expr`, may have `type`, rejects other keys), so equality never depends on the form.
  `ordered` becomes generic over the value (`lets` keep `String`). New `attributes_out`: when no attribute of the layer
  has a type, each is written as its expression string (today's output); otherwise every attribute of that layer is
  written as a table (`[layer.attributes.<name>]`, `expr`, and `type` when set). toml 1.2.1 writes a table's
  table-valued keys after its string keys (checked: string, typed, string comes back string, string, typed), so mixing
  forms would reorder columns and break `to_toml`'s "loads back to an equal `ProfileSource`"; all tables keep document
  order.
- `crates/profile/src/profile.rs`: `Layer.attributes: Vec<(String, Attribute)>`, moved from the source as `merge` and
  `label_grid` are. `layer_unit`: `ty: Some(F32)` -> `unit.output(name, Type::Float, &a.expr)` (Int widens; Str/Bool is a
  compile error at load); otherwise `output_any` as today. `typed.rs` `render` and `example.rs` read `.expr` and the
  names as before. `builder.rs`: `attribute(name, expr)` unchanged (`ty: None`), new `attribute_f32(name, expr)`.
  `lib.rs`: re-export `Attribute`, `ColumnType`.
- `crates/bake/src/bind.rs`: in `compile`, an attribute with `ty: Some(F32)` maps to `OutType::F32` (its output is
  Float). The empty-dataset path (`shape.datasets.is_empty()`) labels it `OutType::F32` too and the rest `Str` as today,
  so TileJSON lists an f32 attribute as "Number" whether or not its datasets are in the store.
- `crates/bake/src/attrs.rs` `Columns::fill`: an F32 column stores `y = x as f32` as `(f64::from(y) + 0.0).to_bits()`,
  null when `y` is not finite (`|x|` beyond the f32 range; expressions already turn non-finite floats into null);
  `+ 0.0` folds an underflowed `-0.0` into `0.0` as `eval` does for f64. Rounding at fill means merge and order see the
  written values.
- `crates/bake/src/order.rs`: `F64 | F32` share the `total_cmp` arm.

FSST training (paper's method, deterministic): input = the column's distinct strings in first-use order (wave 1's
dictionary entries); sample = all if ≤ 16 KiB, else every k-th entry, `k = ceil(total / 16 KiB)`. Five generations from
an empty table: parse each sample string greedily (longest symbol via the first-byte index and a masked 8-byte load;
no match -> pseudo-code `256 + byte`); count codes and in-string pairs `prev << 9 | code`; candidates = each used code's
symbol (gain count*len) and, if g < 4, each pair's joined symbol cut to 8 bytes (gain pair count*len); pairs counted by
sort + runs (no HashMap: random seed); merge duplicates by sorting (len, bytes); keep top 255 by (gain desc, len desc,
bytes asc). Final pass: compress all entries, drop unused symbols (parse unchanged), order kept symbols by (len desc,
bytes asc) and remap codes (symbol-length stream ≤ 8 runs). Corpus = 1 byte per code + 2 per escape.

Determinism: pure functions of the unit; fixed total orders for ties; no hashing, randomness or cross-call state;
sample by stride.

Edge cases: empty strings (entry of length 0; all-`""` column skips FSST); single-value columns (size decides); tiny
streams (no FastPFOR below 256 values, no RLE+FastPFOR below 128 runs; FSST bound); streams over 65,536 values (several
pages); values with bit 31 set (`b = 32`); byte 0xFF escaped; INT_64/ids never FastPFOR; f32 underflow to `-0.0` folded;
an f32 column whose every value in a unit overflows has no value and is left out of the frame like any empty column.

Verification. Build writes no tests and no spec-decoder code (owner's test rule).
- Static checks.
- Proposed tests, for the Review to put to the owner as one strict wire contract (Follow-up writes them if approved):
  the spec decoder in `crates/mlt/src/tests.rs` extended from the format above (BE words, pages, byte container, bitmap,
  exceptions, VariableByte tail, all words consumed; `0x01`, `0x41`, `0x61`; the 5-stream FSST layout in positional
  order with escape 255; `0x18`/`0x19` to `Value::Float(f64::from(f32))`), and one round trip whose fixture reaches a
  partial last block, more than 65,536 values in one stream (a second page), values with bit 31 set (`b = 32`,
  exceptions with `maxBits = 32`), width-1 exceptions, RLE+FastPFOR, vertices across several parts and features, FSST
  escapes, byte 0xFF and empty strings, f32 rounding and overflow to null; plus `to_toml` reload equality for a
  string, typed, string attribute list. Today's 3-feature fixtures reach none of these; a ~600-point fixture reaches
  only a partial block.
- Home server, on H's branch before the stage-1 merge, so A's and F's geometry changes and B's narrowed store stay out
  of the comparison: one store per bbox (Rome, then Italy), ingested once with main 026b4a3; main and H each bake it
  (bake-only jobs).
  1. `kiln-check same` main vs H: zero findings (mlt-core 0.22.2; the default profile declares no f32, so the new
     encodings must be lossless).
  2. Scratch `decode.mjs` (`@maplibre/mlt` 1.3.0, ESM resolve hook) decodes every tile and reads each layer's name and
     extent and each feature's id, geometry and every property in column order with nulls explicit (forcing the lazy
     FSST dictionaries), writing one digest per tile. Main's and H's digests are identical. Main writes only
     plain/dictionary/varint/RLE streams, so this proves 1.3.0 reads `0x01`, `0x41`, `0x61` and FSST back to the same
     values, vertices included.
  3. Scratch `tally` (outside the repo; mlt-core 0.22.2 `Layer01::for_each_stream`) counts H's streams per (stream
     type, encoding) and reports the largest FastPFOR stream. FastPFOR on lengths/codes, `0x41` on vertices and FSST
     must each occur; `0x61` is reported. A stream over 65,536 values means 1 and 2 decoded a second page. An encoding
     that never occurs is named in the report; its proof then rests on the proposed tests.
  4. H bakes at two thread counts: identical per tile.
  5. Report archive size before/after (Italy 2.8 GB), `bake.ns.encode` and bake wall/CPU before/after (training and
     trial cost), `decode.mjs` time before/after.
- f32 (Rome, same store): scratch profiles P0 and P1 = the default plus, on buildings, attributes in this order:
  `height` (as default), `h = "height"` / `h = { expr = "height", type = "f32" }`, `h_big = "height * 1e39"` / the same
  typed, `min_height` (as default). P1 also has one layer with a typed attribute `from` a dataset the store lacks.
  (a) Scratch program: load P1, `to_toml`, load again: an equal `ProfileSource`, attributes in source order.
  (b) Bake both. `decode.mjs` digests are equal except `h` = `Math.fround(P0.h)` wherever P0 has it, and `h_big` is null
  exactly where `Math.fround(P0.h_big)` is infinite (a tile where all overflow drops the column); 1.3.0 returns a float
  vector for `h`. (c) `kiln-check same` P0 vs P1: only `h`/`h_big` column-kind findings (it stops comparing a layer's
  values at a kind change, hence b). (d) P1's TileJSON lists `h`, `h_big` and the empty layer's attribute as "Number".

Files: `crates/mlt/src/{encode,lib}.rs`, new `fsst.rs`, `pfor.rs`; `crates/profile/src/{source,profile,typed,example,
builder,lib}.rs`; `crates/bake/src/{bind,attrs,order}.rs`. Nobody else touches `crates/mlt`. B (same stage) edits
`typed::compile`, H only the attribute lookup in `typed::render`. D (stage 3) builds on `Attribute`.

## D. Names: local + English + script, transliteration as data (decisions 6, 8b; issue #5)

Goal: in a profile that sets `languages`, every named feature gets `name` (local, unchanged), `name:en` (Overture's
English, else `transliterate(name, country)`, else nothing; written only when it differs from `name`) and
`name_script`. Each further `languages` entry adds `name:<lang>` from Overture only. English has a fixed role whatever
the list order: it is the only column transliteration fills and the fallback every other language falls back to.
Tables are profile data under `[transliteration]` (inline or an included file); the engine holds no language or
country list. Everything evaluates at bake, so a table edit is bake-only (Principle 2; ingest precompute rejected).

Cost: `transliterate` runs per shown feature per tile (`Columns::fill`, `bake/src/attrs.rs`), at most once per row
(it sits in a generated let, and the evaluator caches lets and evaluates `??` lazily), and only when the local name
is non-null, `names.common.en` is null, the country has a table and the name has a non-ASCII byte (ASCII returns the
input slice). One binary search over ~40 first characters plus at most ~26 rules for one character (Greek α), ~0.3–0.7
µs per name; a country bake is under 0.5 CPU-s. `name_script` depends only on `name` (never splits a merge);
`name:en` splits a line span only where name or country changes. Both are dictionary/FSST-eligible; `name:en` only
where it differs. The Greek, Bulgarian and Ukrainian tables output plain ASCII.

New names:
- `kiln_expr` (public): `enum Position { Anywhere, Initial, Final }`; `struct Transliteration` (`Debug`, `PartialEq`),
  `Transliteration::new(rules: impl IntoIterator<Item = (&str table, Position, &str from, &str to)>, countries: impl
  IntoIterator<Item = (&str code, &str table)>) -> Result<_, String>`; implements `Function` `transliterate(Str, Str) ->
  Str`. Layout per table: `starts: Vec<(char, u32, u32)>` sorted, `rules: Vec<Rule { rest: Box<[char]>, to: Box<str>,
  at: Position }>` ordered by key length desc then Initial, Final, Anywhere; `letters: Box<[char]>` sorted (the
  table's letters: characters with a one-character letter key in `map`); `countries: Vec<(Box<[u8]>, u32)>`
  uppercased, sorted.
- `Unit::transliteration(&mut self, t: Arc<Transliteration>) -> &mut Self` (field `Option<Arc<Transliteration>>`).
- Builtins: `script(Str) -> Str` (Unicode script name of the majority of letters: Latin, Greek, Cyrillic, Armenian,
  Georgian, Hebrew, Arabic, Devanagari, Thai, Hangul, Hiragana, Katakana, Han; ties by this order; null if none);
  `nullif(Str, Str) -> Str` (SQL semantics: null when both are equal strings; the first argument when the second is
  null).
- `kiln_profile` source (serde, `deny_unknown_fields`): `ProfileSource.languages: Vec<String>`,
  `ProfileSource.transliteration: Option<TransliterationSource>`; `TransliterationSource { include: Option<String>,
  countries: BTreeMap<String, String>, tables: BTreeMap<String, TransliterationTable> }`; `TransliterationTable { map,
  initial, #[serde(rename = "final")] word_final }` (each `BTreeMap<String, String>`).
- `Profile.transliteration: Option<Arc<Transliteration>>` (`languages` is expanded into lets and attributes, not
  stored).

`languages` expansion (new `crates/profile/src/names.rs`, `expand(layer, languages, shared, translit: bool)`), for
every layer with an attribute `name` when `languages` is non-empty:
- `languages` entries are 2–3 lowercase ASCII letters, no duplicates, and the list contains `en` (else "languages must
  list en: name:en is the column every other language falls back to"). List order sets only the column order.
- `name` must be a bare let reference `L` (`name = "name"`), else error "languages: attribute name must read a let, as
  in name = "name"; move its expression into [layer.let]". Error if the layer already defines `name:<lang>` or
  `name_script`, or if the layer or the shared lets already define a let `L_en` (for `L = name`: `name_en`; "languages
  generates let name_en; rename yours").
- Generated, in this order, the let first in the layer's lets and the attributes right after `name`:
  - let `L_en`: `has(L) ? squash_spaces(names.common.en) ?? transliterate(L, country) ?? L : null` (without
    `[transliteration]` the `?? transliterate(...)` part is omitted, so `country` isn't read). This is exactly what
    the app shows an English reader: decision 6's "Overture English, else transliteration, else local".
  - `name:en`: `nullif(L_en, L)`.
  - `name:l` for each other entry `l`, in list order: `has(L) ? nullif(squash_spaces(names.common.l), L_en) : null`.
    `name:l` is left out exactly when the app would show the same text without it, since `coalesce(name:en, name)`
    equals `L_en` (an explicit `names.common.l` equal to the local name is kept whenever `L_en` differs from it).
  - `name_script`: `script(L)`.
- App contract: show `coalesce(name:<lang>, name:en, name)`; show `name` alone to readers of `name_script`.

Table format (`examples/transliteration.toml`, included by the profile; path relative to the profile file; inline
`countries`/`tables` may sit beside it, a name defined twice is an error):
- Keys are lowercase source text of 1–8 characters: either all letters (`char::is_alphabetic`) or exactly one
  non-letter character (apostrophes). Values are the output, lowercase. Longest key wins; `initial` keys match only at
  a word start, `final` keys only where the key ends a word; at equal length `initial`, then `final`, then `map`.
- A table letter is a character with a one-character letter key in `map`. A non-letter key matches only between two
  table letters, and only there is it inside a word; elsewhere the character is copied and ends the word. A word is a
  run of letters and such in-word non-letters. So Ukrainian `Знам'янка` drops the apostrophe and keeps я medial
  ("Znamianka"), `'Ювілейний'` keeps both quotes and reads Ю as word-initial ("'Yuvileinyi'"), and `McDonald’s`
  keeps its apostrophe (d and s aren't table letters).
- Case: input lowercased per character for matching; output ALL CAPS when every matched character is uppercase and
  (match ≥ 2 characters or a neighbouring letter is uppercase), else Title case when the first matched character is
  uppercase, else lowercase. Upper-casing uses `char::to_uppercase`, so accented values work.
- Uncovered characters: non-letters and Latin letters (`script::classify` = Latin) are copied; any other letter (ы
  under UA, Greek under BG) makes the result null (no half-transliterations). Invalid UTF-8, null argument, or no table
  for the country -> null.
- Conventions, checked against the official texts:
  - Bulgarian: Transliteration Act (SG 19/2009, as amended to 2019), Art. 4 letters; Art. 5(1) дж dzh, дз dz, ьо yo,
    йо yo all follow letter by letter, so they need no keys; Art. 5(2) final ия -> ia; Art. 6 България -> Bulgaria
    as a `final` key (8 characters, longer than ия, so it wins; `final` keeps it off longer words).
  - Ukrainian: Cabinet of Ministers resolution 55 of 27 January 2010. Initial forms of є ї й ю я; зг -> zgh; ь and
    the apostrophe (U+0027, U+2019, U+02BC) not rendered.
  - Greek (GR, CY): ELOT 743 type 2 transcription as adopted by the UN (1987, resolution V/19; UNGEGN WG report
    2016), the system ISO 843 type 2 also gives. γκ -> gk and ντ -> nt everywhere (letter by letter, no keys);
    μπ -> b at the start and end of a word, mp inside; γγ ng, γξ nx, γχ nch; ου ou; αυ ευ ηυ -> av ev iv before
    vowels and β γ δ ζ λ μ ν ρ, af ef if before θ κ ξ π σ ς τ φ χ ψ and at word end. An accent on the first vowel
    or a diaeresis on υ splits the pair (άυ, αϋ: letter by letter, so no keys); an accent on υ keeps it (αύ, εύ,
    ηύ, ού need keys). Stress and diaeresis marks are dropped from the output, as on Greek road signs and passports;
    the UN table marks them (á, ï), which is a data edit (`"ά" = "á"`, `"αύ" = "áv"`, ...), not an engine change.
```toml
[countries]
BG = "bg"
UA = "uk"
GR = "el"
CY = "el"

# Bulgarian: Transliteration Act 2009, Art. 4-6.
[tables.bg.map]
"а" = "a"
"б" = "b"
"в" = "v"
"г" = "g"
"д" = "d"
"е" = "e"
"ж" = "zh"
"з" = "z"
"и" = "i"
"ѝ" = "i"     # и with grave, a spelling variant of и
"й" = "y"
"к" = "k"
"л" = "l"
"м" = "m"
"н" = "n"
"о" = "o"
"п" = "p"
"р" = "r"
"с" = "s"
"т" = "t"
"у" = "u"
"ф" = "f"
"х" = "h"
"ц" = "ts"
"ч" = "ch"
"ш" = "sh"
"щ" = "sht"
"ъ" = "a"
"ь" = "y"
"ю" = "yu"
"я" = "ya"
[tables.bg.final]
"ия" = "ia"
"българия" = "bulgaria"

# Ukrainian: national system, Cabinet resolution 55 (2010).
[tables.uk.map]
"а" = "a"
"б" = "b"
"в" = "v"
"г" = "h"
"ґ" = "g"
"д" = "d"
"е" = "e"
"є" = "ie"
"ж" = "zh"
"з" = "z"
"и" = "y"
"і" = "i"
"ї" = "i"
"й" = "i"
"к" = "k"
"л" = "l"
"м" = "m"
"н" = "n"
"о" = "o"
"п" = "p"
"р" = "r"
"с" = "s"
"т" = "t"
"у" = "u"
"ф" = "f"
"х" = "kh"
"ц" = "ts"
"ч" = "ch"
"ш" = "sh"
"щ" = "shch"
"ь" = ""
"ю" = "iu"
"я" = "ia"
"зг" = "zgh"
"'" = ""
"’" = ""
"ʼ" = ""
[tables.uk.initial]
"є" = "ye"
"ї" = "yi"
"й" = "y"
"ю" = "yu"
"я" = "ya"

# Greek: ELOT 743 type 2 / UN 1987, marks dropped.
[tables.el.map]
"α" = "a"
"ά" = "a"
"β" = "v"
"γ" = "g"
"δ" = "d"
"ε" = "e"
"έ" = "e"
"ζ" = "z"
"η" = "i"
"ή" = "i"
"θ" = "th"
"ι" = "i"
"ί" = "i"
"ϊ" = "i"
"ΐ" = "i"
"κ" = "k"
"λ" = "l"
"μ" = "m"
"ν" = "n"
"ξ" = "x"
"ο" = "o"
"ό" = "o"
"π" = "p"
"ρ" = "r"
"σ" = "s"
"ς" = "s"
"τ" = "t"
"υ" = "y"
"ύ" = "y"
"ϋ" = "y"
"ΰ" = "y"
"φ" = "f"
"χ" = "ch"
"ψ" = "ps"
"ω" = "o"
"ώ" = "o"
"γγ" = "ng"
"γξ" = "nx"
"γχ" = "nch"
"μπ" = "mp"
"ου" = "ou"
"ού" = "ou"
"αυ" = "av"
"αύ" = "av"
"ευ" = "ev"
"εύ" = "ev"
"ηυ" = "iv"
"ηύ" = "iv"
# Voiceless block, 60 lines: for D in (αυ af, αύ af, ευ ef, εύ ef, ηυ if, ηύ if) and C in (θ th, κ k, ξ x, π p,
# σ s, ς s, τ t, φ f, χ ch, ψ ps), key D+C = value(D) + value(C). For example:
"αυθ" = "afth"
"αύπ" = "afp"
"ευχ" = "efch"
"ηυψ" = "ifps"       # ...the other 56
[tables.el.initial]
"μπ" = "b"
[tables.el.final]
"μπ" = "b"
"αυ" = "af"
"αύ" = "af"
"ευ" = "ef"
"εύ" = "ef"
"ηυ" = "if"
"ηύ" = "if"
```
- The voiceless block is exact: the consonant a key consumes never starts a Greek digraph (γγ γξ γχ μπ start with
  voiced letters), so consuming it changes nothing after it.
- Profile: `languages = ["en"]` and `[transliteration] include = "transliteration.toml"`.

Steps:
1. `crates/expr/src/script.rs`: a second table, not an extension of `Script`: `const WRITINGS: [(&str,
   &[RangeInclusive<u32>]); 13]` in the tie order above (Latin 0000–024F, 1E00–1EFF, 2C60–2C7F, A720–A7FF; Greek
   0370–03FF, 1F00–1FFF; Cyrillic 0400–052F, 1C80–1C8F, 2DE0–2DFF, A640–A69F; Armenian 0530–058F; Georgian 10A0–10FF,
   1C90–1CBF; Hebrew 0590–05FF; Arabic 0600–06FF, 0750–077F, 08A0–08FF, FB50–FDFF, FE70–FEFF; Devanagari 0900–097F;
   Thai 0E00–0E7F; Hangul 1100–11FF, 3130–318F, AC00–D7AF; Hiragana 3040–309F; Katakana 30A0–30FF, 31F0–31FF,
   FF66–FF9F; Han 3400–4DBF, 4E00–9FFF, F900–FAFF, 20000–3134F), `classify(c) -> Option<usize>` for alphabetic `c`,
   and `script_name(text: &[u8]) -> Option<&'static str>` by majority. `Script`, `dominant` and `script_ok` stay
   untouched: they keep Planetiler's six-way count, where Han and kana share the `Cjk` arm and Latin counts as other.
2. `builtin.rs`: `script`, `nullif`.
3. New `crates/expr/src/translit.rs`: `Transliteration::new` validates (keys of 1–8 characters, lowercase, all
   letters or one non-letter; countries point at existing tables; codes two ASCII letters) then sorts and builds
   `letters`; `apply(text, code, scratch)` walks chars with previous-char memory and lookahead (word start/end and
   in-word non-letters per the rules above), writing only into `scratch.write` (like `clean_name`); `impl Function`.
4. `compile.rs`: `Unit` field and setter; in `call()` resolve `transliterate` from the unit before the registry (no
   tables -> "`transliterate` needs [transliteration] tables in the profile"); push the `Arc` via `function_index`.
   `func.rs`: `Registry::register` reserves `transliterate`. `lib.rs`: module + `pub use translit::{Position,
   Transliteration}`.
5. `source.rs`: new fields/types, re-exported; `builder.rs`: init + `languages(..)`, `transliteration(..)`.
6. `profile.rs`: `load_with` resolves `include` against `path.parent()`, merges, clears `include`; `compile_with`
   rejects a remaining `include` ("needs a profile loaded from a file"); build `Arc<Transliteration>` once (errors keyed
   like `transliteration.tables.bg.map."Щ": ...`); call `names::expand` after `layer()` and before `typed::compile`
   (it adds the let and the attributes; after H, `Layer.attributes` is `Vec<(String, Attribute)>`, so it reads
   `.expr` and pushes `Attribute { expr, ty: None }`); `add_common`, `layer_unit`, `zoom_unit` take `Option<&Arc<Transliteration>>`;
   `Profile::unit`/`zoom_unit`/`class_unit` pass it.
7. `typed.rs`: pass it through `compile`.
8. `examples/`: new `transliteration.toml` (BG, UA, GR, CY, exactly as above with the 60-line voiceless block written
   out); `green-menu.toml` gets `languages = ["en"]`, the include, inline `name` expressions of water, landuse, roads,
   transit and waterways moved into `[layer.let] name = "..."`; `[[layer.example]]`s on place_labels (reads
   `division.point`, already has `country`).
9. No change to `crates/bake` or `tools/viewer`.

Determinism: pure functions of (text, country, tables), tables compiled from `BTreeMap`s; fixed rule order; include
read once at load; generated lets and attributes in fixed order.

Edge cases: null or zoom-gated local name -> all generated columns null; no country / no table / pure ASCII ->
`name:en` only from Overture or absent; Latin name in a table country ("Starbucks") returned unchanged and dropped by
`nullif`, "Starbucks Σύνταγμα" -> "Starbucks Syntagma", "McDonald’s Хрещатик" -> "McDonald’s Khreshchatyk"; letters
outside the table -> null; decomposed accents (U+0301, U+0308) aren't keys, so they are copied and don't split or
join Greek pairs (Overture names are NFC; accepted); Turkish İ copied as Latin; Title case with an empty value
(leading Ь) loses the capital (accepted); a quote mark between two table letters with no space (`Зелена'Січ`) is read
as an apostrophe (accepted); a stroke's `country` changes only where its member segments' countries differ (per tuple,
piece C); a single segment crossing a border keeps one country, also after A's cut.

Verification: static checks. Profile examples on green-menu place_labels (run on every profile load; profile data,
not tests): София/BG -> `name:en = "Sofia"`, `name_script = "Cyrillic"`; България/BG -> "Bulgaria"; Пещера/BG ->
"Peshtera" vs Щасливе/UA -> "Shchaslyve"; Київ/UA -> "Kyiv"; Знам'янка/UA -> "Znamianka"; Αθήνα/GR -> "Athina",
"Greek"; ΑΘΗΝΑ -> "ATHINA"; Ναύπλιο/GR -> "Nafplio"; Όλυμπος/GR -> "Olympos"; Μπούρτζι/GR -> "Bourtzi"; Αθήνα with
`names.common.en = "Athens"` -> "Athens". Home server (`~/kiln-measure/names/`, store ingested with piece C): Sofia
`23.25,42.62,23.42,42.75`, Kyiv `30.40,50.38,30.65,50.52`, Athens `23.68,37.93,23.80,38.03`; `kiln explain` lists the
three columns; in `tools/viewer` the labels read `name` and roads have no labels, so the check uses its click
inspector, which lists every decoded property of the features under the cursor: a city shows Overture English in
`name:en`, and at z14+ streets show the transliteration ("улица Шипка" -> "ulitsa Shipka", "вулиця Хрещатик" ->
"vulytsia Khreshchatyk", "Οδός Ερμού" -> "Odos Ermou"); `name:en` absent where equal to `name`; bake CPU within noise
of main.

Files: new `crates/expr/src/translit.rs`, `crates/profile/src/names.rs`, `examples/transliteration.toml`; changed
`crates/expr/src/{script,builtin,compile,func,lib}.rs`, `crates/profile/src/{source,profile,typed,builder,lib}.rs`,
`examples/green-menu.toml`. Not touched: `crates/bake`, `settings`, `store`, `mlt`, `tools/viewer`.
Overlaps: C must expose `country` (Str, uppercase ISO alpha-2) in the `kiln_overture` schema of every labelled
dataset, per tuple on line datasets; green-menu's non-place layers compile only after C lands. B must take reads from
the compiled `Profile` after expansion. E (`smooth`) and H (f32) edit the same profile files (trivial conflicts).

## E. Softer shapes: `simplify`, gap merge, `smooth` (decision 7; issue #4)

Goal: three opt-in settings, each its own geometry module with one plug-in point (adding/removing one touches one
file, one setting, one call site). Order of work: (a) refactor (DP-identical), (a) VW, (c) smoothing, (b) gap merge
after piece F. Shared names unchanged; `simplify` leaves them in the follow-up after the owner's DP/VW decision (end of
this section).

Code facts (search by name; line numbers drift): `dp_keep` is called by `Shaper::part` (`ingest/src/map.rs`, rings and
strokes) and `centre.rs` `match_cell` (recomputes a stroke's keep-zooms to snap centre splits; must match). Shared
stretches exist only within one dataset (`held_groups`, `ingest/src/lib.rs`), so per-dataset `simplify` never meets a
neighbour using the other method. `dp_keep` simplifies each stretch in canonical direction; only pins get
`KeepZoom::MIN`, and nothing outside dp.rs reads `MIN`. Bake's coverage rests on DP's displacement bound: at threshold
t every absent vertex lies within tol(t) of the chord that replaces it, so a kept chord stays within `margin(t)`
(`bake/src/rule.rs` `margin`, world units) of the stored geometry whose cells ingest indexed (`geom/src/cut.rs`); task
reach = `buffer + margin`, and `run_task` emits one run for a node with no piece within reach (`bake/src/task.rs`
`descend`). `union` fills by positive winding and snap-rounds, which offsetting needs; it returns an empty feature
both for a failed group (`DroppedInvalidAfterUnion`) and a degenerate one. At bake, kept chains come from `join_part`,
`clip_close` clips them, `finish` snaps (and, in merge layers, defers validity repair to `merge`), then `merge`;
`Rule.margin` grows the read region. Chains are in frame grid steps (`GridXY`, 2^GRID_SHIFT = 16 world units);
`Cut.vertex_t` is per class program (`bind.rs`, from the class's `tolerance_px`), `Rule.tolerance_px` is the zoom's
largest.

### (a) `simplify = "dp" | "vw"`
- `kiln_core::Simplify { Dp, Vw }` in `core/src/keep.rs` (serde lowercase, default Dp), exported.
  `DatasetSettings.simplify: Simplify` with `#[serde(default, skip_serializing_if = "Simplify::is_dp")]`; `vw` enters
  `IngestSettings::canonical()` and so the fingerprint. Bake never reads it; no manifest or format change. `validate.rs`:
  `vw` on a point dataset is an error; `.line.centre` inherits its line dataset's value.
- Pin kinds (settles E4): `KeepZoom::MIN` stays "fixed pin" (given anchors = junctions, line ends); new
  `KeepZoom::ANCHOR = KeepZoom(MIN.0 + 1)` in `core/src/keep.rs` for the vertices the ring rule picks (smallest vertex,
  farthest from a single pin, farthest of a self-closing stretch). Both are present at every real threshold; bind
  clamps `Cut.vertex_t` to `>= KeepZoom::ANCHOR` (one `.max`, never binds in practice). Kernel outputs are clamped to
  `>= ANCHOR`, so `keep == MIN` means exactly "junction or line end".
- Plug-in point: new `crates/geom/src/keep.rs`: `pub struct KeepScratch`, `pub fn keep_zooms(simplify, xy, closed,
  anchors, finest_tol_px, store, s, out: &mut Vec<KeepZoom>)`. The common code moves there from `dp_keep` (pin
  selection with the two pin kinds above, per-stretch loop in canonical direction, a self-closing stretch pinned at its
  farthest vertex = split into two stretches), then `match simplify { Dp => dp::stretch(..), Vw => vw::stretch(..) }`.
  dp.rs shrinks to the DP kernel (stack loop, `farthest`, per-stretch u64/u128 choice). `DpScratch`/`dp_keep` exports
  become `KeepScratch`/`keep_zooms`. The existing reverse-invariance test moves to keep.rs and runs for both values.
- New `crates/geom/src/vw.rs`: hierarchical Visvalingam–Whyatt with DP's displacement bound, so bake's `margin`,
  quiet-node runs and interiors stay correct with no bake change. `prev`/`next` u32 arrays, `dev: Vec<f64>` (bound on
  the distance from the original vertices under the chord starting at i to that chord, world units; 0 for an original
  edge), `BinaryHeap<Reverse<(u64 key bits, u32 index)>>` with lazy invalidation by per-vertex generation stamp; ties by
  canonical index (the stretch is in canonical direction). For candidate v with neighbours p, q:
  1. `d_area = 16 · sqrt(area2 / 2)`, `area2` exact |cross| in i64 (< 2^57): the side of a square of the triangle's area
     in world units (c = 1, settles E1).
  2. `h` = distance from v to segment pq (world units, segment not line, as DP's `farthest`); `d_span = max(dev[p],
     dev[v]) + h` bounds every original vertex in p..q from pq (points on pv lie within h of pq; distance to a segment
     is convex along pv).
  3. `key = max(d_area, d_span)`; pop min; `eff = max(key, last_eff)` (nested hierarchy, so the set present at any
     threshold is one VW state); on removal `dev[p] = d_span`, relink, recompute p and q.
  Keep-zoom `KeepZoom::from_zoom(log2(tol0 / eff))`, as DP's importance; eff 0 -> `MAX`. Invariant: a chord present at
  threshold t was formed by a removal with `d_span <= eff < tol(t)·2^(1/16)`, the bound DP gives and `margin` assumes;
  by the stadium argument every point of the chord is within that distance of the stored polyline. O(1) per
  evaluation, O(n log n) per stretch; VW runs over every vertex (DP stops descending below `store`).
- Plumbing: `Shaper::{ring, line, part}` get `simplify`; callers `shape_raw` and `map_row_group` (map.rs), the stroke
  `shaper.line` call (strokes.rs), `centre::Rules::new` (stores the line dataset's `simplify`; `match_cell` calls
  `keep_zooms` with it).
- Edge cases: stretches with ≤ 1 interior vertex (`d_span = h`); anchorless rings (ring-rule `ANCHOR`s); self-touching
  rings (canonical index); a spike taller than tol(t) is kept at t, as DP keeps it (the bound requires it); below the
  tolerance VW and DP choose different vertices (VW keeps vertices on long near-straight edges longer, drops small
  wiggles first); more self-intersections (repair/merge handle them).

### (b) Gap merge (nearby polygons)
- Setting: `merge = { gap_px = <zoom value>, min_size_px = <zoom value> }`, zoom-only, px. `source.rs`:
  `Merge::Polygons(PolygonMerge { gap_px: ZoomValue, #[serde(default)] min_size_px: Option<ZoomValue> })`,
  `deny_unknown_fields`, untagged, keys distinct from `LineMerge`; `Merge::polygons()`; `Merge::union()` true for
  `Union(true) | Polygons(_)`. `Layer::KNOBS` gains `"merge.gap_px"`, `"merge.min_size_px"`; polygon layers only;
  `builder.rs` `merge_gap(gap_px, min_size_px)`. Both 0 at a zoom -> plain merge; gap 0 with min size > 0 -> union then
  drop small results. One `min_size_px` for parts and holes (settles E7).
- Bind: `Rule.gap: Option<Gap>`, `kiln_geom::Gap { half: i32, min_area2: i64, whole: i32 }` in tile units: `half =
  round(gap_px·extent/256 / 2)`, `min_area2 = 2·min_u²` with `min_u = ceil(min_size_px·extent/256)`, `whole = buffer_u −
  2·half − 1` with `buffer_u = floor(buffer_px·extent/256)`. Per zoom: values finite ≥ 0 and `buffer_u ≥ 2·half + min_u
  + 1`, else a profile error naming `buffer_px`, `merge.gap_px`, `merge.min_size_px` (never widened silently; settles
  E8). `explain.rs`: "union of equal attributes; gaps under N px closed; results under M px dropped".
- New `crates/geom/src/gap.rs`: `pub struct GapScratch`; `pub fn close_gaps(src: &Rings, members: &[u32], gap, check:
  bool, s, us: &mut UnionScratch, out: &mut Rings, counts) -> Range<u32>` (one valid feature, possibly empty). Every
  union call is F's `kiln_geom::union(groups, check, ..)` with clusters as groups of one batched call:
  0. Normalize: members failing `feature_valid` (merge layers defer repair, so snapped rings may self-intersect or
     flip) go through `union` alone (positive fill) first; an empty result drops that member.
  1. Cluster members by box contact with boxes grown by `half` (F's `Sweep`); exact, since the closing of disjoint
     dilations is the union of closings.
  2. A cluster that is one valid convex ring without holes passes through (closing returns it; most buildings).
  3. Dilation: raw offset ring at `+half` per member ring (edges offset along the outward normal; arcs at convex
     corners; reflex corners go back through the vertex), positive-winding union (Chen & McMains 2005, as Clipper).
  4. Erosion: raw offset of the result at `-half`, union again with positive fill.
  5. Failure: the closing of a non-empty set contains it, so `Failed` or `Empty` from F's `Status` at 3 or 4 means
     the union failed (`Moved` is treated as `Done`; drops counted with `Status::count`). That cluster falls back to the plain union of its normalized members (one more
     batched call over the failed clusters), adding F's `Counter::UnionFallbacks`; if that fails too it contributes
     nothing, as merge does today.
  6. Min size, edge-safe: drop a polygon whose outer box has max side ≤ `whole` and `area2 < min_area2`, and fill a
     hole whose box has max side ≤ `whole` and |area2| < `min_area2`. Anything larger is kept.
  Arcs without trig: `cos θ = 1 − ARC_TOL/|half|`, `ARC_TOL = 0.5` tile unit, rotate until past the end normal then
  emit the exact end point; bevel if `|half| ≤ ARC_TOL`. Points are `v + round(vector)` (translation-invariant across
  tiles); IEEE + − × ÷ sqrt only, no `mul_add`. Snap rounding nodes everything; deviation ≤ ~1.2 tile units.
- Plug-in point in `unit.rs` `merge` (F's version, which takes `rule: &Rule`): one statement in the per-group loop
  right after the fill check, before boxes and clustering: `if let Some(g) = &rule.gap { let ps = close_gaps(..,
  rule.check_union, ..); /* empty -> shown[first] = false, else out.features[first] = ps; passed += 1 */ continue; }`.
  A gap group never reaches F's clustering. `UnitScratch` gains `gap: GapScratch`. Seam with F: F keeps this line
  first after the fill check; gap.rs calls the public `kiln_geom::union` with F's final signature and uses F's `Sweep`
  and `UnionFallbacks`. Land F first; this rebases (~10 lines in unit.rs).
- Tile edges: the closing at a point depends only on geometry within `2·half`; with `buffer_u ≥ 2·half + 1` the result
  inside the tile matches an unclipped run. Min size: a part or hole with max side ≤ `whole` that meets a tile's square
  lies, with everything within `2·half` of it, inside that tile's clip rect, so every tile it shows in sees the same
  shape (up to union's snap rounding, below) and makes the same drop; larger ones are kept everywhere. A fill group is the clip square with or without
  closing, and its side exceeds `whole`, so skipping it is exact. The convex pass-through can differ from a neighbour
  tile's closed copy (where other members join its cluster) by ≤ 1 tile unit, the same bound union's snap rounding
  already has between tiles whose groups differ (settles E5: pass through).
- Edge cases: fill groups skip as today; a one-member group is still closed (notches fill, may be dropped by min
  size, as Planetiler); merging needs equal attributes, so low-zoom building attributes must be few/constant;
  coordinates grow by `half` (within union's `SMALL`); empty result (all dropped by min size) hides the group's first
  feature; thin results longer than `whole` are kept even under `min_area2`. Cost: ~(2 + arc points) segments per
  vertex plus two unions per non-trivial cluster, only where `gap_px > 0`.

### (c) `smooth`
- Setting: `LayerSource.smooth: Option<ZoomValue>` / `Layer.smooth`, zoom-only corner radius in px; absent or 0 = off;
  error on point and line layers (E3); not class-dependent (would break shared borders); KNOBS gains `"smooth"`;
  `builder.rs` `smooth(px)`; bind: `0 ≤ smooth ≤ 16`. `Rule.smooth: Option<Smooth { radius: f64, tol: f64 }>` in frame
  grid steps: `radius = smooth_px · world_per_px(z) / 2^GRID_SHIFT`, `tol = rule.tolerance_px · world_per_px(z) /
  2^GRID_SHIFT`. `Rule.margin` is world units: when on, `margin += (radius.ceil() as i64 + 1) << GRID_SHIFT`. New
  `Source.pins: bool` (true when `ds ∈ limits.shared_stretches`); explain note gives radius and tol in px.
- New `crates/geom/src/smooth.rs`: `pub struct SmoothScratch`; `pub fn smooth(chains: &mut Chains, pins:
  Option<&[bool]>, radius, tol, s)`. Capped quadratic B-spline corner rounding (Chaikin's limit curve), one local pass;
  per vertex V with neighbours U, W:
  1. Skip if fixed: a pin (`keep == KeepZoom::MIN` on a `pins` source; ring-rule `ANCHOR`s are smoothed), an open-chain
     end, or a chain shorter than 3.
  2. `a = min(r, |VU|/2)`, `b = min(r, |VW|/2)`, `A = V + a·û`, `B = V + b·ŵ` (halving: cuts never overlap).
  3. If `|A − 2V + B| / 4 < tol`, keep V (invisible corner; caps growth).
  4. Else emit the quadratic Bézier A..B with control V in `m = clamp(ceil(sqrt(|A−2V+B| / (4·tol))), 2, 8)` segments.
  5. Canonical corner: compute with (U, W) ordered `U ≤ W`, reverse if swapped; every point `V + round(f(U−V, W−V))`,
     IEEE + − × ÷ sqrt only, so both sides of a shared border and every tile compute the same bits.
  Shared-edge rule: two rings sharing a border get identical smoothed borders when they have the same kept chain
  (same `vertex_t`), the same fixed set (same `Source.pins`), the same `radius` and the same `tol`. Within one rule the
  last three are rule- or source-level, so the rule holds between features whose classes have equal `tolerance_px`;
  classes with different `tolerance_px` already keep different vertices along a shared border today, and smoothing adds
  no crack where the unsmoothed output has none. Junctions are pins; where a two-ring shared stretch ends both round to
  the same cut point; a junction-free ring is either unshared or shares its whole loop with one ring that picks the
  same `ANCHOR`s, so smoothing every vertex is safe. Tile edges hold (smoothing runs on kept chains before
  `clip_close`; an open chain's unrounded end lies beyond the read region, more than r from the clip rect, given the
  margin above). Growth: ≤ 9 points per visible corner, up to ~3x vertices/bytes on smoothed layers at smoothed zooms;
  O(n) CPU.
- Plug-in point in `unit.rs`: helper `fn close(rule, si, kept, pins, at, held, stored, s) -> bool` runs `if let
  Some(sm) = rule.smooth { smooth(..) }` then `clip_close`; `local_feature` and `general` call it instead of
  `clip_close`; `common` (fused fast path) is skipped when `rule.smooth.is_some()`. `chain.rs` `join_part`/`emit` get
  `pins: Option<&mut Vec<bool>>` pushed parallel to `out.xy` as `keep == KeepZoom::MIN`, only for kept joins of smoothed
  rules on `pins` sources. `UnitScratch` gains `pins`, `smooth`. Bake order: smooth -> clip -> snap -> `finish` ->
  `merge` (gap, union).
- Edge cases: two layers on one shared dataset crack where they meet unless `smooth`, `tolerance_px` agree, as two
  layers with different `tolerance_px` crack today; the explain note shows radius and tol so the profile can match
  them (settles E6: no bind check, which could not guarantee seams while `vertex_t` may differ); rings narrower than
  2r may self-intersect (repaired); `stored` chains for the square-side decision aren't smoothed (within r,
  negligible); world copies are translations.

Files: (a) `core/src/{keep,lib}.rs`; `geom/src/{keep (new),dp,vw (new),lib}.rs`; `settings/src/{ingest,validate}.rs`;
`ingest/src/{map,strokes,centre}.rs` (+ shared.rs/lib.rs to reach `DatasetSettings` at `shape_raw`); `bake/src/bind.rs`
(`vertex_t` clamp). (b) `profile/src/{source,profile,builder}.rs`; `bake/src/{bind,rule,unit,explain}.rs`;
`geom/src/{gap (new),lib}.rs`. (c) same profile and bake files plus `bake/src/chain.rs`, `geom/src/smooth.rs` (new).
Overlaps: F in `unit.rs` `merge`, `bind.rs`, `rule.rs`, `geom/lib.rs`, union API, `Sweep`, `UnionFallbacks`; A and C
in `map.rs`/`strokes.rs` (`Shaper` signatures); B and C in `DatasetSettings`; D in `profile/src/source.rs`. No store
format change, no new counters, all off by default.

Verification: static checks (reverse-invariance test for both methods). VW's coverage invariant holds by
construction (above); Italy runs do not establish it. Home server, against the stage-1 Italy baseline
(`~/kiln-measure/italy/stage1/`: store, archive, report, TASK log, recorded by the main session after stage 1
merges); re-ingests below use `cache = true` where the server's disk allows (see Build order, Verification). (a) Re-ingest with
defaults -> `kiln-check same` archive vs the baseline identical; `VerticesStored` and parts counts equal (store bytes
differ by the ring-rule `ANCHOR` value). Second store with `simplify = "vw"` on `land.polygon`, `water.polygon`,
`land_use.polygon`, `land_cover.polygon`, `building.polygon`, `segment.line`: compare `VerticesStored`, ingest CPU,
archive size, per-layer `VerticesOut`/bytes z4–z14, bake time, shared-stretch verify 0 mismatches; owner compares side
by side in `tools/viewer` (coastlines, land_use borders, z6–z12). (b) bake-only on the default store with a profile
copy: buildings `merge = { gap_px = "zoom <= 14 ? 1.5 : 0", min_size_px = 2 }` (constant attributes at z13–14),
land_cover `merge = { gap_px = "zoom <= 11 ? 1 : 0", min_size_px = 1 }`; Phase::Merge/Union time, features/vertices
out, bytes, `union.fallbacks`, visual incl. tile edges; two thread counts identical. (c) `smooth = "zoom <= 10 ? 1.5 :
0"` on land_cover: vertex/byte growth, cracks along shared borders and tile edges z6–z10; two runs identical.

Decision 7 (closed by the owner): DP and VW both stay, chosen per dataset by `simplify`; nothing is deleted.

## G. Bake scheduler: per-zoom estimate, backfill, spatial order (decision 3; issue #1)

Goal: a task's estimate covers what it holds (window cells of the datasets its zoom reads, plus the pieces its units
gather at its zoom), so Italy's z0–z2 stop being estimated at the whole store (6.4 GiB) and running alone. A head job
that doesn't fit lets smaller jobs start ahead, with an age limit. Tasks run as one Hilbert sweep across zooms.
`Budget` stays correct and deadlock-free for ingest (two concurrent `each` calls on one budget). Residents are
subtracted from `memory` before a `Budget` is built; no permit outlives `each`. Tiles don't change.

Findings (Italy, main 026b4a3): the old estimate is ~6.3–7.0 GiB at every zoom (the whole store: 1.118 M shard-cells,
70.7 M pieces × 96 B + cells × 152 B); z0 really wrote 13 KB, hit 153 k pieces, opened 38,868 blocks. Peak RSS 6.5 GB
is page cache; anonymous memory is small, so the budget binds only through over-estimates. A task holds: `WinCell`s (152
B per shard × base cell of every dataset its zoom reads, all classes, over the node grown by the zoom's reach),
`WinInterior`s (32 B, ~0.4 per cell, plus the few ancestor-level records over the node), `TaskOut` until
`ArchiveWriter::append`, and the largest single unit's working memory. What a unit gathers (`scan_cell` in `unit.rs`):
on the single-copy path, ordinary pieces of blocks with `block_keep <= part_t` that meet the square, plus every
non-ordinary piece of a taken class; on the multi-copy path (`At.single_copy` false: the read region crosses the world
edge, i.e. a polygon rule with `buffer + margin > 0` on a tile in column 0 or 2^z − 1, every z0 and z1 tile) the same
block filter, with hit features going to `general` (step 1b). Lines and points always take the block path (line gap look-ups read
only non-ordinary pieces). Units also gather halo pieces of neighbour cells that meet the buffered square. Persistent,
outside any task: the `Interiors` index and the writer's 24 MiB dedupe cache; every `DirEntry` (24 B per tile run,
~48 MB Italy, GBs planet) is held today until `finish` and now spills to disk (step 8, G5); thread-local `SCRATCH`
keeps capacity across tasks (bounded by `SCRATCH_KEEP`).
`writer.finish` sorts by task index, so `Task.index` stays TileID order and the run order is a separate permutation.
Ingest's `read_order` mirrors `Budget::each`'s order for the prefetcher; out-of-order row groups are fetched
synchronously (correct, slower); plain and held `each` run concurrently; no ingest job takes a permit while holding one.
The visible-piece count needs only `CellView` runs, `block_keep` and counts plus `Rule::run_cut(shard, class).part_t`:
no store change, no piece/vertex/`piece_keep` pages.

Names:
- `bake/src/plan.rs`: `Task { zoom, node, index, bytes, pieces: u64 }`; `PieceIndex::new(zr: &[Rule], zoom: u8)` with
  `level: u8` (= min(zoom, BASE_LEVEL)), `reach: i64` (max over `zr` of `buffer + margin`, as `run_task`), `keys:
  Vec<u64>`, cumulative `pieces: Vec<u64>` and `window: Vec<u64>` (window bytes); `pub(crate) fn run_order(tasks:
  &[Task]) -> Vec<Task>`, private `fn curve(node) -> u64 { node.hilbert() << 2 * (31 - node.z) }`; `CELL_BYTES =
  size_of::<WinCell>()`, new `INTERIOR_BYTES = size_of::<WinInterior>()` (exact, `// ph` removed); `PIECE_BYTES`,
  `OUT_BYTES_PER_PIECE` calibrated; `TASK_PIECES` stays `1 << 15`, now in visible pieces; new `TASK_BYTES: u64 =
  TASK_PIECES * (PIECE_BYTES + OUT_BYTES_PER_PIECE)`.
- `bake/src/task.rs`: `const SCRATCH_KEEP: u64 = 64 << 20`.
- `bake/src/window.rs`: `Interiors::bytes(&self) -> u64` (its resident size: `dir` and level-index vectors).
- `pmtiles/src/writer.rs`: `ArchiveWriter::resident(&self) -> u64` (the dedupe cache only, `DEDUPE_SLOTS` × slot
  size; directory entries are on disk until `finish`). `ArchiveWriter.entries: Mutex<Vec<(usize, Vec<DirEntry>)>>`
  -> `spill: Mutex<Spill>`, private `struct Spill { file: File, len: u64, tasks: Vec<(usize, u64, u32)> }` (task,
  byte offset, entry count); the spill file `<out>.entries.tmp` (`suffixed(out, ".entries.tmp")`, beside the part
  file `<out>.tmp`, its own `RemoveOnExit`); `const ENTRY_LEN: usize = 24`, `DirEntry::to_le_bytes(&self) ->
  [u8; ENTRY_LEN]` and `DirEntry::from_le_bytes(&[u8; ENTRY_LEN])` (`tile_id`, `offset`, `len`, `run`, little-endian)
  in `pmtiles/src/format.rs`.
- `core/src/counts.rs`: `TaskPieces` "tasks.pieces", `TaskEstimate` "tasks.estimate", per zoom, in `ZOOM_COUNTERS`.
- `core/src/budget.rs`: `State { used: u64, draining: usize }`; tickets and `Budget::acquire` removed; `Permit` private
  (its only constructor is a grant in `admit`; no longer re-exported from `core/src/lib.rs`); private `struct Queue {
  big: Vec<(u64, usize)>, rest: VecDeque<(u64, usize)>, passed: usize, draining: bool }` (`big` = jobs above a lane's
  share, sorted ascending by (cost, descending index) so `big.last()` is the largest, earliest job; `rest` = others in
  job order); private `enum Step { Grant(u64, usize), Wait, Exit }`; `pub fn order(&self, costs: &[u64]) -> Vec<usize>`
  (run order without backfill); `fn lanes(&self)`, `fn admit(&self, queue: &Mutex<Queue>, lanes: usize, failed:
  &AtomicBool) -> Option<(u64, usize)>`.

Steps:
1b. `unit.rs` `scan_cell`: run `scan_blocks` and the hit-group walk (`i..done`) on both paths. On the single-copy path,
   call `local_feature` as today. On the multi-copy path, push the group's pieces into `s.gather`, with the same
   `Gathered` fields as the rest loop, so that `general` settles a feature read in two world copies whole. `rest` is
   `ordinary..end` on both paths. The wide-box skip stays single-copy only. Invariant: per cell copy, an ordinary
   feature's pieces are all gathered or none. They are gathered exactly when one of its pieces is present at `part_t`
   and may meet the square. Tiles do not change.
1. Per-zoom estimate (`plan.rs`): `plan` builds `PieceIndex::new(rules.at(zoom), zoom)` per zoom, splits, drops it.
   `new` runs in parallel over every (rule, source, shard): `t[class] = rule.run_cut(..).map(|c| c.part_t)`; per cell,
   `key = hilbert >> 2*(BASE_LEVEL - level)`; per run walk blocks as `scan_cell` does; for a taken class, `visible +=`
   `Σ_{block_keep[b] <= t} min(BLOCK, ordinary - first - j*BLOCK) + (end - ordinary)` (G1), on every cell. Window bytes once per dataset: `CELL_BYTES + INTERIOR_BYTES * interiors / cells` per
   shard-cell. A dataset read by two layers counts pieces twice (safe side). Aggregate equal keys per shard,
   concatenate, `sort_unstable`, merge, cumulative sums. `bytes(node) = window(node) * (side + 2*reach)² / side²` (halo
   cells, `side = node.rect()` width, u128 math) `+ visible(node) * (PIECE_BYTES + OUT_BYTES_PER_PIECE)`; halo pieces
   are inside `PIECE_BYTES`, calibrated on single-tile tasks where their share is largest. `range(node)` uses
   `node.ancestor(level)`.
2. Split (`plan.rs`): a node splits while `node.z < zoom && index.bytes(node) > TASK_BYTES`. Bytes include window
   bytes, so a node with few visible pieces but many window cells (a mid zoom reading `segment` for motorways only)
   still splits; `pieces > TASK_PIECES` implies `bytes > TASK_BYTES`, so it splits wherever a pieces test would. Mid
   zooms get fewer,
   larger tasks than today, each bounded in both pieces and window cells; only tiles (`node.z == zoom`) can exceed it.
3. Run order: `run_order` puts first the heavy tiles (`node.z == zoom && pieces > TASK_PIECES`) by pieces descending,
   then everything else by `(curve(node), zoom, index)`: one Hilbert sweep across zooms.
4. Bake driver (`lib.rs`): after the plan/`Interiors` join and `ArchiveWriter::create`, `Budget::new(memory -
   interiors.bytes() - writer.resident())` (saturating, at least 1); `budget.each(&run_order(&tasks), |t| t.bytes,
   ...)`; if any task has `bytes >= total`, `run.add_note("N tasks estimated above the memory budget ran alone")`.
5. `task.rs`: set `TaskPieces`, `TaskEstimate`; after `descend`, if `task.bytes > SCRATCH_KEEP`, `*s =
   UnitScratch::default()`.
6. `budget.rs`: `each_with` builds a `Queue` (costs clamped to `total`; `share = total / lanes()`; above share ->
   `big`, ascending as named; rest in job order) inside a `Mutex`; `order()` returns the same sequence (`big` from the
   back, then `rest`). Lanes loop on `admit`, hold a `Permit`, run, keep `(i, result)`; a failing job stores `failed`
   before its permit drops; results in job order. `admit` takes the state lock and loops: lock the queue in a block
   scoped inside the state critical section, compute one `Step`, drop the queue guard; then on `Grant`/`Exit` return,
   on `Wait` `freed.wait(state)`. The queue guard is never held across a wait and the queue is never locked without
   the state lock, so the only lock order is state -> queue and a waiter holds nothing. Every predicate is rechecked
   after a wake-up. After any step that changed `used` or `draining`, `freed.notify_all()` before the state lock is
   released (`Permit::drop` already notifies). The step: (1) `failed` -> clear this queue's draining (`q.draining =
   false`, `s.draining -= 1`, if set), `Exit`; (2) head = `big.last()` else `rest.front()`, none -> `Exit`; (3) if
   `s.draining > 0 && !q.draining`, `Wait`; (4) head fits (`used + cost <= total`) -> pop, `passed = 0`, clear
   draining, `used += cost`, `Grant`; (5) else if `!q.draining && passed < lanes`: the largest `big` entry below the
   head that fits (`partition_point` on the ascending costs), else the first fitting job in `rest[..lanes]`; remove,
   `passed += 1`, `used += cost`, `Grant`; (6) else mark draining (`q.draining = true`, `s.draining += 1`, once),
   `Wait`. Age limit = `lanes`. A draining head blocks new grants in every queue (covers ingest's two calls) until it
   fits; running jobs finish, `used` falls to 0, and a head clamped to `total` then fits, because no `Permit` exists
   outside `each` (residents are subtracted from `memory` before `Budget::new`).
7. Ingest (`ingest/src/lib.rs`, `write_store`): build the `Budget` before the `Prefetcher`: `Budget::new(memory -
   reserved)`, `reserved` = the prefetch cap when any file is remote, else 0 (C adds `- Countries::bytes()` to the same
   expression); `read_order(&budget, plan, held, plain)` uses `budget.order(..)` and keeps the interleave. The five
   `each` call sites are unchanged.
8. Writer directory spill (`pmtiles/src/writer.rs`, G5): `append` encodes the task's entries (`to_le_bytes`, one
   buffer), takes the `spill` lock only to reserve `len..len + bytes` and push `(task, offset, count)`, then writes the
   buffer with `write_all_at` outside the lock (as the data spans are). `finish` drops the `Spill` file handle, sorts
   `tasks` by task index, reads each task's range back (`read_exact_at`) and runs today's run-merging loop over the
   decoded entries in that order; the `Vec<DirEntry>` exists only inside `finish`, after every task has released its
   permit; the spill file's own `RemoveOnExit` deletes it when the writer drops, on success and on failure. Disk:
   written once and read once (~48 MB Italy, GBs planet). Invariant: the directory equals today's in-memory build,
   entry for entry (same per-task entries, same task order, same merge), so for the same appends the archive is
   byte-identical to today's.

Calibration (after landing, Italy): `OUT_BYTES_PER_PIECE` = largest per-zoom `tasks.bytes / tasks.pieces`, rounded up
to 8, checked against the TASK-log p99 (prior ≥ 20.5 B, keep 32). `PIECE_BYTES` via a one-off playbox patch (counting
`#[global_allocator]` with per-thread current/peak, reset at task start): p99 over single-tile tasks of `(peak − window
bytes − tasks.bytes) / pieces` (prior 256 B). Check tightness (`tasks.pieces` vs `pieces.hit` and `blocks.opened × 64`)
and time model (`bake.ns.task` per zoom vs `tasks.pieces`).
Determinism: tiles are per-tile pure; split and run order change only task membership and archive layout (already
completion-order dependent); plan index merged by sort, integer halo math; `run_order` key ends in `index`; ingest
results in job order.

Edge cases: a task larger than the whole budget is clamped, becomes the first head while nothing runs, runs alone
(noted); two such run sequentially. Ingest: shared `used`/`draining` stop one call starving the other; a failing call
clears its draining flag and notifies before it exits, so the other call's lanes recheck and proceed; backfilled row
groups may be fetched synchronously. Jobs ≤ lanes or empty queue -> lanes exit; no class taken -> window cells still
counted; bbox bakes count cells outside the bbox in straddling nodes (as today). Planet plan cost: 16 passes over cell
rows, runs and `block_keep`; peak memory one zoom's index (G2).

Verification: static checks. Baseline: the stage-1 Italy baseline (`~/kiln-measure/italy/stage1/`: store, archive
`stage1.pmtiles`, report, TASK log, Rome remote ingest time and store root) recorded by the main session after stage 1
merges. Italy bake-only on playbox (stage-1 store, `bake.toml`): re-apply the TASK log patch to the new `budget.each`
closure, extended with index, pieces, thread CPU delta, `tasks.bytes`, per-thread major faults
(`getrusage(RUSAGE_THREAD)`), and per-lane allocator bytes still held after the task; `/usr/bin/time -v`, `vmstat 1`,
1 s `RssAnon` sampler. Pass if: (1) `kiln-check same` vs `stage1.pmtiles` identical; (2) no estimate ≥ budget and busy
lanes over the first 30 s ≥ 7.5 (stage-1 figure reported beside it); (3) overall busy ≥ stage 1's and wall < stage 1's;
(4) major faults and Σ(lane − CPU)/Σ lane below stage 1's; (5) estimate/time log-corr above stage 1's; (6) every
second `RssAnon` ≤ persistent + Σ running estimates + lanes × `SCRATCH_KEEP`, persistent = `RssAnon` sampled before
the first task (directory entries are on disk, step 8), and per lane the bytes held after each task ≤ `SCRATCH_KEEP`;
(7) report task count and p99 vs stage 1's. Then set constants, rerun once. Ingest: Rome remote ingest time ≈ stage
1's, store root equals stage 1's. Step 8 needs no run of its own: pass (1)'s `kiln-check same` covers the directory.
Fiji, because Italy has no feature read in two world copies, which is exactly the
case 1b changes: bbox `177.0,-19.5,180.0,-15.5` (islands within the z0/z1 buffer of the antimeridian are read in copy 0
and copy −1); ingest once, bake with stage-1 main and with G's branch, then `kiln-check same`: identical.

Files: `core/src/budget.rs`, `core/src/lib.rs` (drop `Permit` re-export), `core/src/counts.rs` (B, F add counters),
`bake/src/plan.rs`, `bake/src/lib.rs` (F adds `check_union` to `BakeOptions`), `bake/src/task.rs`,
`bake/src/unit.rs` (`scan_cell` only; E edits other functions there, F `merge`: textual overlaps only),
`bake/src/window.rs` (`Interiors::bytes` only), `pmtiles/src/writer.rs` (`resident`, the entry spill in `create`,
`append`, `finish`), `pmtiles/src/format.rs` (`DirEntry` LE encoding only), `ingest/src/lib.rs`
(`read_order`, Budget/Prefetcher construction in `write_store`; B rewrites `run` there, A, C and E also edit it: land
after B). Not touched: `store/src/view.rs`, `ingest/src/source.rs`.

Decided in planning: age limit = `lanes`; `SCRATCH_KEEP` reset; `TASK_PIECES` counts visible pieces; splits bound
`TASK_BYTES`; `acquire` removed and `Permit` private; residents subtracted from `memory` before `Budget::new`; mmapped
pages stay outside the budget (evictable page cache). Settled: G1 = block keeps × 64 + non-ordinary; G4 = heavy tiles first, then one Hilbert sweep; G5 (owner) = each task's directory entries spill to a file beside the part file and `finish` reads them back in task order (step 8), so entry memory is needed only at `finish`.

## A. Strokes and centre lines across join cells (decision 1; issue #3)

Goal: a stroke crossing a `stroke_join_level` (z8) border gets its whole-stroke `length_m`, one id and one scale;
centre lines continue across the border; per-cell walking and matching keep their logic. Cut at map time; a serial
pass after the line write phase chains pieces and patches written shards in place; rendering uses the existing bake
end-to-end merge. Bug fix, no config switch.

Refinement of decision 1 (no trade-off): every stroke end lying on a join-cell border, from a cut or a real end that
happens to be on the border, is one kind of **border end**, keyed by `(stable class hash, exact stored grid point)`
(A4). Rejoin runs per dataset, so the dataset is implicit. At one key the two cut ends of one source part (its halves) pair first, so
two lines crossing at one grid point each rejoin their own halves and a cut never changes the uncut walk (lines stay
atomic); the remaining ends pair with the in-cell per-group loop. Pairing reads only geometry, class and ids, so the
key needs no equal-row or range attributes. The chain owns the feature row's head, not only `fact`: each cell's stroke takes its smallest line
id (`strokes.rs::stroke_key`) and its tiebreak from its own first vertex (`Assembly::put`), and bake's
`mercator_scale` is read from the tiebreak (`bake/src/row.rs`, `StoreRow::get`). Patching `length_m` alone would
leave the two sides with different ids and scales, so different `px_zoom`, rank and `feature_min_zoom`.

Names:
- `chunk.rs`: `LineRec._0: [u16; 3]` -> `_0: u16, cut: u32` (40 B kept; indexes `LineChunk::cuts`, `NO_CUT =
  u32::MAX`); `LineRec.join` = the piece's owning cell. New `LineCut { window: [f64; 2], piece: u32, _0: u32 }` (Pod,
  24 B; window = extent as fractions of the source part); `LineChunk::cuts: Vec<LineCut>` in `encode`/`decode`/`bytes`,
  accessors `window(line)`, `piece(line)`. `FeatDesc._0: [u16; 3]` -> `_0: u16, piece: u32` (64 B kept).
- `strokes.rs`: `LineKey` gains `piece` (sorted after `part`); dedupe on `(join, id, part, piece)`; `Ctx::line_key`,
  `stroke_key`, `terminal`, `Assembly::put` key -> `(u64, u64, u32, u32)`; `pub(crate) fn on_border(p: Pos, level: u8)
  -> bool` (`p[0]` or `p[1]` a multiple of `S = 1 << (28 - level)`); `fn cut_ends(c, chain) -> [Option<CutEnd>; 2]`
  (the stroke's start and end when they are border ends, geometry fields set); `Written.cut_ends: Vec<(DatasetId,
  Vec<CutEnd>)>` (the line dataset's, then the centre dataset's); `pub(crate) fn weighted_lengths(xy, out)` factored
  out of `insert_boundaries`. `Prep.away` reads the source neighbours: end 0 `xy[1] − xy[0]`, end 1 `xy[m−2] −
  xy[m−1]`. The per-group loop of `pair_ends` becomes `pub(crate) fn pair_group(n: usize, cos: impl Fn(usize, usize)
  -> f64, cos_limit: f64, pairs: &mut Vec<(f64, usize, usize)>, mate: &mut Vec<u32>)` (group-local partner or `NONE`:
  two ends pair outright, more pair greedily by straightest under the limit, ties by index), and `straightness`
  becomes `pub(crate) fn straightness(a: [i32; 2], b: [i32; 2]) -> f64` over two `away` vectors; `pair_ends` and
  `rejoin` both call them.
- `centre.rs`: `Cand.border: [Option<(u64, u64, u32)>; 2]` (the stroke's start and end when they are border ends:
  that end's source line `(id_hi, id_lo, part)`; the point is the stroke's end vertex); `const CUT_REACH: f64 = 4.0`
  (class gaps); `CentreLine.key` -> 4-tuple; `CentreLine.border: [Option<(u64, u64, u32)>; 2]` (per end, the source
  line key its halves-first clause uses).
- New `rejoin.rs`: `CutEnd { class: u64, at: Pos, line: [u64; 2], part: u32, away: [i32; 2], end: u8, shard: u32,
  row: u32, length_m: f64, id: [u64; 2], tiebreak: u64 }` (88 B, +16 B on the 72 B cut-key form; `class` = the stable class hash `check::class_hash(key)`,
  always computed, never the per-shard `u16` code of `write::Classes::of`; `at` = the exact stored grid point; `line`,
  `part` = the end's source line id and part; `away` as `Prep.away`; `end` bit 0 = which end of its terminal line (0
  first vertex, 1 last), bit 1 = a cut end (made by step 1) rather than a real end; key `(class, at)`, total order
  `(class, at, line, part, end, shard, row)`; only two cut ends with equal `line` and `part` pair as halves); `fn rejoin(ends: &mut
  [CutEnd], cos_limit: f64) -> Rejoined` (per-shard patches `(row, old: Head, new: Head)` + counts); `fn patch(..)`.
- `write.rs`: `write_shard(.., want: &[[u32; 2]])`, `Written.rows: Vec<u32>` (row per wanted (chunk, feature) or
  `DROPPED`); `FeatKey` gains `piece`.
- `check.rs`: `pub(crate) fn class_hash(key)`, `pub(crate) fn shard_hash(name) -> u64`, `pub(crate) fn
  head_delta(shard: u64, row: u32, class: u64, old: Head, new: Head) -> u128`; `chunks` gains `shard: u64`.
- `kiln_store`: `Head { id: [u64; 2], tiebreak: u64, fact: f64 }` (the leading fields of `FeatureRow`);
  `StoreBuilder::patch_heads(&self, ds, name, rows: &[(u32, Head)]) -> Result<u128>` (new `base` hash);
  header/section-table check moves from `view.rs::map` into a shared `sections()` helper.
- Counters: `LinesCut` "lines.cut", `LineCuts` "lines.cuts", `LineBorderEnds` "lines.border_ends" (border ends left
  unpaired by rejoin, per dataset; cut and real ends alike, so it replaces a separate unmatched-cut counter),
  `StrokesRejoined` "strokes.rejoined".
- `lib.rs`: `Held::cut_ends: Mutex<BTreeMap<DatasetId, Vec<CutEnd>>>` (like `Held::centre`).
- `profile/defaults/profile.toml`: layer `boundaries` gets `merge = { min_length_px = 0.0 }`.

Steps:
0. A's first commit: `prepare` takes `away` from the line's own vertices: `away: [away(xy[0], xy[1]), away(xy[m - 1],
   xy[m - 2])]`. Delete the `first`/`second` matches on `ins`. Fix `Prep.away`'s comment to "From each end's vertex to
   its source neighbour". With step 1's pieces, `xy` is the piece. For a real end whose first segment crosses a join
   border, the neighbour is the cut vertex: geometry only, on the source segment's line, so the direction is the
   source's. A cut end's `away` points back along the segment it splits, so a part's two halves are straight on
   (rejoin pairs them first anyway). Invariant:
   `pair_ends`/`straightness` read only line geometry, class and ids, never range attributes or inserted boundaries.
   The stroke set, ids and tiebreaks are therefore the same for any set of stored range attributes.
1. Cut at map time (`LineState::feature`, new `fn cut_at_joins(xy, level, scratch, out)` in map.rs). Cell side `S = 1
   << (28 - level)`. Fast path: part bbox inside one half-open cell -> one record, `cut = NO_CUT`, `join` = that cell
   (almost all lines). Otherwise per segment a->b: crossings with interior borders `X = m·S` strictly between ax and bx
   (and y); a vertical crossing gives `[X, round_ties_even(ay + t·(by−ay))]` (x exact); sort by exact t, drop points equal
   to their neighbour; each sub-segment p–q is owned by `Node::at(level, [(p0+q0)/2, (p1+q1)/2])` (integer midpoint,
   half-open, like `Node::at` and `geom::cut_of`). A piece is a maximal run with one owner, so every owner change is at a
   border point. Piece k gets `LineCut { window, piece: k }` and `join` = owner. `window` is measured on the pieces
   with the measure `prepare` uses: `T_k` = sum of `weighted_lengths(piece k)`, `C_0 = 0`, `C_{k+1} = C_k + T_k` summed
   in piece order, `T = C_n`, `window = [C_k / T, C_{k+1} / T]` (piece k's upper bound and piece k+1's lower bound are
   one f64). The cut vertex is a vertex of this measure: it changes the cos-latitude weight of only the segment it
   splits, by centimetres, and both ends of the remap (step 2) use it. `LinesRead`/`LineVerticesIn` keep counting source
   parts and vertices; count `LinesCut`, `LineCuts` (`LineBorderEnds` is counted in rejoin, step 5).
2. `prepare` splits `between`: each `span(r)` remapped `f' = (f − w0)/(w1 − w0)` then clamped as today (boundaries and
   extents). `insert_boundaries` on the piece recomputes `T_k` from the same vertices in the same order, so `f'·T_k = f·T
   − C_k` up to rounding: a transition lands at one place of the cut line, whichever piece holds it. A boundary at the
   cut (`f = C_{k+1} / T`) maps to 1 in piece k and 0 in piece k+1 and reuses the cut vertex in both (no vertex
   inserted). `Extent.whole` keeps source-level wholeness (`r.whole == 1` or `a <= 0 && b >= 1` *before* the remap).
   Ranges outside the window collapse to `from == to`.
3. Border ends never pair in a cell: when building the end keys (`run`, the `e[end]` loop), an end whose vertex is
   `on_border(p, stroke_join_level)` (every cut end, and a real end that lies on a border) gets a unique node `join <<
   112 | 0xFFFF << 96 | u32::MAX << 64 | (2l+end) << 32 | (2l+end)` (`x = u32::MAX` is never a grid x) instead of `(join,
   class, x, y)`; `pair_ends` leaves it a singleton, so `walk` starts or ends a stroke there and rejoin pairs it.
   Two lines ending at one border point inside one cell now pair in rejoin with the same loop, together with any ends
   at that point from the other cells. `pair_ends` calls `pair_group` per group (unchanged behaviour); `walk`,
   `centre`, `gather` unchanged.
4. Record stroke ends on borders (`run` units loop, `cut_ends(c, chain)`): the first entry's entering end and the last
   entry's leaving end, when that end's vertex is `on_border`, give a `CutEnd` with `at` (the vertex), `away` and
   `end` (from its terminal line's `Prep`), `line` (`c.line_key` of that line, without `piece`). Per unit chunk keep
   `(feature index, at, line, away, end, fact, id, tiebreak, class hash)`; after `write_shard(want)` attach `row` (skip `DROPPED`);
   `write_lines` stamps `shard` and pushes into `Held::cut_ends` under the dataset. Centre units do the same with
   `CentreLine.border` (step 7) under the centre dataset.
5. Serial pass (`rejoin::rejoin`, in `write_held_types` right after `written`, before verify jobs, once per dataset in
   `Held::cut_ends`; its own stage guard `ingest.held.chain`, after B's `ingest.held.write`, before
   `ingest.held.verify`): sort by `(class, at, line, part, end, shard, row)`; per key `(class, at)`: first, cut ends
   (`end` bit 1) sharing one `line` and `part` pair two by two in sort order (a cut's two halves, so the uncut walk is
   kept); then the rest go through
   `pair_group` with `straightness` of their `away`s and the in-cell `cos_limit` (from `stroke_max_deflection_deg`), ties
   by sort order, as in-cell `pair_ends`. Each pair unions its two features (dense indices from sorted unique `(shard,
   row)`); ends left unpaired -> `LineBorderEnds`. A 2+ component's head: `fact` = sum
   of member `length_m` in `(shard, row)` order; `id` and `tiebreak` = the member's with the smallest `(id[1], id[0],
   tiebreak, shard, row)` (`stroke_key`'s order, so the chain takes the id an uncut walk gives it). Every member gets
   the head. Cycles need no special case.
6. Patch (`rejoin::patch`): patched shards in parallel; `patch_heads` maps the shard with `MmapMut`, casts its FEATURES
   section to `&mut [FeatureRow]`, sets `id`, `tiebreak`, `fact` per row, flushes, rehashes with blake3 `update_rayon`.
   Rows stay in place; patched rows leave the written `(tiebreak, id)` order, which nothing searches by (fix the
   comment on `ShardView::features`). `--verify` stays exact: every part, range, piece, interior, wide-box and attribute
   hash in `check.rs` is keyed by `[shard_hash(name), row]` instead of the feature id (chunk side `row_of`, store side the
   row, `piece.feature`, the interior's row), and `feature(..)` hashes the key with id, tiebreak, fact, class and parts.
   A patch then changes one hash per row; `head_delta` is it new minus old. In `done`, set `entry.base` and add the
   `head_delta` sum to the shard's check. Add `StrokesRejoined`, `LineBorderEnds` to `per_ds`; note `"{id}: {cuts}
   join-cell cuts, {n} strokes rejoined, {u} border ends unpaired; rejoin {s:.3} s"`.
7. Centre lines: key widened to the 4-tuple. `candidates` fills `Cand.border` from the stroke's end vertices
   (`on_border`) and the end lines' `c.line_key`. A stretch is a **border stretch** at its first (last) sample when that
   sample's arc position on side a lies within `CUT_REACH · a.gap` of a border end of a, and its foot on side b within
   `CUT_REACH · b.gap` of a border end of b. At such an end: (i) the `min_run_m` test is skipped, since the stretch
   continues across the border (without it, a stretch cut near one end leaves a short half that neither emits a
   centre nor splits its sides); (ii) `centre_line`'s end vertex there is set to the integer midpoint (its `mid`) of the
   two sides' border points, which both cells compute identically: the two sides' halves end at the same points in
   both cells, and when both points lie on one border the midpoint lies on it too (that coordinate is exact, the other
   rounds ties-even), so the centre end keys `(class hash, point)` like a line's; (iii) `CentreLine.border` at that end
   = the smaller of the two sides' source line keys `(id_hi, id_lo, part)`: the same two source parts cross in both
   cells, so both halves carry one `line` and pair first, the centre's halves-first clause. The centre `CutEnd`'s
   `away` comes from `CentreLine.xy` (end vertex to its neighbour). Centre ends go through steps 4–6 in the centre
   dataset: the halves share one end, the summed `length_m`, one id and one tiebreak, and bake merge joins them below
   z8.

Settled: `between` at the cut via a window measured on the pieces + remap (one measure for both ends; a boundary at the
cut maps to 1 in piece k and 0 in k+1, cut vertex reused). The chain owns the head (`length_m`, id, tiebreak), so
`mercator_scale`, `px_zoom`, `rank`, `feature_min_zoom` and every length gate agree on all pieces. Centre lines snap
and chain (step 7; was A2). The default profile's `boundaries` layer merges with `min_length_px = 0.0` (was A3): it is
the only line layer drawn below z8 without `merge` (waterways from z9, ferries z8, rail z12), and ingest already joins
equal-class boundary ends that meet in pairs, so the merge joins little but the cut pieces; a profile's own unmerged
line layer keeps two features below z8, its `merge` being the knob. A4 (settled by the owner): one border-end key
`(stable class hash, exact grid point)` for cut ends and real ends on a border alike, the two cut ends of one source part
pair first at a key and the rest pair with the in-cell loop (`pair_group`, `straightness`), so a line ending exactly on a
border pairs with ends from both cells. A line crossing a border several times: alternating pieces with distinct
`piece`, border ends never pair in-cell, the pass pairs them all, halves first. A sub-segment on a
border goes east/south (half-open). Near a corner a 1–2 step piece in a third cell is valid and chained. Tile edges:
for z ≥ 8 the z8 border is a tile edge and the pieces meet at the pinned cut node inside the clip square; for z < 8 the
merge rejoins them. The west piece's last vertex falls in the east z13 cell (one extra one-vertex store piece per cut
end; already handled). Bake merge (`join.rs`) joins when every output column and the sort key are equal and exactly two
ends meet; after the patch the pieces' rows are equal; the merged feature takes the smallest id, the same on every
piece; pieces share `feature_id(gers)` (same road, not a collision). Memory: planet ~0.7–1.5 M cuts, ~150–220 MB of
`CutEnd`s after the line write phase at the cut-key size, plus 16–24 B per `CutEnd` for A4's `at`, `away`, `end` and
`line` (~+50–70 MB peak in rejoin planet-wide; Italy ~20 k cuts, ~3 MB, ~+1 MB). Patch cost: seconds on Italy.

Determinism: pieces, owners, windows are pure functions of geometry (integer midpoints, fixed f64 ops in piece order);
border stretches and snapped ends are pure functions of the cell's strokes; rejoin sorts into a total order, sums in
`(shard, row)` order and picks the head by a total order; patches are positional, hash over final bytes. Rejoin pairs per key in the total order `(class, at, line, end,
shard, row)` with `pair_group`'s deterministic loop.

Edge cases / residuals: duplicate rows dedupe as before; `DROPPED` strokes drop their records (the kept copy carries
the keys). Part `size` and keep stay per piece: a piece under `min_size_px` at a zoom hides while the rest shows (a gap
under `min_size_px` at the cut; a stroke under about twice `min_size_px` across a cut can vanish) (A1, settled by the owner: head only). Split zoom per
cell run (sides may switch at different zooms across the border, as at every run boundary). Oblique crossings (a
residual of decision 1's per-cell matching): the two sides of a divided road cross the border `gap / tan θ` apart along
the road; on that stretch neither side has a partner in its cell, so no centre there and both sides draw (under 1.5 px
apart below the split zoom); within `CUT_REACH` (θ ≳ 14°) the centre halves still snap and chain, flatter crossings and
roads running along a border don't (rare). A border stretch the other cell doesn't match is a short centre an uncut run
under `min_run_m` would have dropped; counted in the centre dataset's `lines.border_ends`. Near a corner the two
sides' border points can lie on different borders; their midpoint is then on neither, but both cells compute the same
point, so the halves still share the key. A part whose two real ends meet at one border point (a ring closing there)
has no cut ends, so it pairs with the in-cell loop exactly as inside a cell. Bake merge needs exactly two equal-row ends: where another equal-row line's end or cut falls on the
same grid point as a cut, the pieces stay two features below z8 (as at any such point today; ingest's rejoin pairs a
cut part's halves first and is unaffected).

Verification: static checks. Step 0 is A's first commit. A's Rome before-side ingest and bake use that commit instead
of main. This costs no extra run and keeps "every mismatching tile holds a border-crossing line" exact. Step 0 needs no
run of its own, because its invariant is visible in the code. Rome `12.0,41.5,13.0,42.3` (vertical border 12.65625 E, row border ~42.03 N, their
corner), ingest on the step-0 commit and the branch with `--verify`: branch verify equal (proves the row keys, patch and delta);
`lines.cuts` in the hundreds, `lines.border_ends` ≈ 0 (`segment.line`: only real ends with nothing to meet;
`segment.line.centre`'s small), strokes up by ~cuts. `kiln-check same` archives: every mismatching tile holds a road, rail,
ferry or boundary crossing x = 12.65625 or y ≈ 42.03 N (a rejoined stroke changes `length_m`, id and tiebreak along its
whole length, so gates, ranks and feature order change wherever it runs) or is a z0–z7 tile with a boundary or merged
pieces; spot-check mismatching tiles away from the borders in the viewer; a mismatching tile without such a line is a
bug. Probe bake (default profile + `length_m` on roads and rail, `feature_ids` on): A24 (crosses 12.656 E) and A1
(crosses 42.03 N) carry the same id and equal `length_m` on both sides, equal to the merged z7 feature's; both sides
appear from the same zoom unless a piece is under `min_size_px` there. Centre lines across 12.656 E crossing at
θ ≳ 14° share an end, have equal `length_m` and form one z7 feature. Boundaries crossing the borders are one feature
below z8. Viewer at z9–z11 around (12.656, 41.95) and the corner. Italy: counters (`lines.border_ends` ≈ 0),
rejoin+patch wall (seconds), ingest CPU/store/archive size ≈ main, bake time unchanged.

Files: `ingest/src/{chunk,map,strokes,centre,write,check,lib}.rs`, new `ingest/src/rejoin.rs`,
`store/src/{build,view}.rs`, `core/src/counts.rs`, `profile/defaults/profile.toml` (`boundaries` merge). Overlaps: E in
`map.rs` (`Shaper::part`), C in `map.rs` (`Mapper::batch`), in `check.rs` (a new store column hashes under the row key)
and in `write.rs`/`chunk.rs`/`strokes.rs` if `country` reaches line tuples; B in `lib.rs` (`write_held_types`); D, E, H
in `profile.toml`; counters everywhere. Builds in stage 1 beside B, F, H: B wraps the four existing `write_held_types`
phases in guards, A adds the rejoin step with its own guard between write and verify; the main session places A's
`ingest.held.chain` after B's `ingest.held.write` at merge. Stage 2 pieces (C, E, G) start from main with A merged.

## C. Hierarchy columns and every feature's country (decisions 9, 6; issue #10 hierarchies)

Shared names change (settled C1; replaces the "Hierarchy columns" sentence under Shared names): store column `country`
stays the ISO 3166-1 alpha-2 code. Hierarchy columns (`division` only): `country_name`, `country_id`, `region_name`,
`region_id`, `county_name`, `county_id`, `locality_name`, `locality_id`. Overture's own `region` (ISO 3166-2 code) keeps
its name and meaning. D still needs only `country`.

Goal: at ingest a dataset can store `country` and, on `division.point`, the eight hierarchy columns, all from one chosen
hierarchy. On types without hierarchies, `country` comes from a point-in-polygon test of one representative point
against Overture's country areas. That point lies inside the feature and inside the ingest extent. One config rule,
`[disputes] prefer`, decides both the hierarchy choice and which country wins where areas overlap. Columns are computed
only when listed, and in `columns = "profile"` mode only when the profile reads them (via B's `for_profile`).

Findings (release 2026-11-18.0, DuckDB against S3):
- `hierarchies` is `list<list<struct{division_id, subtype, name}>>`, country down to the division itself (Roma =
  [Italia country, Lazio region, Roma Capitale county, Roma locality]). Entries carry no codes. Overture's `region`
  column on `division`/`division_area` is the ISO 3166-2 code (Roma: `IT-62`), so a hierarchy *name* can't share that
  name (decision 9 wants names and ids, including the country's name).
- Dependencies sit under their country (Mayagüez = [United States, Puerto Rico dependency, ...] with row `country =
  PR`), so the stored `country` is the code of the deepest country-like entry (dependency if any, else country).
- No disputes in hierarchy data yet: no division has more than one hierarchy and none has `perspectives` (all 4.71 M
  checked; Crimea is a single hierarchy under UA). The rule must still exist. The Italy run can't exercise it.
- 272 country/dependency areas with `is_territorial = true` (land + territorial sea), 5.8 M vertices, largest 220 k (AR);
  dependencies are not nested in their parent. Test points: Campione -> IT, Lake Lugano -> CH, Lake Maggiore -> IT, San
  Marino -> SM, Vatican -> VA, mid-Adriatic -> none.
- Territorial areas overlap today: CA/US 0.36 deg², AR/CL 0.19, KR/XB 0.17, DE/NL 0.04, MM/TH, TW/XR, ES/FR, HR/RS,
  ES/MA, HR/SI (Piran), IR/XN, IR/XM, DE/LU, BO/BR, RS/XK, FR/IT (Mont Blanc), MF/SX. The overlap rule is needed now.
  Inside the Italy bbox: FR/IT and HR/SI.
- Overture uses user-assigned `X*` codes (XK, XB, XR, XN, XM, XH); passed through as given.
- Row-group stats can't skip division_area row groups (572 of 608 may hold country rows); bbox-overlapping geometry:
  Italy 457 MB, Paris 87 MB, planet 4.5 GB.
- Mapping keeps any feature whose *box* meets the job bbox (`map.rs` `wkb.intersects`), with its full geometry, so a
  representative taken from the whole feature can lie outside a bbox-sized grid. Every area containing a point inside
  the extent overlaps the extent, so a representative inside the extent makes the bbox-loaded areas complete.
- Bake binds an attribute whose name equals the dataset's key column as the key (`bake/src/row.rs`
  `LayerSchema::new`), so an ancestor named like a key column would be silently shadowed.
- The fingerprint hashes `IngestSettings::canonical()` (new fields enter it free); bake binds columns by manifest path
  (no format bump); `kiln_geom::interior_nodes` and `cut::walk` give inside cells and segment cells;
  `kiln_geom::label_anchor` gives a point inside a polygon and off its holes.

Names:
- `kiln_settings::DatasetSettings.ancestors: Vec<String>` (`#[serde(default, skip_serializing_if =
  "Vec::is_empty")]`, order kept; values are shared column names, e.g. `ancestors = ["country"]`).
- `kiln_settings::IngestSettings.disputes: Disputes { prefer: Vec<String> }`; TOML `[disputes] prefer = ["UA"]`: among
  candidate hierarchies or areas, the earliest code in `prefer` wins.
- `kiln_overture::ANCESTORS: [&str; 9]` = `country`, `country_name`, `country_id`, `region_name`, `region_id`,
  `county_name`, `county_id`, `locality_name`, `locality_id`; `kiln_overture::ancestors(spec) -> &'static [&'static
  str]` (`division`: all 9; `division_area`, `division_boundary`, `address`: none, they have their own `country`; every
  other type `["country"]`).
- New `crates/ingest/src/country.rs`: `pub(crate) struct Countries`, `Countries::load(ctx, plan, run, areas: bool)`, `fn
  code_of(&self, division_id) -> Option<[u8; 2]>`, `fn country(&self, p: Pos) -> Lookup` (`None | One(u16) |
  Disputed(u16)`), `fn bytes(&self) -> u64` (resident size).
- `kiln_geom::holds_point(xy: &[Pos], ends: &[u32], p: Pos) -> bool` (in `label.rs`): exact `i64` even-odd test,
  half-open, holes excluded.
- `AttrPath.ancestor: Option<u8>` (index into `ANCESTORS`; `attrs::gather` skips these);
  `attrs::gather_hierarchy(batch, rows, first, countries, prefer, cols)`, `attrs::fill_country(points, first,
  countries, prefer, col)`.
- Counters `CountryNone` "country.none", `CountryDisputed` "country.disputed", `HierarchyPreferred`
  "hierarchy.preferred", `HierarchyUnknown` "hierarchy.unknown"; stage `ingest.countries`.

Steps:
1. overture: `ANCESTORS`, `ancestors(spec)`; ancestor names that aren't spec columns become derived `Str` slots in
   `LogicalSchema` (on `division` the 8 hierarchy names; elsewhere `country`); derived slots are `RANGE_LEVEL` on lines
   and `ROW_LEVEL` otherwise (today all `RANGE_LEVEL`). On `division`, `country` is the spec slot; as an ancestor it
   stores the chosen hierarchy's code under that name. B's `stored(slot)` returns the derived names.
2. settings: `ancestors`, `disputes`; `validate`: `prefer` entries two ASCII uppercase letters, no repeats.
   `for_profile` (B's function, the "C rule"): filter `ancestors` by R like `attributes`; reset `disputes` to default when
   no kept dataset has ancestors (a `prefer` edit then doesn't re-ingest a store without such columns).
3. `load_settings`: each ancestor must be in `ancestors(spec)` (error names the dataset and suggests the attribute where
   the type has its own column); within one dataset, the `key.subtype`/`key.class` columns, `attributes` paths and
   `ancestors` are disjoint (error names the dataset and the name; on `division.point`, listing `country` in both
   `attributes` and `ancestors` suggests dropping the attribute); no `ancestors` on derived ids (label/centre inherit).
4. `plan.rs`: `MappedDataset.attrs` = `attributes` then one `AttrPath { root: name, tail: [], kind: String, ancestor:
   Some(i) }` per ancestor (kinds, `Chunk::new`, label copying, `LineDataset::fields`, `write_shard` unchanged).
   Ancestors are not in `lists`, so they are never recorded `absent` and never in the mask by name. With `division`
   ancestors the mask adds `hierarchies.division_id`, `hierarchies.subtype`, `hierarchies.name`, `country` (a release
   without them yields nulls, `country` from the row where present). `IngestPlan.countries: Need { None, Codes, Areas }`
   (`Areas` if any type without hierarchies lists `country`, else `Codes` if `division` ancestors are listed).
5. `country.rs` load, two reads through B's `Remote`/cache. (a) `list_files(source, DivisionArea, bbox)`; every
   bbox-overlapping row group, in parallel, mask `subtype`, `is_territorial`, `country`, `division_id`, `bbox`. Every
   country/dependency row enters the code table (`code_of`); territorial ones whose row `bbox` meets the extent are the
   areas. (b) `Areas` only: the `geometry` chunk of just the row groups holding an area; decode with `Wkb` and the
   existing ring cleaning; per area its m² area (map.rs `polygon_area`, made `pub(crate)`). Sort areas by (code,
   division_id), dedup by id (index = position; thread-independent). Reads run under their own `Budget::new(memory)`,
   permit = fetched bytes ×2. Dense grid over the extent (planet: world) at the finest level ≤ 14 with ≤ 2^24 cells,
   `u32` cells: 0 none, 1..=N wholly inside area n−1, else an index into `mixed` (planet level 12, ~67 MB + edges; Italy
   ~1 MB + edges). Build: per area `interior_nodes(level)` marks inside cells (two claims -> mixed); `walk` on every edge
   marks boundary cells, each keeping the candidate's edges in it and its winding at the cell's lower-left corner
   (row-line sweep per area, as `interior.rs`). Query: O(1) for whole cells; mixed cells: corner winding + crossings up
   the left side to `p.y` + crossings rightward to `p`, exact `i64` half-open predicates. Several containing areas ->
   earliest code in `prefer`, else the smallest area (ties: lower code), count `CountryDisputed`; outside the grid or
   every area -> null (`CountryNone`). `bytes()` = grid + mixed edges + per-area data.
6. `lib.rs` `run`: after `plan::build`, when needed, `Countries::load` in `run.stage("ingest.countries")`, stored in
   `IngestCtx.countries: Option<Countries>`. `write_store` builds its budget from what is left: `Budget::new(memory
   .saturating_sub(io.reserved + countries.bytes()))` (0 without countries), so no permit ever holds the index and a
   head clamped to the total stays admissible. Manifest attribute order: points/polygons `attributes`, `ancestors`;
   lines `attributes`, `ancestors`, `range_attributes`, derived (must match step 4).
7. `map.rs`: one representative point per mapped feature, pushed into `s.points[k]` where the feature is pushed; the
   extent is `ctx.opts.bbox` as a `Pos` rect (no bbox: everything is inside). Point: the first point inside the extent.
   Line: the middle vertex (by index) of those inside the extent; none -> the midpoint of the first segment's stretch
   inside the extent. Polygon: P = the largest polygon whose box meets the extent (Labeler's order: area, then Hilbert
   of first vertex; `Labeler` gains `largest(.., extent)` and `anchor` uses it with no extent); c = centre of (P's box ∩
   extent); c if `holds_point(P, c)`, else `label_anchor(P)` if inside the extent, else P's middle outer-ring vertex
   inside the extent. No candidate -> null (`CountryNone`). In the gather loop skip ancestor paths, then
   `gather_hierarchy` on `division.point`, `fill_country` elsewhere; line rows fill `line.attrs` the same way. Points
   are taken before A's border cut, so cut pieces share the country.
8. `gather_hierarchy` per row: `cl(h)` = last `dependency` entry else first `country` entry; `code(h)` =
   `code_of(cl(h).division_id)` for every h (the row's own `country` is never assumed to describe a hierarchy). Rank
   `(tier, pos, h)`: tier 0 code in `prefer` (pos = its index), tier 1 known code not in `prefer`, tier 2 unknown (no
   `cl` or no code); the smallest wins. Write `country = code(chosen)`, `country_id`/`country_name` = id/name of
   `cl(chosen)`, `region_*`/`county_*`/`locality_*` = name and id of the last entry with that subtype (null if none).
   If every hierarchy is unknown, h = 0 is chosen and `country` = the row's own `country` (also the rule for null or
   empty `hierarchies`, where the other columns are null). Count `HierarchyPreferred` when chosen ≠ 0, `HierarchyUnknown`
   per row with ≥ 2 hierarchies and any of them unknown.
9. `defaults/ingest.toml`: no `[disputes]` table (`prefer` empty; deployments set it); `ancestors = ["country"]` on
   building, water, land, land_use, infrastructure, segment, place; `division.point` all 9 ancestors, `country` removed
   from its `attributes`, `region` (ISO code) kept there; `hierarchies.division_id` left (profile mode drops it when
   unread).

Determinism: areas sorted by (code, id); grid built from that order; representatives, lookups and choice are pure
functions of row + `Countries` + settings; parallel loading only collects. The store depends on the bbox through which
areas load and through the extent clamp on representatives (as it already does through the extent).

Edge cases: a feature crossing a national border gets its representative's country, one per row: a segment crossing a
border carries one `country` (also after A's cut), and a stroke changes country only where its member segments'
countries change. A feature crossing the extent edge gets the country of a point of it inside the extent; one with no
point inside -> null. Overture splits at ±180; places have no hierarchy and get `country` by lookup
(`addresses.country` unchanged); coastal features match via territorial sea, open-sea water/bathymetry -> null; `X*`
codes pass through; overlaps without a `prefer` match go to the smaller area (X* disputed areas over their parent,
Mont Blanc to IT, Piran Bay to SI); macroregion, macrocounty, localadmin, neighbourhood ignored;
division_area/boundary keep Overture's own `country` (boundaries between two countries have none); `division.point`
keeps Overture's `region` code as given, so under a future dispute it may describe hierarchy 0 while `region_name`
describes the chosen one; a hierarchy root missing from the code table ranks after every known one.

Verification: static checks. Italy on the home server (`cache = true`, `columns = "profile"`, probe profile outputting
`country`, `region` and the hierarchy columns): (1) `ingest.countries` time/memory and the ingest budget shrunk by
`bytes()`; `country.none` only open-sea water and bathymetry (no land features at the bbox edge);
`country.disputed` non-zero only around Mont Blanc and the Bay of Piran; `hierarchy.preferred` and
`hierarchy.unknown` 0. (2) viewer at z14: SM (12.45,43.94), VA (12.453,41.903), Campione (8.97,45.97) IT inside CH,
Lake Lugano and Ticino CH, southern Lake Maggiore and Livigno IT, Ventimiglia vs Menton, Gorizia vs Nova Gorica, Malta,
Corsica, Tunisian coast, roads crossing 6.60 E read FR; Mont Blanc reads IT. (3) Roma locality reads `country_name =
Italia`, `region = IT-62`, `region_name = Lazio`, `county_name = Roma Capitale`, `locality_name = Roma`; a San Marino
castello `country = SM`. (4) `prefer = ["FR"]` re-ingests and only Mont Blanc features change; with no ancestors read
the same edit re-ingests nothing.

Files: `overture/src/{lib,schema}.rs` (B adds `stored`), `settings/src/{ingest,lib,validate}.rs` (B owns `for_profile`;
E adds `simplify`), `settings/defaults/ingest.toml` (E), `ingest/src/lib.rs` (A, B, E, G: G's admission builds on the
reduced budget total), `ingest/src/plan.rs` (B), `ingest/src/map.rs` (A, E), `ingest/src/attrs.rs`, new
`ingest/src/country.rs`, `core/src/counts.rs`, `geom/src/{cut,label,lib}.rs` (`walk` public, `holds_point`). D needs
only `country` and the `ancestors` listed in step 9.

## F. Union fixes (decision 10)

Name change against the earlier draft of this section (not a Shared name; E builds to it): `union` reports one
`Status` per group in place of `moved: &mut Vec<bool>` and `counts`; `Status::count` does today's drop counting.

Goal: cut union time (44% of the Italy bake) without losing accuracy: (1) union each touching cluster of a merge
group separately, valid isolated members pass through, and a group whose cluster fails or moves is redone as today's
full-group union; (2) the post-union check becomes `[bake] check_union` (default true); (3) packed sort keys; (4) a
banded x-sweep instead of the uniform grid for `node`'s pair search. Re-noding only dirty segments: not built (owner).

Code facts: `merge` (`bake/src/unit.rs:979`) groups by equal rows; `touching` (line 1111) marks members whose
outer-ring boxes (`bounds`, line 1099) meet; marked and invalid members go into one `union` group per merge group.
`union` (`geom/src/union.rs:18`) counts drops itself and leaves an empty feature range alike for a failed solve, an
empty result and a result failing `feature_valid` (line 29): the caller can't tell them apart. Union fills winding > 0
(`trace`, line 443; `seg`, line 705, orders `p < q` and carries direction in `w`). `node` (line 143) builds a `Grid`
every round; one rounded crossing anywhere in round 0 makes `snap` (line 172) treat every split point of the group,
exact ones too, as a hot pixel. `below` (windings `west`, `holder`) needs a grid over the final segments; the exact
path builds it twice. `valid::Seg` keeps input direction `a -> b`; `conflict` true means the pair breaks validity
(`valid.rs:330`). `feature_valid` doesn't test ring nesting: two nested shells in one feature, or a hole outside its
shell, pass. Rome probe: every group noded exactly in 1 round, or rounded in round 0 and changed nothing in round 1;
the 1,300 rounded groups carry 65–81% of union time; calls ≥ 1,024 segments carry ~80%. The prototype filter raised
`bake.ns.merge` by 1.2 s (`feature_valid` on pass-through members). Only 0.4% of vertices belong to members touching
only at shared endpoints. `valid.rs:50` notes the plain x-sweep's active list grows too long above 256 segments
(hence y-bands).

Names:
- `kiln_geom::union(groups: &RingGroups, check: bool, s: &mut UnionScratch, out: &mut Rings, status: &mut
  Vec<Status>)` — final signature (E's `gap.rs` calls it). One feature range per group in group order as today
  (empty unless `Done`/`Moved`); `status[g]` per group; `union` counts nothing.
- `kiln_geom::Status { Done, Moved, Empty, Failed }` (`union.rs`, re-exported): `Failed` = the solve failed (`node`
  out of rounds, `windings`/`trace`/`assemble` false) or `check` and the result fails `feature_valid`; `Empty` =
  solved to nothing; `Moved` = a kept result whose noding rounded a crossing after round 0; `Done` otherwise.
  `pub fn count(self, counts: &mut Counts)`: `Failed` -> `DroppedInvalidAfterUnion`, `Empty` -> `DroppedDegenerate`,
  else nothing. A single call (repair, the fallback, E) treats `Moved` as `Done`.
- New `geom/src/cluster.rs`: `kiln_geom::{ClusterScratch, clusters}`, `pub fn clusters(rings, members: &[u32], s,
  cluster: &mut Vec<u32>, valid: &mut Vec<bool>)` (`cluster[i]` = smallest member index in i's cluster; `valid[i]` =
  member i passes `ring_checks`, no pair of its segments `conflict`s, and its rings nest as their roles say).
- New `geom/src/sweep.rs`: `pub(crate) struct Sweep` with `reset(n, y0, y1)`, `add(i, lo, hi, f)` (calls `f(j)` once
  for every earlier box meeting `[lo, hi]`, then adds i; `lo.x` non-decreasing), `stab(x, y, f)` (every added box with
  `lo.x < x <= hi.x` and `lo.y <= y`, each counted only in the band of its `lo.y`). Reusable by E.
- `Counter::UnionFallbacks` "union.fallbacks" (merge groups redone in full); `Rule.check_union: bool`;
  `BakeOptions.check_union`; `JobBake.check_union` (`#[serde(default = "on")]`, `fn on() -> bool { true }`).
- Private: `union.rs` `fn key(GridXY) -> u64` (`(x as u32 ^ 1<<31) << 32 | (y as u32 ^ 1<<31)`), `fn seg_key(&Seg) ->
  u128` (`key(p) << 64 | key(q)`), `Work.moved: bool`; `cluster.rs` `fn near<T>`, `fn reaches<T>`; `valid.rs`
  `pub(crate) fn ring_checks(rings, f) -> Option<bool>` (`Some(small)` when every ring passes length, area-sign,
  zero-length checks); `Seg`, `seg`, `conflict`, `meet`, `orient` become `pub(crate)`.

Steps (each lands green; 1–3 give identical tiles and counters):
1. Switch and status: `job.rs` field (`Job::new` true), `run.rs` copies to `BakeOptions`; `bind.rs` builds `Rule`
   with `check_union: true` and adds `BoundProfile::check_union(&mut self, on)` (sets every rule; `bake()` calls it
   after `bind`). `union` takes `check` and `status` and drops `counts`: per group `Failed` if `group` fails, `Empty`
   if nothing is left, `Failed` if `check` and `feature_valid` fails, `Moved` if `Work.moved` (cleared per group, set
   in `node` when `rounded` in round ≥ 1), else `Done`. `repair` and `merge` pass `rule.check_union` (`merge` takes
   `rule: &Rule` instead of `show_ids`) and call `status[g].count(counts)` per group; update the union.rs test helper.
2. Packed keys: `solve`'s initial sort and the `frags` sort use `seg_key`; `snap` sorts `verts`/`front` by `key`
   (`binary_search` stays valid); `resplit` merges the sorted clean run (`next`) and `frags` into `segs` in one explicit
   two-run merge (clean wins ties) then `cancel` (the `swap` and stable sort after `resplit` go); `graph` sorts only
   q-sides as `qhalf: Vec<(u64, u32)>` and merges comparing `(key(p_e), 2e)` with `(key, 2e+1)` (same total order).
3. Banded sweep in `node`: `gather` also folds `y0`/`y1` (valid every round: fragments stay in their source's box).
   Each round `reset(n, y0, y1)` with `isqrt(n)+1` bands (≤ 1024, clamped), then over `segs` in order `add(i, lo, hi,
   |j| if dirty(i) || dirty(j) { rounded |= split_pair(..) })`. Band lists hold `Act { x1, y0, y1, i }` (16 B); entries
   with `x1 < lo.x` dropped by `swap_remove`; a pair reported only in the band of `max(lo.y)`. The grid is built only
   where used: before `snap` in a round that rounded, and once after the loop if it doesn't index the final `segs`.
   Gated: if `bake.ns.union` on Rome/Siena is slower than step 2, the numbers come back to the owner.
4. Clusters: `valid.rs` factors `ring_checks` out of `feature_valid`. `cluster.rs`: (1) gather `Edge { seg:
   valid::Seg, member }` for every ring; `ring_checks` per member seeds `valid`; track `small`, `y0`/`y1`; one query per
   ring (not per polygon): its first vertex, with its member and ring. (2) Sort edges by min x, queries by `key`;
   dispatch `<i64>`/`<i128>` on `small`. (3) One sweep. Before adding the first edge with min x ≥ q.x,
   `stab(q.x, q.y)`; per reported edge not of q's own ring, orient it explicitly: `(l, r, d) = (a, b, +1)` if
   `a.x < b.x` else `(b, a, -1)`; skip unless `l.x < q.x <= r.x`; `orient(l, r, q) > 0` (edge below q) -> push
   `(member, d)`, `== 0` (q on the edge) -> push `(member, ON)`. Windings count in shells: `d` is scaled so a point
   inside one positive-area ring reads 1. Sort pushes by member and sum each run: another member with a nonzero sum or
   an `ON` -> union the two; q's own member (its other rings) must read 0 at a shell's vertex and 1 at a hole's, else
   (or `ON`) `valid[m] = false`. Adding edge i, per candidate j from `add`: same member, member still valid:
   `conflict(i, j)` true -> `valid[m] = false`; different members not in one set: `near(i, j)` -> union. (4)
   Union-find keeps the smaller root; `cluster[i] = find(i)`. `near(s, t) = reaches(s, t.a) || reaches(s, t.b) ||
   reaches(t, s.a) || reaches(t, s.b) || meet(s, t) != None`; `reaches(s, c)`: s meets the closed square c ± 1 (box
   test, then the four integer corners not strictly on one side; orientations only, no squares, no overflow).
   `unit.rs` `merge` per group after the fill check (E's gap line first, then boxes and `touching`): untouched members
   as today (`feature_valid` true -> `kept`, else invalid); touched members -> `clusters`. Lists, each in group
   order: `alone` = `kept` then `single` (touched, valid, alone in its cluster); `to_union` = touched or invalid
   members (today's union input, kept for the fallback). Union groups: every cluster of 2+ and every invalid member
   alone in its cluster or untouched, ordered by cluster id (smallest member index), members in group order. `Pending { first, unions:
   Range<u32>, kept: Range<u32>, single: Range<u32>, members: Range<u32> }` (`kept`/`single` into `alone`, `members`
   into `to_union`). One batched `union` (`check = rule.check_union`) over every union group of the unit. A pending
   group is redone when one of its unions is `Failed` or `Moved`, unless its only union group is all of `to_union`
   (that call already is today's): one union group per redone pending group over its `to_union` members, copied
   from `out` (members stay in `out` until composition), in a second batched call into `retry: RingGroups` /
   `retried: Rings` / `retry_status`, adding `UnionFallbacks`. Counting: a redone group counts its retry's status
   only, every other group each union's status. Composition after both calls: redone -> retry result, then `kept`;
   else union results in order, then `kept`, then `single`. `UnionCalls`/`UnionVertices` count both calls;
   `MergePassThrough` counts every member emitted as it is. Clustering runs under `Phase::Union`; the `bake.ns` note
   in `bake/src/lib.rs` becomes "union: clustering and every union, in repair and merge".

Correctness of the partition: contact R = two segments of different members with meeting closed boxes and Chebyshev
distance ≤ 1 (= `near`: the distance between two segments is reached at an endpoint of one); winding W = a ring's
first vertex at nonzero winding of another member, or on its boundary. Clusters are the components of R ∪ W.
(1) Fills are separate: for X, Y in different clusters no segment of one meets the other's boundary, so each ring of Y
lies in one face of X's arrangement and reads there what its first vertex reads, 0, and the same for X's rings
against Y; so wherever X's winding is nonzero Y's is 0. This uses no validity, so it holds for invalid members.
Union fills total winding > 0, so the full group's fill is the disjoint union of each cluster's fill, and a valid
alone member's fill is its own polygons (its rings nest as their roles say). (2) Hot pixels of union(K) are K's
split points and the vertices passed by bent segments, each inside its source segment's integer box and within ½
step of it; a segment c bent by hot pixel h passes h's pixel, so c's box meets the source segment's box at Chebyshev
distance ≤ 1: c ∈ K. (3) With rounding only in round 0, union(K)'s boundary lies within ½ step (Chebyshev) of K's
segments and inside their boxes: segments whose boxes don't meet stay apart, segments more than 1 apart keep a gap.
So the composed output is valid whenever every union result is. (4) Rounding after round 0 can move a boundary more
than ½: `Moved` redoes the group as today. (5) One case differs from today's group result: today one rounded crossing
anywhere in the group makes every split point a hot pixel, so a cluster that noded exactly is bent by ≤ ½ step around
its own exact crossings; alone it stays exact. Both are valid; the cluster result keeps the input geometry exactly
and no longer depends on unrelated features in the tile (a feature split across tiles agrees better), so it stands
and the verifier classifies it. (6) A `Failed` cluster redoes the group as today (decision 10, F1): today's group
can succeed where the cluster failed (different snapping, (5)), and the output is never worse than today's.
(7) Members whose outer-ring boxes touch no one pass through as today (unchanged behaviour); "first vertex on the
other's boundary" counts as contact (`ON`), and touching at shared corners counts as contact. Near test: Chebyshev ≤
1 within meeting boxes (sound by (2), fewer members than the prototype's Euclidean √2 with grown boxes, no squares).

Determinism: the sweep tests exactly the box-meeting pairs; `resplit` sorts fully and `rounded` is an OR, so `node`
output equals the grid's; winding sums are order-free; components are visit-order independent (smallest root);
orders come from group order; each cluster's result depends only on its members.

Edge cases: one-member and fill groups unchanged; an invalid member in contact goes to its cluster, an invalid member
in no contact (touched or not) is repaired alone; one query per ring of every touched member, holes included; a query
on another member's boundary joins them (one cluster too many is only slower); a query on its own member's other
ring makes the member invalid (repaired alone); zero-length segments make a member invalid and are tolerated by
`near`/`meet`/the winding count (`l.x < q.x <= r.x` never holds); coordinates ≥ `SMALL` take i128; duplicates cancel;
members abutting at a clip edge cluster, members merely sharing the edge from far apart don't; thousands of members:
union-find, bands ≤ 1024. `check_union = false` skips exactly the `feature_valid` on union results (repair, both
merge calls, E); member validity (`ring_checks`, `conflict` and nesting in `clusters`, `feature_valid` on untouched
members and in `finish`), `Failed` from the solve and the `Moved` fallback stay.

Verification: static checks incl. geom union tests (edge/corner squares, hole touching its shell). Home server, Italy
store, bake-only: (1) after steps 1–3, `kiln-check same` vs main on Rome identical; once with `check_union = false`;
`bake.ns.union` per step. (2) step 4 verifier: temporary uncommitted patch modelled on the prototype's mode 8 (`settle`,
`canon`, `verify`) running today's group union and the cluster path per merge group on Rome and Siena
`11.2,42.9,12.2,43.7`. Canonicalised outputs equal, else `snap_differs` when today's group rounded, the differing
clusters noded exactly and every vertex of each output lies within ½ step (Chebyshev) of the other's boundary, else
`geometry_differs`; `mixed_groups` (one cluster rounded, another exact) reported to show (5) is exercised;
`feature_valid` on every composed output -> `invalid_new`. Expect `geometry_differs` 0, `invalid_new` 0,
`union.fallbacks` 0. (3) 1 vs 8 threads identical. (4) full Italy vs main's 330 s: wall, `bake.ns.union`,
`bake.ns.merge`, `union.calls` (more, smaller), `union.vertices_in` (~−50%), `dropped.invalid_after_union` 0,
`union.fallbacks`, `merge.pass_through`, `features.out` identical to main. Expect at least the prototype's −37%
union+merge (~270 s).

Files: `geom/src/{union,sweep (new),cluster (new),valid,lib}.rs`, `bake/src/{unit,rule,bind,lib}.rs`,
`cli/src/{job,run}.rs`, `core/src/counts.rs`. Overlaps: E (`unit.rs` `merge`: E's `close_gaps` line stays first after
the fill check; this lands first; E also touches `UnitScratch`, `rule.rs`/`bind.rs`, `geom/lib.rs`, and calls
`union` with `Status`), B (`job.rs`, `run.rs`, counters).

## Build order

Pieces build in parallel worktrees, in three stages; each stage starts from main with the previous stage merged.
Line numbers in this plan are hints: builders find code by symbol name. Textual conflicts in shared files
(`core/src/counts.rs`, `cli/src/{job,run}.rs`, `ingest/src/lib.rs`, profile files) are resolved by the main session
at merge; in `ingest/src/lib.rs` `write_held_types`, A's `ingest.held.chain` guard is rebased onto B's guards.

1. A (strokes), B (cache/columns), F (union), H (MLT/f32). B's and H's
   focused comparisons run on their branches before the stage-1 merge, against main's Italy store.
2. C (needs B's `for_profile`, `stored`, `Remote`), E (needs A's `map.rs` and F's `union` signature), G (needs B's
   `ingest/src/lib.rs`).
3. D (needs C's `country`).

## Verification

Owner, verbatim: "Let's slow down on all that measuring things! Just work on the code and measure stuff like a Rome or
Paris but not whole italy until the very end". So every check and baseline before the end runs on Rome
(`12.0,41.5,13.0,42.3`) or Paris; wherever a section says Italy, it means Rome until the wave run. Italy runs once,
after stage 3.

Everything runs on the home server (`~/kiln-measure/italy`, Italy bbox 6.60,35.40,18.60,47.10). Disk there has
7.4 GB free; the pre-wave Italy store is 16 GB and the archives 2.9 GB. A second Italy store does not fit beside the
first, and an Italy byte-range cache does not fit beside a store. So: the pre-wave store and archives stay until B's
and H's stage-1 comparisons are done, then the stage-1 baseline ingest replaces them (pre-wave numbers are already
recorded in `plans/issues-wave1.md`); runs that need `cache = true` (decision 4, E's re-ingests) use a region whose
cache and store fit, unless the owner frees space for Italy.

Comparison rules, for every piece:
- Tiles are compared with `kiln-check same` in logical mode (decoded values, `engine_build` ignored). A metadata
  finding is expected exactly where the piece changes provenance (`store_root` when the store differs); any tile
  finding outside the piece's stated scope fails it.
- A piece is compared against the integrated revision before it (main with the previous stage merged), baked from the
  same store, unless its section says otherwise. Never against an archive from before an earlier stage's intended
  geometry changes.
- Ingest determinism (A, B, C): ingest once with one thread and once with all threads; `kiln-check same` on the two
  stores must report nothing. Bake thread-count checks do not stand in for this.

Baselines:
- Stage 1 baseline: once stage 1 is merged, one Italy ingest + bake from that main. Keep its archive, report and TASK
  log as `~/kiln-measure/italy/stage1/` (archive `stage1.pmtiles`), plus one remote Rome ingest's time and store root. Stage 2 (C, E, G) timings, lane use, fault counts and tile comparisons are
  stated against this baseline, not against the pre-wave 330 s / 7.84 lanes / 284k faults.
- Stage 2 baseline: the same for stage 2, kept as `stage2/`, for D.
- Wave run: after stage 3, one Italy ingest + bake of the whole wave, reported against the pre-wave measurement in
  `plans/issues-wave1.md` "Italy measurement".

## Decision points after the wave

- Decision 4 (barriers, serial centre matching): with `cache = true`, run a fully warm forced re-ingest (second run,
  every range from cache, `source.bytes.network = 0`) of the largest region whose cache fits the disk. Report per-stage wall time and lane use from the TASK/stage
  guards; idle barriers or serial centre matching show as lanes below cores while a stage runs. If either shows, it
  goes to the owner as a trade-off table; otherwise closed.
- Decision 7 (DP vs VW): closed by the owner: both stay, chosen per dataset by the `simplify` config (default "dp").
  Rome: VW archive +11.8%, roads +61% / rail +94% vertices, ingest CPU +11%, bake time equal.

## Settled trade-offs (owner, after both reviews)

Tables in the review notes; each is written into its section.

- A1: head-only patch. A4: one border-end key (stable class hash, point), a cut part's two halves pair first.
- B1: store reuse on equality of the narrowed-settings fingerprint.
- C2: pre-pass over division_area (two reads; ≤ ~2% of a cold ingest, 0 with the cache). C6: code table limited to
  the bbox; switch to complete when `hierarchy.unknown` is non-zero.
- E2: round joins. E3: `smooth` on polygons only. E9: VW floor at tol with the O(1) bound `max(dev) + h`.
- F2: `check_union` on each union result; composition covered by the partition proof and the offline verifier.
- G2: one index pass per zoom. G3: job order for small ingest jobs. G5: spill each task's directory entries to a file,
  read back in task order at `finish`.
