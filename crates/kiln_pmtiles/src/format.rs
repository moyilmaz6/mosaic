use std::borrow::Cow;
use std::io::{Read, Write};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;

pub const HEADER_LEN: usize = 127;
pub(crate) const ROOT_MAX: usize = 16_384 - HEADER_LEN;
const NO_COMPRESSION: u8 = 1;
const GZIP: u8 = 2;
const OTHER: u8 = 0;
const DEFLATE_RATIO: u64 = 1032;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FormatError {
    #[error("not a PMTiles v3 archive")]
    NotPmtiles,
    #[error("directory compression {0} is neither none nor gzip")]
    Internal(u8),
    #[error("tile compression {0}, expected 1 (none)")]
    TileCompression(u8),
    #[error("tile type {0}, expected 0 (other)")]
    TileType(u8),
}

pub(crate) fn le_u64(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().expect("8 bytes"))
}

pub(crate) fn le_u32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().expect("4 bytes"))
}

// A directory entry; `run` is 0 for a pointer to a leaf directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirEntry {
    pub tile_id: u64,
    pub offset: u64,
    pub len: u32,
    pub run: u32,
}

pub(crate) const ENTRY_LEN: usize = 24;

impl DirEntry {
    pub(crate) fn to_le_bytes(self) -> [u8; ENTRY_LEN] {
        let mut b = [0; ENTRY_LEN];
        b[0..8].copy_from_slice(&self.tile_id.to_le_bytes());
        b[8..16].copy_from_slice(&self.offset.to_le_bytes());
        b[16..20].copy_from_slice(&self.len.to_le_bytes());
        b[20..24].copy_from_slice(&self.run.to_le_bytes());
        b
    }

    pub(crate) fn from_le_bytes(b: &[u8; ENTRY_LEN]) -> DirEntry {
        DirEntry {
            tile_id: le_u64(b, 0),
            offset: le_u64(b, 8),
            len: le_u32(b, 16),
            run: le_u32(b, 20),
        }
    }
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 & 0x7f | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn get_varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let b = *buf.get(*pos)?;
        *pos += 1;
        v |= u64::from(b & 0x7f) << shift;
        if b & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

pub(crate) fn encode_dir(entries: &[DirEntry]) -> Vec<u8> {
    let mut out = Vec::with_capacity(entries.len() * 8 + 4);
    put_varint(&mut out, entries.len() as u64);
    let mut last = 0;
    for e in entries {
        put_varint(&mut out, e.tile_id - last);
        last = e.tile_id;
    }
    for e in entries {
        put_varint(&mut out, u64::from(e.run));
    }
    for e in entries {
        put_varint(&mut out, u64::from(e.len));
    }
    let mut end = 0;
    for (i, e) in entries.iter().enumerate() {
        put_varint(
            &mut out,
            if i > 0 && e.offset == end {
                0
            } else {
                e.offset + 1
            },
        );
        end = e.offset + u64::from(e.len);
    }
    out
}

pub fn decode_dir(buf: &[u8]) -> Option<Vec<DirEntry>> {
    let mut pos = 0;
    let n = usize::try_from(get_varint(buf, &mut pos)?).ok()?;
    if n > buf.len() {
        return None;
    }
    let blank = DirEntry {
        tile_id: 0,
        offset: 0,
        len: 0,
        run: 0,
    };
    let mut v = vec![blank; n];
    let mut last = 0u64;
    for e in &mut v {
        last = last.checked_add(get_varint(buf, &mut pos)?)?;
        e.tile_id = last;
    }
    for e in &mut v {
        e.run = u32::try_from(get_varint(buf, &mut pos)?).ok()?;
    }
    for e in &mut v {
        e.len = u32::try_from(get_varint(buf, &mut pos)?).ok()?;
    }
    let mut end = 0;
    for (i, e) in v.iter_mut().enumerate() {
        let o = get_varint(buf, &mut pos)?;
        e.offset = if o == 0 && i > 0 {
            end
        } else {
            o.checked_sub(1)?
        };
        end = e.offset.checked_add(u64::from(e.len))?;
    }
    Some(v)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub root_off: u64,
    pub root_len: u64,
    pub meta_off: u64,
    pub meta_len: u64,
    pub leaf_off: u64,
    pub leaf_len: u64,
    pub data_off: u64,
    pub data_len: u64,
    pub addressed: u64,
    pub entries: u64,
    pub contents: u64,
    // Contents in TileID order of first use, a repeat pointing back to its first place.
    pub clustered: bool,
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub bounds: [i32; 4],
    pub center_zoom: u8,
    pub center: [i32; 2],
    pub gzipped: bool,
}

impl Header {
    pub(crate) fn encode(&self) -> [u8; HEADER_LEN] {
        let mut b = [0u8; HEADER_LEN];
        b[..7].copy_from_slice(b"PMTiles");
        b[7] = 3;
        let words = [
            self.root_off,
            self.root_len,
            self.meta_off,
            self.meta_len,
            self.leaf_off,
            self.leaf_len,
            self.data_off,
            self.data_len,
            self.addressed,
            self.entries,
            self.contents,
        ];
        for (i, w) in words.iter().enumerate() {
            b[8 + i * 8..16 + i * 8].copy_from_slice(&w.to_le_bytes());
        }
        let internal = if self.gzipped { GZIP } else { NO_COMPRESSION };
        b[96..100].copy_from_slice(&[self.clustered.into(), internal, NO_COMPRESSION, OTHER]);
        b[100] = self.min_zoom;
        b[101] = self.max_zoom;
        for (i, v) in self.bounds.iter().enumerate() {
            b[102 + i * 4..106 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        b[118] = self.center_zoom;
        for (i, v) in self.center.iter().enumerate() {
            b[119 + i * 4..123 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        b
    }

    // A PMTiles v3 header with plain tiles of type other.
    pub fn decode(b: &[u8]) -> Result<Header, FormatError> {
        if b.len() < HEADER_LEN || &b[..7] != b"PMTiles" || b[7] != 3 || b[96] > 1 {
            return Err(FormatError::NotPmtiles);
        }
        if ![NO_COMPRESSION, GZIP].contains(&b[97]) {
            return Err(FormatError::Internal(b[97]));
        }
        if b[98] != NO_COMPRESSION {
            return Err(FormatError::TileCompression(b[98]));
        }
        if b[99] != OTHER {
            return Err(FormatError::TileType(b[99]));
        }
        let i32_at = |at: usize| le_u32(b, at) as i32;
        let head = Header {
            root_off: le_u64(b, 8),
            root_len: le_u64(b, 16),
            meta_off: le_u64(b, 24),
            meta_len: le_u64(b, 32),
            leaf_off: le_u64(b, 40),
            leaf_len: le_u64(b, 48),
            data_off: le_u64(b, 56),
            data_len: le_u64(b, 64),
            addressed: le_u64(b, 72),
            entries: le_u64(b, 80),
            contents: le_u64(b, 88),
            clustered: b[96] == 1,
            min_zoom: b[100],
            max_zoom: b[101],
            bounds: [i32_at(102), i32_at(106), i32_at(110), i32_at(114)],
            center_zoom: b[118],
            center: [i32_at(119), i32_at(123)],
            gzipped: b[97] == GZIP,
        };
        Ok(head)
    }
}

pub(crate) fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut z = GzEncoder::new(Vec::new(), Compression::default());
    z.write_all(bytes).expect("writing to memory");
    z.finish().expect("writing to memory")
}

// A directory or the metadata as stored, unpacked; None when corrupt or past Deflate's ratio.
pub fn unpack(gzipped: bool, bytes: &[u8]) -> Option<Cow<'_, [u8]>> {
    if !gzipped {
        return Some(Cow::Borrowed(bytes));
    }
    let most = DEFLATE_RATIO * bytes.len() as u64;
    let mut out = Vec::new();
    GzDecoder::new(bytes)
        .take(most + 1)
        .read_to_end(&mut out)
        .ok()?;
    (out.len() as u64 <= most).then_some(Cow::Owned(out))
}

// The tile entry whose run holds `tile_id`, or the leaf pointer (`run == 0`) to look in next.
pub fn find(entries: &[DirEntry], tile_id: u64) -> Option<DirEntry> {
    let i = entries.partition_point(|e| e.tile_id <= tile_id);
    let e = *entries.get(i.checked_sub(1)?)?;
    (e.run == 0 || tile_id - e.tile_id < u64::from(e.run)).then_some(e)
}

// PMTiles v3 TileID.
pub fn tile_id(z: u8, x: u32, y: u32) -> u64 {
    let n = 1u64 << z;
    let (mut x, mut y) = (u64::from(x), u64::from(y));
    let mut d = 0;
    let mut s = n >> 1;
    while s > 0 {
        let rx = u64::from(x & s != 0);
        let ry = u64::from(y & s != 0);
        d += s * s * ((3 * rx) ^ ry);
        if ry == 0 {
            if rx == 1 {
                x = n - 1 - x;
                y = n - 1 - y;
            }
            (x, y) = (y, x);
        }
        s >>= 1;
    }
    ((1u64 << (2 * z)) - 1) / 3 + d
}
