# 01 - What GreenMenu's map actually needs

Source repo: `/Users/moguzy/Projects/GreenMenu` (read-only). Paths below are relative to it.
Tags: **[R]** read directly in files, **[I]** inferred (incl. Planetiler defaults recalled from memory, not verified against 0.10.2 source), **[?]** open.

Core files:
- `services/map/pipeline/planetiler/src/main/java/OvertureProfile.java` (955 lines, the whole profile) and `Main.java` (103)
- `services/map/pipeline/planetiler/build.gradle.kts` (77)
- `services/map/pipeline/overture.json` (pin, columns, coverages)
- `services/map/pipeline/places-allowlist.json` (civic/transit leaf allowlist)
- `services/map/pipeline/cmd/mapctl/{stage,bake,run,main}.go` (Go orchestrator)
- `services/map/contract/{tileset.json,assets.json,styles/{light,dark,soft}.json,releases/*.json}`

## 0. Shape of the system [R]

```
Overture S3 (GeoParquet) --DuckDB bbox cut (mapctl stage)--> local Hive extract (theme=/type=/*.parquet, column-projected)
  --Planetiler + OvertureProfile (mapctl bake)--> <coverage>.pmtiles (+ .tally.tsv, .layerstats.tsv.gz)
  --mapctl verify (pmtiles verify, tile-size budget, layer presence)--> upload to object store (R2/S3) as tiles/<release>.pmtiles
  --assets service: ranged-reads PMTiles, serves /tiles/<release>/{z}/{x}/{y}.mvt--> MapLibre clients
Style JSON (3 themes) is rendered by the backend (mapstyle module) with the tiles URL injected.
```

Clients never read PMTiles directly. They fetch per-tile `.mvt` URLs; a Go service does the PMTiles lookup. A baker only has to emit a valid PMTiles v3 archive.

## 1. Inputs

| Item | Value | Source |
|---|---|---|
| Overture release | single pin `2026-10-21.0` (earlier baked: `2026-08-19.0`) | `overture.json:2`, `contract/releases/*.json` |
| Obtained from | `s3://overturemaps-us-west-2/release/<release>` (Azure alt. listed, provider=aws), STAC catalog `check-release` command warns when pin is stale | `overture.json:3-11`, `main.go` `runCheckRelease` |
| Cut method | DuckDB (`INSTALL spatial/httpfs`) `COPY (SELECT <cols> FROM read_parquet(glob, hive_partitioning, union_by_name) WHERE bbox.xmin<=E AND bbox.xmax>=W AND bbox.ymin<=N AND bbox.ymax>=S) TO parquet`. Features overlapping the bbox are kept whole, not clipped. | `contract/overture.go:194-212` |
| Column projection | Per theme list in `overture.json`, intersected with columns the release actually has (`releaseColumns`) | `stage.go:~190-215` |
| Coverages | `demo` (multi-city via `cities.json`), `paris` bbox 2.05,48.7,2.65,49.05, `turkey` 25.5,35.5,45,42.5, `europe` -31.5,27.5,45.5,71.5, `planet` -180,-85,180,85. All z0-15. | `overture.json:121-192` |
| Extract archived | `publish-extract` copies the extract to the store under an immutable key, because Overture keeps only about two releases | `main.go` usage text |
| Natural Earth | `ne_110m_land.geojson`, `ne_50m_land.geojson` vendored in `services/map/pipeline/naturalearth/` | `Main.java:46-56` |

Overture themes/types read by the Planetiler step (`Main.java:12-19`, source names are what the profile switches on):

| Planetiler source | Overture theme/type | Staged columns (`overture.json`) | Columns the profile actually reads |
|---|---|---|---|
| `overture_base_water` | base/water | id, geometry, bbox, subtype, class, names | subtype, names |
| `overture_base_land` | base/land | same | subtype |
| `overture_base_land_use` | base/land_use | same | subtype, class, names |
| `overture_divisions` | divisions/* (division, division_area, division_boundary) | id, geometry, bbox, type, subtype, class, names, cartography, capital_of_divisions, population, country, division_id, parent_division_id, hierarchies, is_land, is_territorial | subtype, class, names, cartography.prominence, population, capital_of_divisions |
| `overture_transportation` | transportation/* (segment, connector) | id, geometry, bbox, type, subtype, class, subclass, names, road_flags, rail_flags | class, subtype, type, subclass, names, road_flags, rail_flags |
| `overture_buildings` | buildings/building | id, geometry, bbox, class, height | class, height |
| `overture_places` | places/place | id, geometry, bbox, names, addresses, taxonomy, phones, websites, socials, confidence, sources | names, addresses[].country, taxonomy.primary |

- [I] Staged but never read by the profile: `id`, `bbox`, `type` (partly), `country`, `division_id`, `parent_division_id`, `hierarchies`, `is_land`, `is_territorial`, `phones`, `websites`, `socials`, `confidence`, `sources`. The places extra columns feed the separate **refdata** step (section 6), not the tiles.
- Not read at all: `base/infrastructure`, `base/land_cover`, `base/bathymetry`, `buildings/building_part`, `addresses`.
- Data sizes [R from `contract/releases/*.json`]:

| Release | Coverage | Extract bytes | Archive bytes |
|---|---|---|---|
| 2026-10-21.0-a4dd91 | paris | 552,461,953 (11 files) | 82,177,395 |
| 2026-10-21.0-b1626d | turkey | 6,723,872,265 | 1,588,212,050 |
| 2026-08-19.0-e9754a | demo | 6,939,435,592 | 1,513,396,424 |
| 2026-08-19.0-98ea47 | turkey | 6,570,391,164 | 1,577,189,033 |
| (europe) | europe | about 75 GB, "ten Overture themes" staged in 22 min on r7g.2xlarge spot (git commit `9aab78cc9` message) | never completed; [?] |
| (planet) | planet | n/a | "roughly a hundred gigabytes of archive" (`overture.json:178`) |

## 2. The profile (output layers)

Output layers = 12, declared in `contract/tileset.json` (schema `3`) and enforced: `verify` fails if any listed layer emitted nothing.
Schema number is baked into archive metadata as `gm:tilesetSchema` (`OvertureProfile.java:16,942-944`). The backend refuses to serve a style whose schema differs from the archive's.

Global: Planetiler tile size default (256 px, no override) [I]; every layer geometry is requested through `collector.polygon/line/point`. No layer sets `setMaxZoom`; maxzoom is the run maxzoom 15.

| Layer | Source | Geometry | Filter / mapping | Attributes kept | Zoom rules | Geometry processing |
|---|---|---|---|---|---|---|
| `earth` | NE 110m (z0-4), NE 50m (z5-7) GeoJSON land | polygon | polygons only | `class="land"` | 110m: z0-4; 50m: z5-7 (`:155-156`) | `setMinPixelSizeBelowZoom(7,1.0)`, buffer 8 px; postprocess polygon merge |
| `water` | base/water polygons | polygon | subtype mapped: ocean,sea->ocean; river; stream; lake; reservoir; canal; pond; spring,water,wastewater->water; else dropped | `class`; `name` (+ `name:en`) only with min-zoom by area: >=1e6 m2 z9, >=1e5 z12, >=1e4 z14, else z16 | minzoom 4 | polygon merge |
| `waterways` | base/water non-polygons (lines) | line | subtype river z8, canal z11, stream z13; other dropped | `class`=subtype, `name`, `name:en` | per class (left) | line merge |
| `landcover` | base/land | polygon | subtype forest, grass, wetland, sand, shrub; else dropped | `class` | minzoom 7 | polygon merge |
| `landuse` | base/land_use | polygon | subtype park, cemetery, recreation+winter_sports->recreation, golf, pedestrian, protected; `managed` only if class=grass->park; `horticulture` only if class=garden->park | `class`; `name` (+`name:en`) with min-zoom by area: >=250k m2 z11, >=50k z13, >=10k z14, else z15 | minzoom 10 | polygon merge |
| `roads` | transportation segments (lines) | line | class (fallback subtype, type): motorway, trunk, primary, secondary, tertiary, residential+unclassified->residential, living_street, pedestrian, service, steps, footway; others (track, path, cycleway, ferry, unknown...) dropped. Dropped if subclass in parking_aisle, driveway, alley, sidewalk, crosswalk. Rail goes to `transit`. | `class`, `structure` (bridge/tunnel from `road_flags` rules without `between`; bridge wins), `subclass`, `name` only from z14 | motorway/trunk z6; primary z9; secondary/tertiary z12; residential/living_street/pedestrian z14; service/steps/footway z15 | line merge |
| `transit` | transportation segments with subtype=rail or class in rail,subway,light_rail,tram,monorail,funicular | line | as left | `class` (rail default), `structure` (from `rail_flags`), `name`(+`name:en`) | minzoom 11 | line merge |
| `borders` | divisions, line geometries | line | admin level = subtype or class equal to `country` or `region` only | `admin_level` | country z0, region z4 | none |
| `place_labels` | divisions, point geometries | point | subtype country, region, locality, neighborhood; must have name | `subtype`, `name`, `name:en`, `prominence` (0-100 from `cartography.prominence`, only if >0), `population` (int, if >0), `capital`=1 | country z2, region z5, neighborhood z13, locality by prominence: >=90 z4, >=80 z6, >=70 z7, >=55 z8, >=40 z9, >=25 z10, else z12 | sort key: country 0, region 1, else 2+(100-prominence). Label grid: neighborhood size 96 px limit 2 per cell up to z14, buffer 96; others 64 px limit 4 up to z14, buffer 64 |
| `buildings` | buildings/building | polygon | area (`areaMeters()`) in [2 m2, 300,000 m2] | `class` (if non-blank), `height` (if >0) | area>=400 m2 -> z14; 2..400 m2 -> z15 | `setMinPixelSize(0.6)`; no merge |
| `civic_landmarks` | places/place points | point | name present; name dominant script must match country's expected script (if known); taxonomy.primary leaf in `places-allowlist.json` `civic` map (about 149 lines, ~140 leaves, 8 groups) | `class`=group, `category`=leaf, `name`, `name:en` | minzoom 13 | sort key = civicRank (0 hospital..8); label grid size 64 px limit 6 up to z15, buffer 64 |
| `transit_stations` | places/place points | point | same name/script gates; leaf in allowlist `transit` map (train_station, train; metro_station, light_rail_and_subway_station; bus_station; airport_terminal, airport) | `class` (train/subway/bus/airport), `category`, `name`, `name:en` | minzoom 12 | none |

Name handling [R `:809-861`]: `names.primary` (string or `{value}`), cleaned: strip `[...]` groups, trailing dashes, collapse spaces; null if it contains `=` or `http`, or 2+ commas. `name:en` = `names.common.en` if different from local name. Only `en` is localised; no other languages. Script/country sanity filter table `COUNTRY_SCRIPT` covers about 100 countries over arabic/cjk/cyrillic/greek/hebrew/devanagari/latin (`:749-807`).

Postprocess (`:887-897`) [R]: `FeatureMerge.mergeLineStrings(items, 0.5, 0.1, 4)` on roads, waterways, transit; `FeatureMerge.mergeNearbyPolygons(items, 1, 1, 0.5, 0.5)` on water, landuse, landcover, earth. [I] Parameter meanings: min length, tolerance/min-dist, clip buffer for lines; min area, min hole area, min distance, buffer for polygons, all in tile pixels. `borders`, `buildings`, points: untouched.

Tally instrumentation [R]: every drop and emit increments a rule counter, written to `<archive>.tally.tsv`; `verify` fails if any layer emitted zero (`main.go:591-623`).

## 3. Planetiler surface actually used

Used [R]:
- `Planetiler.create(Arguments).setProfile(...)`, `addParquetSource(name, List<Path>)` (GeoParquet nested structs/lists/maps surface through `getTag`), `addGeoJsonSource(name, Path)`, `overwriteOutput(Path)` (PMTiles chosen by `.pmtiles` extension [I]), `run()`.
- CLI args: `target=overture` (unused by code), `overture_path`, `natural_earth_path`, `output`, `tmpdir`, `bounds`, `minzoom`, `maxzoom`, `render_maxzoom`, `tile_warning_size_mb=0.5`, `output_layerstats=true`, `force=true`. JVM: `-Xmx` per coverage (8g, 8g, 16g, 32g, 128g), `java.io.tmpdir`.
- `Profile`: `processFeature`, `postProcessLayerFeatures`, `release` (prints tally), `extraArchiveMetadata`, `name()`=`"Map Lab Overture"`, `attribution()`=`"© Overture Maps Foundation"`.
- `SourceFeature`: `getSource`, `getString`, `getTag` (for struct/list/map values), `canBePolygon`, `canBeLine`, `isPoint`, `areaMeters()` (geodesic-ish m2 from lon/lat).
- `FeatureCollector.Feature`: `polygon/line/point(layer)`, `setAttr`, `setAttrWithMinzoom`, `setMinZoom`, `setZoomRange`, `setMinPixelSize`, `setMinPixelSizeBelowZoom`, `setBufferPixels`, `setSortKey`, `setPointLabelGridSizeAndLimit`.
- `FeatureMerge.mergeLineStrings`, `FeatureMerge.mergeNearbyPolygons`.
- Planetiler pipeline behaviours the output depends on [I, defaults]: WGS84 -> web mercator with 4096 extent; per-zoom simplification (about 0.1 px, finer at maxzoom); clip with per-layer buffer (default 4 px; overridden to 8/64/96 for earth/labels); sort by `setSortKey` within a layer (lower first); label-grid thinning; tile feature ordering; gzip tile compression; PMTiles v3 writer with clustered tile ordering, identical-tile dedup/run-length, leaf/root directories; `vector_layers` JSON metadata with `output_layerstats` TSV (z,x,y,archived_tile_bytes,layer,layer_features...) consumed by `budget.go`; tile size warning; bounds filtering at the source; spill-to-disk feature store under `tmpdir`.

NOT used [R by absence]: OSM/PBF reading and relations, Wikidata, Natural Earth sqlite, water polygons shapefile, `Translations`/multilingual name expansion, `setMinZoomByArea`-style helpers (area thresholds are hand-coded in Java), `setMaxZoom`, per-zoom `ZoomFunction` attributes, `FeatureMerge.mergeOverlappingPolygons/mergeMultiPoint/mergeMultiLineString`, line label grids, `setPixelTolerance`/custom simplification, `setMinPixelSize` on lines, overlay/second-pass profile, `finish()` hook, tile post-processing outside the three merge calls, MBTiles, raster/DEM.

## 4. Output

| Item | Value | Evidence |
|---|---|---|
| Container | PMTiles v3 (`archive.go` rejects any other version, magic `PMTiles`) | `internal/archive/archive.go:42-47` |
| Tile format | MVT; served as `.mvt` | `server/maps.go:41` |
| Zoom range | z0-15 for every coverage; `render_maxzoom` = maxzoom (15), so z16+ is client overzoom | `overture.json`, `bake.go:~95` |
| Compression | tiles gzip; verified in the assets service (decompresses on the fly if client lacks gzip); directories read as gzip or none | `assets/internal/server/maps.go:75-110`, `pmtiles.go` |
| Header fields read downstream | min/max zoom, bounds, metadata JSON key `gm:tilesetSchema` | `archive.go` |
| Metadata | Planetiler's default (name, attribution, vector_layers etc. [I]) plus `gm:tilesetSchema` = 3 | `OvertureProfile.java:942` |
| Companion files | `<archive>.tally.tsv`, `<archive>.layerstats.tsv.gz` (must exist for `verify`), `.ref_places.parquet`, `.ref_divisions.parquet` | `main.go:429-470`, `refdata.go` |
| Tile budget (hard fail in `verify`) | max tile 500,000 B, per-zoom p99 250,000 B, layer features per tile 40,000, every layer in tileset.json emits | `internal/budget/budget.go:Default` |
| Release identity | `<overture release>-<first 6 hex of archive sha256>`, manifest `contract/releases/<id>.json` records archive bytes, sha256, extract sha, refdata | `archive.ShortHash`, releases/*.json |
| Hosting | S3-compatible bucket (Cloudflare R2 per commit text) at key `tiles/<id>.pmtiles`; `services/assets` does ranged reads (16 KiB first read, directory depth up to 4, 64 MiB cache budget, 32 MiB max tile) and answers `GET /tiles/<release>/<z>/<x>/<y>.mvt` with `Cache-Control: public, max-age=31536000, immutable`, CORS `*`, ETag derived from release+tile id | `pmtiles.go:27-37`, `maps.go` |

Sprites and glyphs are also part of the map output but are not tile baking: `mapctl build-assets` draws 8 sprite PNG icons and builds PBF glyph stacks "Map Global" and "Map Global SemiBold" with Rust `build_pbf_glyphs 1.5.1` from Noto/Open Sans fonts (`Dockerfile:13-19`, `contract/assets.json`). Out of scope for the baker unless you want to absorb it.

## 5. Consumers

Renderers [R]: MapLibre Native iOS `maplibre-gl-native-distribution 7.0.0` (`apps/app/ios/Packages/GMMap/Package.swift:17`), MapLibre Android SDK `2026.11.2-globe` (`packages/android/catalog/libs.versions.toml:99`), maplibre-gl JS `6.16.0` for web app and desktop web (`apps/app/web/package.json`, `apps/desktop/web/package.json`). One style per theme, same layer set for all three: `light`, `dark`, `soft` (62 layers each, one vector source `basemap`, minzoom 0, maxzoom 15, url token `gm://tiles` replaced by the backend with `<base>/tiles/<release>/{z}/{x}/{y}.mvt`). Backend: `services/backend/internal/modules/mapstyle/service.go` (validates `gm:tilesetSchema`, zoom within baked range). The style is fetched through the signed-in client; no direct PMTiles use in clients.

Style layers by source-layer (identical across themes; only colors differ) [R, script over the three JSONs]:

| Source layer | Style layers | Properties read | Notes |
|---|---|---|---|
| earth | 1 fill, maxzoom 8 | none | |
| landcover | 3 fill (forest z7, grass z8, natural wetland/sand/shrub z8) | `class` | |
| landuse | 4 (pedestrian z13; park-class fill z10; park stipple pattern fill z13-17; park label z13) | `class`, `name` | park label only for park, cemetery, golf, recreation |
| water | 3 (fill; shore line z10; name label z11) | `name` | `class` unused |
| waterways | 3 line (river z8, canal z11, stream z13) | `class` | no waterway labels |
| transit | 1 line z11 (not tunnel) | `structure` | `class` unused (all rail one style) |
| roads | 36 line + 2 label layers (major z14, minor z14.8). Casing + fill per class; bridge and tunnel variants. | `class`, `structure`, `name` | `subclass` unused; footway/service/steps drawn from z15.5 |
| borders | 2 line (country, region z6) | `admin_level` | |
| buildings | 1 fill z13 | `class` | flat fill, colored by class list (religious/civic/education/medical = tinted); `height` unused; no extrusion |
| civic_landmarks | 2 symbol (z14.5 major list of 27 categories with name length <34; z15.8 minor list of 13) | `category`, `name` | `class` (group) unused; the places-allowlist header says group values are pinned for "the styles' labels-civic filter", but styles filter on `category` |
| transit_stations | 1 symbol z14, icon `metro_roundel_*` for subway only | `class`, `name` | `category` unused |
| place_labels | 4 symbol (country z2-7, region z5-9, locality z4+, neighborhood z13+) | `subtype`, `name`, `prominence` (locality sort key and size) | `population`, `capital` unused |

Produced but never styled [R, derived from the table]:
- Attributes: `water.class`, `transit.class`, `roads.subclass`, `buildings.height`, `civic_landmarks.class`, `transit_stations.category`, `place_labels.population`, `place_labels.capital`, and `name:en` on every layer (zero occurrences of `name:en` in any style).
- Names: `waterways.name`, `transit.name` (no style label uses them), `roads.name` with `class` not in the 8 label-listed classes.
- Whole feature classes: `landcover` and others fully used; no layer is entirely unstyled. `borders` region level carries no `maritime` distinction.
- Style layers needing tiles that bake produce only above their min zoom: building tiles start z14 but the style starts z13 (opacity ramps 0 at z13 to 0.72 at z14), so the z13 style layer draws nothing.
- Text glyph coverage: "Map Global" fonts include Latin, CJK, Arabic, Indic and other scripts; label text always uses the single `name` (local) attribute.

Other consumers of the same extract (not tiles): refdata (`ref_places.parquet`, `ref_divisions.parquet`) written by DuckDB beside the archive, used for server-side reverse geocoding and place search. They consume the same Overture extract, not the PMTiles. Out of baker scope but share the `staged extract` input (`internal/refdata/refdata.go`, `cmd/mapctl/refdata.go`).

## 6. Build and run

Local developer flow [R, `gm/basemap/map.go:150-200`, `bake.go`]: `gm map bake <coverage>` -> `mapctl stage` (DuckDB cut) -> `mapctl bake` (Gradle `buildOverture`, or the installed launcher `/opt/planetiler/bin/planetiler` inside the image) -> `mapctl verify` -> `mapctl refdata` -> publish. Cloud flow: Kubernetes CronJob `infra/kubernetes/product/map-pipeline.yaml` (suspended schedule `0 0 31 2 *`, run on demand; 100 Gi ephemeral work volume) running image `services/map/pipeline/Dockerfile` with `mapctl run` (extract, refdata, bake, verify, publish; hard stop at coverage `max_hours`; state in `job/<run-id>/state.json`). Image: Go 1.27 mapctl, Rust 1.99 for glyphs, Temurin 25 JDK/JRE, DuckDB 2.0.0, go-pmtiles 1.31.2 (checksum-pinned).

Planetiler build [R, `build.gradle.kts`]: Java 25 toolchain; Gradle wrapper 9.7.1; sole runtime dep `com.onthegomap.planetiler:planetiler-core:0.10.2` (pulls Jackson, JTS, GeoTools, Parquet, etc. transitively); repositories mavenCentral + `https://repo.osgeo.org/repository/release/`; tests use JUnit 6.1.3 (`OvertureProfileTest.java`). Extra system props: `gm.allowlistPath`, `gm.tallyPath`.

Timings and hardware [R but sparse]:
- Declared limits (not measurements): demo/paris 1 h, turkey 2 h (its description says "bakes in under an hour"), europe 4 h, planet 16 h; heaps 8/8/16/32/128 GB.
- Cloud run `europe-20260905-010448` on r7g.2xlarge spot (8 vCPU Graviton, 64 GB), 250 GB disk: staging took 22 min for ~75 GB; the container then died before baking (no failure state); suspect memory kill during the extract archive upload. Cause unresolved in the history I read. No measured bake duration for europe/planet is recorded. Staging currently serves the turkey release `2026-10-21.0-b1626d` (commit `ca781f7b0`).
- Layer-stats and tally are output but no committed baseline of per-zoom tile sizes beyond budget thresholds.

Dependency pain [R, git log]:
- 2026-11-16 11:03 `7cf447834` "excludes GeoTools and resolves from Maven Central alone" then 12:53 `5cb743bf4` "keeps GeoTools, which Planetiler needs at start, and resolves it from repo.osgeo.org again". Same day revert: an external Maven repo (osgeo) is a live single point of failure, and Planetiler needs GeoTools at start even though this profile only uses GeoJSON/Parquet. This is the supply-chain incident from the owner's note.
- `9f24db29d` Gradle wrapper bump 9.3.0 -> 9.7.1.
- Comment in `Main.java:50-52` shows a Natural Earth file missing means "no land below z8".
- The pipeline needs JDK 25 (very new) plus DuckDB, `pmtiles` CLI, Rust glyph builder: four toolchains.
- Resumability scaffolding exists because bakes are long: stage skips already staged files; extract archive to object store; `max-hours`; `stop` key.

## 7. Apparent mistakes and inefficiencies in the profile (list only)

1. [R] `buildings` baked from z14/z15 but the style layer starts at z13: z13 draws nothing, and the fade-in at z13-14 is a no-op until tiles exist.
2. [R] `earth` data stops at z7 (50m), style `earth` maxzoom 8; no land polygons at z8+, land is background. Water polygons below z4 are absent (`water` minZoom 4), so z0-3 depends on `earth` over a water-colored background. [?] background color of each theme not checked.
3. [R] Attributes produced and never styled (section 5 list), e.g. `name:en` everywhere (cost: extra string per feature; zero style uses), `population`, `capital`, `height`, `water.class`, `transit.class`, `roads.subclass`, `transit.name`, `waterways.name`.
4. [R] `setLocalizedNames` writes `name:en` on tiles, but no style uses it; only the local name is shown.
5. [I] `subclass`, `name`, `structure` on roads are in the merge key, which prevents `mergeLineStrings` from joining segments with differing subclass or name; unstyled `subclass` reduces merging.
6. [I] `mergeNearbyPolygons` on `landuse` with per-feature `name` attribute mostly prevents merging named parks; on `landcover` it runs at all zooms including z15 (cost with little benefit).
7. [?] `emitDivisions` treats every non-point `canBeLine()` division as a border candidate. Overture `division_area` polygons may also satisfy `canBeLine()` in Planetiler for polygon sources; if so, area outlines would be emitted alongside `division_boundary` lines, and maritime boundaries are not distinguished (`is_land`, `is_territorial` are staged but unused). Needs a check against a real extract.
8. [R] Admin level detection loops a `Set` (`KEPT_ADMIN_LEVELS`), iteration order undefined but only two disjoint values; harmless. `borderMinZoom` default case 9 unreachable.
9. [R] `buildings`: `areaMeters()` computed for every building (hot path) and 2 m2 minimum still keeps tiny sheds at z15; `MAX_BUILDING_AREA_M2` 300,000 drops large complexes silently.
10. [R] Transportation `firstNonBlank(class, subtype, type)`: a missing class falls back to subtype ("road"), which maps to no road class and is dropped, so unclassified roads vanish; ferries/`water` subtype are dropped.
11. [R] `roads.name` is only set from z14 but `setRoadNameIfPresent` still stores it on the feature for lower zooms with `setAttrWithMinzoom` (fine), yet `labels-roads-major` starts z14 and `-minor` z14.8 while tertiary roads appear at z13 and no label before; trunk/motorway are baked from z6 with no labels until z14.
12. [R] Allowlist semantic drift: the allowlist doc string says group values are pinned for the styles' `labels-civic` filter, but the styles filter on `category` (leaf), so `class` (group) is dead weight; allowlist loaded from file at runtime with a hard-coded 100+ line fallback in Java (two copies of the same list).
13. [R] Script/country filter drops names whose dominant script does not match the expected one for 100 countries (e.g. foreign-script names inside a country); countries not in the table are not checked. Heuristic, no tests beyond unit tests.
14. [R] Static tile-size budget: `tile_warning_size_mb=0.5` and `budget` max 500,000 B enforce size only after the bake; no in-profile feature cap per tile except label grids.
15. [I] Overture duplicates (`division_area` + `division` + `division_boundary`) are all staged, extracted whole, and re-read for refdata; DuckDB cut keeps whole features that touch the bbox, so bbox edge tiles carry full-length roads/areas clipped later by the tiler.
16. [R] Hand-maintained zoom constants live in Java (`placeLabelMinZoom`, `roadMinZoom`, area thresholds) and the style repeats minzooms (roads z15.5 in style vs z15 in tiles).

## 8. Open questions for the baker scope

- Does `canBeLine()` fire for polygon features read from Parquet (item 7)? Compare tile content of `borders` for a small cut.
- Which Planetiler defaults are relied on for visuals (simplification tolerance, min polygon feature size, 4 px clip buffer, tile feature order) so we can match or improve them? None are set explicitly except the list in section 3.
- Real bake time and peak RAM per coverage on known hardware were not recorded in the repo; only caps and one partial cloud run.
- Whether `building_part`, `land_cover`, `infrastructure`, and bathymetry should enter scope: today they are not baked.
- Whether the three styles will stay in lockstep (they currently use the same properties).
