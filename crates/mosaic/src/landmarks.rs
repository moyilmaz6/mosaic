use std::collections::HashSet;
use std::collections::hash_map::DefaultHasher;
use std::f64::consts::TAU;
use std::hash::{Hash, Hasher};
use std::ops::Range;

use tessera::{GRID, SIZE_ONE, VolumeCorner, VolumeLayer};

use crate::globe::{EARTH_RADIUS_M, TileKey};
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

// The pieces of a volume tile the same landmarks cover, hidden while any of `keys` is drawn: its roof indices, its
// corners, its triangles as the budget counts them.
#[derive(Clone, Debug)]
pub(crate) struct Covered {
    pub keys: Vec<u64>,
    pub roof: Range<u32>,
    pub walls: Range<u32>,
    pub triangles: u64,
}

impl Covered {
    pub(crate) fn hidden(&self, drawn: &HashSet<u64>) -> bool {
        self.keys.iter().any(|k| drawn.contains(k))
    }
}

impl Footprint {
    pub(crate) fn new(entry: usize, look: &LandmarkLook, plan: &Plan) -> Footprint {
        let at = [
            f64::from(look.world[0]) / X_STEPS,
            f64::from(look.world[1]) / Y_STEPS,
        ];
        let metres = TAU * EARTH_RADIUS_M * look.at[1].to_radians().cos();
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
    sets: Vec<u64>,
    ranked: Vec<u32>,
    owner: Vec<u32>,
    shift: Vec<i64>,
    order: Vec<u32>,
    corners: Vec<VolumeCorner>,
    indices: Vec<u32>,
}

// Moves the covered pieces behind the kept ones, one group per set of footprints covering them, as `[kept][group]...`.
// Returns those groups and the keys of every footprint that meets the tile; a tile none meets, or one whose pieces
// mix volumes, is left as it is.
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
        sets,
        ranked,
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
    let volume = |c: &VolumeCorner| (c.base, c.top, c.class);
    let misread = pieces.iter().any(|r| {
        let first = volume(&corners[r.start]);
        corners[r.clone()].iter().any(|c| volume(c) != first)
    });
    if misread {
        return (Vec::new(), seen);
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
    let words = m.div_ceil(64);
    sets.clear();
    sets.resize(pieces.len() * words, 0);
    for (p, &total) in areas.iter().enumerate() {
        for j in (0..m).filter(|&j| total > 0.0 && 2.0 * covered[p * m + j] >= total) {
            sets[p * words + j / 64] |= 1 << (j % 64);
        }
    }
    let set = |p: u32| &sets[p as usize * words..(p as usize + 1) * words];
    ranked.clear();
    ranked.extend((0..pieces.len() as u32).filter(|&p| set(p).iter().any(|&w| w != 0)));
    if ranked.is_empty() {
        return (Vec::new(), seen);
    }
    ranked.sort_unstable_by(|&a, &b| set(a).cmp(set(b)).then(a.cmp(&b)));
    owner.clear();
    owner.resize(pieces.len(), 0);
    let mut group = 0;
    for (k, &p) in ranked.iter().enumerate() {
        if k == 0 || set(p) != set(ranked[k - 1]) {
            group += 1;
        }
        owner[p as usize] = group;
    }
    let groups = group as usize + 1;

    let mut spans = vec![0u32..0; groups];
    new_corners.clear();
    shift.clear();
    shift.resize(pieces.len(), 0);
    let kept = (0..pieces.len() as u32).filter(|&p| owner[p as usize] == 0);
    for p in kept.chain(ranked.iter().copied()).map(|p| p as usize) {
        let range = pieces[p].clone();
        shift[p] = new_corners.len() as i64 - range.start as i64;
        new_corners.extend_from_slice(&corners[range]);
        spans[owner[p] as usize].end = new_corners.len() as u32;
    }
    for g in 1..groups {
        spans[g].start = spans[g - 1].end;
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

    let out = ranked
        .chunk_by(|&a, &b| owner[a as usize] == owner[b as usize])
        .map(|run| {
            let g = owner[run[0] as usize] as usize;
            let walls = spans[g].clone();
            let raised = layer.corners[walls.start as usize..walls.end as usize]
                .iter()
                .filter(|c| c.wall == 1)
                .count() as u64;
            let bits = set(run[0]);
            Covered {
                keys: (0..m)
                    .filter(|&j| bits[j / 64] >> (j % 64) & 1 == 1)
                    .map(|j| met[j].0.key)
                    .collect(),
                triangles: u64::from(firsts[g + 1] - firsts[g]) + 2 * raised,
                roof: firsts[g] * 3..firsts[g + 1] * 3,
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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::{ModelData, ModelVertex, plan};
    use crate::style::Stops;

    pub(crate) const TILE: TileKey = TileKey {
        z: 14,
        x: 8192,
        y: 8192,
    };

    pub(crate) fn footprint(entry: usize, at: [u32; 2], half: f32) -> Footprint {
        let [x, y, ..] = TILE.origin();
        let corner = |x: f32, z: f32| ModelVertex {
            position: [x, 0.0, z],
            normal: [0, 127, 0, 0],
            colour: [255; 4],
        };
        let model = ModelData {
            vertices: vec![
                corner(-half, -half),
                corner(half, -half),
                corner(half, half),
                corner(-half, half),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        let look = LandmarkLook {
            file: format!("{entry}.glb"),
            at: [0.0, 0.0],
            world: [x + at[0] * 32, y + at[1] * 16],
            turn: 0,
            size: SIZE_ONE,
            from: 0.0,
            tint: Stops(vec![(0.0, 0)]),
            floodlight: None,
        };
        Footprint::new(entry, &look, &plan(&model))
    }

    fn corner(at: [u16; 2], wall: u16) -> VolumeCorner {
        VolumeCorner {
            at,
            base: 0,
            top: 100,
            class: 1,
            wall,
        }
    }

    fn ring(points: &[[u16; 2]]) -> Vec<VolumeCorner> {
        let walls = points.iter().map(|&p| corner(p, 1));
        walls.chain([corner(points[0], 0)]).collect()
    }

    fn square(x: u16, y: u16, side: u16) -> Vec<VolumeCorner> {
        ring(&[[x, y], [x + side, y], [x + side, y + side], [x, y + side]])
    }

    fn building(parts: &[(Vec<VolumeCorner>, &[u32])]) -> VolumeLayer {
        let mut layer = VolumeLayer::default();
        for (corners, triangles) in parts {
            let first = layer.corners.len() as u32;
            layer.corners.extend(corners);
            layer.indices.extend(triangles.iter().map(|i| first + i));
        }
        layer
    }

    fn roofs(layer: &VolumeLayer) -> Vec<[VolumeCorner; 3]> {
        let mut roofs: Vec<_> = (layer.indices.as_chunks::<3>().0.iter())
            .map(|t| t.map(|i| layer.corners[i as usize]))
            .collect();
        roofs.sort_by_key(|r| r.map(|c| (c.at, c.wall)));
        roofs
    }

    fn sorted(corners: &[VolumeCorner]) -> Vec<VolumeCorner> {
        let mut corners = corners.to_vec();
        corners.sort_by_key(|c| (c.at, c.wall));
        corners
    }

    // Nothing else checks which buildings a landmark hides, or that hiding them leaves every building intact.
    #[test]
    fn split_hides_the_buildings_a_landmark_covers_and_no_others() {
        let near = footprint(0, [4096, 4096], 100.0);
        let far = footprint(1, [3820, 4240], 30.0);
        let (near_key, far_key) = (near.key, far.key);
        let footprints = [near, far];

        let whole = square(3900, 3900, 100);
        let strip = ring(&[
            [4330, 3900],
            [4430, 3900],
            [4530, 3900],
            [4630, 3900],
            [4630, 4000],
            [4530, 4000],
            [4430, 4000],
            [4330, 4000],
        ]);
        let mut holed = square(4150, 4150, 200);
        holed.extend(ring(&[
            [4200, 4200],
            [4200, 4300],
            [4300, 4300],
            [4300, 4200],
        ]));
        let twice = square(3780, 4200, 80);
        let mut layer = building(&[
            (whole, &[0, 1, 2, 0, 2, 3]),
            (
                strip,
                &[0, 1, 6, 0, 6, 7, 1, 2, 5, 1, 5, 6, 2, 3, 4, 2, 4, 5],
            ),
            (
                holed,
                &[
                    0, 1, 8, 0, 8, 5, 1, 2, 7, 1, 7, 8, 2, 3, 6, 2, 6, 7, 3, 0, 5, 3, 5, 6,
                ],
            ),
            (twice, &[0, 1, 2, 0, 2, 3]),
        ]);
        let before = (sorted(&layer.corners), roofs(&layer));

        let (groups, seen) = split(&mut layer, TILE, &footprints, &mut Scratch::default());

        assert_eq!(seen, [near_key, far_key]);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].keys, [near_key]);
        assert_eq!(groups[1].keys, [near_key, far_key]);
        assert_eq!(
            (sorted(&layer.corners), roofs(&layer)),
            before,
            "the buildings are the same"
        );
        assert_eq!(groups[0].walls, 9..24);
        assert_eq!(groups[1].walls, 24..29);
        assert_eq!(groups[0].roof, 18..48);
        assert_eq!(groups[1].roof, 48..54);
        assert_eq!((groups[0].triangles, groups[1].triangles), (34, 10));
        for g in &groups {
            let triangles = &layer.indices[g.roof.start as usize..g.roof.end as usize];
            assert!(triangles.iter().all(|i| g.walls.contains(i)));
        }
        assert!(layer.indices[..18].iter().all(|&i| i < 9));

        assert!(!groups[0].hidden(&HashSet::from([far_key])));
        assert!(groups[1].hidden(&HashSet::from([far_key])));
        assert!(groups[1].hidden(&HashSet::from([near_key])));
        assert!(!groups[1].hidden(&HashSet::new()));
    }

    // A piece whose corners disagree on base, top or class is not read as a volume, so it must never be reordered.
    #[test]
    fn split_leaves_a_tile_alone_when_a_piece_mixes_volumes() {
        let footprints = [footprint(0, [4096, 4096], 100.0)];
        let mixes: [fn(&mut VolumeCorner); 3] = [|c| c.base += 1, |c| c.top += 1, |c| c.class += 1];
        for mix in mixes {
            let mut layer = building(&[(square(3900, 3900, 100), &[0, 1, 2, 0, 2, 3])]);
            mix(&mut layer.corners[1]);
            let before = layer.clone();

            let (groups, _) = split(&mut layer, TILE, &footprints, &mut Scratch::default());

            assert!(groups.is_empty());
            assert_eq!(layer, before);
        }
    }
}
