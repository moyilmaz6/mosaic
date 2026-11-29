// Land cover: Daylight Map Distribution landcover, ODbL (https://daylightmap.org/attribution.html); derived from ESA WorldCover 2020, CC BY 4.0: © ESA WorldCover project 2020 / Contains modified Copernicus Sentinel data (2020) processed by ESA WorldCover consortium

use std::borrow::Cow;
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
use crate::remote::fetch;
use crate::shapefile::{Record, Shapefile};
use crate::{
    Clock, IngestCtx, IngestError, Result, Shard, Stage, StageTimes, io_error, write_plain,
};

const FILES: [&str; 2] = ["low.shp", "low.dbf"];
const FIELD: &str = "class";
const FILE_LIMIT: u64 = 64 << 20;
const RUN: usize = 1024;
const SHARD: &str = "0000-0000";

// Fetches `{base}/low.shp` and `{base}/low.dbf` not yet held in `dir`, checking the pair; a file present is whole and kept.
pub fn fetch_landcover(base: &str, dir: &Path, run: &mut Run) -> Result<()> {
    let _stage = run.stage("ingest.landcover.fetch");
    let base = base.trim_end_matches('/');
    let mut bodies: Vec<(&str, Vec<u8>)> = Vec::new();
    for name in FILES.into_iter().filter(|name| !dir.join(name).is_file()) {
        let url = format!("{base}/{name}");
        let refused = |message: String| IngestError::Landcover {
            at: url.clone(),
            message,
        };
        let body = fetch(&url, None)
            .map_err(|e| refused(e.to_string()))?
            .into_body()
            .with_config()
            .limit(FILE_LIMIT)
            .read_to_vec()
            .map_err(|e| refused(e.to_string()))?;
        bodies.push((name, body));
    }
    if !bodies.is_empty() {
        let [shp, dbf] = FILES.map(|name| match bodies.iter().find(|(n, _)| *n == name) {
            Some((_, body)) => Ok(Cow::Borrowed(body.as_slice())),
            None => {
                let path = dir.join(name);
                fs::read(&path).map(Cow::Owned).map_err(io_error(&path))
            }
        });
        Shapefile::open(&shp?, &dbf?, FIELD).map_err(|message| IngestError::Landcover {
            at: base.to_owned(),
            message,
        })?;
        fs::create_dir_all(dir).map_err(io_error(dir))?;
        for (name, body) in &bodies {
            let path = dir.join(name);
            let mut part = path.clone().into_os_string();
            part.push(format!(".{}.part", std::process::id()));
            fs::write(&part, body).map_err(io_error(&path))?;
            fs::rename(&part, &path).map_err(io_error(&path))?;
        }
    }
    run.add_note(format!(
        "landcover: {} fetched ({} bytes), {} held, from {base}",
        bodies.len(),
        bodies.iter().map(|(_, b)| b.len() as u64).sum::<u64>(),
        FILES.len() - bodies.len()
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
        fs::read(&path).map_err(|e| IngestError::Landcover {
            at: path.display().to_string(),
            message: format!("{e}; `[ingest] landcover` names the base URL it is fetched from"),
        })
    });
    let (shp, dbf) = (shp?, dbf?);
    let refused = |message: String| IngestError::Landcover {
        at: dir.display().to_string(),
        message,
    };
    let file = Shapefile::open(&shp, &dbf, FIELD).map_err(refused)?;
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
        let class = record.value;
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
        s.wkb.polygon(record.rings());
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
