# Plan: Mosaic

North Star: the "Mosaic Architecture" whiteboard (https://claude.ai/artifact/Mqd8rrfev2ztkq3HhSS836). It is never
changed without MOY. Everything here follows it; where this file and the board disagree, the board wins and the
disagreement goes to MOY. The "Mosaic" doc is pre-research, not North Star: agents never read it.

Read `AGENTS.md` (Principles, Trade-offs) first.

Status: **level 1 — top-level decisions, proposed, awaiting MOY.** Nothing below level 1 is decided yet.

## Decided by MOY (do not re-ask)

- One monorepo. Mosaic (renderer) and Kiln (tile baker) are sisters; shared crates are allowed where both need the
  same thing (for example MLT).
- Every library is MOY's call: own it or use it. Agents propose with a reason; they never add a dependency on their
  own.
- Codex (`gpt-6-astra`, low reasoning) reviews plans adversarially. It does not write code.
- Every decision gets MOY's explicit approval, one at a time; nothing is decided in a bundle.
- L1.1 layout: flat `crates/`, folder name = crate name, `kiln_*`, `mosaic_*`, shared crates unprefixed (the Ruff
  layout). Only `sdk/swift`'s place may move later, if apps consume it by git URL.
- L1.2 shared crates: the rule (no `kiln_*`/`mosaic_*` dependency, builds for wasm32) and `mlt`, `contract`, `math`
  as listed. PMTiles reader deferred to the SDK contract. Amended by L1.7 and the Tessera review: the shared crates
  are `tessera` (format, manifest types, registry, validator; the planned `contract` crate is folded in) and `math`.
  `kiln_mlt` stays Kiln's own until today's apps move to Mosaic.
- L1.3 crate map: core layer (`mosaic_gpu`, `mosaic_text`, `mosaic_core`), one crate per module (kinds, effects,
  gestures, `mosaic_pins`), and `mosaic`, `mosaic_ffi`, `mosaic_web`, `mosaic_tools` on top, as listed.
- L1.4 libraries: use wgpu (WGSL), harfrust, skrifa/read-fonts, unicode-bidi, unicode-script, wasm-bindgen/web-sys,
  serde/toml/thiserror. Own: glyph distance fields, vector math (in `math`), worker pool, PNG writer on flate2,
  Swift/Kotlin bindings (C ABI; Swift over the header, Kotlin over JNI; no uniffi, no JNA). Pin images arrive as
  RGBA. Deferred: 3D model files, label icons.
- L1.5 toolchain: latest stable of everything. Rust 1.100 (newest stable), edition 2024 (newest stable edition);
  move to each new stable compiler and edition when released; every dependency at its latest stable release. Add
  iOS, iOS simulator, Android (device and emulator) and wasm32 targets. `unsafe_code = "deny"` with only
  `mosaic_gpu` and the binding crates allowed, each with a one-line reason. Device builds are only the binding
  crate's closure (`-p mosaic_web`, `-p mosaic_ffi`); `--workspace` is for Mac and Linux hosts.
- L1.6 engine boundaries, approved with 6a revised:
  - 6a GPU: written for WebGPU, WGSL once through wgpu. Never lower quality on modern devices to fit WebGL2. A
    technique that looks and feels the same within WebGL2's limits is the one version everywhere; one that needs
    more is written the best way and the WebGL2 fallback drops or simplifies it. Decided per technique at design
    time and recorded here. Phones always run Metal or Vulkan; WebGL2 is only for browsers without WebGPU. Board
    updated to say this (Draw system and GPU layer).
  - 6b-6e as written in L1.6 below.
- Work happens on branch `renderer/mosaic`; `main` stays untouched.
- L1.7 tile format, named **Tessera** (shared crate `tessera`): Mosaic reads only Tessera, never MLT. The spine comes first: the format spec, written
  with and approved by MOY (every kind, column, encoding, the manifest), then the shared format crate (types,
  encoder, decoder) built from it. This crate replaces `mlt` in L1.2. Kiln gains a second writer chosen by a config
  switch (`format = "mlt" | "tessera"`), sharing the geometry work; it keeps writing MLT for today's apps until they move
  to Mosaic, then `kiln_mlt` and the switch are deleted. Mosaic's stage 1 test tileset comes from the format crate's
  encoder. Lines carry extrusion directions and join shape, never widths. PMTiles stays the container until the SDK
  tile door decides. No MLT-to-ours translator.
- L1.8 Relief is a kind module only (`mosaic_relief`): drawn where tiles carry an elevation grid, placed in the
  style's ground layer order, not switched by the effect level. Board's effect list updated to atmosphere, stars,
  haze, night lights, shadows.
- L1.9 A fifth risky experiment: the engine off the page's main thread on the web (wgpu in a worker on an
  OffscreenCanvas, tile packages moved between workers without copying, touch latency to the frame worker). Board
  updated. Rule for every experiment: the smallest thing that validates the idea, pass or fail; never a build-out.
- L1.10 We are in development with no stable version: never keep backwards compatibility, never add compatibility
  shims, never hold back a better change to keep output identical to an earlier session. One version, improved until
  it is stable. The board's version-1 freeze happens only at the end of stage 7. The board's "identical" means
  determinism (same input, same output, 6e), never matching earlier output. AGENTS.md is unchanged.
- Tessera level 1 (T0-T9) decided one by one; then Fable's review of it accepted as a whole on MOY's word ("if it's
  genuinely good just accept it"). `plans/tessera.md` is the normative spec. Board updated by MOY's yes: "every feature
  has a stable id" is now "every label has a stable id" (Tessera section 6).

## Working rules for every agent

- Write the whole piece first, then compile. No compile-per-line loops: one build when the piece is written, fix
  everything it reports in one pass, build again.
- No throwaway code in `crates/`. Experiments (the board's "four risky ideas") live in `experiments/`, outside the
  workspace members, and are deleted once their pass/fail is recorded here.
- Shared names in this file are fixed; agents build to them and never rename.
- Comments, tests and docs follow `~/.claude/CLAUDE.md` (Coding).

## Level 1 decisions (proposed)

### L1.1 Repository layout

```
crates/           every Rust crate, flat; folder name = crate name
  kiln_*          the tile baker (today's crates, folders renamed only)
  mosaic_*        the renderer
  mlt, contract, math, ...   shared: no product prefix
sdk/
  swift/          Swift package (iOS)
  kotlin/         Gradle library (Android)
  web/            TypeScript package (WebAssembly)
experiments/      risky-idea experiments; not workspace members; deleted after
plans/            plans and specs (this file, the three contracts)
tools/            scripts (existing)
examples/         job files (existing)
```

- Flat `crates/` with folder = crate name is the standard layout for large Cargo workspaces: one glob, no nesting
  rules, and a name tells you the product. Today's folders (`crates/core` holding `kiln_core`) are renamed
  (`crates/kiln_core`); no Kiln code changes.
- Alternative: `kiln/`, `mosaic/`, `shared/` trees. Clearer at the top, but three globs and paths that repeat the
  prefix. Not recommended.

### L1.2 Shared crates

A shared crate depends on no `kiln_*` or `mosaic_*` crate and builds for `wasm32-unknown-unknown` (no `libc`, no
`mmap`, no `rayon`), because Mosaic runs in the browser.

| Crate | From | Holds | Why shared |
| --- | --- | --- | --- |
| `mlt` | `kiln_mlt` | MLT encode and decode, FSST, PFOR | One owner of the wire format; Kiln writes, Mosaic reads. Decode is new. `GridXY` stops coming from `kiln_core`. |
| `contract` | new | The tile contract as types: the six kinds, the manifest, contract version, class ids, column names | Kiln writes it, Mosaic reads it, Check validates it: they cannot drift. |
| `math` | `kiln_math` | Deterministic `f64` functions (own `sin`, `cos`, ...) | The board wants the same input to give the same camera path on every platform; platform libm differs (Apple, Android, wasm). |

Deferred to the SDK contract: whether the PMTiles reader becomes shared (only if the SDK's tile door reads PMTiles
files). The writer stays Kiln's.

### L1.3 Mosaic crate map

The board: a small core, feature modules plugged in at named points, modules depend on the core and never on each
other, fixed per build. Proposal: **every board module is its own crate**. Crates make every dependency visible in
`Cargo.toml`; Check enforces the allowed graph (Cargo alone would let a module declare another).

Adding a kind or an effect touches no core crate: a module hands the core its pipeline descriptions (WGSL source,
vertex layout, blend, which style table it reads) as plain data at startup, and `mosaic_gpu` builds every
registered pipeline before the first frame.

Core layer (may depend on each other, in this order; changes rarely):

| Crate | Holds |
| --- | --- |
| `mosaic_gpu` | The GPU layer. The only crate that depends on `wgpu`. Pipelines, buffers and the draw list are plain data. |
| `mosaic_text` | Fonts, shaping, glyph atlas. Core because both the Label kind and pin labels use it. |
| `mosaic_core` | Frame loop and threads, camera and projection, tile pipeline, style system, scene, the plug-in points. |

Modules (depend only on the core layer):

- Kinds: `mosaic_area`, `mosaic_line`, `mosaic_volume`, `mosaic_label`, `mosaic_model`, `mosaic_relief`
- Effects: `mosaic_stars`, `mosaic_atmosphere`, `mosaic_haze`, `mosaic_night_lights`, `mosaic_contact_shadow`,
  `mosaic_cast_shadow`
- Gestures: `mosaic_pan`, `mosaic_zoom`, `mosaic_rotate`, `mosaic_tilt`
- `mosaic_pins`: pins talk to labels and 3D only through the core's scene (obstacles), never directly.

On top:

| Crate | Holds |
| --- | --- |
| `mosaic` | Assembles core and every module (fixed per build); the Map object; the one Rust API the bindings wrap. |
| `mosaic_ffi` | Swift and Kotlin bindings of `mosaic`. |
| `mosaic_web` | WebAssembly binding of `mosaic` for TypeScript. |
| `mosaic_tools` | The quality system: one binary with `render`, `compare`, `look`, `measure`, `replay`, `check`, `pair`. |

Trade-off of one crate per module (about 17 small crates) against grouped crates (`mosaic_effects`,
`mosaic_gestures`):

| | One crate per module | Grouped crates |
| --- | --- | --- |
| Efficiency | Same output; more manifests and build metadata | Same output |
| Performance | Build speed unknown until measured: more parallel units, more per-crate overhead | Unknown |
| Accuracy | Same | Same |
| Elegance | One way for every module; dependencies visible per module | Fewer manifests; module rule checked inside a crate |

Recommended: one crate per module.

### L1.4 Dependencies (MOY decides each: own or use)

| Need | Proposal | Reason |
| --- | --- | --- |
| GPU | `wgpu` (use) | On the board. |
| Shaders | WGSL (comes with wgpu) | No extra dependency. |
| Text shaping | `harfrust` (use) | Every script, RTL and joined scripts included; a correct shaper is years of work. Pure Rust, from the HarfBuzz project. |
| Font reading, outlines | `read-fonts`/`skrifa` (use; harfrust's own base) | Same family, no second parser. |
| Glyph distance fields | own | Small. |
| Bidi, script runs | `unicode-bidi`, `unicode-script` (use) | Unicode data tables; owning means maintaining a table generator. |
| Vector and matrix math | own (in `math`) | Small, `f64` camera-relative positions, deterministic. |
| Threads, queues | own worker pool: `std` threads natively, Web Workers on the web (L1.6) | Priority and cancellation, which `rayon` lacks; `std::thread` does not run on `wasm32-unknown-unknown`. |
| Style document | `serde` + `toml` (already in the tree) | Same as Kiln profiles. |
| Errors | `thiserror` (already in the tree) | |
| Swift and Kotlin bindings | see below | |
| Web binding | `wasm-bindgen`, `web-sys` (use) | wgpu needs them on the web anyway. |
| PNG for the tools | own writer on `flate2` (already in the tree) | Small. |
| Pin images | none: the SDK hands over RGBA | Each platform decodes images natively. |
| 3D model files | deferred to stage 6 | Likely our own baked format. |
| Label icons (shields, business icons, badges) | deferred to the contracts | Already one of the board's undesigned corners. |

Swift and Kotlin bindings, the one large own-or-use choice:

| | `uniffi` | Own: C ABI, Swift over the C header, Kotlin over JNI |
| --- | --- | --- |
| Supply chain | `uniffi` crates, plus JNA from Maven in every Android app | Swift: nothing. Kotlin: nothing, or the `jni` crate |
| Efficiency | JNA calls cost more than direct JNI | Direct calls |
| Performance | Same at our call rate (a few calls per frame at most) | Same |
| Accuracy | Same | Same |
| Elegance | Generated code we don't own; three names kept in step by a snapshot | About 30 calls written once per language; three names kept in step by the same snapshot |

Recommended: own. The surface is meant to be learned in an afternoon, so it is small enough to write by hand, and
JNA from Maven is exactly the supply-chain risk this repository exists to avoid. TypeScript uses `wasm-bindgen`
either way.

### L1.5 Toolchain and targets

- Rust 1.100, edition 2024, as today. Add targets `aarch64-apple-ios`, `aarch64-apple-ios-sim`,
  `aarch64-linux-android`, `x86_64-linux-android`, `wasm32-unknown-unknown`.
- `unsafe_code = "deny"` stays. Only `mosaic_gpu` (surface creation) and the binding crates may allow it, each with a
  one-line reason.
- Build sets: a device build is only the binding crate's dependency closure (`-p mosaic_web` for wasm32,
  `-p mosaic_ffi` for iOS and Android). Kiln, `mosaic_tools` and anything native-only never enter it. Host builds
  (`--workspace`) cover everything on macOS and Linux.

### L1.6 Engine boundaries that every crate builds to

- **GPU.** See 6a in "Decided by MOY".
- **Execution.** `mosaic_core` owns one executor with two backends: `std` threads natively, and on the web a
  dedicated Web Worker for the frame thread (OffscreenCanvas) plus worker instances for preparation, passing
  messages. Shared-memory wasm threads are not used.
- **Tile package versus derived state.** A tile package is the decode result only and depends on neither style nor
  language. Shaped text depends on (tile, fonts, language order); label ranges on (tileset, style). Each lives in its
  own cache keyed by what it depends on, so a restyle or a language change rebuilds only that cache and never decodes
  a tile.
- **Who owns the platform.** The SDK host (Swift, Kotlin, TypeScript) owns the drawing surface, raw touches, display
  ticks, lifecycle and delivering events on the app's thread. Rust owns everything else. The common Rust API in
  `mosaic` never sees a platform type.
- **Determinism, three scopes.** Camera and event replay: identical on every platform (CPU only, deterministic
  `math`, time comes from the ticks given, never a clock). Pixels: identical run to run on the same machine and
  backend. Across backends: equal within the Compare score's tolerance, since WGSL allows float reassociation.

## For MOY

1. **Item 2, the data track gap.** Kiln writes MLT today, but the contract needs render-ready MLT plus a manifest:
   ready-made triangles, line joins worked out, label anchors, shapes curved for the sphere at low zoom, an elevation
   grid. Two points to settle with it:
   - "Joins worked out" must mean per-vertex extrusion directions, not baked widths: width comes from the style, and
     a restyle never reloads tiles.
   - Standard MLT has no column for elevation grids or extrusion directions. Either we define "our MLT profile"
     (spec where the spec covers it, our own columns for the rest), or we drop spec compatibility. `crates/check`
     validates with the outside `mlt-core` today.
2. **The board disagrees with itself.** "Modular codebase" lists relief shading as an effect module, while Deep
   design 7 and the tile kinds make Relief a kind module that does the shading. Proposal: Relief is a kind module
   only.
3. **A possible fifth risky idea.** The board wants the frame thread and workers off the page's main thread on the
   web. Shared-memory wasm threads need a nightly `build-std`, which clashes with the stable toolchain. The board's
   own rule, "threads pass messages and never share changeable state", allows Web Workers passing messages instead.
   Proposal: add "the engine off the main thread on the web" to the risky experiments.
4. **AGENTS.md against the board.** AGENTS.md says "We don't keep backwards compatibility" and "Byte-identical
   output is never a goal". The board freezes the tile contract, style format and SDK surface as version 1, lets the
   SDK surface only grow within a major version, and wants identical pixels twice. Proposal: AGENTS.md's two rules
   are about Kiln's output. Mosaic's frozen contracts are a deliberate exception, and its identical pixels are the
   determinism scopes in L1.6.
