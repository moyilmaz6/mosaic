use std::collections::BTreeMap;

use kiln_core::{DatasetId, GRID_SHIFT, GeomKind, KeepZoom, world_per_px};
use kiln_expr::{Expr, ExprError, Frame, Level, Program, Registry, Schema, Type, Value};
use kiln_geom::Gap;
use kiln_mlt::OutType;
use kiln_profile::{
    Attribute, Check, ClassSchema, ColumnType, Layer, Profile, ZoomSchema, ZoomValue,
};
use kiln_settings::Limits;
use kiln_store::{Column, DatasetView, Store};

use crate::explain::{ColumnNote, LayerNote, ZoomNote, ZoomParts};
use crate::row::{CLASS_LEVEL, FACT, KnownRow, LayerSchema, ROW_LEVEL, SCALE};
use crate::rule::{
    ClassProgram, Cut, Gate, LabelCells, LayerOut, NONE, Outputs, Rule, ShardRule, Smooth, Source,
    margin,
};

// A store's class key: subtype, then class.
type ClassKey<'s> = [Option<&'s [u8]>; 2];

// A profile bound to one store: names resolved, class codes mapped, programs specialized per zoom.
pub struct BoundProfile<'s> {
    pub(crate) layers: Vec<LayerOut>,
    // zooms[z]: the rules of zoom z in layer order.
    pub(crate) zooms: Vec<Vec<Rule<'s>>>,
    // Per layer, what `explain` prints; empty unless bound for it.
    pub(crate) notes: Vec<LayerNote>,
}

impl<'s> BoundProfile<'s> {
    pub(crate) fn at(&self, z: u8) -> &[Rule<'s>] {
        self.zooms.get(usize::from(z)).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn check_union(&mut self, on: bool) {
        for rule in self.zooms.iter_mut().flatten() {
            rule.check_union = on;
        }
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

// Per (layer, zoom): binds against the store, drops class keys no row can pass, specializes per class key.
pub fn bind<'s>(
    profile: &Profile,
    store: &'s Store,
    registry: &Registry,
) -> Result<BoundProfile<'s>, BindError> {
    bind_with(profile, store, registry, false)
}

// What the profile does to the store: per layer and zoom, the classes kept, the residual expressions
// and the output columns.
pub fn explain(profile: &Profile, store: &Store, registry: &Registry) -> Result<String, BindError> {
    Ok(bind_with(profile, store, registry, true)?
        .explain()
        .to_string())
}

fn bind_with<'s>(
    profile: &Profile,
    store: &'s Store,
    registry: &Registry,
    explain: bool,
) -> Result<BoundProfile<'s>, BindError> {
    let limits = &store.manifest().limits;
    let mut layers = Vec::with_capacity(profile.layers.len());
    let mut zooms: Vec<Vec<Rule<'s>>> = Vec::new();
    let mut notes = Vec::with_capacity(profile.layers.len());
    let mut frame = Frame::new();
    for (index, layer) in profile.layers.iter().enumerate() {
        let shape = Shape::new(profile, layer, index, store, registry)?;
        let top = layer.max_zoom.min(profile.max_zoom);
        if top > limits.max_zoom {
            return Err(shape.limit(
                "limits.max_zoom",
                top.to_string(),
                format!("the layer shows up to zoom {top}"),
            ));
        }
        let mut zoom_notes = Vec::new();
        if let Some(b) = &shape.bound {
            for z in layer.min_zoom..=top {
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
            min_zoom: layer.min_zoom,
            max_zoom: top,
            fields: shape.fields,
        });
    }
    Ok(BoundProfile {
        layers,
        zooms,
        notes,
    })
}

// The zoom-independent part of a layer's rules, checked against the store.
struct Shape<'a, 's> {
    profile: &'a Profile,
    layer: &'a Layer,
    index: u16,
    limits: &'s Limits,
    // The layer's datasets present in the store, in DatasetId order.
    datasets: Vec<(DatasetId, DatasetView<'s>)>,
    fields: Vec<(String, OutType)>,
    columns: Vec<ColumnNote>,
    // The shared lets the layer reads.
    shared: Vec<String>,
    knobs: Knobs,
    // None when the store holds none of the layer's datasets.
    bound: Option<Bound>,
}

struct Bound {
    // The layer's program over the union of its datasets' names, then one per set of names some
    // dataset lacks, those read as null; `view_of[d]` is dataset d's.
    views: Vec<Program>,
    view_of: Vec<usize>,
    outputs: Outputs,
    sort: Option<OutType>,
    // Per store path of the schema: the path when an expression reads it.
    paths: Vec<Option<String>>,
}

impl<'a, 's> Shape<'a, 's> {
    fn new(
        profile: &'a Profile,
        layer: &'a Layer,
        index: usize,
        store: &'s Store,
        registry: &Registry,
    ) -> Result<Shape<'a, 's>, BindError> {
        let mut ids = layer.from.clone();
        ids.sort_unstable();
        ids.dedup();
        let datasets: Vec<_> = ids
            .into_iter()
            .filter_map(|ds| Some((ds, store.dataset(ds)?)))
            .collect();
        let expr = |e| BindError::Expr {
            layer: layer.name.clone(),
            message: profile.render(layer, &e),
        };
        let mut shape = Shape {
            profile,
            layer,
            index: index as u16,
            limits: &store.manifest().limits,
            fields: Vec::new(),
            columns: Vec::new(),
            shared: Vec::new(),
            knobs: Knobs::compile(profile, layer, registry).map_err(expr)?,
            bound: None,
            datasets,
        };
        if shape.datasets.is_empty() {
            // As the metadata lists it: every attribute a string unless its type is declared.
            shape.fields = layer
                .attributes
                .iter()
                .map(|(name, a)| (name.clone(), declared(a).unwrap_or(OutType::Str)))
                .collect();
            return Ok(shape);
        }
        let schema = LayerSchema::new(layer.kind, &shape.datasets);
        let (program, outputs, sort) = compile(profile, layer, &schema, registry).map_err(expr)?;
        let mut views = vec![program];
        let mut lacking: Vec<Vec<usize>> = vec![Vec::new()];
        let mut view_of = Vec::with_capacity(shape.datasets.len());
        for d in 0..shape.datasets.len() {
            let lacks = schema.lacks(d);
            let v = match lacking.iter().position(|l| *l == lacks) {
                Some(v) => v,
                None => {
                    let (view, ..) =
                        compile(profile, layer, &schema.seen_from(d), registry).map_err(expr)?;
                    views.push(view);
                    lacking.push(lacks);
                    views.len() - 1
                }
            };
            view_of.push(v);
        }
        let program = &views[0];
        if layer.kind == GeomKind::Line
            && let Some(&(i, _)) = outputs.columns.get(outputs.attrs)
            && program.level(i) > ROW_LEVEL
        {
            return Err(shape.profile_err(
                "sort in a line layer may read the class and the stroke, not range fields"
                    .to_owned(),
            ));
        }
        shape.fields = layer
            .attributes
            .iter()
            .zip(&outputs.columns)
            .map(|((name, _), &(_, ty))| (name.clone(), ty))
            .collect();
        shape.columns = layer
            .attributes
            .iter()
            .map(|(name, _)| (name.as_str(), false))
            .chain(layer.sort.iter().map(|_| ("sort", true)))
            .zip(&outputs.columns)
            .map(|((name, sort), &(i, _))| ColumnNote {
                name: name.to_owned(),
                ty: program.output_type(i),
                level: program.level(i),
                sort,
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
            sort,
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

    fn knob(&self, k: usize, z: u8, frame: &mut Frame) -> Result<f64, BindError> {
        self.knobs
            .at(k, z, [None; 2], frame)
            .ok_or_else(|| self.profile_err(format!("{} is null at zoom {z}", Layer::KNOBS[k])))
    }

    // The tolerance and the minimum size in px at zoom `z` for a class key, within the limits and caps.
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
        // Keep the tolerance inside the square, and the smallest shown hole below a tile.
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
        Cut {
            part_t: if self.layer.kind == GeomKind::Point {
                KeepZoom::threshold(z, 1.0)
            } else {
                KeepZoom::threshold(z, min_size / limits.size_floor_px)
            },
            vertex_t: KeepZoom::threshold(z, tolerance / limits.finest_tolerance_px)
                .max(KeepZoom::ANCHOR),
        }
    }

    // Gap closing at zoom `z` in tile units, within the buffer; None when it closes and drops nothing.
    fn gap(
        &self,
        z: u8,
        buffer_px: f64,
        gap_px: f64,
        min_px: f64,
    ) -> Result<Option<Gap>, BindError> {
        if ![gap_px, min_px].iter().all(|v| v.is_finite() && *v >= 0.0) {
            return Err(self.profile_err(format!(
                "merge.gap_px = {gap_px} and merge.min_size_px = {min_px} at zoom {z} must be 0 px or more"
            )));
        }
        let per_px = f64::from(self.profile.extent) / 256.0;
        let half = (gap_px * per_px / 2.0).round() as i32;
        let min_u = (min_px * per_px).ceil() as i64;
        if (half, min_u) == (0, 0) {
            return Ok(None);
        }
        let buffer_u = (buffer_px * per_px).floor() as i64;
        let need = (2 * i64::from(half) + 1).saturating_add(min_u);
        if buffer_u < need {
            return Err(self.profile_err(format!(
                "merge.gap_px = {gap_px} and merge.min_size_px = {min_px} at zoom {z} need buffer_px = {} or more, not {buffer_px}",
                need as f64 / per_px
            )));
        }
        Ok(Some(Gap {
            half,
            min_area2: 2 * min_u * min_u,
            whole: (buffer_u - 2 * i64::from(half) - 1) as i32,
        }))
    }

    // The rule at zoom `z`, and with `explain` what it prints for the zoom.
    fn rule(
        &self,
        b: &Bound,
        z: u8,
        explain: bool,
        frame: &mut Frame,
    ) -> Result<(Option<Rule<'s>>, Option<ZoomNote>), BindError> {
        let (layer, limits) = (self.layer, self.limits);
        let point = layer.kind == GeomKind::Point;
        let line = layer.kind == GeomKind::Line;
        // Numbers that read the class are evaluated for each class kept, the others once.
        let uniform = [TOLERANCE, MIN_SIZE]
            .iter()
            .all(|&k| !self.knobs.reads_class(k));
        let zoom_cut = if uniform {
            Some(self.geometry(z, [None; 2], frame)?)
        } else {
            None
        };
        let buffer_px = if point {
            0.0
        } else {
            self.knob(BUFFER, z, frame)?
        };
        // Keep the read within one tile.
        if buffer_px > 128.0 {
            return Err(self.profile_err(format!(
                "{} = {buffer_px} at zoom {z} must be at most 128",
                Layer::KNOBS[BUFFER]
            )));
        }
        let grid_values = self
            .knobs
            .at(GRID_SIZE, z, [None; 2], frame)
            .zip(self.knobs.at(GRID_LIMIT, z, [None; 2], frame));
        let grid = grid_values
            .map(|(size, limit)| {
                label_cells(size, limit).map_err(|m| self.profile_err(format!("{m} at zoom {z}")))
            })
            .transpose()?;

        let min_length = self
            .knobs
            .at(MIN_LENGTH, z, [None; 2], frame)
            .map(|px| {
                (px.is_finite() && px >= 0.0).then_some(px).ok_or_else(|| {
                    self.profile_err(format!(
                        "merge.min_length_px = {px} at zoom {z} must be a length of 0 px or more"
                    ))
                })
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
        let gap_px = layer
            .merge
            .polygons()
            .map(|m| -> Result<(f64, f64), BindError> {
                let min_px = match m.min_size_px {
                    Some(_) => self.knob(MERGE_MIN_SIZE, z, frame)?,
                    None => 0.0,
                };
                Ok((self.knob(MERGE_GAP, z, frame)?, min_px))
            })
            .transpose()?;
        let gap = gap_px
            .map(|(gap, min)| self.gap(z, buffer_px, gap, min))
            .transpose()?
            .flatten();

        let zoom_row = KnownRow {
            zoom: z,
            key: [None; 2],
        };
        // Per view: its program at this zoom, and the `where` conjuncts that need no more than the class, then the rest.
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
        // Per program, its tolerance and minimum size in px.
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
            // A class key is kept when any view keeps it.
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
                buffer: (!point).then_some(buffer_px),
                grid: grid_values,
                merge: if layer.merge.union() {
                    let mut text = "union of equal attributes".to_owned();
                    if let Some((gap, min)) = gap_px {
                        if gap > 0.0 {
                            text.push_str(&format!("; gaps under {gap} px closed"));
                        }
                        if min > 0.0 {
                            text.push_str(&format!("; results under {min} px dropped"));
                        }
                    }
                    Some(text)
                } else {
                    min_length.map(|px| match px {
                        0.0 => "lines joined end to end".to_owned(),
                        px => format!(
                            "lines joined end to end; spurs and lone pieces under {px} px dropped"
                        ),
                    })
                },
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

        // A point shows in the one tile whose half-open square holds it: no buffer, no margin.
        let (buffer, margin) = if point {
            (0, 0)
        } else {
            (
                (buffer_px * world_per_px(z)).ceil() as i64,
                programs
                    .iter()
                    .map(|p| margin(limits.finest_tolerance_px, p.cut.vertex_t))
                    .max()
                    .unwrap_or(0),
            )
        };
        let steps_per_px = world_per_px(z) / f64::from(1u32 << GRID_SHIFT);
        let smooth = smooth_px.map(|px| Smooth {
            radius: px * steps_per_px,
            tol: tolerance * steps_per_px,
        });
        let margin = margin + smooth.map_or(0, |s| (s.radius.ceil() as i64 + 1) << GRID_SHIFT);
        let stroke_rows = line && reads_stroke_per_range(&programs, &b.outputs);
        let rule = Rule {
            layer: self.index,
            zoom: z,
            kind: layer.kind,
            extent: self.profile.extent,
            buffer,
            margin,
            tolerance_px: tolerance,
            merge: layer.merge.union() && layer.kind == GeomKind::Polygon,
            check_union: true,
            smooth,
            gap,
            min_length: min_length.filter(|_| line),
            ids: layer.feature_ids,
            sources,
            programs,
            outputs: b.outputs.clone(),
            sort: b.sort,
            stroke_rows,
            grid,
        };
        Ok((Some(rule), note))
    }
}

// None when no row of the class can pass: a hoisted `where` conjunct is not true, or a gate folds to
// a failing constant. In a line layer, the `where` conjuncts that need no range field are checked per stroke.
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

// Whether a line rule's rows need the stroke: some per-range gate or column reads its length_m or mercator_scale.
fn reads_stroke_per_range(programs: &[ClassProgram], outputs: &Outputs) -> bool {
    programs.iter().any(|cp| {
        let columns = outputs.columns.iter().map(|&(i, _)| i);
        cp.gate
            .range
            .outputs()
            .chain(columns)
            .any(|i| cp.program.reads(i, FACT) || cp.program.reads(i, SCALE))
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

// The layer's one program: `where`, the feature zooms, the attributes, then the sort key.
fn compile(
    profile: &Profile,
    layer: &Layer,
    schema: &dyn Schema,
    registry: &Registry,
) -> Result<(Program, Outputs, Option<OutType>), ExprError> {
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
    columns.extend(layer.sort.iter().map(|_| typed("sort")));
    let sort = layer.sort.as_ref().map(|_| columns[attrs].1);
    let outputs = Outputs {
        filter: program.output("where"),
        min_zoom: program.output("feature_min_zoom"),
        max_zoom: program.output("feature_max_zoom"),
        columns,
        attrs,
    };
    Ok((program, outputs, sort))
}

const BUFFER: usize = 0;
const TOLERANCE: usize = 1;
const MIN_SIZE: usize = 2;
const GRID_SIZE: usize = 3;
const GRID_LIMIT: usize = 4;
const MIN_LENGTH: usize = 5;
const SMOOTH: usize = 6;
const MERGE_GAP: usize = 7;
const MERGE_MIN_SIZE: usize = 8;

// A layer's numbers: constants, or outputs of one program over `zoom` and the tables, and for the
// tolerance and the minimum size of another that may also read the class key.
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

    // Whether number `k` can differ between classes.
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
