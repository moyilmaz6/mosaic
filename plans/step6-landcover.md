# Step 6: land cover at world zooms

The plan for the land colour at zooms 0 to about 8: land shows forest, grass, crop, desert, shrub, built-up land and
snow, as Apple's globe does, instead of one flat green. `plans/mosaic.md`, `plans/tessera.md`, `plans/look.md` and
`AGENTS.md` decide; `plans/step6.md` holds the rest of step 6. This file serves them.

## Settled with MOY

On 28 November 2026, from `plans/step6.md` "Settled with MOY" 8:

- **Land colour at world zooms comes from Daylight's land cover, for now.** Asked "May I download it (34.5 MB) and
  bake it into the world tiles?", MOY: "sure you can!". MOY was told afterwards that the licence is less clear than
  the question said: Daylight is ODbL, the land cover post states no licence, and the content derives from ESA
  WorldCover 2020 (CC BY 4.0).
- Credits are not this repository's scope (`plans/step6.md` "Settled with MOY" 3). A committed file that names the
  source carries the one-line credit of "The source note".

## Facts

Measured on 28 November 2026 on `playbox`, read-only, with small Python scripts over the files in
`~/.kiln/landcover/` (downloaded once, all four, 34,487,505 bytes) and over the server's current `world.pmtiles`
(128 cells, baked before dependencies became land, so it has no Greenland).

### The file

- `low.prj` is `GCS_WGS_1984`: longitude and latitude in degrees.
- `low.shp`: file code 9994, version 1000, shape type 5 (Polygon), 31,286,244 bytes, the length in its header
  matching. 27,358 records, numbered 1 to 27,358 in order, no null shapes. Box lon −180.0001 to 179.99995, lat
  −80.5535 to 82.8592.
- `low.dbf`: dBase III (version byte 3), 27,358 records, none deleted, code page byte 0. Fields `id` (C 80,
  numbers; the last record's is 29,796, so they have gaps), `label` (N 18), `class` (C 10). `label` and `class` agree one to one: trees 1,
  shrub 2, grass 3, crop 4, urban 5, barren 6, snow 7.
- **Every record is one polygon:** its first ring is clockwise (the outer ring), every later ring counter-clockwise
  (a hole). Every ring is closed, at least 4 points, no repeated consecutive point.
- 1,855,862 points, 42,434 rings (15,076 holes). 26,310 records have one ring; 44 have 50 or more; the most is
  1,826. The largest record is trees across Eurasia, 79,484 points; the largest ring 30,624 points.
- Per class:

  | Class | Records | Points | Area, km² |
  | --- | --- | --- | --- |
  | grass | 10,143 | 649,473 | 37,071,665 |
  | trees | 5,736 | 495,117 | 48,069,080 |
  | crop | 3,702 | 275,359 | 13,760,351 |
  | barren | 3,328 | 171,672 | 22,401,034 |
  | shrub | 3,147 | 200,397 | 10,407,634 |
  | urban | 710 | 21,553 | 227,576 |
  | snow | 592 | 42,291 | 12,558,033 |

  Area is spherical, outer rings less holes, 144.5 million km² in all.
- Polygons are small: the median outer ring is 113 km², 90% are under 1,293 km², the largest 15.0 million km².
- Segments: median 2.2 km, 90% under 7.2 km, 12% exactly north–south or east–west. A sample's coordinates step by
  multiples of 0.0089832° (1 km at the equator): a 1 km raster, smoothed. Zoom 8 is 0.61 km per pixel.
- **No shared boundaries.** Of 1,813,428 edges, 72 appear in two records. Of 1,802,087 distinct points, 11,341 (0.6%)
  are in two or more records. Neighbouring classes were smoothed apart: they leave slivers and overlap a little.
- **The date line.** 9 records reach ±180 (6 grass, 3 barren). None crosses it: polygons are cut there.
- **The poles.** Snow south of 60°S covers 10,147,295 km², Antarctica up to the file's edge at 80.55°S. Antarctica
  from 80.55°S to the tiles' edge at 85.05°S has no cover. The north ends at 82.86°N: Greenland's and Ellesmere's
  northern tips (to 83.6°N) have none. Inside a box around Greenland (lon −75 to −10, lat above 58) snow covers
  1,912,982 km²; Greenland's ice sheet is about 1.7 million km².
- **Water** is the absence of polygons: lakes and lagoons are holes.

### Against Overture's coast

Thirteen zoom 6 tiles, each rasterised at 1,024 by 1,024 (0.27 to 0.57 km a pixel): the earth layer of
`world.pmtiles` against the land cover. "Over" is cover on sea; "gap" is earth with no cover. Distances are in raster
pixels to the nearest earth (over) or cover (gap).

| Tile | km/px | Over, % of land | Over within 4 px | Farthest over | Gap, % of land |
| --- | --- | --- | --- | --- | --- |
| San Francisco | 0.48 | 0.50 | 96% | 7 px, 3.4 km | 0.33 |
| Los Angeles | 0.51 | 1.51 | 90% | 9 px, 4.6 km | 0.93 |
| Rome | 0.46 | 1.75 | 93% | 8 px, 3.6 km | 2.1 |
| Norway, fjords | 0.30 | 3.31 | 91% | 10 px, 3.0 km | 0.62 |
| Bangladesh | 0.57 | 0.22 | 99% | 6 px, 3.4 km | 0.92 |
| Netherlands | 0.37 | 4.5 | 84% | 21 px, 7.8 km | 15.8 |
| Tokyo | 0.50 | 3.27 | 91% | 21 px, 10.4 km | 1.46 |
| Chiloé, Chile | 0.45 | 21.6 | 94% | 9 px, 4.1 km | 8.8 |
| Sydney | 0.51 | 0.33 | 95% | 7 px, 3.6 km | 0.13 |
| Bahamas | 0.56 | 8.6 | 96% | 7 px, 3.9 km | 46 |
| Aegean | 0.49 | 7.2 | 89% | 30 px, 14.6 km | 7.3 |
| Persian Gulf | 0.55 | 3.2 | 85% | 25 px, 13.8 km | 0.61 |
| Nile delta | 0.52 | 1.2 | 88% | 9 px, 4.7 km | 0.59 |

- Cover spills into the sea along every coast, mostly within 2 km, at most 3 to 5 km, and 8 to 15 km at a few
  islands and reclaimed shores that the earth layer lacks at zoom 6.
- Cover also stops short of the coast, leaving earth-coloured strips of 1 to 5 raster pixels. The large gaps are
  water the earth layer counts as land (the IJsselmeer, the Wadden) and islands Daylight lacks (the Bahamas).
- Polygons covering the same pixel: at most 0.18% of covered pixels.
- Mosaic draws a tile at 512 points. At zoom 6 near 40°N a kilometre is about 1 point; at zoom 8 about 4.

### The earth layer's bytes

From the same archive, every zoom 0 to 6 tile's earth layer: 1,950,335 corners, 2,131,560 triangles (1.1 per
corner), 41,211,520 bytes raw, 9,121,055 bytes Deflated alone. That is **21.1 bytes raw and 4.68 bytes Deflated a
corner**, curving corners included. "Estimates" uses these.

### Simplified vertex counts

Douglas–Peucker per ring in Web Mercator, rings under 1 px² dropped (holes too), at the profiles' 256-pixel tile
convention. Measured; Kiln's own simplification and the corners added at tile edges and by curving will differ.

| Zoom | Rings kept | Vertices at 0.1 px | Largest tile | Vertices at 0.5 px | Largest tile |
| --- | --- | --- | --- | --- | --- |
| 0 | 676 | 53,713 | 53,713 | 10,313 | 10,313 |
| 1 | 2,037 | 120,297 | 52,187 | 28,742 | 12,375 |
| 2 | 6,388 | 268,267 | 69,122 | 74,223 | 18,680 |
| 3 | 16,242 | 580,513 | 51,534 | 169,751 | 14,050 |
| 4 | 28,748 | 1,125,085 | 49,246 | 332,950 | 11,456 |
| 5 | 36,881 | 1,579,920 | 34,831 | 594,912 | 9,583 |
| 6 | 40,776 | 1,669,874 | 11,682 | 1,025,669 | 5,510 |
| 0 to 6 | | 5,397,669 | | 2,236,560 | |

At 0.1 px zoom 6 keeps 90% of the file's points; at 0.5 px, 55%. Without the 1 px² floor, 0.1 px keeps 92.3% at
zoom 6 and 92.7% at zoom 7: zoom 6 already holds the source's detail.

### The code today

Read at `46d34fa`.

- Every polygon a profile draws comes from a store dataset. The bake reads datasets by `DatasetId` and nothing in it
  names a source; `kiln_profile` types each layer against `kiln_overture::LogicalSchema`, built from the
  dataset's `TypeSpec` (`crates/profile/src/typed.rs:69` refuses one without: "is not an Overture dataset").
- `DatasetId` is `{ ty: OvertureType, kind, role }`. `OvertureType` appears 74 times in 10 files. Its `theme()` and
  `name()` build Overture URLs and folder names (`remote.rs`, `source.rs`).
- Ingest: `plan::build` (`crates/ingest/src/plan.rs:113`) lists Overture files per type in the settings. A
  row group is mapped by `map::map_row_group`: WKB into `Wkb` (projected `Pos`, ring and polygon ends), `map::clean`
  (orientation, degenerate rings), then `Mapper::polygon_feature` shapes the rings into a `Chunk` (keep zooms,
  cell pieces, area, tiebreak). `map_plain` and `write_plain` (`lib.rs:979`, `:1001`) write a shard from chunks.
  Held groups (`lib.rs:911`) exist for shared stretches and lines only.
- `IngestSettings::for_profile` keeps only the datasets a profile reads. `ingest_fingerprint` (`run.rs:301`) hashes
  the store format, those settings, the source and the bbox: a profile that reads a new dataset re-ingests its
  store once.
- The elevation pattern (`plans/step6.md` "Elevation in Kiln"): a job key with a base URL, files under the kiln
  home shared by every job, fetched by Kiln through `remote::fetch` into `.part` then renamed, held files skipped, a
  note, and an error naming the key.
- Style: `examples/look/style.toml` draws `earth` (`land = [[6, "land"], [11, "ground"]]`), then `landcover`
  (Overture's `land.polygon` in `green-menu.toml`, zooms 7 to 15), `landuse`, `water`, `relief`. `south_cap =
  "land"`. A fill has no alpha: a colour or `"hidden"`, with zoom stops.

## What exists at the end

- Kiln fetches `low.shp` and `low.dbf` into `~/.kiln/landcover/` and ingests them, with its own reader, into the
  store as the dataset `daylight_landcover.polygon`. Kiln bakes it like any polygon dataset.
- Both example profiles carry a `cover` layer, zooms 0 to 6, with Daylight's seven classes. The earth layer calls
  Antarctica `ice`.
- The example look colours the seven classes by day and night, over the earth and under everything else, and
  fades them into the earth's colour by zoom 9; snow and ice fade into the ground colour by zoom 11.
- No Tessera, Mosaic or SDK change. No new outside crate. `Cargo.lock` does not change.

## Design

### The data enters as a store dataset

The land cover becomes one more dataset in each job's store. The bake, the profile engine, Tessera and Mosaic then
take it as they take Overture's polygons: generalisation per zoom (`tolerance_px`, `min_size_px`), `merge`,
cutting at tiles, triangulation and curving, the tile and seam checks, `kiln explain`.

The other path, reading the files during the bake as relief reads elevation, was set aside. Relief is a raster
computed per tile. Polygons need the store's keep zooms, cell pieces and windows, which a bake-side reader would
build a second time. From the elevation pattern this design keeps the job key, the shared folder under the kiln
home, the fetch, the note and the error that names the key.

### The dataset's name

- `OvertureType` becomes `kiln_core::DataType`. The store already names datasets by type, kind and role; the
  type is now Overture's or Daylight's.
- `DataType::DaylightLandcover`: `name()` is `"daylight_landcover"`, `theme()` is `"daylight"`. It joins
  `DataType::ALL`. `DataType::is_overture(self)` is false for it alone.
- The dataset is `daylight_landcover.polygon`. It has no label or centre dataset.
- `kiln_overture` holds its `TypeSpec` beside Overture's: theme `"daylight"`, name `"daylight_landcover"`, geometry
  Polygon, no subtypes, classes `LANDCOVER_CLASSES`, no columns. The profile's vocabulary check then refuses a
  misspelt class, as it does for Overture's.
- `kiln_overture::LANDCOVER_CLASSES` = `["trees", "shrub", "grass", "crop", "urban", "barren", "snow"]`, Daylight's
  `label` order 1 to 7. Ingest refuses any other value.

### The reader

A new module `crates/ingest/src/shapefile.rs`, about the size of the PNG reader. It reads what this file holds and
nothing else: Polygon shapes and one text field.

```rust
// The polygons of a Shapefile of shape type 5 and one text field of its dBase table, read from memory.
pub(crate) struct Shapefile<'a> { /* the two files' bytes and the field's offset and width */ }

impl<'a> Shapefile<'a> {
    pub fn open(shp: &'a [u8], dbf: &'a [u8], field: &str) -> Result<Shapefile<'a>, String>;
    pub fn len(&self) -> usize;
    pub fn records(&self) -> impl Iterator<Item = Result<Record<'a>, String>> + '_;
}

// One record: its number (1 to len), the field's value with the padding trimmed, its box, and its rings in
// file order, the first the outer ring, each a closed run of (lon, lat).
pub(crate) struct Record<'a> {
    pub number: u32,
    pub value: &'a str,
    pub bbox: [f64; 4],
    // private: the record's part starts and point bytes
}

impl Record<'_> {
    pub fn rings(&self) -> impl Iterator<Item = impl ExactSizeIterator<Item = (f64, f64)>> + '_;
}
```

- Errors are a `String` naming the file and, where there is one, the record number, as `kiln_png::decode` does.
  `landcover.rs` wraps them in `IngestError::Landcover`.
- `open` refuses: a `.shp` whose file code is not 9994, version not 1000, shape type not 5, or header length not
  the byte count; a `.dbf` whose version byte is not 3, whose record count differs from the `.shp`'s, or with no
  `C` field of that name.
- `records` refuses, naming the record: a record number out of sequence; content past the file's end; shape type
  not 5 (null included); no part; part starts not ascending from 0 or past the points; a ring under 4 points or not
  closed; a non-finite coordinate; a later ring clockwise (a second outer ring); a deleted `.dbf` record.
- Only `low.shp` and `low.dbf` are read. The `.shx` index is not needed to read in order, and `.prj` says
  WGS 84, which is fixed here.
- Both files are read whole into memory: 34.3 MB.

### The files and the fetch

- The files live in `<kiln home>/landcover/`: `low.shp` and `low.dbf`. Every job shares the folder. The bucket's
  objects are dated 2023-10-05 and do not change, so a held file is kept.
- `kiln_ingest::fetch_landcover(base, dir, run)` in a new `crates/ingest/src/landcover.rs`:
  - a file already in `dir` is skipped, unread;
  - the others are fetched through `remote::fetch` (already `pub(crate)`), a body over 64 MiB refused, written to
    `<name>.part` and renamed, so any file present is whole;
  - each body is checked with `Shapefile::open` on the pair once both are present;
  - a refused fetch or body fails with `IngestError::Landcover`, naming the URL;
  - the note reads `landcover: N fetched (B bytes), M held, from <base>`.
- `run::execute` calls it inside the ingest's `with_report`, before `kiln_ingest::run`, when the job names
  `landcover` and the effective settings hold `daylight_landcover.polygon`. When the store is current, nothing is
  fetched.
- Ingest never fetches. A missing or unreadable file fails it with `IngestError::Landcover`, naming the path and
  `[ingest] landcover`.

### The ingest

- The default settings gain the dataset, with no attributes. It is not in `shared_stretches`: the file shares
  72 edges in 1.8 million, so there is nothing to keep sealed.

  ```toml
  # Land cover: <the source note>
  [dataset."daylight_landcover.polygon"]
  attributes = []
  ```

- `plan::build` lists files only for Overture types. For the land cover it records the dataset with no absent
  attributes and its key columns, and keeps its `MappedDataset` as `IngestPlan::landcover: Option<MappedDataset>`.
- `kiln_ingest::run` writes it after `write_store`, before the manifest, with `landcover::write`:
  - read the two files from `IngestOptions::landcover` and open the `Shapefile` on field `class`;
  - map records in parallel in runs of 1,024, one `Chunk` each, `local` the index in the run;
  - per record: refuse a class not in `LANDCOVER_CLASSES`; the id is `GersId(u128::from(record.number))`; the
    rings fill the `Wkb` through `project_pos`, longitude −180.0001 clamping to the world's edge; drop it when the
    job's ingest `bbox` does not meet it (`Wkb::intersects`); `map::clean`; then the shaping of
    `Mapper::polygon_feature`;
  - `Mapper::polygon_feature` becomes a free `map::polygon_feature` that both callers use; its behaviour does not
    change;
  - the class code comes from the chunk's class dictionary with no subtype and the class as text;
  - `write_plain` writes one shard named `0000-0000`.
- The manifest's `sources` gain the two files with their bytes. Its `release` stays Overture's.
- The dataset report and counters are the ones every dataset has (features, vertices, mapped, written).
- `verify` works as for any plain shard.

### The job

```toml
[ingest]
source = "https://stac.overturemaps.org/2026-11-18.0"
cache = true
# Elevation: AWS Terrain Tiles, terrarium. Credits: https://github.com/tilezen/joerd/blob/master/docs/attribution.md
elevation = "https://s3.amazonaws.com/elevation-tiles-prod/terrarium"
# Land cover: <the source note>
landcover = "https://daylight-openstreetmap.s3.amazonaws.com/landcover"
```

- `landcover` is optional, an http or https base URL; a file is `{base}/low.shp` and `{base}/low.dbf`.
- `run.rs` sets `IngestOptions::landcover` to `<kiln home>/landcover`, as it sets `BakeOptions::elevation`.
- It is part of the ingest fingerprint while the effective settings hold the dataset: it changes the store.
- `world.toml`, `rome.toml` and `rome-region.toml` gain the key with the comment.

### The profiles

`examples/land.toml` and `examples/green-menu.toml` gain the same layer, right after `earth`:

```toml
# Land cover: <the source note>
[[layer]]
name = "cover"
from = "daylight_landcover.polygon"
min_zoom = 0
max_zoom = 6
tolerance_px = 0.1
min_size_px = 1.0
merge = true
class = "class"
classes = ["trees", "shrub", "grass", "crop", "urban", "barren", "snow"]
```

- **Zooms 0 to 6 in both.** Zoom 6 keeps 90% of the file's points, so deeper tiles would add bytes and no detail.
  Mosaic magnifies zoom 6 beyond it. In `green-menu.toml` Overture's `landcover` takes over from zoom 7.
- **Generalisation** is what every layer has: 0.1 px tolerance and a 1 px² floor, per zoom from Kiln's keep zooms.
  The floor drops rings, holes included, under 1 px²: zoom 0 keeps 676 rings, zoom 6 40,776 ("Simplified vertex
  counts"). Question 2 asks about a coarser tolerance.
- `merge = true`, as every polygon layer: same-class polygons that touch after simplification become one.
- The earth layer in both profiles names Antarctica:

  ```toml
  class = "country == 'AQ' ? 'ice' : 'land'"
  classes = ["land", "ice"]
  ```

### Coasts

Cover is not clipped to the coast in this build. The measured spill is mostly within 2 km and at most 3 to 5 km
along every coast ("Against Overture's coast"): near 40°N, under 2 points at zoom 6 and under 8 at zoom 8 for most
of it, up to 5 and 20 points at its farthest; more at higher latitudes. A clip trades bake time and a new concept
against accuracy, so it is question 1. The strips where cover stops short of the coast show the earth's colour
with or without a clip; the example colours keep the earth close to grass, the most common class, so they read as
land.

In `green-menu.toml` the `water` layer, drawn after `cover` from zoom 4, already covers the spill wherever
Overture has ocean polygons.

### Poles and ice

- Daylight covers Antarctica as snow up to 80.55°S. From there to the tiles' edge at 85.05°S only the earth draws.
  With the earth's `ice` class coloured as snow and `south_cap` as snow, the white runs to the pole.
- Measured: the current world tiles hold earth down to 85.05°S. Not measured: that Overture's Antarctic area
  carries `country = 'AQ'`. The Antarctic shot of "Verification" 3 shows it; a miss is fixed in the one pass after
  verification.
- Greenland's ice sheet is in the file as snow; its coastal strips as barren and grass. Its northern tip above
  82.86°N, and Ellesmere's, show the earth's `land`. Greenland is land in the tiles once the dependency change of
  `plans/step6.md` is baked.
- Sea ice is not in the file.

### Lakes

Water is the absence of polygons, and the world profile has no water layer. Lakes therefore show the earth's colour
through holes in the cover, as the whole land does today. This plan adds no water layer.

## The style

`examples/look/style.toml`:

- A `cover` layer right after `earth`: over the earth fill, under `landcover`, `landuse`, `water` and `relief`.
  Relief multiplies over it like every fill before it.

  ```toml
  [[layer]]
  name = "cover"
  [layer.fill]
  trees = [[7, "cover_trees"], [9, "land"], [11, "ground"]]
  shrub = [[7, "cover_shrub"], [9, "land"], [11, "ground"]]
  grass = [[7, "cover_grass"], [9, "land"], [11, "ground"]]
  crop = [[7, "cover_crop"], [9, "land"], [11, "ground"]]
  urban = [[7, "cover_urban"], [9, "land"], [11, "ground"]]
  barren = [[7, "cover_barren"], [9, "land"], [11, "ground"]]
  snow = [[9, "cover_snow"], [11, "ground"]]
  ```

- The earth holds `land` to zoom 9, so from 9 on the cover equals the earth and its chunky edges are gone:

  ```toml
  [[layer]]
  name = "earth"
  [layer.fill]
  land = [[9, "land"], [11, "ground"]]
  ice = [[9, "cover_snow"], [11, "ground"]]
  ```

- `south_cap = "cover_snow"`.
- New colours, in both sets. Day: saturated blue ocean stays, land natural greens; barren is a tan stone, not cream.
  Night: muted teal greens and olive, as Apple's dark globe, with snow light enough to read as ice.

  | Name | Day | Night |
  | --- | --- | --- |
  | `cover_trees` | `#a8cf8e` | `#28504a` |
  | `cover_shrub` | `#cbd8a2` | `#41563f` |
  | `cover_grass` | `#c4dfa6` | `#2f5b55` |
  | `cover_crop` | `#d5e4a5` | `#3b5c46` |
  | `cover_urban` | `#d6dad6` | `#3f4855` |
  | `cover_barren` | `#d8cfb1` | `#544e41` |
  | `cover_snow` | `#f2f6f9` | `#8e9bab` |

  Against today's `land` (`#c3dba5` day, `#2f6062` night), grass sits closest, so gaps and slivers stay quiet.
  Apple's California (a17) shows forest deeper than grass, the Central Valley a paler yellow-green, the Great Basin
  a pale stone and the Bay Area grey; Apple's dark globe (a01) shows teal-green land, olive-brown deserts and pale
  snow. MOY judges the colours from the pictures of "Verification".

## Estimates

Estimates, from "Simplified vertex counts" and "The earth layer's bytes".

- **World archive.** 5.40 million corners at zooms 0 to 6, at 4.68 bytes each: about **25 MB** more than
  `world.pmtiles` at 256 cells (199,688,494 bytes), about 13%. Raw, 21.1 bytes a corner: about 114 MB.
- **Largest tile.** Zoom 2's largest holds about 69,000 corners: about 1.5 MB raw, 0.3 MB Deflated, and 1.5 MB of GPU
  buffers. A mean zoom 6 tile: about 1,150 corners, 24 KB raw.
- **Rome.** At most 7 tiles in Rome's box at zooms 0 to 6, holding the polygons that reach the box: under 1 MB more
  for `rome-region.pmtiles` and `rome.pmtiles`.
- **Bake time.** The earth's units took 26.0 thread-seconds for 1.95 million corners out, mostly reading its
  detailed coasts; the cover's input is 1.86 million points. Its units: 15 to 25 thread-seconds. Deflate at the best
  level took 0.18 thread-seconds a raw MB: about 20 more. In all about 40 thread-seconds, **about 6 s more** than
  the world's 43.5 s `bake.tasks` at 256 cells, at the 6 to 7 cores the bakes used.
- **Ingest.** Reading and mapping 1.86 million points: seconds. Adding the dataset changes the fingerprint, so each
  store re-ingests once: the world's last ingest report's stages add up to about 5 minutes.

## The source note

Every committed file that names the source carries this line as a comment, where the file allows comments:

```
# Land cover: Daylight Map Distribution landcover, ODbL (https://daylightmap.org/attribution.html); derived from ESA WorldCover 2020, CC BY 4.0: © ESA WorldCover project 2020 / Contains modified Copernicus Sentinel data (2020) processed by ESA WorldCover consortium
```

The files: the three jobs, the two profiles, `crates/settings/defaults/ingest.toml`, the `TypeSpec` in
`kiln_overture` and `crates/ingest/src/landcover.rs` (as `//`). The style names no source.

## Shared names

Fixed here so pieces can be built side by side.

| Name | Is |
| --- | --- |
| `kiln_core::DataType` | `OvertureType` renamed; every use follows |
| `DataType::DaylightLandcover` | `name()` `"daylight_landcover"`, `theme()` `"daylight"`; in `DataType::ALL` |
| `DataType::is_overture(self) -> bool` | False for `DaylightLandcover` alone |
| Dataset | `daylight_landcover.polygon` |
| `kiln_overture::LANDCOVER_CLASSES` | `["trees", "shrub", "grass", "crop", "urban", "barren", "snow"]` |
| Settings | `[dataset."daylight_landcover.polygon"]`, `attributes = []`; not in `shared_stretches` |
| Job key | `[ingest] landcover`, a base URL; `JobIngest::landcover: Option<String>` |
| `IngestOptions::landcover: PathBuf` | The folder of land cover files, `<kiln home>/landcover` |
| Files | `low.shp`, `low.dbf` |
| `crates/ingest/src/shapefile.rs` | `Shapefile`, `Record` ("The reader") |
| `crates/ingest/src/landcover.rs` | `fetch_landcover`, `write` |
| `kiln_ingest::fetch_landcover(base: &str, dir: &Path, run: &mut Run) -> Result<()>` | Fetches the files not yet held |
| `IngestError::Landcover { at: String, message: String }` | `at` is a URL or a path |
| `IngestPlan::landcover: Option<MappedDataset>` | The land cover dataset when the settings hold it |
| `map::polygon_feature` | `Mapper::polygon_feature` made free, shared by both callers |
| Shard | `0000-0000` |
| Profile layer | `cover`, classes in `LANDCOVER_CLASSES` order, `class = "class"` |
| Earth classes | `["land", "ice"]`, `class = "country == 'AQ' ? 'ice' : 'land'"` |
| Style | layer `cover`; colours `cover_trees`, `cover_shrub`, `cover_grass`, `cover_crop`, `cover_urban`, `cover_barren`, `cover_snow`; earth fill `ice`; `south_cap = "cover_snow"` |

## Pieces

Rules for every Build agent, as in `plans/step6.md` "Pieces":

- Code only. A comment is one line at an API boundary whose behaviour is not clear from the code, plus the source
  note.
- No tests and no docs.
- No `cargo fmt --all` in write form while other pieces are editing. Format only the files you own.
- Never commit. Never push.
- Build to "Shared names". A name that does not fit goes back to the main session; never change one alone.
- Leave the workspace compiling, with `cargo +1.100.0 clippy --workspace --all-targets -- -D warnings` clean.

| Piece | Owns | Model | Wave |
| --- | --- | --- | --- |
| K Kiln | `crates/core`, `crates/overture`, `crates/settings`, `crates/ingest`, `crates/profile`, `crates/cli` | Opus | 1 |
| S Style | `examples/look/style.toml` | Sonnet | 1 |
| E Examples | `examples/land.toml`, `examples/green-menu.toml`, `examples/world.toml`, `examples/rome.toml`, `examples/rome-region.toml` | Haiku | 2 |

- K and S run side by side: no file in common. E needs K, since `cargo test` compiles `green-menu.toml` against
  the default settings and the dataset must parse.
- `plans/step6-polish.md`'s pieces may hold the same files (the style, the profiles, `crates/profile`). The main
  session starts a piece only when no other agent holds its files, and commits between waves.
- `crates/profile` changes only by the rename.

### K. Kiln

- The rename to `DataType`, `DaylightLandcover`, `is_overture`.
- The `TypeSpec` and `LANDCOVER_CLASSES` in `kiln_overture`.
- The settings entry in `crates/settings/defaults/ingest.toml`.
- `shapefile.rs` ("The reader"), `landcover.rs` ("The files and the fetch", "The ingest"), the plan, `run`,
  `map::polygon_feature`, `IngestOptions::landcover`, `IngestError::Landcover`.
- `JobIngest::landcover` and its check, the fetch in `run::execute`, the fingerprint.

### S. Style

- "The style": the `cover` layer, the earth's stops and `ice`, `south_cap`, the 14 colour values.

### E. Examples

- The jobs' `landcover` key and the profiles' `cover` layer and earth class, with the source note, as written in
  "The job" and "The profiles".

## Verification

Kept to this, run once all code has stopped changing, with failures fixed in one pass. After each piece only the
static checks run. Mosaic's code does not change, so no browser, simulator or phone run is part of it.

1. **Mac.** `cargo +1.100.0 fmt --all --check`; `cargo +1.100.0 clippy --workspace --all-targets -- -D warnings`;
   `cargo +1.100.0 test --workspace`, whose `green_menu_examples_pass` compiles the new layer. `Cargo.lock`
   unchanged.
2. **Server.** One agent, the only one on `playbox`, copies the tree to `~/Projects/.worktrees/map-baker/step6`,
   builds there with `cargo +1.100.0 build --release`, and runs one bake at a time with `check_seams` on.
   `~/.kiln/landcover/` already holds the files.
   - `kiln run examples/world.toml`, then `rome-region.toml`, then `rome.toml`. Every tile and seam check passes.
   - For each, record: the land cover note (files fetched and held); the ingest's wall time and the
     `daylight_landcover.polygon` dataset report (features, points, shard bytes); the archive bytes against
     199,688,494 (world at 256 cells) and the Rome archives'; the `cover` layer's bytes per zoom, mean and largest;
     `bake.tasks` against 43.5 s.
   - The archives go to the Mac's `tools/viewer/tiles/`.
3. **`mosaic shot`**, 1440 by 900 at scale 2, with the look, as in `plans/step6.md` "Verification" 3. The main
   session looks at each beside its Apple capture:
   - the world at `-112,38,1.5`, by day and by night, against a01: forest, grassland, desert and snow told apart,
     no cream, land and sea clearly apart at night;
   - the world at `-121.5,38,6.5` against a17: the Coast Ranges and the Sierra greener than the Central Valley,
     the Great Basin stone, the Bay Area grey;
   - the world at `0,-75,1.5`: Antarctica white to the pole, no band at 80.55°S;
   - the world at `6,61,7` and `25,37.5,7`: the coast where cover spills, the pictures for question 1;
   - Rome at `12.5,41.9,8`: the cover gone into the earth by zoom 9 and Overture's `landcover` over it.

Then one Review returns an ordered list of issues. This plan proposes no test: the reader reads one fixed file
whose every record the ingest checks, and the bake checks every tile.

## Questions for MOY

The build goes ahead without them. The main session asks both with the pictures of "Verification" 3, one at a time.

1. **Clip the cover to the coast?** Cover spills 1 to 5 km into the sea along every coast, up to 15 km at a few
   islands ("Against Overture's coast").

   | | No clip (built) | Clip in the bake | Ocean polygons drawn over the cover |
   | --- | --- | --- | --- |
   | Efficiency | Nothing more | The coast's corners join the cover's near the sea: an estimated 0.5 to 1 million corners, 2 to 5 MB | Overture's ocean polygons at zooms 0 to 6 in the world: an estimated 9 MB, the earth's coast again; `water.polygon` in the world store |
   | Performance | Nothing more | An estimated 3 to 6 thread-seconds more bake | A larger world ingest; an estimated 26 thread-seconds more bake, as the earth |
   | Accuracy | Cover on the sea near 40°N: mostly under 2 points at zoom 6 and under 8 at zoom 8, up to 5 and 20 | The coast is exactly Overture's | The same as a clip |
   | Elegance | Nothing new | One profile key, `within = "earth"`, and one layer depending on another in a tile | No new code; one more layer, and the ocean drawn twice |

   The clip, if chosen: a polygon layer's `within` names an earlier polygon layer. The earlier layer's unit keeps
   its final rings for the tile; the later layer's unit unions each class with them and with the tile's square
   reversed. `kiln_geom::union` fills where the winding is above zero, so only the overlap is left, with no new
   geometry. A tile the earlier layer fills passes the cover as it is; a tile it leaves empty drops it. It would
   be built as piece C, owning `crates/profile` and `crates/bake`, after these pieces.

2. **Tolerance 0.1 px (built) or 0.5 px for `cover`.**

   | | 0.1 px | 0.5 px |
   | --- | --- | --- |
   | Efficiency | An estimated 5.40 million corners, about 25 MB | 2.24 million, about 10.5 MB |
   | Performance | About 6 s more bake (estimate) | About half that |
   | Accuracy | Edges within 0.2 points of the source | Within 1 point; zoom 6 keeps 55% of the source's points instead of 90% |
   | Elegance | The value every layer has | One layer differs |

## Chosen here

- **A store dataset, not a bake-side source** ("The data enters as a store dataset").
- **`OvertureType` renamed to `DataType`**, with Daylight's `TypeSpec` in `kiln_overture`. One more type with a
  misleading name would cost elegance; the rename costs none of the four.
- **Dataset name `daylight_landcover`**, not `landcover`, which would read as Overture's `land_cover`.
- **Only `low.shp` and `low.dbf` fetched and read.** The `.shx` and `.prj` add nothing to reading this file.
- **The record number as the feature id.** Tessera shapes carry no ids; the number is unique and fixed.
- **Not in `shared_stretches`.** Measured: neighbours share no edges.
- **Zooms 0 to 6 in both profiles**, since zoom 6 holds the source's detail.
- **Layer `cover` with Daylight's class names.** `landcover` is taken by Overture's layer in `green-menu.toml`;
  the names stay true to the source.
- **Colour names `cover_*`.** They leave Overture's `forest`, `grass` and `shrub` to the polish work.
- **The fade.** The earth holds `land` to zoom 9 (it began fading at 6) and the cover fades into `land` from 7 to
  9, so from 9 on the two are one colour and Daylight's 1 km edges never show beside Overture's own land cover.
  Snow and ice hold to 9 and fade with the earth into `ground` at 11.
- **Antarctica as the earth's `ice`**, by country code, with `south_cap` in the snow colour: the file stops at
  80.55°S.
- **One shard, `0000-0000`**: 34 MB of input is a quarter of `shard_bytes`.

## What the build and bakes showed

On 28 November 2026. Pieces K, S and E are in; the profiles and bakes ran with the label work of
`plans/step6-polish.md`.

- Static checks pass after each piece: format, clippy, 37 tests. `Cargo.lock` did not change.
- The reader against the real file: 27,358 records, 1,855,862 points, 42,434 rings, 15,076 holes; every class count
  matches. Reading and checking both files takes 6 ms.
- As built, differing from the design: `Record::bbox` is gone (nothing read it); `Wkb::polygon` fills the `Wkb` from
  rings; `label = true` on the dataset is refused; the fingerprint takes the URL only when the dataset is held.
- World ingest: 198 s, nothing fetched (2 files held). The dataset: 27,358 features, 6,312,581 points in the store,
  shard 233,287,240 bytes. The store grew from 6,149,347,569 to 6,446,764,535 bytes.
- Rome's region: 15 features, 441,867 points, shard 19,578,968 bytes.
- World archive: 228,303,484 bytes against 199,688,494, 28.6 MB more (estimate: 25 MB). The `cover` layer's bytes
  before Deflate: 120.4 MB over zooms 0 to 6; the largest tile 1,489,870 at zoom 2.
- `bake.tasks` for the world: 77.9 s against 43.5 s, 34 s more (estimate: 6 s). The estimate was wrong by five
  times; question 2's coarser tolerance would cut it.
- Every tile and seam check passes: 10,795 seams for the world.
- Not yet looked at: the pictures of "Verification" 3.

## Question 2, closed by measurement

On 29 November 2026 the world was baked once more with `cover` at `tolerance_px = 0.5`, nothing else changed.

- Archive: 215,918,753 bytes against 228,374,326, 12.5 MB less. The `cover` layer before Deflate: 57.3 MB against
  120.4 MB.
- `bake.tasks`: 57.3 s against 54.6 s for the 0.1 archive's last bake; no gain, within the run's noise.
- Five stills at both tolerances (California 6.5, Norway 7, Greece 7, the globe 1.5, the continent 3.5; 1440 by 900
  at scale 2): PSNR 41.6 to 49.1 dB; in the Norway and California pairs side by side the only change found is a
  slightly more angular glacier edge.
- It costs none of the four trade-offs that a picture shows, so it is built without a question:
  `examples/land.toml`'s `cover` is at 0.5. `examples/green-menu.toml`'s `cover` stays at 0.1; it was not compared.
- The Mac's `world.pmtiles` is that bake.
