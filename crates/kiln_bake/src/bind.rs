use std::collections::BTreeMap;
use std::sync::Arc;

use kiln_core::{DatasetId, GRID_SHIFT, GeomKind, KeepZoom, ZoomRange, world_per_px};
use kiln_expr::{Expr, ExprError, Frame, Level, Program, Registry, Schema, Type, Value};
use kiln_overture::LogicalSchema;
use kiln_profile::{
    Attribute, Check, ClassSchema, ColumnType, Layer, Profile, ZoomSchema, ZoomValue,
};
use kiln_settings::Limits;
use kiln_store::{Column, DatasetView, Store};

use crate::altitude::Altitudes;
use crate::explain::{ColumnNote, LayerNote, ZoomNote, ZoomParts};
use crate::relief::ReliefRule;
use crate::row::{
    ALTITUDE_SLOT, CLASS_LEVEL, CLIMATE_SLOT, FACT, ID, KnownRow, LayerSchema, ROW_LEVEL, SCALE,
};
use crate::rule::{
    Anchors, ClassProgram, Cut, EXTENT, Gate, LabelCells, LabelRule, LayerOut, LayerViews, NONE,
    OutType, Outputs, Rule, ShardRule, Smooth, Source, margin,
};

type ClassKey<'s> = [Option<&'s [u8]>; 2];

// A profile bound to one store: names resolved, class codes mapped, programs specialized per zoom.
pub struct BoundProfile<'s> {
    pub(crate) layers: Vec<LayerOut>,
    // The profile's language tags: a label's name columns and its local language index them.
    pub(crate) languages: Vec<String>,
    // zooms[z]: the rules of zoom z in layer order.
    pub(crate) zooms: Vec<Vec<Rule<'s>>>,
    // Per layer, what `explain` prints; empty unless bound for it.
    pub(crate) notes: Vec<LayerNote>,
    // The datasets the layers shown at the bound zooms read and the store lacks; their names bind as null.
    pub(crate) missing: Vec<DatasetId>,
    pub(crate) relief: Option<ReliefRule>,
}

impl<'s> BoundProfile<'s> {
    pub(crate) fn at(&self, z: u8) -> &[Rule<'s>] {
        self.zooms.get(usize::from(z)).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn relief_at(&self, z: u8) -> Option<ReliefRule> {
        self.relief.filter(|r| r.at(z))
    }

    // The manifest's layers: every layer, then relief.
    pub(crate) fn layer_count(&self) -> usize {
        self.layers.len() + usize::from(self.relief.is_some())
    }

    pub(crate) fn check_union(&mut self, on: bool) {
        for rule in self.zooms.iter_mut().flatten() {
            rule.check_union = on;
        }
    }

    pub(crate) fn altitudes(&mut self, a: &Arc<Altitudes>) {
        for rule in self.zooms.iter_mut().flatten() {
            rule.altitudes = Some(Arc::clone(a));
        }
    }

    // The layers of `zooms`, the same in every part; rules only at the part's own zooms.
    pub(crate) fn within(&mut self, zooms: ZoomRange, part: ZoomRange) {
        let listed: Vec<bool> = self
            .layers
            .iter()
            .map(|l| l.min_zoom <= zooms.max && l.max_zoom >= zooms.min)
            .collect();
        let at: Vec<u16> = listed
            .iter()
            .scan(0u16, |n, &k| {
                let i = *n;
                *n += u16::from(k);
                Some(i)
            })
            .collect();
        for (z, rules) in (0u8..).zip(&mut self.zooms) {
            if !part.contains(z) {
                rules.clear();
            }
            for rule in rules {
                rule.layer = at[usize::from(rule.layer)];
            }
        }
        let mut keep = listed.iter().copied();
        self.layers.retain(|_| keep.next() == Some(true));
        for l in &mut self.layers {
            l.min_zoom = l.min_zoom.max(zooms.min);
            l.max_zoom = l.max_zoom.min(zooms.max);
        }
        if self.notes.len() == listed.len() {
            let mut keep = listed.iter().copied();
            self.notes.retain(|_| keep.next() == Some(true));
        }
        let layer = self.layers.len() as u16;
        self.relief = self
            .relief
            .filter(|r| r.min_zoom <= zooms.max && r.max_zoom >= zooms.min)
            .map(|r| ReliefRule {
                layer,
                min_zoom: r.min_zoom.max(zooms.min),
                max_zoom: r.max_zoom.min(zooms.max),
                cells: r.cells,
            });
    }
}

#[derive(Debug, thiserror::Error)]
pub enum BindError {
    // A limit the profile asks to go below: the key to change and the value it needs.
    #[error("layer {layer}: needs {key} = {needed} in the ingest settings ({reason})")]
    Limit {
        layer: String,
        key: String,
        needed: String,
        reason: String,
    },
    #[error("layer {layer}: {message}")]
    Expr { layer: String, message: String },
    #[error("layer {layer}: {message}")]
    Profile { layer: String, message: String },
}

// Per (layer, zoom) within `zooms`: binds against the store, drops class keys no row can pass, specializes per class key; every layer is listed.
pub fn bind<'s>(
    profile: &Profile,
    store: &'s Store,
    registry: &Registry,
    zooms: ZoomRange,
) -> Result<BoundProfile<'s>, BindError> {
    bind_with(profile, store, registry, zooms, false)
}

// Per layer and zoom within `zooms`: the classes kept, the residual expressions and the output columns.
pub fn explain(
    profile: &Profile,
    store: &Store,
    registry: &Registry,
    zooms: ZoomRange,
) -> Result<String, BindError> {
    let mut rules = bind_with(profile, store, registry, zooms, true)?;
    rules.within(zooms, zooms);
    Ok(rules.explain().to_string())
}

fn bind_with<'s>(
    profile: &Profile,
    store: &'s Store,
    registry: &Registry,
    within: ZoomRange,
    explain: bool,
) -> Result<BoundProfile<'s>, BindError> {
    let limits = &store.manifest().limits;
    let mut layers = Vec::with_capacity(profile.layers.len());
    let mut zooms: Vec<Vec<Rule<'s>>> = Vec::new();
    let mut notes = Vec::with_capacity(profile.layers.len());
    let mut missing = Vec::new();
    let mut frame = Frame::new();
    for (index, layer) in profile.layers.iter().enumerate() {
        let top = layer.max_zoom.min(profile.max_zoom);
        let (low, high) = (layer.min_zoom.max(within.min), top.min(within.max));
        let shape = Shape::new(profile, layer, index, store, registry, low <= high)?;
        if low <= high {
            missing.extend(layer.from.iter().filter(|&&ds| store.dataset(ds).is_none()));
        }
        if low <= high && high > limits.max_zoom {
            return Err(shape.limit(
                "limits.max_zoom",
                high.to_string(),
                format!("the layer shows up to zoom {high}"),
            ));
        }
        let mut zoom_notes = Vec::new();
        if let Some(b) = &shape.bound {
            for z in low..=high {
                let (rule, note) = shape.rule(b, z, explain, &mut frame)?;
                zoom_notes.extend(note);
                if let Some(rule) = rule {
                    if zooms.len() <= usize::from(z) {
                        zooms.resize_with(usize::from(z) + 1, Vec::new);
                    }
                    zooms[usize::from(z)].push(rule);
                }
            }
        }
        if explain {
            notes.push(LayerNote {
                kind: layer.kind,
                raised: layer.raised,
                yields: layer
                    .attributes
                    .iter()
                    .find(|(name, _)| name == Layer::YIELDS)
                    .map(|(_, a)| a.expr.clone()),
                labels: layer
                    .labels
                    .as_ref()
                    .map(|l| match (layer.kind, l.spacing_px) {
                        (GeomKind::Line, Some(px)) if l.path => {
                            format!("paths along lines, every {px} px")
                        }
                        (GeomKind::Line, Some(px)) => format!("points along lines, every {px} px"),
                        _ => "one per point".to_owned(),
                    }),
                datasets: layer
                    .from
                    .iter()
                    .map(|&d| (d, shape.datasets.iter().any(|(id, _)| *id == d)))
                    .collect(),
                min_zoom: layer.min_zoom,
                zooms: zoom_notes,
                columns: shape.columns,
                shared: shape.shared,
            });
        }
        layers.push(LayerOut {
            name: layer.name.clone(),
            kind: layer.kind,
            labels: layer.labels.is_some(),
            raised: layer.raised,
            min_zoom: layer.min_zoom,
            max_zoom: top,
            classes: layer.classes.clone(),
            disputed: BTreeMap::new(),
            views: layer.views.then(LayerViews::default),
            spacing_px: layer
                .labels
                .filter(|l| l.path)
                .and_then(|l| l.spacing_px)
                .map(|px| u16::try_from(px).expect("spacing_px is at most 512")),
        });
    }
    let relief = profile.relief.as_ref().map(|r| ReliefRule {
        layer: layers.len() as u16,
        min_zoom: r.min_zoom,
        max_zoom: r.max_zoom,
        cells: r.cells,
    });
    missing.sort_unstable();
    missing.dedup();
    Ok(BoundProfile {
        layers,
        languages: profile.languages.clone(),
        zooms,
        notes,
        missing,
        relief,
    })
}

struct Shape<'a, 's> {
    layer: &'a Layer,
    index: u16,
    limits: &'s Limits,
    datasets: Vec<(DatasetId, DatasetView<'s>)>,
    columns: Vec<ColumnNote>,
    shared: Vec<String>,
    knobs: Knobs,
    bound: Option<Bound>,
}

struct Bound {
    views: Vec<Program>,
    view_of: Vec<usize>,
    outputs: Outputs,
    label: Option<LabelRule>,
    paths: Vec<Option<String>>,
}

impl<'a, 's> Shape<'a, 's> {
    fn new(
        profile: &'a Profile,
        layer: &'a Layer,
        index: usize,
        store: &'s Store,
        registry: &Registry,
        shown: bool,
    ) -> Result<Shape<'a, 's>, BindError> {
        let mut ids = layer.from.clone();
        ids.retain(|_| shown);
        ids.sort_unstable();
        ids.dedup();
        let elsewhere = ids
            .iter()
            .filter(|&&ds| store.dataset(ds).is_none())
            .filter_map(|&ds| LogicalSchema::new(ds))
            .collect();
        let datasets: Vec<_> = ids
            .into_iter()
            .filter_map(|ds| Some((ds, store.dataset(ds)?)))
            .collect();
        let expr = |e| BindError::Expr {
            layer: layer.name.clone(),
            message: profile.render(layer, &e),
        };
        let mut shape = Shape {
            layer,
            index: index as u16,
            limits: &store.manifest().limits,
            columns: Vec::new(),
            shared: Vec::new(),
            knobs: Knobs::compile(profile, layer, registry).map_err(expr)?,
            bound: None,
            datasets,
        };
        if shape.datasets.is_empty() {
            return Ok(shape);
        }
        let schema = LayerSchema::new(layer.kind, &shape.datasets, elsewhere);
        let (program, outputs) = compile(profile, layer, &schema, registry).map_err(expr)?;
        let mut views = vec![program];
        let mut lacking: Vec<Vec<usize>> = vec![Vec::new()];
        let mut view_of = Vec::with_capacity(shape.datasets.len());
        for d in 0..shape.datasets.len() {
            let lacks = schema.lacks(d);
            let v = match lacking.iter().position(|l| *l == lacks) {
                Some(v) => v,
                None => {
                    let (view, _) =
                        compile(profile, layer, &schema.seen_from(d), registry).map_err(expr)?;
                    views.push(view);
                    lacking.push(lacks);
                    views.len() - 1
                }
            };
            view_of.push(v);
        }
        let program = &views[0];
        if let Some(&(i, ty)) = outputs.columns.first()
            && ty != OutType::Str
        {
            return Err(shape.profile_err(format!(
                "class must be text, not {}",
                program.output_type(i)
            )));
        }
        let label = layer
            .labels
            .map(|_| {
                let at = |key: &str| layer.attributes.iter().position(|(n, _)| n == key);
                let code = at(Layer::CODE);
                if let Some(&(i, ty)) = code.map(|c| &outputs.columns[c])
                    && !matches!(ty, OutType::Str | OutType::I64)
                {
                    return Err(shape.profile_err(format!(
                        "code must be text or an int, not {}",
                        program.output_type(i)
                    )));
                }
                Ok(LabelRule {
                    name: at(Layer::NAME).expect("a label layer has a name"),
                    languages: profile.languages.len(),
                    language: at(Layer::LANGUAGE),
                    code,
                    anchors: None,
                })
            })
            .transpose()?;
        shape.columns = layer
            .attributes
            .iter()
            .map(|(name, _)| (name.as_str(), false))
            .chain(layer.rank.iter().map(|_| ("rank", true)))
            .zip(&outputs.columns)
            .map(|((name, rank), &(i, _))| ColumnNote {
                name: name.to_owned(),
                ty: program.output_type(i),
                level: program.level(i),
                rank,
            })
            .collect();
        let reads = |name: &String| {
            [program, &shape.knobs.program, &shape.knobs.by_class]
                .iter()
                .any(|p| p.shared_lets().contains(name))
        };
        shape.shared = profile
            .lets
            .iter()
            .map(|(name, _)| name)
            .filter(|n| reads(n))
            .cloned()
            .collect();
        shape.bound = Some(Bound {
            paths: schema.used().map(|p| p.map(str::to_owned)).collect(),
            views,
            view_of,
            outputs,
            label,
        });
        Ok(shape)
    }

    fn profile_err(&self, message: String) -> BindError {
        BindError::Profile {
            layer: self.layer.name.clone(),
            message,
        }
    }

    fn limit(&self, key: &str, needed: String, reason: String) -> BindError {
        BindError::Limit {
            layer: self.layer.name.clone(),
            key: key.to_owned(),
            needed,
            reason,
        }
    }

    fn geometry(
        &self,
        z: u8,
        key: ClassKey<'_>,
        frame: &mut Frame,
    ) -> Result<(f64, f64), BindError> {
        let limits = self.limits;
        let at = match key {
            [None, None] => String::new(),
            _ => format!(" for {}", class_name(key)),
        };
        let value = |k: usize, frame: &mut Frame| {
            self.knobs.at(k, z, key, frame).ok_or_else(|| {
                self.profile_err(format!("{} is null at zoom {z}{at}", Layer::KNOBS[k]))
            })
        };
        let tolerance = value(TOLERANCE, frame)?;
        let min_size = value(MIN_SIZE, frame)?;
        if tolerance < limits.finest_tolerance_px {
            return Err(self.limit(
                "limits.finest_tolerance_px",
                tolerance.to_string(),
                format!("tolerance_px at zoom {z}{at} is {tolerance}"),
            ));
        }
        if min_size < limits.size_floor_px {
            return Err(self.limit(
                "limits.size_floor_px",
                min_size.to_string(),
                format!("min_size_px at zoom {z}{at} is {min_size}"),
            ));
        }
        let caps = [(TOLERANCE, tolerance, 60.0), (MIN_SIZE, min_size, 240.0)];
        if let Some((k, v, cap)) = caps.into_iter().find(|&(_, v, cap)| v > cap) {
            return Err(self.profile_err(format!(
                "{} = {v} at zoom {z}{at} must be at most {cap}",
                Layer::KNOBS[k]
            )));
        }
        Ok((tolerance, min_size))
    }

    fn cut(&self, z: u8, tolerance: f64, min_size: f64) -> Cut {
        let limits = self.limits;
        if self.layer.kind == GeomKind::Point {
            let t = KeepZoom::threshold(z, 1.0);
            return Cut {
                part_t: t,
                vertex_t: t,
            };
        }
        Cut {
            part_t: KeepZoom::threshold(z, min_size / limits.size_floor_px),
            vertex_t: KeepZoom::threshold(z, tolerance / limits.finest_tolerance_px)
                .max(KeepZoom::ANCHOR),
        }
    }

    fn rule(
        &self,
        b: &Bound,
        z: u8,
        explain: bool,
        frame: &mut Frame,
    ) -> Result<(Option<Rule<'s>>, Option<ZoomNote>), BindError> {
        let (layer, limits) = (self.layer, self.limits);
        let line = layer.kind == GeomKind::Line;
        let uniform = [TOLERANCE, MIN_SIZE]
            .iter()
            .all(|&k| !self.knobs.reads_class(k));
        let zoom_cut = if uniform {
            Some(self.geometry(z, [None; 2], frame)?)
        } else {
            None
        };
        let grid_values = self
            .knobs
            .at(GRID_SIZE, z, [None; 2], frame)
            .zip(self.knobs.at(GRID_LIMIT, z, [None; 2], frame));
        let grid = grid_values
            .map(|(size, limit)| {
                label_cells(size, limit).map_err(|m| self.profile_err(format!("{m} at zoom {z}")))
            })
            .transpose()?;
        let smooth_px = self
            .knobs
            .at(SMOOTH, z, [None; 2], frame)
            .map(|px| {
                (px.is_finite() && (0.0..=16.0).contains(&px))
                    .then_some(px)
                    .ok_or_else(|| {
                        self.profile_err(format!(
                            "smooth = {px} at zoom {z} must be a radius from 0 to 16 px"
                        ))
                    })
            })
            .transpose()?
            .filter(|&px| px > 0.0);

        let zoom_row = KnownRow {
            zoom: z,
            key: [None; 2],
        };
        let at_zoom: Vec<(Program, Vec<Expr>, Vec<Expr>)> = b
            .views
            .iter()
            .map(|view| {
                let program = view.specialize(&zoom_row, Level(0));
                let (hoisted, residual): (Vec<_>, Vec<_>) = b
                    .outputs
                    .filter
                    .map_or_else(Vec::new, |w| program.conjuncts(w))
                    .into_iter()
                    .partition(|(level, _)| *level <= CLASS_LEVEL);
                let exprs = |parts: Vec<(Level, Expr)>| parts.into_iter().map(|(_, e)| e).collect();
                (program, exprs(hoisted), exprs(residual))
            })
            .collect();
        let mut programs = Vec::new();
        let mut geos: Vec<(f64, f64)> = Vec::new();
        let mut by_key: BTreeMap<(usize, ClassKey<'s>), u32> = BTreeMap::new();
        let mut sources = Vec::new();
        for (i, (ds, d)) in self.datasets.iter().enumerate() {
            let v = b.view_of[i];
            let (at_zoom, hoisted, _) = &at_zoom[v];
            let mut shards = Vec::with_capacity(d.shards.len());
            for view in &d.shards {
                let codes = view.class_count();
                let mut class_program = Vec::with_capacity(codes);
                for code in 0..codes as u16 {
                    let key = view.class(code);
                    let p = match by_key.get(&(v, key)) {
                        Some(&p) => p,
                        None => {
                            let known = KnownRow { zoom: z, key };
                            let p = match class_program_of(
                                at_zoom, &b.outputs, hoisted, &known, line, frame,
                            ) {
                                None => NONE,
                                Some((program, gate)) => {
                                    let (tolerance, min_size) = match zoom_cut {
                                        Some(cut) => cut,
                                        None => self.geometry(z, key, frame)?,
                                    };
                                    geos.push((tolerance, min_size));
                                    programs.push(ClassProgram {
                                        program,
                                        gate,
                                        cut: self.cut(z, tolerance, min_size),
                                    });
                                    programs.len() as u32 - 1
                                }
                            };
                            by_key.insert((v, key), p);
                            p
                        }
                    };
                    class_program.push(p);
                }
                let columns = b
                    .paths
                    .iter()
                    .map(|p| {
                        p.as_deref()
                            .and_then(|p| d.attribute(p))
                            .map_or(Column::Null, |a| {
                                if line {
                                    view.tuple_column(a)
                                } else {
                                    view.column(a)
                                }
                            })
                    })
                    .collect();
                shards.push(ShardRule {
                    view: *view,
                    class_program,
                    columns,
                    views: Arc::default(),
                    alongs: Arc::default(),
                });
            }
            if shards
                .iter()
                .any(|s| s.class_program.iter().any(|&p| p != NONE))
            {
                sources.push(Source {
                    ds: *ds,
                    pins: limits.shared_stretches.contains(ds),
                    shards,
                });
            }
        }
        let tolerance = geos.iter().map(|g| g.0).fold(0.0, f64::max);
        let (union_at_zoom, _, residual) = &at_zoom[0];
        let note = explain.then(|| {
            let mut classes: BTreeMap<ClassKey<'_>, u32> = BTreeMap::new();
            for (&(_, key), &p) in &by_key {
                let kept = classes.entry(key).or_insert(p);
                if *kept == NONE {
                    *kept = p;
                }
            }
            let range = |of: fn(&(f64, f64)) -> f64| {
                let (lo, hi) = (geos.iter().map(of))
                    .fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
                if lo > hi {
                    zoom_cut.map_or("none kept".to_owned(), |g| of(&g).to_string())
                } else if lo == hi {
                    lo.to_string()
                } else {
                    format!("{lo} to {hi} by class")
                }
            };
            ZoomNote::new(&ZoomParts {
                tolerance: range(|g| g.0),
                min_size: range(|g| g.1),
                grid: grid_values,
                merge: layer
                    .merge
                    .union()
                    .then(|| "union of equal attributes".to_owned()),
                smooth: smooth_px.map(|px| (px, tolerance)),
                classes: &classes,
                at_zoom: union_at_zoom,
                outputs: &b.outputs,
                residual,
            })
        });
        if sources.is_empty() {
            return Ok((None, note));
        }

        let steps_per_px = world_per_px(z) / f64::from(1u32 << GRID_SHIFT);
        let smooth = smooth_px.map(|px| Smooth {
            radius: px * steps_per_px,
            tol: tolerance * steps_per_px,
        });
        let spacing = layer
            .labels
            .and_then(|l| l.spacing_px.map(|px| (px, l.path)));
        let vertex_tol = programs
            .iter()
            .map(|p| margin(limits.finest_tolerance_px, p.cut.vertex_t))
            .max()
            .unwrap_or(0);
        let (buffer, margin) = if line {
            let buffer = match spacing {
                Some((px, _)) => (world_per_px(z) * f64::from(px)).ceil() as i64,
                None => ((1i64 << 19) >> z).max(1),
            };
            (buffer, vertex_tol)
        } else {
            (0, 0)
        };
        let weld = if layer.raised.is_some() {
            let steps = vertex_tol as f64 * 2f64.powi(i32::from(z) - 19);
            (steps.ceil() as i64 + 1).min(i64::from(EXTENT))
        } else {
            0
        };
        let label = b.label.map(|l| LabelRule {
            anchors: spacing.map(|(px, path)| Anchors {
                every: tessera::anchor_every(px, z),
                reach: f64::from(px) * steps_per_px,
                path,
            }),
            ..l
        });
        let stroke_rows = line && reads_stroke_per_range(&programs, &b.outputs);
        let rule = Rule {
            layer: self.index,
            zoom: z,
            kind: layer.kind,
            raised: layer.raised,
            yields: layer
                .attributes
                .iter()
                .position(|(name, _)| name == Layer::YIELDS),
            weld,
            buffer,
            margin,
            merge: layer.merge.union() && layer.kind == GeomKind::Polygon,
            check_union: true,
            smooth,
            sources,
            programs,
            outputs: b.outputs.clone(),
            stroke_rows,
            grid,
            label,
            altitudes: None,
        };
        Ok((Some(rule), note))
    }
}

fn class_program_of(
    at_zoom: &Program,
    outputs: &Outputs,
    hoisted: &[Expr],
    known: &KnownRow<'_>,
    line: bool,
    frame: &mut Frame,
) -> Option<(Program, Gate)> {
    if hoisted
        .iter()
        .any(|e| e.eval(known, frame) != Value::Bool(true))
    {
        return None;
    }
    let mut program = at_zoom.specialize(known, CLASS_LEVEL);
    let mut gate = Gate::default();
    let checks = [
        (outputs.filter, Check::Filter),
        (outputs.min_zoom, Check::MinZoom),
        (outputs.max_zoom, Check::MaxZoom),
    ];
    for (k, (out, check)) in checks.into_iter().enumerate() {
        let Some(i) = out else {
            continue;
        };
        if let Some(v) = program.constant(i) {
            if !check.pass(v, known.zoom) {
                return None;
            }
            continue;
        }
        if !line || program.level(i) <= ROW_LEVEL {
            gate.row.0[k] = Some((i, check));
            continue;
        }
        if matches!(check, Check::Filter) {
            let rest = program.split(i, ROW_LEVEL);
            if program.constant(i).is_none() {
                gate.row.0[k] = Some((i, check));
            }
            gate.range.0[k] = Some((rest, check));
        } else {
            gate.range.0[k] = Some((i, check));
        }
    }
    Some((program, gate))
}

fn reads_stroke_per_range(programs: &[ClassProgram], outputs: &Outputs) -> bool {
    programs.iter().any(|cp| {
        let columns = outputs.columns.iter().map(|&(i, _)| i);
        cp.gate.range.outputs().chain(columns).any(|i| {
            [FACT, SCALE, ID, CLIMATE_SLOT, ALTITUDE_SLOT]
                .iter()
                .any(|&s| cp.program.reads(i, s))
        })
    })
}

fn declared(a: &Attribute) -> Option<OutType> {
    a.ty.map(|ColumnType::F32| OutType::F32)
}

fn out_type(ty: Type) -> OutType {
    match ty {
        Type::Bool => OutType::Bool,
        Type::Int => OutType::I64,
        Type::Float => OutType::F64,
        _ => OutType::Str,
    }
}

fn compile(
    profile: &Profile,
    layer: &Layer,
    schema: &dyn Schema,
    registry: &Registry,
) -> Result<(Program, Outputs), ExprError> {
    let program = Program::compile(&profile.unit(layer), schema, registry)?;
    let typed = |name: &str| {
        let i = program.output(name).expect("the layer's unit declares it");
        (i, out_type(program.output_type(i)))
    };
    let mut columns: Vec<_> = layer
        .attributes
        .iter()
        .map(|(name, a)| {
            let (i, ty) = typed(&format!("attributes.{name}"));
            (i, declared(a).unwrap_or(ty))
        })
        .collect();
    let attrs = columns.len();
    columns.extend(layer.rank.iter().map(|_| typed("rank")));
    let outputs = Outputs {
        filter: program.output("where"),
        min_zoom: program.output("feature_min_zoom"),
        max_zoom: program.output("feature_max_zoom"),
        columns,
        attrs,
    };
    Ok((program, outputs))
}

const TOLERANCE: usize = 0;
const MIN_SIZE: usize = 1;
const GRID_SIZE: usize = 2;
const GRID_LIMIT: usize = 3;
const SMOOTH: usize = 4;

struct Knobs {
    program: Program,
    by_class: Program,
    values: [Option<Knob>; Layer::KNOBS.len()],
}

#[derive(Clone, Copy)]
enum Knob {
    Const(f64),
    Output(usize),
}

impl Knobs {
    fn compile(profile: &Profile, layer: &Layer, registry: &Registry) -> Result<Knobs, ExprError> {
        let program = Program::compile(&profile.zoom_unit(layer), &ZoomSchema, registry)?;
        let by_class = Program::compile(&profile.class_unit(layer), &ClassSchema, registry)?;
        let mut values = [None; Layer::KNOBS.len()];
        for (k, ((value, key), slot)) in layer
            .knobs()
            .into_iter()
            .zip(Layer::KNOBS)
            .zip(&mut values)
            .enumerate()
        {
            let of = if Layer::CLASS_KNOBS.contains(&k) {
                &by_class
            } else {
                &program
            };
            *slot = value.map(|v| match v {
                ZoomValue::Number(x) => Knob::Const(*x),
                ZoomValue::Expr(_) => Knob::Output(of.output(key).expect("declared")),
            });
        }
        Ok(Knobs {
            program,
            by_class,
            values,
        })
    }

    fn reads_class(&self, k: usize) -> bool {
        matches!(self.values[k], Some(Knob::Output(i)) if self.by_class.level(i) >= CLASS_LEVEL)
    }

    fn at(&self, k: usize, z: u8, key: ClassKey<'_>, frame: &mut Frame) -> Option<f64> {
        match self.values[k]? {
            Knob::Const(x) => Some(x),
            Knob::Output(i) => {
                let known = KnownRow { zoom: z, key };
                let program = if Layer::CLASS_KNOBS.contains(&k) {
                    &self.by_class
                } else {
                    &self.program
                };
                match program.row(&known, frame).eval(i) {
                    Value::Float(x) => Some(x),
                    _ => None,
                }
            }
        }
    }
}

// A label cell is a quadtree node inside the tile: 256 / size_px must be a power of two.
fn label_cells(size: f64, limit: f64) -> Result<LabelCells, String> {
    if !(1.0..=256.0).contains(&size) || size.fract() != 0.0 || !(size as u32).is_power_of_two() {
        return Err(format!(
            "label_grid.size_px = {size} must be a power of two from 1 to 256"
        ));
    }
    if !(0.0..=f64::from(u32::MAX)).contains(&limit) || limit.fract() != 0.0 {
        return Err(format!(
            "label_grid.limit = {limit} must be a whole number of points"
        ));
    }
    Ok(LabelCells {
        level: ((256.0 / size) as u32).trailing_zeros(),
        limit: limit as u32,
    })
}

fn class_name(key: ClassKey<'_>) -> String {
    let part = |b: Option<&[u8]>| b.map(|b| String::from_utf8_lossy(b).into_owned());
    match (part(key[0]), part(key[1])) {
        (Some(s), Some(c)) => format!("class {s}/{c}"),
        (Some(x), None) => format!("subtype {x}"),
        (None, Some(x)) => format!("class {x}"),
        (None, None) => "any class".to_owned(),
    }
}
