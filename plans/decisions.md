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
