use crate::{
    END_CUT, GRID, Kind, Layer, LineLayer, Manifest, ReliefEdges, ReliefLayer, SeamError,
    ShapeLayer, Tile, VolumeLayer,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    North,
    East,
    South,
    West,
}

type Run = (u64, u16, u16);
// Place along the edge, class, level, along.
type Cut = (u16, u8, i16, u32);

// `a` and `b` are decoded tiles; `side` is the side of `a` that touches `b`.
pub fn check_seam(manifest: &Manifest, a: &Tile, side: Side, b: &Tile) -> Result<(), SeamError> {
    let (a_fixed, b_fixed, along_x) = match side {
        Side::North => (0, GRID, true),
        Side::South => (GRID, 0, true),
        Side::West => (0, GRID, false),
        Side::East => (GRID, 0, false),
    };
    for index in indices(&[a, b]) {
        let info = &manifest.layers[usize::from(index)];
        let name = || info.name.clone();
        match info.kind {
            Kind::Shapes => {
                let runs_a = coverage(shapes(a, index), a_fixed, along_x)
                    .map_err(|at| SeamError::MixedClass { layer: name(), at })?;
                let runs_b = coverage(shapes(b, index), b_fixed, along_x)
                    .map_err(|at| SeamError::MixedClass { layer: name(), at })?;
                if let Some((class, at)) = first_difference(&runs_a, &runs_b) {
                    return Err(SeamError::Coverage {
                        layer: name(),
                        class: info.classes[class as usize].clone(),
                        at,
                    });
                }
            }
            Kind::Labels | Kind::Models => {}
            Kind::Volumes => {
                let runs_a = roof_coverage(volumes(a, index), a_fixed, along_x);
                let runs_b = roof_coverage(volumes(b, index), b_fixed, along_x);
                if let Some((key, at)) = first_difference(&runs_a, &runs_b) {
                    return Err(SeamError::Volume {
                        layer: name(),
                        class: info.classes[(key >> 32) as usize].clone(),
                        at,
                    });
                }
            }
            Kind::Relief => {
                let cells = info.cells.unwrap_or_default();
                match (relief(a, index), relief(b, index)) {
                    (Some(la), Some(lb)) => {
                        check_relief_seam(manifest, &la.edges(cells), side, &lb.edges(cells))?;
                    }
                    (None, None) => {}
                    _ => {
                        return Err(SeamError::Relief {
                            layer: index,
                            at: 0,
                        });
                    }
                }
            }
            Kind::Lines => {
                let cuts_a = edge_cuts(lines(a, index), a_fixed, along_x);
                let cuts_b = edge_cuts(lines(b, index), b_fixed, along_x);
                if let Some((at, class, level, along)) = first_unmatched(&cuts_a, &cuts_b) {
                    return Err(SeamError::Line {
                        layer: name(),
                        class: info.classes[usize::from(class)].clone(),
                        level,
                        at,
                        along,
                    });
                }
            }
        }
    }
    Ok(())
}

// `b` is the neighbour of `a` on `side`: the three lines of posts they share must agree post for post.
pub fn check_relief_seam(
    manifest: &Manifest,
    a: &ReliefEdges,
    side: Side,
    b: &ReliefEdges,
) -> Result<(), SeamError> {
    let layer = a.layer;
    let is_relief = |l: u16| {
        manifest
            .layers
            .get(usize::from(l))
            .is_some_and(|i| i.kind == Kind::Relief)
    };
    if a.layer != b.layer || !is_relief(layer) {
        return Err(SeamError::Relief { layer, at: 0 });
    }
    let (mine, theirs) = match side {
        Side::North => (0, 2),
        Side::East => (1, 3),
        Side::South => (2, 0),
        Side::West => (3, 1),
    };
    let (x, y) = (&a.lines[mine], &b.lines[theirs]);
    match x.iter().zip(y).position(|(p, q)| p != q) {
        Some(at) => Err(SeamError::Relief { layer, at }),
        None if x.len() != y.len() => Err(SeamError::Relief {
            layer,
            at: x.len().min(y.len()),
        }),
        None => Ok(()),
    }
}

// `tiles` are decoded tiles meeting at one corner: north-west, north-east, south-west, south-east.
pub fn check_corner(manifest: &Manifest, tiles: [&Tile; 4]) -> Result<(), SeamError> {
    let corners = [[GRID, GRID], [0, GRID], [GRID, 0], [0, 0]];
    for index in indices(&tiles) {
        let info = &manifest.layers[usize::from(index)];
        if info.kind != Kind::Lines {
            continue;
        }
        let mut cuts: Vec<(u8, i16, u32)> = tiles
            .iter()
            .zip(corners)
            .flat_map(|(tile, corner)| {
                lines(tile, index)
                    .into_iter()
                    .flat_map(|l| &l.points)
                    .filter(move |p| p.end & END_CUT != 0 && p.at == corner)
                    .map(|p| (p.class, p.level, p.along))
            })
            .collect();
        cuts.sort_unstable();
        let mut pairs = cuts.chunks(2);
        if let Some(&[(class, level, along), ..]) = pairs.find(|c| c.len() == 1 || c[0] != c[1]) {
            return Err(SeamError::Corner {
                layer: info.name.clone(),
                class: info.classes[usize::from(class)].clone(),
                level,
                along,
            });
        }
    }
    Ok(())
}

fn indices(tiles: &[&Tile]) -> Vec<u16> {
    let mut indices: Vec<u16> = tiles
        .iter()
        .flat_map(|t| &t.layers)
        .map(Layer::index)
        .collect();
    indices.sort_unstable();
    indices.dedup();
    indices
}

fn shapes(tile: &Tile, index: u16) -> Option<&ShapeLayer> {
    tile.layers.iter().find_map(|l| match l {
        Layer::Shapes(l) if l.layer == index => Some(l),
        _ => None,
    })
}

fn volumes(tile: &Tile, index: u16) -> Option<&VolumeLayer> {
    tile.layers.iter().find_map(|l| match l {
        Layer::Volumes(l) if l.layer == index => Some(l),
        _ => None,
    })
}

fn relief(tile: &Tile, index: u16) -> Option<&ReliefLayer> {
    tile.layers.iter().find_map(|l| match l {
        Layer::Relief(l) if l.layer == index => Some(l),
        _ => None,
    })
}

fn lines(tile: &Tile, index: u16) -> Option<&LineLayer> {
    tile.layers.iter().find_map(|l| match l {
        Layer::Lines(l) if l.layer == index => Some(l),
        _ => None,
    })
}

fn edge_cuts(layer: Option<&LineLayer>, fixed: u16, along_x: bool) -> Vec<Cut> {
    let (across, along) = if along_x { (1, 0) } else { (0, 1) };
    let mut cuts: Vec<Cut> = layer
        .into_iter()
        .flat_map(|l| &l.points)
        .filter(|p| {
            p.end & END_CUT != 0 && p.at[across] == fixed && p.at[along] != 0 && p.at[along] != GRID
        })
        .map(|p| (p.at[along], p.class, p.level, p.along))
        .collect();
    cuts.sort_unstable();
    cuts
}

fn first_unmatched(a: &[Cut], b: &[Cut]) -> Option<Cut> {
    match a.iter().zip(b).find(|(x, y)| x != y) {
        Some((x, y)) => Some(*x.min(y)),
        None => a.get(b.len()).or(b.get(a.len())).copied(),
    }
}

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
            runs.push((u64::from(layer.classes[i]), lo, hi));
        }
    }
    Ok(merge(runs))
}

fn roof_coverage(layer: Option<&VolumeLayer>, fixed: u16, along_x: bool) -> Vec<Run> {
    let Some(layer) = layer else {
        return Vec::new();
    };
    let (across, along) = if along_x { (1, 0) } else { (0, 1) };
    let mut runs = Vec::new();
    for ids in layer.indices.as_chunks::<3>().0 {
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            let (p, q) = (
                layer.corners[ids[i] as usize],
                layer.corners[ids[j] as usize],
            );
            if p.at[across] != fixed || q.at[across] != fixed {
                continue;
            }
            runs.push((
                p.seam_key(),
                p.at[along].min(q.at[along]),
                p.at[along].max(q.at[along]),
            ));
        }
    }
    merge(runs)
}

fn merge(mut runs: Vec<Run>) -> Vec<Run> {
    runs.sort_unstable();
    let mut merged: Vec<Run> = Vec::with_capacity(runs.len());
    for run in runs {
        match merged.last_mut() {
            Some(last) if last.0 == run.0 && run.1 <= last.2 => last.2 = last.2.max(run.2),
            _ => merged.push(run),
        }
    }
    merged
}

fn first_difference(a: &[Run], b: &[Run]) -> Option<(u64, u16)> {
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
