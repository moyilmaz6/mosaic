use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use kiln_core::{DataSource, DataType, DatasetId, GeomKind, MAX_LAT, TERRARIUM_MAX_ZOOM};
use kiln_expr::{ExprError, Position, Registry, Transliteration, Type, Unit, Value, check_syntax};
use kiln_overture::NE_PLACE;
use tessera::Credit;

use crate::source::{
    Attribute, ColumnType, LabelGrid, LayerSource, Merge, ModelsSource, PlacedSource,
    ProfileSource, ReliefSource, Scalar, TransliterationSource, ZoomValue,
};
use crate::typed::Compiled;
use crate::{ProfileError, example, names, typed};

const MAX_ZOOM: u8 = 30;
// A path runs at most this far past its tile, so its points fit Tessera's i16 grid.
const MAX_SPACING_PX: u32 = 512;

// A native dataset's subtype and class key columns where not its type's own; a derived one reads its source's.
pub type Keys = BTreeMap<DatasetId, [Option<String>; 2]>;

// Every expression typed and every example passing; names and types are bound per store.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    pub credits: BTreeMap<DataSource, Credit>,
    pub max_zoom: u8,
    // The tags a label layer carries a name for, in manifest order.
    pub languages: Vec<String>,
    pub metadata: toml::Table,
    pub tables: Vec<Table>,
    // Shared lets in source order; a layer compiles the ones it reads.
    pub lets: Vec<(String, String)>,
    pub transliteration: Option<Arc<Transliteration>>,
    pub layers: Vec<Layer>,
    pub models: Option<Models>,
    pub relief: Option<Relief>,
}

// The layer of the models placed by coordinate, after every layer and before relief.
#[derive(Clone, Debug, PartialEq)]
pub struct Models {
    pub name: String,
    // The lowest first zoom of any entry; `[models]`'s own when there is none.
    pub min_zoom: u8,
    pub max_zoom: u8,
    // The distinct model names in first-appearance order; `PlacedModel::model` indexes them.
    pub classes: Vec<String>,
    pub placed: Vec<PlacedModel>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedModel {
    pub model: u32,
    pub at: [f64; 2],
    pub turn: f64,
    pub size: f64,
    pub min_zoom: u8,
}

// The relief layer: heights at the corners of `cells` by `cells` cells per tile, at zooms `min_zoom..=max_zoom`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Relief {
    pub name: String,
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub cells: u16,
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
    // Its datasets' sources, Natural Earth where it reads a division's joined Natural Earth columns, Köppen–Geiger where it reads climate.
    pub sources: BTreeSet<DataSource>,
    pub kind: GeomKind,
    // The static envelope: task planning and TileJSON; feature zooms only narrow it.
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub filter: Option<String>,
    pub feature_min_zoom: Option<String>,
    pub feature_max_zoom: Option<String>,
    // Label layers: an Int, smaller first.
    pub rank: Option<String>,
    pub label_grid: Option<LabelGrid>,
    // The classes in manifest order, named by the attribute `class`; a line's level is the attribute `level`.
    pub classes: Vec<String>,
    // Lines from `division_boundary.line`, labels from `division.point`: the bake adds view classes and tables.
    pub views: bool,
    // Label layers: attributes `class`, `name`, `name:<tag>` per language, then `language` and `code` when set.
    pub labels: Option<Labels>,
    // Volume layers: attributes `class`, `top`, `base`; model layers: `class`, `turn`, `size`.
    pub raised: Option<Raised>,
    pub tolerance_px: ZoomValue,
    pub min_size_px: ZoomValue,
    pub merge: Merge,
    pub smooth: Option<ZoomValue>,
    pub feature_ids: bool,
    pub lets: Vec<(String, String)>,
    pub attributes: Vec<(String, Attribute)>,
}

// A label layer's candidates: points, or from line datasets one per anchor `spacing_px` apart, a path or a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Labels {
    pub spacing_px: Option<u32>,
    pub path: bool,
}

// A layer drawn standing on the map: footprints raised into volumes, or models placed at points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Raised {
    Volumes,
    Models,
}

impl Raised {
    // The names of its two Float attributes, after `class`.
    pub const fn numbers(self) -> [&'static str; 2] {
        match self {
            Raised::Volumes => [Layer::TOP, Layer::BASE],
            Raised::Models => [Layer::TURN, Layer::SIZE],
        }
    }
}

impl Layer {
    pub const NAME: &'static str = "name";
    pub const LANGUAGE: &'static str = "language";
    pub const CODE: &'static str = "code";
    pub const TOP: &'static str = "top";
    pub const BASE: &'static str = "base";
    pub const TURN: &'static str = "turn";
    pub const SIZE: &'static str = "size";

    // The numbers expressed over the zoom (and for `CLASS_KNOBS` the class key), in the order of `knobs`.
    pub const KNOBS: [&'static str; 5] = [
        "tolerance_px",
        "min_size_px",
        "label_grid.size_px",
        "label_grid.limit",
        "smooth",
    ];

    // What a layer with views reads besides its expressions, per range of a border or per place.
    pub const VIEW_READS: [&'static str; 3] =
        ["is_disputed", "perspectives.mode", "perspectives.countries"];

    // The indexes in `KNOBS` of the numbers that may read the class and subtype; the rest read the zoom alone.
    pub const CLASS_KNOBS: [usize; 2] = [0, 1];

    pub fn knobs(&self) -> [Option<&ZoomValue>; 5] {
        let grid = self.label_grid.as_ref();
        [
            Some(&self.tolerance_px),
            Some(&self.min_size_px),
            grid.map(|g| &g.size_px),
            grid.map(|g| &g.limit),
            self.smooth.as_ref(),
        ]
    }
}

impl Profile {
    // The table the bake fills with the ids of the buildings placed models stand on.
    pub const REPLACED: &'static str = "replaced";

    pub fn load(path: &Path) -> Result<Profile, ProfileError> {
        Self::load_with(path, &Registry::builtin(), &Keys::new())
    }

    // `keys`: the columns literals compared with `subtype` and `class` are checked against.
    pub fn load_with(
        path: &Path,
        registry: &Registry,
        keys: &Keys,
    ) -> Result<Profile, ProfileError> {
        let origin = path.display().to_string();
        let text = std::fs::read_to_string(path).map_err(|source| ProfileError::Read {
            path: path.to_owned(),
            source,
        })?;
        let mut source: ProfileSource =
            toml::from_str(&text).map_err(|source| ProfileError::Parse {
                origin: origin.clone(),
                source,
            })?;
        if let Some(t) = &mut source.transliteration {
            include(t, path)?;
        }
        Profile::compile_with(source, &origin, registry, keys)
    }

    // `origin` names the source in errors: a path, or how the source was built.
    pub fn compile(source: ProfileSource, origin: &str) -> Result<Profile, ProfileError> {
        Self::compile_with(source, origin, &Registry::builtin(), &Keys::new())
    }

    // As `compile`, with the registry and keys of `load_with`.
    pub fn compile_with(
        source: ProfileSource,
        origin: &str,
        registry: &Registry,
        keys: &Keys,
    ) -> Result<Profile, ProfileError> {
        let invalid = |message: String| ProfileError::Invalid {
            origin: origin.to_owned(),
            message,
        };
        zoom("max_zoom", source.max_zoom).map_err(invalid)?;
        if source.tables.contains_key(Profile::REPLACED) {
            return Err(invalid(format!(
                "tables.{0} is refused: the bake fills the table {0} with the ids of the buildings placed models stand on",
                Profile::REPLACED
            )));
        }
        let tables: Vec<Table> = source
            .tables
            .into_iter()
            .map(|(name, entries)| Table {
                name,
                entries: entries.into_iter().collect(),
            })
            .collect();
        let shared = source.lets;
        for (name, source) in &shared {
            check_syntax(source)
                .map_err(|e| invalid(format!("let.{name}: {}", e.render(source))))?;
        }
        let languages = source.languages;
        names::check(&languages).map_err(invalid)?;
        let translit = source
            .transliteration
            .as_ref()
            .map(transliteration)
            .transpose()
            .map_err(invalid)?;
        if source.layers.iter().any(|l| l.name.is_empty()) {
            return Err(invalid("a layer has an empty name".to_owned()));
        }
        if let Some(name) = source
            .layers
            .iter()
            .enumerate()
            .find(|(i, l)| source.layers[..*i].iter().any(|o| o.name == l.name))
            .map(|(_, l)| &l.name)
        {
            return Err(invalid(format!(
                "layer {name:?} is defined twice; a tile has one layer of a name"
            )));
        }
        let models = models(
            source.models,
            source.placed,
            source.max_zoom,
            &source.layers,
            source.relief.as_ref(),
        )
        .map_err(invalid)?;
        let relief = source
            .relief
            .map(|r| relief(r, source.max_zoom, &source.layers))
            .transpose()
            .map_err(invalid)?;
        let layers = source
            .layers
            .into_iter()
            .map(|l| {
                let name = l.name.clone();
                let examples = l.examples.clone();
                layer(l, &shared)
                    .and_then(|mut layer| {
                        names::expand(&mut layer, &languages);
                        let compiled = typed::compile(
                            &tables,
                            &shared,
                            translit.as_ref(),
                            &layer,
                            registry,
                            keys,
                        )?;
                        example::check(&layer, &compiled, &examples)?;
                        layer.sources = sources(&compiled);
                        Ok(layer)
                    })
                    .map_err(|e| invalid(format!("layer {name:?}: {e}")))
            })
            .collect::<Result<Vec<Layer>, _>>()?;
        let uncredited = layers
            .iter()
            .flat_map(|l| l.sources.iter().map(move |s| (*s, l.name.as_str())))
            .chain(
                relief
                    .iter()
                    .map(|r| (DataSource::TerrainTiles, r.name.as_str())),
            )
            .find(|(s, _)| !source.credits.contains_key(s));
        if let Some((s, layer)) = uncredited {
            return Err(invalid(format!(
                "credits.{} is missing: layer {layer:?} reads it",
                s.name()
            )));
        }
        let read: BTreeSet<DataSource> = layers
            .iter()
            .flat_map(|l| l.sources.iter().copied())
            .chain(relief.iter().map(|_| DataSource::TerrainTiles))
            .collect();
        if let Some(s) = source.credits.keys().find(|s| !read.contains(s)) {
            return Err(invalid(format!(
                "credits.{} is unused: no layer reads it",
                s.name()
            )));
        }
        for (s, credit) in &source.credits {
            credit
                .check()
                .map_err(|e| invalid(format!("credits.{}: {e}", s.name())))?;
        }
        Ok(Profile {
            name: source.name,
            credits: source.credits,
            max_zoom: source.max_zoom,
            languages,
            metadata: source.metadata,
            tables,
            lets: shared,
            transliteration: translit,
            layers,
            models,
            relief,
        })
    }

    // Outputs `where`, `feature_min_zoom`, `feature_max_zoom`, `attributes.<name>` and `rank`; `replaced` fills the table `replaced`.
    pub fn unit(&self, layer: &Layer, replaced: &[String]) -> Unit {
        let translit = self.transliteration.as_ref();
        layer_unit(&self.tables, &self.lets, translit, layer, replaced)
    }

    // The layer's zoom-only numbers given as expressions, as float outputs named by `Layer::KNOBS`.
    pub fn zoom_unit(&self, layer: &Layer) -> Unit {
        let translit = self.transliteration.as_ref();
        zoom_unit(&self.tables, &self.lets, translit, layer, false)
    }

    // `Layer::CLASS_KNOBS` given as expressions, as float outputs named by `Layer::KNOBS`.
    pub fn class_unit(&self, layer: &Layer) -> Unit {
        let translit = self.transliteration.as_ref();
        zoom_unit(&self.tables, &self.lets, translit, layer, true)
    }

    // The stored names each dataset resolves against `keys`, unused lets included.
    pub fn reads(
        &self,
        registry: &Registry,
        keys: &Keys,
    ) -> Result<BTreeMap<DatasetId, BTreeSet<String>>, ProfileError> {
        let mut reads: BTreeMap<DatasetId, BTreeSet<String>> = BTreeMap::new();
        let translit = self.transliteration.as_ref();
        for layer in &self.layers {
            let compiled =
                typed::compile(&self.tables, &self.lets, translit, layer, registry, keys).map_err(
                    |e| ProfileError::Invalid {
                        origin: format!("profile {:?}", self.name),
                        message: format!("layer {:?}: {e}", layer.name),
                    },
                )?;
            for c in compiled {
                let names = reads.entry(c.dataset).or_default();
                names.extend(c.reads.into_iter().map(str::to_owned));
                if layer.views {
                    names.extend(Layer::VIEW_READS.map(str::to_owned));
                }
            }
        }
        if self.models.as_ref().is_some_and(|m| !m.placed.is_empty()) {
            reads
                .entry(DatasetId::new(DataType::Building, GeomKind::Polygon))
                .or_default();
        }
        Ok(reads)
    }

    // Under the profile key it came from, with the source line it points at.
    pub fn render(&self, layer: &Layer, e: &ExprError) -> String {
        typed::render(layer, &self.lets, e)
    }
}

pub(crate) fn layer_unit(
    tables: &[Table],
    shared: &[(String, String)],
    translit: Option<&Arc<Transliteration>>,
    layer: &Layer,
    replaced: &[String],
) -> Unit {
    let mut unit = Unit::new();
    add_common(&mut unit, tables, shared, translit, replaced);
    for (name, source) in &layer.lets {
        unit.define(name, source);
    }
    let gates = [
        ("where", Type::Bool, &layer.filter),
        ("feature_min_zoom", Type::Int, &layer.feature_min_zoom),
        ("feature_max_zoom", Type::Int, &layer.feature_max_zoom),
    ];
    for (name, ty, source) in gates {
        if let Some(source) = source {
            unit.output(name, ty, source);
        }
    }
    for (name, a) in &layer.attributes {
        let level = layer.labels.is_none() && layer.kind == GeomKind::Line && name == "level";
        let text = layer.labels.is_some()
            && (name == Layer::NAME || name == Layer::LANGUAGE || name.starts_with("name:"));
        let number = layer
            .raised
            .is_some_and(|r| r.numbers().contains(&name.as_str()));
        let name = format!("attributes.{name}");
        match a.ty {
            Some(ColumnType::F32) => unit.output(name, Type::Float, &a.expr),
            None if number => unit.output(name, Type::Float, &a.expr),
            None if level => unit.output(name, Type::Int, &a.expr),
            None if text => unit.output(name, Type::Str, &a.expr),
            None => unit.output_any(name, &a.expr),
        };
    }
    if let Some(rank) = &layer.rank {
        unit.output("rank", Type::Int, rank);
    }
    unit
}

pub(crate) fn zoom_unit(
    tables: &[Table],
    shared: &[(String, String)],
    translit: Option<&Arc<Transliteration>>,
    layer: &Layer,
    per_class: bool,
) -> Unit {
    let mut unit = Unit::new();
    add_common(&mut unit, tables, shared, translit, &[]);
    for (k, (key, value)) in Layer::KNOBS.into_iter().zip(layer.knobs()).enumerate() {
        if let Some(ZoomValue::Expr(source)) = value
            && Layer::CLASS_KNOBS.contains(&k) == per_class
        {
            unit.output(key, Type::Float, source);
        }
    }
    unit
}

fn add_common(
    unit: &mut Unit,
    tables: &[Table],
    shared: &[(String, String)],
    translit: Option<&Arc<Transliteration>>,
    replaced: &[String],
) {
    if let Some(t) = translit {
        unit.transliteration(Arc::clone(t));
    }
    for (name, source) in shared {
        unit.share(name, source);
    }
    for t in tables {
        unit.table(
            &t.name,
            t.entries.iter().map(|(k, v)| {
                let v = match v {
                    Scalar::Bool(b) => Value::Bool(*b),
                    Scalar::Int(i) => Value::Int(*i),
                    Scalar::Float(x) => Value::Float(*x),
                    Scalar::Str(s) => Value::Str(s.as_bytes()),
                };
                (k.as_str(), v)
            }),
        );
    }
    unit.table(
        Profile::REPLACED,
        replaced.iter().map(|id| (id.as_str(), Value::Bool(true))),
    );
}

fn zoom(key: &str, z: u8) -> Result<(), String> {
    if z > MAX_ZOOM {
        return Err(format!("{key} = {z} is above the maximum zoom {MAX_ZOOM}"));
    }
    Ok(())
}

fn include(t: &mut TransliterationSource, profile: &Path) -> Result<(), ProfileError> {
    let Some(file) = t.include.take() else {
        return Ok(());
    };
    let path = profile.parent().unwrap_or(Path::new("")).join(file);
    let origin = path.display().to_string();
    let text = std::fs::read_to_string(&path).map_err(|source| ProfileError::Read {
        path: path.clone(),
        source,
    })?;
    let included: TransliterationSource =
        toml::from_str(&text).map_err(|source| ProfileError::Parse {
            origin: origin.clone(),
            source,
        })?;
    let invalid = |message: String| ProfileError::Invalid {
        origin: origin.clone(),
        message,
    };
    if included.include.is_some() {
        return Err(invalid(
            "an included file cannot include another".to_owned(),
        ));
    }
    for (code, table) in included.countries {
        if t.countries.contains_key(&code) {
            return Err(invalid(format!(
                "countries.{code} is also in the profile; a name is defined once"
            )));
        }
        t.countries.insert(code, table);
    }
    for (name, table) in included.tables {
        if t.tables.contains_key(&name) {
            return Err(invalid(format!(
                "tables.{name} is also in the profile; a name is defined once"
            )));
        }
        t.tables.insert(name, table);
    }
    Ok(())
}

fn transliteration(t: &TransliterationSource) -> Result<Arc<Transliteration>, String> {
    if t.include.is_some() {
        return Err("transliteration.include needs a profile loaded from a file".to_owned());
    }
    let rules = t.tables.iter().flat_map(|(name, table)| {
        [
            (Position::Anywhere, &table.map),
            (Position::Initial, &table.initial),
            (Position::Final, &table.word_final),
        ]
        .into_iter()
        .flat_map(move |(at, keys)| {
            keys.iter()
                .map(move |(from, to)| (name.as_str(), at, from.as_str(), to.as_str()))
        })
    });
    let countries = t.countries.iter().map(|(c, t)| (c.as_str(), t.as_str()));
    Transliteration::new(rules, countries)
        .map(Arc::new)
        .map_err(|e| format!("transliteration.{e}"))
}

fn relief(r: ReliefSource, max_zoom: u8, layers: &[LayerSource]) -> Result<Relief, String> {
    if r.name.is_empty() {
        return Err("relief.name is empty".to_owned());
    }
    if layers.iter().any(|l| l.name == r.name) {
        return Err(format!(
            "relief.name = {:?} is also a layer's name; a tile has one layer of a name",
            r.name
        ));
    }
    if r.min_zoom > r.max_zoom {
        return Err(format!(
            "relief.min_zoom = {} is above relief.max_zoom = {}",
            r.min_zoom, r.max_zoom
        ));
    }
    if r.max_zoom > max_zoom {
        return Err(format!(
            "relief.max_zoom = {} is above the profile's max_zoom = {max_zoom}",
            r.max_zoom
        ));
    }
    if !r.cells.is_power_of_two() || r.cells > tessera::MAX_CELLS {
        return Err(format!(
            "relief.cells = {} must be a power of two from 1 to {}",
            r.cells,
            tessera::MAX_CELLS
        ));
    }
    let source = u32::from(r.max_zoom) + r.cells.trailing_zeros();
    if source > u32::from(TERRARIUM_MAX_ZOOM) + 8 {
        return Err(format!(
            "relief.max_zoom = {} with relief.cells = {} needs elevation at zoom {}, finer than the source's last zoom {TERRARIUM_MAX_ZOOM}",
            r.max_zoom,
            r.cells,
            source - 8
        ));
    }
    Ok(Relief {
        name: r.name,
        min_zoom: r.min_zoom,
        max_zoom: r.max_zoom,
        cells: r.cells,
    })
}

fn models(
    models: Option<ModelsSource>,
    placed: Vec<PlacedSource>,
    max_zoom: u8,
    layers: &[LayerSource],
    relief: Option<&ReliefSource>,
) -> Result<Option<Models>, String> {
    let Some(m) = models else {
        if placed.is_empty() {
            return Ok(None);
        }
        return Err("[[model]] needs [models], the layer placed models go in".to_owned());
    };
    if m.name.is_empty() {
        return Err("models.name is empty".to_owned());
    }
    if layers.iter().any(|l| l.name == m.name) {
        return Err(format!(
            "models.name = {:?} is also a layer's name; a tile has one layer of a name",
            m.name
        ));
    }
    if relief.is_some_and(|r| r.name == m.name) {
        return Err(format!(
            "models.name = {:?} is also relief.name; a tile has one layer of a name",
            m.name
        ));
    }
    if m.min_zoom > m.max_zoom {
        return Err(format!(
            "models.min_zoom = {} is above models.max_zoom = {}",
            m.min_zoom, m.max_zoom
        ));
    }
    if m.max_zoom > max_zoom {
        return Err(format!(
            "models.max_zoom = {} is above the profile's max_zoom = {max_zoom}",
            m.max_zoom
        ));
    }
    let mut classes: Vec<String> = Vec::new();
    let mut out = Vec::with_capacity(placed.len());
    for (n, p) in (1..).zip(placed) {
        let PlacedSource {
            model,
            at: [lon, lat],
            turn,
            size,
            min_zoom,
        } = p;
        if model.is_empty() {
            return Err(format!("[[model]] {n}: model is empty"));
        }
        if !(-180.0..180.0).contains(&lon) {
            return Err(format!(
                "[[model]] {n} ({model:?}): at = [{lon}, {lat}]: the longitude must be from -180 up to 180, 180 excluded"
            ));
        }
        if !(-MAX_LAT..=MAX_LAT).contains(&lat) {
            return Err(format!(
                "[[model]] {n} ({model:?}): at = [{lon}, {lat}]: the latitude must be from -{MAX_LAT} to {MAX_LAT}, where the tiles end"
            ));
        }
        if !turn.is_finite() {
            return Err(format!(
                "[[model]] {n} ({model:?}): turn = {turn} must be a finite number of degrees"
            ));
        }
        if !(1.0..=255.0).contains(&(size * f64::from(tessera::SIZE_ONE)).round()) {
            return Err(format!(
                "[[model]] {n} ({model:?}): size = {size} must be from 0.015625 to 3.984375, 1/64 to 255/64 of the model as made"
            ));
        }
        let min_zoom = min_zoom.unwrap_or(m.min_zoom);
        if min_zoom > m.max_zoom {
            return Err(format!(
                "[[model]] {n} ({model:?}): min_zoom = {min_zoom} is above models.max_zoom = {}",
                m.max_zoom
            ));
        }
        let index = match classes.iter().position(|c| *c == model) {
            Some(i) => i,
            None => {
                classes.push(model);
                classes.len() - 1
            }
        };
        out.push(PlacedModel {
            model: index as u32,
            at: [lon, lat],
            turn,
            size,
            min_zoom,
        });
    }
    Ok(Some(Models {
        name: m.name,
        min_zoom: out.iter().map(|p| p.min_zoom).min().unwrap_or(m.min_zoom),
        max_zoom: m.max_zoom,
        classes,
        placed: out,
    }))
}

fn sources(compiled: &[Compiled]) -> BTreeSet<DataSource> {
    compiled
        .iter()
        .flat_map(|c| {
            let joined = NE_PLACE.iter().any(|(n, _)| c.reads.contains(n));
            [
                Some(c.dataset.ty.data_source()),
                joined.then_some(DataSource::NaturalEarth),
                c.climate.then_some(DataSource::KoppenGeiger),
            ]
        })
        .flatten()
        .collect()
}

fn layer(l: LayerSource, shared: &[(String, String)]) -> Result<Layer, String> {
    if let Some((name, _)) = l
        .lets
        .iter()
        .find(|(n, _)| shared.iter().any(|(s, _)| s == n))
    {
        return Err(format!(
            "let.{name} is also a shared let; a name has one meaning in a profile"
        ));
    }
    zoom("min_zoom", l.min_zoom)?;
    zoom("max_zoom", l.max_zoom)?;
    if l.min_zoom > l.max_zoom {
        return Err(format!(
            "min_zoom = {} is above max_zoom = {}",
            l.min_zoom, l.max_zoom
        ));
    }
    let kind = l.from.first().map(|d| d.geom()).ok_or("from is empty")?;
    if l.from.iter().any(|d| d.geom() != kind) {
        return Err("the datasets in from must share one geometry kind".to_owned());
    }
    let raised = match (l.volumes, l.models) {
        (true, true) => {
            return Err("volumes and models: a layer is of one kind".to_owned());
        }
        (true, false) => Some(Raised::Volumes),
        (false, true) => Some(Raised::Models),
        (false, false) => None,
    };
    let what = match (kind, l.labels, raised) {
        (_, true, Some(_)) => {
            return Err("labels and volumes or models: a layer is of one kind".to_owned());
        }
        (GeomKind::Polygon, false, Some(Raised::Volumes)) => "a volume layer",
        (_, false, Some(Raised::Volumes)) => {
            return Err("a volume layer reads polygon datasets".to_owned());
        }
        (GeomKind::Point, false, Some(Raised::Models)) => "a model layer",
        (_, false, Some(Raised::Models)) => {
            return Err(
                "a model layer reads point datasets (native points and <type>.polygon.label)"
                    .to_owned(),
            );
        }
        (GeomKind::Polygon, false, None) => "a shape layer",
        (GeomKind::Line, false, None) => "a line layer",
        (GeomKind::Point, false, None) => {
            return Err(
                "a point dataset needs labels = true or models = true: Tessera draws points only as labels and models"
                    .to_owned(),
            );
        }
        (GeomKind::Polygon, true, None) => {
            return Err("a label layer reads point datasets (native points and <type>.polygon.label) or line datasets".to_owned());
        }
        (_, true, None) => "a label layer",
    };
    let line = kind == GeomKind::Line;
    let class = l
        .class
        .ok_or_else(|| format!("{what} needs class, the expression naming its class"))?;
    if l.classes.is_empty() {
        return Err(format!("{what} needs classes, the list of its classes"));
    }
    if raised != Some(Raised::Models) && l.classes.len() > tessera::MAX_CLASSES {
        return Err(format!(
            "classes lists {} classes; {what} holds at most 256",
            l.classes.len()
        ));
    }
    if let Some(c) = l
        .classes
        .iter()
        .enumerate()
        .find(|(i, c)| l.classes[..*i].contains(c))
        .map(|(_, c)| c)
    {
        return Err(format!("class {c:?} is listed twice in classes"));
    }
    if let Some((name, _)) = l.attributes.first() {
        return Err(format!(
            "attribute {name:?} is refused: {what} has class and classes, and nothing else"
        ));
    }
    if l.feature_ids {
        return Err(format!("feature_ids: {what} carries no ids of its own"));
    }
    if l.buffer_px.is_some() {
        return Err(format!("buffer_px: {what} is cut exactly at the tile edge"));
    }
    if (kind != GeomKind::Polygon || raised.is_some()) && l.merge.union() {
        return Err(match raised {
            Some(Raised::Volumes) => {
                "merge is refused on volume layers: every volume keeps its own heights".to_owned()
            }
            _ => "merge is only for shape layers".to_owned(),
        });
    }
    let numbers = [
        (
            Layer::TOP,
            &l.top,
            Raised::Volumes,
            "each volume's top in metres",
        ),
        (
            Layer::BASE,
            &l.base,
            Raised::Volumes,
            "each volume's base in metres",
        ),
        (
            Layer::TURN,
            &l.turn,
            Raised::Models,
            "each model's turn in degrees clockwise from north",
        ),
        (
            Layer::SIZE,
            &l.size,
            Raised::Models,
            "each model's size, 1.0 as made",
        ),
    ];
    for (key, value, of, meaning) in numbers {
        match (value, raised == Some(of)) {
            (None, true) => {
                return Err(format!(
                    "{what} needs {key}, the Float expression of {meaning}"
                ));
            }
            (Some(_), false) => {
                let (layer, flag) = match of {
                    Raised::Volumes => ("volume", "volumes"),
                    Raised::Models => ("model", "models"),
                };
                return Err(format!("{key} is only for {layer} layers ({flag} = true)"));
            }
            _ => {}
        }
    }
    if kind != GeomKind::Polygon && l.smooth.is_some() {
        return Err("smooth is only for shape layers".to_owned());
    }
    if (!line || l.labels) && l.level.is_some() {
        return Err("level is only for line layers".to_owned());
    }
    let label_keys = [
        ("rank", l.rank.is_some()),
        ("local_name", l.local_name.is_some()),
        ("language", l.language.is_some()),
        ("code", l.code.is_some()),
        ("label_grid", l.label_grid.is_some()),
        ("spacing_px", l.spacing_px.is_some()),
        ("path", l.path.is_some()),
    ];
    if !l.labels
        && let Some((key, _)) = label_keys.iter().find(|(_, set)| *set)
    {
        return Err(format!("{key} is only for label layers (labels = true)"));
    }
    if l.labels && !line && (l.spacing_px.is_some() || l.path.is_some()) {
        return Err("spacing_px and path are only for label layers from line datasets".to_owned());
    }
    let views = if l.labels {
        DatasetId::new(DataType::Division, GeomKind::Point)
    } else {
        DatasetId::new(DataType::DivisionBoundary, GeomKind::Line)
    };
    if l.views && ((!line && !l.labels) || l.from.iter().any(|&d| d != views)) {
        return Err(format!(
            "views = true is only for line layers from {} and label layers from {}",
            DatasetId::new(DataType::DivisionBoundary, GeomKind::Line),
            DatasetId::new(DataType::Division, GeomKind::Point)
        ));
    }
    let mut attributes = vec![(
        "class".to_owned(),
        Attribute {
            expr: class,
            ty: None,
        },
    )];
    let labels = if l.labels {
        let name = l
            .local_name
            .ok_or("a label layer needs local_name, the expression of its local name")?;
        if l.rank.is_none() {
            return Err("a label layer needs rank, an Int expression, smaller first".to_owned());
        }
        let spacing_px = match (line, l.spacing_px) {
            (true, None) => {
                return Err(
                    "a label layer from line datasets needs spacing_px, the px between its anchors"
                        .to_owned(),
                );
            }
            (true, Some(px)) if !(1..=MAX_SPACING_PX).contains(&px) => {
                return Err(format!(
                    "spacing_px = {px} must be from 1 to {MAX_SPACING_PX}"
                ));
            }
            (_, px) => px,
        };
        let expr = |expr: String| Attribute { expr, ty: None };
        attributes.push((Layer::NAME.to_owned(), expr(name)));
        attributes.extend(
            [(Layer::LANGUAGE, l.language), (Layer::CODE, l.code)]
                .into_iter()
                .filter_map(|(key, e)| Some((key.to_owned(), expr(e?)))),
        );
        Some(Labels {
            spacing_px,
            path: line && l.path.unwrap_or(true),
        })
    } else {
        None
    };
    if let Some(r) = raised {
        let exprs = match r {
            Raised::Volumes => [l.top, l.base],
            Raised::Models => [l.turn, l.size],
        };
        for (key, expr) in r.numbers().into_iter().zip(exprs) {
            let expr = expr.expect("checked above");
            attributes.push((key.to_owned(), Attribute { expr, ty: None }));
        }
    }
    if line && labels.is_none() {
        attributes.push((
            "level".to_owned(),
            Attribute {
                expr: l.level.unwrap_or_else(|| "0".to_owned()),
                ty: None,
            },
        ));
    }
    Ok(Layer {
        name: l.name,
        from: l.from,
        sources: BTreeSet::new(),
        kind,
        min_zoom: l.min_zoom,
        max_zoom: l.max_zoom,
        filter: l.filter,
        feature_min_zoom: l.feature_min_zoom,
        feature_max_zoom: l.feature_max_zoom,
        rank: l.rank,
        label_grid: l.label_grid,
        classes: l.classes,
        views: l.views,
        labels,
        raised,
        tolerance_px: l.tolerance_px,
        min_size_px: l.min_size_px,
        merge: l.merge,
        smooth: l.smooth,
        feature_ids: false,
        lets: l.lets,
        attributes,
    })
}

#[cfg(test)]
mod tests {
    use kiln_expr::Registry;

    use super::*;
    use crate::Builder;

    fn models(name: &str, min_zoom: u8, max_zoom: u8) -> ModelsSource {
        ModelsSource {
            name: name.to_owned(),
            min_zoom,
            max_zoom,
        }
    }

    fn placed(model: &str, at: [f64; 2], turn: f64, size: f64) -> PlacedSource {
        PlacedSource {
            model: model.to_owned(),
            at,
            turn,
            size,
            min_zoom: None,
        }
    }

    fn base() -> Builder {
        Profile::builder("test").models(models("models", 14, 15))
    }

    fn refusal(b: Builder) -> String {
        match b.compile(&Registry::builtin()) {
            Err(ProfileError::Invalid { message, .. }) => message,
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    // Every refusal of [models], [[model]] and the table replaced keeps its wording.
    #[test]
    fn refusals() {
        let colosseum = [12.4922, 41.8902];
        let cases = [
            (
                base().table("replaced", [("a", true)]),
                "tables.replaced is refused: the bake fills the table replaced with the ids of the buildings placed models stand on".to_owned(),
            ),
            (
                Profile::builder("test").model(placed("tree", colosseum, 0.0, 1.0)),
                "[[model]] needs [models], the layer placed models go in".to_owned(),
            ),
            (
                Profile::builder("test").models(models("", 14, 15)),
                "models.name is empty".to_owned(),
            ),
            (
                base().layer(LayerSource::new(
                    "models",
                    [DatasetId::new(DataType::Building, GeomKind::Polygon)],
                )),
                "models.name = \"models\" is also a layer's name; a tile has one layer of a name"
                    .to_owned(),
            ),
            (
                base().relief(ReliefSource {
                    name: "models".to_owned(),
                    min_zoom: 0,
                    max_zoom: 10,
                    cells: 256,
                }),
                "models.name = \"models\" is also relief.name; a tile has one layer of a name"
                    .to_owned(),
            ),
            (
                Profile::builder("test").models(models("models", 15, 14)),
                "models.min_zoom = 15 is above models.max_zoom = 14".to_owned(),
            ),
            (
                Profile::builder("test").models(models("models", 14, 16)),
                "models.max_zoom = 16 is above the profile's max_zoom = 15".to_owned(),
            ),
            (
                base().model(placed("", colosseum, 0.0, 1.0)),
                "[[model]] 1: model is empty".to_owned(),
            ),
            (
                base()
                    .model(placed("tree", colosseum, 0.0, 1.0))
                    .model(placed("tree", [180.0, 0.0], 0.0, 1.0)),
                "[[model]] 2 (\"tree\"): at = [180, 0]: the longitude must be from -180 up to 180, 180 excluded".to_owned(),
            ),
            (
                base().model(placed("tree", [0.0, 86.0], 0.0, 1.0)),
                format!(
                    "[[model]] 1 (\"tree\"): at = [0, 86]: the latitude must be from -{MAX_LAT} to {MAX_LAT}, where the tiles end"
                ),
            ),
            (
                base().model(placed("tree", colosseum, f64::NAN, 1.0)),
                "[[model]] 1 (\"tree\"): turn = NaN must be a finite number of degrees".to_owned(),
            ),
            (
                base().model(placed("tree", colosseum, 0.0, 4.0)),
                "[[model]] 1 (\"tree\"): size = 4 must be from 0.015625 to 3.984375, 1/64 to 255/64 of the model as made".to_owned(),
            ),
            (
                base().model(placed("tree", colosseum, 0.0, 0.0)),
                "[[model]] 1 (\"tree\"): size = 0 must be from 0.015625 to 3.984375, 1/64 to 255/64 of the model as made".to_owned(),
            ),
        ];
        for (b, expected) in cases {
            assert_eq!(refusal(b), expected);
        }
    }

    #[test]
    fn a_placed_model_may_start_below_models_min_zoom_but_not_past_its_max() {
        // The models layer's first zoom is its earliest landmark's, or the bake skips the zooms that landmark asks for.
        let colosseum = [12.4922, 41.8902];
        let from = |min_zoom: u8| PlacedSource {
            min_zoom: Some(min_zoom),
            ..placed("colosseum", colosseum, 0.0, 1.0)
        };
        assert_eq!(
            refusal(base().model(from(16))),
            "[[model]] 1 (\"colosseum\"): min_zoom = 16 is above models.max_zoom = 15"
        );
        let profile = base()
            .model(placed("pantheon", colosseum, 0.0, 1.0))
            .model(from(12))
            .model(from(13))
            .compile(&Registry::builtin())
            .unwrap();
        let models = profile.models.unwrap();
        assert_eq!(models.min_zoom, 12);
        let zooms: Vec<u8> = models.placed.iter().map(|p| p.min_zoom).collect();
        assert_eq!(zooms, [14, 12, 13]);
        let profile = base()
            .model(placed("pantheon", colosseum, 0.0, 1.0))
            .compile(&Registry::builtin())
            .unwrap();
        assert_eq!(profile.models.unwrap().min_zoom, 14);
    }

    #[test]
    fn tree_table_mistakes_are_refused_at_load_with_table_and_key() {
        // Each of these used to pass the load and fail mid-bake on a tile, naming neither the table nor the key.
        let region = |skip: &str, af: &str| -> Vec<(&str, String)> {
            let entries = kiln_core::KOPPEN.iter().filter(|k| **k != skip).map(|&k| {
                let region = match k {
                    "Af" => af,
                    _ if k.starts_with('A') => "warm",
                    _ => "cold",
                };
                (k, region.to_owned())
            });
            entries.collect()
        };
        let trees = |region: Vec<(&str, String)>, warm: &str, cold: &str| {
            let land = DatasetId::new(DataType::Land, GeomKind::Point);
            Profile::builder("test")
                .credit(
                    DataSource::Overture,
                    "© Overture",
                    "https://overturemaps.org",
                )
                .credit(
                    DataSource::KoppenGeiger,
                    "Beck et al. (2023)",
                    "https://doi.org",
                )
                .table("region", region)
                .table("mix", [("warm", warm), ("cold", cold)])
                .layer(
                    LayerSource::new("trees", [land])
                        .class("choose(mix[region[climate]], hash(id))", ["a", "b"])
                        .models("0.0", "1.0"),
                )
        };
        assert!(
            trees(region("", "warm"), "a 1, b 1", "b 1")
                .compile(&Registry::builtin())
                .is_ok()
        );
        let cases = [
            (
                trees(region("ET", "warm"), "a 1, b 1", "b 1"),
                "layer \"trees\": tables.region is indexed by climate and has no key \"ET\"; it needs all 30 Köppen–Geiger symbols",
            ),
            (
                trees(region("", "wram"), "a 1, b 1", "b 1"),
                "layer \"trees\": tables.region.Af = \"wram\" is not a key of tables.mix, which it indexes",
            ),
            (
                trees(region("", "warm"), "a 1, c 1", "b 1"),
                "layer \"trees\": tables.mix.warm: \"c\" is not in classes",
            ),
            (
                trees(region("", "warm"), "a 1, b 1", "b"),
                "layer \"trees\": tables.mix.cold = \"b\" is not a mix \"kind weight, …\" of positive weights",
            ),
        ];
        for (b, expected) in cases {
            assert_eq!(refusal(b), expected);
        }
    }
}
