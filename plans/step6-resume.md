# Step 6: where it stands, for the next session

Written on 28 November 2026 when MOY asked to stop. It is a note, not a plan: the plans it names decide. Read
`AGENTS.md`, `plans/mosaic.md`, then `plans/step6.md` "Settled with MOY" (items 1 to 11), then this.

## Where

- Repository `/Users/moguzy/Projects/map-baker`, branch `renderer/mosaic`, local only, never pushed. `main` is
  untouched. Not a worktree.
- First commands: `git status --short && git log --oneline -5`. The tree should be clean.
- Server: `ssh -o BatchMode=yes playbox`. Tree `~/Projects/.worktrees/map-baker/step6` (a plain copy; refresh with
  `rsync -a --delete --exclude target --exclude .git --exclude 'tools/viewer/tiles' --exclude scratch ./ playbox:Projects/.worktrees/map-baker/step6/`,
  build with `cargo +1.100.0 build --release --bin kiln`, run `./target/release/kiln run examples/<job>.toml`).
  Stores in `~/.kiln/stores/`, elevation in `~/.kiln/elevation/`, Daylight's files in `~/.kiln/landcover/`. One
  `kiln` at a time (`pgrep -x kiln`); never on the Mac.
- Kept outside git, in the ignored folder `work/step6/`: Apple's captures (`apple/a01` to `a21`), the light
  baseline stills (`light-before/`), the view list of the picture checks (`views.sh`), the latest pictures
  (`pictures/`), and a tile label dump program (`dump/`, built outside the repository against the workspace
  crates). The session scratchpad the plans name may be gone; use these copies.
- Archives on the Mac, `tools/viewer/tiles/`: `world.pmtiles` 228,374,326 bytes, `rome-region.pmtiles`
  138,324,633, `rome.pmtiles` 23,090,686, baked at `50838be`.

## Built, checked and committed

- Relief, stars and atmosphere (`plans/step6.md`): static checks, server bakes with tile and seam checks,
  `mosaic shot` pictures.
- Land cover from Daylight (`plans/step6-landcover.md`): static checks, world and Rome bakes, pictures.
- Labels and hierarchy, pieces K, M, A, P, S and M5 (`plans/step6-polish.md`): static checks, bakes, 62 stills
  against the earlier audit and Apple's captures.
- `mosaic shot` prints a frame time; the light baseline is in `plans/step6-light.md` "The baseline".
- The review of `8b9303b..2a7f84f` ran once and its follow-up pass is in at `092f2e0`: 40 tests pass.

Not run for any of step 6: the web viewer on WebGPU and WebGL2, the iOS simulator, the Android emulators.

## Left, in order

1. **The follow-up pass is in** (`plans/step6-followup.md` "Done"), except that fix 4 has not been seen on real
   data: the next ingest of Rome's region (item 3 brings one) must shrink the store by about 127 MB with every
   label count unchanged.
2. **Light on buildings** (`plans/step6-light.md`, pieces L1 and L2, one Opus Build agent). MOY chose the full
   occlusion. It owns `style.rs`, `light.rs`, `gpu.rs`, `shader.wgsl`, `map.rs`, `look.rs` and the `[light]` part
   of `examples/look/style.toml`; nothing else edits those beside it.
3. **Points of interest** (`plans/step6-polish.md` piece Q). MOY allowed the 27 MB download and the eight kinds. It
   edits `examples/green-menu.toml`, `examples/look/style.toml`, `tools/look/make.swift` and the `place.point`
   lines of `crates/settings/defaults/ingest.toml`, then ingests and bakes Rome on the server.
4. **Natural Earth** for city importance and for ocean, continent, sea and range names (`plans/step6-names.md`):
   see "At the stop" for the plan's state. MOY allowed the download. Sea and range names from Natural Earth serve
   the globe; Overture's serve regional zooms inward.
5. **Lakes, rivers and major roads at country zooms**, from Overture only, proven on Rome's region
   (`examples/green-menu.toml` at zooms 4 to 8). Not planned yet. No second source: "Settled with MOY" item 11.
6. **Land cover tolerance: done** (`plans/step6-landcover.md` "Question 2, closed by measurement"): 0.5 px, 12.5 MB
   pictures. If nothing visible changes it saves about 15 MB and half of the 34 s the layer added; then it is
   built without a question. The coast clip (question 1) stays unbuilt; no picture showed a spill worth it.
7. **Small audit items**, not started: pins overlapping each other and uneven digits in count bubbles; beads where
   motorways join; a dashed line along the Tiber; the maritime border class split by level.
8. **Closing the step**: one final bake of the three jobs; the device round of `plans/step6.md` "Verification";
   one Review of the chunks built after `2a7f84f` and one Follow-up; then the sign-off, which updates
   `plans/tessera.md`, `plans/look.md` and `plans/mosaic.md` as `plans/step6-followup.md` "For the sign-off" and
   each plan's own "For the sign-off" list.

## To tell or ask MOY

One at a time, briefly; ask for attention first.

- **Relief sharpness.** Ours is 2 to 3 times coarser than Apple's. Finer relief (world relief to zoom 7, or 512
  cells, or Mapterhorn's land tiles, about 280 MB to fetch) costs archive bytes; measure before asking.
- **Deflate level.** Measured before land cover: the default level bakes 31% faster for 0.8% more archive.
- **Tell at the sign-off** (the main session's choices): the reworked palette's values; relief to zoom 10 in
  `green-menu`; the depth tint follows height, not water (the Dead Sea tints); dependencies named as countries,
  small ones from zoom 4; tinted light; the rename of `OvertureType` to `DataType`; no coast clip; the three tests
  chosen under "choose minimal".
- **Daylight's licence** is unclear and the file is a frozen 2020 snapshot; ESA WorldCover's coarse overviews are
  the lasting source (`reports/Datasets for a richer basemap.md`). Whether baked tiles from Overture's ODbL themes
  are a derived database needs counsel.
- Measuring label data read about 0.5 GB from Overture over the network; told to MOY.

## Known gaps seen in the pictures

- San Jose shows before San Francisco at zoom 3.5, and Jacksonville and Columbus before Miami and Atlanta: item 4.
- No ocean, continent or range names on the globe: item 4.
- No lakes or rivers in the world tiles: item 5.
- Oakland never shows beside San Francisco at zoom 6; Apple leaves it out there too.
- Long landmark names wrap to five lines under tilt; "ROMA I" shows as a district.
- Land cover's built-up grey and crop yellow are duller than Apple's; MOY has not commented on the colours.

## At the stop

- HEAD is the commit that adds this note, on `renderer/mosaic`; the code is at `092f2e0`. Format, clippy on the
  workspace and the wasm target, and 40 tests pass there.
- No agent, bake or background command is running. Nothing runs on the server. The in-app preview server
  `viewer` (port 8765) and the iOS simulator "Mosaic iPhone 17" may still be up; they hold no work.
- The Rome archives on the server were baked again at `092f2e0` (label counts unchanged); the Mac's copies are from
  `50838be` and differ by a byte or two in size. The final bake of item 8 replaces all of them.
- **`plans/step6-names.md` is written but not yet read by the main session.** Read it before building. Its report
  said: Natural Earth 5.1.2, three ZIP files, 5,790,270 bytes (measured), kept in `work/step6/ne/data/`; 98% of
  its places carry a wikidata id; with it San Francisco, Seattle, Miami, Atlanta and San Diego become first-tier
  cities and Jacksonville and Columbus second-tier. Its three questions are open: the ZIP files with our own small
  reader (5.8 MB) against the unzipped files (61.9 MB); matching by wikidata id only or also by name; Natural
  Earth's zoom for every matched city or only the larger ones. It also lists errors in Natural Earth's own names
  (the Apennines, "North" and "South" missing from the oceans, the Gulf of Mexico).
- The single next step: read `plans/step6-names.md`, then start item 2 (light) and item 3 (points of interest),
  which share only `examples/look/style.toml`: give that file to one of them at a time.
