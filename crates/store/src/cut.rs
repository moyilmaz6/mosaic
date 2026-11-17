use std::collections::BTreeMap;
use std::ops::Range;
use std::path::PathBuf;

use kiln_core::report::Run;
use kiln_core::{Bbox, DatasetId, FeatureRef, Frame, Node, WorldRect, project};

use crate::reader::{Batch, CellInfo, CellRange, attr_fields};
use crate::{
    CellKey, DatasetBase, Extent, FeatureIn, InteriorIn, ManifestBase, PieceIn, RangeRow, Result,
    Store, StoreWriter, TupleIn, Value,
};

#[derive(Clone, Debug, PartialEq)]
pub struct CutOptions {
    pub store: PathBuf,
    pub bbox: Bbox,
    pub out: PathBuf,
}

// Hilbert spans read at once, so a large extent never holds more than a few thousand cells in memory.
const CHUNK: u64 = 1 << 12;

// Cells in bbox, their low-level ancestors and every row they reference; class codes unchanged.
pub fn cut(opts: &CutOptions, run: &mut Run) -> Result<()> {
    let _stage = run.stage("cut");
    let store = Store::open(&opts.store)?;
    let m = store.manifest();
    let rect = world_rect(&opts.bbox);

    let mut used: BTreeMap<DatasetId, Bits> = m
        .datasets
        .iter()
        .map(|(id, d)| (*id, Bits::new(d.features)))
        .collect();
    walk(&store, rect, |_, ds, batch, cell| {
        let bits = used.get_mut(&ds).expect("dataset is in the manifest");
        let pieces = &batch.pieces[cell.pieces.start as usize..cell.pieces.end as usize];
        let interiors =
            &batch.interiors[cell.interiors.start as usize..cell.interiors.end as usize];
        pieces.iter().for_each(|p| bits.set(p.feature.0));
        interiors.iter().for_each(|i| bits.set(i.feature.0));
    });
    let kept: BTreeMap<DatasetId, Vec<u64>> = used
        .into_iter()
        .map(|(id, bits)| (id, bits.ones()))
        .collect();

    let base = ManifestBase {
        release: m.release.clone(),
        extent: Extent::Bbox(opts.bbox),
        low_levels: m.low_levels,
        limits: m.limits.clone(),
        cut_of: Some(m.merkle_root),
        sources: m.sources.clone(),
        datasets: m
            .datasets
            .iter()
            .map(|(id, d)| {
                let base = DatasetBase {
                    classes: d.classes.clone(),
                    attributes: d.attributes.clone(),
                    range_attributes: d.range_attributes.clone(),
                    absent: d.absent.clone(),
                };
                (*id, base)
            })
            .collect(),
    };
    let mut writer = StoreWriter::create(&opts.out, base)?;

    for (&ds, rows) in &kept {
        let (fields, tuple_fields) = attr_fields(&m.datasets[&ds], ds.kind);
        let features: Vec<_> = rows
            .iter()
            .map(|&row| store.feature(ds, FeatureRef(row)))
            .collect();
        let mut tuples: Vec<u32> = features
            .iter()
            .flat_map(|f| (0..f.range_count()).map(|i| f.range(i).tuple))
            .collect();
        tuples.sort_unstable();
        tuples.dedup();
        for &t in &tuples {
            let view = store.tuple(ds, t);
            let values = tuple_fields
                .iter()
                .map(|(path, _)| view.attr(path).map(Value::to_attr))
                .collect();
            writer.tuple(ds, &TupleIn { values });
        }
        for f in &features {
            writer.feature(
                ds,
                &FeatureIn {
                    id: f.id(),
                    class: f.class(),
                    tiebreak: f.tiebreak(),
                    area_m2: f.area_m2(),
                    length_m: f.length_m(),
                    parts: (0..f.part_count()).map(|i| f.part(i)).collect(),
                    ranges: (0..f.range_count())
                        .map(|i| {
                            let range = f.range(i);
                            let tuple = tuples.binary_search(&range.tuple);
                            RangeRow {
                                start: range.start,
                                tuple: tuple.expect("tuple was collected") as u32,
                            }
                        })
                        .collect(),
                    attrs: fields
                        .iter()
                        .map(|(path, _)| f.attr(path).map(Value::to_attr))
                        .collect(),
                },
            );
        }
    }

    let (mut pieces, mut interiors, mut xy) = (Vec::new(), Vec::new(), Vec::new());
    let origin = Frame { x: 0, y: 0 };
    walk(&store, rect, |read_level, ds, batch, cell| {
        let renumber = |f: FeatureRef| {
            let row = kept[&ds].binary_search(&f.0);
            FeatureRef(row.expect("feature was collected") as u64)
        };
        let src = &batch.pieces[cell.pieces.start as usize..cell.pieces.end as usize];
        let v0 = src.first().map_or(0, |p| p.xy.start);
        let v1 = src.last().map_or(0, |p| p.xy.end);
        pieces.clear();
        pieces.extend(src.iter().map(|p| PieceIn {
            feature: renumber(p.feature),
            part: p.part,
            class: p.class,
            offset: p.offset,
            left: p.left,
            right: p.right,
            xy: p.xy.start - v0..p.xy.end - v0,
        }));
        interiors.clear();
        interiors.extend(
            batch.interiors[cell.interiors.start as usize..cell.interiors.end as usize]
                .iter()
                .map(|i| InteriorIn {
                    feature: renumber(i.feature),
                    part: i.part,
                }),
        );
        let range = v0 as usize..v1 as usize;
        xy.clear();
        xy.extend(batch.xy[range.clone()].iter().map(|&p| origin.to_world(p)));
        let index = batch.index.get(range.clone()).unwrap_or(&[]);
        let key = CellKey {
            read_level,
            node: cell.node,
            ds,
        };
        writer.cell(key, &pieces, &xy, &batch.keep[range], index, &interiors);
    });
    writer.finish(run)?;
    Ok(())
}

fn world_rect(bbox: &Bbox) -> WorldRect {
    let top_left = project(bbox.min_lon, bbox.max_lat);
    let bottom_right = project(bbox.max_lon, bbox.min_lat);
    WorldRect {
        min_x: top_left.x.into(),
        min_y: top_left.y.into(),
        max_x: if bbox.max_lon >= 180.0 {
            1 << 32
        } else {
            bottom_right.x.into()
        },
        max_y: bottom_right.y.into(),
    }
}

// Calls `visit` for every non-empty cell whose node meets `rect`, in store order (read level, level, hilbert, dataset).
fn walk(store: &Store, rect: WorldRect, mut visit: impl FnMut(u8, DatasetId, &Batch, &CellInfo)) {
    let m = store.manifest();
    let mut read_levels: Vec<u8> = (0..=m.low_levels).collect();
    if m.low_levels < m.base_level {
        read_levels.push(m.base_level);
    }
    let mut batches = vec![Batch::default(); store.by_code.len()];
    let mut spans = Vec::new();
    let mut order = Vec::new();
    for read_level in read_levels {
        for level in 0..=read_level {
            spans.clear();
            spans_in(Node::root(), level, &rect, &mut spans);
            let chunks = spans.iter().flat_map(|span| {
                (span.start..span.end)
                    .step_by(CHUNK as usize)
                    .map(|start| start..span.end.min(start + CHUNK))
            });
            for h in chunks {
                order.clear();
                for (code, &ds) in store.by_code.iter().enumerate() {
                    let batch = &mut batches[code];
                    batch.clear();
                    let cells = CellRange {
                        read_level,
                        level,
                        h: h.clone(),
                        ds,
                    };
                    store.read(&cells, Frame { x: 0, y: 0 }, batch);
                    let nodes = batch.cells.iter().map(|c| c.node.hilbert());
                    order.extend(nodes.enumerate().map(|(i, hilbert)| (hilbert, code, i)));
                }
                order.sort_unstable();
                for &(_, code, i) in &order {
                    let batch = &batches[code];
                    visit(read_level, store.by_code[code], batch, &batch.cells[i]);
                }
            }
        }
    }
}

// The Hilbert spans at `level` of the nodes under `node` that meet `rect` (closed), in order.
fn spans_in(node: Node, level: u8, rect: &WorldRect, out: &mut Vec<Range<u64>>) {
    let n = node.rect();
    let apart = n.min_x > rect.max_x
        || n.max_x <= rect.min_x
        || n.min_y > rect.max_y
        || n.max_y <= rect.min_y;
    if apart {
        return;
    }
    let inside = n.min_x >= rect.min_x
        && n.max_x - 1 <= rect.max_x
        && n.min_y >= rect.min_y
        && n.max_y - 1 <= rect.max_y;
    if node.z == level || inside {
        let shift = 2 * (level - node.z);
        let span = node.hilbert() << shift..(node.hilbert() + 1) << shift;
        match out.last_mut() {
            Some(last) if last.end == span.start => last.end = span.end,
            _ => out.push(span),
        }
        return;
    }
    for child in node.children() {
        spans_in(child, level, rect, out);
    }
}

struct Bits(Vec<u64>);

impl Bits {
    fn new(len: u64) -> Bits {
        Bits(vec![0; len.div_ceil(64) as usize])
    }

    fn set(&mut self, i: u64) {
        self.0[(i / 64) as usize] |= 1 << (i % 64);
    }

    fn ones(&self) -> Vec<u64> {
        let words = self.0.iter().enumerate();
        words
            .flat_map(|(w, &bits)| {
                (0..64)
                    .filter(move |b| bits >> b & 1 == 1)
                    .map(move |b| w as u64 * 64 + b)
            })
            .collect()
    }
}
