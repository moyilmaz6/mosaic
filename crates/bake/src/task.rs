use std::cell::RefCell;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use kiln_core::{Counter, Counts, GeomKind, Node, WorldRect};
use kiln_pmtiles::{ArchiveWriter, TaskOut};
use kiln_profile::Raised;
use tessera::{HEADER_LEN, LabelLayer, Layer, Manifest, Tile, encode};

use crate::bind::BoundProfile;
use crate::clock::{Phase, Timed, sample_shift, sampled};
use crate::plan::{Task, contains, overlaps};
use crate::relief::{ReliefRule, ReliefScratch};
use crate::rule::Rule;
use crate::seams::{Block, Edges, Seams, edges};
use crate::unit::{Unit, UnitScratch, grow, unit};
use crate::window::{CellBox, Interiors, Window};
use crate::{BakeError, line, paths, points, relief};

const WORLD: i64 = 1 << 32;

// What one task measured; nothing depends on when it ran.
pub(crate) struct TaskResult {
    pub zoom: u8,
    pub counts: Counts,
    // Data unit sizes, per layer.
    pub sizes: Vec<SizeStats>,
    pub timed: Vec<Timed>,
    pub drops: Vec<Drops>,
    pub labels: Vec<LabelStats>,
    pub raised: Vec<RaisedStats>,
    // Every label candidate written, as (layer, id, the tile's Hilbert index).
    pub sightings: Vec<(u16, u64, u64)>,
    pub relief: ReliefStats,
}

// What the relief layer of one zoom holds, summed over tiles; `deflated` is each layer deflated alone.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ReliefStats {
    pub tiles: u64,
    pub raw: u64,
    pub deflated: u64,
    pub largest: u64,
    pub decodes: u64,
}

impl ReliefStats {
    pub fn merge(&mut self, o: ReliefStats) {
        self.tiles += o.tiles;
        self.raw += o.raw;
        self.deflated += o.deflated;
        self.largest = self.largest.max(o.largest);
        self.decodes += o.decodes;
    }
}

// What one label layer holds, summed over tiles.
#[derive(Clone, Debug, Default)]
pub(crate) struct LabelStats {
    pub candidates: u64,
    pub paths: u64,
    pub path_points: u64,
    // Per manifest language: names, and their bytes.
    pub names: Vec<u64>,
    pub name_bytes: Vec<u64>,
    pub codes: u64,
    pub bytes: u64,
}

impl LabelStats {
    fn add(&mut self, l: &LabelLayer, layer: &Layer) {
        let languages = l.texts.len() - 2;
        self.names.resize(languages, 0);
        self.name_bytes.resize(languages, 0);
        self.candidates += l.candidates.len() as u64;
        self.paths += l.candidates.iter().filter(|c| c.path > 0).count() as u64;
        self.path_points += l.path.len() as u64;
        for (i, t) in l.texts[1..=languages].iter().enumerate() {
            self.names[i] += t.at.len() as u64;
            self.name_bytes[i] += t.bytes.len() as u64;
        }
        self.codes += l.texts[languages + 1].at.len() as u64;
        self.bytes += packed_len(layer) as u64;
    }

    pub fn merge(&mut self, o: &LabelStats) {
        self.names.resize(o.names.len().max(self.names.len()), 0);
        self.name_bytes.resize(self.names.len(), 0);
        self.candidates += o.candidates;
        self.paths += o.paths;
        self.path_points += o.path_points;
        for (a, b) in self.names.iter_mut().zip(&o.names) {
            *a += b;
        }
        for (a, b) in self.name_bytes.iter_mut().zip(&o.name_bytes) {
            *a += b;
        }
        self.codes += o.codes;
        self.bytes += o.bytes;
    }
}

// What a volume or model layer holds, summed over units.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RaisedStats {
    pub volumes: u64,
    pub corners: u64,
    pub walls: u64,
    pub triangles: u64,
    pub dropped: u64,
    pub clamped: u64,
    pub rows: u64,
    pub bytes: u64,
}

impl RaisedStats {
    pub fn merge(&mut self, o: RaisedStats) {
        self.volumes += o.volumes;
        self.corners += o.corners;
        self.walls += o.walls;
        self.triangles += o.triangles;
        self.dropped += o.dropped;
        self.clamped += o.clamped;
        self.rows += o.rows;
        self.bytes += o.bytes;
    }

    pub fn is_empty(&self) -> bool {
        self.volumes + self.dropped + self.clamped + self.rows == 0
    }
}

// What a layer's rules dropped, summed over units; read off the counters around each unit.
#[derive(Clone, Copy, Default)]
pub(crate) struct Drops {
    pub class_runs: u64,
    pub where_evals: u64,
    pub feature_zoom_evals: u64,
    pub label_grid_points: u64,
}

impl Drops {
    fn of(c: &Counts) -> Drops {
        Drops {
            class_runs: c[Counter::DropClassRuns],
            where_evals: c[Counter::DropWhereEvals],
            feature_zoom_evals: c[Counter::DropFeatureZoomEvals],
            label_grid_points: c[Counter::PointsDroppedGrid],
        }
    }

    fn add_since(&mut self, then: Drops, c: &Counts) {
        let now = Drops::of(c);
        self.class_runs += now.class_runs - then.class_runs;
        self.where_evals += now.where_evals - then.where_evals;
        self.feature_zoom_evals += now.feature_zoom_evals - then.feature_zoom_evals;
        self.label_grid_points += now.label_grid_points - then.label_grid_points;
    }

    pub fn merge(&mut self, o: Drops) {
        self.class_runs += o.class_runs;
        self.where_evals += o.where_evals;
        self.feature_zoom_evals += o.feature_zoom_evals;
        self.label_grid_points += o.label_grid_points;
    }
}

// Fixed-size summary of data unit sizes: count, total, max and a log2 histogram.
#[derive(Clone)]
pub(crate) struct SizeStats {
    pub units: u64,
    pub total: u64,
    pub max: u64,
    buckets: [u64; 64],
}

impl Default for SizeStats {
    fn default() -> Self {
        SizeStats {
            units: 0,
            total: 0,
            max: 0,
            buckets: [0; 64],
        }
    }
}

impl SizeStats {
    pub fn add(&mut self, len: u64) {
        self.units += 1;
        self.total += len;
        self.max = self.max.max(len);
        self.buckets[len.checked_ilog2().unwrap_or(0) as usize] += 1;
    }

    pub fn merge(&mut self, o: &SizeStats) {
        self.units += o.units;
        self.total += o.total;
        self.max = self.max.max(o.max);
        for (a, b) in self.buckets.iter_mut().zip(&o.buckets) {
            *a += b;
        }
    }

    // Upper bound of the bucket holding the 99th percentile rank, at most the max.
    pub fn p99(&self) -> u64 {
        let rank = (self.units * 99).div_ceil(100);
        let mut seen = 0;
        for (i, &n) in self.buckets.iter().enumerate() {
            seen += n;
            if seen >= rank {
                let upper = if i >= 63 { u64::MAX } else { (2u64 << i) - 1 };
                return upper.min(self.max);
            }
        }
        self.max
    }
}

thread_local! {
    static SCRATCH: RefCell<TileScratch> = RefCell::default();
}

#[derive(Default)]
struct TileScratch {
    unit: UnitScratch,
    tile: Tile,
    bytes: Vec<u8>,
    relief: ReliefScratch,
}

const SCRATCH_KEEP: u64 = 64 << 20;

// The tiles of one task in TileID order: its window resolved once, then a quadtree descent where a
// node with no piece in it and its margin is one run computed from its first tile.
#[expect(clippy::too_many_arguments)]
pub(crate) fn run_task(
    rules: &BoundProfile<'_>,
    interiors: &Interiors,
    task: Task,
    bound: Option<WorldRect>,
    manifest: &Manifest,
    seams: Option<&Seams<'_>>,
    writer: &ArchiveWriter,
    elevation: &Path,
) -> Result<TaskResult, BakeError> {
    let t0 = Instant::now();
    let zr = rules.at(task.zoom);
    let reach = zr
        .iter()
        .map(|r| r.buffer + r.margin + i64::from(r.raised == Some(Raised::Volumes)))
        .max()
        .unwrap_or(0);
    let window = Window::new(zr, reach_of(task.node, reach), interiors);
    let layers = rules.layer_count();
    let mut res = TaskResult {
        zoom: task.zoom,
        counts: Counts::default(),
        sizes: vec![SizeStats::default(); layers],
        timed: vec![Timed::default(); layers],
        drops: vec![Drops::default(); layers],
        labels: vec![LabelStats::default(); layers],
        raised: vec![RaisedStats::default(); layers],
        sightings: Vec::new(),
        relief: ReliefStats::default(),
    };
    res.counts[Counter::Tasks] = 1;
    res.counts[Counter::TaskPieces] = task.pieces;
    res.counts[Counter::TaskEstimate] = task.bytes;
    res.counts[Counter::WindowShards] = window.shards;
    res.counts[Counter::NsWindow] = t0.elapsed().as_nanos() as u64;
    let t = Walk {
        rules,
        zr,
        zoom: task.zoom,
        bound,
        reach,
        window: &window,
        manifest,
        seams: seams.is_some(),
        relief: rules.relief_at(task.zoom),
        elevation,
    };
    let mut out = TaskOut::default();
    let mut blocks = Vec::new();
    SCRATCH.with_borrow_mut(|s| {
        let done = t.descend(task.node, s, &mut out, &mut blocks, &mut res);
        if task.bytes > SCRATCH_KEEP {
            *s = TileScratch::default();
        }
        done
    })?;
    if let Some(seams) = seams {
        let t1 = Instant::now();
        seams.add(blocks, &mut res.counts)?;
        res.counts[Counter::NsSeams] += t1.elapsed().as_nanos() as u64;
    }
    res.counts[Counter::TaskBytes] = out.bytes.len() as u64;
    writer.append(task.index, out)?;
    res.counts[Counter::NsTask] = t0.elapsed().as_nanos() as u64;
    Ok(res)
}

fn packed_len(l: &Layer) -> usize {
    match l {
        Layer::Shapes(l) => 10 + 8 * l.corners.len() + 4 * l.indices.len(),
        Layer::Lines(l) => 6 + size_of::<tessera::LinePoint>() * l.points.len(),
        Layer::Labels(l) => {
            10 + 20 * l.candidates.len()
                + 4 * l.path.len()
                + l.texts
                    .iter()
                    .map(|t| 2 + 6 * t.at.len() + t.bytes.len())
                    .sum::<usize>()
        }
        Layer::Volumes(l) => {
            10 + size_of::<tessera::VolumeCorner>() * l.corners.len() + 4 * l.indices.len()
        }
        Layer::Models(l) => 6 + size_of::<tessera::ModelRow>() * l.rows.len(),
        Layer::Relief(l) => 2 + 2 * l.heights.len(),
    }
}

fn reach_of(node: Node, reach: i64) -> WorldRect {
    let r = grow(node.rect(), reach);
    WorldRect {
        min_y: r.min_y.max(0),
        max_y: r.max_y.min(WORLD),
        ..r
    }
}

struct Walk<'a, 's> {
    rules: &'a BoundProfile<'s>,
    zr: &'a [Rule<'s>],
    zoom: u8,
    bound: Option<WorldRect>,
    reach: i64,
    window: &'a Window<'s>,
    manifest: &'a Manifest,
    seams: bool,
    // At a relief zoom every tile is written on its own, with its heights.
    relief: Option<ReliefRule>,
    elevation: &'a Path,
}

impl Walk<'_, '_> {
    fn descend(
        &self,
        node: Node,
        s: &mut TileScratch,
        out: &mut TaskOut,
        blocks: &mut Vec<(Block, Arc<Edges>)>,
        res: &mut TaskResult,
    ) -> Result<(), BakeError> {
        let whole = match self.bound {
            None => true,
            Some(b) => {
                if !overlaps(node.rect(), b) {
                    return Ok(());
                }
                contains(b, node.rect())
            }
        };
        let quiet = || !self.window.busy(CellBox::of(reach_of(node, self.reach)));
        if node.z == self.zoom || (whole && self.relief.is_none() && quiet()) {
            let up = 2 * u32::from(self.zoom - node.z);
            let first = Node::from_hilbert(self.zoom, node.hilbert() << up);
            self.tile(first, 1 << up, s, out, res)?;
            if self.seams {
                let t0 = Instant::now();
                blocks.push((
                    Block::of(node, self.zoom),
                    Arc::new(edges(self.manifest, &s.tile, &s.unit.on_edge)),
                ));
                res.counts[Counter::NsSeams] += t0.elapsed().as_nanos() as u64;
            }
            return Ok(());
        }
        for child in node.children() {
            self.descend(child, s, out, blocks, res)?;
        }
        Ok(())
    }

    fn tile(
        &self,
        tile: Node,
        run: u64,
        s: &mut TileScratch,
        out: &mut TaskOut,
        res: &mut TaskResult,
    ) -> Result<(), BakeError> {
        let start = out.bytes.len();
        let (mut any, mut fill) = (false, true);
        let shift = sample_shift(self.zoom);
        let timed = sampled(tile, shift);
        let TileScratch {
            unit: s,
            tile: shapes,
            bytes,
            relief: heights,
        } = s;
        shapes.layers.clear();
        s.on_edge.clear();
        for rule in self.zr {
            let layer = &self.rules.layers[usize::from(rule.layer)];
            let before = shapes.layers.len();
            let c = &mut res.counts;
            let then = Drops::of(c);
            s.clock.begin(timed);
            let languages = &self.rules.languages;
            let anchored = rule.label.is_some_and(|l| l.anchors.is_some());
            let done = match rule.kind {
                GeomKind::Polygon => unit(rule, layer, tile, self.window, s, c, shapes),
                GeomKind::Line if anchored => {
                    paths::unit(rule, layer, languages, tile, self.window, s, c, shapes)
                }
                GeomKind::Line => line::unit(rule, layer, tile, self.window, s, c, shapes),
                GeomKind::Point if rule.raised.is_some() => {
                    points::models(rule, layer, tile, self.window, s, c, shapes)
                }
                GeomKind::Point => {
                    points::unit(rule, layer, languages, tile, self.window, s, c, shapes)
                }
            };
            let ns = s.clock.end();
            let done = done?;
            res.drops[usize::from(rule.layer)].add_since(then, c);
            let mut raised = std::mem::take(&mut s.raised);
            if timed {
                let t = &mut res.timed[usize::from(rule.layer)];
                t.units += 1;
                c[Counter::UnitsTimed] += 1;
                for (p, (acc, n)) in Phase::ALL.into_iter().zip(t.ns.iter_mut().zip(ns)) {
                    *acc += n << shift;
                    c[p.counter()] += n << shift;
                }
            }
            match done {
                Unit::Empty => c[Counter::UnitsEmpty] += 1,
                Unit::Fill => {
                    c[Counter::UnitsFill] += 1;
                    any = true;
                }
                Unit::Data => {
                    c[Counter::UnitsComputed] += 1;
                    any = true;
                    fill = false;
                    let len = shapes.layers[before..]
                        .iter()
                        .map(packed_len)
                        .sum::<usize>();
                    res.sizes[usize::from(rule.layer)].add(len as u64);
                    raised.bytes = len as u64;
                    for l in &shapes.layers[before..] {
                        let Layer::Labels(labels) = l else { continue };
                        res.labels[usize::from(rule.layer)].add(labels, l);
                        let first = tile.hilbert();
                        let tiles = [first, first + 1];
                        for c in &labels.candidates {
                            for &t in &tiles[..run.min(2) as usize] {
                                res.sightings.push((rule.layer, c.id, t));
                            }
                        }
                    }
                }
            }
            if rule.raised.is_some() {
                res.raised[usize::from(rule.layer)].merge(raised);
            }
        }
        if let Some(rule) = self.relief {
            let layer = relief::unit(self.elevation, rule, tile, heights, &mut res.relief.decodes)?;
            let layer = Layer::Relief(layer);
            let len = packed_len(&layer) as u64;
            res.sizes[usize::from(rule.layer)].add(len);
            res.relief.tiles += 1;
            res.relief.raw += len;
            res.counts[Counter::UnitsComputed] += 1;
            shapes.layers.push(layer);
            any = true;
            fill = false;
        }
        if !shapes.layers.is_empty() {
            let t0 = Instant::now();
            encode(self.manifest, shapes, bytes)
                .map_err(|source| BakeError::Tile { tile, source })?;
            res.counts[Counter::NsEncode] += t0.elapsed().as_nanos() as u64;
            out.bytes.extend_from_slice(bytes);
            res.counts[Counter::TilesOut] += run;
        }
        if self.relief.is_some() {
            let deflated = if shapes.layers.len() == 1 {
                bytes.len() - HEADER_LEN
            } else {
                let alone = &mut heights.alone.layers;
                alone.clear();
                alone.extend(shapes.layers.pop());
                encode(self.manifest, &heights.alone, &mut heights.bytes)
                    .map_err(|source| BakeError::Tile { tile, source })?;
                shapes.layers.extend(heights.alone.layers.pop());
                heights.bytes.len() - HEADER_LEN
            } as u64;
            res.relief.deflated += deflated;
            res.relief.largest = res.relief.largest.max(deflated);
        }
        out.push(tile.tile_id(), run, start, any && fill);
        Ok(())
    }
}
