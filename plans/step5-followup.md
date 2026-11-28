# Step 5: follow-up

The one Follow-up pass for build step 5, after the review of `0686ad4..c6f3cc8` and the checks on the Mac, the
web, the iOS simulator and the Android emulators. It serves `plans/step5.md`; where this file changes a rule of
that plan, this file is the newer one.

## Agreed by MOY

On 28 November 2026:

- Tests 1, 2 and 3 are all written. MOY: "yes write all three".
- Fixes 1 to 9 are all made in the same pass. That is the main session's order, told to MOY and not objected to:
  they are bugs and tidying with no trade-off.

## Done

The pass is in, on 28 November 2026. All nine fixes are closed and tests 1, 2 and 3 are written.

- Checks after it: format, clippy on the workspace and the wasm, iOS simulator and Android targets, 37 tests and
  the TypeScript build pass. No bake output changed, so the archives stay.
- Test 3 was written first and panicked on the old reader ("attempt to multiply with overflow"); it passes now.
- Fix 2, run through the review's probe: both fingers up or down at 2, 6, 12 and 20 points an event tilt and do
  not pan (12 and 20 panned before). A pinch zooms, a sideways pan pans, one finger up and one down turns and
  zooms. One finger moving alone starts a pinch or turn after 24 points, where it was 8.
- Fix 5 and 6, seen: Rome at zoom 17 and 60 degrees draws the same raised tiles and triangles; 1.18% of pixels
  differ, along shadow edges. The world at zoom 4.5 is byte-identical.
- After the pass the main session cut the step's remaining comments of more than one line to the code rule.
- Rechecked in the viewer after the pass: WebGL2 and WebGPU both draw the tilted city with pins on top, and
  fetch `tree.glb`. The pane was hidden, so nothing was timed.
- Left as it is: the model reader takes a negative or fractional offset or count as 0. It cannot overflow, and a
  count of 0 is refused.

## What the checks showed

Run on 28 November 2026 at `c6f3cc8`.

- Mac: `cargo fmt --all --check`, clippy with `-D warnings` on the workspace and on the wasm, iOS simulator and
  Android targets, and `cargo test --workspace` (35 tests) pass. `Cargo.lock` gained no package.
- Server: the `rome-region` ingest fetched 160,687,882 bytes, so total downloads are 10.08 GB. The store is 377 MB
  with 1,098,697 buildings, 3,300 building parts and 68,294 trees. The three bakes pass every tile and seam check:
  `world.pmtiles` 20,762,423 bytes, `rome-region.pmtiles` 136,344,385 (92.0 MB before) in 19.2 s,
  `rome.pmtiles` 22,272,374 (12.5 MB before) in 3.6 s.
- `mosaic shot`: Rome's centre at zooms 15, 16 and 17 and tilts 0, 45 and 60 draws buildings with outward walls,
  walled courtyards, shadows to the south-east on the ground and on lower roofs, trees standing and lit, and
  names and pins on top. No wall stands along a tile edge. The world at zooms 2 and 4.5 is byte-identical to
  before the drawing piece. A 60-degree view of Rome draws 230,000 to 420,000 raised triangles against the
  2,000,000 budget, and takes about 5 ms a frame on the Mac, of which shadows are 1 ms.
- Web: WebGPU and WebGL2 both draw buildings, trees and shadows; a shift-drag tilts, and pan and zoom work. The
  wasm module is 6,692,694 bytes, 2,117,301 gzipped (step 4: 6,496,611 and 2,047,684).
- iOS simulator: the demo draws the tilted city on Metal at tilts 0, 55 and 60.
- Android emulators: both draw it, on Vulkan (36) and GLES (37). `libmosaic_android.so` is 6,276,080 bytes
  stripped (step 4: 6,133,048).

Seen and left as they are:

- Shadow edges step by 2 to 3 pixels up close. At the style's strength of 0.35 they are mild. Fix 5 makes the
  texels finer.
- Cast shadows stop 2 eye-distances from the centre, short of the far corners of a 60-degree view. The fade
  hides the cut; the review could not see where it is.
- Overture gives no height for 36% of Rome's buildings, which stand at the profile's 9 m.
- Villa Borghese holds few trees in Overture.
- A camera at zoom 15 takes zoom 14 tiles under tilt, which hold only buildings of 400 m² and more, and no trees.
- Not proven: the two-finger tilt on a touch screen. No tool here drags two fingers. Its logic was run directly
  (fix 2).

## As built

Where the build differs from `plans/step5.md`, or adds to it:

- A wall's normal is `cross(n, pb - pa)`; the plan's order points inward.
- Models cull back faces with a counter-clockwise front, as glTF winds them; roofs and walls use clockwise.
- `View::cover_at(z)` serves the pins' fixed grid.
- `RAISED_M` lifts a tile upward in each side test. Straight down it adds nothing.
- Tiles below zoom 3 are taken at the plain zoom. `sees` also tests a 5 by 5 grid of the tile's own ground, so a
  60-degree view of Rome at zoom 16 takes 23 tiles and not 58. The cover is tried at most four times.
- Shadow texels snap against a grid of 360/4096 degrees. The shadow map is made when a raised layer first draws.
- The ground shade binds an empty group 1. Group 1 tables are read by the vertex stage only.
- Model rows are sorted by model, y, x, then turn and size.
- A building wall lying on a store-cell edge is read from the neighbouring cell (`walls_beyond`), so each wall is
  kept once. `building_part` also ingests `is_underground`.
- `Report::Model` reads "model tree.glb: missing" or "model tree.glb: " and the reason.
- The demos open Rome's buildings only with their `rome.pmtiles` argument; the default world archive has none.

## Fixes

Line numbers are at `c6f3cc8`.

1. **A hostile model file panics.** `crates/mosaic/src/model.rs:298-311`, `:329-335`, `:153-156`: offsets and
   lengths from the file are added and multiplied unchecked. Every one is made with `checked_add` or
   `checked_mul`, and a count that cannot fit the buffer is refused first.
2. **A quick two-finger tilt is taken as a pan.** `crates/mosaic_sdk/src/input.rs:126-140`: the first finger
   passes the slop before the second has moved, and the pair is decided as free. While the deciding finger's own
   move is vertical and the other has moved less than 4 points, the pair stays undecided, for at most three
   times the slop. A sideways move, or the two moving apart, decides at once as today.
3. **A late model answer outlives a new look.** `crates/mosaic/src/map.rs:199-214`: `set_model` keeps a file only
   when it was asked for.
4. **A mirrored model draws inside out.** `model.rs:110-128`: with a negative determinant each triangle's last
   two indices swap.
5. **Shadow texels are larger than needed.** `crates/mosaic/src/light.rs:79`: the box's sides round up to a
   quarter of an octave, not a whole one.
6. **The shadow box is deeper than needed.** `light.rs:98`: the rise is `RAISED_M * sin(el)`, not `/ sin(el)`.
   `plans/step5.md` "Light and shadow" has the same slip.
7. **The roof seam key is written three times.** `crates/bake/src/seams.rs:636`, `crates/bake/src/unit.rs:615`
   and `crates/tessera/src/seam.rs`: one function on `tessera::VolumeCorner` serves all.
8. **Comments** go where they are inside a function body or longer than one line: `crates/bake/src/rule.rs:59`,
   `task.rs:27-32`, `unit.rs:121`, `:999-1000`, `volume.rs:22-23`, `:43-45`, `points.rs` (`models`, `find`), the
   bake struct-field notes, and `crates/tessera/src/check.rs:115`.
9. **The tile cover allocates per tile.** `crates/mosaic/src/camera.rs:364`: the 25 points are a stack array.

## Tests

Proposed by the review. Each carries one line saying why it exists.

1. A volume layer and a model layer in Tessera's existing golden-bytes test (`crates/tessera/src/codec.rs`): the
   byte layout is the contract between Kiln and Mosaic.
2. `Decoder::decode` on volume and model bodies that are cut short, carry huge counts, an index out of range or a
   wall on the last corner returns an error (`crates/tessera`): tiles arrive over the network and must never
   panic.
3. `model::read` on a huge accessor count, wrapping byte offsets and an oversized chunk length returns an error
   (`crates/mosaic`): model files arrive over the network, and a panic ends the app.

## Verification

Run once, after the fixes are in. Everything is headless.

- Mac, by the Follow-up agent: the static checks of `plans/step5.md` "Verification" item 1; the review's gesture
  probe run again with quick and slow drags; one `mosaic shot` of Rome at zoom 17, tilt 60, against the same
  shot before the pass.
- No bake changes its output, so the archives stay as they are.
- Then, by the main session: one launch of the viewer on each backend.
