use serde::{Deserialize, Serialize};

use crate::Error;

pub const VERSION: u32 = 1;
pub const GRID: u16 = 8192;
pub const MAX_CLASSES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Shapes,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerInfo {
    pub name: String,
    pub kind: Kind,
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub classes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub stamp: u64,
    pub grid: u32,
    pub layers: Vec<LayerInfo>,
}

#[derive(Deserialize)]
struct Probe {
    version: u32,
}

impl Manifest {
    pub fn new(stamp: u64, layers: Vec<LayerInfo>) -> Manifest {
        Manifest {
            version: VERSION,
            stamp,
            grid: u32::from(GRID),
            layers,
        }
    }

    pub fn to_json(&self) -> Result<Vec<u8>, Error> {
        Ok(serde_json::to_vec(self)?)
    }

    // Refuses a version other than `VERSION` before reading on, and a layer with over `MAX_CLASSES` classes or no zooms.
    pub fn from_json(bytes: &[u8]) -> Result<Manifest, Error> {
        let probe: Probe = serde_json::from_slice(bytes)?;
        if probe.version != VERSION {
            return Err(Error::Version {
                found: probe.version,
                expected: VERSION,
            });
        }
        let manifest: Manifest = serde_json::from_slice(bytes)?;
        if manifest.grid != u32::from(GRID) {
            return Err(Error::ManifestGrid {
                found: manifest.grid,
                expected: u32::from(GRID),
            });
        }
        for l in &manifest.layers {
            if l.classes.len() > MAX_CLASSES || l.min_zoom > l.max_zoom {
                return Err(Error::ManifestLayer {
                    layer: l.name.clone(),
                    classes: l.classes.len(),
                    min_zoom: l.min_zoom,
                    max_zoom: l.max_zoom,
                });
            }
        }
        Ok(manifest)
    }
}
