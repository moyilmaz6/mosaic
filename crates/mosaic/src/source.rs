use std::collections::{HashMap, HashSet};

use kiln_pmtiles::{DirEntry, Header, decode_dir, find, tile_id, unpack};
use tessera::Manifest;

use crate::globe::TileKey;

// A span of the archive's bytes the map needs from the host; bytes for an older `generation` are dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Range {
    pub offset: u64,
    pub len: u64,
    pub generation: u64,
}

// The first `structure` ranges are the archive's header, root, metadata and leaf directories.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    pub ranges: Vec<Range>,
    pub structure: usize,
}

const START: u64 = 16_384;
const ASKED: usize = 1024;

enum Want {
    Leaf(u64),
    Tiles(Vec<TileKey>),
}

pub(crate) enum Got<'a> {
    Manifest(Manifest),
    Tile(TileKey, &'a [u8]),
    Bad(String),
}

pub(crate) enum Lookup {
    Tile(Range),
    Leaf(Range, u64),
    Missing,
}

pub(crate) struct Source {
    generation: u64,
    head: Option<Header>,
    root: Option<Vec<DirEntry>>,
    meta: bool,
    broken: bool,
    leaves: HashMap<u64, Vec<DirEntry>>,
    asked: HashMap<Range, Want>,
}

impl Source {
    pub(crate) fn new() -> Source {
        Source {
            generation: crate::generation(),
            head: None,
            root: None,
            meta: false,
            broken: false,
            leaves: HashMap::new(),
            asked: HashMap::new(),
        }
    }

    pub(crate) fn header(&self) -> Option<&Header> {
        self.head.as_ref()
    }

    pub(crate) fn needs(&self) -> Vec<Range> {
        if self.broken {
            return Vec::new();
        }
        let Some(head) = self.head else {
            return vec![self.range(0, START)];
        };
        let mut out = Vec::new();
        if self.root.is_none() {
            out.push(self.range(head.root_off, head.root_len));
        }
        if !self.meta {
            out.push(self.range(head.meta_off, head.meta_len));
        }
        out
    }

    pub(crate) fn lookup(&self, key: TileKey) -> Lookup {
        let (Some(head), Some(root)) = (self.head, self.root.as_ref()) else {
            return Lookup::Missing;
        };
        let id = tile_id(key.z, key.x, key.y);
        let Some(mut entry) = find(root, id) else {
            return Lookup::Missing;
        };
        if entry.run == 0 {
            let Some(leaf) = self.leaves.get(&entry.offset) else {
                let range = self.range(
                    head.leaf_off.saturating_add(entry.offset),
                    u64::from(entry.len),
                );
                return Lookup::Leaf(range, entry.offset);
            };
            match find(leaf, id) {
                Some(e) if e.run != 0 => entry = e,
                _ => return Lookup::Missing,
            }
        }
        Lookup::Tile(self.range(
            head.data_off.saturating_add(entry.offset),
            u64::from(entry.len),
        ))
    }

    pub(crate) fn ask_leaf(&mut self, range: Range, at: u64) {
        self.asked.insert(range, Want::Leaf(at));
    }

    pub(crate) fn ask_tile(&mut self, range: Range, key: TileKey) {
        match self
            .asked
            .entry(range)
            .or_insert_with(|| Want::Tiles(Vec::new()))
        {
            Want::Tiles(keys) if !keys.contains(&key) => keys.push(key),
            _ => {}
        }
    }

    // Past `ASKED` remembered ranges, forgets those not wanted now; a fetch the host dropped is never delivered.
    pub(crate) fn settle(&mut self, wanted: &HashSet<Range>) {
        if self.asked.len() > ASKED {
            self.asked.retain(|range, _| wanted.contains(range));
        }
    }

    pub(crate) fn deliver<'a>(&mut self, range: Range, bytes: &'a [u8]) -> Vec<Got<'a>> {
        let mut got = Vec::new();
        if range.generation != self.generation {
            return got;
        }
        match self.head {
            None if range == self.range(0, START) => self.started(bytes, &mut got),
            Some(head)
                if self.root.is_none() && range == self.range(head.root_off, head.root_len) =>
            {
                self.root(bytes, &mut got)
            }
            Some(head) if !self.meta && range == self.range(head.meta_off, head.meta_len) => {
                got.push(self.meta(bytes))
            }
            _ => match self.asked.remove(&range) {
                Some(Want::Leaf(at)) => {
                    let leaf = self.unpacked(bytes).and_then(|b| decode_dir(&b));
                    if leaf.is_none() {
                        got.push(Got::Bad(format!("bad leaf directory at {at}")));
                    }
                    self.leaves.insert(at, leaf.unwrap_or_default());
                }
                Some(Want::Tiles(keys)) => {
                    got.extend(keys.into_iter().map(|k| Got::Tile(k, bytes)))
                }
                None => {}
            },
        }
        got
    }

    fn started(&mut self, bytes: &[u8], got: &mut Vec<Got<'_>>) {
        let head = match Header::decode(bytes) {
            Ok(head) => head,
            Err(e) => {
                self.broken = true;
                return got.push(Got::Bad(e.to_string()));
            }
        };
        self.head = Some(head);
        let held = |offset: u64, len: u64| {
            let end = offset.checked_add(len)?;
            bytes.get(usize::try_from(offset).ok()?..usize::try_from(end).ok()?)
        };
        if let Some(root) = held(head.root_off, head.root_len) {
            self.root(root, got);
        }
        if let Some(meta) = held(head.meta_off, head.meta_len) {
            got.push(self.meta(meta));
        }
    }

    fn root(&mut self, bytes: &[u8], got: &mut Vec<Got<'_>>) {
        match self.unpacked(bytes).and_then(|b| decode_dir(&b)) {
            Some(root) => self.root = Some(root),
            None => {
                self.broken = true;
                got.push(Got::Bad("bad root directory".into()));
            }
        }
    }

    fn meta<'a>(&mut self, bytes: &[u8]) -> Got<'a> {
        self.meta = true;
        let read = match self.unpacked(bytes) {
            None => Got::Bad("bad metadata".into()),
            Some(json) => match Manifest::from_json(&json) {
                Ok(manifest) => Got::Manifest(manifest),
                Err(e) => Got::Bad(format!("manifest: {e}")),
            },
        };
        if matches!(read, Got::Bad(_)) {
            self.broken = true;
        }
        read
    }

    fn range(&self, offset: u64, len: u64) -> Range {
        Range {
            offset,
            len,
            generation: self.generation,
        }
    }

    fn unpacked(&self, bytes: &[u8]) -> Option<Vec<u8>> {
        Some(unpack(self.head?.gzipped, bytes)?.into_owned())
    }
}
