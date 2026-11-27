# Build step 1

The working plan for step 1 of `plans/mosaic.md`: shapes, the globe, the camera, the smallest style. MOY sees land
and water on a globe that spins and zooms.

This file decides nothing. Decisions live in `plans/mosaic.md`, `plans/tessera.md`, `plans/look.md`, `plans/sdk.md`
and `AGENTS.md`; where this file differs, they win. It says how step 1 is built, who builds which piece and how it is
checked. Anything it does not cover goes back to the main session, never assumed.

## Waiting on MOY

Nothing below is built until MOY has answered these.

1. Triangulating shapes: our own code (recommended) or the `earcut` library.
2. Installing the browser build tools on this Mac: the `wasm32-unknown-unknown` Rust target and `wasm-bindgen-cli`.
3. Data: the two downloads under "Data" below, and which machine bakes.
4. Mosaic reusing the TOML and JSON readers Kiln already has, for the style file and the manifest.
5. The store rule under piece 0.

Signed off by MOY at the end of the step, with the picture: the shapes field widths (then written into
`plans/tessera.md`) and the style entries (then written into `plans/look.md`).

## What exists at the end

- `kiln run` writes a Tessera archive holding shape layers. MLT is gone from this branch.
- A browser page on the Mac shows the globe from that archive and a style file: drag to spin, scroll or pinch to
  zoom, rotate. It reloads on its own when the style or the archive changes.
- `mosaic shot` renders the same view to a PNG with no window, with the same drawing code.

## Facts the design rests on

Checked on 27 November 2026.

- wgpu 30.0.2. One browser build carries both backends (`webgpu` and `webgl` features);
  `wgpu::util::new_instance_with_webgpu_detection` picks WebGPU where the browser has it and WebGL2 otherwise.
  WebGL2 needs `compatible_surface` when asking for an adapter.
- WebGL2 is the floor, so step 1 uses none of: storage buffers, compute, indirect draws, base vertex, uniform
  buffers over 16 KiB, textures over 2048 px. Whole-number vertex formats (`Uint16x2`, `Uint8`) and 32-bit indices
  work on both.
- Headless drawing on the Mac works without a surface: render to a texture, copy to a buffer, map, read.
- A wgpu surface needs only a canvas. No windowing library.
- The browser build is `cargo build --target wasm32-unknown-unknown` then `wasm-bindgen --target web`. The tool's
  version must equal the `wasm-bindgen` version in `Cargo.lock`.
- Kiln's polygons reach the back half valid (no crossings, no self-touch), whole-number, unclosed, outer ring
  clockwise with y down, holes the other way.
- No store, no baked archive and no `target/` exist on this Mac.
- A job file must name its `store` as a path today; Kiln has no default place for stores.
- Ingest fetches only the byte ranges a bounding box needs, and `cache = true` keeps them on disk, so a re-ingest
  after a Kiln change downloads nothing.
- Overture 2026-11-18.0, whole world: `division_area` 4.6 GB, `water` 29 GB, `land` 31 GB, `land_use` 19 GB.

## Data

MOY's rule: never the whole world; bounded regions, about 10 GB in all, only what proves the pipeline. More regions
are added in the step that needs them.

| Store | Holds | Proves |
| --- | --- | --- |
| `world-land` | The whole world, `division_area` only (at most 4.6 GB), baked to zoom 6 with `examples/land.toml` | The globe: every continent, the date line, both hemispheres, the edge of the polar caps |
| `italy` | Bounding box `6.6,35.4,18.6,47.1`, the four shape datasets | Coast, islands, lakes, land cover and parks from zoom 0 to the street |

- `examples/world.toml` bakes `world-land`. `examples/italy.toml` bakes `italy` to zoom 11. `examples/rome.toml`
  bakes the same store inside Rome to zoom 15.
- Each archive is viewed on its own. The world's other countries are not in Italy's archive.
- Every job sets `cache = true`.

## Where it runs

MOY's choice: ingest and bake run on the home server, `playbox` (Ubuntu, 8 threads, 7.5 GB memory, 79 GB free,
Rust 1.100.0 as `cargo +1.100.0`), not on the Mac.

- Code is edited on the Mac. The Mac runs only `cargo check`, `clippy`, `fmt`, the tests, the renderer and the
  viewer. No Kiln release build, ingest or bake runs on the Mac.
- The main session copies the working tree to `playbox:~/Projects/.worktrees/map-baker/step1` with `rsync`, builds
  Kiln there, and runs the jobs there. Stores live in the server's `~/.kiln`.
- Baked archives are copied back to the Mac's `tools/viewer/tiles/` for the viewer and `mosaic shot`.
- Piece 2's agent may copy the tree to that directory, build Kiln there and run `examples/rome.toml` there to check
  its own work, one job at a time. No other agent connects to the server.

## As built so far

- Piece 0 is in: stores at `<KILN_HOME or ~/.kiln>/stores/<name>`, the cache at `<home>/cache`.
- Piece 1 is in: `crates/tessera`. Its public names are the contract: `Manifest`, `LayerInfo`, `Kind::Shapes`,
  `Tile`, `ShapeLayer { layer, corners, classes, indices }`, `encode`, `Decoder::decode`, `check_tile`,
  `check_seam`, `Side`, `GRID`, `VERSION`.
- Winding, fixed by the checker: every triangle has `(p1-p0) x (p2-p0) > 0` on the tile grid, which is clockwise on
  screen with y down. Kiln winds its triangles this way; Mosaic's front face matches it.
- Layers and classes of the step 1 tileset, in manifest order: `earth` (`land`); `water` (`ocean`, `river`,
  `stream`, `lake`, `reservoir`, `canal`, `pond`, `water`); `landcover` (`forest`, `grass`, `wetland`, `sand`,
  `shrub`); `landuse` (`park`, `cemetery`, `recreation`, `golf`, `pedestrian`, `protected`). The world archive holds
  `earth` only. A style may name layers and classes a tileset does not hold.
- Piece 3 is in: `crates/mosaic`, `crates/mosaic_cli`, `examples/look/style.toml`; `crates/pmtiles` reads on plain
  bytes, tile type 0.
- Piece 4 is in: `crates/mosaic_web`, `tools/viewer/` (open `http://localhost:8765/tools/viewer/` with
  `?tiles=tiles/<name>.pmtiles`, `&backend=webgl2` to force the fallback). Both backends ran in the browser.
- Piece 2 is in but not done. Kiln writes Tessera and Rome bakes clean with `check_seams` on. Italy and the world
  fail it: the polygon path was made for tiles with a buffer and does not yet give neighbouring tiles the same
  coverage on a shared edge. A design pass comes before any more fixes. `check_seams = false` is used only to look
  at a bake; a step is not done with it off.

## Open after the pieces

- Edge agreement for Italy and the world (above).
- The class array cannot go to the GPU as one byte per corner (WebGPU steps in fours), so the core repacks it on
  load. The widths proposed to MOY will make the tile's arrays the GPU's arrays again.
- The device asks for WebGL2's 2048 px texture limit everywhere, so a Retina window is drawn soft. Ask the adapter
  for its own largest texture instead.

## Shared names

Fixed here so pieces can be built side by side.

| Name | Is |
| --- | --- |
| `crates/tessera`, package `tessera` | The format: manifest, tile header, shape layer, writer, reader, checker. No GPU, no Kiln types |
| `crates/mosaic`, package `mosaic` | The renderer core. Never opens a file or a socket; the host hands it bytes |
| `crates/mosaic_web`, package `mosaic_web` | The browser binding (a `cdylib`) |
| `crates/mosaic_cli`, binary `mosaic` | `mosaic shot <archive> <style> --at <lon>,<lat>,<zoom> --bearing <deg> --size <w>x<h> -o <png>` |
| `tools/viewer/` | The viewer page; `serve.py` stays the server |
| `examples/look/style.toml` | The step 1 style |
| `examples/world.toml`, `examples/italy.toml`, `examples/rome.toml` | The step 1 jobs |
| `examples/land.toml` | The land-only profile for `world-land` |
| `KILN_HOME`, default `~/.kiln` | Kiln's directory on a machine: `stores/` and `cache/` |

## Proposed shapes layout

A proposal until proven on both backends and agreed by MOY.

- Tile grid: 8192 steps across a tile at every zoom, positions 0 to 8192 inclusive. At zoom 15 one step is one step
  of Kiln's world grid. No buffer: a shape is cut exactly at the tile edge.
- Corners: two `u16` per corner. Class: one `u8` per corner, an index into the layer's class list in the manifest.
  Triangles: three `u32` per triangle, wound one way throughout.
- Header, 20 bytes, little-endian: mark `TSRA`, version `u32`, bake stamp `u64`, unpacked size `u32`.
- Body before Deflate: layer count, then per layer its manifest index, corner count and triangle count, then the
  three arrays. Corners, classes and triangle indices are stored as wrapping differences from the previous value.
- Manifest: JSON in the archive's metadata slot. Version, bake stamp, tile grid, and per layer its name, kind, zoom
  range and class list.
- The archive header's tile type becomes 0 (other); tile compression stays "none" because a tile compresses its own
  body.

## Pieces

Each piece has one owner. Pieces 0 and 1 go first; 2 and 3 run side by side; 4 follows 3.

### 0. Kiln's store directory

- Kiln keeps its stores in one place per machine: `~/.kiln/stores/<name>`. The downloaded ranges go to
  `~/.kiln/cache`.
- A job's `store` is a name. Left out, it is the job file's name. Two jobs that name the same store share it.
- An absolute path in `store` uses that path. `KILN_HOME` moves the whole directory.
- A relative `store` no longer resolves next to the job file. The example jobs follow.
- The two ingests start as soon as this is in, while the other pieces are built.

### 1. Tessera crate

Writer, reader and checker for the manifest and the shape layer, as laid out above.

- The checker, one function used by both sides: mark, version, stamp, unpacked size, counts, every index in range,
  every position on the grid, every class in the layer's list, no flat triangle, one winding.
- The neighbour check: along a shared edge, each class covers the same stretches on both tiles.
- Reader output is three arrays per layer, ready to hand to the GPU.

### 2. Kiln

- Profile: a shape layer has `class` (the expression) and `classes` (the list). A feature whose class is not in the
  list stops the bake, naming it. A shape layer with any other attribute is refused. A line or point layer is
  refused with "no Tessera kind yet"; `line.rs` and `points.rs` stay for steps 2 and 4.
- `OutType` moves out of `kiln_mlt` into the bake so the attribute path stays whole. `crates/mlt` and
  `crates/check` are deleted.
- Triangulator in `kiln_geom`: whole-number ear clipping with exact predicates, holes joined to the outer ring.
  (Changes if MOY picks the library.)
- Curving for the globe: before triangulating, cut each shape along a regular grid inside the tile, so no triangle
  is wider than one cell. Cells across a tile: 64 at zoom 0, halving every two zooms, 1 from zoom 12.
- Shape layers bake with no buffer.
- The back half writes Tessera tiles and runs the checker on every tile and every shared edge. A failure stops the
  bake. If Kiln's tiles do not agree exactly at their edges, stop and report the cause; never loosen the check.
- `kiln_pmtiles`: tile type 0; the header and directory code builds for the browser, apart from the file mapping.
- `examples/green-menu.toml` keeps its four shape layers (earth, water, landcover, landuse) and loses the rest.
  `earth` runs to zoom 15 so every tile holds its own land.

### 3. Mosaic core and `mosaic shot`

- Device setup for both backends; one render path.
- Archive reading over bytes the host supplies: the core asks for byte ranges and is handed them.
- Tile choice for a globe view: zoom from the scale at the view centre, only tiles facing the camera, parents kept
  on screen until children arrive. A missing tile is empty. A bad tile is skipped and reported.
- One sphere at every zoom. Positions stay whole numbers until the vertex shader: the corner's world position minus
  the camera centre is taken in whole numbers, exactly, wrapping at the date line, and mapped to the sphere with
  difference formulas, so street zoom is as sharp as the globe and neighbouring tiles compute identical edge
  positions.
- Camera: centre, zoom, bearing. No tilt (step 5).
- Style: `space`, `globe` (bare surface), `north_cap`, `south_cap`, then `[[layer]]` in draw order, each with its
  class to colour table; `"hidden"` hides a class on purpose. A class with no entry is refused by name.
- 4x multisampling. No depth buffer; the far side is culled by winding.
- `mosaic shot` writes PNG with our own writer over `flate2`. Waiting for the GPU natively uses our own small
  block-on, no library.

### 4. Browser binding and viewer page

- `mosaic_web` owns the canvas, input (drag, wheel, pinch, rotate) and the frame loop. JavaScript fetches byte
  ranges and the style and hands them over.
- The page takes the archive and style locations from its URL, and polls both for a change to reload on its own.
- `tools/viewer/build.sh` builds the browser files. The MapLibre page and its CDN links are removed.

## Verification

Kept to this, run once the pieces are in, failures fixed in one pass.

1. `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, `cargo test --workspace`, and the browser build.
2. `kiln run` on `examples/world.toml`, `examples/italy.toml` and `examples/rome.toml` finishes with the checker on.
3. `mosaic shot` at four views: the whole globe and the Pacific date line from the world archive, Italy at zoom 6
   from Italy's, Rome at zoom 15 from Rome's. The main session looks at them.
4. One subagent opens the viewer page, forces each backend once, and returns one half-scale screenshot of each.

Build agents write code only: no tests, no docs, and a comment only as one line at an API boundary whose behaviour
is not clear from the code.

One Review after all four pieces returns an ordered list of issues and proposed tests. One Follow-up pass fixes the
issues and writes the tests MOY approves.
