# Style format

Status: decided by MOY (level 1, amended by Fable's split review). Governs: the style format, normative. Depends on:
`pipeline.md`, `tessera.md`. Not covered: each module's properties (module metadata), the style tool.

The board: "The data picks the class. The style says what that class looks like. The engine ships no look of its
own." Class-based only, no expression language, our own format with a version, exactly two palettes, checked up
front, a restyle swaps tables and never reloads tiles, editable live.

## S1. One document, TOML

- A style is one TOML document (serde + toml), handed to the engine through the SDK as text.
- Its version is one integer, accepted only on an exact match, like Tessera. It names the Tessera version it was
  written for; Mosaic checks it against the manifest.

## S2. What it holds

- **Palette:** named colours and named sizes.
- **Looks:** named, reusable looks per kind (for example `primary_road`). A rule may use a look and override some of
  its values; one level only, no inheritance chains.
- **Rules:** layer + a set of classes (names from the manifest) to a look; grouping classes into looks is the style's
  job. Each class is matched by exactly one rule; a class in two rules is an error. `hidden` is an explicit look.
- **A class with no rule:** Check fails on it; at runtime it is not drawn and is reported once, so a new class never
  blanks the map in a design session.
- **Order:** the ground layers bottom to top, and the order of classes within a layer (a per-class order value in
  the compiled table). Within one crossing level, all casings draw under all cores.
- **Label priority:** a rank offset per label class (taste, such as museums before cafes), added to the data's rank.
- **Engine surfaces:** the looks of what the engine draws without tiles: space, the globe beneath the tiles, the polar
  caps.
- **Light:** the one scene light.
- **Zooms:** the style may narrow, never widen, the zoom range a layer exists in (the manifest's range); this
  includes labels' end zooms and the zoom names start at. Check rejects a curve or fade outside the manifest range.
- **Module settings:** one table per effect module, plus label density and the fade timings.

## S3. A look is a fixed set of parts per kind

Each kind's look has a small, fixed set of parts drawn in a fixed order, never a programmable layer stack:

- **Area:** fill.
- **Line:** casing, then core, both respecting Tessera's crossing order. Lane marks and crosswalks are their own
  classes from the data, styled like any line or area.
- **Volume:** roof and walls, each its own material.
- **Label:** a text style (font, size, colour, halo, letter spacing, capitals), an optional icon or shield (artwork
  chosen by class, and by the feature's identity from the tile such as a shield's network), and the per-class option
  of two-language labels.
- **Model and Relief:** their own small sets (material tint, night lights; relief strength and colour ramp).

## S4. Values

- **Continuous values** (numbers, sizes, colours) are a constant, a palette name, or a zoom curve: stops of (zoom,
  value), linear between stops, flat beyond the ends.
- **Discrete values** (fonts, icons, on/off) are a constant or a zoom curve that steps at its stops.
- **Day and night:** any continuous value may be a day-and-night pair, not only colours; the palette makes this the
  easy path. The engine only blends, by the factor the SDK sets.
- **Colours** are written in sRGB and interpolated in Oklab, for zoom curves and for the day-night blend.
- **Sizes carry a unit:** points (on screen) or metres (on the ground). A line width in metres may carry a floor in
  points, which is how roads become surfaces at street zoom without vanishing further out.
- **Resources by name:** fonts by family name (fonts come from the SDK), models by their manifest names, icon and
  shield artwork by name. Where the artwork comes from stays one of the board's undesigned corners.
- No expressions and no data-driven values: the class already is the data.

## S5. No look in the engine

Every visual value comes from the style; a missing one is an error naming the rule. Modules have defaults only for
neutral mechanics (for example a fade's curve shape), never for a colour, a size, a font or a material.

## S6. Modules own their parts

Each kind and effect module declares its parts and properties (name, type, unit, range) as typed data in the fixed
build. The style reader checks every rule against them, and the same metadata feeds the live style tool. A new
property is a change to that module and to the format version, nothing more.

## S7. Compilation

- The reader resolves names and checks everything; the compiler builds one table per layer, one row per class.
- Each frame, on the CPU, the evaluator turns curves into values for the current zoom and blends day and night,
  writing small data textures. Tiles are never touched.
- What a style change rebuilds, off the frame: label ranges, and shaped text where typography changed (L1.6's shaped
  text is keyed by style typography too). Relief normals never depend on the style: strength is applied in the shader.

## S8. Live editing, by revision

- Every style the SDK sets gets a revision. The new revision's tables and derived state are prepared off the frame
  and switched in together, between frames; nothing ever mixes two revisions.
- A newer revision cancels an older one still being prepared. A style that fails checking never replaces a working
  one; the error names the rule.
- This is the only way a style is set, in every build: live editing is not a debug mode.

## S9. Who owns which transition

- **Engine mechanisms:** level-of-detail fades between zooms, label fade in and out, horizon haze, building fade-in,
  see-through over pins.
- **Style values:** how long and how strong each is, and at which zooms buildings fade in.
