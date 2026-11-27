# The pipeline

Status: decided by MOY. Governs: the stages of the pipeline, who owns each decision, the words we use, and which
plan file governs what. Depends on: `AGENTS.md`, the board. Not covered: the detail of each stage (its own file).

Read this file first. Every agent gets it.

## Stages

Overture release → **Kiln ingest** (store) → **Kiln bake** (profile) → **Tessera** tiles in an archive → the **tile
door** (SDK) → **Mosaic**: tile pipeline, scene, labels, pins, draw → pixels and events → the app. The **style** and
the SDK's **policy** (language order, day and night, effect level, budgets) flow into Mosaic beside the tiles, and
the **asset bundle** (fonts, artwork and models, baked by Kiln) comes through the SDK. The **quality tools** render, compare and check every stage.

## Plan files

| File | Governs |
| --- | --- |
| `pipeline.md` | This index: stages, build order, ownership, glossary |
| `mosaic.md` | Mosaic's crates, libraries, toolchain, engine boundaries |
| `tessera.md` | The tile format (normative) |
| `style.md` | The style format (normative) |
| `data.md` | Every geographic source and what it becomes (accepted in general, decision 23) |
| `assets.md` | The asset bundle (accepted) |
| `ground.md` | The ground everything sits on (accepted, decision 25) |
| `sdk.md` | The SDK surface, the tile door and the byte source (accepted) |
| `numbers.md` | Targets and the numbers the contracts leave open (proposed) |
| `experiments.md` | The six risky ideas, each with its smallest test and pass or fail (proposed) |
| `decisions.md` | The log of MOY's decisions, append only |
| `profile-engine.md`, `wave2.md`, `issues-wave1.md` | Kiln history: Mosaic agents do not read them |

Every plan file opens with the same header: status, what it governs, what it depends on, what it does not cover.

## Build order

Moved here from the board, which holds only the architecture. Decided by MOY.

Seven stages. Each ends in something you can see and check.

- No throwaway code: every stage builds the final version of its parts. Later stages add modules; they do not rewrite
  earlier ones
- Every stage runs on iOS, Android, Safari and Chrome before the next one starts
- Every stage adds its scenes to the catalogue, so later stages cannot quietly break earlier ones
- Kiln runs in parallel: Tessera tiles for Area by stage 2, Line by stage 3, Label by stage 4, and Relief, Volume and
  Model by stage 6

| Stage | Builds | Done when |
| --- | --- | --- |
| 1 Foundations and agent tools | Module skeleton, GPU layer, frame and thread model, headless renderer, the Render, Compare and Look tools, the `tessera` core (envelope, registry, Area), a test tileset; a named scene is a scene file of camera, tileset, style, size and daylight, and draws the test tileset's triangles in one colour from the test style | An agent renders a named scene with no device and gets identical pixels twice on the same machine and backend |
| 2 A globe you can spin | Sphere, camera, gestures, host view per platform, the tile pipeline, the style system, the ground (flat), the Area kind, stars | A land-and-water globe runs on all four targets, spins identically on each, and draws zero frames at rest |
| 3 The styled map | The Line kind, day and night, level-of-detail fades, zoom from globe to street | A restyle causes no tile work, a zoom tour never shows a blank map, memory stays in budget |
| 4 Text and labels | Fonts, shaping, glyph atlas, the three label shapes, the range builder, languages | Every script family has a passing scene, zooming in and out returns the same labels, rotation changes none |
| 5 Pins and the SDKs | Pins, grouping, tap finding, selection, events, the Swift, Kotlin and TypeScript surfaces | A sample app per platform uses only the public surface, the tap table passes, thousands of pins update smoothly |
| 6 Depth | Real heights for the ground, Relief shading, buildings, trees and landmarks, light, all effects at full and light levels, see-through over pins | Each effect changes only itself, pins are never hidden, MOY has reviewed the pairs against the reference visuals |
| 7 Polish and performance | Motion tuning by feel (Apple Maps measured only if needed), budgets, the gates MOY switches on, frozen contracts | MOY signs off the side-by-side set, budgets hold on a WebGL2-class device, and Tessera, the style format, the asset bundle and the SDK surface are frozen as version 1 |

### Before building

These three things come first in the building session.

1. **Write the four contracts in full.** Tessera, the style format, the asset bundle and the SDK surface. These are
   specifications, not code
2. **Prove the six risky ideas,** each with a pass or fail result: one sphere at street-level precision; label
   visibility decided ahead of time; identical pixels from the headless renderer; wgpu holding up on phones and on
   WebGL2; the engine off the page's main thread on the web; raised terrain at street precision, with every layer
   sitting on it. These experiments are the one exception to no throwaway code
3. **Set the numbers.** Targets for frame time, memory, startup and restyling

On the bar itself: the engine design can reach Apple Maps' rendering techniques. The overall impression also depends
on the data, the style, and the tuning in stages 6 and 7.

### Deep designs

Every deep design on the board answers the same seven points:

1. Purpose, in one sentence
2. The parts inside it and what each is responsible for
3. What flows in and out, and who it talks to
4. The rules it must never break
5. What happens when something goes wrong
6. How we prove it works, including checks against the reference visuals
7. An engineer's drawing of it

## Glossary

One word per concept; agents use exactly these.

| Word | Means | Not |
| --- | --- | --- |
| Mosaic | The renderer and engine | "the engine" is fine in prose; never another name |
| Kiln | The baker: ingest and bake | "tile builder", "data track" (the data track is MOY's work on data and Kiln) |
| Tessera | The tile format and its crate | "tile contract", "MLT"; its version is "the Tessera version" |
| the four contracts | Tessera, the style format, the asset bundle, the SDK surface | |
| asset bundle | Fonts, artwork and models, baked by Kiln, delivered by the SDK, replaced whole | |
| kind | One of Tessera's six: Area, Line, Volume, Label, Model, Relief | never a feature's category |
| class | A feature's category within its layer, from the layer's closed list | Kiln's profile field `kind` becomes `class` in the Tessera profile |
| layer | A named set of features of one kind | |
| manifest | The tileset's JSON description | |
| tile package | Mosaic's decoded, immutable tile | |
| tile door | The SDK's way in for tile bytes: one Rust crate under the SDKs; platforms supply only byte reads | an app's own byte reader behind it is a **provider**; Mosaic's receiving side is the **tile source** |
| label candidate | A label Kiln offers: point, path or area | |
| label id | A label candidate's stable id | "stable id" alone |
| rank | Data importance, set by Kiln | |
| priority | The style's per-class rank offset | "weight" (a Kiln input), "prominence" (an Overture field) |
| zoom range | The zooms a layer exists in, from the manifest | "zoom gates" |
| envelope | The uncompressed start of a Tessera tile | never a zoom range |
| model name, model index | A model's name in the manifest list; its index in a tile | "model id" |
| look, rule, palette | Style terms, as in `style.md` | |
| revision | One version of the style the SDK has set | |
| Check | The one validation tool of the quality system | `crates/check` is `kiln-check`, a different tool; the `tessera` crate has a **validator** |
| contact shadow, cast shadow | The two shadow effects | "shadows", "contact shading" |

## Ownership

| Decision | Owner |
| --- | --- |
| Which features exist; data cleaning | Kiln profile |
| Generalisation, merging, sphere subdivision, line joins, triangulation | Kiln bake |
| Class vocabulary per layer, at data granularity, and each feature's class | Kiln profile; the manifest's class lists are generated from it |
| Grouping classes into looks | Style |
| Rank: data importance (prominence, area, confidence) | Kiln |
| Label priority by taste (a rank offset per label class), density | Style |
| When a label is visible | Mosaic's range builder |
| The zoom range a layer exists in, chosen for tile bytes | Kiln, stated in the manifest |
| Visible zooms, fades, label end zooms, name start zooms | Style, narrowing only |
| Label candidates, repeat spacing on long roads, label ids | Kiln |
| Names, every language stored | Kiln |
| Language order | SDK |
| Fonts, artwork and models | Kiln bakes them into the asset bundle; the SDK delivers it |
| Typography, capitals, two-language option | Style |
| Shaping, placement, collision | Mosaic |
| Physical order: bridges over roads, nested ocean-floor depths | Kiln, through Tessera |
| Layer order, and class order within a layer | Style |
| Colours, widths, materials, light, effect settings | Style |
| Road surface where lanes are drawn | Kiln, as an Area |
| A feature's identity for artwork (shield network and number, brand) | Kiln, through Tessera |
| Icon and shield artwork per class and identity | Style |
| Fade and level-of-detail mechanisms | Mosaic |
| When day turns to night, effect level, frame-rate cap, memory budget | SDK |

## Zoom precedence

The manifest's zoom range bounds the style; the style narrows it (visible zooms, label end zooms, name start zooms);
the range builder decides within what the style allows.

## The rebake line

- **Rebake** only for: which features exist, generalisation, the class vocabulary, and the byte budget (zoom
  ranges, candidate caps).
- **Restyle** (live, no tile work) for everything visual: colour, width, typography, grouping, order, density, label
  priority, visible zooms.
- Check validates a style against the profile's vocabulary without a bake, and a vocabulary change reports the style
  rules it breaks.

## What Kiln's profile changes for Tessera (data track)

- Each layer outputs one class from a closed list written in the profile, at Overture's granularity (motorway and
  trunk stay apart). Look groups such as `highway` or `major` move to the style.
- Rank is data importance only. Taste weights (`poi_rank`, `landuse_label_weight`, `road_weight`) move to the style
  as per-class offsets.
- No density thinning beyond a generous byte cap per tile: `label_grid` stops deciding crowding.
- Order inside a layer is physical only (crossing level, depth nesting); `landuse_order`, `road_order` move to the
  style.
- Zoom ranges are the widest worth the bytes; look-only cuts (`place_max_zoom`, `road_name_zoom`) move to the
  style.
- Where lane detail is emitted, the road surface is emitted as an Area from the same source.
- Label candidates carry identity for artwork as strings; Kiln never picks an icon.

Tessera bakes use a profile of their own; the MLT profile stays as it is until today's apps move to Mosaic.

Cost of data-granularity classes, accepted by MOY: tiles grow where merging across classes stops; the design loop
gains, since regrouping is a restyle.
