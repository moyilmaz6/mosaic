// Natural Earth 5.1.2, public domain (https://www.naturalearthdata.com/about/terms-of-use/)

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use kiln_core::report::Run;
use kiln_core::{Bbox, Counter, DatasetId, GersId, thread_cpu_s};
use kiln_expr::Type;
use kiln_overture::{NATURAL_EARTH_CLASSES, NE_PLACE};
use kiln_settings::AttrKind;
use kiln_store::{SourceFile, StoreBuilder};
use rayon::prelude::*;

use crate::chunk::Chunk;
use crate::map::{self, Scratch};
use crate::plan::MappedDataset;
use crate::remote::fetch_held;
use crate::shapefile::{Record, Shape, Shapefile};
use crate::{Clock, IngestCtx, IngestError, Result, Shard, Stage, StageTimes, write_plain, zip};

const KEY: &str = "natural_earth";
const PLACES: &str = "10m/cultural/ne_10m_populated_places.zip";
const MARINE: &str = "10m/physical/ne_10m_geography_marine_polys.zip";
const REGIONS: &str = "10m/physical/ne_10m_geography_regions_polys.zip";
const FILES: [&str; 3] = [PLACES, MARINE, REGIONS];
const FILE_LIMIT: u64 = 16 << 20;
const RUN: usize = 256;
const SHARD: &str = "0000-0000";

const PLACE_FIELDS: [&str; 5] = ["WIKIDATAID", "MIN_ZOOM", "POP_MAX", "SCALERANK", "NAME"];
// The label polygons' fields read before the names: the class, the name, `scalerank`, `min_label`.
const LABEL_FIELDS: [&str; 4] = ["featurecla", "name", "scalerank", "min_label"];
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

// Fetches the three archives not yet held in `dir`, checking that each opens.
pub fn fetch_natural_earth(base: &str, dir: &Path, run: &mut Run) -> Result<()> {
    let _stage = run.stage("ingest.natural_earth.fetch");
    let fetched = fetch_held(KEY, base, &FILES, dir, FILE_LIMIT, |files| {
        for (path, bytes) in FILES.into_iter().zip(files) {
            let archive = Archive::read(path, bytes)?;
            match path {
                PLACES => archive.open(Shape::Point, &PLACE_FIELDS),
                _ => archive.open(Shape::Polygon, &label_fields()),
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

// What a stored attribute of `natural_earth.polygon` is read from.
#[derive(Clone, Copy)]
enum Column {
    Primary,
    Common,
    Scalerank,
    MinLabel,
}

// Marine then regions polygons as one shard of `polygon` and of `label`, each when held; else their counts go to `label`.
pub(crate) fn write(
    ctx: &IngestCtx,
    polygon: Option<&MappedDataset>,
    label: Option<&MappedDataset>,
    builder: &StoreBuilder,
) -> Result<Written> {
    let dir = &ctx.opts.natural_earth;
    let fields = label_fields();
    let ds = polygon
        .or(label)
        .expect("Natural Earth is written for its polygons or its labels");
    let columns: Vec<Option<Column>> = ds
        .attrs
        .iter()
        .map(|a| match a.dotted().as_str() {
            "names.primary" => Some(Column::Primary),
            "names.common" => Some(Column::Common),
            "scalerank" => Some(Column::Scalerank),
            "min_label" => Some(Column::MinLabel),
            _ => None,
        })
        .collect();
    let clock = Clock::new(0);
    let (mut polygons, mut labels) = (Vec::new(), Vec::new());
    let mut sources = Vec::new();
    for (file, path) in [(1u32, MARINE), (2, REGIONS)] {
        let (zip, source) = read(dir, path)?;
        sources.push(source);
        let refused = refused(dir, path);
        let archive = Archive::read(path, &zip).map_err(&refused)?;
        let shapes = archive.open(Shape::Polygon, &fields).map_err(&refused)?;
        let records = shapes
            .records()
            .collect::<Result<Vec<_>, String>>()
            .map_err(&refused)?;
        let mapped = records
            .par_chunks(RUN)
            .map_init(Scratch::default, |s, run| {
                let cpu = thread_cpu_s();
                let chunks = map_run(ctx, ds, label.is_some(), &columns, file, run, s);
                clock.cpu(ds.id, Stage::Map, thread_cpu_s() - cpu);
                chunks
            })
            .collect::<Result<Vec<_>, String>>()
            .map_err(&refused)?;
        for (mut p, mut l) in mapped {
            if polygon.is_some() {
                polygons.push(p);
            } else {
                p.counts[Counter::ChunkBytes] = 0;
                l.counts += &p.counts;
            }
            labels.push(l);
        }
    }
    let mut shards = Vec::new();
    if let Some(polygon) = polygon {
        shards.push((
            polygon.id,
            write_plain(ctx, builder, &clock, polygon, SHARD, &polygons)?,
        ));
    }
    if let Some(label) = label {
        shards.push((
            label.id,
            write_plain(ctx, builder, &clock, label, SHARD, &labels)?,
        ));
    }
    Ok(Written {
        shards,
        times: clock.into_times(),
        sources,
    })
}

// One run of records: the polygon chunk and the label chunk, empty when labels are off.
fn map_run(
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
        let featurecla = record.text(0).unwrap_or_default();
        let class = class_of(featurecla).ok_or_else(|| {
            format!(
                ".dbf record {}: featurecla {featurecla:?} is not one of {}",
                record.number,
                NATURAL_EARTH_CLASSES.join(", ")
            )
        })?;
        if ds
            .filter
            .as_ref()
            .is_some_and(|f| !f.keep(Some(class.as_bytes()), None))
        {
            chunk.counts[Counter::DroppedFiltered] += 1;
            continue;
        }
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
        put_attrs(&mut chunk, columns, record);
        if named {
            put_attrs(&mut label, columns, record);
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

// The record's values as the chunk's last feature's attributes.
fn put_attrs(chunk: &mut Chunk, columns: &[Option<Column>], record: &Record) {
    let i = chunk.features.len() - 1;
    for (column, col) in columns.iter().zip(&mut chunk.attrs) {
        match column {
            Some(Column::Primary) => {
                if let Some(name) = record.text(1) {
                    col.put_str(i, name.as_bytes());
                }
            }
            Some(Column::Common) => {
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
            None => {}
        }
    }
}

// The class of a `featurecla`: lower case, with `/`, space and `-` as `_`.
fn class_of(featurecla: &str) -> Option<&'static str> {
    let normal = |b: u8| match b {
        b'/' | b' ' | b'-' => b'_',
        b => b.to_ascii_lowercase(),
    };
    NATURAL_EARTH_CLASSES.iter().copied().find(|c| {
        c.len() == featurecla.len()
            && c.bytes()
                .zip(featurecla.bytes())
                .all(|(c, f)| c == normal(f))
    })
}

fn label_fields() -> Vec<&'static str> {
    LABEL_FIELDS
        .into_iter()
        .chain(LANGUAGES.iter().map(|&(field, _)| field))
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
    let source = SourceFile {
        path: at.display().to_string(),
        bytes: bytes.len() as u64,
    };
    Ok((bytes, source))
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
