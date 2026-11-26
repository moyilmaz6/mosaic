# The pipeline

Status: decided by MOY. Governs: the stages of the pipeline, who owns each decision, the words we use, and which
plan file governs what. Depends on: `AGENTS.md`, the board. Not covered: the detail of each stage (its own file).

Read this file first. Every agent gets it.

## Stages

Overture release → **Kiln ingest** (store) → **Kiln bake** (profile) → **Tessera** tiles in an archive → the **tile
door** (SDK) → **Mosaic**: tile pipeline, scene, labels, pins, draw → pixels and events → the app. The **style** and
the SDK's **policy** (language order, fonts, models, day and night, effect level, budgets) flow into Mosaic beside the
tiles. The **quality tools** render, compare and check every stage.

## Plan files

| File | Governs |
| --- | --- |
| `pipeline.md` | This index: stages, ownership, glossary |
| `mosaic.md` | Mosaic's crates, libraries, toolchain, engine boundaries |
| `tessera.md` | The tile format (normative) |
| `style.md` | The style format (normative) |
| `decisions.md` | The log of MOY's decisions, append only |
| `profile-engine.md`, `wave2.md`, `issues-wave1.md` | Kiln history: Mosaic agents do not read them |

Every plan file opens with the same header: status, what it governs, what it depends on, what it does not cover.

## Glossary

One word per concept; agents use exactly these.

| Word | Means | Not |
| --- | --- | --- |
| Mosaic | The renderer and engine | "the engine" is fine in prose; never another name |
| Kiln | The baker: ingest and bake | "tile builder", "data track" (the data track is MOY's work on data and Kiln) |
| Tessera | The tile format and its crate | "tile contract", "MLT"; its version is "the Tessera version" |
| the three contracts | Tessera, the style format, the SDK surface | |
| kind | One of Tessera's six: Area, Line, Volume, Label, Model, Relief | never a feature's category |
| class | A feature's category within its layer, from the layer's closed list | Kiln's profile field `kind` becomes `class` in the Tessera profile |
| layer | A named set of features of one kind | |
| manifest | The tileset's JSON description | |
| tile package | Mosaic's decoded, immutable tile | |
| tile door | The SDK's way in for tile bytes | the app's implementation of it is a **provider**; Mosaic's receiving side is the **tile source** |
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
| Language order, fonts, models | SDK |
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
