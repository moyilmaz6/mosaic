use std::collections::HashMap;
use std::iter::Peekable;
use std::path::{Path, PathBuf};

use kiln_core::report::{Counters, Run};
use kiln_core::{BASE_LEVEL, DatasetId, FeatureRef, GersId, KeepZoom, Node, WorldXY};
use kiln_store::{
    AttrValue, CellKey, DatasetBase, Extent, FeatureIn, InteriorIn, ManifestBase, PieceIn,
    RangeRow, SourceFile, StoreWriter, TupleIn,
};

use crate::map::bump;
use crate::plan::IngestPlan;
use crate::records::{FeatureRec, InteriorRec, PieceRec};
use crate::runs::{Merged, Record, RunWriter, Sorter, next_if, take};
use crate::{IngestCtx, IngestError, Pass, Result, WorkFile};

const PASSES: [Pass; 3] = [Pass::Map, Pass::Shape, Pass::Strokes];

// Merges every feature, piece and interior run, dedupes by id and writes the base through StoreWriter.
pub(crate) fn run(ctx: &IngestCtx, run: &mut Run) -> Result<()> {
    let plan = IngestPlan::load(ctx)?;
    let dir = ctx.work_dir.join("merge");
    let budget = (ctx.memory_mb << 20) / 2;
    let datasets: Vec<(u8, DatasetId)> = ctx
        .settings
        .datasets
        .keys()
        .map(|ds| (ctx.dataset_code(*ds), *ds))
        .collect();
    let mut counters = Counters::new();

    split::<PieceRec>(&runs(ctx, WorkFile::Pieces), &dir, PIECES, budget)?;
    split::<InteriorRec>(&runs(ctx, WorkFile::Interiors), &dir, INTERIORS, budget)?;

    let mut writer = StoreWriter::create(&ctx.opts.store, manifest_base(ctx, &plan))?;
    let mut features = Merged::<FeatureRec>::open(&runs(ctx, WorkFile::Features))?.peekable();
    for &(code, ds) in &datasets {
        rows(
            &mut features,
            &mut writer,
            &dir,
            code,
            ds,
            budget / 4,
            &mut counters,
        )?;
    }
    if features.next().is_some() {
        return Err(IngestError::Source(
            "feature rows of an unknown dataset".to_owned(),
        ));
    }

    let mut cells = datasets
        .iter()
        .map(|&(code, ds)| {
            Ok(DatasetCells {
                ds,
                pieces: Owned::open(&dir, PIECES, code)?,
                interiors: Owned::open(&dir, INTERIORS, code)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let mut buf = CellBuf::default();
    loop {
        let mut next: Option<(u8, u64)> = None;
        for c in &mut cells {
            for head in [c.pieces.head()?, c.interiors.head()?]
                .into_iter()
                .flatten()
            {
                next = Some(next.map_or(head, |n| n.min(head)));
            }
        }
        let Some((level, hilbert)) = next else { break };
        for c in &mut cells {
            buf.clear();
            for (rec, feature) in c.pieces.take((level, hilbert))? {
                buf.piece(rec, feature);
            }
            for (rec, feature) in c.interiors.take((level, hilbert))? {
                buf.interiors.push(InteriorIn {
                    feature,
                    part: rec.part,
                });
            }
            if buf.pieces.is_empty() && buf.interiors.is_empty() {
                continue;
            }
            bump(&mut counters, "pieces.written", buf.pieces.len() as u64);
            bump(&mut counters, "vertices.written", buf.xy.len() as u64);
            let key = CellKey {
                read_level: BASE_LEVEL,
                node: Node::from_hilbert(level, hilbert),
                ds: c.ds,
            };
            writer.cell(
                key,
                &buf.pieces,
                &buf.xy,
                &buf.keep,
                &buf.index,
                &buf.interiors,
            );
        }
    }
    writer.finish(run)?;
    run.add_counters(&counters);
    Ok(())
}

fn runs(ctx: &IngestCtx, file: fn(Pass) -> WorkFile) -> Vec<PathBuf> {
    PASSES.map(|p| ctx.work_file(file(p))).to_vec()
}

fn manifest_base(ctx: &IngestCtx, plan: &IngestPlan) -> ManifestBase {
    let datasets = ctx
        .settings
        .datasets
        .iter()
        .map(|(ds, s)| {
            let base = DatasetBase {
                classes: plan.classes(*ds).to_vec(),
                attributes: s.attributes.clone(),
                range_attributes: s.range_attributes.clone(),
                absent: plan.absent(*ds).to_vec(),
            };
            (*ds, base)
        })
        .collect();
    ManifestBase {
        release: plan.release().to_owned(),
        extent: ctx.opts.bbox.map_or(Extent::Planet, Extent::Bbox),
        low_levels: ctx.settings.store.low_levels,
        limits: ctx.settings.limits.clone(),
        cut_of: None,
        sources: plan
            .files()
            .iter()
            .map(|f| SourceFile {
                path: f.file.location.name(),
                bytes: f.file.bytes,
                etag: f.file.etag.clone(),
            })
            .collect(),
        datasets,
    }
}

const PIECES: &str = "pieces";
const INTERIORS: &str = "interiors";

fn path(dir: &Path, what: &str, code: u8) -> PathBuf {
    dir.join(format!("{what}.{code}.run"))
}

// A piece or interior record: its dataset, cell and owning feature.
trait Located: Record + Ord {
    fn ds(&self) -> u8;
    fn cell(&self) -> (u8, u64);
    fn owner(&self) -> (u64, GersId);
}

impl Located for PieceRec {
    fn ds(&self) -> u8 {
        self.ds
    }

    fn cell(&self) -> (u8, u64) {
        (self.level, self.hilbert)
    }

    fn owner(&self) -> (u64, GersId) {
        (self.tiebreak, self.id)
    }
}

impl Located for InteriorRec {
    fn ds(&self) -> u8 {
        self.ds
    }

    fn cell(&self) -> (u8, u64) {
        (self.level, self.hilbert)
    }

    fn owner(&self) -> (u64, GersId) {
        (self.tiebreak, self.id)
    }
}

// A record's request for its feature row: its owner and its position in the dataset's run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Ask {
    tiebreak: u64,
    id: GersId,
    seq: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Answer {
    seq: u64,
    feature: u64,
}

struct Split<R> {
    code: u8,
    records: RunWriter<R>,
    asks: Sorter<Ask>,
    seq: u64,
}

// Merges the pass runs, drops identical copies, and splits them into one run per dataset with its asks.
fn split<R: Located>(inputs: &[PathBuf], dir: &Path, what: &str, budget: u64) -> Result<()> {
    let mut current: Option<Split<R>> = None;
    let mut prev: Option<R> = None;
    let write = |rec: R, current: &mut Option<Split<R>>| -> Result<()> {
        if current.as_ref().is_none_or(|c| c.code != rec.ds()) {
            if let Some(done) = current.take() {
                finish_split(done, dir, what)?;
            }
            *current = Some(Split {
                code: rec.ds(),
                records: RunWriter::create(&path(dir, what, rec.ds()))?,
                asks: Sorter::new(dir, budget),
                seq: 0,
            });
        }
        let c = current.as_mut().expect("set above");
        let (tiebreak, id) = rec.owner();
        c.asks.push(Ask {
            tiebreak,
            id,
            seq: c.seq,
        })?;
        c.seq += 1;
        c.records.push(&rec)
    };
    for rec in Merged::<R>::open(inputs)? {
        let rec = rec?;
        if prev.as_ref() == Some(&rec) {
            continue;
        }
        if let Some(p) = prev.replace(rec) {
            write(p, &mut current)?;
        }
    }
    if let Some(p) = prev {
        write(p, &mut current)?;
    }
    current.map_or(Ok(()), |c| finish_split(c, dir, what))
}

fn finish_split<R: Located>(s: Split<R>, dir: &Path, what: &str) -> Result<()> {
    s.records.finish()?;
    s.asks.finish(&path(dir, &format!("asks.{what}"), s.code))?;
    Ok(())
}

// Writes one dataset's feature rows (one per id) and answers its pieces' and interiors' asks.
fn rows(
    features: &mut Peekable<Merged<FeatureRec>>,
    writer: &mut StoreWriter,
    dir: &Path,
    code: u8,
    ds: DatasetId,
    budget: u64,
    counters: &mut Counters,
) -> Result<()> {
    let mut asks = Vec::new();
    for what in [PIECES, INTERIORS] {
        asks.push(Merged::<Ask>::open(&[path(dir, &format!("asks.{what}"), code)])?.peekable());
    }
    let mut answers = [PIECES, INTERIORS].map(|_| Sorter::<Answer>::new(dir, budget));
    let mut tuples: HashMap<u128, u32> = HashMap::new();
    let mut last = None;
    while let Some(f) = next_if(features, |f| f.ds == code)? {
        let key = (f.tiebreak, f.id);
        if last == Some(key) {
            bump(counters, "dropped.duplicate_id", 1);
            continue;
        }
        last = Some(key);
        let mut ranges = Vec::with_capacity(f.ranges.len());
        for r in f.ranges {
            let tuple = *tuples
                .entry(hash_values(&r.values))
                .or_insert_with(|| writer.tuple(ds, &TupleIn { values: r.values }));
            ranges.push(RangeRow {
                start: r.start,
                tuple,
            });
        }
        bump(counters, "ranges.written", ranges.len() as u64);
        bump(counters, "features.written", 1);
        let feature = writer.feature(
            ds,
            &FeatureIn {
                id: f.id,
                class: f.class,
                tiebreak: f.tiebreak,
                area_m2: f.area_m2,
                length_m: f.length_m,
                parts: f.parts,
                ranges,
                attrs: f.attrs,
            },
        );
        for (a, out) in asks.iter_mut().zip(&mut answers) {
            while let Some(ask) = next_if(a, |q| (q.tiebreak, q.id) <= key)? {
                if (ask.tiebreak, ask.id) != key {
                    return Err(orphan(ds, ask.id));
                }
                out.push(Answer {
                    seq: ask.seq,
                    feature: feature.0,
                })?;
            }
        }
    }
    for (mut a, (what, out)) in asks
        .into_iter()
        .zip([PIECES, INTERIORS].into_iter().zip(answers))
    {
        if let Some(ask) = a.next().transpose()? {
            return Err(orphan(ds, ask.id));
        }
        out.finish(&path(dir, &format!("answers.{what}"), code))?;
    }
    Ok(())
}

fn orphan(ds: DatasetId, id: GersId) -> IngestError {
    IngestError::Source(format!(
        "{ds}: a piece or interior of {id:?} has no feature row"
    ))
}

fn hash_values(values: &[Option<AttrValue>]) -> u128 {
    let mut h = blake3::Hasher::new();
    let str = |h: &mut blake3::Hasher, s: &str| {
        h.update(&(s.len() as u64).to_le_bytes());
        h.update(s.as_bytes());
    };
    for v in values {
        match v {
            None => {
                h.update(&[0]);
            }
            Some(AttrValue::Bool(b)) => {
                h.update(&[1, u8::from(*b)]);
            }
            Some(AttrValue::Int(i)) => {
                h.update(&[2]);
                h.update(&i.to_le_bytes());
            }
            Some(AttrValue::Float(f)) => {
                h.update(&[3]);
                h.update(&f.to_bits().to_le_bytes());
            }
            Some(AttrValue::Str(s)) => {
                h.update(&[4]);
                str(&mut h, s);
            }
            Some(AttrValue::StrList(l)) => {
                h.update(&[5]);
                h.update(&(l.len() as u64).to_le_bytes());
                l.iter().for_each(|s| str(&mut h, s));
            }
            Some(AttrValue::StrMap(m)) => {
                h.update(&[6]);
                h.update(&(m.len() as u64).to_le_bytes());
                for (k, v) in m {
                    str(&mut h, k);
                    str(&mut h, v);
                }
            }
        }
    }
    let mut first = [0; 16];
    first.copy_from_slice(&h.finalize().as_bytes()[..16]);
    u128::from_le_bytes(first)
}

// One dataset's records in cell order, each with its feature row.
struct Owned<R: Located> {
    records: Peekable<Merged<R>>,
    answers: Merged<Answer>,
    seq: u64,
}

impl<R: Located> Owned<R> {
    fn open(dir: &Path, what: &str, code: u8) -> Result<Owned<R>> {
        Ok(Owned {
            records: Merged::open(&[path(dir, what, code)])?.peekable(),
            answers: Merged::open(&[path(dir, &format!("answers.{what}"), code)])?,
            seq: 0,
        })
    }

    fn head(&mut self) -> Result<Option<(u8, u64)>> {
        match self.records.peek() {
            None => Ok(None),
            Some(Ok(r)) => Ok(Some(r.cell())),
            Some(Err(_)) => Err(self
                .records
                .next()
                .and_then(Result::err)
                .unwrap_or_else(|| IngestError::Source("lost a read error".to_owned()))),
        }
    }

    fn take(&mut self, cell: (u8, u64)) -> Result<Vec<(R, FeatureRef)>> {
        let mut out = Vec::new();
        while let Some(rec) = next_if(&mut self.records, |r| r.cell() == cell)? {
            let answer = self.answers.next().transpose()?;
            let Some(answer) = answer.filter(|a| a.seq == self.seq) else {
                return Err(IngestError::Source(
                    "feature rows out of step with pieces".to_owned(),
                ));
            };
            self.seq += 1;
            out.push((rec, FeatureRef(answer.feature)));
        }
        Ok(out)
    }
}

struct DatasetCells {
    ds: DatasetId,
    pieces: Owned<PieceRec>,
    interiors: Owned<InteriorRec>,
}

// One cell's rows as StoreWriter::cell takes them.
#[derive(Default)]
struct CellBuf {
    pieces: Vec<PieceIn>,
    xy: Vec<WorldXY>,
    keep: Vec<KeepZoom>,
    index: Vec<u32>,
    interiors: Vec<InteriorIn>,
}

impl CellBuf {
    fn clear(&mut self) {
        self.pieces.clear();
        self.xy.clear();
        self.keep.clear();
        self.index.clear();
        self.interiors.clear();
    }

    fn piece(&mut self, rec: PieceRec, feature: FeatureRef) {
        let start = self.xy.len() as u32;
        self.xy.extend_from_slice(&rec.xy);
        self.keep.extend_from_slice(&rec.keep);
        self.index.extend_from_slice(&rec.index);
        self.pieces.push(PieceIn {
            feature,
            part: rec.part,
            class: rec.class,
            offset: rec.offset,
            left: rec.left,
            right: rec.right,
            xy: start..self.xy.len() as u32,
        });
    }
}

impl Record for Ask {
    fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.tiebreak.to_le_bytes());
        out.extend_from_slice(&self.id.0.to_le_bytes());
        out.extend_from_slice(&self.seq.to_le_bytes());
    }

    fn decode(input: &mut &[u8]) -> std::io::Result<Self> {
        Ok(Ask {
            tiebreak: u64::from_le_bytes(take(input)?),
            id: GersId(u128::from_le_bytes(take(input)?)),
            seq: u64::from_le_bytes(take(input)?),
        })
    }
}

impl Record for Answer {
    fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.seq.to_le_bytes());
        out.extend_from_slice(&self.feature.to_le_bytes());
    }

    fn decode(input: &mut &[u8]) -> std::io::Result<Self> {
        Ok(Answer {
            seq: u64::from_le_bytes(take(input)?),
            feature: u64::from_le_bytes(take(input)?),
        })
    }
}
