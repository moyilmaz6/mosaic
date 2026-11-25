use std::collections::HashMap;
use std::fs::{self, File};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use kiln_core::report::Run;
use kiln_core::{Counter, Counts, Node, RemoveOnExit};
use serde_json::{Value, json};

use crate::format::{DirEntry, ENTRY_LEN, HEADER_LEN, Header, ROOT_MAX, encode_dir, gzip};
use crate::{ArchiveMeta, Result, TaskOut, hash16, io_err};

const MAX_POINTERS: usize = 4064;
const FIRST_LEAF: usize = 4096;
// The root directory is padded to here; tile data follows.
const DATA_OFF: u64 = (HEADER_LEN + ROOT_MAX) as u64;
// Data tiles up to this size are deduped through a direct-mapped cache of this many slots (24 MiB).
const DEDUPE_MAX_LEN: u32 = 1024;
const DEDUPE_SLOTS: usize = 1 << 20;

// Writes the archive as tasks finish: tile data at the first free spot in append order, each distinct
// fill once and small data tiles once while their hash stays cached; gzipped directories, metadata
// and the header at the end. Not clustered: data is in append order.
pub struct ArchiveWriter {
    out: PathBuf,
    part: PathBuf,
    _cleanup: RemoveOnExit,
    file: File,
    placed: Mutex<Placed>,
    // Every task's directory entries, with offsets in the data section, on disk until `finish`.
    spill: Mutex<Spill>,
    spill_file: File,
    spill_path: PathBuf,
    _spill_cleanup: RemoveOnExit,
}

struct Spill {
    len: u64,
    // (task, byte offset, entry count).
    tasks: Vec<(usize, u64, u32)>,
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
}

fn slot(hash: &[u8; 16]) -> usize {
    u64::from_le_bytes(hash[..8].try_into().expect("8 bytes")) as usize & (DEDUPE_SLOTS - 1)
}

// `len` bytes at `src` of a task's bytes go to `dst` of the data section.
struct Span {
    src: u64,
    dst: u64,
    len: u64,
}

impl ArchiveWriter {
    // Creates `<out>.tmp` and, for the directory entries, `<out>.entries.tmp`.
    pub fn create(out: &Path) -> Result<ArchiveWriter> {
        let part = suffixed(out, ".tmp");
        let file = File::create(&part).map_err(io_err(&part))?;
        let cleanup = RemoveOnExit::new(part.clone());
        let spill_path = suffixed(out, ".entries.tmp");
        let spill_file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&spill_path)
            .map_err(io_err(&spill_path))?;
        Ok(ArchiveWriter {
            out: out.to_path_buf(),
            _cleanup: cleanup,
            part,
            file,
            placed: Mutex::default(),
            spill: Mutex::new(Spill {
                len: 0,
                tasks: Vec::new(),
            }),
            spill_file,
            _spill_cleanup: RemoveOnExit::new(spill_path.clone()),
            spill_path,
        })
    }

    // Bytes it holds in memory while tasks run: the dedupe cache.
    pub fn resident(&self) -> u64 {
        (DEDUPE_SLOTS * size_of::<([u8; 16], u64)>()) as u64
    }

    // Writes the task's bytes and spills its directory entries; `task` is its position in TileID order.
    pub fn append(&self, task: usize, out: TaskOut) -> Result<()> {
        let mut entries = Vec::with_capacity(out.entries.len() * ENTRY_LEN);
        let mut spans: Vec<Span> = Vec::new();
        let mut fill_at: Vec<Option<u64>> = vec![None; out.fills.len()];
        let hashes: Vec<Option<[u8; 16]>> = out
            .entries
            .iter()
            .map(|e| {
                let small = e.fill == 0 && e.len <= DEDUPE_MAX_LEN;
                small.then(|| hash16(&out.bytes[e.offset as usize..][..e.len as usize]))
            })
            .collect();
        {
            let mut placed = self.placed.lock().unwrap_or_else(PoisonError::into_inner);
            let placed = &mut *placed;
            for (e, &hash) in out.entries.iter().zip(&hashes) {
                let (src, len) = match e.fill {
                    0 => (e.offset, e.len),
                    f => (out.fills[f as usize - 1].offset, e.len),
                };
                let dst = match e.fill {
                    0 => hash.and_then(|h| placed.recent(h)),
                    f => match fill_at[f as usize - 1] {
                        Some(at) => Some(at),
                        None => {
                            let hash = out.fills[f as usize - 1].hash;
                            let at = placed.fills.get(&hash).copied();
                            fill_at[f as usize - 1] = at;
                            at
                        }
                    },
                };
                let dst = match dst {
                    Some(at) => at,
                    None => {
                        let at = placed.cursor;
                        placed.cursor += u64::from(len);
                        placed.contents += 1;
                        if e.fill != 0 {
                            let f = e.fill as usize - 1;
                            fill_at[f] = Some(at);
                            placed.fills.insert(out.fills[f].hash, at);
                        } else if let Some(h) = hash {
                            placed.remember(h, at);
                        }
                        match spans.last_mut() {
                            Some(s) if s.src + s.len == src && s.dst + s.len == at => {
                                s.len += u64::from(len);
                            }
                            _ => spans.push(Span {
                                src,
                                dst: at,
                                len: u64::from(len),
                            }),
                        }
                        at
                    }
                };
                let entry = DirEntry {
                    tile_id: e.tile_id,
                    offset: dst,
                    len: e.len,
                    run: e.run,
                };
                entries.extend_from_slice(&entry.to_le_bytes());
            }
        }
        for s in &spans {
            let bytes = &out.bytes[s.src as usize..(s.src + s.len) as usize];
            self.file
                .write_all_at(bytes, DATA_OFF + s.dst)
                .map_err(io_err(&self.part))?;
        }
        let at = {
            let mut spill = self.spill.lock().unwrap_or_else(PoisonError::into_inner);
            let at = spill.len;
            spill.len += entries.len() as u64;
            let count = (entries.len() / ENTRY_LEN) as u32;
            spill.tasks.push((task, at, count));
            at
        };
        self.spill_file
            .write_all_at(&entries, at)
            .map_err(io_err(&self.spill_path))
    }

    // Writes metadata, leaf directories, root and header, then renames the file into place.
    pub fn finish(self, meta: &ArchiveMeta, run: &mut Run) -> Result<()> {
        let mut stage = run.stage("bake.finish");
        let placed = self
            .placed
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        let Spill { mut tasks, .. } = self
            .spill
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        tasks.sort_unstable_by_key(|t| t.0);
        let mut entries: Vec<DirEntry> =
            Vec::with_capacity(tasks.iter().map(|t| t.2 as usize).sum());
        let mut addressed = 0;
        let mut buf = Vec::new();
        for (_, at, count) in tasks {
            buf.resize(count as usize * ENTRY_LEN, 0);
            self.spill_file
                .read_exact_at(&mut buf, at)
                .map_err(io_err(&self.spill_path))?;
            for e in buf.as_chunks().0.iter().map(DirEntry::from_le_bytes) {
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
        drop(self.spill_file);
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
            min_zoom: zooms.0,
            max_zoom: zooms.1,
            bounds: [e7(b.min_lon), e7(b.min_lat), e7(b.max_lon), e7(b.max_lat)],
            center_zoom,
            center: center(b).map(e7),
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
        drop(self.file);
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

// The root directory and the leaf directories after it.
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
    let layers: Vec<Value> = meta
        .layers
        .iter()
        .map(|l| {
            let fields: serde_json::Map<String, Value> = l
                .fields
                .iter()
                .map(|(k, v)| (k.clone(), Value::from(v.as_str())))
                .collect();
            json!({ "id": l.id, "fields": fields, "minzoom": l.min_zoom, "maxzoom": l.max_zoom })
        })
        .collect();
    let mut m = meta.extra.clone();
    m.insert("name".into(), meta.name.clone().into());
    m.insert("attribution".into(), meta.attribution.clone().into());
    m.insert("vector_layers".into(), layers.into());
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
        "store_root".into(),
        format!("{:032x}", meta.store_root).into(),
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

    // Enough distinct runs for leaf directories; every tile's bytes repeat elsewhere in the archive.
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
            attribution: String::new(),
            layers: Vec::new(),
            min_zoom: 8,
            max_zoom: 8,
            bounds,
            center_zoom: 8,
            extra: serde_json::Map::new(),
            engine_build: [0; 32],
            store_root: 0,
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
}
