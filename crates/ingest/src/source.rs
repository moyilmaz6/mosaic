use std::fs::{self, File};
use std::io::Read;
use std::iter::Peekable;
use std::ops::Range;
use std::path::PathBuf;

use arrow_array::cast::AsArray;
use arrow_array::types::{
    Float32Type, Float64Type, Int8Type, Int16Type, Int32Type, Int64Type, UInt8Type, UInt16Type,
    UInt32Type, UInt64Type,
};
use arrow_array::{Array, ArrayRef, RecordBatch, new_empty_array};
use bytes::Bytes;
use kiln_core::{Bbox, ClassKey, DatasetId, GeomKind, OvertureType};
use kiln_settings::{AttrKind, IngestSettings, Limits};
use kiln_store::AttrValue;
use parquet::arrow::ProjectionMask;
use parquet::arrow::arrow_reader::{
    ArrowReaderMetadata, ArrowReaderOptions, ParquetRecordBatchReaderBuilder,
};
use parquet::errors::ParquetError;
use parquet::file::reader::{ChunkReader, Length};
use parquet::file::statistics::Statistics;

use crate::map::{Mapper, WholeSink, each_unit, is_shared, keep_feature};
use crate::plan::IngestPlan;
use crate::records::{JunctionMark, LineRec, RangedValue};
use crate::remote::HttpFile;
use crate::runs::{RunReader, RunWriter, Sorter, io_error, next_if};
use crate::shape::marks_of;
use crate::{IngestCtx, IngestError, IngestOptions, Result, Source, WholeFeature, WorkFile};

const BATCH_ROWS: usize = 8192;

// Whole features with facts and keep-zooms by the store's rules (own shared sort; whole strokes for lines); for kiln-check.
pub fn whole_features(opts: &IngestOptions, ds: DatasetId) -> Result<WholeFeatures> {
    let ctx = IngestCtx::new(opts)?;
    let code = ctx.settings.dataset_code(ds).ok_or_else(|| {
        IngestError::Source(format!("{ds} is not enabled in the ingest settings"))
    })?;
    let work = ctx.work_dir.join(format!("whole.{ds}"));
    let _ = fs::remove_dir_all(&work);
    let plan = IngestPlan::build(&ctx, Some(ds.ty))?;
    let mapper = Mapper::new(&ctx, &plan, Some(ds));
    let budget = (ctx.memory_mb << 20) / 2;
    let inner: Box<dyn Iterator<Item = Result<WholeFeature>> + Send> = if ds.kind == GeomKind::Line
    {
        let mut lines = Sorter::<LineRec>::new(&work, budget);
        each_unit(
            &mapper,
            &plan,
            |m| Ok(m.lines),
            |batch| batch.into_iter().try_for_each(|l| lines.push(l)),
        )?;
        let path = work.join(WorkFile::Lines.name());
        lines.finish(&path)?;
        Box::new(Strokes {
            lines: RunReader::open(&path)?.peekable(),
            ready: Vec::new().into_iter(),
            ds,
            classes: plan.classes(ds).to_vec(),
            settings: ctx.settings.clone(),
        })
    } else {
        let shared = is_shared(&ctx.settings.limits, ds);
        let mut sink = WholeSink::new(&work, &[(code, ds)], budget)?;
        each_unit(
            &mapper,
            &plan,
            |m| Ok(WholeSink::split(m.whole, |_| Some(code), shared)),
            |out| sink.push(out),
        )?;
        sink.finish()?;
        let junctions = work.join(WorkFile::Junctions.name());
        if shared {
            crate::shared::junctions(&work, &[(code, ds)], budget)?;
        } else {
            RunWriter::<JunctionMark>::create(&junctions)?.finish()?;
        }
        Box::new(Kept {
            whole: RunReader::open(&work.join(WorkFile::Whole(ds).name()))?,
            marks: RunReader::open(&junctions)?.peekable(),
            code,
            row: 0,
            limits: ctx.settings.limits.clone(),
        })
    };
    Ok(WholeFeatures { inner, work })
}

pub struct WholeFeatures {
    inner: Box<dyn Iterator<Item = Result<WholeFeature>> + Send>,
    work: PathBuf,
}

impl Iterator for WholeFeatures {
    type Item = Result<WholeFeature>;

    fn next(&mut self) -> Option<Result<WholeFeature>> {
        self.inner.next()
    }
}

impl Drop for WholeFeatures {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.work);
    }
}

// Polygons and points: whole features in row order with their junctions, kept one at a time.
struct Kept {
    whole: RunReader<WholeFeature>,
    marks: Peekable<RunReader<JunctionMark>>,
    code: u8,
    row: u64,
    limits: Limits,
}

impl Kept {
    fn step(&mut self) -> Result<Option<WholeFeature>> {
        let Some(mut wf) = self.whole.next().transpose()? else {
            return Ok(None);
        };
        let marks = marks_of(&mut self.marks, self.code, self.row)?;
        self.row += 1;
        keep_feature(&mut wf, &marks, &self.limits);
        Ok(Some(wf))
    }
}

impl Iterator for Kept {
    type Item = Result<WholeFeature>;

    fn next(&mut self) -> Option<Result<WholeFeature>> {
        self.step().transpose()
    }
}

// Lines: the strokes of one join cell at a time.
struct Strokes {
    lines: Peekable<RunReader<LineRec>>,
    ready: std::vec::IntoIter<WholeFeature>,
    ds: DatasetId,
    classes: Vec<ClassKey>,
    settings: IngestSettings,
}

impl Strokes {
    fn step(&mut self) -> Result<Option<WholeFeature>> {
        loop {
            if let Some(f) = self.ready.next() {
                return Ok(Some(f));
            }
            let Some(first) = self.lines.next().transpose()? else {
                return Ok(None);
            };
            let cell = first.join_cell;
            let mut group = vec![first];
            while let Some(l) = next_if(&mut self.lines, |l| l.join_cell == cell)? {
                group.push(l);
            }
            let mut out = Vec::new();
            crate::strokes::cell_strokes(self.ds, &group, &self.classes, &self.settings, &mut out);
            self.ready = out.into_iter();
        }
    }
}

impl Iterator for Strokes {
    type Item = Result<WholeFeature>;

    fn next(&mut self) -> Option<Result<WholeFeature>> {
        self.step().transpose()
    }
}

// One Parquet file of the source, read through `Handle`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SourceFile {
    pub ty: OvertureType,
    pub location: Location,
    pub bytes: u64,
    pub etag: Option<String>,
    // From STAC for a remote source; None when unknown.
    pub bbox: Option<Bbox>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Location {
    Local(PathBuf),
    Remote(String),
}

impl Location {
    pub fn name(&self) -> String {
        match self {
            Location::Local(path) => path.display().to_string(),
            Location::Remote(url) => url.clone(),
        }
    }
}

// Files of one type that may hold features in `bbox`; a remote source asks `remote::list_files`.
pub(crate) fn list_files(
    source: &Source,
    ty: OvertureType,
    bbox: Option<Bbox>,
) -> Result<Vec<SourceFile>> {
    let dir = match source {
        Source::Url(base) => return crate::remote::list_files(base, ty, bbox),
        Source::Dir(dir) => dir
            .join(format!("theme={}", ty.theme()))
            .join(format!("type={}", ty.name())),
    };
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut paths = Vec::new();
    for entry in fs::read_dir(&dir).map_err(io_error(&dir))? {
        let path = entry.map_err(io_error(&dir))?.path();
        if path.extension().is_some_and(|e| e == "parquet") {
            paths.push(path);
        }
    }
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let bytes = fs::metadata(&path).map_err(io_error(&path))?.len();
            Ok(SourceFile {
                ty,
                location: Location::Local(path),
                bytes,
                etag: None,
                bbox: None,
            })
        })
        .collect()
}

// A source file with its footer read once; each row group read takes its own handle.
pub(crate) struct OpenFile {
    file: SourceFile,
    meta: ArrowReaderMetadata,
}

impl OpenFile {
    pub fn open(file: &SourceFile) -> Result<OpenFile> {
        let meta = ArrowReaderMetadata::load(&Handle::open(file)?, ArrowReaderOptions::new())?;
        Ok(OpenFile {
            file: file.clone(),
            meta,
        })
    }

    pub fn row_groups(&self) -> usize {
        self.meta.metadata().num_row_groups()
    }

    // Unknown statistics keep the row group.
    pub fn overlaps(&self, rg: usize, bbox: &Bbox) -> bool {
        let rg = self.meta.metadata().row_group(rg);
        let stat = |name: &str, max: bool| -> Option<f64> {
            let col = rg
                .columns()
                .iter()
                .find(|c| c.column_path().string() == name)?;
            match col.statistics()? {
                Statistics::Double(s) => if max { s.max_opt() } else { s.min_opt() }.copied(),
                Statistics::Float(s) => {
                    if max { s.max_opt() } else { s.min_opt() }.map(|v| f64::from(*v))
                }
                _ => None,
            }
        };
        let outside = stat("bbox.xmin", false).is_some_and(|v| v > bbox.max_lon)
            || stat("bbox.xmax", true).is_some_and(|v| v < bbox.min_lon)
            || stat("bbox.ymin", false).is_some_and(|v| v > bbox.max_lat)
            || stat("bbox.ymax", true).is_some_and(|v| v < bbox.min_lat);
        !outside
    }

    // Whether a dotted attribute path exists in the file's schema.
    pub fn has_path(&self, path: &str) -> bool {
        let mut parts = path.split('.');
        let Some(root) = parts
            .next()
            .and_then(|r| self.meta.schema().field_with_name(r).ok())
        else {
            return false;
        };
        let mut array = new_empty_array(root.data_type());
        for part in parts {
            match child(array.as_ref(), part) {
                Some(next) => array = next.clone(),
                None => return false,
            }
        }
        true
    }

    // Record batches of one row group, with only the named root columns that exist.
    pub fn read(
        &self,
        rg: usize,
        roots: &[&str],
    ) -> Result<impl Iterator<Item = Result<RecordBatch>> + use<'_>> {
        let schema = self.meta.parquet_schema();
        let indices = schema
            .root_schema()
            .get_fields()
            .iter()
            .enumerate()
            .filter(|(_, f)| roots.contains(&f.name()))
            .map(|(i, _)| i);
        let mask = ProjectionMask::roots(schema, indices);
        let handle = Handle::open(&self.file)?;
        let reader = ParquetRecordBatchReaderBuilder::new_with_metadata(handle, self.meta.clone())
            .with_projection(mask)
            .with_row_groups(vec![rg])
            .with_batch_size(BATCH_ROWS)
            .build()?;
        Ok(reader.map(|batch| {
            batch.map_err(|e| IngestError::Source(format!("{}: {e}", self.file.location.name())))
        }))
    }
}

// The one handle type parquet reads a source file through: a local file, or a remote one by range
// requests (two for the footer).
pub(crate) enum Handle {
    Local(File),
    Remote(HttpFile),
}

impl Handle {
    fn open(file: &SourceFile) -> Result<Handle> {
        Ok(match &file.location {
            Location::Local(path) => Handle::Local(File::open(path).map_err(io_error(path))?),
            Location::Remote(url) => Handle::Remote(HttpFile::new(url, file.bytes)),
        })
    }
}

impl Length for Handle {
    fn len(&self) -> u64 {
        match self {
            Handle::Local(f) => f.len(),
            Handle::Remote(h) => h.len,
        }
    }
}

impl ChunkReader for Handle {
    type T = Box<dyn Read + Send>;

    fn get_read(&self, start: u64) -> parquet::errors::Result<Self::T> {
        Ok(match self {
            Handle::Local(f) => Box::new(f.get_read(start)?),
            Handle::Remote(h) => Box::new(h.reader(start).map_err(remote_error)?),
        })
    }

    fn get_bytes(&self, start: u64, length: usize) -> parquet::errors::Result<Bytes> {
        match self {
            Handle::Local(f) => f.get_bytes(start, length),
            Handle::Remote(h) => h.read(start, length).map(Bytes::from).map_err(remote_error),
        }
    }
}

fn remote_error(e: IngestError) -> ParquetError {
    ParquetError::External(Box::new(e))
}

fn child<'a>(array: &'a dyn Array, name: &str) -> Option<&'a ArrayRef> {
    if let Some(s) = array.as_struct_opt() {
        return s.column_by_name(name);
    }
    let (values, _) = list_at(array, None)?;
    child(values, name)
}

// The values array of a list column, and the element range of `row` when given.
fn list_at(array: &dyn Array, row: Option<usize>) -> Option<(&dyn Array, Range<usize>)> {
    if let Some(l) = array.as_list_opt::<i32>() {
        let o = l.value_offsets();
        let span = row.map_or(0..0, |r| o[r] as usize..o[r + 1] as usize);
        return Some((l.values().as_ref(), span));
    }
    let l = array.as_list_opt::<i64>()?;
    let o = l.value_offsets();
    let span = row.map_or(0..0, |r| o[r] as usize..o[r + 1] as usize);
    Some((l.values().as_ref(), span))
}

pub(crate) fn str_at(array: &dyn Array, row: usize) -> Option<&str> {
    if array.is_null(row) {
        return None;
    }
    if let Some(a) = array.as_string_opt::<i32>() {
        return Some(a.value(row));
    }
    if let Some(a) = array.as_string_opt::<i64>() {
        return Some(a.value(row));
    }
    if let Some(a) = array.as_string_view_opt() {
        return Some(a.value(row));
    }
    let d = array.as_any_dictionary_opt()?;
    let key = usize::try_from(int_at(d.keys(), row)?).ok()?;
    str_at(d.values().as_ref(), key)
}

pub(crate) fn bytes_at(array: &dyn Array, row: usize) -> Option<&[u8]> {
    if array.is_null(row) {
        return None;
    }
    if let Some(a) = array.as_binary_opt::<i32>() {
        return Some(a.value(row));
    }
    if let Some(a) = array.as_binary_opt::<i64>() {
        return Some(a.value(row));
    }
    array.as_binary_view_opt().map(|a| a.value(row))
}

fn int_at(array: &dyn Array, row: usize) -> Option<i64> {
    if array.is_null(row) {
        return None;
    }
    macro_rules! signed {
        ($($t:ty),*) => {$(
            if let Some(a) = array.as_primitive_opt::<$t>() {
                return Some(i64::from(a.value(row)));
            }
        )*};
    }
    signed!(
        Int64Type, Int32Type, Int16Type, Int8Type, UInt32Type, UInt16Type, UInt8Type
    );
    array
        .as_primitive_opt::<UInt64Type>()
        .and_then(|a| i64::try_from(a.value(row)).ok())
}

fn float_at(array: &dyn Array, row: usize) -> Option<f64> {
    if array.is_null(row) {
        return None;
    }
    if let Some(a) = array.as_primitive_opt::<Float64Type>() {
        return Some(a.value(row));
    }
    if let Some(a) = array.as_primitive_opt::<Float32Type>() {
        return Some(f64::from(a.value(row)));
    }
    int_at(array, row).map(|v| v as f64)
}

// Follows struct fields; None when a step is missing or null.
fn descend<'a>(mut array: &'a dyn Array, row: usize, path: &[String]) -> Option<&'a dyn Array> {
    for name in path {
        if array.is_null(row) {
            return None;
        }
        array = array.as_struct_opt()?.column_by_name(name)?.as_ref();
    }
    (!array.is_null(row)).then_some(array)
}

// Strings at `path`, through structs and lists; false when nothing non-null was reached.
fn strings(array: &dyn Array, row: usize, path: &[String], out: &mut Vec<String>) -> bool {
    if array.is_null(row) {
        return false;
    }
    if let Some((values, range)) = list_at(array, Some(row)) {
        if path.is_empty() {
            out.extend(range.filter_map(|i| str_at(values, i)).map(str::to_owned));
            return true;
        }
        let mut any = false;
        for i in range {
            any |= strings(values, i, path, out);
        }
        return any;
    }
    match path.split_first() {
        None => str_at(array, row).map(|s| out.push(s.to_owned())).is_some(),
        Some((name, rest)) => array
            .as_struct_opt()
            .and_then(|s| s.column_by_name(name))
            .is_some_and(|c| strings(c.as_ref(), row, rest, out)),
    }
}

fn string_map(array: &dyn Array, row: usize) -> Option<AttrValue> {
    let m = array.as_map_opt()?;
    let o = m.value_offsets();
    let (keys, values) = (m.keys().as_ref(), m.values().as_ref());
    let pairs = (o[row] as usize..o[row + 1] as usize)
        .filter_map(|i| Some((str_at(keys, i)?.to_owned(), str_at(values, i)?.to_owned())))
        .collect();
    Some(AttrValue::StrMap(pairs))
}

// One attribute value of a row; ranged kinds have no whole-row value.
pub(crate) fn attr_value(
    root: &dyn Array,
    row: usize,
    path: &[String],
    kind: AttrKind,
) -> Option<AttrValue> {
    if kind == AttrKind::StringList {
        let mut list = Vec::new();
        return strings(root, row, path, &mut list).then_some(AttrValue::StrList(list));
    }
    let leaf = descend(root, row, path)?;
    match kind {
        AttrKind::Bool => leaf.as_boolean_opt().map(|a| AttrValue::Bool(a.value(row))),
        AttrKind::Int => int_at(leaf, row).map(AttrValue::Int),
        AttrKind::Float => float_at(leaf, row).map(AttrValue::Float),
        AttrKind::String => str_at(leaf, row).map(|s| AttrValue::Str(s.to_owned())),
        AttrKind::StringMap => string_map(leaf, row),
        AttrKind::StringList | AttrKind::Flags | AttrKind::RulesInt | AttrKind::RulesString => None,
    }
}

// The values of a range attribute along a line, each with its `between` extent.
pub(crate) fn ranged_values(
    root: &dyn Array,
    row: usize,
    path: &[String],
    kind: AttrKind,
    attr: u16,
    out: &mut Vec<RangedValue>,
) {
    let field = match kind {
        AttrKind::Flags => "values",
        AttrKind::RulesInt | AttrKind::RulesString => "value",
        _ => {
            if let Some(value) = attr_value(root, row, path, kind) {
                out.push(RangedValue {
                    attr,
                    between: None,
                    value,
                });
            }
            return;
        }
    };
    let Some((items, range)) = descend(root, row, path).and_then(|a| list_at(a, Some(row))) else {
        return;
    };
    let Some(items) = items.as_struct_opt() else {
        return;
    };
    let (Some(values), between) = (items.column_by_name(field), items.column_by_name("between"))
    else {
        return;
    };
    for i in range.filter(|&i| !items.is_null(i)) {
        let value = match kind {
            AttrKind::Flags => {
                let mut flags = Vec::new();
                strings(values.as_ref(), i, &[], &mut flags).then_some(AttrValue::StrList(flags))
            }
            AttrKind::RulesInt => int_at(values.as_ref(), i).map(AttrValue::Int),
            _ => str_at(values.as_ref(), i).map(|s| AttrValue::Str(s.to_owned())),
        };
        let Some(value) = value else { continue };
        let between = between.and_then(|b| {
            let (v, r) = list_at(b.as_ref(), Some(i))?;
            let v = v.as_primitive_opt::<Float64Type>()?;
            (r.len() == 2 && !b.is_null(i)).then(|| [v.value(r.start), v.value(r.start + 1)])
        });
        out.push(RangedValue {
            attr,
            between,
            value,
        });
    }
}

// A decoded WKB geometry in lon/lat: parts are rings, lines or single points; polygons index parts.
#[derive(Clone, Debug, Default)]
pub(crate) struct Geometry {
    pub kind: Option<GeomKind>,
    pub xy: Vec<[f64; 2]>,
    pub parts: Vec<Range<usize>>,
    pub polygons: Vec<Range<usize>>,
}

impl Geometry {
    // False for anything but finite (Multi)Point, (Multi)LineString and (Multi)Polygon.
    pub fn decode(&mut self, mut wkb: &[u8]) -> bool {
        self.kind = None;
        self.xy.clear();
        self.parts.clear();
        self.polygons.clear();
        self.geometry(&mut wkb, None).is_some()
            && wkb.is_empty()
            && self.xy.iter().flatten().all(|v| v.is_finite())
    }

    pub fn intersects(&self, bbox: &Bbox) -> bool {
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for &[x, y] in &self.xy {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        x0 <= bbox.max_lon && x1 >= bbox.min_lon && y0 <= bbox.max_lat && y1 >= bbox.min_lat
    }

    fn geometry(&mut self, input: &mut &[u8], expect: Option<u32>) -> Option<()> {
        let little = match take_u8(input)? {
            0 => false,
            1 => true,
            _ => return None,
        };
        let mut code = read_u32(input, little)?;
        let mut dims = 2;
        if code & 0x2000_0000 != 0 {
            read_u32(input, little)?;
        }
        dims += usize::from(code & 0x8000_0000 != 0) + usize::from(code & 0x4000_0000 != 0);
        code &= 0x0fff_ffff;
        dims += match code / 1000 {
            1 | 2 => 1,
            3 => 2,
            _ => 0,
        };
        let base = code % 1000;
        if expect.is_some_and(|e| e != base) {
            return None;
        }
        let kind = match base {
            1 | 4 => GeomKind::Point,
            2 | 5 => GeomKind::Line,
            3 | 6 => GeomKind::Polygon,
            _ => return None,
        };
        if self.kind.is_some_and(|k| k != kind) {
            return None;
        }
        self.kind = Some(kind);
        match base {
            1 => {
                let start = self.xy.len();
                self.points(input, little, dims, 1)?;
                self.parts.push(start..self.xy.len());
            }
            2 => {
                let n = read_u32(input, little)? as usize;
                let start = self.xy.len();
                self.points(input, little, dims, n)?;
                self.parts.push(start..self.xy.len());
            }
            3 => {
                let rings = read_u32(input, little)? as usize;
                let first = self.parts.len();
                for _ in 0..rings {
                    let n = read_u32(input, little)? as usize;
                    let start = self.xy.len();
                    self.points(input, little, dims, n)?;
                    self.parts.push(start..self.xy.len());
                }
                self.polygons.push(first..self.parts.len());
            }
            _ => {
                let n = read_u32(input, little)?;
                for _ in 0..n {
                    self.geometry(input, Some(base - 3))?;
                }
            }
        }
        Some(())
    }

    fn points(&mut self, input: &mut &[u8], little: bool, dims: usize, n: usize) -> Option<()> {
        if n.checked_mul(dims * 8)? > input.len() {
            return None;
        }
        for _ in 0..n {
            let x = read_f64(input, little)?;
            let y = read_f64(input, little)?;
            for _ in 2..dims {
                read_f64(input, little)?;
            }
            self.xy.push([x, y]);
        }
        Some(())
    }
}

fn take_u8(input: &mut &[u8]) -> Option<u8> {
    let (first, rest) = input.split_first()?;
    *input = rest;
    Some(*first)
}

fn read_u32(input: &mut &[u8], little: bool) -> Option<u32> {
    let b = crate::runs::take::<4>(input).ok()?;
    Some(if little {
        u32::from_le_bytes(b)
    } else {
        u32::from_be_bytes(b)
    })
}

fn read_f64(input: &mut &[u8], little: bool) -> Option<f64> {
    let b = crate::runs::take::<8>(input).ok()?;
    Some(if little {
        f64::from_le_bytes(b)
    } else {
        f64::from_be_bytes(b)
    })
}
