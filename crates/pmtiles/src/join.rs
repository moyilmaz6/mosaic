use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use kiln_core::ItemId;
use kiln_core::report::{Counters, Run};
use serde_json::{Value, json};

use crate::format::{
    Entry, HEADER_LEN, Header, ROOT_MAX, Records, encode_dir, format_err, le_u32, le_u64,
};
use crate::item::{REC, Rec, first_tile, item_file};
use crate::keys::{KeyRow, ROW, binding, header as key_header, keys_path};
use crate::{Archive, ArchiveMeta, PmtilesError, Result, io_err};

const ENTRY: usize = 24;
const OP: usize = 24;
const MAX_POINTERS: u64 = 4064;
const FIRST_LEAF: u64 = 4096;

// Writes the archive at `out` and `<out>.keys` from the outputs of exactly `items` under `work`;
// other files there are ignored. Every item must be done.
pub fn join(
    work: &Path,
    items: &[ItemId],
    meta: &ArchiveMeta,
    out: &Path,
    run: &mut Run,
) -> Result<()> {
    let mut stage = run.stage("bake.join");
    let tmp = work.join("join.tmp");
    fs::create_dir_all(&tmp).map_err(io_err(&tmp))?;
    let totals = pass_one(work, items, &tmp)?;
    let (root, leaves_len) = directories(&tmp, totals.entries)?;
    let metadata = metadata_json(meta);
    let head = header(meta, &totals, &root, &metadata, leaves_len);

    let mut head_all = head.encode().to_vec();
    head_all.extend_from_slice(&root);
    head_all.extend_from_slice(&metadata);
    let archive_len = head.data_off + head.data_len;

    let part = suffixed(out, ".tmp");
    let mut w = BufWriter::with_capacity(1 << 20, File::create(&part).map_err(io_err(&part))?);
    w.write_all(&head_all).map_err(io_err(&part))?;
    copy_file(&tmp.join("leaves"), &mut w, &part)?;
    copy_ops(&tmp.join("ops"), &totals.srcs, &mut w, &part)?;
    w.flush().map_err(io_err(&part))?;
    drop(w);

    let part_keys = keys_path(&part);
    let bind = binding(archive_len, &head_all[..(head.leaf_off as usize)]);
    write_keys(&tmp.join("keys"), &part_keys, meta, &bind, head.data_off)?;
    let written = fs::metadata(&part).map_err(io_err(&part))?.len();
    if written != archive_len {
        return Err(format_err(&part, "archive length differs from the layout"));
    }
    Archive::open(&part)?.check(&part)?;

    fs::rename(&part_keys, keys_path(out)).map_err(io_err(&part_keys))?;
    fs::rename(&part, out).map_err(io_err(&part))?;
    fs::remove_dir_all(&tmp).map_err(io_err(&tmp))?;

    stage.add_bytes(archive_len);
    run.add_disk(out, archive_len);
    run.add_counters(&Counters::from([
        ("tiles.written", head.addressed),
        ("tiles.runs", head.entries),
        ("fills.distinct", totals.fills),
    ]));
    Ok(())
}

fn suffixed(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    s.into()
}

struct Totals {
    entries: u64,
    addressed: u64,
    contents: u64,
    fills: u64,
    data_len: u64,
    zooms: Option<(u8, u8)>,
    srcs: Vec<PathBuf>,
}

struct Fill {
    src: u32,
    off: u64,
    len: u32,
    at: Option<u64>,
}

#[derive(Clone, Copy)]
struct Op {
    src: u32,
    off: u64,
    len: u64,
}

struct Pass {
    tmp: PathBuf,
    srcs: Vec<PathBuf>,
    fills: HashMap<[u8; 16], Fill>,
    entries: BufWriter<File>,
    ops: BufWriter<File>,
    keys: BufWriter<File>,
    // The entry still open to a longer run, and where its bytes start in the data region.
    open: Option<(Rec, u64)>,
    op: Option<Op>,
    next: u64,
    contents: u64,
    distinct_fills: u64,
    addressed: u64,
    count: u64,
    zooms: Option<(u8, u8)>,
}

// Pass 1: merge the items' entries in TileID order into the final entries, the copy list and the key rows.
fn pass_one(work: &Path, items: &[ItemId], tmp: &Path) -> Result<Totals> {
    let mut slots = Vec::new();
    for (i, it) in items.iter().enumerate() {
        if it.start_zoom < it.node.z || it.end_zoom < it.start_zoom {
            return Err(PmtilesError::Item {
                item: *it,
                message: "bad zoom range".into(),
            });
        }
        for z in it.start_zoom..=it.end_zoom {
            slots.push((z, first_tile(it.node, z), i));
        }
    }
    slots.sort_unstable();

    let create = |name: &str| {
        let path = tmp.join(name);
        File::create(&path)
            .map(BufWriter::new)
            .map_err(io_err(&path))
    };
    let mut p = Pass {
        tmp: tmp.to_path_buf(),
        srcs: Vec::new(),
        fills: HashMap::new(),
        entries: create("entries")?,
        ops: create("ops")?,
        keys: create("keys")?,
        open: None,
        op: None,
        next: 0,
        contents: 0,
        distinct_fills: 0,
        addressed: 0,
        count: 0,
        zooms: None,
    };
    let mut end = 0;
    for (z, _, i) in slots {
        p.item(work, items[i], z, &mut end)?;
    }
    p.flush_open()?;
    p.flush_op()?;
    for w in [&mut p.entries, &mut p.ops, &mut p.keys] {
        w.flush().map_err(io_err(tmp))?;
    }
    Ok(Totals {
        entries: p.count,
        addressed: p.addressed,
        contents: p.contents,
        fills: p.distinct_fills,
        data_len: p.next,
        zooms: p.zooms,
        srcs: p.srcs,
    })
}

impl Pass {
    fn item(&mut self, work: &Path, item: ItemId, zoom: u8, end: &mut u64) -> Result<()> {
        let fail = |message: &str| PmtilesError::Item {
            item,
            message: message.into(),
        };
        let path = |ext: &str| item_file(work, item, zoom, ext);
        if !path("entries").exists() {
            return Err(fail(&format!("zoom {zoom} is not done")));
        }
        self.register_fills(&path("fills"))?;
        let data_src = self.srcs.len() as u32;
        self.srcs.push(path("data"));
        let mut keys = Records::<ROW>::open(&path("keys"))?
            .map(|r| r.map(|b| KeyRow::decode(&b)))
            .peekable();
        let mut rel = 0u64;
        for rec in Records::<REC>::open(&path("entries"))? {
            let rec = Rec::decode(&rec?);
            if rec.tile_id < *end || rec.run == 0 {
                return Err(fail("tiles overlap or are out of order"));
            }
            *end = rec.tile_id + u64::from(rec.run);
            self.zooms = Some(
                self.zooms
                    .map_or((zoom, zoom), |(lo, hi)| (lo.min(zoom), hi.max(zoom))),
            );
            if rec.fill.is_some() {
                self.fill(&rec).map_err(&fail)?;
                continue;
            }
            let abs = self.next;
            self.next += u64::from(rec.len);
            self.contents += 1;
            self.copy(data_src, rel, u64::from(rec.len))?;
            while let Some(row) = keys.next_if(|r| r.as_ref().is_ok_and(|r| r.tile_id < *end)) {
                let mut row = row?;
                let inside = row.tile_id >= rec.tile_id
                    && row.offset >= rel
                    && row.offset + u64::from(row.len) <= rel + u64::from(rec.len);
                if !inside {
                    return Err(fail("key row outside its tile"));
                }
                row.offset = abs + (row.offset - rel);
                self.keys
                    .write_all(&row.encode())
                    .map_err(io_err(&self.tmp))?;
            }
            rel += u64::from(rec.len);
            self.start(rec, abs)?;
        }
        match keys.next() {
            None => Ok(()),
            Some(_) => Err(fail("key rows without a tile")),
        }
    }

    // Lists the item's fill blobs by hash; the first copy seen is the one inserted.
    fn register_fills(&mut self, path: &Path) -> Result<()> {
        let src = self.srcs.len() as u32;
        self.srcs.push(path.to_path_buf());
        let mut r = BufReader::new(File::open(path).map_err(io_err(path))?);
        let mut pos = 0u64;
        while !r.fill_buf().map_err(io_err(path))?.is_empty() {
            let mut head = [0u8; 20];
            r.read_exact(&mut head).map_err(io_err(path))?;
            let len = le_u32(&head, 16);
            self.fills
                .entry(head[..16].try_into().expect("16 bytes"))
                .or_insert(Fill {
                    src,
                    off: pos + 20,
                    len,
                    at: None,
                });
            r.seek_relative(i64::from(len)).map_err(io_err(path))?;
            pos += 20 + u64::from(len);
        }
        Ok(())
    }

    // A fill run extends the open one or points at its blob, which is inserted at its first occurrence.
    fn fill(&mut self, rec: &Rec) -> std::result::Result<(), &'static str> {
        if self.open.as_mut().is_some_and(|(o, _)| o.absorb(rec)) {
            return Ok(());
        }
        let hash = rec.fill.ok_or("not a fill")?;
        let f = self.fills.get_mut(&hash).ok_or("fill blob missing")?;
        let (src, off, len) = (f.src, f.off, f.len);
        let fresh = f.at.is_none();
        let at = *f.at.get_or_insert(self.next);
        if fresh {
            self.next += u64::from(len);
            self.contents += 1;
            self.distinct_fills += 1;
            self.copy(src, off, u64::from(len))
                .map_err(|_| "write failed")?;
        }
        self.start(*rec, at).map_err(|_| "write failed")
    }

    fn start(&mut self, rec: Rec, offset: u64) -> Result<()> {
        self.flush_open()?;
        self.open = Some((rec, offset));
        Ok(())
    }

    fn flush_open(&mut self) -> Result<()> {
        let Some((rec, offset)) = self.open.take() else {
            return Ok(());
        };
        let mut b = [0u8; ENTRY];
        b[..8].copy_from_slice(&rec.tile_id.to_le_bytes());
        b[8..16].copy_from_slice(&offset.to_le_bytes());
        b[16..20].copy_from_slice(&rec.len.to_le_bytes());
        b[20..24].copy_from_slice(&rec.run.to_le_bytes());
        self.count += 1;
        self.addressed += u64::from(rec.run);
        self.entries.write_all(&b).map_err(io_err(&self.tmp))
    }

    // Queues a copy of `len` bytes at `off` of source `src`, merged with the previous copy when contiguous.
    fn copy(&mut self, src: u32, off: u64, len: u64) -> Result<()> {
        if let Some(op) = &mut self.op
            && op.src == src
            && op.off + op.len == off
        {
            op.len += len;
            return Ok(());
        }
        self.flush_op()?;
        self.op = Some(Op { src, off, len });
        Ok(())
    }

    fn flush_op(&mut self) -> Result<()> {
        let Some(op) = self.op.take() else {
            return Ok(());
        };
        let mut b = [0u8; OP];
        b[..4].copy_from_slice(&op.src.to_le_bytes());
        b[8..16].copy_from_slice(&op.off.to_le_bytes());
        b[16..24].copy_from_slice(&op.len.to_le_bytes());
        self.ops.write_all(&b).map_err(io_err(&self.tmp))
    }
}

fn read_entries(path: &Path) -> Result<impl Iterator<Item = Result<Entry>>> {
    Ok(Records::<ENTRY>::open(path)?.map(|r| {
        r.map(|b| Entry {
            tile_id: le_u64(&b, 0),
            offset: le_u64(&b, 8),
            len: le_u32(&b, 16),
            run: le_u32(&b, 20),
        })
    }))
}

// The root directory and the length of the leaf directories written to `<tmp>/leaves`.
fn directories(tmp: &Path, count: u64) -> Result<(Vec<u8>, u64)> {
    let entries = tmp.join("entries");
    let leaves = tmp.join("leaves");
    if count <= MAX_POINTERS {
        let all = read_entries(&entries)?.collect::<Result<Vec<_>>>()?;
        let root = encode_dir(&all);
        if root.len() <= ROOT_MAX {
            File::create(&leaves).map_err(io_err(&leaves))?;
            return Ok((root, 0));
        }
    }
    let mut size = FIRST_LEAF;
    while count.div_ceil(size) > MAX_POINTERS {
        size *= 2;
    }
    loop {
        let (root, len) = write_leaves(&entries, &leaves, size as usize)?;
        if root.len() <= ROOT_MAX {
            return Ok((root, len));
        }
        size *= 2;
    }
}

fn write_leaves(entries: &Path, leaves: &Path, size: usize) -> Result<(Vec<u8>, u64)> {
    let mut sink = BufWriter::new(File::create(leaves).map_err(io_err(leaves))?);
    let mut recs = read_entries(entries)?;
    let mut pointers = Vec::new();
    let mut buf = Vec::with_capacity(size);
    let mut off = 0u64;
    loop {
        buf.clear();
        for e in recs.by_ref().take(size) {
            buf.push(e?);
        }
        let Some(first) = buf.first() else {
            break;
        };
        let bytes = encode_dir(&buf);
        sink.write_all(&bytes).map_err(io_err(leaves))?;
        pointers.push(Entry {
            tile_id: first.tile_id,
            offset: off,
            len: bytes.len() as u32,
            run: 0,
        });
        off += bytes.len() as u64;
    }
    sink.flush().map_err(io_err(leaves))?;
    Ok((encode_dir(&pointers), off))
}

fn metadata_json(meta: &ArchiveMeta) -> Vec<u8> {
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
    m.insert(
        "engine_build".into(),
        blake3::Hash::from_bytes(meta.engine_build)
            .to_hex()
            .to_string()
            .into(),
    );
    m.insert(
        "profile_hash".into(),
        blake3::Hash::from_bytes(meta.profile_hash)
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

fn header(meta: &ArchiveMeta, t: &Totals, root: &[u8], metadata: &[u8], leaves_len: u64) -> Header {
    let root_off = HEADER_LEN as u64;
    let meta_off = root_off + root.len() as u64;
    let leaf_off = meta_off + metadata.len() as u64;
    let (min_zoom, max_zoom) = t.zooms.unwrap_or((meta.min_zoom, meta.max_zoom));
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
        data_len: t.data_len,
        addressed: t.addressed,
        entries: t.entries,
        contents: t.contents,
        min_zoom,
        max_zoom,
        bounds: [e7(b.min_lon), e7(b.min_lat), e7(b.max_lon), e7(b.max_lat)],
        center_zoom: min_zoom,
        center: [
            e7((b.min_lon + b.max_lon) / 2.0),
            e7((b.min_lat + b.max_lat) / 2.0),
        ],
    }
}

fn copy_file(path: &Path, w: &mut impl Write, sink: &Path) -> Result<()> {
    let mut f = File::open(path).map_err(io_err(path))?;
    io::copy(&mut f, w).map_err(io_err(sink))?;
    Ok(())
}

fn copy_ops(ops: &Path, srcs: &[PathBuf], w: &mut impl Write, sink: &Path) -> Result<()> {
    let mut last: Option<(u32, File)> = None;
    for rec in Records::<OP>::open(ops)? {
        let b = rec?;
        let (src, off, len) = (le_u32(&b, 0), le_u64(&b, 8), le_u64(&b, 16));
        let path = &srcs[src as usize];
        let mut file = match last.take() {
            Some((s, f)) if s == src => f,
            _ => File::open(path).map_err(io_err(path))?,
        };
        file.seek(SeekFrom::Start(off)).map_err(io_err(path))?;
        let copied = io::copy(&mut (&mut file).take(len), w).map_err(io_err(sink))?;
        if copied != len {
            return Err(format_err(path, "shorter than its entries say"));
        }
        last = Some((src, file));
    }
    Ok(())
}

// Rewrites the key rows with offsets absolute in the archive.
fn write_keys(
    rows: &Path,
    dest: &Path,
    meta: &ArchiveMeta,
    bind: &[u8; 16],
    base: u64,
) -> Result<()> {
    let mut w = BufWriter::new(File::create(dest).map_err(io_err(dest))?);
    w.write_all(&key_header(&meta.engine_build, bind, &meta.layers)?)
        .map_err(io_err(dest))?;
    for rec in Records::<ROW>::open(rows)? {
        let mut row = KeyRow::decode(&rec?);
        row.offset += base;
        w.write_all(&row.encode()).map_err(io_err(dest))?;
    }
    w.flush().map_err(io_err(dest))
}

#[cfg(test)]
mod tests {
    use kiln_core::report::Run;
    use kiln_core::{Bbox, Node};

    use super::*;
    use crate::{ItemWriter, UnitBytes, VectorLayer};

    const KEYS: [[u8; 16]; 3] = [[1; 16], [2; 16], [3; 16]];

    fn layer(id: &str) -> VectorLayer {
        VectorLayer {
            id: id.to_owned(),
            min_zoom: 1,
            max_zoom: 2,
            fields: Vec::new(),
        }
    }

    fn unit(layer: u16, key: Option<[u8; 16]>, bytes: &[u8]) -> UnitBytes<'_> {
        UnitBytes { layer, key, bytes }
    }

    fn write_items(work: &Path) -> Vec<ItemId> {
        let item = |z, x, y| ItemId {
            node: Node { z, x, y },
            start_zoom: 1,
            end_zoom: 2,
        };
        let (a, b, c) = (item(1, 0, 0), item(1, 1, 1), item(1, 0, 1));
        let fill = [unit(0, None, b"fill")];

        let mut w = ItemWriter::create(work, a, 1).expect("create");
        w.push(a.node, &[unit(0, Some(KEYS[0]), b"aaaa")])
            .expect("push");
        w.finish().expect("finish");
        let mut w = ItemWriter::create(work, a, 2).expect("create");
        for child in [a.node.children()[0], a.node.children()[2]] {
            w.push(child, &[unit(0, Some(KEYS[1]), b"child")])
                .expect("push");
        }
        w.finish().expect("finish");

        let mut w = ItemWriter::create(work, b, 1).expect("create");
        let both = [
            unit(0, Some(KEYS[0]), b"bb"),
            unit(1, Some(KEYS[2]), b"bbb"),
        ];
        w.push(b.node, &both).expect("push");
        w.finish().expect("finish");
        let mut w = ItemWriter::create(work, b, 2).expect("create");
        w.push_run(b.node, 2, &fill).expect("push");
        w.finish().expect("finish");

        let mut w = ItemWriter::create(work, c, 1).expect("create");
        w.push(c.node, &fill).expect("push");
        w.finish().expect("finish");
        let mut w = ItemWriter::create(work, c, 2).expect("create");
        w.push(c.node.children()[1], &[unit(1, Some(KEYS[2]), b"cc")])
            .expect("push");
        w.finish().expect("finish");
        vec![a, b, c]
    }

    // The archive must not depend on scheduling.
    #[test]
    fn the_item_order_does_not_change_the_archive_or_key_file() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir =
            std::env::temp_dir().join(format!("kiln-test-join-{}-{nanos}", std::process::id()));
        let work = dir.join("work");
        let items = write_items(&work);
        let meta = ArchiveMeta {
            name: "test".to_owned(),
            attribution: String::new(),
            layers: vec![layer("a"), layer("b")],
            min_zoom: 1,
            max_zoom: 2,
            bounds: Bbox {
                min_lon: -180.0,
                min_lat: -85.0,
                max_lon: 180.0,
                max_lat: 85.0,
            },
            extra: serde_json::Map::new(),
            engine_build: [4; 32],
            profile_hash: [5; 32],
            store_root: 6,
        };
        let join_in = |order: [usize; 3], name: &str| {
            let out = dir.join(name);
            let items: Vec<ItemId> = order.iter().map(|&i| items[i]).collect();
            join(&work, &items, &meta, &out, &mut Run::new("test", [0; 32])).expect("join");
            (
                fs::read(&out).expect("archive"),
                fs::read(keys_path(&out)).expect("keys"),
            )
        };
        let first = join_in([0, 1, 2], "first.pmtiles");
        let second = join_in([2, 0, 1], "second.pmtiles");
        fs::remove_dir_all(&dir).expect("cleanup");
        assert!(first.0 == second.0, "archives differ");
        assert!(first.1 == second.1, "key files differ");
    }
}
