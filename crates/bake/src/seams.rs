use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use kiln_core::{Node, WorldRect};
use tessera::{GRID, Manifest, ShapeLayer, Side, Tile, check_seam};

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
}

struct Open {
    edges: Arc<Tile>,
    left: u8,
}

struct Pair {
    a: Node,
    side: Side,
    b: Node,
    edges: [Arc<Tile>; 2],
}

const SIDES: [Side; 4] = [Side::North, Side::East, Side::South, Side::West];

impl<'m> Seams<'m> {
    // `extent`: where the store's data is complete, None for all of it; a seam is compared only there.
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
        }
    }

    // One task's blocks: every seam whose two sides have now both been baked is checked, at the date line too.
    pub fn add(&self, blocks: Vec<(Block, Arc<Tile>)>) -> Result<(), BakeError> {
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
            let checked = match self.stretch(&p) {
                Stretch::Outside => continue,
                Stretch::Whole => check_seam(self.manifest, &p.edges[0], p.side, &p.edges[1]),
                Stretch::Part(lo, hi) => {
                    let (a, b, along_x) = fixed(p.side);
                    let sa = strip(&p.edges[0], a, along_x, lo, hi);
                    let sb = strip(&p.edges[1], b, along_x, lo, hi);
                    check_seam(self.manifest, &sa, p.side, &sb)
                }
            };
            checked.map_err(|source| BakeError::Seam {
                a: p.a,
                side: p.side,
                b: p.b,
                source,
            })?;
        }
        Ok(())
    }

    pub fn finish(self) -> Result<(), BakeError> {
        let open = self
            .open
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        match open.keys().min() {
            Some(&(z, x, y)) => Err(BakeError::Unchecked {
                tile: Node { z, x, y },
            }),
            None => Ok(()),
        }
    }

    fn baked(&self, tile: Node) -> bool {
        self.bound.is_none_or(|b| overlaps(tile.rect(), b))
    }

    // The part of the pair's shared edge inside the extent, in tile grid steps along it.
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

// Where each tile of a pair meets the seam, and whether it runs along x.
fn fixed(side: Side) -> (u16, u16, bool) {
    match side {
        Side::North => (0, GRID, true),
        Side::South => (GRID, 0, true),
        Side::West => (0, GRID, false),
        Side::East => (GRID, 0, false),
    }
}

// The triangle edges of `tile` on the line `fixed`, cut to lo..=hi, each as a triangle with one corner off the line.
fn strip(tile: &Tile, fixed: u16, along_x: bool, lo: u16, hi: u16) -> Tile {
    let (across, along) = if along_x { (1, 0) } else { (0, 1) };
    let off = if fixed == 0 { 1 } else { fixed - 1 };
    let at = |v: u16, w: u16| {
        let mut c = [0; 2];
        (c[along], c[across]) = (v, w);
        c
    };
    let mut out = Tile::default();
    for layer in &tile.layers {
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
                let n = kept.corners.len() as u32;
                kept.corners
                    .extend([at(u, fixed), at(v, fixed), at(u, off)]);
                kept.classes
                    .extend([layer.classes[i], layer.classes[j], layer.classes[i]]);
                kept.indices.extend([n, n + 1, n + 2]);
            }
        }
        if !kept.indices.is_empty() {
            out.layers.push(kept);
        }
    }
    out
}

fn neighbour(x: u32, y: u32, side: Side, across: u32) -> Option<(u32, u32)> {
    match side {
        Side::North => y.checked_sub(1).map(|y| (x, y)),
        Side::South => (y + 1 < across).then_some((x, y + 1)),
        Side::East => Some(((x + 1) % across, y)),
        Side::West => Some(((x + across - 1) % across, y)),
    }
}

// The triangles of `tile` with an edge on one of its four sides: all the seam check reads.
pub(crate) fn edges(tile: &Tile) -> Tile {
    let on_side = |p: [u16; 2], q: [u16; 2]| {
        (p[0] == q[0] && (p[0] == 0 || p[0] == GRID))
            || (p[1] == q[1] && (p[1] == 0 || p[1] == GRID))
    };
    let mut out = Tile::default();
    let mut new = Vec::new();
    for layer in &tile.layers {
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
            out.layers.push(kept);
        }
    }
    out
}
