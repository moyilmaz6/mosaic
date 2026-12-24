use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Error;

pub const VERSION: u32 = 9;
// A height step of a volume, in metres.
pub const HEIGHT_STEP_M: f32 = 0.1;
// The `size` of a model drawn as it is.
pub const SIZE_ONE: u16 = 64;
pub const MAX_LANGUAGES: usize = 255;
pub const GRID: u16 = 8192;
// The most classes a layer has; a model layer names any number of models.
pub const MAX_CLASSES: usize = 256;
// The most cells a relief tile's edge has.
pub const MAX_CELLS: u16 = 256;
// A path reaches `spacing_px` past its anchor, which lies in the tile, and its points are `i16`.
pub const MAX_SPACING_PX: u16 = (i16::MAX as u16 + 1 - GRID) / (GRID / 256);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Shapes,
    Lines,
    Labels,
    Volumes,
    Models,
    Relief,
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
    // Label layers with path candidates: the anchor spacing in pixels of a 256-pixel tile, at every zoom.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing_px: Option<u16>,
    // Relief layers only: the cells along a tile's edge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cells: Option<u16>,
}

// The posts along a relief grid's side: the cells, a post at each end, and one apron post beyond each.
pub fn relief_side(cells: u16) -> usize {
    usize::from(cells) + 3
}

// `spacing_px` at the equator, halving each zoom, so every anchor of a zoom is one of the next's.
pub fn anchor_every(spacing_px: u32, z: u8) -> u64 {
    let px = u64::from(spacing_px);
    match 20u8.checked_sub(z) {
        Some(up) => px << up,
        None => (px >> (z - 20)).max(1),
    }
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
    // The profile's language tags; a label layer has one text column per entry.
    pub languages: Vec<String>,
    // One per source the bake used.
    pub credits: Vec<Credit>,
    // The deepest zoom outside every detail box.
    pub base_zoom: u8,
    pub detail: Vec<Detail>,
}

// A box baked deeper than `base_zoom`, from its first zoom to `max_zoom`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Detail {
    pub r#box: TileBox,
    pub max_zoom: u8,
}

// The tiles x0..=x1, y0..=y1 of zoom `zoom`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileBox {
    pub zoom: u8,
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
}

impl TileBox {
    // Whether tile z/x/y lies in the box; a tile above the box's zoom never does.
    pub fn holds(&self, z: u8, x: u32, y: u32) -> bool {
        let Some(up) = z.checked_sub(self.zoom).filter(|&up| up < 32) else {
            return false;
        };
        let (x, y) = (x >> up, y >> up);
        (self.x0..=self.x1).contains(&x) && (self.y0..=self.y1).contains(&y)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credit {
    pub text: String,
    pub link: String,
}

impl Credit {
    // Refuses an empty text or a link that is not https.
    pub fn check(&self) -> Result<(), Error> {
        if self.text.trim().is_empty() || !self.link.starts_with("https://") {
            return Err(Error::ManifestCredit {
                text: self.text.clone(),
                link: self.link.clone(),
            });
        }
        Ok(())
    }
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
            base_zoom: layers.iter().map(|l| l.max_zoom).max().unwrap_or(0),
            layers,
            views: Views::new(),
            languages: Vec::new(),
            credits: Vec::new(),
            detail: Vec::new(),
        }
    }

    // The deepest zoom baked over tile z/x/y: its detail box's, else `base_zoom`.
    pub fn deepest(&self, z: u8, x: u32, y: u32) -> u8 {
        self.detail
            .iter()
            .find(|d| d.r#box.holds(z, x, y))
            .map_or(self.base_zoom, |d| d.max_zoom)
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
        if self.languages.len() > MAX_LANGUAGES {
            return Err(Error::ManifestLanguages {
                found: self.languages.len(),
            });
        }
        for c in &self.credits {
            c.check()?;
        }
        for l in &self.layers {
            if (l.kind != Kind::Models && l.classes.len() > MAX_CLASSES) || l.min_zoom > l.max_zoom
            {
                return Err(Error::ManifestLayer {
                    layer: l.name.clone(),
                    classes: l.classes.len(),
                    min_zoom: l.min_zoom,
                    max_zoom: l.max_zoom,
                });
            }
            if let Some(px) = l.spacing_px
                && (l.kind != Kind::Labels || !(1..=MAX_SPACING_PX).contains(&px))
            {
                return Err(Error::ManifestSpacing {
                    layer: l.name.clone(),
                    spacing_px: px,
                });
            }
            let cells_ok = match l.kind {
                Kind::Relief => {
                    l.classes.is_empty()
                        && l.cells
                            .is_some_and(|c| c.is_power_of_two() && c <= MAX_CELLS)
                }
                _ => l.cells.is_none(),
            };
            if !cells_ok {
                return Err(Error::ManifestCells {
                    layer: l.name.clone(),
                    cells: l.cells,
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
    // The layer's cells, refused unless this is a relief layer with a valid count.
    pub(crate) fn relief_cells(&self) -> Result<u16, Error> {
        match self.cells {
            Some(c) if self.kind == Kind::Relief && c.is_power_of_two() && c <= MAX_CELLS => Ok(c),
            cells => Err(Error::ManifestCells {
                layer: self.name.clone(),
                cells,
            }),
        }
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: &str = "country|accepted_by|IN";

    fn good() -> Manifest {
        let mut m = Manifest::new(
            1,
            vec![LayerInfo {
                name: "borders".to_owned(),
                kind: Kind::Lines,
                min_zoom: 0,
                max_zoom: 6,
                classes: ["country", "country_disputed", VIEW]
                    .map(str::to_owned)
                    .into(),
                disputed: [(VIEW.to_owned(), "country_disputed".to_owned())].into(),
                spacing_px: None,
                cells: None,
            }],
        );
        let table = [(VIEW.to_owned(), Some("country".to_owned()))].into();
        m.views = [("IN".to_owned(), [("borders".to_owned(), table)].into())].into();
        m.credits = vec![Credit {
            text: "© Overture Maps Foundation".to_owned(),
            link: "https://overturemaps.org".to_owned(),
        }];
        m
    }

    fn refused(m: &Manifest) -> Error {
        let err = m.to_json().expect_err("a bad manifest is never written");
        let bytes = serde_json::to_vec(m).unwrap();
        assert!(Manifest::from_json(&bytes).is_err(), "nor read");
        err
    }

    #[test]
    fn manifest_refuses_bad_views_and_credits() {
        let bytes = good().to_json().unwrap();
        assert_eq!(Manifest::from_json(&bytes).unwrap(), good());

        let mut m = good();
        m.layers[0]
            .disputed
            .insert("region|accepted_by|IN".to_owned(), "country".to_owned());
        assert!(matches!(refused(&m), Error::ViewClass { .. }));

        let mut m = good();
        m.layers[0]
            .disputed
            .insert(VIEW.to_owned(), "lake".to_owned());
        assert!(matches!(refused(&m), Error::ViewTarget { .. }));

        let mut m = good();
        m.views
            .get_mut("IN")
            .unwrap()
            .get_mut("borders")
            .unwrap()
            .clear();
        assert!(matches!(refused(&m), Error::ViewEntries { .. }));

        let mut m = good();
        let table = [(VIEW.to_owned(), None)].into();
        m.views.insert("PK".to_owned(), BTreeMap::new());
        assert!(matches!(refused(&m), Error::ViewEntries { .. }));
        m.views
            .insert("PK".to_owned(), [("borders".to_owned(), table)].into());
        assert!(m.to_json().is_ok());

        let mut m = good();
        m.layers[0]
            .disputed
            .insert(VIEW.to_owned(), VIEW.to_owned());
        assert!(matches!(refused(&m), Error::ViewTarget { .. }));

        let mut m = good();
        let shows = m.views.get_mut("IN").unwrap().get_mut("borders").unwrap();
        shows.insert(VIEW.to_owned(), Some(VIEW.to_owned()));
        assert!(matches!(refused(&m), Error::ViewShows { .. }));

        let mut m = good();
        m.layers[0]
            .classes
            .extend((0..253).map(|i| format!("c{i}")));
        assert!(m.to_json().is_ok());
        m.layers[0].classes.push("c253".to_owned());
        assert!(matches!(
            refused(&m),
            Error::ManifestLayer { classes: 257, .. }
        ));

        let mut m = good();
        m.credits[0].text.clear();
        assert!(matches!(refused(&m), Error::ManifestCredit { .. }));

        let mut m = good();
        m.credits[0].link = "javascript:alert(1)".to_owned();
        assert!(matches!(refused(&m), Error::ManifestCredit { .. }));
    }

    #[test]
    fn manifest_class_limit_holds_for_shapes_but_not_models() {
        // A model layer's four-byte index lifts the 256-class limit for it alone.
        let layer = |kind: Kind, classes: usize| LayerInfo {
            name: "layer".to_owned(),
            kind,
            min_zoom: 0,
            max_zoom: 15,
            classes: (0..classes).map(|i| format!("c{i}")).collect(),
            disputed: BTreeMap::new(),
            spacing_px: None,
            cells: None,
        };
        let models = Manifest::new(1, vec![layer(Kind::Models, 300)]);
        let bytes = models.to_json().unwrap();
        assert_eq!(Manifest::from_json(&bytes).unwrap(), models);
        let shapes = Manifest::new(1, vec![layer(Kind::Shapes, 257)]);
        assert!(matches!(
            refused(&shapes),
            Error::ManifestLayer { classes: 257, .. }
        ));
    }
}
