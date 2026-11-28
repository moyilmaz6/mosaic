# The look

Everything that decides how the map looks: the style file and the art it names. Written with MOY on 27 November
2026; every part here was agreed by MOY before it was written. A part that is not here is not designed: it goes to
MOY as a question and is never assumed. `plans/mosaic.md` is the north star this file serves.

## What the look is

- A folder: the style file, plus the fonts, icons and models the style names.
- The app hands it to the SDK, from inside the app or from a URL, and can swap it at any time.
- Files load by name, only when needed: a model when it first comes into view, a script's font when that script
  first appears.
- Kiln never touches it. Kiln bakes tiles and nothing else. A tile only names a model, the way it names a road
  shield's network.
- Pin and bubble images are not part of the look. They come from the app at runtime.

## The style file

1. **One text file holds the whole look.** It is plain text in the same form as the bake profile, so the repository
   has one way of writing configuration.
2. **It speaks only in classes.** For each layer it says which classes get which look.
3. **No gaps and no defaults.** Every class in the tileset gets a look or is hidden on purpose. Mosaic checks the
   style against the tileset and refuses one with a gap, naming the class. The check covers art too: a missing
   font, icon or model is reported by name. The renderer has no look of its own.
4. **A value can change with zoom, and with day and night.** Nothing else. There are no formulas.
5. **Day and night are two colour sets in the same file.** The app gives one number between night and day, and
   Mosaic blends, so dusk is smooth.
6. **Order belongs to the style:** which layer draws over which. The one exception is physical order, such as a
   bridge over a road, which comes from the data.
7. **A restyle is instant.** A new file goes in, the lookup tables are swapped, and tiles are untouched.

## What the style sets

Each kind has a fixed set and no more.

| Kind | The style sets |
| --- | --- |
| Shapes | Fill colour |
| Lines | Width, colour, edge line, dashes, end shape |
| Volumes | Roof and wall colours |
| Models | Which model file each model name uses; tint |
| Labels | Font, size, colour, outline, icon, how dense, which classes win |
| Relief | Light direction, strength, ocean depth tint |
| Globe and sky | Space, stars, atmosphere, polar caps, the one light |

## Fonts

Fonts are one chain, not a setting. For each piece of text Mosaic looks for a font that can draw it, in this order:

1. The fonts the app supplies, in the order the look lists them.
2. The device's fonts, as the last resort.

The app's choice is what it hands in:

- Supply everything: the map looks identical everywhere and never touches a device font.
- Supply only a brand font: that text is the app's own, and other scripts fall back to the device.
- Supply nothing: the map uses device fonts throughout.

Two limits:

- A browser page cannot read installed fonts. On the web the look supplies a font for every script it wants shown;
  a script with no font is reported by name and not drawn.
- Reading device fonts on iPhone and Android is proven at build step 4. A platform that refuses behaves like the
  web.

## Icons

Icons arrive as images, the same way pin images do, so there is one way of drawing an image. The style can tint a
single-colour icon, for night.

## Exact entries

The exact names and form of every entry in the style file, and the folder's layout, are fixed when their kind is
built, agreed by MOY, and then written into this file. Until they are here, nobody assumes them. The rules above
bound them.

### The file

Signed off by MOY on 27 November 2026 as built in step 2. This replaces the step 1 form.

- First, `space` (behind the globe), `globe` (the bare surface, where no tile draws), `north_cap` and `south_cap`.
- Then two colour sets, `[colours.day]` and `[colours.night]`, with the same names in both. A colour is
  `"#rrggbb"` and is written only there. Everywhere else a colour is a name from the sets.
- Then one `[[layer]]` per layer, in draw order, first drawn first. Each has `name`, the tileset layer it styles,
  and exactly one of `[layer.fill]` and `[layer.line]`.
- Any number or colour may be stops, `[[zoom, value], ...]`: ascending by zoom, linear between, held beyond the
  ends, read at the camera's zoom.
- Mosaic blends every colour between its night and day values by the light, a number from 0 to 1.
- A pixel in the style is a point: a CSS pixel on the web, a point on iOS, a dp on Android. Agreed by MOY on 28
  November 2026, so a width looks the same on every screen. Everything is still drawn at the screen's full
  sharpness.
- The file is `style.toml`, at the root of the look folder. As built in step 3; MOY was not asked about the name.
- A style may name layers and classes a tileset does not hold. A class the tileset holds and the style does not
  name is refused, naming it. So is a colour name missing from either set.
- The style names a border's plain and `_disputed` classes, never a view class.

### Shapes

- `[layer.fill]`: one entry per class, a colour name or `"hidden"`.

### Lines

- `[layer.line]`: one entry per class, `"hidden"` or a table.
- `width`: the line itself, in pixels. `colour`. `end`: `"round"`, `"butt"` or `"square"`, the shape of a real
  end; it does not change with zoom.
- `edge = { width, colour }`, optional: the edge line, in pixels on each side. A real end's shape applies to it too.
- `dash = [on, off]`, optional: pixels along the line. Dashes apply to the line, not to its edge line.
