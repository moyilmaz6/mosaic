# Build step 2

The working plan for step 2 of `plans/mosaic.md`: lines, border views, day and night. MOY sees a styled map from
globe to street.

This file decides nothing. Decisions live in `plans/mosaic.md`, `plans/tessera.md`, `plans/look.md`, `plans/sdk.md`
and `AGENTS.md`; where this file differs, they win. It says how step 2 is built, who builds which piece and how it is
checked. Anything it does not cover goes back to the main session, never assumed. `plans/step1.md` and its three
follow-up files hold what step 1 built and learned; this step keeps all of it.

## Answered by MOY, and waiting

MOY took the recommendation on items 2, 3, 4, 6 and 8 on 27 November 2026, and signed off items 1, 5 and 7 as
built the same day, with the pictures; the lines widths are in `plans/tessera.md` and the style entries in
`plans/look.md`.

Two places where this plan reads a north-star file closely, both shown to MOY with the picture:

- `plans/look.md` rule 6 gives order to the style. With item 3, the order of classes inside one level of one line
  layer comes from the bake; the order of layers stays with the style.
- `plans/tessera.md` says a cut gets no cap. A cut is drawn round, as a join is, so it meets its neighbour with no
  gap; the style's end shape is never applied there.

1. **The lines field widths** ("Lines layout" below). Recommended: as proposed. A point is 12 bytes. The array goes
   to the GPU as it is.
2. **What "distance along the line" measures, and what it costs.** Recommended: distance over the ground, in steps of
   about 15 cm. It is exact at tile edges. The store gains 4 bytes per stored line vertex.

   | Trade-off | Effect |
   | --- | --- |
   | Efficiency | Store: +4 bytes per stored line vertex, staircase copies included (measured on the bakes; the store holds about 10 bytes per vertex today). Tile: 4 bytes per point before Deflate |
   | Performance | Ingest: one ground length per stored segment. Bake: one pass per line in a tile |
   | Accuracy | Dashes continue exactly across tile edges, the date line included. Inside a tile, dashes are even along the drawn line. At low zoom, a wiggly line's dashes are longer than the style asks, by the ratio of the real line's length to the drawn one's |
   | Elegance | One store column and one rule. The alternative (a base per piece plus values for staircase vertices only) stores less and adds a second indexing scheme |

3. **The order inside one line layer.** Recommended: no depth buffer. Lines draw level by level, the lowest level
   first. At each level, every edge line is drawn first, then every line. Inside one level, classes draw in the
   order of the profile's `classes` list, last on top.

   | Trade-off | Recommended (order from the data) | Alternative (depth buffer, style orders classes) |
   | --- | --- | --- |
   | Efficiency | No extra GPU memory | A 4-sample depth target as large as the colour one (about 65 MB at 2560 by 1600) |
   | Performance | Per line layer: tiles times levels times 2 draws, about 200 at a city view | One draw per tile per layer |
   | Accuracy | True physical order inside a layer; layers follow the style | The same |
   | Elegance | Class order inside a level is set by the bake, not the style (`plans/look.md` rule 6 gives order to the style) | Order lives in the style. Depth values become one more concept |

4. **Fallback tiles.** Recommended: in a layer, a parent tile is drawn instead of all its needed children until every
   one of them has arrived. Today, the ready children are drawn over the parent. That doubles lines, because lines do
   not cover what is under them.

   | Trade-off | Effect |
   | --- | --- |
   | Efficiency | None |
   | Performance | Detail appears a little later while tiles load, four children at a time |
   | Accuracy | A line is never drawn twice from two zooms |
   | Elegance | One rule for every kind: a chosen tile with a chosen ancestor is not drawn |

5. **The style entries for lines, day and night, and zoom** ("Style entries" below). Recommended: as proposed. There
   are two named colour sets, `[colours.day]` and `[colours.night]`. Every colour in the file names one of them.
   Values change with zoom through stops. A line class sets `width`, `colour`, `end`, and optionally `edge` and
   `dash`. Dashes apply to the line, not its edge line.
6. **Border views** ("Border views" below). Recommended:

   | The boundary's perspective | Viewer listed | Viewer not listed |
   | --- | --- | --- |
   | `accepted_by` | border | not drawn |
   | `disputed_by` | disputed border | border |

   - A boundary with `is_disputed` and no perspectives is a disputed border for everyone. Overture's flag also covers
     "best guess" boundaries, so those draw as disputed too.
   - Every country code named in any perspective gets a table.
   - A country with no table sees no view: every disputed border is drawn as disputed.
7. **The classes and zooms of the two line layers** ("Data" below). Recommended: as listed. That is 43 transport
   classes and 6 border classes, with the old Green Menu road zooms.
8. **Data: Rome's region instead of all of Italy.** Recommended: a `rome-region` store (box
   `11.8,41.4,13.4,42.4`) holds the shapes, roads, rail, ferries and borders. The Italy job and store are dropped.
   All of Italy with roads would download about 1.2 to 2 GB more and pass the 10 GB limit.

   | | Recommended: Rome's region | Alternative: Italy with roads |
   | --- | --- | --- |
   | Downloads in the step | About 0.5 GB of borders plus an estimated 0.1 to 0.3 GB of segments; about 9.1 GB in all | Borders plus an estimated 1.2 to 2 GB of segments; about 10.3 to 11 GB in all |
   | What MOY sees | The globe with every border; Rome's region from zoom 0 to 15 | The globe with every border; all of Italy, roads to zoom 11 and Rome to 15 |
   | Bake | A minute or two | Italy's 100 s grows by its roads |
   | Repository | `examples/italy.toml` goes. `rome.toml` reads `rome-region` | The jobs stay |

## What exists at the end

- `kiln run` writes Tessera version 2 archives with shape and line layers. The `transport` layer holds roads, rail
  and ferries, each with bridge and tunnel classes and with levels from Overture. The `borders` layer holds border
  classes, their view classes and one view table per country. Every bake runs the checker on every tile, every
  shared edge and every shared corner.
- The world archive shows land and every country and region border on the globe, zoom 0 to 6. The Rome-region
  archive shows shapes, transport and borders from zoom 0 to 15.
- The viewer page and `mosaic shot` draw lines with widths, edge lines, dashes and end shapes. They switch border
  view and day or night instantly, with no new tiles.

## Facts the design rests on

Checked on 27 November 2026.

- Overture 2026-11-18.0 is still the latest release (`https://stac.overturemaps.org/catalog.json`).
- Transportation `segment` is 128 files, 72.8 GB for the whole world, 2.66 to 2.85 million rows each, each file
  covering one compact area. The Rome-region box meets the extents of files 00045 (598 MB) and 00080 (681 MB). The
  Italy box meets ten files, 6.6 GB in total.
- `division_boundary` is one file: 515.7 MB, 87,523 rows, 64 row groups, the whole world.
- Ingest reads only the row groups whose bbox statistics meet the job's box, and only `id`, `geometry`, the key and
  the columns the profile reads. Geometry dominates: `world-land` read 4.51 GB of `division_area`'s 4.6 GB.
- Kiln ingests every dataset the bake profile reads (`IngestSettings::for_profile`). So adding a transport layer to
  `examples/green-menu.toml` makes every job that bakes with it download segments for its whole box.
- The cache keys pieces by file and byte range, and a smaller box asks for a subset of the same ranges. So
  `rome-region`'s shapes come from Italy's cache, and its borders come from the world's.
- `latest` resolves through the STAC catalog. A job names a release as `https://stac.overturemaps.org/<id>`, and
  the cache folder follows that id.
- Kiln reads, per range of a segment: `subclass`, `road_flags` and `rail_flags` (flags with `between`), and
  `level_rules` (whole numbers). For `division_boundary` it reads: `subtype`, `class` (land or maritime),
  `is_disputed`, `perspectives.mode` and `perspectives.countries` (crates/settings/defaults/ingest.toml,
  crates/overture/src/types.rs).
- Overture's schema: with `perspectives`, a boundary is "one of several alternative perspectives on the same
  real-world entity", each its own feature. `accepted_by` means the listed entities accept that representation;
  `disputed_by` means they dispute it. `is_disputed` means "disputed outright or a 'best guess'".
- Segment settings carry centre lines for divided roads. They are stored only when a profile reads the centre
  dataset, `split_zoom` or `gap_m`; this step's profile reads none of them.
- The profile refuses line layers ("Tessera has no kind for them yet", crates/profile/src/profile.rs).
- Ingest joins segments into strokes, simplifies each stroke once (a keep zoom per vertex) and cuts it into zoom-13
  pieces. For lines, each piece keeps its staircase of kept neighbours outside its cell
  (crates/ingest/src/strokes.rs, crates/geom/src/cut.rs). So every tile at a zoom sees the same kept segments.
- In the bake, `join_part` links pieces into kept chains, and `spans` splits them where a range's output changes.
  `clip_lines` already clips half-open: a segment lying along the square's maximum edge is outside. A crossing is
  computed from the segment's end points in canonical order, so a segment and its twin give the same point.
  `snap_lines` rounds to the tile grid (crates/bake/src/line.rs, crates/geom/src/clip.rs, snap.rs).
- Line `merge` (join end to end, then drop short lines) works inside one tile (crates/bake/src/join.rs).
- The store has no distance along a stroke. It is version 6, and `PieceRow` has 2 padding bytes. Vertices take
  about 10 bytes each (`world-land` report).
- The expression language has no string joining. Classes are built with tables and conditions.
- wgpu 30.0.2 on WebGL2 allows 8 vertex buffers, 16 attributes, a stride of at most 255 bytes, 15 values passed
  between stages and 16 KiB per uniform binding. The GL backend emulates `first_instance` by binding per-instance
  buffers at an offset (wgpu-hal `gles/command.rs`). Alpha to coverage and `Depth32Float` exist on GL.
- Mosaic has no depth buffer; clip-space z is 0. The far side of the globe is culled by triangle winding. The canvas
  is sized in device pixels, and a tile is 512 of them. Each style change makes a new palette buffer.
- The server has 106 GB free. The cache holds 8.3 GB. Stores: `world-land` 4.3 GB, `italy` 2.9 GB, and an
  `italy-look` store of 3.0 GB that no plan names.

## Data

MOY's rule: never the whole world. Downloads stay at about 10 GB in all.

| Store | Holds | Download | Proves |
| --- | --- | --- | --- |
| `world-land` | `division_area` and `division_boundary`, whole world; baked to zoom 6 with `examples/land.toml` | `division_boundary` only, at most 0.52 GB | Every border on the globe, disputed borders under different views, the date line |
| `rome-region` | Box `11.8,41.4,13.4,42.4`: the four shape datasets, `segment`, `division_boundary`; baked to zoom 15 with `examples/green-menu.toml` | Segments, estimated 0.1 to 0.3 GB; everything else from the cache | Roads, rail, ferries, bridges, tunnels and levels from region to street; the Vatican's border at street zoom |

- Every job names the release: `source = "https://stac.overturemaps.org/2026-11-18.0"`, `cache = true`. A newer
  release can then never re-download what the cache holds.
- `examples/world.toml` bakes `world-land`. `examples/rome-region.toml` bakes `rome-region` to zoom 15.
  `examples/rome.toml` bakes `rome-region` inside `12.35,41.78,12.65,42.00` to zoom 15. It is the quick job.
- Ingest order: `world-land` first, then `rome-region`, so the borders in `rome-region` come from the cache. Each
  ingest reports `source.bytes.network`.
- The store version changes, so `world-land` is re-ingested once. `examples/italy.toml` is removed (item 8). The
  `italy` store is no longer read; the main session asks MOY before deleting it. Its cache stays.

Profile content, written by piece 2 (item 7):

- `transport` from `segment.line`, zooms 6 to 15, no buffer.
  - Classes, each plain, `_bridge` and `_tunnel`: `motorway`, `trunk`, `primary`, `secondary`, `tertiary`,
    `residential` (with `unclassified`), `living_street`, `pedestrian`, `service`, `steps`, `footway`.
  - Rail classes, each plain, `_bridge` and `_tunnel`: `rail` (standard and narrow gauge), `light_rail` (light
    rail, tram, monorail, funicular), `subway`.
  - `ferry`, from subtype `water`.
  - Bridge and tunnel come from `is_bridge` and `is_tunnel` in `road_flags` or `rail_flags`, per range.
  - `level` is `level_rules`, 0 where absent.
  - First zooms: motorway and trunk 6; primary 9; secondary and tertiary 12; residential, living street and
    pedestrian 14; service, steps and footway 15; rail and ferry 8; light rail and subway 12.
- `borders` from `division_boundary.line`, with `views = true`.
  - Base classes: `country` (from zoom 0), `region` (from zoom 4) and `maritime` (any maritime boundary, from
    zoom 0).
  - Kiln adds `country_disputed`, `region_disputed` and `maritime_disputed`, plus the view classes.
- `land.toml` gains the same `borders` layer, to zoom 6.

## Where it runs

As in `plans/step1.md`: code is edited on the Mac, and the Mac runs only check, clippy, fmt, tests, the renderer and
the viewer.

- The tree is copied to `playbox:~/Projects/.worktrees/map-baker/step2` and built there with `cargo +1.100.0`.
- Piece 2's agent copies it, runs the two ingests once pieces 1 and 2 compile, and bakes `examples/rome.toml` to
  check its own work, one job at a time. No other piece's agent connects to the server.
- The main session runs the final bakes once all code has stopped changing and copies the archives to the Mac's
  `tools/viewer/tiles/`.

## Shared names

Fixed here so pieces can be built side by side.

| Name | Is |
| --- | --- |
| `tessera::VERSION` = 2 | The format version, in tiles and the manifest |
| `tessera::Kind::Lines` | Manifest kind `"lines"` |
| `tessera::Layer` | `enum Layer { Shapes(ShapeLayer), Lines(LineLayer) }`; `Tile { layers: Vec<Layer> }`, ascending by manifest index |
| `tessera::LineLayer` | `{ layer: u16, points: Vec<LinePoint> }` |
| `tessera::LinePoint` | `#[repr(C)]`, `Pod`, 12 bytes: `{ at: [u16; 2], along: u32, class: u8, end: u8, level: i16 }` |
| `tessera::{END_FIRST, END_LAST, END_CUT}` | `1`, `2`, `4`: the bits of `LinePoint::end` |
| `tessera::check_seam` | Covers line layers as well as shape layers |
| `tessera::check_corner` | `(manifest, [&Tile; 4])`: the four tiles meeting at a corner, north-west, north-east, south-west, south-east |
| `LayerInfo::disputed` | Each view class's name, mapped to the class it shows as with no view |
| `Manifest::views` | Country code, then layer name, then view class, mapped to a class name or `null` (not drawn) |
| `kiln_core::along_steps(a: Pos, b: Pos) -> u32` | Ground length of a stored segment in along units, rounded to nearest, ties to even |
| Along unit | 2π / 2^28 radians of great circle (one world grid step at the equator, about 14.9 cm). At zoom z it is 2^(z-19) px |
| `kiln_store` section `ALONG` (tag 18), store `VERSION` = 7 | One `u32` per piece vertex of a line dataset, parallel to `XY` |
| `CellView::along: &[u32]` | Parallel to `CellView::xy`; empty for polygon and point datasets |
| `kiln_geom::Part::along` | Per part vertex; `cut` copies it like `keep` |
| Profile keys of a line layer | `class`, `classes`, `level` (an Int expression, absent = 0), `views` (`true`, only from `division_boundary.line`) |
| `Map::set_view(&mut self, country: Option<&str>)` | The core's border view; a code with no table is no view and is reported |
| `Map::set_light(&mut self, light: f32)` | 0 is night, 1 is day, clamped |
| `Viewer::set_view`, `Viewer::set_light` | The same, exported by `mosaic_web` |
| `mosaic shot ... --view <code> --light <0..1>` | Defaults: no view, light 1 |
| Viewer URL | `&view=<code>&light=<0..1>` |
| `examples/rome-region.toml`, store `rome-region` | The region job |
| Layer names | `transport`, `borders` |

The SDK's names for view and light are fixed at step 3 (`plans/sdk.md`). These are the core's calls.

## As built so far

- Piece 0 is in: `crates/tessera` at version 2, with every name in "Shared names" as written there.
  - `LayerInfo` gains `disputed: BTreeMap<String, String>`; `Manifest` gains
    `views: BTreeMap<country, BTreeMap<layer name, BTreeMap<view class, Option<class name>>>>` (`tessera::Views`).
    Both are always written. `Manifest::new(stamp, layers)` starts with no views; the bake sets `manifest.views`.
    `to_json` refuses a bad manifest.
  - A view's target, in `disputed` and in a country's table, is a plain class of the same layer. Every country in
    `views` has a table for every layer with view classes, and each table's keys are that layer's `disputed` keys.
  - `Layer::index()` and `Layer::kind()`; errors `Error::Kind`, `Error::Line { layer, point, fault: LineFault }`,
    `SeamError::Line { layer, class, level, at, along }`, `SeamError::Corner { layer, class, level, along }`.
  - `check_tile` for lines also holds every point of a line to its first point's class and level.
  - `check_seam` for lines compares the cut points on the shared side, corners left out; real ends on the edge are
    not compared. `check_corner` wants every (class, level, along) among the four tiles' cut points at the corner
    an even number of times, so a line that touches the corner and turns back pairs with itself.

- Piece 1 is in: store version 7 with `ALONG`, every name as in "Shared names".
  - `along_steps` orders its two points first, so (a, b) and (b, a) give the same value; it uses only Kiln's own
    maths, so it is the same on the Mac and the server.
  - A stroke's along is the running sum over the vertices kept at the store zoom, from 0 at its first vertex, in
    the stored direction. A sum past `u32` stops the ingest, naming the stroke.
  - `cut` takes one more output, `along`, after `keep`. `CellView::along` is indexed like `xy`; piece i's slice is
    `cell.vertices(i)`. The report counts `store.bytes.along`.
  - Strokes are built per zoom-8 cell, and a stroke ends at that cell's border. So along starts again at 0 where
    a line crosses a zoom-8 cell border or the date line, and the line has a real end there on both sides. Tile
    seams are not affected: `check_seam` compares cuts, not real ends.

- Piece 3 is in: `crates/mosaic` draws lines, day and night, and views; `mosaic shot` has `--view` and `--light`.
  - Style file: `space`, `globe`, `north_cap`, `south_cap` come first, before `[colours.day]`, since TOML would
    otherwise read them into a colour set. `"hidden"` is never a colour name. `end` does not change with zoom.
    Values are evaluated at the camera's zoom.
  - A real end's shape applies to the edge line too. A segment with an end beyond the horizon is not drawn.
  - A bad tile counts as not arrived, so its parent keeps covering its block; a missing tile is empty.
  - The view table applies to shape layers as well as line layers. A view code with no table is reported once
    (`Report::View`) and draws no view.
  - The GL backend was not run on the Mac natively; every shader entry point translates to GLSL ES 3.00. The
    browser check covers it.

- Piece 4 is in: the viewer takes `view` and `light` from its URL. GPU errors are reports (`Report::Gpu`), and the
  page reads reports once a second as well as after each delivery.
- WebGL2 drew black once a line pipeline was bound: the pipelines masked out alpha, and wgpu's WebGL present does
  not reset the colour mask. Every pipeline now writes all channels; lines keep the target's alpha with a blend.
  Both backends match within 1 in 255 on the synthetic archive.
- Piece 2 is in: Kiln bakes `transport` and `borders`. The world, Rome's region and Rome bake with `check_seams`
  on; lines get no excuse.
  - The line unit snaps to the tile grid, then clips, so every crossing and corner agrees exactly.
  - A class or level change inside a kept segment is clipped on the whole kept segment and trimmed, so a tile that
    never reads the change gets the same crossings and along as its neighbour.
  - Line `merge`, `min_length` and line buffers are gone from the profile and the bake.
  - Downloads: borders 0.51 GB, Rome's region segments 0.14 GB. `world-land` is 5.3 GB (along 0.18 GB),
    `rome-region` 0.17 GB.
  - Overture 2026-11-18.0 has no perspectives on any `division_boundary` row (checked in the raw Parquet: 87,523
    of 87,523 null). So this release gives no view classes: 79 boundaries carry `is_disputed` and draw as disputed
    for everyone. Views are proven on the synthetic archive only.

## Open with MOY

- Dashes start again where a line crosses a zoom-8 cell border (about every 150 km) or the date line: one uneven
  dash. Item 2 said they continue exactly across every tile edge. Explained to MOY on 27 November 2026 with a
  render of the Kosovo border; MOY has not chosen between leaving it and building the stage that carries the
  distance across. It stays as built until MOY says otherwise.

## Settled with MOY

- A store is current when its version matches, not only for the build that wrote it: `plans/step2-followup.md`.
- The review's fixes and five tests: the same file.

## Lines layout

Proposed for item 1. Every number is little-endian. After the tile header, a layer in the body opens with its
manifest index, so the manifest's kind says which layout follows.

| Field | Width |
| --- | --- |
| Layer head | Manifest index `u16`, point count `u32` |
| Point | 12 bytes: x `u16`, y `u16`, along `u32`, class `u8`, end `u8`, level `i16` |

- **A line** is a run of two or more points. Its first point has `END_FIRST` and its last has `END_LAST`.
  `END_CUT` is added to an end where Kiln cut the line at the tile edge; the line goes on in the neighbour. Inner
  points have 0.
- **One line, one class and one level.** A class or level change along a stroke ends one line and starts the next.
  Those ends are real ends.
- **Order.** Lines are sorted by level ascending, then by class index ascending. A line's points follow the
  stroke's direction. No two consecutive points of a line are equal. `along` does not decrease along a line.
- **Storage.** The array is stored as wrapping differences per field from the previous point.
- **Along.**
  - At a stored vertex, it is the stroke's stored ground distance from its start.
  - At a cut, it is interpolated in whole numbers from the cut segment's two ends, taken in canonical order, so both
    tiles compute the same value.
  - Between the two ends of a line in a tile (each a cut or a real end), Kiln spreads the difference in proportion
    to the drawn ground length.
- **Level** comes from Overture. A value outside `i16` stops the bake, naming it.
- **On the GPU.**
  - The point array is one vertex buffer, used as it is. It is bound twice with instance step: at a level run's
    first point (point A) and one point later (point B).
  - Each binding reads `Uint16x2` at 0 (position), `Uint32` at 4 (along) and `Uint32` at 8. The shader splits
    the last one: class is the low byte, end the next byte, level the high 16 bits taken signed.
  - A third buffer is Mosaic's own template: a rectangle along the segment with a half disc at each end.
  - Instance i draws the segment from point i to point i+1. It is skipped when point i has `END_LAST`.
  - That makes 7 attributes and 3 buffers, with a stride of 12.
- **Level runs.** The array is sorted, so Mosaic finds each level's run while decoding. A run is drawn by binding
  the buffer at its first point.
- **Ends on screen.** Inner points and cuts draw round, so joins are round and a cut meets its neighbour without a
  gap. A real end takes the class's `end` from the style.
- **Manifest.**
  - A line layer with views lists its view classes in `classes` (at most 256 classes in all) and maps each in
    `disputed`.
  - `views` holds one table per country, and each table covers every view class.
  - View classes are named `<base>|<mode>|<sorted codes>`, for example `country|accepted_by|IN`.

## Style entries

Proposed for item 5. A colour value is `"#rrggbb"` and appears only in the colour sets.

```toml
[colours.day]
land = "#f3f0e8"
ocean = "#aecde0"
motorway = "#f7c873"
motorway_edge = "#d9a24a"
border = "#9a8fb0"

[colours.night]                     # the same names as [colours.day], nothing more or less
land = "#1d222b"
ocean = "#0f1a26"
motorway = "#8a6a3c"
motorway_edge = "#5a4426"
border = "#6c6484"

space = "space"                     # names from the colour sets
globe = "ocean"
north_cap = "ocean"
south_cap = "land"

[[layer]]
name = "earth"
[layer.fill]
land = "land"

[[layer]]
name = "transport"
[layer.line]
service = "hidden"
[layer.line.motorway]
width = [[6, 1.0], [10, 3.0], [15, 14.0]]  # px, the line itself
colour = "motorway"
edge = { width = 1.0, colour = "motorway_edge" }  # px on each side; absent means none
end = "round"                       # "round", "butt" or "square"
[layer.line.rail_tunnel]
width = 1.5
colour = "rail"
dash = [4.0, 3.0]                   # px on, px off, along the line; absent means solid
end = "butt"
```

- **Zoom.** Any number or colour may be `[[zoom, value], ...]`: stops ascending, linear between them, held beyond the
  ends, evaluated at the camera's zoom.
- **Day and night.** Mosaic blends every colour as day times `light` plus night times (1 - `light`), in the authored
  values.
- **Classes.** The style names base classes and `<base>_disputed` classes, never view classes. A class the tileset
  holds is styled or hidden; a gap is refused by name. A colour name missing from either set is refused by name.

## Border views

- **Classes.** Kiln reads `is_disputed` and the perspectives per range of a `borders` stroke.
  - No perspectives: the class is `<base>`, or `<base>_disputed` where disputed.
  - Perspectives: a view class per distinct base, mode and country set.
  - A pre-pass over the layer's tuples before the first tile finds every view class and every country named.
- **Tables.** Each view class gets its no-view target (`<base>_disputed`) and one entry per named country, by item
  6's rule.
- **In Mosaic.** The chosen view's table is applied to the per-class tables (palettes and line paints) before the
  style values are used. Switching view rewrites uniforms only.

## Pieces

Each piece has one owner.

- Piece 0 goes first.
- Pieces 1, 2 and 3 then run side by side against the names above.
- Piece 4 follows 3.
- The ingests run once 1 and 2 compile; the bakes run once all code has stopped changing.

### 0. Tessera line kind (`crates/tessera`)

- **Kind and version.** `Kind::Lines`, `Layer`, `LineLayer`, `LinePoint`, the end bits, and `VERSION` = 2.
- **Encoding.** Write and read the lines layout, with wrapping differences per field. `Decoder::decode` hands back
  `points` ready for `bytemuck::cast_slice`.
- **Manifest.** `disputed` and `views`, refused when a table misses a view class or names a class not in the
  layer.
- **`check_tile` for lines.**
  - Positions on the grid, and classes in the list.
  - End bits well formed: first, then inner points, then last; at least two points; cut only on a first or last
    point.
  - A cut point lies on the tile border.
  - No equal consecutive points, and along does not decrease.
  - Order by level, then class.
- **`check_seam` for lines.** On the shared side, the sorted cut points, given as (place along the edge, class,
  level, along), are the same on both tiles. Corner points are left out.
- **`check_corner`.** The cut points of the four tiles at their shared corner pair up among themselves by class,
  level and along.

### 1. Kiln store and ingest: along (`crates/store`, `crates/ingest`, `crates/geom/src/cut.rs`, `kiln_core`)

- `kiln_core::along_steps`: haversine on unprojected positions, in along units.
- **Strokes.** When a stroke is gathered, every stored vertex gets its distance from the stroke's start: a running
  sum of `along_steps` over its stored segments, in whole numbers.
- **Cut and store.** `Part::along`; `cut` copies it per piece vertex, staircases included.
- **Store version 7.** The `ALONG` section for line datasets, written, hashed by the ingest check, and exposed as
  `CellView::along`.

### 2. Kiln line layers (`crates/profile`, `crates/bake`, the rest of `crates/geom`, `examples/*.toml`)

- **Profile.** Accept line layers with `class`, `classes`, `level` and `views`. Refuse `buffer_px`, line `merge`,
  `smooth`, `attributes`, `feature_ids` and `label_grid` on them; line `merge` works inside one tile and would break
  seams. A class not in the list stops the bake, naming it.
- **Line unit.**
  - No buffer; the tile is clipped exactly, keeping today's half-open rule.
  - Carry along through `join_part`, `spans`, the clip (a whole-number value at each crossing) and snap. Snap never
    drops a cut point.
  - Mark cuts from the clip: an end is a cut where the line goes on outside the tile.
  - Split segments at the shape cell grid so lines follow the globe, with the same cells as shapes.
  - Spread along between the line's ends, then sort lines by level and class and write a `LineLayer`.
- **Views.** The pre-pass, the classes and the tables in the manifest. More than 256 classes stops the bake.
- **Every bake.** `check_tile`, `check_seam` and `check_corner` on every line tile, shared edge and corner. Lines
  get no excuse. If line tiles do not agree at their edges, stop and report the cause; never loosen the check.
- **Examples.** The profiles and jobs in "Data"; `packed_len` counts line layers.

### 3. Mosaic core and `mosaic shot` (`crates/mosaic`, `crates/mosaic_cli`, `examples/look/style.toml`)

- **Style.** The colour sets, zoom stops, `[layer.line]` entries and the checks above. `examples/look/style.toml`
  styles both layers by day and by night.
- **Per-class tables.**
  - Each frame, the core evaluates zoom, light and view into one persistent uniform per layer, written in place.
  - Shapes keep their palette.
  - A line layer gets 256 entries of 3 `vec4`, 12 KiB: fill colour with the end shape, edge colour with the edge
    width, then half width, dash on-fraction, 1/period and fract(65536/period) in along units.
- **Line pipeline.**
  - The capsule template, drawn instanced.
  - The vertex shader widens in screen pixels and collapses hidden classes, zero edges and segments beyond the
    horizon.
  - Dash phase is taken from the whole-number along split into high and low halves, so it stays exact at street
    zoom.
  - Dash ends use alpha to coverage.
  - No depth buffer (item 3).
- **Draw passes.** Per line layer, for each level ascending: the edge pass over every chosen tile, then the line
  pass.
- **Fallback.** The rule in item 4.
- **Calls.** `Map::set_view` and `Map::set_light`, plus `--view` and `--light` on `mosaic shot`.

### 4. Browser binding and viewer (`crates/mosaic_web`, `tools/viewer/`)

- Export `set_view` and `set_light`.
- The page reads `view` and `light` from its URL and keeps reloading on its own.

## Verification

Kept to this, run once the pieces are in, failures fixed in one pass.

1. **Mac.** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace`, `tools/viewer/build.sh`.
2. **Server.**
   - Ingest `world-land`, then `rome-region`, reporting network bytes and store bytes, with the `ALONG` section
     apart.
   - Bake `world.toml`, `rome-region.toml` and `rome.toml` with `check_seams` on.
   - Report per layer and zoom: points, archive bytes and bake time.
   - Report the view classes and the countries with tables. If no two countries' tables differ anywhere, stop and
     report.
3. **`mosaic shot`.** The main session looks at:
   - the globe with no view;
   - one disputed border, at zoom 5, under no view and under two countries whose tables differ;
   - the region at zoom 8 by day;
   - Rome at zoom 13 at light 1, 0.5 and 0;
   - a bridge over a road at zoom 16;
   - a dashed line crossing a tile edge at zoom 14.
4. **Browser.** One subagent opens the viewer, forces each backend once with a view and a light set in the URL, and
   returns one half-scale screenshot of each.

Build agents write code only: no tests, no docs, and a comment only as one line at an API boundary whose behaviour
is not clear from the code.

One Review after all five pieces returns an ordered list of issues and proposed tests. One Follow-up pass fixes the
issues and writes the tests MOY approves.
