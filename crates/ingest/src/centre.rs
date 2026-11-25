// Divided roads: per join cell, strokes of one class whose one-way stretches run side by side in
// opposite directions pair up; each paired stretch yields one centre line, and both sides carry the
// zoom from which they draw apart.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use kiln_core::{KeepZoom, Node, Pos, Simplify, WorldXY, unproject};
use kiln_geom::{KeepScratch, keep_zooms};
use kiln_math as math;
use kiln_settings::{CentreSettings, Limits};

use crate::chunk::ClassDict;
use crate::rejoin::CutEnd;
use crate::strokes::{Assembly, CellTuples, Ctx, EARTH_RADIUS_M, Walked, on_border, stroke_key};
use crate::write::class_keys;

// A range with no split zoom.
pub(crate) const NO_TAG: u32 = u32::MAX;
// Samples along a side per class gap.
const SAMPLES_PER_GAP: f64 = 4.0;
// Two sides travel within 30° of opposite directions: cos 30°.
const ANTI_PARALLEL: f64 = 0.866_025_403_784_438_6;
// A foot may move along the other side at most this many times the sample step, and back by a tenth of it.
const MAX_STRIDE: f64 = 3.0;
const MAX_BACKSTEP: f64 = 0.1;
// Sides draw apart once their mean gap is this many px (256 px tiles).
const SPLIT_PX: f64 = 1.5;
// px per grid step at zoom z: 2^(z - 20).
const STEP_PX_SHIFT: i32 = 20;
const WORLD_STEPS: f64 = (1u64 << 28) as f64;
// A stretch end this many class gaps from a border end of both sides continues across the join cell border.
const CUT_REACH: f64 = 4.0;

// A border end: its point and its source line (id_hi, id_lo, part).
type BorderEnd = (Pos, (u64, u64, u32));

// The settings in shard class codes, with the shaping parameters the strokes are stored with.
pub(crate) struct Rules {
    // Per class code: its name and widest gap in metres, None when the class has no centre lines.
    classes: Vec<Option<(String, f64)>>,
    min_run_m: f64,
    tolerance_px: f64,
    simplify: Simplify,
    store: KeepZoom,
}

impl Rules {
    pub fn new(
        settings: &CentreSettings,
        dict: &ClassDict,
        limits: &Limits,
        simplify: Simplify,
        store: KeepZoom,
    ) -> Rules {
        let classes = class_keys(dict)
            .map(|[_, class]| {
                let name = std::str::from_utf8(class?).ok()?;
                let &gap = settings.classes.get(name)?;
                Some((name.to_owned(), gap))
            })
            .collect();
        Rules {
            classes,
            min_run_m: settings.min_run_m,
            tolerance_px: limits.finest_tolerance_px,
            simplify,
            store,
        }
    }
}

// A matched stretch of a stroke: vertices from..to (kept at the store zoom) draw from `zoom`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Split {
    pub stroke: u32,
    pub from: u32,
    pub to: u32,
    pub zoom: u8,
}

// One centre line: its vertices, ranges (start, cell tuple id) and id from the side with the lower
// stroke id, the zoom from which the sides draw instead, and the sides' mean gap; per end on a join
// cell border, the source line (id_hi, id_lo, part) its halves pair by.
pub(crate) struct CentreLine {
    pub xy: Vec<Pos>,
    pub ranges: Vec<(u32, u32)>,
    pub key: (u64, u64, u32, u32),
    pub class: u16,
    pub zoom: u8,
    pub gap_m: f64,
    pub border: [Option<(u64, u64, u32)>; 2],
}

impl CentreLine {
    // Its ends on join cell borders as cut ends, geometry fields set.
    pub(crate) fn cut_ends(&self) -> [Option<CutEnd>; 2] {
        let n = self.xy.len();
        [
            (0, self.xy[0], self.xy[1]),
            (1, self.xy[n - 1], self.xy[n - 2]),
        ]
        .map(|(end, at, next)| {
            let (id_hi, id_lo, part) = self.border[end]?;
            Some(CutEnd {
                at,
                line: [id_hi, id_lo],
                part,
                away: [next[0] as i32 - at[0] as i32, next[1] as i32 - at[1] as i32],
                end: end as u8 | CutEnd::CUT,
                ..CutEnd::default()
            })
        })
    }
}

pub(crate) struct Matched {
    // By stroke, then vertex.
    splits: Vec<Split>,
    pub centres: Vec<CentreLine>,
    pub tally: Tally,
}

impl Matched {
    pub fn splits(&self, stroke: u32) -> &[Split] {
        let at = |s: u32| self.splits.partition_point(|x| x.stroke < s);
        &self.splits[at(stroke)..at(stroke + 1)]
    }
}

// Per class: one-way length, the length of both sides of matched stretches, stretches and their zooms.
#[derive(Clone, Debug, Default)]
pub(crate) struct Tally(pub BTreeMap<String, ClassTally>);

#[derive(Clone, Debug, Default)]
pub(crate) struct ClassTally {
    pub oneway_m: f64,
    pub matched_m: f64,
    pub runs: u64,
    pub zooms: BTreeMap<u8, u64>,
}

impl Tally {
    pub fn add(&mut self, other: &Tally) {
        for (class, t) in &other.0 {
            let mine = self.0.entry(class.clone()).or_default();
            mine.oneway_m += t.oneway_m;
            mine.matched_m += t.matched_m;
            mine.runs += t.runs;
            for (&z, &n) in &t.zooms {
                *mine.zooms.entry(z).or_default() += n;
            }
        }
    }
}

// A stroke that may pair: gathered as the strokes are written, with per segment its travel along
// the stroke (1, -1, or 0 both ways or a ramp) and its line among the stroke's.
struct Cand {
    stroke: u32,
    key: (u64, u64, u32, u32),
    class: u16,
    // The stroke's start and end when they lie on a join cell border: that end's source line (id_hi, id_lo, part).
    border: [Option<(u64, u64, u32)>; 2],
    // The class gap in grid steps.
    gap: f64,
    xy: Vec<Pos>,
    // Arc length in grid steps at each vertex.
    cum: Vec<f64>,
    ranges: Vec<(u32, u32)>,
    entries: Vec<u32>,
    sign: Vec<i8>,
    line: Vec<u32>,
    // Per line of the stroke: its name hash and the end of its route refs in `refs`.
    names: Vec<u64>,
    ref_ends: Vec<u32>,
    refs: Vec<u64>,
}

// What tells two sides of one road apart from two roads: a line's name hash (0 when unnamed) and its
// route refs, sorted.
#[derive(Clone, Copy)]
struct Label<'a> {
    name: u64,
    refs: &'a [u64],
}

impl Label<'_> {
    // Named alike: equal names, either unnamed, or a route ref in common.
    fn alike(&self, other: &Label<'_>) -> bool {
        if self.name == 0 || other.name == 0 || self.name == other.name {
            return true;
        }
        let (mut a, mut b) = (self.refs.iter().peekable(), other.refs.iter().peekable());
        while let (Some(x), Some(y)) = (a.peek(), b.peek()) {
            match x.cmp(y) {
                std::cmp::Ordering::Less => _ = a.next(),
                std::cmp::Ordering::Greater => _ = b.next(),
                std::cmp::Ordering::Equal => return true,
            }
        }
        false
    }
}

impl Cand {
    fn at(&self, i: usize) -> [f64; 2] {
        [f64::from(self.xy[i][0]), f64::from(self.xy[i][1])]
    }

    // The segment holding arc position `s`.
    fn segment(&self, s: f64) -> usize {
        self.cum
            .partition_point(|&c| c <= s)
            .saturating_sub(1)
            .min(self.xy.len() - 2)
    }

    fn point(&self, s: f64) -> [f64; 2] {
        let i = self.segment(s);
        let len = self.cum[i + 1] - self.cum[i];
        let t = if len > 0.0 {
            ((s - self.cum[i]) / len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        lerp(self.at(i), self.at(i + 1), t)
    }

    // The vertex and source line of the border end within CUT_REACH gaps of arc position `s`, the nearer of two.
    fn border_end(&self, s: f64) -> Option<BorderEnd> {
        let n = self.xy.len();
        let from = [s, self.cum[n - 1] - s];
        let end = (0..2)
            .filter(|&e| self.border[e].is_some() && from[e] <= CUT_REACH * self.gap)
            .min_by(|&x, &y| from[x].total_cmp(&from[y]))?;
        Some((self.xy[[0, n - 1][end]], self.border[end]?))
    }

    fn label(&self, seg: usize) -> Label<'_> {
        let k = self.line[seg] as usize;
        let start = if k == 0 {
            0
        } else {
            self.ref_ends[k - 1] as usize
        };
        Label {
            name: self.names[k],
            refs: &self.refs[start..self.ref_ends[k] as usize],
        }
    }

    // Segment i's direction of travel, scaled by its length; zero when it is two-way.
    fn travel(&self, i: usize) -> [f64; 2] {
        let (a, b) = (self.at(i), self.at(i + 1));
        let t = f64::from(self.sign[i]);
        [t * (b[0] - a[0]), t * (b[1] - a[1])]
    }
}

// Where a sample's nearest opposite side lies: the candidate, its segment, the foot and its distance.
#[derive(Clone, Copy)]
struct Foot {
    cand: u32,
    seg: u32,
    at: [f64; 2],
    d: f64,
}

// One-way segments in square buckets no smaller than the widest gap, so a foot within the gap of a
// point lies in the point's bucket or a neighbour.
struct Buckets {
    size: f64,
    // (bucket, candidate, segment), sorted.
    entries: Vec<(u64, u32, u32)>,
}

impl Buckets {
    fn new(cands: &[Cand]) -> Buckets {
        let size = cands.iter().map(|c| c.gap).fold(1.0, f64::max);
        let mut entries = Vec::new();
        for (ci, c) in cands.iter().enumerate() {
            for i in (0..c.xy.len() - 1).filter(|&i| c.sign[i] != 0) {
                let (a, b) = (c.at(i), c.at(i + 1));
                let len = (b[0] - a[0]).hypot(b[1] - a[1]);
                // Pieces no longer than a bucket cover at most two buckets per axis.
                let pieces = (len / size).ceil().max(1.0) as usize;
                for k in 0..pieces {
                    let p = lerp(a, b, k as f64 / pieces as f64);
                    let q = lerp(a, b, (k + 1) as f64 / pieces as f64);
                    let [x0, y0] = bucket(p[0].min(q[0]), p[1].min(q[1]), size);
                    let [x1, y1] = bucket(p[0].max(q[0]), p[1].max(q[1]), size);
                    for x in x0..=x1 {
                        for y in y0..=y1 {
                            entries.push((key(x, y), ci as u32, i as u32));
                        }
                    }
                }
            }
        }
        entries.sort_unstable();
        entries.dedup();
        Buckets { size, entries }
    }

    // The distinct (candidate, segment) pairs in the 3 x 3 buckets around `p`.
    fn near(&self, p: [f64; 2], out: &mut Vec<(u32, u32)>) {
        out.clear();
        let [bx, by] = bucket(p[0], p[1], self.size);
        for x in bx.saturating_sub(1)..=bx + 1 {
            for y in by.saturating_sub(1)..=by + 1 {
                let k = key(x, y);
                let at = self.entries.partition_point(|e| e.0 < k);
                out.extend(
                    self.entries[at..]
                        .iter()
                        .take_while(|e| e.0 == k)
                        .map(|e| (e.1, e.2)),
                );
            }
        }
        out.sort_unstable();
        out.dedup();
    }
}

fn bucket(x: f64, y: f64, size: f64) -> [u32; 2] {
    [(x / size) as u32, (y / size) as u32]
}

fn key(x: u32, y: u32) -> u64 {
    u64::from(x) << 32 | u64::from(y)
}

fn lerp(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
    [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
}

struct Matcher<'a> {
    cands: &'a [Cand],
    buckets: Buckets,
    near: Vec<(u32, u32)>,
}

impl Matcher<'_> {
    // The nearest one-way segment of another candidate of `class` within `gap` of `p`, travelling
    // against `travel` and named alike (`Label::alike`); ties by distance, stroke id, segment.
    fn nearest(
        &mut self,
        p: [f64; 2],
        travel: [f64; 2],
        class: u16,
        label: Label<'_>,
        not: u32,
        gap: f64,
    ) -> Option<Foot> {
        let cands = self.cands;
        let norm = travel[0].hypot(travel[1]);
        if norm == 0.0 {
            return None;
        }
        self.buckets.near(p, &mut self.near);
        let mut best: Option<Foot> = None;
        for &(ci, seg) in &self.near {
            let c = &cands[ci as usize];
            let i = seg as usize;
            if ci == not || c.class != class || !label.alike(&c.label(i)) {
                continue;
            }
            let other = c.travel(i);
            let len = other[0].hypot(other[1]);
            if len == 0.0
                || (travel[0] * other[0] + travel[1] * other[1]) > -ANTI_PARALLEL * norm * len
            {
                continue;
            }
            let (a, b) = (c.at(i), c.at(i + 1));
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let t =
                (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            let at = lerp(a, b, t);
            let d = (p[0] - at[0]).hypot(p[1] - at[1]);
            if d > gap {
                continue;
            }
            let better = best.is_none_or(|f| {
                let rank = |f: &Foot| (cands[f.cand as usize].key, f.seg);
                d.total_cmp(&f.d)
                    .then_with(|| (c.key, seg).cmp(&rank(&f)))
                    .is_lt()
            });
            if better {
                best = Some(Foot {
                    cand: ci,
                    seg,
                    at,
                    d,
                });
            }
        }
        best
    }
}

// One sample of a stretch: its arc position on the lower-id side, its foot's on the other, and the gap.
#[derive(Clone, Copy)]
struct Sample {
    s: f64,
    f: f64,
    d: f64,
}

struct Run {
    a: u32,
    b: u32,
    samples: Vec<Sample>,
}

// The strokes of one join cell (`join` = (level, Hilbert index)) paired where they are the two sides of one road.
pub(crate) fn match_cell(
    c: &Ctx,
    w: &Walked,
    ct: &CellTuples,
    rules: &Rules,
    (level, join): (u8, u32),
) -> Matched {
    let r = Node::from_hilbert(level, u64::from(join)).rect();
    let mid = WorldXY {
        x: ((r.min_x + r.max_x) / 2) as u64,
        y: ((r.min_y + r.max_y) / 2) as u32,
    };
    let step_m = TAU * EARTH_RADIUS_M / WORLD_STEPS * math::cos(unproject(mid).1.to_radians());
    let mut tally = Tally::default();
    let cands = candidates(c, w, ct, rules, step_m, &mut tally);
    let mut m = Matcher {
        cands: &cands,
        buckets: Buckets::new(&cands),
        near: Vec::new(),
    };
    let mut runs: Vec<Run> = Vec::new();
    for ai in 0..cands.len() as u32 {
        runs.extend(stretches(&mut m, ai));
    }
    runs.sort_by(|x, y| {
        let key = |r: &Run| cands[r.a as usize].key;
        key(x)
            .cmp(&key(y))
            .then(x.samples[0].s.total_cmp(&y.samples[0].s))
    });

    let mut claims: Vec<Vec<(f64, f64)>> = vec![Vec::new(); cands.len()];
    let mut keeps: Vec<Option<Vec<KeepZoom>>> = vec![None; cands.len()];
    let mut ks = KeepScratch::default();
    let mut out = Matched {
        splits: Vec::new(),
        centres: Vec::new(),
        tally,
    };
    for run in &runs {
        let (a, b) = (&cands[run.a as usize], &cands[run.b as usize]);
        let free = |cand: u32, x: f64| {
            !claims[cand as usize]
                .iter()
                .any(|&(lo, hi)| lo <= x && x <= hi)
        };
        let kept: Vec<Option<Sample>> = run
            .samples
            .iter()
            .map(|s| (free(run.a, s.s) && free(run.b, s.f)).then_some(*s))
            .collect();
        for part in kept.split(Option::is_none).filter(|p| p.len() > 1) {
            let samples: Vec<Sample> = part.iter().flatten().copied().collect();
            let (first, last) = (samples[0], samples[samples.len() - 1]);
            let (a_len, b_len) = (last.s - first.s, (last.f - first.f).abs());
            let borders = [first, last].map(|x| {
                let ((pa, ka), (pb, kb)) = (a.border_end(x.s)?, b.border_end(x.f)?);
                let mid =
                    |u: u32, v: u32| ((f64::from(u) + f64::from(v)) / 2.0).round_ties_even() as u32;
                Some(([mid(pa[0], pb[0]), mid(pa[1], pb[1])], ka.min(kb)))
            });
            if borders == [None, None] && a_len.min(b_len) * step_m < rules.min_run_m {
                continue;
            }
            let gap = samples.iter().map(|s| s.d).sum::<f64>() / samples.len() as f64;
            let zoom = split_zoom(gap);
            let (f_lo, f_hi) = (first.f.min(last.f), first.f.max(last.f));
            claims[run.a as usize].push((first.s, last.s));
            claims[run.b as usize].push((f_lo, f_hi));
            for (ci, lo, hi) in [(run.a, first.s, last.s), (run.b, f_lo, f_hi)] {
                let cand = &cands[ci as usize];
                let keep = keeps[ci as usize].get_or_insert_with(|| {
                    let mut keep = Vec::new();
                    keep_zooms(
                        rules.simplify,
                        &cand.xy,
                        false,
                        &[],
                        rules.tolerance_px,
                        rules.store,
                        &mut ks,
                        &mut keep,
                    );
                    keep
                });
                if let Some((from, to)) = snap(cand, keep, rules.store, lo, hi) {
                    out.splits.push(Split {
                        stroke: cand.stroke,
                        from,
                        to,
                        zoom,
                    });
                }
            }
            if let Some(line) = centre_line(c, w, a, b, first, last, zoom, gap * step_m, borders) {
                out.centres.push(line);
            }
            let t = out.tally.0.entry(class_name(rules, a.class)).or_default();
            t.matched_m += (a_len + b_len) * step_m;
            t.runs += 1;
            *t.zooms.entry(zoom).or_default() += 1;
        }
    }
    out.splits.sort_unstable_by_key(|s| (s.stroke, s.from));
    out
}

fn class_name(rules: &Rules, class: u16) -> String {
    rules.classes[usize::from(class)]
        .as_ref()
        .map_or_else(String::new, |(name, _)| name.clone())
}

// The cell's strokes of a class with centre lines that are one-way anywhere, in stroke order.
fn candidates(
    c: &Ctx,
    w: &Walked,
    ct: &CellTuples,
    rules: &Rules,
    step_m: f64,
    tally: &mut Tally,
) -> Vec<Cand> {
    let mut a = Assembly::default();
    let mut cands = Vec::new();
    for st in 0..w.strokes() {
        let chain = w.chain(st);
        let class = c.class(chain[0]);
        let Some((name, gap_m)) = &rules.classes[usize::from(class)] else {
            continue;
        };
        if chain.iter().all(|&e| c.way(e).1 == 0) {
            continue;
        }
        a.gather(c, ct, chain);
        let n = a.xy.len();
        let (mut travel, mut line) = (vec![0i8; n - 1], vec![0u32; n - 1]);
        let (mut names, mut ref_ends, mut refs) = (Vec::new(), Vec::new(), Vec::new());
        for (k, &e) in chain.iter().enumerate() {
            let from = a.entries[k] as usize;
            let to = a.entries.get(k + 1).map_or(n - 1, |&x| x as usize);
            let (way, t) = c.way(e);
            travel[from..to].fill(t);
            line[from..to].fill(k as u32);
            names.push(way.name);
            refs.extend_from_slice(c.refs(e));
            ref_ends.push(refs.len() as u32);
        }
        let mut cum = Vec::with_capacity(n);
        cum.push(0.0);
        for i in 0..n - 1 {
            let (p, q) = (a.xy[i], a.xy[i + 1]);
            let d = (f64::from(q[0]) - f64::from(p[0])).hypot(f64::from(q[1]) - f64::from(p[1]));
            cum.push(cum[i] + d);
            if travel[i] != 0 {
                tally.0.entry(name.clone()).or_default().oneway_m += d * step_m;
            }
        }
        let border =
            [(a.xy[0], chain[0]), (a.xy[n - 1], chain[chain.len() - 1])].map(|(p, entry)| {
                let (id_hi, id_lo, part, _) = c.line_key(entry);
                on_border(p, c.level).then_some((id_hi, id_lo, part))
            });
        cands.push(Cand {
            stroke: st as u32,
            key: stroke_key(c, chain),
            class,
            border,
            gap: gap_m / step_m,
            xy: a.xy.clone(),
            cum,
            ranges: a.ranges.clone(),
            entries: a.entries.clone(),
            sign: travel,
            line,
            names,
            ref_ends,
            refs,
        });
    }
    cands
}

// The stretches along candidate `ai` where each sample's nearest opposite side is one candidate of
// a higher stroke id whose own nearest opposite side there is `ai`, and whose foot moves steadily one way.
fn stretches(m: &mut Matcher, ai: u32) -> Vec<Run> {
    let cands = m.cands;
    let a = &cands[ai as usize];
    let step = a.gap / SAMPLES_PER_GAP;
    let total = a.cum[a.cum.len() - 1];
    let count = (total / step).floor() as usize;
    let mut at: Vec<f64> = (0..=count).map(|k| k as f64 * step).collect();
    if total > at[count] {
        at.push(total);
    }
    let mut runs: Vec<Run> = Vec::new();
    // Whether the last run takes the next sample that continues it.
    let mut open = false;
    for &s in &at {
        let i = a.segment(s);
        let hit = (a.sign[i] != 0)
            .then(|| m.nearest(a.point(s), a.travel(i), a.class, a.label(i), ai, a.gap))
            .flatten()
            .filter(|f| cands[f.cand as usize].key > a.key)
            .filter(|f| {
                let b = &cands[f.cand as usize];
                let j = f.seg as usize;
                let back = m.nearest(f.at, b.travel(j), b.class, b.label(j), f.cand, a.gap);
                back.is_some_and(|back| back.cand == ai)
            });
        let Some(f) = hit else {
            open = false;
            continue;
        };
        let b = &cands[f.cand as usize];
        let j = f.seg as usize;
        let foot = b.cum[j] + (f.at[0] - b.at(j)[0]).hypot(f.at[1] - b.at(j)[1]);
        let sample = Sample { s, f: foot, d: f.d };
        let continues = open
            && runs.last().is_some_and(|run| {
                let n = run.samples.len();
                let prev = run.samples[n - 1];
                let (ds, df) = (s - prev.s, foot - prev.f);
                let dir = if n > 1 {
                    (prev.f - run.samples[n - 2].f).signum()
                } else {
                    0.0
                };
                run.b == f.cand && df.abs() <= MAX_STRIDE * ds && df * dir >= -MAX_BACKSTEP * ds
            });
        if continues {
            runs.last_mut().expect("a run is open").samples.push(sample);
        } else {
            runs.push(Run {
                a: ai,
                b: f.cand,
                samples: vec![sample],
            });
        }
        open = true;
    }
    runs.retain(|r| r.samples.len() > 1);
    runs
}

// The first zoom at which a gap of `steps` grid steps is SPLIT_PX wide.
fn split_zoom(steps: f64) -> u8 {
    (0..=31u8)
        .find(|&z| steps * f64::from(1u32 << z) >= SPLIT_PX * f64::from(1u32 << STEP_PX_SHIFT))
        .unwrap_or(31)
}

// The vertices kept at the store zoom that bound the widest stretch inside arc positions lo..hi.
fn snap(cand: &Cand, keep: &[KeepZoom], store: KeepZoom, lo: f64, hi: f64) -> Option<(u32, u32)> {
    let kept = |&v: &usize| keep[v].present(store);
    let from = (cand.cum.partition_point(|&c| c < lo)..cand.xy.len()).find(kept)?;
    let to = (0..cand.cum.partition_point(|&c| c <= hi))
        .rev()
        .find(kept)?;
    (from < to).then_some((from as u32, to as u32))
}

// The polyline of `cand` from arc position `from` to `to`, reversed when `to` is before `from`.
fn portion(cand: &Cand, from: f64, to: f64) -> Vec<[f64; 2]> {
    let (lo, hi) = (from.min(to), from.max(to));
    let mut out = vec![cand.point(lo)];
    let inside = cand.cum.partition_point(|&c| c <= lo)..cand.cum.partition_point(|&c| c < hi);
    out.extend(inside.map(|v| cand.at(v)));
    out.push(cand.point(hi));
    if to < from {
        out.reverse();
    }
    out
}

// Arc length fractions of a polyline's vertices.
fn fractions(xy: &[[f64; 2]]) -> Vec<f64> {
    let mut cum = vec![0.0];
    for w in xy.windows(2) {
        cum.push(cum[cum.len() - 1] + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
    }
    let total = cum[cum.len() - 1];
    cum.iter()
        .map(|c| if total > 0.0 { c / total } else { 0.0 })
        .collect()
}

// The point at fraction t of a polyline with vertex fractions `fr`.
fn at_fraction(xy: &[[f64; 2]], fr: &[f64], t: f64) -> [f64; 2] {
    let i = fr.partition_point(|&f| f <= t).clamp(1, xy.len() - 1) - 1;
    let span = fr[i + 1] - fr[i];
    let u = if span > 0.0 {
        ((t - fr[i]) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    lerp(xy[i], xy[i + 1], u)
}

// The midpoints of a stretch's two sides at every vertex fraction of either, with the ranges and id
// of side `a`; an end continuing across a join cell border ends at the sides' border points' midpoint.
#[expect(clippy::too_many_arguments)]
fn centre_line(
    c: &Ctx,
    w: &Walked,
    a: &Cand,
    b: &Cand,
    first: Sample,
    last: Sample,
    zoom: u8,
    gap_m: f64,
    borders: [Option<BorderEnd>; 2],
) -> Option<CentreLine> {
    let (pa, pb) = (portion(a, first.s, last.s), portion(b, first.f, last.f));
    let (fa, fb) = (fractions(&pa), fractions(&pb));
    let mut ts: Vec<f64> = fa.iter().chain(&fb).copied().collect();
    ts.sort_unstable_by(f64::total_cmp);
    ts.dedup();
    let mut xy: Vec<Pos> = Vec::with_capacity(ts.len());
    // Per vertex of `xy`, the fraction it was made at.
    let mut made: Vec<f64> = Vec::with_capacity(ts.len());
    for &t in &ts {
        let (p, q) = (at_fraction(&pa, &fa, t), at_fraction(&pb, &fb, t));
        let mid = |u: f64, v: f64| ((u + v) / 2.0).round_ties_even() as u32;
        let v = [mid(p[0], q[0]), mid(p[1], q[1])];
        if xy.last() != Some(&v) {
            xy.push(v);
            made.push(t);
        }
    }
    if let Some((p, _)) = borders[0] {
        xy[0] = p;
        if xy.get(1) == Some(&p) {
            xy.remove(1);
            made.remove(1);
        }
    }
    if let Some((p, _)) = borders[1] {
        let n = xy.len();
        xy[n - 1] = p;
        if n > 1 && xy[n - 2] == p {
            xy.remove(n - 2);
            made.remove(n - 2);
        }
    }
    if xy.len() < 2 {
        return None;
    }
    let span = last.s - first.s;
    let head = a.segment(first.s) as u32;
    let range_at = |v: u32| a.ranges[a.ranges.partition_point(|r| r.0 <= v) - 1].1;
    let mut ranges = vec![(0u32, range_at(head))];
    for &(start, tuple) in &a.ranges {
        let s = a.cum[start as usize];
        if !(first.s < s && s < last.s) {
            continue;
        }
        let t = (s - first.s) / span;
        let k = (made.partition_point(|&m| m <= t) - 1) as u32;
        if k as usize + 1 >= xy.len() {
            break;
        }
        match ranges.last_mut() {
            Some(r) if r.0 == k => r.1 = tuple,
            _ => ranges.push((k, tuple)),
        }
    }
    ranges.dedup_by(|next, prev| next.1 == prev.1);
    let entry = a.entries.partition_point(|&e| e <= head) - 1;
    Some(CentreLine {
        xy,
        ranges,
        key: c.line_key(w.chain(a.stroke as usize)[entry]),
        class: a.class,
        zoom,
        gap_m,
        border: borders.map(|e| e.map(|(_, key)| key)),
    })
}
