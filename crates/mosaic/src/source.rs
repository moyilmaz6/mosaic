use std::collections::HashMap;
use std::mem;

use kiln_pmtiles::{DirEntry, Header, decode_dir, find, tile_id, unpack};
use tessera::Manifest;

use crate::globe::TileKey;

// A span of the archive's bytes the map needs from the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Range {
    pub offset: u64,
    pub len: u64,
}

const START: Range = Range {
    offset: 0,
    len: 16_384,
};

#[derive(Clone, Copy, Debug)]
enum Want {
    Start,
    Root,
    Meta,
    Leaf(u64),
    Tile(TileKey),
}

pub(crate) enum Got<'a> {
    Manifest(Manifest),
    Tile(TileKey, &'a [u8]),
    Bad(String),
}

pub(crate) enum Lookup {
    Asked,
    Missing,
    Wait,
}

#[derive(Default)]
pub(crate) struct Source {
    started: bool,
    head: Option<Header>,
    root: Option<Vec<DirEntry>>,
    leaves: HashMap<u64, Option<Vec<DirEntry>>>,
    asked: HashMap<Range, Vec<Want>>,
    fresh: Vec<Range>,
}

impl Source {
    pub(crate) fn header(&self) -> Option<&Header> {
        self.head.as_ref()
    }

    pub(crate) fn start(&mut self) {
        if !mem::replace(&mut self.started, true) {
            self.ask(START, Want::Start);
        }
    }

    pub(crate) fn take_fresh(&mut self) -> Vec<Range> {
        mem::take(&mut self.fresh)
    }

    pub(crate) fn fail(&mut self, range: Range) -> Vec<TileKey> {
        let mut tiles = Vec::new();
        for want in self.asked.remove(&range).unwrap_or_default() {
            match want {
                Want::Start | Want::Root | Want::Meta => self.started = false,
                Want::Leaf(at) => {
                    self.leaves.remove(&at);
                }
                Want::Tile(key) => tiles.push(key),
            }
        }
        tiles
    }

    pub(crate) fn lookup(&mut self, key: TileKey) -> Lookup {
        let (Some(head), Some(root)) = (self.head, self.root.as_ref()) else {
            return Lookup::Wait;
        };
        let id = tile_id(key.z, key.x, key.y);
        let Some(mut entry) = find(root, id) else {
            return Lookup::Missing;
        };
        if entry.run == 0 {
            match self.leaves.get(&entry.offset) {
                Some(Some(leaf)) => match find(leaf, id) {
                    Some(e) if e.run != 0 => entry = e,
                    _ => return Lookup::Missing,
                },
                Some(None) => return Lookup::Wait,
                None => {
                    self.leaves.insert(entry.offset, None);
                    let range = Range {
                        offset: head.leaf_off.saturating_add(entry.offset),
                        len: u64::from(entry.len),
                    };
                    self.ask(range, Want::Leaf(entry.offset));
                    return Lookup::Wait;
                }
            }
        }
        let range = Range {
            offset: head.data_off.saturating_add(entry.offset),
            len: u64::from(entry.len),
        };
        self.ask(range, Want::Tile(key));
        Lookup::Asked
    }

    pub(crate) fn deliver<'a>(&mut self, range: Range, bytes: &'a [u8]) -> Vec<Got<'a>> {
        let mut got = Vec::new();
        for want in self.asked.remove(&range).unwrap_or_default() {
            match want {
                Want::Start => self.started(bytes, &mut got),
                Want::Root => self.root(bytes, &mut got),
                Want::Meta => got.push(self.meta(bytes)),
                Want::Leaf(at) => {
                    let leaf = self.unpacked(bytes).and_then(|b| decode_dir(&b));
                    if leaf.is_none() {
                        got.push(Got::Bad(format!("bad leaf directory at {at}")));
                    }
                    self.leaves.insert(at, Some(leaf.unwrap_or_default()));
                }
                Want::Tile(key) => got.push(Got::Tile(key, bytes)),
            }
        }
        got
    }

    fn started<'a>(&mut self, bytes: &[u8], got: &mut Vec<Got<'a>>) {
        let head = match Header::decode(bytes) {
            Ok(head) => head,
            Err(e) => return got.push(Got::Bad(e.to_string())),
        };
        self.head = Some(head);
        let held = |off: u64, len: u64| {
            let end = off.checked_add(len)?;
            bytes.get(usize::try_from(off).ok()?..usize::try_from(end).ok()?)
        };
        match held(head.root_off, head.root_len) {
            Some(root) => self.root(root, got),
            None => self.ask(
                Range {
                    offset: head.root_off,
                    len: head.root_len,
                },
                Want::Root,
            ),
        }
        match held(head.meta_off, head.meta_len) {
            Some(meta) => got.push(self.meta(meta)),
            None => self.ask(
                Range {
                    offset: head.meta_off,
                    len: head.meta_len,
                },
                Want::Meta,
            ),
        }
    }

    fn root(&mut self, bytes: &[u8], got: &mut Vec<Got<'_>>) {
        match self.unpacked(bytes).and_then(|b| decode_dir(&b)) {
            Some(root) => self.root = Some(root),
            None => got.push(Got::Bad("bad root directory".into())),
        }
    }

    fn meta<'a>(&self, bytes: &[u8]) -> Got<'a> {
        let Some(json) = self.unpacked(bytes) else {
            return Got::Bad("bad metadata".into());
        };
        match Manifest::from_json(&json) {
            Ok(manifest) => Got::Manifest(manifest),
            Err(e) => Got::Bad(format!("manifest: {e}")),
        }
    }

    fn unpacked(&self, bytes: &[u8]) -> Option<Vec<u8>> {
        Some(unpack(self.head?.gzipped, bytes)?.into_owned())
    }

    fn ask(&mut self, range: Range, want: Want) {
        let wants = self.asked.entry(range).or_default();
        if wants.is_empty() {
            self.fresh.push(range);
        }
        wants.push(want);
    }
}
