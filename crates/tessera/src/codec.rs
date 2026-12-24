use std::io::{Read, Write};

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;

use crate::{
    Candidate, Error, Kind, LabelLayer, Layer, LineLayer, LinePoint, Manifest, ModelLayer,
    ModelRow, ReliefLayer, ShapeLayer, Texts, Tile, VERSION, VolumeCorner, VolumeLayer, check_tile,
    relief_side,
};

pub const MARK: [u8; 4] = *b"TSRA";
pub const HEADER_LEN: usize = 20;
const LAYER_HEAD_LEN: usize = 6;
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
    let mut deflate = DeflateEncoder::new(&mut *out, Compression::default());
    deflate.write_all(&body)?;
    deflate.finish()?;
    Ok(())
}

fn write_layer(body: &mut Vec<u8>, layer: &Layer) -> Result<(), Error> {
    match layer {
        Layer::Relief(l) => {
            write_relief(body, l);
            Ok(())
        }
        Layer::Shapes(l) => write_shapes(body, l),
        Layer::Lines(l) => write_lines(body, l),
        Layer::Labels(l) => write_labels(body, l),
        Layer::Volumes(l) => write_volumes(body, l),
        Layer::Models(l) => write_models(body, l),
    }
}

fn write_relief(body: &mut Vec<u8>, layer: &ReliefLayer) {
    body.extend_from_slice(&layer.layer.to_le_bytes());
    let h = &layer.heights;
    let side = h.len().isqrt().max(1);
    let zigzag: Vec<u16> = (0..h.len())
        .map(|k| {
            let (row, col) = (k / side, k % side);
            let left = if col > 0 { h[k - 1] } else { 0 };
            let up = if row > 0 { h[k - side] } else { 0 };
            let upleft = if row > 0 && col > 0 {
                h[k - side - 1]
            } else {
                0
            };
            let r = h[k].wrapping_sub(left.wrapping_add(up).wrapping_sub(upleft));
            ((r << 1) ^ (r >> 15)) as u16
        })
        .collect();
    body.extend(zigzag.iter().map(|z| *z as u8));
    body.extend(zigzag.iter().map(|z| (*z >> 8) as u8));
}

fn write_volumes(body: &mut Vec<u8>, layer: &VolumeLayer) -> Result<(), Error> {
    let corners = u32::try_from(layer.corners.len()).map_err(|_| Error::TooLarge)?;
    let triangles = u32::try_from(layer.indices.len() / 3).map_err(|_| Error::TooLarge)?;
    body.extend_from_slice(&layer.layer.to_le_bytes());
    body.extend_from_slice(&corners.to_le_bytes());
    body.extend_from_slice(&triangles.to_le_bytes());
    let c = &layer.corners;
    put::<2>(body, c.iter().map(|c| c.at[0].into()));
    put::<2>(body, c.iter().map(|c| c.at[1].into()));
    put::<2>(body, c.iter().map(|c| c.base.into()));
    put::<2>(body, c.iter().map(|c| c.top.into()));
    put::<2>(body, c.iter().map(|c| c.class.into()));
    put::<2>(body, c.iter().map(|c| c.wall.into()));
    put::<4>(body, layer.indices.iter().map(|&i| i.into()));
    Ok(())
}

fn write_models(body: &mut Vec<u8>, layer: &ModelLayer) -> Result<(), Error> {
    let rows = u32::try_from(layer.rows.len()).map_err(|_| Error::TooLarge)?;
    body.extend_from_slice(&layer.layer.to_le_bytes());
    body.extend_from_slice(&rows.to_le_bytes());
    let r = &layer.rows;
    put::<2>(body, r.iter().map(|r| r.at[0].into()));
    put::<2>(body, r.iter().map(|r| r.at[1].into()));
    put::<2>(body, r.iter().map(|r| r.turn.into()));
    put::<2>(body, r.iter().map(|r| r.size.into()));
    put::<4>(body, r.iter().map(|r| r.model.into()));
    Ok(())
}

fn write_labels(body: &mut Vec<u8>, layer: &LabelLayer) -> Result<(), Error> {
    let candidates = u32::try_from(layer.candidates.len()).map_err(|_| Error::TooLarge)?;
    let path = u32::try_from(layer.path.len()).map_err(|_| Error::TooLarge)?;
    body.extend_from_slice(&layer.layer.to_le_bytes());
    body.extend_from_slice(&candidates.to_le_bytes());
    body.extend_from_slice(&path.to_le_bytes());
    let c = &layer.candidates;
    put::<8>(body, c.iter().map(|c| c.id));
    put::<4>(body, c.iter().map(|c| c.rank.into()));
    put::<2>(body, c.iter().map(|c| c.at[0] as u64));
    put::<2>(body, c.iter().map(|c| c.at[1] as u64));
    put::<2>(body, c.iter().map(|c| c.path.into()));
    put::<1>(body, c.iter().map(|c| c.class.into()));
    put::<1>(body, c.iter().map(|c| c.local.into()));
    put::<2>(body, layer.path.iter().map(|p| p[0] as u64));
    put::<2>(body, layer.path.iter().map(|p| p[1] as u64));
    for texts in &layer.texts {
        let count = u16::try_from(texts.at.len()).map_err(|_| Error::TooLarge)?;
        body.extend_from_slice(&count.to_le_bytes());
        put::<2>(body, texts.at.iter().map(|&at| at.into()));
        put::<4>(body, texts.ends.iter().map(|&end| end.into()));
        body.extend_from_slice(&texts.bytes);
    }
    Ok(())
}

fn write_lines(body: &mut Vec<u8>, layer: &LineLayer) -> Result<(), Error> {
    let points = u32::try_from(layer.points.len()).map_err(|_| Error::TooLarge)?;
    body.extend_from_slice(&layer.layer.to_le_bytes());
    body.extend_from_slice(&points.to_le_bytes());
    let p = &layer.points;
    put::<2>(body, p.iter().map(|p| p.at[0].into()));
    put::<2>(body, p.iter().map(|p| p.at[1].into()));
    put::<4>(body, p.iter().map(|p| p.along.into()));
    put::<1>(body, p.iter().map(|p| p.class.into()));
    put::<1>(body, p.iter().map(|p| p.end.into()));
    put::<2>(body, p.iter().map(|p| p.level as u64));
    Ok(())
}

fn write_shapes(body: &mut Vec<u8>, layer: &ShapeLayer) -> Result<(), Error> {
    let corners = u32::try_from(layer.corners.len()).map_err(|_| Error::TooLarge)?;
    let triangles = u32::try_from(layer.indices.len() / 3).map_err(|_| Error::TooLarge)?;
    body.extend_from_slice(&layer.layer.to_le_bytes());
    body.extend_from_slice(&corners.to_le_bytes());
    body.extend_from_slice(&triangles.to_le_bytes());
    put::<2>(body, layer.corners.iter().map(|c| c[0].into()));
    put::<2>(body, layer.corners.iter().map(|c| c[1].into()));
    put::<4>(body, layer.classes.iter().map(|&c| c.into()));
    put::<4>(body, layer.indices.iter().map(|&i| i.into()));
    Ok(())
}

// One field of `W` bytes: each value's zigzagged difference from the one before, all lowest bytes first.
fn put<const W: usize>(body: &mut Vec<u8>, values: impl Iterator<Item = u64>) {
    let spare = 64 - 8 * W;
    let mut prev = 0u64;
    let zigzag: Vec<u64> = values
        .map(|v| {
            let d = (v.wrapping_sub(prev) << spare) as i64 >> spare;
            prev = v;
            (d << 1 ^ d >> 63) as u64
        })
        .collect();
    for k in 0..W {
        body.extend(zigzag.iter().map(|z| (z >> (8 * k)) as u8));
    }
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
        tile.layers.truncate(layer_count);
        for i in 0..layer_count {
            let index = cursor.u16()?;
            let info = manifest
                .layers
                .get(usize::from(index))
                .ok_or(Error::LayerIndex { index })?;
            let kind = info.kind;
            if i == tile.layers.len() {
                tile.layers.push(empty(kind));
            } else if tile.layers[i].kind() != kind {
                tile.layers[i] = empty(kind);
            }
            match &mut tile.layers[i] {
                Layer::Shapes(l) => read_shapes(&mut cursor, index, l)?,
                Layer::Lines(l) => read_lines(&mut cursor, index, l)?,
                Layer::Labels(l) => read_labels(&mut cursor, index, manifest.languages.len(), l)?,
                Layer::Volumes(l) => read_volumes(&mut cursor, index, l)?,
                Layer::Models(l) => read_models(&mut cursor, index, l)?,
                Layer::Relief(l) => read_relief(&mut cursor, index, info.relief_cells()?, l)?,
            }
        }
        if !cursor.0.is_empty() {
            return Err(Error::Trailing);
        }
        check_tile(manifest, tile)
    }
}

fn empty(kind: Kind) -> Layer {
    match kind {
        Kind::Shapes => Layer::Shapes(ShapeLayer::default()),
        Kind::Lines => Layer::Lines(LineLayer::default()),
        Kind::Labels => Layer::Labels(LabelLayer::default()),
        Kind::Volumes => Layer::Volumes(VolumeLayer::default()),
        Kind::Models => Layer::Models(ModelLayer::default()),
        Kind::Relief => Layer::Relief(ReliefLayer::default()),
    }
}

fn read_relief(
    cursor: &mut Cursor,
    index: u16,
    cells: u16,
    layer: &mut ReliefLayer,
) -> Result<(), Error> {
    layer.layer = index;
    let side = relief_side(cells);
    let count = side * side;
    let (low, high) = cursor.take(count, 2)?.split_at(count);
    layer.heights.clear();
    layer.heights.reserve(count);
    for k in 0..count {
        let (row, col) = (k / side, k % side);
        let left = if col > 0 { layer.heights[k - 1] } else { 0 };
        let up = if row > 0 { layer.heights[k - side] } else { 0 };
        let upleft = if row > 0 && col > 0 {
            layer.heights[k - side - 1]
        } else {
            0
        };
        let z = u16::from_le_bytes([low[k], high[k]]);
        let r = ((z >> 1) ^ (z & 1).wrapping_neg()) as i16;
        layer
            .heights
            .push(r.wrapping_add(left.wrapping_add(up).wrapping_sub(upleft)));
    }
    Ok(())
}

fn read_volumes(cursor: &mut Cursor, index: u16, layer: &mut VolumeLayer) -> Result<(), Error> {
    layer.layer = index;
    let corners = cursor.u32()? as usize;
    let triangles = cursor.u32()? as usize;
    let mut x = cursor.field::<2>(corners)?;
    let mut y = cursor.field::<2>(corners)?;
    let mut base = cursor.field::<2>(corners)?;
    let mut top = cursor.field::<2>(corners)?;
    let mut class = cursor.field::<2>(corners)?;
    let mut wall = cursor.field::<2>(corners)?;
    layer.corners.clear();
    layer.corners.extend((0..corners).map(|_| VolumeCorner {
        at: [x.next() as u16, y.next() as u16],
        base: base.next() as u16,
        top: top.next() as u16,
        class: class.next() as u16,
        wall: wall.next() as u16,
    }));
    read_indices(cursor, triangles, &mut layer.indices)
}

fn read_models(cursor: &mut Cursor, index: u16, layer: &mut ModelLayer) -> Result<(), Error> {
    layer.layer = index;
    let rows = cursor.u32()? as usize;
    let mut x = cursor.field::<2>(rows)?;
    let mut y = cursor.field::<2>(rows)?;
    let mut turn = cursor.field::<2>(rows)?;
    let mut size = cursor.field::<2>(rows)?;
    let mut model = cursor.field::<4>(rows)?;
    layer.rows.clear();
    layer.rows.extend((0..rows).map(|_| ModelRow {
        at: [x.next() as u16, y.next() as u16],
        turn: turn.next() as u16,
        size: size.next() as u16,
        model: model.next() as u32,
    }));
    Ok(())
}

fn read_labels(
    cursor: &mut Cursor,
    index: u16,
    languages: usize,
    layer: &mut LabelLayer,
) -> Result<(), Error> {
    layer.layer = index;
    let candidates = cursor.u32()? as usize;
    let points = cursor.u32()? as usize;
    let mut id = cursor.field::<8>(candidates)?;
    let mut rank = cursor.field::<4>(candidates)?;
    let mut x = cursor.field::<2>(candidates)?;
    let mut y = cursor.field::<2>(candidates)?;
    let mut path = cursor.field::<2>(candidates)?;
    let mut class = cursor.field::<1>(candidates)?;
    let mut local = cursor.field::<1>(candidates)?;
    layer.candidates.clear();
    layer.candidates.extend((0..candidates).map(|_| Candidate {
        id: id.next(),
        rank: rank.next() as u32,
        at: [x.next() as i16, y.next() as i16],
        path: path.next() as u16,
        class: class.next() as u8,
        local: local.next() as u8,
    }));
    let mut x = cursor.field::<2>(points)?;
    let mut y = cursor.field::<2>(points)?;
    layer.path.clear();
    layer
        .path
        .extend((0..points).map(|_| [x.next() as i16, y.next() as i16]));
    layer.texts.resize_with(languages + 2, Texts::default);
    for texts in &mut layer.texts {
        let count = usize::from(cursor.u16()?);
        let mut at = cursor.field::<2>(count)?;
        let mut end = cursor.field::<4>(count)?;
        texts.at.clear();
        texts.at.extend((0..count).map(|_| at.next() as u16));
        texts.ends.clear();
        texts.ends.extend((0..count).map(|_| end.next() as u32));
        let len = texts.ends.last().map_or(0, |&end| end as usize);
        texts.bytes.clear();
        texts.bytes.extend_from_slice(cursor.take(len, 1)?);
    }
    Ok(())
}

fn read_lines(cursor: &mut Cursor, index: u16, layer: &mut LineLayer) -> Result<(), Error> {
    layer.layer = index;
    let points = cursor.u32()? as usize;
    let mut x = cursor.field::<2>(points)?;
    let mut y = cursor.field::<2>(points)?;
    let mut along = cursor.field::<4>(points)?;
    let mut class = cursor.field::<1>(points)?;
    let mut end = cursor.field::<1>(points)?;
    let mut level = cursor.field::<2>(points)?;
    layer.points.clear();
    layer.points.extend((0..points).map(|_| LinePoint {
        at: [x.next() as u16, y.next() as u16],
        along: along.next() as u32,
        class: class.next() as u8,
        end: end.next() as u8,
        level: level.next() as i16,
    }));
    Ok(())
}

fn read_shapes(cursor: &mut Cursor, index: u16, layer: &mut ShapeLayer) -> Result<(), Error> {
    layer.layer = index;
    let corners = cursor.u32()? as usize;
    let triangles = cursor.u32()? as usize;
    let mut x = cursor.field::<2>(corners)?;
    let mut y = cursor.field::<2>(corners)?;
    let mut class = cursor.field::<4>(corners)?;
    layer.corners.clear();
    layer
        .corners
        .extend((0..corners).map(|_| [x.next() as u16, y.next() as u16]));
    layer.classes.clear();
    layer
        .classes
        .extend((0..corners).map(|_| class.next() as u32));
    read_indices(cursor, triangles, &mut layer.indices)
}

fn read_indices(
    cursor: &mut Cursor,
    triangles: usize,
    indices: &mut Vec<u32>,
) -> Result<(), Error> {
    let count = triangles.checked_mul(3).ok_or(Error::Truncated)?;
    let mut index = cursor.field::<4>(count)?;
    indices.clear();
    indices.extend((0..count).map(|_| index.next() as u32));
    Ok(())
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("4 bytes"))
}

// Reads back what `put` wrote, one value per `next`; only its low `W` bytes are the value.
struct Field<'a, const W: usize> {
    planes: [&'a [u8]; W],
    at: usize,
    value: u64,
}

impl<const W: usize> Field<'_, W> {
    #[inline]
    fn next(&mut self) -> u64 {
        let byte = |k: usize| u64::from(self.planes[k][self.at]) << (8 * k);
        let zigzag = (0..W).fold(0, |z, k| z | byte(k));
        self.at += 1;
        self.value = self
            .value
            .wrapping_add(zigzag >> 1 ^ (zigzag & 1).wrapping_neg());
        self.value
    }
}

struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    fn take(&mut self, count: usize, width: usize) -> Result<&'a [u8], Error> {
        let len = count.checked_mul(width).ok_or(Error::Truncated)?;
        let (head, rest) = self.0.split_at_checked(len).ok_or(Error::Truncated)?;
        self.0 = rest;
        Ok(head)
    }

    fn field<const W: usize>(&mut self, count: usize) -> Result<Field<'a, W>, Error> {
        let bytes = self.take(count, W)?;
        Ok(Field {
            planes: std::array::from_fn(|k| &bytes[k * count..][..count]),
            at: 0,
            value: 0,
        })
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
    use crate::{END_CUT, END_FIRST, END_LAST, GRID, LayerInfo, ModelFault, NO_LANGUAGE};

    fn manifest() -> Manifest {
        let layer = |name: &str, kind: Kind, classes: &[&str]| LayerInfo {
            name: name.to_owned(),
            kind,
            min_zoom: 0,
            max_zoom: 15,
            classes: classes.iter().map(|c| (*c).to_owned()).collect(),
            disputed: Default::default(),
            spacing_px: None,
            cells: None,
        };
        let mut m = Manifest::new(
            0x0102_0304_0506_0708,
            vec![
                layer("earth", Kind::Shapes, &["land"]),
                layer("water", Kind::Shapes, &["ocean", "lake"]),
                layer("transport", Kind::Lines, &["road", "rail"]),
                layer("names", Kind::Labels, &["city", "street"]),
                layer("buildings", Kind::Volumes, &["building"]),
                layer("trees", Kind::Models, &["tree.glb", "pine.glb"]),
            ],
        );
        m.languages = vec!["en".to_owned(), "fr".to_owned()];
        m
    }

    fn square(layer: u16, class: u32) -> Layer {
        Layer::Shapes(ShapeLayer {
            layer,
            corners: vec![[0, 0], [GRID, 0], [GRID, GRID], [0, GRID]],
            classes: vec![class; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
        })
    }

    fn point(at: [u16; 2], along: u32, class: u8, end: u8, level: i16) -> LinePoint {
        LinePoint {
            at,
            along,
            class,
            end,
            level,
        }
    }

    fn lines() -> LineLayer {
        LineLayer {
            layer: 2,
            points: vec![
                point([0, 100], 0, 1, END_FIRST | END_CUT, -1),
                point([50, 120], 30, 1, 0, -1),
                point([90, 90], 70, 1, END_LAST, -1),
                point([GRID, 10], 1000, 0, END_FIRST | END_CUT, 2),
                point([8000, 4], 1200, 0, END_LAST, 2),
            ],
        }
    }

    fn labels() -> LabelLayer {
        let texts = |at: &[u16], words: &[&str]| {
            let mut t = Texts::default();
            for (&a, w) in at.iter().zip(words) {
                t.at.push(a);
                t.bytes.extend_from_slice(w.as_bytes());
                t.ends.push(t.bytes.len() as u32);
            }
            t
        };
        LabelLayer {
            layer: 3,
            candidates: vec![
                Candidate {
                    id: 7,
                    rank: 1,
                    at: [100, 200],
                    path: 0,
                    class: 0,
                    local: 0,
                },
                Candidate {
                    id: 5,
                    rank: 2,
                    at: [300, 400],
                    path: 3,
                    class: 1,
                    local: NO_LANGUAGE,
                },
            ],
            path: vec![[290, 380], [300, 400], [320, 410]],
            texts: vec![
                texts(&[0, 1], &["Roma", "Via"]),
                texts(&[0], &["Rome"]),
                texts(&[0, 1], &["", "Rue"]),
                texts(&[1], &["A1"]),
            ],
        }
    }

    fn volumes() -> VolumeLayer {
        let corner = |at: [u16; 2], wall: u16| VolumeCorner {
            at,
            base: 2,
            top: 30,
            class: 0,
            wall,
        };
        VolumeLayer {
            layer: 4,
            corners: vec![
                corner([100, 200], 1),
                corner([300, 200], 1),
                corner([300, 400], 1),
                corner([100, 200], 0),
            ],
            indices: vec![0, 1, 2],
        }
    }

    fn models() -> ModelLayer {
        ModelLayer {
            layer: 5,
            rows: vec![
                ModelRow {
                    at: [500, 600],
                    turn: 16_384,
                    model: 0,
                    size: 64,
                },
                ModelRow {
                    at: [400, 700],
                    turn: 49_152,
                    model: 1,
                    size: 32,
                },
            ],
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

    fn body(layers: &[Layer]) -> Vec<u8> {
        let mut body = (layers.len() as u16).to_le_bytes().to_vec();
        for l in layers {
            write_layer(&mut body, l).expect("small");
        }
        body
    }

    fn tile(m: &Manifest, layers: &[Layer]) -> Vec<u8> {
        let b = body(layers);
        raw(&MARK, VERSION, m.stamp, b.len() as u32, &b)
    }

    #[test]
    fn tessera_tile_golden_bytes_and_round_trip() {
        let m = manifest();
        let t = Tile {
            layers: vec![
                square(0, 0),
                Layer::Lines(lines()),
                Layer::Labels(labels()),
                Layer::Volumes(volumes()),
                Layer::Models(models()),
            ],
        };
        let mut bytes = Vec::new();
        encode(&m, &t, &mut bytes).unwrap();
        let golden_body: Vec<u8> = [
            &[5, 0][..],
            &[0, 0, 4, 0, 0, 0, 2, 0, 0, 0],
            &[0, 0, 0, 255, 0, 64, 0, 63],
            &[0, 0, 0, 0, 0, 0, 64, 0],
            &[0; 16],
            &[
                0, 2, 2, 3, 4, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            &[2, 0, 5, 0, 0, 0],
            &[0, 100, 80, 76, 127, 0, 0, 0, 63, 1],
            &[200, 40, 59, 159, 11, 0, 0, 0, 0, 0],
            &[
                0, 60, 80, 68, 144, 0, 0, 0, 7, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            &[2, 0, 0, 1, 0],
            &[10, 9, 4, 6, 5],
            &[1, 0, 0, 6, 0, 0, 0, 0, 0, 0],
            &[3, 0, 2, 0, 0, 0, 3, 0, 0, 0],
            &[14, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            &[2, 2, 0, 0, 0, 0, 0, 0],
            &[200, 144, 0, 1],
            &[144, 144, 1, 1],
            &[0, 6, 0, 0],
            &[0, 2],
            &[0, 1],
            &[68, 20, 40, 2, 0, 0],
            &[248, 40, 20, 2, 0, 0],
            &[2, 0],
            &[0, 2, 0, 0],
            &[8, 6, 0, 0, 0, 0, 0, 0],
            b"RomaVia",
            &[1, 0],
            &[0, 0],
            &[8, 0, 0, 0],
            b"Rome",
            &[2, 0],
            &[0, 2, 0, 0],
            &[0, 6, 0, 0, 0, 0, 0, 0],
            b"Rue",
            &[1, 0],
            &[2, 0],
            &[4, 0, 0, 0],
            b"A1",
            &[4, 0, 4, 0, 0, 0, 1, 0, 0, 0],
            &[200, 144, 0, 143, 0, 1, 0, 1],
            &[144, 0, 144, 143, 1, 0, 1, 1],
            &[4, 0, 0, 0, 0, 0, 0, 0],
            &[60, 0, 0, 0, 0, 0, 0, 0],
            &[0, 0, 0, 0, 0, 0, 0, 0],
            &[2, 0, 0, 1, 0, 0, 0, 0],
            &[0, 2, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            &[5, 0, 2, 0, 0, 0],
            &[232, 199, 3, 0],
            &[176, 200, 4, 0],
            &[0, 255, 128, 255],
            &[128, 63, 0, 0],
            &[0, 2, 0, 0, 0, 0, 0, 0],
        ]
        .concat();
        let header: Vec<u8> = [
            &b"TSRA"[..],
            &9u32.to_le_bytes(),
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
        let Layer::Lines(l) = &back.layers[1] else {
            panic!("a line layer");
        };
        let gpu: &[u8] = bytemuck::cast_slice(&l.points);
        assert_eq!(gpu[36..48], [0, 32, 10, 0, 232, 3, 0, 0, 0, 5, 2, 0]);
        let Layer::Volumes(v) = &back.layers[3] else {
            panic!("a volume layer");
        };
        let gpu: &[u8] = bytemuck::cast_slice(&v.corners);
        assert_eq!(gpu[12..24], [44, 1, 200, 0, 2, 0, 30, 0, 0, 0, 1, 0]);
        let Layer::Models(r) = &back.layers[4] else {
            panic!("a model layer");
        };
        let gpu: &[u8] = bytemuck::cast_slice(&r.rows);
        assert_eq!(gpu[12..24], [144, 1, 188, 2, 0, 192, 32, 0, 1, 0, 0, 0]);
    }

    #[test]
    fn model_rows_golden_bytes_and_round_trip_past_one_byte_indices() {
        // Pins the 12-byte model row and its four-byte model index, which Mosaic reads as they are.
        let classes = (0..=70_000).map(|i| format!("m{i}")).collect();
        let m = Manifest::new(
            9,
            vec![LayerInfo {
                name: "models".to_owned(),
                kind: Kind::Models,
                min_zoom: 0,
                max_zoom: 15,
                classes,
                disputed: Default::default(),
                spacing_px: None,
                cells: None,
            }],
        );
        let row = |at: [u16; 2], turn: u16, size: u16, model: u32| ModelRow {
            at,
            turn,
            size,
            model,
        };
        let t = Tile {
            layers: vec![Layer::Models(ModelLayer {
                layer: 0,
                rows: vec![
                    row([10, 20], 0, 64, 0),
                    row([30, 40], 100, 1, 255),
                    row([5, 6], 65_535, 255, 256),
                    row([GRID - 1, GRID - 1], 7, 128, 70_000),
                ],
            })],
        };
        let mut bytes = Vec::new();
        encode(&m, &t, &mut bytes).unwrap();
        let golden_body: Vec<u8> = [
            &[1, 0][..],
            &[0, 0, 4, 0, 0, 0],
            &[20, 40, 49, 244, 0, 0, 0, 63],
            &[40, 40, 67, 242, 0, 0, 0, 63],
            &[0, 200, 201, 16, 0, 0, 0, 0],
            &[128, 125, 252, 253, 0, 0, 1, 0],
            &[0, 254, 2, 224, 0, 1, 0, 32, 0, 0, 0, 2, 0, 0, 0, 0],
        ]
        .concat();
        let mut unpacked = Vec::new();
        DeflateDecoder::new(&bytes[HEADER_LEN..])
            .read_to_end(&mut unpacked)
            .unwrap();
        assert_eq!(unpacked, golden_body);
        let mut back = Tile::default();
        Decoder::default().decode(&bytes, &m, &mut back).unwrap();
        assert_eq!(back, t);
        let Layer::Models(r) = &back.layers[0] else {
            panic!("a model layer");
        };
        let gpu: &[u8] = bytemuck::cast_slice(&r.rows);
        assert_eq!(gpu.len(), 4 * 12);
        assert_eq!(gpu[36..48], [255, 31, 255, 31, 7, 0, 128, 0, 112, 17, 1, 0]);
    }

    #[test]
    fn checker_refuses_model_rows_outside_the_format() {
        // Pins the shared checker, run by both encode and decode, to the model rows of plans/tessera.md.
        let m = manifest();
        let fault = |edit: fn(&mut Vec<ModelRow>)| {
            let mut l = models();
            edit(&mut l.rows);
            let t = Tile {
                layers: vec![Layer::Models(l)],
            };
            match check_tile(&m, &t) {
                Err(Error::Model { row, fault, .. }) => (row, fault),
                other => panic!("expected a model fault, got {other:?}"),
            }
        };
        assert_eq!(fault(|r| r[1].size = 0), (1, ModelFault::Size(0)));
        assert_eq!(fault(|r| r[0].size = 256), (0, ModelFault::Size(256)));
        assert_eq!(fault(|r| r[1].model = 2), (1, ModelFault::Model(2)));
        assert_eq!(fault(|r| r.swap(0, 1)), (1, ModelFault::Order));
        assert_eq!(
            fault(|r| r[1] = ModelRow {
                at: [499, 600],
                ..r[0]
            }),
            (1, ModelFault::Order)
        );
        assert_eq!(
            fault(|r| r[1] = ModelRow {
                at: [500, 599],
                ..r[0]
            }),
            (1, ModelFault::Order)
        );
        let good = Tile {
            layers: vec![Layer::Models(models())],
        };
        assert!(check_tile(&m, &good).is_ok());
    }

    #[test]
    fn decoder_refuses_every_malformed_tile_without_panicking() {
        let m = manifest();
        let good = tile(&m, &[square(0, 0), Layer::Lines(lines())]);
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
        refuse(&raw(&MARK, VERSION - 1, m.stamp, n, &b), "version");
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
        let lb = body(&[Layer::Lines(lines())]);
        let ln = lb.len() as u32;
        let mut huge = lb.clone();
        huge[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        refuse(&raw(&MARK, VERSION, m.stamp, ln, &huge), "huge point count");
        let mut short = lb.clone();
        short[4..8].copy_from_slice(&6u32.to_le_bytes());
        refuse(
            &raw(&MARK, VERSION, m.stamp, ln, &short),
            "point count long",
        );
        let mut trailing = lb.clone();
        trailing.push(0);
        refuse(
            &raw(&MARK, VERSION, m.stamp, ln + 1, &trailing),
            "trailing bytes after points",
        );
        let layers = |l: Layer| tile(&m, &[l]);
        refuse(
            &tile(&m, &[square(1, 0), square(0, 0)]),
            "layers out of order",
        );
        refuse(&tile(&m, &[square(0, 0), square(0, 0)]), "a layer twice");
        refuse(&layers(square(6, 0)), "layer outside the manifest");
        refuse(&layers(square(2, 0)), "shapes under a line layer");
        let mut l = lines();
        l.layer = 1;
        refuse(&layers(Layer::Lines(l)), "lines under a shape layer");
        let shape = |edit: fn(&mut ShapeLayer)| {
            let Layer::Shapes(mut l) = square(0, 0) else {
                unreachable!()
            };
            edit(&mut l);
            tile(&m, &[Layer::Shapes(l)])
        };
        refuse(&shape(|l| l.indices[5] = 4), "index out of range");
        refuse(
            &shape(|l| l.indices[5] = u32::MAX),
            "index wrapping past the corners",
        );
        refuse(
            &shape(|l| l.corners[2] = [GRID + 1, GRID]),
            "position off the grid",
        );
        refuse(&shape(|l| l.classes[1] = 1), "class outside the list");
        refuse(
            &shape(|l| {
                l.classes.pop();
            }),
            "counts disagree",
        );
        refuse(&shape(|l| l.indices[2] = 0), "flat triangle");
        refuse(&shape(|l| l.indices.swap(1, 2)), "wrongly wound triangle");
        let line = |edit: fn(&mut Vec<LinePoint>)| {
            let mut l = lines();
            edit(&mut l.points);
            tile(&m, &[Layer::Lines(l)])
        };
        refuse(&line(|p| p[1].at = [GRID + 1, 0]), "point off the grid");
        refuse(&line(|p| p[3].class = 2), "line class outside the list");
        refuse(&line(|p| p[0].end = END_CUT), "a line with no first point");
        refuse(&line(|p| p[1].end = END_FIRST), "a line opened twice");
        refuse(&line(|p| p[4].end = 0), "a line never closed");
        refuse(&line(|p| p[1].end = 8), "an unknown end bit");
        refuse(&line(|p| p[1].end = END_CUT), "a cut on an inner point");
        refuse(
            &line(|p| {
                p.truncate(4);
                p[3].end |= END_LAST;
            }),
            "a line of one point",
        );
        refuse(&line(|p| p[2].end |= END_CUT), "a cut inside the tile");
        refuse(&line(|p| p[1].at = p[0].at), "equal consecutive points");
        refuse(&line(|p| p[2].along = 29), "along going back");
        refuse(&line(|p| p[1].class = 0), "a class change inside a line");
        refuse(&line(|p| p[2].level = 0), "a level change inside a line");
        refuse(
            &line(|p| p[3..].iter_mut().for_each(|q| q.level = -2)),
            "lines out of level order",
        );
        refuse(
            &line(|p| p[3..].iter_mut().for_each(|q| q.level = -1)),
            "lines out of class order",
        );
        assert!(d.decode(&good, &m, &mut out).is_ok());
    }

    #[test]
    fn decoder_refuses_every_malformed_label_body_without_panicking() {
        let m = manifest();
        let good = body(&[Layer::Labels(labels())]);
        let wrap = |b: &[u8]| raw(&MARK, VERSION, m.stamp, b.len() as u32, b);
        let mut d = Decoder::default();
        let mut out = Tile::default();
        assert!(d.decode(&wrap(&good), &m, &mut out).is_ok());
        let mut refuse = |b: &[u8], what: &str| {
            assert!(d.decode(&wrap(b), &m, &mut out).is_err(), "{what}");
        };
        for n in 0..good.len() {
            refuse(&good[..n], "a body cut short");
        }
        let edit = |at: usize, bytes: &[u8]| {
            let mut b = good.clone();
            b[at..at + bytes.len()].copy_from_slice(bytes);
            b
        };
        refuse(&edit(4, &u32::MAX.to_le_bytes()), "a huge candidate count");
        refuse(
            &edit(4, &3u32.to_le_bytes()),
            "a candidate count past the end",
        );
        refuse(&edit(8, &u32::MAX.to_le_bytes()), "a huge path point count");
        refuse(
            &edit(8, &4u32.to_le_bytes()),
            "a path point count past the end",
        );
        refuse(&edit(8, &2u32.to_le_bytes()), "a path point count short");
        refuse(&edit(45, &[4]), "path totals that disagree");
        refuse(&edit(45, &[8]), "a path past its points");
        refuse(&edit(45, &[2]), "a path of one point");
        refuse(
            &edit(64, &u16::MAX.to_le_bytes()),
            "a text count past the end",
        );
        refuse(&edit(67, &[10]), "a text index out of range");
        refuse(&edit(67, &[0]), "a text index twice");
        refuse(&edit(116, &[18]), "a code index out of range");
        refuse(&edit(71, &[1]), "ends going back past the bytes");
        refuse(&edit(76, &[255]), "an end past the bytes");
        refuse(&edit(70, &[0]), "an empty local name");
        refuse(&edit(80, &[0xff]), "a text that is not UTF-8");
        refuse(&edit(80, b"\n"), "a text with a control character");
        refuse(&edit(51, &[4]), "a language past the manifest's");
        refuse(&edit(49, &[4]), "a class outside the list");
        refuse(&edit(52, &[0]), "an anchor off its path");
    }

    #[test]
    fn decoder_refuses_every_malformed_volume_and_model_body_without_panicking() {
        let m = manifest();
        let wrap = |b: &[u8]| raw(&MARK, VERSION, m.stamp, b.len() as u32, b);
        let mut d = Decoder::default();
        let mut out = Tile::default();
        let volume = body(&[Layer::Volumes(volumes())]);
        let model = body(&[Layer::Models(models())]);
        assert!(d.decode(&wrap(&volume), &m, &mut out).is_ok());
        assert!(d.decode(&wrap(&model), &m, &mut out).is_ok());
        let mut refuse = |b: &[u8], what: &str| {
            assert!(d.decode(&wrap(b), &m, &mut out).is_err(), "{what}");
        };
        for n in 0..volume.len() {
            refuse(&volume[..n], "a volume body cut short");
        }
        for n in 0..model.len() {
            refuse(&model[..n], "a model body cut short");
        }
        let edit = |good: &[u8], at: usize, bytes: &[u8]| {
            let mut b = good.to_vec();
            b[at..at + bytes.len()].copy_from_slice(bytes);
            b
        };
        refuse(
            &edit(&volume, 4, &u32::MAX.to_le_bytes()),
            "a huge corner count",
        );
        refuse(
            &edit(&volume, 4, &5u32.to_le_bytes()),
            "a corner count past the end",
        );
        refuse(
            &edit(&volume, 8, &u32::MAX.to_le_bytes()),
            "a huge triangle count",
        );
        refuse(
            &edit(&volume, 8, &2u32.to_le_bytes()),
            "a triangle count past the end",
        );
        refuse(&edit(&volume, 62, &[6]), "an index out of range");
        refuse(&edit(&volume, 55, &[0]), "a wall on the last corner");
        refuse(
            &edit(&model, 4, &u32::MAX.to_le_bytes()),
            "a huge row count",
        );
        refuse(
            &edit(&model, 4, &3u32.to_le_bytes()),
            "a row count past the end",
        );
    }

    #[test]
    fn relief_round_trips_at_the_extremes_and_refuses_a_short_body() {
        let m = Manifest::new(
            7,
            vec![LayerInfo {
                name: "relief".to_owned(),
                kind: Kind::Relief,
                min_zoom: 0,
                max_zoom: 15,
                classes: Vec::new(),
                disputed: Default::default(),
                spacing_px: None,
                cells: Some(4),
            }],
        );
        let side = relief_side(4);
        let fields: [Vec<i16>; 3] = [
            (0..side * side)
                .map(|k| {
                    if (k / side + k % side).is_multiple_of(2) {
                        i16::MIN
                    } else {
                        i16::MAX
                    }
                })
                .collect(),
            vec![i16::MIN; side * side],
            vec![i16::MAX; side * side],
        ];
        let mut d = Decoder::default();
        let mut out = Tile::default();
        for heights in fields {
            let t = Tile {
                layers: vec![Layer::Relief(ReliefLayer { layer: 0, heights })],
            };
            let mut bytes = Vec::new();
            encode(&m, &t, &mut bytes).unwrap();
            d.decode(&bytes, &m, &mut out).unwrap();
            assert_eq!(out, t);
        }
        let mut short = body(&[Layer::Relief(ReliefLayer {
            layer: 0,
            heights: vec![0; side * side],
        })]);
        short.pop();
        let bytes = raw(&MARK, VERSION, m.stamp, short.len() as u32, &short);
        assert!(matches!(
            d.decode(&bytes, &m, &mut out),
            Err(Error::Truncated)
        ));
    }
}
