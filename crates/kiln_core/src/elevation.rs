use std::path::{Path, PathBuf};

use crate::Node;

// The last zoom of the elevation source, AWS Terrain Tiles.
pub const TERRARIUM_MAX_ZOOM: u8 = 15;

// The zoom of the elevation files a feature's altitude is read from: about 2.4 km a pixel at the equator, a regional height; 4,096 files hold the planet.
pub const ALTITUDE_ZOOM: u8 = 6;

// Where a fetched elevation tile is kept: `dir/{z}/{x}/{y}.png`.
pub fn elevation_file(dir: &Path, tile: Node) -> PathBuf {
    dir.join(tile.z.to_string())
        .join(tile.x.to_string())
        .join(format!("{}.png", tile.y))
}
