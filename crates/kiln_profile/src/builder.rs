use kiln_core::{DataSource, DatasetId};
use kiln_expr::Registry;
use tessera::Credit;

use crate::source::{
    Attribute, ColumnType, ExampleSource, LabelGrid, LayerSource, Merge, ModelsSource,
    PlacedSource, ProfileSource, ReliefSource, Scalar, TransliterationSource, ZoomValue,
};
use crate::{Keys, Profile, ProfileError};

impl Profile {
    // A Rust front end for the same `ProfileSource` the TOML loader produces.
    pub fn builder(name: impl Into<String>) -> Builder {
        Builder {
            source: ProfileSource {
                name: name.into(),
                credits: Default::default(),
                max_zoom: 15,
                languages: Vec::new(),
                metadata: toml::Table::new(),
                tables: Default::default(),
                lets: Vec::new(),
                transliteration: None,
                relief: None,
                models: None,
                layers: Vec::new(),
                placed: Vec::new(),
            },
        }
    }
}

#[derive(Clone, Debug)]
pub struct Builder {
    source: ProfileSource,
}

impl Builder {
    pub fn credit(
        mut self,
        source: DataSource,
        text: impl Into<String>,
        link: impl Into<String>,
    ) -> Self {
        let (text, link) = (text.into(), link.into());
        self.source.credits.insert(source, Credit { text, link });
        self
    }

    pub fn max_zoom(mut self, zoom: u8) -> Self {
        self.source.max_zoom = zoom;
        self
    }

    pub fn metadata(mut self, key: impl Into<String>, value: impl Into<toml::Value>) -> Self {
        self.source.metadata.insert(key.into(), value.into());
        self
    }

    pub fn table<K: Into<String>, V: Into<Scalar>>(
        mut self,
        name: impl Into<String>,
        entries: impl IntoIterator<Item = (K, V)>,
    ) -> Self {
        let entries = entries
            .into_iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect();
        self.source.tables.insert(name.into(), entries);
        self
    }

    // A shared let, any layer may read it; the TOML key is the top-level `let`.
    pub fn define(mut self, name: impl Into<String>, expr: impl Into<String>) -> Self {
        self.source.lets.push((name.into(), expr.into()));
        self
    }

    pub fn languages<S: Into<String>>(mut self, languages: impl IntoIterator<Item = S>) -> Self {
        self.source.languages = languages.into_iter().map(Into::into).collect();
        self
    }

    pub fn transliteration(mut self, transliteration: TransliterationSource) -> Self {
        self.source.transliteration = Some(transliteration);
        self
    }

    pub fn relief(mut self, relief: ReliefSource) -> Self {
        self.source.relief = Some(relief);
        self
    }

    pub fn models(mut self, models: ModelsSource) -> Self {
        self.source.models = Some(models);
        self
    }

    pub fn model(mut self, placed: PlacedSource) -> Self {
        self.source.placed.push(placed);
        self
    }

    pub fn layer(mut self, layer: LayerSource) -> Self {
        self.source.layers.push(layer);
        self
    }

    pub fn build(self) -> ProfileSource {
        self.source
    }

    // Builds and compiles in one step, with `registry` for the functions the expressions call.
    pub fn compile(self, registry: &Registry) -> Result<Profile, ProfileError> {
        let origin = format!("<builder {}>", self.source.name);
        Profile::compile_with(self.source, &origin, registry, &Keys::new())
    }
}

impl LayerSource {
    // Zooms 0..=15, tolerance 0.1 px, minimum size 1 px.
    pub fn new(name: impl Into<String>, from: impl IntoIterator<Item = DatasetId>) -> Self {
        LayerSource {
            name: name.into(),
            from: from.into_iter().collect(),
            min_zoom: 0,
            max_zoom: 15,
            filter: None,
            feature_min_zoom: None,
            feature_max_zoom: None,
            labels: false,
            rank: None,
            local_name: None,
            language: None,
            code: None,
            spacing_px: None,
            path: None,
            label_grid: None,
            class: None,
            classes: Vec::new(),
            level: None,
            views: false,
            volumes: false,
            top: None,
            base: None,
            models: false,
            turn: None,
            size: None,
            buffer_px: None,
            tolerance_px: ZoomValue::Number(0.1),
            min_size_px: ZoomValue::Number(1.0),
            merge: Merge::default(),
            smooth: None,
            feature_ids: false,
            lets: Vec::new(),
            attributes: Vec::new(),
            examples: Vec::new(),
        }
    }

    pub fn zooms(mut self, min: u8, max: u8) -> Self {
        self.min_zoom = min;
        self.max_zoom = max;
        self
    }

    pub fn filter(mut self, expr: impl Into<String>) -> Self {
        self.filter = Some(expr.into());
        self
    }

    pub fn feature_min_zoom(mut self, expr: impl Into<String>) -> Self {
        self.feature_min_zoom = Some(expr.into());
        self
    }

    pub fn feature_max_zoom(mut self, expr: impl Into<String>) -> Self {
        self.feature_max_zoom = Some(expr.into());
        self
    }

    // A label layer: its local name and its rank, an Int smaller first.
    pub fn labels(mut self, local_name: impl Into<String>, rank: impl Into<String>) -> Self {
        self.labels = true;
        self.local_name = Some(local_name.into());
        self.rank = Some(rank.into());
        self
    }

    // Label layers: the local name's language, a tag of the profile's `languages`.
    pub fn language(mut self, expr: impl Into<String>) -> Self {
        self.language = Some(expr.into());
        self
    }

    // Label layers: a short code, Str or Int.
    pub fn code(mut self, expr: impl Into<String>) -> Self {
        self.code = Some(expr.into());
        self
    }

    // Label layers from lines: anchors `px` apart, as paths or, with `path` false, as points.
    pub fn spacing_px(mut self, px: u32, path: bool) -> Self {
        self.spacing_px = Some(px);
        self.path = Some(path);
        self
    }

    pub fn label_grid(
        mut self,
        size_px: impl Into<ZoomValue>,
        limit: impl Into<ZoomValue>,
    ) -> Self {
        self.label_grid = Some(LabelGrid {
            size_px: size_px.into(),
            limit: limit.into(),
        });
        self
    }

    // The class expression and the classes it may name, in manifest order.
    pub fn class<S: Into<String>>(
        mut self,
        expr: impl Into<String>,
        classes: impl IntoIterator<Item = S>,
    ) -> Self {
        self.class = Some(expr.into());
        self.classes = classes.into_iter().map(Into::into).collect();
        self
    }

    // Line layers: the Int expression of each line's level.
    pub fn level(mut self, expr: impl Into<String>) -> Self {
        self.level = Some(expr.into());
        self
    }

    // Line layers from `division_boundary.line` and label layers from `division.point`: views.
    pub fn views(mut self) -> Self {
        self.views = true;
        self
    }

    // A volume layer: the Float expressions of each footprint's top and base, in metres.
    pub fn volumes(mut self, top: impl Into<String>, base: impl Into<String>) -> Self {
        self.volumes = true;
        self.top = Some(top.into());
        self.base = Some(base.into());
        self
    }

    // A model layer: the Float expressions of each model's turn in degrees and its size.
    pub fn models(mut self, turn: impl Into<String>, size: impl Into<String>) -> Self {
        self.models = true;
        self.turn = Some(turn.into());
        self.size = Some(size.into());
        self
    }

    pub fn tolerance_px(mut self, tolerance: impl Into<ZoomValue>) -> Self {
        self.tolerance_px = tolerance.into();
        self
    }

    pub fn min_size_px(mut self, size: impl Into<ZoomValue>) -> Self {
        self.min_size_px = size.into();
        self
    }

    // Polygon layers: unions the features of equal attributes.
    pub fn merge(mut self) -> Self {
        self.merge = Merge::Union(true);
        self
    }

    // Polygon layers only.
    pub fn smooth(mut self, px: impl Into<ZoomValue>) -> Self {
        self.smooth = Some(px.into());
        self
    }

    pub fn feature_ids(mut self) -> Self {
        self.feature_ids = true;
        self
    }

    // A named intermediate other expressions may read; the TOML key is `let`.
    pub fn define(mut self, name: impl Into<String>, expr: impl Into<String>) -> Self {
        self.lets.push((name.into(), expr.into()));
        self
    }

    pub fn attribute(mut self, name: impl Into<String>, expr: impl Into<String>) -> Self {
        let expr = expr.into();
        self.attributes
            .push((name.into(), Attribute { expr, ty: None }));
        self
    }

    pub fn attribute_f32(mut self, name: impl Into<String>, expr: impl Into<String>) -> Self {
        let (expr, ty) = (expr.into(), Some(ColumnType::F32));
        self.attributes.push((name.into(), Attribute { expr, ty }));
        self
    }

    pub fn example(mut self, example: ExampleSource) -> Self {
        self.examples.push(example);
        self
    }
}

impl ExampleSource {
    // An example at `zoom` with no feature yet; finish it with `expect` or `dropped`.
    pub fn new(zoom: u8) -> Self {
        ExampleSource {
            zoom,
            feature: toml::Table::new(),
            expect: None,
            drop: false,
        }
    }

    pub fn feature(mut self, path: impl Into<String>, value: impl Into<toml::Value>) -> Self {
        self.feature.insert(path.into(), value.into());
        self
    }

    pub fn expect(mut self, attribute: impl Into<String>, value: impl Into<toml::Value>) -> Self {
        self.expect
            .get_or_insert_with(toml::Table::new)
            .insert(attribute.into(), value.into());
        self
    }

    pub fn dropped(mut self) -> Self {
        self.drop = true;
        self
    }
}
