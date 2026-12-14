use std::collections::{HashMap, HashSet};

use kiln_pmtiles::{DirEntry, Header, decode_dir, find, tile_id, unpack};
use serde::Deserialize;
use tessera::Manifest;

use crate::globe::TileKey;

// A span of the archive's bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Range {
    pub offset: u64,
    pub len: u64,
    pub generation: u64,
}

// What the map needs from the tiles' host: an archive's bytes, or a tile set's manifest or tile; one for an older `generation` is dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Range(Range),
    Manifest { generation: u64 },
    Tile { key: TileKey, generation: u64 },
}

// The first `structure` parts are the archive's header, root, metadata and leaf directories, or the tile set's manifest.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    pub parts: Vec<Part>,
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
    Empty(TileKey),
    Bad(String),
}

pub(crate) enum Lookup {
    Tile(Part),
    Leaf(Part, u64),
    Missing,
}

#[derive(Deserialize)]
struct Deepest {
    max_zoom: u8,
}

pub(crate) struct Source {
    generation: u64,
    tile_set: bool,
    max_zoom: Option<u8>,
    head: Option<Header>,
    root: Option<Vec<DirEntry>>,
    meta: bool,
    broken: bool,
    leaves: HashMap<u64, Vec<DirEntry>>,
    asked: HashMap<Part, Want>,
}

impl Part {
    pub(crate) fn generation(self) -> u64 {
        match self {
            Part::Range(range) => range.generation,
            Part::Manifest { generation } | Part::Tile { generation, .. } => generation,
        }
    }
}

impl Source {
    pub(crate) fn archive() -> Source {
        Source::new(false)
    }

    pub(crate) fn tile_set() -> Source {
        Source::new(true)
    }

    fn new(tile_set: bool) -> Source {
        Source {
            generation: crate::generation(),
            tile_set,
            max_zoom: None,
            head: None,
            root: None,
            meta: false,
            broken: false,
            leaves: HashMap::new(),
            asked: HashMap::new(),
        }
    }

    pub(crate) fn max_zoom(&self) -> Option<u8> {
        self.max_zoom
    }

    pub(crate) fn needs(&self) -> Vec<Part> {
        if self.broken {
            return Vec::new();
        }
        if self.tile_set {
            return match self.meta {
                true => Vec::new(),
                false => vec![self.manifest()],
            };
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
        if self.tile_set {
            return Lookup::Tile(Part::Tile {
                key,
                generation: self.generation,
            });
        }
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

    pub(crate) fn ask_leaf(&mut self, part: Part, at: u64) {
        self.asked.insert(part, Want::Leaf(at));
    }

    pub(crate) fn ask_tile(&mut self, part: Part, key: TileKey) {
        match self
            .asked
            .entry(part)
            .or_insert_with(|| Want::Tiles(Vec::new()))
        {
            Want::Tiles(keys) if !keys.contains(&key) => keys.push(key),
            _ => {}
        }
    }

    // Past `ASKED` remembered parts, forgets those not wanted now; a fetch the host dropped is never delivered.
    pub(crate) fn settle(&mut self, wanted: &HashSet<Part>) {
        if self.asked.len() > ASKED {
            self.asked.retain(|part, _| wanted.contains(part));
        }
    }

    pub(crate) fn deliver<'a>(&mut self, part: Part, bytes: &'a [u8]) -> Vec<Got<'a>> {
        let mut got = Vec::new();
        if part.generation() != self.generation {
            return got;
        }
        match (self.head, part) {
            (_, Part::Manifest { .. }) if self.tile_set && !self.meta => got.push(self.meta(bytes)),
            (None, _) if !self.tile_set && part == self.range(0, START) => {
                self.started(bytes, &mut got)
            }
            (Some(head), _)
                if self.root.is_none() && part == self.range(head.root_off, head.root_len) =>
            {
                self.root(bytes, &mut got)
            }
            (Some(head), _) if !self.meta && part == self.range(head.meta_off, head.meta_len) => {
                got.push(self.meta(bytes))
            }
            _ => match self.asked.remove(&part) {
                Some(Want::Leaf(at)) => {
                    let leaf = self.unpacked(bytes).and_then(|b| decode_dir(&b));
                    if leaf.is_none() {
                        got.push(Got::Bad(format!("bad leaf directory at {at}")));
                    }
                    self.leaves.insert(at, leaf.unwrap_or_default());
                }
                Some(Want::Tiles(keys)) if bytes.is_empty() && self.tile_set => {
                    got.extend(keys.into_iter().map(Got::Empty))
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
        self.max_zoom = Some(head.max_zoom);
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
        let read = match self.tile_set {
            true => self.read_tile_set(bytes),
            false => match self.unpacked(bytes) {
                None => Err("bad metadata".into()),
                Some(json) => Manifest::from_json(&json).map_err(|e| format!("manifest: {e}")),
            },
        };
        match read {
            Ok(manifest) => Got::Manifest(manifest),
            Err(why) => {
                self.broken = true;
                Got::Bad(why)
            }
        }
    }

    fn read_tile_set(&mut self, json: &[u8]) -> Result<Manifest, String> {
        let deepest: Deepest =
            serde_json::from_slice(json).map_err(|e| format!("manifest: {e}"))?;
        let manifest = Manifest::from_json(json).map_err(|e| format!("manifest: {e}"))?;
        self.max_zoom = Some(deepest.max_zoom);
        Ok(manifest)
    }

    fn manifest(&self) -> Part {
        Part::Manifest {
            generation: self.generation,
        }
    }

    fn range(&self, offset: u64, len: u64) -> Part {
        Part::Range(Range {
            offset,
            len,
            generation: self.generation,
        })
    }

    fn unpacked(&self, bytes: &[u8]) -> Option<Vec<u8>> {
        Some(unpack(self.head?.gzipped, bytes)?.into_owned())
    }
}
