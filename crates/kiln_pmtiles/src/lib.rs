// PMTiles v3 of Tessera tiles: `format` reads plain bytes, also in the browser and on phones; the rest is where Kiln runs.

#[cfg_attr(
    not(any(target_os = "macos", target_os = "linux")),
    allow(dead_code, unused_imports)
)]
mod format;

pub use format::{DirEntry, FormatError, HEADER_LEN, Header, decode_dir, find, tile_id, unpack};

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod native;

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub use native::{Archive, ArchiveMeta, ArchiveWriter, PmtilesError, Result, TaskOut};
