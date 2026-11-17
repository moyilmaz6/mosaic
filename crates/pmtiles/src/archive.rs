use std::path::Path;

use memmap2::Mmap;

use crate::format::{Entry, Header, ROOT_MAX, decode_dir, format_err};
use crate::keys::{KeyFile, binding, keys_path};
use crate::{Result, map_file};

// An archive and its key file, memory-mapped; the cache of the next bake and what kiln-check reads.
pub struct Archive {
    map: Mmap,
    head: Header,
    root: Vec<Entry>,
    keys: KeyFile,
    metadata: serde_json::Map<String, serde_json::Value>,
}

impl Archive {
    pub fn open(path: &Path) -> Result<Archive> {
        let map = map_file(path)?;
        let bad = |m: &str| format_err(path, m);
        let head = Header::decode(&map).ok_or_else(|| bad("not an uncompressed MLT PMTiles v3"))?;
        let archive_len = map.len() as u64;
        let within = |off: u64, len: u64| off.checked_add(len).is_some_and(|e| e <= archive_len);
        if !(within(head.root_off, head.root_len)
            && within(head.meta_off, head.meta_len)
            && within(head.leaf_off, head.leaf_len)
            && within(head.data_off, head.data_len)
            && head.leaf_off >= head.meta_off + head.meta_len)
        {
            return Err(bad("sections outside the file"));
        }
        let section = |off: u64, len: u64| &map[off as usize..(off + len) as usize];
        let root = decode_dir(section(head.root_off, head.root_len))
            .ok_or_else(|| bad("bad root directory"))?;
        let metadata = match serde_json::from_slice(section(head.meta_off, head.meta_len)) {
            Ok(serde_json::Value::Object(m)) => m,
            _ => return Err(bad("bad metadata")),
        };
        let keys_file = keys_path(path);
        let keys = KeyFile::open(&keys_file)?;
        if keys.bind != binding(archive_len, &map[..head.leaf_off as usize]) {
            return Err(format_err(&keys_file, "belongs to another archive"));
        }
        Ok(Archive {
            map,
            head,
            root,
            keys,
            metadata,
        })
    }

    // The unit's key and bytes, or None when it has no key row.
    pub fn unit(&self, tile_id: u64, layer: &str) -> Option<(&[u8; 16], &[u8])> {
        let i = self.keys.find(tile_id, self.keys.layer_index(layer)?)?;
        let row = self.keys.row(i);
        let end = row.offset.checked_add(u64::from(row.len))?;
        let bytes = self.map.get(row.offset as usize..end as usize)?;
        Some((self.keys.key(i), bytes))
    }

    // Every unit with a key row as (tile id, layer name, key, bytes), in (tile id, layer) order.
    pub fn units(&self) -> impl Iterator<Item = (u64, &str, &[u8; 16], &[u8])> + '_ {
        (0..self.keys.len()).filter_map(|i| {
            let row = self.keys.row(i);
            let end = row.offset.checked_add(u64::from(row.len))?;
            let bytes = self.map.get(row.offset as usize..end as usize)?;
            Some((
                row.tile_id,
                self.keys.layer_name(row.layer)?,
                self.keys.key(i),
                bytes,
            ))
        })
    }

    // Every stored tile as (first tile id, run length, bytes), in TileID order.
    pub fn tiles(&self) -> impl Iterator<Item = (u64, u64, &[u8])> + '_ {
        self.entries()
            .filter_map(|e| Some((e.tile_id, u64::from(e.run), self.bytes(&e)?)))
    }

    pub fn tile(&self, tile_id: u64) -> Option<&[u8]> {
        let mut e = find(&self.root, tile_id)?;
        if e.run == 0 {
            e = find(&self.leaf(&e)?, tile_id)?;
        }
        (e.run != 0 && tile_id - e.tile_id < u64::from(e.run)).then(|| self.bytes(&e))?
    }

    // The metadata JSON object.
    pub fn metadata(&self) -> &serde_json::Map<String, serde_json::Value> {
        &self.metadata
    }

    // The read-back self-check of a finished archive: directory order and offsets, header counts, the root size and the key rows.
    pub(crate) fn check(&self, path: &Path) -> Result<()> {
        let bad = |m: String| format_err(path, m);
        if self.head.root_len as usize > ROOT_MAX && self.head.leaf_len == 0 {
            return Err(bad("root directory over 16257 bytes".into()));
        }
        let (mut next_tile, mut next_offset) = (0u64, 0u64);
        let (mut entries, mut addressed, mut contents) = (0u64, 0u64, 0u64);
        for p in self.root.iter().filter(|e| e.run == 0) {
            if self.leaf(p).is_none() {
                return Err(bad(format!("bad leaf directory at tile {}", p.tile_id)));
            }
        }
        for e in self.entries() {
            if e.run == 0 || e.len == 0 || e.tile_id < next_tile {
                return Err(bad(format!("bad directory entry at tile {}", e.tile_id)));
            }
            if e.offset == next_offset {
                next_offset += u64::from(e.len);
                contents += 1;
            } else if e.offset > next_offset {
                return Err(bad(format!("gap in tile data at tile {}", e.tile_id)));
            }
            if self.bytes(&e).is_none() {
                return Err(bad(format!("tile {} outside the data", e.tile_id)));
            }
            next_tile = e.tile_id + u64::from(e.run);
            entries += 1;
            addressed += u64::from(e.run);
        }
        let h = &self.head;
        if (entries, addressed, contents, next_offset)
            != (h.entries, h.addressed, h.contents, h.data_len)
        {
            return Err(bad("header counts disagree with the directories".into()));
        }
        let mut last = (0, 0);
        for i in 0..self.keys.len() {
            let r = self.keys.row(i);
            let end = r.offset + u64::from(r.len);
            if (r.tile_id, r.layer) <= last && i > 0
                || r.offset < h.data_off
                || end > h.data_off + h.data_len
            {
                return Err(bad(format!("bad key row {i}")));
            }
            last = (r.tile_id, r.layer);
        }
        Ok(())
    }

    fn entries(&self) -> impl Iterator<Item = Entry> + '_ {
        self.root.iter().flat_map(|e| {
            if e.run == 0 {
                self.leaf(e).unwrap_or_default()
            } else {
                vec![*e]
            }
        })
    }

    fn leaf(&self, pointer: &Entry) -> Option<Vec<Entry>> {
        let end = pointer.offset.checked_add(u64::from(pointer.len))?;
        if end > self.head.leaf_len {
            return None;
        }
        let from = self.head.leaf_off + pointer.offset;
        decode_dir(&self.map[from as usize..(from + u64::from(pointer.len)) as usize])
    }

    fn bytes(&self, e: &Entry) -> Option<&[u8]> {
        let from = self.head.data_off.checked_add(e.offset)?;
        let to = from.checked_add(u64::from(e.len))?;
        if to > self.head.data_off + self.head.data_len {
            return None;
        }
        self.map.get(from as usize..to as usize)
    }
}

// The last entry starting at or before `tile_id`.
fn find(entries: &[Entry], tile_id: u64) -> Option<Entry> {
    let i = entries.partition_point(|e| e.tile_id <= tile_id);
    entries.get(i.checked_sub(1)?).copied()
}
