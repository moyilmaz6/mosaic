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

The design is not written yet.
