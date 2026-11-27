// Corner minus centre in whole world steps, then onto the sphere by difference formulas.

struct Globals {
    // The view centre: x in 2^32 steps east from -180, y in 2^31 steps south from Mercator's edge.
    centre: vec4<u32>,
    // The centre's Mercator m, the sine and cosine of its latitude, the camera's height above it.
    frame: vec4<f32>,
    // Cosine and sine of the bearing, then the clip scale in x and y.
    screen: vec4<f32>,
}

struct Draw {
    // The tile's origin on both world axes, then the shifts from its grid steps to world steps.
    origin: vec4<u32>,
    // Caps only: the latitude at the first row and at the last, and the row count.
    cap: vec4<f32>,
}

struct Palette {
    colours: array<vec4<f32>, 256>,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var<uniform> draw: Draw;
@group(1) @binding(0) var<uniform> palette: Palette;

struct Corner {
    @location(0) at: vec2<u32>,
    @location(1) paint: u32,
}

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) colour: vec4<f32>,
}

const X_STEP: f32 = 1.4629180792671596e-9;
const Y_STEP: f32 = 2.9258361585343192e-9;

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

fn place(p: vec3<f32>, paint: u32) -> Out {
    let s = globals.screen;
    let x = p.x * s.x - p.y * s.y;
    let y = p.x * s.y + p.y * s.x;
    let colour = palette.colours[paint];
    var out: Out;
    out.position = vec4<f32>(x * s.z, y * s.w, 0.0, globals.frame.w - p.z);
    if colour.a == 0.0 {
        out.position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    }
    out.colour = colour;
    return out;
}

@vertex
fn tile(corner: Corner) -> Out {
    let o = draw.origin;
    let wx = o.x + (corner.at.x << o.z);
    let wy = o.y + (corner.at.y << o.w);
    let dl = f32(bitcast<i32>(wx - globals.centre.x)) * X_STEP;
    let dm = -f32(bitcast<i32>(wy - globals.centre.y)) * Y_STEP;
    let mc = globals.frame.x;
    let sech_m = 1.0 / cosh(mc + dm);
    let k = sech_m * globals.frame.z;
    let sin_d = sinh_s(dm) * k;
    let cos_d = -2.0 * sinh(mc + 0.5 * dm) * sinh_s(0.5 * dm) * k;
    return place(local(cos_d, sin_d, sech_m, dl), corner.paint);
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
