use std::path::Path;

use memmap2::Mmap;

use super::{Result, format_err, map_file};
use crate::format::{DirEntry, Header, decode_dir, find, unpack};

// An archive, memory-mapped.
pub struct Archive {
    map: Mmap,
    head: Header,
    root: Vec<DirEntry>,
    metadata: serde_json::Map<String, serde_json::Value>,
}

impl Archive {
    pub fn open(path: &Path) -> Result<Archive> {
        let map = map_file(path)?;
        let bad = |m: &str| format_err(path, m);
        let head = Header::decode(&map).map_err(|e| bad(&e.to_string()))?;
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
        let section =
            |off: u64, len: u64| unpack(head.gzipped, &map[off as usize..(off + len) as usize]);
        let root = section(head.root_off, head.root_len)
            .and_then(|b| decode_dir(&b))
            .ok_or_else(|| bad("bad root directory"))?;
        let metadata =
            match section(head.meta_off, head.meta_len).map(|b| serde_json::from_slice(&b)) {
                Some(Ok(serde_json::Value::Object(m))) => m,
                _ => return Err(bad("bad metadata")),
            };
        Ok(Archive {
            map,
            head,
            root,
            metadata,
        })
    }

    // Every stored tile as (first tile id, run length, bytes), in TileID order.
    pub fn tiles(&self) -> impl Iterator<Item = (u64, u64, &[u8])> + '_ {
        self.entries()
            .filter_map(|e| Some((e.tile_id, u64::from(e.run), self.bytes(&e)?)))
    }

    // Every stored tile as (tile id, bytes), in TileID order, runs expanded.
    pub fn each_tile(&self) -> impl Iterator<Item = (u64, &[u8])> + '_ {
        self.tiles()
            .flat_map(|(first, run, bytes)| (first..first + run).map(move |id| (id, bytes)))
    }

    pub fn tile(&self, tile_id: u64) -> Option<&[u8]> {
        let mut e = find(&self.root, tile_id)?;
        if e.run == 0 {
            e = find(&self.leaf(&e)?, tile_id)?;
        }
        (e.run != 0).then(|| self.bytes(&e))?
    }

    // The metadata JSON object.
    pub fn metadata(&self) -> &serde_json::Map<String, serde_json::Value> {
        &self.metadata
    }

    // The file's bytes from `offset`, at most `len` of them; empty past the end.
    pub fn range(&self, offset: u64, len: u64) -> &[u8] {
        let from = offset.min(self.map.len() as u64);
        let to = offset.saturating_add(len).min(self.map.len() as u64);
        &self.map[from as usize..to as usize]
    }

    fn entries(&self) -> impl Iterator<Item = DirEntry> + '_ {
        self.root.iter().flat_map(|e| {
            if e.run == 0 {
                self.leaf(e).unwrap_or_default()
            } else {
                vec![*e]
            }
        })
    }

    fn leaf(&self, pointer: &DirEntry) -> Option<Vec<DirEntry>> {
        let end = pointer.offset.checked_add(u64::from(pointer.len))?;
        if end > self.head.leaf_len {
            return None;
        }
        let from = self.head.leaf_off + pointer.offset;
        let bytes = &self.map[from as usize..(from + u64::from(pointer.len)) as usize];
        decode_dir(&unpack(self.head.gzipped, bytes)?)
    }

    fn bytes(&self, e: &DirEntry) -> Option<&[u8]> {
        let from = self.head.data_off.checked_add(e.offset)?;
        let to = from.checked_add(u64::from(e.len))?;
        if to > self.head.data_off + self.head.data_len {
            return None;
        }
        self.map.get(from as usize..to as usize)
    }
}
