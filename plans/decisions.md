# Decisions

Status: log, append only. Governs: nothing; the normative files are listed in `plans/pipeline.md`. Depends on: none.
Not covered: what the decisions mean in detail (see the normative files).

Every decision here was made by MOY, one at a time. Agents never re-ask them. Newest last.

## Working agreement

- One monorepo: Mosaic (renderer) and Kiln (baker) are sisters and may share crates.
- Every library is MOY's call, own it or use it; agents propose with a reason and never add one on their own.
- Every decision gets MOY's explicit approval, one at a time.
- Codex (`gpt-6-astra`, low reasoning) reviews plans adversarially and writes no code. Fable reviews design for
  best practice and long-term engineering.
- Work happens on branch `renderer/mosaic`; `main` stays untouched.
- The "Mosaic" doc is pre-research, not North Star: agents never read it.
- Agents write a whole piece before compiling; no compile-per-line loops.
- Experiments are the smallest thing that validates an idea, pass or fail; never a build-out.
- In development there is no stable version: no backwards compatibility, no shims, never hold back a better change to
  keep output identical to an earlier session. The board's version-1 freeze happens at the end of stage 7; its
  "identical" means determinism, never matching earlier output.
- Exactly one idea is shelved: the cube-sphere grid (AGENTS.md, Future direction). Only MOY shelves ideas.

## Architecture (now in `plans/mosaic.md`)

1. Layout: flat `crates/`, folder name = crate name, `kiln_*`, `mosaic_*`, shared crates unprefixed (the Ruff layout).
2. Shared crates: no `kiln_*`/`mosaic_*` dependency, builds for wasm32. First `mlt`, `contract`, `math`; then
   amended: `tessera` (with the contract folded in) and `math`; `kiln_mlt` stays Kiln's.
3. Crate map: core layer, one crate per module, `mosaic`, `mosaic_ffi`, `mosaic_web`, `mosaic_tools`.
4. Libraries: use wgpu, harfrust, skrifa/read-fonts, unicode-bidi, unicode-script, wasm-bindgen/web-sys,
   serde/toml/thiserror; own the rest, including the Swift and Kotlin bindings (no uniffi, no JNA).
5. Toolchain: latest stable of everything, moving with each release; device builds are the binding crate's closure.
6. Engine boundaries: WebGPU first, WebGL2 keeps what looks and feels the same and drops or simplifies the rest
   (board updated); executor with Web Workers on the web; tile packages are decode only; the SDK host owns the
   platform; determinism in three scopes.
7. Mosaic reads only Tessera, never MLT; no MLT-to-Tessera translator; Kiln keeps MLT for today's apps.
8. Relief is a kind module only (board updated).
9. A fifth risky experiment: the engine off the page's main thread on the web (board updated).

## Tessera (now `plans/tessera.md`)

10. T0-T9 one by one: Web Mercator quadtree with polar caps; tile shape; int16 positions with exact shared edges;
    geometry ready to draw; 16-bit classes per vertex with data-texture style tables; label candidates owned by one
    tile; relief height grids; JSON manifest; raw sections plus one compression; PMTiles for now.
11. Fable's review accepted as a whole ("if it's genuinely good just accept it"): uncompressed envelope, no tile key,
    tileset digest, exact versions, section registry, canonical form, feature model, three validation scopes, the
    crate API. Board: "every label has a stable id".
12. The cube-sphere grid was studied (feasible, a large Kiln change) and shelved; Mercator stays.

## Style (now `plans/style.md`)

13. S1-S9 one by one: one TOML document; palette, looks, rules, order, engine surfaces; fixed parts per kind; values
    with Oklab blending and units; no look in the engine; modules own their properties; compilation; live editing by
    revision; transitions.
14. Fable's split review accepted, including data-granularity classes grouped by the style (`plans/pipeline.md`).

## Plans reorganised

15. Codex and Fable reviewed all plans; their order of remaining design was accepted: housekeeping, data and assets,
    numbers, experiments, tile door and archive, SDK surface, Kiln's Tessera track, Check and the style compiler,
    quality inputs, the board's undesigned corners.
16. Board disagreements settled on MOY's word ("we can go with the recommendations"): style tables are one per layer;
    another Tessera version or another bake refuses the tileset (no "unknown kind ignored"); each label candidate has
    one marked local name; tile packages stay decode only, with shaped text and label ranges in caches of their own;
    the capability report recommends the effect level and the SDK picks it. Zoom precedence: manifest, then style,
    then range builder. Board updated.

## Data and terrain

17. Licensing is the concern of whoever bakes and ships a dataset, not of the pipeline; plans carry no legal
    decisions, and the README explains it once everything is done.
18. Trees are for the look, not an inventory: Kiln fills forests, woods and parks, deterministically.
19. Disputed borders: a view per country, chosen at runtime.
20. Raised 3D terrain, as Apple Maps does: everything sits on the ground, bridges rise above it, the SDK can lay it
    flat (board updated; a sixth risky experiment).
21. `mosaic_core` owns the ground's heights and every module sits on them; the Relief module only shades. Replaces
    "Relief is a kind module only" (8).
22. Where a tile has no Relief, Mosaic takes the ground from the nearest ancestor tile that has it: the one exception
    to never pairing layers across tiles.

## The whole-codebase board

23. `data.md` accepted in general ("generally all these things look good"), as amended by 17–19 and 20.
24. The asset bundle is a fourth contract: fonts, artwork and models, baked by Kiln, delivered by the SDK, validated
    by its own crate.
25. The ground's shape accepted as one design (`ground.md` G1, G2, G4–G7): flat water surfaces over a shaded seabed;
    draped, raised and rigid placement; no cracks; finer heights fade in; flat lays bridges flat; taps and the camera
    meet the ground; built flat in stage 2. How draped geometry meets the ground (G3) is an implementation choice.
26. The board covers the whole codebase, architecture only; implementation lives in the plan files.
27. The board reads top down: the product and the system, then the pipeline as one row of boxes (data, bake,
    Tessera, Mosaic, style, app and SDK), each heading its column of architecture and deep designs, with quality
    across the bottom. The build order, the before-building list and the deep-design template moved to
    `pipeline.md`; the board holds only final architecture.
28. Mosaic's core owns five pieces of every frame: the ground, the light, the depth, the shadow and the obstacles.
    Modules write to and read from them and never from each other: shadow casters hand the core their shapes and the
    core builds one shadow; the 3D pass leaves depth for labels, pins and atmosphere; pins' screen areas are the
    obstacles for label collision and for see-through on buildings and models. Fixed before stage 1, so stage 6 adds
    modules without reopening the core.
29. The tile door is one Rust crate under all three SDKs, outside Mosaic. It reads the archive and its index and the
    manifest, keeps the cache, and orders and cancels requests. Each platform supplies only byte reads, from a file or
    through its own network stack; an app's own provider supplies bytes the same way. No HTTP or TLS library in Rust.
30. The asset bundle stays one version with one validator, replaced whole, but is packed with an index and read in
    parts: Mosaic asks for a part by name (one script's font, one model, one piece of artwork), the tile door fetches
    it with the same byte reads as tiles and caches it, and the memory budget can drop a part and fetch it again.
31. Tiles meet exactly across zooms: Kiln pins the points where a feature crosses a tile edge, found on the
    full-detail geometry, and every zoom keeps them while generalising. Kiln and Check validate shared edges with
    neighbours and with the parent tile on every bake. Accepted cost: a few extra points where features cross edges.
32. The SDK surface (`sdk.md`) accepted, with five choices: PMTiles as the archive, read by our own code in `door`;
    no disk cache in the door, persistence is the platform's HTTP cache; no search call, search is the app's; several
    independent maps per app; a `daylight` setting from 0 to 1 set by the app, never a clock in the engine.
33. The asset bundle (`assets.md`) accepted, with three choices: badges are layered distance fields like shields,
    drawn flat, recoloured live; the starfield is generated from a seed, with no star data; and we own all three
    libraries: an SVG subset parser, distance fields shared with glyphs, and a glTF reader for meshes and materials.
34. The live style tool is the style file plus a live page: the designer edits the TOML in any editor; a local page
    on the web SDK watches the file, runs Check on save, and sets the new revision or shows the error naming the
    rule; the same page opens on a phone on the local network. The file is the only truth.
35. The SDK gains one query, `classes_at(point)`: the layers and classes drawn under a screen point, top first.
    Classes only, never a feature: the map still reports a tapped place, not a tapped feature. The live style tool
    uses it to show what is being styled.
36. The frame contract (`mosaic.md`, The frame): one fixed order of eight steps owned by the core (snapshot, light,
    obstacles, shadow, ground and 3D, effects on depth, labels and pins, present); modules declare their step and the
    pieces they read and write. The core owns the cast shadow's map and pass, sampled through `shadow_at`;
    `mosaic_cast_shadow` sets only how it is drawn; contact shadow is an effect on depth.
37. `Map::new(host, settings, style)` takes the first style, so the first frame is never without a look. The style is
    checked against the format at creation and against the manifest when the tileset arrives; `set_style` restyles.
38. The provider is a byte reader with the byte source's shape, `read(location, offset, length)` with `cancel`,
    serving a PMTiles archive's or a bundle's bytes; the door reads it like a file or URL. One boundary for every byte.
39. Tile-local coordinates put the tile's centre at 0, so an extent of 16384 keeps a full tile of headroom inside
    `int16`; the deepest zoom is 16, with a quantum of one pixel at the camera limit of zoom 21.
40. All six experiments run before stage 1, on throwaway inputs where Kiln does not yet make what they need: label
    candidates from today's store with boxes from advance widths, one height file, a throwaway splitter.
41. The manifest and glTF are read with `serde_json`, already in the repository and from `serde`'s author.
42. Replaces 34: there is no style tool. Mosaic is a renderer; apps make their styles and iterate on them through
    the SDK however they like. Agents look at the map through the quality tools (Render, Compare, Look).
43. Replaces 35: no `classes_at` query. It existed only for the style tool, which decision 42 removed; the map
    reports a tapped place, never what is drawn under it.
44. Replaces 40: no experiments before stage 1. Precision on one sphere, headless pixels, wgpu's WebGL2 features and
    rendering in a web worker are known facts, checked online; labels decided ahead of time and raised terrain are
    settled by their own stage's code; speed on the floor devices is measured in stage 2. No throwaway code at all.
