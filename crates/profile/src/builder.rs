use kiln_core::{DatasetId, GeomKind};
use kiln_expr::Registry;

use crate::source::{
    Attribute, ColumnType, ExampleSource, LabelGrid, LayerSource, LineMerge, Merge, PolygonMerge,
    ProfileSource, Scalar, TransliterationSource, ZoomValue,
};
use crate::{Keys, Profile, ProfileError};

impl Profile {
    // A Rust front end for the same `ProfileSource` the TOML loader produces.
    pub fn builder(name: impl Into<String>) -> Builder {
        Builder {
            source: ProfileSource {
                name: name.into(),
                attribution: "© Overture Maps Foundation".to_owned(),
                max_zoom: 15,
                languages: Vec::new(),
                metadata: toml::Table::new(),
                tables: Default::default(),
                lets: Vec::new(),
                transliteration: None,
                layers: Vec::new(),
            },
        }
    }
}

#[derive(Clone, Debug)]
pub struct Builder {
    source: ProfileSource,
}

impl Builder {
    pub fn attribution(mut self, attribution: impl Into<String>) -> Self {
        self.source.attribution = attribution.into();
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
    // Zooms 0..=15, tolerance 0.1 px, minimum size 1 px, and a 4 px buffer for a line layer.
    pub fn new(name: impl Into<String>, from: impl IntoIterator<Item = DatasetId>) -> Self {
        let from: Vec<DatasetId> = from.into_iter().collect();
        let line = from.first().is_some_and(|d| d.geom() == GeomKind::Line);
        LayerSource {
            name: name.into(),
            from,
            min_zoom: 0,
            max_zoom: 15,
            filter: None,
            feature_min_zoom: None,
            feature_max_zoom: None,
            sort: None,
            label_grid: None,
            class: None,
            classes: Vec::new(),
            buffer_px: line.then_some(ZoomValue::Number(4.0)),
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

    pub fn sort(mut self, expr: impl Into<String>) -> Self {
        self.sort = Some(expr.into());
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

    // Shape layers: the class expression and the classes it may name, in manifest order.
    pub fn class<S: Into<String>>(
        mut self,
        expr: impl Into<String>,
        classes: impl IntoIterator<Item = S>,
    ) -> Self {
        self.class = Some(expr.into());
        self.classes = classes.into_iter().map(Into::into).collect();
        self
    }

    pub fn buffer_px(mut self, buffer: impl Into<ZoomValue>) -> Self {
        self.buffer_px = Some(buffer.into());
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

    pub fn merge_gap(
        mut self,
        gap_px: impl Into<ZoomValue>,
        min_size_px: impl Into<ZoomValue>,
    ) -> Self {
        self.merge = Merge::Polygons(PolygonMerge {
            gap_px: gap_px.into(),
            min_size_px: Some(min_size_px.into()),
        });
        self
    }

    // Line layers: joins lines end to end, then drops joined lines shorter than `min_length_px`.
    pub fn merge_lines(mut self, min_length_px: impl Into<ZoomValue>) -> Self {
        self.merge = Merge::Lines(LineMerge {
            min_length_px: min_length_px.into(),
        });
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
