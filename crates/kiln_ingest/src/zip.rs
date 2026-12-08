use std::io::Read;

use flate2::Crc;
use flate2::read::DeflateDecoder;

const END: u32 = 0x0605_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const LOCAL: u32 = 0x0403_4b50;
const END_LEN: usize = 22;
const CENTRAL_LEN: usize = 46;
const LOCAL_LEN: usize = 30;
// The end record and the longest comment it may carry.
const END_SEARCH: usize = END_LEN + 0xFFFF;
const ZIP64: u32 = 0xFFFF_FFFF;
const ENCRYPTED: u16 = 1;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;
// The largest member read: well above the 48 MB of the largest Natural Earth file.
const MEMBER_LIMIT: u32 = 256 << 20;
// The most bytes Deflate can give per packed byte.
const DEFLATE_RATIO: u64 = 1032;

// The bytes of member `name` of a ZIP archive held in memory: stored or Deflated, its size and CRC-32 checked.
pub(crate) fn member(zip: &[u8], name: &str) -> Result<Vec<u8>, String> {
    let bad = |message: &str| format!("ZIP member {name}: {message}");
    let last = zip
        .len()
        .checked_sub(END_LEN)
        .ok_or_else(|| bad("the archive is shorter than an end record"))?;
    let end = (last.saturating_sub(END_SEARCH - END_LEN)..=last)
        .rev()
        .find(|&at| u32_at(zip, at) == Some(END))
        .ok_or_else(|| bad("no end of central directory record"))?;
    let end = &zip[end..end + END_LEN];
    let half = |k: usize| u16_at(end, k).expect("in the end record");
    let (total, size, offset) = (half(10), u32_at(end, 12), u32_at(end, 16));
    let (size, offset) = (
        size.expect("in the end record"),
        offset.expect("in the end record"),
    );
    if half(4) != 0 || half(6) != 0 || half(8) != total {
        return Err(bad("the archive spans more than one disk"));
    }
    if size == ZIP64 || offset == ZIP64 || total == 0xFFFF {
        return Err(bad("a ZIP64 archive"));
    }
    let directory = zip
        .get(offset as usize..)
        .and_then(|d| d.get(..size as usize))
        .ok_or_else(|| bad("the central directory runs past the archive"))?;
    let mut at = 0;
    let entry = loop {
        if at >= directory.len() {
            return Err(bad("not in the archive"));
        }
        if u32_at(directory, at) != Some(CENTRAL) {
            return Err(bad("a central directory entry without its signature"));
        }
        let head = directory
            .get(at..at + CENTRAL_LEN)
            .ok_or_else(|| bad("a central directory entry runs past the directory"))?;
        let field = |k: usize| usize::from(u16_at(head, k).expect("in the header"));
        let (name_len, extra, comment) = (field(28), field(30), field(32));
        let entry_name = directory
            .get(at + CENTRAL_LEN..at + CENTRAL_LEN + name_len)
            .ok_or_else(|| bad("a central directory name runs past the directory"))?;
        if entry_name == name.as_bytes() {
            break head;
        }
        at += CENTRAL_LEN + name_len + extra + comment;
    };
    let word = |k: usize| u32_at(entry, k).expect("in the header");
    let flags = u16_at(entry, 8).expect("in the header");
    let method = u16_at(entry, 10).expect("in the header");
    let (crc, packed, unpacked, local) = (word(16), word(20), word(24), word(42));
    if flags & ENCRYPTED != 0 {
        return Err(bad("encrypted"));
    }
    if packed == ZIP64 || unpacked == ZIP64 || local == ZIP64 {
        return Err(bad("a ZIP64 size or offset"));
    }
    if unpacked > MEMBER_LIMIT {
        return Err(bad(&format!(
            "{unpacked} bytes, over the {MEMBER_LIMIT} read"
        )));
    }
    let local = local as usize;
    let head = zip
        .get(local..local + LOCAL_LEN)
        .ok_or_else(|| bad("its local header runs past the archive"))?;
    let local_name = u16_at(head, 26).map(usize::from).expect("in the header");
    let local_extra = u16_at(head, 28).map(usize::from).expect("in the header");
    let start = local + LOCAL_LEN;
    if u32_at(head, 0) != Some(LOCAL) || zip.get(start..start + local_name) != Some(name.as_bytes())
    {
        return Err(bad("its local header disagrees with the central directory"));
    }
    let data = start + local_name + local_extra;
    let data = zip
        .get(data..)
        .and_then(|d| d.get(..packed as usize))
        .ok_or_else(|| bad("its data runs past the archive"))?;
    let bytes = match method {
        STORED => data.to_vec(),
        DEFLATED => {
            let most = u64::from(packed) * DEFLATE_RATIO;
            let mut out = Vec::with_capacity(u64::from(unpacked).min(most) as usize);
            DeflateDecoder::new(data)
                .take(u64::from(unpacked) + 1)
                .read_to_end(&mut out)
                .map_err(|e| bad(&format!("inflating: {e}")))?;
            out
        }
        other => {
            return Err(bad(&format!(
                "compression method {other}, not stored or Deflated"
            )));
        }
    };
    if bytes.len() != unpacked as usize {
        return Err(bad(&format!(
            "{} bytes, the central directory says {unpacked}",
            bytes.len()
        )));
    }
    let mut sum = Crc::new();
    sum.update(&bytes);
    if sum.sum() != crc {
        return Err(bad(&format!(
            "CRC-32 {:08x}, the central directory says {crc:08x}",
            sum.sum()
        )));
    }
    Ok(bytes)
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(*b.get(at..)?.first_chunk()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(*b.get(at..)?.first_chunk()?))
}
