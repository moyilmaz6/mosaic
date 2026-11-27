use std::collections::{BTreeMap, HashSet};

use serde::Deserialize;
use tessera::Manifest;

#[derive(Debug, thiserror::Error)]
pub enum StyleError {
    #[error("{0}")]
    Toml(#[from] toml::de::Error),
    #[error("layer {0} is in the style twice")]
    Twice(String),
    #[error("the tileset's layer {0} is not in the style")]
    MissingLayer(String),
    #[error("layer {layer}: class {class} has no fill")]
    MissingClass { layer: String, class: String },
}

pub(crate) type Rgb = [u8; 3];

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(try_from = "String")]
pub(crate) struct Colour(pub Rgb);

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(try_from = "String")]
struct Fill(Option<Rgb>);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LayerFile {
    name: String,
    fill: BTreeMap<String, Fill>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Style {
    pub space: Colour,
    pub globe: Colour,
    pub north_cap: Colour,
    pub south_cap: Colour,
    #[serde(default)]
    layer: Vec<LayerFile>,
}

pub(crate) struct LayerLook {
    pub layer: u16,
    pub fills: Vec<Option<Rgb>>,
}

impl Style {
    pub(crate) fn parse(text: &str) -> Result<Style, StyleError> {
        let style: Style = toml::from_str(text)?;
        let mut names = HashSet::new();
        if let Some(twice) = style.layer.iter().find(|l| !names.insert(l.name.as_str())) {
            return Err(StyleError::Twice(twice.name.clone()));
        }
        Ok(style)
    }

    pub(crate) fn check(&self, manifest: &Manifest) -> Result<Vec<LayerLook>, StyleError> {
        if let Some(missing) = manifest
            .layers
            .iter()
            .find(|info| !self.layer.iter().any(|l| l.name == info.name))
        {
            return Err(StyleError::MissingLayer(missing.name.clone()));
        }
        let mut out = Vec::new();
        for file in &self.layer {
            let Some(index) = manifest.layers.iter().position(|l| l.name == file.name) else {
                continue;
            };
            let info = &manifest.layers[index];
            let fills = info
                .classes
                .iter()
                .map(|class| {
                    file.fill
                        .get(class)
                        .map(|f| f.0)
                        .ok_or_else(|| StyleError::MissingClass {
                            layer: info.name.clone(),
                            class: class.clone(),
                        })
                })
                .collect::<Result<_, _>>()?;
            out.push(LayerLook {
                layer: index as u16,
                fills,
            });
        }
        Ok(out)
    }
}

impl TryFrom<String> for Colour {
    type Error = String;
    fn try_from(text: String) -> Result<Colour, String> {
        hex(&text)
            .map(Colour)
            .ok_or_else(|| format!("{text:?} is not a colour \"#rrggbb\""))
    }
}

impl TryFrom<String> for Fill {
    type Error = String;
    fn try_from(text: String) -> Result<Fill, String> {
        if text == "hidden" {
            return Ok(Fill(None));
        }
        hex(&text)
            .map(|c| Fill(Some(c)))
            .ok_or_else(|| format!("{text:?} is neither a colour \"#rrggbb\" nor \"hidden\""))
    }
}

fn hex(text: &str) -> Option<Rgb> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let at = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([at(0)?, at(2)?, at(4)?])
}
