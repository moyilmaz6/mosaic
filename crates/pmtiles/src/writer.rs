use std::collections::HashMap;
use std::fs::{self, File};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use kiln_core::report::Run;
use kiln_core::{Counter, Counts, Node};
use serde_json::{Value, json};

use crate::format::{DirEntry, HEADER_LEN, Header, ROOT_MAX, encode_dir};
use crate::{ArchiveMeta, Result, TaskOut, io_err};

const MAX_POINTERS: usize = 4064;
const FIRST_LEAF: usize = 4096;
// The root directory is padded to here; tile data follows.
const DATA_OFF: u64 = (HEADER_LEN + ROOT_MAX) as u64;

// Writes the archive as tasks finish: tile data at the first free spot in append order, each distinct
// fill once; directories, metadata and the header at the end. Not clustered: data is in append order.
pub struct ArchiveWriter {
    out: PathBuf,
    part: PathBuf,
    _cleanup: RemoveOnDrop,
    file: File,
    placed: Mutex<Placed>,
    // (task, its entries with offsets in the data section).
    entries: Mutex<Vec<(usize, Vec<DirEntry>)>>,
}

#[derive(Default)]
struct Placed {
    cursor: u64,
    contents: u64,
    fills: HashMap<[u8; 16], u64>,
}

// Removes the temp file when the writer goes away; after the rename there is nothing left to remove.
struct RemoveOnDrop(PathBuf);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

// `len` bytes at `src` of a task's bytes go to `dst` of the data section.
struct Span {
    src: u64,
    dst: u64,
    len: u64,
}

impl ArchiveWriter {
    // Creates `<out>.tmp`.
    pub fn create(out: &Path) -> Result<ArchiveWriter> {
        let part = suffixed(out, ".tmp");
        let file = File::create(&part).map_err(io_err(&part))?;
        Ok(ArchiveWriter {
            out: out.to_path_buf(),
            _cleanup: RemoveOnDrop(part.clone()),
            part,
            file,
            placed: Mutex::default(),
            entries: Mutex::default(),
        })
    }

    // Writes the task's bytes and keeps its directory entries; `task` is its position in TileID order.
    pub fn append(&self, task: usize, out: TaskOut) -> Result<()> {
        let mut entries = Vec::with_capacity(out.entries.len());
        let mut spans: Vec<Span> = Vec::new();
        let mut fill_at: Vec<Option<u64>> = vec![None; out.fills.len()];
        {
            let mut placed = self.placed.lock().unwrap_or_else(PoisonError::into_inner);
            let placed = &mut *placed;
            for e in &out.entries {
                let (src, len) = match e.fill {
                    0 => (e.offset, e.len),
                    f => (out.fills[f as usize - 1].offset, e.len),
                };
                let dst = match e.fill {
                    0 => None,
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
                entries.push(DirEntry {
                    tile_id: e.tile_id,
                    offset: dst,
                    len: e.len,
                    run: e.run,
                });
            }
        }
        for s in &spans {
            let bytes = &out.bytes[s.src as usize..(s.src + s.len) as usize];
            self.file
                .write_all_at(bytes, DATA_OFF + s.dst)
                .map_err(io_err(&self.part))?;
        }
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((task, entries));
        Ok(())
    }

    // Writes metadata, leaf directories, root and header, then renames the file into place.
    pub fn finish(self, meta: &ArchiveMeta, run: &mut Run) -> Result<()> {
        let mut stage = run.stage("bake.finish");
        let placed = self
            .placed
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        let mut per_task = self
            .entries
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        per_task.sort_unstable_by_key(|t| t.0);
        let mut entries: Vec<DirEntry> =
            Vec::with_capacity(per_task.iter().map(|t| t.1.len()).sum());
        let mut addressed = 0;
        for e in per_task.into_iter().flat_map(|t| t.1) {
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
        let zooms = match (entries.first(), entries.last()) {
            (Some(first), Some(last)) => (zoom(first.tile_id), zoom(last.tile_id)),
            _ => (meta.min_zoom, meta.max_zoom),
        };
        let center_zoom = meta.center_zoom.clamp(zooms.0, zooms.1);
        let (root, leaves) = directories(&entries);
        let metadata = metadata_json(meta, center_zoom);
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
        let root = encode_dir(entries);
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
            let bytes = encode_dir(chunk);
            pointers.push(DirEntry {
                tile_id: chunk[0].tile_id,
                offset: leaves.len() as u64,
                len: bytes.len() as u32,
                run: 0,
            });
            leaves.extend_from_slice(&bytes);
        }
        let root = encode_dir(&pointers);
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
