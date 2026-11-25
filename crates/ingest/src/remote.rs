use std::io::Read;
use std::ops::Range;
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use bytes::Bytes;
use kiln_core::{Bbox, OvertureType};
use rayon::prelude::*;
use serde_json::Value;
use ureq::http::Response;
use ureq::{Agent, Body};

use crate::source::{Location, SourceFile};
use crate::{IngestError, Result};

const STAC: &str = "https://stac.overturemaps.org";
const ATTEMPTS: u32 = 3;
const JSON_LIMIT: u64 = 64 << 20;
// Bytes a reader of unknown length asks for at once.
const READ_BLOCK: u64 = 64 << 10;
// Ranges at most this far apart are read in one request: about what a request's latency would have read.
const COALESCE_GAP: u64 = 1 << 20;
const IO_THREADS: usize = 16;

static AGENT: LazyLock<Agent> = LazyLock::new(|| {
    let config = Agent::config_builder()
        .user_agent("kiln")
        .max_idle_connections(4 * IO_THREADS)
        .max_idle_connections_per_host(4 * IO_THREADS)
        .build();
    Agent::new_with_config(config)
});

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub id: String,
    pub base_url: String,
}

// From the Overture STAC catalog; `base_url` is the release's STAC root.
pub fn latest_release() -> Result<Release> {
    let url = format!("{STAC}/catalog.json");
    let catalog = json(&url)?.ok_or_else(|| IngestError::Source(format!("{url}: not found")))?;
    let id = catalog
        .get("latest")
        .and_then(Value::as_str)
        .ok_or_else(|| IngestError::Source(format!("{url}: no latest release")))?;
    Ok(Release {
        id: id.to_owned(),
        base_url: format!("{STAC}/{id}"),
    })
}

// Files of one type from the release's STAC collection, filtered by their bboxes.
pub(crate) fn list_files(
    base_url: &str,
    ty: OvertureType,
    bbox: Option<Bbox>,
) -> Result<Vec<SourceFile>> {
    let url = format!("{base_url}/{}/{}/collection.json", ty.theme(), ty.name());
    let Some(collection) = json(&url)? else {
        return Ok(Vec::new());
    };
    let bad = |what: &str| IngestError::Source(format!("{url}: {what}"));
    let boxes = collection
        .pointer("/extent/spatial/bbox")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("no file extents"))?;
    let items = collection
        .get("links")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("no links"))?
        .iter()
        .filter(|l| l.get("rel").and_then(Value::as_str) == Some("item"))
        .filter_map(|l| l.get("href").and_then(Value::as_str))
        .collect::<Vec<_>>();
    // The first extent is the collection's own, except in a collection of one file.
    let own = boxes.len().saturating_sub(items.len());
    let mut wanted = Vec::new();
    for (extent, href) in boxes.iter().skip(own).zip(items) {
        let extent = parse_bbox(extent).ok_or_else(|| bad("bad file extent"))?;
        if bbox.is_none_or(|b| overlaps(&b, &extent)) {
            wanted.push(href);
        }
    }
    wanted.par_iter().map(|&href| item_file(ty, href)).collect()
}

fn item_file(ty: OvertureType, href: &str) -> Result<SourceFile> {
    let bad = |what: &str| IngestError::Source(format!("{href}: {what}"));
    let item = json(href)?.ok_or_else(|| bad("not found"))?;
    let asset = item.pointer("/assets/aws").ok_or_else(|| bad("no asset"))?;
    let data = asset
        .get("href")
        .and_then(Value::as_str)
        .ok_or_else(|| bad("no asset href"))?;
    let bytes = asset
        .get("file:size")
        .and_then(Value::as_u64)
        .ok_or_else(|| bad("no asset size"))?;
    Ok(SourceFile {
        ty,
        location: Location::Remote(data.to_owned()),
        bytes,
    })
}

fn parse_bbox(v: &Value) -> Option<Bbox> {
    let [min_lon, min_lat, max_lon, max_lat] = v.as_array()?.as_slice() else {
        return None;
    };
    Some(Bbox {
        min_lon: min_lon.as_f64()?,
        min_lat: min_lat.as_f64()?,
        max_lon: max_lon.as_f64()?,
        max_lat: max_lat.as_f64()?,
    })
}

fn overlaps(a: &Bbox, b: &Bbox) -> bool {
    a.min_lon <= b.max_lon
        && a.max_lon >= b.min_lon
        && a.min_lat <= b.max_lat
        && a.max_lat >= b.min_lat
}

// None when the server has no such document.
fn json(url: &str) -> Result<Option<Value>> {
    let response = match fetch(url, None) {
        Ok(response) => response,
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(e) => return Err(http_error(url, e)),
    };
    let mut body = response.into_body();
    let bytes = body
        .with_config()
        .limit(JSON_LIMIT)
        .read_to_vec()
        .map_err(|e| http_error(url, e))?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|e| http_error(url, e))
}

// Retries transport errors and 5xx; a 4xx is final.
fn fetch(url: &str, range: Option<&str>) -> Result<Response<Body>, ureq::Error> {
    let mut attempt = 0;
    loop {
        let mut request = AGENT.get(url);
        if let Some(range) = range {
            request = request.header("Range", range);
        }
        match request.call() {
            Err(e) if !matches!(e, ureq::Error::StatusCode(400..500)) && attempt + 1 < ATTEMPTS => {
                attempt += 1;
                std::thread::sleep(Duration::from_millis(500 << attempt));
            }
            result => return result,
        }
    }
}

fn http_error(url: &str, e: impl std::fmt::Display) -> IngestError {
    IngestError::Http {
        url: url.to_owned(),
        message: e.to_string(),
    }
}

// A remote Parquet file read by HTTP range requests; its length comes from the listing.
#[derive(Clone)]
pub(crate) struct HttpFile {
    url: Arc<str>,
    pub len: u64,
}

impl HttpFile {
    pub fn new(url: &str, len: u64) -> HttpFile {
        HttpFile {
            url: url.into(),
            len,
        }
    }

    // Exactly `length` bytes from `start`.
    pub fn read(&self, start: u64, length: usize) -> Result<Vec<u8>> {
        if length == 0 {
            return Ok(Vec::new());
        }
        let range = format!("bytes={start}-{}", start + length as u64 - 1);
        let mut body = fetch(&self.url, Some(&range))
            .map_err(|e| http_error(&self.url, e))?
            .into_body();
        let bytes = body
            .with_config()
            .limit(length as u64)
            .read_to_vec()
            .map_err(|e| http_error(&self.url, e))?;
        if bytes.len() != length {
            return Err(http_error(&self.url, "short range read"));
        }
        Ok(bytes)
    }

    // From `start`, fetched in blocks of at most READ_BLOCK bytes as they are read.
    pub fn reader(&self, start: u64) -> RangeReader {
        RangeReader {
            file: self.clone(),
            at: start,
            block: Bytes::new(),
        }
    }
}

pub(crate) struct RangeReader {
    file: HttpFile,
    at: u64,
    block: Bytes,
}

impl Read for RangeReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.block.is_empty() && self.at < self.file.len {
            let length = READ_BLOCK.min(self.file.len - self.at) as usize;
            self.block = self
                .file
                .read(self.at, length)
                .map_err(std::io::Error::other)?
                .into();
            self.at += length as u64;
        }
        let n = buf.len().min(self.block.len());
        buf[..n].copy_from_slice(&self.block.split_to(n));
        Ok(n)
    }
}

// Byte ranges of one remote file read together, ranges within COALESCE_GAP of each other in one request.
pub(crate) struct Fetch {
    file: HttpFile,
    ranges: Vec<Range<u64>>,
}

impl Fetch {
    pub fn new(file: HttpFile, mut ranges: Vec<Range<u64>>) -> Fetch {
        ranges.sort_unstable_by_key(|r| r.start);
        let mut merged: Vec<Range<u64>> = Vec::with_capacity(ranges.len());
        for r in ranges.into_iter().filter(|r| !r.is_empty()) {
            match merged.last_mut() {
                Some(last) if r.start <= last.end + COALESCE_GAP => last.end = last.end.max(r.end),
                _ => merged.push(r),
            }
        }
        Fetch {
            file,
            ranges: merged,
        }
    }

    fn bytes(&self) -> u64 {
        self.ranges.iter().map(|r| r.end - r.start).sum()
    }

    // Each request's start and bytes.
    fn run(&self) -> Result<Vec<(u64, Bytes)>> {
        self.ranges
            .iter()
            .map(|r| {
                let bytes = self.file.read(r.start, (r.end - r.start) as usize)?;
                Ok((r.start, bytes.into()))
            })
            .collect()
    }
}

// Runs fetches in order on threads of its own, ahead of their readers, holding at most `cap` bytes no reader has
// taken yet (a larger fetch runs alone).
pub(crate) struct Prefetch {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

struct Shared {
    fetches: Vec<Fetch>,
    cap: u64,
    state: Mutex<State>,
    changed: Condvar,
}

struct State {
    slots: Vec<Slot>,
    // No slot before it is still queued.
    next: usize,
    // Bytes of fetches running, or done and not yet taken.
    held: u64,
    stop: bool,
}

enum Slot {
    Queued,
    Running,
    Done(Result<Vec<(u64, Bytes)>>),
    Taken,
}

impl Prefetch {
    pub fn new(fetches: Vec<Fetch>, cap: u64) -> Prefetch {
        let threads = IO_THREADS.min(fetches.len());
        let shared = Arc::new(Shared {
            cap,
            state: Mutex::new(State {
                slots: fetches.iter().map(|_| Slot::Queued).collect(),
                next: 0,
                held: 0,
                stop: false,
            }),
            fetches,
            changed: Condvar::new(),
        });
        let threads = (0..threads)
            .map(|_| {
                let shared = Arc::clone(&shared);
                std::thread::spawn(move || shared.work())
            })
            .collect();
        Prefetch { shared, threads }
    }

    // Fetch `i`'s requests, waiting while it runs; one no thread has started runs on the caller's thread.
    pub fn take(&self, i: usize) -> Result<Vec<(u64, Bytes)>> {
        let shared = &self.shared;
        let mut s = shared.lock();
        loop {
            match std::mem::replace(&mut s.slots[i], Slot::Taken) {
                Slot::Queued | Slot::Taken => {
                    drop(s);
                    return shared.fetches[i].run();
                }
                Slot::Running => {
                    s.slots[i] = Slot::Running;
                    s = shared
                        .changed
                        .wait(s)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                Slot::Done(result) => {
                    s.held -= shared.fetches[i].bytes();
                    shared.changed.notify_all();
                    return result;
                }
            }
        }
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn work(&self) {
        let mut s = self.lock();
        loop {
            while s.next < s.slots.len() && !matches!(s.slots[s.next], Slot::Queued) {
                s.next += 1;
            }
            if s.stop || s.next == s.slots.len() {
                return;
            }
            let i = s.next;
            let bytes = self.fetches[i].bytes();
            if s.held > 0 && s.held + bytes > self.cap {
                s = self.changed.wait(s).unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            s.slots[i] = Slot::Running;
            s.held += bytes;
            drop(s);
            let result = self.fetches[i].run();
            s = self.lock();
            s.slots[i] = Slot::Done(result);
            self.changed.notify_all();
        }
    }
}

impl Drop for Prefetch {
    fn drop(&mut self) {
        self.shared.lock().stop = true;
        self.shared.changed.notify_all();
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}
