use std::path::{Path, PathBuf};

use crate::Node;

pub const TERRARIUM_MAX_ZOOM: u8 = 15;

pub const ALTITUDE_ZOOM: u8 = 6;

pub fn elevation_file(dir: &Path, tile: Node) -> PathBuf {
    dir.join(tile.z.to_string())
        .join(tile.x.to_string())
        .join(format!("{}.png", tile.y))
}
