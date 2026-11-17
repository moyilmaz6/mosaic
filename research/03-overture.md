# 03 - Overture Maps releases as an input format

Examined: release **2026-10-21.0** (latest on 2026-11-16), schema **v2.0.0**. Evidence only; no decisions.
Tags: **[P]** probed by me (S3 listing, Parquet footers via DuckDB 2.0.0 / pyarrow, a real Paris extract, crates.io, `cargo tree`), **[D]** read in official docs/specs (link given), **[I]** inferred.
Probe budget respected: roughly 150-200 MB read in total (footers + Paris extract); scratch outputs in the session scratchpad `overture/`. Segment (roads) extract was **not** probed.

## 1. Release mechanics

| Item | Fact | Tag |
|---|---|---|
| Cadence | Monthly, usually third Wednesday; date-versioned `yyyy-mm-dd.x` (`.x` = patch/hotfix). Next proposed: 2026-11-18.0, 2026-12-16.0 | [D] [release calendar](https://docs.overturemaps.org/release-calendar/) |
| Schema versioning | semver, separate from data version. Within last 12 months: v1.13 -> v2.0.0 (Sep 2026) | [D] |
| Hotfixes happen | 2026-09-23.0 then 2026-09-23.1 (UUID fix for base + building_part) | [D] [release notes](https://docs.overturemaps.org/blog/2026/09/23/release-notes/) |
| Hosting | AWS S3 `s3://overturemaps-us-west-2/release/<ver>/` (anonymous, us-west-2, not requester-pays) and Azure `https://overturemapswestus2.blob.core.windows.net/release/<ver>/` (anonymous container listing works) | [P] |
| Other artifacts in bucket root | `bridgefiles/`, `changelog/`, `registry/` (GERS), `release/`; STAC at `stac.overturemaps.org` incl. `latest.ddb` (274 KB DuckDB views file) | [P] |
| **Retention** | Public releases kept **max 60 days (two monthly releases)** via bucket lifecycle (GDPR). Today only `2026-09-23.0`, `2026-09-23.1`, `2026-10-21.0` exist on S3 | [D] release calendar, [P] `aws s3 ls` |
| Licence per theme | base, buildings, divisions, transportation: **ODbL-1.0** (OSM attribution; buildings also CC BY 4.0 / ODbL sources). places: mostly CDLA-Permissive-2.0 (Foursquare Apache-2.0). addresses: per-source mix (CC BY 4.0, CC0, DL-DE, NAD terms). Per-feature `sources[].license` carries the detail | [D] [attribution](https://docs.overturemaps.org/attribution/); STAC collection says `ODbL-1.0` for building [P] |

Consequence: a release is a **disposable 60-day artifact**. Reproducibility means we must keep our own copy (or derived form) of any release we bake from; we cannot re-fetch an old one. [I]

## 2. Layout (release 2026-10-21.0, planet) [P]

Path: `release/<ver>/theme=<theme>/type=<type>/part-NNNNN-<uuid>-c000.zstd.parquet` (Hive partitioning on theme and type; Spark-written names; no sub-directories).

| theme / type | files | size (GiB) | rows (STAC) | RG per file |
|---|---|---|---|---|
| addresses/address | 64 | 25.8 | 475.3 M | 256 |
| base/bathymetry | 1 | 0.05 | 0.41 M | 16 |
| base/infrastructure | 16 | 13.0 | 159.0 M | 256-512 |
| base/land | 48 | 28.4 | 76.6 M | 64-256 |
| base/land_cover | 128 | 101.6 | 123.3 M | 64-128 |
| base/land_use | 32 | 17.6 | 56.4 M | 64-128 |
| base/water | 32 | 26.8 | 66.8 M | 128-256 |
| buildings/building | 512 | 257.9 | 2,533.8 M | 128-256 |
| buildings/building_part | 1 | 0.57 | 4.5 M | 256 |
| divisions/division | 1 | 0.54 | 4.7 M | 256 |
| divisions/division_area | 8 | 4.3 | 1.08 M | 32-64 |
| divisions/division_boundary | 1 | 0.48 | 0.09 M | 64 |
| places/place | 16 | 11.1 | 88.4 M | 256-512 |
| transportation/connector | 32 | 23.2 | 423.9 M | 256 |
| transportation/segment | 128 | 67.5 | 353.3 M | 128 |
| **Total** | **~1,020** | **~579** | | |

Spatial partitioning [P]:
- Files are **spatially clustered tiles**, not sorted globally by one key. The per-file bbox list is published in STAC (`collection.json` -> `extent.spatial.bbox[1..N]`, one per file in file order). Example: building file 224 covers x 1.56..3.89, y 48.71..50.28 (Paris/Belgium). Neighbouring files can overlap in x but differ in y (files 196/198 both ~8.5-12 E). Files are **not** in monotonic x order (file 340 < 320). Treat the STAC list as the only reliable file index.
- Inside a file, row groups are also spatially clustered, but **tightness varies**: building file 0 RG 0 spans y -78..-14 (coarse, sparse area); in dense Paris file 224, a Paris-sized bbox hit **21 of 256 RGs = 68 MB of 623 MB** (compressed, all columns).
- Row group size is **row-count-uneven** (file 224: 11,960-30,784 rows; file 0: 28,661-53,511), ~3-5 MB compressed per RG for buildings. Files ~0.5 GiB for buildings, up to 1.3 GiB for land.
- Single-file types (division, division_boundary, building_part, bathymetry) have no file-level pruning; row-group pruning only.
- Row ordering key (Hilbert/KD/geohash) is not documented; observed as KD-tree-like tiles. [I]

## 3. File format facts [P unless noted]

Writer: `parquet-cpp-arrow version 17.0.0` (Arrow C++, via Spark job). Identical across all 14 types checked.

| Feature | Observed |
|---|---|
| Parquet format version | 2.6 (`format_version` 2 in footer) |
| Data page version | **V1 data pages** (`DATA_PAGE`), dictionary page + RLE_DICTIONARY pages; geometry falls back to PLAIN pages when the dictionary overflows |
| Encodings | only `PLAIN`, `RLE`, `RLE_DICTIONARY`. **No** DELTA_*, BYTE_STREAM_SPLIT, or PLAIN_DICTIONARY |
| Compression | **ZSTD** everywhere (also in filename); nothing else |
| Logical types | strings as UTF8/StringType, `MAP` for `names.common`, `LIST` for arrays; no decimals/timestamps (e.g. `update_time` is a string) |
| Column statistics | chunk min/max + null_count **present** for scalar columns incl. all four `bbox.*` doubles. Geometry binary min/max technically set but meaningless |
| **Page index** (ColumnIndex/OffsetIndex) | **absent** (pyarrow `has_column_index=False`, `has_offset_index=False`) -> no page-level skipping; granularity is the row group |
| **Bloom filters** | **none** |
| Footer size | large: 0.25 MB (division_area) - 2.0 MB (segment); buildings 0.67-1.5 MB per file. Reading all footers of buildings = 512 x ~1 MB = ~0.5 GB, so use STAC to pick files |
| GeoParquet | `geo` key, version **1.1.0**, `primary_column: geometry`, `encoding: "WKB"`, `geometry_types` e.g. `[MultiPolygon, Polygon]`, file-level `bbox`, **`covering.bbox`** -> `bbox.{xmin,ymin,xmax,ymax}`. No `crs` key (so default OGC:CRS84), no `orientation`/`edges` keys |
| Geometry encoding | **WKB in BYTE_ARRAY, not native GeoArrow** (native encodings in GeoParquet 1.1 are allowed but unused) [D] [spec](https://geoparquet.org/releases/v1.1.0/) |
| bbox column | struct of 4 **DOUBLE** (changed from FLOAT32 back to FLOAT64 in the 2026-03-18 release as an Athena workaround [D] [notes](https://docs.overturemaps.org/blog/2026/03/18/release-notes/)). Pre-2026-03 files had float32, so a reader must handle both when comparing old releases |
| Other file metadata | `schema_versions` KV: `{"overture-schema-system": "2.0.0.post1+main.e6b120a", "overture-schema-pyspark": "2.0.0"}` -> machine-readable schema version per file |
| Nested columns | `names{primary, common: map<string,string>, rules: list<struct{variant,language,perspectives{mode,countries[]},value,between[2 doubles],side}>}`, `sources: list<struct{property,dataset,license,record_id,update_time,confidence,between[],provider,resource,version}>`; segments add ~10 deep list-of-struct columns (access_restrictions with `when`/`vehicle` lists, speed_limits, prohibited_transitions, routes...). `theme` and `type` also appear as columns (division_area DESCRIBE) |
| Cost split (building file 0 chunk bytes) | geometry 319 MB, id 105 MB (UUID strings, dictionary encoded), sources.* ~40 MB, bbox 63 MB, everything cartographically useful (class/subtype/height/names.primary) < 1.5 MB. **Geometry+id are ~80% of the bytes** |

Not verified: DATA_PAGE_V2 anywhere else; per-column page sizes; dictionary fallback rates across other types.

## 4. Schema summary for cartography (v2.0.0)

Common to all: `id` (string UUID), `geometry` (WKB), `bbox` struct, `version` (int), `sources[]`, `theme`, `type`. [P] columns; [D] semantics at [schema reference](https://docs.overturemaps.org/schema/reference/).

| type | Geometry | Fields that matter for styling | Notes |
|---|---|---|---|
| building | Polygon/MultiPolygon | `subtype`, `class` (often NULL: Paris 152,672/225,880), `height` (m; only 8% in Paris), `num_floors` (35%), `min_height`, `min_floor`, `is_underground`, `level`, `roof_shape/height/material/color`, `facade_*`, `has_parts`, `names.primary` | no cartography struct; no min_zoom. New `shelter` class in 2026-10 [D] |
| building_part | Polygon/MP | same height/roof family, links to parent building (field name not re-read) [I] | 1 file, 4.5 M rows |
| segment | LineString | `subtype` (road/rail/water), `class` (motorway..., rail classes), `subclass`/`subclass_rules[]`, `road_flags[]` (is_bridge, is_tunnel, is_link, is_under_construction...), `rail_flags[]`, `road_surface[]`, `level_rules[]` (z-order), `connectors[]` (id + position `at`), `names.primary/rules`, `routes[]` (network/ref/symbol), `speed_limits[]`, `width_rules[]`, `access_restrictions[]`, `destinations[]`, `prohibited_transitions[]` | Attributes are **scoped by `between` [start,end] along-line ranges** (linear referencing), so one segment can have several surface/flag values along its length. Largest decode burden |
| connector | Point | `id` only (+sources) | topology; likely unnecessary for pure rendering [I] |
| land | Point/LineString/Polygon/MP | `subtype`, `class` (tree, forest, cliff, scrub...), `elevation`, `surface`, `names`, `level`, `source_tags` (raw OSM map), `wikidata` | mostly points in cities (Paris: 176 k `tree` points of 182 k) [P] |
| land_use | Polygon/MP | `subtype`, `class`, `surface`, `names`, `level` | OSM landuse translation |
| land_cover | Polygon/MP | `subtype` (crop, forest, barren, ...), **`cartography{min_zoom,max_zoom,sort_key,prominence}`** | ESA WorldCover; several LOD rows per area, e.g. min/max zoom 0-7 and 8-15 [P] |
| water | Point/LineString/Polygon/MP | `subtype` (ocean, lake, river, stream, physical...), `class`, `names`, `level`, `is_salt`, `is_intermittent` [I, from memory; not re-read] | `subtype=physical` (bays/seas) **overlaps** real water fills by design: filter out when drawing fills [D] [base guide](https://docs.overturemaps.org/guides/base) |
| infrastructure | Point/Line/Polygon | `subtype`, `class` (bridge, airport, runway, pier, power line, ...), `names`, `level`, `surface`, `height` | 159 M rows, mostly points (Paris 254 k) |
| bathymetry | Polygon/MP | `depth`, **cartography struct** | cumulative: depth d covers all water deeper than d; overlaps by design [D] |
| division | Point | `subtype` (country...neighborhood), `class`, `names`, `population` [I], `capital_of_divisions`, `hierarchies`, **cartography struct** (incl. prominence) [P columns] | label points |
| division_area | Polygon/MP | `subtype`, `class`, `admin_level`, `is_land` / `is_territorial` (**use `is_land` for rendering**, territorial includes sea), `country`, `region`, `division_id` | no cartography struct |
| division_boundary | LineString | `subtype` (country/region/county), `class` (land/maritime), `division_ids[2]`, `is_disputed` [I, not re-read], `perspectives` | for admin lines |
| place | Point | `names`, `basic_category`, `taxonomy{primary,hierarchy[],alternates[]}`, `confidence`, `addresses`, `websites/socials/phones/emails`, `brand` | **`categories` was removed in v2.0.0** (use `taxonomy`/`basic_category`) [D] |
| address | Point | `number`, `street`, `unit`, `postcode`, `postal_city`, `country`, `address_levels[]` | alpha status; not in GERS registry |

**GERS id**: `id` is a 128-bit random UUID string; since 2025-06-25 no embedded H3/theme. Stability commitment only for registry types: building, division, division_area, division_boundary, place, segment, connector. base and building_part have deterministic UUIDs without commitment (and **all base IDs churned 100% in 2026-09** due to a UUID-generation change [D]). Splits/merges retire IDs with no old->new link. [D] [gers](https://docs.overturemaps.org/gers/), [stability](https://docs.overturemaps.org/gers/stability/)

**Cartography hints** exist only on **land_cover, bathymetry, division** columns [P footers] (others: none). Semantics [D, thin docs]: `min_zoom`/`max_zoom` slippy zoom bounds, `sort_key` integer draw order (lower drawn in front), `prominence` 1-100. There is **no** road, building, water or place importance hint: tiering of roads/places/buildings by zoom must be our own (class, subtype, population, confidence, area).

## 5. Schema stability

| Aspect | Evidence |
|---|---|
| Policy | Minor (additive, constraint tweaks) any month, unannounced. **Major (deletions, type changes) only in Mar/Jun/Sep/Dec**, announced where possible. 2026-12-16 is reserved for a major. [D] release calendar |
| Latest major | v2.0.0 (Sep 2026): `places.categories` removed; segment `connectors` now required; missing `level` is NULL not 0 (buildings, base); `class`/`subtype` required on land/water; base IDs regenerated. [D] [schema releases](https://github.com/OvertureMaps/schema/releases) |
| Deprecation lead time | `places.categories`: deprecated 2026-03, removal slipped from June to Sep 2026 = ~6 months, announced in release notes; both old and new fields co-existed [D] |
| Physical changes | bbox FLOAT->DOUBLE (2026-03) and FLOAT32 earlier (2024-04); GERS ID format change 2025-06; bbox field renames 2024-04 (minx->xmin) [D] |
| Cadence | schema minor roughly every 1-2 months (v1.15 Dec 2025 ... v1.18 Jul 2026, v2.0 Sep 2026) [D] |
| Data-only changes | transportation `sources.between`/`update_time` semantics changed in 2026-03 without schema change [D] |

What a consumer must do to survive a release [I, based on above]:
1. Read the per-file `schema_versions` KV and STAC `table:columns`; refuse or warn on unknown major.
2. Resolve columns **by name**, tolerate missing/extra columns and NULLs; never positional.
3. Treat NULL `level` as 0 explicitly (changed meaning).
4. Handle bbox FLOAT and DOUBLE (only if older releases must be re-baked).
5. Do not depend on base/building_part IDs across releases; for stable IDs use registry types only.
6. Keep a pinned copy of the release because S3 deletes after 60 days.
7. Subscribe to the schema repo releases; budget work in each Mar/Jun/Sep/Dec release.

## 6. Extraction of a bbox (Paris-sized)

Paris test bbox: x 2.224..2.470, y 48.815..48.902 (city-proper), bbox-overlap filter, **no clipping**, all columns, re-encoded by DuckDB (zstd). [P]

| type | rows | size (DuckDB zstd) | files touched |
|---|---|---|---|
| building | 225,880 | 36.6 MB | 1 (file 224; 21/256 RGs, 68 MB read) |
| place | 298,924 | 29.2 MB | 1 |
| infrastructure | 253,821 | 19.0 MB | 4 |
| address | 242,192 | 11.3 MB | 1 |
| division_area | ~370 (6 country, 3 region, 6 county, 11 localadmin, ...) | 11.3 MB | 3 |
| connector | 218,290 | 11.1 MB | 1 |
| land | 182,650 | 11.1 MB | 1 |
| land_use | 20,841 | 6.0 MB | 1 |
| land_cover | 96 | 0.9 MB | 4 |
| water | 1,184 | 0.5 MB | 1 |
| segment | not probed | est. 20-40 MB (353 M rows, similar density to connector x ~1.2) [I] | 1 (STAC index 52) |
| **Sum probed** | | **~136 MB** (plus segment) | |

Notes: division_area for Paris is dominated by whole-country/region polygons (country max 224 k vertices) pulled by the bbox-overlap test; clip or pre-simplify. Place/infrastructure are large because of full `sources`/`names.rules`/`taxonomy` nesting; a projected read would be several times smaller.

Methods:
| Method | How it works | Speed / cost | Tag |
|---|---|---|---|
| **STAC file selection + range reads** | Fetch `https://stac.overturemaps.org/<ver>/<theme>/<type>/collection.json` (109 KB for building: per-file bbox list, row counts, glob). Pick files overlapping the bbox (Paris: 1 of 512 for buildings, 1 of 128 for segments, 1 of 32 connectors). Read footer (0.5-2 MB), prune RGs by `bbox.*` min/max, range-GET column chunks | ~7-20 s per type from a laptop in my probes (single RG-pruned file); a 10-type DuckDB batch took >2 min wall (network-variable). Bytes read = footer + hit RGs (68 MB for Paris buildings) | [P] |
| DuckDB `read_parquet` on the glob | Needs **all** footers unless given file list; DuckDB prunes RGs by struct stats. Overture docs recommend `bbox.xmin < maxX AND bbox.xmax > minX ...` and column projection; write an intermediate GeoParquet first | Whole-type globs cost hundreds of MB of footers (512 x ~1 MB) | [D] [duckdb](https://docs.overturemaps.org/getting-data/duckdb/), [I] |
| `overturemaps download --bbox --type -f geoparquet` | Downloads `collections.parquet` STAC index, picks files by bbox, uses pyarrow dataset + S3 filesystem with bbox struct filter, streams batches; falls back to scanning the whole type folder if STAC index fails | similar RG-level I/O; I did not run it | [D] [core.py](https://github.com/OvertureMaps/overturemaps-py) |
| Direct HTTP range reads (own code) | Same as method 1; the Parquet footers carry everything needed (RG offsets, column stats) | minimum possible I/O: footer + hit RG column chunks; can project columns | [I] |
| `latest.ddb` | DuckDB file with views over latest release | convenience only, floats the version | [P] size, [D] |

Because there is no page index and RGs are 3-5 MB, **row-group is the finest pushdown unit**; the bbox filter still has to be applied row-wise after decode. Per-feature bbox columns make the row filter cheap (no WKB decode).

## 7. Data quirks relevant to tiling

| Quirk | Evidence |
|---|---|
| Geometry validity | In the Paris sample, 0 invalid of 225,880 buildings / 1,184 water / 20,841 land_use / 253,821 infrastructure / 182,650 land (DuckDB `ST_IsValid`) [P]. Planet-wide validity unverified; keep a validate/repair stage anyway [I] |
| Duplicates | `id` unique within every Paris extract [P]. Cross-file duplicates for features straddling file boundaries: not checked; file bboxes overlap, so dedupe by `id` when reading several files [I] |
| Overlap by design | water `subtype=physical`, cumulative bathymetry, `division_area` is_land vs is_territorial, land_cover LOD rows (same area at zoom 0-7 and 8-15) [D][P] |
| Very large polygons | Paris pull included a country polygon of 224,251 vertices and region polygons of 42 k; land_cover max 23 k vertices in a few rows [P]. Planet ocean/coast polygons: **not probed**; base land "derived from the inverse of OSM coastlines" [D]. Buildings max 2,309 vertices in Paris |
| Antimeridian | GeoParquet covering bbox does not work for antimeridian-crossing geometry [D spec]. Whether Overture splits at 180 is **unverified**; irrelevant for Paris/Rome, relevant for planet |
| Pre-divided themes | I could not find any documentation of tile-clipped or pre-divided geometry; files are spatial clusters of whole features, features are **not** clipped to file boundaries [I from overlapping file bboxes] |
| Points as geometry | Large share of land/infrastructure/water are Points; geometry type mixes inside one type (land: Point/Line/Polygon) [P/D] |
| Sparse attributes | `height` in 8% and `num_floors` in 35% of Paris buildings; `class` NULL in 68% [P] |
| Zoom hints | Only land_cover, bathymetry, division (see 4). None for roads/buildings/places/water [P] |
| NULL vs 0 for `level` | changed in v2.0.0 [D] |
| `names.common` is a map keyed by language code | variable key set, large per-feature cost for places [P] |
| Source/provenance bulk | `sources` + `names.rules` are the bulk of the non-geometry bytes; a baker needing only class/names/height can drop >60% of columns [P/I] |

## 8. Rust ecosystem for this stage

Versions from crates.io on 2026-11-16 [P]; dependency counts from `cargo tree` of a scratch crate [P].

| Crate | Version / last release | Role | Maturity | Dep weight | Overture feature fit |
|---|---|---|---|---|---|
| `parquet` (arrow-rs) | 60.1.0 / 2026-10-28; 95 M downloads | Reader/writer, Arrow bridge | Reference Rust impl, Apache project, very active | `default-features=false, features=["arrow","zstd"]` = **39 unique crates** (arrow-*, zstd-sys C lib, chrono, half, flatbuffers...); with `async`+`object_store`(aws) = **157 crates**, incl. tokio, hyper, reqwest, rustls + **aws-lc-sys** (C build) | Reads format 2.6, V1 pages, dict, ZSTD, nested struct/list/map (via Arrow reader), row-group selection with `with_row_groups`, projection masks, stats-based filtering (`RowFilter`/stats APIs), async range reader. Page index and bloom support exist but are useless here (absent in files) |
| `arrow` (umbrella) | 60.1.0 | Arrays/kernels | Same | Pull only `arrow-array/-buffer/-schema` to avoid the umbrella | needed for Struct/List/Map access |
| `object_store` | 0.14.2 / 2026-09-15; 111 M | S3/Azure/HTTP, range GETs, retries | Mature (Arrow-RS ecosystem, DataFusion uses it) | async stack above | anonymous S3 and Azure supported; plain HTTPS GET with `Range` also viable via `reqwest`/`ureq` [I] |
| `geoarrow-*` / `geoparquet` | 0.10.0 / 2026-11-06; geoparquet 51 k downloads | GeoArrow arrays, WKB<->native, GeoParquet metadata | Young (0.x, API churn per release), active | pulls arrow + geo-traits | parses `geo` KV; WKB array views. Could not verify behaviour with Overture files |
| `wkb` | 0.9.3 / 2026-10-14; 2.8 M | WKB decode/encode to `geo-traits` | Stable, small, georust | small | enough for Point/LineString/Polygon/Multi*; zero-copy iteration over coordinates |
| `geo` | 0.33.1; 26 M | algorithms (simplify, validate, clip, area) | Mature | moderate | needed downstream, not for reading |
| `geozero` | 0.15.1 / 2025-12; 2.3 M | format-agnostic geometry processors | Mature, slower release pace | moderate | alternative WKB decode |
| `duckdb` (duckdb-rs) | 1.20000.2 / 2026-11-13 | Embeds DuckDB (bundled C++) | Active | huge native build (C++ lib), long compile | Excellent for one-time extraction/spatial sort; heavy to ship inside a Rust-only engine |
| `datafusion` | 55.2.0 | SQL/engine over Parquet | Mature | very heavy | overkill |
| `polars-parquet` | 0.55.2 / 2026-08 | Parquet reader inside Polars | Active, internal-API-ish | medium-heavy | nested map/list fine but API unstable [I] |
| `parquet2` | 0.17.2 / 2023-04 | | **Unmaintained** | | avoid |
| `sedona-geoparquet` | 0.5.0 (SedonaDB, 2026-10) | | young | heavy | informational |

Honest estimate of **owning a minimal Parquet reader** for exactly Overture's subset (inferred from probes above and the Parquet spec; no prototype built):
- Needed: Thrift compact protocol (footer: FileMetaData, RowGroup, ColumnChunk, ColumnMetaData, Statistics, SchemaElement); page headers; ZSTD (use the `zstd` crate = C dep, or `ruzstd` pure-Rust but slower); PLAIN, RLE/bit-packed hybrid, RLE_DICTIONARY decoders for BYTE_ARRAY, INT32, DOUBLE, BOOLEAN; **Dremel definition/repetition level decoding** for optional/list/map/struct nesting (this is the hard part: `names.rules[].perspectives.countries[]`, `sources[].between[]`, ~15 nested list paths in segments); stats-based RG pruning; range reads; schema-by-name mapping.
- Not needed (absent in files): page index, bloom filters, DELTA_*, BYTE_STREAM_SPLIT, V2 pages, encryption, INT96, decimals, other codecs.
- Rough size: 3-5 k lines of Rust. Flat columns (id, geometry, bbox, class, height): ~1-2 weeks including tests. Full nested-level support for segments (access_restrictions with nested `when.vehicle[]`): +2-4 weeks. Staying conformant for each new column (v2.x additions) is cheap if levels are generic.
- Risk: Overture's writer could change (e.g. V2 pages, DELTA encodings, page indexes) without notice; the format is not contractually pinned. The `parquet` crate absorbs that for free. [I]
- The pragmatic middle: use `parquet` only in a one-time **ingest** step (projecting to the few cartographic columns) and own a small reader for **our** intermediate format (section 9), so the heavy dependency and the hard nested decode sit in a build-time step. [I]

## 9. Options for a local intermediate form (options only)

Context: Paris full extract is ~136 MB re-encoded GeoParquet with all columns (>0.4 GB uncompressed plausibly). Cartographically useful attributes are <2% of bytes; geometry+id dominate. Rome similar. [P/I]

| Option | Description | Fast repeated reads | GPU buffer feed | Dev-loop cost | Risks |
|---|---|---|---|---|---|
| A. Keep Overture GeoParquet (cache the downloaded RG chunks/extract file as-is) | Per-type extract file, original schema | Re-decode every run: ZSTD + dict + WKB parse + nested levels. Tens to hundreds of ms/type for city scale, seconds total [I] | Needs conversion every run | Lowest tooling cost | Reader complexity stays; schema drift hits the hot path |
| B. Re-sorted/re-partitioned Parquet (our writer) | Project columns, sort by Hilbert or by tile id, smaller RGs, enable page index and stats, optionally WKB -> native GeoArrow (struct/list of doubles) | Better pruning, still decode cost; native GeoArrow removes WKB parse | Coordinates arrive as flat f64 arrays; still copy to GPU buffer | Needs `parquet`/arrow dependency at run time | Dependency weight stays; encodings still decode on CPU |
| C. Arrow IPC / Feather v2 (uncompressed or LZ4) | Same columnar layout, 64-byte aligned buffers, mmap-able | Near zero decode with `arrow-ipc` mmap; pages OS-cached | Coordinates already contiguous f64/offsets; can upload slice directly (convert to f32/local int in a pre-pass) | Needs arrow-ipc crate (smaller than parquet), nested types supported | File size 3-6x Parquet (no dictionary/ZSTD); IPC file format has 4+ GB limits per buffer only at planet scale |
| D. Custom mmap columnar format | Our own struct-of-arrays: ids, class codes (enum ids interned), bbox, per-geometry offsets, coordinates pre-quantized (e.g. i32 microdegrees or tile-local), height as f32, name table separate | Fastest: header + `mmap` + slices, zero parse; can pre-sort by quadkey/Hilbert and store per-tile index so a rebake of one tile touches only its bytes | Direct: coordinate slice -> wgpu buffer with `bytemuck`, no CPU decode; pre-computed tile bins possible | Highest: we own versioning, endianness, schema drift handling, tooling to inspect | Another format to maintain; must version vs Overture schema; must gate staleness with release id + schema hash |
| E. Hybrid | Ingest once from Parquet to D (or C) keyed by `(release, bbox, schema_version, ingest_code_version)`; keep Parquet extract as source of truth and rebuild D on mismatch | Warm runs = D speed; cold = ingest cost only after release/schema/ingest change | as D | Moderate | Cache invalidation correctness |

Cross-cutting design inputs (facts, not decisions):
- Cache keys available from Overture: release id, STAC per-file bbox, per-file `schema_versions` KV, `geo` KV. Ingest cost is dominated by network (first run) then decode.
- The edit-bake-view loop rebakes style/tiering/simplification far more often than the data changes: data changes monthly, code changes hourly. An intermediate form that is already sorted by tile/quadkey and holds pre-parsed geometry avoids the repeated cost. [I]
- Geometry stored as WKB costs a parse each run; native coordinate arrays cost none. Parquet has a native path (GeoArrow encodings) but Overture does not use it. [I]
- Hot columns per type fit in a few MB for city scale; segments' nested `between` rules are the only intrinsically variable-width structure and can be flattened at ingest into per-sub-range attributes. [I]
- Quantization/precision: source coordinates are f64 degrees; f32 for GPU loses ~1 m at 48 N in absolute lon/lat, so GPU-side data likely needs tile-relative or integer coordinates. [I]

## Open questions
1. Roads: Paris segment extract bytes/time not measured; check segment `between` density and how many columns we truly need.
2. Planet-only issues unverified: antimeridian splitting, global ocean/land polygons size, cross-file duplicates.
3. Whether Rome's file/RG layout is as tight as Paris (STAC bbox list answers this cheaply).
4. Does Overture's PMTiles artifact (mentioned in release notes) exist and expose what tiering they chose? Not examined [D mention only].
5. Do we need `names.common` multilingual or only `primary`? Drives column projection and the nested-decode need.
6. Policy for pinning: keep local copy of an old release since S3 drops at 60 days.

## Sources
- Release calendar and policy: https://docs.overturemaps.org/release-calendar/
- Getting data / DuckDB: https://docs.overturemaps.org/getting-data/ , https://docs.overturemaps.org/getting-data/duckdb/
- Schema reference: https://docs.overturemaps.org/schema/reference/ ; release notes 2026-03-18, 2026-06-17, 2026-09-23 under https://docs.overturemaps.org/blog/
- Schema releases: https://github.com/OvertureMaps/schema/releases
- GERS: https://docs.overturemaps.org/gers/ , https://docs.overturemaps.org/gers/stability/
- Attribution / licences: https://docs.overturemaps.org/attribution/
- overturemaps-py: https://github.com/OvertureMaps/overturemaps-py (`overturemaps/core.py`)
- GeoParquet 1.1.0: https://geoparquet.org/releases/v1.1.0/
- STAC: https://stac.overturemaps.org/catalog.json
- Crates: https://crates.io/crates/parquet , /object_store , /geoarrow , /wkb , /geo , /geozero , /duckdb
