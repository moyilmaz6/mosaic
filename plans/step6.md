# Step 6: relief, stars, atmosphere, polish

The plan for build step 6 of `plans/mosaic.md`: "Relief, stars, atmosphere, polish against the Apple captures",
after which MOY sees "The finished look". It is the last step of the build order. `plans/mosaic.md`,
`plans/tessera.md`, `plans/look.md`, `plans/sdk.md` and `AGENTS.md` decide; this file serves them.

## Settled with MOY

On 28 November 2026:

1. **The elevation source is AWS Terrain Tiles.** MOY: "Yes, go with Terrain Tiles". The question put to MOY named
   the download: 309 MB for the world at zooms 0 to 6 and 28 MB for Rome, fetched on the home server. Copernicus
   GLO-90 and NOAA's ETOPO 2022 were measured and set aside: Copernicus has no seabed and costs about 76 GB for
   the world; ETOPO 2022 takes most of its land from FABDEM, whose licence mirrors list as non-commercial.
2. **Phones wait until the end of the whole build**, as in `plans/step5.md`. Simulators and emulators until then.

3. **Credits are not this step's scope.** MOY: "we can handle credits however because this is the pipeline that
   renders and bakes but user brings their own data anyway! Not our scope! Just note it down if we commit
   anything!" Nothing is built for credits: no manifest list, no SDK value, no link on the map. Where the
   repository commits something that names or derives from the elevation data, it notes the source and its credit
   list.

The main session's choice, told to MOY: Kiln reads the tiles with our own PNG reader, so no library is added.

4. **Stars are generated, not a real sky.** Asked "Is generated fine with you?" with the table over the four
   trade-offs, MOY: "sure". No star catalogue is downloaded or shipped.
5. **Relief is baked at 256 cells, the fine detail.** Shown the Himalaya at 64, 128 and 256 cells with the table
   over the four trade-offs (world archive 39, 79 and 200 MB against 21 MB before relief), MOY: "detail level
   should be like that high detail that you mentioned, which is fine, I guess, because looks better than the other
   ones." Both example profiles carry `cells = 256`.
6. **Polish is the work now, and the look must not fall short of Apple's.** Shown Apple's California beside ours,
   MOY: "if we have built everything we need to start focusing on how to make this more polished so that we get
   this baseline polish place. Because I don't want this to look less than what Apple Maps look like. I don't like
   the cream color as well. Apple never uses almost cream anywhere. Like you look at it and you see some gorgeous
   blue ball, like the world is supposed to be. Lightning and everything is also nicer over there. Maybe it's not
   the lighting, maybe it's the colors". The example look drops cream everywhere, takes a saturated blue ocean and
   a natural land tone, and is judged against the captures from the globe to the street, by day and night.
7. **The audit's gaps are worked on, hierarchy first.** Told that the renderer draws about as well as Apple's and
   that the gap is the wrong labels, no points of interest, flat-coloured land and flat-looking buildings, and
   asked whether to start on the label and points-of-interest fixes, MOY: "Well, hierarchy does matter of course!
   Let's make it as good as it gets". The polish plan is `plans/step6-polish.md`.
8. **Land colour at world zooms comes from Daylight's land cover, for now.** Asked "May I download it (34.5 MB)
   and bake it into the world tiles?", MOY: "sure you can!". The question called its licence open with credit to
   ESA and OpenStreetMap. The dataset research, finished after the question, found it less clear: Daylight is
   ODbL, the land cover post states no licence, the content derives from ESA WorldCover 2020 (CC BY 4.0), the
   file is a frozen 2020 snapshot and the bucket carries no retention promise. The research ranks WorldCover's
   coarse overviews first as the lasting source. MOY was told this after the yes. The plan is
   `plans/step6-landcover.md`.
9. **Natural Earth for city importance and for ocean, sea, range and continent names.** Told that Overture ranks
   cities only by the people inside city limits (San Jose over San Francisco) and names no ocean or continent, that
   Natural Earth is public domain with a curated rank for about 7,000 cities and those names, a few MB (quoted as
   about 4 MB, not measured), and that it becomes a second small source beside Overture, and asked "May I download
   it and use it for city ranks and for ocean, sea, range and continent names?", MOY: "sure". The plan is
   `plans/step6-names.md`.
10. **Points of interest: the orientation set.** Told that Apple's city view is full of them and ours has none,
    that Overture has them as a 27 MB download for Rome's region (measured), and that the proposal is eight kinds
    with an icon and colour each (sights and monuments, museums, theatres and stadiums, churches and mosques, train
    and metro stations, airports, hospitals, universities) with restaurants, bars, cafés, hotels and shops left
    out so the partner venues stay the only businesses on the map, and asked "May I download it and build that
    set?", MOY: "sure". It is piece Q of `plans/step6-polish.md`, whose question 1 this answers.
11. **A second source only where Overture lacks the data.** Asked whether Natural Earth may also give the world
    map its lakes and rivers, MOY: "eventually I will actually build up the whole world and use that… In the end,
    remember, like we will use overture. So if we use overture, would it just work? Like why do we need all these
    things right now?… When I use this in production, I will have all of the overture." Told which things Overture
    has but is large to read today (lakes and rivers, major roads at country zooms, sea and range names, points
    of interest everywhere) and which it lacks whatever is downloaded (city importance, ocean and continent names,
    land colour at world zooms, elevation), that the lakes question is withdrawn, that Natural Earth's sea and
    range names would still serve the globe because they carry a curated zoom rank, and asked whether the rule is
    "a second source only where Overture lacks the data, never just because Overture is expensive to read right
    now", MOY: "yes". World lakes, rivers and roads are designed on Overture and proven on Rome's region.

## Facts

Measured on 28 November 2026, read-only.

- Terrain Tiles: `https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png`. Web Mercator tiles of
  256 by 256 pixels, zooms 0 to 15, PNG with 8-bit RGB, not interlaced. A height in metres is
  `R * 256 + G + B / 256 - 32768`. Land and seabed, the whole world.
- Sizes: the world at zooms 0 to 6 is 5,461 files and 308.6 MB. Rome's box at zoom 12 is 304 files and 28.2 MB.
- Its sources: ETOPO1 for the ocean at every zoom and for land at zooms 0 to 3, GMTED at zooms 4 to 6, SRTM from
  zoom 7, EU-DEM from zoom 9 in Europe, ArcticDEM north of 60°N. The objects are dated 2016 and 2017.
- Its credits are listed at `https://github.com/tilezen/joerd/blob/master/docs/attribution.md`; several sources
  carry their own required line, and placement is to be "reasonable to the medium".
- How others credit: Apple, Google and Mapbox each show one small link on the map that opens a list of credits.

### The code today

Read at `9017ffd`.

- Fetching: Kiln's own code on `ureq`, in `crates/ingest/src/remote.rs` (`fetch` with three attempts, `HttpFile`
  range reads, `Prefetch` on 16 threads). Everything after it is Parquet and `OvertureType`: the cache root needs
  an Overture release id, a job has one `[ingest]`, and bake tasks come only from store pieces
  (`crates/bake/src/plan.rs`). A profile layer must name a `from` dataset, a `class` and `classes`. A raster
  source by z/x/y has nothing to plug into yet.
- PNG: our own reader and writer in `crates/mosaic_cli/src/png.rs`, on `flate2`, private to that crate. It reads
  8-bit RGB and RGBA, not interlaced, with all five row filters. No `png` or `image` crate is in the tree.
- Tessera: `VERSION` 4, kinds Shapes, Lines, Labels, Volumes, Models. A new kind touches `manifest.rs`, `tile.rs`,
  `codec.rs`, `check.rs`, `error.rs`, `seam.rs` and `lib.rs` in `crates/tessera`; `crates/bake/src/lib.rs`,
  `task.rs` and `seams.rs`; and `crates/mosaic/src/map.rs` (`decode`), `style.rs` (`bind`) and `look.rs`.
- Credits: `plans/tessera.md` says the manifest lists the credits. `tessera::Manifest` has no such field; the one
  `attribution` string of the profile goes into the PMTiles metadata. No SDK, header or viewer reads a credit.
- The frame (`Map::render`, one `Gpu::draw`): the shadow pass; then one 4x pass that clears to the style's `space`
  colour, draws the two polar caps, the bare globe tiles, the style's layers in order, the ground shade, roofs,
  walls and models, then sprites and text. There is no disc: outside the tiles is the clear colour. Nothing draws
  stars or an atmosphere.
- Colour: a 256-entry palette per layer, blended between night and day on the CPU. No texture is sampled in the
  vertex stage. The WebGL2 floor is in `plans/step5.md` "Facts".
- Zoom: `Map::plan` takes a layer's tile at `min(z, layer.max_zoom)` and draws the whole ancestor tile, so a layer
  baked only to a lower zoom still draws under a closer view. One archive at a time.
- Style: `space`, `globe`, `north_cap`, `south_cap` and `[light]` exist. Every manifest layer must have a style
  entry of its kind. Nothing exists for relief, stars or atmosphere.
- Profiles: `examples/land.toml` (world, zooms 0 to 6) and `examples/green-menu.toml` (Rome, zooms 0 to 15).
- `Cargo.lock` holds 263 packages.

### Apple's captures and ours

The board holds 21 Apple Maps captures of the western United States, dark and light, from the globe to a tilted
street. Ours were drawn with `mosaic shot`. Both sets are in the scratchpad under `step6/look/`.

| | Apple | Ours |
| --- | --- | --- |
| Space | Black, with sparse stars of 1 to 2 pixels and a wide spread of brightness; no milky way | One flat colour, no stars |
| Globe edge | A glow 10 to 15 pixels wide just inside the edge, brightest at the edge; nothing outside it | A bare edge |
| Land relief | Soft, low-contrast shading from the globe to about zoom 6, faint at zoom 9, gone at street zoom | None |
| Ocean | Deep basins darker, shelves lighter, ridges and seamounts faintly shaded | One colour |
| Night | The same map in dark colours, land and sea clearly apart; no night side on the globe | Land and sea nearly the same dark grey |
| Tilted city | Softly shaded buildings; no sky or fog in the captures | Shaded buildings and shadows; no sky |

Not seen in the captures: whether the stars turn with the globe, the poles, and the sky at full tilt.

### Land cover at world zooms

Measured on 28 November 2026, read-only. Apple colours land by what covers it, from the globe down; relief is a
fine texture over that. Our world tiles carry no land cover.

- Overture's `base/land_cover` (release 2026-11-18.0) is 128 files, 123,302,114 rows and 109.06 GB. Its source
  is ESA WorldCover, CC BY 4.0, with a required credit.
- It has two bands: `min_zoom` 0 to `max_zoom` 7, about 23,000 rows (an estimate from 13 files), and 8 to 15, the
  rest. Nearly every row group mixes both, so Kiln cannot skip the detailed rows: a world ingest reads about
  104 GB.
- `examples/green-menu.toml`'s `landcover` layer, zooms 7 to 15, comes from `land.polygon`, not from `land_cover`.
- Fetching only the low band costs 20 to 28 GB (an estimate from two files): the files carry no page index. The
  band is scattered patches about half a degree wide, well under 1% of the land, not a world cover.
- Natural Earth I at 1:50m is a painted picture of the land with shaded relief, 10,800 by 5,400 pixels,
  equirectangular, public domain. `NE1_50M_SR.zip` (land only) is 40,889,620 bytes and holds one uncompressed
  RGB TIFF in a single strip, 175,039,298 bytes. With water it is 88.4 MB; the 1:10m version is 192.3 MB.
- MOY agreed its download for a mock-up of the globe. Asked "May I download the 41 MB land version to mock up
  our globe with it, so you can see whether it gets us the look?", MOY: "sure". Whether it becomes part of the
  map is not decided.

## What exists at the end

- Kiln fetches Terrain Tiles for a job into `~/.kiln/elevation/` on the ingest side. The bake writes a relief layer
  into every tile of its box at the relief zooms, open ocean included. Tessera is version 5.
- Mosaic draws relief as light over the fills before it, and tints the seabed by depth. Stars sit on space, and a
  glow sits inside the globe's edge. All of it follows day and night.
- The example look and both example profiles carry relief. At night, land and sea are clearly apart.
- No SDK changes. No credits code.

## Facts the design adds

Read at `95c3b44`. The code has not changed since `9017ffd`.

- `crates/bake/src/plan.rs:38-44` makes a zoom's tasks only when that zoom has rules. `split` (`:48-66`) cuts
  by store bytes.
- `crates/bake/src/task.rs:333` handles a node that is wholly inside the box and quiet: it writes the node's first
  tile once, with a `run` covering every tile under it. Relief differs from tile to tile, so it cannot run.
- `task.rs:372-438` writes the rules' layers in manifest order. `:447` pushes `any && fill`.
- `crates/bake/src/lib.rs:266-302` builds the manifest from `rules.layers`. A layer appended after them has the
  highest index and is written last.
- Kind and layer matches:
  - `crates/mosaic/src/map.rs:714` `decode` skips a kind it does not know (`_ => None`).
  - `crates/mosaic/src/style.rs:494` and `task.rs:275` match every kind.
- `crates/mosaic/src/gpu.rs:266-272` binds `globals` and `draw` to both stages, `draw` with a dynamic offset.
  `shader.wgsl` reads:
  - `frame` = (m, sin lat, cos lat, D);
  - `screen` = (cos bearing, sin bearing, sx, sy);
  - `tilt` = (cos tilt, sin tilt, near, 1/R).
- `text/text.wgsl` declares `Globals` too. Leaving `Globals` unchanged leaves that file alone.
- Texture formats:
  - wgpu 30.0.2 on GLES marks `R16Float`, `Rg16Float` and `Rgba16Float` filterable
    (`wgpu-hal-30.0.2/src/gles/adapter.rs:1255`, `:1267`, `:1285`). WebGPU makes them filterable in core.
  - `R32Float` needs `FLOAT32_FILTERABLE`, which WebGL2 lacks.
  - No integer format is filterable.
- `write_texture` takes rows of any width, so a texture 131 texels wide needs no padding.
- The multiply blend (source factor `Dst`, destination factor `Src`, giving `2·src·dst`) is core in GLES 3.0 and
  WebGPU.
- `crates/cli/src/job.rs:173` `kiln_home` reads `KILN_HOME` or `~/.kiln`. It is private.
- `crates/ingest/src/remote.rs:200` `fetch` makes three attempts and retries 5xx and transport errors. It is
  private.
- `crates/cli/src/run.rs:243-253` builds `BakeOptions` and calls `kiln_bake::bake` inside `with_report`.
- `crates/core/src/node.rs:6` is `Node { z, x, y }`.
- Sizes after step 5: `world.pmtiles` 20,762,423 B, `rome-region.pmtiles` 136,344,385 B, `rome.pmtiles`
  22,272,374 B. The wasm module is 6.69 MB and the Android library 6.28 MB.

## Data

The counts follow the sampling rule in "Heights", applied to each job's bake box and the profiles' relief zooms.

- Measured: the world at 256 cells, which reads the 5,461 files of "Facts".
- Estimated: the other sizes. A file averages 56 KB at zooms 0 to 6 (the world's mean) and 93 KB above (Rome's
  mean at zoom 12).

| Job | Relief zooms | 64 cells | 128 cells | 256 cells |
| --- | --- | --- | --- | --- |
| `world.toml` | 0 to 6 | 341 files (zooms 0-4), about 19 MB | 1,365 files (0-5), about 77 MB | 5,461 files (0-6), 308.6 MB |
| `rome-region.toml` | 0 to 10 | 27 files | 62 files | 161 files; 111 beyond the world's, about 10 MB |
| `rome.toml` | 0 to 10 | 22 files | 37 files | 86 files, all within `rome-region`'s |

- The 256 set holds the 64 and 128 sets, and a fetch skips files already held. Baking all three sizes therefore
  fetches about 319 MB, once. MOY was told 337 MB.
- Raw relief bytes for the world before Deflate are `5,461 × (2 + 2·(N+3)²)`:

  | Cells | Raw relief bytes |
  | --- | --- |
  | 64 | 49.0 MB |
  | 128 | 187.4 MB |
  | 256 | 732.7 MB |

  The bake measures what Deflate makes of them.
- No store is ingested again. Ingest code for Overture does not change.

## Where it runs

As in step 5.

- Code is edited on the Mac. The Mac runs only check, clippy, fmt, tests, the renderer, the SDK builds and the
  demos.
- Kiln runs on `playbox` in `~/Projects/.worktrees/map-baker/step6`, built with `cargo +1.100.0`. One bake runs at
  a time. No sudo. Elevation files land in `playbox`'s `~/.kiln/elevation/`.
- Version 4 archives are refused as soon as piece T is in. Nothing draws between waves 1 and 3, so no archive is
  baked until piece K bakes with relief.
- Piece K's agent is the only piece agent that connects to the server. It copies the tree there, fetches
  elevation, and bakes `world.toml` and `rome.toml` with relief at 128 cells. The main session copies both archives
  to the Mac's `tools/viewer/tiles/` before wave 3.
- The main session runs the final bakes once all code has stopped changing.

## Shared names

Fixed here so pieces can be built side by side. The sections below give the rest.

| Name | Is |
| --- | --- |
| `tessera::VERSION` = 5 | The format version |
| `tessera::Kind::Relief` | Manifest kind `"relief"` |
| `tessera::Layer::Relief(ReliefLayer)` | The sixth layer kind |
| `tessera::ReliefLayer` | `{ layer: u16, heights: Vec<i16> }`, `(N+3)²` heights in post order |
| `tessera::LayerInfo::cells` | `Option<u16>`, serde `default`, skipped when `None`; `Some` for a relief layer only |
| `tessera::MAX_CELLS` = 256 | The most cells a relief tile's edge has |
| `tessera::relief_side(cells: u16) -> usize` | `cells + 3`, the posts along a grid's side |
| `tessera::ReliefEdges` | `{ layer: u16, lines: [Vec<i16>; 4] }`, sides in `Side` order N, E, S, W |
| `ReliefLayer::edges(&self, cells: u16) -> ReliefEdges` | The three lines of posts along each side |
| `tessera::check_relief_seam(manifest: &Manifest, a: &ReliefEdges, side: Side, b: &ReliefEdges) -> Result<(), SeamError>` | `b` is `a`'s neighbour on `side` |
| `tessera::Error::ManifestCells { layer: String, cells: Option<u16> }` | `cells` missing, present on another kind, or not a power of two at most 256 |
| `tessera::SeamError::Relief { layer: u16, at: usize }` | Neighbouring posts disagree; `at` indexes the side's lines |
| `crates/png`, crate `kiln_png` | `pub fn encode(width: u32, height: u32, rgba: &[u8]) -> Vec<u8>`, `pub fn decode(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String>`, moved unchanged |
| `kiln_png = { path = "crates/png" }` | Root `[workspace.dependencies]` |
| `kiln_core::elevation_file(dir: &Path, tile: Node) -> PathBuf` | `dir/{z}/{x}/{y}.png` |
| `kiln_core::TERRARIUM_MAX_ZOOM` = 15 | The source's last zoom |
| Job key | `[ingest] elevation`, a base URL; `JobIngest::elevation: Option<String>` |
| `BakeOptions::elevation: PathBuf` | The folder of elevation files, `<kiln home>/elevation` |
| `kiln_bake::elevation_tiles(opts: &BakeOptions, profile: &Profile) -> Result<Vec<Node>, BakeError>` | The source tiles the bake will read, sorted by z, x, y |
| `kiln_ingest::fetch_elevation(base: &str, dir: &Path, tiles: &[Node], run: &mut Run) -> Result<()>` | Fetches the tiles not yet held |
| `IngestError::Elevation { url: String, message: String }`, `BakeError::Elevation { path: PathBuf, message: String }` | A refused fetch; a missing or unreadable file |
| Profile | `[relief]` with `name`, `min_zoom`, `max_zoom`, `cells`; `kiln_profile::Relief { name: String, min_zoom: u8, max_zoom: u8, cells: u16 }`; `Profile::relief: Option<Relief>` |
| Style | `stars`; `[atmosphere]` with `colour`, `width`; `[layer.relief]` with `strength`, `depth` ("Style entries") |
| `style::Paint::Relief(ReliefLook)` | `ReliefLook { strength: Stops<f32>, depth: Stops<usize> }` |
| `style::Style::stars: Option<Stops<usize>>` | `None` is `"hidden"` |
| `style::Style::atmosphere: AtmosphereLook` | `{ colour: Stops<usize>, width: Stops<f32> }` |
| `StyleError::NoAtmosphere` | No `[atmosphere]` |
| Example colours | `star`, `atmosphere`, `deep` in both sets |
| Example files | `examples/land.toml`, `examples/green-menu.toml`, `examples/world.toml`, `examples/rome.toml`, `examples/rome-region.toml` (K); `examples/look/style.toml` (S) |

## Tessera version 5

Proposed for the sign-off, ready to copy into `plans/tessera.md`. Every number is little-endian. Kinds 1 to 5 do
not change.

### Relief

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

### Checks

- `check_tile`: a relief layer holds `(N + 3)²` heights, else `Error::Counts`.
- `Manifest::check`: a relief layer has `cells`, a power of two at most `MAX_CELLS`, and no classes. No other
  kind has `cells`. Anything else is `Error::ManifestCells`.
- **Seams.** Two tiles that share an edge hold the same three lines of posts, post for post:
  - a tile's columns N − 1, N and N + 1 are its east neighbour's columns −1, 0 and 1;
  - a tile's rows N − 1, N and N + 1 are its south neighbour's rows −1, 0 and 1.

  `check_seam` and `check_relief_seam` compare these lines and fail with `SeamError::Relief`. A pair where only
  one tile holds the layer also fails. Corners agree through the edges.

### Why an apron

Shading takes the slope at a point from its neighbours' heights.

- With the apron, both tiles at a shared edge read the same world posts with the same values. Their slopes there
  are the same central difference, to the bit, so the shading meets without a seam.
- Without it, a tile can only take one-sided differences at its edge. The two tiles' slopes differ there, and
  every tile edge shows as a line in the shading.
- A simpler scheme, sampling one texture across neighbouring tiles, needs the neighbour loaded and bound for every
  draw. That breaks the per-tile draw and ancestor tiles.
- The apron costs `(N + 3)² / (N + 1)²` in bytes:

  | Cells | Extra bytes |
  | --- | --- |
  | 64 | 6% |
  | 128 | 3% |
  | 256 | 1.6% |

### Why this storage

- Heights are smooth, so the planar prediction leaves small residuals clustered at zero.
- Zigzag keeps them small as unsigned numbers.
- Byte planes put the near-zero high bytes in one long run, which Deflate folds to almost nothing.

## Elevation in Kiln

### The job

```toml
[ingest]
source = "https://stac.overturemaps.org/2026-11-18.0"
cache = true
# Elevation: AWS Terrain Tiles, terrarium. Credits: https://github.com/tilezen/joerd/blob/master/docs/attribution.md
elevation = "https://s3.amazonaws.com/elevation-tiles-prod/terrarium"
```

- `elevation` is optional. It is the base URL of a terrarium tile set, and a file is `{base}/{z}/{x}/{y}.png`.
  Only terrarium is read; the key says where the files come from, not how to read them.
- It is not part of the ingest fingerprint, since it changes no store.
- `world.toml`, `rome.toml` and `rome-region.toml` gain the key with the comment above.

### Where the files live

- Each file is kept as fetched at `<kiln home>/elevation/{z}/{x}/{y}.png`. Every job shares this folder. The
  objects are dated 2016 and 2017 and do not change, so a held file is kept.
- `kiln_home` becomes `pub(crate)`. `run::execute` sets `BakeOptions::elevation` to `<kiln home>/elevation`.

### Which files

- `kiln_bake::elevation_tiles(opts, profile)` finds the files the bake will read:
  - The box is `opts.bbox`, else the store's extent.
  - The zooms are the relief layer's range within `opts.zooms`.
  - For every relief tile in that box and range, it takes the source tiles its posts read ("Heights").
  - It removes duplicates and sorts by z, x, y.
  - It returns nothing when the profile has no `[relief]`.
- It calls the same function the relief unit uses, so the fetch and the bake agree by construction.

### The fetch

- `kiln_ingest::fetch_elevation`, in a new `crates/ingest/src/elevation.rs`.
- `run::execute` calls it when the job names `elevation` and the profile has `[relief]`:
  - after the Overture ingest step, whether that step ran or was skipped;
  - before the bake, inside the bake's `with_report`, so its note lands in the bake's report.
- A file already in the folder is skipped, unread.
- Every other file is fetched on `IO_THREADS` threads through `remote::fetch`, made `pub(crate)`, with its three
  attempts and retries.
- Each body is checked with `kiln_png::decode` and must be 256 by 256. It is written to `{y}.png.part` and renamed,
  so any file present is whole.
- A 404 or a refused body fails the run with `IngestError::Elevation`, naming the URL.
- The note reads: `elevation: N fetched (B bytes), M held, from <base>`.
- The bake never fetches. A missing or unreadable file fails it with `BakeError::Elevation`, naming the path and
  `[ingest] elevation`.

### The PNG reader

- `crates/mosaic_cli/src/png.rs` moves unchanged to `crates/png/src/lib.rs`, as the crate `kiln_png`. Its one
  dependency is `flate2`, already in the tree.
- `mosaic_cli`, `kiln_bake` and `kiln_ingest` use it. `mosaic_cli` drops its own `flate2`.
- `Cargo.lock` gains the workspace crate `kiln_png` and no outside package.

## Relief in the bake

### The profile

```toml
# Shaded relief from AWS Terrain Tiles, terrarium. Credits: https://github.com/tilezen/joerd/blob/master/docs/attribution.md
[relief]
name = "relief"          # the tileset layer's name
min_zoom = 0
max_zoom = 6
cells = 128              # posts per tile edge: a power of two from 1 to 256
```

- `[relief]` is a top-level table, optional, at most one, with `deny_unknown_fields`. `ProfileSource` gains
  `relief: Option<ReliefSource>`, and `Profile` gains `relief: Option<Relief>`.
- These are refused, naming the key:
  - an empty `name`, or one a `[[layer]]` already has;
  - `min_zoom` above `max_zoom`;
  - `max_zoom` above the profile's `max_zoom`;
  - `cells` that is not a power of two from 1 to 256;
  - `max_zoom + log2(cells) − 8` above `TERRARIUM_MAX_ZOOM`, since the posts would be finer than the source.
- `BoundProfile` gains `relief: Option<ReliefRule { layer: u16, min_zoom: u8, max_zoom: u8, cells: u16 }>`:
  - `layer` is the number of `[[layer]]`s;
  - `within` clips its zooms as it clips the layers';
  - `zoom_range` covers its zooms.
- The manifest appends its `LayerInfo` last, with kind `Relief`, `cells: Some(cells)` and no classes.

### Heights

The rule for a relief tile z/x/y with N cells, where L = log2 N:

1. The source zoom is zs = max(0, z + L − 8), so the world is W = 256·2^zs source pixels across.
2. Posts are m = W / (N·2^z) source pixels apart. That is 1 when z + L ≥ 8, and 2^(8 − z − L) below.
3. Post (i, j) sits on the source pixel corner (X, Y) = ((x·N + i)·m, (y·N + j)·m).
4. Its height is the mean of the b by b source pixels around that corner, with b = max(2, m):
   - columns run from X − b/2 to X + b/2 − 1, and rows the same way;
   - with b = 2 this is bilinear at the corner;
   - a larger b is a box filter, so coarse tiles average the source and never alias.
5. The arithmetic is integer throughout:
   - a pixel's value is `R·65536 + G·256 + B − 8,388,608`, in 1/256 m;
   - the sum over the box is `i64`;
   - the height is the sum over `256·b²`, rounded half away from zero and clamped to `i16`.
6. Columns wrap modulo W across the antimeridian. Rows clamp to 0 and W − 1 at the top and bottom of the world.

Why this rule:

- A post's height depends on its world position alone. Two tiles that share a post compute one value, so the lines
  in "Seams" match without either tile seeing the other.
- Integer arithmetic gives the same result on every machine and thread.
- The profile refuses a relief zoom finer than the source, so the rule never upsamples.

### Planning every tile

- `plan` makes tasks at a relief zoom even when that zoom has no rules. A `PieceIndex` of no rules is empty.
- At a relief zoom, `split` also keeps cutting until `zoom − node.z ≤ RELIEF_TASK_DEPTH` (3), so a task holds at
  most 64 relief tiles. A task's `bytes` add `RELIEF_TASK_BYTES`, which is `RELIEF_SOURCES × 256 KiB`.
- `Walk::descend` takes no quiet run at a relief zoom: `node.z == self.zoom || (whole && !relief && quiet())`.
  Every tile is written on its own.
- `Walk::tile` runs the relief unit after the rules loop, where its index, the last, puts it. The unit sets
  `any = true` and `fill = false`. A tile is therefore written even where nothing else is, and `encode` still sees
  layers in manifest order.
- `res.sizes` and the other per-layer counts gain the relief layer's entry.

### The unit

- A new `crates/bake/src/relief.rs` holds the rule of "Heights", the unit, and the source list that
  `elevation_tiles` shares.
- Decoded source tiles are held in `TileScratch` in an LRU cache of `RELIEF_SOURCES` = 32 tiles. Each holds
  65,536 `i32` (256 KiB), so the cache takes 8 MiB per thread. Tasks walk in Hilbert order, so neighbours reuse
  the cache.
- `packed_len` of a relief layer is `2 + 2·(N+3)²`.

### Seams, report, explain

- `Edges` gains `relief: Option<ReliefEdges>`. For every pair that is not `Outside`, `compare` calls
  `check_relief_seam` over the whole edge. This includes ocean tiles that hold nothing else.
- Excused stretches do not apply: posts are exact everywhere.
- The report gets one note per relief zoom: tiles, relief bytes, and source decodes.
- `kiln explain` prints the relief layer, its zooms and cells, and how many source files the bake reads.

## Relief in Mosaic

### The texture

- Each tile with a relief layer gets one `R16Float` texture, (N + 3) by (N + 3). Its usage is `TEXTURE_BINDING |
  COPY_DST`, it has no mipmaps, and it is written once with `write_texture`.
- It is made at decode, in a new `crates/mosaic/src/relief.rs`:
  - `base` is the tile's lowest height;
  - each texel is `h − base` converted to f16 by our own conversion, rounding to nearest even;
  - a difference up to 2,048 m is exact. Above that the step is 2 m up to 4,096 m, and 4 m beyond;
  - `base` is kept with the texture and passed in `draw.cap.x` for the tile's relief draw.
- One sampler serves every tile: linear min and mag filtering, clamped to the edge.
- The texture takes `(N + 3)²·2` bytes:

  | Cells | Bytes per tile |
  | --- | --- |
  | 64 | 8,978 |
  | 128 | 34,322 |
  | 256 | 134,162 |

- Why `R16Float`:
  - it is filterable on both backends ("Facts the design adds");
  - it takes half the bytes of `R32Float`;
  - hardware bilinear filtering does the magnifying.

  An integer texture is not filterable and would need four loads per tap.

### Bindings

| Group | Binding | Is | Stage |
| --- | --- | --- | --- |
| 0 | 0, 1 | `globals`, `draw`, as today | Both |
| 1 | 6 | `shading: Shading`, per relief style layer | Fragment |
| 2 | 2 | `heights: texture_2d<f32>`, per tile | Fragment |
| 2 | 3 | `heights_linear: sampler` | Fragment |

- `Pipe::Relief`'s layout holds group 2 bindings 2 and 3 only, so they never clash with the shadow map's 0 and
  1. Each tile gets one group 2 bind group, built with its texture.
- `TableKind::Shading` is written each frame by `look.rs`, with the other tables:

```rust
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(crate) struct Shading {
    pub depth: [f32; 4], // the depth tint in linear rgb; the strength
    pub shape: [f32; 4], // exaggeration E; 1 / DEPTH_FULL_M; gamma; 0
}
```

- `Shading` is 32 bytes. `gamma` is 1 for an sRGB target and 1/2.2 for any other. `Globals` and `DrawUniform` do
  not change.

### The pass

- `Pipe::Relief` draws each tile on the same grid mesh, cull and depth state as the bare tiles,
  `grids[min(z/2, 6)]`.
- The vertex stage `relief` places the vertex with `ground()` and `clip()`. It passes on:
  - `t = at / 8192`;
  - `per_post = tilt.w · 2^z / (4π · cos_lat)`, where z = 19 − `origin.z` and `cos_lat` is the `sech_m` that
    `ground()` computes.

  No texture is sampled in the vertex stage.
- The fragment stage `relief_light`:
  1. Takes S = N + 3 from `textureDimensions`, and c = (t·N + 1.5)/S.
  2. Samples five taps: c, and c ± 1/S along each axis.
  3. Takes the slopes `gx = (h_east − h_west)·per_post·N` and `gy = (h_north − h_south)·per_post·N`. North is
     −v.
  4. Takes the normal `n = normalize(−E·gx, −E·gy, 1)`.
  5. Takes `shade = clamp(dot(n, sun.xyz) / sun.z − 1, −1, 1)`. It is 0 on flat ground, above 0 facing the light,
     and below 0 facing away.
     - `sun.xyz` is `[light]`, read in each point's own east, north and up. The light comes from the same compass
       direction everywhere on the globe and turns with the map.
     - `[light]`'s elevation is at least 10°, so `sun.z` is never zero.
  6. Takes `f = 1 + strength·shade`.
  7. Takes the depth tint: `k = clamp(−(h_centre + base) / DEPTH_FULL_M, 0, 1)`, then `M = f · mix(1, tint, k)`.
  8. Outputs rgb = `pow(M, gamma) / 2` and a = 1.
- The blend is colour source `Dst`, destination `Src`, so the target becomes `target·M`. Alpha is source `Zero`,
  destination `One`. M is at most 2, so the output stays within 0 to 1.
- `DEPTH_FULL_M` = 6,000: the tint is full at the floor of the deep basins. `RELIEF_FLAT_ZOOM` = 12.
- The exaggeration is `E = 2^(max(0, RELIEF_FLAT_ZOOM − zoom) / 2)`, at the camera zoom, written into `Shading`
  each frame.
  - Why: a post spacing halves with each zoom in, and the slopes of natural ground measured over it grow by about
    √2. Growing E by √2 per zoom out keeps relief reading alike at every zoom, so the style's `strength` alone sets
    how strong it is.
  - From zoom 12, E is 1.
- A relief layer is not drawn at a zoom where its strength is 0.

### Ancestors and zoom boundaries

- `Map::plan` takes the relief tile at `min(z, max_zoom)` like any layer's, and draws the whole ancestor tile.
  - Its `t` covers the magnified part, and the sampler interpolates.
  - Its slopes come from its own spacing (`per_post` from its own z), so they stay true metres per metre.
  - E comes from the camera zoom and is the same for every tile in view.
  - An ancestor shows less detail and no seams of its own. Detail sharpens when the closer tile arrives, as for
    fills.
- In a tilted view where two zooms meet, the shading's detail changes across that line, as fills' does. Accepted.
- Beyond the layer's last zoom (zoom 10 in `green-menu.toml`), zooms 11 and 12 magnify zoom 10 tiles while the
  strength fades to 0.

### Held memory

- `Drawn` gains `Relief(gpu::Relief { group: wgpu::BindGroup, texture: wgpu::Texture, base: f32, bytes: u64 })`.
- `RELIEF_HELD` = 32 MiB.
- `evict` removes the least recently used tiles not drawn this frame until two limits hold: the held tiles are at
  most `HELD`, and the held relief bytes are at most `RELIEF_HELD`.
- A frame's cover is at most `MAX_COVER` (128 tiles): 17.2 MB at 256 cells, under the limit.

### Order in a frame

1. Clear to `space`, then stars.
2. Caps, bare tiles, then the style's layers in order, with relief where the style places it.
3. The ground shade, roofs, walls and models.
4. The atmosphere.
5. Sprites and text.

## Stars

- Stars are made in the fragment stage, with no data.
- `Pipe::Sky` draws one triangle covering the screen, made from `vertex_index` and carrying its NDC.
  - Its entries are the vertex stage `sky` and the fragment stages `stars` and `glow`.
  - Its blend is source `SrcAlpha`, destination `OneMinusSrcAlpha`. Depth is `Always` with no write, and nothing
    is culled.
- **The ray** is built in the centre's east, north and up, from the same frame `clip()` uses:
  - right = (cos b, −sin b, 0) and ahead = (sin b, cos b, 0);
  - up = cos t·ahead + sin t·ẑ and forward = sin t·ahead − cos t·ẑ;
  - d = (ndc.x / sx)·right + (ndc.y / sy)·up + forward;
  - the eye is −D·forward, and the globe's centre is (0, 0, −1).
- A ray that meets the globe is discarded, so stars never show through tiles not yet loaded.
- **Earth axes.** Any other ray is turned into Earth-fixed axes with `sky.world`, the view centre's (cos λ, sin λ,
  sin φ, cos φ):
  - east = (−sin λ, cos λ, 0);
  - north = (−sin φ cos λ, −sin φ sin λ, cos φ);
  - up = (cos φ cos λ, cos φ sin λ, sin φ).
- **Cells.**
  - The ray's largest component picks a cube face. The other two components over it give s and t in [−1, 1].
  - They are warped as `u = (4/π)·atan(s)`, so cells span near-equal angles.
  - `STAR_CELLS` = 64 cells per face edge gives 24,576 cells of about 1.4°.
- **Stars.**
  - A PCG hash of the cell's index, in wrapping `u32`, is the same in WGSL and GLSL ES 3.00.
  - A cell has a star when the hash's first byte is below `STAR_CHANCE` (32 of 256). That makes about 3,070 stars
    on the whole sky.
  - Two more bytes place the star within [0.25, 0.75] of the cell, then the warp is undone.
  - A fourth byte r gives the brightness `0.15 + 0.85·r³`: most stars are faint and a few bright.
- **Drawn.**
  - The star's direction is projected to the screen with the same frame and `globals.pixels`.
  - With d its distance in device pixels from the fragment, alpha is `brightness·exp(−d²/2σ²)` and the colour is
    `sky.stars.rgb`.
  - σ = `sky.stars.w` = max(0.6, 0.5·scale) device pixels, a spot of 1 to 2 points.
  - A spot stays inside its cell (a cell is at least 15 pixels on a view 400 pixels tall, and a star stands 3σ or
    more from the cell's border), so a fragment looks only at its own cell.
- **Stable.** Stars are fixed to the Earth's axes, at infinity.
  - Zooming moves the eye along the view without changing directions, so the stars hold still.
  - Panning, turning and tilting turn the sky with the globe.
  - The same hash and the same cells mean no flicker and no crawl, on every backend.
- **Skipped** unless `View::edge_depth() < 0`, which means some screen corner's ray misses the globe. The rays that
  hit a sphere form a convex cone, so four corners that hit mean the globe fills the screen. `stars = "hidden"`
  draws none.
- `View::edge_depth(&self) -> f64` is the least, over the four screen corners, of 1 − ρ. ρ is the distance from the
  globe's centre to the corner's ray, in Earth radii. A ray heading away from the globe counts −1.

## Atmosphere

- The `glow` fragment stage builds the same ray and computes `ρ = |cross(C − E, d)| / |d|`, for a ray heading
  toward the centre.
- w is the style's `width`, and `t = (ρ − (1 − w)) / w`. Inside the band, 0 ≤ t ≤ 1:
  - alpha is t², brightest at the edge;
  - it is multiplied by `clamp((1 − ρ) / fwidth(ρ) + 0.5, 0, 1)`, which anti-aliases the edge over one pixel;
  - the colour is `sky.glow.rgb`.
- Outside the globe (ρ > 1) the glow draws nothing.
- **No outer falloff.** Apple shows none, and a glow outside the edge would cover stars and change the globe's
  apparent size. The style's set stays at colour and width.
- It is drawn after the raised layers and before sprites and text, when `View::edge_depth() < w`: some corner is
  within the band or off the globe. A width of 0 draws nothing.
- At width 0.025, a globe 800 pixels across gets a glow of 10 pixels, Apple's 10 to 15.

### The sky uniform

```rust
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(crate) struct Sky {
    pub stars: [f32; 4], // star colour in the target's space; σ in device pixels
    pub glow: [f32; 4],  // glow colour in the target's space; width, a fraction of the radius
    pub world: [f32; 4], // cos lon, sin lon, sin lat, cos lat of the view's centre
}
```

- `Sky` is 48 bytes, at group 1 binding 7, for the fragment stage. It is written each frame from the style's colours,
  blended by the light like the palette's.
- `Globals` does not change, so `text/text.wgsl` stays as it is.

## Style entries

Proposed for the sign-off, in the form of `plans/look.md` "The file". Colours are names from the colour sets, and
any number may be zoom stops.

```toml
space = "space"
stars = "star"                   # a colour name, or "hidden"
globe = "ocean"
north_cap = "ocean"
south_cap = "land"

[light]                          # unchanged; relief is lit by it
azimuth = 315.0
elevation = 50.0
shadow = 0.35

[atmosphere]
colour = "atmosphere"
width = 0.025                    # the glow inside the globe's edge, a fraction of its radius, 0 to 0.25

[[layer]]
name = "relief"
[layer.relief]
strength = [[0, 0.35], [6, 0.35], [9, 0.15], [12, 0.0]]   # 0 to 1; 0 draws nothing
depth = "deep"                   # the tint the seabed takes at 6,000 m and deeper
```

- `stars` is required, a colour name or `"hidden"`.
- `[atmosphere]` is required, with both entries, else `StyleError::NoAtmosphere`.
- `[layer.relief]` requires both `strength` and `depth`. Relief has no light of its own: it uses `[light]`.
- Every stop is range-checked, naming the entry, with `StyleError::Value`:
  - "an atmosphere width is from 0 to 0.25";
  - "a relief strength is from 0 to 1".
- A layer has exactly one of `[layer.fill]`, `[layer.line]`, `[layer.label]`, `[layer.relief]`, `[layer.volume]`
  and `[layer.model]`. `StyleError::Paint`'s message names all six. The kind must match the tileset's:
  `StyleError::Kind` with `"relief"`.
- **Raised after ground.** A relief layer is a ground layer. `StyleError::Raised` covers a fill, line or relief
  layer after a volume or model layer.

## The example look and profiles

### Colours

The example style places the relief layer right after `water`. It shades every fill and is not drawn over roads,
borders or labels. `examples/look/style.toml` gains `stars`, `[atmosphere]`, the relief layer and these colours:

| Name | Day | Night |
| --- | --- | --- |
| `star` | `#e8ecf4` | `#d6dbe6` |
| `atmosphere` | `#e4eef8` | `#3d5274` |
| `deep` | `#7f9fc0` | `#6d7f99` |

Night polish, so land and sea are clearly apart: land is lifted and water lowered.

| Name | Night today | Night |
| --- | --- | --- |
| `land` | `#22252b` | `#2a2d33` |
| `ocean` | `#131e2b` | `#0e1724` |
| `river` | `#162433` | `#122133` |
| `lake` | `#152332` | `#11202f` |
| `halo_water` | `#131e2b` | `#0e1724` |

### Profiles

- `examples/land.toml` gains `[relief]` with `name = "relief"`, zooms 0 to 6, and `cells = 128`, with the source
  comment.
- `examples/green-menu.toml` gains the same at zooms 0 to 10 and 128 cells.
  - Why 10: the style fades relief to 0 by zoom 12, with strength 0.15 at 9 and under 0.08 past 11. Zoom 10
    tiles magnified to 11 and 12 show no lost detail at that strength.
  - Zoom 12 would bake 438 relief tiles for Rome's region instead of 54. It would read 202 source files instead of
    62 at 128 cells, and 659 instead of 161 at 256 cells (about 46 MB more).
- `cells` stays 128 in both until MOY picks from the pictures.

## Pieces

Each piece has one owner. Rules for every Build agent:

- Code only. A comment is one line at an API boundary whose behaviour is not clear from the code.
- No tests and no docs. The one exception: T changes the golden-bytes test's version literal from 4 to 5 so it
  keeps passing.
- No `cargo fmt --all` in write form while other pieces are editing. Format only the files you own.
- Never commit. Never push.
- Build to "Shared names". A name that does not fit goes back to the main session; never change one alone.
- Leave the workspace compiling, with `cargo clippy --workspace --all-targets -- -D warnings` clean.

| Piece | Owns | Model | Wave |
| --- | --- | --- | --- |
| T Tessera v5 | `crates/tessera` | Sonnet | 1 |
| P PNG crate | `crates/png` (new), `crates/mosaic_cli`, the root `Cargo.toml`, `Cargo.lock` | Haiku | 1 |
| K Kiln | `crates/core`, `crates/profile`, `crates/bake`, `crates/ingest`, `crates/cli`, `Cargo.lock`, `examples/*.toml` | Opus | 2 |
| S Style | `crates/mosaic/src/style.rs`, `examples/look/style.toml` | Sonnet | 2 |
| D Drawing | `crates/mosaic/src/gpu.rs`, `shader.wgsl`, `map.rs`, `look.rs`, `camera.rs`, `lib.rs`, `relief.rs` (new) | Opus | 3 |

- A wave starts when the one before it is in and committed by the main session. Pieces of one wave run side by
  side, and no two of them edit the same file.
- **The workspace compiles after every piece.** A piece whose change breaks an exhaustive match or a constructor in
  a file it does not own adds the smallest thing there that compiles and changes no behaviour, such as an arm that
  skips the new kind or `cells: None`. It lists each such place in its report, and the file's owner completes it in
  its own wave. The files are:
  - T: `crates/bake/src/lib.rs`, `seams.rs`, `task.rs`, `unit.rs` and `views.rs`, and `crates/mosaic/src/style.rs`;
  - S: `crates/mosaic/src/look.rs`.
- **Version 4 archives.** They are unreadable once T is in. K bakes the version 5 archives, with relief, in wave
  2; no piece draws before then.
- The final bakes run once all code has stopped changing.

### T. Tessera v5 (`crates/tessera`)

- `VERSION` = 5, `Kind::Relief`, `Layer::Relief`, `ReliefLayer`, `LayerInfo::cells`, `MAX_CELLS` and
  `relief_side`.
- Encoding and decoding of "Tessera version 5", and `empty(Kind::Relief)`.
- `check_tile`, `Manifest::check` and `Error::ManifestCells`.
- `ReliefEdges`, `ReliefLayer::edges`, `check_relief_seam` and `SeamError::Relief`. `check_seam` on whole tiles
  uses them.
- The `lib.rs` re-exports.

### P. PNG crate

- `crates/png` as "The PNG reader" describes, and the root `[workspace.dependencies]` line.
- `crates/mosaic_cli` uses `kiln_png` and drops `src/png.rs` and its own `flate2`.

### K. Kiln

- `kiln_core::elevation_file` and `TERRARIUM_MAX_ZOOM`.
- The profile's `[relief]` and its refusals. `BoundProfile::relief`, `within` and `zoom_range`.
- The bake:
  - the manifest's relief layer;
  - `BakeOptions::elevation` and `BakeError::Elevation`;
  - `crates/bake/src/relief.rs` with the rule of "Heights" and its source cache;
  - the plan and walk of "Planning every tile";
  - `packed_len`, the seams, the report and `elevation_tiles`.
- The ingest side: `crates/ingest/src/elevation.rs`, `fetch_elevation`, `IngestError::Elevation`, and `fetch` made
  `pub(crate)`.
- The job and run: `JobIngest::elevation`, `kiln_home` made `pub(crate)`, the fetch in `run::execute`, and
  `kiln explain`.
- The example jobs and profiles, with the source and credits comments.
- On `playbox`: fetch for, and bake, `world.toml` and `rome.toml` with relief at 128 cells and `check_seams` on.
  Report what "Verification" 2 lists for those two.

### S. Style

- `stars`, `[atmosphere]` and `[layer.relief]`, with their checks, `Paint::Relief`, `ReliefLook`, `AtmosphereLook`
  and `StyleError::NoAtmosphere`.
- The extended Paint, Kind and Raised errors, and the style test's `STYLE` literal.
- The example style's entries and colours of "The example look and profiles".

### D. Drawing (`crates/mosaic`)

- Relief:
  - `relief.rs`: the f16 conversion, the texture and the `base`;
  - decoding the relief layer, `Drawn::Relief` and `RELIEF_HELD` in `evict`;
  - `Pipe::Relief`, its layouts and sampler, and `Shading` with `TableKind::Shading`;
  - `relief` and `relief_light` in `shader.wgsl`;
  - E, `DEPTH_FULL_M` and `RELIEF_FLAT_ZOOM`.
- Stars and atmosphere: `Pipe::Sky`, `Sky`, `sky`, `stars` and `glow`, `STAR_CELLS` and `STAR_CHANCE`, and
  `View::edge_depth`.
- `look.rs` binds `Paint::Relief` and writes `Shading` and `Sky` each frame.
- The order of a frame.
- Checks its own work with `mosaic shot` on K's archives.

## Verification

Kept to this, run once all code has stopped changing, with failures fixed in one pass. After each piece, only the
static checks run: `cargo check --workspace` and the clippy line in "Pieces". Everything is headless. No real phone.

1. **Mac.**
   - `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`, and clippy on the wasm,
     iOS and Android targets; `cargo test --workspace`.
   - `sdk/typescript/build.sh`, `sdk/swift/build.sh`, `gradle -p tools/demo/android assembleRelease`, and
     `xcodebuild` of the iOS demo.
   - `Cargo.lock` gains `kiln_png` and no outside package. The wasm module and Android library sizes, against
     step 5's.
2. **Server.** One bake at a time, with `check_seams` on. Every tile check and seam check passes.
   - `world.toml` at 256, 128 and 64 cells, in that order, so the first bake fetches every file. `cells` is set in
     the server's copy of `land.toml` only.
   - `rome.toml` at 256, 128 and 64 cells, then `rome-region.toml` at 128.
   - For each bake, record:
     - the elevation files fetched and their bytes, and the files held;
     - the archive bytes against step 5's;
     - the relief bytes per zoom, and per tile the mean and largest;
     - the bake time against step 5's.
   - The 128 archives go to the Mac's `tools/viewer/tiles/`. The 64 and 256 archives go to the scratchpad for the
     pictures.
3. **`mosaic shot`**, 1440 by 900 at scale 2, with the look. By day unless "night" is named. The main session looks
   at:
   - the world at `-112,38,1.5`, by day and night, at 64, 128 and 256 cells. This is the Apple globe:
     - sparse stars of 1 to 2 points;
     - a glow 10 to 15 pixels inside the edge and nothing outside;
     - soft relief on the Rockies and the Sierra;
     - the shelf lighter than the basins;
     - at night, land and sea clearly apart.
   - the world at `86.9,28,6` (the Himalaya) at the three sizes: the strongest relief, and no line along any tile
     edge;
   - the world at `-112,38,4.5`, and again at `--bearing 90`: no seams, the shading turning with the map, and no
     stars, since the globe fills the screen;
   - the world at `180,-20,4`: the seabed continuous across the antimeridian;
   - the world at `-30,30,3`: the mid-Atlantic ridge faint, and ocean tiles that hold only relief shaded;
   - the world at `12.5,42,7.5`: zoom 6 tiles magnified smoothly;
   - Rome at `12.6,41.9,8` (the Apennines faint), and at `12.4823,41.8986,12` (no relief);
   - the world at `-112,38` at zooms 0.5, 1 and 1.5: the stars at the same pixels wherever space shows. Then
     `-110,38,1.5`: the stars moved with the globe;
   - Rome at `12.4823,41.8986,16 --tilt 60`, night: as step 5's, with the new night colours.
4. **Browser.** One subagent opens the viewer and forces each backend once, WebGPU and WebGL2.
   - It opens `#-112,38,1.5,0,0`, zooms to 6 over the Rockies, pans across the antimeridian, and tilts.
   - It returns the notes' reports and one half-scale screenshot per backend at `#-112,38,1.5,0,0`. The stars sit at
     the same pixels on both.
5. **iOS simulator.** One subagent launches the demo with `-camera -112,38,1.5,0,0` and returns a screenshot.
6. **Android emulators.** One subagent does the same on Android 36 and 37, with the `camera` extra, one screenshot
   each.

Then one Review returns an ordered list of issues and proposed tests. This plan's candidates for it:

- a relief layer added to Tessera's golden-bytes test, since the byte layout is Kiln's contract with Mosaic;
- a check that two neighbouring relief tiles, baked from a small synthetic source, pass `check_relief_seam`
  across the antimeridian.

One Follow-up pass fixes the issues and writes the tests MOY approves.

## Questions for MOY

The build goes ahead on the proposals. Questions 1 and 3 go to MOY at the sign-off, with the pictures, one at a
time. Question 2 is taken by the main session as zoom 10 and told to MOY then: nothing seen is lost, and less is
fetched and baked.

1. **How many cells a relief tile has**, after the pictures and the sizes of "Verification" 2. One value per
   profile.

   | | 64 | 128 | 256 |
   | --- | --- | --- | --- |
   | Efficiency | World source 19 MB; raw relief 49 MB; 9 KB of GPU memory per tile | 77 MB; 187 MB; 34 KB | 309 MB; 733 MB; 134 KB |
   | Performance | Fastest bake, decode and upload | Between | Slowest |
   | Accuracy | A post every 9.8 km at zoom 6 on the equator | 4.9 km | 2.4 km |
   | Elegance | The same code | The same | The same |

2. **Relief in `green-menu.toml` to zoom 10 (proposed) or zoom 12.** MOY was told 28 MB for Rome, which assumed
   zoom 12.

   | | Zoom 10 | Zoom 12 |
   | --- | --- | --- |
   | Efficiency | Rome's region: 54 relief tiles; 161 source files at 256 cells, about 10 MB beyond the world's | 438 tiles; 659 files, about 56 MB beyond the world's |
   | Performance | Shorter bake | Longer bake |
   | Accuracy | Zooms 11 and 12 show zoom 10 tiles, at strength under 0.08 | Real detail at strengths too faint to see |
   | Elegance | The same | The same |

3. **The depth tint follows height, not water.** Land below sea level also takes it. The Dead Sea (−430 m) takes
   7% of the full tint, and the Caspian shore under 1%. Keeping it to water would need the relief pass to know
   which fill it is over.

   | | Tint by height (proposed) | Tint under water only |
   | --- | --- | --- |
   | Efficiency | Nothing more | A water mask per tile, in Kiln and on the GPU |
   | Performance | The same | One more texture read per pixel |
   | Accuracy | A faint tint on a few dry basins | Exact |
   | Elegance | One rule | A second input to relief |

### Polish candidates

For the main session to take to MOY. None is in the pieces.

- Day `space`: Apple's light captures show black space. Ours is `#0e1320` by day.
- Highlights and shadows tinted, warm in the light and cool in shade, instead of a neutral multiply. This would
  add two colours to `[layer.relief]`.
- The night colours of `landcover` and `landuse` against the new night `land`.
- Star density (`STAR_CHANCE`) and size, after the pictures.
- The glow's strength at the edge: today it reaches the full colour.
- The polar caps take no relief and no depth tint, so the cap edge at 85° shows against shaded tiles.

## Chosen here

- **`[relief]` as its own profile table, not a `[[layer]]`.** It has none of a layer's per-feature keys (`from`,
  `class`, tolerances), and every one would be refused.
- **Posts on the corners, with a one-post apron** ("Why an apron").
- **Planar prediction with zigzag and byte planes** ("Why this storage").
- **`R16Float` per tile, with a `base`.** It is filterable on both backends, and the base keeps slopes exact for
  tiles spanning up to 2,048 m.
- **The multiply blend.** Relief is light, not paint: it scales whatever fill lies under it, by day and night,
  with no colour of its own.
- **E by √2 per zoom, from zoom 12**, so `strength` alone sets the look.
- **`DEPTH_FULL_M` = 6,000 and a linear tint.** Shelves stay light and basins go dark.
- **Stars in cube cells, hashed.** This is stable, the same on every backend, and costs one cell per pixel.
- **No outer glow** ("Atmosphere").
- **A `Sky` uniform instead of a larger `Globals`.** `text/text.wgsl` stays unchanged.
- **`RELIEF_HELD` at 32 MiB**, about twice the largest frame at 256 cells.
- **An LRU of 32 source tiles in the bake.** Hilbert order makes neighbours hit the cache.
- **One elevation folder for every job.** The files are fixed upstream.

## For the sign-off

- `plans/tessera.md`:
  - "Relief" gains the field table and rules of "Tessera version 5".
  - Its line "The style sets the light's direction and strength" becomes: the light is the style's `[light]`; the
    style sets strength and the ocean depth tint.
  - Its line "it shades the land and water shapes drawn over it" becomes: it shades the fills drawn before it.
- `plans/look.md`:
  - The Relief row becomes "Strength, ocean depth tint; lit by the one light".
  - A new part, "Relief, stars and atmosphere", takes "Style entries".
- `cells` in both example profiles takes MOY's answer to question 1.

## What the checks showed so far

On 28 November 2026. The final verification of "Verification" has not run yet.

- Waves 1 to 3 are in, with format, clippy and 37 tests passing after each.
- Bakes on the server, every tile and seam check passing. `world.toml`: 39,379,424 bytes at 64 cells, 79,290,003 at
  128, 199,688,494 at 256 (20,762,423 before relief). `rome.toml` at 256 cells: 22,857,370. Elevation fetched in
  all: 306 MB.
- Bake time for the world at 256 cells, `bake.tasks`: 57.5 s and 420 cpu-seconds, of which relief is about four
  fifths: Deflate at its best level about half, a second encode that only reported a size about a quarter, our
  PNG reader a fifth. With the second encode removed: 43.5 s and 310 cpu-seconds, every tile byte-identical.
  Measured and not changed: Deflate at the default level bakes in 29.9 s for an archive 0.8% larger; at the fast
  level 22.3 s and 12.8% larger. The PNG reader's unfilter loop is slow per pixel.
- The palette pass replaced cream everywhere, made relief brighten as well as darken (`x / sqrt(1 + x²)`, with a
  ridge and valley term), gave the seabed 35% of the land's shading and a depth tint of `1 - 2^(-depth / 700)`,
  faded shading out between 80° and 85° so the caps show no edge, and draws the glow only while the globe's edge
  is on screen. `Sky` is 64 bytes; `Shading.shape` is (E, 1 / `DEPTH_HALF_M`, gamma, seabed share).
- The profiles took only countries as land, so Greenland and every other dependency was sea. Both now take
  dependencies as land and name them, ranked after countries. Not yet baked.

### The rendering audit

An independent reviewer drew our views against each kind of Apple capture and judged from stills. Its verdict: at
pixel level the renderer is close to Apple's (edges, text, curved labels, shields, 3D geometry, trees, the globe's
glow; no seams or z-fighting). Its rough split of the visible gap: 35% bake, 25% data, 20% renderer, 20% style.

| Gap, most visible first | Cause |
| --- | --- |
| No points of interest or landmark names in the base map | Data and bake |
| Which labels are chosen: fountains, dog areas and small reservoirs shown; few streets, no districts | Bake and style |
| Place hierarchy at zooms 4 to 7: every city the same size, San Francisco missing, no state names | Bake and renderer |
| Land at zooms 3 to 7: one colour, soft relief, no lakes, rivers or roads in the world profile | Bake and data |
| Building light: walls as light as roofs, hard faint shadows, nothing darkening the base | Renderer and style |
| No letter-spaced or capital labels; no sea or range names | Renderer and data |
| No crosswalks, tracks or lane edges at street zoom | Data |
| Pins overlap; bubble digits unevenly spaced | Renderer and style |
| Darker beads where motorway segments join | Renderer |
| A dashed line along the Tiber's middle; a maritime line at zoom 8 | Style and bake |

Not judged: anything in motion, real phone screens, the horizon at full tilt.
