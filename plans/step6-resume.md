# Step 6: where it stands, for the next session

Written on 28 November 2026 when MOY asked to stop; brought up to date on 29 November 2026, after the polish round. It is a note, not a plan: the plans it names decide. Read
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
  (`final/`, shot at the commit that holds this note), and a tile label dump program (`dump/`, built outside the repository against the workspace
  crates). The session scratchpad the plans name may be gone; use these copies.
- Archives on the Mac, `tools/viewer/tiles/`: `world.pmtiles` 217,337,279 bytes, `rome-region.pmtiles`
  139,324,368, `rome.pmtiles` 23,218,604, baked at `f0635ca`.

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
  rivers and main roads at regional zooms; road joins without beads, bubble digits, sunlit walls, pins clear of
  bubbles in a flat view.

Each: static checks (format, clippy on the workspace and the wasm target, 40 tests), server bakes with tile and
seam checks, `mosaic shot` pictures. Not run for any of step 6: the iOS simulator and the Android emulators; the
web viewer ran once, on WebGL2, for the light.

## Left, in order

1. **MOY's answers** to the questions under "To tell or ask MOY".
2. **Closing the step**: the device round of `plans/step6.md` "Verification"; one Review of everything built after
   `2a7f84f` and one Follow-up; then the sign-off, which updates `plans/tessera.md`, `plans/look.md` and
   `plans/mosaic.md` as each plan's "For the sign-off" list says.

## To tell or ask MOY

One at a time, briefly; ask for attention first.

- **Ask: Natural Earth question 2**, the eight important cities Overture gives no Wikidata id (Santiago, Lima,
  Monterrey, Kinshasa, Auckland, Guadalajara, Brasília, Perth; 591 of 7,183 ids unmatched in all): a name match
  within 25 km, or leave them on Overture's own population.
- **Ask: Natural Earth question 3**, small cities at the continent (`work/step6/names/final/cont.jpg`): every
  matched city from Natural Earth's zoom, as built, or only the larger ones.
- **Ask, from the polish round** (`plans/step6-finish.md` holds each one's measurements): a SemiBold face, a
  pinned font download, to close the type-weight gap; the world's rivers and lakes, about 27 GB to read from
  Overture; streams at zooms 12 to 15, 6.9 MB more in a region's archive; capitals placed before their country's
  name (16 to 22 more capitals, 11 to 28 fewer country names in a continent view); pins that pile up when tilted
  (regroup with tilt, or leave); Apple's warm walls (out of reach while a roof is exactly its colour); an icon's
  tint multiplying rather than replacing; Rome's municipi named as districts; Oklahoma City drawn as a first city.
- **Tell: points of interest** read 45 MB from Overture, not the 27 MB told; Overture's places carry no importance,
  so the Pantheon can lose its place to a lesser palace, and a bike shop tagged as a sight shows.
- **Tell at the sign-off** (the main session's choices): Natural Earth as ZIP archives with our own reader; the
  0.9 confidence floor for points of interest; the tuned light values; small countries and capitals waiting; the
  `label_only` settings flag; land cover at 0.5 px; every value of the theme pass; Antarctica and the disputed areas
  at tile zoom 6, a label cell of 32 up to zoom 3, the subtler ferry; a pin near a bubble joining it; a code on an icon drawn without an outline in the outline's colour; and the
  earlier list (the palette's values; relief to zoom 10 in
  `green-menu`; the depth tint follows height; dependencies named as countries; tinted light; `OvertureType` renamed
  `DataType`; no coast clip; the three tests chosen under "choose minimal").
- **Relief sharpness.** Ours is 2 to 3 times coarser than Apple's; finer relief costs archive bytes; measure before
  asking.
- **Deflate level.** Measured before land cover: the default level bakes 31% faster for 0.8% more archive. Bake
  times on the server swing with its heat (49 s cool, 75 s hot for the same world bake): measure it cool.
- **Daylight's licence** is unclear and the file is a frozen 2020 snapshot. Whether baked tiles from Overture's ODbL
  themes are a derived database needs counsel.

## At the stop

- The tree is clean at the commit that holds this note. No agent, bake or background command is running; nothing
  runs on the server. The in-app preview server `viewer` (port 8765) may be up; it holds no work.
- The server's tree `~/Projects/.worktrees/map-baker/step6` matches `f0635ca` in its profiles; its stores are current for the three
  jobs. The server restarted on 29 November around 11:35 (not by this work).
- The single next step: MOY's answers, then closing the step.
