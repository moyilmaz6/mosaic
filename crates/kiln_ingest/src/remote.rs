use std::borrow::Cow;
use std::fs;
use std::io::{self, ErrorKind, Read};
use std::ops::{Range, RangeInclusive};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use bytes::Bytes;
use kiln_core::{Bbox, DataType};
use rayon::prelude::*;
use serde_json::Value;
use ureq::Agent;

use crate::cache::Cache;
use crate::source::{Location, SourceFile};
use crate::{IngestError, Result, io_error};

const STAC: &str = "https://stac.overturemaps.org";
const ATTEMPTS: u32 = 3;
// Times one read goes on after a body cut short before the server is given up.
const RESUMES: u32 = 10;
const JSON_LIMIT: u64 = 64 << 20;
// Bytes a reader of unknown length asks for at once.
const READ_BLOCK: u64 = 64 << 10;
// Ranges at most this far apart are read in one request: about what a request's latency would have read.
const COALESCE_GAP: u64 = 1 << 20;
pub(crate) const IO_THREADS: usize = 32;
// Most of a fetch one connection reads; a store far away gives each connection only a few MB/s.
const PART_BYTES: u64 = 8 << 20;
// A connection that sends nothing for this long is dropped, and its request tried again.
const SILENCE: Duration = Duration::from_secs(30);

static AGENT: LazyLock<Agent> = LazyLock::new(|| {
    let config = Agent::config_builder()
        .user_agent("kiln")
        .max_idle_connections(4 * IO_THREADS)
        .max_idle_connections_per_host(4 * IO_THREADS)
        .timeout_connect(Some(SILENCE))
        .timeout_per_read(Some(SILENCE))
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
    let catalog = json(&url)?.ok_or_else(|| IngestError::Data(format!("{url}: not found")))?;
    let id = catalog
        .get("latest")
        .and_then(Value::as_str)
        .ok_or_else(|| IngestError::Data(format!("{url}: no latest release")))?;
    Ok(Release {
        id: id.to_owned(),
        base_url: format!("{STAC}/{id}"),
    })
}

pub(crate) struct Remote {
    pub cache: Option<Cache>,
    pub network: AtomicU64,
    pub cached: AtomicU64,
}

impl Remote {
    pub fn new(cache: Option<Cache>) -> Remote {
        Remote {
            cache,
            network: AtomicU64::new(0),
            cached: AtomicU64::new(0),
        }
    }

    fn json(&self, url: &str) -> Result<Option<Value>> {
        if let Some(cache) = &self.cache
            && let Some(bytes) = cache.json(url)
            && let Ok(value) = serde_json::from_slice(&bytes)
        {
            self.cached.fetch_add(bytes.len() as u64, Ordering::Relaxed);
            return Ok(Some(value));
        }
        let Some(bytes) = json_bytes(url)? else {
            return Ok(None);
        };
        self.network
            .fetch_add(bytes.len() as u64, Ordering::Relaxed);
        let value = parse_json(url, &bytes)?;
        if let Some(cache) = &self.cache {
            cache.put_json(url, &bytes);
        }
        Ok(Some(value))
    }
}

// Files of one type from the release's STAC collection, filtered by their bboxes.
pub(crate) fn list_files(
    remote: &Remote,
    base_url: &str,
    ty: DataType,
    bbox: Option<Bbox>,
) -> Result<Vec<SourceFile>> {
    let url = format!("{base_url}/{}/{}/collection.json", ty.theme(), ty.name());
    let bad = |what: &str| IngestError::Data(format!("{url}: {what}"));
    let collection = remote.json(&url)?.ok_or_else(|| {
        bad(&format!(
            "not found; `source` must be a release's STAC root, e.g. {STAC}/{}",
            kiln_overture::RELEASE
        ))
    })?;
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
    if items.is_empty() {
        return Err(bad("no files"));
    }
    let own = boxes.len().saturating_sub(items.len());
    let mut wanted = Vec::new();
    for (extent, href) in boxes.iter().skip(own).zip(items) {
        let extent = parse_bbox(extent).ok_or_else(|| bad("bad file extent"))?;
        if bbox.is_none_or(|b| overlaps(&b, &extent)) {
            wanted.push(href);
        }
    }
    wanted
        .par_iter()
        .map(|&href| item_file(remote, ty, href))
        .collect()
}

fn item_file(remote: &Remote, ty: DataType, href: &str) -> Result<SourceFile> {
    let bad = |what: &str| IngestError::Data(format!("{href}: {what}"));
    let item = remote.json(href)?.ok_or_else(|| bad("not found"))?;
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
    json_bytes(url)?.map(|b| parse_json(url, &b)).transpose()
}

fn json_bytes(url: &str) -> Result<Option<Vec<u8>>> {
    match fetch(url, JSON_LIMIT) {
        Ok(body) => Ok(Some(body)),
        Err(ureq::Error::StatusCode(404)) => Ok(None),
        Err(e) => Err(http_error(url, e)),
    }
}

fn parse_json(url: &str, bytes: &[u8]) -> Result<Value> {
    serde_json::from_slice(bytes).map_err(|e| http_error(url, e))
}

// The whole body, at most `limit` bytes.
pub(crate) fn fetch(url: &str, limit: u64) -> Result<Vec<u8>, ureq::Error> {
    retried(|| {
        AGENT
            .get(url)
            .call()?
            .into_body()
            .into_with_config()
            .limit(limit)
            .read_to_vec()
    })
}

// Tries again after a transport error, a body cut short or a 5xx; a 4xx and a body over its limit are final.
fn retried<T>(mut run: impl FnMut() -> Result<T, ureq::Error>) -> Result<T, ureq::Error> {
    let mut attempt = 0;
    loop {
        match run() {
            Err(e)
                if !matches!(
                    e,
                    ureq::Error::StatusCode(400..500) | ureq::Error::BodyExceedsLimit(_)
                ) && attempt + 1 < ATTEMPTS =>
            {
                attempt += 1;
                std::thread::sleep(Duration::from_millis(500 << attempt));
            }
            result => return result,
        }
    }
}

// The files of a second source fetched: how many and their bytes.
pub(crate) struct Fetched {
    pub files: usize,
    pub bytes: u64,
}

// Whether `bytes` are the ones pinned by the BLAKE3 hash `want`; the error names the file `name` and both hashes.
pub(crate) fn pinned(name: &str, bytes: &[u8], want: &str) -> Result<(), String> {
    let got = blake3::hash(bytes).to_hex();
    match got.as_str() == want {
        true => Ok(()),
        false => Err(format!("{name}: BLAKE3 {got}, but {want} is pinned")),
    }
}

// Bodies over `limit` are refused; when any is fetched, `check` sees all in `paths` order before writing.
pub(crate) fn fetch_held(
    key: &'static str,
    base: &str,
    paths: &[&str],
    dir: &Path,
    limit: u64,
    check: impl FnOnce(&[&[u8]]) -> Result<(), String>,
) -> Result<Fetched> {
    let base = base.trim_end_matches('/');
    let name = |path: &str| path.rsplit('/').next().unwrap_or(path).to_owned();
    let mut bodies: Vec<(usize, Vec<u8>)> = Vec::new();
    for (i, &path) in paths.iter().enumerate() {
        if dir.join(name(path)).is_file() {
            continue;
        }
        let url = format!("{base}/{path}");
        let refused = |message: String| IngestError::Source {
            key,
            at: url.clone(),
            message,
        };
        let body = fetch(&url, limit).map_err(|e| refused(e.to_string()))?;
        bodies.push((i, body));
    }
    if bodies.is_empty() {
        return Ok(Fetched { files: 0, bytes: 0 });
    }
    let all = (0..paths.len())
        .map(|i| match bodies.iter().find(|(k, _)| *k == i) {
            Some((_, body)) => Ok(Cow::Borrowed(body.as_slice())),
            None => {
                let path = dir.join(name(paths[i]));
                fs::read(&path).map(Cow::Owned).map_err(io_error(&path))
            }
        })
        .collect::<Result<Vec<_>>>()?;
    let slices: Vec<&[u8]> = all.iter().map(|b| &b[..]).collect();
    check(&slices).map_err(|message| IngestError::Source {
        key,
        at: base.to_owned(),
        message,
    })?;
    fs::create_dir_all(dir).map_err(io_error(dir))?;
    for (i, body) in &bodies {
        let path = dir.join(name(paths[*i]));
        let mut part = path.clone().into_os_string();
        part.push(format!(".{}.part", std::process::id()));
        fs::write(&part, body).map_err(io_error(&path))?;
        fs::rename(&part, &path).map_err(io_error(&path))?;
    }
    Ok(Fetched {
        files: bodies.len(),
        bytes: bodies.iter().map(|(_, b)| b.len() as u64).sum(),
    })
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
    pub url: Arc<str>,
    pub len: u64,
    pub remote: Arc<Remote>,
}

impl HttpFile {
    pub fn new(url: &str, len: u64, remote: &Arc<Remote>) -> HttpFile {
        HttpFile {
            url: url.into(),
            len,
            remote: Arc::clone(remote),
        }
    }

    pub fn read(&self, start: u64, length: usize) -> Result<Vec<u8>> {
        let mut bytes = vec![0; length];
        self.read_into(start, &mut bytes)?;
        Ok(bytes)
    }

    fn read_parts(&self, range: Range<u64>, part: u64) -> Result<Vec<u8>> {
        let mut bytes = vec![0; (range.end - range.start) as usize];
        let part = usize::try_from(part.max(1)).unwrap_or(usize::MAX);
        std::thread::scope(|s| {
            let mut parts = bytes.chunks_mut(part).zip((range.start..).step_by(part));
            let first = parts.next();
            let rest: Vec<_> = parts
                .map(|(buf, start)| s.spawn(move || self.read_into(start, buf)))
                .collect();
            if let Some((buf, start)) = first {
                self.read_into(start, buf)?;
            }
            rest.into_iter()
                .try_for_each(|r| r.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
        })?;
        Ok(bytes)
    }

    // Exactly `buf.len()` bytes from `start`; a body cut short is resumed where it stopped, from the same file.
    fn read_into(&self, start: u64, buf: &mut [u8]) -> Result<()> {
        let mut done = 0;
        let mut first = None;
        let mut resumes = 0;
        while done < buf.len() {
            let (read, etag) = retried(|| self.read_some(start + done as u64, &mut buf[done..]))
                .map_err(|e| http_error(&self.url, e))?;
            if done == 0 {
                first = etag;
            } else if etag != first {
                return Err(http_error(&self.url, "the file changed while it was read"));
            }
            done += read;
            if done < buf.len() {
                resumes += 1;
                if resumes > RESUMES {
                    let message = format!("the server stopped {resumes} times within one read");
                    return Err(http_error(&self.url, message));
                }
            }
        }
        if let (Some(cache), Some(etag)) = (&self.remote.cache, first) {
            cache.etag(self, &etag)?;
        }
        self.remote
            .network
            .fetch_add(buf.len() as u64, Ordering::Relaxed);
        Ok(())
    }

    // At least one byte into a `buf` that is not empty, and the ETag; the response must name the range asked for.
    fn read_some(
        &self,
        start: u64,
        buf: &mut [u8],
    ) -> Result<(usize, Option<String>), ureq::Error> {
        let end = start + buf.len() as u64 - 1;
        let response = AGENT
            .get(&*self.url)
            .header("Range", format!("bytes={start}-{end}"))
            .call()?;
        let header = |name: &str| {
            let value = response.headers().get(name)?;
            value.to_str().ok().map(str::to_owned)
        };
        let range = header("content-range");
        if !range_matches(
            response.status().as_u16(),
            range.as_deref(),
            start..=end,
            self.len,
        ) {
            let message = format!(
                "range response does not match bytes {start}-{end} of {} bytes",
                self.len
            );
            return Err(ureq::Error::Other(message.into()));
        }
        let etag = header("etag");
        let mut body = response
            .into_body()
            .into_with_config()
            .limit(buf.len() as u64)
            .reader();
        let mut read = 0;
        while read < buf.len() {
            match body.read(&mut buf[read..]) {
                Ok(0) | Err(_) if read > 0 => break,
                Ok(0) => return Err(io::Error::from(ErrorKind::UnexpectedEof).into()),
                Ok(n) => read += n,
                Err(e) => return Err(e.into()),
            }
        }
        Ok((read, etag))
    }

    pub fn read_cached(&self, start: u64, length: usize) -> Result<Bytes> {
        let Some(cache) = self.remote.cache.as_ref().filter(|_| length > 0) else {
            return self.read(start, length).map(Bytes::from);
        };
        if let Some(bytes) = cache.get(self, start..start + length as u64) {
            self.remote
                .cached
                .fetch_add(length as u64, Ordering::Relaxed);
            return Ok(bytes);
        }
        let bytes = self.read(start, length)?;
        cache.put(self, start, &bytes);
        Ok(bytes.into())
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

fn range_matches(
    status: u16,
    content_range: Option<&str>,
    range: RangeInclusive<u64>,
    len: u64,
) -> bool {
    let expected = format!("bytes {}-{}/{len}", range.start(), range.end());
    status == 206 && content_range == Some(expected.as_str())
}

pub(crate) struct RangeReader {
    file: HttpFile,
    at: u64,
    block: Bytes,
}

impl Read for RangeReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.block.is_empty() && self.at < self.file.len {
            let length = READ_BLOCK.min(self.file.len - self.at) as usize;
            self.block = self
                .file
                .read(self.at, length)
                .map_err(io::Error::other)?
                .into();
            self.at += length as u64;
        }
        let n = buf.len().min(self.block.len());
        buf[..n].copy_from_slice(&self.block.split_to(n));
        Ok(n)
    }
}

pub(crate) struct Fetch {
    file: HttpFile,
    wanted: Vec<Range<u64>>,
    pieces: Vec<Range<u64>>,
    bytes: u64,
}

impl Fetch {
    pub fn new(file: HttpFile, mut wanted: Vec<Range<u64>>, pieces: Vec<Range<u64>>) -> Fetch {
        wanted.retain(|r| !r.is_empty());
        wanted.sort_unstable_by_key(|r| r.start);
        wanted.dedup();
        let bytes = coalesce(&wanted).iter().map(|r| r.end - r.start).sum();
        Fetch {
            file,
            wanted,
            pieces,
            bytes,
        }
    }

    fn bytes(&self) -> u64 {
        self.bytes
    }

    // A request longer than `part` bytes is read as parts of `part` at once.
    pub fn run(&self, part: u64) -> Result<Vec<(u64, Bytes)>> {
        let cache = self.file.remote.cache.as_ref();
        let mut got: Vec<Option<Bytes>> = self
            .wanted
            .iter()
            .map(|r| cache.and_then(|c| c.get(&self.file, r.clone())))
            .collect();
        let hits: u64 = got.iter().flatten().map(|b| b.len() as u64).sum();
        self.file.remote.cached.fetch_add(hits, Ordering::Relaxed);
        let misses: Vec<Range<u64>> = self
            .wanted
            .iter()
            .zip(&got)
            .filter(|(_, b)| b.is_none())
            .map(|(r, _)| r.clone())
            .collect();
        for request in coalesce(&misses) {
            let bytes = Bytes::from(self.file.read_parts(request.clone(), part)?);
            let inside = |r: &Range<u64>| r.start >= request.start && r.end <= request.end;
            let slice = |r: &Range<u64>| {
                let at = (r.start - request.start) as usize;
                bytes.slice(at..at + (r.end - r.start) as usize)
            };
            if let Some(cache) = cache {
                for piece in self.pieces.iter().filter(|p| !p.is_empty() && inside(p)) {
                    cache.put(&self.file, piece.start, &slice(piece));
                }
            }
            for (r, b) in self.wanted.iter().zip(&mut got) {
                if b.is_none() && inside(r) {
                    *b = Some(slice(r));
                }
            }
        }
        Ok(self
            .wanted
            .iter()
            .zip(got)
            .map(|(r, b)| (r.start, b.expect("every miss is inside a request")))
            .collect())
    }
}

fn coalesce(ranges: &[Range<u64>]) -> Vec<Range<u64>> {
    let mut merged: Vec<Range<u64>> = Vec::with_capacity(ranges.len());
    for r in ranges {
        match merged.last_mut() {
            Some(last) if r.start <= last.end + COALESCE_GAP => last.end = last.end.max(r.end),
            _ => merged.push(r.clone()),
        }
    }
    merged
}

// Fetches ahead of their readers, holding at most `cap` untaken bytes; a larger fetch runs alone.
pub(crate) struct Prefetch {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

struct Shared {
    fetches: Vec<Fetch>,
    cap: u64,
    part: u64,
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
        let total: u64 = fetches.iter().map(Fetch::bytes).sum();
        let shared = Arc::new(Shared {
            cap,
            part: (total / IO_THREADS as u64).clamp(COALESCE_GAP, PART_BYTES),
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

    // Waits while chunk `i` is fetched; one no thread has started runs on the caller's thread.
    pub fn take(&self, i: usize) -> Result<Vec<(u64, Bytes)>> {
        let shared = &self.shared;
        let mut s = shared.lock();
        loop {
            match std::mem::replace(&mut s.slots[i], Slot::Taken) {
                Slot::Queued | Slot::Taken => {
                    drop(s);
                    return shared.fetches[i].run(shared.part);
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
            let result = self.fetches[i].run(self.part);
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

#[cfg(test)]
mod tests {
    use super::*;

    // Bytes are cached by the range asked for, so a full-file 200 or another range must be refused.
    #[test]
    fn a_range_response_names_exactly_the_range_asked_for() {
        let ok = Some("bytes 10-19/100");
        assert!(range_matches(206, ok, 10..=19, 100));
        assert!(!range_matches(200, ok, 10..=19, 100));
        assert!(!range_matches(206, None, 10..=19, 100));
        assert!(!range_matches(206, Some("bytes 10-19/101"), 10..=19, 100));
        assert!(!range_matches(206, Some("bytes 0-19/100"), 10..=19, 100));
    }
}
