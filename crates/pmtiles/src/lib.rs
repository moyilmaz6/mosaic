// PMTiles v3 of Tessera tiles: `format` reads plain bytes, also in the browser; the rest is native.

// The writer's half is unused in the browser.
#[cfg_attr(target_arch = "wasm32", allow(dead_code, unused_imports))]
mod format;

pub use format::{DirEntry, FormatError, HEADER_LEN, Header, decode_dir, find, tile_id, unpack};

#[cfg(not(target_arch = "wasm32"))]
mod native;

#[cfg(not(target_arch = "wasm32"))]
pub use native::{Archive, ArchiveMeta, ArchiveWriter, PmtilesError, Result, TaskOut};
