# The numbers

Status: proposed, awaiting MOY one decision at a time. Governs: the targets every stage is held to (frame time,
memory, startup, restyle) and the numbers the contracts leave open (zooms, extents, error budgets, grids, caps,
levels of detail, the Compare tolerance). Depends on: `pipeline.md`, `tessera.md`, `ground.md`, `data.md`,
`assets.md`, `sdk.md`. Not covered: how each number is measured in code (the Measure tool, the board's Quality
column).

Every target is checked by the Measure tool on recorded paths. A number marked *measured* is fixed from the result
of the experiment or bake named, by the rule given; the rule is the decision.

## N1. Target devices

The floor every target is met on, at the recommended effect level. Faster devices meet them at full level.

| Class | Floor | Display |
| --- | --- | --- |
| iPhone | iPhone 13 (A15, 4 GB) at 60 Hz; iPhone 13 Pro (A15, 6 GB) at 120 Hz | 60 Hz and 120 Hz |
| Android | A 2022 mid-range phone: Snapdragon 7 Gen 1 class, 6 GB, Vulkan, 120 Hz | 60 Hz and 120 Hz |
| Web, desktop | Safari and Chrome on an M1 MacBook Air; Chrome on a 2021 Windows laptop with integrated graphics | 60 Hz; WebGL2 where WebGPU is absent |
| Web, phones | Safari on the iPhone floor; Chrome on the Android floor | As the phone |

## N2. Frame time

- Every frame lands within the display's interval: 8.3 ms at 120 Hz, 16.7 ms at 60 Hz. Target: the 99.9th
  percentile frame along every recorded path, gestures and fly-overs included, is within the interval; no frame
  misses two.
- Within one interval: the frame thread's CPU work at most 3 ms; GPU work at most 5 ms at 120 Hz and 10 ms at 60 Hz;
  uploads at most 2 ms of the frame thread, shrinking after a long frame.
- At rest: zero frames.
- **Touch latency:** from the touch's platform timestamp to the presentation of the first frame that reflects it, at
  most two display intervals on phones and three on the web.

## N3. Memory

The budget is per map (`sdk.md` K2) and covers everything that map holds, CPU and GPU: tiles, the bundle's parts,
caches and buffers.

| Class | Budget per map |
| --- | --- |
| Phones with 4 GB | 300 MB |
| Phones with 6 GB or more | 450 MB |
| Web and desktop | 600 MB |

- Peak memory along a one-hour tour stays within the budget and flat after the first ten minutes.
- In the background: at most 50 MB kept per map.
- The SDK may override the budget (`sdk.md` K4).

## N4. Startup

| From `Map::new` to | Target |
| --- | --- |
| First frame: space, stars and the empty globe | 200 ms |
| The land-and-water globe, archive on the device | 600 ms |
| The land-and-water globe, archive over the network (50 Mbit/s, 40 ms) | 1.5 s |
| A city street at zoom 16 with labels, archive over the network | 2.5 s |

Every pipeline builds within the first-frame target. The zoom-0 ground (`ground.md` G5) is part of the globe rows,
since it comes with the tileset.

## N5. Restyling

| Step | Target |
| --- | --- |
| A restyle, from `set_style` to the new look on screen | 100 ms |
| Check of a style, without a bake | 1 s |

## N6. Zooms and precision

- **Deepest zoom:** 16. Past it Mosaic over-zooms whole tiles (decision 39).
- **Camera zoom limit:** 21 by default, close enough for lane marks and crosswalks; the SDK may lower it.
- **Extent:** a power of two per zoom, at most 16384, with the tile's centre at 0 (decision 39): the tile spans
  −8192 to 8192 and one tile of headroom reaches ±24576, inside `int16`. At zoom 16 the quantum is 3.7 cm at the
  equator: one pixel at the camera zoom limit, for 512-pixel tiles.
- **Horizontal error budget:** at the deepest zoom, generalisation stays under half a pixel at the camera zoom limit;
  at every other zoom, under half a pixel at that zoom's own display.
- **Vertical error budget:** against the drawn ground, not the true terrain: 0.5 m at the deepest zoom, doubling per
  zoom above it.
- **Height step:** per Relief layer, so every tile's range fits `int16` with the per-tile offset. `ground` 0.15 m,
  spanning 9.8 km (the Dead Sea to Everest is 9.3 km); `seabed` 0.2 m, spanning 13.1 km (the deepest ocean is
  11 km).

## N7. The ground

- **`ground` grid:** 65² samples (n = 6) to zoom 9, 129² (n = 7) to zoom 12, 257² (n = 8) at its deepest zoom.
- **`ground` deepest zoom:** *measured.* The deepest zoom whose sample spacing is no finer than the merged surface
  (`data.md` D3) where it is finest, across the planet estimate. Below it the ground comes from ancestors.
- **`seabed` deepest zoom:** *measured.* The deepest zoom at which seabed tiles stay within 10% of the planet's
  archive size.
- **Ground morph:** 250 ms.

## N8. Tiles

- **Compressed tile:** median at most 150 KB, largest at most 1 MB, at every zoom of a planet bake.
- **Inflated-size limit:** 8 MB.
- **Planet archive:** *measured* and stated after the first planet bake; it is a figure to watch, not a gate.

## N9. Labels

- **Candidates per tile:** at most 64 KB of candidate data per tile, not counting the string table, so names in
  every language never crowd out candidates. This is the generous byte cap of `tessera.md` section 8.
- **Repeated candidates on long roads:** one every 512 tile pixels at each zoom.

## N10. Trees

- **First zoom:** 14.
- **Instances per tile:** *measured.* The largest cap at which tree rows stay within 10% of the planet's archive
  size. Their levels (`data.md` D4) spread them from zoom 14 to the deepest zoom.

## N11. Models and the bundle

- **Levels of detail per model:** three, swapped at 64 and 16 screen pixels of the model's height.
- **Triangles:** a tree at most 300 at its finest level; a landmark at most 50 000.
- **Below the origin:** every model mesh extends 2 m below its origin, so it never shows its base on a slope
  (`ground.md` G4).
- **Parts:** an artwork or model part at most 4 MB, so it arrives within one second on the N4 network. A font part
  is the pinned font file's own size.
- **Bundle:** *measured.* The sum of the pinned fonts and the artwork, stated with each bundle bake.

## N12. Compare

- **What is compared:** the frame's final colour target, read back before presentation, for a named scene with a
  fixed camera, style, tileset, bundle, size, scale and daylight.
- **Same backend:** headless and windowed, and run to run, are identical.
- **Across backends:** at most 0.1% of pixels differ, and none by more than 2 of 255 in any channel.
