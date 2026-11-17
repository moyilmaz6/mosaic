use std::collections::BTreeMap;

use kiln_core::{
    ClassCode, ClassKey, DatasetId, GRID_SHIFT, GeomKind, KeepZoom, StableHash, world_per_px,
};
use kiln_settings::{
    AttrKind, AttrMatch, ClassRule, DatasetSettings, Layer, Limits, Profile, Scalar, ZoomBy,
    ZoomSteps,
};
use kiln_store::{DatasetManifest, Manifest};

use crate::features::out_type;
use crate::functions::{Function, OutType, function};

// The effective rule of one (layer, zoom), limits applied. Fields beyond these are package I's.
pub struct LayerZoomRule {
    // Index in profile layer order.
    pub(crate) layer: u16,
    pub(crate) zoom: u8,
    pub(crate) kind: GeomKind,
    // One entry per layer dataset, in DatasetId order.
    pub(crate) select: Vec<DatasetSelect>,
    // Polygon layers: `merge::merge` when true, `merge::repair` otherwise.
    pub(crate) merge: bool,
    pub(crate) name: String,
    pub(crate) extent: u32,
    // Clip buffer in world units.
    pub(crate) buffer: i64,
    // The read margin beyond the clip square, in world units (`margin`).
    pub(crate) margin: i64,
    pub(crate) part_t: KeepZoom,
    pub(crate) vertex_t: KeepZoom,
    // Every [[layer.class]] in profile order; the index is the feature's class_order.
    pub(crate) classes: Vec<ClassOut>,
    // Output attributes: "class" first, then every [[layer.attribute]].
    pub(crate) attrs: Vec<OutAttr>,
    pub(crate) sort_by: Vec<SortKey>,
    pub(crate) label_grid: Option<LabelCells>,
}

pub(crate) struct DatasetSelect {
    pub ds: DatasetId,
    // Sorted class codes the rule takes from this dataset.
    pub classes: Vec<ClassCode>,
    // Parallel with `classes`: the class key and the candidate class rules, first match wins.
    pub keys: Vec<ClassKey>,
    pub candidates: Vec<Vec<u16>>,
}

pub(crate) struct ClassOut {
    pub out: String,
    pub matches: Option<AttrMatch>,
    // max(layer min_zoom, class min_zoom).
    pub min_zoom: u8,
    pub by: Option<ZoomBy>,
    pub by_area: ZoomSteps,
    pub area_m2: Option<(f64, f64)>,
    // Indexes into the output attributes.
    pub require: Vec<usize>,
}

pub(crate) struct OutAttr {
    pub name: String,
    pub ty: OutType,
    pub source: Source,
    pub min_zoom: Option<u8>,
    pub by_area: ZoomSteps,
}

pub(crate) enum Source {
    // The matched class rule's `out`.
    Class,
    Path(String),
    Fn(&'static Function),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SortKey {
    ClassOrder,
    Attr(usize),
}

pub(crate) struct LabelCells {
    // Cell side in world units.
    pub size: f64,
    pub limit: u32,
}

// The effective tolerance of vertex threshold `t` (a little above the asked one from the 1/16
// rounding), rounded up to whole grid steps, plus one step; in world units.
pub(crate) fn margin(finest_tolerance_px: f64, t: KeepZoom) -> i64 {
    let effective = finest_tolerance_px * 2f64.powf(24.0 - f64::from(t.0) / 16.0);
    let step = 1i64 << GRID_SHIFT;
    step * ((effective / step as f64).ceil().min(f64::from(1 << 30)) as i64 + 1)
}

// The smallest zoom among the steps whose threshold the value reaches.
pub(crate) fn step_zoom(steps: &ZoomSteps, value: f64) -> Option<u8> {
    steps
        .iter()
        .filter(|(t, _)| value >= *t)
        .map(|(_, z)| *z)
        .min()
}

impl LayerZoomRule {
    // Parts present at this (layer, zoom) have part.keep <= this (PLAN 2.6, effective thresholds).
    pub fn part_threshold(&self) -> KeepZoom {
        self.part_t
    }

    // Vertices present at this (layer, zoom) have keep <= this (PLAN 2.6, effective thresholds).
    pub fn vertex_threshold(&self) -> KeepZoom {
        self.vertex_t
    }

    pub(crate) fn dataset(&self, ds: DatasetId) -> Option<&DatasetSelect> {
        self.select.iter().find(|s| s.ds == ds)
    }

    // An output attribute is shown at this zoom for a feature of this area.
    pub(crate) fn attr_active(&self, a: &OutAttr, area_m2: f64) -> bool {
        a.min_zoom.is_none_or(|z| z <= self.zoom)
            && (a.by_area.is_empty()
                || step_zoom(&a.by_area, area_m2).is_some_and(|z| z <= self.zoom))
    }
}

impl StableHash for LayerZoomRule {
    fn stable_hash(&self, h: &mut blake3::Hasher) {
        let mut w = Hash(h);
        w.str("kiln-rule/1");
        w.str(&self.name);
        w.u64(self.layer.into());
        w.u64(self.zoom.into());
        w.str(self.kind.name());
        w.u64(self.merge.into());
        w.u64(self.extent.into());
        w.i64(self.buffer);
        w.i64(self.margin);
        w.i64(self.part_t.0.into());
        w.i64(self.vertex_t.0.into());
        w.u64(self.select.len() as u64);
        for s in &self.select {
            w.str(&s.ds.to_string());
            w.u64(s.keys.len() as u64);
            for (key, candidates) in s.keys.iter().zip(&s.candidates) {
                w.opt_str(key.subtype.as_deref());
                w.opt_str(key.class.as_deref());
                w.u64(candidates.len() as u64);
                candidates.iter().for_each(|&c| w.u64(c.into()));
            }
        }
        w.u64(self.classes.len() as u64);
        for c in &self.classes {
            w.str(&c.out);
            match &c.matches {
                None => w.u64(0),
                Some(m) => {
                    w.u64(1);
                    w.str(&m.attr);
                    w.u64(m.values.len() as u64);
                    m.values.iter().for_each(|v| w.scalar(v));
                }
            }
            w.u64(c.min_zoom.into());
            match &c.by {
                None => w.u64(0),
                Some(by) => {
                    w.u64(1);
                    w.str(&by.attr);
                    w.steps(&by.steps);
                }
            }
            w.steps(&c.by_area);
            match c.area_m2 {
                None => w.u64(0),
                Some((lo, hi)) => {
                    w.u64(1);
                    w.f64(lo);
                    w.f64(hi);
                }
            }
            w.u64(c.require.len() as u64);
            c.require.iter().for_each(|&r| w.u64(r as u64));
        }
        w.u64(self.attrs.len() as u64);
        for a in &self.attrs {
            w.str(&a.name);
            w.u64(a.ty as u64);
            match &a.source {
                Source::Class => w.str("$class"),
                Source::Path(p) => w.str(p),
                Source::Fn(f) => w.str(&format!("fn:{}", f.name)),
            }
            w.u64(a.min_zoom.map_or(u64::MAX, u64::from));
            w.steps(&a.by_area);
        }
        w.u64(self.sort_by.len() as u64);
        for k in &self.sort_by {
            match *k {
                SortKey::ClassOrder => w.u64(u64::MAX),
                SortKey::Attr(i) => w.u64(i as u64),
            }
        }
        match &self.label_grid {
            None => w.u64(0),
            Some(g) => {
                w.u64(1);
                w.f64(g.size);
                w.u64(g.limit.into());
            }
        }
    }
}

struct Hash<'a>(&'a mut blake3::Hasher);

impl Hash<'_> {
    fn u64(&mut self, v: u64) {
        self.0.update(&v.to_le_bytes());
    }

    fn i64(&mut self, v: i64) {
        self.0.update(&v.to_le_bytes());
    }

    fn f64(&mut self, v: f64) {
        self.u64(v.to_bits());
    }

    fn str(&mut self, s: &str) {
        self.u64(s.len() as u64);
        self.0.update(s.as_bytes());
    }

    fn opt_str(&mut self, s: Option<&str>) {
        match s {
            None => self.u64(0),
            Some(s) => {
                self.u64(1);
                self.str(s);
            }
        }
    }

    fn steps(&mut self, steps: &ZoomSteps) {
        self.u64(steps.len() as u64);
        for &(t, z) in steps {
            self.f64(t);
            self.u64(z.into());
        }
    }

    fn scalar(&mut self, v: &Scalar) {
        match v {
            Scalar::Bool(b) => {
                self.u64(0);
                self.u64((*b).into());
            }
            Scalar::Int(i) => {
                self.u64(1);
                self.i64(*i);
            }
            Scalar::Float(f) => {
                self.u64(2);
                self.f64(*f);
            }
            Scalar::Str(s) => {
                self.u64(3);
                self.str(s);
            }
        }
    }
}

pub struct RuleSet {
    names: Vec<String>,
    // Per layer, its output attributes and their types: "class", then every [[layer.attribute]].
    fields: Vec<Vec<(String, OutType)>>,
    // by_layer[layer][zoom]; None where the layer is not in the tile.
    by_layer: Vec<Vec<Option<LayerZoomRule>>>,
}

impl RuleSet {
    pub fn build(profile: &Profile, manifest: &Manifest) -> Result<RuleSet, LimitError> {
        let mut names = Vec::with_capacity(profile.layers.len());
        let mut fields = Vec::with_capacity(profile.layers.len());
        let mut by_layer = Vec::with_capacity(profile.layers.len());
        for (index, layer) in profile.layers.iter().enumerate() {
            let shape = LayerShape::new(profile, layer, index, manifest)?;
            let top = layer.max_zoom.min(profile.max_zoom);
            if top > manifest.limits.max_zoom {
                return Err(shape.limit(
                    "limits.max_zoom",
                    top.to_string(),
                    format!("the layer shows up to zoom {top}"),
                ));
            }
            let rules = (0..=top)
                .map(|z| shape.rule(z))
                .collect::<Result<Vec<_>, _>>()?;
            names.push(layer.name.clone());
            fields.push(shape.attrs.iter().map(|a| (a.name.clone(), a.ty)).collect());
            by_layer.push(rules);
        }
        Ok(RuleSet {
            names,
            fields,
            by_layer,
        })
    }

    pub fn rule(&self, layer: usize, z: u8) -> Option<&LayerZoomRule> {
        self.by_layer.get(layer)?.get(usize::from(z))?.as_ref()
    }

    pub fn layer_count(&self) -> usize {
        self.names.len()
    }

    pub fn layer_name(&self, layer: usize) -> &str {
        &self.names[layer]
    }

    pub(crate) fn layer_fields(&self, layer: usize) -> &[(String, OutType)] {
        &self.fields[layer]
    }
}

// The zoom-independent part of a layer's rules, checked against the store.
struct LayerShape<'a> {
    profile: &'a Profile,
    layer: &'a Layer,
    index: u16,
    kind: GeomKind,
    limits: &'a Limits,
    // The layer's datasets present in the store, in DatasetId order.
    datasets: Vec<(DatasetId, &'a DatasetManifest)>,
    attrs: Vec<OutAttr>,
    require: Vec<Vec<usize>>,
    sort_by: Vec<SortKey>,
}

impl<'a> LayerShape<'a> {
    fn new(
        profile: &'a Profile,
        layer: &'a Layer,
        index: usize,
        manifest: &'a Manifest,
    ) -> Result<LayerShape<'a>, LimitError> {
        let kind = layer.datasets.first().map_or(GeomKind::Polygon, |d| d.kind);
        let mut datasets: Vec<(DatasetId, &DatasetManifest)> = layer
            .datasets
            .iter()
            .filter_map(|ds| manifest.datasets.get(ds).map(|d| (*ds, d)))
            .collect();
        datasets.sort_by_key(|(ds, _)| *ds);
        datasets.dedup_by_key(|(ds, _)| *ds);
        let mut shape = LayerShape {
            profile,
            layer,
            index: index as u16,
            kind,
            limits: &manifest.limits,
            datasets,
            attrs: Vec::new(),
            require: Vec::new(),
            sort_by: Vec::new(),
        };
        shape.attrs = shape.out_attrs()?;
        shape.require = layer
            .classes
            .iter()
            .map(|c| {
                c.require
                    .iter()
                    .map(|name| shape.attr_index(name))
                    .collect::<Result<Vec<_>, _>>()
            })
            .collect::<Result<_, _>>()?;
        shape.sort_by = layer
            .sort_by
            .iter()
            .map(|key| match key.as_str() {
                "$class_order" => Ok(SortKey::ClassOrder),
                name => shape.attr_index(name).map(SortKey::Attr),
            })
            .collect::<Result<_, _>>()?;
        for c in &layer.classes {
            let reads = c.matches.iter().map(|m| m.attr.as_str());
            for path in reads.chain(c.min_zoom_by.iter().map(|b| b.attr.as_str())) {
                shape.field(path)?;
            }
        }
        Ok(shape)
    }

    fn profile_err(&self, message: String) -> LimitError {
        LimitError::Profile {
            layer: self.layer.name.clone(),
            message,
        }
    }

    fn limit(&self, key: &str, needed: String, reason: String) -> LimitError {
        LimitError::Limit {
            layer: self.layer.name.clone(),
            key: key.to_owned(),
            needed,
            reason,
        }
    }

    fn attr_index(&self, name: &str) -> Result<usize, LimitError> {
        self.attrs
            .iter()
            .position(|a| a.name == name)
            .ok_or_else(|| self.profile_err(format!("no output attribute named {name:?}")))
    }

    // The kind of a store path in every dataset of the layer (tuple fields in a line layer).
    fn field(&self, path: &str) -> Result<Option<AttrKind>, LimitError> {
        let mut kind = None;
        for (_, d) in &self.datasets {
            let fields = if self.kind == GeomKind::Line {
                DatasetSettings {
                    attributes: d.attributes.clone(),
                    range_attributes: d.range_attributes.clone(),
                }
                .tuple_fields(GeomKind::Line)
            } else {
                d.attributes
                    .iter()
                    .map(|a| (a.path.clone(), a.kind))
                    .collect()
            };
            let absent = d.absent.iter().any(|a| {
                path == a
                    || path
                        .strip_prefix(a.as_str())
                        .is_some_and(|r| r.starts_with('.'))
            });
            let found = fields.iter().find(|(f, _)| f == path).map(|(_, k)| *k);
            let Some(k) = found.filter(|_| !absent) else {
                return Err(LimitError::Absent {
                    layer: self.layer.name.clone(),
                    path: path.to_owned(),
                });
            };
            if kind.is_some_and(|prev| prev != k) {
                return Err(self.profile_err(format!("{path} has different kinds across datasets")));
            }
            kind = Some(k);
        }
        Ok(kind)
    }

    fn out_attrs(&self) -> Result<Vec<OutAttr>, LimitError> {
        let mut attrs = vec![OutAttr {
            name: "class".to_owned(),
            ty: OutType::Str,
            source: Source::Class,
            min_zoom: None,
            by_area: ZoomSteps::new(),
        }];
        for a in &self.layer.attributes {
            if attrs.iter().any(|b| b.name == a.name) {
                return Err(
                    self.profile_err(format!("output attribute {:?} is defined twice", a.name))
                );
            }
            let (ty, source) = match a.from.strip_prefix("fn:") {
                Some(name) => {
                    let f = function(name)
                        .ok_or_else(|| self.profile_err(format!("unknown function fn:{name}")))?;
                    if self.kind == GeomKind::Line && f.tuple.is_none() {
                        return Err(
                            self.profile_err(format!("fn:{name} is not available in a line layer"))
                        );
                    }
                    for path in f.reads {
                        self.field(path)?;
                    }
                    (f.ty, Source::Fn(f))
                }
                None => {
                    let ty = self.field(&a.from)?.map_or(OutType::Str, out_type);
                    (ty, Source::Path(a.from.clone()))
                }
            };
            attrs.push(OutAttr {
                name: a.name.clone(),
                ty,
                source,
                min_zoom: a.min_zoom,
                by_area: a.min_zoom_by_area.clone(),
            });
        }
        Ok(attrs)
    }

    fn rule(&self, z: u8) -> Result<Option<LayerZoomRule>, LimitError> {
        let layer = self.layer;
        if z < layer.min_zoom {
            return Ok(None);
        }
        let limits = self.limits;
        let tolerance = at(&layer.tolerance_px_at, layer.tolerance_px, z);
        let min_size = at(&layer.min_size_px_at, layer.min_size_px, z);
        if tolerance < limits.finest_tolerance_px {
            return Err(self.limit(
                "limits.finest_tolerance_px",
                tolerance.to_string(),
                format!("tolerance_px at zoom {z} is {tolerance}"),
            ));
        }
        if min_size < limits.size_floor_px {
            return Err(self.limit(
                "limits.size_floor_px",
                min_size.to_string(),
                format!("min_size_px at zoom {z} is {min_size}"),
            ));
        }
        let label_grid = match &layer.label_grid {
            Some(g) if self.kind == GeomKind::Point && z <= g.max_zoom => {
                let asked = f64::from(g.limit) * (limits.point_grid_px / g.size_px).powi(2);
                if z < limits.thinning_ceiling && asked > f64::from(limits.point_quota) {
                    return Err(self.limit(
                        "limits.point_quota",
                        asked.ceil().to_string(),
                        format!(
                            "label_grid asks for {} per {} px at zoom {z}",
                            g.limit, g.size_px
                        ),
                    ));
                }
                Some(LabelCells {
                    size: g.size_px * world_per_px(z),
                    limit: g.limit,
                })
            }
            _ => None,
        };
        let classes: Vec<ClassOut> = layer
            .classes
            .iter()
            .zip(&self.require)
            .map(|(c, require)| ClassOut {
                out: c.out.clone(),
                matches: c.matches.clone(),
                min_zoom: c.min_zoom.unwrap_or(0).max(layer.min_zoom),
                by: c.min_zoom_by.clone(),
                by_area: c.min_zoom_by_area.clone(),
                area_m2: c.area_m2,
                require: require.clone(),
            })
            .collect();
        let mut select = Vec::new();
        for (ds, d) in &self.datasets {
            let s = self.dataset_select(*ds, d, &classes, z)?;
            if !s.classes.is_empty() {
                select.push(s);
            }
        }
        if select.is_empty() {
            return Ok(None);
        }
        let vertex_t = KeepZoom::threshold(z, tolerance / limits.finest_tolerance_px);
        let part_t = match self.kind {
            GeomKind::Point => KeepZoom::threshold(z, 1.0),
            _ => KeepZoom::threshold(z, min_size / limits.size_floor_px),
        };
        Ok(Some(LayerZoomRule {
            layer: self.index,
            zoom: z,
            kind: self.kind,
            select,
            merge: layer.merge && self.kind == GeomKind::Polygon,
            name: layer.name.clone(),
            extent: self.profile.extent,
            buffer: (layer.buffer_px * world_per_px(z)).ceil() as i64,
            margin: margin(limits.finest_tolerance_px, vertex_t),
            part_t,
            vertex_t,
            classes,
            attrs: self.attrs.iter().map(OutAttr::copy).collect(),
            sort_by: self.sort_by.clone(),
            label_grid,
        }))
    }

    fn dataset_select(
        &self,
        ds: DatasetId,
        d: &DatasetManifest,
        classes: &[ClassOut],
        z: u8,
    ) -> Result<DatasetSelect, LimitError> {
        let mut s = DatasetSelect {
            ds,
            classes: Vec::new(),
            keys: Vec::new(),
            candidates: Vec::new(),
        };
        for (code, key) in d.classes.iter().enumerate() {
            let mut candidates = Vec::new();
            for (i, rule) in self.layer.classes.iter().enumerate() {
                if !matches_key(rule, key) {
                    continue;
                }
                candidates.push(i as u16);
                if rule.matches.is_none() {
                    break;
                }
            }
            let shown = candidates
                .iter()
                .any(|&i| may_show(&classes[usize::from(i)], z));
            if !shown {
                continue;
            }
            let earliest = self.limits.earliest_zoom_for(ds, key);
            if earliest > z {
                let mut name = ds.to_string();
                for part in [&key.subtype, &key.class].into_iter().flatten() {
                    name = format!("{name}.{part}");
                }
                return Err(self.limit(
                    &format!("limits.earliest_zoom.\"{name}\""),
                    z.to_string(),
                    format!("class {name} shows from zoom {z}"),
                ));
            }
            s.classes.push(ClassCode(code as u16));
            s.keys.push(key.clone());
            s.candidates.push(candidates);
        }
        Ok(s)
    }
}

impl OutAttr {
    fn copy(&self) -> OutAttr {
        OutAttr {
            name: self.name.clone(),
            ty: self.ty,
            source: match &self.source {
                Source::Class => Source::Class,
                Source::Path(p) => Source::Path(p.clone()),
                Source::Fn(f) => Source::Fn(f),
            },
            min_zoom: self.min_zoom,
            by_area: self.by_area.clone(),
        }
    }
}

fn matches_key(rule: &ClassRule, key: &ClassKey) -> bool {
    let eq = |want: &Option<String>, have: &Option<String>| want.is_none() || want == have;
    eq(&rule.subtype, &key.subtype) && eq(&rule.class, &key.class)
}

// Whether some feature of this class rule can show at z.
fn may_show(c: &ClassOut, z: u8) -> bool {
    let steps_allow = |steps: &ZoomSteps| steps.is_empty() || steps.iter().any(|(_, s)| *s <= z);
    c.min_zoom <= z
        && c.by
            .as_ref()
            .is_none_or(|by| steps_allow(&by.steps) && !by.steps.is_empty())
        && steps_allow(&c.by_area)
}

// A zoom map's value at z: the entry with the largest key <= z, else the base value.
fn at(map: &BTreeMap<u8, f64>, base: f64, z: u8) -> f64 {
    map.range(..=z).next_back().map_or(base, |(_, v)| *v)
}

#[derive(Debug, thiserror::Error)]
pub enum LimitError {
    // A limit the profile asks to go below: the key to change and the value it needs.
    #[error("layer {layer}: needs {key} = {needed} in the ingest settings ({reason})")]
    Limit {
        layer: String,
        key: String,
        needed: String,
        reason: String,
    },
    #[error("layer {layer}: attribute {path} is absent from the store")]
    Absent { layer: String, path: String },
    #[error("layer {layer}: {message}")]
    Profile { layer: String, message: String },
}
