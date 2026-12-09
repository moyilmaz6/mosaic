struct Globals {
    centre: vec4<u32>,
    frame: vec4<f32>,
    screen: vec4<f32>,
    pixels: vec4<f32>,
    tilt: vec4<f32>,
    sun: vec4<f32>,
    shadow_x: vec4<f32>,
    shadow_y: vec4<f32>,
    shadow_z: vec4<f32>,
    haze: vec4<f32>,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var atlas: texture_2d_array<f32>;
@group(1) @binding(1) var filtering: sampler;

const SIDE: f32 = 2048.0;
const SPREAD: f32 = 8.0;

struct Glyph {
    @builtin(vertex_index) corner: u32,
    @location(0) origin: vec2<f32>,
    @location(1) x: vec2<f32>,
    @location(2) y: vec2<f32>,
    @location(3) rect: vec4<u32>,
    @location(4) layer: u32,
    @location(5) fill: vec4<f32>,
    @location(6) halo: vec4<f32>,
    @location(7) halo_width: f32,
    @location(8) opacity: f32,
}

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) texel: vec2<f32>,
    @location(1) @interpolate(flat) layer: u32,
    @location(2) fill: vec4<f32>,
    @location(3) halo: vec4<f32>,
    @location(4) widths: vec2<f32>,
}

@vertex
fn glyph(g: Glyph) -> Out {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 1.0),
    );
    let c = corners[g.corner];
    let at = g.origin + c.x * g.x + c.y * g.y;
    let half = globals.pixels.xy;
    var out: Out;
    out.position = vec4<f32>(at.x / half.x - 1.0, 1.0 - at.y / half.y, 0.0, 1.0);
    out.texel = vec2<f32>(g.rect.xy) + c * vec2<f32>(g.rect.zw);
    out.layer = g.layer;
    out.fill = g.fill;
    out.halo = g.halo;
    out.widths = vec2<f32>(g.halo_width, g.opacity);
    return out;
}

fn field(in: Out) -> vec2<f32> {
    let v = textureSampleLevel(atlas, filtering, in.texel / SIDE, in.layer, 0.0).r;
    let per_pixel = max(0.5 * (length(dpdx(in.texel)) + length(dpdy(in.texel))), 1e-4);
    return vec2<f32>((v - 0.5) * 2.0 * SPREAD / per_pixel, SPREAD / per_pixel);
}

@fragment
fn outline(in: Out) -> @location(0) vec4<f32> {
    let d = field(in);
    let width = min(in.widths.x, d.y - 1.0);
    let a = select(0.0, clamp(d.x + width + 0.5, 0.0, 1.0), width > 0.0);
    return vec4<f32>(in.halo.rgb, a * in.halo.a * in.widths.y);
}

@fragment
fn fill(in: Out) -> @location(0) vec4<f32> {
    let d = field(in);
    return vec4<f32>(in.fill.rgb, clamp(d.x + 0.5, 0.0, 1.0) * in.fill.a * in.widths.y);
}
