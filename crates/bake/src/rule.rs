use std::collections::BTreeMap;
use std::ops::Range;

use kiln_core::{ClassKey, DatasetId, GRID_SHIFT, GeomKind, KeepZoom, world_per_px};
use kiln_mlt::OutType;
use kiln_settings::{AttrKind, AttrMatch, ClassRule, Layer, Limits, Profile, Scalar, ZoomSteps};
use kiln_store::{Column, DatasetView, ShardView, Store, Value};

use crate::functions::{self, Func, NOT_BUILT, Paths};

// Every rule of the bake, compiled once against the store: no name is looked up after this.
pub(crate) struct Rules<'s> {
    pub layers: Vec<LayerOut>,
    // zooms[z]: the rules of zoom z in layer order.
    pub zooms: Vec<Vec<Rule<'s>>>,
}

// What a layer shows at every zoom.
pub(crate) struct LayerOut {
    pub name: String,
    pub min_zoom: u8,
    pub max_zoom: u8,
    // "class" first, then every [[layer.attribute]].
    pub fields: Vec<(String, OutType)>,
    // The distinct class outputs in byte order: the dictionary of "class".
    pub class_dict: Vec<Range<u32>>,
    pub class_bytes: Vec<u8>,
}

// The effective rule of one (layer, zoom), limits applied.
pub(crate) struct Rule<'s> {
    pub layer: u16,
    pub zoom: u8,
    pub kind: GeomKind,
    pub extent: u32,
    // Clip buffer in world units.
    pub buffer: i64,
    // The read margin beyond the clip square, in world units.
    pub margin: i64,
    pub part_t: KeepZoom,
    pub vertex_t: KeepZoom,
    // Polygon features with equal output attributes are unioned.
    pub merge: bool,
    // Each tile feature carries `attrs::feature_id` of its GERS id; never on merge or line layers.
    pub ids: bool,
    pub sources: Vec<Source<'s>>,
    // Every [[layer.class]] in profile order; the index is the feature's class order.
    pub classes: Vec<ClassOut>,
    pub attrs: Vec<OutAttr>,
    pub sort_by: Vec<SortKey>,
    // Point layers at or below label_grid.max_zoom.
    pub grid: Option<LabelCells>,
}

// The label grid at one zoom: 2^level cells across a tile, at most `limit` points each.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LabelCells {
    pub level: u32,
    pub limit: u32,
}

// One dataset of the layer with a class taken at this zoom.
pub(crate) struct Source<'s> {
    pub ds: DatasetId,
    pub shards: Vec<ShardRule<'s>>,
}

pub(crate) struct ShardRule<'s> {
    pub view: ShardView<'s>,
    // One bit per shard class code: the rule takes the class.
    pub select: Vec<u64>,
    // Per class code: its candidate class rules in `candidates`, first match wins.
    pub cands: Vec<Range<u32>>,
    pub candidates: Vec<u16>,
    // Per path of the layer (`Rule` path indexes): the shard's column, by feature row; in a line
    // layer by tuple row (`RangeRow::tuple`).
    pub columns: Vec<Column<'s>>,
    // Per class code: `functions::subtype_rank` of its subtype.
    pub subtype_rank: Vec<u8>,
}

impl ShardRule<'_> {
    #[inline]
    pub fn takes(&self, code: u16) -> bool {
        self.select
            .get(usize::from(code >> 6))
            .is_some_and(|w| w >> (code & 63) & 1 != 0)
    }
}

pub(crate) struct ClassOut {
    // Code into the layer's class dictionary.
    pub out: u32,
    pub matches: Option<(usize, Vec<Want>)>,
    // max(layer min_zoom, class min_zoom).
    pub min_zoom: u8,
    pub by: Option<(usize, ZoomSteps)>,
    pub by_area: ZoomSteps,
    pub area_m2: Option<(f64, f64)>,
    // Indexes into the output attributes.
    pub require: Vec<usize>,
}

// A match value, typed once.
#[derive(Clone)]
pub(crate) enum Want {
    Bool(bool),
    Number(f64),
    Str(Vec<u8>),
}

pub(crate) struct OutAttr {
    pub name: String,
    pub ty: OutType,
    pub source: AttrSource,
    pub min_zoom: Option<u8>,
    pub by_area: ZoomSteps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AttrSource {
    // The matched class rule's `out`.
    Class,
    // A path index.
    Path(usize),
    // A function over path indexes.
    Fn(Func, Paths),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SortKey {
    ClassOrder,
    Attr(usize),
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

impl Rule<'_> {
    // An output attribute is shown at this zoom for a feature of this area.
    #[inline]
    pub fn attr_active(&self, a: &OutAttr, area_m2: f64) -> bool {
        a.min_zoom.is_none_or(|z| z <= self.zoom)
            && (a.by_area.is_empty()
                || step_zoom(&a.by_area, area_m2).is_some_and(|z| z <= self.zoom))
    }

    // The class rule the feature takes at this zoom, or None when the unit does not show it.
    pub fn evaluate(&self, shard: &ShardRule<'_>, row: u32) -> Option<u16> {
        let f = shard.view.feature(row);
        let r = shard.cands.get(usize::from(f.class))?;
        let order = *shard.candidates[r.start as usize..r.end as usize]
            .iter()
            .find(|&&c| {
                self.classes[usize::from(c)]
                    .matches
                    .as_ref()
                    .is_none_or(|(path, wants)| {
                        shard.columns[*path]
                            .get(row)
                            .is_some_and(|v| wants.iter().any(|w| equal(&v, w)))
                    })
            })?;
        let class = &self.classes[usize::from(order)];
        let area = f.fact;
        let shown = class.min_zoom <= self.zoom
            && class.by.as_ref().is_none_or(|(path, steps)| {
                shard.columns[*path]
                    .get(row)
                    .and_then(number)
                    .and_then(|v| step_zoom(steps, v))
                    .is_some_and(|z| z <= self.zoom)
            })
            && (class.by_area.is_empty()
                || step_zoom(&class.by_area, area).is_some_and(|z| z <= self.zoom))
            && class
                .area_m2
                .is_none_or(|(lo, hi)| lo <= area && area <= hi);
        let required = class.require.iter().all(|&r| {
            let a = &self.attrs[r];
            match a.source {
                AttrSource::Class => true,
                AttrSource::Path(p) => {
                    self.attr_active(a, area) && shard.columns[p].get(row).is_some()
                }
                AttrSource::Fn(func, p) => self.attr_active(a, area) && func.present(shard, p, row),
            }
        });
        (shown && required).then_some(order)
    }
}

pub(crate) fn number(v: Value<'_>) -> Option<f64> {
    match v {
        Value::Int(i) => Some(i as f64),
        Value::Float(x) => Some(x),
        _ => None,
    }
}

fn equal(v: &Value<'_>, w: &Want) -> bool {
    match (v, w) {
        (Value::Bool(a), Want::Bool(b)) => a == b,
        (Value::Str(a), Want::Str(b)) => *a == b.as_slice(),
        (Value::List(l), Want::Str(b)) => l.clone().any(|a| a == b.as_slice()),
        (v, Want::Number(b)) => number(v.clone()).is_some_and(|a| a == *b),
        _ => false,
    }
}

// The output type of a stored attribute kind (PLAN 2.6, output values).
fn out_type(kind: AttrKind) -> OutType {
    match kind {
        AttrKind::Bool => OutType::Bool,
        AttrKind::Int | AttrKind::RulesInt => OutType::I64,
        AttrKind::Float => OutType::F64,
        AttrKind::String
        | AttrKind::RulesString
        | AttrKind::StringList
        | AttrKind::Flags
        | AttrKind::StringMap => OutType::Str,
    }
}

impl<'s> Rules<'s> {
    pub fn build(profile: &Profile, store: &'s Store) -> Result<Rules<'s>, LimitError> {
        let manifest = store.manifest();
        let mut layers = Vec::with_capacity(profile.layers.len());
        let mut zooms: Vec<Vec<Rule<'s>>> = Vec::new();
        for (index, layer) in profile.layers.iter().enumerate() {
            let shape = LayerShape::new(profile, layer, index, store)?;
            let top = layer.max_zoom.min(profile.max_zoom);
            if top > manifest.limits.max_zoom {
                return Err(shape.limit(
                    "limits.max_zoom",
                    top.to_string(),
                    format!("the layer shows up to zoom {top}"),
                ));
            }
            for z in 0..=top {
                if let Some(rule) = shape.rule(z)? {
                    if zooms.len() <= usize::from(z) {
                        zooms.resize_with(usize::from(z) + 1, Vec::new);
                    }
                    zooms[usize::from(z)].push(rule);
                }
            }
            let mut class_bytes = Vec::new();
            let class_dict = shape
                .class_outs
                .iter()
                .map(|s| {
                    let start = class_bytes.len() as u32;
                    class_bytes.extend_from_slice(s.as_bytes());
                    start..class_bytes.len() as u32
                })
                .collect();
            layers.push(LayerOut {
                name: layer.name.clone(),
                min_zoom: layer.min_zoom,
                max_zoom: top,
                fields: shape.attrs.iter().map(|a| (a.name.clone(), a.ty)).collect(),
                class_dict,
                class_bytes,
            });
        }
        Ok(Rules { layers, zooms })
    }

    pub fn at(&self, z: u8) -> &[Rule<'s>] {
        self.zooms.get(usize::from(z)).map_or(&[], Vec::as_slice)
    }
}

// The zoom-independent part of a layer's rules, checked against the store.
struct LayerShape<'a, 's> {
    profile: &'a Profile,
    layer: &'a Layer,
    index: u16,
    kind: GeomKind,
    limits: &'s Limits,
    // The layer's datasets present in the store, in DatasetId order.
    datasets: Vec<(DatasetId, DatasetView<'s>)>,
    // Every store path the layer reads.
    paths: Vec<String>,
    attrs: Vec<OutAttr>,
    class_outs: Vec<String>,
    // Per class rule: its code into `class_outs`, its match and its zoom-by attribute.
    class_codes: Vec<u32>,
    matches: Vec<Option<(usize, Vec<Want>)>>,
    by: Vec<Option<usize>>,
    require: Vec<Vec<usize>>,
    sort_by: Vec<SortKey>,
}

impl<'a, 's> LayerShape<'a, 's> {
    fn new(
        profile: &'a Profile,
        layer: &'a Layer,
        index: usize,
        store: &'s Store,
    ) -> Result<LayerShape<'a, 's>, LimitError> {
        let manifest = store.manifest();
        let kind = layer.datasets.first().map_or(GeomKind::Polygon, |d| d.kind);
        let mut ids = layer.datasets.clone();
        ids.sort_unstable();
        ids.dedup();
        let datasets = ids
            .into_iter()
            .filter_map(|ds| Some((ds, store.dataset(ds)?)))
            .collect();
        let mut class_outs: Vec<String> = layer.classes.iter().map(|c| c.out.clone()).collect();
        class_outs.sort_unstable();
        class_outs.dedup();
        let mut shape = LayerShape {
            profile,
            layer,
            index: index as u16,
            kind,
            limits: &manifest.limits,
            datasets,
            paths: Vec::new(),
            attrs: Vec::new(),
            class_codes: layer
                .classes
                .iter()
                .map(|c| class_outs.binary_search(&c.out).unwrap_or(0) as u32)
                .collect(),
            class_outs,
            matches: Vec::new(),
            by: Vec::new(),
            require: Vec::new(),
            sort_by: Vec::new(),
        };
        if shape.datasets.is_empty() {
            // As the metadata lists it: every attribute a string.
            shape.attrs = std::iter::once("class")
                .chain(layer.attributes.iter().map(|a| a.name.as_str()))
                .map(|name| OutAttr {
                    name: name.to_owned(),
                    ty: OutType::Str,
                    source: AttrSource::Class,
                    min_zoom: None,
                    by_area: ZoomSteps::new(),
                })
                .collect();
            return Ok(shape);
        }
        shape.attrs = shape.out_attrs()?;
        for c in &layer.classes {
            let matches = match &c.matches {
                None => None,
                Some(AttrMatch { attr, values }) => {
                    let path = shape.path(attr)?;
                    Some((path, values.iter().map(want).collect()))
                }
            };
            shape.matches.push(matches);
            let by = match &c.min_zoom_by {
                None => None,
                Some(by) => Some(shape.path(&by.attr)?),
            };
            shape.by.push(by);
            let require = c
                .require
                .iter()
                .map(|name| shape.attr_index(name))
                .collect::<Result<Vec<_>, _>>()?;
            shape.require.push(require);
        }
        shape.sort_by = layer
            .sort_by
            .iter()
            .map(|key| match key.as_str() {
                "$class_order" => Ok(SortKey::ClassOrder),
                name => shape.attr_index(name).map(SortKey::Attr),
            })
            .collect::<Result<_, _>>()?;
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

    // The kind of a store path in every dataset of the layer.
    fn field(&self, path: &str) -> Result<AttrKind, LimitError> {
        let mut kind = None;
        for (_, d) in &self.datasets {
            let d = d.manifest;
            let absent = d.absent.iter().any(|a| {
                path == a
                    || path
                        .strip_prefix(a.as_str())
                        .is_some_and(|r| r.starts_with('.'))
            });
            let found = d.attributes.iter().find(|a| a.path == path).map(|a| a.kind);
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
        kind.ok_or_else(|| self.profile_err(format!("{path}: the layer has no dataset")))
    }

    // The index of a store path, checked in every dataset.
    fn path(&mut self, path: &str) -> Result<usize, LimitError> {
        self.field(path)?;
        Ok(match self.paths.iter().position(|p| p == path) {
            Some(i) => i,
            None => {
                self.paths.push(path.to_owned());
                self.paths.len() - 1
            }
        })
    }

    fn out_attrs(&mut self) -> Result<Vec<OutAttr>, LimitError> {
        let mut attrs = vec![OutAttr {
            name: "class".to_owned(),
            ty: OutType::Str,
            source: AttrSource::Class,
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
                    let Some((func, paths, ty, lines)) = functions::function(name) else {
                        let why = if NOT_BUILT.contains(&name) {
                            "is not built yet"
                        } else {
                            "is not a known function"
                        };
                        return Err(self.profile_err(format!("{} {why}", a.from)));
                    };
                    if self.kind == GeomKind::Line && !lines {
                        return Err(
                            self.profile_err(format!("{} is not available in line layers", a.from))
                        );
                    }
                    let first = self.path(paths[0])?;
                    let second = match paths.get(1) {
                        Some(p) => self.path(p)?,
                        None => first,
                    };
                    (ty, AttrSource::Fn(func, [first, second]))
                }
                None => (
                    out_type(self.field(&a.from)?),
                    AttrSource::Path(self.path(&a.from)?),
                ),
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

    fn rule(&self, z: u8) -> Result<Option<Rule<'s>>, LimitError> {
        let layer = self.layer;
        if z < layer.min_zoom || self.datasets.is_empty() {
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
        let classes: Vec<ClassOut> = layer
            .classes
            .iter()
            .enumerate()
            .map(|(i, c)| ClassOut {
                out: self.class_codes[i],
                matches: self.matches[i].as_ref().map(|(p, w)| (*p, w.clone())),
                min_zoom: c.min_zoom.unwrap_or(0).max(layer.min_zoom),
                by: c
                    .min_zoom_by
                    .as_ref()
                    .zip(self.by[i])
                    .map(|(by, p)| (p, by.steps.clone())),
                by_area: c.min_zoom_by_area.clone(),
                area_m2: c.area_m2,
                require: self.require[i].clone(),
            })
            .collect();
        let mut sources = Vec::new();
        for (ds, d) in &self.datasets {
            let mut taken = Vec::with_capacity(d.shards.len());
            for view in &d.shards {
                taken.push(self.shard_rule(*ds, d, *view, &classes, z)?);
            }
            if taken.iter().any(|s| s.select.iter().any(|&w| w != 0)) {
                sources.push(Source {
                    ds: *ds,
                    shards: taken,
                });
            }
        }
        if sources.is_empty() {
            return Ok(None);
        }
        let vertex_t = KeepZoom::threshold(z, tolerance / limits.finest_tolerance_px);
        let point = self.kind == GeomKind::Point;
        let part_t = if point {
            KeepZoom::threshold(z, 1.0)
        } else {
            KeepZoom::threshold(z, min_size / limits.size_floor_px)
        };
        // A point shows in the one tile whose half-open square holds it: no buffer, no margin.
        let (buffer, margin) = if point {
            (0, 0)
        } else {
            (
                (layer.buffer_px * world_per_px(z)).ceil() as i64,
                margin(limits.finest_tolerance_px, vertex_t),
            )
        };
        let grid = layer
            .label_grid
            .as_ref()
            .filter(|g| point && z <= g.max_zoom)
            .map(|g| LabelCells {
                level: ((256.0 / g.size_px) as u32).trailing_zeros(),
                limit: g.limit,
            });
        Ok(Some(Rule {
            layer: self.index,
            zoom: z,
            kind: self.kind,
            extent: self.profile.extent,
            buffer,
            margin,
            part_t,
            vertex_t,
            merge: self.layer.merge && self.kind == GeomKind::Polygon,
            ids: layer.feature_ids && !layer.merge && self.kind != GeomKind::Line,
            sources,
            classes,
            attrs: self.attrs.iter().map(OutAttr::copy).collect(),
            sort_by: self.sort_by.clone(),
            grid,
        }))
    }

    fn shard_rule(
        &self,
        ds: DatasetId,
        dataset: &DatasetView<'s>,
        view: ShardView<'s>,
        classes: &[ClassOut],
        z: u8,
    ) -> Result<ShardRule<'s>, LimitError> {
        let codes = view.class_count();
        let mut s = ShardRule {
            view,
            select: vec![0; codes.div_ceil(64)],
            cands: Vec::with_capacity(codes),
            candidates: Vec::new(),
            columns: Vec::with_capacity(self.paths.len()),
            subtype_rank: Vec::with_capacity(codes),
        };
        for code in 0..codes as u16 {
            let raw = view.class(code);
            s.subtype_rank.push(functions::subtype_rank(raw[0]));
            let [subtype, class] = raw.map(|v| v.map(|b| String::from_utf8_lossy(b).into_owned()));
            let key = ClassKey { subtype, class };
            let start = s.candidates.len() as u32;
            for (i, rule) in self.layer.classes.iter().enumerate() {
                if !matches_key(rule, &key) {
                    continue;
                }
                s.candidates.push(i as u16);
                if rule.matches.is_none() {
                    break;
                }
            }
            s.cands.push(start..s.candidates.len() as u32);
            let shown = s.candidates[start as usize..]
                .iter()
                .any(|&i| may_show(&classes[usize::from(i)], z));
            if !shown {
                continue;
            }
            let earliest = self.limits.earliest_zoom_for(ds, &key);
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
            s.select[usize::from(code >> 6)] |= 1 << (code & 63);
        }
        let line = self.kind == GeomKind::Line;
        for path in &self.paths {
            let column = dataset.attribute(path).map_or(Column::Null, |a| {
                if line {
                    view.tuple_column(a)
                } else {
                    view.column(a)
                }
            });
            s.columns.push(column);
        }
        Ok(s)
    }
}

fn want(s: &Scalar) -> Want {
    match s {
        Scalar::Bool(b) => Want::Bool(*b),
        Scalar::Int(i) => Want::Number(*i as f64),
        Scalar::Float(f) => Want::Number(*f),
        Scalar::Str(s) => Want::Str(s.as_bytes().to_vec()),
    }
}

impl OutAttr {
    fn copy(&self) -> OutAttr {
        OutAttr {
            name: self.name.clone(),
            ty: self.ty,
            source: self.source,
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
            .is_none_or(|(_, steps)| steps_allow(steps) && !steps.is_empty())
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
