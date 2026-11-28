use std::io::{Read, Write};

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;

use crate::{Error, Manifest, ShapeLayer, Tile, VERSION, check_tile};

pub const MARK: [u8; 4] = *b"TSRA";
pub const HEADER_LEN: usize = 20;
// Per layer: manifest index u16, corner count u32, triangle count u32.
const LAYER_HEAD_LEN: usize = 10;
const DEFLATE_RATIO: u64 = 1032;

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
        if u64::from(unpacked) > DEFLATE_RATIO * packed.len() as u64 {
            return Err(Error::Oversize {
                unpacked,
                packed: packed.len(),
            });
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GRID, Kind, LayerInfo};

    fn manifest() -> Manifest {
        let layer = |name: &str, classes: &[&str]| LayerInfo {
            name: name.to_owned(),
            kind: Kind::Shapes,
            min_zoom: 0,
            max_zoom: 15,
            classes: classes.iter().map(|c| (*c).to_owned()).collect(),
        };
        Manifest::new(
            0x0102_0304_0506_0708,
            vec![
                layer("earth", &["land"]),
                layer("water", &["ocean", "lake"]),
            ],
        )
    }

    fn square(layer: u16, class: u32) -> ShapeLayer {
        ShapeLayer {
            layer,
            corners: vec![[0, 0], [GRID, 0], [GRID, GRID], [0, GRID]],
            classes: vec![class; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
        }
    }

    fn raw(mark: &[u8; 4], version: u32, stamp: u64, unpacked: u32, body: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(mark);
        out.extend_from_slice(&version.to_le_bytes());
        out.extend_from_slice(&stamp.to_le_bytes());
        out.extend_from_slice(&unpacked.to_le_bytes());
        let mut deflate = DeflateEncoder::new(&mut out, Compression::best());
        deflate.write_all(body).expect("memory");
        deflate.finish().expect("memory");
        out
    }

    fn body(layers: &[ShapeLayer]) -> Vec<u8> {
        let mut body = (layers.len() as u16).to_le_bytes().to_vec();
        for l in layers {
            write_layer(&mut body, l).expect("small");
        }
        body
    }

    fn tile(m: &Manifest, layers: &[ShapeLayer]) -> Vec<u8> {
        let b = body(layers);
        raw(&MARK, VERSION, m.stamp, b.len() as u32, &b)
    }

    // The byte layout is the contract between Kiln and Mosaic.
    #[test]
    fn tessera_tile_golden_bytes_and_round_trip() {
        let m = manifest();
        let t = Tile {
            layers: vec![
                square(0, 0),
                ShapeLayer {
                    layer: 1,
                    corners: vec![[10, 20], [30, 20], [10, 40]],
                    classes: vec![1, 0, 1],
                    indices: vec![0, 1, 2],
                },
            ],
        };
        let mut bytes = Vec::new();
        encode(&m, &t, &mut bytes).unwrap();
        let golden_body: Vec<u8> = [
            &[2, 0][..],
            &[0, 0, 4, 0, 0, 0, 2, 0, 0, 0],
            &[0, 0, 0, 0, 0, 32, 0, 0, 0, 0, 0, 32, 0, 224, 0, 0],
            &[0; 16],
            &[
                0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 254, 255, 255, 255, 2, 0, 0, 0, 1, 0, 0, 0,
            ],
            &[1, 0, 3, 0, 0, 0, 1, 0, 0, 0],
            &[10, 0, 20, 0, 20, 0, 0, 0, 236, 255, 20, 0],
            &[1, 0, 0, 0, 255, 255, 255, 255, 1, 0, 0, 0],
            &[0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0],
        ]
        .concat();
        let header: Vec<u8> = [
            &b"TSRA"[..],
            &1u32.to_le_bytes(),
            &[8, 7, 6, 5, 4, 3, 2, 1],
            &(golden_body.len() as u32).to_le_bytes(),
        ]
        .concat();
        assert_eq!(bytes[..HEADER_LEN], header[..]);
        let mut unpacked = Vec::new();
        DeflateDecoder::new(&bytes[HEADER_LEN..])
            .read_to_end(&mut unpacked)
            .unwrap();
        assert_eq!(unpacked, golden_body);
        let mut back = Tile::default();
        Decoder::default().decode(&bytes, &m, &mut back).unwrap();
        assert_eq!(back, t);
    }

    // A bad tile is skipped and reported, never a crash.
    #[test]
    fn decoder_refuses_every_malformed_tile_without_panicking() {
        let m = manifest();
        let good = tile(&m, &[square(0, 0)]);
        let mut d = Decoder::default();
        let mut out = Tile::default();
        let mut refuse = |bytes: &[u8], what: &str| {
            assert!(d.decode(bytes, &m, &mut out).is_err(), "{what}");
        };
        for n in 0..good.len() {
            refuse(&good[..n], "truncated");
        }
        let mut bad = good.clone();
        bad[0] = b'X';
        refuse(&bad, "mark");
        let b = body(&[square(0, 0)]);
        let n = b.len() as u32;
        refuse(&raw(&MARK, VERSION + 1, m.stamp, n, &b), "version");
        refuse(&raw(&MARK, VERSION, m.stamp ^ 1, n, &b), "stamp");
        refuse(&raw(&MARK, VERSION, m.stamp, n - 1, &b), "size short");
        refuse(&raw(&MARK, VERSION, m.stamp, n + 1, &b), "size long");
        refuse(&raw(&MARK, VERSION, m.stamp, u32::MAX, &b), "oversize");
        let mut huge = b.clone();
        huge[0..2].copy_from_slice(&u16::MAX.to_le_bytes());
        refuse(&raw(&MARK, VERSION, m.stamp, n, &huge), "huge layer count");
        let mut huge = b.clone();
        huge[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        refuse(&raw(&MARK, VERSION, m.stamp, n, &huge), "huge corner count");
        let mut huge = b.clone();
        huge[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        refuse(
            &raw(&MARK, VERSION, m.stamp, n, &huge),
            "huge triangle count",
        );
        let mut trailing = b.clone();
        trailing.push(0);
        refuse(
            &raw(&MARK, VERSION, m.stamp, n + 1, &trailing),
            "trailing bytes",
        );
        let layers = |l: ShapeLayer| tile(&m, &[l]);
        refuse(
            &tile(&m, &[square(1, 0), square(0, 0)]),
            "layers out of order",
        );
        refuse(&tile(&m, &[square(0, 0), square(0, 0)]), "a layer twice");
        refuse(&layers(square(2, 0)), "layer outside the manifest");
        let mut l = square(0, 0);
        l.indices[5] = 4;
        refuse(&layers(l), "index out of range");
        let mut l = square(0, 0);
        l.indices[5] = u32::MAX;
        refuse(&layers(l), "index wrapping past the corners");
        let mut l = square(0, 0);
        l.corners[2] = [GRID + 1, GRID];
        refuse(&layers(l), "position off the grid");
        let mut l = square(0, 0);
        l.classes[1] = 1;
        refuse(&layers(l), "class outside the list");
        let mut l = square(0, 0);
        l.classes.pop();
        refuse(&layers(l), "counts disagree");
        let mut l = square(0, 0);
        l.indices[2] = 0;
        refuse(&layers(l), "flat triangle");
        let mut l = square(0, 0);
        l.indices.swap(1, 2);
        refuse(&layers(l), "wrongly wound triangle");
        assert!(d.decode(&good, &m, &mut out).is_ok());
    }
}
