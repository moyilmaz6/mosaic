# Tessera

Status: decided by MOY (level 1). Governs: the tile format, normative. Depends on: `pipeline.md`, `mosaic.md`, `ground.md`.
Not covered: byte layouts (the `tessera` crate's registry), Kiln's stages that produce it.

Tessera is the tile format of the pipeline. Kiln writes it, Mosaic reads it, Check validates it. The shared crate
`tessera` owns it: types, the section registry, encoder, decoder and validator. Baker and renderer are one system:
every byte in a tile exists because the renderer draws it, and every expensive step happens once, in the baker.

This document is normative and present tense. Byte layouts, ids and strides live only in the crate's registry;
Check fails when the tables here and the registry disagree. Decisions and their history are in `plans/decisions.md`.

## 1. Version

- One integer, `tessera::VERSION`, raised on any change to bytes or meaning. It is written in every tile envelope and
  in the manifest. A reader accepts only its own version: no minor versions, no feature flags, no reserved fields, no
  skipped unknown sections. Stage 7 freezes it at version 1.

## 2. Where tiles are

- The Web Mercator quadtree (z/x/y). Mosaic wraps each tile onto the sphere.
- Tiles cover latitudes to about ±85.05°. Mosaic fills the polar caps with a look from the style; caps carry no
  geographic detail.
- The tileset has a deepest zoom. Past it, Mosaic over-zooms whole tiles up to the camera's zoom limit. It never
  pairs one layer of a tile with another tile's layer, with one exception: the ground. Where a tile has no Relief,
  Mosaic takes the ground's heights from the nearest ancestor tile that has it (`ground.md` G5).

## 3. A tile

- One blob per tile, little-endian, in two parts:
  - **Envelope**, never compressed: magic, version, compression, inflated body size, and a short tileset digest.
  - **Body**, compressed as one zlib stream: the section directory, then the sections.
- Before allocating, a reader checks the inflated size against the manifest's limit. A digest that differs from the
  manifest's refuses that tile with an error event, and its stand-in stays: a stale manifest never draws fresh tiles.
- A tile carries no key; the tile door already knows which tile it asked for. So identical tiles (open ocean, inland
  fills) are byte-identical and the archive stores them once.
- The container never compresses Tessera tiles (PMTiles compression "none"), so the format does not depend on it.
- A tile holds layers. Each layer has exactly one kind: Area, Line, Volume, Label, Model or Relief.
- A tile is complete for its square: every layer it has is whole there. A tile absent from the archive is empty,
  never "not ready".
- No property bags and no per-feature objects. Sections are copied to the GPU as they are.

## 4. Sections

- A section is identified by its layer (or the tile-wide namespace, for the string table) and a section id scoped to
  the layer's kind. Each directory entry also names the kind, so a single tile can be checked or dumped alone.
- The element type and stride of a section follow from its id; a tile never describes its own layout.
- Canonical form: directory sorted; sections in directory order, each starting on a 4-byte boundary, zero padding,
  no gaps, no overlaps, no unreferenced bytes; count × stride = length. Alignment serves GPU copies and JS typed
  arrays.
- Adding a kind is one enum variant, one module and one registry entry. Encoder, decoder and validator are all
  driven by the registry.

## 5. Positions and precision

- Tile-local `int16` x and y on a power-of-two extent per zoom, given by the manifest, with the tile's centre at 0
  (decision 39): a tile spans minus half the extent to plus half, with headroom of at least one tile on each side. The deepest extent comes from a stated error budget at the deepest over-zoom.
- Neighbouring tiles agree exactly on shared edges: the same snapped coordinates, the same subdivision.
- Across zooms too (decision 31): Kiln finds where each feature crosses a tile edge on the full-detail geometry and
  pins that point; generalisation at every zoom keeps it, so a parent and its child meet exactly on their shared edges.
- Kiln subdivides long edges at low zoom so geometry follows the sphere.
- Mosaic places each tile on the sphere from an `f64` placement relative to the camera, computed on the CPU. The
  shader sees tile-local offsets only. Mosaic tags vertices with their tile's slot in a stream of its own; wire
  sections copy unchanged.

## 6. Features

- A feature in a draw kind (Area, Line, Volume) is not a row: everything a shader needs is written into each vertex
  (class, and for Volume and raised Lines and Areas their heights and crossing order). There are no per-feature tables in draw kinds.
- Model instances are rows: one instance is one row.
- Label ids exist because the renderer uses them, to remove duplicates across tile edges and zooms. Other
  kinds carry none; a unioned area has no single source feature anyway.
- There is no per-feature state (hover, selection, hide). Pins are the only thing tapped; the map reports a tapped
  place, not a tapped feature.

## 7. Kinds

Every draw kind arrives as vertex streams plus triangle-list indices, local to the tile. Mosaic copies them into
shared buffers, rebasing indices as it copies, so one layer draws across all tiles in about one draw, on WebGL2 too.

- **Area:** triangulated. Where Kiln emits lane-level detail (lane marks, crosswalks, medians), it also emits that
  road's surface as an Area from the same source, so the marks fit the road. Lines stay width-free everywhere else.
  A bridge's road surface Area is raised: it carries its deck's absolute height per vertex.
- **Line:** per vertex, the extrusion direction in half-width units, side and join flags, and distance along the
  line in metres from the line's own start in its source direction, measured before clipping and simplification.
  Ends made by clipping are marked as continuing and get no cap. No width. Bridges and overpasses are raised: each
  vertex carries its deck's absolute height in metres above the datum, and the line a crossing level: physical order
  only; the order of classes is the style's.
- **Volume:** the footprint, triangulated, plus its real outline edges (never edges made by clipping), with height
  and base height above the building's ground height. Each vertex carries that ground height, the same for the whole
  building: the lowest drawn ground on its outline. Mosaic draws walls from those edges, starting below the ground
  height by the vertical error budget.
- **Model:** instances: model index, position, rotation, scale.
- **Relief:** two layers (`ground.md` G1). `ground` is where things stand: land at its true height, every water
  surface flat at its own level. `seabed` is the depth of water below its surface, zero on land, and is only shaded.
  Each is a grid of (2ⁿ + 1)² `int16` heights on the tile's corners and edges, n per zoom in the manifest, so
  neighbours share edge samples exactly. Every cell splits into two triangles along the south-west to north-east
  diagonal, everywhere and at every zoom, and the height inside a cell is linear on its triangle: one rule for Kiln,
  the CPU sampler and WGSL. Every sample position of a tile is a sample position of its children, with the same
  decoded height. One height step per layer for the tileset, a per-tile offset in whole steps: a shared sample decodes to the
  same height in every tile. Heights, not normals: exaggeration and light are style values, and Mosaic derives
  normals at upload.
- **Placement** (`ground.md` G4): Area, Line, Label anchors and pins are draped: they carry x and y, and Mosaic lifts
  each vertex to the ground. Bridges and overpasses, their road surfaces and their label paths are raised, with
  absolute heights from one deck profile per bridge, so all three agree. Volume carries its ground height; a Model
  stands on the ground at its anchor.
- **Label:** see section 8.

## 8. Labels and text

- A label candidate is a point, a path or an area, with rank, class, label id, names and, where it has one, its
  identity for artwork (a shield's network and number, a brand), as strings. The style picks the artwork.
- Every candidate is owned by exactly one tile, the one holding its anchor, and its whole placement geometry lies
  within that tile plus one tile around it. A path is never cut at the tile edge. An area candidate carries its anchor
  and a guide bounded the same way. A path on a bridge or overpass carries its deck's absolute height per point.
- Long roads get repeated candidates at spacings Kiln chooses, each with its own id.
- Rank is data importance only (prominence, area, confidence), never taste, and a total order across the tileset,
  ties broken by label id, so visibility never depends on which tile arrived first. Kiln caps candidates per tile
  by bytes only, generously; density and first-visible zoom are the range builder's alone.
- Names: each candidate has one local name, the name in the place's own language (Overture's primary name), marked
  as local. Every other name that exists is stored per language; a missing language means no name in it. The board's
  fallback (first name in the SDK's language order, then the local name) and two-language labels both use it. Equal strings share
  one entry in the tile's string table (UTF-8).
- Mosaic shapes text and decides visibility. Kiln never shapes or measures text.

## 9. Small numbers index manifest lists

Every small number in a tile is an index into a list in the manifest: class (16-bit, per layer), language, model
and view.
Tiles hold no colour, width or other look; style tables are data textures on every backend.

- **Views** (`data.md` D12): every disputed boundary Line and division Area carries a view index. Each entry in the
  manifest's view list says how each country sees that feature: accepted, disputed or not drawn. The SDK's border
  view picks a column at runtime, with no rebake; undisputed features carry the one entry everyone accepts.

## 10. The manifest

- Plain JSON in the container's metadata, read once per tileset.
- It holds: version, tileset digest, inflated-size limit, layers (kind and zoom range), each layer's class list,
  languages, models, views, credits, extent per zoom, deepest zoom, and relief settings (grid size per zoom for `ground` and `seabed`, height step per layer).
- Each layer's class list is the profile's closed vocabulary, generated from the profile, never from the data seen,
  so every bake of the same profile has the same classes. A layer's zoom range is the widest the profile allows,
  chosen for tile bytes; the style may only narrow it.
- A layer that draws at a zoom is present in every tile of that zoom that has its content; past its zoom range it
  does not draw. `ground` is present in every tile of its zoom range and runs as deep as its detail is worth the
  bytes; below that the ground comes from the nearest ancestor (section 2). Open-ocean `ground` tiles are flat zero
  and byte-identical, stored once. `seabed` ends at the zoom where its detail stops.

## 11. Compression

- Raw sections inside one zlib body. Any further codec is a decision for MOY, brought with measured tile sizes,
  decode time and peak memory and the four-trade-off table.

## 12. Container

- PMTiles, with a second tile type `tessera` next to MLT, read by our own code in `door` (decision 32).

## 13. Validation

One validator in `tessera`, three scopes, every invariant numbered; the error enum has one variant per invariant,
carrying section and offset.

- **Tile:** envelope, directory and canonical form; index < vertex count; every small number < its list's length;
  string references; UTF-8.
- **Tile against manifest:** version, digest, layers and kinds, inflated-size limit.
- **Across tiles** (Kiln on every bake, and Check): shared edges with neighbours and with the parent tile, every
  pinned crossing at the same point (section 5), shared relief samples with neighbours and the same decoded height
  at every sample shared with the parent (section 7), `ground` in every tile of its zoom range, label ids unique per
  zoom.

`Tile::parse` validates envelope and directory fully; after it, accessors cannot fail or panic. The deep tile pass is
always on in Check and a config switch in Mosaic. Index range matters for safety: a bad index would draw another
tile's vertices from the shared buffer. Outcomes: a manifest of another version refuses the tileset, a tile whose digest differs is refused (section 3), a tile that
fails validation is skipped with an error event and its stand-in stays, a missing layer does not draw.

## 14. The `tessera` crate

- **Read:** `Tile<'a>` over `&'a [u8]`, then `Layer<'a>`, then per-kind views (`tessera::area::Area<'a>`, ...)
  returning byte slices and counts. No allocation in the decode path; the caller owns the inflate buffer
  (`inflate_into(&[u8], &mut Vec<u8>)`), so workers reuse scratch memory. Index rebasing reads with `as_chunks` and
  `from_le_bytes`; no `unsafe`, no `bytemuck`.
- **Write:** owned per-kind builders and `TileBuilder::finish(&mut Vec<u8>)`.
- **Layouts:** vertex layouts exported as plain const data (stride, offsets, its own format enum), from which Mosaic's
  kind modules derive their pipelines.
- **Never in it:** wgpu types, PMTiles or any container, I/O, threads, clocks, logging, global state, `unsafe`,
  geometry algorithms (triangulation, joins, subdivision), sphere math, style meaning, text shaping, MLT, any
  `kiln_*` or `mosaic_*` dependency, Cargo features. Pure functions over bytes; builds for wasm32.
