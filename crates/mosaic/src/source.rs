use std::collections::{HashMap, HashSet};

use kiln_pmtiles::{DirEntry, Header, decode_dir, find, tile_id, unpack};
use tessera::Manifest;

use crate::globe::TileKey;

// A span of the archive's bytes the map needs from the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Range {
    pub offset: u64,
    pub len: u64,
}

// The first `structure` ranges are the archive's header, root, metadata and leaf directories.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    pub ranges: Vec<Range>,
    pub structure: usize,
}

const START: Range = Range {
    offset: 0,
    len: 16_384,
};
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

#[derive(Default)]
pub(crate) struct Source {
    head: Option<Header>,
    root: Option<Vec<DirEntry>>,
    meta: bool,
    broken: bool,
    leaves: HashMap<u64, Vec<DirEntry>>,
    asked: HashMap<Range, Want>,
}

impl Source {
    pub(crate) fn header(&self) -> Option<&Header> {
        self.head.as_ref()
    }

    pub(crate) fn needs(&self) -> Vec<Range> {
        if self.broken {
            return Vec::new();
        }
        let Some(head) = self.head else {
            return vec![START];
        };
        let mut out = Vec::new();
        if self.root.is_none() {
            out.push(root_range(&head));
        }
        if !self.meta {
            out.push(meta_range(&head));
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
                let range = Range {
                    offset: head.leaf_off.saturating_add(entry.offset),
                    len: u64::from(entry.len),
                };
                return Lookup::Leaf(range, entry.offset);
            };
            match find(leaf, id) {
                Some(e) if e.run != 0 => entry = e,
                _ => return Lookup::Missing,
            }
        }
        Lookup::Tile(Range {
            offset: head.data_off.saturating_add(entry.offset),
            len: u64::from(entry.len),
        })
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
        match self.head {
            None if range == START => self.started(bytes, &mut got),
            Some(head) if self.root.is_none() && range == root_range(&head) => {
                self.root(bytes, &mut got)
            }
            Some(head) if !self.meta && range == meta_range(&head) => got.push(self.meta(bytes)),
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
        let held = |r: Range| {
            let end = r.offset.checked_add(r.len)?;
            bytes.get(usize::try_from(r.offset).ok()?..usize::try_from(end).ok()?)
        };
        if let Some(root) = held(root_range(&head)) {
            self.root(root, got);
        }
        if let Some(meta) = held(meta_range(&head)) {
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

    fn unpacked(&self, bytes: &[u8]) -> Option<Vec<u8>> {
        Some(unpack(self.head?.gzipped, bytes)?.into_owned())
    }
}

fn root_range(head: &Header) -> Range {
    Range {
        offset: head.root_off,
        len: head.root_len,
    }
}

fn meta_range(head: &Header) -> Range {
    Range {
        offset: head.meta_off,
        len: head.meta_len,
    }
}
