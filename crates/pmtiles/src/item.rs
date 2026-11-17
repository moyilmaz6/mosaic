use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use kiln_core::{ItemId, Node};

use crate::keys::KeyRow;
use crate::{PmtilesError, Result, UnitBytes, io_err};

pub(crate) const REC: usize = 40;
const FILL: u32 = 1;

// One run of tiles in an item's `.entries`: data tiles follow each other in `.data`, a fill names its blob by hash.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rec {
    pub tile_id: u64,
    pub run: u32,
    pub len: u32,
    pub fill: Option<[u8; 16]>,
}

impl Rec {
    pub(crate) fn encode(&self) -> [u8; REC] {
        let mut b = [0u8; REC];
        b[..8].copy_from_slice(&self.tile_id.to_le_bytes());
        b[8..12].copy_from_slice(&self.run.to_le_bytes());
        b[12..16].copy_from_slice(&self.len.to_le_bytes());
        if let Some(hash) = self.fill {
            b[16..20].copy_from_slice(&FILL.to_le_bytes());
            b[24..40].copy_from_slice(&hash);
        }
        b
    }

    pub(crate) fn decode(b: &[u8; REC]) -> Rec {
        use crate::format::{le_u32, le_u64};
        Rec {
            tile_id: le_u64(b, 0),
            run: le_u32(b, 8),
            len: le_u32(b, 12),
            fill: (le_u32(b, 16) == FILL).then(|| b[24..40].try_into().expect("16 bytes")),
        }
    }

    // Extends this run by `next` when both are the same fill and follow each other.
    pub(crate) fn absorb(&mut self, next: &Rec) -> bool {
        let same = self.fill.is_some()
            && self.fill == next.fill
            && self.tile_id + u64::from(self.run) == next.tile_id;
        match self.run.checked_add(next.run) {
            Some(run) if same => {
                self.run = run;
                true
            }
            _ => false,
        }
    }
}

pub(crate) fn item_file(work: &Path, item: ItemId, zoom: u8, ext: &str) -> PathBuf {
    let ItemId {
        node,
        start_zoom,
        end_zoom,
    } = item;
    work.join(format!("z{zoom:02}")).join(format!(
        "{start_zoom}-{end_zoom}-{}-{:x}.{ext}",
        node.z,
        node.hilbert()
    ))
}

// The first TileID under `node` at zoom `z`.
pub(crate) fn first_tile(node: Node, z: u8) -> u64 {
    let h = node.hilbert() << (2 * u32::from(z - node.z));
    Node::from_hilbert(z, h).tile_id()
}

// One item's output for one zoom: <work>/z<zz>/<item>.{data,entries,keys,fills}; `.entries` last.
pub struct ItemWriter {
    work: PathBuf,
    item: ItemId,
    zoom: u8,
    data: BufWriter<File>,
    keys: BufWriter<File>,
    fills: BufWriter<File>,
    entries: BufWriter<File>,
    data_pos: u64,
    seen: HashSet<[u8; 16]>,
    pending: Option<Rec>,
    next_id: u64,
}

const EXTS: [&str; 4] = ["data", "keys", "fills", "entries"];

impl ItemWriter {
    pub fn create(work: &Path, item: ItemId, zoom: u8) -> Result<ItemWriter> {
        if zoom < item.start_zoom || zoom > item.end_zoom || zoom < item.node.z {
            return Err(PmtilesError::Item {
                item,
                message: format!("zoom {zoom} is outside the item"),
            });
        }
        let open = |ext: &str| {
            let path = item_file(work, item, zoom, &format!("{ext}.tmp"));
            let dir = path.parent().unwrap_or(work);
            fs::create_dir_all(dir)
                .and_then(|()| File::create(&path))
                .map(BufWriter::new)
                .map_err(io_err(&path))
        };
        Ok(ItemWriter {
            work: work.to_path_buf(),
            item,
            zoom,
            data: open(EXTS[0])?,
            keys: open(EXTS[1])?,
            fills: open(EXTS[2])?,
            entries: open(EXTS[3])?,
            data_pos: 0,
            seen: HashSet::new(),
            pending: None,
            next_id: 0,
        })
    }

    // Tiles in TileID order; `units` in layer order. A tile with no units is not written.
    pub fn push(&mut self, tile: Node, units: &[UnitBytes]) -> Result<()> {
        if tile.z != self.zoom {
            return Err(self.fail(format!("tile {tile:?} is not at zoom {}", self.zoom)));
        }
        self.put(tile.tile_id(), 1, units)
    }

    // Every tile under `node` at zoom `z` is this same tile.
    pub fn push_run(&mut self, node: Node, z: u8, units: &[UnitBytes]) -> Result<()> {
        if z != self.zoom || z < node.z {
            return Err(self.fail(format!("run under {node:?} is not at zoom {}", self.zoom)));
        }
        let mut id = first_tile(node, z);
        let mut left = 1u64 << (2 * u32::from(z - node.z));
        while left > 0 {
            let run = u32::try_from(left).unwrap_or(u32::MAX);
            self.put(id, run, units)?;
            id += u64::from(run);
            left -= u64::from(run);
        }
        Ok(())
    }

    pub fn finish(mut self) -> Result<()> {
        self.flush_pending()?;
        for w in [
            &mut self.data,
            &mut self.keys,
            &mut self.fills,
            &mut self.entries,
        ] {
            w.flush().map_err(io_err(&self.work))?;
        }
        for ext in EXTS {
            let to = item_file(&self.work, self.item, self.zoom, ext);
            let from = item_file(&self.work, self.item, self.zoom, &format!("{ext}.tmp"));
            fs::rename(&from, &to).map_err(io_err(&from))?;
        }
        Ok(())
    }

    // True when the item's `.entries` file exists, i.e. the item is done.
    pub fn is_done(work: &Path, item: ItemId, zoom: u8) -> bool {
        item_file(work, item, zoom, "entries").exists()
    }

    fn fail(&self, message: String) -> PmtilesError {
        PmtilesError::Item {
            item: self.item,
            message,
        }
    }

    fn put(&mut self, id: u64, run: u32, units: &[UnitBytes]) -> Result<()> {
        let total: usize = units.iter().map(|u| u.bytes.len()).sum();
        if total == 0 {
            return Ok(());
        }
        let len = u32::try_from(total).map_err(|_| self.fail("tile over 4 GiB".into()))?;
        if id < self.next_id {
            return Err(self.fail("tiles are not in TileID order".into()));
        }
        if !units.windows(2).all(|w| w[0].layer < w[1].layer) {
            return Err(self.fail("units are not in layer order".into()));
        }
        self.next_id = id + u64::from(run);
        let fill = units.iter().all(|u| u.key.is_none()).then(|| {
            let mut h = blake3::Hasher::new();
            units.iter().for_each(|u| _ = h.update(u.bytes));
            h.finalize().as_bytes()[..16].try_into().expect("16 bytes")
        });
        let rec = Rec {
            tile_id: id,
            run,
            len,
            fill,
        };
        if self.pending.as_mut().is_some_and(|p| p.absorb(&rec)) {
            return Ok(());
        }
        self.flush_pending()?;
        match fill {
            Some(hash) if self.seen.insert(hash) => {
                let out = &mut self.fills;
                out.write_all(&hash)
                    .and_then(|()| out.write_all(&len.to_le_bytes()))
                    .and_then(|()| units.iter().try_for_each(|u| out.write_all(u.bytes)))
                    .map_err(io_err(&self.work))?;
            }
            Some(_) => {}
            None => self.write_data(id, units)?,
        }
        self.pending = Some(rec);
        Ok(())
    }

    fn write_data(&mut self, id: u64, units: &[UnitBytes]) -> Result<()> {
        for u in units {
            if let Some(key) = u.key {
                let row = KeyRow {
                    tile_id: id,
                    offset: self.data_pos,
                    key,
                    len: u.bytes.len() as u32,
                    layer: u.layer,
                };
                self.keys
                    .write_all(&row.encode())
                    .map_err(io_err(&self.work))?;
            }
            self.data.write_all(u.bytes).map_err(io_err(&self.work))?;
            self.data_pos += u.bytes.len() as u64;
        }
        Ok(())
    }

    fn flush_pending(&mut self) -> Result<()> {
        if let Some(rec) = self.pending.take() {
            self.entries
                .write_all(&rec.encode())
                .map_err(io_err(&self.work))?;
        }
        Ok(())
    }
}
