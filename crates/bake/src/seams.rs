use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use kiln_core::{Counter, Counts, Node, WorldRect};
use tessera::{
    END_CUT, GRID, Layer, LineLayer, LinePoint, Manifest, SeamError, ShapeLayer, Side, Tile,
    check_corner, check_seam,
};

use crate::BakeError;
use crate::plan::overlaps;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Block {
    z: u8,
    x: u32,
    y: u32,
    side: u32,
}

impl Block {
    pub fn of(node: Node, zoom: u8) -> Block {
        let up = zoom - node.z;
        Block {
            z: zoom,
            x: node.x << up,
            y: node.y << up,
            side: 1 << up,
        }
    }

    fn holds(&self, x: u32, y: u32) -> bool {
        x.wrapping_sub(self.x) < self.side && y.wrapping_sub(self.y) < self.side
    }

    fn tile(&self, x: u32, y: u32) -> Node {
        Node { z: self.z, x, y }
    }

    // The corners on the block's border, x wrapped, each once.
    fn corners(&self) -> Vec<(u32, u32)> {
        let (x, y, s) = (self.x, self.y, self.side);
        let across = 1u32 << self.z;
        let mut out: Vec<(u32, u32)> = (y..=y + s)
            .flat_map(|cy| {
                let step = if cy == y || cy == y + s { 1 } else { s };
                (x..=x + s)
                    .step_by(step as usize)
                    .map(move |cx| (cx % across, cy))
            })
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    fn edge(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        let (x, y, s) = (self.x, self.y, self.side);
        let rows = if s == 1 { vec![y] } else { vec![y, y + s - 1] };
        let across = rows
            .into_iter()
            .flat_map(move |row| (x..x + s).map(move |col| (col, row)));
        let down = (s > 2)
            .then(|| (y + 1..y + s - 1).flat_map(move |row| [(x, row), (x + s - 1, row)]))
            .into_iter()
            .flatten();
        across.chain(down)
    }
}

pub(crate) struct Seams<'m> {
    manifest: &'m Manifest,
    bound: Option<WorldRect>,
    extent: Option<WorldRect>,
    open: Mutex<HashMap<(u8, u32, u32), Open>>,
    // Tile corners by zoom and corner position, waiting for their tiles.
    corners: Mutex<HashMap<(u8, u32, u32), Corner>>,
    checked: AtomicU64,
}

// The tiles at one corner as they arrive: north-west, north-east, south-west, south-east; a tile
// beyond the world's north or south edge is empty and never arrives.
struct Corner {
    tiles: [Option<Arc<Edges>>; 4],
    left: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct OnEdge {
    pub side: u8,
    pub layer: u16,
    pub class: u32,
    pub lo: u16,
    pub hi: u16,
    pub inward: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Excuse {
    layer: u16,
    class: u32,
    lo: u16,
    hi: u16,
    faces: usize,
}

pub(crate) struct Edges {
    tile: Tile,
    on: Vec<OnEdge>,
}

struct Open {
    edges: Arc<Edges>,
    left: u8,
}

struct Pair {
    a: Node,
    side: Side,
    b: Node,
    edges: [Arc<Edges>; 2],
}

const SIDES: [Side; 4] = [Side::North, Side::East, Side::South, Side::West];

impl<'m> Seams<'m> {
    pub fn new(
        manifest: &'m Manifest,
        bound: Option<WorldRect>,
        extent: Option<WorldRect>,
    ) -> Seams<'m> {
        Seams {
            manifest,
            bound,
            extent,
            open: Mutex::new(HashMap::new()),
            corners: Mutex::new(HashMap::new()),
            checked: AtomicU64::new(0),
        }
    }

    pub fn add(
        &self,
        blocks: Vec<(Block, Arc<Edges>)>,
        counts: &mut Counts,
    ) -> Result<(), BakeError> {
        let ready = self.corners_of(&blocks);
        let empty = Tile::default();
        for (corner, tiles) in ready {
            self.checked.fetch_add(1, Ordering::Relaxed);
            let tiles = tiles
                .each_ref()
                .map(|t| t.as_ref().map_or(&empty, |e| &e.tile));
            check_corner(self.manifest, tiles)
                .map_err(|source| BakeError::Corner { corner, source })?;
        }
        let mut pairs = Vec::new();
        {
            let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
            for (block, edges) in blocks {
                let across = 1u32 << block.z;
                let (x, y) = (block.x, block.y);
                if block.side > 1 || across == 1 {
                    pairs.push(Pair {
                        a: block.tile(x, y),
                        side: Side::East,
                        b: block.tile((x + 1) % across, y),
                        edges: [Arc::clone(&edges), Arc::clone(&edges)],
                    });
                }
                if block.side > 1 {
                    pairs.push(Pair {
                        a: block.tile(x, y),
                        side: Side::South,
                        b: block.tile(x, y + 1),
                        edges: [Arc::clone(&edges), Arc::clone(&edges)],
                    });
                }
                for (x, y) in block.edge() {
                    let mut left = 0;
                    for side in SIDES {
                        let Some((nx, ny)) = neighbour(x, y, side, across) else {
                            continue;
                        };
                        if block.holds(nx, ny) || !self.baked(block.tile(nx, ny)) {
                            continue;
                        }
                        let key = (block.z, nx, ny);
                        let Some(o) = open.get_mut(&key) else {
                            left += 1;
                            continue;
                        };
                        pairs.push(Pair {
                            a: block.tile(x, y),
                            side,
                            b: block.tile(nx, ny),
                            edges: [Arc::clone(&edges), Arc::clone(&o.edges)],
                        });
                        o.left -= 1;
                        if o.left == 0 {
                            open.remove(&key);
                        }
                    }
                    if left > 0 {
                        open.insert(
                            (block.z, x, y),
                            Open {
                                edges: Arc::clone(&edges),
                                left,
                            },
                        );
                    }
                }
            }
        }
        for p in pairs {
            let (lo, hi) = match self.stretch(&p) {
                Stretch::Outside => continue,
                Stretch::Whole => (0, GRID),
                Stretch::Part(lo, hi) => (lo, hi),
            };
            let world_edge = match p.side {
                Side::East => p.b.x == 0,
                Side::West => p.a.x == 0,
                _ => false,
            };
            let [a, b] = &p.edges;
            compare(self.manifest, a, p.side, b, lo, hi, world_edge, counts).map_err(|source| {
                BakeError::Seam {
                    a: p.a,
                    side: p.side,
                    b: p.b,
                    source,
                }
            })?;
        }
        Ok(())
    }

    // The number of corners checked.
    pub fn finish(self) -> Result<u64, BakeError> {
        let open = self
            .open
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(&(z, x, y)) = open.keys().min() {
            return Err(BakeError::Unchecked {
                tile: Node { z, x, y },
            });
        }
        let corners = self
            .corners
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        let missing = corners.iter().flat_map(|(&(z, cx, cy), c)| {
            corner_tiles(z, cx, cy)
                .into_iter()
                .zip(&c.tiles)
                .filter_map(|(t, e)| t.filter(|_| e.is_none()))
        });
        match missing.min_by_key(|t| (t.z, t.x, t.y)) {
            Some(tile) => Err(BakeError::Unchecked { tile }),
            None => Ok(self.checked.into_inner()),
        }
    }

    // The corners on the blocks' borders whose tiles have now all arrived; a corner inside one
    // block joins four equal tiles of a run with no data, and one any of whose tiles is outside the
    // bake or whose point is outside the store's extent is not checked.
    fn corners_of(&self, blocks: &[(Block, Arc<Edges>)]) -> Vec<(Node, [Option<Arc<Edges>>; 4])> {
        let mut ready = Vec::new();
        let mut corners = self.corners.lock().unwrap_or_else(PoisonError::into_inner);
        for (block, edges) in blocks {
            for (cx, cy) in block.corners() {
                let tiles = corner_tiles(block.z, cx, cy);
                if tiles.iter().flatten().any(|&t| !self.baked(t)) || !self.within(block.z, cx, cy)
                {
                    continue;
                }
                let key = (block.z, cx, cy);
                let c = corners.entry(key).or_insert_with(|| Corner {
                    tiles: Default::default(),
                    left: tiles.iter().flatten().count() as u8,
                });
                for (slot, t) in c.tiles.iter_mut().zip(tiles) {
                    if slot.is_none() && t.is_some_and(|t| block.holds(t.x, t.y)) {
                        *slot = Some(Arc::clone(edges));
                        c.left -= 1;
                    }
                }
                if c.left == 0
                    && let Some(c) = corners.remove(&key)
                {
                    ready.push((block.tile(cx, cy), c.tiles));
                }
            }
        }
        ready
    }

    fn within(&self, z: u8, cx: u32, cy: u32) -> bool {
        let shift = 32 - u32::from(z);
        let (x, y) = (i64::from(cx) << shift, i64::from(cy) << shift);
        self.extent
            .is_none_or(|e| e.min_x < x && x < e.max_x && e.min_y < y && y < e.max_y)
    }

    fn baked(&self, tile: Node) -> bool {
        self.bound.is_none_or(|b| overlaps(tile.rect(), b))
    }

    fn stretch(&self, p: &Pair) -> Stretch {
        let Some(e) = self.extent else {
            return Stretch::Whole;
        };
        let r = p.a.rect();
        let (line, lo, hi, from, to) = match p.side {
            Side::North => (
                r.min_y,
                e.min_y,
                e.max_y,
                (r.min_x, e.min_x),
                (r.max_x, e.max_x),
            ),
            Side::South => (
                r.max_y,
                e.min_y,
                e.max_y,
                (r.min_x, e.min_x),
                (r.max_x, e.max_x),
            ),
            Side::West => (
                r.min_x,
                e.min_x,
                e.max_x,
                (r.min_y, e.min_y),
                (r.max_y, e.max_y),
            ),
            Side::East => (
                r.max_x,
                e.min_x,
                e.max_x,
                (r.min_y, e.min_y),
                (r.max_y, e.max_y),
            ),
        };
        let start = from.0.max(from.1);
        let end = to.0.min(to.1);
        if line < lo || line > hi || start >= end {
            return Stretch::Outside;
        }
        if start == from.0 && end == to.0 {
            return Stretch::Whole;
        }
        let step = (to.0 - from.0) / i64::from(GRID);
        let first = (start - from.0 + step - 1) / step;
        let last = (end - from.0) / step;
        if first >= last {
            return Stretch::Outside;
        }
        Stretch::Part(first as u16, last as u16)
    }
}

enum Stretch {
    Outside,
    Whole,
    Part(u16, u16),
}

fn fixed(side: Side) -> (u16, u16, bool) {
    match side {
        Side::North => (0, GRID, true),
        Side::South => (GRID, 0, true),
        Side::West => (0, GRID, false),
        Side::East => (GRID, 0, false),
    }
}

fn bit(side: Side) -> u8 {
    match side {
        Side::West => 1,
        Side::East => 2,
        Side::North => 4,
        Side::South => 8,
    }
}

#[expect(clippy::too_many_arguments)]
fn compare(
    manifest: &Manifest,
    a: &Edges,
    side: Side,
    b: &Edges,
    lo: u16,
    hi: u16,
    world_edge: bool,
    counts: &mut Counts,
) -> Result<(), SeamError> {
    let excused = excused(&a.on, &b.on, side, lo, hi);
    let (stretches, steps) = if world_edge {
        (Counter::WorldEdgeExcused, Counter::WorldEdgeExcusedSteps)
    } else {
        (Counter::SeamsExcused, Counter::SeamExcusedSteps)
    };
    counts[Counter::SeamsCompared] += 1;
    counts[Counter::SeamSteps] += u64::from(hi - lo);
    counts[stretches] += excused.len() as u64;
    counts[steps] += excused.iter().map(|e| u64::from(e.hi - e.lo)).sum::<u64>();
    if excused.is_empty() && (lo, hi) == (0, GRID) {
        return check_seam(manifest, &a.tile, side, &b.tile);
    }
    let (fa, fb, along_x) = fixed(side);
    let sa = strip(&a.tile, fa, along_x, lo, hi, &excused, 0);
    let sb = strip(&b.tile, fb, along_x, lo, hi, &excused, 1);
    check_seam(manifest, &sa, side, &sb)
}

fn excused(a: &[OnEdge], b: &[OnEdge], side: Side, lo: u16, hi: u16) -> Vec<Excuse> {
    let opposite = match side {
        Side::North => Side::South,
        Side::South => Side::North,
        Side::West => Side::East,
        Side::East => Side::West,
    };
    let mut ends: Vec<(u16, u32, u16, usize, i32)> = Vec::new();
    let recorded = a
        .iter()
        .filter(|e| e.side == bit(side))
        .map(|e| (e, usize::from(!e.inward)))
        .chain(
            b.iter()
                .filter(|e| e.side == bit(opposite))
                .map(|e| (e, usize::from(e.inward))),
        );
    for (e, faces) in recorded {
        let (l, h) = (e.lo.max(lo), e.hi.min(hi));
        if l < h {
            ends.push((e.layer, e.class, l, faces, 1));
            ends.push((e.layer, e.class, h, faces, -1));
        }
    }
    ends.sort_unstable();
    let mut out: Vec<Excuse> = Vec::new();
    for run in ends.chunk_by(|x, y| (x.0, x.1) == (y.0, y.1)) {
        let mut depth = [0i32; 2];
        for (k, &(layer, class, at, faces, step)) in run.iter().enumerate() {
            depth[faces] += step;
            let Some(&(.., next, _, _)) = run.get(k + 1) else {
                break;
            };
            let one = match depth {
                [0, 0] => None,
                [_, 0] => Some(0),
                [0, _] => Some(1),
                _ => None,
            };
            let Some(faces) = one.filter(|_| at < next) else {
                continue;
            };
            match out.last_mut() {
                Some(x) if (x.layer, x.class, x.faces, x.hi) == (layer, class, faces, at) => {
                    x.hi = next;
                }
                _ => out.push(Excuse {
                    layer,
                    class,
                    lo: at,
                    hi: next,
                    faces,
                }),
            }
        }
    }
    out
}

fn strip(
    tile: &Tile,
    fixed: u16,
    along_x: bool,
    lo: u16,
    hi: u16,
    excused: &[Excuse],
    me: usize,
) -> Tile {
    let (across, along) = if along_x { (1, 0) } else { (0, 1) };
    let off = if fixed == 0 { 1 } else { fixed - 1 };
    let at = |v: u16, w: u16| {
        let mut c = [0; 2];
        (c[along], c[across]) = (v, w);
        c
    };
    let push = |kept: &mut ShapeLayer, u: u16, v: u16, ci: u32, cj: u32| {
        let n = kept.corners.len() as u32;
        kept.corners
            .extend([at(u, fixed), at(v, fixed), at(u, off)]);
        kept.classes.extend([ci, cj, ci]);
        kept.indices.extend([n, n + 1, n + 2]);
    };
    let others = || excused.iter().filter(|e| e.faces != me);
    let mut out = Tile::default();
    for layer in &tile.layers {
        let layer = match layer {
            Layer::Lines(l) => {
                let points = l
                    .points
                    .iter()
                    .filter(|p| p.at[across] == fixed && (lo..=hi).contains(&p.at[along]))
                    .copied()
                    .collect();
                out.layers.push(Layer::Lines(LineLayer {
                    layer: l.layer,
                    points,
                }));
                continue;
            }
            Layer::Shapes(l) => l,
        };
        let mut kept = ShapeLayer {
            layer: layer.layer,
            ..ShapeLayer::default()
        };
        for t in layer.indices.as_chunks::<3>().0 {
            for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                let (i, j) = (t[i] as usize, t[j] as usize);
                let (p, q) = (layer.corners[i], layer.corners[j]);
                if p[across] != fixed || q[across] != fixed {
                    continue;
                }
                let (u, v) = (
                    p[along].min(q[along]).max(lo),
                    p[along].max(q[along]).min(hi),
                );
                if u >= v {
                    continue;
                }
                let (ci, cj) = (layer.classes[i], layer.classes[j]);
                if ci != cj {
                    push(&mut kept, u, v, ci, cj);
                    continue;
                }
                let mut from = u;
                for e in others().filter(|e| (e.layer, e.class) == (layer.layer, ci)) {
                    if e.hi <= from || e.lo >= v {
                        continue;
                    }
                    if e.lo > from {
                        push(&mut kept, from, e.lo, ci, ci);
                    }
                    from = from.max(e.hi);
                }
                if from < v {
                    push(&mut kept, from, v, ci, ci);
                }
            }
        }
        out.layers.push(Layer::Shapes(kept));
    }
    for e in others() {
        let slot = out
            .layers
            .iter()
            .position(|l| l.index() == e.layer)
            .unwrap_or_else(|| {
                out.layers.push(Layer::Shapes(ShapeLayer {
                    layer: e.layer,
                    ..ShapeLayer::default()
                }));
                out.layers.len() - 1
            });
        if let Layer::Shapes(l) = &mut out.layers[slot] {
            push(l, e.lo, e.hi, e.class, e.class);
        }
    }
    out.layers.retain(|l| match l {
        Layer::Shapes(l) => !l.indices.is_empty(),
        Layer::Lines(l) => !l.points.is_empty(),
    });
    out
}

// The tiles meeting at corner (cx, cy) of zoom z: north-west, north-east, south-west, south-east;
// None beyond the world's north or south edge.
fn corner_tiles(z: u8, cx: u32, cy: u32) -> [Option<Node>; 4] {
    let across = 1u32 << z;
    let (w, e) = ((cx + across - 1) % across, cx % across);
    let tile = |x: u32, y: Option<u32>| y.filter(|&y| y < across).map(|y| Node { z, x, y });
    let (n, s) = (cy.checked_sub(1), Some(cy));
    [tile(w, n), tile(e, n), tile(w, s), tile(e, s)]
}

fn neighbour(x: u32, y: u32, side: Side, across: u32) -> Option<(u32, u32)> {
    match side {
        Side::North => y.checked_sub(1).map(|y| (x, y)),
        Side::South => (y + 1 < across).then_some((x, y + 1)),
        Side::East => Some(((x + 1) % across, y)),
        Side::West => Some(((x + across - 1) % across, y)),
    }
}

// What the seam and corner checks read of a tile: the triangles touching its border, and the cut points
// of its lines, all on the border.
pub(crate) fn edges(tile: &Tile, on: &[OnEdge]) -> Edges {
    let on_side = |p: [u16; 2], q: [u16; 2]| {
        (p[0] == q[0] && (p[0] == 0 || p[0] == GRID))
            || (p[1] == q[1] && (p[1] == 0 || p[1] == GRID))
    };
    let mut out = Tile::default();
    let mut new = Vec::new();
    for layer in &tile.layers {
        let layer = match layer {
            Layer::Lines(l) => {
                let points: Vec<LinePoint> = l
                    .points
                    .iter()
                    .filter(|p| p.end & END_CUT != 0)
                    .copied()
                    .collect();
                if !points.is_empty() {
                    out.layers.push(Layer::Lines(LineLayer {
                        layer: l.layer,
                        points,
                    }));
                }
                continue;
            }
            Layer::Shapes(l) => l,
        };
        let mut kept = ShapeLayer {
            layer: layer.layer,
            ..ShapeLayer::default()
        };
        new.clear();
        new.resize(layer.corners.len(), u32::MAX);
        for t in layer.indices.as_chunks::<3>().0 {
            let c = t.map(|i| layer.corners[i as usize]);
            if !(on_side(c[0], c[1]) || on_side(c[1], c[2]) || on_side(c[2], c[0])) {
                continue;
            }
            for &i in t {
                let slot = &mut new[i as usize];
                if *slot == u32::MAX {
                    *slot = kept.corners.len() as u32;
                    kept.corners.push(layer.corners[i as usize]);
                    kept.classes.push(layer.classes[i as usize]);
                }
                kept.indices.push(*slot);
            }
        }
        if !kept.indices.is_empty() {
            out.layers.push(Layer::Shapes(kept));
        }
    }
    Edges {
        tile: out,
        on: on.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use tessera::{Kind, LayerInfo};

    use super::*;

    fn rect(x0: u16, y0: u16, x1: u16, y1: u16) -> ShapeLayer {
        ShapeLayer {
            layer: 0,
            corners: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
            classes: vec![0; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
        }
    }

    fn edges(layers: Vec<ShapeLayer>, on: &[(u8, bool)]) -> Edges {
        Edges {
            tile: Tile {
                layers: layers.into_iter().map(Layer::Shapes).collect(),
            },
            on: on
                .iter()
                .map(|&(side, inward)| OnEdge {
                    side,
                    layer: 0,
                    class: 0,
                    lo: 0,
                    hi: GRID,
                    inward,
                })
                .collect(),
        }
    }

    // The excuse never hides a real seam mismatch.
    #[test]
    fn same_class_polygons_meeting_on_a_tile_edge_are_not_excused() {
        let m = Manifest::new(
            1,
            vec![LayerInfo {
                name: "earth".to_owned(),
                kind: Kind::Shapes,
                min_zoom: 0,
                max_zoom: 15,
                classes: vec!["land".to_owned()],
                disputed: Default::default(),
            }],
        );
        let (east, west) = (2, 1);
        let whole = || vec![rect(0, 0, GRID, GRID)];
        let half = || vec![rect(0, 0, GRID / 2, GRID / 2)];
        let seam = |a: &Edges, b: &Edges| {
            compare(&m, a, Side::East, b, 0, GRID, false, &mut Counts::default())
        };
        let both = seam(
            &edges(whole(), &[(east, true)]),
            &edges(half(), &[(west, true)]),
        );
        assert!(both.is_err(), "boundaries facing both tiles compare them");
        let one = seam(&edges(whole(), &[(east, true)]), &edges(half(), &[]));
        assert!(one.is_ok(), "a side no boundary faces is not compared");
        let bare = seam(&edges(half(), &[(east, true)]), &edges(whole(), &[]));
        assert!(bare.is_err(), "the side a boundary faces must be covered");
        let mut counts = Counts::default();
        let world = compare(
            &m,
            &edges(whole(), &[(east, true)]),
            Side::East,
            &edges(half(), &[]),
            0,
            GRID,
            true,
            &mut counts,
        );
        assert!(world.is_ok(), "the world edge is excused as any other edge");
        assert_eq!(counts[Counter::WorldEdgeExcused], 1);
        assert_eq!(counts[Counter::SeamsExcused], 0);
    }
}
