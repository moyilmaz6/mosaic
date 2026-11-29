# Step 6: light on buildings and trees

The plan for the "Building light" gap of the rendering audit in `plans/step6.md`: raised buildings and trees lit so
the tilted city stands next to Apple Maps'. `plans/mosaic.md`, `plans/look.md` and `AGENTS.md` decide; this file
serves `plans/step6.md` and changes nothing it settled.

## Settled with MOY

- Polish is the work now, and the look must not fall short of Apple's (`plans/step6.md` "Settled with MOY" 6). MOY:
  "I don't want this to look less than what Apple Maps look like… Lightning and everything is also nicer over
  there. Maybe it's not the lighting, maybe it's the colors".
- The audit's gaps are worked on, hierarchy first (item 7). MOY: "Let's make it as good as it gets".
- The audit's row: "Building light: walls as light as roofs, hard faint shadows, nothing darkening the base",
  cause "Renderer and style".
- Phones are tested at the end of the whole build; simulators until then (item 2).

- **Question 1: the cover map.** On 28 November 2026, told that nothing darkens where buildings meet the ground,
  in courtyards or in narrow streets, that the best way costs about 1 ms more a frame on the Mac (5.6 ms today on
  a tilted Rome view; the 1 ms an estimate) and 4 MB of graphics memory with no change to the tiles, and that a
  cheaper version darkens only the foot of each wall for about 0.3 ms, and asked "Shall I go with the full
  version?", MOY: "sure".
- Question 2, the tinted light, is the main session's choice: built with tints, told to MOY at the sign-off.

Nothing in this file is settled beyond that. Every new style entry and every row of "Questions for MOY" goes to MOY.

## Facts

### Apple's tilted city

Seen on 28 November 2026 in the board's captures (scratchpad `step6/look/apple/`). Day: a19 (downtown San
Francisco, about zoom 15.5, tilted about 45°), a20 (the Ferry Building, about zoom 17), a21. Night: a10 to a14,
the same places. Colours were sampled with ImageMagick: dominant clusters, and single pixels where named.

| | Seen |
| --- | --- |
| Tones | Day: roofs and ground light neutral grey (clusters `#e0e0dd`, `#e6e5e3`); walls a clear step darker (`#adaeac`, `#aaaeb0`). Night: ground `#394b63`, roofs lighter `#566a8d`, walls `#46576b` and `#242a34` |
| Wall to roof | Each facade is one flat tone, set by which way it faces. Two facades of one building differ clearly: on the near tower of a20, sampled about 200 and 235 against its roof's 215. So a lit wall can be lighter than a roof |
| Height on a wall | Flat. A column down the Four Embarcadero tower (a20) reads 178 to 181 for its whole height and 170 in the last few pixels at its foot |
| Contact | A faint darkening where walls meet the ground, and darker ground in narrow gaps between buildings (a19, a20) |
| Shadows | Very soft and faint: a wide grey patch to the lower right of the tall towers in a20 and a10, with no edge to point at. No hard shadow anywhere |
| Tint | Day: shaded walls neutral to cool grey; the lit near facades warm (sampled `#ede5e2`). Night: everything blue-slate, walls darker than roofs, buildings lighter than the ground |
| Edge lines | None by day. At night a lighter rim runs along the top edges of the piers and the Ferry Building (a13); generic buildings show none |
| Night against day | The same model with dark colours; the soft shadow is still faintly there (a10) |

Not seen: whether Apple's light turns with the camera, haze with distance, the horizon at full tilt.

### Ours today

Read at `46d34fa`; stills drawn with `mosaic shot` on `tools/viewer/tiles/rome.pmtiles`, 1440 by 900 at scale 1,
in scratchpad `step6/light/` (`b_z16_t60_d.png`, `b_z16_t60_n.png`, `b_z17_t45_d.png`, `b_z15_t45_d.png`).

- **The model** (`shader.wgsl:447-457`, `:497-502`): a face of colour `c` draws `c * (1 - s * (1 - l * v))`, with
  `l = clamp(dot(n, sun) / sun.z, 0, 1)`, `v` the shadow visibility and `s` the style's `shadow`. There is one
  ambient level, `1 - s`, for every face and the ground alike.
- **Shadows** (`:431-445`): four nearest depth compares blended bilinearly, so the penumbra is one shadow texel. The
  box spans up to four eye distances; the eye is 805 m from the centre at zoom 17 on a 900-point-high view
  (computed from `camera.rs:94-95`), so a texel is about 1.6 m there (an estimate). Measured: edges step by 2 to 3
  pixels up close.
- **The ground shade** (`:513-516`, `map.rs:560-569`): black at alpha `s * (1 - v)` over every bare tile.
- **Style** (`examples/look/style.toml:7-10`, `:75-78`, `:140-143`): azimuth 315, elevation 50, shadow 0.35. Day
  roof `#e9ebef`, wall `#d3d7de`; night roof `#4a5a72`, wall `#3c4a60`, ground `#364559`.
- **Measured tones**, the centre of `b_z16_t60_d.png`: roofs and ground `#e7e8ea`, walls out of the sun `#aeb0b5`,
  lit walls `#bbc3cc` and `#b6bcc3`. These sit within about 5% of Apple's clusters. At night: roofs `#4b5970`,
  ground `#39465a`, walls `#303a4d`.
- Seen in the stills: dense Rome reads as one pale sheet; shadows on the ground are hard to find; nothing darkens
  a wall's foot, a courtyard or a narrow street; the Colosseum (`sbs_tilt_day.png`) is nearly white all round.

### Causes of the audit's findings

| Finding | Cause |
| --- | --- |
| Walls as light as roofs | `l` divides by `sun.z`, so a wall facing the sun at elevations of 45° and lower takes `l = 1`, and at 50° takes 0.84: 94% of its colour against the roof's 100%. Walls get the same ambient as roofs. The example's wall colour is only 9% darker than its roof. A curved or many-faced building (the Colosseum) shows mostly lit faces |
| Hard faint shadows | A one-texel penumbra of about 1.6 m (estimate), at strength 0.35 |
| Nothing darkens the base | There is no occlusion term at all |
| Flat blocks | Every face out of the sun takes the one tone `1 - s`: a shaded wall, a roof in shadow and the ground in shadow are identical, so a building has at most two tones. In part data: 36% of Rome's buildings have no Overture height and stand at 9 m with flat roofs |
| Night | The night building colours sit close to the night ground (`#4a5a72` against `#364559`), so buildings barely stand off it |

So the levels are close to Apple's; the gap is how many tones a building shows and where the dark sits. MOY's
"maybe it's the colors" holds for night and for the wall colour; the rest is the light.

## The design

All lighting is worked in linear light. The target is sRGB on every host that offers one (`mosaic_sdk/src/lib.rs:
110`, and `mosaic shot`); where it is not, the result is raised to the power `gamma` = 1/2.2, the rule relief
already follows (`look.rs:262-266`).

### The light model

A face with colour `c`, normal `n`, shadow visibility `v` and occlusion `o` draws `c * L`, per colour channel:

```
L = sky' * skyward(n) * (1 - k * o) + sun' * max(dot(n, sun), 0) * v
skyward(n) = (1 + n.z) / 2 + GROUND_BOUNCE * (1 - n.z) / 2
sky' = sky * A / N,  sun' = sun * S / N,  N = A * sky + (1 - A) * sun
A = 1 - shadow,  S = shadow / sin(elevation)
```

- `sun` and `sky` are the style's two light colours in linear rgb, `k` the style's `occlusion`, `shadow` as today.
- A roof in full sun, unoccluded, gives `L = 1` exactly: `plans/look.md`'s "A roof in the light shows its colour
  exactly" holds. A roof or the ground in shadow gives `A * sky / N`: today's `1 - s`, tinted.
- A wall sees half the sky and some light thrown up from the ground: `skyward` is 0.75 for a wall with
  `GROUND_BOUNCE` = 0.5. At elevation 50° and shadow 0.35, a wall facing the sun takes 0.78, one facing away 0.49,
  a roof 1 and the ground in shadow 0.65. Today these are 0.94, 0.65, 1 and 0.65. At low elevations a sunlit wall
  passes 1, as Apple's near facade does.
- `l` is no longer divided by `sun.z`; the normalisation is in `S`.
- With `sun` and `sky` the same colour, the light is neutral and only `shadow` and `occlusion` act.
- Frame cost: a few multiply-adds per fragment. Nothing measurable (estimate). No tile data.

### Occlusion: the cover map

The darkening at walls' feet, in courtyards, in narrow streets and under trees comes from a height field seen from
straight above, sampled around each point as a horizon estimate. It works on WebGL2 and needs no tile data.

- **The cover pass**, its own render pass after the shadow pass: roofs and models, drawn orthographically from
  straight above into `cover`, an `R8Unorm` texture of `COVER_SIDE` (2048) square, 4 MiB, cleared to 0, no depth
  attachment, blend `Max`. Each fragment writes its height above the ground over `COVER_TOP_M` (255 m), so a texel
  holds the highest roof or tree top over it to the metre. Walls are vertical and add nothing seen from above.
- **The box** is the shadow box's with the light straight up: the same `REACH`, the same rounding to a quarter of
  an octave and snapping to whole texels, so it does not shimmer when panning. A texel is about 1.6 m at zoom 17
  (estimate, as for shadows). Over the outer tenth `o` fades to 0, as shadows fade.
- **The estimate.** At a point of height `h` metres, eight taps of `cover` with a linear filter, at four
  directions 45° apart and two distances, `OCCLUSION_M / 2` and `OCCLUSION_M` (10 m), staggered so no two share a
  direction. A tap at distance `r` reading height `t` blocks `clamp((t - h) / r, 0, 1)`: the tangent of the
  occluder's angle, up to 45°. `o` is their mean. The linear filter on the heights makes `o` smooth with no
  banding.
  - The ground (`h = 0`) at the foot of a wall at least 10 m high gets about 0.45; a roof gets 0 unless a taller
    neighbour stands within 10 m.
  - A face whose normal is mostly level (a wall, a tree's side) folds every tap into the half in front of it and
    starts 1.5 texels out (`COVER_OFFSET`), so its own building never occludes it. A wall across a narrow street
    from a taller one darkens from its foot upward.
  - **Contact.** Such a face also takes `CONTACT * clamp(1 - above / CONTACT_M, 0, 1)` when that is larger, where
    `above` is metres above its own base: 0.5 at the foot, gone 3 m up. It matches the ground's 0.45 at the
    corner, so wall and ground meet without a seam, and every building sits on the ground even in an open square.
- **Why not screen-space occlusion:** the one pass is multisampled and discards its depth; reading depth back would
  need a depth pre-pass at screen size on WebGL2. The cover map costs a fixed 4 MiB and is the same at every screen
  size.
- **Frame cost** (estimates; basis: the shadow pass, all raised triangles, measured at 1 ms on the Mac). The cover
  pass draws roofs and models only, about half those triangles, into 4 M one-byte texels: 0.4 to 0.6 ms on the Mac.
  Eight filtered one-byte taps per shaded fragment (the ground shade covers the screen once; raised fragments add
  their overdraw): 0.3 to 0.5 ms on the Mac.

### Softer shadow edges

- `visibility` takes nine nearest compares on a 3 by 3 grid, weighted bilinearly by the point's place between
  texels, instead of four on 2 by 2. The penumbra is two texels wide with a linear ramp: about 3 m at zoom 17
  (estimate), and a step of 2 to 3 pixels becomes a gradient of 5 to 6.
- GLES filters no depth format and WebGL2 has no `textureGather` (`plans/step5.md` "Facts the design adds"), so
  the taps stay manual and nearest.
- Frame cost: five more compares per shaded fragment, 0.2 to 0.4 ms on the Mac (estimate).

### The ground shade

- It draws the ground's own `L` (normal straight up, `h = 0`) and multiplies what is under it: blend source
  `Dst`, destination `Zero`. Ground in shadow takes the sky's tint, and the halo of occlusion lies around every
  building.
- It draws when a raised tile draws and either `shadow` or `occlusion` is above 0, today only when shadows cast.

### Colours

- Walls get darker from the light itself, so the example's wall colours move closer to their roofs, and night
  buildings are lifted off the night ground. Values in "The example look"; they are starting points, set against
  the captures in "Verification".
- No edge lines: Apple draws none on generic buildings.

### What the frame costs

| Part | Mac, estimate |
| --- | --- |
| Light model | under 0.1 ms |
| Cover pass | 0.4 to 0.6 ms |
| Occlusion taps | 0.3 to 0.5 ms |
| Nine-tap shadows | 0.2 to 0.4 ms |
| All | 0.9 to 1.6 ms over today's about 5 ms |

- GPU memory: 4 MiB more, beside the shadow map's 8 MiB.
- Phones: the fill-bound parts (taps) scale with pixels; a 1179 by 2556 phone has 3.0 M, the 1440 by 900 shots at
  scale 2 have 5.2 M. How the 5 ms was timed is not recorded, so "Verification" times before and after the same way.
- Tile data: none. A baked per-corner term was weighed and is the third column of question 1.

## Style entries

Proposed for the sign-off, in the form of `plans/look.md` "The file". `[light]` gains three required entries.

```toml
[light]
azimuth = 315.0
elevation = 50.0
shadow = 0.35          # 0 to 1: how much a roof or the ground darkens out of the sun
occlusion = 0.6        # 0 to 1: how much the sky's light is taken where heights stand close around
sun = "sunlight"       # a colour name: the sun's tint
sky = "skylight"       # a colour name: the sky's tint
```

- `occlusion` is a number that may be zoom stops, range-checked with `StyleError::Value`: "an occlusion is from 0
  to 1". 0 draws no cover pass.
- `sun` and `sky` are colour names, so they blend between day and night like every colour. Only their hue matters:
  the normalisation keeps a roof in the sun at its own colour. A missing name is refused as any colour name is.
- Without any of the three, `[light]` is refused, naming the entry, as for its other entries.

## The example look

Starting values, estimates to be set against the captures in "Verification" item 3.

| Entry | Value |
| --- | --- |
| `shadow` | 0.35 |
| `occlusion` | 0.6 |

| Colour | Day | Night |
| --- | --- | --- |
| `sunlight` | `#fff7ec` | `#dfe6f4` |
| `skylight` | `#e9f0fb` | `#c6d2ea` |
| `building_roof` | `#eceef1` | `#56667f` |
| `building_wall` | `#e3e5e9` | `#48576e` |
| `religious_roof` | `#e6dccd` | `#625c70` |
| `religious_wall` | `#ded3c3` | `#544e62` |

With these, by day a wall facing away from the sun comes to about 165 and one facing it about 204, against
Apple's 172 to 180 and 205 (computed from the model; estimates).

## Shared names

Fixed here so the pieces need no reconciling.

| Name | Is |
| --- | --- |
| `gpu::Lighting` | `#[repr(C)]`, Pod: `sun`, `sky`, `cover_x`, `cover_y`, `shape`, each `[f32; 4]`, 80 bytes. `sun` and `sky`: `sun'` and `sky'` in linear rgb, w 0. `cover_x`, `cover_y`: the cover map's u and v rows, as `shadow_x` and `shadow_y`. `shape`: (`occlusion`, `gamma`, 0, 0) |
| WGSL `struct Lighting` | The same fields in the same order |
| `@group(2) @binding(4) var cover_map: texture_2d<f32>` | The cover map |
| `@group(2) @binding(5) var cover_linear: sampler` | Linear, clamped to the edge |
| `@group(2) @binding(6) var<uniform> lighting: Lighting` | Visible to vertex and fragment |
| `gpu::LightMaps { shadow: wgpu::TextureView, cover: wgpu::TextureView, group: wgpu::BindGroup }` | Replaces `ShadowMap`; `Gpu::light_maps: Option<LightMaps>` replaces `shadow`; `Gpu::make_light_maps` replaces `make_shadow` |
| `Gpu::lighting: wgpu::Buffer`, `Gpu::cover_sampler`, `Gpu::roof_cover`, `Gpu::model_cover` | The uniform, the sampler, the two cover pipelines |
| `Gpu::draw(target, size, clear, globals, lighting: &Lighting, calls, overlay)` | The new argument after `globals` |
| `Pipe::covers()` | `Roof` or `Model` |
| `gpu::COVER` = `TextureFormat::R8Unorm` | The cover map's format |
| `light::COVER_SIDE` = 2048, `light::COVER_TOP_M` = 255.0 | Its side and its top height |
| `Light::new(look: &LightLook, zoom: f32, colours: &[Rgb]) -> Light` | `colours` from `Style::blend`, in authored values |
| `Light::occlusion: f32`, `Light::lighting(&self, view: &View, gamma: f32) -> Lighting` | Its strength; the uniform for the frame |
| `Look::light(&self, zoom: f64, light: f32) -> Light` | `light` the day and night number |
| `style::LightLook` | Gains `occlusion: Stops<f32>`, `sun: Stops<usize>`, `sky: Stops<usize>` |
| `LightFile` | Gains `occlusion: Num`, `sun: Named`, `sky: Named` |
| Shader constants | `COVER_SIDE` = 2048.0, `COVER_TOP_M` = 255.0, `COVER_OFFSET` = 1.5, `COVER_FADE` = 0.1, `OCCLUSION_M` = 10.0, `CONTACT` = 0.5, `CONTACT_M` = 3.0, `GROUND_BOUNCE` = 0.5 |
| Shader functions | `cover_at(p: vec3<f32>) -> vec2<f32>`, `occlusion(at: vec2<f32>, metres: f32, facing: vec2<f32>, above: f32) -> f32`, `light_of(normal_sun: f32, skyward: f32, v: f32, o: f32) -> vec3<f32>` |
| Shader entry points | Vertex `roof_cover`, `model_cover`; fragment `cover_height` |
| `Surface` | Gains `metres: f32`, the height above the ground, and `above: f32`, metres above its own base |
| `Raised` | Gains `@location(2) cover: vec4<f32>` (cover u, v, `metres`, `above`) and `@location(3) facing: vec4<f32>` (normal east, north, `skyward`, 0); `light.w` becomes `max(dot(n, sun), 0)`. 4 of 15 inter-stage locations |
| `Shaded` | Gains `@location(1) cover: vec2<f32>` |
| Example colours | `sunlight`, `skylight` in both sets |
| `mosaic shot` | Prints `frame: <ms> ms, median of 20` |

## Pieces

Other step 6 work also edits `shader.wgsl`, `gpu.rs`, `look.rs`, `map.rs`, `style.rs` and `examples/look/
style.toml` (`plans/step6-polish.md`, `plans/step6-landcover.md`). This plan builds **after** every piece of
those that edits these files is in and committed by the main session, never beside them. Its Build agent re-reads
the line numbers above at that commit.

| Piece | Owns | Model |
| --- | --- | --- |
| L0 Timing | `crates/mosaic_cli/src/main.rs` | Sonnet |
| L1 Style and L2 Drawing, in that order, one agent | `crates/mosaic/src/style.rs`, `examples/look/style.toml`; then `light.rs`, `gpu.rs`, `shader.wgsl`, `map.rs`, `look.rs` | Opus |

Rules, as `plans/step6.md` "Pieces": code only; comments only at an API boundary; no tests or docs except the style
test's `STYLE` literal gaining the three entries and two colours so it keeps passing; format only owned files;
never commit or push; build to "Shared names".

### L0. Timing

- After the shot's frames settle, it draws 20 more frames, each waited for with `Device::poll`, and prints the
  median wall-clock time of `Map::render` plus the wait.
- Then, before L1 starts: the frame times of "Verification" item 4 on the code as it is, and the baseline stills
  of item 3.

### L1. Style

- `occlusion`, `sun`, `sky` in `LightFile` and `LightLook`, with their checks.
- The example look's values and colours of "The example look".
- Ends with `cargo check --workspace`; the new fields are read in L2.

### L2. Drawing

- `light.rs`: the box shared by shadow and cover rows; `Light::new` with the tints; `Light::lighting`.
- `look.rs`: `Look::light` with the day and night number.
- `gpu.rs`: `Lighting`, `LightMaps` with the cover texture and the linear sampler, group 2's bindings 4 to 6, the
  cover pipelines and pass, the shade's multiply blend.
- `shader.wgsl`: the light model, `occlusion`, the nine-tap `visibility`, `darken` returning the ground's `L`,
  `gamma`.
- `map.rs`: the ground shade's new condition, the `Lighting` for the frame.
- Ends with the clippy line of `plans/step6.md` "Pieces".

## The baseline

L0 is in. Measured on 28 November 2026 on the Mac, release build, 1440 by 900 at scale 2, by day, each run twice:

- Rome's centre at zoom 16, tilt 60: 5.61 and 5.63 ms a frame.
- The Colosseum at zoom 17, tilt 60: 3.28 and 3.96 ms.

The eight "before" stills are in scratchpad `step6/light/before/`.

## Verification

Run once, after L2, with failures fixed in one pass. Headless, on the Mac.

1. `cargo +1.100.0 fmt --all --check`; `cargo +1.100.0 clippy --workspace --all-targets -- -D warnings`;
   `cargo +1.100.0 clippy -p mosaic_web --target wasm32-unknown-unknown -- -D warnings`;
   `cargo +1.100.0 test --workspace`.
2. `Cargo.lock` unchanged.
3. **Stills**, `mosaic shot` on `rome.pmtiles` with the look, 1440 by 900 at scale 2, before (L0) and after:
   - Rome's centre `12.4768,41.8986` at zoom 15 tilt 45, and zoom 16 tilt 60;
   - the Colosseum `12.4923,41.8902` at zoom 17 tilts 45 and 60;
   - each by day and night: 8 stills, 16 with the before set.
   The main session looks at them beside a19, a20, a10 and a13 for: walls a step darker than roofs, two facades of
   one building apart, a soft halo at every foot and in narrow streets, shadow edges with no visible steps, and
   buildings standing off the ground at night. The look's values are set from these with MOY.
4. **Frame time**, from L0's line: Rome's centre at zoom 16 tilt 60 and the Colosseum at zoom 17 tilt 60, by day,
   before and after. Estimate: 0.9 to 1.6 ms more.
5. One load of the viewer forced to WebGL2 by the main session, with the tilted city on screen: the only place the
   shader is compiled to GLSL ES 3.00.

Then the step's one Review. No test is proposed here: nothing in this piece is money, security or a format
contract.

## Questions for MOY

1. **How buildings are darkened where they meet the ground and each other.**

   | | Cover map (proposed) | Contact skirts | Baked per corner | None |
   | --- | --- | --- | --- | --- |
   | Efficiency | 4 MiB GPU memory; roofs and models drawn once more; no tile bytes | No texture; one instanced draw more per volume tile | One byte per 12-byte corner in Tessera, about 8% of volume bytes before compression (estimate); a Tessera version | Nothing |
   | Performance | 0.7 to 1.1 ms on the Mac (estimate) | 0.2 to 0.4 ms (estimate) | Nothing at draw time; Kiln work per bake | Nothing |
   | Accuracy | Follows the real heights around each point: feet, courtyards, narrow streets, under trees | The ground at a wall's foot only; convex corners darken twice and need neighbour data to avoid it; no streets or courtyards | Fixed per corner, interpolated; blind to trees and to neighbouring tiles | Buildings float |
   | Elegance | One more pass reusing the shadow box and casters; one function for every face | A third wall draw; corner special cases | A new field through Kiln, Tessera, checks and seams | Nothing |

2. **Tinted light: the `sun` and `sky` colours.** Apple's lit facades are warm and its shade cool. Without them
   the light is neutral and the model keeps only `shadow` and `occlusion`.

   | | With tints (proposed) | Neutral |
   | --- | --- | --- |
   | Efficiency | Two colours in the look | Nothing |
   | Performance | One division per channel on the CPU per frame | Nothing |
   | Accuracy | The same | The same |
   | Elegance | Two more entries and a normalisation | Fewer entries |

## Chosen here

- **Hemisphere sky with `GROUND_BOUNCE` = 0.5, a constant.** Walls darker than roofs follow from where light
  comes from; the wall colours stay the style's way to set the step.
- **Contact as a constant** (`CONTACT` 0.5 over `CONTACT_M` 3 m), scaled by `occlusion`. It matches the ground's
  value at the corner.
- **Eight taps at 10 m, linear-filtered heights**, so `o` has no bands and no noise. No rotation or dither.
- **An `R8Unorm` cover map with `Max` blending** and no depth target: one metre steps to 255 m; taller buildings
  occlude as 255 m ones.
- **Nine shadow taps, not sixteen.** Sixteen would widen the penumbra to three texels for about seven more
  compares a fragment.
- **No edge lines and no night rim.** Apple shows a rim only on its hand-made landmarks and piers.
- **A `Lighting` uniform in group 2**, so `Globals` and `text/text.wgsl` do not change.
- **The shade multiplies** rather than blending black, so ground in shadow takes the sky's tint.
- **The frame line in `mosaic shot`.** Nothing in the repository times a frame today.

## For the sign-off

- `plans/look.md` "Volumes, models and light":
  - `[light]` gains `occlusion`, `sun` and `sky`.
  - "A face turned away, or in another's shadow, darkens by `shadow`, and so does the ground in shadow" becomes: a
    roof or the ground out of the sun darkens by `shadow`; a wall sees half the sky and darkens more; every face
    and the ground darken by `occlusion` where heights stand close around.
- `plans/look.md` "What the style sets": the Globe and sky row's "the one light" gains "its tints and occlusion".

## What the build showed

L1 and L2 are in at `66e76e7`, on 29 November 2026. Checked by the Build agent: format, clippy on the workspace and
the wasm target, the workspace tests, the eight stills (in `work/step6/light-after/`, the before set in
`work/step6/light-before/`), and all 25 shader entry points translated to GLSL ES 3.00 with naga 30.0.2. The WebGL2
viewer load of "Verification" item 5 ran on 29 November 2026 with the tuned values: the viewer forced to WebGL2 on
Rome's centre at zoom 16 tilt 60 drew the lit city with no console error from the shader.

- **Frame time**, by day, 1440 by 900 at scale 2: Rome's centre at zoom 16 tilt 60, 7.29 and 7.23 ms against 5.61 and
  5.63 (1.6 to 1.7 ms more; the estimate was 0.9 to 1.6). The Colosseum at zoom 17 tilt 60, 4.37 and 4.22 ms against
  3.28 and 3.96.
- **Seen in the stills**: walls a step darker than roofs; two facades of a block apart, one cool and one warm; a
  soft band at every foot and darker courtyards and narrow streets; shadow edges without steps; shadowed ground
  cool blue-grey.
- **Against Apple, with the starting values**: shaded walls about 161 and lit walls about 189, against 172 to 180
  and about 205; night walls `#2e384a` against `#46576b`; ground halos heavier. The values are being tuned.
- **As built, differing from "Shared names"**: `COVER_TOP_M` exists only in the shader (nothing on the CPU reads
  it); `Gpu::lighting_group` holds the uniform alone for the cover pipelines, which cannot bind the cover map while
  drawing into it; `shadow_layout` is `light_layout`; `Gpu::gamma()` is shared with relief; `Lighting` derives
  `Default`.
- **Left open by the design and chosen in the build**: a face is "mostly level" when its normal is within 45° of
  level, a hard switch; the eight taps are 45° apart, at 10 m on the axes and 5 m on the diagonals; the cover map
  stores `floor(metres)` so a roof never occludes itself; the cover pass runs whenever occlusion is above 0 and a
  shadowed call exists.
- `R8Unorm` with `Max` blending is renderable and blendable on WebGL2 (wgpu-hal 30.0.2 `gles/adapter.rs`).

## The values after tuning

On 29 November 2026 a tuning pass set the values against Apple's tones (a20 by day, a10 by night), measured on
fixed patches of Rome's centre at zoom 16 tilt 60. These are the main session's values; MOY has not seen them yet.

| Value | Start | Now |
| --- | --- | --- |
| `elevation` | 50 | 45 |
| `shadow` | 0.35 | 0.25 |
| `occlusion` | 0.6 | 0.4 |
| Shader `CONTACT` | 0.5 | 0.2 |
| Day `sunlight`, `skylight` | `#fff7ec`, `#e9f0fb` | `#ffe4b8`, `#f0f3f9` |
| Day `building_roof`, `building_wall` | `#eceef1`, `#e3e5e9` | `#e4e5e7`, `#e4e5e7` |
| Day `religious_roof`, `religious_wall` | `#e6dccd`, `#ded3c3` | `#e3d9ca`, `#ddd2c3` |
| Night `building_roof`, `building_wall` | `#56667f`, `#48576e` | `#566a8d`, `#5d7490` |

- By day: roofs 228 to 231 (Apple 224 to 230), shaded walls about 181 (172 to 180), lit walls about 207 (205). By
  night: roofs `#566a8d`, shaded walls 68 86 109 (Apple 70 87 107).
- Not reached: Apple's lit facades are warm (205 200 196) and ours neutral (207 209 208). The normalisation keeps
  the sun a small share of a lit wall, so a warmer `sunlight` turns the shade blue instead; a warm lit wall would
  need the model changed. Shade leans cool (blue about 190 against 183).
- Stills and the two comparisons with Apple's captures: `work/step6/light-tune/`.
