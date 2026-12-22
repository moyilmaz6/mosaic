# Mosaic

The north star for the renderer, written with MOY on 27 November 2026. Every line is MOY's word.

This file, `plans/tessera.md` (the tile format), `plans/look.md` (the look), `plans/sdk.md` (the SDK),
`plans/release.md` (the release) and `AGENTS.md` are the only sources of decisions for Mosaic. The board
(https://claude.ai/artifact/BP9oU9A4VhWhEvtv4cZGA2) shows the same thing as a picture and holds the Apple Maps
reference captures; where they differ, this file wins. Anything not written here is not decided. It goes to MOY as a
question and is never assumed, however reasonable it seems.

## What we are building

A world map that shows our partner venues (cafes, restaurants, bars, venues; tens of thousands of them, worldwide) as
pins, and looks as good as Apple Maps.

- It is visual. Nobody uses it for directions.
- It is accurate enough that people recognise their own neighbourhood. It does not have to be exact.
- It is one map from the whole globe down to the street: pan, zoom, rotate, tilt.
- It is deployed globally: every script, the app's choice of language, and each country's own view of disputed
  borders.
- The venue map is the first use. The renderer is ours to use in other projects.

## The bar

Apple Maps' rendering is the baseline. The bar is its polish, not a look to copy: the style is ours. Only MOY decides
what we do differently, what we add and what we leave out.

## The pipeline

One path. Four things go in and the pipeline does the rest.

| Input | Says |
| --- | --- |
| Data | What the world is: Overture, plus elevation for the shaded relief, and a second source only where Overture lacks the data |
| Bake profile | What Kiln puts in the tiles |
| Look | How everything looks: the style file, plus the fonts, icons and 3D models it names. The app supplies it and can swap it at any time |
| App config | Pins, language order, border view, day or night; set through the SDK |

A second source is taken only where Overture lacks the data, never because Overture is expensive to read. As of
step 6 these are: AWS Terrain Tiles for elevation; Natural Earth for a city's importance, the names of oceans,
seas, ranges and continents, and the rivers and lakes of world zooms; Daylight's land cover at world zooms, for
now. Kiln writes the credits of every source a bake used into the archive, and the SDK hands them to the app, which
shows them as it likes. MOY, 30 November 2026: "Archive carries them".

Data and the bake profile go into Kiln, the baker that exists today. Kiln writes tiles in our own format, Tessera. Mosaic,
the renderer, draws those tiles with the look and the app config.

- We control both ends, so the tile format is our own, made for this renderer.
- Kiln bakes tiles and nothing else. The bake is the slow, heavy part, so nothing that changes often passes
  through it. All art belongs to the look.
- There are no modes, no alternatives and no second way of doing anything.
- Kiln writes Tessera only. MLT was removed with the Tessera writer, with no switch and no second output. MOY,
  29 November 2026, told that `main` then no longer bakes MLT: "we should merge it".

## The renderer

- Display only. It shows the world and the pins.
- One Rust codebase, with SDKs in Swift, Kotlin and TypeScript.
- Written for WebGPU, aiming for the best. Where a device has no WebGPU it falls back gracefully to WebGL2.
- One way of each thing: one sphere at every zoom, flat ground, one tile format, one style format.
- Small and opinionated in how it is set up, as `AGENTS.md` says. General only in what it can draw.
- We own most of the code. Every outside library is MOY's decision.

### What it draws

The renderer draws kinds of things, not specific things. Each is built once.

| Kind | Serves |
| --- | --- |
| Flat shapes and lines | Land, water, land cover, parks, roads, rails, ferry lines, borders, building footprints |
| Extruded buildings | 3D buildings |
| Placed 3D models | Landmarks, trees, anything else |
| One light, with shadows | Buildings and models |
| Shaded relief | Land and the ocean floor |
| Labels | Straight and curved text in every script, with an optional icon: places, roads, shields, badges |
| Pins | The venues; tappable |
| Markers | The app's own images, models and circles, such as where the person is; tappable (`plans/sdk.md`) |
| Glows | Thousands of the app's own places as points of light, under the pins (`plans/sdk.md`) |
| Globe and sky | Stars, atmosphere, day and night |

### Who decides what shows

- Data decides what exists. Whether trees, landmarks or other businesses are in the tiles is the bake's side.
- The look and the app config decide what shows and how it looks. Hiding something is a setting.
- The renderer hard-codes nothing in and nothing out.

## Where landmark models go

MOY, 9 December 2026. The audience and the launch are Europe as a whole, continental Europe and not only the EU.
Within it the focus follows where people go out to eat, drink and have coffee together: "Italian and Spanish will
probably use this app more than someone from Poland"; "We also pay attention to Turkey quite a bit because they
have the exact culture that this app needs".

- Only significant places get a model: "Our classification shouldn't be a landmark. It should be like the
  significant ones, not all of it": the attractions people go to and the important ones.
- Three levels, shown to MOY as a table: "having a full focus, be present, and then like to recognize".
  - Full focus: Italy, Spain, Turkey and Ukraine, their biggest cities, every significant place. Ukraine was
    added by MOY on 10 December 2026: "we should add Ukraine to our high focused country list".
  - Present: the rest of Europe, each country's capital and best-known cities, the places everyone knows.
  - Recognised: the rest of the world, its icons, "so that when people travel around, like we also recognize all
    those places, but maybe put less focus on it".
- Landmarks are placed at runtime, not baked. MOY on 9 December 2026: "I thought the render was passing in these
  models so that the map is decoupled from the 3D models, and 3D models are put on top of it"; shown the two ways
  side by side with their cost, and the rule below: "Okay, this makes so much sense"; "Yes, move landmarks to
  runtime".
  - What comes from the data is baked: roads, buildings, where trees stand. What we choose by hand is a list the
    renderer reads: landmarks.
  - The list says which model stands where and which way it faces. The renderer places each model and hides the
    buildings under it. Until a model has arrived, the ordinary building stands there.
  - Adding, moving or removing a landmark changes the list and the models, never the map archive.
  - Each landmark keeps its own "visible from" zoom (MOY, 8 December 2026: "Yes, per landmark").
- A country can move up a level at any time: "We can always add france and UK here as well"; "if I want to put
  more attention to a country, I will do it later on".
- Models are built and judged in batches, "without lowering the quality".
- How models reach the app (a CDN, by region, cached on the device, compressed) is decided after the map feels
  live: "for now, let's just focus on like making this map feel as live as we can".

## Out

- Raised 3D terrain. The ground is flat; relief is shading.
- Raised bridges. Bridges are flat and cross in the true order from Overture's levels.
- Routing, search, traffic and UI widgets.
- A style editor, or any tool that becomes a product of its own.
- Experiments.

## Build order

All six steps are built and signed off by MOY, the last on 29 November 2026. The step plans and their reviews are
in the repository's history, not in its tree.

Each step is one slice through the whole pipeline: Kiln writes one more kind into Tessera and Mosaic draws it. There
is never a format without a renderer, or the reverse, and every step ends in something MOY can look at.

| Step | Builds | MOY sees |
| --- | --- | --- |
| 1 | Shapes, the globe, the camera, the smallest possible style | Land and water on a globe that spins and zooms |
| 2 | Lines, border views, day and night | A styled map from globe to street |
| 3 | Pins and the three SDKs | The venues on the map, on an iPhone and an Android phone |
| 4 | Labels in every script, language order | A readable map |
| 5 | Volumes, models, light and shadows, tilt | The 3D city |
| 6 | Relief, stars, atmosphere, polish against the Apple captures | The finished look |

What Kiln gains at each step follows from `plans/tessera.md`:

| Step | Kiln gains | MOY decides, when the step arrives |
| --- | --- | --- |
| 1 | A bake profile that writes classes; triangulating; curving for the globe; the Tessera writer and checker. MLT is removed here | Nothing |
| 2 | Distance along lines, end marks, levels, tunnel and bridge classes, border classes and the view tables | Nothing |
| 3 | Nothing. Pins come from the app | Nothing |
| 4 | Label candidates: points and paths, rank, names per language, short codes, ids | Which languages a tileset carries, and which fonts the look ships |
| 5 | Volumes: roofs, heights, real edges. Model placements | Where model placements come from: a landmark list, generated trees, or none yet |
| 6 | Reading elevation data, and the height grid per tile | Which elevation source, and how Kiln reads its files |

- After step 1 this branch's tiles hold only land and water. Roads return at step 2 and text at step 4.
- Pins come before labels: the product's skeleton runs on a phone first.
- It runs first in a browser page on the Mac, which is also MOY's viewer. The web is the most restricted target, so
  its limits are met from step 1. Phones join at step 3.
- Step 1 needs only wgpu from outside, with the browser binding it brings on the web. Any other library is MOY's
  decision when its step arrives.

## Internal tooling

Internal tooling is welcome. It makes manual steps automatic and lets MOY and agents see what changed.

- It stays tooling: small, and never the product.
- It follows the renderer. A tool is built in the step that needs it, never before the thing it looks at exists.
- The viewer page reloads on its own when the look or the tiles change, so MOY can watch changes as agents make
  them.
- Agents check their work by rendering a view to an image without a device, with the same drawing code, or by
  opening the viewer page and taking a screenshot. MOY judges the look.

## For agents

- Build what is written here. Add nothing: no extra feature, tool, format, document or step. Anything extra goes to
  MOY first.
- MOY decides what is built. A plan records only what MOY decided, in MOY's words.
- Planning happens with MOY, in short steps, top down. Long planning without MOY is the failure this file exists to
  prevent.

## Not decided

Each of these is MOY's decision, made with MOY before anything is built on it.

- Each Tessera kind's exact field widths, fixed as that kind is built (`plans/tessera.md` holds the agreed format)
- The look's exact entries, fixed as each kind is built (`plans/look.md` holds the agreed rules). Step 1 needs the
  smallest part: a class to a colour
- The SDK's exact calls, fixed at step 3 (`plans/sdk.md` holds the agreed rules)
