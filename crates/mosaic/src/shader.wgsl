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
}

struct Draw {
    origin: vec4<u32>,
    cap: vec4<f32>,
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

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var<uniform> draw: Draw;
@group(1) @binding(0) var<uniform> palette: Palette;
@group(1) @binding(1) var<uniform> paints: Paints;

struct Corner {
    @location(0) at: vec2<u32>,
    @location(1) paint: u32,
}

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) colour: vec4<f32>,
}

struct Segment {
    @location(0) shape: vec3<f32>,
    @location(1) a_at: vec2<u32>,
    @location(2) a_along: u32,
    @location(3) a_bits: u32,
    @location(4) b_at: vec2<u32>,
    @location(5) b_along: u32,
    @location(6) b_bits: u32,
}

struct Stroke {
    @builtin(position) position: vec4<f32>,
    @location(0) colour: vec4<f32>,
    @location(1) dash: vec2<f32>,
}

const X_STEP: f32 = 1.4629180792671596e-9;
const Y_STEP: f32 = 2.9258361585343192e-9;
const END_FIRST: u32 = 1u;
const END_LAST: u32 = 2u;
const END_CUT: u32 = 4u;
const BUTT: u32 = 1u;
const SQUARE: u32 = 2u;
const AWAY: vec4<f32> = vec4<f32>(2.0, 2.0, 2.0, 1.0);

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

fn ground(at: vec2<u32>) -> vec3<f32> {
    let o = draw.origin;
    let wx = o.x + (at.x << o.z);
    let wy = o.y + (at.y << o.w);
    let dl = f32(bitcast<i32>(wx - globals.centre.x)) * X_STEP;
    let dm = -f32(bitcast<i32>(wy - globals.centre.y)) * Y_STEP;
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

fn place(p: vec3<f32>, paint: u32) -> Out {
    let colour = palette.colours[paint];
    var out: Out;
    out.position = clip(p);
    if colour.a == 0.0 {
        out.position = AWAY;
    }
    out.colour = colour;
    return out;
}

@vertex
fn tile(corner: Corner) -> Out {
    return place(ground(corner.at), corner.paint);
}

@vertex
fn cap(corner: Corner) -> Out {
    let dl = f32(bitcast<i32>((corner.at.x << 19u) - globals.centre.x)) * X_STEP;
    let lat = mix(draw.cap.x, draw.cap.y, f32(corner.at.y) / draw.cap.z);
    let cl = cos(lat);
    return place(local(cl - globals.frame.z, sin(lat) - globals.frame.y, cl, dl), corner.paint);
}

@fragment
fn fill(in: Out) -> @location(0) vec4<f32> {
    return in.colour;
}

fn segment(v: Segment, p: Paint, half: f32, colour: vec3<f32>, dashed: bool) -> Stroke {
    var out: Stroke;
    out.position = AWAY;
    out.colour = vec4<f32>(colour, 1.0);
    out.dash = vec2<f32>(0.0, 1.0);
    let a_end = (v.a_bits >> 8u) & 0xffu;
    let b_end = (v.b_bits >> 8u) & 0xffu;
    if half <= 0.0 || (a_end & END_LAST) != 0u {
        return out;
    }
    let pa = ground(v.a_at);
    let pb = ground(v.b_at);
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
    let near = globals.tilt.z;
    if ca.w < near && cb.w < near {
        return out;
    }
    if ca.w < near {
        ca = mix(ca, cb, min((near * 1.01 - ca.w) / (cb.w - ca.w), 1.0));
    } else if cb.w < near {
        cb = mix(cb, ca, min((near * 1.01 - cb.w) / (ca.w - cb.w), 1.0));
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
    let at_b = v.shape.x > 0.5;
    let end = select(a_end, b_end, at_b);
    var along = v.shape.y;
    var across = v.shape.z;
    if (end & END_CUT) == 0u && (end & (END_FIRST | END_LAST)) != 0u {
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
    if dashed && p.shape.y < 1.0 {
        let hi = f32(v.a_along >> 16u);
        let lo = f32(v.a_along & 0xffffu);
        let phase = fract(fract(hi * p.shape.w) + lo * p.shape.z);
        let ahead = select(0.0, f32(v.b_along - v.a_along), at_b) + along * half * globals.pixels.z;
        out.dash = vec2<f32>(phase + ahead * p.shape.z, p.shape.y);
    }
    return out;
}

@vertex
fn edge(v: Segment) -> Stroke {
    let p = paints.classes[v.a_bits & 0xffu];
    let half = select(0.0, p.shape.x + p.edge.a, p.edge.a > 0.0 && p.shape.x > 0.0);
    return segment(v, p, half, p.edge.rgb, false);
}

@vertex
fn line(v: Segment) -> Stroke {
    let p = paints.classes[v.a_bits & 0xffu];
    return segment(v, p, p.shape.x, p.fill.rgb, true);
}

@fragment
fn stroke(in: Stroke) -> @location(0) vec4<f32> {
    let step = fwidth(in.dash.x);
    let f = fract(in.dash.x);
    let on = in.dash.y;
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
@group(1) @binding(4) var nearest: sampler;

struct Quad {
    @location(0) corner: vec2<f32>,
    @location(1) at: vec2<f32>,
    @location(2) size: vec2<f32>,
    @location(3) rect: vec4<u32>,
    @location(4) opacity: f32,
    @location(5) texture: u32,
    @location(6) tint: vec4<f32>,
}

struct Picture {
    @builtin(position) position: vec4<f32>,
    @location(0) texel: vec2<f32>,
    @location(1) opacity: f32,
    @location(2) @interpolate(flat) texture: u32,
    @location(3) tint: vec4<f32>,
}

@vertex
fn sprite(q: Quad) -> Picture {
    let at = q.at + q.corner * q.size;
    let half = globals.pixels.xy;
    var out: Picture;
    out.position = vec4<f32>(at.x / half.x - 1.0, 1.0 - at.y / half.y, 0.0, 1.0);
    out.texel = vec2<f32>(q.rect.xy) + q.corner * vec2<f32>(q.rect.zw);
    out.opacity = q.opacity;
    out.texture = q.texture;
    out.tint = q.tint;
    return out;
}

@fragment
fn picture(in: Picture) -> @location(0) vec4<f32> {
    let a = textureSampleLevel(atlas, nearest, in.texel / vec2<f32>(textureDimensions(atlas)), 0.0);
    let b = textureSampleLevel(own, nearest, in.texel / vec2<f32>(textureDimensions(own)), 0.0);
    let c = select(a, b, in.texture == 1u);
    let rgb = select(c.rgb, in.tint.rgb, in.tint.a > 0.0);
    return vec4<f32>(rgb, c.a * in.opacity);
}
