// The archive format is private to this crate: tasks hand over their tiles in memory, `ArchiveWriter` lays them out as they come.

mod archive;
mod format;
mod writer;

use std::fs::File;
use std::path::{Path, PathBuf};

use kiln_core::Bbox;

pub use archive::Archive;
pub use writer::ArchiveWriter;

#[derive(Clone, Debug, PartialEq)]
pub struct ArchiveMeta {
    pub name: String,
    pub attribution: String,
    // Profile layer order.
    pub layers: Vec<VectorLayer>,
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub bounds: Bbox,
    // The deepest zoom at which `bounds` fits one tile; the archive opens at its middle at this zoom,
    // held to the archive's zooms.
    pub center_zoom: u8,
    // The profile's [metadata] table, passed through as is.
    pub extra: serde_json::Map<String, serde_json::Value>,
    pub engine_build: [u8; 32],
    pub store_root: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VectorLayer {
    pub id: String,
    pub min_zoom: u8,
    pub max_zoom: u8,
    // Attribute name -> "String" | "Number" | "Boolean".
    pub fields: Vec<(String, String)>,
}

// One task's tiles in TileID order and the bytes they point into; a fill is held once per task.
#[derive(Debug, Default)]
pub struct TaskOut {
    // A tile is appended here, then `push`ed.
    pub bytes: Vec<u8>,
    entries: Vec<Entry>,
    fills: Vec<Fill>,
}

// fill: 1 + index into TaskOut.fills, or 0 for a data tile.
#[derive(Clone, Copy, Debug)]
struct Entry {
    tile_id: u64,
    offset: u64,
    len: u32,
    run: u32,
    fill: u32,
}

#[derive(Clone, Copy, Debug)]
struct Fill {
    hash: [u8; 16],
    offset: u64,
    len: u32,
}

impl TaskOut {
    // The tile is `bytes[start..]`, the same for `run` tiles from `tile_id`; `fill` when every layer
    // of it is a fill. An empty tile is not written.
    pub fn push(&mut self, tile_id: u64, run: u64, start: usize, fill: bool) {
        let len = (self.bytes.len() - start) as u32;
        if len == 0 {
            return;
        }
        if !fill {
            let (mut id, mut left) = (tile_id, run);
            while left > 0 {
                let run = u32::try_from(left).unwrap_or(u32::MAX);
                if id != tile_id {
                    self.bytes.extend_from_within(start..start + len as usize);
                }
                self.entries.push(Entry {
                    tile_id: id,
                    offset: (self.bytes.len() - len as usize) as u64,
                    len,
                    run,
                    fill: 0,
                });
                id += u64::from(run);
                left -= u64::from(run);
            }
            return;
        }
        let blob = &self.bytes[start..];
        let known = self.fills.iter().position(|f| {
            let at = f.offset as usize;
            f.len == len && &self.bytes[at..at + len as usize] == blob
        });
        let index = match known {
            Some(i) => {
                self.bytes.truncate(start);
                i
            }
            None => {
                self.fills.push(Fill {
                    hash: hash16(blob),
                    offset: start as u64,
                    len,
                });
                self.fills.len() - 1
            }
        };
        let f = self.fills[index];
        let (mut id, mut left) = (tile_id, run);
        while left > 0 {
            let run = u32::try_from(left).unwrap_or(u32::MAX);
            let fill = index as u32 + 1;
            let absorbed = self.entries.last_mut().is_some_and(|e| {
                let joins = e.fill == fill && e.tile_id + u64::from(e.run) == id;
                match e.run.checked_add(run) {
                    Some(sum) if joins => {
                        e.run = sum;
                        true
                    }
                    _ => false,
                }
            });
            if !absorbed {
                self.entries.push(Entry {
                    tile_id: id,
                    offset: f.offset,
                    len,
                    run,
                    fill,
                });
            }
            id += u64::from(run);
            left -= u64::from(run);
        }
    }
}

pub(crate) fn hash16(bytes: &[u8]) -> [u8; 16] {
    blake3::hash(bytes).as_bytes()[..16]
        .try_into()
        .expect("16 bytes")
}

#[derive(Debug, thiserror::Error)]
pub enum PmtilesError {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path}: {message}")]
    Format { path: PathBuf, message: String },
}

pub type Result<T, E = PmtilesError> = std::result::Result<T, E>;

pub(crate) fn io_err(path: &Path) -> impl FnOnce(std::io::Error) -> PmtilesError + '_ {
    move |source| PmtilesError::Io {
        path: path.to_path_buf(),
        source,
    }
}

#[allow(unsafe_code)]
pub(crate) fn map_file(path: &Path) -> Result<memmap2::Mmap> {
    let file = File::open(path).map_err(io_err(path))?;
    // SAFETY: archives are replaced by rename, never modified in place.
    unsafe { memmap2::Mmap::map(&file) }.map_err(io_err(path))
}
