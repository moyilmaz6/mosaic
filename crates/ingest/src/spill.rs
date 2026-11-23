// Work files of the held types: written once from any thread, read back by the jobs that reduce them.

use std::fs::File;
use std::marker::PhantomData;
use std::mem::size_of;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use bytemuck::Pod;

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

    // A frame of Pod records, copied into place.
    pub fn read_pod<T: Pod>(&self, f: Frame) -> Result<Vec<T>> {
        let mut recs = vec![T::zeroed(); f.len as usize / size_of::<T>()];
        self.read_into(f.offset, bytemuck::cast_slice_mut(&mut recs))?;
        Ok(recs)
    }

    fn read_into(&self, offset: u64, buf: &mut [u8]) -> Result<()> {
        self.file
            .read_exact_at(buf, offset)
            .map_err(io_error(&self.path))
    }
}

// Pod records in BUCKETS buckets; each append call is one frame.
pub(crate) struct Buckets<T: Pod> {
    frames: Frames,
    lists: Mutex<Vec<Vec<Frame>>>,
    _t: PhantomData<fn() -> T>,
}

impl<T: Pod> Buckets<T> {
    pub fn create(path: &Path) -> Result<Buckets<T>> {
        Ok(Buckets {
            frames: Frames::create(path)?,
            lists: Mutex::new(vec![Vec::new(); BUCKETS]),
            _t: PhantomData,
        })
    }

    pub fn append(&self, bucket: usize, recs: &[T]) -> Result<()> {
        let f = self.frames.append(bytemuck::cast_slice(recs))?;
        self.lists.lock().unwrap_or_else(PoisonError::into_inner)[bucket].push(f);
        Ok(())
    }

    // The frames of the bucket in append order.
    pub fn read(&self, bucket: usize) -> Result<Vec<T>> {
        let frames = self.frames_of(bucket);
        let total: u64 = frames.iter().map(|f| f.len).sum();
        let mut recs = vec![T::zeroed(); total as usize / size_of::<T>()];
        let mut bytes: &mut [u8] = bytemuck::cast_slice_mut(&mut recs);
        for f in frames {
            let (head, rest) = bytes.split_at_mut(f.len as usize);
            self.frames.read_into(f.offset, head)?;
            bytes = rest;
        }
        Ok(recs)
    }

    pub fn bytes(&self, bucket: usize) -> u64 {
        self.frames_of(bucket).iter().map(|f| f.len).sum()
    }

    fn frames_of(&self, bucket: usize) -> Vec<Frame> {
        self.lists.lock().unwrap_or_else(PoisonError::into_inner)[bucket].clone()
    }
}
