use kiln_core::GridXY;

use crate::{Chain, Chains};

#[derive(Clone, Debug, Default)]
pub struct SmoothScratch {
    out: Chains,
}

// Rounds every corner but pins (parallel to `chains.xy`) and open ends; radius and tol in grid steps.
pub fn smooth(
    chains: &mut Chains,
    pins: Option<&[bool]>,
    radius: f64,
    tol: f64,
    s: &mut SmoothScratch,
) {
    let out = &mut s.out;
    out.clear();
    for c in &chains.chains {
        let (start, end) = (c.xy.start as usize, c.xy.end as usize);
        let xy = &chains.xy[start..end];
        let n = xy.len();
        let x0 = out.xy.len() as u32;
        for (i, &v) in xy.iter().enumerate() {
            let end = !c.closed && (i == 0 || i == n - 1);
            if n < 3 || end || pins.is_some_and(|p| p[start + i]) {
                out.xy.push(v);
                continue;
            }
            let u = xy[(i + n - 1) % n];
            let w = xy[(i + 1) % n];
            corner(u, v, w, radius, tol, &mut out.xy);
        }
        out.chains.push(Chain {
            xy: x0..out.xy.len() as u32,
            closed: c.closed,
        });
    }
    std::mem::swap(chains, out);
}

fn corner(u: GridXY, v: GridXY, w: GridXY, radius: f64, tol: f64, out: &mut Vec<GridXY>) {
    let swapped = w < u;
    let (u, w) = if swapped { (w, u) } else { (u, w) };
    let rel = |p: GridXY| [f64::from(p.x - v.x), f64::from(p.y - v.y)];
    let (du, dw) = (rel(u), rel(w));
    let norm = |p: [f64; 2]| (p[0] * p[0] + p[1] * p[1]).sqrt();
    let (lu, lw) = (norm(du), norm(dw));
    if lu == 0.0 || lw == 0.0 {
        out.push(v);
        return;
    }
    let (a, b) = (radius.min(lu / 2.0) / lu, radius.min(lw / 2.0) / lw);
    let pa = [du[0] * a, du[1] * a];
    let pb = [dw[0] * b, dw[1] * b];
    let bend = norm([pa[0] + pb[0], pa[1] + pb[1]]);
    if bend / 4.0 < tol {
        out.push(v);
        return;
    }
    let m = (bend / (4.0 * tol)).sqrt().ceil().clamp(2.0, 8.0) as u32;
    let at = out.len();
    for k in 0..=m {
        let t = f64::from(k) / f64::from(m);
        let (ka, kb) = ((1.0 - t) * (1.0 - t), t * t);
        out.push(GridXY {
            x: v.x + (ka * pa[0] + kb * pb[0]).round_ties_even() as i32,
            y: v.y + (ka * pa[1] + kb * pb[1]).round_ties_even() as i32,
        });
    }
    if swapped {
        out[at..].reverse();
    }
}
