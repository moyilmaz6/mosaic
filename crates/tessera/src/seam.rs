use crate::{GRID, Manifest, SeamError, ShapeLayer, Tile};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    North,
    East,
    South,
    West,
}

// A segment of the seam covered by one class: class, start, end along the seam.
type Run = (u8, u16, u16);

// `a` and `b` are decoded tiles; `side` is the side of `a` that touches `b`.
pub fn check_seam(manifest: &Manifest, a: &Tile, side: Side, b: &Tile) -> Result<(), SeamError> {
    let (a_fixed, b_fixed, along_x) = match side {
        Side::North => (0, GRID, true),
        Side::South => (GRID, 0, true),
        Side::West => (0, GRID, false),
        Side::East => (GRID, 0, false),
    };
    let mut indices: Vec<u16> = a.layers.iter().chain(&b.layers).map(|l| l.layer).collect();
    indices.sort_unstable();
    indices.dedup();
    for index in indices {
        let info = &manifest.layers[usize::from(index)];
        let name = || info.name.clone();
        let runs_a = coverage(find(a, index), a_fixed, along_x)
            .map_err(|at| SeamError::MixedClass { layer: name(), at })?;
        let runs_b = coverage(find(b, index), b_fixed, along_x)
            .map_err(|at| SeamError::MixedClass { layer: name(), at })?;
        if let Some((class, at)) = first_difference(&runs_a, &runs_b) {
            return Err(SeamError::Coverage {
                layer: name(),
                class: info.classes[usize::from(class)].clone(),
                at,
            });
        }
    }
    Ok(())
}

fn find(tile: &Tile, index: u16) -> Option<&ShapeLayer> {
    tile.layers.iter().find(|l| l.layer == index)
}

// Merged, sorted runs of the triangle edges lying on the line; Err holds the position of an edge joining two classes.
fn coverage(layer: Option<&ShapeLayer>, fixed: u16, along_x: bool) -> Result<Vec<Run>, u16> {
    let Some(layer) = layer else {
        return Ok(Vec::new());
    };
    let (across, along) = if along_x { (1, 0) } else { (0, 1) };
    let mut runs = Vec::new();
    for ids in layer.indices.as_chunks::<3>().0 {
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            let (i, j) = (ids[i] as usize, ids[j] as usize);
            let (p, q) = (layer.corners[i], layer.corners[j]);
            if p[across] != fixed || q[across] != fixed {
                continue;
            }
            let (lo, hi) = (p[along].min(q[along]), p[along].max(q[along]));
            if layer.classes[i] != layer.classes[j] {
                return Err(lo);
            }
            runs.push((layer.classes[i], lo, hi));
        }
    }
    runs.sort_unstable();
    let mut merged: Vec<Run> = Vec::with_capacity(runs.len());
    for run in runs {
        match merged.last_mut() {
            Some(last) if last.0 == run.0 && run.1 <= last.2 => last.2 = last.2.max(run.2),
            _ => merged.push(run),
        }
    }
    Ok(merged)
}

fn first_difference(a: &[Run], b: &[Run]) -> Option<(u8, u16)> {
    let mut a = a.iter();
    let mut b = b.iter();
    loop {
        match (a.next(), b.next()) {
            (None, None) => return None,
            (Some(&run), None) | (None, Some(&run)) => return Some((run.0, run.1)),
            (Some(&x), Some(&y)) if x == y => {}
            (Some(&x), Some(&y)) => {
                let first = x.min(y);
                let at = if x.0 == y.0 && x.1 == y.1 {
                    x.2.min(y.2)
                } else {
                    first.1
                };
                return Some((first.0, at));
            }
        }
    }
}
