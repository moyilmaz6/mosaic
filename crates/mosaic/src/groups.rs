use std::collections::HashMap;
use std::f64::consts::PI;
use std::hash::{BuildHasherDefault, Hasher};

use crate::camera::points_per_radian;
use crate::vec::Vec3;

// Every pin draws on its own at this level, the zoom above the last grouped one.
pub(crate) const TOP: u8 = 21;
const CELL_SHIFT: u32 = 26;

type Cell = (i64, i64, i64);

#[derive(Default)]
struct Mix(u64);

impl Hasher for Mix {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(u64::from(b));
        }
    }

    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn write_i64(&mut self, v: i64) {
        self.write_u64(v as u64);
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Group {
    pub pin: u32,
    pub count: u32,
    pub split: u8,
}

struct Level {
    groups: Vec<Group>,
    parent: Vec<u32>,
    cells: Vec<(u32, u32)>,
}

pub(crate) struct Groups {
    levels: Vec<Level>,
    at: [u8; TOP as usize + 1],
}

impl Default for Groups {
    fn default() -> Groups {
        Groups::build(&[], &[], &[], 0.0)
    }
}

impl Groups {
    // `rank` is each pin's place in importance order, high first, ties by id; `distance` is in points.
    pub(crate) fn build(places: &[Vec3], cells: &[u32], rank: &[u32], distance: f64) -> Groups {
        let mut ranked: Vec<u32> = (0..places.len() as u32).collect();
        ranked.sort_unstable_by_key(|&p| rank[p as usize]);
        let pins = ranked.iter().map(|&pin| Group {
            pin,
            count: 1,
            split: TOP,
        });
        let mut groups = Groups {
            levels: Vec::new(),
            at: [0; TOP as usize + 1],
        };
        let mut by_rank = groups.push(pins.collect(), cells, rank);
        for z in (0..TOP).rev() {
            let above = &groups.levels.last().expect("pushed above").groups;
            let angle = distance / points_per_radian(f64::from(z));
            let next = (angle > 0.0)
                .then(|| group(above, &by_rank, places, angle, z + 1))
                .flatten();
            if let Some((level, parent)) = next {
                by_rank = groups.push(level, cells, rank);
                let above = groups.levels.len() - 2;
                groups.levels[above].parent =
                    parent.into_iter().map(|g| by_rank[g as usize]).collect();
            }
            groups.at[usize::from(z)] = (groups.levels.len() - 1) as u8;
        }
        groups
    }

    fn push(&mut self, level: Vec<Group>, cells: &[u32], rank: &[u32]) -> Vec<u32> {
        let mut order: Vec<u32> = (0..level.len() as u32).collect();
        let key = |g: &Group| (cells[g.pin as usize], rank[g.pin as usize]);
        order.sort_unstable_by_key(|&i| key(&level[i as usize]));
        let mut new = vec![0; level.len()];
        for (to, &from) in order.iter().enumerate() {
            new[from as usize] = to as u32;
        }
        let level: Vec<Group> = order.iter().map(|&i| level[i as usize]).collect();
        let mut index: Vec<(u32, u32)> = Vec::new();
        for (i, g) in level.iter().enumerate() {
            let cell = cells[g.pin as usize];
            if index.last().is_none_or(|&(c, _)| c != cell) {
                index.push((cell, i as u32));
            }
        }
        self.levels.push(Level {
            groups: level,
            parent: Vec::new(),
            cells: index,
        });
        new
    }

    fn level(&self, zoom: u8) -> &Level {
        &self.levels[usize::from(self.at[usize::from(zoom.min(TOP))])]
    }

    pub(crate) fn get(&self, zoom: u8, index: u32) -> Group {
        self.level(zoom).groups[index as usize]
    }

    // The groups at `zoom` whose places lie in the zoom-6 cell, as indices.
    pub(crate) fn in_cell(&self, zoom: u8, cell: u32) -> std::ops::Range<u32> {
        let level = self.level(zoom);
        let Ok(i) = level.cells.binary_search_by_key(&cell, |&(c, _)| c) else {
            return 0..0;
        };
        let end = level
            .cells
            .get(i + 1)
            .map_or(level.groups.len() as u32, |&(_, first)| first);
        level.cells[i].1..end
    }

    // The index at zoom `to` of the group holding group `index` of zoom `from`, `to` at most `from`.
    pub(crate) fn ancestor(&self, from: u8, index: u32, to: u8) -> u32 {
        let (mut l, last) = (
            usize::from(self.at[usize::from(from.min(TOP))]),
            usize::from(self.at[usize::from(to.min(TOP))]),
        );
        let mut index = index;
        while l < last {
            index = self.levels[l].parent[index as usize];
            l += 1;
        }
        index
    }
}

pub(crate) fn cell(world: [u32; 2]) -> u32 {
    (world[1] >> (CELL_SHIFT - 1)) * 64 + (world[0] >> CELL_SHIFT)
}

fn group(
    items: &[Group],
    by_rank: &[u32],
    places: &[Vec3],
    angle: f64,
    above: u8,
) -> Option<(Vec<Group>, Vec<u32>)> {
    let chord = 2.0 * (angle.min(PI) / 2.0).sin();
    let at = |i: usize| places[items[i].pin as usize];
    let width = 2.0 * chord;
    let scaled = |p: Vec3| [p.x, p.y, p.z].map(|v| (v / width).clamp(-1e9, 1e9));
    let key = |p: Vec3| {
        let [x, y, z] = scaled(p).map(|v| v.floor() as i64);
        (x, y, z)
    };
    let mut sorted: Vec<(Cell, u32)> = (0..items.len()).map(|i| (key(at(i)), i as u32)).collect();
    sorted.sort_unstable();
    let mut grid: HashMap<Cell, (usize, usize), BuildHasherDefault<Mix>> = HashMap::default();
    let mut start = 0;
    for run in sorted.chunk_by(|a, b| a.0 == b.0) {
        grid.insert(run[0].0, (start, start + run.len()));
        start += run.len();
    }
    let mut parent = vec![u32::MAX; items.len()];
    let mut groups: Vec<Group> = Vec::new();
    let limit = chord * chord;
    for &seed in by_rank {
        if parent[seed as usize] != u32::MAX {
            continue;
        }
        let g = groups.len() as u32;
        let p = at(seed as usize);
        let (kx, ky, kz) = key(p);
        let [sx, sy, sz] = scaled(p).map(|v| if v - v.floor() < 0.5 { -1 } else { 1 });
        let (mut count, mut members) = (0, 0);
        for dx in [0, sx] {
            for dy in [0, sy] {
                for dz in [0, sz] {
                    let Some(&(a, b)) = grid.get(&(kx + dx, ky + dy, kz + dz)) else {
                        continue;
                    };
                    for &(_, j) in &sorted[a..b] {
                        let d = at(j as usize) - p;
                        if parent[j as usize] == u32::MAX && d.dot(d) <= limit {
                            parent[j as usize] = g;
                            count += items[j as usize].count;
                            members += 1;
                        }
                    }
                }
            }
        }
        let split = match members {
            1 => items[seed as usize].split,
            _ => above,
        };
        groups.push(Group {
            pin: items[seed as usize].pin,
            count,
            split,
        });
    }
    (groups.len() < items.len()).then_some((groups, parent))
}
