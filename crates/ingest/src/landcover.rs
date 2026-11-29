// Land cover: Daylight Map Distribution landcover, ODbL (https://daylightmap.org/attribution.html); derived from ESA WorldCover 2020, CC BY 4.0: © ESA WorldCover project 2020 / Contains modified Copernicus Sentinel data (2020) processed by ESA WorldCover consortium

use std::fs;
use std::path::Path;

use kiln_core::report::Run;
use kiln_core::{Counter, GersId, thread_cpu_s};
use kiln_overture::LANDCOVER_CLASSES;
use kiln_store::{SourceFile, StoreBuilder};
use rayon::prelude::*;

use crate::chunk::Chunk;
use crate::map::{self, Scratch};
use crate::plan::MappedDataset;
use crate::remote::fetch_held;
use crate::shapefile::{Record, Shape, Shapefile};
use crate::{Clock, IngestCtx, IngestError, Result, Shard, Stage, StageTimes, write_plain};

const KEY: &str = "landcover";
const FILES: [&str; 2] = ["low.shp", "low.dbf"];
const FIELD: &str = "class";
const FILE_LIMIT: u64 = 64 << 20;
const RUN: usize = 1024;
const SHARD: &str = "0000-0000";

// Fetches `{base}/low.shp` and `{base}/low.dbf` not yet held in `dir`, checking the pair; a file present is whole and kept.
pub fn fetch_landcover(base: &str, dir: &Path, run: &mut Run) -> Result<()> {
    let _stage = run.stage("ingest.landcover.fetch");
    let fetched = fetch_held(KEY, base, &FILES, dir, FILE_LIMIT, |files| {
        Shapefile::open(files[0], files[1], Shape::Polygon, &[FIELD]).map(|_| ())
    })?;
    run.add_note(format!(
        "landcover: {} fetched ({} bytes), {} held, from {}",
        fetched.files,
        fetched.bytes,
        FILES.len() - fetched.files,
        base.trim_end_matches('/')
    ));
    Ok(())
}

pub(crate) struct Written {
    pub shard: Shard,
    pub times: StageTimes,
    pub sources: Vec<SourceFile>,
}

// The land cover files in `IngestOptions::landcover` mapped and written as the dataset's one shard.
pub(crate) fn write(
    ctx: &IngestCtx,
    ds: &MappedDataset,
    builder: &StoreBuilder,
) -> Result<Written> {
    let dir = &ctx.opts.landcover;
    let [shp, dbf] = FILES.map(|name| {
        let path = dir.join(name);
        fs::read(&path).map_err(|e| IngestError::Source {
            key: KEY,
            at: path.display().to_string(),
            message: format!("{e}; `[ingest] {KEY}` names the base URL it is fetched from"),
        })
    });
    let (shp, dbf) = (shp?, dbf?);
    let refused = |message: String| IngestError::Source {
        key: KEY,
        at: dir.display().to_string(),
        message,
    };
    let file = Shapefile::open(&shp, &dbf, Shape::Polygon, &[FIELD]).map_err(refused)?;
    let mut records = Vec::with_capacity(file.len());
    for record in file.records() {
        records.push(record.map_err(refused)?);
    }
    let clock = Clock::new(0);
    let chunks = records
        .par_chunks(RUN)
        .map_init(Scratch::default, |s, run| {
            let cpu = thread_cpu_s();
            let chunk = map_run(ctx, ds, run, s).map_err(refused);
            clock.cpu(ds.id, Stage::Map, thread_cpu_s() - cpu);
            chunk
        })
        .collect::<Result<Vec<_>>>()?;
    let shard = write_plain(ctx, builder, &clock, ds, SHARD, &chunks)?;
    let sources = FILES
        .into_iter()
        .zip([&shp, &dbf])
        .map(|(name, bytes)| SourceFile {
            path: dir.join(name).display().to_string(),
            bytes: bytes.len() as u64,
        })
        .collect();
    Ok(Written {
        shard,
        times: clock.into_times(),
        sources,
    })
}

fn map_run(
    ctx: &IngestCtx,
    ds: &MappedDataset,
    records: &[Record],
    s: &mut Scratch,
) -> Result<Chunk, String> {
    let limits = &ctx.opts.settings.limits;
    let mut chunk = Chunk::new(&ds.attrs, records.len(), 0);
    for (local, record) in (0u32..).zip(records) {
        chunk.counts[Counter::FeaturesRead] += 1;
        let class = record.text(0).unwrap_or_default();
        if !LANDCOVER_CLASSES.contains(&class) {
            return Err(format!(
                ".dbf record {}: class {class:?} is not one of {}",
                record.number,
                LANDCOVER_CLASSES.join(", ")
            ));
        }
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
            .expect("seven classes have codes");
        let id = GersId(u128::from(record.number));
        map::polygon_feature(
            limits,
            ds.simplify,
            &mut chunk,
            s,
            None,
            None,
            local,
            id,
            code,
        );
    }
    chunk.counts[Counter::ChunkBytes] = chunk.bytes();
    Ok(chunk)
}
