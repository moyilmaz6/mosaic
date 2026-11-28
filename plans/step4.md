# Build step 4

The working plan for step 4 of `plans/mosaic.md`: labels in every script, and language order. MOY sees a readable
map.

This file decides nothing. Decisions live in `plans/mosaic.md`, `plans/tessera.md`, `plans/look.md`, `plans/sdk.md`
and `AGENTS.md`; where this file differs, they win. It says how step 4 is built, who builds which piece and how it is
checked. Anything it does not cover goes back to the main session, never assumed. `plans/step1.md` to
`plans/step3-followup.md` hold what steps 1 to 3 built and learned; this step keeps all of it. Step 4 is built and
signed off (below). Every rule here that is not quoted from a north-star file is this plan's design.

## Settled with MOY

On 28 November 2026:

1. Outside code for drawing text: HarfRust and Skrifa come in, with the 12 packages listed under item 1 below. MOY:
   "yes bring them in, HarfRust and Skrifa".
2. Which names show: the zoom table of item 2 below is written into the profiles and the look as starting
   values. It is config, not built in. Other businesses and landmarks, airports and stations, and ocean names on
   the globe are not in this step; each can be added as a profile layer with its data. MOY: "yes go with that".
3. The download: Overture's `division` place points for the whole world may be fetched on `playbox`, one file of at
   most 0.59 GB, taking total downloads to at most 9.97 GB. MOY: "sure".
4. Fonts: Noto Sans for every script is downloaded for building and checking this step, as the recommended column
   of item 4 below. MOY: "if you go with the column one first for testing and checking out everything later on, we
   can make changes". Which fonts a shipped app carries is not decided. MOY wants the app to choose them: "on
   deployment, let me choose it through SDK", "even 20 megabyte and 30 megabyte, those are even high", and "most of
   our users are going to be in EU". The design already works that way: fonts are files in the look folder the app
   sets, nothing is built in, and each file loads only when its script first shows.
5. Languages and made spellings: MOY wants no effort spent here now: "we don't have to optimize that right now",
   "Just don't invest too much into it". So, chosen by the main session and not by MOY: the profiles start with
   the 19 languages of item 5 below, which is config. The made Latin spellings are not removed, since MOY has not
   given them up: `[transliteration]`, `transliterate()`, `script()`, `name_script` and
   `examples/transliteration.toml` stay as they are. No profile on this branch uses them and this step's label
   layers do not either, so names come from Overture only. Using them for labels is a change in Kiln and a
   re-bake; Tessera, Mosaic and the SDKs would not change.
6. Pins and names: a pin is an overlay and always draws on top. MOY: "Oh so pin is overlay right? So why not
   that?" Not asked of MOY, chosen by the main session: a map name that a pin, a bubble or a venue name would
   partly cover is not drawn, so no word is cut ("Placement").
7. Added by MOY, not in the first draft: venue names under their pins. MOY: "we should have the name of the place
   under the pin when we zoom close in", then "yes add venue names under pins". The design is "Venue names" below.
   Its details are the main session's, and the zoom they show from is the look's `size` entry.

8. The sign-off (item 7 below), after the build, the checks, the review, the follow-up and the pictures. Asked
   "may I write step 4 as built into the three north-star files and mark the step done?", MOY: "Yes, you can."
   The label layout is in `plans/tessera.md` "Labels" under "Field widths", the style entries in `plans/look.md`
   "Labels", "Fonts and icons" and "Venue names", and `languages` and a pin's `title` in `plans/sdk.md`.

Step 4 is done. `plans/step4-followup.md` holds the review's fixes, what was seen after them and what MOY settled
after the build. Open, and none of it blocks step 5:

- Nothing is checked on a real phone: how sharp small text is, the frame rate, device fonts on an iPhone, and the
  ragged road edges seen only on the Android emulator that draws with GLES. MOY: "I'll just test it out later".
- Which fonts a shipped app carries is MOY's choice and not made (4 above).
- Not asked of MOY and left as they are: a peak's height has no unit, shields look the same by night, and river
  lines carry almost no translated names in Overture.

## Waiting on MOY

Asked one at a time, in this order: each one blocks more work than the next.

1. **Outside code for drawing text.** To draw names in every script, letters must become the right shapes. Arabic
   letters join to their neighbours. Hindi letters change order and merge. Chinese, Japanese and Korean draw the
   same character differently. Hebrew and Arabic read right to left, even when a number sits in the name. HarfBuzz,
   the engine inside Chrome, Android and most apps, has done this for twenty years.
   - Recommended: bring in HarfRust (HarfBuzz's own Rust version, by HarfBuzz's authors) and Skrifa (Google's font
     reader, used in Chrome), plus two small crates of Unicode's own tables: which way each letter reads
     (`unicode-bidi`) and which script each letter belongs to (`unicode-script`).
   - It adds 12 packages to `Cargo.lock` (checked on 28 November 2026 against this workspace, see "Facts"):
     `harfrust`, `skrifa`, `read-fonts`, `font-types`, `unicode-bidi`, `unicode-script`, and six small ones that
     HarfRust and the font reader need from Unicode's ICU4X project: `yoke`, `yoke-derive`, `zerofrom`,
     `zerofrom-derive`, `synstructure`, `stable_deref_trait`. Turning their optional features off removes none.
   - HarfRust's newest release is from 27 November 2026 and Skrifa's from 10 November 2026. rustybuzz and
     ttf-parser have had no release since November 2024.
   - Turning outlines into GPU images, laying names out, and choosing which names show are our own code.

   | Trade-off | Recommended: HarfRust and Skrifa | rustybuzz and ttf-parser | Our own | Each platform's own text engine |
   | --- | --- | --- | --- | --- |
   | Efficiency | 12 packages (checked); the web module grows (not measured) | 8 packages (checked); about the same size | No packages | No packages; one picture per name, drawn again for each size |
   | Performance | A name is shaped once in microseconds and kept; each letter's image is made once | The same | Not reachable in this step | Each new name is drawn by the platform, then uploaded. Fast on iPhone, slowest on the web |
   | Accuracy | HarfBuzz's shaping for every script; the same pixels on every platform | The same rules from HarfBuzz's older port, last released in November 2024; fixes since then went into HarfRust | Joining, Indian scripts, Thai, Khmer, Myanmar, CJK forms and mixed directions each take years of font fixes. Apple's quality is out of reach | The best shaping on each phone, but different on each platform. Names cannot follow a curved road in Arabic or Hindi on the web, nor on Android 10 and 11 |
   | Elegance | One font reader for shaping and outlines; look fonts and device fonts take one path | One font reader | All ours, tens of thousands of lines | Three text stacks outside the core, and a fourth for `mosaic shot` |

2. **Which names show, and at which zooms.** Pins show from zoom 4 in the demos. Recommended:

   | Camera zoom | Names shown |
   | --- | --- |
   | 0 to 3 | Countries |
   | 4 to 6 | Countries, capitals and the largest cities; states and provinces of large countries |
   | 7 to 9 | Regions, cities and towns by size; seas and large lakes |
   | 10 to 12 | Towns, villages and districts; rivers, lakes and large parks; motorway and main road numbers |
   | 13 to 15 | Neighbourhoods, street names, parks, peaks with their height |
   | 16 and closer | Every street name |

   Not shown in this step:
   - Other businesses and landmarks (Overture's places), so partner venues are the only businesses on the map.
   - Airports and stations.
   - Ocean and sea names on the globe. They sit in Overture's water files. Reading them for the whole world means
     downloading most of those files, many gigabytes (not measured).

   | Trade-off | Recommended | Also other businesses and landmarks |
   | --- | --- | --- |
   | Efficiency | Labels add an estimated 10 to 30% to the archives | A new download of Overture's places for Rome's region (not measured), and more tile bytes |
   | Performance | A few thousand candidates in a city view | More candidates to place each time |
   | Accuracy | The names people use to find their neighbourhood; partner pins stand out | Closer to Apple's busy map; other businesses compete with partner pins |
   | Elegance | One label kind serves every row | The same kind, two more profile layers |

3. **One download: Overture's place points for the whole world.** Country, region, city, town and neighbourhood
   names, with how important each place is, come from Overture's `division` points.
   - None of that data is downloaded yet.
   - Overture's catalogue (read on 28 November 2026) lists it as one file of 585,785,557 bytes (0.59 GB), with
     4,714,501 places. Ingest reads only the columns it needs, so the download is at most that.
   - That takes total downloads from 9.38 GB to at most 9.97 GB, inside the 10 GB rule.
   - Everything else this step reads for Rome's region is already downloaded (checked).

   | Trade-off | Recommended: download the place points | Not downloading |
   | --- | --- | --- |
   | Efficiency | One download of at most 0.59 GB; the world store grows an estimated 0.3 to 0.6 GB | Nothing new |
   | Performance | The world ingest runs a few minutes longer | None |
   | Accuracy | Every place name from one source, with Overture's importance and its names in every language | Country names only, placed inside each country's shape; no city, town or neighbourhood names anywhere |
   | Elegance | One source for every place name | Two sources for countries and none for cities |

4. **The fonts our look ships.** A web page cannot use the fonts installed on a computer, so on the web every
   script needs a font file in the look. Recommended:
   - Google's Noto Sans family. It is free, under the SIL Open Font Licence, and covers every script.
   - Regular and bold for every script the world map's names use, and italic for Latin water names.
   - About 50 MB in all, of which about 40 MB is the one font for Chinese, Japanese and Korean (19 MB per weight).
     Sizes are estimates until read from the release pages.
   - On the web each file loads only when its script first appears.
   - The device's own fonts stay the last resort for anything the look lacks.

   | Trade-off | Recommended: Noto for every script | No fonts in the look | Noto without Chinese, Japanese and Korean |
   | --- | --- | --- | --- |
   | Efficiency | About 50 MB in the repository's look folder, kept out of git; a web user downloads 19 MB the first time a CJK name shows | Nothing | About 10 MB |
   | Performance | The first CJK name on the web waits for its file | Nothing waits | Nothing waits |
   | Accuracy | The same letters on every platform; every script on the web | iPhone shows Apple's own fonts, the Apple Maps look; Android shows Google's; the web shows no names at all | No CJK names on the web |
   | Elegance | One look everywhere | One look, but the web cannot use it | One look, a gap on the web |

5. **Which languages the maps carry.** The app picks a language order, and a name shows in the first language that
   has one, otherwise in its local form. Recommended:
   - 19 languages: English, Arabic, Chinese (simplified and traditional), Dutch, French, German, Hebrew, Hindi,
     Italian, Japanese, Korean, Polish, Portuguese, Russian, Spanish, Thai, Turkish, Ukrainian.
   - MOY may want the list the app itself is offered in.
   - Names come only from Overture. The old pipeline made up English spellings for Bulgarian, Ukrainian, Greek and
     Cypriot names that had none. Recommended: drop that, so such a place shows its local name.

   | Trade-off | Recommended: 19 languages, Overture's names only | English only | Every language Overture has (1,004 keys, some not languages) |
   | --- | --- | --- | --- |
   | Efficiency | Bytes only where a name exists: an estimated 0.1 to 0.3 MB per language on the world map, less on Rome's | Smallest | Large and mostly unused |
   | Performance | No cost when switching language: no new tiles | The same | The same |
   | Accuracy | Readers of 19 languages see their own names where Overture has them; never a made-up spelling | Everyone else sees local names | Every reader, including from keys such as "left" and "carnaval" that are not languages |
   | Elegance | One list in the profile; the made-up spelling code goes | One entry | No list to keep |

6. **When a pin and a name want the same spot.** Recommended: pins and count bubbles win. A name that would touch a
   pin or bubble does not show, and shows again once the pin moves away.

   | Trade-off | Recommended: pins win | Names win, pins move aside | Both draw, overlapping |
   | --- | --- | --- | --- |
   | Efficiency | None | None | None |
   | Performance | Pins enter the placement first | Pins would need placing like names | Nothing extra |
   | Accuracy | Every venue is always visible; a name hidden by a pin returns when the map moves | Venues move or hide, against `plans/sdk.md`'s counting rule | Text runs under pictures |
   | Elegance | One placement pass | Two systems pushing each other | None |

7. **Sign-off at the end, with the pictures**, as in steps 1 to 3:
   - The label layer's field widths ("Label layout"), then written into `plans/tessera.md`.
   - The style entries for labels and fonts ("Style entries"), then written into `plans/look.md`.
   - `languages` and a pin's `title` in the SDK ("Proposed calls"), then written into `plans/sdk.md`.
   - The style entries for venue names (`[pins.title]`), then written into `plans/look.md`.

   Four points need a close read:
   - A label also records its local name's language, so a Chinese name in China draws with Chinese letterforms
     and not Japanese ones. `plans/tessera.md` does not list that field.
   - The style needs one entry beyond `plans/look.md`'s fixed set: `text`, saying whether a label shows its name,
     its short code or both. A road shield shows only the number; a peak shows its name with its height.
   - "How dense" becomes two entries, `padding` and `repeat`. "Which classes win" becomes `priority`.
   - Labels cannot follow `plans/tessera.md`'s "tile arrays are the GPU's arrays": text is shaped on the device,
     per language and font, so label arrays are read by the CPU.

## What exists at the end

- Kiln writes Tessera version 3 with a third kind, labels.
  - Point candidates: places, water names, park names, peaks.
  - Path candidates: streets and rivers, each a whole path that may run past the tile edge.
  - Road shields: points along roads, carrying the road number.
  - Every candidate has its class, rank, id, local name and its local name's language, and its names in every
    language the profile lists.
  - The manifest lists the languages. Every bake checks every label tile and that no candidate shows in two tiles of
    one zoom.
- The world archive names countries, regions, capitals and cities from zoom 0 to 6. The Rome-region archive adds
  districts, neighbourhoods, streets, rivers, lakes, parks, peaks and road numbers from zoom 0 to 15.
- Mosaic draws labels in every script, on all its platforms, from one Rust path:
  - names straight, or curved along roads and rivers;
  - outlined so they read on any ground, and blended by day and night;
  - fading in and out;
  - kept in place as tiles swap;
  - never over a pin or bubble (item 6);
  - venue names under their pins, from the zoom the look sets;
  - with an optional icon, and road numbers on stretched shields.
- Fonts come from the look, then from the device: on iPhone through CoreText's own choice of font, on Android
  through its system font list. The web uses look fonts only.
- The three SDKs gain `languages`, and a pin gains `title`. Each SDK fetches the look's fonts and icons and the device's fonts itself, when
  the core asks.
- `mosaic shot` takes `--languages` and `--device-fonts`. The viewer takes `&languages=`. Both phone demos take
  `-languages` / `languages` and `-look` / `look`.
- `tools/look/fonts.sh` fetches the look's font files with their checksums. `tools/look/make.swift` draws the look's
  icons.

## Facts the design rests on

Checked on 28 November 2026, at `a574059`.

- Formats:
  - Tessera is version 2 with shapes and lines (`crates/tessera`). `Decoder::decode` runs `check_tile`.
  - The store is version 7 (`crates/store/src/format.rs`). A store is current when its version and its ingest inputs
    match (`plans/step2-followup.md`).
- The profile (`crates/profile`):
  - It refuses point layers: "Tessera has no kind for them yet".
  - Its `languages` check accepts only 2 or 3 lowercase letters, so it refuses `zh-Hans`.
  - `names::expand` and `[transliteration]` (the made-up English spellings, `examples/transliteration.toml`) are
    still in the code. No profile on this branch uses them.
  - No example uses `sort`, which only orders point layers. `label_grid` caps points per cell.
- Ingest already has what labels need:
  - A polygon dataset with `label = true` stores `<type>.polygon.label`: one point inside its largest polygon, with
    `area_m2`.
  - Names columns are in the default settings of every named dataset, and `for_profile` keeps only those a profile
    reads (`crates/settings/defaults/ingest.toml`).
  - Line strokes keep feature columns as range tuples, so a name change along a stroke starts a new range.
  - Every line dataset stores along.
  - `division.point` lists `country`, `population`, `cartography.prominence` and
    `capital_of_divisions.subtype`, among others.
- The bake has a point unit with the label grid (`crates/bake/src/points.rs`). It writes nothing yet, since Tessera
  has no point kind. Its feature id is 53 bits mixed from the GERS id (`attrs.rs`).
- The Overture cache on `playbox` holds 9,383,794,071 bytes (9.4 GB).
  - 37 files. No file of type `division` (points) and no catalogue item for it.
  - In every segment, water, land and land use file, every row group that meets Rome's box has its geometry and
    names cached. In the segment files that includes `routes.ref` and `routes.network`; in the land file,
    `elevation`. So Rome's labels need no new download.
  - All 528 row groups of the eight `division_area` files have names cached. For the world, names take 8.9 MB
    (primary), 15.5 MB (common) and 6.0 MB (rules) against 4.5 GB of geometry.
- Overture's names (2026-11-18.0):
  - `names.primary` is a string. `names.common` is a map from a language key to a name.
  - Across `division_area`, the cached dictionary pages hold 1,004 distinct keys, in OpenStreetMap's form: `en`,
    `zh-Hans`, `zh-Hant`, `zh`, `sr-Latn`, `ja-Latn`, `pt-BR`. Some keys are not languages: `left`, `right`,
    `official`, `short`, `wikidata`, `carnaval`.
  - Near Rome, road names carry 37 keys, among them `ar`, `he`, `hi`, `ja`, `ko`, `ru`, `th`, `zh-Hans` and
    `zh-Hant`. Water names carry 42, among them `ar`, `he`, `ka`, `ja`, `ko`, `ru` and `zh`. So curved text in
    Arabic, Hebrew, Georgian, Japanese and Chinese can be shown in Rome through language order.
- Server: 108 GB free. Stores `world-land` 5.3 GB and `rome-region` 170 MB. Work trees `step1` and `step2`. `duckdb`
  is installed; `pyarrow` is not.
- Mosaic:
  - Sprites are one instanced draw: 32-byte instances, a nearest sampler, the kind atlas and the own-picture
    texture (`crates/mosaic/src/gpu.rs`).
  - The map draws in a 4x multisampled pass. `Map::render(target, now)` has a clock.
  - `Pins::frame` gives the sprites drawn, and `pick` reads the last frame.
- wgpu 30.0.2 on the WebGL2 floor:
  - 2048-pixel 2D textures, 256 array layers, 16 sampled textures per stage.
  - 15 values passed between stages, 16 KiB per uniform binding, no storage buffers, a vertex stride of at most
    255.
- Each SDK reads only `style.toml` from the look today: Swift with `String(contentsOf:)` or `URLSession`, Kotlin
  from assets or HTTP, TypeScript with `fetch`. The Android demo stores only `pmtiles` uncompressed.
- `Cargo.lock` has 251 packages. It holds `smallvec` 1.16.6, `bytemuck` 1.25.2, `bitflags` 2.13.2, `log` 0.4.35
  and `libm` 0.2.16. It holds no `core_maths`, `unicode-*` table crate, `ttf-parser`, `read-fonts`, `font-types` or
  `skrifa`.
- Crates, from the local registry index cache (no network):
  - `rustybuzz` 0.20.1 (snapshot of February 2026) needs `bitflags`, `bytemuck`, `core_maths`, `log`, `smallvec`,
    `ttf-parser` 0.25, `unicode-bidi-mirroring`, `unicode-ccc`, `unicode-properties` and `unicode-script`. Its
    `wasmi` is optional.
  - `core_maths` 0.1.1 needs `libm`. The four `unicode-*` crates need nothing.
  - So rustybuzz with `unicode-bidi` adds exactly 8 packages at that snapshot.
  - `skrifa` 0.42.1 needs `bytemuck` and `read-fonts` 0.39; `read-fonts` needs `font-types` 0.11 and `bytemuck`
    (snapshot of May 2026). `unicode-bidi` 0.3.18 and `unicode-script` 0.5.8 need nothing by default.
  - `harfrust` is not in the local index. `cosmic-text` 0.19 there depends on `harfrust` ^0.5 and `skrifa` ^0.40,
    so HarfRust 0.5 exists and is used beside that Skrifa.
- Crates, resolved by the main session against crates.io on 28 November 2026, in a throwaway work tree at
  `a574059`:
  - `harfrust` 0.16, `skrifa` 0.50, `unicode-bidi` 0.3 and `unicode-script` 0.5 as dependencies of `mosaic` add 12
    packages and remove none: `font-types` 0.12.7, `harfrust` 0.16.2, `read-fonts` 0.47.0, `skrifa` 0.50.0,
    `stable_deref_trait` 1.2.1, `synstructure` 0.14.0, `unicode-bidi` 0.3.18, `unicode-script` 0.5.9, `yoke` 0.8.4,
    `yoke-derive` 0.8.4, `zerofrom` 0.1.8, `zerofrom-derive` 0.1.8.
  - HarfRust and Skrifa share one `read-fonts`. `default-features = false` on both still adds all 12: `harfrust`
    and `read-fonts` need `yoke` without any feature.
  - `rustybuzz` 0.20.1, `ttf-parser` 0.25.1, `unicode-bidi` and `unicode-script` add 8: those four, `core_maths`,
    `unicode-bidi-mirroring`, `unicode-ccc` and `unicode-properties`.
  - Newest releases, from crates.io: `harfrust` 27 November 2026 (github.com/harfbuzz/harfrust), `skrifa` and
    `read-fonts` 10 November 2026 (github.com/googlefonts/fontations), `yoke` 22 October 2026
    (github.com/unicode-org/icu4x), `rustybuzz` 12 November 2024, `ttf-parser` 29 November 2024.
- Overture's catalogue, read on 28 November 2026 (`https://stac.overturemaps.org/2026-11-18.0/divisions/division/`):
  `division` is one file, 585,785,557 bytes, 4,714,501 rows in 256 row groups.
- The Mac:
  - No font file in the repository.
  - `/System/Library/Fonts` holds 83 files (564 MB), many of them `.ttc` collections and variable SF fonts.
    `Supplemental` holds 289 more.

Not checked yet:

- How many division points carry perspectives (disputed names). Ingest reports it.
- Whether an iPhone app may read the files of the fonts CoreText picks, and whether Android's `Font.getBuffer()`
  works on the emulators. The device font pass of pieces A5 and A6 settles both.
- Font file sizes for item 4. They are read from the release pages before the download.

## Data

MOY's rule: smallest regions that prove the pipeline, total downloads about 10 GB.

| Store | Gains | Download | Proves |
| --- | --- | --- | --- |
| `world-land` | `division.point`, whole world | Item 3: at most 0.59 GB (585,785,557 bytes, one file) | Local names in every script on the globe; language order on countries and cities |
| `rome-region` | `division.point` inside its box; `water.point`, `water.line`, `land.point`, and the label points of water, land use and land polygons | None expected: its division rows come from the world's, everything else is cached (checked) | Neighbourhoods, streets, rivers, parks, peaks and road numbers; curved Arabic, Hebrew, Georgian, Japanese and Chinese through language order |

- Ingest order: `world-land` first, then `rome-region`, so Rome's division rows come from the cache. Each ingest
  reports `source.bytes.network`.
- Both stores are re-ingested once, because their datasets and columns change. Ingest code does not change, so the
  store version stays 7. If a piece changes what ingest writes, it bumps the version to 8, by the rule of
  `plans/step2-followup.md`.
- Estimates, to be measured:
  - `world.pmtiles` 18.2 MB grows by 3 to 8 MB.
  - `rome-region.pmtiles` 78.8 MB grows by 10 to 25 MB.
  - `rome.pmtiles` 9.9 MB grows by 3 to 6 MB.

Label layers, written by piece A1 (item 2 sets their zooms):

| Layer | From | Candidates | Classes | Rank (smaller first) | Zooms |
| --- | --- | --- | --- | --- | --- |
| `places` | `division.point` | Points | `country`, `region`, `capital`, `city`, `town`, `village`, `district`, `neighbourhood` | Lower prominence, then smaller population | World 0 to 6; Rome 0 to 15 |
| `water_names` | `water.point`, `water.polygon.label` | Points | `sea`, `bay`, `lake`, `reservoir`, `water` | Larger area first | 7 to 15 |
| `waterway_names` | `water.line` | Paths | `river`, `canal`, `stream` | Class order | 10 to 15 |
| `park_names` | `land_use.polygon.label` | Points | `park`, `cemetery`, `golf`, `protected` | Larger area first | 10 to 15 |
| `peak_names` | `land.point` | Points, height as the code | `peak`, `volcano`, `island` | Higher first | 11 to 15 |
| `road_names` | `segment.line` | Paths | The transport classes, without bridge and tunnel | Class order | 12 to 15 |
| `shields` | `segment.line` with a route ref | Points along the road, ref as the code | `motorway_shield`, `trunk_shield`, `primary_shield` | Class order | 8 to 15 |

- Class details:
  - `capital` is a locality whose `capital_of_divisions.subtype` lists `country`.
  - `city` takes Overture's `megacity` and `city`, and `village` takes `village` and `hamlet`.
  - `district` is `macrohood`. `neighbourhood` is `neighborhood` and `microhood`.
- A name is `squash_spaces(names.primary)`. Rows without one are not candidates.
- The local name's language comes from a profile table `local_language`, country code to language. It holds the
  countries where it changes the letterforms: CN and SG `zh-Hans`; TW, HK and MO `zh-Hant`; JP `ja`; KR and KP `ko`.
  Everywhere else it is unknown.
- `examples/land.toml` gains `places` to zoom 6. `examples/green-menu.toml` gains all seven layers, `languages`
  (item 5) and the `local_language` table.

## Where it runs

As in step 2.

- Code is edited on the Mac. The Mac runs only check, clippy, fmt, tests, the renderer, the SDK builds and the
  demos.
- Kiln work runs on `playbox` in `~/Projects/.worktrees/map-baker/step4`, built with `cargo +1.100.0`. One bake at
  a time. No sudo.
- Piece A1's agent copies the tree there, runs the two ingests once A0 and A1 compile and item 3 is answered, and
  bakes `examples/rome.toml` to check its own work. No other piece's agent connects to the server.
- The main session runs the final bakes once all code has stopped changing, and copies the archives to the Mac's
  `tools/viewer/tiles/`.
- The fonts are fetched once, by the main session, with `tools/look/fonts.sh`, after item 4 is answered.

## Shared names

Fixed here so pieces can be built side by side. "Proposed calls" and "Label layout" give the rest.

| Name | Is |
| --- | --- |
| `tessera::VERSION` = 3 | The format version |
| `tessera::Kind::Labels` | Manifest kind `"labels"` |
| `tessera::Layer::Labels(LabelLayer)` | The third layer kind |
| `tessera::LabelLayer` | `{ layer: u16, candidates: Vec<Candidate>, path: Vec<[i16; 2]>, texts: Vec<Texts> }`; `texts` is the local names, then one per manifest language in order, then the codes |
| `tessera::Candidate` | `{ id: u64, rank: u32, at: [i16; 2], path: u16, class: u8, local: u8 }`, 20 bytes on the wire; not sent to the GPU |
| `tessera::Texts` | `{ at: Vec<u16>, ends: Vec<u32>, bytes: Vec<u8> }`: candidate indices, cumulative byte ends, UTF-8 |
| `tessera::NO_LANGUAGE` = 255, `tessera::MAX_CANDIDATES` = 65535 | |
| `tessera::Manifest::languages` | `Vec<String>`, the profile's list; at most 255 |
| `tessera::Error::Label { layer, candidate, fault: LabelFault }` | A bad label tile |
| `BakeError::LabelTwice { layer, zoom, id, a, b }` | One candidate in two tiles of one zoom |
| Profile, top level | `languages = ["en", "zh-Hans", ...]`: tags in Overture's form, a language of 2 or 3 lowercase letters, then an optional 4-letter script (`Hans`) and an optional region (`BR`) |
| Profile, label layer keys | `labels = true`, `class`, `classes`, `rank` (Int), `name` (Str), `language` (Str, optional), `code` (Str or Int, optional), `label_grid`, `spacing_px` (line sources), `path` (line sources, default true), `views` (from `division.point` only) |
| Bake outputs | `name`, `name:<tag>` per language, `language`, `code`, `rank`, `class` |
| `crates/mosaic/src/text/` | Piece A2: `mod.rs`, `fonts.rs`, `shape.rs`, `sdf.rs`, `atlas.rs`, `gpu.rs`, `text.wgsl` |
| `crates/mosaic/src/labels/` | Piece A3: `mod.rs`, `place.rs`, `path.rs` |
| `text::Text` | Fonts, faces, the shaping cache, the glyph atlas and the glyph pipeline, as in "Between text and labels" |
| `text::GlyphInstance` | `#[repr(C)]`, `Pod`, 76 bytes: `{ origin: [f32; 2], x: [f32; 2], y: [f32; 2], rect: [u16; 4], layer: u32, fill: [f32; 4], halo: [f32; 4], halo_width: f32, opacity: f32 }` |
| `gpu::Sprite` | Gains `tint: [f32; 4]` (alpha 0: drawn as given): 48 bytes, 6 attributes |
| `mosaic::Report::Text(String)` | A missing font, a font that is not one, a script no font draws, a missing icon |
| Event kinds | `6` font wanted, `7` icon wanted, `8` device font wanted. The SDKs answer them and never hand them to the app |
| Look folder | `style.toml`; `fonts/<file>` as the style names it; `icons/<name>@<n>x.png` for n = 1, 2, 3 |
| `tools/look/fonts.txt`, `tools/look/fonts.sh` | One line per font: file name, URL, SHA-256; the script downloads into `examples/look/fonts/` and checks each file |
| `tools/look/make.swift` | Draws the look's icons into `examples/look/icons/`, from its own vector shapes |
| `.gitignore` | Gains `/examples/look/fonts/` and `/examples/look/icons/` |
| `mosaic shot` | `--languages <tag,tag>` (default none: local names), `--device-fonts <folder>` (default none) |
| Viewer URL | `&languages=<tag,tag>`; absent: `navigator.languages` |
| iOS demo | `-languages <tag,tag>` (absent: `Locale.preferredLanguages`), `-look <url>` |
| Android demo | Intent extras `languages` (absent: `LocaleList.getDefault()`) and `look`; `noCompress` gains `ttf`, `otf`, `ttc` |
| Fade time | 0.25 s, the pins' slide time |

## Label candidates in Kiln

### The profile

- **`languages`** lists the languages a tileset carries, in Overture's tags (item 5).
  - A tag reads `names.common[<tag>]`. When that is absent, it reads the tag less its last part: `zh-Hans` reads
    `zh`, `pt-BR` reads `pt`.
  - A name equal to the local name is stored as an empty text, which means "the same as the local name"
    (`plans/step4-followup.md`, fix 1).
  - `names::expand` is rewritten for this. The made spellings stay untouched and keep working ("Settled with
    MOY", 5): `[transliteration]`, `transliterate()`, `script()`, `name_script` and
    `examples/transliteration.toml`.
- **A label layer** says `labels = true`.
  - It reads point datasets (native points and `<type>.polygon.label`) or line datasets, not both.
  - A point dataset in a layer without `labels = true` is refused, since Tessera draws points only as labels.
- **Its keys:**
  - `name` is required: the local name, Str. An empty name drops the row.
  - `language` is optional: a tag from `languages`. Another tag stops the bake, naming it.
  - `rank` is required: an Int, smaller first, which must fit `u32`.
  - `code` is optional: Str or Int; an Int is written in decimal digits.
  - `classes`: at most 256.
  - `label_grid` is the cap (below).
- **Line sources** add `spacing_px`, the distance between anchors in pixels at the tile's zoom. `path = false`
  gives a point candidate at each anchor instead of a path; road shields use it.
- `sort` becomes `rank` and is refused outside label layers. `buffer_px`, `merge`, `smooth`, `level`,
  `attributes` and `feature_ids` are refused on label layers.

### Point candidates

- A native point or a polygon's label point is one candidate.
- Its id is the feature id of its GERS id, the same in every tile and zoom.
- It belongs to the tile that holds it, with half-open edges.
- It appears from its feature's first zoom to the layer's last.

### Path candidates

A path is never cut, and each candidate belongs to one tile.

- **Runs.** The bake reads the line pieces of the tile's cells, plus a margin of `spacing_px` all round, and joins
  them into kept chains as the line unit does. A run is a stretch of one stroke whose outputs (class, names, code,
  rank) are all equal.
- **Anchors.** An anchor is a place on a run, chosen by its along value.
  - Every run has one anchor at its middle.
  - It also has one at each along multiple of `D(z) = spacing_px * 2^(20 - z)` along units, kept only where at
    least `D(z) / 2` from the middle.
  - `D(z)` halves at each zoom, so every anchor of zoom z is also an anchor of zoom z + 1. A label keeps its id as
    the map zooms.
  - Along is ground distance, so on screen anchors are `1 / cos(latitude)` times farther apart than `spacing_px`:
    1.35 times in Rome.
- **Ids.** `mix64(stroke id ^ mix64(anchor along))`.
- **Owner.** A candidate belongs to the tile that holds its anchor, with half-open edges.
- **The path.** From the anchor, along the run, until it is `spacing_px` pixels away on each side, or the run ends.
  - It holds the run's vertices kept at the tile's zoom, the anchor itself, and the two end points.
  - Points are snapped to the tile grid, with consecutive equal points dropped.
  - It runs past the tile edge by at most `spacing_px`, so it always fits `i16`.

### The cap, checks and views

- **The cap.** `label_grid` keeps at most `limit` candidates per cell of `size_px`, in rank and id order, as for
  points today. The format adds at most 65,535 per layer per tile. Proposed: `size_px = 64`, `limit = 8` for every
  label layer.
- **Checks on every bake.**
  - `check_tile` on every label tile.
  - Each candidate id appears in one tile only, per layer and zoom, across the bake. A second sighting stops the
    bake with `BakeError::LabelTwice`, naming both tiles.
- **Views.** `views = true` on a layer from `division.point` gives disputed places view classes and tables, the
  same way borders get them. The ingest reports how many division points carry perspectives.
- **Report.** The bake report counts, per label layer and zoom: candidates, names per language, codes and bytes.
  `kiln explain` shows label layers.

### As built by piece A1 (`b621009`)

- A label layer's local name key is `local_name` in the profile, since `name` is the layer's own name.
- A pixel of `spacing_px` is a pixel of a 256-pixel tile, as `tolerance_px` and the rest of Kiln count them:
  `D(z) = spacing_px * 2^(20-z)`. The profiles set 256, one anchor per tile width.
- `rank` replaces `sort`. A missing rank stops the bake.
- The place points were downloaded once: 538,824,903 bytes, so total downloads are 9.92 GB. Rome's region read
  nothing from the network. The store version stays 7.
- No division point in either store carries a perspective, so `places` has no view classes in practice.
- The check bake of Rome: 44,846 candidates, 12,469,222 bytes against 9.9 MB before, 1.96 s.
- A path candidate's stroke id is `mix64(shard number << 32 | row)`, not its GERS id: pieces of one Overture line
  cut at joins share a GERS id and gave two anchors one id, which `LabelTwice` caught on Rome's region. Path ids
  hold between bakes of one store and change when the store is re-ingested.
- The final bakes: `world.pmtiles` 20,728,310 bytes (18.2 MB before), `rome-region.pmtiles` 92,028,873 (78.8 MB
  before) with 180,469 candidates, `rome.pmtiles` 12,468,231 (9.9 MB before).
- Two bugs fixed on the way: Tessera refused a code equal to its local name, and point layers lost every point
  below about zoom 1.

## Label layout

Proposed for item 7. Every number is little-endian. A label layer in the body:

| Field | Width |
| --- | --- |
| Layer head | Manifest index `u16`, candidate count `u32`, path point count `u32` |
| Candidate | 20 bytes: id `u64`, rank `u32`, x `i16`, y `i16`, path point count `u16`, class `u8`, local name's language `u8` |
| Path point | 4 bytes: x `i16`, y `i16`, on the tile grid; may lie outside 0 to 8192 |
| Text column | Count `u16`; that many candidate indices `u16`; that many ends `u32`; then the UTF-8 bytes |

- **Columns.** Every label layer has 1 + L + 1 text columns, in this order: local names, the manifest's L languages,
  codes. An empty column has count 0. Nothing is optional.
- **Candidates:**
  - ordered by rank, then id; ids distinct;
  - x and y lie in the tile, `0 <= x, y < 8192`;
  - a point has 0 path points; a path has 2 or more, which follow the previous candidate's;
  - a path's x and y equal one of its points, and no two consecutive points are equal;
  - class is in the layer's list; the language is below L, or 255 for unknown.
- **Texts:**
  - the local column holds every candidate;
  - other columns hold indices in ascending order;
  - every text is UTF-8 with no control characters, non-empty except in a language column, where empty means
    "the same as the local name" (`plans/step4-followup.md` fix 1);
  - a language's non-empty text differs from the local name.
- **Storage.** Candidates, path points, indices and ends are stored as wrapping differences per field from the
  previous one. Text bytes are stored as they are.
- **Manifest.** `languages` at the top level. A label layer has kind `"labels"`, its zoom range and its class list.
  Views as for lines.
- **On the device.** Mosaic decodes label layers into CPU tables. Nothing of them goes to the GPU as it is.

## Text in Mosaic

All of this is piece A2's, in `crates/mosaic/src/text/`. The core never talks to the network.

### Fonts

- **Faces.** The style names faces (`[fonts.<face>]`). A face has a weight and an italic flag, and per ISO 15924
  script a chain of font files from the look's `fonts/` folder.
- **Choosing a font.**
  - Each character takes the first font in its script's chain whose character map has it.
  - If none does, the device's font for that script and face is asked for.
  - If that fails too, the label does not show, and the script is reported once by name.
- **When files load.** A look file is asked for (event 6) when a label first needs its script. It is asked once.
  Until it arrives, labels that need it wait, and the rest show.
- **Device fonts** (event 8) are asked once per script, language and face. The ask carries a sample of the text,
  the script, the language, the weight and the italic flag. The SDK answers:
  - **iOS:** `CTFontCreateForStringWithLanguage` over the system font of that weight, so CoreText picks exactly
    the font Apple would. Then its file (`kCTFontURLAttribute`), memory-mapped, with its PostScript name and
    variation values.
  - **Android:** the font from `SystemFonts.getAvailableFonts()` whose locale list names the script (or, for Han,
    kana and Hangul, the language), with the nearest weight and slant. Its `getBuffer()`, `getTtcIndex()` and
    `getAxes()`.
  - **Web:** always none, since a page cannot read installed fonts.
  - **`mosaic shot`:** the first face, by file name in `--device-fonts`, that covers the sample.
- **Bytes.** Font bytes stay where the host has them. Mapped files are not copied; the core calls the host's
  release when the font goes. Look fonts on the web are copied into wasm memory once.
- **Font files.** `.ttc` collections and variable fonts are read.
  - A look `.ttc` uses its first face.
  - A device face is picked by PostScript name if given, else by index.
  - A variable font takes the face's weight on its `wght` axis, or the device's axis values.

### From a string to glyphs

1. **Which text.** The app's language order is matched once against the manifest's `languages`:
   - first exactly, ignoring case;
   - then without the last part of the tag;
   - `zh` with region CN or SG, and no script, reads as `zh-Hans`; with TW, HK or MO, as `zh-Hant`.

   A candidate shows its name in the first matched language that has one, otherwise its local name.
2. **Language.** A name is shaped with its own language: the matched tag, or the local name's language.
   HarfRust picks each font's local letterforms from it, such as Japanese versus Chinese forms.
3. **Lines.**
   - Path labels are one line.
   - Point labels break at spaces, and between Chinese and Japanese characters, into lines of at most 8 ems.
   - Thai, Lao and Khmer never break, since they have no spaces.
4. **Direction.** `unicode-bidi` finds each character's level, with the paragraph direction from its first strong
   letter, and reorders each line's runs for display.
5. **Script runs.** `unicode-script` gives each character its script. Common and inherited characters, such as
   digits, spaces and marks, take the script of the run they sit in. A text of only such characters uses `Latn`'s
   chain.
6. **Shaping.** Each run of one script, one font and one direction is shaped by HarfRust with its script,
   direction and language. The result is glyphs and their advances in ems, in display order.
7. **Cache.** Shaped text is kept by text, language and face, the 4,096 most recently used. A size change needs no
   new shaping: positions scale with the size.

### Glyphs on the GPU

- **Images.** Each glyph's outline is read with Skrifa and turned by our own code into a distance field.
  - It is drawn at 48 pixels per em, with an 8-pixel spread.
  - The exact distance is taken near each edge, and the inside comes from the outline's winding.
  - One image serves every size, scale and rotation. It is crisp up to about twice its size (a 32-point label on a
    3x phone), and the outline is drawn from the same image.
- **Atlas.** One `R8Unorm` 2D array texture of 2048 by 2048 per layer, 4 MB a layer.
  - It starts with one layer and grows to at most four (16 MB), by copying into a larger array.
  - Glyphs are packed in shelves. When all four layers are full, the least recently used layer is cleared, and its
    glyphs are made again when next needed.
  - About 1,200 CJK glyphs or 2,500 Latin glyphs fit a layer.
- **Budget.** Shaping and distance fields together get 4 ms per frame, most important labels first. Labels whose
  glyphs are not ready yet wait.
- **Drawing.**
  - One instance buffer of `GlyphInstance`, drawn twice: every outline first, then every fill. The outlines of one
    word never cover its letters.
  - Within the WebGL2 floor: 9 attributes, a stride of 76, one array texture and one linear sampler, read with
    `textureSampleLevel` at level 0.
  - Edges are smoothed with the field's screen derivative.
  - Colours blend between night and day, as everywhere.

## Labels in the map

Piece A3's, in `crates/mosaic/src/labels/`, `style.rs`, `gpu.rs` and `map.rs`.

### Placement

- **When.** A placement pass runs when any of these change: the camera's zoom or bearing, the language order, the
  style, or the label tiles in view. While the camera keeps moving, it runs at most every 0.25 s, and once more when
  it stops. Between passes, shown labels follow the map: they are projected again every frame.
- **Which first.** Candidates from the chosen label tiles are taken in order of the style's `priority` (higher
  first), then rank, then id.
  - A candidate is kept only if its class is shown and its size at the camera's zoom is above 0.
  - It must not be beyond the horizon, and must lie in the view grown by an eighth on each side.
  - One id shows once, from the deepest tile that holds it.
- **Pins first** (item 6). Every pin and bubble the frame draws enters the collision grid before any label.
  Venue names follow ("Venue names"), then the map's labels.
- **Collision.** A grid of 64-pixel cells holds the boxes placed so far.
  - A point label's box is its text box, grown by `padding`.
  - A path label's boxes are one square per glyph, grown by `padding`.
  - A label that touches a box already placed does not show.
  - A label whose text shows on another label of the same layer within `repeat` points does not show.
- **Point labels.** Centred on their point and always upright.
  - With an icon, the icon is centred on the point. The text sits right of it, else left, else below.
  - With a code and no icon, the code is drawn under the name.
- **Path labels.**
  - The path is projected, and the text is centred at the anchor.
  - The path is read backwards when the text would otherwise be upside down.
  - Glyphs are placed by their advances along the path, each turned to the path there.
  - A label does not show when two neighbouring glyphs turn by more than 30°, when the text runs off the path, or
    when part of it is beyond the horizon.
  - Right-to-left text is laid in its display order, so it reads correctly.
- **Fades.**
  - A label fades in over 0.25 s when it is placed, and out over 0.25 s when it no longer is.
  - A fading-out label blocks nothing.
  - `busy()` is true while anything fades.
- **Staying put.**
  - Label state (opacity, chosen side, last box) is kept by layer and id, not by tile, so a parent and child tile
    swap without a flicker.
  - A label whose id leaves every held tile fades out.

### Venue names

A pin may carry its venue's name, its `title`. The look's `[pins.title]` styles it; without that table no venue
name is drawn.

- **Which.** A pin has a venue name to place when all of these hold: it has a title that is not empty, it is drawn
  on its own at its place (not inside a bubble, and not sliding), and the style's `size` at the camera's zoom is
  above 0.
- **Where.** Centred under the pin's picture, its top `padding` points below the picture's bottom edge. It wraps
  as a point label does and is always upright.
- **Order.** After every pin and bubble has entered the collision grid, venue names are taken by importance
  (higher first), then id. A venue name whose box, grown by `padding`, touches a box already placed does not
  show. The map's labels are placed after them, so a map name gives way to a venue name.
- **Text.** It is shaped with no language, through the same faces, fonts and asks as every label, and drawn in
  the same glyph buffer.
- **Fades and state.** As for labels: 0.25 s in and out, state kept by pin id, `busy()` true while any fades.
- **Taps.** A tap on a shown venue name is a tap on its pin.

### Icons and shields

- **Icons.** Icons come from the look as images, the way pins do (`plans/look.md`).
  - The core asks for one by name (event 7). The SDK loads `icons/<name>@<n>x.png` for the screen's scale, with n
    the scale rounded and held between 1 and 3, as for pin pictures. It turns the file into pixels with the
    platform's decoder.
  - Icons join the pins' kind atlas, which is rebuilt as it is today.
  - The style can tint an icon. The fragment shader then keeps the icon's alpha and takes the tint's colour.
- **Shields.** With a code, the icon is widened to fit the code text, plus 0.3 em each side, by repeating its
  middle column of pixels, as count bubbles are. The code is drawn centred on it.

### Draw order

The map's layers, then label icons, then glyph outlines, then glyph fills, then pins and bubbles. Icons and pins
share the sprite pipeline: two ranges of the instance buffer.

### Between text and labels

Fixed so pieces A2 and A3 build side by side in one crate:

```rust
pub(crate) struct FaceSpec { pub name: String, pub weight: u16, pub italic: bool, pub scripts: Vec<([u8; 4], Vec<String>)> }
pub(crate) enum Shape { Ready(Arc<Shaped>), Waiting, Missing }
pub(crate) struct Shaped { pub lines: Vec<ShapedLine>, pub width: f32, pub height: f32 } // ems
pub(crate) struct ShapedLine { pub glyphs: Vec<ShapedGlyph>, pub width: f32 }
pub(crate) struct ShapedGlyph { pub key: GlyphKey, pub x: f32, pub y: f32, pub advance: f32 } // ems, display order
#[derive(Clone, Copy, PartialEq, Eq, Hash)] pub(crate) struct GlyphKey { pub font: u16, pub glyph: u32 }
pub(crate) struct AtlasGlyph { pub rect: [u16; 4], pub layer: u32, pub offset: [f32; 2], pub size: [f32; 2] } // ems

impl Text {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat, frame: &wgpu::BindGroupLayout) -> Text;
    pub(crate) fn set_faces(&mut self, faces: Vec<FaceSpec>);
    pub(crate) fn begin(&mut self);                                  // starts this frame's 4 ms budget
    pub(crate) fn shape(&mut self, text: &str, language: Option<&str>, face: usize, wrap: bool) -> Shape;
    pub(crate) fn glyph(&mut self, queue: &wgpu::Queue, key: GlyphKey) -> Option<AtlasGlyph>;
    pub(crate) fn asks(&mut self) -> Vec<Ask>;
    pub(crate) fn set_font(&mut self, name: &str, data: Option<FontData>);
    pub(crate) fn set_device_font(&mut self, id: u32, font: Option<DeviceFont>);
    pub(crate) fn reports(&mut self) -> Vec<String>;
    pub(crate) fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, glyphs: &[GlyphInstance]);
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, frame: &wgpu::BindGroup); // outlines, then fills
}
```

Piece A3 adds `Gpu::device()`, `Gpu::queue()`, `Gpu::format()` and `Gpu::frame_layout()`.

As built by piece A2 (`cdc2dc5`), for the pieces that follow:

- **`Shaped`, in ems.** Lines are 1.2 em apart and a glyph's baseline sits 0.9 em below its line's top.
  `ShapedGlyph.y` is the baseline from the text's top, y down. `ShapedGlyph.x` is the pen position from its line's
  left end. Lines are not centred: the caller aligns them with each line's `width`.
- **`AtlasGlyph`.** `offset` runs from the pen to the image's top-left, in ems, y down. `size` is the image in ems,
  the 8 px margin included. `rect` is in atlas texels. A glyph with no outline, such as a space, comes back with a
  zero `size` and `rect`, and is skipped.
- **`Text::glyph` returns `None`** when the frame's budget is spent or the atlas is full this frame. The caller
  asks again next frame.
- **`GlyphInstance`.** Device pixels with the origin at the top left: corner (u, v) is drawn at
  `origin + u·x + v·y`. `halo_width` is in device pixels. Colours arrive already blended between night and day.
- **`Shape::Missing`** is empty text, an unknown face, a character no font draws (its script reported once), or a
  shaping failure. `Shape::Waiting` is a font asked for and not yet answered.
- **`Text::draw`** binds the frame group with dynamic offset `[0]` and uses `crate::gpu::SAMPLES`.
- **`FontData`** holds bytes that are `Send + Sync`. The phone bindings' keep-alive wrappers state that with an
  `unsafe impl`.
- **The atlas starts with two layers**, since WebGL2 cannot sample a one-layer texture as an array. It grows to
  four.
- **The 4 ms budget is counted, not timed**, since `wasm32-unknown-unknown` has no clock in `std`: shaping and
  distance fields are charged from counts measured on the Mac.
- **A character its script's chain lacks** is tried in the face's `Latn` chain, then asked of the device.

As built by piece A3 (`8ace3b9`), for the SDK pieces:

- After `set_font`, `set_device_font` and `set_icon` the SDK asks for a frame, as after any other change. The map
  is not `busy()` while it only waits for a font it asked for.
- `Map::stats() -> Stats { candidates, shown, glyphs, shaping_ms, glyphs_ms, placing_ms }` serves `mosaic shot`'s
  printed line. The times are 0 on the web, which has no clock in `std`.
- Until piece A4, `mosaic_sdk` passes on only `Ask::Picture`, and `pins_from_columns` sets `title: None`.
- `ShapedGlyph::advance` carries `#[expect(dead_code)]` until piece B1 reads it.
- The language order matches a tag exactly (case ignored), then `zh-CN`/`zh-SG` as `zh-Hans` and
  `zh-TW`/`zh-HK`/`zh-MO` as `zh-Hant`, then the tag less its last part.

As built by piece B1 and after it (`528d22f`, `597fc24`, `432c43a`):

- Between an icon and its text there is 0.25 em. Lines align toward the icon. A path label draws the first part
  of `text` that exists and never an icon. The text's middle sits on the path, its baseline 0.3 em below it. Icons
  draw at their pixel size, as pins do.
- **Names when the camera is closer than the tiles.** Each path candidate owns the stretch of its line within half
  an anchor spacing either side of its anchor. When the camera's zoom is past the tile's zoom by n whole zooms,
  the name is offered at 2^n evenly spaced positions in that stretch, each its own label for fades and state, each
  under the same fit, bend, horizon, collision and `repeat` rules.
- A path label that stops fitting while the camera moves fades out.
- A label layer with path candidates carries its anchor spacing in the manifest: `LayerInfo::spacing_px`, the
  profile's number, at most 768. Mosaic spaces the positions from it.
- Path label ids come from the stroke's shard and row, not its GERS id ("As built by piece A1").

## Style entries

Proposed for item 7, in the form of `plans/look.md` "The file". Colours are names from the colour sets. Sizes and
widths are in points, and any number or colour may be zoom stops.

```toml
[fonts.regular]                      # a face; label classes name it
weight = 400                         # also asked of device fonts and set on variable fonts
italic = false
Latn = ["NotoSans-Regular.ttf"]      # per ISO 15924 script, files in fonts/, in chain order
Grek = ["NotoSans-Regular.ttf"]
Cyrl = ["NotoSans-Regular.ttf"]
Arab = ["NotoSansArabic-Regular.ttf"]
Hani = ["NotoSansCJK-Regular.ttc"]
Hira = ["NotoSansCJK-Regular.ttc"]
Kana = ["NotoSansCJK-Regular.ttc"]
Hang = ["NotoSansCJK-Regular.ttc"]

[[layer]]
name = "places"
[layer.label]
village = "hidden"
[layer.label.city]
font = "bold"
size = [[4, 12.0], [10, 18.0]]       # 0 at a zoom: not shown there
colour = "place"
outline = { width = 1.5, colour = "halo" }   # optional
text = ["name"]                      # lines, top to bottom: "name", "code"
priority = 80                        # which classes win: higher first, across every label layer
padding = 6.0                        # how dense: points kept clear around the label
repeat = 300.0                       # how dense: least distance between two shown labels of the same text
icon = { name = "dot", tint = "place" }      # optional; tint optional

[[layer]]
name = "shields"
[layer.label.motorway_shield]
font = "bold"
size = 11.0
colour = "shield_text"
text = ["code"]
priority = 60
padding = 2.0
repeat = 400.0
icon = { name = "shield_motorway" }
```

```toml
[pins.title]                         # optional as a whole: without it no venue name is drawn
font = "bold"
size = [[14.9, 0.0], [15.0, 12.0]]   # 0 at a zoom: not shown there, so this is the zoom venue names show from
colour = "venue"
outline = { width = 1.5, colour = "halo" }   # optional
padding = 3.0                        # points kept clear around the name, and between it and its picture
```

- `[pins.title]` takes `font`, `size`, `colour` and `padding`, all required, and an optional `outline`.
- Every class of a label layer is a table or `"hidden"`. `font`, `size`, `colour`, `text`, `priority`, `padding`
  and `repeat` are required. `outline` and `icon` are optional.
- `font` names a face. A face names scripts by ISO 15924 code. An unknown code or an empty chain is refused, naming
  it.
- A missing font file or icon is reported by name when first needed, and the chain goes on to the device.
- The `[[layer]]` order is the draw order. `priority`, then rank, decides which label shows.

## Proposed calls

### The core (`crates/mosaic`)

```rust
pub struct FontData(Box<dyn AsRef<[u8]>>);   // bytes the host keeps alive until dropped
impl FontData { pub fn new(bytes: impl AsRef<[u8]> + Send + Sync + 'static) -> FontData; }  // as built: read-fonts needs it
pub struct DeviceFont { pub data: FontData, pub index: u32, pub name: String, pub axes: Vec<([u8; 4], f32)> }
pub struct DeviceAsk { pub id: u32, pub script: String, pub language: Option<String>, pub sample: String, pub weight: u16, pub italic: bool }
pub enum Ask { Picture(String), Font(String), Icon(String), DeviceFont(DeviceAsk) }
pub struct FaceInfo { pub index: u32, pub name: String, pub weight: u16, pub italic: bool }

impl Map {
    pub fn set_languages(&mut self, order: &[String]);   // most preferred first; empty: local names
    pub fn asks(&mut self) -> Vec<Ask>;                   // since the last call, each asked once; replaces `wanted`
    pub fn set_font(&mut self, name: &str, data: Option<FontData>);    // None: could not be read
    pub fn set_icon(&mut self, name: &str, image: Option<Image>);      // Image as for pins; drawn centred
    pub fn set_device_font(&mut self, id: u32, font: Option<DeviceFont>);
}
// Pin gains `pub title: Option<String>`, the venue's name, after `picture`.
pub fn faces(bytes: &[u8]) -> Vec<FaceInfo>;             // for `mosaic shot`'s device fonts
pub fn covers(bytes: &[u8], index: u32, text: &str) -> bool;
// Report gains Text(String).
```

### The shared layer (`crates/mosaic_sdk`)

- `MapView` gains `set_languages`, `set_font`, `set_icon` and `set_device_font`, as in the core.
- `Event` gains `FontWanted(String)`, `IconWanted(String)` and `DeviceFontWanted(DeviceAsk)`. `frame` gathers
  `Map::asks` into events. The map asks its host one way: `Map::wanted` goes, and a venue's own picture arrives as
  `Ask::Picture`, still event 5.
- `Event::into_parts` returns `(kind, text, detail, numbers)`:
  - for kind 8, `text` is the sample and `detail` is the script code, then a space and the language if there is
    one;
  - the numbers are the ask's id, its weight, 1 or 0 for italic, and 0.
- `columns.rs` turns the tag columns into a list with `split`.
- `pins_from_columns` gains `titles: &[u8], title_ends: &[u32]` after `picture_ends`. An empty title means the pin
  has none, as with pictures.

### The SDK, language-neutral

One new call and one new field, the same in the three languages:

| Call | Meaning |
| --- | --- |
| `languages` | The language order, most preferred first, as the platform's language tags. It starts empty: every label shows its local name |

| | Swift | Kotlin | TypeScript |
| --- | --- | --- | --- |
| `languages` | `var languages: [String]` | `var languages: List<String>` | `languages: string[]` |
| `Pin.title` | `var title: String?` | `val title: String? = null` | `title?: string` |

- `Pin.title` is the venue's name, optional with no value by default. It sits after `picture`.

- Each SDK replays `languages` with the rest of the state when the GPU becomes ready. It keeps no fonts or icons:
  the core asks again.
- Each SDK answers events 6 to 8 itself, from the look folder (bundle, file or HTTP, the way it reads
  `style.toml`) and the device. It never hands them to the app. A failure answers `None`, and the core reports it.
- No call throws.

### The bindings

`crates/mosaic_ios/include/mosaic.h` gains:

```c
enum { MOSAIC_FONT_WANTED = 6, MOSAIC_ICON_WANTED = 7, MOSAIC_DEVICE_FONT_WANTED = 8 };
typedef struct { uint32_t kind; MosaicText text; double lon, lat; MosaicCamera camera; MosaicText detail; } MosaicEvent;
typedef void (*MosaicRelease)(void *keep);

void mosaic_set_languages(MosaicView *view, size_t count, const uint8_t *tags, const uint32_t *tag_ends);
void mosaic_set_font(MosaicView *view, MosaicText name, const uint8_t *bytes, size_t len,
                     void *keep, MosaicRelease release);                 // bytes NULL: could not be read
void mosaic_set_icon(MosaicView *view, MosaicText name, uint32_t width, uint32_t height,
                     const uint8_t *pixels);                             // pixels NULL: missing
void mosaic_set_device_font(MosaicView *view, uint32_t id, const uint8_t *bytes, size_t len, uint32_t index,
                            MosaicText postscript_name, size_t axis_count, const uint32_t *axis_tags,
                            const float *axis_values, void *keep, MosaicRelease release); // bytes NULL: none
```

- `mosaic_set_pins` gains `const uint8_t *titles, const uint32_t *title_ends` after `picture_ends`, with the same
  readable-bytes line as the other columns.
- For kind 8: `lon` is the ask's id, `lat` its weight, and `camera.lon` 1 for italic. `detail` is empty for the
  other kinds.
- `release(keep)` is called once when the core drops the bytes. Swift passes a retained `NSData` mapped with
  `.alwaysMapped`.

JNI, behind `internal object Native`:

- `setLanguages(view: Long, tags: ByteArray, tagEnds: IntArray)`.
- `setPins` gains `titles: ByteArray, titleEnds: IntArray` after `pictureEnds`.
- `setFont(view: Long, name: ByteArray, data: ByteBuffer?)`.
- `setIcon(view: Long, name: ByteArray, width: Int, height: Int, pixels: ByteArray?)`.
- `setDeviceFont(view: Long, id: Int, data: ByteBuffer?, index: Int, axisTags: IntArray, axisValues: FloatArray)`.
- Font buffers are direct, held by a global reference until released: `Font.getBuffer()`, a mapped asset or file,
  or a copy from HTTP.
- `nextEvent` returns kind, then text, then a 0 byte, then detail.

wasm, on `MapViewCore`:

- `setLanguages(tags: Uint8Array, ends: Uint32Array)`, `setFont(name, bytes?)`, `setIcon(name, width, height,
  pixels?)`, `setDeviceFont(id)` (always none).
- `setPins` gains `titles: Uint8Array, titleEnds: Uint32Array` after `pictureEnds`.
- `nextEvent()` gains `detail`.

## Pieces

Each piece has one owner. The work runs in two waves, with MOY looking between them.

- **Wave A.** Place, water, park and peak names as points, in every script, with language order, fonts from the
  look and the device, pins first and fades. Kiln writes every candidate in wave A, paths and codes included.
- **Wave B.** Street and river names along their curves, road numbers on shields, peak heights and icons, on the
  same format.

Order:

- The main session first adds the crates MOY agrees to under item 1 to the workspace `Cargo.toml` at their latest
  stable versions, and edits `.gitignore`. After item 4 it runs `tools/look/fonts.sh`.
- A0 and A2 run first, side by side.
- A1, A3, A4, A5 and A6 then run side by side against the names above.
- A7 runs at any time.
- B1 follows A3. B2 follows A7.
- The ingests run once A0 and A1 compile and item 3 is answered. The bakes run once all code has stopped changing.

### A0. Tessera labels (`crates/tessera`)

- `Kind::Labels`, `LabelLayer`, `Candidate`, `Texts`, `NO_LANGUAGE`, `MAX_CANDIDATES`, `Manifest::languages`,
  `VERSION` = 3.
- Encoding and decoding of "Label layout".
- `check_tile` for labels, as listed there. `LabelFault` names each rule.

### A1. Kiln labels (`crates/profile`, `crates/bake`, `crates/expr` where names go, `examples/*.toml`)

- The profile keys and checks of "The profile". The new `languages` rule, and the removals of item 5 if agreed.
- The bake: point and path candidates, the cap, names per language, the local language, codes, ids, views, the
  label checks and the report. `packed_len` counts label layers. `kiln explain` shows them.
- The profiles of "Data". The two ingests and the check bake of `rome.toml` on `playbox`.

### A2. Text (`crates/mosaic/src/text/`)

- Fonts, faces, look and device asks, shaping, the cache, distance fields, the atlas and the glyph pipeline, as in
  "Text in Mosaic" and "Between text and labels".

### A3. Labels in the core (`crates/mosaic` outside `text/`, `crates/mosaic_cli`, `examples/look/style.toml`)

- Style entries and their checks. Decoding label layers. Language matching.
- Point placement, collision with pins, density, fades and staying put.
- Venue names: `Pin::title`, `[pins.title]`, their placement and taps. `mosaic shot` reads a `title` per venue
  from `venues.json`, and `tools/venues/make.swift` writes one.
- `Map`'s new calls. The sprite `tint`. The draw order.
- `mosaic shot`: `--languages`, `--device-fonts`, and answering asks from the look folder and the device fonts
  folder.
  - It renders the settled state: frames at time 0, 1, 2 and so on seconds, answering asks between them, until the
    map is not busy, at most 100 frames.
  - It prints candidates seen, labels shown, glyphs made, and milliseconds spent shaping, making glyphs and
    placing.
- `examples/look/style.toml` styles every label layer by day and by night.

### A4. Web (`crates/mosaic_sdk`, `crates/mosaic_web`, `sdk/typescript`, `tools/viewer`)

- The shared layer's calls and events. The wasm calls.
- `pins_from_columns` with titles. The wasm `setPins`.
- The TypeScript `languages` and `Pin.title`, and answers to events 6 to 8.
- The viewer's `&languages=`, and a title on each of its venues. Reports show in its notes.

### A5. iOS (`crates/mosaic_ios`, `sdk/swift`, `tools/demo/ios`)

- **First:** the device font pass. In the simulator, CoreText's pick for an Arabic, a Thai and a Japanese sample
  is read through its file URL, and the outcome is printed. If iOS refuses, iOS behaves like the web
  (`plans/look.md`), and the piece reports it.
- The C calls and the header. Swift's `languages`, `Pin.title` and answers.
- The demo's `-languages` and `-look`, and a title on each of its venues.

### A6. Android (`crates/mosaic_android`, `sdk/kotlin`, `tools/demo/android`)

- **First:** the same device font pass on the emulator, through `SystemFonts` and `Font.getBuffer()`.
- The JNI calls. Kotlin's `languages`, `Pin.title` and answers.
- The demo's extras, and a title on each of its venues. `noCompress` for font files.

### A7. Look content (`tools/look`)

- `fonts.txt` with the exact files of item 4, and `fonts.sh`, which downloads only those and checks each SHA-256.

### B1. Paths, codes, shields and icons in the core (`crates/mosaic` outside `text/`)

- Path labels. Codes under names. Icons and tint. Shield stretching. Their style entries.

### B2. Icons (`tools/look/make.swift`)

- Icons for the dot, the capital and the three shields, at 1x to 3x, from its own vector shapes, with no system
  font or symbol.

## Verification

Kept to this, run once the code of a wave has stopped changing, failures fixed in one pass. Everything is headless,
as in `plans/step3.md`.

1. **Mac.**
   - `cargo fmt --all --check`.
   - `cargo clippy --workspace --all-targets -- -D warnings`, and clippy on the wasm, iOS and Android targets.
   - `cargo test --workspace`.
   - `sdk/typescript/build.sh`, `sdk/swift/build.sh`, `gradle -p tools/demo/android assembleRelease`, and
     `xcodebuild` of the iOS demo.
   - The main session reports the size of the wasm module and of the Android library against step 3's.
2. **Server.**
   - Ingest `world-land`, then `rome-region`, reporting network bytes, store bytes and the division points with
     perspectives.
   - Bake `world.toml`, `rome-region.toml` and `rome.toml` with `check_seams` on.
   - Report per label layer and zoom: candidates, names per language and bytes; and archive bytes and bake times
     against step 2's.
3. **`mosaic shot`**, with the look's fonts. The main session looks at:
   - the world at zoom 2 at scale 2, with no languages: local names in every script;
   - the world at zoom 4.5 over Europe and over Asia, with `ja` and with `ar`;
   - Rome at zooms 11, 13 and 16, with no languages, `ja`, `ar` and `hi`;
   - the Tiber at zoom 14 in `ar` and in `ja`, at bearings 0, 45 and 160: curved, joined, never upside down;
   - Rome at zoom 13 with the default venues and `--pins-from 4`: no map name under a pin, and no venue name;
   - Rome at zoom 16 with the default venues: venue names under their pins, none touching another pin or name,
     and map names giving way to them;
   - Rome at zoom 13 at light 0, at scale 1 and at scale 3;
   - the Rome and world views again with an empty `fonts/` and `--device-fonts /System/Library/Fonts`: every script
     still drawn, now from the Mac's fonts.

   It reports the times `mosaic shot` prints for Rome at zoom 16 in `ja`.
4. **Browser.** One subagent opens the viewer and forces each backend once.
   - It opens the world at zoom 2, and Rome at zoom 14 with `&languages=ar`.
   - It pans and zooms, and returns the notes' reports and one half-scale screenshot per backend.
5. **iOS simulator.** One subagent launches the demo with the bundled look.
   - Two screenshots: the world at zoom 2, and Rome at zoom 13 with `-languages ja`.
   - Then with `-look` pointed at `serve.py` serving a folder holding only `style.toml`. It returns the same
     screenshots, now in device fonts, and the log lines naming each device font file used.
6. **Android emulator.** One subagent does the same on Android 36 and 37, with `adb`.
7. **On the phones, by MOY.** Only a real phone shows how sharp small text is at 3x, how labels behave while
   panning, and the frame rate.

Build agents write code only: no tests, no docs, and a comment only as one line at an API boundary whose behaviour
is not clear from the code.

One Review after wave B returns an ordered list of issues and proposed tests. One Follow-up pass fixes the issues
and writes the tests MOY approves.
