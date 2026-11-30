use std::io::{Read, Write};

use flate2::Compression;
use flate2::Crc;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;

const SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

pub fn encode(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut out = SIGNATURE.to_vec();
    let mut head = Vec::with_capacity(13);
    head.extend_from_slice(&width.to_be_bytes());
    head.extend_from_slice(&height.to_be_bytes());
    head.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &head);
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    for row in rgba.chunks_exact(width as usize * 4) {
        z.write_all(&[0]).expect("writing to memory");
        z.write_all(row).expect("writing to memory");
    }
    chunk(&mut out, b"IDAT", &z.finish().expect("writing to memory"));
    chunk(&mut out, b"IEND", &[]);
    out
}

const ADAM7: [[usize; 4]; 7] = [
    [0, 0, 8, 8],
    [4, 0, 8, 8],
    [0, 4, 4, 8],
    [2, 0, 4, 4],
    [0, 2, 2, 4],
    [1, 0, 2, 2],
    [0, 1, 1, 2],
];
const WHOLE: [[usize; 4]; 1] = [[0, 0, 1, 1]];

// Any standard PNG, at most `most` pixels a side, to straight 8-bit RGBA rows top first.
pub fn decode(bytes: &[u8], most: u32) -> Result<(u32, u32, Vec<u8>), String> {
    let mut rest = bytes.strip_prefix(SIGNATURE).ok_or("not a PNG file")?;
    let (mut head, mut palette, mut clear) = (None, None, None);
    let mut packed = Vec::new();
    while rest.len() >= 12 {
        let len = u32::from_be_bytes(rest[..4].try_into().expect("4 bytes")) as usize;
        let kind = &rest[4..8];
        let data = rest.get(8..8 + len).ok_or("a chunk runs past the end")?;
        rest = rest.get(12 + len..).ok_or("a chunk runs past the end")?;
        match kind {
            b"IHDR" if data.len() == 13 => head = Some(Head::read(data)?),
            b"PLTE" => palette = Some(data),
            b"tRNS" => clear = Some(data),
            b"IDAT" => packed.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
    }
    let head = head.ok_or("no IHDR chunk")?;
    let (width, height) = (head.width, head.height);
    if width == 0 || height == 0 || width > most || height > most {
        return Err(format!("{width} by {height} is not a size read here"));
    }
    let palette = match (head.colour, palette) {
        (3, None) => return Err("no PLTE chunk".into()),
        (_, palette) => palette.unwrap_or_default(),
    };
    let passes: &[[usize; 4]] = if head.interlaced { &ADAM7 } else { &WHOLE };
    let sizes: Vec<[usize; 2]> = passes
        .iter()
        .map(|&[x, y, dx, dy]| {
            [
                (width as usize).saturating_sub(x).div_ceil(dx),
                (height as usize).saturating_sub(y).div_ceil(dy),
            ]
        })
        .collect();
    let expected = sizes
        .iter()
        .filter(|[w, h]| *w > 0 && *h > 0)
        .map(|&[w, h]| (head.row(w) + 1) * h)
        .sum::<usize>();
    let mut raw = Vec::new();
    ZlibDecoder::new(&packed[..])
        .take(expected as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|e| format!("image data: {e}"))?;
    if raw.len() < expected {
        return Err("the image data ends early".into());
    }
    if raw.len() > expected {
        return Err("the image data runs past its size".into());
    }
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    let mut at = 0;
    for (&[x0, y0, dx, dy], &[w, h]) in passes.iter().zip(&sizes) {
        if w == 0 || h == 0 {
            continue;
        }
        let row = head.row(w);
        let lines = unfilter(&raw[at..at + (row + 1) * h], row, head.unit())?;
        at += (row + 1) * h;
        for (j, line) in lines.chunks_exact(row).enumerate() {
            let y = y0 + j * dy;
            head.colours(line, w, palette, clear, |i, px| {
                let at = (y * width as usize + x0 + i * dx) * 4;
                pixels[at..at + 4].copy_from_slice(&px);
            })?;
        }
    }
    Ok((width, height, pixels))
}

#[derive(Clone, Copy)]
struct Head {
    width: u32,
    height: u32,
    depth: u8,
    colour: u8,
    interlaced: bool,
}

impl Head {
    fn read(data: &[u8]) -> Result<Head, String> {
        let [depth, colour, compression, filter, interlace]: [u8; 5] =
            data[8..13].try_into().expect("5 bytes");
        let known = match colour {
            0 => matches!(depth, 1 | 2 | 4 | 8 | 16),
            3 => matches!(depth, 1 | 2 | 4 | 8),
            2 | 4 | 6 => matches!(depth, 8 | 16),
            _ => false,
        };
        if !known || compression != 0 || filter != 0 || interlace > 1 {
            return Err(format!(
                "colour type {colour} at {depth} bits, methods {compression} {filter} {interlace}: not standard"
            ));
        }
        Ok(Head {
            width: u32::from_be_bytes(data[..4].try_into().expect("4 bytes")),
            height: u32::from_be_bytes(data[4..8].try_into().expect("4 bytes")),
            depth,
            colour,
            interlaced: interlace == 1,
        })
    }

    fn bits(self) -> usize {
        let channels = match self.colour {
            2 => 3,
            4 => 2,
            6 => 4,
            _ => 1,
        };
        channels * usize::from(self.depth)
    }

    fn row(self, width: usize) -> usize {
        (width * self.bits()).div_ceil(8)
    }

    fn unit(self) -> usize {
        self.bits().div_ceil(8)
    }

    fn colours(
        self,
        line: &[u8],
        width: usize,
        palette: &[u8],
        clear: Option<&[u8]>,
        mut put: impl FnMut(usize, [u8; 4]),
    ) -> Result<(), String> {
        let depth = usize::from(self.depth);
        let sample = |n: usize| match depth {
            8 => u16::from(line[n]),
            16 => u16::from_be_bytes([line[2 * n], line[2 * n + 1]]),
            _ => {
                let bit = n * depth;
                u16::from(line[bit / 8] >> (8 - depth - bit % 8)) & ((1 << depth) - 1)
            }
        };
        let eight = |v: u16| match depth {
            16 => ((u32::from(v) * 255 + 32_767) / 65_535) as u8,
            8 => v as u8,
            _ => (u32::from(v) * 255 / ((1 << depth) - 1)) as u8,
        };
        let key = |c: usize| {
            clear
                .and_then(|t| t.get(2 * c..2 * c + 2))
                .map(|b| u16::from_be_bytes([b[0], b[1]]))
        };
        for i in 0..width {
            let px = match self.colour {
                0 => {
                    let v = sample(i);
                    let g = eight(v);
                    [g, g, g, if key(0) == Some(v) { 0 } else { 255 }]
                }
                2 => {
                    let rgb = [0, 1, 2].map(|c| sample(3 * i + c));
                    let a = if [0, 1, 2].map(key) == rgb.map(Some) {
                        0
                    } else {
                        255
                    };
                    [eight(rgb[0]), eight(rgb[1]), eight(rgb[2]), a]
                }
                3 => {
                    let n = usize::from(sample(i));
                    let rgb = palette
                        .get(3 * n..3 * n + 3)
                        .ok_or_else(|| format!("palette index {n} is past the palette"))?;
                    let a = clear.and_then(|t| t.get(n)).copied().unwrap_or(255);
                    [rgb[0], rgb[1], rgb[2], a]
                }
                4 => {
                    let g = eight(sample(2 * i));
                    [g, g, g, eight(sample(2 * i + 1))]
                }
                _ => [0, 1, 2, 3].map(|c| eight(sample(4 * i + c))),
            };
            put(i, px);
        }
        Ok(())
    }
}

fn unfilter(raw: &[u8], row: usize, unit: usize) -> Result<Vec<u8>, String> {
    let mut out = vec![0u8; raw.len() / (row + 1) * row];
    for (y, line) in raw.chunks_exact(row + 1).enumerate() {
        let (done, now) = out.split_at_mut(y * row);
        let now = &mut now[..row];
        let above = (y > 0).then(|| &done[(y - 1) * row..]);
        for x in 0..row {
            let a = if x >= unit { now[x - unit] } else { 0 };
            let b = above.map_or(0, |r| r[x]);
            let c = match (above, x >= unit) {
                (Some(r), true) => r[x - unit],
                _ => 0,
            };
            let f = line[1 + x];
            now[x] = match line[0] {
                0 => f,
                1 => f.wrapping_add(a),
                2 => f.wrapping_add(b),
                3 => f.wrapping_add(((u16::from(a) + u16::from(b)) / 2) as u8),
                4 => f.wrapping_add(paeth(a, b, c)),
                other => return Err(format!("unknown row filter {other}")),
            };
        }
    }
    Ok(out)
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = i16::from(a) + i16::from(b) - i16::from(c);
    let (pa, pb, pc) = (
        (p - i16::from(a)).abs(),
        (p - i16::from(b)).abs(),
        (p - i16::from(c)).abs(),
    );
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc = Crc::new();
    crc.update(kind);
    crc.update(data);
    out.extend_from_slice(&crc.sum().to_be_bytes());
}
