use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Error;

pub const VERSION: u32 = 2;
pub const GRID: u16 = 8192;
pub const MAX_CLASSES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Shapes,
    Lines,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerInfo {
    pub name: String,
    pub kind: Kind,
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub classes: Vec<String>,
    // View class name to the class it shows as with no view.
    pub disputed: BTreeMap<String, String>,
}

// Country code, then layer name, then view class, to the class it shows as; `None` is not drawn.
pub type Views = BTreeMap<String, BTreeMap<String, BTreeMap<String, Option<String>>>>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub stamp: u64,
    pub grid: u32,
    pub layers: Vec<LayerInfo>,
    pub views: Views,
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
            views: Views::new(),
        }
    }

    // Runs the checks `from_json` runs, so a refused manifest is never written.
    pub fn to_json(&self) -> Result<Vec<u8>, Error> {
        self.check()?;
        Ok(serde_json::to_vec(self)?)
    }

    // Refuses a version other than `VERSION` before reading on, then a bad layer or view table.
    pub fn from_json(bytes: &[u8]) -> Result<Manifest, Error> {
        let probe: Probe = serde_json::from_slice(bytes)?;
        if probe.version != VERSION {
            return Err(Error::Version {
                found: probe.version,
                expected: VERSION,
            });
        }
        let manifest: Manifest = serde_json::from_slice(bytes)?;
        manifest.check()?;
        Ok(manifest)
    }

    fn check(&self) -> Result<(), Error> {
        if self.grid != u32::from(GRID) {
            return Err(Error::ManifestGrid {
                found: self.grid,
                expected: u32::from(GRID),
            });
        }
        for l in &self.layers {
            if l.classes.len() > MAX_CLASSES || l.min_zoom > l.max_zoom {
                return Err(Error::ManifestLayer {
                    layer: l.name.clone(),
                    classes: l.classes.len(),
                    min_zoom: l.min_zoom,
                    max_zoom: l.max_zoom,
                });
            }
            for (view, target) in &l.disputed {
                if !l.classes.contains(view) {
                    return Err(Error::ViewClass {
                        layer: l.name.clone(),
                        class: view.clone(),
                    });
                }
                if !l.is_plain(target) {
                    return Err(Error::ViewTarget {
                        layer: l.name.clone(),
                        view: view.clone(),
                        target: target.clone(),
                    });
                }
            }
        }
        for (country, tables) in &self.views {
            for name in tables.keys() {
                if !self
                    .layers
                    .iter()
                    .any(|l| &l.name == name && !l.disputed.is_empty())
                {
                    return Err(Error::ViewLayer {
                        country: country.clone(),
                        layer: name.clone(),
                    });
                }
            }
            for l in self.layers.iter().filter(|l| !l.disputed.is_empty()) {
                l.check_table(country, tables.get(&l.name))?;
            }
        }
        Ok(())
    }
}

impl LayerInfo {
    fn is_plain(&self, class: &String) -> bool {
        self.classes.contains(class) && !self.disputed.contains_key(class)
    }

    fn check_table(
        &self,
        country: &str,
        table: Option<&BTreeMap<String, Option<String>>>,
    ) -> Result<(), Error> {
        let entries = |class: &String| Error::ViewEntries {
            country: country.to_owned(),
            layer: self.name.clone(),
            class: class.clone(),
        };
        let empty = BTreeMap::new();
        let table = table.unwrap_or(&empty);
        if let Some(class) = self.disputed.keys().find(|v| !table.contains_key(*v)) {
            return Err(entries(class));
        }
        if let Some(class) = table.keys().find(|v| !self.disputed.contains_key(*v)) {
            return Err(entries(class));
        }
        for (view, target) in table {
            if let Some(target) = target
                && !self.is_plain(target)
            {
                return Err(Error::ViewShows {
                    country: country.to_owned(),
                    layer: self.name.clone(),
                    view: view.clone(),
                    target: target.clone(),
                });
            }
        }
        Ok(())
    }
}
