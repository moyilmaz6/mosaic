use std::fs;
use std::io::ErrorKind;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use bytes::Bytes;

use crate::remote::HttpFile;
use crate::{IngestError, Result, io_error};

const STALE: Duration = Duration::from_secs(3600);

// Downloaded byte ranges of one release's files on disk: each column chunk or footer read once, by exact range.
pub(crate) struct Cache {
    root: PathBuf,
    temps: AtomicU64,
    failed: OnceLock<String>,
}

impl Cache {
    pub fn open(root: &Path, release: &str) -> Result<Cache> {
        if !crate::plan::is_release(release) {
            return Err(IngestError::Source(
                "`cache = true` needs a source whose last URL segment is a release id, e.g. 2026-11-18.0"
                    .to_owned(),
            ));
        }
        let cache = Cache {
            root: root.join(release),
            temps: AtomicU64::new(0),
            failed: OnceLock::new(),
        };
        fs::create_dir_all(&cache.root).map_err(io_error(&cache.root))?;
        let probe = cache.temp(&cache.root, "probe");
        fs::write(&probe, b"").map_err(io_error(&probe))?;
        fs::remove_file(&probe).map_err(io_error(&probe))?;
        Ok(cache)
    }

    // The first write error, after which nothing more was cached.
    pub fn failed(&self) -> Option<&str> {
        self.failed.get().map(String::as_str)
    }

    pub fn get(&self, file: &HttpFile, range: Range<u64>) -> Option<Bytes> {
        let path = self
            .dir(file)
            .join(piece(range.start, range.end - range.start));
        let bytes = fs::read(path).ok()?;
        (bytes.len() as u64 == range.end - range.start).then(|| bytes.into())
    }

    pub fn put(&self, file: &HttpFile, start: u64, bytes: &[u8]) {
        if self.failed.get().is_some() {
            return;
        }
        let dir = self.dir(file);
        let target = dir.join(piece(start, bytes.len() as u64));
        if fs::metadata(&target).is_ok_and(|m| m.len() == bytes.len() as u64) {
            return;
        }
        let written = self
            .ensure(&dir, file)
            .and_then(|()| self.write(&dir, &target, bytes));
        if let Err(e) = written {
            let _ = self.failed.set(e.to_string());
        }
    }

    // Records the first ETag seen for `file`; a different one later means the cached pieces may be of another file.
    pub fn etag(&self, file: &HttpFile, seen: &str) -> Result<()> {
        let dir = self.dir(file);
        let path = dir.join("etag");
        let first = match fs::read_to_string(&path) {
            Ok(first) => first,
            Err(_) if self.failed.get().is_some() => return Ok(()),
            Err(_) => match self.link_etag(&dir, file, &path, seen) {
                Ok(first) => first,
                Err(e) => {
                    let _ = self.failed.set(e.to_string());
                    return Ok(());
                }
            },
        };
        if first != seen {
            return Err(IngestError::Source(format!(
                "{}: source file changed since it was cached; remove {}",
                file.url,
                dir.display()
            )));
        }
        Ok(())
    }

    pub fn json(&self, url: &str) -> Option<Vec<u8>> {
        fs::read(self.stac(url)).ok()
    }

    pub fn put_json(&self, url: &str, bytes: &[u8]) {
        if self.failed.get().is_some() {
            return;
        }
        let target = self.stac(url);
        let dir = self.root.join("stac");
        let written = fs::create_dir_all(&dir)
            .map_err(io_error(&dir))
            .and_then(|()| self.write(&dir, &target, bytes));
        if let Err(e) = written {
            let _ = self.failed.set(e.to_string());
        }
    }

    // Bytes on disk under the release, removing stale dot-temps on the way.
    pub fn size(&self) -> u64 {
        walk(&self.root)
    }

    fn dir(&self, file: &HttpFile) -> PathBuf {
        let mut h = blake3::Hasher::new();
        h.update(file.url.as_bytes());
        h.update(&file.len.to_le_bytes());
        self.root.join(&h.finalize().to_hex()[..32])
    }

    fn stac(&self, url: &str) -> PathBuf {
        let name = format!("{}.json", blake3::hash(url.as_bytes()).to_hex());
        self.root.join("stac").join(name)
    }

    fn ensure(&self, dir: &Path, file: &HttpFile) -> Result<()> {
        let url = dir.join("url");
        if url.exists() {
            return Ok(());
        }
        fs::create_dir_all(dir).map_err(io_error(dir))?;
        self.write(dir, &url, file.url.as_bytes())
    }

    fn link_etag(&self, dir: &Path, file: &HttpFile, path: &Path, seen: &str) -> Result<String> {
        self.ensure(dir, file)?;
        let temp = self.temp(dir, "etag");
        fs::write(&temp, seen).map_err(io_error(&temp))?;
        let linked = fs::hard_link(&temp, path);
        let _ = fs::remove_file(&temp);
        match linked {
            Ok(()) => Ok(seen.to_owned()),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                fs::read_to_string(path).map_err(io_error(path))
            }
            Err(e) => Err(io_error(path)(e)),
        }
    }

    fn write(&self, dir: &Path, target: &Path, bytes: &[u8]) -> Result<()> {
        let name = target.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let temp = self.temp(dir, name);
        fs::write(&temp, bytes).map_err(io_error(&temp))?;
        fs::rename(&temp, target).map_err(|e| {
            let _ = fs::remove_file(&temp);
            io_error(target)(e)
        })
    }

    fn temp(&self, dir: &Path, name: &str) -> PathBuf {
        let n = self.temps.fetch_add(1, Ordering::Relaxed);
        dir.join(format!(".{name}.{}.{n}", std::process::id()))
    }
}

fn piece(start: u64, len: u64) -> String {
    format!("{start}-{len}")
}

fn is_temp(name: &str) -> bool {
    let Some(rest) = name.strip_prefix('.') else {
        return false;
    };
    let mut parts = rest.rsplitn(3, '.');
    let digits =
        |s: Option<&str>| s.is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()));
    digits(parts.next()) && digits(parts.next()) && parts.next().is_some_and(|s| !s.is_empty())
}

fn walk(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let now = SystemTime::now();
    let mut bytes = 0;
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            bytes += walk(&entry.path());
            continue;
        }
        let stale = meta
            .modified()
            .ok()
            .and_then(|t| now.duration_since(t).ok())
            .is_some_and(|age| age > STALE);
        if stale && entry.file_name().to_str().is_some_and(is_temp) {
            let _ = fs::remove_file(entry.path());
        } else {
            bytes += meta.len();
        }
    }
    bytes
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::remote::Remote;

    fn open(name: &str) -> (PathBuf, Cache, HttpFile) {
        let root = std::env::temp_dir().join(format!("kiln-cache-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let cache = Cache::open(&root, "2026-11-18.0").unwrap();
        let file = HttpFile::new(
            "https://example.invalid/a.parquet",
            1000,
            &Arc::new(Remote::new(None)),
        );
        (root, cache, file)
    }

    // A cached piece stands in for a download, so a short piece or a failed write must never be read as one.
    #[test]
    fn pieces_are_read_only_whole_and_failed_writes_leave_only_temps() {
        let (root, cache, file) = open("pieces");
        cache.put(&file, 10, b"abcd");
        assert_eq!(cache.get(&file, 10..14).as_deref(), Some(&b"abcd"[..]));
        let dir = cache.dir(&file);
        fs::write(dir.join(piece(10, 4)), b"ab").unwrap();
        assert_eq!(cache.get(&file, 10..14), None);
        cache.put(&file, 10, b"abcd");
        assert_eq!(cache.get(&file, 10..14).as_deref(), Some(&b"abcd"[..]));

        fs::create_dir_all(dir.join(piece(20, 4)).join("blocked")).unwrap();
        cache.put(&file, 20, b"efgh");
        assert!(cache.failed().is_some());
        cache.put(&file, 30, b"ijkl");
        assert_eq!(cache.get(&file, 20..24), None);
        assert_eq!(cache.get(&file, 30..34), None);
        for entry in fs::read_dir(&dir).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            assert!(
                ["url", "10-4", "20-4"].contains(&name.as_str()) || is_temp(&name),
                "{name}"
            );
        }
        fs::remove_dir_all(root).unwrap();
    }

    // The ETag ties cached pieces to one version of the file; a changed file must stop the ingest.
    #[test]
    fn etag_keeps_the_first_value_and_rejects_another() {
        let (root, cache, file) = open("etag");
        cache.etag(&file, "\"a\"").unwrap();
        cache.etag(&file, "\"a\"").unwrap();
        assert!(cache.etag(&file, "\"b\"").is_err());
        assert_eq!(
            fs::read_to_string(cache.dir(&file).join("etag")).unwrap(),
            "\"a\""
        );
        fs::remove_dir_all(root).unwrap();
    }
}
