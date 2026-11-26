use std::ops::Range;

use arrow_array::cast::AsArray;
use arrow_array::types::{Float32Type, Float64Type};
use arrow_array::{Array, ArrayRef, RecordBatch};
use kiln_core::report::Run;
use kiln_core::{
    Bbox, Budget, GRID_SHIFT, GRID_STEPS, GeomKind, GersId, Node, OvertureType, Pos, project_pos,
};
use kiln_geom::{InteriorScratch, interior_nodes, walk};
use parquet::arrow::ProjectionMask;
use rayon::prelude::*;

use crate::attrs::text;
use crate::map::{self, Polygon, Ring};
use crate::source::{OpenFile, list_files};
use crate::wkb::Wkb;
use crate::{IngestCtx, IngestError, Result};

// What the listed ancestors need: nothing, the codes of hierarchy roots, or also the areas to look points up in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Need {
    None,
    Codes,
    Areas,
}

// The area a point lies in, by index: one, or the winner among several by `[disputes] prefer`, then the smaller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lookup {
    None,
    One(u16),
    Disputed(u16),
}

const META: [&str; 5] = [
    "subtype",
    "is_territorial",
    "country",
    "division_id",
    "bbox",
];
const GEOMETRY: [&str; 1] = ["geometry"];
// The lookup grid: the finest level up to this one with at most `MAX_CELLS` cells over the extent.
const MAX_LEVEL: u8 = 14;
const MAX_CELLS: u64 = 1 << 24;

// Overture's country and dependency divisions in the extent: their codes by division id and their territorial areas.
pub(crate) struct Countries {
    // By division id.
    codes: Vec<(u128, [u8; 2])>,
    // Areas by (code, division id), each with its rank where areas overlap, lowest first.
    areas: Vec<([u8; 2], u16)>,
    grid: Grid,
    // `[disputes] prefer`, earliest first.
    prefer: Vec<[u8; 2]>,
}

// A country or dependency row: its division, code, whether it is a territorial area meeting the extent, and where it
// is: (file, row group, row).
struct Row {
    id: u128,
    code: [u8; 2],
    area: bool,
    at: (usize, usize, u32),
}

// One area's cleaned, unclosed rings and its size in m².
#[derive(Default)]
struct Shape {
    xy: Vec<Pos>,
    ends: Vec<u32>,
    m2: f64,
}

#[derive(Default)]
struct Grid {
    level: u8,
    // The extent's cells: the first one and how many across and down.
    origin: [u32; 2],
    size: [u32; 2],
    // 0 none; 1..=N wholly inside area n - 1; else mixed cell n - N - 1.
    cells: Vec<u32>,
    // Per mixed cell, its candidates.
    mixed: Vec<Range<u32>>,
    candidates: Vec<Candidate>,
    edges: Vec<[Pos; 2]>,
}

// An area in a mixed cell: whether the cell's corner is inside it, and its edges with a point in the cell.
struct Candidate {
    area: u16,
    corner: bool,
    edges: Range<u32>,
}

impl Countries {
    // Reads the division areas of the extent's row groups: codes always, the territorial areas' geometry when `areas`.
    pub fn load(ctx: &IngestCtx, run: &Run, areas: bool) -> Result<Countries> {
        let bbox = ctx.opts.bbox;
        let files: Vec<OpenFile> = list_files(
            &ctx.remote,
            &ctx.opts.source,
            OvertureType::DivisionArea,
            bbox,
        )?
        .into_par_iter()
        .map(|file| OpenFile::open(file, &[], &ctx.remote))
        .collect::<Result<_>>()?;
        let budget = Budget::new(ctx.opts.resources.memory_mb() << 20);
        let groups: Vec<(usize, usize)> = files
            .iter()
            .enumerate()
            .flat_map(|(f, file)| {
                (0..file.row_groups().len())
                    .filter(move |&rg| bbox.is_none_or(|b| file.overlaps(rg, &b)))
                    .map(move |rg| (f, rg))
            })
            .collect();
        let meta = masks(&files, &META);
        let read = budget.each(
            &groups,
            |&(f, rg)| fetched(&files[f], rg, &meta[f]) * 2,
            |&(f, rg)| rows(&files[f], (f, rg), meta[f].clone(), bbox),
        )?;
        let rows: Vec<Row> = read.into_iter().flatten().collect();
        let mut codes: Vec<(u128, [u8; 2])> = rows.iter().map(|r| (r.id, r.code)).collect();
        codes.sort_unstable();
        codes.dedup_by_key(|c| c.0);
        let mut found: Vec<Row> = rows.into_iter().filter(|r| areas && r.area).collect();
        found.sort_by_key(|r| (r.code, r.id));
        found.dedup_by_key(|r| r.id);
        let (codes_of, shapes): (Vec<[u8; 2]>, Vec<Shape>) =
            read_areas(&budget, &files, &found)?.into_iter().unzip();
        let prefer = &ctx.opts.settings.disputes.prefer;
        let prefer: Vec<[u8; 2]> = prefer
            .iter()
            .filter_map(|p| p.as_bytes().try_into().ok())
            .collect();
        let ranks = ranks(&codes_of, &shapes, &prefer);
        let countries = Countries {
            codes,
            areas: codes_of.into_iter().zip(ranks).collect(),
            grid: if areas {
                Grid::build(bbox, &shapes)
            } else {
                Grid::default()
            },
            prefer,
        };
        let g = &countries.grid;
        run.add_note(format!(
            "countries: {} codes, {} areas; grid level {}, {}x{} cells, {} mixed; {} bytes",
            countries.codes.len(),
            countries.areas.len(),
            g.level,
            g.size[0],
            g.size[1],
            g.mixed.len(),
            countries.bytes()
        ));
        Ok(countries)
    }

    // The code of a country or dependency division; None for any other or one outside the extent's row groups.
    pub fn code_of(&self, division_id: &[u8]) -> Option<[u8; 2]> {
        let id = GersId::parse(division_id)?.0;
        let i = self.codes.binary_search_by_key(&id, |c| c.0).ok()?;
        Some(self.codes[i].1)
    }

    // A code's place in `[disputes] prefer`; past every listed one when not listed.
    pub fn preference(&self, code: [u8; 2]) -> usize {
        place(&self.prefer, code)
    }

    pub fn code(&self, area: u16) -> [u8; 2] {
        self.areas[usize::from(area)].0
    }

    pub fn country(&self, p: Pos) -> Lookup {
        let g = &self.grid;
        let [cx, cy] = cell(g.level, p);
        let (x, y) = (cx.wrapping_sub(g.origin[0]), cy.wrapping_sub(g.origin[1]));
        if x >= g.size[0] || y >= g.size[1] {
            return Lookup::None;
        }
        let n = self.areas.len();
        match g.cells[(y * g.size[0] + x) as usize] as usize {
            0 => Lookup::None,
            v if v <= n => Lookup::One((v - 1) as u16),
            v => {
                let shift = 32 - GRID_SHIFT - u32::from(g.level);
                let corner = [cx << shift, cy << shift];
                let range = g.mixed[v - n - 1].clone();
                let inside = g.candidates[range.start as usize..range.end as usize]
                    .iter()
                    .filter(|c| {
                        let edges = &g.edges[c.edges.start as usize..c.edges.end as usize];
                        holds(edges, c.corner, corner, p)
                    });
                let rank = |a: u16| self.areas[usize::from(a)].1;
                let (count, best) = inside.fold((0, None::<u16>), |(n, best), c| {
                    let better = best.is_none_or(|b| rank(c.area) < rank(b));
                    (n + 1, if better { Some(c.area) } else { best })
                });
                match (count, best) {
                    (1, Some(a)) => Lookup::One(a),
                    (_, Some(a)) => Lookup::Disputed(a),
                    _ => Lookup::None,
                }
            }
        }
    }

    // Resident bytes: the code table, the areas and the grid with its mixed cells' edges.
    pub fn bytes(&self) -> u64 {
        let g = &self.grid;
        (size_of_val(self.codes.as_slice())
            + size_of_val(self.areas.as_slice())
            + size_of_val(g.cells.as_slice())
            + size_of_val(g.mixed.as_slice())
            + size_of_val(g.candidates.as_slice())
            + size_of_val(g.edges.as_slice())) as u64
    }
}

// The areas `found` with their codes, in order, from the geometry of the row groups holding them; one without a
// polygon is left out.
fn read_areas(budget: &Budget, files: &[OpenFile], found: &[Row]) -> Result<Vec<([u8; 2], Shape)>> {
    let mut groups: Vec<(usize, usize)> = found.iter().map(|r| (r.at.0, r.at.1)).collect();
    groups.sort_unstable();
    groups.dedup();
    let geometry = masks(files, &GEOMETRY);
    let mut read = budget.each(
        &groups,
        |&(f, rg)| fetched(&files[f], rg, &geometry[f]) * 2,
        |&(f, rg)| {
            let mut wanted: Vec<u32> = found
                .iter()
                .filter(|r| (r.at.0, r.at.1) == (f, rg))
                .map(|r| r.at.2)
                .collect();
            wanted.sort_unstable();
            shapes(&files[f], rg, geometry[f].clone(), &wanted)
        },
    )?;
    Ok(found
        .iter()
        .filter_map(|r| {
            let (f, rg, row) = r.at;
            let g = groups.binary_search(&(f, rg)).ok()?;
            let i = read[g].binary_search_by_key(&row, |s| s.0).ok()?;
            Some((r.code, std::mem::take(&mut read[g][i].1)))
        })
        .collect())
}

// Each area's rank where areas overlap, lowest first: earliest code in `prefer`, then the smaller, then the lower code.
fn ranks(codes: &[[u8; 2]], shapes: &[Shape], prefer: &[[u8; 2]]) -> Vec<u16> {
    let mut order: Vec<usize> = (0..codes.len()).collect();
    order.sort_by(|&a, &b| {
        place(prefer, codes[a])
            .cmp(&place(prefer, codes[b]))
            .then(shapes[a].m2.total_cmp(&shapes[b].m2))
            .then((codes[a], a).cmp(&(codes[b], b)))
    });
    let mut ranks = vec![0; codes.len()];
    for (rank, &a) in (0u16..).zip(&order) {
        ranks[a] = rank;
    }
    ranks
}

fn place(prefer: &[[u8; 2]], code: [u8; 2]) -> usize {
    prefer
        .iter()
        .position(|&p| p == code)
        .unwrap_or(prefer.len())
}

fn masks(files: &[OpenFile], paths: &[&str]) -> Vec<ProjectionMask> {
    files
        .iter()
        .map(|f| f.mask(paths.iter().copied()).0)
        .collect()
}

fn fetched(file: &OpenFile, rg: usize, mask: &ProjectionMask) -> u64 {
    file.chunks(rg, mask).iter().map(|r| r.end - r.start).sum()
}

fn batches(
    file: &OpenFile,
    rg: usize,
    mask: ProjectionMask,
) -> Result<impl Iterator<Item = Result<RecordBatch>>> {
    let name = file.file.location.name();
    let read = file.read(rg, mask, None)?;
    Ok(read.map(move |b| b.map_err(|e| IngestError::Source(format!("{name}: {e}")))))
}

// The country and dependency rows of row group `(f, rg)`.
fn rows(
    file: &OpenFile,
    (f, rg): (usize, usize),
    mask: ProjectionMask,
    bbox: Option<Bbox>,
) -> Result<Vec<Row>> {
    let mut out = Vec::new();
    let mut at = 0;
    for batch in batches(file, rg, mask)? {
        let batch = batch?;
        let column = |name: &str| batch.column_by_name(name);
        let territorial = column("is_territorial").and_then(|c| c.as_boolean_opt());
        let bounds = column("bbox")
            .and_then(|c| c.as_struct_opt())
            .and_then(|b| {
                let side = |name| b.column_by_name(name).cloned();
                Some([side("xmin")?, side("ymin")?, side("xmax")?, side("ymax")?])
            });
        if let (Some(subtype), Some(country), Some(id)) =
            (column("subtype"), column("country"), column("division_id"))
        {
            for i in 0..batch.num_rows() {
                if !matches!(text(subtype, i), Some(b"country" | b"dependency")) {
                    continue;
                }
                let code = text(country, i).and_then(|c| <[u8; 2]>::try_from(c).ok());
                let (Some(code), Some(id)) = (code, text(id, i).and_then(GersId::parse)) else {
                    continue;
                };
                let meets = || match (&bounds, bbox) {
                    (Some(sides), Some(b)) => {
                        let [x0, y0, x1, y1] = sides.each_ref().map(|s| float(s, i));
                        x0.is_none_or(|v| v <= b.max_lon)
                            && x1.is_none_or(|v| v >= b.min_lon)
                            && y0.is_none_or(|v| v <= b.max_lat)
                            && y1.is_none_or(|v| v >= b.min_lat)
                    }
                    _ => true,
                };
                let area = territorial.is_some_and(|t| t.is_valid(i) && t.value(i)) && meets();
                out.push(Row {
                    id: id.0,
                    code,
                    area,
                    at: (f, rg, at + i as u32),
                });
            }
        }
        at += batch.num_rows() as u32;
    }
    Ok(out)
}

fn float(a: &ArrayRef, i: usize) -> Option<f64> {
    if a.is_null(i) {
        return None;
    }
    a.as_primitive_opt::<Float64Type>()
        .map(|v| v.value(i))
        .or_else(|| {
            a.as_primitive_opt::<Float32Type>()
                .map(|v| f64::from(v.value(i)))
        })
}

// The shapes of rows `wanted` (ascending) of a row group, by row; a row without a polygon is left out.
fn shapes(
    file: &OpenFile,
    rg: usize,
    mask: ProjectionMask,
    wanted: &[u32],
) -> Result<Vec<(u32, Shape)>> {
    let (mut wkb, mut rings, mut polygons) = (Wkb::default(), Vec::new(), Vec::new());
    let mut out = Vec::new();
    let mut wanted = wanted.iter().copied().peekable();
    let mut at = 0;
    for batch in batches(file, rg, mask)? {
        let batch = batch?;
        let end = at + batch.num_rows() as u32;
        let geometry = batch
            .column_by_name("geometry")
            .and_then(|c| c.as_binary_view_opt());
        while let Some(row) = wanted.next_if(|&r| r < end) {
            let i = (row - at) as usize;
            let Some(g) = geometry.filter(|g| g.is_valid(i)) else {
                continue;
            };
            if wkb.decode(g.value(i)) == Some(GeomKind::Polygon)
                && map::clean(&mut wkb, &mut rings, &mut polygons)
            {
                out.push((row, Shape::of(&wkb.xy, &rings, &polygons)));
            }
        }
        at = end;
    }
    Ok(out)
}

impl Shape {
    fn of(xy: &[Pos], rings: &[Ring], polygons: &[Polygon]) -> Shape {
        let mut shape = Shape::default();
        for polygon in polygons {
            let rings = &rings[polygon.rings.clone()];
            shape.m2 += map::polygon_area(xy, rings, polygon);
            for r in rings {
                shape
                    .xy
                    .extend_from_slice(&xy[r.start as usize..r.end as usize]);
                shape.ends.push(shape.xy.len() as u32);
            }
        }
        shape
    }

    fn edges(&self) -> impl Iterator<Item = [Pos; 2]> + '_ {
        self.ends
            .iter()
            .scan(0, |start, &end| {
                let ring = &self.xy[*start as usize..end as usize];
                *start = end;
                Some(ring)
            })
            .flat_map(|ring| {
                ring.iter()
                    .zip(ring.iter().cycle().skip(1))
                    .map(|(&a, &b)| [a, b])
            })
    }
}

fn cell(level: u8, p: Pos) -> [u32; 2] {
    let n = Node::at(level, p.into());
    [n.x, n.y]
}

impl Grid {
    // Over the extent (the world without one) at the finest level whose cells fit; areas in index order.
    fn build(bbox: Option<Bbox>, shapes: &[Shape]) -> Grid {
        let (lo, hi) = match bbox {
            Some(b) => (
                project_pos(b.min_lon, b.max_lat),
                project_pos(b.max_lon, b.min_lat),
            ),
            None => ([0, 0], [GRID_STEPS, GRID_STEPS - 1]),
        };
        let fits = |z: u8| {
            let (a, b) = (cell(z, lo), cell(z, hi));
            u64::from(b[0] - a[0] + 1) * u64::from(b[1] - a[1] + 1) <= MAX_CELLS
        };
        let level = (0..=MAX_LEVEL).rev().find(|&z| fits(z)).unwrap_or(0);
        let (origin, last) = (cell(level, lo), cell(level, hi));
        let size = [last[0] - origin[0] + 1, last[1] - origin[1] + 1];
        let index = |[x, y]: [u32; 2]| {
            let inside = (origin[0]..=last[0]).contains(&x) && (origin[1]..=last[1]).contains(&y);
            inside.then(|| (y - origin[1]) * size[0] + (x - origin[0]))
        };
        let shift = 32 - GRID_SHIFT - u32::from(level);
        let mut whole: Vec<(u32, u16)> = Vec::new();
        let mut hits: Vec<(u32, u16, bool, [Pos; 2])> = Vec::new();
        let (mut scratch, mut nodes, mut cells) =
            (InteriorScratch::default(), Vec::new(), Vec::new());
        for (a, shape) in (0u16..).zip(shapes) {
            nodes.clear();
            interior_nodes(&shape.xy, &shape.ends, level, &mut scratch, &mut nodes);
            for n in &nodes {
                let d = u32::from(level - n.z);
                let span = |v: u32, axis: usize| {
                    (v << d).max(origin[axis])..=(((v + 1) << d) - 1).min(last[axis])
                };
                for y in span(n.y, 1) {
                    whole.extend(span(n.x, 0).filter_map(|x| Some((index([x, y])?, a))));
                }
            }
            let first = hits.len();
            for [p, q] in shape.edges() {
                let (a0, a1) = (
                    cell(level, [p[0].min(q[0]), p[1].min(q[1])]),
                    cell(level, [p[0].max(q[0]), p[1].max(q[1])]),
                );
                if a1[0] < origin[0] || a0[0] > last[0] || a1[1] < origin[1] || a0[1] > last[1] {
                    continue;
                }
                walk(p, q, level, &mut cells);
                hits.extend(
                    cells
                        .iter()
                        .filter_map(|&c| Some((index(c)?, a, false, [p, q]))),
                );
            }
            let own = &mut hits[first..];
            own.sort_by_key(|h| h.0);
            corners(shape, shift, size[0], origin, own);
        }
        whole.sort_unstable();
        hits.sort_by_key(|h| (h.0, h.1));

        let n = shapes.len() as u32;
        let mut grid = Grid {
            level,
            origin,
            size,
            cells: vec![0; size[0] as usize * size[1] as usize],
            ..Grid::default()
        };
        let (mut w, mut h) = (0, 0);
        while let Some(at) = [whole.get(w).map(|x| x.0), hits.get(h).map(|x| x.0)]
            .into_iter()
            .flatten()
            .min()
        {
            let w_end = w + whole[w..].iter().take_while(|x| x.0 == at).count();
            let h_end = h + hits[h..].iter().take_while(|x| x.0 == at).count();
            grid.cells[at as usize] = if h == h_end && w_end - w == 1 {
                u32::from(whole[w].1) + 1
            } else {
                let start = grid.candidates.len();
                for &(_, area) in &whole[w..w_end] {
                    let at = grid.edges.len() as u32;
                    grid.candidates.push(Candidate {
                        area,
                        corner: true,
                        edges: at..at,
                    });
                }
                for run in hits[h..h_end].chunk_by(|x, y| x.1 == y.1) {
                    let from = grid.edges.len() as u32;
                    grid.edges.extend(run.iter().map(|x| x.3));
                    grid.candidates.push(Candidate {
                        area: run[0].1,
                        corner: run[0].2,
                        edges: from..grid.edges.len() as u32,
                    });
                }
                grid.candidates[start..].sort_by_key(|c| c.area);
                grid.mixed.push(start as u32..grid.candidates.len() as u32);
                n + grid.mixed.len() as u32
            };
            (w, h) = (w_end, h_end);
        }
        grid
    }
}

// Whether each boundary cell's corner (its least x and y) is inside the shape, by the crossings of its row line right
// of it: `holds_point`'s rule. `hits` are the shape's, by cell.
fn corners(
    shape: &Shape,
    shift: u32,
    width: u32,
    origin: [u32; 2],
    hits: &mut [(u32, u16, bool, [Pos; 2])],
) {
    let mut rows: Vec<u32> = hits.iter().map(|h| h.0 / width + origin[1]).collect();
    rows.dedup();
    let mut keys: Vec<(u32, i64)> = Vec::new();
    for [a, b] in shape.edges() {
        let (lo, hi) = if a[1] <= b[1] { (a, b) } else { (b, a) };
        let up = |y: u32| (i64::from(y) + (1 << shift) - 1) >> shift;
        let (from, to) = (up(lo[1]), up(hi[1]));
        let first = rows.partition_point(|&r| i64::from(r) < from);
        let last = rows.partition_point(|&r| i64::from(r) < to);
        let (lx, ly) = (i64::from(lo[0]), i64::from(lo[1]));
        let (dx, dy) = (i64::from(hi[0]) - lx, i64::from(hi[1]) - ly);
        for (k, &r) in (first..last).zip(&rows[first..last]) {
            let num = ((i64::from(r) << shift) - ly) * dx;
            let key = 2 * (lx + num.div_euclid(dy)) + i64::from(num.rem_euclid(dy) != 0);
            keys.push((k as u32, key));
        }
    }
    keys.sort_unstable();
    for run in hits.chunk_by_mut(|x, y| x.0 == y.0) {
        let (x, y) = (run[0].0 % width + origin[0], run[0].0 / width + origin[1]);
        let k = rows.partition_point(|&r| r < y) as u32;
        let corner = 2 * (i64::from(x) << shift);
        let row = keys.partition_point(|e| e.0 < k)..keys.partition_point(|e| e.0 <= k);
        let right = keys[row.clone()].len() - keys[row].partition_point(|e| e.1 <= corner);
        run.iter_mut().for_each(|h| h.2 = right % 2 == 1);
    }
}

// Whether p, in the cell whose corner is `c`, is inside: the corner's side, flipped by each edge crossed going down the
// cell's left side to p's row, then along it to p; exact, as `holds_point` with p nudged right, then far less down.
fn holds(edges: &[[Pos; 2]], corner: bool, c: Pos, p: Pos) -> bool {
    let (cx, cy, px, py) = (
        i64::from(c[0]),
        i64::from(c[1]),
        i64::from(p[0]),
        i64::from(p[1]),
    );
    let mut inside = corner;
    for &[a, b] in edges {
        let (l, r) = if a[0] <= b[0] { (a, b) } else { (b, a) };
        let (lx, ly, rx, ry) = (
            i64::from(l[0]),
            i64::from(l[1]),
            i64::from(r[0]),
            i64::from(r[1]),
        );
        if lx <= cx && cx < rx {
            let side = |t: i64| ((ly - t) * (rx - lx) + (cx - lx) * (ry - ly)).signum();
            let rising = ry > ly;
            let below_corner = side(cy) > 0 || (side(cy) == 0 && rising);
            let above_p = side(py) < 0 || (side(py) == 0 && !rising);
            inside ^= below_corner && above_p;
        }
        let (t, u) = if a[1] <= b[1] { (a, b) } else { (b, a) };
        let (tx, ty, ux, uy) = (
            i64::from(t[0]),
            i64::from(t[1]),
            i64::from(u[0]),
            i64::from(u[1]),
        );
        if ty <= py && py < uy {
            let side = |s: i64| ((tx - s) * (uy - ty) + (py - ty) * (ux - tx)).signum();
            inside ^= side(cx) > 0 && side(px) <= 0;
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use kiln_geom::holds_point;

    use super::*;

    // `country` must give exactly `holds_point`'s one answer per point, also on edges, vertices and cell boundaries.
    #[test]
    fn grid_lookup_matches_holds_point_on_edges_vertices_and_cell_lines() {
        const C: i64 = 1 << (32 - GRID_SHIFT - MAX_LEVEL as u32);
        let bbox = Bbox {
            min_lon: 12.0,
            min_lat: 41.5,
            max_lon: 12.5,
            max_lat: 42.0,
        };
        let lo = project_pos(bbox.min_lon, bbox.max_lat);
        let o = [0, 1].map(|i| (i64::from(lo[i]) / C + 2) * C);
        let shapes: [&[&[[i64; 2]]]; 3] = [
            &[
                &[[0, 0], [4 * C, 0], [4 * C, 4 * C], [0, 4 * C]],
                &[[2 * C, C], [C, 2 * C], [2 * C, 3 * C], [3 * C, 2 * C]],
                &[
                    [3 * C - 100, 3 * C - 100],
                    [3 * C - 100, 3 * C + 100],
                    [3 * C + 100, 3 * C + 100],
                    [3 * C + 100, 3 * C - 100],
                ],
            ],
            &[
                &[
                    [1000, 700],
                    [5 * C + 333, 1500],
                    [6 * C - 7, 4 * C],
                    [3 * C, 5 * C + 999],
                    [500, 3 * C + 1],
                ],
                &[
                    [2 * C, 2 * C],
                    [2 * C, 3 * C + 77],
                    [4 * C - 9, 3 * C + 77],
                    [4 * C - 9, 2 * C],
                ],
            ],
            &[
                &[[8 * C, C], [10 * C, C], [10 * C, 3 * C], [8 * C, 3 * C]],
                &[
                    [9 * C, 2 * C - 50],
                    [8 * C + 300, 2 * C + 400],
                    [9 * C, 2 * C + 800],
                ],
                &[[11 * C + 5, C], [13 * C, 3 * C - 3], [12 * C, 4 * C]],
            ],
        ];
        let at = |[x, y]: [i64; 2]| -> Pos { [(o[0] + x) as u32, (o[1] + y) as u32] };
        for rings in shapes {
            let mut shape = Shape::default();
            for ring in rings {
                shape.xy.extend(ring.iter().map(|&p| at(p)));
                shape.ends.push(shape.xy.len() as u32);
            }
            let grid = Grid::build(Some(bbox), std::slice::from_ref(&shape));
            assert_eq!(grid.level, MAX_LEVEL);
            let countries = Countries {
                codes: Vec::new(),
                areas: vec![(*b"XX", 0)],
                grid,
                prefer: Vec::new(),
            };

            let mut points: Vec<[i64; 2]> = Vec::new();
            let near = |p: [i64; 2], out: &mut Vec<[i64; 2]>| {
                for dy in -1..=1 {
                    out.extend((-1..=1).map(|dx| [p[0] + dx, p[1] + dy]));
                }
            };
            for ring in rings {
                for (k, &a) in ring.iter().enumerate() {
                    let b = ring[(k + 1) % ring.len()];
                    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                    let g = gcd(dx.abs(), dy.abs());
                    for t in (0..g).step_by((g / 16).max(1) as usize) {
                        points.push([a[0] + t * dx / g, a[1] + t * dy / g]);
                    }
                    near(a, &mut points);
                }
            }
            let rel: Vec<[i64; 2]> = rings.iter().flat_map(|r| r.iter().copied()).collect();
            let lo = [0, 1].map(|i| rel.iter().map(|p| p[i]).min().unwrap() / C * C - C);
            let hi = [0, 1].map(|i| rel.iter().map(|p| p[i]).max().unwrap() / C * C + 2 * C);
            let lines = |axis: usize| (lo[axis]..=hi[axis]).step_by(C as usize);
            let along = |axis: usize| (lo[axis]..=hi[axis]).step_by((C / 7) as usize);
            for x in lines(0) {
                for y in lines(1).chain(along(1)) {
                    near([x, y], &mut points);
                }
            }
            for y in lines(1) {
                for x in along(0) {
                    near([x, y], &mut points);
                }
            }

            for p in points.into_iter().map(at) {
                let found = match countries.country(p) {
                    Lookup::None => false,
                    Lookup::One(0) => true,
                    other => panic!("{other:?} at {p:?}"),
                };
                assert_eq!(found, holds_point(&shape.xy, &shape.ends, p), "at {p:?}");
            }
        }
    }

    fn gcd(a: i64, b: i64) -> i64 {
        if b == 0 { a } else { gcd(b, a % b) }
    }
}
