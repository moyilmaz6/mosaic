use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

use kiln_core::report::{Counters, Run};
use kiln_core::{
    BASE_LEVEL, ClassCode, DatasetId, FeatureRef, Frame, GRID_SHIFT, GeomKind, GersId, GridXY,
    KeepZoom, Node, WorldXY,
};
use kiln_settings::{AttrKind, SettingsError};
use kiln_store::{
    Batch, CellEntry, CellKey, CellRange, InteriorIn, PartRole, PartRow, PieceIn, Store,
    StoreWriter, Value,
};
use rayon::prelude::*;

use crate::runs::{Record, RunReader, RunWriter, Sorter, io_error, next_if, take};
use crate::{IngestCtx, Result};

const ORIGIN: Frame = Frame { x: 0, y: 0 };
// Thinning cells finer than one grid step hold at most one grid point, as at this level.
const FINEST_THINNING_LEVEL: i32 = 28;

// Part keeps from the limits table, then read levels 0..P with their interiors, through StoreWriter::levels.
pub(crate) fn run(ctx: &IngestCtx, run: &mut Run) -> Result<()> {
    let dir = ctx.work_dir.join("derive");
    std::fs::create_dir_all(&dir).map_err(io_error(&dir))?;
    let mut writer = StoreWriter::levels(
        &ctx.opts.store,
        ctx.settings.store.low_levels,
        ctx.settings.limits.clone(),
    )?;
    {
        let store = Store::open(&ctx.opts.store)?;
        let derive = Derive::new(ctx, &store)?;
        derive.part_keeps(&mut writer);
        let thin = derive.thin(&mut writer, &dir, (ctx.memory_mb << 20) / 4)?;
        derive.levels(&dir, &thin)?;
        run.add_counters(&derive.write(&mut writer, &dir)?);
    }
    writer.finish(run)?;
    std::fs::remove_dir_all(&dir).map_err(io_error(&dir))
}

// What derive needs of one stored dataset; `Derive::sets` is indexed by the dataset code.
struct Dataset {
    id: DatasetId,
    code: u8,
    // Per class code.
    earliest: Vec<u8>,
    // Per class code: the subtype's rank among the dataset's subtypes, the thinning group.
    subtype: Vec<u32>,
    // Points: the attributes ranked by, descending.
    rank: Vec<String>,
}

struct Derive<'s> {
    store: &'s Store,
    sets: Vec<Dataset>,
    low: u8,
    size_floor_px: f64,
    quota: usize,
    ceiling: u8,
    // A zoom's thinning cell is a node of level zoom + grid_shift.
    grid_shift: i32,
}

impl<'s> Derive<'s> {
    fn new(ctx: &IngestCtx, store: &'s Store) -> Result<Derive<'s>> {
        let limits = &ctx.settings.limits;
        let low = ctx.settings.store.low_levels;
        let invalid = |message: String| SettingsError::Invalid {
            origin: ctx.opts.settings.as_ref().map_or_else(
                || "<embedded default>".to_owned(),
                |p| p.display().to_string(),
            ),
            message,
        };
        if low >= BASE_LEVEL {
            return Err(invalid(format!(
                "store.low_levels = {low} must be below the base level {BASE_LEVEL}"
            ))
            .into());
        }
        let grid = limits.point_grid_px.log2();
        if grid.fract() != 0.0 || grid.abs() > 32.0 {
            return Err(invalid(format!(
                "limits.point_grid_px = {} must be a power of two",
                limits.point_grid_px
            ))
            .into());
        }
        let mut sets = Vec::new();
        for (&id, d) in &store.manifest().datasets {
            let rank = match id.kind {
                GeomKind::Point => limits.point_rank.get(&id).cloned().unwrap_or_default(),
                _ => Vec::new(),
            };
            for path in &rank {
                let numeric = d.attributes.iter().any(|a| {
                    a.path == *path
                        && matches!(a.kind, AttrKind::Int | AttrKind::Float | AttrKind::Bool)
                });
                if !numeric {
                    return Err(invalid(format!(
                        "limits.point_rank.{id}: {path} is not a numeric attribute of {id}"
                    ))
                    .into());
                }
            }
            let mut subtype = Vec::with_capacity(d.classes.len());
            for (i, key) in d.classes.iter().enumerate() {
                let same = i > 0 && d.classes[i - 1].subtype == key.subtype;
                subtype.push(subtype.last().map_or(0, |&s| s + u32::from(!same)));
            }
            sets.push(Dataset {
                id,
                code: d.index,
                earliest: d
                    .classes
                    .iter()
                    .map(|k| limits.earliest_zoom_for(id, k))
                    .collect(),
                subtype,
                rank,
            });
        }
        sets.sort_by_key(|d| d.code);
        Ok(Derive {
            store,
            sets,
            low,
            size_floor_px: limits.size_floor_px,
            quota: limits.point_quota as usize,
            ceiling: limits.thinning_ceiling,
            grid_shift: 8 - grid as i32,
        })
    }

    fn size_keep(&self, part: PartRow) -> KeepZoom {
        match part.role {
            PartRole::Line => KeepZoom::from_length(part.size, self.size_floor_px),
            _ => KeepZoom::from_area(part.size, self.size_floor_px),
        }
    }

    // Rings and strokes; point keeps come from `thin`.
    fn part_keeps(&self, writer: &mut StoreWriter) {
        for d in self.sets.iter().filter(|d| d.id.kind != GeomKind::Point) {
            for f in (0..self.store.manifest().datasets[&d.id].features).map(FeatureRef) {
                let view = self.store.feature(d.id, f);
                for part in 0..view.part_count() {
                    writer.part_keep(d.id, f, part, self.size_keep(view.part(part)));
                }
            }
        }
    }

    // Datasets with a class that can show at some level.
    fn reaching(&self) -> Vec<&Dataset> {
        let low = self.low;
        let reach = |d: &&Dataset| d.earliest.iter().any(|&e| e <= low);
        self.sets.iter().filter(reach).collect()
    }

    // Point keeps by top-K per (dataset, subtype) per thinning cell, written as part keeps; returns the
    // sorted run of the keeps at or below P.
    fn thin(&self, writer: &mut StoreWriter, dir: &Path, budget: u64) -> Result<PathBuf> {
        let points: Vec<&Dataset> = self
            .sets
            .iter()
            .filter(|d| d.id.kind == GeomKind::Point)
            .collect();
        let mut thinning = Thinning::new(self, writer, Sorter::new(dir, budget));
        let (mut batch, mut found) = (Batch::default(), Vec::new());
        each_cell(
            self.store,
            &points,
            BASE_LEVEL,
            BASE_LEVEL,
            0..cell_count(BASE_LEVEL),
            |h, i, _| {
                let d = points[i];
                batch.clear();
                self.store
                    .read(&cell_range(BASE_LEVEL, h, d.id), ORIGIN, &mut batch);
                found.clear();
                for p in &batch.pieces {
                    let view = self.store.feature(d.id, p.feature);
                    let rank = d.rank.iter().map(|path| match view.attr(path) {
                        Some(Value::Int(v)) => v as f64,
                        Some(Value::Float(v)) => v,
                        Some(Value::Bool(v)) => f64::from(u8::from(v)),
                        _ => f64::NEG_INFINITY,
                    });
                    let at = world(batch.xy[p.xy.start as usize]);
                    found.push((
                        thinning.cell(at),
                        Candidate {
                            rank: rank.collect(),
                            id: view.id(),
                            part: p.part,
                            group: (u32::from(d.code) << 16) | d.subtype[usize::from(p.class.0)],
                            ds: d.code,
                            feature: p.feature.0,
                            h13: h,
                        },
                    ));
                }
                found.sort_by_key(|f| f.0);
                found
                    .drain(..)
                    .try_for_each(|(cell, c)| thinning.push(cell, c))
            },
        )?;
        let path = dir.join("thin.run");
        thinning.finish(&path)?;
        Ok(path)
    }

    // Builds levels P..0 bottom-up over the base in Hilbert order; one run file of level cells per level.
    fn levels(&self, dir: &Path, thin: &Path) -> Result<()> {
        let sets = self.reaching();
        let shift = 2 * u32::from(BASE_LEVEL - self.low);
        let mut tops: Vec<u64> = Vec::new();
        each_cell(
            self.store,
            &sets,
            BASE_LEVEL,
            BASE_LEVEL,
            0..cell_count(BASE_LEVEL),
            |h, _, _| {
                if tops.last() != Some(&(h >> shift)) {
                    tops.push(h >> shift);
                }
                Ok(())
            },
        )?;
        let mut keeps = RunReader::<ThinRec>::open(thin)?.peekable();
        let mut pyramid = Pyramid::create(self, dir)?;
        let (mut cells, mut points) = (Vec::new(), Vec::new());
        for top in tops {
            while next_if(&mut keeps, |r| r.h >> shift < top)?.is_some() {}
            points.clear();
            while let Some(r) = next_if(&mut keeps, |r| r.h >> shift == top)? {
                points.push(r);
            }
            cells.clear();
            let span = top << shift..(top + 1) << shift;
            each_cell(
                self.store,
                &sets,
                BASE_LEVEL,
                BASE_LEVEL,
                span,
                |h, i, _| {
                    cells.push((h, sets[i]));
                    Ok(())
                },
            )?;
            let strands: Vec<Strand> = cells
                .par_iter()
                .map_init(Batch::default, |batch, &(h, d)| {
                    self.base_strands(h, d, &points, batch)
                })
                .flatten()
                .collect();
            let node = Node::from_hilbert(self.low, top);
            pyramid.emit(self.low, top, self.stitch(node, strands))?;
        }
        pyramid.finish()
    }

    // The present pieces of one base cell, filtered at level P; `points` holds the cell's point keeps <= P.
    fn base_strands(
        &self,
        h: u64,
        d: &Dataset,
        points: &[ThinRec],
        batch: &mut Batch,
    ) -> Vec<Strand> {
        batch.clear();
        self.store
            .read(&cell_range(BASE_LEVEL, h, d.id), ORIGIN, batch);
        let batch = &*batch;
        batch
            .pieces
            .iter()
            .filter_map(|p| {
                let keep = match d.id.kind {
                    GeomKind::Point => points
                        .binary_search_by_key(&(h, d.code, p.feature.0, p.part), |r| {
                            (r.h, r.ds, r.feature, r.part)
                        })
                        .ok()
                        .map(|i| KeepZoom(points[i].keep))?,
                    _ => self.size_keep(self.store.feature(d.id, p.feature).part(p.part)),
                };
                let r = p.xy.start as usize..p.xy.end as usize;
                let xy: Vec<WorldXY> = batch.xy[r.clone()].iter().map(|&v| world(v)).collect();
                let (left, right) = (usize::from(p.left), usize::from(p.right));
                let mut s = Strand {
                    ds: d.code,
                    class: p.class.0,
                    feature: p.feature.0,
                    part: p.part,
                    offset: p.offset,
                    keep,
                    earliest: d.earliest[usize::from(p.class.0)],
                    filled: xy.len() > left + right,
                    before: left.checked_sub(1).map(|i| xy[i]),
                    after: (right > 0).then(|| xy[xy.len() - right]),
                    left: p.left,
                    right: p.right,
                    vkeep: batch.keep[r.clone()].to_vec(),
                    index: batch.index.get(r).map(<[u32]>::to_vec).unwrap_or_default(),
                    xy,
                };
                s.present(self.low).then(|| {
                    self.filter(&mut s, self.low);
                    s
                })
            })
            .collect()
    }

    // The level cell `c` from the strands of the cells under it: present parts only, runs of a part in c
    // joined, vertices filtered at level c.z; sorted as a cell stores its pieces.
    fn stitch(&self, c: Node, mut subs: Vec<Strand>) -> Vec<Strand> {
        subs.retain(|s| s.present(c.z));
        subs.sort_unstable_by_key(|s| (s.owner(), s.filled, s.offset));
        let mut out = Vec::with_capacity(subs.len());
        let mut subs = subs.into_iter().peekable();
        let mut group = Vec::new();
        while let Some(first) = subs.next() {
            let owner = first.owner();
            group.push(first);
            while let Some(s) = subs.next_if(|s| s.owner() == owner) {
                group.push(s);
            }
            join(c, &mut group, &mut out);
        }
        for s in &mut out {
            self.filter(s, c.z);
        }
        out.sort_unstable_by_key(|s| (s.ds, s.class, s.feature, s.part, s.offset));
        out
    }

    // Keeps the vertices present at level `l`, and range boundaries; a point is its part.
    fn filter(&self, s: &mut Strand, l: u8) {
        let d = &self.sets[usize::from(s.ds)];
        if d.id.kind == GeomKind::Point {
            return;
        }
        let t = KeepZoom::threshold(l, 1.0);
        let inside = usize::from(s.left)..s.xy.len() - usize::from(s.right);
        let (mut w, mut left, mut right) = (0, 0, 0);
        for i in 0..s.xy.len() {
            let kept = s.vkeep[i].present(t)
                || s.index
                    .get(i)
                    .is_some_and(|&v| self.boundary(d.id, s.feature, v));
            if kept {
                left += u16::from(i < inside.start);
                right += u16::from(i >= inside.end);
                s.xy[w] = s.xy[i];
                s.vkeep[w] = s.vkeep[i];
                if let Some(&v) = s.index.get(i) {
                    s.index[w] = v;
                }
                w += 1;
            }
        }
        s.xy.truncate(w);
        s.vkeep.truncate(w);
        s.index.truncate(w);
        (s.left, s.right) = (left, right);
    }

    // Whether stroke-vertex `v` starts a range of the feature.
    fn boundary(&self, ds: DatasetId, f: u64, v: u32) -> bool {
        let view = self.store.feature(ds, FeatureRef(f));
        let (mut lo, mut hi) = (0, view.range_count());
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match view.range(mid).start.cmp(&v) {
                Ordering::Less => lo = mid + 1,
                Ordering::Equal => return true,
                Ordering::Greater => hi = mid,
            }
        }
        false
    }

    // Writes read levels 0..P in store order: per read level r, the interior cells of levels below r,
    // then level r's cells with their pieces and interiors.
    fn write(&self, writer: &mut StoreWriter, dir: &Path) -> Result<Counters> {
        let sets = self.reaching();
        let mut scratch = Scratch::default();
        let mut counters = Counters::new();
        for r in 0..=self.low {
            for l in 0..=r {
                let mut keys = Vec::new();
                each_cell(
                    self.store,
                    &sets,
                    BASE_LEVEL,
                    l,
                    0..cell_count(l),
                    |h, i, e| {
                        if e.interiors > 0 {
                            keys.push((h, i));
                        }
                        Ok(())
                    },
                )?;
                let mut keys = keys.into_iter().peekable();
                let pieces = (l == r)
                    .then(|| RunReader::<LevelCell>::open(&level_path(dir, r)))
                    .transpose()?;
                let mut cells = pieces.into_iter().flatten();
                let mut cell = cells.next().transpose()?;
                loop {
                    let h = match (&cell, keys.peek()) {
                        (None, None) => break,
                        (Some(c), None) => c.h,
                        (None, Some(k)) => k.0,
                        (Some(c), Some(k)) => c.h.min(k.0),
                    };
                    let strands = match cell.take_if(|c| c.h == h) {
                        Some(c) => {
                            cell = cells.next().transpose()?;
                            c.strands
                        }
                        None => Vec::new(),
                    };
                    let mut here = Vec::new();
                    while let Some((_, i)) = keys.next_if(|k| k.0 == h) {
                        here.push(i);
                    }
                    let mut rest = strands.as_slice();
                    for (i, d) in sets.iter().enumerate() {
                        let (mine, tail) = rest.split_at(rest.partition_point(|s| s.ds == d.code));
                        rest = tail;
                        scratch.clear();
                        if here.contains(&i) {
                            self.interiors(l, h, d, r, &mut scratch);
                        }
                        let node = Node::from_hilbert(l, h);
                        scratch.write(
                            writer,
                            CellKey {
                                read_level: r,
                                node,
                                ds: d.id,
                            },
                            mine,
                        );
                        for (name, n) in [
                            ("levels.pieces", scratch.pieces.len()),
                            ("levels.vertices", scratch.xy.len()),
                            ("levels.interiors", scratch.interiors.len()),
                        ] {
                            *counters.entry(name).or_default() += n as u64;
                        }
                    }
                }
            }
        }
        Ok(counters)
    }

    // The base interior records of cell (l, h) whose polygon is present at level r.
    fn interiors(&self, l: u8, h: u64, d: &Dataset, r: u8, scratch: &mut Scratch) {
        self.store
            .read(&cell_range(l, h, d.id), ORIGIN, &mut scratch.batch);
        let t = KeepZoom::threshold(r, 1.0);
        let present = |f: FeatureRef, part: u32| {
            let view = self.store.feature(d.id, f);
            d.earliest[usize::from(view.class().0)] <= r
                && self.size_keep(view.part(part)).present(t)
        };
        scratch.interiors.extend(
            scratch
                .batch
                .interiors
                .iter()
                .filter(|i| present(i.feature, i.part))
                .map(|i| InteriorIn {
                    feature: i.feature,
                    part: i.part,
                }),
        );
    }
}

// Groups of one part's strands in cell `c`, sorted by (filled, offset), into the part's runs in c.
fn join(c: Node, group: &mut Vec<Strand>, out: &mut Vec<Strand>) {
    let inside = |p: Option<WorldXY>| p.is_some_and(|p| holds(c, p));
    let filled = group.split_off(group.partition_point(|s| !s.filled));
    // A segment crossing c with neither end in it is a piece of its own; its copies share one offset.
    let mut last = None;
    for s in group.drain(..) {
        if !inside(s.before) && !inside(s.after) && last != Some(s.offset) {
            last = Some(s.offset);
            out.push(s);
        }
    }
    // In offset order a run's next strand in c, if its next vertex is in c, is the following one.
    let heads: Vec<bool> = filled.iter().map(|s| !inside(s.before)).collect();
    let mut slots: Vec<Option<Strand>> = filled.into_iter().map(Some).collect();
    for i in 0..slots.len() {
        if !heads[i] {
            continue;
        }
        let Some(mut run) = slots[i].take() else {
            continue;
        };
        let mut j = i;
        while inside(run.after) {
            j = (j + 1) % slots.len();
            let Some(next) = slots[j].take() else { break };
            run.append(next);
        }
        out.push(run);
    }
    // Without a head, the part is a ring wholly in c, started at its smallest offset.
    let ring = slots.into_iter().flatten().reduce(|mut a, b| {
        a.append(b);
        a
    });
    if let Some(mut ring) = ring {
        ring.close();
        out.push(ring);
    }
}

// A run of one part in one cell: [left staircase][inside][right staircase] after filtering, with the
// unfiltered vertices around the inside that decide how runs join at a coarser cell.
#[derive(Clone, Debug, PartialEq)]
struct Strand {
    ds: u8,
    class: u16,
    feature: u64,
    part: u32,
    offset: u32,
    keep: KeepZoom,
    earliest: u8,
    // Had inside vertices before filtering.
    filled: bool,
    before: Option<WorldXY>,
    after: Option<WorldXY>,
    left: u16,
    right: u16,
    xy: Vec<WorldXY>,
    vkeep: Vec<KeepZoom>,
    // Line datasets only.
    index: Vec<u32>,
}

impl Strand {
    fn owner(&self) -> (u8, u64, u32) {
        (self.ds, self.feature, self.part)
    }

    fn present(&self, l: u8) -> bool {
        self.earliest <= l && self.keep.present(KeepZoom::threshold(l, 1.0))
    }

    fn append(&mut self, next: Strand) {
        let end = self.xy.len() - usize::from(self.right);
        self.xy.truncate(end);
        self.vkeep.truncate(end);
        self.index.truncate(end);
        let from = usize::from(next.left);
        self.xy.extend_from_slice(&next.xy[from..]);
        self.vkeep.extend_from_slice(&next.vkeep[from..]);
        self.index.extend(next.index.iter().skip(from));
        self.right = next.right;
        self.after = next.after;
        self.filled |= next.filled;
    }

    // A whole ring keeps no staircases.
    fn close(&mut self) {
        let inside = usize::from(self.left)..self.xy.len() - usize::from(self.right);
        keep_range(&mut self.xy, inside.clone());
        keep_range(&mut self.vkeep, inside.clone());
        keep_range(&mut self.index, inside);
        (self.left, self.right) = (0, 0);
        (self.before, self.after) = (None, None);
    }

    fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.ds);
        out.extend_from_slice(&self.class.to_le_bytes());
        out.extend_from_slice(&self.feature.to_le_bytes());
        out.extend_from_slice(&self.part.to_le_bytes());
        out.extend_from_slice(&self.offset.to_le_bytes());
        out.extend_from_slice(&self.keep.0.to_le_bytes());
        out.push(self.earliest);
        out.push(u8::from(self.filled));
        for p in [self.before, self.after] {
            out.push(u8::from(p.is_some()));
            put_xy(out, p.unwrap_or_default());
        }
        out.extend_from_slice(&self.left.to_le_bytes());
        out.extend_from_slice(&self.right.to_le_bytes());
        out.extend_from_slice(&(self.xy.len() as u32).to_le_bytes());
        for &p in &self.xy {
            put_xy(out, p);
        }
        for k in &self.vkeep {
            out.extend_from_slice(&k.0.to_le_bytes());
        }
        out.extend_from_slice(&(self.index.len() as u32).to_le_bytes());
        for v in &self.index {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }

    fn decode(input: &mut &[u8]) -> std::io::Result<Strand> {
        let ds = take::<1>(input)?[0];
        let class = u16::from_le_bytes(take(input)?);
        let feature = u64::from_le_bytes(take(input)?);
        let part = u32::from_le_bytes(take(input)?);
        let offset = u32::from_le_bytes(take(input)?);
        let keep = KeepZoom(i16::from_le_bytes(take(input)?));
        let earliest = take::<1>(input)?[0];
        let filled = take::<1>(input)?[0] != 0;
        let mut around = [None, None];
        for p in &mut around {
            let some = take::<1>(input)?[0] != 0;
            let xy = get_xy(input)?;
            *p = some.then_some(xy);
        }
        let left = u16::from_le_bytes(take(input)?);
        let right = u16::from_le_bytes(take(input)?);
        let n = u32::from_le_bytes(take(input)?) as usize;
        let xy = (0..n)
            .map(|_| get_xy(input))
            .collect::<std::io::Result<_>>()?;
        let vkeep = (0..n)
            .map(|_| Ok(KeepZoom(i16::from_le_bytes(take(input)?))))
            .collect::<std::io::Result<_>>()?;
        let m = u32::from_le_bytes(take(input)?) as usize;
        let index = (0..m)
            .map(|_| Ok(u32::from_le_bytes(take(input)?)))
            .collect::<std::io::Result<_>>()?;
        Ok(Strand {
            ds,
            class,
            feature,
            part,
            offset,
            keep,
            earliest,
            filled,
            before: around[0],
            after: around[1],
            left,
            right,
            xy,
            vkeep,
            index,
        })
    }
}

fn keep_range<T>(v: &mut Vec<T>, r: Range<usize>) {
    if !v.is_empty() {
        v.truncate(r.end);
        v.drain(..r.start);
    }
}

fn put_xy(out: &mut Vec<u8>, p: WorldXY) {
    out.extend_from_slice(&p.x.to_le_bytes());
    out.extend_from_slice(&p.y.to_le_bytes());
}

fn get_xy(input: &mut &[u8]) -> std::io::Result<WorldXY> {
    Ok(WorldXY {
        x: u32::from_le_bytes(take(input)?),
        y: u32::from_le_bytes(take(input)?),
    })
}

// The finished strands of one level cell, as spilled until the levels are written in store order.
struct LevelCell {
    h: u64,
    strands: Vec<Strand>,
}

impl Record for LevelCell {
    fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.h.to_le_bytes());
        out.extend_from_slice(&(self.strands.len() as u32).to_le_bytes());
        for s in &self.strands {
            s.encode(out);
        }
    }

    fn decode(input: &mut &[u8]) -> std::io::Result<Self> {
        let h = u64::from_le_bytes(take(input)?);
        let n = u32::from_le_bytes(take(input)?) as usize;
        let strands = (0..n)
            .map(|_| Strand::decode(input))
            .collect::<std::io::Result<_>>()?;
        Ok(LevelCell { h, strands })
    }
}

fn level_path(dir: &Path, l: u8) -> PathBuf {
    dir.join(format!("level-{l}.run"))
}

// The open level cells, one per level above P, each collecting the strands of the cells under it.
struct Pyramid<'d, 's> {
    derive: &'d Derive<'s>,
    open: Vec<Option<(u64, Vec<Strand>)>>,
    files: Vec<RunWriter<LevelCell>>,
}

impl<'d, 's> Pyramid<'d, 's> {
    fn create(derive: &'d Derive<'s>, dir: &Path) -> Result<Pyramid<'d, 's>> {
        Ok(Pyramid {
            derive,
            open: vec![None; usize::from(derive.low)],
            files: (0..=derive.low)
                .map(|l| RunWriter::create(&level_path(dir, l)))
                .collect::<Result<_>>()?,
        })
    }

    // Cells of one level arrive in Hilbert order, so a parent is complete when a cell of another parent arrives.
    fn emit(&mut self, l: u8, h: u64, strands: Vec<Strand>) -> Result<()> {
        if strands.is_empty() {
            return Ok(());
        }
        let cell = LevelCell { h, strands };
        self.files[usize::from(l)].push(&cell)?;
        let Some(up) = l.checked_sub(1) else {
            return Ok(());
        };
        let parent = h >> 2;
        if self.open[usize::from(up)]
            .as_ref()
            .is_some_and(|(open, _)| *open != parent)
        {
            self.close(up)?;
        }
        self.open[usize::from(up)]
            .get_or_insert_with(|| (parent, Vec::new()))
            .1
            .extend(cell.strands);
        Ok(())
    }

    fn close(&mut self, l: u8) -> Result<()> {
        match self.open[usize::from(l)].take() {
            Some((h, subs)) => {
                let strands = self.derive.stitch(Node::from_hilbert(l, h), subs);
                self.emit(l, h, strands)
            }
            None => Ok(()),
        }
    }

    fn finish(mut self) -> Result<()> {
        for l in (0..self.derive.low).rev() {
            self.close(l)?;
        }
        self.files
            .into_iter()
            .try_for_each(|f| f.finish().map(drop))
    }
}

// One cell's rows as StoreWriter::cell takes them, and a read buffer.
#[derive(Default)]
struct Scratch {
    batch: Batch,
    pieces: Vec<PieceIn>,
    xy: Vec<WorldXY>,
    keep: Vec<KeepZoom>,
    index: Vec<u32>,
    interiors: Vec<InteriorIn>,
}

impl Scratch {
    fn clear(&mut self) {
        self.batch.clear();
        self.pieces.clear();
        self.xy.clear();
        self.keep.clear();
        self.index.clear();
        self.interiors.clear();
    }

    fn write(&mut self, writer: &mut StoreWriter, key: CellKey, strands: &[Strand]) {
        for s in strands {
            let start = self.xy.len() as u32;
            self.xy.extend_from_slice(&s.xy);
            self.keep.extend_from_slice(&s.vkeep);
            self.index.extend_from_slice(&s.index);
            self.pieces.push(PieceIn {
                feature: FeatureRef(s.feature),
                part: s.part,
                class: ClassCode(s.class),
                offset: s.offset,
                left: s.left,
                right: s.right,
                xy: start..self.xy.len() as u32,
            });
        }
        writer.cell(
            key,
            &self.pieces,
            &self.xy,
            &self.keep,
            &self.index,
            &self.interiors,
        );
    }
}

// A point competing for its thinning cells.
struct Candidate {
    rank: Box<[f64]>,
    id: GersId,
    part: u32,
    // (dataset code << 16) | subtype.
    group: u32,
    ds: u8,
    feature: u64,
    h13: u64,
}

// Higher rank first, then id, then part.
fn better(a: &Candidate, b: &Candidate) -> Ordering {
    a.rank
        .iter()
        .zip(&b.rank)
        .map(|(x, y)| y.total_cmp(x))
        .find(|o| o.is_ne())
        .unwrap_or(Ordering::Equal)
        .then(a.id.cmp(&b.id))
        .then(a.part.cmp(&b.part))
}

// Top-K per group of each open thinning cell along the current Hilbert path, from the finest level
// (zoom T - 1) to the coarsest (zoom 0); a node's top-K is the top-K of its children's lists.
struct Thinning<'w> {
    writer: &'w mut StoreWriter,
    kept: Sorter<ThinRec>,
    ids: Vec<DatasetId>,
    quota: usize,
    low: u8,
    ceiling: u8,
    grid_shift: i32,
    top: u8,
    deep: u8,
    // Indexed by level - top.
    nodes: Vec<Option<u64>>,
    lists: Vec<BTreeMap<u32, Vec<Candidate>>>,
}

impl<'w> Thinning<'w> {
    fn new(derive: &Derive, writer: &'w mut StoreWriter, kept: Sorter<ThinRec>) -> Thinning<'w> {
        let level = |z: i32| (z + derive.grid_shift).clamp(0, FINEST_THINNING_LEVEL) as u8;
        let (top, deep) = (level(0), level(i32::from(derive.ceiling) - 1));
        let depth = usize::from(deep - top) + 1;
        Thinning {
            writer,
            kept,
            ids: derive.sets.iter().map(|d| d.id).collect(),
            quota: derive.quota,
            low: derive.low,
            ceiling: derive.ceiling,
            grid_shift: derive.grid_shift,
            top,
            deep,
            nodes: vec![None; depth],
            lists: (0..depth).map(|_| BTreeMap::new()).collect(),
        }
    }

    // The Hilbert index of p's finest thinning cell.
    fn cell(&self, p: WorldXY) -> u64 {
        let shift = 32 - u32::from(self.deep);
        Node {
            z: self.deep,
            x: (u64::from(p.x) >> shift) as u32,
            y: (u64::from(p.y) >> shift) as u32,
        }
        .hilbert()
    }

    // Candidates of one group arrive in Hilbert order of their finest cell.
    fn push(&mut self, cell: u64, c: Candidate) -> Result<()> {
        for l in (self.top..=self.deep).rev() {
            let (i, node) = (usize::from(l - self.top), cell >> (2 * (self.deep - l)));
            if self.nodes[i].is_some_and(|n| n != node) {
                self.close(l)?;
            }
            self.nodes[i] = Some(node);
        }
        let list = self.lists[usize::from(self.deep - self.top)]
            .entry(c.group)
            .or_default();
        let at = list.partition_point(|x| better(x, &c).is_lt());
        list.insert(at, c);
        if list.len() > self.quota
            && let Some(out) = list.pop()
        {
            self.settle(out, self.ceiling)?;
        }
        Ok(())
    }

    fn close(&mut self, l: u8) -> Result<()> {
        let i = usize::from(l - self.top);
        self.nodes[i] = None;
        let lists = std::mem::take(&mut self.lists[i]);
        // In a level-l list but not in its parent's: present from the zoom whose cells are level l.
        let zoom = if l == self.top {
            0
        } else {
            (i32::from(l) - self.grid_shift).min(i32::from(self.ceiling)) as u8
        };
        for (group, list) in lists {
            let out = if l == self.top {
                list
            } else {
                let parent = self.lists[i - 1].entry(group).or_default();
                parent.extend(list);
                parent.sort_by(better);
                parent.split_off(self.quota.min(parent.len()))
            };
            out.into_iter().try_for_each(|c| self.settle(c, zoom))?;
        }
        Ok(())
    }

    fn settle(&mut self, c: Candidate, zoom: u8) -> Result<()> {
        let keep = KeepZoom::from_zoom(f64::from(zoom));
        let ds = self.ids[usize::from(c.ds)];
        self.writer
            .part_keep(ds, FeatureRef(c.feature), c.part, keep);
        if zoom <= self.low {
            self.kept.push(ThinRec {
                h: c.h13,
                ds: c.ds,
                feature: c.feature,
                part: c.part,
                keep: keep.0,
            })?;
        }
        Ok(())
    }

    fn finish(mut self, path: &Path) -> Result<u64> {
        for l in (self.top..=self.deep).rev() {
            self.close(l)?;
        }
        self.kept.finish(path)
    }
}

// A point present at level P: its base cell, row and keep. Sorted by (h, ds, feature, part).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ThinRec {
    h: u64,
    ds: u8,
    feature: u64,
    part: u32,
    keep: i16,
}

impl Record for ThinRec {
    fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.h.to_le_bytes());
        out.push(self.ds);
        out.extend_from_slice(&self.feature.to_le_bytes());
        out.extend_from_slice(&self.part.to_le_bytes());
        out.extend_from_slice(&self.keep.to_le_bytes());
    }

    fn decode(input: &mut &[u8]) -> std::io::Result<Self> {
        Ok(ThinRec {
            h: u64::from_le_bytes(take(input)?),
            ds: take::<1>(input)?[0],
            feature: u64::from_le_bytes(take(input)?),
            part: u32::from_le_bytes(take(input)?),
            keep: i16::from_le_bytes(take(input)?),
        })
    }
}

// Every non-empty cell of `sets` at (read level, level) in `h`, in (hilbert, dataset) order: f(h, set, entry).
fn each_cell(
    store: &Store,
    sets: &[&Dataset],
    read_level: u8,
    level: u8,
    h: Range<u64>,
    mut f: impl FnMut(u64, usize, CellEntry) -> Result<()>,
) -> Result<()> {
    let ranges: Vec<CellRange> = sets
        .iter()
        .map(|d| CellRange {
            read_level,
            level,
            h: h.clone(),
            ds: d.id,
        })
        .collect();
    let mut heads: Vec<_> = ranges.iter().map(|r| store.cells(r).peekable()).collect();
    while let Some((h, i)) = heads
        .iter_mut()
        .enumerate()
        .filter_map(|(i, it)| Some((it.peek()?.node.hilbert(), i)))
        .min()
    {
        let entry = heads[i].next().expect("a peeked cell");
        f(h, i, entry)?;
    }
    Ok(())
}

fn cell_range(level: u8, h: u64, ds: DatasetId) -> CellRange {
    CellRange {
        read_level: BASE_LEVEL,
        level,
        h: h..h + 1,
        ds,
    }
}

fn cell_count(level: u8) -> u64 {
    1 << (2 * u32::from(level))
}

fn world(p: GridXY) -> WorldXY {
    WorldXY {
        x: (p.x as u32) << GRID_SHIFT,
        y: (p.y as u32) << GRID_SHIFT,
    }
}

// Half-open, as the cut assigns points to cells.
fn holds(c: Node, p: WorldXY) -> bool {
    let shift = 32 - u32::from(c.z);
    (u64::from(p.x) >> shift, u64::from(p.y) >> shift) == (u64::from(c.x), u64::from(c.y))
}
