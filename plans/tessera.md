# Tessera

The tile format Kiln writes and Mosaic reads. Written with MOY from 27 November 2026, one part at a time. Every part
here was agreed by MOY before it was written. A part that is not here is not designed: it goes to MOY as a question
and is never assumed. `plans/mosaic.md` is the north star this file serves.

## Principles

1. **Ready to draw.** Kiln does all the heavy geometry once. Mosaic copies tile data to the GPU and does no geometry
   work on the device.
2. **Facts, never looks.** A tile says what each thing is, never its colour, width or font. A restyle never touches
   tiles.
3. **One layer, one kind.** The kinds match what Mosaic draws: shapes, lines, extruded volumes, placed models,
   labels and relief.
4. **Exact at the edges.** Neighbouring tiles meet exactly, and the same inputs always give the same tiles.
5. **Global built in.** Every label carries its name in every language of the tileset, and every disputed border
   carries each country's view.
6. **One exact version.** Mosaic reads only its own version. There is no backwards compatibility.
7. **Same grid and archive as today.** Web Mercator tiles in a PMTiles file.

## A tileset

- One archive file.
- One manifest, read once. It lists the format version, the layers, each layer's classes, the languages, the border
  views, the model names and the credits.
- Tiles. A tile is a short header and its layers. A layer is a few plain arrays.

## The four ideas

1. **Tile arrays are the GPU's arrays.** Mosaic never rebuilds features as objects. It decompresses a tile and hands
   the arrays to the GPU. Labels are the one kind read on the CPU, since choosing which to show is Mosaic's work.
2. **Kiln does the expensive geometry; the GPU does the cheap geometry.** Kiln simplifies, merges, triangulates
   shapes and curves them for the globe. The GPU widens lines and raises walls. So tiles carry centre lines and
   footprints, never ribbons or wall triangles.
3. **Small numbers, not words.** A feature's class, a label's language, a border's view and a model are each an index
   into a manifest list. Geometry holds no strings.
4. **Labels are offers, not decisions.** A tile offers label candidates: where, how important, and the names. Mosaic
   chooses which to show. Names are stored per language, so a device touches only the languages it uses.

## Class only

Class is the only thing a shape or a line knows about itself. A park does not know its name; a road does not know
its speed limit. There are no free attributes and no per-feature records.

- Anything the style should react to is a class, set in the bake profile. Adding one is a profile change and a
  rebake.
- Mosaic finds a look by looking the class up in a small table. A restyle swaps the table.
- Another project that wants, say, areas coloured by a number bakes those as classes in its own profile.

## Positions

Positions are whole numbers on the tile's own grid. At the deepest zoom the tile grid matches the grid Kiln stores
the world on (2^28 steps across the world, about 15 cm at the equator), so nothing is lost.

## Shapes

A shape layer carries three arrays and nothing else.

| Array | Holds |
| --- | --- |
| Corners | Positions |
| Triangles | The three corners of each triangle |
| Class | One class per corner |

- Kiln merges neighbouring shapes of the same class, triangulates them, and at low zoom adds corners so flat
  triangles follow the globe.
- An outline is not a special feature. Where a look needs one, Kiln writes it as a line layer made from the same
  shape.

## Lines

A line layer carries one array of points along the centre line. Each point has:

| Field | Holds |
| --- | --- |
| Position | On the same grid as shapes |
| Class | Motorway, rail, ferry, border. A tunnel or a bridge is its own class |
| Level | Which line is physically on top, from Overture |
| Distance along the line | So dashes line up across tile edges |
| End mark | Whether an end is the line's real end or a cut at the tile edge. A cut never gets the style's end shape; it is drawn round, as a join is, so it meets its neighbour with no gap |

- Width, edge lines, dashes and colour come from the style. The GPU widens the line.
- Inside one line layer, lines draw level by level, lowest first; inside a level, classes draw in the order of the
  layer's class list, last on top. That order is fixed at the bake. The style orders whole layers.

## Volumes

A volume is a footprint raised to a height. A volume layer carries:

| Part | Holds |
| --- | --- |
| The roof | The footprint as triangles, like a shape, with a class per corner |
| Two heights per corner | Where the volume starts and where it ends. A tower on a podium is two volumes |
| The real outline edges | The GPU raises each edge into a wall |

- Edges made by a tile cut are left out, so no wall appears where a building crosses two tiles.
- Every roof is flat. A building that deserves its real shape is a model.
- A footprint that yields keeps only the ground the layer's grounded volumes leave it, cut tile by tile; the edges
  the cut makes are walls. The example profile makes a building with parts yield to the layer's grounded volumes,
  its parts among them. MOY on 9 December 2026, shown this against drawing the whole building under its parts: "B".
- Light, shadow and the roof and wall materials come from the style.

## Models

A model layer carries one row per placed model and nothing else.

| Field | Holds |
| --- | --- |
| Which model | An index into the manifest's list of model names. The model itself comes with the look |
| Placement | Where it stands, which way it faces, its size |

- A model belongs to the one tile that holds its anchor point, even if it overhangs the edge.
- The format carries only models whose places come from the data, which today is trees. A landmark is not in a
  tile: the map knows nothing about landmarks (`mosaic.md`, "Where landmark models go"). MOY on 9 December 2026:
  "Yes, move landmarks to runtime". This replaces the form of 7 and 8 December, where the bake profile placed each
  landmark by coordinate in `[[model]]` and Kiln left the building under it out of the tile.
- Models are low poly with flat colours, no textures; soft shading may be baked into their vertices (`look.md`).

## Labels

A label layer carries candidates. Each candidate has:

| Field | Holds |
| --- | --- |
| A place for the text | A point (a city, a peak) or a path (a road, a river, a mountain range). Kiln reduces the name of an area, such as a park or a sea, to one of those two |
| Class | City, country, road name, peak. The style picks the type style and any icon from it. A road shield's network is a class |
| Rank | How important it is in the data, as one order across the whole tileset |
| Names | The local name, and the name in every language of the tileset, stored per language |
| A short code | Where it has one: the road number in a shield, a state code, a peak's height as text in metres |
| An id | So a label stays put, and shows once, as tiles swap during a zoom |

- Every candidate belongs to exactly one tile.
- A path is never cut: it may run past the tile edge, so curved text is never broken.
- Kiln offers and Mosaic chooses. Kiln caps the number of candidates generously. Mosaic decides which show, because
  that depends on the language, the rotation and the style's density.

## Relief

A relief layer carries one thing: a small grid of heights for the tile, land above zero and the seabed below.

- Heights, never a shaded picture. The light is the style's one light; the style sets relief's strength, the
  ocean's depth tint, and day and night.
- Relief is light, not paint. It draws no colour of its own; it shades the fills drawn before it.
- Neighbouring tiles share their edge heights, so there is no seam.
- The ground stays flat.

## Languages

- The bake profile lists the languages a tileset carries, and the manifest repeats the list. How many is a profile
  choice; the format fixes none.
- Every label has its local name, always. Its name in each listed language is stored where one exists. A name
  equal to the local name is stored as an empty text, so it costs no bytes and still counts as existing.
- The app gives a language order, most preferred first. Mosaic shows the first name that exists and falls back to the
  local name.
- A label says which listed language its local name is in, where the profile knows it, so its font and shaping
  follow that language.
- Switching language needs no new tiles. One tileset serves every user.

## Border views

A disputed border is an ordinary line whose class depends on who is looking.

- Kiln gives each disputed border a class of its own, recording which countries accept it and which dispute it, from
  Overture.
- The manifest holds one small table per country's view. It says what each of those classes becomes for that
  viewer: a normal border, a disputed border, or not drawn.
- The app picks the view. Mosaic applies the table before the style, so the style only ever sees "border" and
  "disputed border".
- Switching view is instant and needs no new tiles.
- Geometry carries nothing extra for borders.
- The same table covers lines, shapes and labels, so a territory's fill and its name follow the same view as its
  border.
- With no view chosen, every disputed border is drawn as disputed.

## A tile's bytes

- A short header, never compressed: the format mark, the version, the stamp of the bake it came from, and its
  unpacked size.
- A compressed body: a list of what the tile holds, then the arrays.
- Each kind's arrays have one fixed layout, arranged the way the GPU wants them. Nothing is optional, nothing is
  reserved, and a tile never describes its own layout.
- The same content always gives exactly the same bytes. A tile does not hold its own address, so identical tiles,
  such as open ocean, are stored once.

## Compression

- Kiln stores an array one field at a time, all of the first field, then all of the second: x, then y, then class.
  A field takes three steps:
  1. The difference from the value before it, wrapping in the field's width. The first is taken from 0.
  2. Zigzag, so a small step either way is a small number: `(d << 1) ^ (d >> 63)` on the sign-extended difference.
  3. The lowest byte of every value, then the next byte of every value, up to the field's width.
- Then Kiln compresses the body with Deflate, which is already in the repository. No new library, in Kiln or in
  Mosaic.
- Changing the compressor is a version change, made only on real measurements.

## Version and stamp

- The version is one number, in every tile and in the manifest. Mosaic refuses anything but its own.
- A tile whose bake stamp differs from the manifest's is refused, so the screen never mixes two bakes.

## Checks

- One checker, used by Kiln and by Mosaic.
- Kiln checks every tile it writes, and that neighbours agree on their edges, on every bake. A bad tile stops the
  bake.
- Where the stored data itself has a boundary lying exactly on a tile edge, the two sides truly differ. There Kiln
  compares only the side the boundary faces, and counts it. The date line is an edge like any other: a shape
  split there must agree across it, and where Overture's two sides disagree the same rule applies.
- Mosaic checks what it needs to draw safely. A bad tile is skipped and reported, and the map keeps what it was
  showing.

## Zooms, gaps and poles

- The manifest gives each layer its zoom range. Past the deepest zoom, Mosaic magnifies the deepest tiles.
- One archive holds the whole world to a base zoom and chosen boxes deeper. The manifest lists each detail box and
  its deepest zoom; outside every box, Mosaic keeps drawing the base zoom's tiles as the camera zooms in. MOY, 13
  December 2026: "Yes, build both".
- A missing tile is empty, never "not ready", wherever the bake reached.
- Tiles stop near 85° north and south. Mosaic fills the polar caps from the style.

## Field widths

The exact width and order of every field is fixed when its kind is built, proven against the real GPU code, agreed
by MOY, and then written into this file. Until a kind's widths are here, nobody assumes them. The rules above bound
them.

### The tile and the manifest

Agreed by MOY on 27 November 2026, proven on WebGPU and WebGL2. Every number is little-endian.

- Tile grid: 8192 steps across a tile at every zoom, positions 0 to 8192 inclusive. At zoom 15 one step is one step
  of Kiln's world grid. No buffer: a tile's content is cut exactly at its edge.
- Header, 20 bytes: the mark `TSRA`, version `u32`, bake stamp `u64`, unpacked size `u32`. An unpacked size above
  1032 times the packed length is refused.
- Body, raw Deflate: layer count `u16`, then the layers in manifest order.
- Manifest: JSON in the archive's metadata slot. Version, bake stamp, tile grid, the languages (at most 255), and
  per layer its name, kind, zoom range and class list. A layer has at most 256 classes, a model layer any number.
  The credits: for each source the bake used, its credit text and link, from the bake config. Decided by MOY on
  30 November 2026 (#33).
- Detail in the manifest: `base_zoom`, the deepest zoom outside every box, and `detail`, a list of `{ box, max_zoom }`.
  `box` is the box as tiles of its first zoom, `zoom, x0, y0, x1, y1`, inclusive; `max_zoom` is the box's deepest
  zoom. Kiln snaps a box out to the tile grid of its first zoom, so a deeper tile lies wholly inside or wholly outside
  it. An archive with no detail boxes has an empty list and `base_zoom` its deepest zoom. Decided by MOY on 13
  December 2026.
- The format version is 9: every array is stored field by field, as in Compression.
- Archive: PMTiles with tile type 0 and tile compression "none", since a tile compresses its own body.
- Two bakes of the same data by the same Kiln give the same file, byte for byte. Until 9 December 2026 the tiles
  were identical but each sat wherever its worker finished. Told the cost (tile data written twice, the archive's
  size again in disk while it finishes, one more pass at the end), MOY: "Yes, build it".

### Lines

Signed off by MOY on 27 November 2026 as built, proven on WebGPU and WebGL2. The format version is 2. The point
array goes to the GPU as it is.

| Field | Width |
| --- | --- |
| Layer head | Manifest index `u16`, point count `u32` |
| Point | 12 bytes: x `u16`, y `u16`, distance along `u32`, class `u8`, end mark `u8`, level `i16` |

- A line is a run of two or more points. Its first point carries the end mark's first bit (1), its last the last
  bit (2); a cut at the tile edge adds the cut bit (4). Inner points carry 0.
- One line has one class and one level. Lines are ordered by level, then by class.
- Distance along is in steps of 2π / 2^28 of a great circle, about 15 cm on the ground. It never decreases along a
  line, and a cut has the same value on both sides of the tile edge.
- No two consecutive points of a line are equal. A cut point lies on the tile's border.
- Stored field by field, in the order of the table.
- Checks: every tile; on every shared edge, the cut points of both tiles are the same; at every shared corner, the
  cut points of the four tiles pair up. A line's real end lying on an edge is not compared.

### Border views in the manifest

The rule below was agreed by MOY on 27 November 2026.

- A boundary with perspectives gets a view class named `<base>|<mode>|<sorted country codes>`. Each layer lists,
  for every view class, the class it shows as with no view: `<base>_disputed`.
- The manifest holds one table per country named in any perspective. A table gives every view class a class, or
  nothing for "not drawn".

| The boundary's perspective | Viewer listed | Viewer not listed |
| --- | --- | --- |
| Accepted by | Border | Not drawn |
| Disputed by | Disputed border | Border |

- A boundary marked disputed with no perspectives is a disputed border for everyone.
- Overture 2026-11-18.0 has no perspectives on any boundary, so its tilesets hold no view class.

### Shapes

Agreed by MOY on 27 November 2026. The three arrays go to the GPU as they are.

| Field | Width |
| --- | --- |
| Layer head | Manifest index `u16`, corner count `u32`, triangle count `u32` |
| Corners | Two `u16` per corner: x, then y |
| Class | One `u32` per corner, an index into the layer's class list |
| Triangles | Three `u32` per triangle, indices into the corners |

- Each array is stored field by field: every x, every y, every class, then the triangles as one field.
- Every triangle is wound one way: `(p1 - p0) x (p2 - p0) > 0` on the tile grid, clockwise on screen with y down.
  No triangle is flat.

### Labels

Signed off by MOY on 28 November 2026 as built in step 4 ("Yes, you can."), proven on WebGPU, WebGL2, the iOS
simulator and the Android emulators. The format version is 3. Mosaic decodes a label layer into tables on the CPU;
nothing of it goes to the GPU as it is.

| Field | Width |
| --- | --- |
| Layer head | Manifest index `u16`, candidate count `u32`, path point count `u32` |
| Candidate | 20 bytes: id `u64`, rank `u32`, x `i16`, y `i16`, path point count `u16`, class `u8`, local name's language `u8` |
| Path point | 4 bytes: x `i16`, y `i16`, on the tile grid; may lie outside 0 to 8192 |
| Text column | Count `u16`; that many candidate indices `u16`; that many ends `u32`; then the UTF-8 bytes |

- A layer has 1 + L + 1 text columns, in this order: local names, the manifest's L languages, codes. An empty
  column has count 0.
- Candidates are ordered by rank, smaller first, then id. Ids are distinct. A tile holds at most 65,535 per layer.
- A candidate's x and y lie in the tile, `0 <= x, y < 8192`. A point has 0 path points. A path has 2 or more,
  following the previous candidate's; its x and y equal one of them, and no two consecutive points are equal.
- The local name's language is an index into the manifest's languages, or 255 for unknown.
- The local column holds every candidate. The other columns hold indices in ascending order.
- Every text is UTF-8 with no control characters. A local name and a code are never empty. In a language column an
  empty text means "the same as the local name", and a text that is not empty differs from the local name.
- Candidates, path points, indices and ends are stored field by field, in the order of the table.
  Text bytes are stored as they are.
- In the manifest a label layer has kind `"labels"`. One with path candidates also carries `spacing_px`, the
  distance between its anchors, from 1 to 768. Views are as for lines.
- Anchors along a line lie at multiples of `spacing_px * 2^(20 - z)` steps of distance along, so every anchor of
  a zoom is also an anchor of the next. One function gives this number to both Kiln and Mosaic.
- A point candidate's id is its feature's, the same in every tile and zoom. A path candidate's id comes from its
  line's place in the store and its anchor's distance along: it holds between bakes of one store and changes when
  the store is ingested again.
- Checks: every tile; and on every bake, a candidate id is in one tile only per layer and zoom.

### Volumes

Signed off by MOY on 28 November 2026 as built in step 5 ("Yes, you can"), proven on WebGPU, WebGL2, the iOS
simulator and the Android emulators. The format version is 4. Both arrays go to the GPU as they are.

| Field | Width |
| --- | --- |
| Layer head | Manifest index `u16`, corner count `u32`, triangle count `u32` |
| Corner | 12 bytes: x `u16`, y `u16`, base `u16`, top `u16`, class `u16`, wall `u16` |
| Triangles | Three `u32` per triangle, indices into the corners |

- Corners come volume by volume, ring by ring, outer ring first: the ring's corners in order, then its first
  corner again. Positions are on the tile grid, 0 to 8192 inclusive.
- `base` and `top` are where the volume starts and ends above the ground, in steps of 10 cm. They are the same at
  every corner of one volume, and `base < top`.
- `wall` is 1 when the edge from this corner to the next is a real outline edge, which the GPU raises into a
  wall, else 0. An edge a tile cut made is 0. A wall lying exactly on a tile edge is kept, in the one tile that
  holds its building.
- Each ring runs with the volume's inside on the right of each edge, y down, so a wall's outward face is known
  from its corner order. Every wall is a directed edge of a roof triangle.
- The roof's triangles are wound as shapes are, none flat, and a triangle's corners belong to one volume.
- Each array is stored field by field, in the order of the table.
- Checks: every tile; on every shared edge both tiles' roofs cover the same stretches, per class, base and top.

### Models

Signed off by MOY on 28 November 2026 as built in step 5 ("Yes, you can"). The rows go to the GPU as they are.

| Field | Width |
| --- | --- |
| Layer head | Manifest index `u16`, row count `u32` |
| Row | 12 bytes: x `u16`, y `u16`, turn `u16`, size `u16`, model `u32` |

- The anchor is in the tile, `0 <= x, y < 8192`, and a row belongs to the one tile that holds it.
- `turn` is clockwise from north in 1/65,536 of a turn. `size` is the model's scale in 1/64 steps, 64 as made,
  from 1 to 255; it is two bytes only so the row has no padding.
- `model` is an index into the layer's class list, which is the list of model names, with no limit on its length.
  Decided by MOY on 8 December 2026: "there should never be a model limit"; asked whether to store the index in
  four bytes instead of one, "Yes, four bytes". The format version is 7.
- Rows are ordered by model, then y, then x. Stored field by field: x, y, turn, size, model.
- Mosaic draws one instanced draw per model name, and the name's tint goes with that draw, not with the rows.

### Relief

Signed off by MOY on 29 November 2026 as built in step 6 ("Yes, I sign off step 6"), drawn on WebGPU, WebGL2, the
iOS simulator and the Android emulators. The format version is 5. Kinds 1 to 5 did not change.

| Field | Width |
| --- | --- |
| Layer head | Manifest index `u16` |
| Heights | `(N + 3)²` values of 2 bytes each, stored as below |

- **Cells.** N is the layer's `cells` in the manifest, a power of two from 1 to 256. The tile carries no count of
  its own.
- **Posts.** The tile z/x/y holds posts (i, j), with i and j from −1 to N + 1. Post (i, j) stands where the Web
  Mercator fraction is `((x + i/N) / 2^z, (y + j/N) / 2^z)`. Posts 0 and N lie on the tile's edges; posts −1 and
  N + 1 lie one post outside, as the apron.
- **Order.** Row by row from j = −1 (north) to N + 1. Within each row, from i = −1 (west) to N + 1.
- **Height.** Whole metres as `i16`: land above zero, seabed below.
- **Stored.** Each height goes through four steps, inside the tile's Deflate body like every layer:
  1. Subtract its prediction, `left + up − upleft`, wrapping in `i16`. A missing neighbour counts as 0.
  2. Zigzag the result to `u16`: `(r << 1) ^ (r >> 15)`.
  3. Write all the low bytes in post order.
  4. Then write all the high bytes.
- **Every tile.** The bake writes the layer into every tile of its box at the layer's zooms, open ocean included.
- **Manifest.** The relief layer has kind `"relief"`, `cells`, and no classes, views or spacing. No other kind has
  `cells`.
- **Checks.** A relief layer holds `(N + 3)²` heights. Two tiles that share an edge hold the same three lines of
  posts, post for post: a tile's columns N − 1, N and N + 1 are its east neighbour's columns −1, 0 and 1, and its
  rows N − 1, N and N + 1 are its south neighbour's rows −1, 0 and 1. A pair where only one tile holds the layer
  fails.
- **Why an apron.** Shading takes the slope at a point from its neighbours' heights. With the apron both tiles at
  a shared edge read the same posts, so their slopes there are the same to the bit and the shading meets without a
  seam, with no neighbour tile loaded. It costs 1.6% in bytes at 256 cells.
- The example profiles bake 256 cells. Relief is 81% of the world archive, measured; MOY, told so: "Yes, leave
  relief as it is".
