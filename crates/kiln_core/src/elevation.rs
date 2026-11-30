use std::path::{Path, PathBuf};

use crate::Node;

// The last zoom of the elevation source, AWS Terrain Tiles.
pub const TERRARIUM_MAX_ZOOM: u8 = 15;

// Where a fetched elevation tile is kept: `dir/{z}/{x}/{y}.png`.
pub fn elevation_file(dir: &Path, tile: Node) -> PathBuf {
    dir.join(tile.z.to_string())
        .join(tile.x.to_string())
        .join(format!("{}.png", tile.y))
}
