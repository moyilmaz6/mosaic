use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use kiln_core::report::Run;
use kiln_core::{Node, elevation_file};

use crate::remote::{IO_THREADS, fetch};
use crate::{IngestError, Result};

// Elevation: AWS Terrain Tiles, terrarium. Credits: https://github.com/tilezen/joerd/blob/master/docs/attribution.md
pub const ELEVATION_URL: &str = "https://s3.amazonaws.com/elevation-tiles-prod/terrarium";

// A terrarium tile is a few hundred KB at most.
const TILE_LIMIT: u64 = 4 << 20;

// Fetches the tiles not yet held under `dir`; a file present is whole and kept unread.
pub fn fetch_elevation(base: &str, dir: &Path, tiles: &[Node], run: &mut Run) -> Result<()> {
    let _stage = run.stage("ingest.elevation");
    let base = base.trim_end_matches('/');
    let wanted: Vec<Node> = tiles
        .iter()
        .copied()
        .filter(|&t| !elevation_file(dir, t).is_file())
        .collect();
    let next = AtomicUsize::new(0);
    let bytes = AtomicU64::new(0);
    let stop = AtomicBool::new(false);
    let failed = Mutex::new(None);
    std::thread::scope(|s| {
        for _ in 0..IO_THREADS.min(wanted.len()) {
            s.spawn(|| {
                while !stop.load(Ordering::Relaxed) {
                    let Some(&tile) = wanted.get(next.fetch_add(1, Ordering::Relaxed)) else {
                        break;
                    };
                    match fetch_one(base, dir, tile) {
                        Ok(n) => {
                            bytes.fetch_add(n, Ordering::Relaxed);
                        }
                        Err(e) => {
                            stop.store(true, Ordering::Relaxed);
                            failed
                                .lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .get_or_insert(e);
                        }
                    }
                }
            });
        }
    });
    if let Some(e) = failed.into_inner().unwrap_or_else(PoisonError::into_inner) {
        return Err(e);
    }
    run.add_note(format!(
        "elevation: {} fetched ({} bytes), {} held, from {base}",
        wanted.len(),
        bytes.into_inner(),
        tiles.len() - wanted.len()
    ));
    Ok(())
}

fn fetch_one(base: &str, dir: &Path, tile: Node) -> Result<u64> {
    let url = format!("{base}/{}/{}/{}.png", tile.z, tile.x, tile.y);
    let refused = |message: String| IngestError::Elevation {
        url: url.clone(),
        message,
    };
    let body = fetch(&url, None)
        .map_err(|e| refused(e.to_string()))?
        .into_body()
        .with_config()
        .limit(TILE_LIMIT)
        .read_to_vec()
        .map_err(|e| refused(e.to_string()))?;
    let (width, height, _) = kiln_png::decode(&body, 256).map_err(refused)?;
    if (width, height) != (256, 256) {
        return Err(refused(format!(
            "{width} by {height} pixels, not 256 by 256"
        )));
    }
    let path = elevation_file(dir, tile);
    let io = |source| IngestError::Io {
        path: path.clone(),
        source,
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(io)?;
    }
    let mut part = path.clone().into_os_string();
    part.push(format!(".{}.part", std::process::id()));
    fs::write(&part, &body).map_err(io)?;
    fs::rename(&part, &path).map_err(io)?;
    Ok(body.len() as u64)
}
