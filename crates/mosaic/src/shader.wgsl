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

struct Draw {
    origin: vec4<u32>,
    cap: vec4<f32>,
    clip: vec4<f32>,
    tint: vec4<f32>,
    flood: vec4<f32>,
    reach: vec4<f32>,
}

struct Palette {
    colours: array<vec4<f32>, 256>,
}

struct Paint {
    fill: vec4<f32>,
    edge: vec4<f32>,
    shape: vec4<f32>,
}

struct Paints {
    classes: array<Paint, 256>,
}

struct Tints {
    roofs: array<vec4<f32>, 256>,
    walls: array<vec4<f32>, 256>,
}

struct Shading {
    depth: vec4<f32>,
    shape: vec4<f32>,
}

struct Lighting {
    sun: vec4<f32>,
    sky: vec4<f32>,
    cover_x: vec4<f32>,
    cover_y: vec4<f32>,
    shape: vec4<f32>,
    landmark_sun: vec4<f32>,
    landmark_sky: vec4<f32>,
}

struct Sky {
    stars: vec4<f32>,
    glow: vec4<f32>,
    world: vec4<f32>,
    fade: vec4<f32>,
    clouds: vec4<f32>,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var<uniform> draw: Draw;
@group(1) @binding(0) var<uniform> palette: Palette;
@group(1) @binding(1) var<uniform> paints: Paints;
@group(1) @binding(5) var<uniform> tints: Tints;
@group(1) @binding(6) var<uniform> shading: Shading;
@group(1) @binding(7) var<uniform> space: Sky;
@group(2) @binding(0) var shadow_map: texture_depth_2d;
@group(2) @binding(1) var shadow_test: sampler_comparison;
@group(2) @binding(2) var heights: texture_2d<f32>;
@group(2) @binding(3) var heights_linear: sampler;
@group(2) @binding(4) var cover_map: texture_2d<f32>;
@group(2) @binding(5) var cover_linear: sampler;
@group(2) @binding(6) var<uniform> lighting: Lighting;

struct Corner {
    @location(0) at: vec2<u32>,
    @location(1) paint: u32,
}

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) colour: vec4<f32>,
    @location(1) at: vec2<f32>,
}

struct Segment {
    @location(0) shape: vec3<f32>,
    @location(1) a_at: vec2<u32>,
    @location(2) a_along: u32,
    @location(3) a_bits: u32,
    @location(4) b_at: vec2<u32>,
    @location(5) b_along: u32,
    @location(6) b_bits: u32,
    @location(7) c_at: vec2<u32>,
}

struct Stroke {
    @builtin(position) position: vec4<f32>,
    @location(0) colour: vec4<f32>,
    @location(1) dash: f32,
    @location(2) at: vec2<f32>,
    @location(3) @interpolate(flat) on: f32,
}

const X_STEP: f32 = 1.4629180792671596e-9;
const Y_STEP: f32 = 2.9258361585343192e-9;
const END_FIRST: u32 = 1u;
const END_LAST: u32 = 2u;
const END_CUT: u32 = 4u;
const BUTT: u32 = 1u;
const SQUARE: u32 = 2u;
const AWAY: vec4<f32> = vec4<f32>(2.0, 2.0, 2.0, 1.0);
const HEIGHT_STEP: f32 = 0.1;
const SHADOW_SIDE: f32 = 2048.0;
const SHADOW_OFFSET: f32 = 1.5;
const SHADOW_FADE: f32 = 0.1;
const COVER_SIDE: f32 = 2048.0;
const COVER_TOP_M: f32 = 255.0;
const COVER_OFFSET: f32 = 1.5;
const COVER_FADE: f32 = 0.1;
const OCCLUSION_M: f32 = 10.0;
const CONTACT: f32 = 0.2;
const CONTACT_M: f32 = 3.0;
const GROUND_BOUNCE: f32 = 0.5;
const HALF_SQRT2: f32 = 0.70710678;
const TURN_STEP: f32 = 9.587379924285257e-5;
const SIZE_ONE: f32 = 64.0;
const GRID: f32 = 8192.0;
const FOUR_PI: f32 = 12.566370614359172;
const QUARTER_PI: f32 = 0.7853981633974483;
const PI: f32 = 3.141592653589793;
const STAR_CELLS: f32 = 64.0;
const STAR_CHANCE: u32 = 32u;
const RELIEF_HOLLOW: f32 = 0.35;
const COS_POLAR: f32 = 0.17364818;
const COS_CAP: f32 = 0.08715574;
const HAZE_FROM: f32 = 1.25;
const HAZE_FULL: f32 = 2.5;
const FLOOD_SIDE: f32 = 0.675;
const FLOOD_UP: f32 = 0.225;
const FLOOD_TOP: f32 = 0.5;
// The narrowest a glow is drawn, in device pixels; a smaller one dims instead.
const GLOW_LEAST: f32 = 4.0;
const GLOW_HALO: f32 = 0.3;
const CLOUD_FREQ: f32 = 3.5;
const CLOUD_STRETCH: f32 = 1.4;
const CLOUD_OCTAVES: u32 = 9u;
const CLOUD_BROAD: u32 = 4u;
const CLOUD_GAIN: f32 = 0.6;
const CLOUD_EDGE: f32 = 0.08;
const CLOUD_CLEAR: f32 = 0.65;
const CLOUD_THICK: f32 = 0.35;
const CLOUD_WARP: f32 = 0.9;
const CLOUD_FRONT: f32 = 0.45;
const CLOUD_LIFT: f32 = 0.012;
const CLOUD_SHADOW: f32 = 0.35;
const CLOUD_RELIEF: f32 = 1.5;
const CLOUD_LOW: f32 = -0.13;
const CLOUD_HIGH: f32 = 0.36;
// A cube face's major axis and the axes its texels' s and t run along, as cube sampling reads them.
const CUBE_FACES = array<mat3x3<f32>, 6>(
    mat3x3<f32>(1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, -1.0, 0.0),
    mat3x3<f32>(-1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0),
    mat3x3<f32>(0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0),
    mat3x3<f32>(0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0),
    mat3x3<f32>(0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, -1.0, 0.0),
    mat3x3<f32>(0.0, 0.0, -1.0, -1.0, 0.0, 0.0, 0.0, -1.0, 0.0),
);
const OCTAVE: mat3x3<f32> = mat3x3<f32>(0.0, 1.624, 1.218, -1.624, 0.7308, -0.9744, -1.218, -0.9744, 1.2992);
const OCTAVE_STEP: f32 = 2.03;
const STORM_COUNT: u32 = 16u;
// Storms: latitude, longitude and radius in degrees; twist in radians, anticlockwise seen from above.
const STORMS = array<vec4<f32>, STORM_COUNT>(
    vec4<f32>(56.0, -28.0, 11.0, 2.7),
    vec4<f32>(46.0, -52.0, 9.0, 2.3),
    vec4<f32>(63.0, 12.0, 10.0, 2.3),
    vec4<f32>(54.0, 48.0, 11.0, 1.9),
    vec4<f32>(57.0, 105.0, 12.0, 1.9),
    vec4<f32>(48.0, 152.0, 10.0, 2.7),
    vec4<f32>(53.0, -148.0, 12.0, 2.7),
    vec4<f32>(46.0, -86.0, 9.0, 1.9),
    vec4<f32>(-52.0, -38.0, 11.0, -2.7),
    vec4<f32>(-56.0, 22.0, 12.0, -2.7),
    vec4<f32>(-50.0, 78.0, 10.0, -2.3),
    vec4<f32>(-57.0, 132.0, 12.0, -2.7),
    vec4<f32>(-49.0, 172.0, 9.0, -2.3),
    vec4<f32>(-55.0, -148.0, 11.0, -2.7),
    vec4<f32>(-59.0, -95.0, 10.0, -2.3),
    vec4<f32>(14.0, 136.0, 3.5, 7.0),
);

fn sin_s(a: f32) -> f32 {
    if abs(a) >= 0.5 {
        return sin(a);
    }
    let q = a * a;
    return a * (1.0 - q / 6.0 * (1.0 - q / 20.0 * (1.0 - q / 42.0 * (1.0 - q / 72.0))));
}

fn sinh_s(a: f32) -> f32 {
    if abs(a) >= 0.5 {
        return sinh(a);
    }
    let q = a * a;
    return a * (1.0 + q / 6.0 * (1.0 + q / 20.0 * (1.0 + q / 42.0 * (1.0 + q / 72.0))));
}

fn local(cos_d: f32, sin_d: f32, cos_lat: f32, dl: f32) -> vec3<f32> {
    let sc = globals.frame.y;
    let cc = globals.frame.z;
    let h = sin_s(0.5 * dl);
    let q = sin_s(0.25 * dl);
    let vers = 2.0 * h * h;
    let east = cos_lat * 2.0 * h * (1.0 - 2.0 * q * q);
    let x = cos_d * (1.0 - vers) - cc * vers;
    return vec3<f32>(east, cc * sin_d - sc * x, cc * x + sc * sin_d);
}

fn north_m(at: vec2<u32>) -> f32 {
    let wy = draw.origin.y + (at.y << draw.origin.w);
    return -f32(bitcast<i32>(wy - globals.centre.y)) * Y_STEP;
}

fn ground(at: vec2<u32>) -> vec3<f32> {
    let o = draw.origin;
    let wx = o.x + (at.x << o.z);
    let dl = f32(bitcast<i32>(wx - globals.centre.x)) * X_STEP;
    let dm = north_m(at);
    let mc = globals.frame.x;
    let sech_m = 1.0 / cosh(mc + dm);
    let k = sech_m * globals.frame.z;
    let sin_d = sinh_s(dm) * k;
    let cos_d = -2.0 * sinh(mc + 0.5 * dm) * sinh_s(0.5 * dm) * k;
    return local(cos_d, sin_d, sech_m, dl);
}

fn clip(p: vec3<f32>) -> vec4<f32> {
    let s = globals.screen;
    let t = globals.tilt;
    let x = p.x * s.x - p.y * s.y;
    let a = p.x * s.y + p.y * s.x;
    let up = a * t.x + p.z * t.y;
    let depth = globals.frame.w + a * t.y - p.z * t.x;
    return vec4<f32>(x * s.z, up * s.w, t.z, depth);
}

// True only in the pipelines for parents kept to some quadrants: a shader that may discard loses hidden-surface removal.
override CLIPPED: bool = false;

fn kept(at: vec2<f32>, pixel: vec2<f32>) -> bool {
    let c = draw.clip;
    if !CLIPPED || c.z <= 0.0 {
        return true;
    }
    let r = (at - c.xy) / c.z;
    let m = pixel / c.z;
    let quadrants = u32(c.w);
    for (var i = 0u; i < 4u; i++) {
        let p = r + (vec2<f32>(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0) * m;
        let q = select(0u, 1u, p.x >= 0.5) | select(0u, 2u, p.y >= 0.5);
        if all(p >= vec2<f32>(0.0)) && all(p <= vec2<f32>(1.0)) && ((quadrants >> q) & 1u) == 1u {
            return true;
        }
    }
    return false;
}

fn place(p: vec3<f32>, paint: u32, at: vec2<f32>) -> Out {
    let colour = palette.colours[paint];
    var out: Out;
    out.position = clip(p);
    if colour.a == 0.0 {
        out.position = AWAY;
    }
    out.colour = colour;
    out.at = at;
    return out;
}

@vertex
fn tile(corner: Corner) -> Out {
    return place(ground(corner.at), corner.paint, vec2<f32>(corner.at));
}

@vertex
fn cap(corner: Corner) -> Out {
    let dl = f32(bitcast<i32>((corner.at.x << 19u) - globals.centre.x)) * X_STEP;
    let lat = mix(draw.cap.x, draw.cap.y, f32(corner.at.y) / draw.cap.z);
    let cl = cos(lat);
    return place(local(cl - globals.frame.z, sin(lat) - globals.frame.y, cl, dl), corner.paint, vec2<f32>(0.0));
}

@fragment
fn fill(in: Out) -> @location(0) vec4<f32> {
    let pixel = fwidth(in.at);
    if !kept(in.at, pixel) {
        discard;
    }
    return in.colour;
}

fn bend(sb: vec2<f32>, dir: vec2<f32>, valid: bool, c_at: vec2<u32>, px: vec2<f32>) -> vec2<f32> {
    if !valid {
        return vec2<f32>(PI, 0.0);
    }
    let cc = clip(ground(c_at));
    let d = cc.xy / cc.w * px - sb;
    if cc.w < globals.tilt.z || dot(d, d) < 1e-6 {
        return vec2<f32>(PI, 0.0);
    }
    let e = normalize(d);
    let side = dir.x * e.y - dir.y * e.x;
    return vec2<f32>(atan2(abs(side), dot(dir, e)), side);
}

// The instance from one line's last point to the next line's first draws no segment, but the next line's start.
fn starts(v: Segment) -> bool {
    return ((v.a_bits >> 8u) & END_LAST) != 0u;
}

fn paint_of(v: Segment) -> Paint {
    return paints.classes[select(v.a_bits, v.b_bits, starts(v)) & 0xffu];
}

fn segment(v: Segment, p: Paint, half: f32, colour: vec3<f32>, dashed: bool) -> Stroke {
    var out: Stroke;
    out.position = AWAY;
    out.colour = vec4<f32>(colour, 1.0);
    out.dash = 0.0;
    out.on = 1.0;
    let start = starts(v);
    let tip = v.shape.x > 1.5;
    if half <= 0.0 || (start && !tip) {
        return out;
    }
    let a_at = select(v.a_at, v.b_at, start);
    let b_at = select(v.b_at, v.c_at, start);
    let pa = ground(a_at);
    let pb = ground(b_at);
    let g = globals.screen;
    let dc = globals.frame.w * globals.tilt.x;
    let lean = globals.frame.w * globals.tilt.y / (dc + 1.0);
    let horizon = -dc / (dc + 1.0);
    let qa = pa.x * g.y + pa.y * g.x;
    let qb = pb.x * g.y + pb.y * g.x;
    if pa.z - qa * lean < horizon || pb.z - qb * lean < horizon {
        return out;
    }
    var ca = clip(pa);
    var cb = clip(pb);
    var ta = vec2<f32>(a_at);
    var tb = vec2<f32>(b_at);
    let near = globals.tilt.z;
    let b_near = cb.w < near;
    if ca.w < near && b_near {
        return out;
    }
    if ca.w < near {
        let k = min((near * 1.01 - ca.w) / (cb.w - ca.w), 1.0);
        ca = mix(ca, cb, k);
        ta = mix(ta, tb, k);
    } else if cb.w < near {
        let k = min((near * 1.01 - cb.w) / (ca.w - cb.w), 1.0);
        cb = mix(cb, ca, k);
        tb = mix(tb, ta, k);
    }
    let px = globals.pixels.xy;
    let sa = ca.xy / ca.w * px;
    let sb = cb.xy / cb.w * px;
    let d = sb - sa;
    let len = length(d);
    var dir = vec2<f32>(1.0, 0.0);
    if len > 1e-6 {
        dir = d / len;
    }
    let at_b = !start && v.shape.x > 0.5;
    var along = select(v.shape.y, -v.shape.y, start);
    var across = v.shape.z;
    let end = (v.b_bits >> 8u) & 0xffu;
    if tip && (end & (END_FIRST | END_LAST)) == 0u {
        let turn = bend(sb, dir, len > 1e-6 && !b_near, v.c_at, px);
        let a = acos(clamp(across, -1.0, 1.0)) / PI;
        let swept = select(a * turn.x, PI - turn.x * (1.0 - a), turn.y > 0.0);
        let rim = along * along + across * across > 0.5;
        along = select(0.0, sin(swept), rim);
        across = select(0.0, cos(swept), rim);
    } else if tip && (end & END_CUT) == 0u {
        let shape = u32(p.fill.a + 0.5);
        if shape == BUTT {
            along = 0.0;
        } else if shape == SQUARE && along != 0.0 {
            let m = max(abs(along), abs(across));
            along /= m;
            across /= m;
        }
    }
    let base = select(ca, cb, at_b);
    let s = select(sa, sb, at_b) + (dir * along + vec2<f32>(-dir.y, dir.x) * across) * half;
    out.position = vec4<f32>(s / px * base.w, base.z, base.w);
    out.at = select(ta, tb, at_b);
    if dashed && p.shape.y < 1.0 {
        let begun = select(v.a_along, v.b_along, start);
        let hi = f32(begun >> 16u);
        let lo = f32(begun & 0xffffu);
        let phase = fract(fract(hi * p.shape.w) + lo * p.shape.z);
        let ahead = select(0.0, f32(v.b_along - v.a_along), at_b) + along * half * globals.pixels.z;
        out.dash = phase + ahead * p.shape.z;
        out.on = p.shape.y;
    }
    return out;
}

@vertex
fn edge(v: Segment) -> Stroke {
    let p = paint_of(v);
    let half = select(0.0, p.shape.x + p.edge.a, p.edge.a > 0.0 && p.shape.x > 0.0);
    return segment(v, p, half, p.edge.rgb, false);
}

@vertex
fn line(v: Segment) -> Stroke {
    let p = paint_of(v);
    return segment(v, p, p.shape.x, p.fill.rgb, true);
}

@fragment
fn stroke(in: Stroke) -> @location(0) vec4<f32> {
    let step = fwidth(in.dash);
    let pixel = fwidth(in.at);
    if !kept(in.at, pixel) {
        discard;
    }
    let f = fract(in.dash);
    let on = in.on;
    var inside = min(f, on - f);
    if f > on {
        inside = -min(f - on, 1.0 - f);
    }
    var alpha = clamp(0.5 + inside / max(step, 1e-6), 0.0, 1.0);
    if on >= 1.0 {
        alpha = 1.0;
    }
    return vec4<f32>(in.colour.rgb, alpha);
}

@group(1) @binding(2) var atlas: texture_2d<f32>;
@group(1) @binding(3) var own: texture_2d<f32>;

struct Quad {
    @location(0) corner: vec2<f32>,
    @location(1) at: vec2<f32>,
    @location(2) size: vec2<f32>,
    @location(3) rect: vec4<u32>,
    @location(4) opacity: f32,
    @location(5) texture: u32,
    @location(6) tint: vec4<f32>,
    @location(7) axes: vec4<f32>,
    @location(8) pivot: vec2<f32>,
}

struct Picture {
    @builtin(position) position: vec4<f32>,
    @location(0) texel: vec2<f32>,
    @location(1) opacity: f32,
    @location(2) @interpolate(flat) texture: u32,
    @location(3) tint: vec4<f32>,
    @location(4) @interpolate(flat) rect: vec4<u32>,
}

@vertex
fn sprite(q: Quad) -> Picture {
    let d = q.corner * q.size - q.pivot;
    let at = q.at + q.pivot + q.axes.xy * d.x + q.axes.zw * d.y;
    let half = globals.pixels.xy;
    var out: Picture;
    out.position = vec4<f32>(at.x / half.x - 1.0, 1.0 - at.y / half.y, 0.0, 1.0);
    out.texel = vec2<f32>(q.rect.xy) + q.corner * vec2<f32>(q.rect.zw);
    out.opacity = q.opacity;
    out.texture = q.texture;
    out.tint = q.tint;
    out.rect = q.rect;
    return out;
}

// A picture's colour between its texels, never past its rect; straight alpha, so each texel weighs by its own.
fn blended(sheet: texture_2d<f32>, texel: vec2<f32>, rect: vec4<u32>) -> vec4<f32> {
    let low = vec2<i32>(rect.xy);
    let high = low + vec2<i32>(rect.zw) - 1;
    let base = floor(texel - 0.5);
    let f = texel - 0.5 - base;
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let step = vec2<i32>(i & 1, i >> 1u);
        let c = textureLoad(sheet, clamp(vec2<i32>(base) + step, low, high), 0);
        let w = mix(1.0 - f, f, vec2<f32>(step));
        sum += vec4<f32>(c.rgb * c.a, c.a) * w.x * w.y;
    }
    return vec4<f32>(sum.rgb / max(sum.a, 1e-6), sum.a);
}

@fragment
fn picture(in: Picture) -> @location(0) vec4<f32> {
    var c: vec4<f32>;
    if in.texture == 1u {
        c = blended(own, in.texel, in.rect);
    } else {
        c = blended(atlas, in.texel, in.rect);
    }
    let rgb = select(c.rgb, in.tint.rgb, in.tint.a > 0.0);
    return vec4<f32>(rgb, c.a * in.opacity);
}

struct VolumeCorner {
    @location(0) at: vec2<u32>,
    @location(1) heights: vec2<u32>,
    @location(2) bits: vec2<u32>,
}

struct WallVertex {
    @location(0) shape: vec2<f32>,
    @location(1) a_at: vec2<u32>,
    @location(2) a_heights: vec2<u32>,
    @location(3) a_bits: vec2<u32>,
    @location(4) b_at: vec2<u32>,
    @location(5) b_heights: vec2<u32>,
}

struct ModelVertex {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) at: vec2<u32>,
    @location(4) bits: vec2<u32>,
}

struct Surface {
    p: vec3<f32>,
    normal: vec3<f32>,
    colour: vec4<f32>,
    metres: f32,
    above: f32,
    at: vec2<f32>,
}

struct Raised {
    @builtin(position) position: vec4<f32>,
    @location(0) colour: vec4<f32>,
    @location(1) light: vec4<f32>,
    @location(2) cover: vec4<f32>,
    @location(3) facing: vec4<f32>,
    @location(4) at: vec2<f32>,
}

// Raised, with a floodlit model's own colour facing the floodlights and the share of its height.
struct Floodlit {
    @builtin(position) position: vec4<f32>,
    @location(0) colour: vec4<f32>,
    @location(1) light: vec4<f32>,
    @location(2) cover: vec4<f32>,
    @location(3) facing: vec4<f32>,
    @location(4) at: vec2<f32>,
    @location(5) own: vec4<f32>,
}

struct Shaded {
    @builtin(position) position: vec4<f32>,
    @location(0) shadow: vec3<f32>,
    @location(1) cover: vec2<f32>,
    @location(2) at: vec2<f32>,
}

struct Covered {
    @builtin(position) position: vec4<f32>,
    @location(0) metres: f32,
}

fn up_at(p: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(p.x, p.y, p.z + 1.0);
}

fn height(steps: u32) -> f32 {
    return f32(steps) * HEIGHT_STEP * globals.tilt.w;
}

fn roof_surface(c: VolumeCorner) -> Surface {
    let g = ground(c.at);
    let n = up_at(g);
    let top = f32(c.heights.y) * HEIGHT_STEP;
    let above = (f32(c.heights.y) - f32(c.heights.x)) * HEIGHT_STEP;
    return Surface(g + n * height(c.heights.y), normalize(n), tints.roofs[c.bits.x], top, above, vec2<f32>(c.at));
}

fn wall_surface(v: WallVertex) -> Surface {
    let pa = ground(v.a_at);
    let pb = ground(v.b_at);
    let at_b = v.shape.x > 0.5;
    let g = select(pa, pb, at_b);
    let n = up_at(g);
    let heights = select(v.a_heights, v.b_heights, at_b);
    let h = select(heights.x, heights.y, v.shape.y > 0.5);
    var colour = tints.walls[v.a_bits.x];
    if v.a_bits.y == 0u {
        colour.a = 0.0;
    }
    let metres = f32(h) * HEIGHT_STEP;
    let above = (f32(h) - f32(heights.x)) * HEIGHT_STEP;
    let at = vec2<f32>(select(v.a_at, v.b_at, at_b));
    return Surface(g + n * height(h), normalize(cross(n, pb - pa)), colour, metres, above, at);
}

fn reach_share(p0: vec3<f32>) -> f32 {
    let r = draw.reach;
    if r.y <= 0.0 {
        return 1.0;
    }
    return clamp((r.y - clip(p0).w) / (r.y - r.x), 0.0, 1.0);
}

fn model_surface(v: ModelVertex, in_maps: bool) -> Surface {
    let p0 = ground(v.at);
    let turn = f32(v.bits.x) * TURN_STEP;
    let s = sin(turn);
    let c = cos(turn);
    var east = vec3<f32>(1.0, 0.0, 0.0);
    var north = vec3<f32>(0.0, 1.0, 0.0);
    var up = normalize(up_at(p0));
    if draw.cap.y > 0.5 {
        let g = globals.screen;
        let t = globals.tilt;
        let right = vec3<f32>(g.x, -g.y, 0.0);
        let ahead = vec3<f32>(g.y, g.x, 0.0);
        let rise = ahead * t.x + vec3<f32>(0.0, 0.0, t.y);
        east = right * g.x + rise * g.y;
        north = rise * g.x - right * g.y;
        up = vec3<f32>(0.0, 0.0, t.x) - ahead * t.y;
    }
    let ax = east * c - north * s;
    let az = -east * s - north * c;
    var size = f32(v.bits.y) / SIZE_ONE * draw.cap.x;
    if in_maps {
        size *= reach_share(p0);
    }
    let k = size * globals.tilt.w;
    let q = v.position;
    let p = p0 + (ax * q.x + az * q.z + up * q.y) * k;
    let m = v.normal.xyz;
    let normal = ax * m.x + az * m.z + up * m.y;
    let metres = q.y * size;
    return Surface(p, normalize(normal), v.colour * draw.tint, metres, metres, vec2<f32>(v.at));
}

fn shadow_at(p: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        dot(globals.shadow_x.xyz, p) + globals.shadow_x.w,
        dot(globals.shadow_y.xyz, p) + globals.shadow_y.w,
        dot(globals.shadow_z.xyz, p) + globals.shadow_z.w,
    );
}

fn received(p: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let texel = 1.0 / (SHADOW_SIDE * min(length(globals.shadow_x.xyz), length(globals.shadow_y.xyz)));
    return shadow_at(p + normal * (SHADOW_OFFSET * texel));
}

fn visibility(s: vec3<f32>) -> f32 {
    let d = 0.5 / SHADOW_SIDE;
    let depth = min(s.z, 1.0);
    let v = 0.25 * (textureSampleCompareLevel(shadow_map, shadow_test, s.xy + vec2<f32>(-d, -d), depth)
        + textureSampleCompareLevel(shadow_map, shadow_test, s.xy + vec2<f32>(d, -d), depth)
        + textureSampleCompareLevel(shadow_map, shadow_test, s.xy + vec2<f32>(-d, d), depth)
        + textureSampleCompareLevel(shadow_map, shadow_test, s.xy + vec2<f32>(d, d), depth));
    let edge = min(min(s.x, 1.0 - s.x), min(s.y, 1.0 - s.y));
    return mix(v, 1.0, clamp(1.0 - edge / SHADOW_FADE, 0.0, 1.0));
}

fn cover_at(p: vec3<f32>) -> vec2<f32> {
    return vec2<f32>(
        dot(lighting.cover_x.xyz, p) + lighting.cover_x.w,
        dot(lighting.cover_y.xyz, p) + lighting.cover_y.w,
    );
}

// The height standing `d` metres from `start`, turned to the side the surface faces.
fn covered(start: vec2<f32>, d: vec2<f32>, ahead: vec2<f32>, per_m: vec2<f32>) -> f32 {
    let toward = d - 2.0 * min(dot(d, ahead), 0.0) * ahead;
    return textureSampleLevel(cover_map, cover_linear, start + toward * per_m, 0.0).r * COVER_TOP_M;
}

fn occlusion(at: vec2<f32>, metres: f32, facing: vec2<f32>, above: f32) -> f32 {
    if lighting.shape.x <= 0.0 {
        return 0.0;
    }
    let per_m = vec2<f32>(length(lighting.cover_x.xyz), length(lighting.cover_y.xyz)) * globals.tilt.w;
    let level = dot(facing, facing) > 0.5;
    let ahead = select(vec2<f32>(0.0), facing * inverseSqrt(max(dot(facing, facing), 1e-12)), level);
    let start = at + ahead * (COVER_OFFSET / COVER_SIDE);
    let near = 0.5 * OCCLUSION_M;
    let diagonal = near * HALF_SQRT2;
    let far = vec4<f32>(
        covered(start, vec2<f32>(OCCLUSION_M, 0.0), ahead, per_m),
        covered(start, vec2<f32>(0.0, OCCLUSION_M), ahead, per_m),
        covered(start, vec2<f32>(-OCCLUSION_M, 0.0), ahead, per_m),
        covered(start, vec2<f32>(0.0, -OCCLUSION_M), ahead, per_m),
    );
    let close = vec4<f32>(
        covered(start, vec2<f32>(diagonal, diagonal), ahead, per_m),
        covered(start, vec2<f32>(-diagonal, diagonal), ahead, per_m),
        covered(start, vec2<f32>(-diagonal, -diagonal), ahead, per_m),
        covered(start, vec2<f32>(diagonal, -diagonal), ahead, per_m),
    );
    var o = dot(saturate((far - metres) / OCCLUSION_M) + saturate((close - metres) / near), vec4<f32>(0.125));
    if level {
        o = max(o, CONTACT * clamp(1.0 - above / CONTACT_M, 0.0, 1.0));
    }
    let edge = min(min(at.x, 1.0 - at.x), min(at.y, 1.0 - at.y));
    return o * clamp(edge / COVER_FADE, 0.0, 1.0);
}

fn light_of(normal_sun: f32, skyward: f32, v: f32, o: f32, landmark: bool) -> vec3<f32> {
    let sky = select(lighting.sky.rgb, lighting.landmark_sky.rgb, landmark);
    let sun = select(lighting.sun.rgb, lighting.landmark_sun.rgb, landmark);
    return sky * (skyward * (1.0 - lighting.shape.x * o)) + sun * (normal_sun * v);
}

fn lit(s: Surface) -> Raised {
    var out: Raised;
    out.position = clip(s.p);
    if s.colour.a == 0.0 {
        out.position = AWAY;
    }
    out.colour = s.colour;
    let n = s.normal;
    let toward = dot(n, globals.sun.xyz);
    let thrown = GROUND_BOUNCE * (1.0 - n.z) * 0.5;
    out.light = vec4<f32>(received(s.p, n), max(toward, 0.0) + select(0.0, thrown * globals.sun.z, toward > 0.0));
    out.cover = vec4<f32>(cover_at(s.p), s.metres, s.above);
    let skyward = (1.0 + n.z) * 0.5 + thrown;
    out.facing = vec4<f32>(n.x, n.y, skyward, out.position.w / globals.frame.w);
    out.at = s.at;
    return out;
}

fn covering(s: Surface) -> Covered {
    var out: Covered;
    let c = cover_at(s.p);
    out.position = vec4<f32>(2.0 * c.x - 1.0, 1.0 - 2.0 * c.y, 0.5, 1.0);
    if s.colour.a == 0.0 {
        out.position = AWAY;
    }
    out.metres = s.metres;
    return out;
}

fn caster(s: Surface) -> vec4<f32> {
    if s.colour.a == 0.0 {
        return AWAY;
    }
    let m = shadow_at(s.p);
    return vec4<f32>(2.0 * m.x - 1.0, 1.0 - 2.0 * m.y, m.z, 1.0);
}

@vertex
fn roof(c: VolumeCorner) -> Raised {
    return lit(roof_surface(c));
}

@vertex
fn wall(v: WallVertex) -> Raised {
    return lit(wall_surface(v));
}

@vertex
fn model(v: ModelVertex) -> Raised {
    return lit(model_surface(v, false));
}

@vertex
fn model_lit(v: ModelVertex) -> Floodlit {
    let s = model_surface(v, false);
    let r = lit(s);
    let own = vec4<f32>(v.colour.rgb * (FLOOD_SIDE - FLOOD_UP * s.normal.z), v.position.y / draw.flood.w);
    return Floodlit(r.position, r.colour, r.light, r.cover, r.facing, r.at, own);
}

@vertex
fn roof_cast(c: VolumeCorner) -> @builtin(position) vec4<f32> {
    return caster(roof_surface(c));
}

@vertex
fn wall_cast(v: WallVertex) -> @builtin(position) vec4<f32> {
    return caster(wall_surface(v));
}

@vertex
fn model_cast(v: ModelVertex) -> @builtin(position) vec4<f32> {
    return caster(model_surface(v, true));
}

@vertex
fn roof_cover(c: VolumeCorner) -> Covered {
    return covering(roof_surface(c));
}

@vertex
fn model_cover(v: ModelVertex) -> Covered {
    return covering(model_surface(v, true));
}

@fragment
fn cover_height(in: Covered) -> @location(0) vec4<f32> {
    return vec4<f32>(floor(max(in.metres, 0.0)) / COVER_TOP_M, 0.0, 0.0, 1.0);
}

fn surface(in: Raised) -> vec3<f32> {
    let v = visibility(in.light.xyz);
    let o = occlusion(in.cover.xy, in.cover.z, in.facing.xy, in.cover.w);
    let l = light_of(in.light.w, in.facing.z, v, o, draw.cap.z > 0.5);
    return in.colour.rgb * pow(l, vec3<f32>(lighting.shape.y));
}

fn hazed(colour: vec3<f32>, in: Raised) -> vec4<f32> {
    var out = colour;
    if globals.haze.a > 0.0 && draw.cap.w > 0.5 {
        out = mix(out, globals.haze.rgb, haze_of(in.facing.w));
    }
    return vec4<f32>(out, 1.0);
}

@fragment
fn shaded(in: Raised) -> @location(0) vec4<f32> {
    let pixel = fwidth(in.at);
    if !kept(in.at, pixel) {
        discard;
    }
    return hazed(surface(in), in);
}

@fragment
fn floodlit(in: Floodlit) -> @location(0) vec4<f32> {
    let pixel = fwidth(in.at);
    if !kept(in.at, pixel) {
        discard;
    }
    let r = Raised(in.position, in.colour, in.light, in.cover, in.facing, in.at);
    let fall = mix(1.0, FLOOD_TOP, clamp(in.own.a, 0.0, 1.0));
    return hazed(surface(r) + in.own.rgb * draw.flood.rgb * fall, r);
}

@vertex
fn shade(corner: Corner) -> Shaded {
    let p = ground(corner.at);
    var out: Shaded;
    out.position = clip(p);
    out.shadow = received(p, normalize(up_at(p)));
    out.cover = cover_at(p);
    out.at = vec2<f32>(corner.at);
    return out;
}

@fragment
fn darken(in: Shaded) -> @location(0) vec4<f32> {
    let pixel = fwidth(in.at);
    if !kept(in.at, pixel) {
        discard;
    }
    let v = visibility(in.shadow);
    let o = occlusion(in.cover, 0.0, vec2<f32>(0.0), 0.0);
    let open = light_of(max(globals.sun.z, 0.0), 1.0, 1.0, 0.0, false);
    let l = light_of(max(globals.sun.z, 0.0), 1.0, v, o, false) / max(open, vec3<f32>(1e-6));
    return vec4<f32>(pow(l, vec3<f32>(lighting.shape.y)), 1.0);
}

struct Lit {
    @builtin(position) position: vec4<f32>,
    @location(0) t: vec2<f32>,
    @location(1) per_post: f32,
    @location(2) polar: f32,
}

@vertex
fn relief(corner: Corner) -> Lit {
    let cos_lat = 1.0 / cosh(globals.frame.x + north_m(corner.at));
    var out: Lit;
    out.position = clip(ground(corner.at));
    out.t = vec2<f32>(corner.at) / GRID;
    out.per_post = globals.tilt.w * exp2(f32(19u - draw.origin.z)) / (FOUR_PI * cos_lat);
    out.polar = 1.0 - smoothstep(COS_CAP, COS_POLAR, cos_lat);
    return out;
}

fn soft(x: f32) -> f32 {
    return x * inverseSqrt(1.0 + x * x);
}

fn height_at(c: vec2<f32>) -> f32 {
    return textureSampleLevel(heights, heights_linear, c, 0.0).r;
}

@fragment
fn relief_light(in: Lit) -> @location(0) vec4<f32> {
    let at = in.t * GRID;
    let pixel = fwidth(at);
    if !kept(at, pixel) {
        discard;
    }
    let side = f32(textureDimensions(heights).x);
    let cells = side - 3.0;
    let c = (in.t * cells + 1.5) / side;
    let step = 0.5 / side;
    let h = height_at(c);
    let east = height_at(c + vec2<f32>(step, 0.0));
    let west = height_at(c - vec2<f32>(step, 0.0));
    let north = height_at(c - vec2<f32>(0.0, step));
    let south = height_at(c + vec2<f32>(0.0, step));
    let scale = 2.0 * in.per_post * cells * shading.shape.x;
    let sun = globals.sun.xyz;
    let toward = -scale * ((east - west) * sun.x + (north - south) * sun.y) / sun.z;
    let around = height_at(c + vec2<f32>(2.0 * step, 0.0)) + height_at(c - vec2<f32>(2.0 * step, 0.0))
        + height_at(c + vec2<f32>(0.0, 2.0 * step)) + height_at(c - vec2<f32>(0.0, 2.0 * step));
    let hollow = scale * (around - 4.0 * h);
    let below = min(h + draw.cap.x, 0.0);
    let deep = mix(1.0 - exp2(below * shading.shape.y), select(0.0, 1.0, below < 0.0), in.polar);
    let shade = (soft(toward) - RELIEF_HOLLOW * soft(hollow)) * mix(1.0, shading.shape.w, deep) * (1.0 - in.polar);
    let f = clamp(1.0 + shading.depth.w * shade, 0.0, 2.0);
    let m = f * mix(vec3<f32>(1.0), shading.depth.rgb, deep);
    return vec4<f32>(pow(m, vec3<f32>(shading.shape.z)) / 2.0, 1.0);
}

struct GlowPoint {
    @location(0) corner: vec2<f32>,
    @location(1) at: vec2<u32>,
    @location(2) colour: vec4<f32>,
    @location(3) size: f32,
    @location(4) brightness: vec2<f32>,
}

struct GlowOut {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) light: vec4<f32>,
}

// Whether a place on the ground faces the eye, not hidden behind the globe's edge.
fn in_sight(p: vec3<f32>) -> bool {
    let ahead = p.x * globals.screen.y + p.y * globals.screen.x;
    return globals.frame.w * (globals.tilt.x * (1.0 + p.z) - globals.tilt.y * ahead) + p.z > 0.0;
}

@vertex
fn glow_point(g: GlowPoint) -> GlowOut {
    let p = ground(g.at);
    let size = g.size * draw.cap.x;
    let wide = max(size, GLOW_LEAST);
    let share = size / wide;
    let brightness = mix(g.brightness.x, g.brightness.y, draw.cap.y) * g.colour.a * share * share;
    var out: GlowOut;
    out.position = AWAY;
    out.at = g.corner * 2.0 - 1.0;
    out.light = vec4<f32>(g.colour.rgb, brightness);
    if brightness > 0.0 && in_sight(p) {
        let centre = clip(p);
        let reach = out.at * vec2<f32>(0.5, -0.5) * wide / globals.pixels.xy;
        out.position = vec4<f32>(centre.xy + reach * centre.w, centre.zw);
    }
    return out;
}

// A small bright middle in a wide soft halo, 1 at the centre and 0 at the edge. Many together come near their own colour, never white.
@fragment
fn glow_light(in: GlowOut) -> @location(0) vec4<f32> {
    let f = max(1.0 - dot(in.at, in.at), 0.0);
    let f2 = f * f;
    let f4 = f2 * f2;
    let f8 = f4 * f4;
    let light = pow(mix(f8 * f8, f2 * f, GLOW_HALO) * in.light.a, draw.cap.z);
    return vec4<f32>(in.light.rgb, 1.0) * light;
}

struct SkyOut {
    @builtin(position) position: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

@vertex
fn sky(@builtin(vertex_index) i: u32) -> SkyOut {
    let ndc = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    var out: SkyOut;
    out.position = vec4<f32>(ndc, 0.0, 1.0);
    out.ndc = ndc;
    return out;
}

fn forward() -> vec3<f32> {
    let s = globals.screen;
    let t = globals.tilt;
    return vec3<f32>(t.y * s.y, t.y * s.x, -t.x);
}

fn view_ray(ndc: vec2<f32>) -> vec3<f32> {
    let s = globals.screen;
    let t = globals.tilt;
    let right = vec3<f32>(s.x, -s.y, 0.0);
    let up = vec3<f32>(t.x * s.y, t.x * s.x, t.y);
    return ndc.x / s.z * right + ndc.y / s.w * up + forward();
}

fn rim(d: vec3<f32>) -> f32 {
    let to_centre = vec3<f32>(0.0, 0.0, -1.0) + globals.frame.w * forward();
    let across = length(cross(to_centre, d)) / length(d);
    return select(length(to_centre), across, dot(to_centre, d) > 0.0);
}

fn haze_of(r: f32) -> f32 {
    return globals.haze.a * smoothstep(HAZE_FROM, HAZE_FULL, r);
}

fn pcg(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn on_screen(g: vec3<f32>, east: vec3<f32>, north: vec3<f32>, up: vec3<f32>) -> vec3<f32> {
    let p = vec3<f32>(dot(g, east), dot(g, north), dot(g, up));
    let s = globals.screen;
    let t = globals.tilt;
    let right = vec3<f32>(s.x, -s.y, 0.0);
    let above = vec3<f32>(t.x * s.y, t.x * s.x, t.y);
    let depth = dot(p, forward());
    return vec3<f32>(vec2<f32>(dot(p, right) * s.z, dot(p, above) * s.w) / depth * globals.pixels.xy, depth);
}

@fragment
fn stars(in: SkyOut) -> @location(0) vec4<f32> {
    let d = view_ray(in.ndc);
    if rim(d) < 1.0 {
        discard;
    }
    let w = space.world;
    let east = vec3<f32>(-w.y, w.x, 0.0);
    let north = vec3<f32>(-w.z * w.x, -w.z * w.y, w.w);
    let up = vec3<f32>(w.w * w.x, w.w * w.y, w.z);
    let g = d.x * east + d.y * north + d.z * up;
    let a = abs(g);
    var axis = 2u;
    var major = g.z;
    var st = g.xy;
    if a.x >= a.y && a.x >= a.z {
        axis = 0u;
        major = g.x;
        st = g.yz;
    } else if a.y >= a.z {
        axis = 1u;
        major = g.y;
        st = g.zx;
    }
    let u = atan(st / abs(major)) / QUARTER_PI;
    let cell = vec2<u32>(clamp(floor((u + 1.0) * 0.5 * STAR_CELLS), vec2<f32>(0.0), vec2<f32>(STAR_CELLS - 1.0)));
    let face = axis * 2u + select(0u, 1u, major < 0.0);
    let h = pcg((face * u32(STAR_CELLS) + cell.y) * u32(STAR_CELLS) + cell.x);
    if (h & 0xffu) >= STAR_CHANCE {
        discard;
    }
    let inside = vec2<f32>(f32((h >> 8u) & 0xffu), f32((h >> 16u) & 0xffu)) / 255.0;
    let at = tan(((vec2<f32>(cell) + 0.25 + 0.5 * inside) / STAR_CELLS * 2.0 - 1.0) * QUARTER_PI);
    let one = sign(major);
    var star = vec3<f32>(at.x, at.y, one);
    if axis == 0u {
        star = vec3<f32>(one, at.x, at.y);
    } else if axis == 1u {
        star = vec3<f32>(at.y, one, at.x);
    }
    let seen = on_screen(star, east, north, up);
    let r = f32(h >> 24u) / 255.0;
    let brightness = 0.15 + 0.85 * r * r * r;
    let off = seen.xy - in.ndc * globals.pixels.xy;
    let sigma = space.stars.w;
    let alpha = select(0.0, brightness * exp(-dot(off, off) / (2.0 * sigma * sigma)), seen.z > 0.0);
    return vec4<f32>(space.stars.rgb, alpha);
}

@fragment
fn glow(in: SkyOut) -> @location(0) vec4<f32> {
    let rho = rim(view_ray(in.ndc));
    let width = space.glow.w;
    let t = (rho - (1.0 - width)) / width;
    let edge = clamp((1.0 - rho) / fwidth(rho) + 0.5, 0.0, 1.0);
    let band = clamp(t, 0.0, 1.0);
    return vec4<f32>(space.glow.rgb, select(0.0, space.fade.x * band * band * edge, t >= 0.0));
}

// The ground's view depth over the eye distance, from the ray's sphere test solved about the view's centre for precision.
@fragment
fn haze(in: SkyOut) -> @location(0) vec4<f32> {
    let d = view_ray(in.ndc);
    let w = globals.frame.w;
    let c = 2.0 * globals.tilt.x + w;
    let b = d.z - w;
    let disc = b * b - dot(d, d) * w * c;
    if b >= 0.0 || disc < 0.0 {
        discard;
    }
    return vec4<f32>(globals.haze.rgb, haze_of(c / (sqrt(disc) - b)));
}

fn lattice(v0: vec3<u32>) -> vec3<f32> {
    var v = v0 * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v ^= v >> vec3<u32>(16u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return vec3<f32>(v >> vec3<u32>(8u)) * (2.0 / 16777216.0) - 1.0;
}

fn corner(c: vec3<i32>, o: vec3<i32>, f: vec3<f32>) -> f32 {
    return dot(lattice(bitcast<vec3<u32>>(c + o)), f - vec3<f32>(o));
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let c = vec3<i32>(i);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let x0 = mix(corner(c, vec3<i32>(0, 0, 0), f), corner(c, vec3<i32>(1, 0, 0), f), u.x);
    let x1 = mix(corner(c, vec3<i32>(0, 1, 0), f), corner(c, vec3<i32>(1, 1, 0), f), u.x);
    let x2 = mix(corner(c, vec3<i32>(0, 0, 1), f), corner(c, vec3<i32>(1, 0, 1), f), u.x);
    let x3 = mix(corner(c, vec3<i32>(0, 1, 1), f), corner(c, vec3<i32>(1, 1, 1), f), u.x);
    return mix(mix(x0, x1, u.y), mix(x2, x3, u.y), u.z);
}

// The broad octaves' sum and the whole sum; octaves finer than four pixels fade out and are skipped.
fn cloud_fbm(p0: vec3<f32>, octaves: u32, pixel: f32) -> vec2<f32> {
    var p = p0;
    var a = 0.5;
    var k = 1.0;
    var sum = 0.0;
    var broad = 0.0;
    for (var i = 0u; i < octaves; i++) {
        let fade = 1.0 - smoothstep(0.125, 0.25, pixel * k);
        if fade <= 0.0 {
            break;
        }
        sum += a * fade * noise(p);
        if i < CLOUD_BROAD {
            broad = sum;
        }
        p = OCTAVE * p;
        a *= CLOUD_GAIN;
        k *= OCTAVE_STEP;
    }
    return vec2<f32>(broad, sum);
}

fn band(lat: f32, centre: f32, width: f32) -> f32 {
    let x = (lat - centre) / width;
    return exp(-x * x);
}

fn storm_tracks(lat: f32) -> f32 {
    return band(lat, 52.0, 13.0) + band(lat, -54.0, 12.0);
}

fn cloud_cover(lat: f32) -> f32 {
    return 0.2 + 0.4 * band(lat, 6.0, 6.0) + 0.35 * storm_tracks(lat) - 0.12 * band(abs(lat), 25.0, 8.0);
}

struct Cloud {
    p: vec3<f32>,
    shift: f32,
}

// Where a point on the unit sphere reads the cloud noise, and how much its latitude, storms and fronts add.
fn cloud_at(g: vec3<f32>) -> Cloud {
    let lat0 = degrees(asin(clamp(g.z, -1.0, 1.0)));
    var lat = lat0;
    var lon = degrees(atan2(g.y, g.x));
    var boost = 0.0;
    var storms = STORMS;
    for (var i = 0u; i < STORM_COUNT; i++) {
        let s = storms[i];
        let y = lat - s.x;
        if abs(y) > 2.5 * s.z {
            continue;
        }
        let cl = cos(radians(s.x));
        let x = (fract((lon - s.y) / 360.0 + 0.5) - 0.5) * 360.0 * cl;
        let r2 = (x * x + y * y) / (s.z * s.z);
        if r2 > 6.25 {
            continue;
        }
        let a = -s.w * exp(-r2);
        let sa = sin(a);
        let ca = cos(a);
        lat = s.x + x * sa + y * ca;
        lon = s.y + (x * ca - y * sa) / cl;
        boost += 0.1 * exp(-r2);
    }
    let la = radians(lat);
    let lo = radians(lon);
    let q = vec3<f32>(cos(la) * cos(lo), cos(la) * sin(lo), sin(la));
    let s = vec3<f32>(q.xy, q.z * CLOUD_STRETCH) * CLOUD_FREQ;
    let h = 0.5 * s;
    let warp = vec3<f32>(
        noise(h + vec3<f32>(5.2, 1.3, 7.7)),
        noise(h + vec3<f32>(1.7, 9.2, 3.4)),
        noise(h + vec3<f32>(8.3, 2.8, 4.1)),
    );
    let p = s + warp * CLOUD_WARP;
    let ridge = 1.0 - abs(noise(0.6 * p + vec3<f32>(2.9, 7.1, 5.3)));
    let front = CLOUD_FRONT * storm_tracks(lat0) * pow(ridge, 8.0);
    let cover = cloud_cover(lat0) + boost + 0.25 * noise(g * 1.7 + vec3<f32>(3.1, 6.2, 0.4));
    return Cloud(p, (cover - CLOUD_CLEAR) * 0.9 + front);
}

// Density from 0 to 1 for noise values from the broad octaves and from all of them.
fn cloud_shape(v: vec2<f32>) -> vec2<f32> {
    let body = smoothstep(vec2<f32>(0.0), vec2<f32>(CLOUD_EDGE), v) * mix(vec2<f32>(0.45), vec2<f32>(1.0), smoothstep(vec2<f32>(0.0), vec2<f32>(CLOUD_THICK), v));
    return 0.15 * smoothstep(vec2<f32>(-0.12), vec2<f32>(0.0), v) + 0.85 * body;
}

@group(0) @binding(2) var<uniform> cube_face: vec4<f32>;
@group(2) @binding(7) var cloud_map: texture_cube<f32>;
@group(2) @binding(8) var cloud_linear: sampler;

// One face of one level of the cloud map: the face's index and its texels per side in `cube_face`.
@fragment
fn cloud_bake(in: SkyOut) -> @location(0) vec4<f32> {
    var faces = CUBE_FACES;
    let st = in.position.xy / cube_face.y * 2.0 - 1.0;
    let g = normalize(faces[u32(cube_face.x)] * vec3<f32>(1.0, st));
    let pixel = max(length(dpdx(g)), length(dpdy(g)));
    let cloud = cloud_at(g);
    let v = cloud_fbm(cloud.p, CLOUD_OCTAVES, pixel * CLOUD_FREQ * CLOUD_STRETCH) + cloud.shift;
    return vec4<f32>(saturate((v - CLOUD_LOW) / (CLOUD_HIGH - CLOUD_LOW)), 0.0, 1.0);
}

fn cloud_field(g: vec3<f32>) -> vec2<f32> {
    return CLOUD_LOW + (CLOUD_HIGH - CLOUD_LOW) * textureSample(cloud_map, cloud_linear, g).xy;
}

// Clouds over the globe's ground, lit from the sun's side, with their shadow beneath, premultiplied.
@fragment
fn clouds(in: SkyOut) -> @location(0) vec4<f32> {
    let d = view_ray(in.ndc);
    let w = globals.frame.w;
    let c = 2.0 * globals.tilt.x + w;
    let b = d.z - w;
    let disc = b * b - dot(d, d) * w * c;
    let t = w * c / (sqrt(max(disc, 0.0)) - b);
    let at = t * d - w * forward() + vec3<f32>(0.0, 0.0, 1.0);
    let k = space.world;
    let east = vec3<f32>(-k.y, k.x, 0.0);
    let north = vec3<f32>(-k.z * k.x, -k.z * k.y, k.w);
    let up = vec3<f32>(k.w * k.x, k.w * k.y, k.z);
    let g = normalize(at.x * east + at.y * north + at.z * up);
    let rho = rim(d);
    let edge = clamp((1.0 - rho) / fwidth(rho) + 0.5, 0.0, 1.0);
    let sun = globals.sun.x * east + globals.sun.y * north + globals.sun.z * up;
    let high = dot(g, sun);
    let lift = (sun - g * high) * (CLOUD_LIFT / max(high, 0.3));
    let here = cloud_shape(cloud_field(g));
    let toward = cloud_shape(cloud_field(normalize(g + lift))).x;
    if b >= 0.0 || disc < 0.0 {
        discard;
    }
    let strength = space.clouds.a * edge;
    let alpha = strength * here.y;
    let shadow = CLOUD_SHADOW * strength * toward;
    let lit = clamp(1.0 + CLOUD_RELIEF * (here.x - toward), 0.6, 1.2);
    return vec4<f32>(space.clouds.rgb * lit * alpha, 1.0 - (1.0 - alpha) * (1.0 - shadow));
}
