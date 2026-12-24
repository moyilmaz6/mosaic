use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use kiln_core::report::Run;
use kiln_core::{Counter, Counts, Node, RemoveOnExit, unless_busy};
use serde_json::{Value, json};

use super::{ArchiveMeta, Result, TaskOut, hash16, io_err};
use crate::format::{DirEntry, ENTRY_LEN, HEADER_LEN, Header, ROOT_MAX, encode_dir, gzip};

const MAX_POINTERS: usize = 4064;
const FIRST_LEAF: usize = 4096;
const DATA_OFF: u64 = (HEADER_LEN + ROOT_MAX) as u64;
const DEDUPE_MAX_LEN: u32 = 1024;
const DEDUPE_SLOTS: usize = 1 << 20;
const RECORD_LEN: usize = ENTRY_LEN + 1 + 16;
const COPY_BUF: usize = 1 << 20;

// Tasks spill as they arrive; finish places them in TileID order: each fill once, small tiles deduped by a
// 24 MiB hash cache, contents clustered, directories gzipped last.
pub struct ArchiveWriter {
    out: PathBuf,
    part: PathBuf,
    _cleanup: RemoveOnExit,
    file: File,
    spill: Mutex<Spill>,
    spill_path: PathBuf,
    _spill_cleanup: RemoveOnExit,
    // Locked until the archive is in place, so one run at a time writes it.
    spill_file: File,
}

#[derive(Default)]
struct Spill {
    len: u64,
    tasks: Vec<Spilled>,
}

struct Spilled {
    index: usize,
    at: u64,
    bytes: u64,
    count: u32,
}

#[derive(Clone, Copy)]
enum Key {
    Unique,
    Small([u8; 16]),
    Fill([u8; 16]),
}

fn record(e: DirEntry, key: Key) -> [u8; RECORD_LEN] {
    let (kind, hash) = match key {
        Key::Unique => (0, [0; 16]),
        Key::Small(h) => (1, h),
        Key::Fill(h) => (2, h),
    };
    let mut b = [0; RECORD_LEN];
    b[..ENTRY_LEN].copy_from_slice(&e.to_le_bytes());
    b[ENTRY_LEN] = kind;
    b[ENTRY_LEN + 1..].copy_from_slice(&hash);
    b
}

fn unrecord(b: &[u8; RECORD_LEN]) -> (DirEntry, Key) {
    let (entry, rest) = b.split_first_chunk().expect("an entry");
    let hash = rest[1..].try_into().expect("16 bytes");
    let key = match rest[0] {
        0 => Key::Unique,
        1 => Key::Small(hash),
        _ => Key::Fill(hash),
    };
    (DirEntry::from_le_bytes(entry), key)
}

#[derive(Default)]
struct Placed {
    cursor: u64,
    contents: u64,
    fills: HashMap<[u8; 16], u64>,
    recent: Vec<([u8; 16], u64)>,
}

impl Placed {
    fn recent(&self, hash: [u8; 16]) -> Option<u64> {
        let &(h, at) = self.recent.get(slot(&hash))?;
        (h == hash).then_some(at)
    }

    fn remember(&mut self, hash: [u8; 16], at: u64) {
        if self.recent.is_empty() {
            self.recent = vec![([0; 16], u64::MAX); DEDUPE_SLOTS];
        }
        self.recent[slot(&hash)] = (hash, at);
    }

    fn place(&mut self, key: Key, len: u32) -> (u64, bool) {
        let known = match key {
            Key::Unique => None,
            Key::Small(h) => self.recent(h),
            Key::Fill(h) => self.fills.get(&h).copied(),
        };
        if let Some(at) = known {
            return (at, false);
        }
        let at = self.cursor;
        self.cursor += u64::from(len);
        self.contents += 1;
        match key {
            Key::Unique => {}
            Key::Small(h) => self.remember(h, at),
            Key::Fill(h) => {
                self.fills.insert(h, at);
            }
        }
        (at, true)
    }
}

fn slot(hash: &[u8; 16]) -> usize {
    u64::from_le_bytes(hash[..8].try_into().expect("8 bytes")) as usize & (DEDUPE_SLOTS - 1)
}

impl ArchiveWriter {
    // Creates `<out>.tmp` and `<out>.spill.tmp`.
    pub fn create(out: &Path) -> Result<ArchiveWriter> {
        let spill_path = suffixed(out, ".spill.tmp");
        let spill_file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&spill_path)
            .map_err(io_err(&spill_path))?;
        unless_busy(spill_file.try_lock(), "another run is writing this archive")
            .map_err(io_err(out))?;
        let spill_cleanup = RemoveOnExit::new(spill_path.clone());
        spill_file.set_len(0).map_err(io_err(&spill_path))?;
        let part = suffixed(out, ".tmp");
        let file = File::create(&part).map_err(io_err(&part))?;
        let cleanup = RemoveOnExit::new(part.clone());
        Ok(ArchiveWriter {
            out: out.to_path_buf(),
            _cleanup: cleanup,
            part,
            file,
            spill: Mutex::default(),
            spill_path,
            _spill_cleanup: spill_cleanup,
            spill_file,
        })
    }

    // `task` is its position in TileID order; the order of calls never reaches the archive.
    pub fn append(&self, task: usize, out: TaskOut) -> Result<()> {
        let mut records = Vec::with_capacity(out.entries.len() * RECORD_LEN);
        for e in &out.entries {
            let key = match e.fill {
                0 if e.len <= DEDUPE_MAX_LEN => {
                    Key::Small(hash16(&out.bytes[e.offset as usize..][..e.len as usize]))
                }
                0 => Key::Unique,
                f => Key::Fill(out.fills[f as usize - 1].hash),
            };
            let entry = DirEntry {
                tile_id: e.tile_id,
                offset: e.offset,
                len: e.len,
                run: e.run,
            };
            records.extend_from_slice(&record(entry, key));
        }
        let bytes = out.bytes.len() as u64;
        let at = {
            let mut spill = self.spill.lock().unwrap_or_else(PoisonError::into_inner);
            let at = spill.len;
            spill.len += bytes + records.len() as u64;
            spill.tasks.push(Spilled {
                index: task,
                at,
                bytes,
                count: (records.len() / RECORD_LEN) as u32,
            });
            at
        };
        let write = |b: &[u8], off: u64| {
            self.spill_file
                .write_all_at(b, off)
                .map_err(io_err(&self.spill_path))
        };
        write(&out.bytes, at)?;
        write(&records, at + bytes)
    }

    // Places the tiles, writes metadata, leaf directories, root and header, then renames the file into place.
    pub fn finish(self, meta: &ArchiveMeta, run: &mut Run) -> Result<()> {
        let mut stage = run.stage("bake.finish");
        let Spill { mut tasks, .. } = self
            .spill
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        tasks.sort_unstable_by_key(|t| t.index);
        let mut entries: Vec<DirEntry> =
            Vec::with_capacity(tasks.iter().map(|t| t.count as usize).sum());
        let mut placed = Placed::default();
        let mut addressed = 0;
        let mut task = Vec::new();
        let mut data = BufWriter::with_capacity(COPY_BUF, &self.file);
        data.seek(SeekFrom::Start(DATA_OFF))
            .map_err(io_err(&self.part))?;
        for t in tasks {
            task.resize(t.bytes as usize + t.count as usize * RECORD_LEN, 0);
            self.spill_file
                .read_exact_at(&mut task, t.at)
                .map_err(io_err(&self.spill_path))?;
            let (bytes, records) = task.split_at(t.bytes as usize);
            for r in records.as_chunks().0 {
                let (mut e, key) = unrecord(r);
                let (at, new) = placed.place(key, e.len);
                if new {
                    data.write_all(&bytes[e.offset as usize..][..e.len as usize])
                        .map_err(io_err(&self.part))?;
                }
                e.offset = at;
                addressed += u64::from(e.run);
                if let Some(last) = entries.last_mut()
                    && last.offset == e.offset
                    && last.len == e.len
                    && last.tile_id + u64::from(last.run) == e.tile_id
                    && let Some(run) = last.run.checked_add(e.run)
                {
                    last.run = run;
                    continue;
                }
                entries.push(e);
            }
        }
        data.flush().map_err(io_err(&self.part))?;
        drop(data);
        drop(task);
        let zooms = match (entries.first(), entries.last()) {
            (Some(first), Some(last)) => (zoom(first.tile_id), zoom(last.tile_id)),
            _ => (meta.min_zoom, meta.max_zoom),
        };
        let center_zoom = meta.center_zoom.clamp(zooms.0, zooms.1);
        let (root, leaves) = directories(&entries);
        let metadata = gzip(&metadata_json(meta, center_zoom));
        let meta_off = DATA_OFF + placed.cursor;
        let leaf_off = meta_off + metadata.len() as u64;
        let archive_len = leaf_off + leaves.len() as u64;
        let b = &meta.bounds;
        let e7 = |deg: f64| (deg * 1e7).round() as i32;
        let head = Header {
            root_off: HEADER_LEN as u64,
            root_len: root.len() as u64,
            meta_off,
            meta_len: metadata.len() as u64,
            leaf_off,
            leaf_len: leaves.len() as u64,
            data_off: DATA_OFF,
            data_len: placed.cursor,
            addressed,
            entries: entries.len() as u64,
            contents: placed.contents,
            clustered: true,
            min_zoom: zooms.0,
            max_zoom: zooms.1,
            bounds: [e7(b.min_lon), e7(b.min_lat), e7(b.max_lon), e7(b.max_lat)],
            center_zoom,
            center: center(b).map(e7),
            gzipped: true,
        };
        let at = |bytes: &[u8], off: u64| {
            self.file
                .write_all_at(bytes, off)
                .map_err(io_err(&self.part))
        };
        at(&metadata, meta_off)?;
        at(&leaves, leaf_off)?;
        let mut front = Vec::with_capacity(DATA_OFF as usize);
        front.extend_from_slice(&head.encode());
        front.extend_from_slice(&root);
        front.resize(DATA_OFF as usize, 0);
        at(&front, 0)?;
        self.file.set_len(archive_len).map_err(io_err(&self.part))?;
        self.file.sync_all().map_err(io_err(&self.part))?;
        fs::rename(&self.part, &self.out).map_err(io_err(&self.part))?;

        stage.add_bytes(archive_len);
        run.add_disk(&self.out, archive_len);
        run.add_note(format!(
            "archive bounds {:.6},{:.6},{:.6},{:.6}, centre zoom {center_zoom}",
            b.min_lon, b.min_lat, b.max_lon, b.max_lat
        ));
        let mut counts = Counts::default();
        counts[Counter::TilesWritten] = addressed;
        counts[Counter::TilesRuns] = entries.len() as u64;
        counts[Counter::FillsDistinct] = placed.fills.len() as u64;
        run.add_counts(&counts);
        Ok(())
    }
}

fn suffixed(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    s.into()
}

fn zoom(tile_id: u64) -> u8 {
    Node::from_tile_id(tile_id).z
}

fn directories(entries: &[DirEntry]) -> (Vec<u8>, Vec<u8>) {
    if entries.len() <= MAX_POINTERS {
        let root = gzip(&encode_dir(entries));
        if root.len() <= ROOT_MAX {
            return (root, Vec::new());
        }
    }
    let mut size = FIRST_LEAF;
    while entries.len().div_ceil(size) > MAX_POINTERS {
        size *= 2;
    }
    loop {
        let mut leaves = Vec::new();
        let mut pointers = Vec::new();
        for chunk in entries.chunks(size) {
            let bytes = gzip(&encode_dir(chunk));
            pointers.push(DirEntry {
                tile_id: chunk[0].tile_id,
                offset: leaves.len() as u64,
                len: bytes.len() as u32,
                run: 0,
            });
            leaves.extend_from_slice(&bytes);
        }
        let root = gzip(&encode_dir(&pointers));
        if root.len() <= ROOT_MAX {
            return (root, leaves);
        }
        size *= 2;
    }
}

fn metadata_json(meta: &ArchiveMeta, center_zoom: u8) -> Vec<u8> {
    let mut m = meta.extra.clone();
    m.insert("name".into(), meta.name.clone().into());
    let b = &meta.bounds;
    let center = center(b);
    m.insert(
        "bounds".into(),
        json!([b.min_lon, b.min_lat, b.max_lon, b.max_lat]),
    );
    m.insert("center".into(), json!([center[0], center[1], center_zoom]));
    m.insert(
        "engine_build".into(),
        blake3::Hash::from_bytes(meta.engine_build)
            .to_hex()
            .to_string()
            .into(),
    );
    m.insert(
        "store_roots".into(),
        meta.store_roots
            .iter()
            .map(|r| format!("{r:032x}"))
            .collect::<Vec<_>>()
            .into(),
    );
    Value::Object(m).to_string().into_bytes()
}

fn center(b: &kiln_core::Bbox) -> [f64; 2] {
    [(b.min_lon + b.max_lon) / 2.0, (b.min_lat + b.max_lat) / 2.0]
}

#[cfg(test)]
mod tests {
    use kiln_core::Bbox;

    use super::*;
    use crate::Archive;

    #[test]
    fn gzipped_directories_and_deduped_tiles_read_back() {
        let out = std::env::temp_dir().join(format!("kiln-pmtiles-{}.pmtiles", std::process::id()));
        let writer = ArchiveWriter::create(&out).unwrap();
        let first = Node::from_hilbert(8, 0).tile_id();
        let tile = |i: u64| vec![(i % 7) as u8; 3 + (i % 7) as usize];
        for task in 0..4u64 {
            let mut t = TaskOut::default();
            for i in task * 2500..(task + 1) * 2500 {
                let start = t.bytes.len();
                t.bytes.extend(tile(i));
                t.push(first + i, 1, start, false);
            }
            writer.append(task as usize, t).unwrap();
        }
        let bounds = Bbox {
            min_lon: -1.0,
            min_lat: -1.0,
            max_lon: 1.0,
            max_lat: 1.0,
        };
        let meta = ArchiveMeta {
            name: "t".into(),
            min_zoom: 8,
            max_zoom: 8,
            bounds,
            center_zoom: 8,
            extra: serde_json::Map::new(),
            engine_build: [0; 32],
            store_roots: Vec::new(),
        };
        writer
            .finish(&meta, &mut Run::new("test", [0; 32]))
            .unwrap();
        let archive = Archive::open(&out).unwrap();
        let read: Vec<(u64, Vec<u8>)> = archive
            .each_tile()
            .map(|(id, b)| (id, b.to_vec()))
            .collect();
        let len = fs::metadata(&out).unwrap().len();
        let _ = fs::remove_file(&out);
        assert_eq!(
            read,
            (0..10_000)
                .map(|i| (first + i, tile(i)))
                .collect::<Vec<_>>()
        );
        assert_eq!(archive.metadata()["name"], "t");
        assert!(
            len < DATA_OFF + 4096,
            "tile data is not deduped: {len} bytes"
        );
    }

    fn archive(name: &str, order: [usize; 4]) -> Vec<u8> {
        let out = std::env::temp_dir().join(format!(
            "kiln-pmtiles-{}-{name}.pmtiles",
            std::process::id()
        ));
        let writer = ArchiveWriter::create(&out).unwrap();
        let first = Node::from_hilbert(8, 0).tile_id();
        for task in order {
            let mut t = TaskOut::default();
            for i in task as u64 * 50..(task as u64 + 1) * 50 {
                let start = t.bytes.len();
                t.bytes
                    .extend(vec![(i * 31 % 251) as u8; 2000 + i as usize % 13]);
                t.push(first + i, 1, start, false);
            }
            writer.append(task, t).unwrap();
        }
        let meta = ArchiveMeta {
            name: "t".into(),
            min_zoom: 8,
            max_zoom: 8,
            bounds: Bbox {
                min_lon: -1.0,
                min_lat: -1.0,
                max_lon: 1.0,
                max_lat: 1.0,
            },
            center_zoom: 8,
            extra: serde_json::Map::new(),
            engine_build: [0; 32],
            store_roots: Vec::new(),
        };
        writer
            .finish(&meta, &mut Run::new("test", [0; 32]))
            .unwrap();
        let bytes = fs::read(&out).unwrap();
        let _ = fs::remove_file(&out);
        bytes
    }

    // The bake is deterministic and delivery from a CDN leans on it, so the order tasks finish in must not reach the bytes.
    #[test]
    fn the_order_tiles_are_appended_in_does_not_change_the_archive() {
        assert_eq!(archive("a", [0, 1, 2, 3]), archive("b", [3, 1, 0, 2]));
    }
}
