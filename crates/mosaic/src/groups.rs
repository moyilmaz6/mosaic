use std::collections::HashMap;
use std::f64::consts::PI;
use std::hash::{BuildHasherDefault, Hasher};

use crate::camera::points_per_radian;
use crate::labels::place::Rect;
use crate::pins::body;
use crate::vec::Vec3;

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
        Groups::build(&[], &[], &[], &Sizes::default())
    }
}

#[derive(Default)]
pub(crate) struct Sizes {
    pub pins: Vec<u32>,
    // Each pin body's centre from its place, in device pixels, y down.
    pub offsets: Vec<[f64; 2]>,
    // Pins that never join a bubble.
    pub alone: Vec<bool>,
    pub bubble: Option<BubbleSize>,
    pub scale: f64,
    // Zoom levels the camera moves past a level before bubbles regroup.
    pub hysteresis: f64,
}

#[derive(Clone, Copy)]
pub(crate) struct BubbleSize {
    pub width: u32,
    pub height: u32,
    pub anchor: [f32; 2],
    pub margin: [f32; 4],
    // Each digit picture's inked columns: the first, and how many.
    pub inks: [[u32; 2]; 10],
    // The space between two digits' inks.
    pub gap: u32,
}

impl BubbleSize {
    // The width of the count's digits, set by their inks `gap` apart.
    pub(crate) fn number(&self, count: u32) -> u32 {
        let (mut width, mut n) = (self.inks[(count % 10) as usize][1], count / 10);
        while n > 0 {
            width += self.gap + self.inks[(n % 10) as usize][1];
            n /= 10;
        }
        width
    }

    // The bubble picture's drawn width: it holds one digit and widens for the rest.
    pub(crate) fn wide(&self, count: u32) -> u32 {
        self.width + self.number(count).saturating_sub(self.widest())
    }

    fn widest(&self) -> u32 {
        self.inks.iter().map(|ink| ink[1]).max().unwrap_or(0)
    }

    // A width no bubble of up to `count` pins passes.
    fn bound(&self, count: u32) -> u32 {
        self.width + count.ilog10() * (self.widest() + self.gap)
    }

    fn form(&self, width: u32, scale: f64) -> Form {
        let size = [width, self.height];
        let body = body(size, self.margin, scale);
        Form {
            size: longest(body),
            offset: offset(body, size, self.anchor),
        }
    }
}

// The longer side of a body, in whole pixels.
pub(crate) fn longest(body: Rect) -> u32 {
    (body[2] - body[0]).max(body[3] - body[1]).ceil() as u32
}

// A body's centre from the place its picture stands for.
pub(crate) fn offset(body: Rect, size: [u32; 2], anchor: [f32; 2]) -> [f64; 2] {
    [0, 1].map(|i| (body[i] + body[i + 2]) / 2.0 - f64::from(anchor[i]) * f64::from(size[i]))
}

#[derive(Clone, Copy)]
struct Form {
    size: u32,
    offset: [f64; 2],
}

impl Sizes {
    fn form(&self, g: &Group) -> Form {
        match self.bubble {
            Some(b) if g.count > 1 => b.form(b.wide(g.count), self.scale),
            _ => Form {
                size: self.pins[g.pin as usize],
                offset: self.offsets[g.pin as usize],
            },
        }
    }
}

impl Form {
    fn apart(&self, other: &Form) -> usize {
        let [dx, dy] = [0, 1].map(|i| self.offset[i] - other.offset[i]);
        (self.size + other.size) as usize + (2.0 * dx.hypot(dy)).ceil() as usize
    }
}

impl Groups {
    pub(crate) fn build(places: &[Vec3], cells: &[u32], rank: &[u32], sizes: &Sizes) -> Groups {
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
        if sizes.bubble.is_none() {
            return groups;
        }
        for z in (0..TOP).rev() {
            let above = &groups.levels.last().expect("pushed above").groups;
            let per_pixel =
                sizes.hysteresis.exp2() / (2.0 * sizes.scale * points_per_radian(f64::from(z)));
            if let Some((level, parent)) = group(above, &by_rank, places, sizes, per_pixel, z + 1) {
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
    sizes: &Sizes,
    per_pixel: f64,
    above: u8,
) -> Option<(Vec<Group>, Vec<u32>)> {
    let form: Vec<Form> = items.iter().map(|g| sizes.form(g)).collect();
    let largest = form.iter().map(|f| f.size).max().unwrap_or(0);
    let total: u32 = items.iter().map(|g| g.count).sum();
    let bound = (sizes.bubble).map(|b| b.form(b.bound(total.max(1)), sizes.scale));
    let grown = match &bound {
        Some(b) if total > 1 => largest.max(b.size),
        _ => largest,
    };
    if grown == 0 || !per_pixel.is_finite() || per_pixel <= 0.0 {
        return None;
    }
    let furthest = form
        .iter()
        .chain(&bound)
        .map(|f| f.offset)
        .chain(sizes.bubble.map(|b| b.form(b.width, sizes.scale).offset))
        .map(|[x, y]| x.hypot(y))
        .fold(0.0, f64::max);
    let shift = (4.0 * furthest).ceil() as usize;
    let chord = |sum: usize| 2.0 * ((sum as f64 * per_pixel).min(PI) / 2.0).sin();
    let limit: Vec<f64> = (0..=2 * grown as usize + shift)
        .map(|sum| chord(sum).powi(2))
        .collect();
    let width = 2.0 * chord(if largest > 0 { 2 * largest } else { grown } as usize);
    let scaled = |v: f64| (v / width).clamp(-1e9, 1e9).floor() as i64;
    let key = |p: Vec3| (scaled(p.x), scaled(p.y), scaled(p.z));
    let at = |i: usize| places[items[i].pin as usize];
    let alone = |i: usize| sizes.alone.get(items[i].pin as usize) == Some(&true);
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
    let mut seeds: Vec<usize> = Vec::new();
    let mut members: Vec<u32> = Vec::new();
    let mut alias: Vec<u32> = Vec::new();
    let root = |alias: &[u32], mut g: u32| {
        while alias[g as usize] != g {
            g = alias[g as usize];
        }
        g
    };
    let mut hits = Vec::new();
    for &seed in by_rank {
        let seed = seed as usize;
        if parent[seed] != u32::MAX {
            continue;
        }
        let mut g = groups.len() as u32;
        groups.push(items[seed]);
        seeds.push(seed);
        members.push(1);
        alias.push(g);
        parent[seed] = g;
        if alone(seed) {
            continue;
        }
        loop {
            let i = g as usize;
            let p = at(seeds[i]);
            let own = sizes.form(&groups[i]);
            let r = limit[(own.size + grown) as usize + shift].sqrt();
            let span = |v: f64| scaled(v - r)..=scaled(v + r);
            let mut took = 0;
            hits.clear();
            for x in span(p.x) {
                for y in span(p.y) {
                    for z in span(p.z) {
                        let Some(&(a, b)) = grid.get(&(x, y, z)) else {
                            continue;
                        };
                        for &(_, j) in &sorted[a..b] {
                            let j = j as usize;
                            let d = at(j) - p;
                            if alone(j) {
                                continue;
                            }
                            if parent[j] == u32::MAX {
                                if d.dot(d) <= limit[own.apart(&form[j])] {
                                    parent[j] = g;
                                    groups[i].count += items[j].count;
                                    members[i] += 1;
                                    took += 1;
                                }
                                continue;
                            }
                            let h = root(&alias, parent[j]);
                            if h != g
                                && seeds[h as usize] == j
                                && d.dot(d) <= limit[own.apart(&sizes.form(&groups[h as usize]))]
                            {
                                hits.push(h);
                            }
                        }
                    }
                }
            }
            if hits.is_empty() {
                if took == 0 {
                    break;
                }
                continue;
            }
            hits.push(g);
            hits.sort_unstable();
            hits.dedup();
            let keep = hits[0];
            for &h in &hits[1..] {
                alias[h as usize] = keep;
                groups[keep as usize].count += groups[h as usize].count;
                members[keep as usize] += members[h as usize];
            }
            g = keep;
        }
    }
    let mut kept = vec![u32::MAX; groups.len()];
    let mut out = Vec::new();
    for (g, group) in groups.iter().enumerate() {
        if alias[g] == g as u32 {
            kept[g] = out.len() as u32;
            let split = if members[g] > 1 { above } else { group.split };
            out.push(Group { split, ..*group });
        }
    }
    let parent = parent
        .iter()
        .map(|&p| kept[root(&alias, p) as usize])
        .collect();
    (out.len() < items.len()).then_some((out, parent))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::globe::{point, world_x, world_y};

    struct Venue {
        id: String,
        lon: f64,
        lat: f64,
        importance: f32,
    }

    fn venues() -> Vec<Venue> {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let centres = [(12.5, 41.9), (179.9, -16.5), (-0.1, 51.5), (30.0, 84.0)];
        (0..3000)
            .map(|i| {
                let (lon, lat) = centres[i % centres.len()];
                let spread = [0.02, 0.5, 8.0][i % 3];
                Venue {
                    id: format!("v{i:05}"),
                    lon: lon + (next() - 0.5) * spread,
                    lat: (lat + (next() - 0.5) * spread).clamp(-89.0, 89.0),
                    importance: (next() * 4.0).floor() as f32,
                }
            })
            .collect()
    }

    fn build(venues: &[&Venue]) -> Groups {
        let places: Vec<Vec3> = venues
            .iter()
            .map(|v| point(v.lon.to_radians(), v.lat.to_radians()))
            .collect();
        let cells: Vec<u32> = venues
            .iter()
            .map(|v| cell([world_x(v.lon), world_y(v.lat)]))
            .collect();
        let mut order: Vec<usize> = (0..venues.len()).collect();
        order.sort_by(|&a, &b| {
            let (a, b) = (venues[a], venues[b]);
            b.importance
                .total_cmp(&a.importance)
                .then_with(|| a.id.cmp(&b.id))
        });
        let mut rank = vec![0; venues.len()];
        for (r, &i) in order.iter().enumerate() {
            rank[i] = r as u32;
        }
        let sizes = Sizes {
            pins: vec![40; venues.len()],
            offsets: vec![[0.0; 2]; venues.len()],
            alone: Vec::new(),
            bubble: Some(BubbleSize {
                width: 30,
                height: 30,
                anchor: [0.5; 2],
                margin: [0.0; 4],
                inks: [[0, 9]; 10],
                gap: 0,
            }),
            scale: 2.0,
            hysteresis: 0.6,
        };
        Groups::build(&places, &cells, &rank, &sizes)
    }

    fn membership(groups: &Groups, venues: &[&Venue]) -> Vec<Vec<(String, String, u32, u8)>> {
        let base = &groups.levels[0].groups;
        (0..=TOP)
            .map(|z| {
                let mut out: Vec<_> = (0..base.len() as u32)
                    .map(|i| {
                        let g = groups.get(z, groups.ancestor(TOP, i, z));
                        let pin = &venues[base[i as usize].pin as usize].id;
                        (
                            pin.clone(),
                            venues[g.pin as usize].id.clone(),
                            g.count,
                            g.split,
                        )
                    })
                    .collect();
                out.sort();
                out
            })
            .collect()
    }

    #[test]
    fn groups_ignore_listing_order_and_hold_every_pin_once() {
        let all = venues();
        let listed: Vec<&Venue> = all.iter().collect();
        let mut shuffled = listed.clone();
        shuffled.reverse();
        shuffled.rotate_left(1234);
        let (a, b) = (build(&listed), build(&shuffled));
        assert_eq!(membership(&a, &listed), membership(&b, &shuffled));
        for groups in [&a, &b] {
            for z in 0..=TOP {
                let level = groups.level(z);
                let counts: u32 = level.groups.iter().map(|g| g.count).sum();
                assert_eq!(counts as usize, all.len(), "zoom {z}");
            }
        }
        assert!(a.level(0).groups.len() < all.len() / 10);
    }
}
