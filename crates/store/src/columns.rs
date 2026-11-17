use std::fs::File;
use std::io::{BufWriter, Write};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

use bytemuck::Pod;
use memmap2::{Mmap, MmapMut};

use crate::{Result, StoreError};

pub(crate) fn io_err(path: &Path) -> impl FnOnce(std::io::Error) -> StoreError + '_ {
    move |source| StoreError::Io {
        path: path.to_owned(),
        source,
    }
}

pub(crate) fn format_err(path: &Path, message: impl Into<String>) -> StoreError {
    StoreError::Format {
        path: path.to_owned(),
        message: message.into(),
    }
}

#[allow(unsafe_code)]
fn map_file(file: &File) -> std::io::Result<Mmap> {
    // SAFETY: store files are never modified while mapped; new versions replace them by rename.
    unsafe { Mmap::map(file) }
}

#[allow(unsafe_code)]
fn map_file_mut(file: &File) -> std::io::Result<MmapMut> {
    // SAFETY: the file is a private copy that only its writer maps.
    unsafe { MmapMut::map_mut(file) }
}

pub(crate) struct Column<T> {
    map: Option<Mmap>,
    elem: PhantomData<T>,
}

impl<T: Pod> Column<T> {
    pub(crate) fn absent() -> Column<T> {
        Column {
            map: None,
            elem: PhantomData,
        }
    }

    pub(crate) fn open(path: &Path) -> Result<Column<T>> {
        let file = File::open(path).map_err(io_err(path))?;
        let len = file.metadata().map_err(io_err(path))?.len();
        if len % size_of::<T>() as u64 != 0 {
            return Err(format_err(
                path,
                "column length is not a whole number of rows",
            ));
        }
        let map = if len == 0 {
            None
        } else {
            Some(map_file(&file).map_err(io_err(path))?)
        };
        Ok(Column {
            map,
            elem: PhantomData,
        })
    }

    pub(crate) fn open_or_absent(path: &Path) -> Result<Column<T>> {
        if path.exists() {
            Column::open(path)
        } else {
            Ok(Column::absent())
        }
    }

    pub(crate) fn as_slice(&self) -> &[T] {
        match &self.map {
            Some(map) => bytemuck::cast_slice(map),
            None => &[],
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.as_slice().len()
    }
}

// A writable private copy of a column, edited in place by row.
pub(crate) fn open_mut(path: &Path) -> Result<Option<MmapMut>> {
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(io_err(path))?;
    if file.metadata().map_err(io_err(path))?.len() == 0 {
        return Ok(None);
    }
    map_file_mut(&file).map(Some).map_err(io_err(path))
}

pub(crate) fn bit(bits: &[u8], i: usize) -> bool {
    ((bits[i >> 3] >> (i & 7)) & 1) != 0
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ColId(usize);

// Append-only column files; the first write error is kept and surfaces at `finish`.
#[derive(Default)]
pub(crate) struct Sink {
    files: Vec<(BufWriter<File>, PathBuf)>,
    error: Option<StoreError>,
}

impl Sink {
    pub(crate) fn open(&mut self, path: PathBuf) -> Result<ColId> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(io_err(parent))?;
        }
        let file = File::create(&path).map_err(io_err(&path))?;
        self.files
            .push((BufWriter::with_capacity(1 << 16, file), path));
        Ok(ColId(self.files.len() - 1))
    }

    pub(crate) fn put_bytes(&mut self, id: ColId, bytes: &[u8]) {
        if self.error.is_some() {
            return;
        }
        let (writer, path) = &mut self.files[id.0];
        if let Err(source) = writer.write_all(bytes) {
            self.error = Some(StoreError::Io {
                path: path.clone(),
                source,
            });
        }
    }

    pub(crate) fn put<T: Pod>(&mut self, id: ColId, value: T) {
        self.put_bytes(id, bytemuck::bytes_of(&value));
    }

    pub(crate) fn put_slice<T: Pod>(&mut self, id: ColId, values: &[T]) {
        self.put_bytes(id, bytemuck::cast_slice(values));
    }

    pub(crate) fn finish(self) -> Result<()> {
        if let Some(error) = self.error {
            return Err(error);
        }
        for (mut writer, path) in self.files {
            writer.flush().map_err(io_err(&path))?;
        }
        Ok(())
    }
}

pub(crate) struct BitCol {
    id: ColId,
    byte: u8,
    used: u8,
}

impl BitCol {
    pub(crate) fn open(sink: &mut Sink, path: PathBuf) -> Result<BitCol> {
        Ok(BitCol {
            id: sink.open(path)?,
            byte: 0,
            used: 0,
        })
    }

    pub(crate) fn push(&mut self, sink: &mut Sink, value: bool) {
        self.byte |= u8::from(value) << self.used;
        self.used += 1;
        if self.used == 8 {
            self.flush(sink);
        }
    }

    pub(crate) fn flush(&mut self, sink: &mut Sink) {
        if self.used > 0 {
            sink.put(self.id, self.byte);
            self.byte = 0;
            self.used = 0;
        }
    }
}
