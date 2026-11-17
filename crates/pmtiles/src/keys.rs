use std::path::{Path, PathBuf};

use memmap2::Mmap;

use crate::format::{format_err, le_u16, le_u32, le_u64};
use crate::{Result, VectorLayer, map_file};

const MAGIC: &[u8; 8] = b"KILNKEY1";
const FIXED: usize = 64;
pub(crate) const ROW: usize = 40;

// One key row; `offset` is relative to an item's data file, the data region or the archive, as the file holding it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct KeyRow {
    pub tile_id: u64,
    pub offset: u64,
    pub key: [u8; 16],
    pub len: u32,
    pub layer: u16,
}

impl KeyRow {
    pub(crate) fn encode(&self) -> [u8; ROW] {
        let mut b = [0u8; ROW];
        b[..8].copy_from_slice(&self.tile_id.to_le_bytes());
        b[8..16].copy_from_slice(&self.offset.to_le_bytes());
        b[16..32].copy_from_slice(&self.key);
        b[32..36].copy_from_slice(&self.len.to_le_bytes());
        b[36..38].copy_from_slice(&self.layer.to_le_bytes());
        b
    }

    pub(crate) fn decode(b: &[u8; ROW]) -> KeyRow {
        KeyRow {
            tile_id: le_u64(b, 0),
            offset: le_u64(b, 8),
            key: b[16..32].try_into().expect("16 bytes"),
            len: le_u32(b, 32),
            layer: le_u16(b, 36),
        }
    }
}

// Ties a key file to its archive: the archive's length and everything before its leaves.
pub(crate) fn binding(archive_len: u64, head: &[u8]) -> [u8; 16] {
    let mut h = blake3::Hasher::new();
    h.update(&archive_len.to_le_bytes());
    h.update(head);
    h.finalize().as_bytes()[..16].try_into().expect("16 bytes")
}

pub(crate) fn header(build: &[u8; 32], bind: &[u8; 16], layers: &[VectorLayer]) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(FIXED + 64);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(build);
    out.extend_from_slice(bind);
    out.extend_from_slice(&(layers.len() as u32).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    for layer in layers {
        let name = layer.id.as_bytes();
        let len = u16::try_from(name.len())
            .map_err(|_| format_err(Path::new(""), format!("layer name too long: {}", layer.id)))?;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(name);
    }
    out.resize(out.len().next_multiple_of(8), 0);
    let len = out.len() as u32;
    out[FIXED - 4..FIXED].copy_from_slice(&len.to_le_bytes());
    Ok(out)
}

pub(crate) fn keys_path(archive: &Path) -> PathBuf {
    let mut s = archive.as_os_str().to_owned();
    s.push(".keys");
    s.into()
}

// `<archive>.keys` as in PLAN 2.7.
pub(crate) struct KeyFile {
    map: Mmap,
    layers: Vec<String>,
    start: usize,
    pub(crate) bind: [u8; 16],
}

impl KeyFile {
    pub(crate) fn open(path: &Path) -> Result<KeyFile> {
        let map = map_file(path)?;
        let bad = |m: &str| format_err(path, m);
        if map.len() < FIXED || &map[..8] != MAGIC {
            return Err(bad("not a key file"));
        }
        let count = le_u32(&map, 56) as usize;
        let start = le_u32(&map, 60) as usize;
        if start < FIXED || start > map.len() || !(map.len() - start).is_multiple_of(ROW) {
            return Err(bad("truncated key file"));
        }
        let mut layers = Vec::with_capacity(count.min(map.len()));
        let mut at = FIXED;
        for _ in 0..count {
            let len = map.get(at..at + 2).map(|b| le_u16(b, 0) as usize);
            let name = len
                .and_then(|l| map.get(at + 2..at + 2 + l))
                .map(std::str::from_utf8);
            let Some(Ok(name)) = name else {
                return Err(bad("bad layer table"));
            };
            at += 2 + name.len();
            layers.push(name.to_owned());
        }
        let bind = map[40..56].try_into().expect("16 bytes");
        Ok(KeyFile {
            map,
            layers,
            start,
            bind,
        })
    }

    pub(crate) fn len(&self) -> usize {
        (self.map.len() - self.start) / ROW
    }

    pub(crate) fn row(&self, i: usize) -> KeyRow {
        let at = self.start + i * ROW;
        KeyRow::decode(self.map[at..at + ROW].try_into().expect("a whole row"))
    }

    pub(crate) fn key(&self, i: usize) -> &[u8; 16] {
        let at = self.start + i * ROW + 16;
        self.map[at..at + 16].try_into().expect("16 bytes")
    }

    pub(crate) fn layer_name(&self, layer: u16) -> Option<&str> {
        self.layers.get(usize::from(layer)).map(String::as_str)
    }

    pub(crate) fn layer_index(&self, name: &str) -> Option<u16> {
        let i = self.layers.iter().position(|l| l == name)?;
        u16::try_from(i).ok()
    }

    pub(crate) fn find(&self, tile_id: u64, layer: u16) -> Option<usize> {
        let (mut lo, mut hi) = (0, self.len());
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let r = self.row(mid);
            if (r.tile_id, r.layer) < (tile_id, layer) {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let r = (lo < self.len()).then(|| self.row(lo))?;
        (r.tile_id == tile_id && r.layer == layer).then_some(lo)
    }
}
