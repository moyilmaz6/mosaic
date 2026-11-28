# Step 4: follow-up

The one Follow-up pass for build step 4, after the review of `a574059..432c43a` and the checks on the Mac, the web,
the iOS simulator and the Android emulators. It serves `plans/step4.md`; where this file changes a rule of that
plan, this file is the newer one.

## Agreed by MOY

On 28 November 2026:

- Fixes 1 to 19 are all made, in one pass. MOY: "yes fix all of them".
- Tests: MOY left the choice to the main session: "choose something minimally sufficient". Chosen by the main
  session: tests 2 and 3. Test 2 is a label layer added to Tessera's existing golden-bytes test, not a new one.
  Test 1 is not written, since every bake already runs that check on every label. Test 4 is not written, since
  the release sits in one `Drop`.
- Fix 20, the Mongolian vertical script, is built properly. MOY: "yes do it properly". If the render disappoints,
  the main session brings it back to MOY; nothing is left out without MOY's word.

## Done

The pass is in at `2156051`, on 28 November 2026. All 20 fixes are closed and tests 2 and 3 are written.

- Checks after it: format, clippy on every target, 35 tests, the three SDK builds and both demo builds pass. The
  three bakes pass: `world.pmtiles` 20,736,981 bytes, `rome-region.pmtiles` 92,031,104, `rome.pmtiles` 12,468,940.
- Seen after it: with the order English, Turkish, Ukrainian every country name is English, on `mosaic shot`, the
  web (both backends), the iOS simulator and the Android emulator. No name passes the globe's edge. Panning a screen
  at zoom 17 brings street names. A touched `style.toml` leaves no script missing. Mongolia's traditional-script
  line is a column under "Монгол улс". The iOS demo stayed up in five launches in a row.
- Fix 3: no change. The ring at the start of Myanmar's name is the letter's own form (medial ra around မ), not a
  shaping fault.
- Fix 5: no cause found in the code, and the exit did not happen again.
- Fix 12, as built: repeated positions are keyed by their offset from the anchor, so a parent and child tile share
  keys for one candidate. A key shared across different anchors would need the anchor's along in the tile.
- Fix 18, as built: a label waiting for glyphs holds its place; one waiting for a font has no box yet and holds
  none.
- Added on the way: `Shape::Later` beside `Waiting` (fix 8), and a line break where a word changes between
  Mongolian and another script (fix 20).

Settled by MOY on 28 November 2026: the place names of disputed areas show and only the claim notes are left out,
by a short hand-kept list in the profiles. MOY: "we can do the middle column". As built:

- The profiles leave out a country-level point under the code `XB` ("Extent of Japanese claim at Liancourt Rocks")
  or `XZ` ("No man's land"). Overture 2026-11-18.0 has no other note among its 21 user-assigned codes. Hiding
  "No man's land" is the main session's reading of "claim notes", not MOY's word.
- Every other one shows as a place: Kosovo, the Gaza Strip, the West Bank, the Golan, the southern Kurils,
  Senkaku, Spratly, Paracel, Abu Musa, Tunb, Bir Tawil, Abyei, and the Demchok, Barahoti, Nilang-Jadhang and
  Gue-Kaurik areas.
- Found on the way and fixed, chosen by the main session: Kiln's cut of 8 names per 64 pixels dropped most country
  names at zooms 4 and 5 (51 of 210 at zoom 4), since a country carries no prominence and ranked below every town.
  The profiles' `rank` now puts countries first. After it 217 countries are in the tiles at zooms 4, 5 and 6.
- The three bakes pass: `world.pmtiles` 20,762,424 bytes, `rome-region.pmtiles` 92,031,631, `rome.pmtiles`
  12,469,302. Seen with `mosaic shot` in English: "West Bank", "Gaza Strip" and "Golan Subdistrict" show at zoom
  6.8, "Iturup" and "Shikotan" east of Hokkaido, and no claim note anywhere.

Not proven:

- On the Android 37 emulator, which draws with GLES, road edges at Rome zoom 16 are ragged with white specks. The
  same view is clean on the Android 36 emulator (Vulkan), the iOS simulator and WebGL2, and it looked the same
  before this pass, so it is not from the fixes. Whether a real GLES phone shows it is not known.
- The viewer's first picture takes two seconds or more in the hidden in-app browser, whose frames are throttled.
  Not timed in a visible browser.

## What the checks showed

Run on 28 November 2026 at `432c43a`.

- Mac: `cargo fmt --all --check`, clippy with `-D warnings` on the workspace and on the wasm, both iOS and the
  Android targets, and `cargo test --workspace` (34 tests) pass.
- Server: the three bakes pass with seam and label checks on. `world.pmtiles` 20,728,311 bytes,
  `rome-region.pmtiles` 92,028,903, `rome.pmtiles` 12,468,244.
- `mosaic shot`: every view of `plans/step4.md` "Verification" item 3 renders. Arabic is joined and reads right to
  left, curved names follow roads and the Tiber and are never upside down at bearings 0, 45 and 160, shields carry
  their numbers, venue names sit under their pins and map names give way. Two renders of one view are
  byte-identical. Rome at zoom 16 in `ja`: 1.4 ms shaping, 2.6 ms making glyphs, 0.4 ms placing.
- Web: WebGPU and WebGL2 draw the same. Nothing throws. Fonts load as scripts appear: a world or Rome view fetches
  0.4 to 1.3 MB of fonts and never the CJK file. The wasm module is 6,496,611 bytes, 2,047,684 gzipped (step 3:
  4,643,532 and 1,404,545).
- iOS simulator: all views draw on Metal. With a look that has no fonts, names draw in SF and Hiragino, read from
  the system's font files.
- Android emulators: all views draw, on Vulkan (36) and GLES (37). With a look that has no fonts, names draw in the
  system's fonts. `libmosaic_android.so` is 6,131,544 bytes.

Known and left as they are:

- Overture's river lines carry almost no translated names, so the Tiber reads "Tevere" in every language.
- A peak's height is a bare number, with no unit.
- Shields look the same by night as by day.
- `mosaic shot --device-fonts` picks odd fonts on a Mac, by file-name order.
- The grey checkerboard at Termini station is step 2's rail platform fill, not part of this step.
- Not proven: anything on a real phone; device fonts for scripts other than Latin, Cyrillic and Japanese on iOS;
  the fade of a path label that stops fitting (code only, `mosaic shot` renders settled views).

## Fixes

Line numbers are at `432c43a`.

From the checks:

1. **A name equal to the local name stops the language order.** Kiln does not store a language's name when it
   equals the local name, so Mosaic takes that language as missing and goes on to the next one: with the order
   English, Turkish, Ukrainian, "Canada" shows as "Kanada" and "Mali" as "Малі". New rule: in a language column an
   empty text means "the same as the local name". Tessera's check allows an empty text there (and only there),
   Kiln writes it, and Mosaic stops at it and shows the local name, shaped with the matched language. The three
   archives are baked again.
2. **Names hang past the globe's edge.** A label whose box reaches beyond the globe's disc does not show
   (`crates/mosaic/src/labels/`).
3. **Myanmar's name starts with a ring-shaped glyph.** Find out whether it is a dotted circle from the shaper (a
   run split or a wrong script tag in `crates/mosaic/src/text/shape.rs`) and fix the cause.
4. **A claim note shows as a place.** "Extent of Japanese claim at Liancourt Rocks" and names like it are division
   points that are not places. `examples/land.toml` and `examples/green-menu.toml` leave them out of `places`.
5. **The iOS demo once ended on the home screen** right after launch at Rome zoom 13 in `ja`, with no crash
   report, and not again in three more launches. Look for a launch race in `sdk/swift` and the demo; report what is
   found, and change nothing without a cause.

From the review:

6. **A reloaded look keeps old fonts and icons, and on the web a font can wait forever.** `Map::set_style` resets
   the look's font state (`text/fonts.rs:173-189` slots, `fonts_asked`, `devices_asked`), `Labels.icons` and the
   pins' icons, so the new style asks again. Swift and Kotlin drop an answer from an older look, as TypeScript does
   (`mosaic.ts:430,453`, `MapView.swift:378-410`, `MapView.kt:367-420`).
7. **Panning never starts a placement pass** (`labels/mod.rs:189-205`, `:500-507`). A pass also runs, at most every
   0.25 s while moving, once the view has moved by more than the margin since the last pass.
8. **Waiting for the frame budget and waiting for a font look the same** (`text/mod.rs:161-163`,
   `labels/mod.rs:450-453,504`, `map.rs:342-346`). The two are told apart; only a budget wait asks for frames.
9. **A full glyph atlas makes shown labels vanish** (`text/atlas.rs:96-110`, `labels/mod.rs:1015-1018`). A shown
   label that is not whole asks for another frame, and a layer used in the last drawn frame is not evicted: new
   glyphs wait instead.
10. **Label icons keep an atlas position the next icon load moves** (`pins.rs:249-269`, `:227`,
    `labels/mod.rs:311-315,958-971`). A label keeps its icon's name and reads its place at draw time.
11. **Kotlin cannot read look fonts from compressed assets** (`Source.kt:40-43`). When `openFd` fails, the bytes are
    read into a direct buffer.
12. **Street names cross-fade when a parent tile is swapped for its child** (`labels/mod.rs:603-641`). Repeated
    positions are keyed by their absolute place along the line, not by a count from the tile's anchor.
13. **The anchor spacing formula is written twice** (`crates/bake/src/bind.rs:830-836`,
    `crates/mosaic/src/labels/mod.rs:162-169`). One function in `tessera`, beside `spacing_px`, serves both.
14. **Icon names are not checked as font file names are** (`style.rs:576` against `:501-525`). The same check runs
    on both, so a name cannot leave the look folder.
15. **Comments** go where they are inside a function body or longer than one line: `crates/bake/src/bind.rs:402`,
    `:611`, `crates/bake/src/task.rs:381`, `crates/bake/src/paths.rs:20-21`, `:123-125`, `:356-357`,
    `crates/mosaic/src/labels/mod.rs:614`, `:893`, `crates/mosaic_ios/include/mosaic.h:11-12`.
16. **`name_script` is no longer made** (`crates/profile/src/names.rs` `expand`), against "Settled with MOY" 5 of
    `plans/step4.md`. It is made again as before.
17. **Dead code**: the rank branch of `crates/bake/src/order.rs:19` can never run, and `cols.sort_column()` is a
    leftover name.
18. **A waiting label of high priority holds no place** (`labels/mod.rs:710-714`), so a lesser one takes it and is
    swapped out a pass later. A waiting label reserves its box.
19. **Small ones.**
    - A venue title with a control character is refused in `pins_from_columns`, as Tessera refuses one in a map
      name.
    - A venue name that is fading out is not tappable (`labels/mod.rs:949-951`).
    - `Labels.known` no longer grows without bound (`labels/mod.rs:437,1052`).
    - `mosaic shot`'s device fonts keep only the files they use (`crates/mosaic_cli/src/main.rs`
      `DeviceFonts::find`).
    - The TypeScript SDK encodes a font's file name in its URL (`mosaic.ts:423`).

Added by MOY's choice:

20. **Mongolian vertical script.** Mongolia's local name carries a second line in the traditional script, and so do
    places in Inner Mongolia. The script is written top to bottom, and today those lines draw as sideways glyphs.
    - A line of a point label or a venue name whose text is in the script `Mong` is shaped as it is now and drawn
      as a column: the whole line turned a quarter turn clockwise, so it reads top to bottom.
    - A name's lines stack as before; a column takes its turned width and height in the box, so collision,
      `padding` and icon sides hold. A wrapped Mongolian line becomes columns side by side, left to right.
    - Path labels do not change: they already follow their line.
    - The cause of the clipped look in the first renders is found and fixed on the way.
    - Checked with `mosaic shot` of the globe over Mongolia at zooms 2 and 4 with no languages.

## Tests

Proposed by the review. Each carries one line saying why it exists.

1. Two stroke rows with the same GERS id, each with a run starting at along 0, get different candidate ids
   (`crates/bake`): it is the one-candidate-one-tile contract, and it broke once in this step.
2. A label layer with a path, two language columns and a code encodes and decodes to itself, and its bytes match a
   fixed layout (`crates/tessera`): it is the wire format Kiln and Mosaic share.
3. `Decoder::decode` on cut-short and corrupted label bodies returns an error and never panics (`crates/tessera`):
   Mosaic decodes tile bytes fetched over the network.
4. `mosaic_set_font` and `mosaic_set_device_font` call `release` exactly once on every path (`crates/mosaic_ios`):
   it is the memory-safety promise of the C header.

## Verification

Run once, after the fixes are in. Failures are fixed in one pass before anything runs again. Everything is
headless.

- Mac, by the Follow-up agent: the static checks of `plans/step4.md` "Verification" item 1.
- Server, by the Follow-up agent: the three bakes, one at a time, then the archives copied to the Mac.
- Then, by the main session and one subagent per platform: `mosaic shot` of the globe with the language order
  `en,tr,uk` (no name in Turkish or Ukrainian where English equals the local name), of the globe's edge, and of
  Rome at zooms 13 and 16; the viewer with a `style.toml` change while a font loads, and a pan of one screen at
  zoom 17; one launch each of the iOS and Android demos.
