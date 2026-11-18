use std::cmp::Ordering;
use std::io;

use kiln_core::{
    ClassCode, ClassKey, DatasetId, GRID_SHIFT, GeomKind, GersId, KeepZoom, OvertureType, WorldXY,
};
use kiln_store::{AttrValue, PartRole, PartRow};

use crate::runs::{Record, take};

// One source feature after map: snapped, cleaned, oriented, unclosed. For a line dataset, one whole
// stroke: id and source_part = the smallest (id, source_part) of its lines, one line part, attributes only in `ranges`.
#[derive(Clone, Debug, PartialEq)]
pub struct WholeFeature {
    pub ds: DatasetId,
    pub id: GersId,
    // Lines: the part index in a multi-part source line (0 for a single line); 0 for points and polygons.
    pub source_part: u32,
    pub class: ClassKey,
    // Points and polygons: index-parallel with the dataset's `attributes`. Lines: empty.
    pub attrs: Vec<Option<AttrValue>>,
    // Lines only.
    pub ranges: Vec<WholeRange>,
    pub facts: Facts,
    pub parts: Vec<WholePart>,
}

// One range of a stroke.
#[derive(Clone, Debug, PartialEq)]
pub struct WholeRange {
    // Stroke-vertex index where the range starts.
    pub start: u32,
    // Index-parallel with the dataset's tuple fields.
    pub values: Vec<Option<AttrValue>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facts {
    // Geodesic, by spherical excess on lon/lat; 0 for lines and points.
    pub area_m2: f64,
    // Geodesic; 0 for polygons and points.
    pub length_m: f64,
    // 62-bit Hilbert index of the first vertex of the first part.
    pub tiebreak: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WholePart {
    pub role: PartRole,
    // Part index of this part's outer ring, as in PartRow.
    pub polygon: u32,
    pub xy: Vec<WorldXY>,
    // Part presence and per-vertex keep-zooms; empty until computed (shape, or `whole_features`).
    pub keep: Option<KeepZoom>,
    pub vertex_keep: Vec<KeepZoom>,
}

// One segment of a shared-dataset ring, positions wrapped so twins meet across the 180° line; `a < b`. Sorted by (ds, a, b).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SegmentRec {
    pub ds: u8,
    pub a: WorldXY,
    pub b: WorldXY,
    pub id: GersId,
    // Row in the dataset's whole-feature run.
    pub feature: u64,
    pub part: u32,
    // Index of the segment's first vertex in the part.
    pub index: u32,
}

// Sorted by (ds, feature, part, index).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct JunctionMark {
    pub ds: u8,
    pub feature: u64,
    pub part: u32,
    pub index: u32,
}

// One piece for the store; field order is the sort key (ds, level, hilbert, class, tiebreak, id, source_part, part, offset).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PieceRec {
    pub ds: u8,
    pub level: u8,
    pub hilbert: u64,
    pub class: ClassCode,
    pub tiebreak: u64,
    pub id: GersId,
    pub source_part: u32,
    pub part: u32,
    pub offset: u32,
    pub left: u16,
    pub right: u16,
    // [left staircase][inside][right staircase], world grid.
    pub xy: Vec<WorldXY>,
    pub keep: Vec<KeepZoom>,
    // Line datasets: stroke-vertex index per vertex. Empty otherwise.
    pub index: Vec<u32>,
}

// One interior node record; field order is the sort key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct InteriorRec {
    pub ds: u8,
    pub level: u8,
    pub hilbert: u64,
    pub tiebreak: u64,
    pub id: GersId,
    pub source_part: u32,
    // The outer ring.
    pub part: u32,
}

// One feature row for the store; ordered by (ds, tiebreak, id, source_part) only, so `merge` dedupes by id.
#[derive(Clone, Debug)]
pub(crate) struct FeatureRec {
    pub ds: u8,
    pub tiebreak: u64,
    pub id: GersId,
    pub source_part: u32,
    pub class: ClassCode,
    pub area_m2: f64,
    pub length_m: f64,
    pub parts: Vec<PartRow>,
    // Line datasets; merge dedupes tuples.
    pub ranges: Vec<WholeRange>,
    // Points and polygons only.
    pub attrs: Vec<Option<AttrValue>>,
}

// One source line, or one part of a multi-part source line, for strokes; ordered by (ds, join_cell, id, source_part) only.
#[derive(Clone, Debug)]
pub(crate) struct LineRec {
    pub ds: u8,
    // Hilbert index at stroke_join_level of the first vertex.
    pub join_cell: u64,
    pub id: GersId,
    // Part index in a multi-part source line; 0 for a single line. (id, source_part) names the record.
    pub source_part: u32,
    pub class: ClassCode,
    // Index-parallel with the dataset's `attributes`; they become whole-segment tuple values.
    pub attrs: Vec<Option<AttrValue>>,
    // Range attribute values as read, with their linear-reference extent.
    pub ranged: Vec<RangedValue>,
    pub xy: Vec<WorldXY>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RangedValue {
    // Index into the dataset's `range_attributes`.
    pub attr: u16,
    // Fraction of the line's cos-latitude-scaled length; None = the whole line.
    pub between: Option<[f64; 2]>,
    pub value: AttrValue,
}

impl FeatureRec {
    fn key(&self) -> (u8, u64, GersId, u32) {
        (self.ds, self.tiebreak, self.id, self.source_part)
    }
}

impl PartialEq for FeatureRec {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl Eq for FeatureRec {}

impl PartialOrd for FeatureRec {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for FeatureRec {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key().cmp(&other.key())
    }
}

impl LineRec {
    fn key(&self) -> (u8, u64, GersId, u32) {
        (self.ds, self.join_cell, self.id, self.source_part)
    }
}

impl PartialEq for LineRec {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl Eq for LineRec {}

impl PartialOrd for LineRec {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for LineRec {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key().cmp(&other.key())
    }
}

impl Record for WholeFeature {
    fn encode(&self, out: &mut Vec<u8>) {
        put_ds(out, self.ds);
        put_u128(out, self.id.0);
        put_u32(out, self.source_part);
        put_opt_str(out, self.class.subtype.as_deref());
        put_opt_str(out, self.class.class.as_deref());
        put_values(out, &self.attrs);
        put_len(out, self.ranges.len());
        for r in &self.ranges {
            put_u32(out, r.start);
            put_values(out, &r.values);
        }
        put_f64(out, self.facts.area_m2);
        put_f64(out, self.facts.length_m);
        put_u64(out, self.facts.tiebreak);
        put_len(out, self.parts.len());
        for p in &self.parts {
            out.push(role_code(p.role));
            put_u32(out, p.polygon);
            put_xy(out, &p.xy);
            match p.keep {
                None => out.push(0),
                Some(k) => {
                    out.push(1);
                    put_keep(out, k);
                }
            }
            put_keeps(out, &p.vertex_keep);
        }
    }

    fn decode(input: &mut &[u8]) -> io::Result<Self> {
        let ds = get_ds(input)?;
        let id = GersId(get_u128(input)?);
        let source_part = get_u32(input)?;
        let class = ClassKey {
            subtype: get_opt_str(input)?,
            class: get_opt_str(input)?,
        };
        let attrs = get_values(input)?;
        let mut ranges = Vec::new();
        for _ in 0..get_len(input)? {
            ranges.push(WholeRange {
                start: get_u32(input)?,
                values: get_values(input)?,
            });
        }
        let facts = Facts {
            area_m2: get_f64(input)?,
            length_m: get_f64(input)?,
            tiebreak: get_u64(input)?,
        };
        let mut parts = Vec::new();
        for _ in 0..get_len(input)? {
            let role = get_role(input)?;
            let polygon = get_u32(input)?;
            let xy = get_xy(input)?;
            let keep = match get_u8(input)? {
                0 => None,
                _ => Some(get_keep(input)?),
            };
            parts.push(WholePart {
                role,
                polygon,
                xy,
                keep,
                vertex_keep: get_keeps(input)?,
            });
        }
        Ok(WholeFeature {
            ds,
            id,
            source_part,
            class,
            attrs,
            ranges,
            facts,
            parts,
        })
    }
}

impl Record for SegmentRec {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.ds);
        put_point(out, self.a);
        put_point(out, self.b);
        put_u128(out, self.id.0);
        put_u64(out, self.feature);
        put_u32(out, self.part);
        put_u32(out, self.index);
    }

    fn decode(input: &mut &[u8]) -> io::Result<Self> {
        Ok(SegmentRec {
            ds: get_u8(input)?,
            a: get_point(input)?,
            b: get_point(input)?,
            id: GersId(get_u128(input)?),
            feature: get_u64(input)?,
            part: get_u32(input)?,
            index: get_u32(input)?,
        })
    }
}

impl Record for JunctionMark {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.ds);
        put_u64(out, self.feature);
        put_u32(out, self.part);
        put_u32(out, self.index);
    }

    fn decode(input: &mut &[u8]) -> io::Result<Self> {
        Ok(JunctionMark {
            ds: get_u8(input)?,
            feature: get_u64(input)?,
            part: get_u32(input)?,
            index: get_u32(input)?,
        })
    }
}

impl Record for PieceRec {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.ds);
        out.push(self.level);
        put_u64(out, self.hilbert);
        put_u16(out, self.class.0);
        put_u64(out, self.tiebreak);
        put_u128(out, self.id.0);
        put_u32(out, self.source_part);
        put_u32(out, self.part);
        put_u32(out, self.offset);
        put_u16(out, self.left);
        put_u16(out, self.right);
        put_xy(out, &self.xy);
        put_keeps(out, &self.keep);
        put_len(out, self.index.len());
        self.index.iter().for_each(|&i| put_u32(out, i));
    }

    fn decode(input: &mut &[u8]) -> io::Result<Self> {
        let mut rec = PieceRec {
            ds: get_u8(input)?,
            level: get_u8(input)?,
            hilbert: get_u64(input)?,
            class: ClassCode(get_u16(input)?),
            tiebreak: get_u64(input)?,
            id: GersId(get_u128(input)?),
            source_part: get_u32(input)?,
            part: get_u32(input)?,
            offset: get_u32(input)?,
            left: get_u16(input)?,
            right: get_u16(input)?,
            xy: get_xy(input)?,
            keep: get_keeps(input)?,
            index: Vec::new(),
        };
        for _ in 0..get_len(input)? {
            rec.index.push(get_u32(input)?);
        }
        Ok(rec)
    }
}

impl Record for InteriorRec {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.ds);
        out.push(self.level);
        put_u64(out, self.hilbert);
        put_u64(out, self.tiebreak);
        put_u128(out, self.id.0);
        put_u32(out, self.source_part);
        put_u32(out, self.part);
    }

    fn decode(input: &mut &[u8]) -> io::Result<Self> {
        Ok(InteriorRec {
            ds: get_u8(input)?,
            level: get_u8(input)?,
            hilbert: get_u64(input)?,
            tiebreak: get_u64(input)?,
            id: GersId(get_u128(input)?),
            source_part: get_u32(input)?,
            part: get_u32(input)?,
        })
    }
}

impl Record for FeatureRec {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.ds);
        put_u64(out, self.tiebreak);
        put_u128(out, self.id.0);
        put_u32(out, self.source_part);
        put_u16(out, self.class.0);
        put_f64(out, self.area_m2);
        put_f64(out, self.length_m);
        put_len(out, self.parts.len());
        for p in &self.parts {
            put_keep(out, p.keep);
            out.push(role_code(p.role));
            put_u32(out, p.polygon);
            put_f64(out, p.size);
        }
        put_len(out, self.ranges.len());
        for r in &self.ranges {
            put_u32(out, r.start);
            put_values(out, &r.values);
        }
        put_values(out, &self.attrs);
    }

    fn decode(input: &mut &[u8]) -> io::Result<Self> {
        let mut rec = FeatureRec {
            ds: get_u8(input)?,
            tiebreak: get_u64(input)?,
            id: GersId(get_u128(input)?),
            source_part: get_u32(input)?,
            class: ClassCode(get_u16(input)?),
            area_m2: get_f64(input)?,
            length_m: get_f64(input)?,
            parts: Vec::new(),
            ranges: Vec::new(),
            attrs: Vec::new(),
        };
        for _ in 0..get_len(input)? {
            rec.parts.push(PartRow {
                keep: get_keep(input)?,
                role: get_role(input)?,
                polygon: get_u32(input)?,
                size: get_f64(input)?,
            });
        }
        for _ in 0..get_len(input)? {
            rec.ranges.push(WholeRange {
                start: get_u32(input)?,
                values: get_values(input)?,
            });
        }
        rec.attrs = get_values(input)?;
        Ok(rec)
    }
}

impl Record for LineRec {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.ds);
        put_u64(out, self.join_cell);
        put_u128(out, self.id.0);
        put_u32(out, self.source_part);
        put_u16(out, self.class.0);
        put_values(out, &self.attrs);
        put_len(out, self.ranged.len());
        for r in &self.ranged {
            put_u16(out, r.attr);
            match r.between {
                None => out.push(0),
                Some([from, to]) => {
                    out.push(1);
                    put_f64(out, from);
                    put_f64(out, to);
                }
            }
            put_value(out, Some(&r.value));
        }
        put_xy(out, &self.xy);
    }

    fn decode(input: &mut &[u8]) -> io::Result<Self> {
        let mut rec = LineRec {
            ds: get_u8(input)?,
            join_cell: get_u64(input)?,
            id: GersId(get_u128(input)?),
            source_part: get_u32(input)?,
            class: ClassCode(get_u16(input)?),
            attrs: get_values(input)?,
            ranged: Vec::new(),
            xy: Vec::new(),
        };
        for _ in 0..get_len(input)? {
            let attr = get_u16(input)?;
            let between = match get_u8(input)? {
                0 => None,
                _ => Some([get_f64(input)?, get_f64(input)?]),
            };
            let value = get_value(input)?.ok_or_else(|| bad("a ranged value is missing"))?;
            rec.ranged.push(RangedValue {
                attr,
                between,
                value,
            });
        }
        rec.xy = get_xy(input)?;
        Ok(rec)
    }
}

// The byte form of the records above: little-endian fixed widths, u32 lengths, tagged values.

fn bad(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}

fn put_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_u64(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_u128(out: &mut Vec<u8>, v: u128) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_f64(out: &mut Vec<u8>, v: f64) {
    out.extend_from_slice(&v.to_bits().to_le_bytes());
}

fn put_len(out: &mut Vec<u8>, n: usize) {
    put_u32(
        out,
        u32::try_from(n).expect("record list under 2^32 entries"),
    );
}

fn put_keep(out: &mut Vec<u8>, k: KeepZoom) {
    out.extend_from_slice(&k.0.to_le_bytes());
}

fn put_keeps(out: &mut Vec<u8>, keeps: &[KeepZoom]) {
    put_len(out, keeps.len());
    keeps.iter().for_each(|&k| put_keep(out, k));
}

// In grid steps: every position is a grid point, and x = 2^32 fits.
fn put_point(out: &mut Vec<u8>, p: WorldXY) {
    put_u32(out, (p.x >> GRID_SHIFT) as u32);
    put_u32(out, p.y >> GRID_SHIFT);
}

fn put_xy(out: &mut Vec<u8>, xy: &[WorldXY]) {
    put_len(out, xy.len());
    xy.iter().for_each(|&p| put_point(out, p));
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    put_len(out, s.len());
    out.extend_from_slice(s.as_bytes());
}

fn put_opt_str(out: &mut Vec<u8>, s: Option<&str>) {
    match s {
        None => out.push(0),
        Some(s) => {
            out.push(1);
            put_str(out, s);
        }
    }
}

fn put_ds(out: &mut Vec<u8>, ds: DatasetId) {
    let ty = OvertureType::ALL
        .iter()
        .position(|t| *t == ds.ty)
        .expect("a known type");
    out.push(ty as u8);
    out.push(match ds.kind {
        GeomKind::Point => 0,
        GeomKind::Line => 1,
        GeomKind::Polygon => 2,
    });
}

fn role_code(role: PartRole) -> u8 {
    match role {
        PartRole::Outer => 0,
        PartRole::Inner => 1,
        PartRole::Line => 2,
        PartRole::Point => 3,
    }
}

fn put_value(out: &mut Vec<u8>, v: Option<&AttrValue>) {
    match v {
        None => out.push(0),
        Some(AttrValue::Bool(b)) => out.extend_from_slice(&[1, u8::from(*b)]),
        Some(AttrValue::Int(i)) => {
            out.push(2);
            out.extend_from_slice(&i.to_le_bytes());
        }
        Some(AttrValue::Float(f)) => {
            out.push(3);
            put_f64(out, *f);
        }
        Some(AttrValue::Str(s)) => {
            out.push(4);
            put_str(out, s);
        }
        Some(AttrValue::StrList(list)) => {
            out.push(5);
            put_len(out, list.len());
            list.iter().for_each(|s| put_str(out, s));
        }
        Some(AttrValue::StrMap(map)) => {
            out.push(6);
            put_len(out, map.len());
            for (k, v) in map {
                put_str(out, k);
                put_str(out, v);
            }
        }
    }
}

pub(crate) fn put_values(out: &mut Vec<u8>, values: &[Option<AttrValue>]) {
    put_len(out, values.len());
    values.iter().for_each(|v| put_value(out, v.as_ref()));
}

fn get_u8(input: &mut &[u8]) -> io::Result<u8> {
    Ok(take::<1>(input)?[0])
}

fn get_u16(input: &mut &[u8]) -> io::Result<u16> {
    Ok(u16::from_le_bytes(take(input)?))
}

fn get_u32(input: &mut &[u8]) -> io::Result<u32> {
    Ok(u32::from_le_bytes(take(input)?))
}

fn get_u64(input: &mut &[u8]) -> io::Result<u64> {
    Ok(u64::from_le_bytes(take(input)?))
}

fn get_u128(input: &mut &[u8]) -> io::Result<u128> {
    Ok(u128::from_le_bytes(take(input)?))
}

fn get_f64(input: &mut &[u8]) -> io::Result<f64> {
    Ok(f64::from_bits(get_u64(input)?))
}

// A length, checked against the bytes left so a bad record cannot ask for a huge allocation.
fn get_len(input: &mut &[u8]) -> io::Result<usize> {
    let n = get_u32(input)? as usize;
    if n > input.len() {
        return Err(bad("a length runs past the record"));
    }
    Ok(n)
}

fn get_keep(input: &mut &[u8]) -> io::Result<KeepZoom> {
    Ok(KeepZoom(i16::from_le_bytes(take(input)?)))
}

fn get_keeps(input: &mut &[u8]) -> io::Result<Vec<KeepZoom>> {
    (0..get_len(input)?).map(|_| get_keep(input)).collect()
}

fn get_point(input: &mut &[u8]) -> io::Result<WorldXY> {
    Ok(WorldXY {
        x: u64::from(get_u32(input)?) << GRID_SHIFT,
        y: get_u32(input)? << GRID_SHIFT,
    })
}

fn get_xy(input: &mut &[u8]) -> io::Result<Vec<WorldXY>> {
    (0..get_len(input)?).map(|_| get_point(input)).collect()
}

fn get_str(input: &mut &[u8]) -> io::Result<String> {
    let n = get_len(input)?;
    let (head, rest) = input.split_at(n);
    *input = rest;
    String::from_utf8(head.to_vec()).map_err(|_| bad("a string is not UTF-8"))
}

fn get_opt_str(input: &mut &[u8]) -> io::Result<Option<String>> {
    match get_u8(input)? {
        0 => Ok(None),
        _ => get_str(input).map(Some),
    }
}

fn get_ds(input: &mut &[u8]) -> io::Result<DatasetId> {
    let ty = *OvertureType::ALL
        .get(usize::from(get_u8(input)?))
        .ok_or_else(|| bad("unknown Overture type"))?;
    let kind = match get_u8(input)? {
        0 => GeomKind::Point,
        1 => GeomKind::Line,
        2 => GeomKind::Polygon,
        _ => return Err(bad("unknown geometry kind")),
    };
    Ok(DatasetId { ty, kind })
}

fn get_role(input: &mut &[u8]) -> io::Result<PartRole> {
    Ok(match get_u8(input)? {
        0 => PartRole::Outer,
        1 => PartRole::Inner,
        2 => PartRole::Line,
        3 => PartRole::Point,
        _ => return Err(bad("unknown part role")),
    })
}

fn get_value(input: &mut &[u8]) -> io::Result<Option<AttrValue>> {
    Ok(Some(match get_u8(input)? {
        0 => return Ok(None),
        1 => AttrValue::Bool(get_u8(input)? != 0),
        2 => AttrValue::Int(i64::from_le_bytes(take(input)?)),
        3 => AttrValue::Float(get_f64(input)?),
        4 => AttrValue::Str(get_str(input)?),
        5 => AttrValue::StrList(
            (0..get_len(input)?)
                .map(|_| get_str(input))
                .collect::<io::Result<_>>()?,
        ),
        6 => AttrValue::StrMap(
            (0..get_len(input)?)
                .map(|_| Ok((get_str(input)?, get_str(input)?)))
                .collect::<io::Result<_>>()?,
        ),
        _ => return Err(bad("unknown value tag")),
    }))
}

pub(crate) fn get_values(input: &mut &[u8]) -> io::Result<Vec<Option<AttrValue>>> {
    (0..get_len(input)?).map(|_| get_value(input)).collect()
}
