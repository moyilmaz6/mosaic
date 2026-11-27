# Mosaic architecture

Status: decided by MOY. Governs: Mosaic's crates, libraries, toolchain and engine boundaries. Depends on:
`AGENTS.md`, the board, `plans/pipeline.md`. Not covered: the tile format (`tessera.md`), the style format
(`style.md`), who owns what across the pipeline (`pipeline.md`), why each decision was made (`decisions.md`).

North Star: the "Mosaic Architecture" whiteboard (https://claude.ai/artifact/Mqd8rrfev2ztkq3HhSS836). It changes only
with MOY's yes. Where a plan and the board disagree, the board wins and the disagreement goes to MOY.

## Working rules for every agent

- Write the whole piece first, then compile once; fix everything it reports in one pass, then build again.
- No throwaway code in `crates/`. Experiments live in `experiments/`, outside the workspace, and are deleted once
  their result is recorded in `plans/experiments.md`.
- Names fixed in the plans are built to exactly, never renamed.
- No backwards compatibility and no shims while in development; never hold back a better change to keep output
  identical to an earlier session.
- Comments, tests and docs follow `~/.claude/CLAUDE.md` (Coding).

## Repository layout

```
crates/           every Rust crate, flat; folder name = crate name
  kiln_*          the baker
  mosaic_*        the renderer
  tessera, math   shared: no product prefix
sdk/
  swift/          Swift package (iOS)
  kotlin/         Gradle library (Android)
  web/            TypeScript package (WebAssembly)
experiments/      risky-idea experiments; not workspace members
plans/            plans and specs
tools/            scripts
examples/         job files
```

Today's Kiln folders are renamed to their crate names (`crates/core` becomes `crates/kiln_core`); no Kiln code
changes. `sdk/swift` moves to the repository root only if apps consume it by git URL.

## Shared crates

A shared crate depends on no `kiln_*` or `mosaic_*` crate and builds for `wasm32-unknown-unknown` (no `libc`, no
`mmap`, no `rayon`).

| Crate | Holds |
| --- | --- |
| `tessera` | The tile format: types, manifest, section registry, encoder, decoder, validator (`plans/tessera.md`). |
| `math` | Deterministic `f64` functions (today's `kiln_math`) and vector and matrix math, so camera paths are identical on every platform. |
| `bundle` | The asset bundle: types, index, encoder, decoder, validator (`plans/assets.md`). |
| `door` | The tile door under all three SDKs: archive, bundle parts, cache, requests (`plans/sdk.md` K8). Depends on `tessera` and `bundle`. |

Kiln bakes the bundle in `kiln_assets` (`plans/assets.md` A2).

`kiln_mlt` stays Kiln's own until today's apps move to Mosaic, then it is deleted.

## Crates

The board: a small core, feature modules plugged in at named points, modules depend on the core and never on each
other, fixed per build. Every module is its own crate; Check enforces the allowed dependency graph.

A module hands the core its pipeline descriptions (WGSL source, vertex layout, blend, the style table it reads) and
its style properties as plain data at startup; `mosaic_gpu` builds every pipeline before the first frame. Adding a
kind or an effect touches no core crate.

Core layer, depending on each other only in this order:

| Crate | Holds |
| --- | --- |
| `mosaic_gpu` | The GPU layer, the only crate that depends on `wgpu`. Pipelines, buffers and the draw list are plain data. |
| `mosaic_text` | Fonts, shaping, glyph atlas. Core because labels and pin labels both use it. |
| `mosaic_core` | Frame loop and executor, camera and projection, tile pipeline, style system, scene, plug-in points. |

Modules, depending only on the core layer:

- Kinds: `mosaic_area`, `mosaic_line`, `mosaic_volume`, `mosaic_label`, `mosaic_model`, `mosaic_relief`
- Effects: `mosaic_stars`, `mosaic_atmosphere`, `mosaic_haze`, `mosaic_night_lights`, `mosaic_contact_shadow`,
  `mosaic_cast_shadow`
- Gestures: `mosaic_pan`, `mosaic_zoom`, `mosaic_rotate`, `mosaic_tilt`
- `mosaic_pins`: writes its screen areas into the core's obstacles, which labels and 3D read; it never talks to them directly.

On top:

| Crate | Holds |
| --- | --- |
| `mosaic` | Core and every module assembled; the Map object; the one Rust API the bindings wrap. |
| `mosaic_ffi` | The C ABI under the Swift and Kotlin SDKs. |
| `mosaic_web` | The WebAssembly binding under the TypeScript SDK. |
| `mosaic_tools` | The quality tools: `render`, `compare`, `look`, `measure`, `replay`, `check`, `pair`. |

## Libraries

| Need | Choice |
| --- | --- |
| GPU, shaders | `wgpu`, WGSL |
| Text shaping | `harfrust` |
| Fonts, outlines | `read-fonts`, `skrifa` |
| Bidi, script runs | `unicode-bidi`, `unicode-script` |
| Web binding | `wasm-bindgen`, `web-sys` |
| Style document, errors | `serde`, `toml`, `thiserror` |
| Manifest, glTF | `serde_json` (decision 41) |
| Compression | `flate2` |
| Own | glyph distance fields, vector math, the worker pool, the PNG writer, the Swift and Kotlin bindings (C ABI; Swift over the header, Kotlin over JNI) |

Pin images arrive from the SDK as RGBA. Any other library is MOY's decision.

## Toolchain and builds

- Latest stable of everything: Rust 1.100, edition 2024, every dependency at its latest stable release; move with
  each new stable release.
- Targets: macOS and Linux hosts, `aarch64-apple-ios`, `aarch64-apple-ios-sim`, `aarch64-linux-android`,
  `x86_64-linux-android`, `wasm32-unknown-unknown`.
- `unsafe_code = "deny"`; only `mosaic_gpu` (surface creation) and the binding crates allow it, each with a one-line
  reason.
- A device build is only the binding crate's dependency closure (`-p mosaic_web`, `-p mosaic_ffi`). `--workspace`
  builds everything on hosts.

## Engine boundaries

- **GPU.** Written for WebGPU, WGSL once through wgpu. Quality on modern devices is never lowered to fit WebGL2: a
  technique that looks and feels the same within WebGL2's limits is the one version everywhere; one that needs more
  is written the best way and the WebGL2 fallback drops or simplifies it. Decided per technique when it is designed.
  Phones always run Metal or Vulkan; WebGL2 is only for browsers without WebGPU.
- **Execution.** One executor in `mosaic_core` with two backends: `std` threads natively; on the web a dedicated Web
  Worker for the frame thread (OffscreenCanvas) plus worker instances for preparation, passing messages. No
  shared-memory wasm threads.
- **Tile package and derived state.** A tile package is the decode result only, independent of style and language.
  Shaped text depends on (tile, fonts, language order, the style's typography); label ranges on (tileset, style,
  language order, fonts). Each lives in its own cache keyed by what it depends on.
- **Platform.** The SDK host (Swift, Kotlin, TypeScript) owns the drawing surface, raw touches, display ticks,
  lifecycle and delivering events on the app's thread. Rust owns everything else; `mosaic`'s API never sees a
  platform type.
- **Determinism, three scopes.** Camera and event replay: identical on every platform (CPU only, `math`, time from
  the ticks given, never a clock). Pixels: identical run to run on the same machine and backend. Across backends:
  equal within the Compare tolerance (`numbers.md` N12), since WGSL allows float reassociation.
- **The frame** (decisions 28 and 36). One fixed order per frame, owned by the core. Each module declares at
  startup which step each of its pipelines runs in and which core pieces it reads and writes; the core refuses
  anything else.

  | Step | Writes | Reads |
  | --- | --- | --- |
  | 1 Snapshot: camera, settings, style revision, resident tiles | One consistent world for the frame | |
  | 2 Light: the one light, from the style and `daylight` | Light: direction, colour, ambient, the shadow's projection | |
  | 3 Obstacles: pins place themselves on the CPU | Obstacles: screen areas and a GPU mask | Camera |
  | 4 Shadow: casters (buildings, models, trees) hand the core depth-only draws; the core renders one shadow map | Shadow | Light |
  | 5 Ground and 3D: draped kinds in style order (the core owns the ground's draw order, never depth), then volumes and models with depth | Colour, depth | Ground, light, shadow, obstacle mask |
  | 6 Effects on depth: contact shadow, haze, atmosphere, night lights | Colour | Depth, light |
  | 7 Labels and pins: collision against obstacles, hidden behind buildings and terrain | Colour | Depth, obstacles |
  | 8 Present | | |

  - The core owns the cast shadow's map and pass; receivers sample it through one WGSL function, `shadow_at`.
    `mosaic_cast_shadow` sets only how it is drawn (cascades, softness, effect level). `mosaic_contact_shadow` is a
    step 6 effect.
  - Every piece lives for one frame, except the shadow map, kept while the light and the casters in view are
    unchanged.
- **The ground** (`ground.md` G5–G7). `mosaic_core` owns it: the resident ground tiles, stitching, morphing, the CPU
  sampler and the ground query. Every module places its geometry on it; the Relief module only shades it.
  - Per frame, each drawn tile takes the finest `ground` tile at or above it, never finer than its geometry. The
    ancestors of everything drawn stay resident and the zoom-0 ground loads at startup, so the ground is never
    missing; a ground tile that fails validation falls back to its parent.
  - Where neighbours use different ground levels, the shared edge takes the coarser side's heights; the ground and
    everything draped on it sample the same stitched grid, so nothing cracks. Finer ground morphs in over a short
    fade, timed by the ticks given.
  - Modules read heights through one WGSL function, `ground_height(slot, xy)`, over a height texture array indexed
    by tile slot, with a sub-rectangle per slot for ancestor ground: integer `texelFetch` with the Tessera
    interpolation in the shader, WebGL2 included.
  - Gestures, the camera's floor and picking use the ground query, with the same interpolation; each answer is
    recorded in the replay stream as an input.
  - Exaggeration scales every height above the datum, never an object's own size. Flat ground is exaggeration zero:
    the ground, bridges and overpasses lie flat. The ground returns flat from stage 2; real heights arrive in
    stage 6 without changing the modules on it.
