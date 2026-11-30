// Work files of the held types: written once from any thread, read back by the jobs that reduce them.

use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use kiln_core::Pos;

use crate::{Result, io_error};

pub(crate) const BUCKETS: usize = 256;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    pub offset: u64,
    pub len: u64,
}

// An append-only work file written from any thread.
pub(crate) struct Frames {
    file: File,
    path: PathBuf,
    end: AtomicU64,
}

impl Frames {
    pub fn create(path: &Path) -> Result<Frames> {
        let file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)
            .map_err(io_error(path))?;
        Ok(Frames {
            file,
            path: path.to_owned(),
            end: AtomicU64::new(0),
        })
    }

    pub fn append(&self, bytes: &[u8]) -> Result<Frame> {
        let len = bytes.len() as u64;
        let offset = self.end.fetch_add(len, Ordering::Relaxed);
        self.file
            .write_all_at(bytes, offset)
            .map_err(io_error(&self.path))?;
        Ok(Frame { offset, len })
    }

    pub fn read(&self, f: Frame) -> Result<Vec<u8>> {
        let mut bytes = vec![0; f.len as usize];
        self.read_into(f.offset, &mut bytes)?;
        Ok(bytes)
    }

    fn read_into(&self, offset: u64, buf: &mut [u8]) -> Result<()> {
        self.file
            .read_exact_at(buf, offset)
            .map_err(io_error(&self.path))
    }
}

// Encoded frames in BUCKETS buckets, with each bucket's record count.
pub(crate) struct Buckets {
    frames: Frames,
    lists: Mutex<Vec<(Vec<Frame>, u64)>>,
}

impl Buckets {
    pub fn create(path: &Path) -> Result<Buckets> {
        Ok(Buckets {
            frames: Frames::create(path)?,
            lists: Mutex::new(vec![(Vec::new(), 0); BUCKETS]),
        })
    }

    pub fn append(&self, bucket: usize, bytes: &[u8], records: u64) -> Result<()> {
        let f = self.frames.append(bytes)?;
        let mut lists = self.lists.lock().unwrap_or_else(PoisonError::into_inner);
        lists[bucket].0.push(f);
        lists[bucket].1 += records;
        Ok(())
    }

    // The frames of the bucket in append order, concatenated.
    pub fn read(&self, bucket: usize) -> Result<Vec<u8>> {
        let frames = self.lists.lock().unwrap_or_else(PoisonError::into_inner)[bucket]
            .0
            .clone();
        let mut bytes = vec![0; frames.iter().map(|f| f.len as usize).sum()];
        let mut rest = bytes.as_mut_slice();
        for f in frames {
            let (head, tail) = rest.split_at_mut(f.len as usize);
            self.frames.read_into(f.offset, head)?;
            rest = tail;
        }
        Ok(bytes)
    }

    pub fn records(&self, bucket: usize) -> u64 {
        self.lists.lock().unwrap_or_else(PoisonError::into_inner)[bucket].1
    }
}

#[inline]
pub(crate) fn put_var(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

#[inline]
pub(crate) fn get_var(bytes: &mut &[u8]) -> u64 {
    let (mut v, mut shift) = (0u64, 0);
    loop {
        let b = bytes[0];
        *bytes = &bytes[1..];
        v |= u64::from(b & 0x7f) << shift;
        if b < 0x80 {
            return v;
        }
        shift += 7;
    }
}

// The wrapping difference b - a of two u32 as a zigzag varint.
#[inline]
pub(crate) fn put_delta(out: &mut Vec<u8>, a: u32, b: u32) {
    let d = b.wrapping_sub(a) as i32;
    put_var(out, u64::from((d << 1 ^ d >> 31) as u32));
}

#[inline]
pub(crate) fn get_delta(bytes: &mut &[u8], a: u32) -> u32 {
    let z = get_var(bytes) as u32;
    a.wrapping_add(z >> 1 ^ (z & 1).wrapping_neg())
}

// Points as a count and each one's delta from the one before.
pub(crate) fn put_xy(out: &mut Vec<u8>, xy: &[Pos]) {
    put_var(out, xy.len() as u64);
    let mut at = [0, 0];
    for &p in xy {
        put_delta(out, at[0], p[0]);
        put_delta(out, at[1], p[1]);
        at = p;
    }
}

pub(crate) fn get_xy(bytes: &mut &[u8]) -> Vec<Pos> {
    let n = get_var(bytes) as usize;
    let mut at = [0, 0];
    (0..n)
        .map(|_| {
            at = [get_delta(bytes, at[0]), get_delta(bytes, at[1])];
            at
        })
        .collect()
}
