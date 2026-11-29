# Step 6: Natural Earth for city importance and physical names

The plan for `plans/step6.md` "Settled with MOY" item 9: Kiln takes Natural Earth, public domain, and uses it twice.
Cities are ranked by a curated importance instead of the people inside city limits, and the globe and the continent
gain the names Overture lacks: oceans, seas, gulfs and bays, continents, ranges, deserts, plateaus, peninsulas,
large islands and island groups. `plans/mosaic.md`, `plans/tessera.md`, `plans/look.md` and `AGENTS.md` decide;
`plans/step6.md` holds the rest of step 6 and `plans/step6-polish.md` the label system this extends. This file serves
them.

## Settled with MOY

On 28 November 2026, from `plans/step6.md` "Settled with MOY" 9:

- **Natural Earth for city importance and for ocean, sea, range and continent names.** Told that Overture ranks
  cities only by the people inside city limits (San Jose over San Francisco) and names no ocean or continent, that
  Natural Earth is public domain with a curated rank for about 7,000 cities and those names, a few MB (quoted as
  about 4 MB, not measured), and that it becomes a second small source beside Overture, and asked "May I download
  it and use it for city ranks and for ocean, sea, range and continent names?", MOY: "sure".
- Credits are not this repository's scope (`plans/step6.md` "Settled with MOY" 3). A committed file that names the
  source carries the line of "The source note".

## Facts

Measured on 28 November 2026 with HEAD requests, DBF header range reads and small Python scripts over four
downloaded archives (5,877,642 bytes, in the scratchpad under `step6/ne/data/`; scripts under `step6/ne/scripts/`).
Nothing was read from `playbox` or an Overture store.

### Where Natural Earth lives

| Address | Form | Version | The three files this plan uses |
| --- | --- | --- | --- |
| `https://naciscdn.org/naturalearth/5.1.2/10m/cultural/…zip`, `…/10m/physical/…zip` | ZIP per layer | Pinned by path | 2,811,199 + 940,552 + 2,038,519 = **5,790,270 bytes** |
| `https://naciscdn.org/naturalearth/10m/…zip` | ZIP per layer | Whatever is newest | Same bytes today; the marine file there already differs from 5.1.2 (940,563) |
| `https://raw.githubusercontent.com/nvkelso/natural-earth-vector/v5.1.2/10m_…/…shp`, `.dbf` | Unzipped files | Git tag `v5.1.2` (2022-05-13, the newest tag) | 205,676 + 48,278,068; 957,976 + 2,098,542; 3,140,764 + 7,233,894 = **61,914,920 bytes** |

- The versioned CDN objects carry the same ETag (an MD5) as `naturalearth.s3.amazonaws.com/5.1.2/…`, are dated
  13 May 2022, and their unzipped `.shp` and `.dbf` have exactly the sizes of the GitHub tag's (contents not
  compared).
- GitHub serves the files uncompressed (no gzip on `.dbf`). The repository's last commit is 2 June 2022.
- `ne_10m_populated_places_simple` (11.35 MB unzipped, 652,145 zipped) has no Wikidata id; the full file is needed.
- The ZIPs hold `.shp`, `.dbf`, `.shx`, `.prj`, `.cpg`, a README and `VERSION.txt`, each stored (method 0) or
  Deflated (method 8), no data descriptors, no ZIP64, no encryption.
- Licence: "All versions of Natural Earth raster + vector map data found on this website are in the public
  domain" (`https://www.naturalearthdata.com/about/terms-of-use/`). The `NAME_xx` columns are Wikidata labels.

### The files

All three: shape file code 9994, version 1000, the header's length equal to the byte count, records numbered 1 to n
in order. dBase III (version byte 3), code page byte 0, `.cpg` "UTF-8", no record deleted, ends with `0x1A`. **Every
text value of every field decodes as UTF-8.** Field names are upper case in two files and lower case in one.

| File | Shape | Records | Fields read here |
| --- | --- | --- | --- |
| `ne_10m_populated_places` | 1, Point, all 7,342 | 7,342; 137 fields, 6,575 bytes a record | `WIKIDATAID` C30, `MIN_ZOOM` N3.1, `POP_MAX` N12, `SCALERANK` N2, `NAME` C100 |
| `ne_10m_geography_marine_polys` | 5, Polygon | 306; 58,666 points, 827 rings, 481 holes; 16 records of several polygons (up to 7) | `featurecla` C32, `name` C254, `name_xx` C254/C80, `scalerank` N3, `min_label` N6.1 |
| `ne_10m_geography_regions_polys` | 5, Polygon | 1,047; 192,270 points, 2,475 rings, 39 holes; 161 records of several polygons (up to 271) | `FEATURECLA`, `NAME`, `NAME_XX`, `SCALERANK`, `MIN_LABEL`, as above |

- Polygons: the first ring of a polygon is clockwise, holes counter-clockwise, every ring closed and at least 4
  points, all coordinates finite. One ring has zero area: record 820's first ring, "Clarie Coast", 4 points. 351
  points lie beyond ±85.05° (the Arctic and Antarctica).
- `ne_10m_geography_regions_points` (87,372 zipped, also downloaded): 235 points, 115 small islands, 111 capes,
  4 waterfalls, 3 poles. Set aside: nothing it holds is in this plan's scope.

### Populated places

- **7,192 of 7,342 (98.0%) carry a Wikidata id, every one of the form `Q` and digits.** By `SCALERANK`: all 522 of
  0 to 3, 1,125 of the 1,128 of 0 to 4; the 150 without are small (scalerank 4 to 10, 139 of them "Populated
  place").
- 9 ids appear twice (Pyongyang 2 and Pyongsan 7 share Q18808; Bandar Lampung appears twice; the others are minor).
- `SCALERANK` 0 to 10: 27, 41, 118, 336, 606, 2, 1,315, 3,082, 1,243, 58, 514. It is geographic as well as by
  size: Nome, Utqiagvik and Prudhoe Bay are 3, Turin, Oakland and Columbus are 6.
- `MIN_ZOOM` 1.7 to 9.0, NE's zoom for showing the name, close to `SCALERANK`: 0 gives 1.7 to 3.7; 1 gives 2.1 to
  3.7; 2 mostly 4.0 (3.0 to 5.6); 3 mostly 5.0 (3.0 to 5.7); 4 mostly 5.6 and 5.1 (3.7 to 5.6); 6 mostly 6.0; 7
  mostly 6.7 and 6.1.
- `POP_MAX` is the metropolitan population: San Francisco 3,450,000 against Overture's 874,000 in city limits. 10
  rows have −99.
- `NAME` is the cartographic name, often local (`Montréal`); `NAME_EN` is Wikidata's English label; 6,392 are
  equal.

The sample cities, read from the file:

| City | Wikidata | `SCALERANK` | `LABELRANK` | `MIN_ZOOM` | `POP_MAX` |
| --- | --- | --- | --- | --- | --- |
| San Francisco | Q62 | 1 | 1 | 2.7 | 3,450,000 |
| San Jose | Q16553 | 3 | 1 | 5.0 | 1,668,000 |
| Oakland | Q17042 | 6 | 1 | 6.0 | 1,510,271 |
| Seattle | Q5083 | 2 | 1 | 4.0 | 3,074,000 |
| Miami | Q8652 | 1 | 1 | 2.1 | 5,585,000 |
| Atlanta | Q23556 | 1 | 1 | 3.0 | 4,506,000 |
| Jacksonville, Florida | Q16568 | 4 | 1 | 5.1 | 988,000 |
| Columbus, Ohio | Q16567 | 6 | 1 | 5.1 | 1,270,000 |
| Tijuana | Q124739 | 3 | 2 | 5.0 | 1,553,000 |
| San Diego | Q16552 | 2 | 1 | 4.0 | 2,916,000 |
| Rome | Q220 | 0 | 3 | 2.7 | 3,339,000 |
| Milan | Q490 | 2 | 3 | 4.7 | 2,945,000 |
| Naples | Q2634 | 2 | 3 | 4.7 | 2,250,000 |

Jacksonville, North Carolina (Q986369) and Columbus, Georgia (Q239870) are separate rows: a join by name would have
to tell them apart. Latina, Viterbo, Frosinone, Rieti, Tivoli, Fiumicino and Daly City are not in the file.

### Physical labels

- Marine `featurecla`: sea 71, gulf 61, bay 60, strait 36, sound 21, channel 16, generic 11 (all unnamed), lagoon
  9, fjord 8, ocean 7, river 3, reef 2, inlet 1. The oceans: Arctic, Southern, Indian, and the North and South
  Atlantic and Pacific, each `scalerank` 0, `min_label` 1.0.
- Regions `FEATURECLA`: Island 295, Range/mtn 222, Island group 160, Plateau 72, Desert 58, Pen/cape 57, Geoarea
  43, Coast 37, Plain 30, Delta 12, Peninsula 11, Basin 9, Continent 7, Valley 6, Lowland 5, Tundra 4, Isthmus 4,
  Wetlands 3, Gorge 3, Foothills 3, Lake 3, Depression 2, Dragons-be-here 1 (Null Island, scalerank 100).
  Continents have `scalerank` 0 and `min_label` 0.
- `min_label` runs 0 to 7.8, never null; `scalerank` 0 to 9 (and the 100).
- Names: marine `name` is the cartographic name in mixed case (2 in capitals: "SOUTHERN OCEAN", "INDIAN OCEAN");
  regions `NAME` is in capitals for 298 of 1,047 ("ROCKY MOUNTAINS", "CAUCASUS MTS."). `name_en` is Wikidata's
  label: the two Pacific and two Atlantic parts are all "Pacific Ocean" and "Atlantic Ocean" in English. Every
  named row has `name_en`; Russian is missing on 4 marine and 6 region rows, Chinese on 2 region rows, the other
  languages on none.
- Known source errors: the Apennines are one polygon `NAME` "APPENNINI" with the Wikidata id of the Ligurian
  Apennine, so its English name is "Appennino Ligure"; "Canadian Shield" and "Transantarctic Mountains" are two
  rows each. NE calls the Gulf of America "Gulf of Mexico".
- Near Rome: Tyrrhenian Sea (`scalerank` 3, `min_label` 5.0), Adriatic Sea (3, 5.0), Ligurian Sea (5, 6.0),
  Mediterranean Sea (1, 2.0), APPENNINI (3, 4.0), Alps (1, 2.0), Sardinia, Corsica, Sicily (3, 4.0).
- Label anchors by a grid estimate of Kiln's anchor (the pole of inaccessibility of the largest polygon, in Web
  Mercator): North Pacific Ocean −147.8, 40.3; Arctic Ocean −148.5, 80.8; North America −102.0, 45.1; Europe
  44.6, 58.0 (in Russia, since NE's Europe runs to the Urals); Rocky Mountains −109.6, 43.5; Tyrrhenian Sea 11.9,
  39.8; Gulf of Mexico −92.2, 25.2.

### Apple's captures, for these names

From `a15` to `a17` in the scratchpad under `step6/look/apple/`, beside ours in `step6/after3/`.

| Band | Apple | Ours today |
| --- | --- | --- |
| Globe, `a15` | NORTH AMERICA in magenta spaced capitals; "North Pacific Ocean" italic on three lines; Arctic Ocean; East Siberian, Laptev, Chukchi, Beaufort and Bering Seas, Baffin and Hudson Bays; ROCKY MOUNTAINS and a second range; no country; 11 cities: New York, Los Angeles, Mexico City, Washington, Toronto, Montréal, Vancouver, San Francisco, Chicago, Houston, Dallas | Country names only |
| Continental, `a16` | No continent; North Pacific Ocean, Bering Sea, Hudson Bay, Gulf of America; COAST MOUNTAINS and ROCKY MOUNTAINS; HAWAII; cities from Anchorage, Fairbanks and Juneau to Mérida, with Seattle, San Francisco, Los Angeles, San Diego shown and San Jose, Oakland, Sacramento, Tijuana, Jacksonville and Columbus not | San Jose bold and San Francisco missing; Tijuana bold, no San Diego; Jacksonville and Columbus bold; no water or range names |
| Regional, `a17` | North Pacific Ocean small; ranges in wide spaced capitals; San Joaquin Valley; San Francisco and San Jose large, Sacramento, Stockton, Fresno, Reno and Modesto middle, Oakland, Concord, Hayward and Elk Grove small | As `plans/step6-polish.md` "What the pictures showed" |

### The code today

Read at `25e35ee`.

- `crates/ingest/src/shapefile.rs` reads Polygon files (type 5) and one `C` field; a later clockwise ring is
  refused as a second outer ring. `landcover.rs` fetches with `remote::fetch`, writes one plain shard with
  `map::polygon_feature(…, label: None)`, and fails with `IngestError::Landcover`.
- `division.point` stores `wikidata` (`crates/settings/defaults/ingest.toml:261`) and the profiles read it
  (`street`), so it is in both stores and in the cache.
- Derived columns exist: `ancestors` on divisions (`kiln_overture::ANCESTORS`, filled in `attrs::gather_hierarchy`,
  typed by `LogicalSchema::derived`, filtered by `IngestSettings::for_profile`).
- A label layer may read several datasets (`from = [...]`); its program is typed against their union, a name one
  dataset lacks being null there (`crates/profile/src/typed.rs`). Languages expand from `names.common[tag]`, then
  the tag less its last part (`crates/profile/src/names.rs`).
- Expression builtins have `round`, `log2`, `min`, `max`, `clamp`; no `floor`.
- `flate2` is in the workspace (`png`, `tessera`, `pmtiles`), not in `kiln_ingest`.
- The places layer of both profiles: score `log2(population)`, else prominence on that scale, plus 0.5 for a
  region's capital; `city_1` at score 19.5, `city_2` at 17.6; `feature_min_zoom` 1 for a `city_1` of score 22, 3
  under 21, else `place_min_zoom` (`examples/land.toml:136-167`).

## What exists at the end

- Kiln fetches three Natural Earth 5.1.2 archives into `~/.kiln/natural_earth/` and reads them with its own ZIP
  and Shapefile readers.
- `division.point` localities carry two derived columns from Natural Earth's populated places, joined by Wikidata id
  at ingest: `ne_min_zoom` and `ne_pop_max`. Both profiles rank, size and show cities by them, and by today's
  score where a city has no Natural Earth row.
- The marine and region label polygons are one store dataset, `natural_earth.polygon`, with its label points.
  Both profiles carry a `physical_names` layer; the example look draws it.
- No Tessera, Mosaic or SDK change. No new package; `Cargo.lock` gains one line (`flate2` under `kiln_ingest`).

## Design

### The files and the fetch

- The job names a base URL; the files are `{base}/10m/cultural/ne_10m_populated_places.zip`,
  `{base}/10m/physical/ne_10m_geography_marine_polys.zip` and
  `{base}/10m/physical/ne_10m_geography_regions_polys.zip`, held in `<kiln home>/natural_earth/` under their file
  names. Every job shares the folder; the path is versioned, so a held file is kept.
- The ZIPs are kept as fetched (5.8 MB on disk) and opened in memory at ingest.
- `landcover.rs`'s fetch becomes `remote::fetch_held`, used by both sources: a file already in the folder is
  skipped unread; the others are fetched, a body over the limit refused; `check` sees the whole set, fetched and
  held, before anything is written; each fetched body is written to `<name>.part` and renamed. The land cover
  passes its two files, 64 MiB, and the Shapefile check; Natural Earth its three, 16 MiB, and a check that opens
  each archive's `.shp` and `.dbf` with the readers below.
- `kiln_ingest::fetch_natural_earth(base, dir, run)` in a new `crates/ingest/src/natural_earth.rs` calls it and adds
  the note `natural_earth: N fetched (B bytes), M held, from <base>`.
- All three files are fetched whenever either use is held: 5.8 MB, once per kiln home.
- `run::execute` calls it inside the ingest's `with_report`, before `kiln_ingest::run`, when the job names
  `natural_earth` and the effective settings hold `natural_earth.polygon` or a `natural_earth` column on
  `division.point`. When the store is current nothing is fetched.
- `IngestError::Landcover` becomes `IngestError::Source { key, at, message }`, `key` being `"landcover"` or
  `"natural_earth"`, its message naming `[ingest] <key>`. Ingest never fetches; a missing or unreadable file fails
  with it, naming the path.

This assumes question 1 is answered with the ZIPs. With the GitHub files instead, the paths become
`{base}/10m_cultural/ne_10m_populated_places.shp` and `.dbf` and so on (six files), and `zip.rs` is not built.

### The ZIP reader

A new module `crates/ingest/src/zip.rs`, on `flate2` (already in the workspace):

```rust
// The bytes of member `name` of a ZIP archive held in memory: stored or Deflated, its size and CRC-32 checked.
pub(crate) fn member(zip: &[u8], name: &str) -> Result<Vec<u8>, String>;
```

- It finds the end-of-central-directory record in the last 65,557 bytes, walks the central directory for `name`,
  reads the local header for the data's offset, and copies (method 0) or inflates with
  `flate2::read::DeflateDecoder` (method 8).
- It refuses, naming the member: no end record; more than one disk; a ZIP64 size or offset (`0xFFFFFFFF`); no such
  member; the encryption flag; another method; a local header whose signature or name disagrees; an inflated size or
  `flate2::Crc` differing from the central directory's.
- About 80 lines. The archives inflate to 61.6 MB, read once per ingest.

### The Shapefile reader

`crates/ingest/src/shapefile.rs` gains what these files hold and nothing more: Point shapes, several fields,
numeric fields, polygons of several outer rings. Text stays UTF-8, as measured; the `.cpg`, `.prj` and `.shx` are not
read.

```rust
pub(crate) enum Shape {
    Point,
    Polygon,
}

// The records of a Shapefile of one shape type and the named fields of its dBase table, read from memory.
pub(crate) struct Shapefile<'a> { /* the two files' bytes, the shape, each field's offset, width and type */ }

impl<'a> Shapefile<'a> {
    // `fields` match the table's names ignoring ASCII case; each must exist and be of type C or N.
    pub fn open(shp: &'a [u8], dbf: &'a [u8], shape: Shape, fields: &[&str]) -> Result<Shapefile<'a>, String>;
    pub fn len(&self) -> usize;
    pub fn records(&self) -> impl Iterator<Item = Result<Record<'a>, String>> + '_;
}

// One record: its number (1 to len), its fields' values in the order asked, and its shape.
pub(crate) struct Record<'a> {
    pub number: u32,
    // private: the values with padding trimmed, the point or the part starts and point bytes
}

impl Record<'_> {
    // A field's text; None when blank.
    pub fn text(&self, field: usize) -> Option<&str>;
    // An N field's number; None when blank.
    pub fn number(&self, field: usize) -> Option<f64>;
    // A Point record's (lon, lat).
    pub fn point(&self) -> (f64, f64);
    // A Polygon record's polygons in file order: each a run of rings, the first its outer ring, each ring a
    // closed run of (lon, lat).
    pub fn polygons(&self) -> impl Iterator<Item = impl Iterator<Item = impl ExactSizeIterator<Item = (f64, f64)>>> + '_;
}
```

- `open` refuses as today, with the shape type checked against `shape`, and refuses a missing field or one of
  another type.
- `records` refuses as today, and also: a Point record whose content is not 20 bytes; an N value that is not blank
  and does not parse as a number, naming the record and field; text that is not UTF-8, naming the record and field.
- Polygons: the first ring starts a polygon; a later clockwise ring starts the next; a counter-clockwise ring is a
  hole of the polygon before it. A ring of zero area is a hole unless it is first, and `map::clean` drops what is
  degenerate. "A later ring clockwise" is no longer refused.
- `Wkb::polygon` becomes `Wkb::polygons`, taking a record's polygons. The land cover, whose 27,358 records are one
  polygon each, behaves as before; it opens with `Shape::Polygon, &["class"]` and reads `text(0)`.
- Errors stay `String`s, wrapped in `IngestError::Source`.

### The city join

Natural Earth's places enter as two derived columns on `division.point`, filled at ingest, as `country` and the
other ancestors are. They are not a store dataset: nothing draws them.

- `kiln_overture::NE_PLACE = [("ne_min_zoom", Float), ("ne_pop_max", Int)]`. `LogicalSchema::derived` adds them for
  the `division` type, after the ancestors.
- Settings, on `division.point` only: `natural_earth = ["ne_min_zoom", "ne_pop_max"]`, checked as `ancestors` is;
  `IngestSettings::for_profile` keeps only those a profile reads. While one is kept, ingest reads the row's
  `wikidata` whether or not a profile does.
- `natural_earth::Places::load(dir)` reads `ne_10m_populated_places` from its archive into a map from Wikidata id to
  `MIN_ZOOM`, `POP_MAX`, `SCALERANK` and `NAME`. A row without an id is left out (150). Where two rows share an id
  (9 pairs), the lower `SCALERANK` wins, then the lower record number. It is loaded once, before
  `division.point`'s row groups are mapped, when the settings hold a `natural_earth` column.
- The rule, per row: **a `locality` whose `wikidata` equals a place's id gets that place's `MIN_ZOOM` as
  `ne_min_zoom` and, when above 0, its `POP_MAX` as `ne_pop_max`.** Every other row gets nulls. There is no name or
  distance fallback (question 2).
- `attrs::gather_natural_earth`, beside `gather_hierarchy`, fills them; `AttrPath` gains `ne_place: Option<u8>`,
  the index in `NE_PLACE`.
- Reporting: `Counter::NaturalEarthMatched` counts the rows filled. The note `natural_earth places: P of 7,192 ids
  matched; unmatched at scalerank 2 or less: <names>` lists the important ones no row took. Each place carries an
  `AtomicBool` set on its first match.

### The city score and tiers

In both profiles' `places` layer. A matched city's size comes from its metropolitan population, when it shows from
Natural Earth's zoom, and only a city Natural Earth shows by its zoom 5 may be `city_1`:

```toml
feature_min_zoom = "subtype == 'dependency' ? (score >= 15.0 ? 0 : 4) : kind == 'region' && has(code_country[country]) ? 6 : has(ne_min_zoom) ? max(floor(ne_min_zoom) - 2, 0) : kind == 'city_1' && score >= 22.0 ? 1 : kind == 'city_1' && score < 21.0 ? 3 : subtype == 'microhood' ? 14 : place_min_zoom[kind]"

  [layer.let]
  score = "((ne_pop_max ?? 0) > 0 ? log2(ne_pop_max) : (population ?? 0) > 0 ? log2(population) : has(cartography.prominence) ? cartography.prominence / 7.0 + 8.8 : 7.0) + ('region' in capital_of_divisions.subtype ? 0.5 : 0.0)"
  big = "subtype == 'locality' && (has(ne_min_zoom) || class in ['megacity', 'city', 'town'])"
  kind = "capital ? 'capital' : big && score >= 19.5 && (ne_min_zoom ?? 0.0) <= 5.0 ? 'city_1' : big && score >= 17.6 ? 'city_2' : has(ne_min_zoom) ? 'city_3' : street ? null : place_class[subtype == 'locality' ? class : subtype]"
```

- `capital`, `street`, `claim`, the rank, the tables and `label_grid` stay as they are. The rank is still the
  class's band, then `40 - score`, so a matched city's metro score orders it inside its tier.
- **The tile zoom is Natural Earth's zoom less 2, floored.** Calibrated on the captures: Apple's globe (`a15`, our
  tile zoom 1) shows the cities of `MIN_ZOOM` up to 3.0 and a few at 4.0; its continent (`a16`, tile zoom 3) those
  up to 5.1.
- The cap `ne_min_zoom <= 5.0` keeps `city_1` close to `SCALERANK` 3 and better (5.0 is scalerank 3's usual zoom,
  5.1 and 5.6 scalerank 4's): Oakland, Columbus and Turin, metropolitan but 6 in NE, are `city_2`.
- A matched locality is always a city tier, never `town` or `village`: Natural Earth lists it.
- **A city without a Natural Earth row keeps today's rules exactly**: its score, tier and zoom. That is Daly City,
  Latina and Viterbo, and any important city whose Overture row lacks the Wikidata id.

The sample, as these rules give them; the region capital's 0.5 is taken from NE's `FEATURECLA`, Overture's
`capital_of_divisions` decides in the build:

| City | Score | Tier | Tile zoom from |
| --- | --- | --- | --- |
| San Francisco | 21.72 | `city_1` | 0 |
| San Jose | 20.67 | `city_1` | 3 |
| Oakland | 20.53 | `city_2` | 4 |
| Seattle | 21.55 | `city_1` | 2 |
| Miami | 22.41 | `city_1` | 0 |
| Atlanta | 22.60 | `city_1` | 1 |
| Jacksonville | 19.91 | `city_2` | 3 |
| Columbus | 20.78 | `city_2` | 3 |
| Tijuana | 20.57 | `city_1` | 3 |
| San Diego | 21.48 | `city_1` | 2 |
| Rome | 21.67 | `capital` | 0 |
| Milan | 21.99 | `city_1` | 2 |
| Naples | 21.60 | `city_1` | 2 |

- At the continent (tile zoom 3) San Francisco and San Jose are both in the tile and San Francisco is placed first:
  its score is higher, so the 5-pixel collision of "What the pictures showed" now hides San Jose. Miami, Atlanta and
  Seattle are `city_1` from tile zooms 0 to 2; Jacksonville and Columbus `city_2` from 3. San Diego is placed before
  Tijuana.
- In California at zoom 7 (`a17`): San Francisco and San Jose `city_1`; Sacramento `city_1` (21.11, NE 5.0;
  Apple's middle size); Fresno, Stockton, Reno and Modesto `city_2`; Oakland `city_2`; Daly City, Elk Grove,
  Concord and Hayward `city_3` by today's rules.
- Over the whole file: 228 `city_1`, 215 capitals, 1,850 `city_2`, 5,039 `city_3`, 10 without a population (they
  fall back to the Overture score). By tile zoom: 30 at 0, 64 at 1, 171 at 2, 922 at 3, 4,366 at 4, 1,367 at 5,
  171 at 6, 241 at 7 (question 3).

`classes`, `place_order` and `place_min_zoom` do not change. The rows of `plans/step6-polish.md` "Classes and when
they show" for `capital`, `city_1`, `city_2` and `city_3` gain: "a locality with a Natural Earth row: tier by
`log2(POP_MAX)` with `city_1` only at NE zoom 5.0 or less; tile zoom NE's less 2".

### Physical names enter the store

Both polygon files become one dataset with label points, so the bake, the profile engine and `kiln explain` take
them as any polygon dataset with `label = true`; Kiln's own anchor places each name.

- `DataType::NaturalEarth`: `name()` `"natural_earth"`, `theme()` `"natural_earth"`, in `DataType::ALL`;
  `is_overture` is false for it and for `DaylightLandcover`.
- Datasets `natural_earth.polygon` and `natural_earth.polygon.label`.
- Its `TypeSpec` in `kiln_overture`: theme and name `"natural_earth"`, geometry Polygon, no subtypes, classes
  `NATURAL_EARTH_CLASSES`, columns `names.primary` Str, `names.common` StrMap, `scalerank` Int, `min_label` Float.
  `kiln_overture::ancestors` gives it none.
- `NATURAL_EARTH_CLASSES`, the source's `featurecla` in lower case with `/`, space and `-` made `_`, marine first:
  `ocean`, `sea`, `gulf`, `bay`, `strait`, `sound`, `channel`, `fjord`, `inlet`, `lagoon`, `reef`, `river`,
  `generic`, `continent`, `range_mtn`, `foothills`, `desert`, `plateau`, `plain`, `basin`, `lowland`, `tundra`,
  `valley`, `delta`, `wetlands`, `depression`, `gorge`, `pen_cape`, `peninsula`, `isthmus`, `island`,
  `island_group`, `geoarea`, `coast`, `lake`, `dragons_be_here`. Ingest refuses any other.
- Settings:

  ```toml
  # Natural Earth: <the source note>
  [dataset."natural_earth.polygon"]
  label = true                            # ocean, sea, range, continent and island names
  attributes = [
    { path = "names.primary", kind = "string" },
    { path = "names.common", kind = "string_map" },
    { path = "scalerank", kind = "int" },
    { path = "min_label", kind = "float" },
  ]
  ```

- `natural_earth::write(ctx, polygon, label, builder)`, after `write_store` as the land cover's: opens the marine
  then the regions archive; maps records in parallel runs of 256, one polygon chunk and one label chunk each:
  - the class from `featurecla`, refused when unknown, then the dataset's `where`;
  - the id `GersId(u128::from(file) << 32 | u128::from(record.number))`, file 1 marine, 2 regions;
  - `names.primary` from `name` (null when blank: the 11 `generic`); `names.common` from the `name_xx` fields, keys
    the language codes, `name_zh` as `zh-Hans` and `name_zht` as `zh-Hant`, 26 in all; `scalerank`; `min_label`;
  - `Wkb::polygons`, the job's `bbox` (`Wkb::intersects`), `map::clean`, then `map::polygon_feature` with the label
    chunk, which gives the anchor and `area_m2`;
  - one shard `0000-0000` per dataset through `write_plain`.
- `AttrColumn` gains `put_str`, `put_int`, `put_float` and `put_map`, each setting row `i`'s valid bit; `attrs::put`
  becomes `put_str`.
- `IngestPlan::natural_earth: Option<[MappedDataset; 2]>`, the polygon and label datasets. The manifest's `sources`
  gain the archives with their bytes.

### The job

```toml
[ingest]
# Natural Earth: <the source note>
natural_earth = "https://naciscdn.org/naturalearth/5.1.2"
```

- Optional, an http or https base URL; `JobIngest::natural_earth: Option<String>`.
- `run.rs` sets `IngestOptions::natural_earth` to `<kiln home>/natural_earth`.
- Part of the ingest fingerprint while the effective settings hold either use, as the land cover's URL is.
- `world.toml`, `rome.toml` and `rome-region.toml` gain the key with the note.

### The profiles

`floor(x)` joins the expression builtins: the largest integer not above `x`, as an Int, null outside the i64 range,
as `round`.

Both profiles gain the table and the layer, after `region_codes`; `max_zoom` is 6 in `examples/land.toml` and 8 in
`examples/green-menu.toml`:

```toml
# Natural Earth's physical labels, by their feature class.
[tables.physical_class]
ocean = "ocean"
sea = "sea"
gulf = "bay"
bay = "bay"
strait = "bay"
sound = "bay"
channel = "bay"
fjord = "bay"
inlet = "bay"
lagoon = "bay"
continent = "continent"
range_mtn = "range"
foothills = "range"
desert = "desert"
plateau = "landform"
plain = "landform"
basin = "landform"
lowland = "landform"
tundra = "landform"
valley = "landform"
delta = "landform"
wetlands = "landform"
depression = "landform"
gorge = "landform"
pen_cape = "peninsula"
peninsula = "peninsula"
isthmus = "peninsula"
island = "island"
island_group = "island_group"

# Natural Earth: <the source note>
# Oceans, seas and bays, continents, ranges, deserts, landforms, peninsulas and islands; from Natural Earth's zoom
# less 2, smaller scalerank then larger area first.
[[layer]]
name = "physical_names"
from = "natural_earth.polygon.label"
min_zoom = 0
max_zoom = 6
tolerance_px = 0.1
min_size_px = 1.0
labels = true
where = "has(kind) && has(names.primary)"
feature_min_zoom = "max(floor(min_label) - 2, 0)"
class = "kind"
classes = ["continent", "ocean", "sea", "bay", "range", "desert", "landform", "peninsula", "island", "island_group"]
local_name = "squash_spaces(names.primary)"
rank = "scalerank * 100000 + clamp(round(1000.0 * (48.0 - log2(max(area_m2, 1.0)))), 0, 48000)"
label_grid = { size_px = 64, limit = 8 }

  [layer.let]
  kind = "physical_class[class]"
```

- Left out by the table: `generic` (unnamed), `reef`, `river`, `geoarea` (Alaska, Siberia, Normandy: they repeat
  state and region names), `coast`, `lake`, `dragons_be_here`: 100 rows. 1,253 rows remain; by tile zoom 61 at 0,
  68 at 1, 181 at 2, 544 at 3, 296 at 4, 103 at 5.
- No `language`: the features have no country.
- The `places` changes of "The city score and tiers" go into both.

**Rome's seas named once.** `green-menu.toml`'s `water_names` names Overture's seas (`sea`, from 5 today) and bays
and straits (`bay`, from 9); `peak_names` names islands from 11. Natural Earth's layer ends at 8. Overture's `sea`
starts at 9 (`feature_min_zoom` `kind == 'sea' ? 9`, the layer's `min_zoom` from 5 to 7, where lakes start). So at
every zoom only one source names the water and the islands: Natural Earth to 8, Overture from 9. Today no sea name
shows at zooms 5 and 6 in Rome's region (`plans/step6-polish.md` "What the build and bakes showed"), so nothing
shown is lost.

### The style

`examples/look/style.toml` gains a `physical_names` layer. No new colour; outlines as every label's.

| Class | Font | Size | Case, tracking, wrap | Colour | Priority | Padding, repeat |
| --- | --- | --- | --- | --- | --- | --- |
| `continent` | bold | `[[0, 11], [2.4, 12], [2.5, 0]]` | upper, 0.2, 6 em | `label_country` | 99 | 8, 600 |
| `ocean` | italic | `[[0, 11], [5, 12], [8, 11], [8.9, 11], [9, 0]]` | as written, 0.05, 5 em | `label_water`, `halo_water` | 97 | 8, 600 |
| `sea` | italic | `[[0, 9], [3, 10], [6, 12], [8.9, 12], [9, 0]]` | as written, 0.05, 6 em | `label_water`, `halo_water` | 80 | 4, 600 |
| `bay` | italic | `[[0, 9], [6, 10], [8.9, 11], [9, 0]]` | as written, 0.03, 6 em | `label_water`, `halo_water` | 60 | 4, 600 |
| `range` | regular | `[[0, 9], [4, 10], [7, 11], [8.9, 11], [9, 0]]` | upper, 0.3, 12 em | `label_peak` | 66 | 4, 600 |
| `desert` | regular | `[[1.9, 0], [2, 9], [7, 10], [8.9, 10], [9, 0]]` | upper, 0.2, 10 em | `label_peak` | 54 | 4, 600 |
| `landform` | regular | as `desert` | upper, 0.2, 10 em | `label_peak` | 52 | 4, 600 |
| `peninsula` | regular | as `desert` | upper, 0.2, 10 em | `label_peak` | 52 | 4, 600 |
| `island_group` | italic | `[[1.9, 0], [2, 9], [7, 10], [8.9, 10], [9, 0]]` | upper, 0.15, 8 em | `label_peak` | 55 | 4, 600 |
| `island` | italic | `[[2.9, 0], [3, 9], [7, 10], [8.9, 10], [9, 0]]` | upper, 0.1, 8 em | `label_peak` | 35 | 4, 600 |

- Sizes in points by camera zoom, as `plans/step6-polish.md` "How each kind looks"; the tile zoom of each row
  decides which feature of a class is there.
- `repeat` 600 holds across layers (M4), so a Natural Earth name equal to a placed country or city name
  (Greenland, Madagascar, Japan, New Zealand, Hawaii) does not show beside it, and the twin rows ("Canadian
  Shield", "Transantarctic Mountains") and the English "Pacific Ocean" of the North and South parts show once a
  view.
- **Country names leave the globe**: `country` and `country_disputed` sizes start `[[2.4, 0], [2.5, 9], [3, 10],
  …]`, today's from 3 on; continents end at 2.5. Apple's globe names continents and no country.
- **`city_3` shows from 4.5**: `[[4.4, 0], [4.5, 9], [6, 10], [9, 11], [12, 13], [15, 14], [16, 0]]`, padding
  `[[4.5, 16], [6, 12], [9, 4]]`, and its `_disputed` twin the same. Cities Natural Earth shows early arrive at tile
  zooms 3 to 5; unmatched `city_3` still arrive at 6.

In `plans/step6-polish.md` "Priority, which wins across layers": `continent` 99 and `ocean` 97 join the first row;
`sea` 80 and `bay` 60 are today's values; `range` 66 joins the second row, between `town` 70 and `bay` 60;
`island_group` 55, `desert` 54, `landform` 52 and `peninsula` 52 sit just under it; `island` keeps 35.

## Estimates

Estimates, with their basis.

- **Network**: 5,790,270 bytes once per kiln home (measured). Memory at ingest: 61.6 MB of inflated files for a
  moment (measured sizes).
- **World store** (6,446,764,535 bytes): `natural_earth.polygon` from 250,936 source points, about 30 to 60 MB. Basis:
  the land cover stored 125 bytes per source point; these polygons are larger, so more cell cuts per point, up to
  twice. The label dataset, 1,353 rows with 26 names, under 1 MB; the two `division.point` columns, filled on a few
  thousand of 4.71 million rows, under 1 MB.
- **Rome's region store**: the features meeting its box (Tyrrhenian, Adriatic and Mediterranean Seas, APPENNINI,
  Europe) hold about 7,700 points: about 1 MB.
- **World archive** (228,303,484 bytes): about 1 to 3 MB more. Basis: 5,010 `physical_names` candidates over zooms
  0 to 6 (measured from the file, before the 8-per-cell cut) and about 5,000 more city candidates at tile zooms 3 to
  5, at an assumed 100 to 300 bytes Deflated each with names in 19 languages. Rome's archives: under 0.3 MB each.
- **Bake**: label candidates are points; under 2 s more `bake.tasks` for the world (against 77.9 s).
- **Ingest**: the fingerprint changes, so each store re-ingests once: the world about 200 s, Rome's region about 13 s
  (their last runs). Natural Earth's own part, inflating and mapping, under 2 s.
- **Mosaic**: more candidates at continental zooms; placing, today 0.1 to 1.3 ms a pass, about 0.1 to 0.3 ms more.

## The source note

Every committed file that names the source carries this line as a comment, where the file allows comments:

```
# Natural Earth 5.1.2, public domain (https://www.naturalearthdata.com/about/terms-of-use/)
```

The files: the three jobs, the two profiles, `crates/settings/defaults/ingest.toml` (at both entries), the
`TypeSpec` in `kiln_overture` and `crates/ingest/src/natural_earth.rs` (as `//`). The style names no source.

## Shared names

Fixed here so pieces can be built side by side.

| Name | Is |
| --- | --- |
| `DataType::NaturalEarth` | `name()` and `theme()` `"natural_earth"`; in `DataType::ALL`; `is_overture` false |
| Datasets | `natural_earth.polygon`, `natural_earth.polygon.label` |
| `kiln_overture::NATURAL_EARTH_CLASSES` | The 36 names of "Physical names enter the store", in that order |
| `kiln_overture::NE_PLACE` | `[("ne_min_zoom", Float), ("ne_pop_max", Int)]`, derived on `division` |
| Settings | `[dataset."natural_earth.polygon"]` as written; on `division.point` `natural_earth = ["ne_min_zoom", "ne_pop_max"]`; `DatasetSettings::natural_earth: Vec<String>` |
| Job key | `[ingest] natural_earth`, `JobIngest::natural_earth: Option<String>`, `https://naciscdn.org/naturalearth/5.1.2` |
| `IngestOptions::natural_earth: PathBuf` | `<kiln home>/natural_earth` |
| Files | `ne_10m_populated_places.zip` under `10m/cultural/`; `ne_10m_geography_marine_polys.zip`, `ne_10m_geography_regions_polys.zip` under `10m/physical/` |
| `crates/ingest/src/zip.rs` | `member` |
| `crates/ingest/src/shapefile.rs` | `Shapefile`, `Shape`, `Record` ("The Shapefile reader") |
| `crates/ingest/src/natural_earth.rs` | `fetch_natural_earth`, `Places`, `write` |
| `remote::fetch_held` | The shared fetch of "The files and the fetch" |
| `kiln_ingest::fetch_natural_earth(base: &str, dir: &Path, run: &mut Run) -> Result<()>` | Fetches the files not yet held |
| `IngestError::Source { key: &'static str, at: String, message: String }` | Replaces `IngestError::Landcover` |
| `IngestPlan::natural_earth: Option<[MappedDataset; 2]>` | Polygon and label datasets |
| `Wkb::polygons` | Replaces `Wkb::polygon`; a record's polygons |
| `AttrColumn::put_str`, `put_int`, `put_float`, `put_map`; `AttrPath::ne_place` | Value writers; the derived column's index |
| `Counter::NaturalEarthMatched` | Division rows given Natural Earth values |
| Shards | `0000-0000` for both datasets |
| Expression | `floor(x)` |
| Profile | Layer `physical_names`; table `physical_class`; classes `continent`, `ocean`, `sea`, `bay`, `range`, `desert`, `landform`, `peninsula`, `island`, `island_group`; `places` lets `score`, `big`, `kind` as written |
| Style | Layer `physical_names` with those ten classes; no new colour |

## Pieces

Rules for every Build agent, as in `plans/step6.md` "Pieces": code only; a comment one line at an API boundary, plus
the source note; no tests and no docs; format only your own files; never commit or push; build to "Shared names", a
name that does not fit going back to the main session; leave `cargo +1.100.0 clippy --workspace --all-targets -- -D
warnings` clean.

| Piece | Owns | Model | Wave |
| --- | --- | --- | --- |
| K Kiln | `crates/core`, `crates/overture`, `crates/settings`, `crates/ingest` (and its `Cargo.toml`, `Cargo.lock`), `crates/expr`, `crates/cli` | Opus | 1, after question 1 |
| S Style | `examples/look/style.toml` | Sonnet | 1 |
| E Examples | `examples/land.toml`, `examples/green-menu.toml`, `examples/world.toml`, `examples/rome.toml`, `examples/rome-region.toml` | Sonnet | 2 |
| V Bakes | On `playbox`: the ingests and bakes | Sonnet | 3 |

- K and S share no file. E needs K: `green_menu_examples_pass` compiles the new layer, the derived columns and
  `floor` against the default settings.
- Other plans hold the same files. S edits `examples/look/style.toml`, so it never runs beside
  `plans/step6-light.md`'s L1 or `plans/step6-polish.md`'s Q. K edits `crates/settings/defaults/ingest.toml`, which
  Q's K3 also edits. E edits `examples/green-menu.toml`, which Q also edits. No piece here touches Mosaic's code. The
  main session starts a piece only when no other agent holds its files, and commits between waves.
- **K**: the readers, the fetch, `DataType::NaturalEarth`, the `TypeSpec`, `NE_PLACE`, the settings key and entries,
  the join, the writer, the job key, `run::execute`, the fingerprint, `IngestError::Source`, `floor`.
- **S**: "The style", every row and the `country` and `city_3` changes.
- **E**: "The job" keys, "The profiles" and "The city score and tiers" in both profiles, `water_names`' sea zoom,
  with the source note.
- **V**: copies the tree to `~/Projects/.worktrees/map-baker/step6` on `playbox`, builds with `cargo +1.100.0 build
  --release`, and runs "Verification" 2.

## Verification

Kept to this, run once all code has stopped changing, with failures fixed in one pass. After each piece only
`cargo check --workspace` and the clippy line run.

1. **Mac.** `cargo +1.100.0 fmt --all --check`; clippy with `-D warnings` on the workspace; `cargo +1.100.0 test
   --workspace`. `Cargo.lock` gains only `flate2` under `kiln_ingest`. No wasm, iOS or Android build: no Mosaic or
   SDK code changes.
2. **Server.** Piece V, the only agent on `playbox`. `kiln run examples/world.toml`, then `rome-region.toml`, then
   `rome.toml`, one at a time with `check_seams` on; every tile and seam check passes. For each:
   - the Natural Earth note (fetched, held, bytes) and the matched note: places matched of 7,192, and the names of
     those at scalerank 2 or less left unmatched; `NaturalEarthMatched`;
   - the `natural_earth.polygon` and `.label` dataset reports (features, points, shard bytes) and the store bytes
     against 6,446,764,535 and 530,996,287;
   - archive bytes against 228,303,484, 138,324,628 and 23,090,685; `bake.tasks` against 77.9 s for the world;
   - `places` candidates per zoom against 108, 188, 468, 979, 2,737, 6,419, 15,462, and `physical_names`'.
   The archives go to the Mac's `tools/viewer/tiles/`.
3. **`mosaic shot`**, 1440 by 900 at scale 2, `--languages en`, by day and with `--light 0`, into the scratchpad
   under `step6/names/`. The main session looks at each beside its capture:

| View | `--at` | Archive | Against | Looked for |
| --- | --- | --- | --- | --- |
| Globe | `-112,38,1.5` | world | `a15`, `a01` | NORTH AMERICA; "Pacific Ocean", Arctic Ocean, Beaufort Sea, Hudson Bay, Gulf of Mexico; ROCKY MOUNTAINS; about a dozen cities with San Francisco among them; no country names |
| Continental | `-105,40,3.5` | world | `a16`, `a03` | San Francisco, Seattle, San Diego and Miami shown; San Jose and Tijuana not over them; Jacksonville, Columbus and Oklahoma City no larger than Atlanta or Miami; ranges and gulfs named; no name twice |
| California | `-121,38.3,6.5` | world | `a17`, `a05` | San Francisco and San Jose largest; Sacramento, Fresno, Stockton and Reno next; Oakland not largest; the ocean name small |
| Europe | `12,44,4` | world | `a16` (the band) | Milan and Naples before Turin and Florence; ALPS and the Apennines (English "Appennino Ligure", the source's error); Tyrrhenian, Adriatic and Ligurian Seas |
| Lazio | `12.6,41.9,8.5` | rome-region | `a17` | Rome and Civitavecchia shown; no sea or island named twice; towns as before |

Then one Review returns an ordered list of issues and proposed tests. This plan's candidates: `zip::member` on a
stored and a Deflated member and a CRC mismatch, since every Natural Earth read depends on it; the reader on a
polygon record of two outer rings and a hole, the one shape the land cover never had.

## Questions for MOY

Question 1 is asked before wave 1. Questions 2 and 3 are asked with the numbers and pictures of "Verification";
the build carries the first column of each until then.

1. **How Kiln fetches Natural Earth.** MOY was told about 4 MB. **Not asked: the main session chose the ZIP
   archives on 29 November 2026.** MOY allowed a download of a few MB and has said "I never decide on
   implementation"; the unzipped files would be 61.9 MB, ten times what was allowed. It is told at the sign-off.
   The downloaded archives are kept in `work/step6/ne/data/`, not the scratchpad.

   | | The ZIP archives, Natural Earth's own CDN, path `5.1.2` (proposed) | The unzipped files from the GitHub tag `v5.1.2` |
   | --- | --- | --- |
   | Efficiency | 5,790,270 bytes fetched and held; 61.6 MB inflated in memory during ingest | 61,914,920 bytes fetched and held |
   | Performance | Inflating 62 MB: well under a second (estimate) | No inflating; a fetch ten times the size, once |
   | Accuracy | Natural Earth 5.1.2, pinned by the version in the path | Natural Earth 5.1.2, pinned by the tag; the same file sizes |
   | Elegance | A ZIP reader of about 80 lines of our own on `flate2`, already in the workspace; no new package | No reader to write |

2. **Cities Natural Earth lists whose Overture row has no matching Wikidata id.** From Natural Earth's side every
   place of scalerank 3 or less has an id. Overture has ids on 80% of cities and 79% of towns
   (`plans/step6-polish.md` "What the data offers"); how many important places miss is measured by V's note.

   | | Today's score for them (built) | Also match by name within 25 km |
   | --- | --- | --- |
   | Efficiency | Nothing | A first pass over `division.point`'s cached `wikidata` to know which places are taken (an estimated 50 MB of ids in memory) |
   | Performance | Nothing | An estimated 5 to 20 s more world ingest |
   | Accuracy | Such a city ranks by its city-limit population, as today | It ranks as Natural Earth says; a wrong match is possible between same-named places within 25 km |
   | Elegance | One lookup by id | A second pass, a name rule (case, accents, "St."), a distance |

3. **Natural Earth's zoom for every matched city, or only the larger ones.** Natural Earth brings 4,366 places to
   tile zoom 4 and 1,367 to 5 that today wait for 6 (most of them `city_3`, small towns, and outposts such as
   Fairbanks and Nome).

   | | Every matched city from NE's zoom (built) | Only `city_1`, `city_2` and capitals from NE's zoom; `city_3` from 6 as today |
   | --- | --- | --- |
   | Efficiency | Up to about 5,700 more candidates in tiles 4 and 5, before the 16-per-cell cut; about 1 MB of the archive estimate | Nothing more |
   | Performance | About 0.1 to 0.3 ms more placing at continental zooms (estimate) | Nothing more |
   | Accuracy | Small places show at the continent, as on `a16` (Fairbanks, Juneau) | They wait for zoom 6 |
   | Elegance | One rule | One more condition in `feature_min_zoom`; `city_3`'s style stays as today |

## Chosen here

- **The join at ingest, as derived columns.** The profile's tables are written in the profile; 7,000 rows of
  generated table there would be data in config. A store dataset could not be joined in a profile. Derived columns
  are what `ancestors` already are, and `kiln explain` shows them.
- **Wikidata id only, localities only.** Exact and deterministic; 98% of Natural Earth's places carry one. A shared
  id keeps the lower scalerank.
- **Two columns, not more.** `MIN_ZOOM` says when, `POP_MAX` how big; the cap at zoom 5.0 does nearly what
  `SCALERANK` 3 would, so `SCALERANK` and `LABELRANK` stay out of the store.
- **Metro population sizes a matched city; city-limit population stays for the rest.** It puts every sample city in
  the order the captures show; both scores share one scale, so the rank stays one order.
- **Zoom less 2**, calibrated on `a15` and `a16`, for cities and physical names alike.
- **One dataset for both polygon files, polygons stored**, through the existing `label = true` path and Kiln's own
  anchor. The polygons cost an estimated 30 to 60 MB of a 6.4 GB store and no tile bytes.
- **Classes from `featurecla` as the source spells them, chosen in the profile.** The store stays true to the source;
  the ten label classes and the 100 rows left out are the profile's choice.
- **`names.primary` is Natural Earth's `name`, `names.common` its Wikidata labels.** In English both Pacific parts
  read "Pacific Ocean", the Apennines "Appennino Ligure" and the Gulf of America "Gulf of Mexico", as the source has
  them; the local name of an ocean keeps "North Pacific Ocean".
- **Rome's seas: Natural Earth to 8, Overture from 9**, so no zoom names the same water twice.
- **Country names start at 2.5 and continents end there**, as on Apple's globe.
- **`city_3` from camera zoom 4.5**, so cities Natural Earth shows early are drawn where their tiles carry them.
- **No new colour**: continents take the country colour, ranges, landforms and islands the peak colour, water the
  water colour, as Apple's.
- **`floor` as a builtin** rather than `round(x - 2.5)`, which gives the same values on this data but reads wrongly.
- **All three files fetched together**, 5.8 MB, when either use is held.
- **One fetch for both sources** (`remote::fetch_held`) and one error (`IngestError::Source`), so the land cover and
  Natural Earth share the code instead of copying it.
- **Polygons of several outer rings in the reader**, which these files need; the land cover reads the same.
- **The populated places' `.shp` point is not used**: the join is by id.

## What piece K showed

Built on 29 November 2026. Format, clippy on the workspace and 40 tests pass; `Cargo.lock` gained one line.

- Against the real archives (a temporary test, removed): each ZIP member inflates byte-identical to the unzipped
  copy; 7,342 places, 7,192 with an id, 7,183 distinct; marine 306 records, 827 rings, 481 holes; regions 1,047
  records, 2,475 rings, 39 holes; every `featurecla` maps. 1,144 truncated archives are refused and 6,000 mutated
  files cause no panic.
- **Differing from "Shared names", accepted by the main session:**
  - `IngestError::Source(String)` already existed; it is renamed `IngestError::Data(String)` and the new
    `Source { key, at, message }` displays `[ingest] {key}: {at}: {message}`.
  - `IngestPlan::natural_earth` is `Option<(MappedDataset, Option<MappedDataset>)>`: a profile may read the polygons
    without their labels.
  - The places note counts distinct ids (7,183 for the world) and, for a job with a box, only places inside it.
  - `fetch_held` keeps the `<name>.<pid>.part` name of the follow-up pass.
  - `label = true` is refused only for `daylight_landcover`.
- Stages `ingest.natural_earth.fetch`, `.places` and `ingest.natural_earth`; counter `natural_earth.matched`.

## What the first bakes showed

Pieces S, E and V are in. On 29 November 2026 the world and both Rome jobs ran on the server, every tile and seam
check passing. Pictures: `work/step6/names/` (five views and three comparisons with Apple's captures).

- **Fetched**: 3 archives, 5,790,270 bytes; nothing from Overture (cache).
- **Join**: 6,592 of 7,183 ids matched, 6,738 rows filled. Unmatched at scalerank 2 or less: Santiago, Lima,
  Monterrey, Kinshasa, Auckland, Guadalajara, Brasília, Perth. Question 2 stands, with these numbers.
- **Costs against the estimates**: world store 6,613,548,930 bytes, 166.8 MB more (estimate 30 to 60 MB):
  `natural_earth.polygon` holds 3,401,658 points for 250,936 read, 164,145,440 bytes. World archive 217,582,899
  bytes, 1.66 MB more (estimate 1 to 3). World `bake.tasks` 73.6 s against 57.3 s (estimate under 2 s more).
  Rome's region store 23.0 MB more; its archives under 6 KB more each.
- **Candidates, world, zooms 0 to 6**: `places` 100, 203, 449, 1,679, 5,433, 10,451, 17,740 (were 92, 179, 445,
  1,685, 2,737, 6,419, 15,462); `physical_names` 54, 127, 303, 841, 1,150, 1,253, 1,253. No other label layer
  changed.
- **Seen**: the globe names NORTH AMERICA, Pacific Ocean, Arctic Ocean, Baffin Bay and Labrador Sea, with San
  Francisco among five cities and no country name. At the continent San Francisco, Seattle and San Diego show and
  San Jose and Tijuana do not; Jacksonville and Columbus are small. In California San Francisco and San Jose lead,
  Sacramento, Stockton, Modesto, Fresno and Reno follow.
- **Wrong or worse than Apple's**:
  1. Europe at zoom 4: Rome, Madrid, Vienna, Prague, Brussels, Warsaw and Budapest are hidden. Each is a candidate
     in its tile; the country's own name, placed first, covers it. Not caused by Natural Earth: no earlier picture
     looked at Europe.
  2. Monaco, San Marino, Andorra, Jersey and Malta are named as large as Italy and from the same zoom.
  3. ALPS, the Apennines, the Adriatic, Ligurian and Mediterranean Seas, Hudson Bay, Beaufort Sea and ROCKY
     MOUNTAINS do not show where they should: country names and cities take their places.
  4. The continent is busier than Apple's: the small cities Natural Earth brings to tile zoom 4 (Saskatoon, Regina,
     Boise, Mexicali, Heroica Nogales, Laredo). This is question 3, now with a picture.
  5. The store and bake costs above.

## The fix round

Built after the first bakes, by the main session's order. Shared names are below each item.

- **F1, Mosaic: a label without an icon may sit one block above or below its point.** Today it has one place,
  centred. When that place is taken it tries its own box moved down by its height plus its padding, then up by the
  same, under the rules the three sides of a label with an icon already follow (`plans/step6-polish.md` "What the
  pictures showed, and piece M5"): a place that leaves the screen or covers a later offer's icon is tried last, and a
  held place is kept while it is free. Every label without an icon follows it; no style entry. `Side` gains
  `Centre`, `Above`; `Below` is shared.
- **F2, style: a capital is placed before its country.** `capital` and `capital_disputed` take a priority just
  above `country`, below `continent`. With F1 the country's name then moves off its capital.
- **F3, profiles: small countries wait.** In both profiles' `places`: a country whose population is known shows
  from zoom 0 at score 20 or more (a million people), from 4 at 18 or more (Luxembourg at 3 covered Paris), else from 6 (Monaco, San Marino,
  Andorra, Liechtenstein); a country with a prominence and no population follows the same rule on its prominence score (the Vatican, which covered Rome); a country with neither keeps zoom 0 (Overture gives none for Greece, Algeria,
  Bulgaria, Mongolia and about 40 more, so the population cannot hide a country). A dependency shows from 0 at score
  20 or more, else from 4 (was 15: Jersey no longer shows on the continent). Greenland, a dependency of 56,000, is
  named on the globe by `physical_names`.
  A capital of score under 17 (130,000 people: Monaco, Vaduz, San Marino) shows from 5.
- **F4, Kiln: `natural_earth.polygon` is not written when no layer reads it.** The label points are made from the
  polygons at ingest and need no stored polygon. `IngestPlan::natural_earth` becomes
  `Option<(Option<MappedDataset>, Option<MappedDataset>)>`, the polygon then the label dataset, at least one held.
- **F5, Kiln: where the bake's 16 s went**, read from the two world reports' phases; fixed when the cause costs
  none of the four trade-offs, else brought back with numbers.

## What the fix round showed

On 29 November 2026. Format, clippy on the workspace and the wasm target, and 40 tests pass. The three jobs were
baked again, every check passing; pictures in `work/step6/names/final/`.

- **F1 is in, changed in the build.** A label without an icon tries centred, below, above. Each place carries the
  priority of the most important later icon it covers; places are tried from the least important covered icon to
  the most, a place off the screen last, the held place first. That replaces M5's yes or no for labels with an icon
  too (`Grid::first_after`). Placing time is flat (0.2 to 0.5 ms in the ten views).
- **F2 is not in.** Capitals placed before countries cost GERMANY, POLAND, CZECHIA and BELGIUM at Europe zoom 4 and
  18 country names at zoom 2.6. `country` stays 100 and `capital` 95.
- **F3 is in**, with the Vatican's clause, the middle tier at 4 and small capitals at 5.
- **F4 is in**: the world store is 6,449,402,531 bytes, 2.6 MB over the store before Natural Earth; Rome's region
  389,779,794. It is the settings flag `label_only`, set by `for_profile` when no layer reads a dataset that is not
  Overture's; it can be written by hand and is refused on Overture's types. The polygons are still shaped at ingest
  (0.3 s) and dropped.
- **F5: the 16 s was the server's heat, not the work.** Baked alone after five idle minutes the world takes 49.0 s
  of `bake.tasks`, 326.9 CPU seconds; the 57.3 s "before" and the 72 to 75 s "after" ran straight after other runs.
  One real cost was found and removed: the Natural Earth branches of `places` tested a per-row column for every
  subtype, so the bake could not skip runs by subtype (`class_runs` 0); they are guarded by `subtype == 'locality'`
  (`class_runs` 2,043,615 again).
- **Archives**: world 217,554,205 bytes (1.6 MB over the 215,918,753 before Natural Earth), `rome-region`
  138,522,141, `rome` 23,204,067.
- **Seen**: Europe at zoom 4 shows every large country's name with London, Paris, Madrid, Rome, Lisbon, Berlin,
  Belgrade, Bucharest, Kyiv and Athens, ALPS, MASSIF CENTRAL, BALKANS, and the Adriatic, Tyrrhenian and Ionian Seas.
  The globe at 1.5 shows NORTH AMERICA, the Pacific, Arctic and Atlantic Oceans, the Gulf of Alaska, the Gulf of
  Mexico, the Caribbean Sea and five cities.
- **Still wrong**: at Europe zoom 4 Vienna, Prague, Warsaw, Brussels, Amsterdam and Bern do not show: every place of
  their country's name covers them, or neighbours' names take their sides. They show at zoom 5. At zoom 2.6 the
  country names of Europe hide London, Paris and Rome. ROCKY MOUNTAINS shows in no view. "ABU MUSA" shows as a
  country beside Iran. In Rome at zoom 12 AURELIO, moved up, sits on VATICAN CITY's line. Budapest and Bratislava
  are not in the zoom 3 tiles a camera at zoom 4 reads.
- **Questions 2 and 3 are still MOY's**, now with pictures: `final/cont.jpg` is "every matched city".
