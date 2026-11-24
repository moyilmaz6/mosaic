// f64 functions that give the same bits on every target, for values that reach the store: musl's (fdlibm) routines
// ported to plain IEEE +, -, *, /, sqrt and bit operations, where the platform libm differs in the last ulps.
// sin, cos and tan reduce their argument for |x| < 2^20 * pi/2 only.

use std::f64::consts::{FRAC_2_PI, FRAC_PI_2, FRAC_PI_4, LN_2, LOG2_E, PI, SQRT_2};

pub fn sin(x: f64) -> f64 {
    if high(x) <= 0x3fe9_21fb {
        return k_sin(x, 0.0, false);
    }
    let (n, y0, y1) = rem_pio2(x);
    match n & 3 {
        0 => k_sin(y0, y1, true),
        1 => k_cos(y0, y1),
        2 => -k_sin(y0, y1, true),
        _ => -k_cos(y0, y1),
    }
}

pub fn cos(x: f64) -> f64 {
    if high(x) <= 0x3fe9_21fb {
        return k_cos(x, 0.0);
    }
    let (n, y0, y1) = rem_pio2(x);
    match n & 3 {
        0 => k_cos(y0, y1),
        1 => -k_sin(y0, y1, true),
        2 => -k_cos(y0, y1),
        _ => k_sin(y0, y1, true),
    }
}

pub fn tan(x: f64) -> f64 {
    if high(x) <= 0x3fe9_21fb {
        return k_tan(x, 0.0, false);
    }
    let (n, y0, y1) = rem_pio2(x);
    k_tan(y0, y1, n & 1 == 1)
}

pub fn atan(x: f64) -> f64 {
    const HI: [f64; 4] = [0.4636476090008061, FRAC_PI_4, 0.982793723247329, FRAC_PI_2];
    const LO: [f64; 4] = [
        2.2698777452961687e-17,
        3.061616997868383e-17,
        1.3903311031230998e-17,
        6.123233995736766e-17,
    ];
    const AT: [f64; 11] = [
        0.3333333333333293,
        -0.19999999999876483,
        0.14285714272503466,
        -0.11111110405462356,
        0.09090887133436507,
        -0.0769187620504483,
        0.06661073137387531,
        -0.058335701337905735,
        0.049768779946159324,
        -0.036531572744216916,
        0.016285820115365782,
    ];
    let ix = high(x);
    if ix >= 0x4410_0000 {
        return if x.is_nan() { x } else { HI[3].copysign(x) };
    }
    if ix < 0x3e40_0000 {
        return x;
    }
    let a = x.abs();
    let (id, t) = match ix {
        ..0x3fdc_0000 => (None, x),
        0x3fdc_0000..0x3fe6_0000 => (Some(0), (2.0 * a - 1.0) / (2.0 + a)),
        0x3fe6_0000..0x3ff3_0000 => (Some(1), (a - 1.0) / (a + 1.0)),
        0x3ff3_0000..0x4003_8000 => (Some(2), (a - 1.5) / (1.0 + 1.5 * a)),
        _ => (Some(3), -1.0 / a),
    };
    let z = t * t;
    let w = z * z;
    let s1 = z * (AT[0] + w * (AT[2] + w * (AT[4] + w * (AT[6] + w * (AT[8] + w * AT[10])))));
    let s2 = w * (AT[1] + w * (AT[3] + w * (AT[5] + w * (AT[7] + w * AT[9]))));
    match id {
        None => t - t * (s1 + s2),
        Some(i) => (HI[i] - (t * (s1 + s2) - LO[i] - t)).copysign(x),
    }
}

pub fn atan2(y: f64, x: f64) -> f64 {
    const PI_LO: f64 = 1.2246467991473532e-16;
    if x.is_nan() || y.is_nan() {
        return x + y;
    }
    if y == 0.0 {
        return if x.is_sign_negative() {
            PI.copysign(y)
        } else {
            y
        };
    }
    if x == 0.0 {
        return FRAC_PI_2.copysign(y);
    }
    let z = atan((y / x).abs());
    let z = if x.is_sign_negative() {
        PI - (z - PI_LO)
    } else {
        z
    };
    z.copysign(y)
}

// Not musl's asin: atan2(x, sqrt(1 - x^2)) over the ports above, so the same bits on every target.
pub fn asin(x: f64) -> f64 {
    atan2(x, ((1.0 - x) * (1.0 + x)).sqrt())
}

pub fn sinh(x: f64) -> f64 {
    let h = 0.5f64.copysign(x);
    let a = x.abs();
    let t = expm1(a);
    if a < 1.0 {
        if a < f64::from_bits(0x3e50_0000_0000_0000) {
            return x;
        }
        h * (2.0 * t - t * t / (t + 1.0))
    } else if t.is_finite() {
        h * (t + t / (t + 1.0))
    } else {
        let e = expm1(0.5 * a) + 1.0;
        h * e * e
    }
}

pub fn cosh(x: f64) -> f64 {
    let a = x.abs();
    if a < LN_2 {
        let t = expm1(a);
        return 1.0 + t * t / (2.0 * (1.0 + t));
    }
    let t = expm1(a) + 1.0;
    if t.is_finite() {
        0.5 * (t + 1.0 / t)
    } else {
        let e = expm1(0.5 * a) + 1.0;
        0.5 * e * e
    }
}

pub fn asinh(x: f64) -> f64 {
    let a = x.abs();
    let r = if a >= f64::from_bits(0x4190_0000_0000_0000) {
        log1p(a - 1.0) + LN_2
    } else if a >= 2.0 {
        log1p(2.0 * a + 1.0 / ((a * a + 1.0).sqrt() + a) - 1.0)
    } else if a >= f64::from_bits(0x3e50_0000_0000_0000) {
        log1p(a + a * a / ((a * a + 1.0).sqrt() + 1.0))
    } else {
        a
    };
    r.copysign(x)
}

pub fn log2(x: f64) -> f64 {
    const IVLN2HI: f64 = 1.4426950407214463;
    const IVLN2LO: f64 = 1.6751713164886512e-10;
    const LG1: f64 = 0.6666666666666735;
    const LG2: f64 = 0.3999999999940942;
    const LG3: f64 = 0.2857142874366239;
    const LG4: f64 = 0.22222198432149784;
    const LG5: f64 = 0.1818357216161805;
    const LG6: f64 = 0.15313837699209373;
    const LG7: f64 = 0.14798198605116586;
    let mut x = x;
    let mut ui = x.to_bits();
    let mut hx = (ui >> 32) as u32;
    let mut k = 0;
    if hx < 0x0010_0000 || hx >> 31 != 0 {
        if ui << 1 == 0 {
            return f64::NEG_INFINITY;
        }
        if hx >> 31 != 0 {
            return f64::NAN;
        }
        k -= 54;
        x *= f64::from_bits(0x4350_0000_0000_0000);
        ui = x.to_bits();
        hx = (ui >> 32) as u32;
    } else if hx >= 0x7ff0_0000 {
        return x;
    } else if hx == 0x3ff0_0000 && ui << 32 == 0 {
        return 0.0;
    }
    hx += 0x3ff0_0000 - 0x3fe6_a09e;
    k += (hx >> 20) as i32 - 0x3ff;
    hx = (hx & 0x000f_ffff) + 0x3fe6_a09e;
    let f = f64::from_bits((u64::from(hx) << 32) | (ui & 0xffff_ffff)) - 1.0;
    let hfsq = 0.5 * f * f;
    let s = f / (2.0 + f);
    let z = s * s;
    let w = z * z;
    let t1 = w * (LG2 + w * (LG4 + w * LG6));
    let t2 = z * (LG1 + w * (LG3 + w * (LG5 + w * LG7)));
    let r = t2 + t1;
    let hi = zero_low_word(f - hfsq);
    let lo = f - hi - hfsq + s * (hfsq + r);
    let val_hi = hi * IVLN2HI;
    let val_lo = (lo + hi) * IVLN2LO + lo * IVLN2HI;
    let y = f64::from(k);
    let w = y + val_hi;
    (val_lo + ((y - w) + val_hi)) + w
}

// 2^(n/16), correctly rounded: a power of two times one of 16 correctly rounded constants.
pub fn exp2_sixteenths(n: i32) -> f64 {
    const FRAC: [f64; 16] = [
        1.0,
        1.0442737824274138,
        1.0905077326652577,
        1.1387886347566916,
        1.189207115002721,
        1.241857812073484,
        1.2968395546510096,
        1.3542555469368927,
        SQRT_2,
        1.4768261459394993,
        1.5422108254079407,
        1.6104903319492543,
        1.681792830507429,
        1.7562521603732995,
        1.8340080864093424,
        1.9152065613971474,
    ];
    let (q, r) = (n.div_euclid(16), n.rem_euclid(16));
    let pow2 = |e: i32| f64::from_bits(((e.clamp(-1022, 1023) + 1023) as u64) << 52);
    FRAC[r as usize] * pow2(q / 2) * pow2(q - q / 2)
}

fn high(x: f64) -> u32 {
    (x.to_bits() >> 32) as u32 & 0x7fff_ffff
}

fn k_sin(x: f64, y: f64, has_tail: bool) -> f64 {
    const S1: f64 = -0.16666666666666632;
    const S2: f64 = 0.00833333333332249;
    const S3: f64 = -0.0001984126982985795;
    const S4: f64 = 2.7557313707070068e-06;
    const S5: f64 = -2.5050760253406863e-08;
    const S6: f64 = 1.58969099521155e-10;
    let z = x * x;
    let w = z * z;
    let r = S2 + z * (S3 + z * S4) + z * w * (S5 + z * S6);
    let v = z * x;
    if has_tail {
        x - ((z * (0.5 * y - v * r) - y) - v * S1)
    } else {
        x + v * (S1 + z * r)
    }
}

fn k_cos(x: f64, y: f64) -> f64 {
    const C1: f64 = 0.0416666666666666;
    const C2: f64 = -0.001388888888887411;
    const C3: f64 = 2.480158728947673e-05;
    const C4: f64 = -2.7557314351390663e-07;
    const C5: f64 = 2.087572321298175e-09;
    const C6: f64 = -1.1359647557788195e-11;
    let z = x * x;
    let w = z * z;
    let r = z * (C1 + z * (C2 + z * C3)) + w * w * (C4 + z * (C5 + z * C6));
    let hz = 0.5 * z;
    let w = 1.0 - hz;
    w + (((1.0 - w) - hz) + (z * r - x * y))
}

fn k_tan(x: f64, y: f64, odd: bool) -> f64 {
    const T: [f64; 13] = [
        0.3333333333333341,
        0.13333333333320124,
        0.05396825397622605,
        0.021869488294859542,
        0.0088632398235993,
        0.0035920791075913124,
        0.0014562094543252903,
        0.0005880412408202641,
        0.0002464631348184699,
        7.817944429395571e-05,
        7.140724913826082e-05,
        -1.8558637485527546e-05,
        2.590730518636337e-05,
    ];
    const PIO4_LO: f64 = 3.061616997868383e-17;
    let negative = x.is_sign_negative();
    let big = high(x) >= 0x3fe5_9428;
    let (x, y) = match (big, negative) {
        (false, _) => (x, y),
        (true, false) => ((FRAC_PI_4 - x) + (PIO4_LO - y), 0.0),
        (true, true) => ((FRAC_PI_4 + x) + (PIO4_LO + y), 0.0),
    };
    let z = x * x;
    let w = z * z;
    let r = T[1] + w * (T[3] + w * (T[5] + w * (T[7] + w * (T[9] + w * T[11]))));
    let v = z * (T[2] + w * (T[4] + w * (T[6] + w * (T[8] + w * (T[10] + w * T[12])))));
    let s = z * x;
    let r = y + z * (s * (r + v) + y) + s * T[0];
    let w = x + r;
    if big {
        let s = if odd { -1.0 } else { 1.0 };
        let v = s - 2.0 * (x + (r - w * w / (w + s)));
        return if negative { -v } else { v };
    }
    if !odd {
        return w;
    }
    let w0 = zero_low_word(w);
    let v = r - (w0 - x);
    let a = -1.0 / w;
    let a0 = zero_low_word(a);
    a0 + a * (1.0 + a0 * w0 + a0 * v)
}

fn zero_low_word(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0xffff_ffff_0000_0000)
}

// x = n * pi/2 + y0 + y1, |y0 + y1| <= pi/4; musl's medium-range Cody-Waite reduction.
fn rem_pio2(x: f64) -> (i32, f64, f64) {
    const PIO2_1: f64 = 1.5707963267341256;
    const PIO2_1T: f64 = 6.077100506506192e-11;
    const PIO2_2: f64 = 6.077100506303966e-11;
    const PIO2_2T: f64 = 2.0222662487959506e-21;
    const PIO2_3: f64 = 2.0222662487111665e-21;
    const PIO2_3T: f64 = 8.4784276603689e-32;
    let exponent = |v: f64| (v.to_bits() >> 52) as i32 & 0x7ff;
    let f_n = (x * FRAC_2_PI).round_ties_even();
    let mut r = x - f_n * PIO2_1;
    let mut w = f_n * PIO2_1T;
    let mut y0 = r - w;
    let ex = exponent(x);
    if ex - exponent(y0) > 16 {
        let t = r;
        w = f_n * PIO2_2;
        r = t - w;
        w = f_n * PIO2_2T - ((t - r) - w);
        y0 = r - w;
        if ex - exponent(y0) > 49 {
            let t = r;
            w = f_n * PIO2_3;
            r = t - w;
            w = f_n * PIO2_3T - ((t - r) - w);
            y0 = r - w;
        }
    }
    (f_n as i32, y0, (r - y0) - w)
}

fn expm1(x: f64) -> f64 {
    const O_THRESHOLD: f64 = 709.782712893384;
    const LN2_HI: f64 = 0.6931471803691238;
    const LN2_LO: f64 = 1.9082149292705877e-10;
    const Q1: f64 = -0.03333333333333313;
    const Q2: f64 = 0.0015873015872548146;
    const Q3: f64 = -7.93650757867488e-05;
    const Q4: f64 = 4.008217827329362e-06;
    const Q5: f64 = -2.0109921818362437e-07;
    let hx = high(x);
    let negative = x.is_sign_negative();
    if hx >= 0x4043_687a {
        if x.is_nan() {
            return x;
        }
        if negative {
            return -1.0;
        }
        if x > O_THRESHOLD {
            return f64::INFINITY;
        }
    }
    let (x, c, k) = if hx > 0x3fd6_2e42 {
        let (hi, lo, k) = if hx < 0x3ff0_a2b2 {
            if negative {
                (x + LN2_HI, -LN2_LO, -1)
            } else {
                (x - LN2_HI, LN2_LO, 1)
            }
        } else {
            let k = (LOG2_E * x + 0.5f64.copysign(x)) as i32;
            let t = f64::from(k);
            (x - t * LN2_HI, t * LN2_LO, k)
        };
        let r = hi - lo;
        (r, (hi - r) - lo, k)
    } else if hx < 0x3c90_0000 {
        return x;
    } else {
        (x, 0.0, 0)
    };
    let hfx = 0.5 * x;
    let hxs = x * hfx;
    let r1 = 1.0 + hxs * (Q1 + hxs * (Q2 + hxs * (Q3 + hxs * (Q4 + hxs * Q5))));
    let t = 3.0 - r1 * hfx;
    let e = hxs * ((r1 - t) / (6.0 - x * t));
    if k == 0 {
        return x - (x * e - hxs);
    }
    let e = (x * (e - c) - c) - hxs;
    if k == -1 {
        return 0.5 * (x - e) - 0.5;
    }
    if k == 1 {
        return if x < -0.25 {
            -2.0 * (e - (x + 0.5))
        } else {
            1.0 + 2.0 * (x - e)
        };
    }
    let two_pk = f64::from_bits(((0x3ff + k) as u64) << 52);
    if !(0..=56).contains(&k) {
        let y = x - e + 1.0;
        let y = if k == 1024 {
            y * 2.0 * f64::from_bits(0x7fe0_0000_0000_0000)
        } else {
            y * two_pk
        };
        return y - 1.0;
    }
    let u = f64::from_bits(((0x3ff - k) as u64) << 52);
    if k < 20 {
        (x - e + (1.0 - u)) * two_pk
    } else {
        (x - (e + u) + 1.0) * two_pk
    }
}

fn log1p(x: f64) -> f64 {
    const LN2_HI: f64 = 0.6931471803691238;
    const LN2_LO: f64 = 1.9082149292705877e-10;
    const LG1: f64 = 0.6666666666666735;
    const LG2: f64 = 0.3999999999940942;
    const LG3: f64 = 0.2857142874366239;
    const LG4: f64 = 0.22222198432149784;
    const LG5: f64 = 0.1818357216161805;
    const LG6: f64 = 0.15313837699209373;
    const LG7: f64 = 0.14798198605116586;
    let hx = (x.to_bits() >> 32) as u32;
    let mut k = 1;
    let mut f = 0.0;
    let mut c = 0.0;
    if hx < 0x3fda_827a || hx >> 31 != 0 {
        if hx >= 0xbff0_0000 {
            return if x == -1.0 {
                f64::NEG_INFINITY
            } else {
                f64::NAN
            };
        }
        if hx << 1 < 0x3ca0_0000 << 1 {
            return x;
        }
        if hx <= 0xbfd2_bec4 {
            k = 0;
            f = x;
        }
    } else if hx >= 0x7ff0_0000 {
        return x;
    }
    if k > 0 {
        let u = 1.0 + x;
        let ui = u.to_bits();
        let hu = (ui >> 32) as u32 + (0x3ff0_0000 - 0x3fe6_a09e);
        k = (hu >> 20) as i32 - 0x3ff;
        if k < 54 {
            c = (if k >= 2 { 1.0 - (u - x) } else { x - (u - 1.0) }) / u;
        }
        let hu = (hu & 0x000f_ffff) + 0x3fe6_a09e;
        f = f64::from_bits((u64::from(hu) << 32) | (ui & 0xffff_ffff)) - 1.0;
    }
    let hfsq = 0.5 * f * f;
    let s = f / (2.0 + f);
    let z = s * s;
    let w = z * z;
    let t1 = w * (LG2 + w * (LG4 + w * LG6));
    let t2 = z * (LG1 + w * (LG3 + w * (LG5 + w * LG7)));
    let r = t2 + t1;
    let dk = f64::from(k);
    s * (hfsq + r) + (dk * LN2_LO + c) - hfsq + f + dk * LN2_HI
}
