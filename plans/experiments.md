# The experiments

Status: proposed, awaiting MOY one decision at a time. Governs: the six risky ideas, each proved or disproved by the
smallest thing that settles it, before stage 1 (decision 40). Depends on: `pipeline.md`, `mosaic.md`,
`tessera.md`, `ground.md`, `numbers.md`.

Rules for all six (decisions and `mosaic.md`):

- The smallest thing that validates the idea, pass or fail; never a build-out.
- Code lives in `experiments/`, outside the workspace. It is the one exception to no throwaway code, and is deleted
  once its result is recorded here.
- Each result is recorded under its experiment: date, devices, figures, pass or fail. A fail goes to MOY with what
  it means for the design, as a decision stated over the four trade-offs.
- Targets are the floor devices and numbers of `numbers.md`.

All six run before stage 1, as the first things in the building session (`pipeline.md`, Before building), on
throwaway inputs where Kiln does not yet make what they need.

## X1. One sphere at street-level precision

**Idea.** `f64` placement of each tile relative to the camera on the CPU, `int16` tile-local positions in the shader,
is exact enough from orbit to a crosswalk on one sphere.

**Smallest test.** A few hand-made zoom-16 tiles of squares and lines, drawn at the camera zoom limit at three
places: the equator at 0°, 179.9° E across the antimeridian, and 84° N. A scripted slow pan and a zoom from orbit to
the limit and back.

- **Pass:** no visible vertex jitter during the pan (under 0.1 pixel frame to frame against the CPU reference); no
  gap or overlap on any shared tile edge at any zoom; the orbit-to-street zoom is smooth with no jump at any zoom.
- **Fail:** any of those.

## X2. Label visibility decided ahead of time

**Idea.** The range builder decides from each tile's candidates, ahead of any frame, the zoom range over which each
label is visible, so labels never flicker and never depend on which tile arrived first.

**Smallest test.** One dense city's label candidates from today's Kiln store, with text boxes from the fonts' advance
widths, zooms 10 to 18, built into ranges; then a recorded zoom
tour and a tilted fly-over.

- **Streaming order:** with the same tiles available, the tour run with arrival shuffled 100 ways shows the same
  labels in every frame.
- **Tile edges:** no label is duplicated across a tile edge or zoom, and none is dropped by both sides.
- **Tilt and heading:** at headings 0°, 45° and 90° and tilts 0°, 45° and the maximum, no two visible labels overlap
  on screen, and visibility still follows the ranges.
- **Zoom:** in one continuous zoom, each label changes visibility at most once each way.
- **Cost:** range building runs off the frame; per tile it takes at most 5 ms on the Android floor.
- **Pass:** all five. **Fail:** any of them.

## X3. Identical pixels from the headless renderer

**Idea.** The headless renderer gives exactly the pixels the device draws, so Render and Compare are trustworthy.

**Smallest test.** One scene of an area, a line and a text run, drawn windowed and headless.

- **Pass** (`numbers.md` N12): run to run on one machine and backend, headless pixels are identical; headless
  equals windowed on the same backend; Metal, Vulkan, WebGPU and WebGL2 agree within the Compare tolerance, the
  phones' windowed frames included.
- **Fail:** any of those.

## X4. wgpu holding up on phones and on WebGL2

**Idea.** One wgpu renderer, with shared geometry buffers, about one draw per layer and style tables as data
textures, meets the frame targets on the floor devices, WebGL2 included.

**Smallest test.** A synthetic city scene sized to a real zoom-16 view (vertex and draw counts from today's Kiln
output), at maximum tilt, with a glyph-heavy label layer and every vertex reading `ground_height`. The full expected
pipeline count is built at startup. It runs on the iPhone and Android floors and in WebGL2 in Safari and Chrome.

- **Pass:** the `numbers.md` N2 frame targets during a scripted pan; pipelines built within the N4 first-frame
  target; every feature the design needs works on WebGL2 (integer texture fetch, instancing, data textures, index
  rebasing).
- **Fail:** any of those.

## X5. The engine off the page's main thread on the web

**Idea.** On the web the engine runs in a worker with an `OffscreenCanvas`, as it runs on its own threads on the
phones, so the page's work never stalls the map.

**Smallest test.** The X4 scene in a worker that paces its own frames from the worker's animation frame, touches
forwarded raw from the page, on WebGPU and WebGL2, in Safari and Chrome on the desktop and phone floors. The page
blocks its main thread for 500 ms during a fling.

- **Pass:** the fling's animation keeps its N2 targets while the page is blocked; once the page is free, a new touch
  meets the N2 web touch latency; the same engine code runs in every browser.
- **Fail:** any of those.

## X6. Raised terrain at street precision

`ground.md` G8.

**Smallest test.** First a synthetic ridge across a mixed-resolution tile boundary, then one hilly city: a ground
pyramid from one height file, one road and park set split by a throwaway splitter following the draped rule, drawn on the sphere with ancestor
ground and stitching.

- **Pass:** no cracks at any tile edge or zoom mix; no point of a draped triangle, interiors included, off the ground
  beyond the vertical error budget (`numbers.md` N6), sampled during morphs too; stable through a zoom tour; draped
  layers grow by at most twice their vertices from splitting.
- **Fail:** any of those.
