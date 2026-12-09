use std::collections::hash_map::DefaultHasher;
use std::f64::consts::TAU;
use std::hash::{Hash, Hasher};
use std::ops::Range;

use tessera::{GRID, SIZE_ONE, VolumeCorner, VolumeLayer};

use crate::globe::{EARTH_RADIUS_M, TileKey, world_x, world_y};
use crate::model::Plan;
use crate::style::LandmarkLook;

const X_STEPS: f64 = 4_294_967_296.0;
const Y_STEPS: f64 = 2_147_483_648.0;

// A landmark's ground plan where its entry places it; `entry` is its place in the look's list.
pub(crate) struct Footprint {
    pub entry: usize,
    pub key: u64,
    at: [f64; 2],
    bounds: [f64; 4],
    metres: f64,
    turn: [f64; 2],
    size: f64,
    plan: Plan,
}

// The pieces of a volume tile one landmark hides: its roof indices, its corners, its triangles as the budget counts them.
#[derive(Clone, Debug)]
pub(crate) struct Covered {
    pub key: u64,
    pub roof: Range<u32>,
    pub walls: Range<u32>,
    pub triangles: u64,
}

impl Footprint {
    pub(crate) fn new(entry: usize, look: &LandmarkLook, plan: &Plan) -> Footprint {
        let [lon, lat] = look.at;
        let at = [
            f64::from(world_x(lon)) / X_STEPS,
            f64::from(world_y(lat)) / Y_STEPS,
        ];
        let metres = TAU * EARTH_RADIUS_M * lat.to_radians().cos();
        let (s, c) = (f64::from(look.turn) * TAU / 65_536.0).sin_cos();
        let size = f64::from(look.size) / f64::from(SIZE_ONE);
        let mut bounds = [at[0], at[1], at[0], at[1]];
        for [x, z] in [
            [plan.min[0], plan.min[1]],
            [plan.max[0], plan.min[1]],
            [plan.min[0], plan.max[1]],
            [plan.max[0], plan.max[1]],
        ] {
            let (x, z) = (f64::from(x), f64::from(z));
            let east = size * (c * x - s * z);
            let north = size * (-s * x - c * z);
            let p = [at[0] + east / metres, at[1] - north / metres];
            bounds = [
                bounds[0].min(p[0]),
                bounds[1].min(p[1]),
                bounds[2].max(p[0]),
                bounds[3].max(p[1]),
            ];
        }
        let mut h = DefaultHasher::new();
        look.at.map(f64::to_bits).hash(&mut h);
        (look.turn, look.size).hash(&mut h);
        [plan.min, plan.max]
            .map(|p| p.map(f32::to_bits))
            .hash(&mut h);
        plan.cell.to_bits().hash(&mut h);
        plan.bits().hash(&mut h);
        Footprint {
            entry,
            key: h.finish(),
            at,
            bounds,
            metres,
            turn: [c, s],
            size,
            plan: plan.clone(),
        }
    }

    // Whether the plan's box on the map meets the tile, edges included.
    pub(crate) fn meets(&self, key: TileKey) -> bool {
        let n = f64::from(1u32 << key.z);
        let [x, y] = [key.x, key.y].map(|v| f64::from(v) / n);
        let [x0, y0, x1, y1] = self.bounds;
        x <= x1 && x + 1.0 / n >= x0 && y <= y1 && y + 1.0 / n >= y0
    }

    // The map from a tile's grid to plan cells, as column and row of x and y.
    fn cells(&self, key: TileKey) -> Affine {
        let n = f64::from(1u32 << key.z);
        let k = self.metres / (n * f64::from(GRID));
        let east = (f64::from(key.x) / n - self.at[0]) * self.metres;
        let north = -(f64::from(key.y) / n - self.at[1]) * self.metres;
        let [c, s] = self.turn;
        let (cell, size) = (f64::from(self.plan.cell), self.size);
        let [mx, mz] = self.plan.min.map(f64::from);
        Affine {
            col: [
                ((c * east - s * north) / size - mx) / cell,
                c * k / size / cell,
                s * k / size / cell,
            ],
            row: [
                ((-s * east - c * north) / size - mz) / cell,
                -s * k / size / cell,
                c * k / size / cell,
            ],
        }
    }
}

struct Affine {
    col: [f64; 3],
    row: [f64; 3],
}

impl Affine {
    fn at(&self, [x, y]: [f64; 2]) -> (f64, f64) {
        let f = |a: &[f64; 3]| a[0] + a[1] * x + a[2] * y;
        (f(&self.col), f(&self.row))
    }
}

#[derive(Default)]
pub(crate) struct Scratch {
    runs: Vec<usize>,
    run_of: Vec<u32>,
    joins: Vec<i32>,
    pieces: Vec<Range<usize>>,
    piece_of_run: Vec<u32>,
    areas: Vec<f64>,
    covered: Vec<f64>,
    owner: Vec<u32>,
    shift: Vec<i64>,
    order: Vec<u32>,
    corners: Vec<VolumeCorner>,
    indices: Vec<u32>,
}

// Moves the pieces each landmark covers behind the kept ones, as `[kept][first landmark]...` in list order.
// Returns those groups and the keys of every footprint that meets the tile; a tile none meets is left as it is.
pub(crate) fn split(
    layer: &mut VolumeLayer,
    key: TileKey,
    footprints: &[Footprint],
    scratch: &mut Scratch,
) -> (Vec<Covered>, Vec<u64>) {
    let met: Vec<(&Footprint, Affine)> = footprints
        .iter()
        .filter(|f| f.meets(key))
        .map(|f| (f, f.cells(key)))
        .collect();
    let seen: Vec<u64> = met.iter().map(|(f, _)| f.key).collect();
    let corners = &layer.corners;
    let n = corners.len();
    if met.is_empty() || n == 0 || layer.indices.iter().any(|&i| i as usize >= n) {
        return (Vec::new(), seen);
    }
    let Scratch {
        runs,
        run_of,
        joins,
        pieces,
        piece_of_run,
        areas,
        covered,
        owner,
        shift,
        order,
        corners: new_corners,
        indices: new_indices,
    } = scratch;

    runs.clear();
    let mut i = 0;
    while i < n {
        let first = corners[i].at;
        let end = (i + 3..n)
            .find(|&j| corners[j].at == first && corners[j].wall == 0)
            .map_or(n, |j| j + 1);
        if runs.is_empty() || ring_area(&corners[i..end]) > 0 {
            runs.push(i);
        }
        i = end;
    }
    run_of.clear();
    for (r, &start) in runs.iter().enumerate() {
        let end = runs.get(r + 1).copied().unwrap_or(n);
        run_of.extend(std::iter::repeat_n(r as u32, end - start));
    }

    joins.clear();
    joins.resize(runs.len() + 1, 0);
    let triangles = layer.indices.as_chunks::<3>().0;
    for t in triangles {
        let r = t.map(|i| run_of[i as usize] as usize);
        let (low, high) = (r[0].min(r[1]).min(r[2]), r[0].max(r[1]).max(r[2]));
        if low < high {
            joins[low] += 1;
            joins[high] -= 1;
        }
    }
    pieces.clear();
    piece_of_run.clear();
    let mut open = 0;
    for (r, &start) in runs.iter().enumerate() {
        if r > 0 {
            open += joins[r - 1];
        }
        if r == 0 || open == 0 {
            if let Some(last) = pieces.last_mut() {
                last.end = start;
            }
            pieces.push(start..n);
        }
        piece_of_run.push(pieces.len() as u32 - 1);
    }

    let m = met.len();
    areas.clear();
    areas.resize(pieces.len(), 0.0);
    covered.clear();
    covered.resize(pieces.len() * m, 0.0);
    for t in triangles {
        let p = t.map(|i| corners[i as usize].at.map(f64::from));
        let area =
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        let piece = piece_of_run[run_of[t[0] as usize] as usize] as usize;
        areas[piece] += area;
        let centre = [0, 1].map(|k| (p[0][k] + p[1][k] + p[2][k]) / 3.0);
        for (j, (f, cells)) in met.iter().enumerate() {
            let (col, row) = cells.at(centre);
            if f.plan.covers(col, row) {
                covered[piece * m + j] += area;
            }
        }
    }
    owner.clear();
    owner.extend((0..pieces.len()).map(|p| {
        let total = areas[p];
        let by = (0..m).find(|&j| total > 0.0 && 2.0 * covered[p * m + j] >= total);
        by.map_or(0, |j| j as u32 + 1)
    }));
    if owner.iter().all(|&o| o == 0) {
        return (Vec::new(), seen);
    }

    let groups = m + 1;
    let mut spans = vec![0u32..0; groups];
    new_corners.clear();
    shift.clear();
    shift.resize(pieces.len(), 0);
    for (g, span) in spans.iter_mut().enumerate() {
        let start = new_corners.len() as u32;
        for (p, range) in pieces.iter().enumerate() {
            if owner[p] as usize == g {
                shift[p] = new_corners.len() as i64 - range.start as i64;
                new_corners.extend_from_slice(&corners[range.clone()]);
            }
        }
        *span = start..new_corners.len() as u32;
    }
    let group_of = |t: &[u32; 3]| owner[piece_of_run[run_of[t[0] as usize] as usize] as usize];
    let mut firsts = vec![0u32; groups + 1];
    for t in triangles {
        firsts[group_of(t) as usize + 1] += 1;
    }
    for g in 0..groups {
        firsts[g + 1] += firsts[g];
    }
    order.clear();
    order.resize(triangles.len(), 0);
    let mut next = firsts.clone();
    for (k, t) in triangles.iter().enumerate() {
        let g = group_of(t) as usize;
        order[next[g] as usize] = k as u32;
        next[g] += 1;
    }
    new_indices.clear();
    for &k in order.iter() {
        let t = triangles[k as usize];
        let piece = piece_of_run[run_of[t[0] as usize] as usize] as usize;
        new_indices.extend(t.map(|i| (i64::from(i) + shift[piece]) as u32));
    }
    std::mem::swap(&mut layer.corners, new_corners);
    std::mem::swap(&mut layer.indices, new_indices);

    let out = (1..groups)
        .filter(|&g| !spans[g].is_empty())
        .map(|g| {
            let walls = spans[g].clone();
            let roof = firsts[g] * 3..firsts[g + 1] * 3;
            let raised = layer.corners[walls.start as usize..walls.end as usize]
                .iter()
                .filter(|c| c.wall == 1)
                .count() as u64;
            Covered {
                key: met[g - 1].0.key,
                triangles: u64::from(firsts[g + 1] - firsts[g]) + 2 * raised,
                roof,
                walls,
            }
        })
        .collect();
    (out, seen)
}

// Twice the ring's area on the tile grid, y down: above 0 for an outer ring, below for a hole.
fn ring_area(ring: &[VolumeCorner]) -> i64 {
    let at = |c: &VolumeCorner| c.at.map(i64::from);
    let edges = ring.iter().zip(ring.iter().cycle().skip(1));
    edges
        .map(|(a, b)| {
            let (a, b) = (at(a), at(b));
            a[0] * b[1] - b[0] * a[1]
        })
        .sum()
}
