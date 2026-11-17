use std::ops::Range;

use anyhow::{Result, anyhow};
use kiln_bake::{RuleSet, Scratch, Unit, compute_unit};
use kiln_core::{GeomKind, Node};
use kiln_mlt::{AttrValues, LayerColumns};
use kiln_pmtiles::Archive;
use kiln_settings::Profile;
use kiln_store::Store;
use mlt_core::geo_types::{Geometry, LineString, Polygon};
use mlt_core::{Decoder, Parser, PropValue, TileLayer};

use crate::{DecodeArgs, Findings, tile_name};

#[derive(Debug, PartialEq)]
enum Geom {
    Points(Vec<[i32; 2]>),
    Lines(Vec<Vec<[i32; 2]>>),
    Polygons(Vec<Vec<Vec<[i32; 2]>>>),
}

#[derive(Debug, PartialEq)]
enum Cell {
    Null,
    Bool(bool),
    Int(i128),
    Float(f64),
    Str(String),
}

struct Totals {
    runs: u64,
    tiles: u64,
    layers: u64,
    features: u64,
}

pub(crate) fn run(args: &DecodeArgs) -> Result<()> {
    let store = Store::open(&args.store)?;
    let profile = Profile::load(args.profile.as_deref())?;
    let rules = RuleSet::build(&profile, store.manifest())?;
    let archive = Archive::open(&args.archive)?;
    let mut scratch = Scratch::default();
    let mut findings = Findings::default();
    let mut totals = Totals {
        runs: 0,
        tiles: 0,
        layers: 0,
        features: 0,
    };

    for (first, len, bytes) in archive.tiles() {
        totals.runs += 1;
        let layers = match decode(bytes) {
            Ok(layers) => layers,
            Err(e) => {
                let at = tile_name(Node::from_tile_id(first));
                findings.add(format_args!(
                    "{at} (+{} tiles): cannot decode: {e}",
                    len - 1
                ));
                continue;
            }
        };
        for id in first..first + len {
            let tile = Node::from_tile_id(id);
            let mut expected = Vec::new();
            for layer in 0..rules.layer_count() {
                let Some(rule) = rules.rule(layer, tile.z) else {
                    continue;
                };
                match compute_unit(&store, rule, tile, &mut scratch).0 {
                    Unit::Empty => {}
                    Unit::Fill(cols) | Unit::Data(cols) => expected.push(cols),
                }
            }
            totals.tiles += 1;
            let want: Vec<&str> = expected.iter().map(|c| c.name.as_str()).collect();
            let got: Vec<&str> = layers.iter().map(TileLayer::name).collect();
            if want != got {
                findings.add(format_args!(
                    "{}: layers in the archive {got:?}, pre-encode {want:?}",
                    tile_name(tile)
                ));
                continue;
            }
            for (cols, layer) in expected.iter().zip(&layers) {
                totals.layers += 1;
                totals.features += layer.feature_count() as u64;
                if let Some(diff) = compare(cols, layer) {
                    findings.add(format_args!(
                        "{} layer {}: {diff}",
                        tile_name(tile),
                        cols.name
                    ));
                }
            }
        }
    }

    println!(
        "decode: compared {} tiles ({} runs), {} layers, {} features of {}",
        totals.tiles,
        totals.runs,
        totals.layers,
        totals.features,
        args.archive.display()
    );
    findings.finish("decode")
}

fn decode(bytes: &[u8]) -> Result<Vec<TileLayer>> {
    let layers = Parser::with_max_size(u32::MAX).parse_layers(bytes)?;
    let mut decoder = Decoder::with_max_size(u32::MAX);
    layers
        .into_iter()
        .map(|layer| {
            layer
                .into_tile(&mut decoder)?
                .ok_or_else(|| anyhow!("layer with an unknown tag"))
        })
        .collect()
}

// The first difference between the pre-encode columns and the decoded layer.
fn compare(cols: &LayerColumns, got: &TileLayer) -> Option<String> {
    if cols.extent != got.extent().get() {
        return Some(format!(
            "extent {} against {}",
            cols.extent,
            got.extent().get()
        ));
    }
    let count = match cols.kind {
        GeomKind::Point => cols.xy.len(),
        _ => cols.geom_offsets.len().saturating_sub(1),
    };
    if count != got.feature_count() {
        return Some(format!(
            "{count} features before encoding, {} decoded",
            got.feature_count()
        ));
    }
    let columns: Vec<Option<usize>> = cols
        .attrs
        .iter()
        .map(|a| got.property_names().iter().position(|n| *n == a.name))
        .collect();
    for (i, feature) in got.features().iter().enumerate() {
        let want = expected(cols, i);
        match Geom::of(feature.geometry()) {
            Some(have) if have == want => {}
            Some(have) => return Some(format!("feature {i}: {}", describe(&want, &have))),
            None => {
                return Some(format!(
                    "feature {i}: unexpected geometry {:?}",
                    feature.geometry()
                ));
            }
        }
        for (attr, column) in cols.attrs.iter().zip(&columns) {
            let want = Cell::expected(&attr.values, i);
            let have = column.map_or(Cell::Null, |c| Cell::decoded(&feature.properties()[c]));
            if want != have {
                return Some(format!(
                    "feature {i}, attribute {}: {want:?} before encoding, {have:?} decoded",
                    attr.name
                ));
            }
        }
        for (name, value) in got.property_names().iter().zip(feature.properties()) {
            let known = cols.attrs.iter().any(|a| a.name == *name);
            if !known && Cell::decoded(value) != Cell::Null {
                return Some(format!(
                    "feature {i}: decoded attribute {name} has no source column"
                ));
            }
        }
    }
    None
}

fn span(offsets: &[u32], k: usize) -> Range<usize> {
    offsets[k] as usize..offsets[k + 1] as usize
}

fn expected(cols: &LayerColumns, i: usize) -> Geom {
    let line = |l: usize| cols.xy[span(&cols.ring_offsets, l)].to_vec();
    match cols.kind {
        GeomKind::Point => Geom::Points(vec![cols.xy[i]]),
        GeomKind::Line => Geom::Lines(span(&cols.geom_offsets, i).map(line).collect()),
        GeomKind::Polygon => Geom::Polygons(
            span(&cols.geom_offsets, i)
                .map(|p| span(&cols.part_offsets, p).map(line).collect())
                .collect(),
        ),
    }
}

fn line(l: &LineString<i32>) -> Vec<[i32; 2]> {
    l.coords().map(|c| [c.x, c.y]).collect()
}

// The decoder closes rings; the columns hold them unclosed.
fn rings(p: &Polygon<i32>) -> Vec<Vec<[i32; 2]>> {
    std::iter::once(p.exterior())
        .chain(p.interiors())
        .map(|ring| {
            let mut xy = line(ring);
            if xy.len() > 1 && xy.first() == xy.last() {
                xy.pop();
            }
            xy
        })
        .collect()
}

impl Geom {
    fn of(g: &Geometry<i32>) -> Option<Geom> {
        Some(match g {
            Geometry::Point(p) => Geom::Points(vec![[p.x(), p.y()]]),
            Geometry::MultiPoint(m) => Geom::Points(m.iter().map(|p| [p.x(), p.y()]).collect()),
            Geometry::LineString(l) => Geom::Lines(vec![line(l)]),
            Geometry::MultiLineString(m) => Geom::Lines(m.iter().map(line).collect()),
            Geometry::Polygon(p) => Geom::Polygons(vec![rings(p)]),
            Geometry::MultiPolygon(m) => Geom::Polygons(m.iter().map(rings).collect()),
            _ => return None,
        })
    }

    // Container sizes in traversal order, and every vertex.
    fn outline(&self) -> (Vec<usize>, Vec<[i32; 2]>) {
        let (mut shape, mut xy) = (Vec::new(), Vec::new());
        match self {
            Geom::Points(p) => {
                shape.push(p.len());
                xy.extend(p);
            }
            Geom::Lines(lines) => {
                shape.push(lines.len());
                for l in lines {
                    shape.push(l.len());
                    xy.extend(l);
                }
            }
            Geom::Polygons(polygons) => {
                shape.push(polygons.len());
                for polygon in polygons {
                    shape.push(polygon.len());
                    for ring in polygon {
                        shape.push(ring.len());
                        xy.extend(ring);
                    }
                }
            }
        }
        (shape, xy)
    }
}

fn describe(want: &Geom, have: &Geom) -> String {
    if std::mem::discriminant(want) != std::mem::discriminant(have) {
        return "geometry type differs".to_owned();
    }
    let ((shape_w, xy_w), (shape_h, xy_h)) = (want.outline(), have.outline());
    if shape_w != shape_h {
        let head = |s: &[usize]| format!("{:?}", &s[..s.len().min(8)]);
        return format!(
            "structure {} before encoding, {} decoded",
            head(&shape_w),
            head(&shape_h)
        );
    }
    match xy_w.iter().zip(&xy_h).position(|(w, h)| w != h) {
        Some(k) => format!(
            "vertex {k}: {:?} before encoding, {:?} decoded",
            xy_w[k], xy_h[k]
        ),
        None => "geometry differs".to_owned(),
    }
}

impl Cell {
    fn expected(values: &AttrValues, i: usize) -> Cell {
        match values {
            AttrValues::Bool(v) => v.get(i).copied().flatten().map_or(Cell::Null, Cell::Bool),
            AttrValues::I64(v) => v
                .get(i)
                .copied()
                .flatten()
                .map_or(Cell::Null, |x| Cell::Int(x.into())),
            AttrValues::F64(v) => v.get(i).copied().flatten().map_or(Cell::Null, Cell::Float),
            AttrValues::Str(v) => v
                .get(i)
                .and_then(Option::as_ref)
                .map_or(Cell::Null, |s| Cell::Str(s.clone())),
        }
    }

    // Integers of any width compare by value, f32 widened.
    fn decoded(value: &PropValue) -> Cell {
        match value {
            PropValue::Bool(v) => v.map_or(Cell::Null, Cell::Bool),
            PropValue::I8(v) => v.map_or(Cell::Null, |x| Cell::Int(x.into())),
            PropValue::U8(v) => v.map_or(Cell::Null, |x| Cell::Int(x.into())),
            PropValue::I32(v) => v.map_or(Cell::Null, |x| Cell::Int(x.into())),
            PropValue::U32(v) => v.map_or(Cell::Null, |x| Cell::Int(x.into())),
            PropValue::I64(v) => v.map_or(Cell::Null, |x| Cell::Int(x.into())),
            PropValue::U64(v) => v.map_or(Cell::Null, |x| Cell::Int(x.into())),
            PropValue::F32(v) => v.map_or(Cell::Null, |x| Cell::Float(x.into())),
            PropValue::F64(v) => v.map_or(Cell::Null, Cell::Float),
            PropValue::Str(v) => v.as_ref().map_or(Cell::Null, |s| Cell::Str(s.to_string())),
        }
    }
}
