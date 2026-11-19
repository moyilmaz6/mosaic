use std::collections::HashMap;
use std::fs::{self, File};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

use kiln_core::report::Run;
use kiln_core::{Counter, Counts, Node};
use rayon::prelude::*;
use serde_json::{Value, json};

use crate::format::{DirEntry, HEADER_LEN, Header, ROOT_MAX, encode_dir};
use crate::{ArchiveMeta, Result, TaskOut, io_err};

const MAX_POINTERS: usize = 4064;
const FIRST_LEAF: usize = 4096;

// Writes the archive at `out` from the tasks in plan order (TileID order): entries laid out serially,
// each distinct fill placed once at its first use, then every byte copied once, in parallel.
pub fn join(tasks: &[TaskOut], meta: &ArchiveMeta, out: &Path, run: &mut Run) -> Result<()> {
    let mut stage = run.stage("bake.join");
    let layout = Layout::new(tasks);
    let zooms = layout.zooms.unwrap_or((meta.min_zoom, meta.max_zoom));
    let center_zoom = meta.center_zoom.clamp(zooms.0, zooms.1);
    let (root, leaves) = directories(&layout.entries);
    let metadata = metadata_json(meta, center_zoom);
    let head = header(
        meta,
        &layout,
        zooms,
        center_zoom,
        &root,
        &metadata,
        leaves.len() as u64,
    );
    let archive_len = head.data_off + head.data_len;

    let part = suffixed(out, ".tmp");
    let file = File::create(&part).map_err(io_err(&part))?;
    file.set_len(archive_len).map_err(io_err(&part))?;
    let mut front = Vec::with_capacity(head.data_off as usize);
    front.extend_from_slice(&head.encode());
    front.extend_from_slice(&root);
    front.extend_from_slice(&metadata);
    front.extend_from_slice(&leaves);
    file.write_all_at(&front, 0).map_err(io_err(&part))?;
    layout
        .copies
        .par_iter()
        .try_for_each(|c| {
            let bytes = &tasks[c.task as usize].bytes[c.src as usize..(c.src + c.len) as usize];
            file.write_all_at(bytes, head.data_off + c.dst)
        })
        .map_err(io_err(&part))?;
    drop(file);
    fs::rename(&part, out).map_err(io_err(&part))?;

    stage.add_bytes(archive_len);
    run.add_disk(out, archive_len);
    let b = &meta.bounds;
    run.add_note(format!(
        "archive bounds {:.6},{:.6},{:.6},{:.6}, centre zoom {center_zoom}",
        b.min_lon, b.min_lat, b.max_lon, b.max_lat
    ));
    let mut counts = Counts::default();
    counts[Counter::TilesWritten] = head.addressed;
    counts[Counter::TilesRuns] = head.entries;
    counts[Counter::FillsDistinct] = layout.fills;
    run.add_counts(&counts);
    Ok(())
}

fn suffixed(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    s.into()
}

// `len` bytes at `src` of a task's bytes go to `dst` of the data section.
struct Span {
    task: u32,
    src: u64,
    dst: u64,
    len: u64,
}

struct Layout {
    entries: Vec<DirEntry>,
    copies: Vec<Span>,
    data_len: u64,
    addressed: u64,
    contents: u64,
    fills: u64,
    zooms: Option<(u8, u8)>,
}

impl Layout {
    fn new(tasks: &[TaskOut]) -> Layout {
        let mut l = Layout {
            entries: Vec::with_capacity(tasks.iter().map(|t| t.entries.len()).sum()),
            copies: Vec::with_capacity(tasks.len()),
            data_len: 0,
            addressed: 0,
            contents: 0,
            fills: 0,
            zooms: None,
        };
        let mut placed: HashMap<[u8; 16], u64> = HashMap::new();
        // The hash of the last entry when it is a fill: a following run of the same fill extends it.
        let mut open: Option<[u8; 16]> = None;
        for (t, task) in tasks.iter().enumerate() {
            if let (Some(first), Some(last)) = (task.entries.first(), task.entries.last()) {
                let (lo, hi) = (zoom(first.tile_id), zoom(last.tile_id));
                l.zooms = Some(l.zooms.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi))));
            }
            for e in &task.entries {
                l.addressed += u64::from(e.run);
                if e.fill == 0 {
                    let dst = l.data_len;
                    l.copy(t as u32, e.offset, dst, e.len);
                    l.push(e.tile_id, dst, e.len, e.run);
                    open = None;
                    continue;
                }
                let f = task.fills[e.fill as usize - 1];
                if open == Some(f.hash) {
                    let last = l.entries.last_mut().expect("an open fill has an entry");
                    if last.tile_id + u64::from(last.run) == e.tile_id
                        && let Some(run) = last.run.checked_add(e.run)
                    {
                        last.run = run;
                        continue;
                    }
                }
                let dst = match placed.get(&f.hash) {
                    Some(&at) => at,
                    None => {
                        let at = l.data_len;
                        placed.insert(f.hash, at);
                        l.copy(t as u32, f.offset, at, f.len);
                        l.fills += 1;
                        at
                    }
                };
                l.entries.push(DirEntry {
                    tile_id: e.tile_id,
                    offset: dst,
                    len: f.len,
                    run: e.run,
                });
                open = Some(f.hash);
            }
        }
        l
    }

    fn push(&mut self, tile_id: u64, offset: u64, len: u32, run: u32) {
        self.entries.push(DirEntry {
            tile_id,
            offset,
            len,
            run,
        });
    }

    // New bytes at the end of the data section, merged with the previous copy when both sides follow on.
    fn copy(&mut self, task: u32, src: u64, dst: u64, len: u32) {
        let len = u64::from(len);
        self.data_len += len;
        self.contents += 1;
        if let Some(c) = self.copies.last_mut()
            && c.task == task
            && c.src + c.len == src
            && c.dst + c.len == dst
        {
            c.len += len;
            return;
        }
        self.copies.push(Span {
            task,
            src,
            dst,
            len,
        });
    }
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

fn header(
    meta: &ArchiveMeta,
    l: &Layout,
    (min_zoom, max_zoom): (u8, u8),
    center_zoom: u8,
    root: &[u8],
    metadata: &[u8],
    leaves_len: u64,
) -> Header {
    let root_off = HEADER_LEN as u64;
    let meta_off = root_off + root.len() as u64;
    let leaf_off = meta_off + metadata.len() as u64;
    let e7 = |deg: f64| (deg * 1e7).round() as i32;
    let b = &meta.bounds;
    Header {
        root_off,
        root_len: root.len() as u64,
        meta_off,
        meta_len: metadata.len() as u64,
        leaf_off,
        leaf_len: leaves_len,
        data_off: leaf_off + leaves_len,
        data_len: l.data_len,
        addressed: l.addressed,
        entries: l.entries.len() as u64,
        contents: l.contents,
        min_zoom,
        max_zoom,
        bounds: [e7(b.min_lon), e7(b.min_lat), e7(b.max_lon), e7(b.max_lat)],
        center_zoom,
        center: center(b).map(e7),
    }
}

fn center(b: &kiln_core::Bbox) -> [f64; 2] {
    [(b.min_lon + b.max_lon) / 2.0, (b.min_lat + b.max_lat) / 2.0]
}
