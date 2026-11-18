use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::iter::Peekable;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rayon::prelude::*;

use crate::{IngestError, Result};

// A record of a work file; the byte form is private to `runs` and `records`.
pub(crate) trait Record: Send + Sized {
    fn encode(&self, out: &mut Vec<u8>);
    fn decode(input: &mut &[u8]) -> std::io::Result<Self>;
}

const BUFFER_BYTES: usize = 1 << 20;
const MIN_SORT_BYTES: u64 = 1 << 20;
const DECODE_BYTES: usize = 1 << 18;

static CHUNKS: AtomicU64 = AtomicU64::new(0);

pub(crate) fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> IngestError + '_ {
    move |source| IngestError::Io {
        path: path.to_owned(),
        source,
    }
}

// The next record if it satisfies `keep`; a read error is returned, not skipped.
pub(crate) fn next_if<R>(
    it: &mut Peekable<impl Iterator<Item = Result<R>>>,
    keep: impl FnOnce(&R) -> bool,
) -> Result<Option<R>> {
    match it.peek() {
        Some(Ok(r)) if keep(r) => it.next().transpose(),
        Some(Err(_)) => it.next().transpose(),
        _ => Ok(None),
    }
}

pub(crate) fn take<const N: usize>(input: &mut &[u8]) -> std::io::Result<[u8; N]> {
    let (head, rest) = input
        .split_first_chunk::<N>()
        .ok_or(std::io::ErrorKind::UnexpectedEof)?;
    *input = rest;
    Ok(*head)
}

// The one external sort engine: spills sorted chunks to the work dir within its memory budget.
pub(crate) struct Sorter<R> {
    work: PathBuf,
    memory_bytes: u64,
    records: Vec<R>,
    used: u64,
    chunks: Vec<PathBuf>,
    scratch: Vec<u8>,
}

impl<R: Record + Ord> Sorter<R> {
    pub fn new(work: &Path, memory_bytes: u64) -> Sorter<R> {
        Sorter {
            work: work.to_owned(),
            memory_bytes: memory_bytes.max(MIN_SORT_BYTES),
            records: Vec::new(),
            used: 0,
            chunks: Vec::new(),
            scratch: Vec::new(),
        }
    }

    pub fn push(&mut self, rec: R) -> Result<()> {
        self.scratch.clear();
        rec.encode(&mut self.scratch);
        self.used += (self.scratch.len() + size_of::<R>()) as u64;
        self.records.push(rec);
        if self.used >= self.memory_bytes {
            self.spill()?;
        }
        Ok(())
    }

    fn spill(&mut self) -> Result<()> {
        let n = CHUNKS.fetch_add(1, Ordering::Relaxed);
        let path = self
            .work
            .join(format!("sort-{}-{n}.chunk", std::process::id()));
        self.write_sorted(&path)?;
        self.chunks.push(path);
        Ok(())
    }

    fn write_sorted(&mut self, path: &Path) -> Result<u64> {
        self.records.par_sort_unstable();
        let mut out = RunWriter::create(path)?;
        for rec in self.records.drain(..) {
            out.push(&rec)?;
        }
        self.used = 0;
        out.finish()
    }

    // Writes one sorted run file at `out`; returns the record count.
    pub fn finish(mut self, out: &Path) -> Result<u64> {
        if self.chunks.is_empty() {
            return self.write_sorted(out);
        }
        if !self.records.is_empty() {
            self.spill()?;
        }
        let mut writer = RunWriter::create(out)?;
        for rec in Merged::<R>::open(&self.chunks)? {
            writer.push(&rec?)?;
        }
        let count = writer.finish()?;
        for chunk in &self.chunks {
            fs::remove_file(chunk).map_err(io_error(chunk))?;
        }
        Ok(count)
    }
}

// An unsorted run file, read back in write order.
pub(crate) struct RunWriter<R> {
    path: PathBuf,
    temp: PathBuf,
    file: BufWriter<File>,
    scratch: Vec<u8>,
    count: u64,
    _records: PhantomData<R>,
}

impl<R: Record> RunWriter<R> {
    pub fn create(path: &Path) -> Result<RunWriter<R>> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(io_error(dir))?;
        }
        let mut temp = path.as_os_str().to_owned();
        temp.push(".tmp");
        let temp = PathBuf::from(temp);
        let file = File::create(&temp).map_err(io_error(&temp))?;
        Ok(RunWriter {
            path: path.to_owned(),
            temp,
            file: BufWriter::with_capacity(BUFFER_BYTES, file),
            scratch: Vec::new(),
            count: 0,
            _records: PhantomData,
        })
    }

    pub fn push(&mut self, rec: &R) -> Result<()> {
        self.scratch.clear();
        rec.encode(&mut self.scratch);
        let len = u32::try_from(self.scratch.len()).map_err(|_| {
            IngestError::Source(format!("{}: record over 4 GiB", self.path.display()))
        })?;
        self.file
            .write_all(&len.to_le_bytes())
            .and_then(|()| self.file.write_all(&self.scratch))
            .map_err(io_error(&self.temp))?;
        self.count += 1;
        Ok(())
    }

    pub fn finish(mut self) -> Result<u64> {
        self.file.flush().map_err(io_error(&self.temp))?;
        fs::rename(&self.temp, &self.path).map_err(io_error(&self.path))?;
        Ok(self.count)
    }
}

// Reads a run file in batches of about DECODE_BYTES, each decoded in parallel and yielded in order.
pub(crate) struct RunReader<R> {
    path: PathBuf,
    file: BufReader<File>,
    raw: Vec<u8>,
    ends: Vec<usize>,
    decoded: std::vec::IntoIter<std::io::Result<R>>,
}

impl<R: Record> RunReader<R> {
    pub fn open(path: &Path) -> Result<RunReader<R>> {
        let file = File::open(path).map_err(io_error(path))?;
        Ok(RunReader {
            path: path.to_owned(),
            file: BufReader::with_capacity(BUFFER_BYTES, file),
            raw: Vec::new(),
            ends: Vec::new(),
            decoded: Vec::new().into_iter(),
        })
    }

    // Reads the next batch of raw records and decodes them; false at the end of the file.
    fn refill(&mut self) -> std::io::Result<bool> {
        self.raw.clear();
        self.ends.clear();
        while self.raw.len() < DECODE_BYTES && !self.file.fill_buf()?.is_empty() {
            let mut len = [0; 4];
            self.file.read_exact(&mut len)?;
            let start = self.raw.len();
            self.raw.resize(start + u32::from_le_bytes(len) as usize, 0);
            self.file.read_exact(&mut self.raw[start..])?;
            self.ends.push(self.raw.len());
        }
        let raw = &self.raw;
        let decoded: Vec<std::io::Result<R>> = (0..self.ends.len())
            .into_par_iter()
            .map(|i| {
                let start = i.checked_sub(1).map_or(0, |j| self.ends[j]);
                decode_one(&raw[start..self.ends[i]])
            })
            .collect();
        self.decoded = decoded.into_iter();
        Ok(!self.ends.is_empty())
    }
}

fn decode_one<R: Record>(mut input: &[u8]) -> std::io::Result<R> {
    let rec = R::decode(&mut input)?;
    if !input.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "record has trailing bytes",
        ));
    }
    Ok(rec)
}

impl<R: Record> Iterator for RunReader<R> {
    type Item = Result<R>;

    fn next(&mut self) -> Option<Result<R>> {
        loop {
            if let Some(rec) = self.decoded.next() {
                return Some(rec.map_err(io_error(&self.path)));
            }
            match self.refill() {
                Ok(true) => {}
                Ok(false) => return None,
                Err(e) => return Some(Err(io_error(&self.path)(e))),
            }
        }
    }
}

// K-way merge of sorted run files; a missing file counts as empty.
pub(crate) struct Merged<R> {
    readers: Vec<RunReader<R>>,
    heads: BinaryHeap<Reverse<(R, usize)>>,
}

impl<R: Record + Ord> Merged<R> {
    pub fn open(paths: &[PathBuf]) -> Result<Merged<R>> {
        let mut readers = Vec::with_capacity(paths.len());
        for path in paths.iter().filter(|p| p.exists()) {
            readers.push(RunReader::open(path)?);
        }
        let mut heads = BinaryHeap::with_capacity(readers.len());
        for (src, reader) in readers.iter_mut().enumerate() {
            if let Some(rec) = reader.next().transpose()? {
                heads.push(Reverse((rec, src)));
            }
        }
        Ok(Merged { readers, heads })
    }
}

impl<R: Record + Ord> Iterator for Merged<R> {
    type Item = Result<R>;

    fn next(&mut self) -> Option<Result<R>> {
        let Reverse((rec, src)) = self.heads.pop()?;
        match self.readers[src].next() {
            Some(Ok(next)) => self.heads.push(Reverse((next, src))),
            Some(Err(e)) => return Some(Err(e)),
            None => {}
        }
        Some(Ok(rec))
    }
}

#[cfg(test)]
mod tests {
    use kiln_core::{GersId, WorldXY};

    use super::*;
    use crate::records::SegmentRec;

    fn scratch(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir =
            std::env::temp_dir().join(format!("kiln-test-{name}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn sorted(records: &[SegmentRec], budget: u64, dir: &Path, name: &str) -> Vec<u8> {
        let mut sorter = Sorter::new(dir, budget);
        for &rec in records {
            sorter.push(rec).expect("push");
        }
        let out = dir.join(name);
        assert_eq!(sorter.finish(&out).expect("finish"), records.len() as u64);
        fs::read(&out).expect("sorted run")
    }

    // Determinism must not depend on the memory setting.
    #[test]
    fn spilling_does_not_change_the_sorted_output() {
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = move || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            state >> 33
        };
        let records: Vec<SegmentRec> = (0..60_000)
            .map(|i| {
                let point = |n: &mut dyn FnMut() -> u64| WorldXY {
                    x: (n() % 64) * 16,
                    y: ((n() % 64) * 16) as u32,
                };
                SegmentRec {
                    ds: (next() % 3) as u8,
                    a: point(&mut next),
                    b: point(&mut next),
                    id: GersId(u128::from(next() % 500)),
                    feature: i,
                    part: 0,
                    index: (next() % 8) as u32,
                }
            })
            .collect();
        let dir = scratch("sorter");
        let spilled = sorted(&records, 0, &dir, "spilled.run");
        let whole = sorted(&records, 1 << 40, &dir, "whole.run");
        fs::remove_dir_all(&dir).expect("cleanup");
        assert!(spilled == whole, "outputs differ");
    }
}
