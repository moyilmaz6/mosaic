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

// 8-bit RGBA or RGB, not interlaced, at most `most` pixels a side, to RGBA rows top first.
pub fn decode(bytes: &[u8], most: u32) -> Result<(u32, u32, Vec<u8>), String> {
    let mut rest = bytes.strip_prefix(SIGNATURE).ok_or("not a PNG file")?;
    let mut head = None;
    let mut packed = Vec::new();
    while rest.len() >= 12 {
        let len = u32::from_be_bytes(rest[..4].try_into().expect("4 bytes")) as usize;
        let kind = &rest[4..8];
        let data = rest.get(8..8 + len).ok_or("a chunk runs past the end")?;
        rest = rest.get(12 + len..).ok_or("a chunk runs past the end")?;
        match kind {
            b"IHDR" if data.len() == 13 => head = Some(data.to_vec()),
            b"IDAT" => packed.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
    }
    let head = head.ok_or("no IHDR chunk")?;
    let width = u32::from_be_bytes(head[..4].try_into().expect("4 bytes"));
    let height = u32::from_be_bytes(head[4..8].try_into().expect("4 bytes"));
    let channels = match head[8..13] {
        [8, 6, 0, 0, 0] => 4,
        [8, 2, 0, 0, 0] => 3,
        _ => return Err("only 8-bit RGBA or RGB, not interlaced, is read".into()),
    };
    if width == 0 || height == 0 || width > most || height > most {
        return Err(format!("{width} by {height} is not a size read here"));
    }
    let stride = width as usize * channels;
    let expected = (stride + 1) * height as usize;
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
    let mut pixels = vec![0u8; stride * height as usize];
    for y in 0..height as usize {
        let line = &raw[y * (stride + 1)..(y + 1) * (stride + 1)];
        let (done, row) = pixels.split_at_mut(y * stride);
        let row = &mut row[..stride];
        let above = (y > 0).then(|| &done[(y - 1) * stride..]);
        for x in 0..stride {
            let a = if x >= channels { row[x - channels] } else { 0 };
            let b = above.map_or(0, |r| r[x]);
            let c = match (above, x >= channels) {
                (Some(r), true) => r[x - channels],
                _ => 0,
            };
            let f = line[1 + x];
            row[x] = match line[0] {
                0 => f,
                1 => f.wrapping_add(a),
                2 => f.wrapping_add(b),
                3 => f.wrapping_add(((u16::from(a) + u16::from(b)) / 2) as u8),
                4 => f.wrapping_add(paeth(a, b, c)),
                other => return Err(format!("unknown row filter {other}")),
            };
        }
    }
    if channels == 3 {
        pixels = pixels
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect();
    }
    Ok((width, height, pixels))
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
