# Build step 5

The working plan for step 5 of `plans/mosaic.md`: volumes, models, light and shadows, tilt. MOY sees the 3D city.

This file decides nothing. Decisions live in `plans/mosaic.md`, `plans/tessera.md`, `plans/look.md`, `plans/sdk.md`
and `AGENTS.md`; where this file differs, they win. Anything it does not cover goes back to the main session, never
assumed. `plans/step1.md` to `plans/step4-followup.md` hold what steps 1 to 4 built and learned; this step keeps
all of it.

## Settled with MOY

On 28 November 2026:

1. Real phones wait until the end of the whole build; until then the simulators and emulators are the check. MOY:
   "Don't worry about checking on the real phone. We will do all of that in the end. For now, just use the
   simulators."
2. Which fonts a shipped app carries is MOY's own business and no open point of any step. MOY: "what font shipped
   in my app is my business, so it doesn't matter."
3. The download: Overture's building data for Rome's region may be fetched on `playbox`, past the 10 GB soft
   limit if needed. MOY: "Yes, of course, I don't mind it." The main session told MOY 1.5 to 2.5 GB, wrongly
   taking it that Kiln fetches whole files. Kiln reads only the row groups and columns it needs: about 0.15 to
   0.18 GB ("Facts"), so total downloads stay near 10.1 GB.
4. Models: the model kind is built end to end and proven with one simple tree, drawn by our own code and placed
   where the data has trees. No landmark is made in this step. A landmark later needs only its model file in the
   look folder and a short list saying which building it replaces. MOY: "Yes, that's good enough to me. And later
   on, we can always I can bring custom 3D assets. Don't worry about that."
5. The sign-off, after the build, the checks, the review, the follow-up and the pictures. Asked "May I write
   step 5 as built into the three north-star files and mark the step done?", MOY: "Yes, you can". Told to MOY
   as the main session's choices and not objected to: the tilt limit curve, the 9 m height for a building with
   none, and the shift-drag on the web. The layouts are in `plans/tessera.md` "Volumes" and "Models" under
   "Field widths", the style entries in `plans/look.md` "Volumes, models and light", and `tilt` in `plans/sdk.md`.

Step 5 is done. `plans/step5-followup.md` holds what the checks showed, what was built differently from this
plan, and the review's fixes and tests. Open, and none of it blocks step 6: nothing is checked on a real phone
(item 1), and the two-finger tilt has not been tried on a touch screen.

## Facts the design rests on

Gathered on 28 November 2026 at `3b36625`, read-only. Line numbers are at that commit.

**Overture buildings and Kiln**

- Kiln already knows `building` and `building_part`: `crates/overture/src/types.rs:69-113`, and the datasets
  `building.polygon` and `building_part.polygon` in `crates/settings/defaults/ingest.toml:51-84`. A profile layer
  reading them makes the ingest fetch them; only a column missing from `ingest.toml` needs a line there.
- `building_part` has no `class` or `subtype` column, like `bathymetry`, which is ingested today. Not yet tried.
- The `rome-region` store holds neither dataset, so a building layer means ingesting that store again. Path label
  ids change with it (`plans/tessera.md` "Labels").
- The ingest fetches byte ranges, never whole files (`crates/ingest/src/remote.rs:77-120`, `:372-440`,
  `plan.rs:204-219`, `source.rs:155-205`). For the bbox 11.8,41.4,13.4,42.4 it keeps 32 and 35 of 256 row groups
  of `building` parts 00198 and 00199, and 2 of 256 of `building_part`: 1,348,416 rows before the exact bbox test,
  144 to 176 MB on the wire plus 4.5 MB of footers.
- In those row groups `height` is missing on 36% of buildings, `num_floors` on 97%, `min_height` on 99.9%,
  `roof_shape` on 99.4% and `class` on about 90%. The tallest is 187 m. `has_parts` is always present.
- `main`'s old layer (`git show main:examples/green-menu.toml`, lines 433-452): `building.polygon`, zooms 14 and
  15, `area_m2` from 2 to 300,000, from zoom 14 when `area_m2 >= 400` and else 15.
- Buildings carry names and a class but no wikidata id.

**Trees**

- Overture's `land` has classes `tree` (points) and `tree_row` (lines). Inside Rome's bbox there are 68,294 trees
  and 3,951 tree rows, all in the land file the store was built from.
- The store holds none: `ingest.toml:135-139` keeps only peaks and the like in `land.point`, noting that trees
  are 99.7% of its rows, and `:145-152` keeps only cliffs, ridges and valleys in `land.line`.

**Mosaic today**

- The camera is `lon, lat, zoom, bearing` and looks straight down (`crates/mosaic/src/camera.rs:14-22`). `View`
  (`:56-77`) puts a perspective eye above the unit sphere; `project_point`, `unproject`, `pan`, `zoom_about`,
  `rotate_about`, `anchor`, `cover`, `sees` and `disc` (`:93-249`) all assume the view axis passes through the
  globe's centre. Pins (`pins.rs:443-571`) and labels (`labels/mod.rs:557`, `:586`, `:681`, `:983`, `:1232`) call
  them.
- The shader's `ground()` and `clip()` (`shader.wgsl:88-106`) write a constant clip z of 0. `Globals` is four
  `vec4` (`gpu.rs:25-31`).
- There is no depth buffer: every pipeline and the one pass have none (`gpu.rs:244`, `:325`, `:635`).
- One render pass with 4x MSAA. Order (`map.rs:347-460`): polar caps, the bare globe, each style layer (shape
  meshes, then lines level by level, edge then line), label icons, text, pins. Four pipelines: cap, tile, edge,
  line.
- A shape layer goes to the GPU as three buffers (`map.rs:597-635`, `gpu.rs:495-502`); its class indexes a
  256-entry palette uniform. Lines are instanced capsules with a 256-entry paints uniform of 12 KiB.
- The floor is `Limits::downlevel_webgl2_defaults()` (`lib.rs:50-60`): no storage buffers, 11 uniform buffers a
  stage, 16 KiB a uniform binding, 16 vertex attributes, 8 vertex buffers, 15 inter-stage variables, 4 bind groups.
- Gestures live in Rust (`crates/mosaic_sdk/src/input.rs`; two fingers at `:105-117`, native pinch and turn at
  `:195-207`). The SDK languages forward raw touches.
- The camera crosses the bindings as four numbers. A new field passes through `mosaic_sdk/src/lib.rs:35`,
  `:433-438`, `:501-503`, `motion.rs:80`, `:115`, `mosaic_web/src/lib.rs:18`, `:103-125`, `:291-300`,
  `mosaic_ios/include/mosaic.h:9`, `mosaic_ios/src/lib.rs:27`, `:619-631`, `:682-693`,
  `mosaic_android/src/lib.rs:499-546`, `sdk/kotlin` `Native.kt:37-39`, `MapView.kt:110`, `:182`, `:256`,
  `Values.kt:5`, `sdk/swift` `Values.swift:8-14`, `:65-69`, `MapView.swift:73`, `sdk/typescript/src/mosaic.ts:7`,
  `:168-182`, `:289`, `:522`, and `mosaic_cli/src/main.rs:41`, `:140`.
- Look files load by name through `Ask` (`text/fonts.rs:50-55`), `Map::asks` (`map.rs:172-179`) and the SDKs
  (`MapView.swift:386-420`, `MapView.kt:392`, `mosaic.ts:443`). A font arrives as raw bytes (`map.rs:143`), an icon
  as pixels the platform decoded (`map.rs:155`).
- The style's kinds are `Paint {Fill, Line, Label}` (`style.rs:121`, `:391-410`). The only light is the day and
  night number; there is no light direction.

**Tessera and the bake**

- A kind touches, in `crates/tessera/src`: `manifest.rs:7` (`VERSION`), `:16-20` (`Kind`), `tile.rs:83-105`,
  `codec.rs:44-50`, `:200-224`, `check.rs:28-36`, `seam.rs:27-41`, `lib.rs`. `Manifest` has no model names and no
  credits yet.
- In `crates/bake/src`: `lib.rs:281-283` (profile layer to kind), `task.rs:239-251`, `:312-330`,
  `seams.rs:494-617`. In `crates/profile/src`: `profile.rs:477-486` (a point dataset needs `labels = true`),
  `:569`, `builder.rs:106`, `:152`, and `bake/src/bind.rs:149-181`.
- Shapes are cut and triangulated in `crates/bake/src/unit.rs:395-556` with `kiln_geom::clip_close`
  (`geom/src/clip.rs:16`), `shape_triangles` (`geom/src/curve.rs:39`) and `triangulate` (`geom/src/tri.rs:49`).
- The cut does not say which edges are real and which the tile made. Rings carry no edge flags
  (`geom/src/types.rs:29-34`). `PartScratch.on` (`chain.rs:172-177`, `:331`) marks only stored edges lying on the
  tile border, for the seam check.

**Outside code**

- There is no model-file reader and no image crate in the workspace. `serde_json` is in the workspace already.
  The only decoders are `mosaic_cli/src/png.rs` and Deflate.

## Questions for MOY

None. Everything below is either settled above, decided in a north-star file, or this plan's design, and each
design choice says so. The build is not blocked on MOY until the sign-off.

## For the sign-off

After the build, the checks, the review, the follow-up and the pictures, MOY is asked whether step 5 may be written
into the north-star files as built:

- `plans/tessera.md`: version 4; "Volumes" and "Models" under "Field widths" as in "Tessera version 4" below; a
  model layer's class list is its model names; the volume seam rule.
- `plans/look.md`: "Volumes", "Models" and "Light" under "Exact entries" as in "Style entries" below; the look
  folder's `models/` and the glTF subset of "Model files"; raised layers draw after every ground layer; the shading
  rule of "Light and shadow".
- `plans/sdk.md`: `Camera` gains `tilt`; two fingers dragged up or down together tilt; on the web a turning drag
  (right button or a modifier key) also tilts; the most tilt allowed at each zoom.

## What exists at the end

- Kiln writes Tessera version 4 with two more kinds, volumes and models.
  - `rome-region` and `rome` hold a volume layer `buildings`: buildings and building parts, from zoom 14, with
    real outline edges raised into walls and no wall where a tile cut a building.
  - They hold a model layer `trees`: one row per Overture tree point, at zoom 15.
  - The world archive holds neither.
- The profile can place a model at a building from a hand-kept table and leave that building's volume out, with no
  new code ("Landmarks").
- Mosaic draws buildings and trees lit by one light, casting shadows on the ground and on each other, on WebGPU and
  WebGL2, on the iOS simulator and the two Android emulators.
- The camera tilts at every zoom, up to a limit that grows with zoom: none on the globe, 60 degrees at street zoom.
  Pins and labels stay upright overlays, never hidden by buildings.
- Model files load from the look's `models/` folder when first in view. `tools/look/tree.swift` makes the tree.
- `Camera` has `tilt` in Rust, Swift, Kotlin and TypeScript. `mosaic shot` takes `--tilt`. The viewer's hash, the
  iOS demo's `-camera` and the Android demo's `camera` extra take a fifth number, the tilt.

## Facts the design adds

Read on 28 November 2026 at `4dce0ef`, read-only. Registry paths are under `~/.cargo/registry/src/*/`.

**wgpu 30.0.2 on the WebGL2 floor**

- Limits (`wgpu-types-30.0.2/src/limits.rs:557-571`, `:644-667`, doc table `:579-640`): 2048-pixel 2D textures,
  16 KiB a uniform binding, 11 uniform buffers a stage, 16 sampled textures and 16 samplers a stage, 8 vertex
  buffers, 16 attributes, a vertex stride of at most 255, 15 inter-stage variables, 4 bind groups, no storage.
- Depth on GLES (`wgpu-hal-30.0.2/src/gles/adapter.rs:1146-1171`, `:1290-1293`): `Depth16Unorm`, `Depth24Plus` and
  `Depth32Float` are depth attachments, sampled, and multisampled at 4x (4x is the GLES 3.0 floor, `:1156-1160`).
  None is linearly filterable there.
- Comparison samplers are always on for GLES (`gles/adapter.rs:387-391`). wgpu does not check a comparison sampler's
  filter against the texture (`wgpu-core-30.0.2/src/device/resource.rs:3145-3168`).
- Metal filters `Depth32Float` only on macOS and `Depth16Unorm` on Apple3 and later (`metal/adapter.rs:300-319`,
  `:830-837`). So this plan samples shadows with a nearest comparison sampler and blends four taps itself, which
  needs no filtering anywhere.
- naga writes `textureSampleCompareLevel` on a plain `texture_depth_2d` as GLSL `textureLod` on `sampler2DShadow`,
  which GLSL ES 3.00 has; only array and cube depth textures need a workaround (`naga-30.0.2/src/back/glsl/
  writer.rs:2577-2593`). So the shadow map is one plain 2D depth texture.
- Not on GLES: base vertex (`gles/adapter.rs:402`), depth bias clamp (`limits.rs:1182`, never set for GLES),
  read-only depth attachments (`limits.rs:1128`). This plan uses none: every draw starts at vertex 0 and instance
  0, and ranges are buffer slices, as lines do (`crates/mosaic/src/gpu.rs:660-672`).
- Single-component `Uint8` and `Uint16` vertex formats exist (`gles/conv.rs:189`, `:201`) but are recent in
  browsers' WebGPU. This plan uses only two- and four-component formats.
- `TextureUsages::TRANSIENT_ATTACHMENT` is a core usage (`wgpu-types-30.0.2/src/texture.rs:191-200`). Metal 4 makes
  it memoryless (`metal/device.rs:561-564`), Vulkan lazily allocated (`vulkan/conv.rs:289-290`). On the web the bits
  go to the browser as they are (`wgpu-30.0.2/src/backend/webgpu.rs:2468`), and `AdapterInfo::
  transient_saves_memory` is `None` there (`wgpu-types-30.0.2/src/adapter.rs:212-214`). `Device::adapter_info`
  exists (`wgpu-30.0.2/src/api/device.rs:120`).

**Mosaic**

- The shader's frame is east, north and up at the view's centre, in Earth radii, with z the height above the
  tangent plane there: the clip `w` is `altitude - p.z` (`shader.wgsl:83-113`). The sphere's centre is at
  `(0, 0, -1)` in it.
- Fill triangles are front-facing as `Cw` with back faces culled (`gpu.rs:238-243`): clockwise on screen with north
  up, as Tessera winds them.
- Labels test the globe's outline with `disc()` (`labels/mod.rs:586`, `:630`, `:763-764`, `:851`, `:1131-1135`).
- `Ask` is in `text/fonts.rs:50-55`. Each SDK reads look files by name for events 6 and 7.
- `serde_json` is already in `mosaic`'s tree for every target, through `tessera` (`cargo tree -p mosaic` for the
  host, `wasm32-unknown-unknown`, `aarch64-apple-ios` and `aarch64-linux-android`). Adding it to
  `crates/mosaic/Cargo.toml` adds no package to `Cargo.lock`.

**Kiln**

- `keep_edges` (`bake/src/unit.rs:841-856`) records, per feature, every stored edge lying on the tile border with
  whether the feature's inside is in this tile (`edge_feat`). Only the seam check reads it today.
- A feature wholly inside the tile takes the common path (`unit.rs:767-779`, `:863-915`); the rest go through
  `tile_part` and `clip_close`.
- The expression language has no name for a feature's GERS id; the store keeps it (`store/src/format.rs:97-99`) and
  `GersId` prints as Overture's lowercase dashed form (`core/src/dataset.rs:326-338`). `building_part` carries its
  building's id as `building_id`, a string (`ingest.toml` `building_part.polygon`).
- An empty profile table compiles: its values type as null (`expr/src/compile.rs:261-300`).
- `land.toml` (the world) reads no `land.point`, so widening `land.point`'s ingest filter touches only
  `rome-region`.
- Tessera's golden-bytes test covers every kind (`tessera/src/codec.rs:517-579`).
- Sizes after step 4: `world.pmtiles` 20.8 MB, `rome-region.pmtiles` 92.0 MB, `rome.pmtiles` 12.5 MB.

## Data

| Store | Gains | Download | Proves |
| --- | --- | --- | --- |
| `rome-region` | `building.polygon`, `building_part.polygon`, and trees in `land.point` | Settled item 3: 0.15 to 0.18 GB | Buildings, parts, trees |
| `world-land` | Nothing | None | The globe is unchanged |

- `rome-region` is ingested again. Ingest code does not change, so the store version stays 7. Path label ids change,
  as `plans/tessera.md` "Labels" says.
- All three archives are baked again, since the format version changes.
- Estimates, to be measured: `rome-region.pmtiles` grows by 30 to 60 MB, `rome.pmtiles` by 10 to 20 MB, and
  `world.pmtiles` not at all.

## Where it runs

As in step 4.

- Code is edited on the Mac. The Mac runs only check, clippy, fmt, tests, the renderer, the SDK builds and the demos.
- Kiln work runs on `playbox` in `~/Projects/.worktrees/map-baker/step5`, built with `cargo +1.100.0`. One bake at a
  time. No sudo.
- Piece A1's agent copies the tree there, ingests `rome-region` once A0 and A1 compile, and bakes `rome.toml` to
  check its own work. No other piece's agent connects to the server.
- The main session runs the final three bakes once all code has stopped changing, and copies the archives to the
  Mac's `tools/viewer/tiles/`.

## Shared names

Fixed here so pieces can be built side by side. The sections below give the rest.

| Name | Is |
| --- | --- |
| `tessera::VERSION` = 4 | The format version |
| `tessera::Kind::Volumes`, `Kind::Models` | Manifest kinds `"volumes"` and `"models"` |
| `tessera::Layer::Volumes(VolumeLayer)`, `Layer::Models(ModelLayer)` | The fourth and fifth layer kinds |
| `tessera::VolumeCorner` | `#[repr(C)]`, `Pod`, 12 bytes: `{ at: [u16; 2], base: u16, top: u16, class: u16, wall: u16 }` |
| `tessera::VolumeLayer` | `{ layer: u16, corners: Vec<VolumeCorner>, indices: Vec<u32> }` |
| `tessera::ModelRow` | `#[repr(C)]`, `Pod`, 8 bytes: `{ at: [u16; 2], turn: u16, model: u8, size: u8 }` |
| `tessera::ModelLayer` | `{ layer: u16, rows: Vec<ModelRow> }` |
| `tessera::HEIGHT_STEP_M` = 0.1, `tessera::SIZE_ONE` = 64 | A height step in metres; the `size` of a model drawn as it is |
| `tessera::Error::Volume { layer, corner, fault: VolumeFault }` | A bad volume tile |
| `tessera::Error::Model { layer, row, fault: ModelFault }` | A bad model tile |
| `tessera::SeamError::Volume { layer, class, at }` | Neighbouring roofs disagree on an edge |
| Profile layer keys | `volumes = true` with `top`, `base` (Float, metres); `models = true` with `turn` (Float, degrees), `size` (Float) |
| Profile expression name | `id`: Str, the feature's GERS id, lowercase with dashes |
| Bake outputs | `class`, and `top` and `base`, or `turn` and `size` |
| `[tables.landmark]` | In `examples/green-menu.toml`, empty: building id to model name |
| `mosaic::Camera` | `{ lon, lat, zoom, bearing, tilt }`; `tilt` in degrees from straight down |
| `mosaic::max_tilt(zoom: f64) -> f64`, `mosaic::MAX_TILT` = 60.0 | The most tilt at a zoom |
| `View::cover(&self) -> Vec<TileKey>` | The tiles of the view, of mixed zooms; replaces `tile_zoom` and `cover(z)` |
| `View::on_globe(&self, r: [f64; 4]) -> bool` | All four corners of a screen box land on the globe; replaces `disc` |
| `View::tilt_by(&self, by: f64) -> Camera` | The camera tilted by `by` degrees about the view's centre |
| `View::distance(&self, key: TileKey) -> f64` | Eye to the tile's middle, in Earth radii |
| `View::eye_distance(&self) -> f64` | Eye to the view's centre, in Earth radii (`D`) |
| `View::footprint(&self, reach: f64) -> [[f64; 3]; 4]` | The four screen corners on the ground, in the centre's east, north, up frame, each at most `reach` from the centre |
| `gpu::Globals` | Nine `vec4`, 144 bytes, in the order of "The frame uniform" |
| `mosaic::Ask::Model(String)` | A model file the map wants, by its name in the style (`"tree.glb"`) |
| `Map::set_model(&mut self, name: &str, bytes: Option<&[u8]>)` | Its bytes, copied; `None`: could not be read |
| `mosaic::Report::Model(String)` | A missing model file, or one outside the read subset, by name |
| `Map::raised(&self) -> Raised` | `pub struct Raised { pub tiles: usize, pub triangles: u64, pub models: u64 }`, the last frame's |
| `crates/mosaic/src/model.rs` | Piece M: `read(bytes: &[u8], srgb: bool) -> Result<ModelData, ModelError>` |
| `model::ModelVertex` | `#[repr(C)]`, `Pod`, 20 bytes: `{ position: [f32; 3], normal: [i8; 4], colour: [u8; 4] }` |
| `model::ModelData` | `{ vertices: Vec<ModelVertex>, indices: Vec<u16> }` |
| `model::MAX_VERTICES` = 65,535 | |
| `crates/mosaic/src/light.rs` | Piece A3: the light and the shadow map's box |
| Style | `[light]`; `[layer.volume]`; `[layer.model]` ("Style entries") |
| `style::Paint::Volume(Vec<VolumeLook>)`, `Paint::Model(Vec<ModelLook>)` | `VolumeLook { roof: Stops<usize>, wall: Stops<usize> }`, `ModelLook { file: String, tint: Stops<usize> }` |
| `style::Style::light: LightLook` | `{ azimuth: Stops<f32>, elevation: Stops<f32>, shadow: Stops<f32> }` |
| `StyleError::Raised(String)`, `StyleError::ModelFile { at, name }`, `StyleError::NoLight` | A ground layer after a raised one; a file that is not `<name>.glb`; no `[light]` |
| Event kind | `9` model wanted. The SDKs answer it from `models/<name>` and never hand it to the app |
| `Event::into_parts` | Returns `(u32, String, String, [f64; 5])`: the fifth number is the tilt (0 for other kinds) |
| C | `MosaicCamera` gains `double tilt` last; `MOSAIC_MODEL_WANTED = 9`; `mosaic_set_model` |
| JNI | `setCamera` and `flyTo` gain `tilt: Double` last; `camera` returns 5 numbers; `nextEvent`'s `numbers` holds 5; `setModel` |
| wasm | `setCamera` and `flyTo` gain `tilt`; `camera()` returns 5 numbers; events gain `tilt`; `setModel` |
| SDK values | Swift `var tilt: Double = 0`; Kotlin `val tilt: Double = 0.0`; TypeScript `tilt?: number` (read back always set) |
| `mosaic shot` | `--tilt <degrees>`, default 0 |
| Viewer hash, iOS `-camera`, Android `camera` extra | `lon,lat,zoom,bearing[,tilt]` |
| Look folder | `models/<name>.glb`, as the style names it |
| `.gitignore` | Gains `/examples/look/models/` |
| `tools/look/tree.swift` | Writes `examples/look/models/tree.glb` |
| Input constants | `TILT_SLOP` = 8 points, `TILT_RATE` = 0.3 degrees a point |
| Camera constants | `MAX_COVER` = 128 tiles, `LOD_SLACK` = 1.0, `RAISED_M` = 1000.0 metres, `NEAR` = 1/64 of `D` |
| Drawing constants | `SHADOW_SIDE` = 2048, `REACH` = 2 `D`, `RAISED_BUDGET` = 2,000,000 triangles |

## Tessera version 4

Proposed for the sign-off. Every number is little-endian. Both arrays of a kind go to the GPU as they are.

### Volumes

| Field | Width |
| --- | --- |
| Layer head | Manifest index `u16`, corner count `u32`, triangle count `u32` |
| Corner | 12 bytes: x `u16`, y `u16`, base `u16`, top `u16`, class `u16`, wall `u16` |
| Triangles | Three `u32` per triangle, indices into the corners |

- **Corners.** Volume by volume; in each, polygon by polygon and ring by ring, outer ring first: the ring's corners
  in order, then its first corner again.
- **Position.** On the tile grid, 0 to 8192 inclusive, as shapes.
- **Heights.** `base` and `top` are where the volume starts and ends above the ground, in steps of `HEIGHT_STEP_M`
  (10 cm, up to 6,553.5 m). They are the same at every corner of one volume, and `base < top`.
- **Class.** An index into the layer's class list. It is a `u16`, not a `u8`: WebGPU wants a vertex stride that is a
  multiple of 4, and nothing in a tile is reserved, so class and wall share the last four bytes.
- **Wall.** 1 when the edge from this corner to the next is a real outline edge, which the GPU raises into a wall;
  else 0. A ring's repeated first corner has 0. An edge a tile cut made is 0.
- **Turn.** Each ring runs so the volume's inside lies right of each edge on the tile grid, y down: outer rings turn
  as triangles do, holes the other way. So a wall's outward face is known from its corner order.
- **Triangles.** The roof, as shapes: `(p1 - p0) x (p2 - p0) > 0`, none flat. They index any corner of their
  volume with that position.
- Each array is stored as wrapping differences per field from the previous one.

### Models

| Field | Width |
| --- | --- |
| Layer head | Manifest index `u16`, row count `u32` |
| Row | 8 bytes: x `u16`, y `u16`, turn `u16`, model `u8`, size `u8` |

- **Position.** The anchor, in the tile: `0 <= x, y < 8192`. A row belongs to the one tile that holds its anchor.
- **Turn.** Clockwise from north, in 1/65,536 of a turn.
- **Model.** An index into the layer's class list, which is the list of model names. So "the manifest's list of
  model names" (`plans/tessera.md` "Models") is per model layer, at most 256.
- **Size.** The model's scale in 1/64 steps: `SIZE_ONE` (64) draws it as made, 1 to 255 (1/64 to 3.98).
- **Order.** By model, then y, then x, so each model's rows are one slice.
- Each field is stored as a wrapping difference from the previous row's.

### Checks

`check_tile` gains, naming the corner or row:

- `VolumeFault`: `Index` (a triangle index out of range), `OffTile` (x or y above 8192), `Class`, `Height`
  (`base >= top`), `Wall` (not 0 or 1), `Last` (a wall on the last corner), `WallEdge` (a wall's next corner is at the
  same place, or has another class, base or top), `Flat` (a triangle flat or wound the other way), `Mixed` (a
  triangle's corners differ in class, base or top), `Outward` (a wall is not a directed edge, by position, of a
  roof triangle with its class and heights: its outward side is wrong).
- `ModelFault`: `OffTile`, `Model`, `Size` (0), `Order`.
- **Seams.** On every shared edge, both tiles' roofs cover the same stretches of the edge, per class, base and top,
  with overlapping roofs joined. A stored outline lying exactly on the edge is compared only on the side it faces,
  as for shapes. Corners: nothing, as for shapes. Models: nothing, since anchors are half-open.
- Labels, lines and shapes are unchanged. The existing golden-bytes test changes only its version literal.

## Volumes and models in Kiln

Piece A1's.

### The profile

- **`volumes = true`** makes a volume layer. It reads polygon datasets.
  - `class` and `classes` as for shapes; at most 256 classes.
  - `top` and `base` are required Float expressions in metres. Kiln rounds them to `HEIGHT_STEP_M`, clamps to 0 to
    6,553.5 and counts the clamped. A volume whose `base >= top` after rounding is dropped and counted.
  - `merge` is refused: every volume keeps its own heights.
- **`models = true`** makes a model layer. It reads point datasets, native or `<type>.polygon.label`.
  - `class` names the model; `classes` lists the model names.
  - `turn` is a required Float in degrees clockwise from north; `size` a required Float, 1.0 as the model is made.
    Kiln rounds `size` to 1/64 and clamps it to 1/64 to 255/64, counting the clamped.
- A point dataset needs `labels = true` or `models = true` (`profile.rs:477-486` today names only labels).
- **`id`** is a new expression name: the feature's GERS id as text, lowercase with dashes, as Overture writes it. It
  is what `building_id` holds, so a table keyed by building id matches both.
- `rank`, `label_grid`, `spacing_px`, `path`, `views` and the label keys are refused on volume and model layers.

### Buildings

Added to `examples/green-menu.toml`, after `transport` and `borders`. The heights are this plan's starting values:
3 m a floor and 9 m when Overture gives neither height nor floors.

```toml
# Building id to the model that replaces it; a building listed here is left out of `buildings`.
[tables.landmark]

# Buildings and building parts, raised. A building with parts is drawn as its parts. Heights are Overture's,
# else 3 m a floor, else 9 m.
[[layer]]
name = "buildings"
from = ["building.polygon", "building_part.polygon"]
min_zoom = 14
max_zoom = 15
tolerance_px = "zoom >= 15 ? 0.0625 : 0.1"
min_size_px = "zoom >= 15 ? 0.25 : 1.0"
volumes = true
where = "!(is_underground ?? false) && !(has_parts ?? false) && !has(landmark[building_id ?? id])"
feature_min_zoom = "area_m2 >= 400.0 ? 14 : 15"
class = "subtype == 'religious' ? 'religious' : 'building'"
classes = ["building", "religious"]
top = "height ?? num_floors * 3.0 ?? 9.0"
base = "min_height ?? min_floor * 3.0 ?? 0.0"
```

- **Parts.** A building with `has_parts` is left out and its parts are drawn, each a volume with its own base and
  top, as OpenStreetMap's 3D buildings are meant to be read. A tower on a podium is two parts, so two volumes, and
  nothing is drawn twice. A part reads `has_parts` as null, so it is never left out by it.
- A part has no subtype, so it is `building`. If the expression engine needs `(subtype ?? '') == 'religious'` for
  that, A1 writes it so.
- The zooms follow `main`'s old layer: large buildings from 14, all at 15, deeper zooms magnified.

### Trees

```toml
# Overture's trees, one model each, the same size and facing.
[[layer]]
name = "trees"
from = "land.point"
min_zoom = 15
max_zoom = 15
tolerance_px = 0.1
min_size_px = 1.0
models = true
where = "class == 'tree'"
class = "'tree'"
classes = ["tree"]
turn = "0.0"
size = "1.0"
```

- `ingest.toml`'s `land.point` filter gains `'tree'`, and its note changes to say trees are kept for the model
  layer. The world's profile reads no `land.point`, so only `rome-region` grows.
- Tree rows (`land.line`, 3,951 in Rome) are not built: placing models along lines is a new path through Kiln, not
  something nearly free.
- Every tree is the same size and faces north. The expression language has no hash to vary them, and adding one
  is not needed to prove the kind.

### Landmarks

No landmark is made. What the profile can already do after this step:

- (b) Leave a building out: `buildings` reads `[tables.landmark]` against `building_id ?? id`, so listing a building's
  id drops the building and all its parts.
- (a) Place a model at it: a model layer reading `building.polygon.label` (its rows stand at the building's label
  point) with `where = "has(landmark[id])"`, `class = "landmark[id]"`, and the model names in `classes`.
- Both are profile and look config. The label points of buildings are not ingested now, since no layer reads them.

### The cut: real edges and cut edges

The cut does not mark edges today ("Facts"). One rule decides, after the roof is clipped, repaired and snapped to
the tile grid, on every path (common, general, repaired):

- An edge not lying along the tile's border is a real outline edge: a wall.
- An edge lying along the border (both ends on one border line, x or y at 0 or 8192) is a tile cut, except where
  `keep_edges` recorded a stored edge of this feature on that border line with its inside in this tile, covering
  the edge's span. There it is a real wall: a building whose wall lies exactly on a tile edge keeps it, in the one
  tile it belongs to.
- So `keep_edges` runs for volume layers on every path that can leave edges on the border, and its records are
  matched per feature. A feature on the common path has no border edges.

### Writing the layer

- Features in ascending feature id, so the same input gives the same bytes.
- Rings are turned to the "Turn" rule, then written as "Corners" says, with `wall` from the rule above.
- The roof is `shape_triangles` per feature, as shapes do, with no merge; each triangle corner maps to the first
  corner of its volume at that position. A triangle corner at no ring corner (a repair can add one) is appended to
  its volume with `wall` 0.
- Model rows come from the point unit (`points.rs`), with half-open ownership as label points, and are sorted by
  model, y, x.
- `packed_len`: volumes `10 + 12 * corners + 12 * triangles`; models `6 + 8 * rows`.

### Checks and report

- `check_tile` on every tile, as today. The volume seam check runs with `check_seams`, through `seams.rs` as for
  shapes, with excused border edges as shapes have them.
- The bake report, per volume layer and zoom: volumes, corners, walls, triangles, dropped flat, heights clamped,
  bytes. Per model layer and zoom: rows, sizes clamped, bytes. `kiln explain` shows both kinds.

## The camera with tilt

Piece A2's, in `camera.rs`, with the callers named below.

### The most tilt

`max_tilt(zoom)` is linear between these points and held beyond them. It is this plan's choice.

| Zoom | 4 and below | 10 | 16 and above |
| --- | --- | --- | --- |
| Most tilt | 0 | 40 | 60 |

- None on the globe. 13 degrees at zoom 6, 50 at 13, 57 at 15.
- `Camera::normalised` clamps `tilt` to 0 to `max_tilt(zoom)`. Zooming out lowers the tilt as it must; zooming in
  never raises it.
- With this curve the horizon stays off a 16:9 screen from zoom 5 up (the top corner's ray is at most 80 degrees
  from straight down, and the horizon at least 82 degrees away at zoom 10 and up). Where it does show, at zoom 4 to
  5 on wide screens, the screen above it is space, as today.

### The view

The camera orbits its centre: `lon` and `lat` stay the ground point at the middle of the screen, and the eye stays
at the distance `D` it has today (`focal / (scale * points_per_radian(zoom))`). So zoom keeps its meaning.

- `ahead` is the ground direction to the top of the screen, `east * sin(bearing) + north * cos(bearing)`; `right` as
  today.
- `eye = target + (target * cos(tilt) - ahead * sin(tilt)) * D`; `forward = ahead * sin(tilt) - target *
  cos(tilt)`; `up = ahead * cos(tilt) + target * sin(tilt)`. At tilt 0 this is today's view.
- `near = D / 64`.
- **`project_point(p)`:** none when `p . eye < 1` (beyond the horizon) or when `(p - eye) . forward < near`; else
  `x = w / 2 + focal * (p - eye) . right / depth`, `y = h / 2 - focal * (p - eye) . up / depth`.
- **`unproject(at)`:** the ray from `eye` along `normalise(right * (x - w / 2) + up * (h / 2 - y) + forward *
  focal)`. With `b = eye . d` and `c = |eye|^2 - 1`: none when `b >= 0` or `b^2 < c`; else the hit is at
  `c / (-b + sqrt(b^2 - c))`. Taps, pans, zooms and turns go through it as today.
- **`tilt_by(by)`:** the camera with `tilt + by`, normalised; the centre stays put.
- **`on_globe(r)`:** all four corners of `r` unproject. Labels use it where they used `disc` (`labels/mod.rs:586`,
  `:630`, `:763-764`, `:851`, `:1131`). `disc` goes.
- **`footprint(reach)`:** each screen corner's ground point in the centre's east, north, up frame. A corner that
  misses the globe, or lands more than `reach` from the centre, is taken `reach` from the centre along the ground
  direction it looks.

### Tiles under tilt

`cover()` picks each tile's zoom by its distance from the eye, so far ground takes coarser tiles.

- `zc = zoom + log2(cos(lat))`, today's tile zoom before its floor.
- A visible tile at zoom z is split while `z < floor(zc - max(0, log2(d / D) - LOD_SLACK))`, with `d` the distance
  from the eye to the tile's nearest point (its middle's distance less its radius, at least `D`), capped at
  `MAX_TILE_ZOOM`.
- `LOD_SLACK` = 1.0 keeps today's cover wherever the view looks straight down: there `d / D` stays under 2 on
  screen at zoom 4 and up (1.3 at a 21:9 corner, 1.7 at the globe's edge at zoom 4).
- At 60 degrees the far corners are about 2.9 `D` away, so the far tiles are at most one zoom coarser. Buildings
  start at 14, so they reach the far edge from camera zoom 15 in Rome.
- **Visible.** `sees` is today's test with `eye`, `forward`, `right` and `up`: the cap seen from the eye
  (`acos(1 / |eye|)`), then the four side planes. Every tile's radius grows by `RAISED_M` (1 km) of height, so a
  tall building whose foot is just off the bottom of a tilted screen is still drawn.
- **The cap.** At most `MAX_COVER` = 128 tiles. Over it, the cover is made again with the slack 1 higher, at most
  three times. Estimates: 12 to 20 tiles straight down on the 1440 by 900 viewer at zoom 16, 30 to 45 at 60
  degrees; under 12 on a phone straight down. `HELD` (768) is unchanged.
- `Map::plan` (piece A2) takes each cover tile at its own zoom: a layer whose range starts above the tile's zoom
  has nothing there, and the layer's tile is the cover tile's ancestor at `min(z, max_zoom)`.

### The frame uniform

`gpu::Globals` grows from four `vec4` to nine, 144 bytes, visible to vertex and fragment stages. A2 writes the
struct, the WGSL struct in `shader.wgsl` and `text/text.wgsl`, and the first five rows in `View::globals`; A3 fills
the last four in `map.rs`.

| Row | Holds |
| --- | --- |
| `centre` | World x and y of the centre, 0, 0, as today |
| `frame` | Mercator m, tanh m, sech m, and `D` (today's altitude) |
| `screen` | cos and sin of the bearing, `2 focal / w`, `2 focal / h`, as today |
| `pixels` | `w / 2`, `h / 2`, along steps a device pixel, 0, as today |
| `tilt` | cos and sin of the tilt, `near`, and `1 / 6378137` (a metre in Earth radii) |
| `sun` | Toward the light in east, north, up; the shadow strength (0 when nothing casts) |
| `shadow_x`, `shadow_y`, `shadow_z` | The shadow map's u, v and depth: `dot(row.xyz, p) + row.w`, for `p` in the centre's frame |

### The shader's projection

A2 changes `clip()` and `segment()` in `shader.wgsl`; nothing else there.

- `clip(p)`: `x = p.x cos b - p.y sin b`, `a = p.x sin b + p.y cos b` (toward the top of the screen),
  `up = a cos t + p.z sin t`, `depth = D + a sin t - p.z cos t`. The result is
  `(x * screen.z, up * screen.w, near, depth)`: reversed depth with no far plane, so depth needs nothing else.
- A point behind the near plane is clipped by the GPU, which triangles need since tilted tiles reach behind the eye.
- `segment()` widens lines on screen, so it clips itself: an end nearer than `near` moves along the segment to
  `near * 1.01`; a segment with both ends nearer is not drawn. Its horizon test becomes the tilted one: visible when
  `(q.x, q.y, q.z + 1) . (0, -D sin t, D cos t + 1) >= 1`, `q` being `p` turned by the bearing. At tilt 0 that is
  today's test.

### Pins and labels

- Both stay overlays, drawn last, upright, at their size in points. A building never hides one.
- Pins project through `project_point`, so they follow the tilted ground with no change in `pins.rs`.
- Labels keep screen-space collision. Path labels project every path point, so they follow their line as it
  narrows into the distance. `on_globe` replaces `on_disc`. The tilt joins zoom and bearing in what starts a
  placement pass.
- Far tiles are coarser, so they offer fewer labels, as they should.

### Gestures

In `crates/mosaic_sdk/src/input.rs` (piece A4):

- **Two fingers.** When the second finger lands, both start points are kept, and the pair is undecided.
  - Undecided, the map does not move until one finger has gone `TILT_SLOP` (8 points).
  - It is a tilt when both fingers have moved at least 4 points up, or both down, each at least twice as much
    vertically as sideways. Else it is today's pan, pinch and turn, starting with the movement so far.
  - Tilting, each finger's move tilts by `-dy / scale * TILT_RATE / 2` degrees: up tilts more, as Apple's map does.
    About 200 points take the camera from 0 to 60.
  - The decision holds until fewer than two fingers are down.
- **One pointer, turning** (the web's right button or a modifier key): it turns as today and also tilts by
  `-dy / scale * TILT_RATE`. Straight up from the centre is a pure tilt, sideways above it a pure turn. This is
  how the viewer on the Mac tilts.
- Native pinch and turn (`input.rs:195-207`) are unchanged.
- `flyTo` moves the tilt linearly with the same easing as the bearing (`motion.rs:115`). A bubble tap keeps the
  tilt.

## Drawing raised layers

Piece A3's, in `gpu.rs`, `shader.wgsl`, `map.rs`, `look.rs`, `light.rs` and `text/gpu.rs`. "Raised" means volume
and model layers; "ground" means fill and line layers.

### Depth

- One `Depth32Float` attachment with 4 samples, the drawable's size, cleared to 0 and discarded, made beside the
  multisampled colour target (`gpu.rs:570-586`). Reversed depth: greater is nearer.
- Both multisampled attachments add `TRANSIENT_ATTACHMENT` when `device.adapter_info().transient_saves_memory ==
  Some(true)`, never on the web, where browsers may not know the bit.
- Precision: on GLES, where wgpu remaps depth to -1 to 1, the step at 3 `D` is about `6e-8 * 9 D^2 / near` = 3.5e-5
  `D`: 3 cm at zoom 17. Elsewhere it is finer.
- Every pipeline in the pass gets a depth state. Ground, the globe, caps, the ground shade, icons, text and pins:
  compare `Always`, no writes. Roofs, walls and models: compare `Greater`, writes on.

### Order in a frame

1. **The shadow pass**, its own render pass, only when a raised tile draws and the shadow strength is above 0:
   roofs, walls and models into the shadow map.
2. **The main pass**, as today: polar caps, the bare globe, then the ground layers in style order.
3. **The ground shade:** the bare tiles' grids again (`plan.bare`, today's `grids`), darkening where shadow falls.
   Only after a shadow pass.
4. **Raised layers** in style order. Depth sorts them, so their order among themselves does not show.
5. Label icons, text and pins, as today.

The style must put every raised layer after every ground layer ("Style entries"), so a road is never drawn over a
building. Physical order is the data's, as `plans/look.md` rule 6 allows.

### Volumes on the GPU

- A volume tile is two draws from one corner buffer, as Tessera holds it.
- **Roofs:** indexed triangles. Each corner is raised by `top`, along the ground's normal there: `p + n * h`, with
  `n = (p.x, p.y, p.z + 1)` and `h = top * 0.1 * tilt.w`.
- **Walls:** instanced, one instance per corner but the last. Two vertex buffers read the same corners at offsets
  0 and 12 bytes, as lines read points (`gpu.rs:660-672`). A template of six vertices, `(end, high)` = `(0,0)`,
  `(1,0)`, `(1,1)`, `(0,0)`, `(1,1)`, `(0,1)`, puts corner a or b at `base` or `top`. An instance whose `wall` is 0
  is moved off screen, as lines move a joining segment.
- With the inside right of a to b, that template is clockwise on screen seen from outside. So walls use the fills'
  `Cw` front face with back faces culled: only outward faces draw, and two buildings sharing a wall never fight.
- The wall's normal is `normalise(cross(pb - pa, n))`, outward. A roof's is `n`.
- Vertex attributes. Roofs: `at` `Uint16x2` at 0, heights `Uint16x2` at 4, class and wall `Uint16x2` at 8. Walls:
  the template `Float32x2`, then those three for corner a and the first two for b: 6 attributes, 3 buffers.
- Colours: a `Tints` uniform of 256 roof colours and 256 wall colours, 8 KiB, per class, blended by day and night.
  A hidden class is drawn off screen, as fills do.

### Models on the GPU

- A model is a vertex buffer of `ModelVertex` and a `u16` index buffer, made once when its file arrives.
- A model tile is one draw per model in it: the model's triangles, instanced over that model's slice of rows. The
  rows go to the GPU as they are: `at` `Uint16x2` at 0, and `turn` with `model | size << 8` as `Uint16x2` at 4.
  Mesh attributes: `position` `Float32x3` at 0, `normal` `Snorm8x4` at 12, `colour` `Unorm8x4` at 16. Five
  attributes, two buffers.
- Placement: the anchor's ground point `p0`. A model point `(X, Y, Z)` in metres is east `X`, north `-Z`, up `Y`,
  turned clockwise by `turn`, scaled by `size / 64` and `tilt.w`, then `p0 + east * e + north * n + n0 * u`, with
  the view's east and north and `n0` the normal at `p0`. Normals turn the same way.
- Colour: the vertex colour times the model's tint, from a 256-entry tint table indexed by `model`, as fills use
  their palette.
- A model that has not arrived, or could not be read, draws nothing; the rest of the tile draws.

### Light and shadow

- **The light** comes from the style's `azimuth` and `elevation`: `sun = (sin az cos el, cos az cos el, sin el)` in
  the centre's east, north, up frame. It is fixed to the map's north, not to the camera.
- **Shading.** A raised face of colour `c`, normal `n`, light `l = clamp(dot(n, sun) / sun.z, 0, 1)` and shadow
  visibility `v` from 0 to 1 draws `c * (1 - s * (1 - l * v))`, `s` being the style's `shadow`.
  - A roof in sun shows its style colour exactly; in shade, `c * (1 - s)`.
  - A wall facing the sun at elevations of 45 degrees and lower shows its colour; one facing away, `c * (1 - s)`.
  - The ground in shadow darkens by the same `1 - s`: the ground shade draws black with alpha `s * (1 - v)`.
  - Night needs nothing more: every colour, roof and wall included, already blends by the light number.
  - `l` is worked out per vertex, since faces are flat; `v` per fragment.
- **The shadow map.** One `Depth16Unorm` texture of `SHADOW_SIDE` (2048) square, 8 MiB, made once.
  - Its box: light-space axes `w = sun`, `u = normalise(cross(up, sun))` (east when the sun is straight up), `v =
    cross(w, u)`. The box spans, along `u` and `v`, the view's `footprint(REACH)` with `REACH = 2 D`, and along `w`
    from the lowest footprint point to the highest plus `RAISED_M * sin(el)`, so casters standing off screen still
    cast into it.
  - Each side's length rounds up to a quarter of an octave in metres and its origin snaps to whole texels, so
    panning does not make shadows shimmer.
  - Precision: depth spans `RAISED_M * sin(el)` plus the footprint; the rise is under 1 km, at most 1.5 cm a step,
    and 1.1 cm at 45 degrees.
  - The shadow pass draws roofs, walls and models with a light-space vertex stage and no fragment stage, no culling,
    and depth bias constant 2, slope 2.0, clamp 0 (GLES has no clamp).
  - Receivers offset their point by 1.5 texels along their normal before the light transform, against acne.
- **Sampling.** `texture_depth_2d` and a `sampler_comparison` with `LessEqual`, nearest, clamped to the edge, in bind
  group 2. Four `textureSampleCompareLevel` taps at the four texels around the point, blended by its place between
  them: the same as hardware filtering, needing none. Outside the box `v` is 1, and over the box's outer tenth it
  fades to 1.
- **Bindings.** Group 0: globals and the draw uniform, now visible to vertex and fragment. Group 1: the palette
  (models), `Tints` at binding 5 (volumes), nothing for the ground shade. Group 2: shadow map and sampler. Fragment
  stage: 3 uniform buffers, 1 texture, 1 sampler, against 11, 16 and 16.
- **Inter-stage:** raised fragments get the colour and `(u, v, depth, l)`: 2 of 15.

### The frame budget

Counted, not timed, as step 4's text budget is:

- **Raised triangles: at most `RAISED_BUDGET` = 2,000,000 a frame** in the main pass, and the same set again in
  the shadow pass. The number is the main session's: a tilted view of Rome's centre is estimated at 1.2 million
  (45 tiles of about 1,200 buildings, 22 triangles each), and a far building that vanishes is seen at once. A tile counts its roof triangles, 2 per wall, and each model's triangles times its rows there.
  Raised tiles are taken nearest the eye first (`View::distance`). The first tile that would pass the budget, and
  every farther one, draw no raised layer this frame.
- **Memory:** the shadow map 8 MiB; the depth target 16 bytes a pixel (48 MB on a 1179 by 2556 phone, none where
  transient); model meshes as loaded, about 2 KB for the tree.
- **Fill:** the ground shade covers the screen once, at 4 depth compares a pixel. Each raised fragment costs 4 more.
  The shadow map is at most 4.2 M depth texels a frame.
- **Draws:** each raised tile adds 2 draws (roofs, walls) plus 1 per model in it, in each of the two passes.
- `Map::raised` reports the last frame's tiles, triangles and model rows drawn. `mosaic shot` prints them.

### Look files

- `Map::asks` gains `Ask::Model(name)`: a model whose rows are in a drawn tile, whose class is shown and whose file
  is not held. Each file is asked once.
- `set_model(name, Some(bytes))` reads it with `model::read` and keeps it on the GPU. `None`, or a refused file,
  is reported once as `Report::Model` naming it, and its rows stay undrawn.
- `set_style` forgets models, as it forgets fonts and icons, since the look may be another folder.

## Model files

Piece M's, in `crates/mosaic/src/model.rs` and `tools/look/tree.swift`.

### What is read

Binary glTF 2.0 (`.glb`), because that is what an artist's tool exports. The JSON chunk is read with `serde_json`,
which adds no package. Exactly this subset; anything else is refused, naming it:

- **Container.** A 12-byte header (`glTF`, version 2, the file's length), a JSON chunk, then a BIN chunk. Any other
  chunk is refused.
- **Asset.** `asset.version` is `"2.0"`. A non-empty `extensionsRequired` is refused, naming its first entry.
- **Buffers.** Exactly one, the BIN chunk, with no `uri`.
- **Nodes.** Exactly one node, with a `mesh`, and no `children`, `skin`, `camera` or `weights`. Its `matrix`, or its
  `translation`, `rotation` and `scale`, are applied.
- **Mesh.** Exactly one, with one or more primitives and no `weights`.
- **Primitives.** `mode` 4 (triangles) or absent. `POSITION` and `NORMAL` as `VEC3` floats are required. `indices`
  are required, `UNSIGNED_BYTE`, `UNSIGNED_SHORT` or `UNSIGNED_INT`. `TEXCOORD_n` is ignored, since it means nothing
  without a texture and every export carries it. Any other attribute (`COLOR_n`, `TANGENT`, `JOINTS_n`,
  `WEIGHTS_n`, custom) and `targets` are refused.
- **Accessors.** No `sparse`. Offsets, strides and counts are checked against the buffer.
- **Materials.** Optional per primitive; `pbrMetallicRoughness.baseColorFactor`, white when absent. Any texture is
  refused ("textures are not read"); so is an `alphaMode` other than `OPAQUE`. Other factors are ignored.
- **Elsewhere.** Non-empty `animations`, `skins`, `cameras`, `textures`, `images` or `samplers` are refused.
- **Size.** At most `MAX_VERTICES` (65,535) vertices after joining the primitives, and at least one triangle.

### What it gives

- `ModelData`: every primitive joined into one vertex list and one `u16` index list, so a model is one draw.
- `position` in metres in glTF's axes (+Y up, +Z front); the GPU maps them ("Models on the GPU").
- `normal` transformed by the node's inverse transpose, normalised, as `Snorm8x4` with w 0.
- `colour` is the primitive's base colour factor. glTF factors are linear, so with `srgb` (the target stores linear
  values) they are kept, and without it they are encoded to sRGB, as `Gpu::colour` treats style colours. Alpha 255.
- `ModelError` names the refusal: "model tree.glb: textures are not read".

### The tree

`tools/look/tree.swift` writes `examples/look/models/tree.glb`, as `make.swift` makes icons: our own code, no
library, run with `swift tools/look/tree.swift`.

- One node, one mesh, two primitives, flat normals, `u16` indices.
- Trunk: a hexagonal prism of radius 0.3 m from 0 to 2.5 m, base colour `(0.20, 0.12, 0.06)`.
- Crown: an icosahedron of radius 2.6 m centred 5.0 m up, base colour `(0.10, 0.30, 0.08)`.
- 32 triangles. About 7.6 m tall.

## Style entries

Proposed for the sign-off, in the form of `plans/look.md` "The file". Colours are names from the colour sets, and
every number may be zoom stops.

```toml
[light]                              # the one light, from the map's north; for relief too at step 6
azimuth = 315.0                      # degrees clockwise from north that the light comes from, 0 to below 360
elevation = 50.0                     # degrees above the horizon, 10 to 90
shadow = 0.35                        # 0 to 1: how much a face out of the light darkens

[[layer]]
name = "buildings"
[layer.volume]
building = { roof = "building_roof", wall = "building_wall" }
religious = { roof = "religious_roof", wall = "religious_wall" }

[[layer]]
name = "trees"
[layer.model]
tree = { file = "tree.glb", tint = "tree" }      # a file in models/; the tint multiplies its colours
```

- `[light]` is required in every style, with all three entries. Its ranges are checked, naming the entry.
- `[layer.volume]`: one entry per class, `"hidden"` or `{ roof, wall }`, both required.
- `[layer.model]`: one entry per model name, `"hidden"` or `{ file, tint }`, both required. `file` is a file name
  ending in `.glb`, with no folder, and does not change with zoom. A missing or refused file is reported by name
  when first needed.
- A layer has exactly one of `[layer.fill]`, `[layer.line]`, `[layer.label]`, `[layer.volume]` and
  `[layer.model]`. The kind must match the tileset's, as today.
- **Raised after ground.** A fill or line layer after a volume or model layer is refused, naming it
  (`StyleError::Raised`). Label layers may sit anywhere; they are overlays.
- `examples/look/style.toml` gains `[light]`, both layers after `borders`, and these colours:

| Name | Day | Night |
| --- | --- | --- |
| `building_roof` | `#e8e4dc` | `#3b404c` |
| `building_wall` | `#dad4c8` | `#323642` |
| `religious_roof` | `#e9dfcf` | `#433f45` |
| `religious_wall` | `#dccfba` | `#39363c` |
| `tree` | `#ffffff` | `#7d8494` |

## Proposed calls

### The core (`crates/mosaic`)

```rust
pub struct Camera { pub lon: f64, pub lat: f64, pub zoom: f64, pub bearing: f64, pub tilt: f64 }
pub const MAX_TILT: f64 = 60.0;
pub fn max_tilt(zoom: f64) -> f64;
pub enum Ask { Picture(String), Font(String), Icon(String), DeviceFont(DeviceAsk), Model(String) }
pub struct Raised { pub tiles: usize, pub triangles: u64, pub models: u64 }

impl View {
    pub fn tilt_by(&self, by: f64) -> Camera;          // degrees; the centre stays put
}

impl Map {
    pub fn set_model(&mut self, name: &str, bytes: Option<&[u8]>);   // copied; None: could not be read
    pub fn raised(&self) -> Raised;                                   // the last frame's
}
// Report gains Model(String).
```

`View::cover`, `on_globe`, `distance`, `eye_distance` and `footprint` are `pub(crate)`.

### The shared layer (`crates/mosaic_sdk`)

- `MapView` gains `set_model`, as in the core.
- `Event` gains `ModelWanted(String)`, kind 9. `frame` gathers `Ask::Model` into it.
- `Event::into_parts` returns five numbers; for kind 3 the fifth is the tilt, for the others 0.
- `finite` checks the tilt too. Gestures and motion as in "Gestures".

### The SDK, language-neutral

| | Swift | Kotlin | TypeScript |
| --- | --- | --- | --- |
| `Camera.tilt` | `var tilt: Double = 0` | `val tilt: Double = 0.0` | `tilt?: number` |

- `tilt` is degrees from straight down, last in `Camera`. Setting more than the zoom allows clamps it, and
  `onCameraMove` reports the clamped camera.
- Each SDK answers event 9 itself: the bytes of `models/<name>` from the look folder (bundle, file or HTTP, as it
  reads fonts), or none when they cannot be read. It never hands it to the app.
- No other new call. No call throws.

### The bindings

`crates/mosaic_ios/include/mosaic.h`:

```c
typedef struct { double lon, lat, zoom, bearing, tilt; } MosaicCamera;
enum { MOSAIC_FONT_WANTED = 6, MOSAIC_ICON_WANTED = 7, MOSAIC_DEVICE_FONT_WANTED = 8, MOSAIC_MODEL_WANTED = 9 };
// `bytes` has `len` readable bytes, copied before the call returns; NULL: could not be read.
void mosaic_set_model(MosaicView *view, MosaicText name, const uint8_t *bytes, size_t len);
```

JNI, behind `internal object Native`:

- `setCamera(view, lon, lat, zoom, bearing, tilt)` and `flyTo(...)` gain `tilt: Double` last.
- `camera(view)` returns five doubles. `nextEvent(view, numbers)` fills five.
- `setModel(view: Long, name: ByteArray, data: ByteArray?)`.

wasm, on `MapViewCore`:

- `setCamera(lon, lat, zoom, bearing, tilt)`, `flyTo(lon, lat, zoom, bearing, tilt)`; `camera()` returns five
  numbers; event objects gain `tilt`.
- `setModel(name: string, bytes?: Uint8Array)`.

Demos and tools:

- The viewer's hash is `#lon,lat,zoom,bearing,tilt`; four numbers read as tilt 0. It answers event 9 from the look
  folder's `models/`.
- The iOS demo's `-camera` and the Android demo's `camera` extra take four or five numbers.
- `tools/demo/ios/assets.sh` and the Android demo's needed list gain `examples/look/models`. Android's `noCompress`
  gains `glb`.

## Pieces

Each piece has one owner. Rules for every Build agent:

- Code only. A comment is one line at an API boundary whose behaviour is not clear from the code.
- No tests and no docs. The one exception: A0 changes the existing golden-bytes test's version literal from 3 to 4,
  so it keeps passing.
- No `cargo fmt --all` in write form while other pieces are editing; format only the files you own.
- Never commit. Never push.
- `unsafe` only where `mosaic_ios` and `mosaic_android` already allow it.
- Build to "Shared names". A name that does not fit goes back to the main session, never changed alone.

| Piece | Owns | Model | Wave |
| --- | --- | --- | --- |
| A0 Tessera v4 | `crates/tessera` | Sonnet | 1 |
| M Model files | `crates/mosaic/src/model.rs`, `crates/mosaic/Cargo.toml`, `Cargo.lock`, `tools/look/tree.swift`, `.gitignore` | Sonnet | 1 |
| S Style | `crates/mosaic/src/style.rs`, `examples/look/style.toml` | Sonnet | 1 |
| A1 Kiln | `crates/profile`, `crates/bake`, `crates/overture`, `crates/expr`, `crates/settings/defaults/ingest.toml`, `examples/*.toml` | Opus | 2 |
| A2 Camera and tilt | `camera.rs`, `globe.rs`, `vec.rs`, `labels/`, `pins.rs`, `map.rs`; `Globals` in `gpu.rs`; `Globals`, `clip` and `segment` in `shader.wgsl`; `Globals` in `text/text.wgsl`; `--tilt` in `crates/mosaic_cli` | Opus | 2 |
| A3 Raised drawing | `gpu.rs`, `shader.wgsl`, `map.rs`, `look.rs`, `light.rs`, `lib.rs`, `text/gpu.rs`, `text/text.wgsl`, `Ask` in `text/fonts.rs`, `crates/mosaic_cli` | Opus | 3 |
| A4 SDK and web | `crates/mosaic_sdk`, `crates/mosaic_web`, `sdk/typescript`, `tools/viewer` | Sonnet | 4 |
| A5 iOS | `crates/mosaic_ios`, `sdk/swift`, `tools/demo/ios` | Sonnet | 4 |
| A6 Android | `crates/mosaic_android`, `sdk/kotlin`, `tools/demo/android` | Sonnet | 4 |

- A wave starts when the one before it is in and committed by the main session. Pieces of one wave run side by
  side.
- **The workspace compiles after every piece.** A piece whose change breaks an exhaustive match or a constructor in
  a file it does not own adds the smallest thing there that compiles and changes no behaviour: an arm that skips
  the new kind, or `tilt: 0.0`. It lists each such place in its report, and the file's owner completes it in its
  own wave. Two pieces of wave 1 may both need such an arm in `map.rs` or `look.rs`: each makes one small edit
  there and rewrites no other line.
- After wave 1 the main session bakes the three archives again on `playbox`, as version 4 with no new layers, so
  wave 2 and 3 have archives the renderer reads. Step 4's shots of the world, taken at `4dce0ef`, are in the
  session's scratchpad under `step5/ref/` for the comparisons.
- A1 ingests `rome-region` and bakes `rome.toml` once it compiles, so A3 has buildings and trees to draw.
- The final bakes run once all code has stopped changing. The main session runs `swift tools/look/tree.swift`
  once piece M is in.

### A0. Tessera v4 (`crates/tessera`)

- `VERSION` = 4, `Kind::Volumes`, `Kind::Models`, `VolumeLayer`, `VolumeCorner`, `ModelLayer`, `ModelRow`,
  `HEIGHT_STEP_M`, `SIZE_ONE`, `Layer::index` and `kind`.
- Encoding and decoding of "Tessera version 4". `check_tile` with `VolumeFault` and `ModelFault`.
- `check_seam` for volumes.

### A1. Kiln

- The profile keys, refusals and the `id` name of "The profile".
- The volume unit: heights, the real-edge rule, ring layout and turn, roof triangles, and the volume seams in
  `seams.rs`. The model unit from points.
- `lib.rs` kinds, `packed_len`, the report and `kiln explain`.
- `ingest.toml`'s `land.point` filter. The `buildings` and `trees` layers and `[tables.landmark]` in
  `examples/green-menu.toml`.
- The `rome-region` ingest and a check bake of `rome.toml` on `playbox`, reporting what "Verification" 2 asks.

### A2. Camera and tilt (`crates/mosaic`)

- `Camera::tilt`, `max_tilt`, `MAX_TILT`; the tilted `View` of "The view"; `cover` with its zoom per tile, the
  `RAISED_M` margin and the cap; `on_globe`, `tilt_by`, `distance`, `eye_distance`, `footprint`; `globals`.
- `Map::plan` with mixed zooms ("Tiles under tilt"), so the ground draws under tilt before anything is raised.
- `mosaic shot --tilt`, to check its own work: tilted shots of Rome and the world, and the world straight down
  against the reference shots.
- The `Globals` struct, `clip()` and `segment()` of "The frame uniform" and "The shader's projection".
- Labels: `on_globe` for `disc`, and the tilt as a placement trigger. Every other caller of `Camera` in
  `crates/mosaic` gets `tilt` where it builds one.

### M. Model files

- `model.rs` as in "Model files", with `ModelError`. `serde_json` in `crates/mosaic/Cargo.toml`; `Cargo.lock` gains
  no package.
- `tools/look/tree.swift`. `.gitignore` gains `/examples/look/models/`.

### S. Style (`crates/mosaic/src/style.rs`, `examples/look/style.toml`)

- `[light]`, `[layer.volume]`, `[layer.model]`, their checks, the raised-after-ground rule, and the new
  `StyleError`s. `Kind::Volumes` and `Kind::Models` in the kind match.
- The example style's entries and colours.

### A3. Raised drawing

- Depth, the order of a frame, the shadow pass and map, the ground shade, roofs, walls and models, the shading, the
  budget, `Map::raised`, and the last four `Globals` rows, as in "Drawing raised layers".
- `light.rs`. `look.rs` tables for volumes (`Tints`) and models (the palette).
- `Ask::Model`, `set_model`, `Report::Model`; decoding volume and model layers.
- `mosaic shot`: answering `Ask::Model` from `<look>/models/`; printing `Map::raised`.

### A4. SDK and web

- The shared layer: the five-number camera and events, event 9, `set_model`, the tilt gestures, the tilt in `flyTo`.
- The wasm calls. TypeScript's `Camera.tilt`, its answer to event 9, and the turning drag's tilt.
- The viewer's five-number hash.

### A5. iOS

- The C header and calls. Swift's `Camera.tilt` and its answer to event 9. The demo's `-camera` and assets.

### A6. Android

- The JNI calls. Kotlin's `Camera.tilt` and its answer to event 9. The demo's `camera` extra, needed list and
  `noCompress`.

## Verification

Kept to this, run once all code has stopped changing, failures fixed in one pass. Everything is headless. No real
phone (settled item 1).

1. **Mac.**
   - `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`, and clippy on the wasm, iOS
     and Android targets; `cargo test --workspace`.
   - `sdk/typescript/build.sh`, `sdk/swift/build.sh`, `gradle -p tools/demo/android assembleRelease`, `xcodebuild` of
     the iOS demo. `swift tools/look/tree.swift`.
   - `Cargo.lock` gains no package. The main session reports the wasm module and Android library sizes against
     step 4's.
2. **Server.**
   - Ingest `rome-region`, reporting network bytes, store bytes, and rows of buildings, parts and trees.
   - Bake `world.toml`, `rome-region.toml` and `rome.toml` with `check_seams` on. Every tile check and seam check
     passes.
   - Report per volume and model layer and zoom what "Checks and report" lists, and archive bytes and bake times
     against step 4's.
3. **`mosaic shot`**, 1440 by 900 at scale 2, with the look. The main session looks at:
   - Rome's centre (12.4823, 41.8986) at zooms 15, 16 and 17, at tilts 0, 45 and 60, by day; zoom 16 at 60 by
     night;
   - one block at zoom 17, tilt 60, at bearings 0, 90, 180 and 270: walls only facing out, shadows to the south-east,
     courtyards walled, no wall along a tile edge;
   - Villa Borghese (12.4922, 41.9142) at zoom 16.5, tilt 50: trees standing, lit and shadowed;
   - the world at zooms 2 and 4.5, compared pixel by pixel with the same shots from `4dce0ef` and step 4's archive:
     identical, or the differing pixels counted and explained;
   - the printed `Map::raised` numbers for the tilted views: under the budget, or which tiles fell out.
4. **Browser.** One subagent opens the viewer and forces each backend once, WebGPU and WebGL2. It opens Rome at
   `#12.4823,41.8986,16,30,55`, tilts with a turning drag, pans and zooms, and returns the notes' reports and one
   half-scale screenshot per backend.
5. **iOS simulator.** One subagent launches the demo with `-camera 12.4823,41.8986,16,30,55`, returns a screenshot,
   then tilts with a two-finger drag and returns another.
6. **Android emulators.** One subagent does the same on Android 36 and 37 with `adb` and the `camera` extra, one
   screenshot each. `adb` cannot drag two fingers, so the gesture is checked on iOS only.

One Review then returns an ordered list of issues and proposed tests. This plan's candidate for it: a volume layer
and a model layer added to Tessera's existing golden-bytes test, since the byte layout is the contract between Kiln
and Mosaic. One Follow-up pass fixes the issues and writes the tests MOY approves.
