# 06 - Required behaviours of the baker

Consolidates reports 01 (GreenMenu profile) and 02 (Planetiler pipeline). Classification only; the owner decides each row.
Tags: **[R]** read from report 01/02, **[V]** verified in Planetiler source clone for this report, **[I]** inferred.
Layers (12): `earth` `water` `waterways` `landcover` `landuse` `roads` `transit` `borders` `place_labels` `buildings` `civic_landmarks` `transit_stations`. Abbreviations: ea wa ww lc lu ro tr bo pl bu cl ts. Zoom range z0-15 everywhere; `render_maxzoom` = 15.

## 0. Defaults verified in source [V]

Source: `config/PlanetilerConfig.java`, `FeatureCollector.java`, `reader/parquet/ParquetFeature.java`. "Max zoom" below means `render_maxzoom` (15 for us).

| Parameter | Verified value | Note |
|---|---|---|
| Simplify tolerance | 0.1 px below max zoom; 256/4096 = 0.0625 px at max zoom | Douglas-Peucker. The max-zoom value is picked when `zoom == render_maxzoom`, so z15 gets 0.0625 and z0-14 get 0.1. |
| Min feature size | 1 px below max zoom; 0.0625 px at max zoom | Polygons: area >= size^2 per ring. Lines: length. **Points: forced to 0.** |
| Clip buffer | 4 px default, per-feature override | We override: earth 8, labels 64/96. Planetiler's tile is 256 px nominal, extent 4096 (16 units/px). |
| Label grid default | size 0 (off) | Only active where the profile sets it. |
| `canBeLine()` on Parquet | true only for LINE geometry | `ParquetFeature.canBeLine()` is `geometryType()==LINE`; `canBePolygon()` is `==POLYGON`. **Resolves report 01 item 7**: `division_area` polygons do not become borders; borders come from `division_boundary` lines only. The maritime distinction (`is_territorial`) is still unused. |
| `buildings` min size 0.6 px | effective at z14 only | `setMinPixelSize(0.6)` sets the below-max default; z15 (render max) uses the max-zoom value 0.0625. Style never reads below z14. |
| `earth` `setMinPixelSizeBelowZoom(7,1.0)` | equals the default | No behavioural effect today. |
| Merge args (`FeatureMerge`) | lines `(minLength 0.5, tolerance 0.1, buffer 4)` px; polygons `(minArea 1, minHoleArea 1, minDist 0.5, buffer 0.5)` px | Confirms report 01's inferred reading of parameter order. Line variant used is the 4-arg one (resimplify false). |

## 1. Required behaviours

### 1.1 Acquire (4)

| ID | Capability | Layers | Parameters in use | Tag |
|---|---|---|---|---|
| A1 | Resolve one pinned Overture release; read hive layout `theme=/type=/*.parquet` from a local extract; refuse files from another release | all | pin `2026-10-21.0`; 7 sources: base/water, base/land, base/land_use, divisions (division, division_area, division_boundary), transportation (segment, connector), buildings/building, places/place | R |
| A2 | Spatial pruning: file bbox, row-group stats on `bbox.xmin/xmax/ymin/ymax`, row filter; keep whole features that touch the bounds | all | coverages demo/paris/turkey/europe/planet(-180,-85,180,85). Overture omits NaN counts so generic stats are unusable; compute envelopes from min/max. | R |
| A3 | Column projection per theme (Planetiler does not do it; today DuckDB does it before) | all | columns the profile reads, section 2 of report 01 (about 4-8 per theme) | R/I |
| A4 | Skip whole sources/types the profile never reads (infrastructure, land_cover, bathymetry, building_part, addresses, connector) | all | `caresAbout`-style pre-filter | R |

### 1.2 Decode (6)

| ID | Capability | Layers | Parameters | Tag |
|---|---|---|---|---|
| D1 | Parquet read, zstd codec, nested struct/list/map, row-group granularity as unit of work | all | decimal columns must be tested (#1107) | R |
| D2 | WKB decode, points/lines/polygons plus Multi* | all | | R |
| D3 | Nested path access: `names.primary` (string or `{value}`), `names.common.en`, `cartography.prominence`, `addresses[].country`, `taxonomy.primary`, `road_flags[]` (with `between`), `rail_flags[]`, `capital_of_divisions`, `population`, `height`, `class`/`subtype`/`subclass`/`type` | per layer | | R |
| D4 | Geodesic-ish area in m2 from lon/lat per feature | wa lu bu | thresholds in 1.3 | R |
| D5 | Geometry predicates per feature: polygon / line / point | all | | R/V |
| D6 | Lon/lat to world-mercator (0..1), latitude clamped near poles | all | | R |

### 1.3 Profile (mapping rules) (12)

| ID | Capability | Layers | Parameters | Tag |
|---|---|---|---|---|
| P1 | Route a source feature to 0..n output layers by source+type+geometry kind | all | e.g. base/water polygons to `water`, lines to `waterways`; transportation rail to `transit`; divisions lines to `borders`, points to `place_labels`; places points to two layers | R |
| P2 | Class mapping tables with drop-by-default | wa ww lc lu ro tr bo pl | water: ocean,sea->ocean; river; stream; lake; reservoir; canal; pond; spring,water,wastewater->water. landuse: park, cemetery, recreation(+winter_sports), golf, pedestrian, protected, managed(class=grass)->park, horticulture(class=garden)->park. roads: 11 classes, residential+unclassified merge. Road drop subclasses: parking_aisle, driveway, alley, sidewalk, crosswalk. | R |
| P3 | Per-feature minzoom by class | ww lc lu ro tr bo pl ts cl bu | waterways river z8/canal z11/stream z13; landcover z7; landuse z10; water z4; roads motorway,trunk z6, primary z9, secondary,tertiary z12, residential,living_street,pedestrian z14, service,steps,footway z15; transit z11; borders country z0, region z4; places country z2, region z5, neighborhood z13, locality by prominence (>=90 z4, >=80 z6, >=70 z7, >=55 z8, >=40 z9, >=25 z10, else z12); stations z12; civic z13 | R |
| P4 | Per-feature minzoom by area, plus per-feature filter by area | bu | building area in [2, 300000] m2; >=400 m2 z14, else z15 | R |
| P5 | Attribute with its own minzoom (attribute dropped below that zoom) | wa lu ro | water `name` by area: >=1e6 m2 z9, >=1e5 z12, >=1e4 z14, else z16; landuse `name`: >=250k z11, >=50k z13, >=10k z14, else z15; roads `name` from z14 | R |
| P6 | Name cleaning and local-name rule | wa ww lu ro tr pl cl ts | strip `[...]`, trailing dashes, collapse spaces; null if contains `=` or `http` or 2+ commas | R |
| P7 | `name:en` from `names.common.en` when different | same | **Never read by any style** (see 3) | R |
| P8 | Script/country sanity filter | cl ts | `COUNTRY_SCRIPT` about 100 countries over 7 scripts; unknown country = no check | R |
| P9 | Allowlist loader (taxonomy leaf to group and category) | cl ts | `places-allowlist.json`, about 140 civic leaves in 8 groups, 4 transit groups | R |
| P10 | Structure derivation (bridge/tunnel, rail flags) | ro tr | `road_flags` without `between` rule, bridge wins | R |
| P11 | Sort-key assignment | pl cl | places: country 0, region 1, else 2+(100-prominence); civic: civicRank 0..8 | R |
| P12 | Layer, attribute and drop counters ("tally") and zero-output layer check | all | `<archive>.tally.tsv`; verify fails if a layer in tileset.json emits nothing | R |

Attributes kept per layer are in report 01 section 2 table; the engine needs typed attributes: string, int (`population`, `prominence`, `capital`), number (`height`).

### 1.4 Geometry (8)

| ID | Capability | Layers | Parameters | Tag |
|---|---|---|---|---|
| G1 | Scale to zoom, extent 4096, process each feature from max zoom downward | all | 256 px nominal tile | R |
| G2 | Simplification in tile pixel space, per zoom | polygons+lines | DP 0.1 px (z0-14), 0.0625 px (z15); not topology preserving | V |
| G3 | Min-size filter per ring / per line | polygons+lines | 1 px (z0-14), 0.0625 px (z15); buildings 0.6 px at z14 | V |
| G4 | Slice into every touched tile with buffer | all | default 4 px; earth 8 px; place_labels 64/96 px; civic_landmarks 64 px | R/V |
| G5 | Filled-tile shortcut for big polygons (shared rectangle) | ea wa lu lc | ocean/land at low zoom is the main case | R |
| G6 | Snap to 1/16 px grid and repair polygons (fast path, then fix ladder, then drop+count) | polygons | planetiler needed this 25.4 M times at planet scale (OSM) | R |
| G7 | Keep line precision above the final grid until merge is done | ro ww tr | extra bits `min(17, max(maxzoom,14)-zoom)` | R |
| G8 | Point placement, antimeridian wrap, pole clamp | pl cl ts, planet | planet bounds -180,-85,180,85 | R/I |

### 1.5 Tile (8)

| ID | Capability | Layers | Parameters | Tag |
|---|---|---|---|---|
| T1 | Group (tile, layer, sort key) records at planet scale without holding them in RAM (external sort or equivalent) | all | planet OSM ran about 3.8 B tile-features; Overture amount unmeasured | R |
| T2 | Order within a layer by sort key (lower first); deterministic tie-break | pl cl, all | tie-break by attribute keys | R |
| T3 | Label grid thinning (group id per grid cell, limit per cell, applied until max zoom listed) | pl cl | neighborhood 96 px limit 2 to z14; other places 64 px limit 4 to z14; civic 64 px limit 6 to z15 | R |
| T4 | Line merge per tile by identical attributes | ro ww tr | minLength 0.5 px, tolerance 0.1 px, buffer 4 px; merge key includes `class`,`structure`,`subclass`,`name` | R/V |
| T5 | Nearby-polygon merge per tile (buffer out, union, buffer in) | wa lu lc ea | minArea 1, minHole 1, minDist 0.5, buffer 0.5 (px). Named landuse mostly cannot merge. | R/V |
| T6 | Tile bounds filter (coverage) | all | | R |
| T7 | Tile size accounting and budget check after bake | all | warn 0.5 MB; verify: max tile 500,000 B, per-zoom p99 250,000 B, 40,000 features per layer per tile | R |
| T8 | Per-layer tile-level post-process hook | ro ww tr wa lu lc ea | the only profile-defined post step; no cross-layer logic | R |

### 1.6 Encode (5)

| ID | Capability | Layers | Parameters | Tag |
|---|---|---|---|---|
| E1 | MVT geometry command encoding, extent 4096, correct winding (Y down) | all | | R |
| E2 | Per-layer key/value dictionaries, typed values, nulls skipped, layers alphabetical | all | | R |
| E3 | gzip tile compression, fast level | all | Planetiler uses level 1 | R |
| E4 | Identical-tile dedupe (hash plus equality check) | ea wa (ocean tiles) | Planetiler has no equality check [unverified in 02] | R |
| E5 | Per-tile per-layer stats output (z,x,y,bytes,layer,features) | all | `layerstats.tsv.gz`, read by the budget check | R |

### 1.7 Archive (4)

| ID | Capability | Layers | Parameters | Tag |
|---|---|---|---|---|
| R1 | PMTiles v3: 127 B header, Hilbert tile-id order, root plus leaf directories, run-length entries, gzip directories | all | consumer reads 16 KiB first, depth up to 4 | R |
| R2 | Metadata JSON: name, attribution, `vector_layers` (12 layers, fields), bounds, min/max zoom, `gm:tilesetSchema` = 3 | all | name "Map Lab Overture", attribution "© Overture Maps Foundation" | R |
| R3 | Tile type MVT, tile compression gzip, header fields (min/max zoom, bounds) | all | | R |
| R4 | Overwrite-safe output (header written last, so archive is invalid until complete) | all | `force=true` | R/V |

Counts: acquire 4, decode 6, profile 12, geometry 8, tile 8, encode 5, archive 4 = 47.

## 2. Non-Overture inputs

| Input | Used for | Overture replacement? |
|---|---|---|
| Natural Earth `ne_110m_land.geojson` (z0-4) and `ne_50m_land.geojson` (z5-7), vendored | `earth` layer: land polygons, `class=land`, at low zoom only. Missing file means no land below z8 [R] | [I] Partly. Overture `base/land` and `divisions/division_area` (with `is_land`) are available but are heavy and coarse-scale generalisation would have to be done by us at z0-7; the low zoom `earth` needs a planet-wide cheap polygon. Open question Q1. |
| Style JSON, sprites, glyph PBFs | Not tile input; `mapctl build-assets` | Out of scope for the baker [R] |
| Allowlist `places-allowlist.json`, country-script table | Profile config, our own data, not a source | n/a (own config) |
| Overture STAC catalog | Release check only (`check-release`) | Is Overture |

Everything else (water, land, landuse, divisions, transportation, buildings, places) is Overture.

## 3. Not used today, natural features

Same path as what we run; cost = rough carrying cost if built in, not decided.

| Capability | Enables | Cost to carry |
|---|---|---|
| Other Overture types: `building_part`, `land_cover`, `infrastructure`, `bathymetry`, `addresses` | New layers (3D buildings, bathymetry, address numbers) | Reader already generic; per-layer rules only. Low |
| `setMaxZoom` per feature | Layers that end before z15 | Trivial |
| Zoom-varying attribute values (`ZoomFunction`) | Different attribute per zoom | Low |
| Line label grid / line density limit | Thin road labels, cap features per tile | Medium (a second grid type) |
| `mergeOverlappingPolygons`, `mergeMultiPoint`, `mergeMultiLineString` | Cleaner buildings or landuse; fewer features | Medium for overlapping (needs robust union); trivial for multi |
| Polygon to point (centroid, point-on-surface, inscribed-circle label) | Labels for parks, water, buildings | Medium (inscribed circle expensive) |
| Visvalingam-Whyatt, Chaikin, midpoint smoothing | Nicer curves, per-layer simplification choice | Low-medium |
| Custom per-feature simplify tolerance and min-size by zoom | Tuning detail per layer | Low (already needed as parameters) |
| Per-zoom buffer override | Wider label buffers at selected zooms | Trivial |
| Cross-layer tile post-process hook | Drop roads under buildings, label vs symbol collision | Medium |
| Max zoom 16, configurable tile size | Higher detail, 512 px tiles | Key bit width must allow it (T1); low if planned |
| Skip filled tiles | Smaller archive when client draws background | Low |
| Feature ids in tiles | Client feature-state / hover | Low (needs stable id, `id` column) |
| Reuse intermediate feature DB (`reuse-featuredb`) | Iterate tile post-process without re-rendering; design-loop speed | Medium; shapes the on-disk format |
| Multilingual names (`Translations`) | Language-switchable labels | Low for `names.common`, we only ship local and `en` today |
| MLT output | Smaller, faster tiles for MapLibre | Medium; clients' MapLibre support unconfirmed (#1491) |
| Bounds / polygon clip (`--polygon`) | City cut-outs for iteration | Low (bbox already needed) |
| Layer stats and tile-size histogram | Budget tooling | Already E5 |

## 4. Drop candidates

| Machinery | What is lost if absent |
|---|---|
| OSM PBF reader, node location maps, way/relation assembly, multipolygon builder, OSM pass 1/2 | Reading OSM extracts; nothing for Overture. Biggest drop (about 19 of 38 planet CPU-hours were OSM pass 2 [R]) |
| Wikidata, Geofabrik/AWS OSM download, `.poly` reader, `Imposm3Parsers`, OSM language/transliteration (`LanguageUtils`, icu4j) | OSM-only conveniences |
| Shapefile, GeoPackage, GeoJSON (if NE removed), Natural Earth sqlite, water-polygons shapefile readers; GeoTools and CRS transforms | Non-Overture inputs; also the dependency that broke our build [R]. GeoJSON only needed if Q1 keeps Natural Earth |
| MBTiles (SQLite), stream/CSV/JSON/proto/files archive writers, `Compare`, `Verify` | Other output formats; PMTiles verify is ours |
| YAML profile engine (`custommap`), `Expression`/`MultiExpression`, schema validator | Declarative profiles; ours is compiled |
| OpenMapTiles profile, examples, multi-profile / `ForwardingProfile` | Running other schemas |
| STAC discovery and HTTP range downloader, cached range file, `RequestPlanner` | Reading Overture remotely; we read a local extract (decision: stage first [R]). Lost: no direct S3 baking |
| Prometheus metrics, ANSI progress, log4j | Operational polish; long runs still need some progress output |
| mmap/madvise tuning, hppc/Roaring collections | JVM-specific; replaced by Rust equivalents |
| Duplicate OSM-origin geometry handling (way splitting for shared nodes) | Not applicable to Overture segments |
| DuckDB pre-cut step (not Planetiler, ours) | Becomes unneeded if A2/A3 are built in; the extract-archive and refdata consumers still use the extract |

## 5. Correctness traps (apply to required rows)

| Trap | Applies to | Mitigation |
|---|---|---|
| Grid rounding creates invalid polygons; needs a fix ladder with "drop and count" as last resort | G6, E1 | Counter per failure class |
| Simplify can invalidate polygons or create spikes; validate after simplify | G2, G6 | Repair after, never before |
| Filled-tile skipping must replay edges that touch skipped tiles (island vanished at z6, #546) | G5 | Corpus of islands |
| Simplify-then-merge leaves tile-border seams (#1633) | G2, T5 | Fix order explicitly and test seams |
| Union/buffer dropped holes and islands (#1622) | T5 | Regression corpus of real failures |
| Shared edges drift apart under per-feature simplification (#324) | G2 on roads, landuse, landcover | Accept or add shared-edge handling; open Q |
| DP can emit a 1-point line (#1262); simplify tolerance 0 still simplifies (#1092) | G2 | Reject < 2 points after simplify |
| Line merge needs unrounded endpoints | G7, T4 | Keep extra precision until merge |
| Tile id/sort key widths overflow at z16 (#1541, #398); layer count limit 250 | T1 | Size keys for maxzoom up front; assert at runtime |
| Antimeridian content dropped (#1588) | G4, G8 | Decide wrap handling for planet bounds |
| Non-deterministic output without tie-break | T2 | Attribute-key tie-break |
| Parquet decimal scale (#1107); stale files from another release (#1542); missing NaN stats | D1, A1, A2 | Decimal test on real data; pin check |
| Dedupe by 64-bit hash without equality check | E4, R1 | Compare bytes on hash match |
| Client triangulation, not just validity, decides render safety (#1192) | G6 | Test on MapLibre native and JS |
| Attribute dictionary cap of 100,000 values; behaviour beyond it unverified | E2 | Per-layer dictionaries instead of global |
| Merge key contains `subclass`, `name`, `structure`, so unstyled attributes reduce merging [R/I] | T4, T5 | Open Q4 |

## 6. Open questions for the owner

1. Q1 `earth` z0-7: replace Natural Earth with Overture-derived land (base/land or divisions `is_land`), or keep Natural Earth vendored as a permitted second input?
2. Q2 Do we keep `name:en`, `population`, `capital`, `height`, `water.class`, `transit.class`, `roads.subclass`, `civic_landmarks.class`, `transit_stations.category` on tiles (none are styled), or ship only what the styles read?
3. Q3 Keep the hand-set `buildings` minzoom at z14/z15 while the style starts at z13, or align them (add z13 buildings)?
4. Q4 May unstyled attributes (`subclass`, `name` on roads) be removed from the merge key, so more segments merge?
5. Q5 Is plain per-feature simplification acceptable (shared boundaries can drift), or do roads/landuse need topology-aware handling?
6. Q6 Do we bake `division_boundary` maritime/territorial lines (flags are staged, unused), or keep today's rule of land-and-sea together?
7. Q7 Is reading the staged local extract always the input (remote S3 reading dropped), and does the DuckDB cut stay in front or move inside the baker?
8. Q8 Is maxzoom permanently 15 and tile size 256 px nominal, or must the engine allow z16 and 512 px?
9. Q9 Which of the section 3 capabilities do you want as optional features (tick list), with MLT and reuse-featuredb the two with design impact?
10. Q10 Should the baker also emit tally and layer-stats and run the budget check itself (replacing `mapctl verify` parts), or stay a pure PMTiles producer?
11. Q11 Is the planet bake required to finish within a fixed time or memory budget (current caps: 16 h, 128 GB heap)?
