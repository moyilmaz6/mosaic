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
