# Step 6: the polish round

The plan for what MOY asked on 29 November 2026 after seeing the day's pictures: "Please address anything that's
lacking the polish! Also, currently our palette/theme doesn't look as good as it can be!" `plans/mosaic.md`,
`plans/look.md`, `plans/tessera.md` and `AGENTS.md` decide; `plans/step6.md` and the other `plans/step6-*.md` files
hold what is built. This file names the tracks, who owns which files, and how each is checked.

## Direction

MOY's words, standing: "I don't want this to look less than what Apple Maps look like. I don't like the cream color
as well… you see some gorgeous blue ball… Lightning and everything is also nicer over there. Maybe it's not the
lighting, maybe it's the colors"; "Well, hierarchy does matter of course! Let's make it as good as it gets".
Apple's captures are `work/step6/apple/a01.jpg` to `a21.jpg`. A second source of data only where Overture lacks it
(`plans/step6.md` "Settled with MOY" 11).

## Tracks

Pieces of one wave edit no file in common. The main session commits between waves.

| Track | Does | Owns | Model | Wave |
| --- | --- | --- | --- | --- |
| T1 Theme | The palette, the type and the icons, against Apple's captures at every zoom band, day and night | `examples/look/style.toml`, `tools/look/make.swift`; writes `plans/step6-theme.md` first | Opus | 1 |
| T3 Labels | Capitals and their country's name both show; the other label faults below | `crates/mosaic/src/labels/` | Opus | 1 |
| T4 Data | The data and profile faults below, then lakes, rivers and main roads at regional zooms in `green-menu` | `examples/*.toml` but not `examples/look/`, the Kiln crates, the server | Opus | 1 |
| T2 Renderer | Beads where road segments join; pins over pins and uneven bubble digits; warm lit walls | `crates/mosaic/src/` but not `labels/` | Opus | 2, after T3 |

### T1, theme

- First the diagnosis, written to `plans/step6-theme.md`: for each band (globe, continent, region, city, streets,
  tilted city) and for day and night, Apple's measured colours and type against ours, and the values proposed.
  Then the build, in the same run.
- In its reach: every colour of both sets, relief and atmosphere strengths, line widths, every label's size, face,
  colour, halo, case, tracking and wrap, land cover's colours and where they fade, the points of interest's
  colours and discs, the dome and sight glyphs. No cream. Priorities stay as they are (T3 depends on them).
- Out of its reach: Rust, shaders, profiles. A look that needs one of those is brought back, not built.
- It draws with a copy of the renderer taken at its start, since T3 rebuilds the binary.

### T3, labels

- **Capitals under their country's name.** At Europe zoom 4 Vienna, Prague, Warsaw, Brussels, Amsterdam and Bern do
  not show; at zoom 2.6 London, Paris and Rome do not. Proven causes: every one of the three places of the
  country's name covers its capital, or neighbours' names take the capital's sides. Two levers, tried together and
  apart, chosen by picture: more places for a label without an icon (its block also moved half its width left and
  right, and two blocks up and down), and the capital placed before its country (F2 of `plans/step6-names.md`,
  which alone cost GERMANY, POLAND, CZECHIA and BELGIUM). Accepted when no large country's name is lost against
  today and more capitals show, in Europe and on three other continents.
- AURELIO, moved up, reads as one name with VATICAN CITY in Rome at zoom 12: a moved name does not land beside
  another on its line.

### T4, data

Each is first explained from the data, then fixed where the fix follows the data.

- "ABU MUSA" named as a country beside Iran.
- "ROMA I" named as a district.
- A maritime line showing at zoom 8, and the maritime border class split by level.
- A dashed line along the middle of the Tiber.
- A capital without a Natural Earth row (Budapest, Bratislava) arrives in tiles later than its country's name.
- ROCKY MOUNTAINS shows in no view.
- Oklahoma City drawn as large as Atlanta.
- Then: lakes, rivers and main roads at zooms 4 to 8 in `examples/green-menu.toml`, from Overture only, proven on
  Rome's region. The world profile gains them only if it needs no new world download; else the cost is measured
  and brought to MOY.

### T2, renderer

- Darker beads where motorway segments join.
- Pins drawn over pins; uneven digits in count bubbles.
- Lit walls warm, as Apple's (205 200 196 against our 207 209 208), without a second light model
  (`plans/step6-light.md` "The values after tuning").

## Verification

Each track: static checks scoped to its crates while others work; pictures of its own views before and after, read
by the agent, with side-by-sides against Apple's for the main session. At the end, once, by the main session:
format, clippy on the workspace and the wasm target, the workspace tests; one bake of the three jobs on the server
with every check on; the views of `work/step6/views.sh`. Then the step's device round and review, as
`plans/step6-resume.md` "Left".

## T1, what was built

`plans/step6-theme.md` holds the diagnosis and every value. In at `8f10263`. Brought back, outside the style: a
SemiBold face would close most of the type-weight gap (a pinned font download, MOY's call); an icon's tint replaces
its whole colour, so a two-colour badge cannot change by night; the atmosphere's width cannot differ by night;
natural ground turns grey from zoom 11 where Apple keeps hills green (the profile carries no land cover there).

## T3, what was built

Neither lever is in. Measured on ten views (`work/step6/t3/table.txt`):

- More places (half a width left and right) gained Prague and Athens in Europe and lost seven capitals in Asia;
  wide names moved half their width read as another country's (BOSNIA AND HERZEGOVINA across the Adriatic). Two
  blocks up or down always landed on a neighbour.
- Capitals placed first showed 16 to 22 more capitals in each continent view and lost 11 to 28 country names,
  large ones among them (Spain, Turkey, Poland, Saudi Arabia).
- With T1's smaller type, Europe at zoom 4 shows 19 capitals and 35 country names as it is.
- What would show both is in the data: a country's label point placed clear of its capital. Not built.
- **In: the line gap.** A name moved off its point keeps 1 em beyond both paddings from a name of its own class on
  its line, both ways. AURELIO no longer reads as one name with VATICAN CITY; at zoom 2.6 the runs "IRELAND
  NETHERLANDS POLAND" and "SUDAN KENYA" are gone. Placing time is flat.

## T4, what was built

In `examples/land.toml` and `examples/green-menu.toml`; no Kiln code changed. Evidence, scripts and the split
archives are in `work/step6/t4/`.

- **ABU MUSA.** Overture keeps disputed areas as countries with user-assigned codes (Abu Musa XM, Tunb XN, Bir Tawil
  XT, Spratly XR, Paracel XP and nine more) and no population, prominence or capital; they took F3's zoom 0. A
  country with none of the three now comes at 6. Antarctica moves with them (Natural Earth's ANTARCTICA still names
  it from 0). Reads the column `capital_division_ids`: 946,365 bytes once, world store +2.4 MB.
- **ROMA I.** Rome's fifteen municipi are Overture neighbourhoods with 130,000 to 305,000 people, and score puts them
  above real neighbourhoods. Not built: every rule found moves places the wrong way (population over 100,000 drops
  Paris 11e to 20e but also Borough Park; parents of microhoods catch Trastevere) or is a typed list.
- **Maritime at zoom 8 near Rome.** No maritime boundary is in Lazio's tiles at any zoom; the dashed line at sea is
  the Civitavecchia ferry. The split is in: `maritime` for countries, `region_maritime` for regions; county
  maritime lines (2,721) are dropped. World borders −517,908 bytes.
- **The Tiber's dashed line.** The Tiber boat line, a `transport` ferry. The data is right; whether a ferry on a
  river is dashed is the style's.
- **Capitals after their country.** Budapest and Bratislava do have Natural Earth rows; capitals took Natural
  Earth's zoom less 2, and to zoom 3 a 64-px cell was full of country names. Capitals now come from 0 (F3's small
  ones still at 5), and to zoom 3 a cell holds 32. Capitals present at tile zooms 0 to 4: 3, 13, 72, 160, 169
  before; 43, 106, 161, 169, 169 after. World places +196,875 bytes.
- **ROCKY MOUNTAINS.** A candidate in world tiles 0 to 4 at (−108.3, 42.0); it shows at 2.3, 3 and 4 and is hidden
  at 1.5 by NORTH AMERICA and at 3.5 by Wyoming's names. The renderer's priorities, not the data.
- **Oklahoma City.** City_1 by Natural Earth (scalerank 3, 788,000). Every threshold that drops it also drops Natural
  Earth scalerank-2 cities (New Orleans, Makkah); not built.

### Lakes, rivers and main roads in `green-menu`

- Lakes were already there: a polygon of a tile pixel or more, Bracciano from 5, Vico and Albano by 7.
- A `waterways` layer from the stored `water.line`: rivers from tile zoom 5 where a stroke is 8 px long, from 7
  where 4; canals from 10. Streams cost 6.9 MB at 12 to 15 and are left out.
- Motorways from 4, trunks from 5. To zoom 8 every road is plain and on one level, so a road is one line rather
  than pieces at each bridge and tunnel: transport bytes at 6 to 8 fall by 63 to 82 per cent.
- No new download. Archives: rome-region 139,324,349 (was 138,522,141), rome 23,218,604 (was 23,204,067), world
  217,337,277 (was 217,554,205). A cool bake of the world job takes 51.3 s against 49 s; Rome's region 20.2 s.
- The style needs looks for `waterways` (river, canal) and for `region_maritime`, `region_maritime_disputed` before
  these archives draw; `tools/viewer/tiles/` holds bakes without them until then.
- The world profile gains no rivers: it holds no water today, and Overture's water would be about 27 GB to read
  (geometry 25.6 GB of 28.9 GB, every row group holding a river or lake).

### T4, the style's side and what the main session chose

- The style gains `waterways` (river, canal: the ocean's colour, 0.5 pt at zoom 5 to 6 pt at 18) and the two
  `region_maritime` looks (from zoom 8, thinner than a country's). A ferry line starts at zoom 9 and is a third
  thinner: the dashed lines along the Tiber and off Civitavecchia were ferries drawn as heavily as a border.
- Chosen by the main session, not by MOY, and told at sign-off: Antarctica and the disputed areas at tile zoom 6;
  a label cell holding 32 up to zoom 3; small capitals still at 5; the subtler ferry.
- Seen in `work/step6/finish/lazio-pair.jpg` and `europe-pair.jpg`: rivers, lakes and motorways from zoom 6 around
  Rome; capitals beside their country's name across Europe.

## T2, what was built

In at `40536d1`. Pictures: `work/step6/t2/beads.jpg`, `digits.jpg`, `walls.jpg`, `pins-now.jpg`.

- **Beads.** No line is see-through; the beads were shapes drawn over the road. A bridge is drawn after the road it
  joins, and its round end lay across it; and every segment drew a round cap at both ends. The nine road bridge
  classes end `butt`; a join is now only the outer wedge between a segment and the next (each segment reads the
  point after its own), and a cap is drawn only at a line's start and end. Street views at zooms 14.5 and 16 differ
  by 39 and 1 pixels. Left, and accepted by the main session: short ticks where one carriageway's bridge starts
  beside the other's road.
- **Bubble digits.** Every digit image is as wide as the widest, so a "1" left a hole. A digit is set by its inked
  columns, the gap is the narrowest margin of the ten, and the run is centred. Grouping uses the same width.
- **Lit walls.** A face the sun reaches also receives the sun's share from sunlit ground:
  `sun'·v·GROUND_BOUNCE·(1 − n.z)/2·sun.z`, with `GROUND_BOUNCE` 0.5. A sunlit wall goes from 206 209 208 to
  211 212 210 by day; roofs, shade and ground are unchanged. Apple's warmth (R over B by 9 at 205) is out of reach
  while a roof is exactly its colour and shade is unchanged: the lit increment is the wall's colour times one
  number, so hue moves only with brightness.
- **Icon tint.** Not changed. A tint replaces an image's colour; multiplying instead would leave today's white
  icons as they are and let a badge dim by night, with its glyph taking the tint too.
- Frame time at Rome zoom 16 tilt 60 is flat (6.4 ms against 6.35).
- **Pins over pins, flat.** Groups were measured between places, but a pin's picture hangs above its place and a
  bubble sits on it, so a bubble north of a pin covered it. Spacing is now the two sizes plus twice the distance
  between the two pictures' centre offsets, which holds at any bearing; and a group that becomes a bubble or grows
  is checked again against the groups already settled at its level. Cost, chosen by the main session: a pin within
  about 58 pt of a bubble joins it, so central Rome at zoom 12.5 shows 83 bubbles and no lone pin (was 95 and 9);
  at zoom 11, 35 and 1 (was 38 and 2). `work/step6/t2/pins.jpg`.
- **Pins over pins, tilted.** Not built: groups are made for a flat camera, and perspective piles far pins up.
  Choosing each group's level by its local zoom would fix it and make groups split and merge with tilt; hiding a
  covered pin breaks "every venue is counted". The owner's.

## The last look, and what it changed

All 64 stills of `work/step6/views.sh` were read once after the tracks (`work/step6/final/`, four sheets there).
The round's checks hold: no beads, even digits, no bubble over a pin in a flat view, rivers and motorways at
regional zooms, capitals beside country names, no disputed-area names at low zoom. Three faults it found are fixed:

- **Road shields.** A code is given 0.3 em clear of the icon's sides, but the trunk hexagon's slanted ends reached
  further in than that at the text's corners, so "SS578" was cut. The slant is 3.5 pt, was 7.
- **Peak heights.** The height is drawn on the peak's icon, which carried a mountain glyph, in the label's brown
  with its halo. The icon is a plain plate now, and a code on an icon is drawn without an outline, in the outline's
  colour where the label has one. A main-session rule: `plans/look.md` "Labels" gains it at the sign-off, if MOY agrees.
- **Bubble digits** in the demo venue art were seven-segment strokes; they are drawn from the look's own bold face.

Seen and left: pins pile up in tilted views (above); a long bilingual name of a point of interest wraps to eight
lines; Overture names Bogotá "Bogotá ciudad"; `v_lc_rome8`'s strip at the left edge is the edge of Rome's archive.

## T6, pins regroup with tilt

MOY, 29 November 2026, asked whether groups should follow how crowded pins are on screen, splitting and merging
with tilt as Apple's do: "Yes, build it the way Apple does".

- Tried and not kept: cutting the tree by tilt. A level of the tree is a factor of two in spacing, and a group
  opens whole or not at all, so both a local zoom (the camera's zoom plus log2 of the ground's scale at the place)
  and an exact on-screen test of each group's children merged the middle of the screen: thirty lone pins in `o12`
  became three, then one.
- **In: a pass on screen, over the cut the zoom makes**, as MapKit clusters. In the tree's rank order, an item
  whose picture overlaps a kept one by more than 2 px joins it; the keeper becomes a bubble at its own place with
  the summed count, and is checked again until nothing changes. A merged pair stays merged until the two clear by a
  tenth of the smaller picture's side. An item takes part when its picture touches the screen. Joining and leaving
  slide and fade as a zoom's split does. A tap on such a bubble flies, keeping tilt and bearing, to the zoom where
  its members clear each other. Only `crates/mosaic/src/pins.rs` changed.
- It runs in a flat view too: at a half zoom the tree's spacing is half a zoom short, and `o06` had two real
  overlaps, now merged. Chosen by the main session.
- Measured, before to after (lone pins, bubbles, overlapping pairs): `o09` 18, 2, 4 to 12, 5, 0; `o10` 10, 1, 1 to
  8, 2, 0; `o11` unchanged; `o12` 30, 6, 17 to 12, 13, 0; `o05`, `o07`, `o08` pixel-identical. Venues counted are
  the same in every view. The frame at `o12` is flat (5.9 ms). `work/step6/t6/tilt.jpg`.
- Left: a picture may still be asked for a pin the pass absorbed; the tap's flight is reasoned, not run in an app.

## T7, the world's rivers and lakes from Natural Earth

MOY, 29 November 2026. Overture's water has every river in full, in pieces, with no rank; reading it for the world
is about 27 GB. Natural Earth holds the major rivers and lakes, generalized and ranked. Asked whether to use it at
world zooms and Overture from regional zooms inward: "Yes, go with Natural Earth for world zooms". This is the
second-source rule's case (`plans/step6.md` "Settled with MOY" 11): Overture lacks the rank. It replaces, for world
zooms only, the earlier "lakes and rivers from Overture".

Names fixed before the build:

- Files, from the pinned release Kiln already fetches: `10m/physical/ne_10m_rivers_lake_centerlines.zip` and
  `10m/physical/ne_10m_lakes.zip`. One scale; each feature's own `min_zoom` says when it shows.
- Datasets: `natural_earth.line` for the rivers, and the lakes as real polygons in `natural_earth.polygon`. Only
  lake polygons are stored as geometry; the marine and region polygons stay label-only, as `label_only` keeps them
  today, and the store's growth is measured.
- The shapefile reader gains the line shape.
- Layers and classes: the ones `examples/green-menu.toml` and the style already have for Overture's water, so the
  style gains no new look: rivers are class `river` of layer `waterways`; lakes take green-menu's water layer and
  class. A large lake's name takes green-menu's water-name layer and class.
- `examples/land.toml` (zooms 0 to 6): rivers and lakes from Natural Earth at every zoom. `examples/green-menu.toml`:
  Natural Earth below tile zoom 5, Overture from 5 as built in T4, so a tile never holds both.

Owns the Kiln crates, `examples/*.toml`, the water entries of `examples/look/style.toml` if a width or zoom stop
needs a value below zoom 5, and the server. Not `crates/mosaic/`.

Checked by: format check on its files, clippy and tests of the Kiln crates; on the server one ingest and bake of
the three jobs with every check on, sizes and times against `f0635ca`'s; pictures of North America, Europe, Africa
and Asia at zooms 2 to 5, the hand-off at Rome's region at zooms 4, 5 and 6, day and night.

## The SemiBold face

MOY, 29 November 2026, asked whether to fetch one more weight of Noto Sans from the pinned source: "Yes, fetch the
SemiBold". `NotoSans-SemiBold.ttf` (431,500 bytes, pinned by hash in `tools/look/fonts.txt`) and a face
`semibold` (weight 600; scripts without the weight keep their bold files). City, capital, district, neighbourhood,
landmark and point-of-interest names use it; countries, regions, continents, roads and shields stay bold.
`work/step6/font/semibold.jpg`.

## Streams

MOY, 29 November 2026, asked whether to add streams from zoom 12 inward for about 6.9 MB more in Rome's regional
archive: "Yes, add the streams". Class `stream` of layer `waterways` in `examples/green-menu.toml`, tile zooms 12
to 15, from the stored `water.line`; its look in the style is the river's, thinner. Built with T7, which owns the
profiles and the server; the archive's growth is measured.

## T8, Apple's warm walls

MOY, 29 November 2026, told that matching Apple's sunlit walls means the sun's colour reaches the whole building,
so a roof is no longer exactly the style's roof colour but very slightly warm by day, and asked whether to go for
it: "Yes, go for Apple's warmth".

- Today the light is normalised per channel so that a flat roof in full light is exactly its colour; a lit wall is
  then the shaded wall plus the wall's colour times one number, and its hue cannot move without its brightness
  (T2). Built: the normalisation keeps a roof's brightness, not its hue, so the sun's and the sky's colours show:
  sunlit faces warm, shaded faces cool. One light model; no second path.
- Targets, from Apple's captures at Rome zoom 16 tilt 60 (`plans/step6-light.md` "The values after tuning",
  `work/step6/light-tune/`): a sunlit wall near 205 200 196 (red over blue by about 9), a roof within 3 levels of
  today's brightness and no more than 4 warm, shade and ground in shadow within 3 levels of today's. By night the
  picture is within 2 levels of today's everywhere.
- Owns `crates/mosaic/src/shader.wgsl`, the lighting part of `gpu.rs`, and the `[light]` values and the `sunlight`
  and `skylight` colours of `examples/look/style.toml`. No new style entry unless the model needs one, and then
  it is brought back first.
- Checked by: scoped clippy and the wasm target, `cargo test -p mosaic`, every shader entry point translating to
  GLSL ES 3.00, the patch table before and after by day and night, the frame time at Rome zoom 16 tilt 60, and a
  before, after and Apple sheet.
- Starts when T6 is in, since both build the same crate.

### T8, what was built

- The light on a flat roof is normalised by its luminance, one number, where it was normalised channel by
  channel (`Light::lighting` in `crates/mosaic/src/light.rs`): a roof keeps its brightness and takes the hue of
  the sun and sky together; sunlit faces lean warm, shaded faces cool. The old model is the case of a neutral mix,
  and the night colours are that case.
- The ground's shade is still relative to open ground, channel by channel (the `darken` shader), so sunlit ground
  and roads are exactly their colour whether or not a building is in view. The uniform did not grow.
- Day `sunlight` `#ffe0ab`, `skylight` `#ebf1fa`; night `#fffaf2`, `#e3e4e8`. `[light]` is unchanged.
- Rome zoom 16 tilt 60 by day, before to after: roof 228 229 231 to 231 229 227; a clean sunlit wall 205 204 204 to
  208 204 200 (red over blue by 8; Apple's 205 200 196); shaded wall 174 180 190 to 175 180 188; ground in shadow
  and sunlit ground unchanged. By night every patch is within 1 and no pixel moves more than 2. The frame is flat
  (6.3 ms). `work/step6/t8/walls.jpg`, `walls-night.jpg`, `edge.jpg`.
- Left: the wall is 3 levels brighter than Apple's; only the sun's elevation moves that, with the shadows. Dusk,
  between the two colour sets, was not looked at.

## The Deflate level

MOY, 29 November 2026, told that the default level baked the world 31% faster for an archive 0.8% larger (measured
before land cover) and asked whether to switch: "Yes, switch to the default level". Built after T7, which owns the
Kiln crates until then, and measured again on the three jobs, cool.

## T7, streams and the Deflate level: what was built

- **Natural Earth water.** `ne_10m_lakes.zip` and `ne_10m_rivers_lake_centerlines.zip` (4,429,192 bytes fetched).
  The shapefile reader has the line shape; rivers go through the path Overture's lines take (cut, rejoined, 0
  border ends unpaired); only lake polygons are stored as geometry. `examples/land.toml` gains `water`,
  `waterways` and `water_names` at zooms 0 to 6; `examples/green-menu.toml` reads Natural Earth to tile zoom 4 and
  Overture from 5 (`has(min_zoom)` tells them apart). A river or lake shows one zoom before its `min_zoom`; a
  lake's name at its `min_label`.
- **Lake names.** Natural Earth's language columns hold stems for lakes ("Superior", "Chad", "Nyanza" for
  Victoria) in en, es, fr, it, pt, tr and more, 428 of 745. A lake is named as Natural Earth prints it, by `name`
  only. Cost, chosen by the main session: below tile zoom 5 a reader of Chinese or Russian sees "Lake Baikal".
- **Measured.** World store 6,451,852,359 to 6,509,740,348 bytes (+57.9 MB, 44.7 MB of it the rivers once cut for
  the store's cells; accepted as the one path for lines). World archive at the old level 217,337,279 to
  221,165,813. The Nile, Amazon, Mississippi and Danube are in tiles from zoom 1, the Volga from 2; the Great
  Lakes, Victoria, Tanganyika, Baikal from 0. The Caspian is a hole in Overture's land, as before.
- **Streams.** Class `stream`, tile zooms 12 to 15. Rome's region archive +2.6 MB (the waterways layer's raw
  bytes 1.8 to 7.3 MB), Rome's +0.13 MB.
- **Deflate.** The tile encoder uses the default level (`crates/tessera/src/codec.rs`). World, cool, twice each:
  bake 53.2 s to 36.1 s (−32%), CPU 356 s to 228 s, archive 221,165,824 to 223,328,220 (+0.98%). Rome's region
  +1.66%, Rome +1.78%.
- **Final archives:** world 223,328,189, rome-region 144,257,242, rome 23,767,249, baked at this commit.
- The style: `stream`; rivers 0.7 pt from zoom 3; lake names from zoom 3 at priority 78 (was 58), above towns, so
  Victoria, Albert, Turkana and Tanganyika show at zoom 4.5. Chosen by the main session.
- **Found, not from this work, and fixed:** the world ingest with `verify = true` failed on the code before T7
  as well: `division_area.polygon: 351199775 twin segments, 4452 keep-zoom mismatches`; the world had never been
  ingested with `verify`. A diagnostic ingest printed every one: 2,217 segments, 4,300 of the mismatches in New
  Zealand, none on the antimeridian, and each the same vertex marked as a pin in its neighbours and as a ring's
  own fallback anchor in a sliver ring that walks the border segment there and back. Both are kept at every zoom,
  so no tile was wrong; only smoothing would tell them apart. Fixed at the source, not in the check: a ring that
  walks a twin segment more than once pins both its ends (`twins` in `crates/ingest/src/shared.rs`). The world
  ingest with `verify` now passes with 0 mismatches over the same 351,199,775 segments, in 435 s; the store is the
  same size and Rome's region store is byte-identical.
- **The Great Lakes' names.** Not placement: a view reads tiles of zoom `floor(zoom + log2(cos lat))`, so at
  latitude 46 a view at 3.5 reads zoom-2 tiles, and a lake's name entered the tiles at its label zoom, 3. Lake
  names now enter one zoom earlier (`max(floor(min_label) - 1, 0)`); the style still shows them from view zoom 3.
  Simulated in the renderer before the rebake: ten more lake names in that view (Superior, Huron, Winnipeg, Great
  Salt Lake among them), Rocky Mountains lost; Michigan, Erie and Ontario stay behind Chicago, Detroit and Toronto,
  which is the priority order as meant.

## The eight cities without a Natural Earth match

MOY, asked about matching them by name within 25 km: "What's the most elegant solution? I don't want quick
hacks!" So the join stays exact, by Wikidata id, and the cause was looked up in the data (a diagnostic world
ingest, not kept):

- Of the 591 unmatched ids, 469 are on no Overture division row at all and 122 only on a row that is not a
  locality (86 counties, 9 regions, 11 neighbourhoods and others).
- The eight: Overture's city row carries a different Wikidata item than Natural Earth's for Santiago, Lima,
  Monterrey, Guadalajara and Perth (the city proper against the urban area); Kinshasa's id is on its region row;
  Auckland's city row has no id; Brasília's city row is named Plano Piloto, with Brasília as its English name.
- None needs the join: Santiago, Lima, Kinshasa and Brasília are capitals and are in the tiles from zoom 2;
  Perth and Auckland are first cities from 2, Guadalajara and Monterrey from 3, on Overture's own population.
- Nothing built. Natural Earth question 2 is closed: no name match.

## MOY's answers of 29 November, second round

Each asked alone, with the main session's advice; the words are MOY's.

- **Capitals before their country's name** in a continent view (16 to 22 more capitals for 11 to 28 fewer country
  names): "Yes, keep it as it is". The country name stays first.
- **Small cities at the continent** (Natural Earth question 3; Saskatoon, Regina, Boise, Mexicali, Laredo beside
  the large cities): "Yes, thin them out". The small ones arrive one zoom later.
- **Night streets up close** darker than the ground, as Apple's, with a second set of night road colours from zoom
  16, at a small cost in Elegance: "Yes, match Apple's night streets".
- **Rome's municipi** named among neighbourhoods, with no clean rule to hide them: "Yes, leave them".
- **Oklahoma City** as large as Atlanta, by Natural Earth's rank: "Yes, leave it".
- **Place badges the same colour by day and night**, asked whether they bother him: "No, leave them". The tint
  stays a replacement.

## T9, fewer small cities at the continent

MOY: "Yes, thin them out". Seen at `-105,40,3.5` against Apple's `a03` and `a16`: Apple shows only large cities
there (Vancouver to San Diego, Las Vegas, Phoenix, Salt Lake City, Albuquerque, Calgary, Edmonton, Winnipeg,
Minneapolis, Kansas City, Chicago); ours adds Saskatoon, Regina, Victoria, Boise, Fresno, Oxnard, Mexicali,
Tucson, Hermosillo, Tulsa, Corpus Christi, Jackson. In that window tile zoom 3 holds 25 `city_1`, 46 `city_2`
and 15 `city_3`.

- The rule, in both profiles' `places` layer: a locality with a Natural Earth row that is not a `city_1` enters
  the tiles at Natural Earth's zoom less 1 (was less 2); a `city_1` stays at less 2. `place_min_zoom.city_2`
  becomes 4 (was 3), so a `city_2` without a Natural Earth row waits with the others.
- Nothing else moves: classes, ranks, sizes, capitals.
- Owner: the main session (profiles, the three bakes on the server).
- Check: tile zoom 3 over North America holds no `city_2` or `city_3`; pictures at `-105,40,3.5`, `-105,40,4.5`
  and `12,44,4` and `12,44,4.6` against `a03` and `a16`; the 64 final views reshot.

## T10, night streets darker than the ground up close

MOY: "Yes, match Apple's night streets". Apple by night: streets lighter than the ground at zoom 14 (`a07`,
5A607E on 455266) and darker from about zoom 17 (`a10` 2E3440, `a13` 2F3541 on ground 3F5262). Ours are lighter
at every zoom.

- Style only, `examples/look/style.toml`. A line's `colour` already takes zoom stops of colour names.
- Four new colour names, fixed: `road_close`, `road_close_edge`, `minor_close`, `minor_close_edge`. By day each
  equals its far twin (`road`, `road_edge`, `minor`, `minor_edge`), so day pictures do not change. By night they
  are Apple's dark street tones.
- The road classes drawn in `road` and `minor` (and their bridges) take `[[z0, far], [z1, close]]` for fill and
  edge; `z0` and `z1` are read off `a08`, `a09`, `a10`. Motorway and trunk change only if Apple's captures show
  them dark too; tunnels do not change.
- Street names must still read on the dark streets; their night colour or outline moves only if they do not.
- Check: day stills byte-identical before and after; night stills at zoom 14.5, 16, 17 and 18 against `a07`,
  `a09`, `a10`, `a13`, patch colours listed.

### T10, what was built

Style only. By night a street's fill and edge blend from the far colour at zoom 15.5 to the close one at 17:
Apple's `a08` (zoom 15) still has light streets, `a09` (16) is mixed, `a10` (17) is dark.

- Night values: `road_close` 2E3441, `road_close_edge` 262B36, `minor_close` 303643, `minor_close_edge` 272C37, on
  a ground that renders 384A5C (Apple: 2B313D to 2E3440 on 384A60). The edges are the builder's choice, a little
  darker than the fill; Apple's were not sampled.
- Classes: primary, secondary, tertiary, residential, living street and service with their bridges; a pedestrian
  street's edge only (its fill is its own colour). Motorways and trunks stay light, as the Bay Bridge does in `a08`.
  Tunnels and label colours unchanged; street names read on the dark streets.
- Day stills at 14.5, 16, 17 and 18 are byte-identical before and after. Picture: `work/step6/t10/night.jpg`.

### T9, what was built

The rule as planned, in both profiles; the three jobs rebaked (`world.pmtiles` 222,974,280 bytes, `rome-region`
144,257,221, `rome` 23,767,172).

- Tile zoom 3 over North America: 46 `city_2` and 15 `city_3` before, none after in the United States' window.
  Worldwide tile zoom 3 keeps 11 `city_2` and 21 `city_3`, all places Natural Earth shows early in empty country
  (Anchorage, Fairbanks, Juneau, Nuuk, Yellowknife, Murmansk, Yakutsk, Lhasa, Darwin, the Antarctic stations);
  Apple's `a16` names Anchorage, Fairbanks and Juneau at that distance too.
- `-105,40,3.5` shows only large cities, as `a03` and `a16` (137 names shown before, 120 after); at 4.5 Boise,
  Billings, Cheyenne, Sioux Falls and Amarillo arrive in the small size. Europe at 4 shows capitals and the
  largest cities; Lyon's neighbours, Venice, Florence and Genoa arrive by 4.6.
- Pictures: `work/step6/thin/ours-before.jpg`, `after.jpg`. The 64 final views were reshot and the sheets rebuilt,
  with a night sheet (`work/step6/final/sheet-night.jpg`).

## Measured for MOY: relief's weight and green ground at city zooms

Scratch bakes on the server, removed after; nothing built.

- **Relief's weight.** The world archive without its relief layer is 42,354,709 bytes against 222,974,280 with it:
  relief is 180.6 MB, 81% of the archive, about 33 kB a tile over 5,461 tiles (zooms 0 to 6, 256 cells). Rome's
  region: 2.0 MB of 144.3. Relief twice as fine (512 cells, or one zoom deeper) is four times the bytes: about
  540 MB more for the world archive. `tessera::MAX_CELLS` is 256 and "256 relief cells" is settled with MOY, so
  finer relief reopens that. Heights are stored to the metre with planar prediction and Deflate; whether a coarser
  height step at far zooms would shrink it was not measured.
- **Green ground at city zooms.** Overture's land use cannot mark the built-up ground: with `residential` and
  `developed` as an `urban` class (rome-region +5.3 MB, 3.7%), the suburbs are covered and Rome's historic centre
  is not (`work/step6/measure/t_z12.jpg`, urban in orange). The data that holds it is Overture's `land_cover`
  (from ESA WorldCover, with a tier for zooms 8 to 15): 128 files, 109,055,329,537 bytes worldwide in release
  2026-11-18.0. Not downloaded; a read of Rome's region needs MOY's word.

### MOY's answers on the two measurements

- **Relief.** Asked whether the experiment on a coarser height step was needed, the main session advised against
  it and against finer relief: "Yes, leave relief as it is". Relief's depth stays a profile number.
- **Green ground at city zooms.** Asked to read Overture's land cover for Rome's region only, stopping at 1 GB of
  download: "Yes, download Rome's region".

### Green ground at city zooms, measured on Rome's region

Overture's `land_cover` for Rome's region: 82 MB downloaded, 46 MB in the store (every class). Scratch store and
archives removed after; the pieces stay in the server's cache.

- Every class at tile zooms 7 to 13: rome-region 144,257,221 to 184,645,701 bytes (+40.4 MB, 28%).
- Only `urban`, tile zooms 9 to 13: 148,322,245 bytes (+4.1 MB, 2.8%). Land stays green at every zoom and the
  built-up ground is painted grey over it, fading in from zoom 9 to 11; past zoom 13 the same shapes are
  stretched. Rome's centre and suburbs are grey, the countryside green, at zooms 10 to 15
  (`work/step6/measure/green.jpg`, before on the left; the test style is `work/step6/measure/m-style-lc.toml`).
- The renderer already draws a layer's last zoom beyond it (Daylight's cover, baked to 6, was what painted the
  ground grey at 12), so the look needs no renderer change: one profile layer and the style's fills.
- The world: 128 files, 109 GB to read in a full ingest. Not measured beyond Rome's region.

## T11, green ground at city zooms

MOY, shown `work/step6/measure/green.jpg` and the four trade-offs (archive +2.8% on Rome's region, a 109 GB read
in a full world ingest): "Yes, build it".

- Names, fixed: profile layer `built`, class `built`, from `land_cover.polygon`.
- Ingest default: `land_cover.polygon` keeps only `subtype == 'urban'`, so the store holds what is drawn.
- `examples/green-menu.toml`: layer `built` after `cover`, tile zooms 9 to 13, each feature within its
  `cartography` zooms, merged, tolerance 0.1 px. `examples/land.toml` does not change (zooms 0 to 6).
- `examples/look/style.toml`: `earth` and `cover` fills no longer turn to `ground` at zoom 11 (land stays `land`,
  snow and ice stay snow); `built` is `[[9, "land"], [11, "ground"]]`, so the city's grey fades in where the land
  turned grey before. Past tile zoom 13 the renderer draws the zoom 13 shapes, as it does for `cover`.
- Owner: the main session. Server: rebuild `kiln`, run rome-region and rome; run world to see its store stays
  current.
- Check: format, clippy, tests; Rome by day and night at zooms 10, 11, 12, 13, 15 against the measured picture
  and Apple's `a06` and `a18`; the final views reshot.

### T11, what was built

As planned. Format, clippy (workspace and wasm) and the 40 tests pass.

- Store: `rome-region` 389,809,495 to 392,614,352 bytes; its `land_cover.polygon` is 2.7 MB with only `urban` kept
  (46 MB with every class). No new download: the pieces were in the cache from the measurement (82 MB).
- Archives: `rome-region.pmtiles` 148,322,247 bytes (+4.07 MB, 2.8%), `rome.pmtiles` 24,544,150 (+0.78 MB, 3.3%).
  The world's store stayed current and its archive is 222,974,383 bytes (103 more; its profile did not change).
- Day stills at zooms 11, 12 and 13 are byte-identical to the measured picture. By night the countryside is teal
  and the built-up ground slate, as Apple's `a06` (`work/step6/t11/green.jpg`, day left, night right, zooms 10,
  11, 12, 13, 15).
- Snow and ice no longer turn to the ground's grey at zoom 11; they stay snow.
- A world archive baked with `land.toml` alone has no `built` layer, so its land is green at every zoom.

### Lake names in other languages below tile zoom 5

Natural Earth's lakes carry only its own `name`, so a reader in Arabic or Japanese sees Latin lake names far out and
their own language from tile zoom 5. Joining them to Overture's names needs a world read of Overture's water.
MOY: "Yes, leave it as it is".

## The device round, 29 November

Run at `801097f` plus the note on lake names; nothing in the code changed after it.

- **Builds.** `tools/viewer/build.sh`, `sdk/swift/build.sh`, `xcodebuild` of the iOS demo for the simulator and
  `gradle -p tools/demo/android assembleRelease` all pass; clippy passes on the wasm, iOS simulator and Android
  targets. The wasm module is 6,834,049 bytes (step 5: 6,692,694). `libmosaic_android.so` is 7,912,944 bytes as
  cargo writes it and 4,550,848 stripped in the package (step 5 recorded 6,276,080).
- **Views**, the same five everywhere: the globe at `-112,38,1.5`; the continent at `-105,40,3.5`; Rome tilted at
  `12.4823,41.8986,16,30,55`; Rome by night at `12.4922,41.8902,17,120,60`; Rome at `12.48,41.89,12`.
- **Web**, WebGPU and WebGL2: every view draws and the two look the same by eye (not compared pixel by pixel); a
  pan across the antimeridian and a zoom to 6 show no seam. The only console lines are the venues' test pictures
  (`chain-none` missing, `chain-wrong` the wrong size), which are meant.
- **iOS simulator** (Metal): every view draws; a two-finger drag tilts and the pins regroup without overlap; no
  error in the log. Sheet: `work/step6/devices/ios/sheet.jpg`.
- **Android emulators**: Android 37 on GLES and Android 36 on Vulkan draw every view as the Mac does, with no
  panic or wgpu line in the log. Under `-gpu swiftshader_indirect` the Vulkan emulator drew dark, saturated
  colours (land 67953E for A9C987); with `-gpu host` the same build on Vulkan is right (AAC987), so it is the
  software Vulkan's presentation, not the renderer. Sheets: `work/step6/devices/android/sheet.jpg`, `host.jpg`.
- Not checked: frame times on devices (the demos print none), the stars at the same pixels across backends, a
  real phone.
