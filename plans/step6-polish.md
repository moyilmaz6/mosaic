# Step 6 polish, part 1: labels and hierarchy

The plan for the first part of the polish of `plans/step6.md` "Settled with MOY" item 7: which labels the map
shows, how they are ranked, and how they look, from the globe to the street. Land colour, land cover, lakes, rivers
and roads in the world profile, relief, building light, pin collision and motorway joins are other parts and are
not designed here.

This file decides nothing. `plans/mosaic.md`, `plans/tessera.md`, `plans/look.md`, `plans/sdk.md` and `AGENTS.md`
decide; where this file differs, they win. "For the sign-off" lists what MOY signs before they change.

## Settled with MOY

On 28 November 2026:

1. **The bar is Apple's polish.** MOY: "I don't want this to look less than what Apple Maps look like."
2. **Hierarchy first.** Told that the renderer draws about as well as Apple's and that the largest gap is which
   labels show and how they are ranked and sized, MOY: "Well, hierarchy does matter of course! Let's make it as
   good as it gets".

Points of interest need a download MOY has not approved. They are their own piece ("Points of interest"), built
only after question 1.

## Facts

Gathered on 28 November 2026 at `81e6c10`, read-only. Line numbers are at that commit. Overture release
2026-11-18.0, the release both jobs name.

### Apple's label system

From the light captures `a15` to `a21` and the dark captures `a03`, `a05` and `a07`, in the scratchpad under
`step6/look/apple/`. Sizes are read off the pictures in points.

| Band | Capture | Kinds shown | Look | On screen |
| --- | --- | --- | --- | --- |
| Globe, zoom 1 to 2.5 | `a15` | A continent; oceans and seas; two ranges; the 11 largest cities. No country, no state | Continent: magenta, spaced capitals, 11. Oceans: blue-grey italic, 11, two or three lines; seas the same, 9. Ranges: grey-brown spaced capitals along a curve. Cities: near-black, 10, medium weight, a 4-point dot | 11 cities, 1 continent, 8 water names, 2 ranges |
| Continental, 3 to 4.5 | `a16`, `a03` | Countries; two-letter state and province codes; cities in two sizes; named peaks; ranges and undersea features; oceans and gulfs | Countries: magenta spaced capitals, 9. Codes: purple-grey capitals, 8. Large cities bold 12 (Chicago, Los Angeles, San Francisco, Dallas); the rest 10. Peaks: a brown round icon and the name. Undersea features: pale blue spaced capitals | 45 cities, 50 codes, 6 countries, 6 ranges and undersea names |
| Regional, 6 to 8 | `a17`, `a05` | State names; cities in three sizes, every one with a dot; ranges and valleys; parks, forests and reservations; peaks; capes | State: magenta spaced capitals, 9. Cities: 15 bold (San Francisco, San Jose), 12 semibold (Sacramento, Stockton, Fresno, Reno), 10 regular (Elk Grove, Concord, Hayward). Ranges: very wide letter-spacing along the range. National parks: a green icon and green text. Forests and reservations: spaced capitals, green or purple. Capes: grey italic, 9 | 50 places, 1 state, 3 ranges, 6 parks, 4 peaks |
| City, 11 to 13 | `a18` | The city without a dot; neighbouring towns; districts; main street names; route shields; landmarks; points of interest; water and islands | City 22 bold; towns 16 bold, small ones 11 bold. Districts: grey spaced capitals, 8. Streets: grey spaced capitals along the road, 8. Landmarks: a round picture badge and a capitals name under it. Points of interest: a round coloured icon and coloured text (parks green, universities brown, hospitals red, transit blue). Water: blue italic; islands dark italic | 10 places, 8 districts, 15 streets, 20 points of interest, 10 water and island names |
| Street, 15 to 16 | `a19` | Districts; streets; landmarks; points of interest of every kind | Districts: dark grey spaced capitals, 11. Streets: capitals, 8. Landmarks: 24-point picture badges, name under. Points of interest: 14-point coloured circle with a white glyph, a bold name in the circle's colour, 10, right of the icon | 6 districts, 15 streets, 45 points of interest, 6 of them landmarks |
| Tilted, 17 and closer | `a20`, `a21` | Points of interest, dense; minor ones as small coloured dots with no text | Names wrap to two lines | 35 points of interest |

- At night (`a03`, `a05`, `a07`) the system is the same. Cities are white, countries pink-lilac, codes grey,
  ranges beige, districts light grey, and a point of interest's text takes a light tint of its icon's colour.
- Hierarchy comes from five things together: size, weight, colour, case with letter-spacing, and the dot. A big
  city is bigger and bolder; an area (country, state, district, range) is spaced capitals; water is italic; a
  thing you can visit has an icon and a colour by kind.
- Apple never shows fountains, dog areas or ponds before the street zooms, and never two names for one place.

### Ours today

| Band | What shows | Why |
| --- | --- | --- |
| 0 to 3 | Countries only | Cities and capitals start at tile zoom 4 (`examples/land.toml:37-39`); the tile zoom is `floor(zoom + log2(cos lat))` (`crates/mosaic/src/camera.rs:285-287`), so at 38°N cities appear from camera zoom 4.34 |
| 4 to 6 | Countries; every city the same bold 11 to 13 with the same 12-point dot; no states; San Francisco missing | Below |
| 7 to 9, Rome | Towns, the capital star, shields; small lakes and reservoirs named everywhere | Below |
| 10 to 12, Rome | Fountains in blue italic, parks including dog areas, districts | Below |
| 13 to 15, Rome | Piazzas everywhere, few street names, no landmark names, no points of interest | Below |

- A label's size, colour, weight and icon depend only on its class and the zoom (`crates/mosaic/src/style.rs:111-121`,
  `crates/mosaic/src/labels/mod.rs:719`). Rank orders candidates; it never sizes them.
- Text has no upper case, no letter-spacing and a fixed wrap width of 8 em (`crates/mosaic/src/text/shape.rs:17`,
  `:206-209`); "Colorado Springs" wraps to two lines.
- An icon is always drawn at its image's size (`crates/mosaic/src/labels/mod.rs:880-916`).
- `repeat` holds within one layer only (`crates/mosaic/src/labels/mod.rs:720-721`), so one name can show twice
  from two layers.
- Kiln keeps at most 8 candidates per 64-pixel cell of a tile, in rank order (`crates/bake/src/labels.rs:136-140`,
  `:206-229`; every label layer's `label_grid`).

### The audit's findings and their causes

Each one checked against the code, the stores and the archives; probe output is in the scratchpad under
`step6/labels/`.

| Finding | Cause |
| --- | --- |
| Fountains in blue italic everywhere | Overture has them as named water polygons: 58 of subtype `water` (median 76 m²) and 10 of `reservoir`/`basin` in the city box. `examples/green-menu.toml:367` makes them `water` and `reservoir`; `water_names` (`:350-364`) has no `feature_min_zoom` and no area floor. `examples/look/style.toml:802` gives `water` the size `[[12, 10.0], ...]`, held below zoom 12 (`plans/look.md`: stops hold beyond the ends), so they show from the layer's zoom 7 |
| "Area Cani" (dog areas) at zoom 11 | They are `land_use` `park`/`dog_park`: 25 named in the city box, 21 of them "Area Cani". `examples/green-menu.toml:404` makes every `park` subtype a `park`; `park_names` (`:387-401`) has no `feature_min_zoom`; `examples/look/style.toml:848` holds 10 points below zoom 12, so they show from the layer's zoom 10. Lakes have priority 45 against parks' 25 (`:786`, `:852`), so a pond, "Lago del Giglio", takes the middle of Villa Doria Pamphili and its name never shows, leaving room for "Area Cani" |
| Tiny reservoirs named at zoom 8.5 | 32 named reservoirs in the region box, 28 under 10,000 m². `water_names` starts at 7 with no area floor; area only orders them (`examples/green-menu.toml:363`). `examples/look/style.toml:792` holds 10 points below zoom 9, and lakes (`:782`) start at 7 |
| A flood of piazzas | Overture's `microhood` points become `neighbourhood` (`examples/green-menu.toml:123`, from zoom 13 at `:133`). The city box has 425 microhoods: 372 have street names (288 start with "Piazza"), 317 of those have no wikidata. Tile 14/8759/6088 holds 69 `places` candidates, 68 `neighbourhood`, 62 with Piazza, Largo or Via names. `neighbourhood` has priority 30 (`examples/look/style.toml:671`), above every street name |
| Few street names | Not the data: 90.5% of residential roads in the city box are named. Street names have the lowest priorities, 5 to 22 (`examples/look/style.toml:946-1062`), so piazzas, fountains and parks are placed first and fill the centre. Residential names start at 14 (`:979`) |
| No district names | Macrohoods (`district`, 72 in the city box: Ostiense, Parioli) do show from 10. The names people use, Trastevere, Prati and Testaccio, are `neighborhood`; Monti, Esquilino and Pigneto are `microhood`. Both become `neighbourhood` at 13 and drown among the piazzas. No hood has a prominence; 31 of 93 neighborhoods have a population |
| Only countries until zoom 5 | Cities and capitals start at tile zoom 4 (`examples/land.toml:37-39`), reached at camera zoom 4.34 at 38°N (`crates/mosaic/src/camera.rs:285-287`) |
| Every city dot the same size | One `city` class (`examples/land.toml:26-27`; Overture 2026-11-18.0 has no `megacity`), one size and one dot (`examples/look/style.toml:624-633`), and nothing in Mosaic sizes by rank |
| San Francisco missing at 6 to 7, Daly City shown | The rank is prominence first (`examples/land.toml:98`). Overture gives San Francisco (874k people) prominence 71, Oakland (433k) 81, San Jose 84, Sacramento 86. At zoom 4 its 64-pixel cell is full with 8 better-ranked cities and Kiln cuts it. At zooms 5 and 6 it is in the tile, but Oakland is placed first; their dots are 19.5 points apart at zoom 7 and each dot's box grows by `padding` 4 (`examples/look/style.toml:631`), needing 20. Daly City is farther away and fits. With padding 0 San Francisco shows (drawn: `step6/labels/pad0.png`) |
| No state or region names | Regions have no prominence (0 of 3,931), so their rank, 10.1 million, sorts after every locality (`examples/land.toml:98`) and Kiln's cut of 8 per cell drops them wherever cities are dense; California is the 39th of 39 candidates in its zoom 6 tile. In Mosaic regions have priority 70 against cities' 80 (`examples/look/style.toml:620`, `:630`), so cities take the space first |
| Colosseum, Pantheon, Vittoriano unnamed | The data has them: buildings "Colosseo", "Pantheon", "Altare della Patria", "Basilica di San Pietro" (4,552 named buildings of 167,320 in the city box; no wikidata column on buildings). Building names are not in the store: `crates/settings/defaults/ingest.toml:51-75` has no `label = true`, and `rome-region`'s building attributes are only heights and flags. No profile layer reads them |
| No points of interest | Overture's `places` is in no store and no profile, as `plans/step4.md` "Settled with MOY" item 2 left it |

### What the data offers

| Attribute | Coverage in `division` (4.71 million points) |
| --- | --- |
| `population` | Countries 80%, regions 31%, cities 86%, towns 44%, villages 21%, macrohoods 7.8%, neighborhoods 4.3%, microhoods 2.9% |
| `cartography.prominence` | Localities only, every one; none on countries, regions, counties or hoods. It tracks `log2(population)` (r = 0.91 for cities) but is noisy: prominence 71 spans 13 thousand to 3.9 million people |
| `cartography.min_zoom`, `max_zoom`, `sort_key` | Null on every row |
| `capital_of_divisions.subtype` | On 0.9% to 53% of localities by class: `country` 199, `region` 3,736, `county` 23,984, `dependency` 48 |
| `wikidata` | Countries 97%, regions 99.6%, cities 80%, towns 79%, macrohoods 27.5%, neighborhoods 13.6%, microhoods 5.8% |
| `region` | ISO 3166-2, `US-CA`; letters for the United States, Canada, Australia, Brazil and Mexico, digits for many others (`IT-62`) |

- Neither store holds `region` or `wikidata` for `division.point`: ingest kept only what the profiles read.
- `area_m2` is on every `<type>.polygon.label` row: water, land use, land.
- Buildings: names in the source, no wikidata. Named buildings of at least 3,000 m² in the city box: 465; of at
  least 10,000 m²: 64.
- Seas, oceans and ranges for the world: `world-land` holds only the three `division` datasets. In Overture, ocean
  rows carry no names at all (0 named of an estimated 22,000); named seas are about 140, bays about 63,000, straits
  about 3,600, mountain ranges about 1,100 (estimates from 4 of 32 water files and 4 of 64 land files). Their row
  groups cannot be skipped by class, so a world ingest of them reads an estimated 26 GB of water and 28 GB of land,
  nearly all geometry. Undersea features have no names in Overture. Continents are not in Overture.
- `rome-region` already holds `water.point` (seas, bays, straits, capes), `land.point` (peaks) and the label points
  of water, land use and land.

## The label system we build

Driven by the profile (which kinds exist from which zoom, and their rank) and the style (how each looks, how dense,
which wins). Every value below is a starting value, judged against the captures.

### Classes and when they show

`examples/land.toml` and `examples/green-menu.toml` carry the same `places` and `region_codes` layers. The
`min` column is the tile zoom a candidate first appears (`feature_min_zoom`); the style's size stops set the
camera zooms it shows at.

| Class | Layer | From | Min | Rank inside the class |
| --- | --- | --- | --- | --- |
| `country` | `places` | `country`, `dependency` | 0 | Score; a dependency after every country |
| `capital` | `places` | A locality that is a country's capital | 2 | Score |
| `city_1` | `places` | A `city` or `town` locality with score at least 19.5 (about 740,000 people) | 2 at score 21 and up (2.1 million), else 3 | Score |
| `region_code` | `region_codes` | A region of the United States, Canada, Australia, Brazil or Mexico; the code after the `-` of `region` | 3, to 5 | Score |
| `region` | `places` | Every region | 5; 6 in the five code countries | Score |
| `city_2` | `places` | A `city` or `town` locality with score at least 17.6 (about 200,000 people) | 4 | Score |
| `city_3` | `places` | Every other `city` locality | 6 | Score |
| `town` | `places` | Every other `town` | 8 | Score |
| `district` | `places` | `macrohood` | 10 | Score |
| `neighbourhood` | `places` | `neighborhood`; a `microhood` only with wikidata and no street word first | 12; a microhood 14 | Score |
| `village` | `places` | `village`, `hamlet` | 11 | Score |
| `sea`, `bay` | `water_names` | Sea and ocean points; bays and straits | 5; 9 | Class, then id |
| `lake`, `reservoir`, `water` | `water_names` | Polygons of at least 20,000 m²; no `basin`, so no fountain | 7 at 30 km², 9 at 5 km², 11 at 1 km², 13 at 0.1 km², else 15 | Larger first |
| `river`, `canal`, `stream` | `waterway_names` | As today | 10 | As today |
| `park`, `cemetery`, `golf`, `protected` | `park_names` | At least 10,000 m²; no `dog_park` | 9 at 10 km², 11 at 1 km², 13 at 0.1 km², 14 at 30,000 m², else 15 | Larger first |
| `peak`, `volcano`, `island` | `peak_names` | As today | Peaks: 8 at 2,000 m, 10 at 1,000 m, else 12. Islands 11 | Higher, larger first |
| Road classes | `road_names` | As today | As today | As today |
| `landmark` | `landmarks` (new) | A named building of at least 3,000 m², not residential, commercial, industrial, outbuilding, agricultural or service, and not a car park | 14 at 10,000 m², else 15 | Larger first |
| `poi_*` | `pois` (new) | "Points of interest" | 14 or 15 | Kind, then confidence |

- **Score** is `log2(population)` where there is one, else `prominence / 7 + 8.8`, which puts prominence on
  population's scale: the median prominence of cities of 1 to 5 million, 85, gives 20.9, `log2(2 million)`; that of
  100,000 to 500,000, 62, gives 17.7, `log2(200,000)`. A region's capital adds 0.5. Regions and hoods with neither
  score 7.
- **Rank** is one order across the layer, which is what Kiln's cut and Mosaic's ties use: the class's place in
  `place_order` times 100,000, then 50,000 for a dependency, then `1000 * (40 - score)`.
- With these, San Francisco (score 19.74) is `city_1` and outranks Oakland (18.72, `city_2`); San Jose is `city_1`;
  Sacramento (18.90 + 0.5), Fresno and Modesto are `city_2`; Daly City (16.62) is `city_3`. California ranks right
  after the `city_1` of its tile.
- Dropped for good: fountains (water polygons under 20,000 m² and `basin`), dog areas, ponds and reservoirs under
  20,000 m², parks under 10,000 m², microhoods without wikidata or with a street word first. Fountains, squares and
  small parks return only as points of interest, if MOY wants them (question 1).

### Density

- Kiln: `places` gets `label_grid = { size_px = 64, limit = 16 }`, so a European cell of countries at zoom 2 still
  carries its capitals. Every other layer keeps 8, `landmarks` and `pois` take 4.
- Mosaic: `padding` sets density, by zoom. Small cities keep 12 points clear at zoom 6 and 4 at zoom 9, so the
  continent stays sparse as `a16` is and the region fills as `a17` does. Dots keep 1 point, so near cities such as
  San Francisco and Oakland both fit.
- `repeat` holds across every label layer (Mosaic change M4), so a landmark and its point of interest never both
  show.

### Priority, which wins across layers

Higher first. Within a priority, rank decides.

| Priority | Classes |
| --- | --- |
| 100 to 84 | `country` 100, `capital` 95, `city_1` 92, `region` 86, `region_code` 85, `city_2` 84 |
| 80 to 56 | `sea` 80, `city_3` 76, `town` 70, `bay` 60, motorway shield 58, trunk shield 57, `lake` 58, `district` 56, primary shield 55 |
| 50 to 30 | `peak` 50, `volcano` 50, `landmark` 48, `neighbourhood` 46, `river` 44, motorway, trunk and primary names 40 to 38, `park` 36, `island` 35, `protected` 34, `poi_transit` 32, other `poi_*` 30 |
| 28 and under | secondary 28, tertiary 26, `cemetery` and `golf` 24, residential 22, `village` 20, `reservoir` 18, `canal` 17, `water` 16, living street and pedestrian 14, service 10, `stream` 8, footway and steps 6 |

Street names now come before villages, reservoirs and small water, and every hood below them is gone.

### How each kind looks

`case`, `tracking` and `wrap` are new style entries (Mosaic change M1), `until` a new icon entry (M2). Sizes are
in points as stops; the first stop at 0 means the class shows from the zoom of the next stop. Colours are new
values for existing names unless marked new.

| Class | Font | Size | Case, tracking | Colour day / night | Icon |
| --- | --- | --- | --- | --- | --- |
| `country` | bold | `[[0, 9], [3, 10], [5, 12], [7, 13], [7.9, 13], [8, 0]]` | upper, 0.12 em | `label_country` `#8b4f8a` / `#d7a6d6` | None |
| `capital` | bold | `[[1.9, 0], [2, 11], [5, 13], [8, 16], [11, 20], [13.9, 22], [14, 0]]` | As written | `label_city` `#1f1f24` / `#f4f3f0` | `capital`, until 11 |
| `city_1` | bold | `[[1.9, 0], [2, 11], [5, 13], [8, 15], [11, 19], [14, 22], [15, 0]]` | As written | `label_city` | `dot_1`, until 10 |
| `region_code` | bold | `[[3.4, 0], [3.5, 8], [5.4, 9], [5.5, 0]]` | upper, 0.04 em; text `["code"]` | `label_region` `#8f7896` / `#b3a0b8` | None |
| `region` | bold | `[[4.9, 0], [5, 9], [7, 10], [9, 12], [9.9, 12], [10, 0]]` | upper, 0.14 em | `label_region` | None |
| `city_2` | bold | `[[3.9, 0], [4, 10], [7, 12], [10, 14], [13, 16], [15, 0]]` | As written | `label_city` | `dot_2`, until 11 |
| `city_3` | regular | `[[5.9, 0], [6, 10], [9, 11], [12, 13], [15, 14], [16, 0]]` | As written | `label_town` `#3e3e46` / `#d9d8d4` | `dot_3`, until 12 |
| `town` | regular | `[[7.9, 0], [8, 10], [12, 12], [15, 13], [16, 0]]` | As written | `label_town` | `dot_3`, until 12 |
| `district` | bold | `[[9.9, 0], [10, 9], [13, 10], [16, 12]]` | upper, 0.10 em | `label_district` `#6a6670` / `#b9b5be` | None |
| `neighbourhood` | bold | `[[11.9, 0], [12, 8.5], [15, 10.5], [17, 12]]` | upper, 0.10 em | `label_hood` (new) `#85818b` / `#a39fa8` | None |
| `village` | regular | `[[10.9, 0], [11, 9.5], [14, 11.5]]` | As written | `label_town` | None |
| `sea` | italic | `[[4.9, 0], [5, 11], [8, 14], [10, 16]]` | As written, 0.05 em; wrap 6 em | `label_water` `#4f7fa8` / `#7da5c6` | None |
| `bay`, `lake` | italic | `[[8.9, 0], [9, 10], [14, 13]]`; lake from 6.9 | As written | `label_water` | None |
| `reservoir`, `water` | italic | `[[10.9, 0], [11, 10], [16, 12]]` | As written | `label_water` | None |
| `river`, `canal`, `stream` | italic | As today | As written, 0.05 em | `label_water` | None |
| `park`, `protected` | regular | `[[8.9, 0], [9, 10], [16, 12]]` | As written; wrap 7 em | `label_park` | `park` |
| `cemetery`, `golf` | regular | `[[12.9, 0], [13, 10], [16, 12]]` | As written; wrap 7 em | `label_park` | None |
| `peak`, `volcano` | regular | `[[7.9, 0], [8, 9.5], [16, 11]]` | As written | `label_peak` | `peak` |
| `island` | italic | `[[10.9, 0], [11, 10], [16, 12]]` | As written | `label_peak` | None |
| Road names, motorway to tertiary | bold | `[[11.9, 0], [12, 8.5], [16, 11]]` | upper, 0.06 em | `label_road` | None |
| Road names, the rest | bold | As today's start zooms, 8 to 10.5 | upper, 0.06 em | `label_road` | None |
| `landmark` | bold | `[[13.9, 0], [14, 9], [17, 11]]` | upper, 0.06 em; wrap 8 em | `label_landmark` (new) `#45434d` / `#e2e0e8` | `landmark` |
| `poi_*` | bold | `[[13.9, 0], [14, 10], [17, 11.5]]` | As written; wrap 7 em | By kind ("Points of interest") | By kind |

- Faces stay `regular`, `bold` and `italic`; no new font file.
- Spaced capitals mark areas (countries, states, districts, hoods, landmarks) and streets, as Apple's do.
- Dots are single-colour discs drawn by `tools/look/make.swift` and tinted with the label's colour: `dot_1` 9
  points, `dot_2` 7, `dot_3` 6. `park` and `peak` are 14-point round icons, a white tree and a white mountain on
  `label_park` and `label_peak` discs, untinted. `landmark` is a 16-point round icon, a white column on
  `label_landmark`, untinted.
- From the zoom given by `until`, a class draws no dot: the name is centred on its point, as at Apple's city zooms.
- Outlines stay `{ width = 1.5, colour = "halo" }`; water keeps `halo_water`.

## What each change needs

### Profile only (`examples/land.toml`, `examples/green-menu.toml`)

- `places`: the new `kind` with `city_1`, `city_2` and `city_3`, the `score` let, the rank, `feature_min_zoom`,
  the microhood filter and `label_grid` limit 16; tables `place_class` (`city`, `megacity` to `city_3`),
  `place_min_zoom`, `place_order`, `code_country` and `street_word`.
- `region_codes`, a new layer from `division.point`.
- `water_names`, `park_names`, `peak_names`: the `where` floors, `feature_min_zoom` by area or height, and
  `min_zoom` 5, 9 and 8.
- `landmarks`, a new layer in `examples/green-menu.toml` only.
- The world profile gains no water, park or peak layer: its store has none of that data (question 2).

The new `places`, in both profiles:

```toml
[tables.place_class]
country = "country"
dependency = "country"
region = "region"
megacity = "city_3"
city = "city_3"
town = "town"
village = "village"
hamlet = "village"
macrohood = "district"
neighborhood = "neighbourhood"
microhood = "neighbourhood"

[tables.place_min_zoom]
country = 0
capital = 2
city_1 = 2
region = 5
city_2 = 4
city_3 = 6
town = 8
district = 10
village = 11
neighbourhood = 12

# Rank bands, smaller first.
[tables.place_order]
country = 0
capital = 1
city_1 = 2
region = 3
city_2 = 4
city_3 = 5
town = 6
district = 7
neighbourhood = 8
village = 9

# Countries whose ISO 3166-2 region codes are letters; their regions show the code below zoom 6.
[tables.code_country]
US = 1
CA = 1
AU = 1
BR = 1
MX = 1

# A microhood whose first word is one of these is a street or square, not a neighbourhood.
[tables.street_word]
Piazza = 1
Piazzale = 1
Piazzetta = 1
Largo = 1
Via = 1
Viale = 1
Vicolo = 1
Lungotevere = 1
Ponte = 1
Porta = 1
Salita = 1
Scalinata = 1
Passeggiata = 1
Galleria = 1
Circonvallazione = 1
Arco = 1
Fontana = 1

[[layer]]
name = "places"
# from, zooms, tolerances, labels, views, local_name and language as today
where = "has(kind) && !claim"
feature_min_zoom = "kind == 'region' && has(code_country[country]) ? 6 : kind == 'city_1' && score < 21.0 ? 3 : subtype == 'microhood' ? 14 : place_min_zoom[kind]"
class = "kind"
classes = [
  "country", "capital", "city_1", "region", "city_2", "city_3", "town", "district", "neighbourhood", "village",
]
rank = "place_order[kind] * 100000 + (subtype == 'dependency' ? 50000 : 0) + clamp(round(1000.0 * (40.0 - score)), 0, 49999)"
label_grid = { size_px = 64, limit = 16 }

  [layer.let]
  capital = "subtype == 'locality' && 'country' in capital_of_divisions.subtype"
  score = "((population ?? 0) > 0 ? log2(population) : has(cartography.prominence) ? cartography.prominence / 7.0 + 8.8 : 7.0) + ('region' in capital_of_divisions.subtype ? 0.5 : 0.0)"
  big = "subtype == 'locality' && class in ['megacity', 'city', 'town']"
  street = "subtype == 'microhood' && (!has(wikidata) || has(street_word[before(names.primary, ' ')]))"
  kind = "capital ? 'capital' : big && score >= 19.5 ? 'city_1' : big && score >= 17.6 ? 'city_2' : street ? null : place_class[subtype == 'locality' ? class : subtype]"
  claim = "subtype == 'country' && (country ?? '') in ['XB', 'XZ']"
```

- Lets read other lets, as `plans/profile-engine.md` phase 7b item 2 allows.

The new layers:

```toml
# Two-letter state and province codes at continental zooms, for the countries whose codes are letters.
[[layer]]
name = "region_codes"
from = "division.point"
min_zoom = 3
max_zoom = 5
tolerance_px = 0.1
min_size_px = 1.0
labels = true
where = "subtype == 'region' && has(code_country[country]) && has(after(region, '-'))"
class = "'region_code'"
classes = ["region_code"]
local_name = "squash_spaces(names.primary)"
code = "after(region, '-')"
rank = "clamp(round(1000.0 * (40.0 - log2(max(population ?? 1, 1)))), 0, 99999)"
label_grid = { size_px = 64, limit = 8 }

# Named buildings that are landmarks by size and use; larger first.
[[layer]]
name = "landmarks"
from = "building.polygon.label"
min_zoom = 14
max_zoom = 15
tolerance_px = 0.1
min_size_px = 1.0
labels = true
where = "has(names.primary) && area_m2 >= 3000.0 && !((subtype ?? '') in ['residential', 'commercial', 'industrial', 'outbuilding', 'agricultural', 'service']) && (class ?? '') != 'parking'"
feature_min_zoom = "area_m2 >= 10000.0 ? 14 : 15"
class = "'landmark'"
classes = ["landmark"]
local_name = "squash_spaces(names.primary)"
language = "local_language[country]"
rank = "clamp(round(1000.0 * (48.0 - log2(max(area_m2, 1.0)))), 0, 48000)"
label_grid = { size_px = 64, limit = 4 }
```

The changed `where` and `feature_min_zoom` of the Rome layers:

| Layer | `min_zoom` | `where` | `feature_min_zoom` |
| --- | --- | --- | --- |
| `water_names` | 5 | `has(kind) && (kind in ['sea', 'bay'] \|\| (area_m2 ?? 0.0) >= 20000.0)`, and `kind` reads `subtype == 'reservoir' && class != 'basin' ? 'reservoir'` | `kind == 'sea' ? 5 : kind == 'bay' ? 9 : area_m2 >= 3.0e7 ? 7 : area_m2 >= 5.0e6 ? 9 : area_m2 >= 1.0e6 ? 11 : area_m2 >= 1.0e5 ? 13 : 15` |
| `park_names` | 9 | `kind in ['park', 'cemetery', 'golf', 'protected'] && class != 'dog_park' && (area_m2 ?? 0.0) >= 10000.0` | `area_m2 >= 1.0e7 ? 9 : area_m2 >= 1.0e6 ? 11 : area_m2 >= 1.0e5 ? 13 : area_m2 >= 30000.0 ? 14 : 15` |
| `peak_names` | 8 | As today | `kind == 'island' ? 11 : (elevation ?? 0) >= 2000 ? 8 : (elevation ?? 0) >= 1000 ? 10 : 12` |

### Kiln code

| Change | Smallest design | Entry it adds | Files |
| --- | --- | --- | --- |
| K1. `before(text, sep)` and `after(text, sep)` | Two string functions: the text before, or after, the first `sep`; null when `sep` is absent or a side is empty | `before(names.primary, ' ')`, `after(region, '-')` | `crates/expr/src/builtin.rs` |
| K2. Building names as label candidates | `label = true` on `building.polygon`, so ingest stores `building.polygon.label` with names and `area_m2`, as it does for water and land use | The `landmarks` layer above | `crates/settings/defaults/ingest.toml` |
| K3. Points of interest kept small (piece Q only) | A `where` on `place.point` keeping only the kinds of "Points of interest" | `where = "subtype in [...] \|\| class in ['metro_station']"` | `crates/settings/defaults/ingest.toml` |

- K2 and K3 change what ingest writes from the defaults, not ingest code, so the store version stays 7. Both
  stores are ingested again because their datasets and columns change.

### Tessera format

No change. Size within a kind is a class of its own (`city_1`, `city_2`, `city_3`), which the format already
carries; the rank stays an order, never a size.

### Mosaic code

| Change | Smallest design | Entry it adds | Files |
| --- | --- | --- | --- |
| M1. Case, letter-spacing, wrap | Upper case is `str::to_uppercase` on the chosen name before shaping, so the shaping cache keys it by its text. Tracking adds `tracking` em to every glyph's advance but the last of a line, in Latin, Greek and Cyrillic runs only, so joined scripts stay joined. Wrap is the line width in em; absent, a name never wraps (the fixed 8 em goes). The shaping cache key's `wrap: bool` becomes `tracking` and `wrap` in thousandths of an em. Path labels take tracking through their advances | `case = "upper"`, `tracking = 0.12`, `wrap = 7.0`, all optional and fixed (not stops), like a line's `end` | `crates/mosaic/src/style.rs`, `crates/mosaic/src/labels/mod.rs`, `crates/mosaic/src/text/mod.rs`, `crates/mosaic/src/text/shape.rs` |
| M2. A dot only at some zooms | An icon draws below `until`; at and past it the label is placed as plain text, centred on its point | `icon = { name = "dot_1", tint = "label_city", until = 10.0 }` | `crates/mosaic/src/style.rs`, `crates/mosaic/src/labels/mod.rs` |
| M3. The style check | `case` is `"upper"` or absent; `tracking` 0 to 0.5; `wrap` 2 to 20; `until` 0 to 24; each refused by name outside that | None | `crates/mosaic/src/style.rs` |
| M4. `repeat` across layers | One map of placed texts for the pass instead of one per source, so `repeat` holds between labels of the same text in any layer | None | `crates/mosaic/src/labels/mod.rs` |

- Venue names (`[pins.title]`) take none of the new entries and are shaped as today, without wrapping.
- No change to placement order, collision, fades, the GPU or the SDKs.

### Style only (`examples/look/style.toml`)

- Every label class of "How each kind looks" and "Priority", with the new `case`, `tracking`, `wrap` and `until`.
- Colours: new values for `label_country`, `label_region`, `label_city`, `label_town`, `label_district` and
  `label_water`; new names `label_hood`, `label_landmark` and, with piece Q, the `poi_*` colours.
- `[layer.label]` entries for `region_codes` and `landmarks`; the removed `city` class goes and `city_1`,
  `city_2`, `city_3` come, with their `_disputed` twins.

### Look art (`tools/look/make.swift`)

Icons `dot_1`, `dot_2`, `dot_3`, `park`, `peak` and `landmark`, at 1x, 2x and 3x, drawn from our own shapes;
`dot` goes. With piece Q, the eight `poi_*` icons.

## Points of interest

Its own piece, Q. It is built only if MOY answers question 1 with a set of kinds; without it, nothing else in this
plan changes.

### The download

- Source: Overture `places`, release 2026-11-18.0. One file meets Rome's region box (11.8,41.4,13.4,42.4):
  `theme=places/type=place/part-00008-3972a0db-…`, 725.7 MB, 5.60 million rows, 256 row groups.
- 19 row groups (406,041 rows) meet the box by their statistics; 341,110 rows lie inside it and 196,584 inside the
  city box.
- What ingest reads, from the column chunks of those 19 row groups: 27.3 MB for the columns this design reads (id,
  geometry, bbox, names, `basic_category`, `taxonomy.primary`, `confidence`, `operating_status`); 41.3 MB for every
  column `crates/settings/defaults/ingest.toml:300-324` lists. Ingest keeps only the columns a profile reads, so
  the fetch is 27.3 MB, on `playbox`, into the existing cache.
- Measured from the file's footer and one read of three columns of the 19 row groups (about 9.3 MB).

### What it would add

- 270 basic categories and 1,544 finer ones in the region. Confidence: median 0.68; 49% at least 0.7, 32% at least
  0.9. There is no popularity or landmark attribute: confidence and kind are the only signals.
- The most common categories are the venues' own: restaurants 22,844, bars 7,300, cafes 2,386, hotels 6,312, and
  shops and services by the tens of thousands. Those compete with the partner pins and stay out.

### The icon set

Eight kinds, each one class, one icon and one colour. Counts are in the region box, with the share at confidence
0.7 or more where measured.

| Class | `basic_category` (and `taxonomy.primary`) | In the region | Icon | Colour day / night |
| --- | --- | --- | --- | --- |
| `poi_sight` | `historic_site`, `monument`, `castle` | 1,624 (62%), 275 (79%), 46 | A column | `poi_culture` `#c2417d` / `#f08fbe` |
| `poi_museum` | `museum`, `art_gallery` | 636 (78%), 588 | A frame | `poi_culture` |
| `poi_theatre` | `theatre_venue`, `stadium_arena` | 580, 587 | A mask | `poi_culture` |
| `poi_worship` | `christian_place_of_worship`, `muslim_place_of_worship` | 2,160, 20 | A dome | `poi_worship` `#6c6a75` / `#bdbbc6` |
| `poi_transit` | `train_station`, `public_transit_facility_or_service`, (`metro_station`) | 277 (95%), 225, 37 | A train | `poi_transit` `#2c6ed5` / `#82b4ff` |
| `poi_airport` | `airport` | 261 | A plane | `poi_transit` |
| `poi_hospital` | `hospital` | 1,107 (73%) | A cross | `poi_health` `#d1443c` / `#ff928a` |
| `poi_university` | `college_university` | 846 | A cap | `poi_education` `#8b6a49` / `#cfae8a` |

- Left out: food, drink, hotels, shops and services (the venues' ground); parks (park names already show);
  fountains and squares (`public_fountain`, `public_plaza`); libraries and cultural centres (many and minor).
- Icons are 14-point coloured discs with a white glyph, drawn by `tools/look/make.swift`, untinted; the name is bold
  in the disc's colour, right of the icon, wrapping at 7 em.

### Ranking and thinning

```toml
[tables.poi_class]
historic_site = "poi_sight"
monument = "poi_sight"
castle = "poi_sight"
museum = "poi_museum"
art_gallery = "poi_museum"
theatre_venue = "poi_theatre"
stadium_arena = "poi_theatre"
christian_place_of_worship = "poi_worship"
muslim_place_of_worship = "poi_worship"
train_station = "poi_transit"
public_transit_facility_or_service = "poi_transit"
airport = "poi_airport"
hospital = "poi_hospital"
college_university = "poi_university"

[tables.poi_order]
poi_transit = 0
poi_airport = 0
poi_sight = 1
poi_museum = 2
poi_theatre = 3
poi_hospital = 4
poi_university = 5
poi_worship = 6

[[layer]]
name = "pois"
from = "place.point"
min_zoom = 14
max_zoom = 15
tolerance_px = 0.1
min_size_px = 1.0
labels = true
where = "has(kind) && (confidence ?? 0.0) >= 0.7 && (operating_status ?? 'open') == 'open'"
feature_min_zoom = "kind == 'poi_worship' || (confidence ?? 0.0) < 0.9 ? 15 : 14"
class = "kind"
classes = ["poi_transit", "poi_airport", "poi_sight", "poi_museum", "poi_theatre", "poi_hospital", "poi_university", "poi_worship"]
local_name = "squash_spaces(names.primary)"
language = "local_language[country]"
rank = "poi_order[kind] * 1000 + clamp(round(1000.0 * (1.0 - (confidence ?? 0.0))), 0, 999)"
label_grid = { size_px = 64, limit = 4 }

  [layer.let]
  kind = "class == 'metro_station' ? 'poi_transit' : poi_class[subtype]"
```

- `subtype` and `class` here are `place.point`'s key: `basic_category` and `taxonomy.primary`.
- Ingest keeps only these kinds (K3): `where = "subtype in [<the 14 categories>] || class in ['metro_station']"`.
- Pins, bubbles and venue names are placed before every map label, so a point of interest always gives way to a
  partner venue.

### What already exists

An icon per label class, its tint, the text beside it (right, else left, else below), the look's `icons/` folder and
the SDKs' loading of it are built (`plans/look.md` "Labels", "Fonts and icons"). Nothing in Tessera or the renderer
is needed beyond M1 to M4.

## Data

| Store | Ingested again for | Read from the network |
| --- | --- | --- |
| `world-land` | `division.point` gains `region` and `wikidata` | Two columns of the cached `division` file; at most 59 MB, the size of the read made for this plan with more columns |
| `rome-region` | The same, from the world's cache; `building.polygon.label` with names (K2); with piece Q, `place.point` | Building names for Rome's row groups, at most 40 MB (the read made for this plan with more columns); with piece Q, 27.3 MB |

- Each ingest reports `source.bytes.network`; the Build agent reports them.
- Measuring for this plan read about 0.5 GB from Overture's public files by range reads, over the few MB asked
  for: lookups were repeated before their results were kept. Nothing of it entered a store; the results are in the
  scratchpad under `step6/labels/`.

## Shared names

| Name | Is |
| --- | --- |
| Expression functions | `before(text, sep)`, `after(text, sep)` |
| `places` classes | `country`, `capital`, `city_1`, `region`, `city_2`, `city_3`, `town`, `district`, `neighbourhood`, `village`, and their `_disputed` twins |
| New layers and classes | `region_codes`: `region_code`. `landmarks`: `landmark`. `pois`: `poi_transit`, `poi_airport`, `poi_sight`, `poi_museum`, `poi_theatre`, `poi_hospital`, `poi_university`, `poi_worship` |
| Profile tables | `place_class`, `place_min_zoom`, `place_order`, `code_country`, `street_word`, `poi_class`, `poi_order` |
| Profile lets in `places` | `capital`, `score`, `big`, `street`, `kind`, `claim` |
| Style entries | `case` (`"upper"`), `tracking` (em), `wrap` (em) in a `[layer.label.<class>]`; `until` (zoom) in its `icon` |
| Icons | `dot_1`, `dot_2`, `dot_3`, `park`, `peak`, `landmark`; with Q, the eight `poi_*` names. `capital` and the shields stay; `dot` goes |
| Colours, new | `label_hood`, `label_landmark`; with Q, `poi_culture`, `poi_worship`, `poi_transit`, `poi_health`, `poi_education` |
| Ingest | `building.polygon` `label = true`; `place.point` `where` (Q only) |

## Pieces

Rules for every Build agent, as in `plans/step6.md` "Pieces": code only, a comment one line at an API boundary, no
tests and no docs except the style test's `STYLE` literal; format only your own files; never commit or push; build
to "Shared names"; leave `cargo clippy --workspace --all-targets -- -D warnings` clean.

| Piece | Owns | Model | Wave |
| --- | --- | --- | --- |
| K Kiln | `crates/expr`, `crates/settings/defaults/ingest.toml` | Sonnet | 1 |
| M Mosaic text | `crates/mosaic/src/style.rs`, `crates/mosaic/src/labels/`, `crates/mosaic/src/text/` | Opus | 1 |
| A Look art | `tools/look/make.swift` | Sonnet | 1 |
| P Profiles and bakes | `examples/land.toml`, `examples/green-menu.toml`; on `playbox` the ingests and bakes | Opus | 2 |
| S Style | `examples/look/style.toml` | Sonnet | 2 |
| Q Points of interest | `examples/green-menu.toml`, `examples/look/style.toml`, `tools/look/make.swift`, the `place.point` lines of `crates/settings/defaults/ingest.toml`; on `playbox` the Rome ingest and bake | Sonnet | 3, after question 1 |

- A wave starts when the one before it is in and committed by the main session. Pieces of one wave edit no file in
  common.
- K: K1 and K2. K3 belongs to Q.
- M: M1 to M4, the style test's `STYLE` literal, and its own check with `mosaic shot` on today's archives with a
  style in the scratchpad that uses the new entries.
- A: the six icons; runs `tools/look/make.swift` into `examples/look/icons/`.
- P: the profile changes of "Profile only"; copies the tree to `~/Projects/.worktrees/map-baker/step6` on
  `playbox`; ingests `world.toml` then `rome-region.toml`; bakes `world.toml`, `rome.toml` and `rome-region.toml`,
  one at a time, with seam and label checks on; copies the archives to the Mac's `tools/viewer/tiles/`. Reports
  network bytes per ingest, archive bytes against today's, and the bake report's candidates per label layer and
  zoom.
- S: every entry of "Style only"; checks the style against the new archives with `mosaic shot`.
- The final bakes run once all code has stopped changing.

## Verification

Kept to this. After each piece only `cargo check --workspace` and the clippy line run.

1. **Mac, once the code is in.** `cargo fmt --all --check`; clippy with `-D warnings` on the workspace and the
   wasm, iOS and Android targets; `cargo test --workspace`. No SDK or demo build: no SDK code changes.
2. **Server.** The ingests and bakes of piece P, every tile, seam and label check passing.
3. **`mosaic shot`**, 1440 by 900 at scale 2, `--languages en`, by day and with `--light 0`, into the scratchpad
   under `step6/labels/`. The main session looks at each against its capture:

| View | `--at` | Archive | Against | Looked for |
| --- | --- | --- | --- | --- |
| Globe | `-112,38,1.5` | world | `a15` | Countries in spaced capitals; only the largest cities |
| Continental | `-105,40,3.5` | world | `a16`, `a03` | State codes; two city sizes; no city crowding |
| United States | `-100,40,5` | world | `a16` | Three city sizes; the audit's uniform field of dots gone |
| California | `-121,38.3,6.5` | world | `a17`, `a05` | San Francisco and San Jose largest, Sacramento and Fresno next, Daly City small; CALIFORNIA |
| Bay Area | `-122.3,37.75,7` | world | `a17` | San Francisco and Oakland both shown |
| Lazio | `12.6,41.9,8.5` | rome-region | `a17` | No pond or reservoir names; towns with dots |
| Rome | `12.48,41.89,12` | rome | `a18`, `a07` | Districts in spaced capitals; main streets named; no fountain, dog area or piazza; Villa Doria Pamphili named |
| Centro | `12.4823,41.8986,15` | rome | `a19`, `a07` | Trevi, Monti and Campo Marzio as hoods; street names along most streets; Colosseo, Pantheon and Altare della Patria named |
| Centro tilted | `12.4823,41.8986,16.5`, `--tilt 50` | rome | `a20` | Landmark names readable under tilt |

   With piece Q, Centro and Centro tilted again: points of interest with their icons, none over a pin.
4. **No browser or device run.** Nothing below the style and the profiles changes on the platforms.

Then one Review returns an ordered list of issues and proposed tests. This plan's candidate: `before` and `after`
on empty text, a missing separator and a separator at either end, since profiles depend on their null rules.

## Questions for MOY

1. **Points of interest on the base map.** Overture's places would add landmarks, museums, churches, stations,
   hospitals and universities with an icon each, from zoom 14. It needs one download for Rome's region: 27.3 MB of
   one 725.7 MB file, fetched on `playbox`. Food, drink, hotels and shops stay out, so the partner venues remain the
   only businesses on the map.

   | | None (today) | Orientation set (proposed: the eight kinds) | Apple's full set (food, shops, hotels too) |
   | --- | --- | --- | --- |
   | Efficiency | Nothing | 27.3 MB fetched; Rome's archive grows an estimated 0.3 to 1 MB | The same fetch; several times the candidates and bytes |
   | Performance | Nothing | Up to 4 more candidates per 64-pixel cell at zooms 14 and 15 | Many more to place each pass |
   | Accuracy | Streets and landmarks only; no stations or museums | People find stations, museums, churches and hospitals; venues stand out | Closest to Apple's busy street map; other cafés and bars compete with partner pins |
   | Elegance | Nothing | One layer, eight classes, eight icons | One layer, dozens of classes and icons |

2. **Ocean, sea, range and continent names on the globe.** Apple's globe is named by oceans, seas, ranges and
   continents. Overture has no ocean names (none of its ocean rows is named) and no continents; it has about 140
   named seas and 1,100 ranges, but reading them for the world means about 54 GB, since its files mix them with
   everything else.

   | | Leave them out (Rome keeps its seas and bays) | Ingest Overture's seas and ranges for the world | A short hand-kept list of oceans and continents (about 15 names) in the profile |
   | --- | --- | --- | --- |
   | Efficiency | Nothing | About 54 GB read once (estimate); the world store grows | A few hundred bytes |
   | Performance | Nothing | A world ingest of hours | Nothing |
   | Accuracy | A globe with countries and cities only | Seas and ranges, but still no ocean or continent | The names Apple shows; positions chosen by hand, not Overture's |
   | Elegance | Nothing | The same layers as Rome's | A second data source beside Overture, and a Kiln input for points from a table |

3. **Dependencies: labelled like countries?** Greenland, Puerto Rico and the other dependencies are `country` in both
   profiles today, with the same spaced capitals. Apple names them in the country colour but smaller.

   | | The same as countries (today) | A smaller class of their own |
   | --- | --- | --- |
   | Efficiency | Nothing | Nothing |
   | Performance | Nothing | Nothing |
   | Accuracy | Greenland reads as a country | Reads as a territory, as on Apple |
   | Elegance | One class | One more class and style entry |

## Chosen here

- **Size tiers as classes in the profile, not a field in the format.** Tessera and the style stay class-only, and
  the style sets each tier's size, as `plans/look.md` "It speaks only in classes" wants.
- **Population before prominence.** Prominence ranks San Francisco below Oakland; population, with prominence on
  its scale where population is missing, matches Apple's order in every capture checked.
- **Region codes as their own layer** from the same rows: a class's `text` cannot change with zoom.
- **Codes only for the five countries whose codes are letters.** Elsewhere ISO codes are digits (`IT-62`).
- **Microhoods need wikidata and no street word.** Of the 425 in Rome's city box it keeps 35 (Monti, Esquilino,
  Pigneto, Trevi, Campo Marzio) and drops 390: the 372 piazzas and streets and 18 others without wikidata. No other
  city is in a store.
- **Landmarks from buildings by size and use**, since buildings carry no wikidata. Rome's city box has 64 named
  buildings of at least 10,000 m² (zoom 14) and 465 of at least 3,000 m² before the use filter (zoom 15).
- **Floors in Kiln, not only zero sizes in the style.** Fountains, dog areas and ponds never enter the tiles, which
  saves bytes and placement work.
- **No new font file.** Regular, bold and italic with case and spacing give the hierarchy; Apple's semibold has no
  file in the look.
- **Tracking only in Latin, Greek and Cyrillic.** Spacing breaks joined scripts and Apple spaces none of them.
- **Straight spaced labels, no curved area labels.** Overture gives ranges and seas as points, not lines.
- **A dot ends by zoom (`until`) rather than scaling icons.** Icons draw with the nearest sampler at their own size;
  scaling them would blur pins too.
- **`repeat` across layers**, which is what `plans/look.md` already says it does.
- **Capitals keep their star** (signed off in step 4) and take `city_1`'s sizes.

## For the sign-off

- `plans/look.md` "What the style sets", the Labels row, gains "case, letter-spacing, wrap width, and how long an
  icon shows". "Labels" gains `case`, `tracking`, `wrap` and an icon's `until`, and states that `repeat` holds
  across layers. This contradicts "Each kind has a fixed set and no more" until MOY signs it.
- `plans/step4.md` "Settled with MOY" item 2's zoom table is replaced by "Classes and when they show", which is
  config, as that item says.
- With question 1 answered yes: `plans/mosaic.md`'s data line ("Overture, plus elevation") is unchanged; places
  are Overture. With question 2's third column: that line gains the hand-kept list.

## What the build and bakes showed

On 28 November 2026. Pieces K, M, A, P and S are in. Piece Q waits for question 1.

- Static checks pass: format, clippy on the workspace and the wasm target, 37 tests.
- As built, differing from the design:
  - Upper case applies to a `code` part as well as the name.
  - `repeat` compares the name as written, not the upper-cased one.
  - Venue names keep their 8 em wrap (`VENUE_SPACING`), as before the piece.
  - The `class` tests on water and park names are null-safe: `(class ?? '') != 'basin'`.
  - The park icon is a conifer; the first drawing read as a keyhole.
  - A dependency with a score under 15 (about 33,000 people) waits for tile zoom 4, so Clipperton Island and Svalbard
    are not named on the globe. The main session's choice, after seeing them there.
  - `district` repeats at 400 points and `neighbourhood` at 300, since Overture names several areas alike
    (Trionfale, Gianicolense).
- Ingests read nothing from the network: the columns were in the cache. World 198 s, Rome's region 13 s.
- `building.polygon.label` holds a row for each of the 1,098,697 buildings, 126,848,192 bytes; Rome's store grew
  from 377,146,723 to 530,996,287 bytes. Only the 4,552 named ones are used.
- Archives: world 228,303,484 bytes (land cover is 28.6 MB of the growth from 199,688,494), `rome-region`
  138,324,628 (137,007,101 at 128 relief cells), `rome` 23,090,685 (22,857,370).
- Label candidates, world `places` at zooms 0 to 6: 108, 188, 468, 979, 2,737, 6,419, 15,462 (before: 55, 100,
  178, 210, 4,059, 8,370, 12,888). `region_codes`: 121, 128, 131 at zooms 3 to 5.
- Rome's region: `water_names` at zoom 15 fell from 291 to 25 and `park_names` from 1,857 to 598; `landmarks` 91 at
  zoom 14 and 629 at 15. No sea name shows at zooms 5 and 6 there.
- Mosaic's label times did not move: shaping 0.4 to 2.3 ms, placing 0.1 to 1.3 ms a pass.
- Seen in first stills: three city sizes with San Francisco and San Jose largest; CALIFORNIA and NEVADA; state codes;
  Rome's districts in spaced capitals; streets named in capitals; Palace of Justice, Quirinal Palace and the
  Vittoriano named with the landmark icon; no fountain, dog area or piazza.

## What the pictures showed, and piece M5

On 28 November 2026, from 62 stills against the earlier audit's and Apple's captures.

- Better everywhere: no fountain, dog area or piazza names; districts, streets and landmarks named; three city
  sizes; state names and codes; Antarctica white to the pole.
- **Cities hidden by a bigger neighbour's name.** At camera zoom 6 San Francisco's name, set right of its dot,
  covers the dots of Oakland and Stockton, and Modesto finds no free side. All three are in the tile (5/5/12, 29
  `places` rows; the cell limit of 16 never bites). Apple sets San Francisco, Los Angeles, Seattle and Portland left
  of their dots, over the sea (`a16`).
- **San Francisco missing at zoom 3.5.** Its dot is 5 pixels from San Jose's, and San Jose has more people in its
  city limits. Population inside city limits also puts Jacksonville, Columbus and Oklahoma City above Miami,
  Atlanta and Seattle. This needs a measure of a city's importance that Overture does not have: a question for MOY.
- **Too heavy at continental zooms.** Apple's cities there are 10 to 12 points with 4-point dots. Changed by the
  main session: dots of 7, 6 and 5 points; `city_1` 10 to 12 points up to zoom 5; `city_2` from tile zoom 3 at 9.5
  points; a `city_1` of 4 million people and more from tile zoom 1, so the globe has its largest cities.
- The grey of built-up land read as a smudge behind city names; `cover_urban` moved halfway to grass.

**M5. A name takes the side that hides least.** In `crates/mosaic/src/labels/`:

- Before a pass places anything, the points of every point-label offer that draws an icon are gathered.
- A label with an icon that has no side yet tries its sides in today's order (right, left, below), but a side whose
  text box covers the point of an offer not yet placed is tried after the sides that cover none.
- A label that holds a side keeps it while it is free, as today, so names do not jump while the map moves.
- No style entry. Frame cost: one lookup per side tried (estimate: nothing measurable); the placing time is
  measured before and after.

The same piece finds why, at `rome-region` `12.48,41.895,12.5`, a street name runs through the lines of "Parco
Regionale Urbano del Pineto", and fixes it if the cause is in `labels/` or `text/`.

## What piece Q showed

Built on 29 November 2026 and committed at `3aa54d5`, with one change after its first bake.

- **Numbers** (server, Rome's region): `place.point` keeps 9,233 of 406,041 rows read, 1,442,976 bytes. The ingest
  read 44,969,468 bytes from the network, against the 27.3 MB told to MOY; the report does not split it by dataset.
  Archives: `rome-region` 138,517,962 bytes (was 138,324,633), `rome` 23,200,328 (was 23,090,686). `pois`
  candidates: region 1,798 at zoom 14 and 3,151 at 15; city 1,086 and 1,930. Every other label layer's candidates
  are unchanged.
- **Follow-up fix 4 is proven**: `building.polygon.label` fell from 1,098,697 rows (126,848,192 bytes) to 12,548
  rows (1,888,560 bytes), and the store from 530,996,287 to 389,769,132 bytes, with every label count unchanged.
- **Changed by the main session after the first pictures: the confidence floor is 0.9 for every kind but
  `poi_transit`, which keeps 0.7.** Measured in the 20 zoom-15 tiles of the centre: all 18 airports there had a
  confidence under 0.9 and were Fiumicino and Ciampino placed in the city; the rows under 0.9 of the other kinds
  were mostly misplaced copies ("Basilica di San Pietro" at Termini, "Collesseo Rome Italy"). Metro stations sit
  near 0.77, so transit keeps the lower floor. Real places under 0.9 are lost with them (Palatine Hill and Terme di
  Diocleziano at 0.89).
- **Known gaps.** Confidence says a place exists, not that it matters: "CasaCau" and "Baja Bikes" (0.99) show as
  sights, and "Pantheon Roma" (0.96) loses its place to "Palazzo Giustiniani" (0.99) beside it. Overture's places
  carry no importance. `names.common` is empty for every kind: a point of interest shows its primary name in any
  language. `poi_sight` and `landmark` share the column glyph; the dome reads as a bell. No picture held a venue
  pin, so "a point of interest gives way to a pin" is not yet seen.
- Pictures: `work/step6/poi/`.
