# The ground

Status: accepted by MOY (decision 25); G3 is an implementation choice. Governs: the ground everything sits on — its heights, how
they are sampled, how every kind is placed on them, ancestor and mixed-resolution ground, the camera and picking
against it, and the core's ground interface. Depends on: `pipeline.md`, `tessera.md`, `mosaic.md`, `data.md` D3,
decisions 20–22. Not covered: the numbers (grid sizes, height step, error budget: `numbers.md`), the
Relief module's shading look (`style.md`).

From the Codex and Fable end-to-end reviews (November 2026). Its amendments are made in `tessera.md`, `mosaic.md` and
`data.md`; experiment six goes into `experiments.md`.

## G1. Two surfaces: the ground and the seabed

- **The ground** is where things stand: land at its true height (below sea level where it is), every water surface
  flat at its own level (the sea at zero, a lake at its surface). It is a Relief layer, `ground`.
- **The seabed** is the depth of water below its surface, zero on land. It is a second Relief layer, `seabed`, and
  is only shaded under the water's look; nothing stands on it.
- So water fills, ferry lines and undersea names sit on the water surface, and the ocean-floor relief of the board
  is shading, as the reference visuals show. Open-ocean `ground` tiles are flat zero and byte-identical, so the
  archive stores them once; `seabed` ends at the zoom where its detail stops (`numbers.md`).
- Kiln builds both from the one merged height surface (`data.md` D3), with Overture's water as the mask.

## G2. The grid

- A Relief grid is (2ⁿ + 1)² samples on the tile's corners and edges; n per zoom is in the manifest.
- Every cell splits into two triangles along the same diagonal, south-west to north-east, everywhere and at every
  zoom. The ground's height inside a cell is linear on its triangle: one rule, used by Kiln, the CPU sampler and
  WGSL alike.
- **Same zoom:** neighbours share edge samples exactly (already in Tessera).
- **Across zooms:** every sample position of a tile is a sample position of its children, with the same decoded
  height. Kiln samples every zoom from the same surface at those points, so this holds by construction; Check
  validates it.
- Because every diagonal runs the same way, a coarse tile's triangle edges lie on its children's grid lines and
  diagonals. Geometry fitted to a fine grid (G3) is therefore exact on every coarser one.

## G3. Draped kinds: Area and Line

Areas and ordinary lines carry only x and y; Mosaic lifts each vertex to the ground.

- **Kiln splits** every draped triangle edge and line segment wherever it crosses a grid line or diagonal of the
  finest `ground` grid that tile's geometry is drawn over. Each piece then lies inside one ground triangle, so
  linear interpolation puts it exactly on the drawn ground: no road cuts through a hill, nothing floats. Kiln may
  merge pieces where the ground is planar across them.
- Line extrusion corners sample the ground at their own positions; the cut across a road's width stays inside the
  vertical error budget.
- Draped kinds draw on the ground in style order, without depth fighting: the ground's draw order is owned by the
  core, not by depth.

**An implementation choice (decision 25): how draped kinds meet the ground.**

| | Split geometry to the ground grid (above) | Draw flat kinds into a texture laid on the ground |
| --- | --- | --- |
| Efficiency | More vertices where the ground bends | A texture per visible tile; no extra vertices |
| Performance | One pass, as today | An offscreen pass per tile, redrawn when the style changes |
| Accuracy | Exact on the ground; lane marks crisp at maximum tilt | Blurs at grazing tilt; edges limited by texture size |
| Elegance | One rule shared by Kiln and Mosaic | Two paths: textures for flat kinds, geometry for the rest |

Recommended: split the geometry. Lane marks and crosswalks at maximum tilt are the bar, and the expensive step
happens once, in Kiln.

## G4. Placement: draped, raised and rigid

Three placements, nothing else:

| Placement | Who | Height |
| --- | --- | --- |
| Draped | Area, Line, Label anchors, pins | The ground at each vertex or anchor, sampled by Mosaic |
| Raised | Bridge and overpass Lines, their road surface Areas, their label paths | Absolute, metres above the datum, per vertex, from Kiln |
| Rigid | Volume; Model | Volume: a ground height per vertex from Kiln, the same for a whole building. Model: the ground at its anchor, sampled by Mosaic |

- **Bridges.** Kiln derives one deck profile per bridge: a straight run between its two ends where the approaches
  meet the ground, raised where needed to clear what it crosses by the profile's clearance per level. The Line, its
  road surface Area and its label path all carry that profile, so they agree.
- **Buildings.** A building's ground height is the lowest drawn ground on its outline. Its walls start below that by
  the tileset's vertical error budget, so it never floats on any ground level and never shows its base on a slope.
- **Models** sample one point, so the ground they stand on is always the drawn ground. Their meshes extend below
  their origin by a fixed depth (`numbers.md` N11).
- **Badges and pins over models** attach at the top of the model's bounds, which the Model module publishes into the
  core's scene (`mosaic.md`).
- **Exaggeration** (a style value) scales every height above the datum, ground and raised alike, and never an
  object's own size. **Flat ground** (the SDK's choice) is exaggeration zero: the ground, bridges and overpasses lie
  flat, as Apple's flat mode does.

## G5. The ground at runtime

- The core resolves the ground per frame: for every drawn tile, the finest `ground` tile available at or above it,
  never finer than the tile's geometry.
- **Coverage.** `ground` is present in every tile of its zoom range (Check validates it). Ground tiles are small; the
  tile pipeline keeps the ancestors of everything drawn resident, inside the memory budget. The zoom-0 ground is
  part of startup, so the ground is never missing; a ground tile that fails validation falls back to its parent.
- **Mixed resolution.** Where a drawn tile meets a neighbour using a coarser ground, the core takes that edge's
  heights from the coarser side. Both the ground and everything draped on it sample the same stitched grid, so
  there are no cracks.
- **Arrival.** When finer ground arrives, heights morph from the coarser interpolation to the finer over a short fade,
  owned by the engine and timed by the ticks given.

## G6. Camera and picking

- Gestures and the camera move on the sphere. Where they need the ground (the camera's floor above terrain, the
  point under a finger), they ask the core's ground query; each answer is recorded in the replay stream as an
  input, like a tick. Replay stays CPU-only and identical on every platform.
- Picking casts the ray against the resident ground with the same interpolation, so a tap on a hillside returns the
  place drawn there.

## G7. The core's ground interface

- `mosaic_core` owns the ground: the resident ground tiles, stitching, morphing, the CPU sampler and the ground
  query.
- Modules read heights through one WGSL function the core supplies, `ground_height(slot, xy)`, over a height texture
  array indexed by tile slot, with a sub-rectangle per slot for ancestor ground. Integer `texelFetch` with the G2
  interpolation done in the shader is the one version, WebGL2 included.
- It is built in stage 2, returning flat, so Area, Line, Label and pins sit on it from the start; real heights arrive
  with Relief in stage 6 without changing those modules.

## G8. The sixth experiment

The smallest thing that proves raised terrain at street precision: one hilly city, a ground pyramid from the merged
surface, one road and park set split by G3, drawn on the sphere with ancestor ground and stitching.

- **Pass:** no cracks at any tile edge or zoom mix; no draped vertex off the ground beyond the vertical error budget;
  stable through a zoom tour; vertex growth from splitting measured and stated.
- **Fail:** any of those.
