# Mosaic

The north star for the renderer, written with MOY on 27 November 2026. Every line is MOY's word.

This file, `plans/tessera.md` (the tile format) and `AGENTS.md` are the only sources of decisions for Mosaic. The board
(https://claude.ai/artifact/BP9oU9A4VhWhEvtv4cZGA2) shows the same thing as a picture and holds the Apple Maps
reference captures; where they differ, this file wins. Anything not written here is not decided. It goes to MOY as a
question and is never assumed, however reasonable it seems. The other files in `plans/` are Kiln's history and say
nothing about Mosaic.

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

One path. Five things go in and the pipeline does the rest.

| Input | Says |
| --- | --- |
| Data | What the world is: Overture, plus elevation for the shaded relief |
| Bake profile | What Kiln puts in the tiles |
| Style | How everything looks |
| Asset bundle | Fonts, icons and 3D models |
| App config | Pins, language order, border view, day or night, limits; set through the SDK |

Data and the bake profile go into Kiln, the baker that exists today. Kiln writes tiles in our own format, Tessera. Mosaic,
the renderer, draws those tiles with the style, the asset bundle and the app config.

- We control both ends, so the tile format is our own, made for this renderer.
- There are no modes, no alternatives and no second way of doing anything.
- On this branch Kiln writes Tessera only. MLT is removed as part of building the Tessera writer, with no switch
  and no second output. `main` stays the working MLT pipeline for today's apps.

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
| Globe and sky | Stars, atmosphere, day and night |

### Who decides what shows

- Data decides what exists. Whether trees, landmarks or other businesses are in the tiles is the bake's side.
- The style and the app config decide what shows and how it looks. Hiding something is a setting.
- The renderer hard-codes nothing in and nothing out.

## Out

- Raised 3D terrain. The ground is flat; relief is shading.
- Raised bridges. Bridges are flat and cross in the true order from Overture's levels.
- Routing, search, traffic and UI widgets.
- An editor or a style tool.
- Experiments.

## For agents

- Build what is written here. Add nothing: no extra feature, tool, format, document or step. Anything extra goes to
  MOY first.
- MOY decides what is built. A plan records only what MOY decided, in MOY's words.
- Planning happens with MOY, in short steps, top down. Long planning without MOY is the failure this file exists to
  prevent.

## Not decided

Each of these is MOY's decision, made with MOY before anything is built on it.

- Each Tessera kind's exact field widths, fixed as that kind is built (`plans/tessera.md` holds the agreed format)
- The style format
- The asset bundle's format
- The SDK surface, including whether the renderer or the app groups pins
- What Kiln changes to write Tessera
- The build order
- How agents check the renderer's output
