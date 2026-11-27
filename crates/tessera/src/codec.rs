use std::io::{Read, Write};

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;

use crate::{Error, Manifest, ShapeLayer, Tile, VERSION, check_tile};

pub const MARK: [u8; 4] = *b"TSRA";
pub const HEADER_LEN: usize = 20;
// Per layer: manifest index u16, corner count u32, triangle count u32.
const LAYER_HEAD_LEN: usize = 10;

// Checks the tile, then writes header and Deflate body into `out`, replacing what it held.
pub fn encode(manifest: &Manifest, tile: &Tile, out: &mut Vec<u8>) -> Result<(), Error> {
    check_tile(manifest, tile)?;
    let layer_count = u16::try_from(tile.layers.len()).map_err(|_| Error::TooLarge)?;
    let mut body = Vec::new();
    body.extend_from_slice(&layer_count.to_le_bytes());
    for layer in &tile.layers {
        write_layer(&mut body, layer)?;
    }
    let unpacked = u32::try_from(body.len()).map_err(|_| Error::TooLarge)?;
    out.clear();
    out.extend_from_slice(&MARK);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&manifest.stamp.to_le_bytes());
    out.extend_from_slice(&unpacked.to_le_bytes());
    let mut deflate = DeflateEncoder::new(&mut *out, Compression::best());
    deflate.write_all(&body)?;
    deflate.finish()?;
    Ok(())
}

fn write_layer(body: &mut Vec<u8>, layer: &ShapeLayer) -> Result<(), Error> {
    let corners = u32::try_from(layer.corners.len()).map_err(|_| Error::TooLarge)?;
    let triangles = u32::try_from(layer.indices.len() / 3).map_err(|_| Error::TooLarge)?;
    body.extend_from_slice(&layer.layer.to_le_bytes());
    body.extend_from_slice(&corners.to_le_bytes());
    body.extend_from_slice(&triangles.to_le_bytes());
    let mut prev = [0u16; 2];
    for &corner in &layer.corners {
        body.extend_from_slice(&corner[0].wrapping_sub(prev[0]).to_le_bytes());
        body.extend_from_slice(&corner[1].wrapping_sub(prev[1]).to_le_bytes());
        prev = corner;
    }
    let mut prev = 0u32;
    for &class in &layer.classes {
        body.extend_from_slice(&class.wrapping_sub(prev).to_le_bytes());
        prev = class;
    }
    let mut prev = 0u32;
    for &index in &layer.indices {
        body.extend_from_slice(&index.wrapping_sub(prev).to_le_bytes());
        prev = index;
    }
    Ok(())
}

// Holds the inflate buffer between tiles.
#[derive(Default)]
pub struct Decoder {
    body: Vec<u8>,
}

impl Decoder {
    // Every check of a tile: header, stamp, size, structure and content. `tile` is unspecified after an error.
    pub fn decode(
        &mut self,
        bytes: &[u8],
        manifest: &Manifest,
        tile: &mut Tile,
    ) -> Result<(), Error> {
        let (head, packed) = bytes.split_at_checked(HEADER_LEN).ok_or(Error::Truncated)?;
        if head[0..4] != MARK {
            return Err(Error::Mark);
        }
        let version = u32_at(head, 4);
        if version != VERSION {
            return Err(Error::Version {
                found: version,
                expected: VERSION,
            });
        }
        let stamp = u64::from_le_bytes(head[8..16].try_into().expect("8 bytes"));
        if stamp != manifest.stamp {
            return Err(Error::Stamp {
                found: stamp,
                expected: manifest.stamp,
            });
        }
        let unpacked = u32_at(head, 16);
        self.body.clear();
        let read = DeflateDecoder::new(packed)
            .take(u64::from(unpacked) + 1)
            .read_to_end(&mut self.body)?;
        if read as u64 != u64::from(unpacked) {
            return Err(Error::UnpackedSize {
                found: read as u64,
                expected: unpacked,
            });
        }
        let mut cursor = Cursor(&self.body);
        let layer_count = usize::from(cursor.u16()?);
        if layer_count * LAYER_HEAD_LEN > cursor.0.len() {
            return Err(Error::Truncated);
        }
        tile.layers.resize_with(layer_count, ShapeLayer::default);
        for layer in &mut tile.layers {
            read_layer(&mut cursor, layer)?;
        }
        if !cursor.0.is_empty() {
            return Err(Error::Trailing);
        }
        check_tile(manifest, tile)
    }
}

fn read_layer(cursor: &mut Cursor, layer: &mut ShapeLayer) -> Result<(), Error> {
    layer.layer = cursor.u16()?;
    let corners = cursor.u32()? as usize;
    let triangles = cursor.u32()? as usize;

    let mut prev = [0u16; 2];
    layer.corners.clear();
    layer
        .corners
        .extend(cursor.take(corners, 4)?.as_chunks::<4>().0.iter().map(|c| {
            prev = [
                prev[0].wrapping_add(u16::from_le_bytes([c[0], c[1]])),
                prev[1].wrapping_add(u16::from_le_bytes([c[2], c[3]])),
            ];
            prev
        }));

    let mut prev = 0u32;
    layer.classes.clear();
    layer
        .classes
        .extend(cursor.take(corners, 4)?.as_chunks::<4>().0.iter().map(|c| {
            prev = prev.wrapping_add(u32::from_le_bytes(*c));
            prev
        }));

    let mut prev = 0u32;
    layer.indices.clear();
    layer.indices.extend(
        cursor
            .take(triangles.checked_mul(3).ok_or(Error::Truncated)?, 4)?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| {
                prev = prev.wrapping_add(u32::from_le_bytes(*c));
                prev
            }),
    );
    Ok(())
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("4 bytes"))
}

struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    fn take(&mut self, count: usize, width: usize) -> Result<&'a [u8], Error> {
        let len = count.checked_mul(width).ok_or(Error::Truncated)?;
        let (head, rest) = self.0.split_at_checked(len).ok_or(Error::Truncated)?;
        self.0 = rest;
        Ok(head)
    }

    fn u16(&mut self) -> Result<u16, Error> {
        let b = self.take(1, 2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32, Error> {
        Ok(u32_at(self.take(1, 4)?, 0))
    }
}
