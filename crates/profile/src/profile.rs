use std::path::Path;

use kiln_core::{DatasetId, GeomKind};

use crate::ProfileError;
use crate::source::{LabelGrid, LayerSource, Scalar, Source, ZoomValue};

const MAX_ZOOM: u8 = 30;

// A checked profile: shapes valid and every expression parsed; names and types are bound per store.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    pub attribution: String,
    pub extent: u32,
    pub max_zoom: u8,
    pub metadata: toml::Table,
    pub tables: Vec<Table>,
    pub layers: Vec<Layer>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub name: String,
    pub entries: Vec<(String, Scalar)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub name: String,
    pub from: Vec<DatasetId>,
    pub kind: GeomKind,
    // The static envelope: task planning and TileJSON; feature zooms only narrow it.
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub filter: Option<String>,
    pub feature_min_zoom: Option<String>,
    pub feature_max_zoom: Option<String>,
    pub sort: Option<Sort>,
    pub label_grid: Option<LabelGrid>,
    // None on point layers, which take no buffer.
    pub buffer_px: Option<ZoomValue>,
    pub tolerance_px: ZoomValue,
    pub min_size_px: ZoomValue,
    pub merge: bool,
    pub feature_ids: bool,
    pub lets: Vec<(String, String)>,
    pub attributes: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sort {
    pub expr: String,
    pub descending: bool,
}

impl Profile {
    pub const DEFAULT_TOML: &'static str = include_str!("../defaults/profile.toml");

    // The file at `path` replaces the embedded default as a whole.
    pub fn load(path: Option<&Path>) -> Result<Profile, ProfileError> {
        let (origin, text) = match path {
            None => (
                "<embedded default>".to_owned(),
                Self::DEFAULT_TOML.to_owned(),
            ),
            Some(path) => std::fs::read_to_string(path)
                .map(|text| (path.display().to_string(), text))
                .map_err(|source| ProfileError::Read {
                    path: path.to_owned(),
                    source,
                })?,
        };
        let source: Source = toml::from_str(&text).map_err(|source| ProfileError::Parse {
            origin: origin.clone(),
            source,
        })?;
        Profile::compile(source, &origin)
    }

    // `origin` names the source in errors: a path, or how the source was built.
    pub fn compile(source: Source, origin: &str) -> Result<Profile, ProfileError> {
        let invalid = |message: String| ProfileError::Invalid {
            origin: origin.to_owned(),
            message,
        };
        zoom("max_zoom", source.max_zoom).map_err(invalid)?;
        let layers = source
            .layers
            .into_iter()
            .map(|l| {
                let name = l.name.clone();
                layer(l).map_err(|e| invalid(format!("layer {name:?}: {e}")))
            })
            .collect::<Result<_, _>>()?;
        Ok(Profile {
            name: source.name,
            attribution: source.attribution,
            extent: source.extent,
            max_zoom: source.max_zoom,
            metadata: source.metadata,
            tables: source
                .tables
                .into_iter()
                .map(|(name, entries)| Table {
                    name,
                    entries: entries.into_iter().collect(),
                })
                .collect(),
            layers,
        })
    }
}

fn zoom(key: &str, z: u8) -> Result<(), String> {
    if z > MAX_ZOOM {
        return Err(format!("{key} = {z} is above the maximum zoom {MAX_ZOOM}"));
    }
    Ok(())
}

fn syntax(key: &str, source: &str) -> Result<(), String> {
    kiln_expr::check_syntax(source).map_err(|e| format!("{key}: {e}"))
}

fn zoom_value(key: &str, value: &ZoomValue) -> Result<(), String> {
    match value {
        ZoomValue::Number(_) => Ok(()),
        ZoomValue::Expr(source) => syntax(key, source),
    }
}

fn layer(l: LayerSource) -> Result<Layer, String> {
    zoom("min_zoom", l.min_zoom)?;
    zoom("max_zoom", l.max_zoom)?;
    if l.min_zoom > l.max_zoom {
        return Err(format!(
            "min_zoom = {} is above max_zoom = {}",
            l.min_zoom, l.max_zoom
        ));
    }
    let kind = l.from.first().map(|d| d.kind).ok_or("from is empty")?;
    if l.from.iter().any(|d| d.kind != kind) {
        return Err("the datasets in from must share one geometry kind".to_owned());
    }
    if l.merge && kind != GeomKind::Polygon {
        return Err("merge is only for polygon layers".to_owned());
    }
    if l.feature_ids && l.merge {
        return Err("feature_ids is not allowed on a merged layer: one tile feature there is the union of several source features".to_owned());
    }
    if l.feature_ids && kind == GeomKind::Line {
        return Err("feature_ids is not allowed in a line layer: one tile feature there is a span of a stroke joined from several source features".to_owned());
    }
    if l.label_grid.is_some() && kind != GeomKind::Point {
        return Err("label_grid is only for point layers".to_owned());
    }
    if l.buffer_px.is_none() && kind != GeomKind::Point {
        return Err("buffer_px is required in line and polygon layers".to_owned());
    }
    let exprs = [
        ("where", &l.filter),
        ("feature_min_zoom", &l.feature_min_zoom),
        ("feature_max_zoom", &l.feature_max_zoom),
    ];
    for (key, source) in exprs {
        if let Some(source) = source {
            syntax(key, source)?;
        }
    }
    let sort = l.sort.map(|s| match s.trim_start().strip_prefix('-') {
        Some(rest) => Sort {
            expr: rest.to_owned(),
            descending: true,
        },
        None => Sort {
            expr: s,
            descending: false,
        },
    });
    if let Some(s) = &sort {
        syntax("sort", &s.expr)?;
    }
    if let Some(b) = &l.buffer_px {
        zoom_value("buffer_px", b)?;
    }
    zoom_value("tolerance_px", &l.tolerance_px)?;
    zoom_value("min_size_px", &l.min_size_px)?;
    if let Some(g) = &l.label_grid {
        zoom_value("label_grid.size_px", &g.size_px)?;
        zoom_value("label_grid.limit", &g.limit)?;
    }
    for (name, source) in &l.lets {
        syntax(&format!("let.{name}"), source)?;
    }
    for (name, source) in &l.attributes {
        syntax(&format!("attributes.{name}"), source)?;
    }
    Ok(Layer {
        name: l.name,
        from: l.from,
        kind,
        min_zoom: l.min_zoom,
        max_zoom: l.max_zoom,
        filter: l.filter,
        feature_min_zoom: l.feature_min_zoom,
        feature_max_zoom: l.feature_max_zoom,
        sort,
        label_grid: l.label_grid,
        buffer_px: l.buffer_px,
        tolerance_px: l.tolerance_px,
        min_size_px: l.min_size_px,
        merge: l.merge,
        feature_ids: l.feature_ids,
        lets: l.lets,
        attributes: l.attributes,
    })
}
