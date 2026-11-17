#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use std::marker::PhantomData;
use std::path::{Path, PathBuf};

use crate::Result;

// A record of a work file; the byte form is private to `runs` and `records`.
pub(crate) trait Record: Send + Sized {
    fn encode(&self, out: &mut Vec<u8>);
    fn decode(input: &mut &[u8]) -> std::io::Result<Self>;
}

// The one external sort engine: spills sorted chunks to the work dir within its memory budget.
pub(crate) struct Sorter<R> {
    work: PathBuf,
    memory_bytes: u64,
    _records: PhantomData<R>,
}

impl<R: Record + Ord> Sorter<R> {
    pub fn new(work: &Path, memory_bytes: u64) -> Sorter<R> {
        todo!()
    }

    pub fn push(&mut self, rec: R) -> Result<()> {
        todo!()
    }

    // Writes one sorted run file at `out`; returns the record count.
    pub fn finish(self, out: &Path) -> Result<u64> {
        todo!()
    }
}

// An unsorted run file, read back in write order.
pub(crate) struct RunWriter<R> {
    path: PathBuf,
    _records: PhantomData<R>,
}

impl<R: Record> RunWriter<R> {
    pub fn create(path: &Path) -> Result<RunWriter<R>> {
        todo!()
    }

    pub fn push(&mut self, rec: &R) -> Result<()> {
        todo!()
    }

    pub fn finish(self) -> Result<u64> {
        todo!()
    }
}

pub(crate) struct RunReader<R> {
    path: PathBuf,
    _records: PhantomData<R>,
}

impl<R: Record> RunReader<R> {
    pub fn open(path: &Path) -> Result<RunReader<R>> {
        todo!()
    }
}

impl<R: Record> Iterator for RunReader<R> {
    type Item = Result<R>;

    fn next(&mut self) -> Option<Result<R>> {
        todo!()
    }
}

// K-way merge of sorted run files; a missing file counts as empty.
pub(crate) struct Merged<R> {
    readers: Vec<RunReader<R>>,
}

impl<R: Record + Ord> Merged<R> {
    pub fn open(paths: &[PathBuf]) -> Result<Merged<R>> {
        todo!()
    }
}

impl<R: Record + Ord> Iterator for Merged<R> {
    type Item = Result<R>;

    fn next(&mut self) -> Option<Result<R>> {
        todo!()
    }
}
