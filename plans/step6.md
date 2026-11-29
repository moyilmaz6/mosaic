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
