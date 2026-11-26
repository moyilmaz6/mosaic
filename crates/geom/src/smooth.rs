use kiln_core::GridXY;

use crate::{Chain, Chains};

#[derive(Clone, Debug, Default)]
pub struct SmoothScratch {
    out: Chains,
}

// Rounds every corner but pins (parallel to `chains.xy`) and open ends, no vertex repeated; radius, tol in grid steps.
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
        let x0 = out.xy.len();
        let mut push = |p: GridXY| {
            if out.xy[x0..].last() != Some(&p) {
                out.xy.push(p);
            }
        };
        for (i, &v) in xy.iter().enumerate() {
            let end = !c.closed && (i == 0 || i == n - 1);
            if n < 3 || end || pins.is_some_and(|p| p[start + i]) {
                push(v);
                continue;
            }
            let u = xy[(i + n - 1) % n];
            let w = xy[(i + 1) % n];
            corner(u, v, w, radius, tol, &mut push);
        }
        while c.closed && out.xy.len() > x0 + 1 && out.xy[x0] == out.xy[out.xy.len() - 1] {
            out.xy.pop();
        }
        out.chains.push(Chain {
            xy: x0 as u32..out.xy.len() as u32,
            closed: c.closed,
        });
    }
    std::mem::swap(chains, out);
}

fn corner(u: GridXY, v: GridXY, w: GridXY, radius: f64, tol: f64, push: &mut impl FnMut(GridXY)) {
    let swapped = w < u;
    let (u, w) = if swapped { (w, u) } else { (u, w) };
    let rel = |p: GridXY| [f64::from(p.x - v.x), f64::from(p.y - v.y)];
    let (du, dw) = (rel(u), rel(w));
    let norm = |p: [f64; 2]| (p[0] * p[0] + p[1] * p[1]).sqrt();
    let (lu, lw) = (norm(du), norm(dw));
    if lu == 0.0 || lw == 0.0 {
        push(v);
        return;
    }
    let (a, b) = (radius.min(lu / 2.0) / lu, radius.min(lw / 2.0) / lw);
    let pa = [du[0] * a, du[1] * a];
    let pb = [dw[0] * b, dw[1] * b];
    let bend = norm([pa[0] + pb[0], pa[1] + pb[1]]);
    if bend / 4.0 < tol {
        push(v);
        return;
    }
    let m = (bend / (4.0 * tol)).sqrt().ceil().clamp(2.0, 8.0) as u32;
    let point = |k: u32| {
        let t = f64::from(k) / f64::from(m);
        let (ka, kb) = ((1.0 - t) * (1.0 - t), t * t);
        GridXY {
            x: v.x + (ka * pa[0] + kb * pb[0]).round_ties_even() as i32,
            y: v.y + (ka * pa[1] + kb * pb[1]).round_ties_even() as i32,
        }
    };
    if swapped {
        (0..=m).rev().map(point).for_each(push);
    } else {
        (0..=m).map(point).for_each(push);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // `clip_close` reads a repeated vertex as a ring leaving the square and drops the ring.
    #[test]
    fn corners_that_meet_on_an_edge_leave_no_repeated_vertex() {
        let p = |x, y| GridXY { x, y };
        let mut chains = Chains {
            xy: vec![p(0, 0), p(100, 0), p(100, 100), p(0, 100)],
            chains: vec![Chain {
                xy: 0..4,
                closed: true,
            }],
        };
        smooth(
            &mut chains,
            None,
            1000.0,
            1.0,
            &mut SmoothScratch::default(),
        );
        let xy = &chains.xy;
        assert!((0..xy.len()).all(|i| xy[i] != xy[(i + 1) % xy.len()]));
    }
}
