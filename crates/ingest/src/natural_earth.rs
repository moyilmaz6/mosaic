// Natural Earth 5.1.2, public domain (https://www.naturalearthdata.com/about/terms-of-use/)

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use kiln_core::report::Run;
use kiln_core::{Bbox, Counter, Counts, DatasetId, GersId, thread_cpu_s};
use kiln_expr::Type;
use kiln_overture::{NATURAL_EARTH_CLASSES, NE_PLACE};
use kiln_settings::AttrKind;
use kiln_store::{SourceFile, StoreBuilder};
use rayon::prelude::*;

use crate::chunk::{AttrColumn, Chunk, LineChunk};
use crate::map::{self, LineState, Scratch};
use crate::plan::{LineDataset, MappedDataset, NaturalEarthPlan};
use crate::rejoin::{self, CutEnd};
use crate::remote::{fetch_held, pinned};
use crate::shapefile::{Record, Shape, Shapefile};
use crate::{
    Clock, IngestCtx, IngestError, Result, Shard, Stage, StageTimes, strokes, write_plain, zip,
};

const KEY: &str = "natural_earth";
const PLACES: &str = "10m/cultural/ne_10m_populated_places.zip";
const MARINE: &str = "10m/physical/ne_10m_geography_marine_polys.zip";
const REGIONS: &str = "10m/physical/ne_10m_geography_regions_polys.zip";
const LAKES: &str = "10m/physical/ne_10m_lakes.zip";
const RIVERS: &str = "10m/physical/ne_10m_rivers_lake_centerlines.zip";
// Each archive and the BLAKE3 hash of its bytes.
const FILES: [(&str, &str); 5] = [
    (
        PLACES,
        "7111956beaa2079d24b928db078598cb381f796489a0b2779a77f3192fd8dc8d",
    ),
    (
        MARINE,
        "2c93d520851ca2a8a7515b492772300389913110d66e45692b80ae7bff582d4f",
    ),
    (
        REGIONS,
        "dea4dfa9438703146a10611a275266de86bf820f206e32c2b6dba03571e7adf5",
    ),
    (
        LAKES,
        "10e9fb98c7be42f3b075bb52d13eb6b74621a3f71cba05239dbfa6e8cb0773ec",
    ),
    (
        RIVERS,
        "2a5def415e8de8e16185dc6b26c014066367b6ee4ade3cac51be2cdc1b166096",
    ),
];
// The polygon files by their number in a feature's id; only the lakes' polygons are stored.
const POLYGON_FILES: [(u32, &str); 3] = [(1, MARINE), (2, REGIONS), (3, LAKES)];
const LAKES_FILE: u32 = 3;
const RIVERS_FILE: u32 = 4;
const FILE_LIMIT: u64 = 16 << 20;
const RUN: usize = 256;
const SHARD: &str = "0000-0000";

const PLACE_FIELDS: [&str; 5] = ["WIKIDATAID", "MIN_ZOOM", "POP_MAX", "SCALERANK", "NAME"];
// The fields read before the names: the class, the name, `scalerank`, `min_label`; the lakes and rivers have
// `min_zoom` after the names.
const LABEL_FIELDS: [&str; 4] = ["featurecla", "name", "scalerank", "min_label"];
const MIN_ZOOM: &str = "min_zoom";
// Each `name_xx` field and the language tag its value is stored under in `names.common`.
const LANGUAGES: [(&str, &str); 26] = [
    ("name_ar", "ar"),
    ("name_bn", "bn"),
    ("name_de", "de"),
    ("name_el", "el"),
    ("name_en", "en"),
    ("name_es", "es"),
    ("name_fa", "fa"),
    ("name_fr", "fr"),
    ("name_he", "he"),
    ("name_hi", "hi"),
    ("name_hu", "hu"),
    ("name_id", "id"),
    ("name_it", "it"),
    ("name_ja", "ja"),
    ("name_ko", "ko"),
    ("name_nl", "nl"),
    ("name_pl", "pl"),
    ("name_pt", "pt"),
    ("name_ru", "ru"),
    ("name_sv", "sv"),
    ("name_tr", "tr"),
    ("name_uk", "uk"),
    ("name_ur", "ur"),
    ("name_vi", "vi"),
    ("name_zh", "zh-Hans"),
    ("name_zht", "zh-Hant"),
];
// The scalerank at or under which a place no row took is named in the note.
const NOTED_SCALERANK: f64 = 2.0;

// Fetches the five archives not yet held in `dir`, checking that each is the pinned one and opens.
pub fn fetch_natural_earth(base: &str, dir: &Path, run: &mut Run) -> Result<()> {
    let _stage = run.stage("ingest.natural_earth.fetch");
    let paths = FILES.map(|(path, _)| path);
    let fetched = fetch_held(KEY, base, &paths, dir, FILE_LIMIT, |files| {
        for (path, bytes) in paths.into_iter().zip(files) {
            pin(path, bytes)?;
            let archive = Archive::read(path, bytes)?;
            match path {
                PLACES => archive.open(Shape::Point, &PLACE_FIELDS),
                RIVERS => archive.open(Shape::Line, &fields(true)),
                _ => archive.open(Shape::Polygon, &fields(path == LAKES)),
            }
            .map_err(|e| format!("{}: {e}", file_name(path)))?;
        }
        Ok(())
    })?;
    run.add_note(format!(
        "natural_earth: {} fetched ({} bytes), {} held, from {}",
        fetched.files,
        fetched.bytes,
        FILES.len() - fetched.files,
        base.trim_end_matches('/')
    ));
    Ok(())
}

// The index in `NE_PLACE` and the stored kind of a Natural Earth place column.
pub(crate) fn place_column(name: &str) -> Option<(u8, AttrKind)> {
    let i = NE_PLACE.iter().position(|(n, _)| *n == name)?;
    let kind = match NE_PLACE[i].1 {
        Type::Int => AttrKind::Int,
        _ => AttrKind::Float,
    };
    Some((i as u8, kind))
}

// Natural Earth's populated places with a Wikidata id, by its number.
pub(crate) struct Places {
    by_id: HashMap<u64, Place>,
    pub source: SourceFile,
}

pub(crate) struct Place {
    pub min_zoom: Option<f64>,
    // Above 0.
    pub pop_max: Option<i64>,
    scalerank: Option<f64>,
    name: String,
    number: u32,
    at: (f64, f64),
    matched: AtomicBool,
}

impl Place {
    // Lower scalerank, then lower record number, wins a shared id.
    fn order(&self) -> (f64, u32) {
        (self.scalerank.unwrap_or(f64::INFINITY), self.number)
    }
}

impl Places {
    pub fn load(dir: &Path) -> Result<Places> {
        let (zip, source) = read(dir, PLACES)?;
        let refused = refused(dir, PLACES);
        let archive = Archive::read(PLACES, &zip).map_err(&refused)?;
        let file = archive
            .open(Shape::Point, &PLACE_FIELDS)
            .map_err(&refused)?;
        let mut by_id: HashMap<u64, Place> = HashMap::with_capacity(file.len());
        for record in file.records() {
            let record = record.map_err(&refused)?;
            let Some(text) = record.text(0) else {
                continue;
            };
            let id = qid(text.as_bytes()).ok_or_else(|| {
                refused(format!(
                    ".dbf record {}: WIKIDATAID {text:?} is not Q and digits",
                    record.number
                ))
            })?;
            let place = Place {
                min_zoom: record.number(1),
                pop_max: record
                    .number(2)
                    .filter(|&p| p > 0.0 && p < 9.2e18)
                    .map(|p| p as i64),
                scalerank: record.number(3),
                name: record.text(4).unwrap_or_default().to_owned(),
                number: record.number,
                at: record.point(),
                matched: AtomicBool::new(false),
            };
            match by_id.get(&id) {
                Some(held) if held.order() <= place.order() => {}
                _ => {
                    by_id.insert(id, place);
                }
            }
        }
        Ok(Places { by_id, source })
    }

    // The place of Wikidata id `id`, marked as matched.
    pub fn get(&self, id: &[u8]) -> Option<&Place> {
        let place = self.by_id.get(&qid(id)?)?;
        if !place.matched.load(Ordering::Relaxed) {
            place.matched.store(true, Ordering::Relaxed);
        }
        Some(place)
    }

    // The places inside `bbox` that a row took, and the important ones none took.
    pub fn note(&self, bbox: Option<Bbox>) -> String {
        let inside = |(lon, lat): (f64, f64)| {
            bbox.is_none_or(|b| {
                b.min_lon <= lon && lon <= b.max_lon && b.min_lat <= lat && lat <= b.max_lat
            })
        };
        let places: Vec<&Place> = self.by_id.values().filter(|p| inside(p.at)).collect();
        let total = places.len();
        let matched = places
            .iter()
            .filter(|p| p.matched.load(Ordering::Relaxed))
            .count();
        let mut missed: Vec<&Place> = places
            .into_iter()
            .filter(|p| !p.matched.load(Ordering::Relaxed))
            .filter(|p| p.scalerank.is_some_and(|r| r <= NOTED_SCALERANK))
            .collect();
        missed.sort_by(|a, b| {
            let (a, b) = (a.order(), b.order());
            a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
        });
        let names: Vec<&str> = missed.iter().map(|p| p.name.as_str()).collect();
        let names = if names.is_empty() {
            "none".to_owned()
        } else {
            names.join(", ")
        };
        format!(
            "natural_earth places: {matched} of {total} ids matched; unmatched at scalerank {NOTED_SCALERANK} or less: {names}"
        )
    }
}

pub(crate) struct Written {
    pub shards: Vec<(DatasetId, Shard)>,
    pub times: StageTimes,
    pub sources: Vec<SourceFile>,
}

// What a stored attribute of a Natural Earth dataset is read from.
#[derive(Clone, Copy)]
enum Column {
    Primary,
    Common,
    Scalerank,
    MinLabel,
    MinZoom,
}

// The polygons as one shard of `polygon` (the lakes) and of `label` (every named polygon), each when held; the
// rivers as the line shards of `line`, when held.
pub(crate) fn write(
    ctx: &IngestCtx,
    plan: &NaturalEarthPlan,
    builder: &StoreBuilder,
    run: &Run,
) -> Result<Written> {
    let clock = Clock::new(0);
    let mut written = Written {
        shards: Vec::new(),
        times: StageTimes::new(),
        sources: Vec::new(),
    };
    if plan.polygon.is_some() || plan.label.is_some() {
        write_polygons(ctx, plan, builder, &clock, &mut written)?;
    }
    if let Some(line) = &plan.line {
        write_lines(ctx, line, builder, &clock, run, &mut written)?;
    }
    written.times = clock.into_times();
    Ok(written)
}

fn write_polygons(
    ctx: &IngestCtx,
    plan: &NaturalEarthPlan,
    builder: &StoreBuilder,
    clock: &Clock,
    out: &mut Written,
) -> Result<()> {
    let dir = &ctx.opts.natural_earth;
    let (polygon, label) = (plan.polygon.as_ref(), plan.label.as_ref());
    let ds = polygon
        .or(label)
        .expect("Natural Earth is written for its polygons or its labels");
    let columns = columns(ds);
    let (mut polygons, mut labels) = (Vec::new(), Vec::new());
    for (file, path) in POLYGON_FILES {
        let stored = file == LAKES_FILE && polygon.is_some();
        if !stored && label.is_none() {
            continue;
        }
        let (zip, source) = read(dir, path)?;
        out.sources.push(source);
        let refused = refused(dir, path);
        let archive = Archive::read(path, &zip).map_err(&refused)?;
        let shapes = archive
            .open(Shape::Polygon, &fields(file == LAKES_FILE))
            .map_err(&refused)?;
        let records = shapes
            .records()
            .collect::<Result<Vec<_>, String>>()
            .map_err(&refused)?;
        let mapped = records
            .par_chunks(RUN)
            .map_init(Scratch::default, |s, run| {
                let cpu = thread_cpu_s();
                let chunks = map_polygons(ctx, ds, label.is_some(), &columns, file, run, s);
                clock.cpu(ds.id, Stage::Map, thread_cpu_s() - cpu);
                chunks
            })
            .collect::<Result<Vec<_>, String>>()
            .map_err(&refused)?;
        for (mut p, mut l) in mapped {
            if stored {
                polygons.push(p);
            } else {
                p.counts[Counter::ChunkBytes] = 0;
                l.counts += &p.counts;
            }
            labels.push(l);
        }
    }
    if let Some(polygon) = polygon {
        let shard = write_plain(ctx, builder, clock, polygon, SHARD, &polygons)?;
        out.shards.push((polygon.id, shard));
    }
    if let Some(label) = label {
        let shard = write_plain(ctx, builder, clock, label, SHARD, &labels)?;
        out.shards.push((label.id, shard));
    }
    Ok(())
}

// The rivers joined into strokes as Overture's lines are: line shards of whole join cells, then strokes rejoined
// across them.
fn write_lines(
    ctx: &IngestCtx,
    line: &LineDataset,
    builder: &StoreBuilder,
    clock: &Clock,
    run: &Run,
    out: &mut Written,
) -> Result<()> {
    let dir = &ctx.opts.natural_earth;
    let id = line.ds.id;
    let (zip, source) = read(dir, RIVERS)?;
    out.sources.push(source);
    let refused = refused(dir, RIVERS);
    let archive = Archive::read(RIVERS, &zip).map_err(&refused)?;
    let shapes = archive.open(Shape::Line, &fields(true)).map_err(&refused)?;
    let records = shapes
        .records()
        .collect::<Result<Vec<_>, String>>()
        .map_err(&refused)?;
    let columns = columns(&line.ds);
    let chunks = records
        .par_chunks(RUN)
        .map_init(Scratch::default, |s, run| {
            let cpu = thread_cpu_s();
            let chunk = map_lines(ctx, line, &columns, run, s);
            clock.cpu(id, Stage::Map, thread_cpu_s() - cpu);
            chunk
        })
        .collect::<Result<Vec<LineChunk>, String>>()
        .map_err(&refused)?;
    let mut counts = Counts::default();
    chunks.iter().for_each(|c| counts += &c.counts);
    let hists: Vec<Vec<(u32, u64)>> = chunks.iter().map(strokes::histogram).collect();
    let hists: Vec<&[(u32, u64)]> = hists.iter().map(Vec::as_slice).collect();
    let cuts = strokes::cut(&hists, ctx.opts.settings.store.shard_bytes);
    let (mut shards, mut ends) = (Vec::with_capacity(cuts.len()), Vec::new());
    for (k, cut) in (0u32..).zip(&cuts) {
        let mine = cut.rgs.iter().map(|&i| chunks[i].clone()).collect();
        let w = strokes::run(
            ctx,
            line,
            mine,
            cut.joins.clone(),
            &cut.name,
            builder,
            clock,
        )?;
        let (_, shard) = w
            .shards
            .into_iter()
            .find(|(d, _)| *d == id)
            .expect("strokes write the line dataset's shard");
        shards.push(shard);
        let cut_ends = w.cut_ends.into_iter().filter(|(d, _)| *d == id);
        ends.extend(
            cut_ends
                .flat_map(|(_, e)| e)
                .map(|e| CutEnd { shard: k, ..e }),
        );
    }
    let limits = &ctx.opts.settings.limits;
    let r = rejoin::rejoin(
        &mut ends,
        kiln_math::cos(limits.stroke_max_deflection_deg.to_radians()),
    );
    for (shard, base, delta) in rejoin::patch(builder, id, &cuts, &r)? {
        let (_, entry, check) = &mut shards[shard as usize];
        entry.as_mut().expect("a patched shard was written").base = base;
        *check = check.wrapping_add(delta);
    }
    counts[Counter::StrokesRejoined] += r.rejoined;
    counts[Counter::LineBorderEnds] += r.unpaired;
    run.add_note(format!(
        "{id}: {} join-cell cuts, {} strokes rejoined, {} border ends unpaired",
        counts[Counter::LineCuts],
        r.rejoined,
        r.unpaired
    ));
    out.shards.extend(shards.into_iter().map(|s| (id, s)));
    out.shards.push((id, (counts, None, 0)));
    Ok(())
}

// The stored attributes of `ds` by what each is read from.
fn columns(ds: &MappedDataset) -> Vec<Option<Column>> {
    ds.attrs
        .iter()
        .map(|a| match a.dotted().as_str() {
            "names.primary" => Some(Column::Primary),
            "names.common" => Some(Column::Common),
            "scalerank" => Some(Column::Scalerank),
            "min_label" => Some(Column::MinLabel),
            "min_zoom" => Some(Column::MinZoom),
            _ => None,
        })
        .collect()
}

// The class of a record's `featurecla`, refused when unknown; None when the dataset's `where` drops it.
fn class_kept(ds: &MappedDataset, record: &Record) -> Result<Option<&'static str>, String> {
    let featurecla = record.text(0).unwrap_or_default();
    let class = class_of(featurecla).ok_or_else(|| {
        format!(
            ".dbf record {}: featurecla {featurecla:?} is not one of {}",
            record.number,
            NATURAL_EARTH_CLASSES.join(", ")
        )
    })?;
    let dropped = ds
        .filter
        .as_ref()
        .is_some_and(|f| !f.keep(Some(class.as_bytes()), None));
    Ok((!dropped).then_some(class))
}

// One run of polygon records: the polygon chunk and the label chunk, empty when labels are off.
fn map_polygons(
    ctx: &IngestCtx,
    ds: &MappedDataset,
    labelled: bool,
    columns: &[Option<Column>],
    file: u32,
    records: &[Record],
    s: &mut Scratch,
) -> Result<(Chunk, Chunk), String> {
    let limits = &ctx.opts.settings.limits;
    let mut chunk = Chunk::new(&ds.attrs, records.len(), 0);
    let mut label = Chunk::new(&ds.attrs, 0, 0);
    for (local, record) in (0u32..).zip(records) {
        chunk.counts[Counter::FeaturesRead] += 1;
        let Some(class) = class_kept(ds, record)? else {
            chunk.counts[Counter::DroppedFiltered] += 1;
            continue;
        };
        s.wkb.polygons(record.polygons());
        if ctx.opts.bbox.is_some_and(|b| !s.wkb.intersects(&b)) {
            chunk.counts[Counter::DroppedOutsideExtent] += 1;
            continue;
        }
        if !map::clean(&mut s.wkb, &mut s.rings, &mut s.polygons) {
            chunk.counts[Counter::DroppedDegenerate] += 1;
            continue;
        }
        let code = chunk
            .classes
            .code([None, Some(class.as_bytes())])
            .ok_or("more than 65535 classes in a run")?;
        let id = GersId(u128::from(file) << 32 | u128::from(record.number));
        let named = labelled && record.text(1).is_some();
        map::polygon_feature(
            limits,
            ds.simplify,
            &mut chunk,
            s,
            None,
            named.then_some(&mut label),
            local,
            id,
            code,
        );
        let i = chunk.features.len() - 1;
        put_attrs(&mut chunk.attrs, i, columns, record, file);
        if named {
            let i = label.features.len() - 1;
            put_attrs(&mut label.attrs, i, columns, record, file);
        }
    }
    label.classes = chunk.classes.clone();
    for c in [&mut chunk, &mut label] {
        let words = c.features.len().div_ceil(64);
        c.attrs.iter_mut().for_each(|a| a.valid.resize(words, 0));
        c.counts[Counter::ChunkBytes] = c.bytes();
    }
    Ok((chunk, label))
}

// One run of river records as line rows, each record's parts its lines.
fn map_lines(
    ctx: &IngestCtx,
    line: &LineDataset,
    columns: &[Option<Column>],
    records: &[Record],
    s: &mut Scratch,
) -> Result<LineChunk, String> {
    let join = ctx.opts.settings.limits.stroke_join_level;
    let mut state = LineState::new(line, records.len());
    for record in records {
        state.chunk.counts[Counter::FeaturesRead] += 1;
        let Some(class) = class_kept(&line.ds, record)? else {
            state.chunk.counts[Counter::DroppedFiltered] += 1;
            continue;
        };
        s.wkb.lines(record.lines());
        if ctx.opts.bbox.is_some_and(|b| !s.wkb.intersects(&b)) {
            state.chunk.counts[Counter::DroppedOutsideExtent] += 1;
            continue;
        }
        if (0..s.wkb.rings.len()).all(|k| s.wkb.part(k).len() < 2) {
            state.chunk.counts[Counter::DroppedDegenerate] += 1;
            continue;
        }
        let code = state
            .chunk
            .classes
            .code([None, Some(class.as_bytes())])
            .ok_or("more than 65535 classes in a run")?;
        let id = GersId(u128::from(RIVERS_FILE) << 32 | u128::from(record.number));
        state.push(s, id, code, join);
        let row = state.rows as usize - 1;
        put_attrs(&mut state.attrs, row, columns, record, RIVERS_FILE);
    }
    Ok(state.finish(s))
}

// The record's values as row `i` of the columns. Only the lakes and rivers have `min_zoom`; a
// lake is named by `name` alone, as its `name_xx` values drop the word for lake.
fn put_attrs(
    cols: &mut [AttrColumn],
    i: usize,
    columns: &[Option<Column>],
    record: &Record,
    file: u32,
) {
    for (column, col) in columns.iter().zip(cols) {
        match column {
            Some(Column::Primary) => {
                if let Some(name) = record.text(1) {
                    col.put_str(i, name.as_bytes());
                }
            }
            Some(Column::Common) if file != LAKES_FILE => {
                let names = LANGUAGES.iter().enumerate().filter_map(|(k, &(_, tag))| {
                    Some((
                        tag.as_bytes(),
                        record.text(LABEL_FIELDS.len() + k)?.as_bytes(),
                    ))
                });
                if names.clone().next().is_some() {
                    col.put_map(i, names);
                }
            }
            Some(Column::Scalerank) => {
                if let Some(n) = record.number(2) {
                    col.put_int(i, n as i64);
                }
            }
            Some(Column::MinLabel) => {
                if let Some(n) = record.number(3) {
                    col.put_float(i, n);
                }
            }
            Some(Column::MinZoom) => {
                let at = LABEL_FIELDS.len() + LANGUAGES.len();
                if matches!(file, LAKES_FILE | RIVERS_FILE)
                    && let Some(n) = record.number(at)
                {
                    col.put_float(i, n);
                }
            }
            Some(Column::Common) | None => {}
        }
    }
}

// The class of a `featurecla`: lower case, with `/`, space and `-` as `_`, parentheses dropped.
fn class_of(featurecla: &str) -> Option<&'static str> {
    let normal: Vec<u8> = (featurecla.bytes())
        .filter_map(|b| match b {
            b'(' | b')' => None,
            b'/' | b' ' | b'-' => Some(b'_'),
            b => Some(b.to_ascii_lowercase()),
        })
        .collect();
    NATURAL_EARTH_CLASSES
        .iter()
        .copied()
        .find(|c| c.as_bytes() == normal)
}

// The fields read of a label or line file, `min_zoom` last where the file has it.
fn fields(min_zoom: bool) -> Vec<&'static str> {
    LABEL_FIELDS
        .into_iter()
        .chain(LANGUAGES.iter().map(|&(field, _)| field))
        .chain(min_zoom.then_some(MIN_ZOOM))
        .collect()
}

// A Wikidata item id, `Q` and digits, as its number.
fn qid(id: &[u8]) -> Option<u64> {
    let digits = id.strip_prefix(b"Q")?;
    if digits.is_empty() || digits.len() > 18 || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(digits.iter().fold(0, |n, &d| n * 10 + u64::from(d - b'0')))
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn read(dir: &Path, path: &str) -> Result<(Vec<u8>, SourceFile)> {
    let at = dir.join(file_name(path));
    let bytes = fs::read(&at).map_err(|e| IngestError::Source {
        key: KEY,
        at: at.display().to_string(),
        message: format!("{e}; `[ingest] {KEY}` names the base URL it is fetched from"),
    })?;
    pin(path, &bytes).map_err(refused(dir, path))?;
    let source = SourceFile {
        path: at.display().to_string(),
        bytes: bytes.len() as u64,
    };
    Ok((bytes, source))
}

fn pin(path: &str, bytes: &[u8]) -> Result<(), String> {
    let (_, want) = FILES
        .into_iter()
        .find(|&(p, _)| p == path)
        .expect("every archive read is in `FILES`");
    pinned(file_name(path), bytes, want)
}

fn refused(dir: &Path, path: &str) -> impl Fn(String) -> IngestError {
    let at = dir.join(file_name(path)).display().to_string();
    move |message| IngestError::Source {
        key: KEY,
        at: at.clone(),
        message,
    }
}

// An archive's `.shp` and `.dbf`, inflated.
struct Archive {
    shp: Vec<u8>,
    dbf: Vec<u8>,
}

impl Archive {
    fn read(path: &str, zip: &[u8]) -> Result<Archive, String> {
        let stem = file_name(path).trim_end_matches(".zip");
        Ok(Archive {
            shp: zip::member(zip, &format!("{stem}.shp"))?,
            dbf: zip::member(zip, &format!("{stem}.dbf"))?,
        })
    }

    fn open(&self, shape: Shape, fields: &[&str]) -> Result<Shapefile<'_>, String> {
        Shapefile::open(&self.shp, &self.dbf, shape, fields)
    }
}
