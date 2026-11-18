use kiln_core::{GRID_SHIFT, KeepZoom, WorldXY, world_per_px};

// Pins (junctions, line ends, ring anchors) are present whenever their part is.
const ANCHOR: KeepZoom = KeepZoom::MIN;

// Appends one keep-zoom per vertex; pins keep KeepZoom::MIN, stretches canonical, no anchors on a ring = ring rule.
pub fn dp_keep(
    xy: &[WorldXY],
    closed: bool,
    anchors: &[u32],
    finest_tol_px: f64,
    out: &mut Vec<KeepZoom>,
) {
    let n = xy.len();
    let base = out.len();
    out.resize(base + n, ANCHOR);
    if n == 0 {
        return;
    }
    let keep = &mut out[base..];

    let mut anchors: Vec<usize> = anchors.iter().map(|&a| a as usize).collect();
    if closed {
        if anchors.is_empty() {
            anchors.push((0..n).min_by_key(|&i| xy[i]).unwrap_or(0));
        }
        if let [a] = anchors[..] {
            let far = (0..n)
                .max_by(|&i, &j| {
                    dist2(xy[a], xy[i])
                        .cmp(&dist2(xy[a], xy[j]))
                        .then(xy[j].cmp(&xy[i]))
                        .then(j.cmp(&i))
                })
                .unwrap_or(a);
            anchors.push(far);
        }
    } else {
        anchors.extend([0, n - 1]);
    }
    anchors.sort_unstable();
    anchors.dedup();

    let tol0 = finest_tol_px * world_per_px(0);
    let stretches = if closed {
        anchors.len()
    } else {
        anchors.len() - 1
    };
    let mut seq = Vec::new();
    let mut stack = Vec::new();
    for t in 0..stretches {
        let (from, to) = (
            anchors[t],
            anchors.get(t + 1).copied().unwrap_or(anchors[0] + n),
        );
        seq.clear();
        seq.extend((from..=to).map(|i| i % n));
        if seq
            .iter()
            .rev()
            .map(|&i| xy[i])
            .lt(seq.iter().map(|&i| xy[i]))
        {
            seq.reverse();
        }
        stack.push((0, seq.len() - 1, f64::INFINITY));
        while let Some((lo, hi, parent)) = stack.pop() {
            let Some((best, d)) = farthest(xy, &seq[lo..=hi]) else {
                continue;
            };
            let best = lo + best;
            let importance = d.min(parent);
            keep[seq[best]] = KeepZoom::from_zoom((tol0 / importance).log2());
            stack.extend([(lo, best, importance), (best, hi, importance)]);
        }
    }
}

fn dist2(a: WorldXY, b: WorldXY) -> u64 {
    let dx = a.x.abs_diff(b.x) >> GRID_SHIFT;
    let dy = u64::from(a.y.abs_diff(b.y) >> GRID_SHIFT);
    dx * dx + dy * dy
}

// Interior vertex of `seq` farthest from the segment between its ends, ties to the smaller
// coordinate; its position and distance in world units.
fn farthest(xy: &[WorldXY], seq: &[usize]) -> Option<(usize, f64)> {
    let grid = |i: usize| {
        (
            (xy[i].x >> GRID_SHIFT) as i64,
            i64::from(xy[i].y >> GRID_SHIFT),
        )
    };
    let (&first, &last) = (seq.first()?, seq.last()?);
    let (a, b) = (grid(first), grid(last));
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let scale = len2.max(1) as u128;
    let end2 = |p: (i64, i64), e: (i64, i64)| {
        let (ex, ey) = (p.0 - e.0, p.1 - e.1);
        (ex * ex + ey * ey) as u128 * scale
    };
    // Squared distance to the segment, times len2: exact in u128 on the 2^28 grid.
    let key = |p: (i64, i64)| {
        let (px, py) = (p.0 - a.0, p.1 - a.1);
        let dot = px * dx + py * dy;
        if dot <= 0 || len2 == 0 {
            end2(p, a)
        } else if dot >= len2 {
            end2(p, b)
        } else {
            let cross = i128::from(px * dy - py * dx);
            (cross * cross) as u128
        }
    };
    let mut best: Option<(usize, u128)> = None;
    for (pos, &i) in seq.iter().enumerate().take(seq.len() - 1).skip(1) {
        let k = key(grid(i));
        if best.is_none_or(|(bp, bk)| k > bk || (k == bk && xy[i] < xy[seq[bp]])) {
            best = Some((pos, k));
        }
    }
    best.map(|(pos, k)| {
        let d = (k as f64 / scale as f64).sqrt() * f64::from(1u32 << GRID_SHIFT);
        (pos, d)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Neighbours must keep identical points on a shared border, or tiles crack.
    #[test]
    fn a_stretch_and_its_reverse_keep_the_same_points() {
        const U: u64 = 1 << 20;
        // Mirror-image bumps give equal distances, so the tie rule decides.
        let shape = [
            (0, 0),
            (40, 50),
            (80, 0),
            (120, 20),
            (160, 0),
            (200, 50),
            (240, 0),
        ];
        let forward: Vec<WorldXY> = shape
            .iter()
            .map(|&(x, y)| WorldXY {
                x: x * U,
                y: (y * U) as u32,
            })
            .collect();
        let reverse: Vec<WorldXY> = forward.iter().rev().copied().collect();
        let n = forward.len();
        for anchors in [&[][..], &[3][..], &[2, 4][..]] {
            let back: Vec<u32> = anchors.iter().rev().map(|&a| (n - 1) as u32 - a).collect();
            let (mut a, mut b) = (Vec::new(), Vec::new());
            dp_keep(&forward, false, anchors, 0.1, &mut a);
            dp_keep(&reverse, false, &back, 0.1, &mut b);
            b.reverse();
            assert_eq!(a, b, "anchors {anchors:?}");
            assert!(a.iter().any(|&k| k != a[1]), "keep zooms are not all equal");
        }
    }
}
