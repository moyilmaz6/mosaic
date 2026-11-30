# Step 6: where it stands, for the next session

Written on 28 November 2026 when MOY asked to stop; brought up to date on 29 November 2026, after the polish round. It is a note, not a plan: the plans it names decide. Read
`AGENTS.md`, `plans/mosaic.md`, then `plans/step6.md` "Settled with MOY" (items 1 to 11), then this.

## Where

- Repository `/Users/moguzy/Projects/map-baker`, branch `renderer/mosaic`, local only, never pushed. `main` is
  untouched. Not a worktree.
- First commands: `git status --short && git log --oneline -5`. The tree should be clean.
- Server: `ssh -o BatchMode=yes playbox`. Tree `~/Projects/.worktrees/map-baker/step6` (a plain copy; refresh with
  `rsync -a --delete --exclude target --exclude .git --exclude 'tools/viewer/tiles' --exclude scratch --exclude work --exclude build --exclude .gradle --exclude MosaicCore.xcframework --exclude dist --exclude 'tools/demo/ios/out' --exclude 'tools/venues/out' ./ playbox:Projects/.worktrees/map-baker/step6/`,
  build with `cargo +1.100.0 build --release --bin kiln`, run `./target/release/kiln run examples/<job>.toml`).
  Stores in `~/.kiln/stores/`, elevation in `~/.kiln/elevation/`, Daylight's files in `~/.kiln/landcover/`. One
  `kiln` at a time (`pgrep -x kiln`); never on the Mac.
- Kept outside git, in the ignored folder `work/step6/`: Apple's captures (`apple/a01` to `a21`), the light
  baseline stills (`light-before/`), the view list of the picture checks (`views.sh`), the latest pictures
  (`final/`, shot at the commit that holds this note), and a tile label dump program (`dump/`, built outside the repository against the workspace
  crates). The session scratchpad the plans name may be gone; use these copies.
- Archives on the Mac, `tools/viewer/tiles/`: `world.pmtiles` 222,974,215 bytes, `rome-region.pmtiles`
  148,322,264, `rome.pmtiles` 24,544,150, baked at the commit that holds this note.

## Built, checked and committed

- Relief, stars and atmosphere (`plans/step6.md`).
- Land cover from Daylight (`plans/step6-landcover.md`), at 0.5 px tolerance in the world profile.
- Labels and hierarchy, pieces K, M, A, P, S and M5 (`plans/step6-polish.md`), and the review's follow-up pass
  (`plans/step6-followup.md`); its fix 4 is proven on Rome's store.
- Points of interest, piece Q (`plans/step6-polish.md` "What piece Q showed").
- Light on buildings, L1 and L2, tuned against Apple's tones, and loaded once on WebGL2 (`plans/step6-light.md`
  "What the build showed", "The values after tuning").
- Natural Earth, pieces K, S, E, V and the fix round (`plans/step6-names.md` "What the fix round showed").
- The polish round MOY asked for (`plans/step6-finish.md`): the palette, type and icons reworked against Apple's
  captures (`plans/step6-theme.md`); the line gap between moved names; disputed areas, capitals, maritime borders,
  rivers and main roads at regional zooms; road joins without beads, bubble digits, pins clear of bubbles;
  then pins merging on screen when tilted, the world's rivers and lakes from Natural Earth, streams, a SemiBold
  face, warm sunlit walls, the default Deflate level, and the world passing `verify`.

Each: static checks (format, clippy on the workspace and the wasm target, 40 tests), server bakes with tile and
seam checks, `mosaic shot` pictures. The device round ran on 29 November (`plans/step6-finish.md` "The device
round"): web on WebGPU and WebGL2, the iOS simulator and both Android emulators draw the five views.

## Signed off

MOY signed off step 6 on 29 November 2026: "Yes, I sign off step 6". He was told the three facts below and the main
session's own choices, which stand as the main session's, not his. `plans/tessera.md` (Relief, version 5),
`plans/look.md` (label entries, the light's new entries, relief, stars and atmosphere) and `plans/mosaic.md` (the
data line and the second-source rule) hold what was signed. All six steps of `plans/mosaic.md`'s build order are
signed off.

Told at the sign-off:

- Points of interest read 45 MB from Overture, not the 27 MB told. Overture's places carry no importance, so the
  Pantheon can lose its place to a lesser palace, and a bike shop tagged as a sight shows.
- Daylight's licence is unclear and the file is a frozen 2020 snapshot. Whether baked tiles from Overture's ODbL
  themes are a derived database needs counsel.
- The main session's choices: Natural Earth as ZIP archives with our own reader; the 0.9 confidence floor for
  points of interest; every palette, theme and light value; snow staying white at city zooms; the night street
  edge colours and stop zooms; the subtler ferry; the peak icon as a plain plate; small countries and capitals
  waiting; a pin near a bubble joining it; the screen pass for pins in flat views too; lake names at priority 78; a
  code on an icon without an outline; land cover at 0.5 px; only built-up ground kept from Overture's land cover,
  at zooms 9 to 13; rivers' 45 MB in the store; the river chunk copy left in place (review issue 10).

## Open, each MOY's to decide

- Real phones: deferred by MOY to the end. Device frame times and the GLES road edges wait for them.
- Dusk (a light between 0 and 1) has not been looked at.
- Seen and not ruled on: no centre line between the two sides of a dual carriageway; Overture names Bogotá
  "Bogotá ciudad"; a long bilingual name of a point of interest wraps to eight lines.
- Street zooms have been baked for Rome and its region only. A bake of all of Overture, and with it the `built`
  layer from the 109 GB world land cover, has not been run.
- The branch is local. Pushing or merging it is MOY's call.
- `AGENTS.md` "Future direction": the cube-sphere grid, built once Kiln and Mosaic work end to end.
- Bake times on the server swing with its heat (49 s cool, 75 s hot for the same world bake): measure it cool.

## At the stop

- The tree is clean at the commit that holds this note. No agent, bake or background command is running; nothing
  runs on the server. The in-app preview server `viewer` (port 8765) may be up; it holds no work.
- The server's tree `~/Projects/.worktrees/map-baker/step6` matches the commit that holds this note; its stores are current for the three
  jobs. The server restarted on 29 November around 11:35 (not by this work).
- Step 6 is closed. The next step is whatever MOY picks from "Open".
