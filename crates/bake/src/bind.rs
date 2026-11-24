use std::collections::BTreeMap;

use kiln_core::{ClassKey, DatasetId, GeomKind, KeepZoom, world_per_px};
use kiln_expr::{Expr, ExprError, Frame, Level, Program, Registry, Schema, Type, Unit, Value};
use kiln_mlt::OutType;
use kiln_profile::{Layer, Profile, Scalar, ZoomValue};
use kiln_settings::Limits;
use kiln_store::{Column, DatasetManifest, DatasetView, Store};

use crate::row::{CLASS_LEVEL, KnownRow, LayerSchema, ROW_LEVEL, ZoomSchema, expr_type};
use crate::rule::{
    Check, ClassProgram, Gate, LabelCells, LayerOut, NONE, Outputs, Rule, ShardRule, SortKey,
    Source, margin,
};

// A profile bound to one store: names resolved, class codes mapped, programs specialized per zoom.
pub struct BoundProfile<'s> {
    pub(crate) layers: Vec<LayerOut>,
    // zooms[z]: the rules of zoom z in layer order.
    pub(crate) zooms: Vec<Vec<Rule<'s>>>,
}

impl<'s> BoundProfile<'s> {
    pub(crate) fn at(&self, z: u8) -> &[Rule<'s>] {
        self.zooms.get(usize::from(z)).map_or(&[], Vec::as_slice)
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
    #[error("layer {layer}: {source}")]
    Expr { layer: String, source: ExprError },
    #[error("layer {layer}: {message}")]
    Profile { layer: String, message: String },
}

// Per (layer, zoom): binds against the store, drops class keys no row can pass, specializes per class key.
pub fn bind<'s>(
    profile: &Profile,
    store: &'s Store,
    registry: &Registry,
) -> Result<BoundProfile<'s>, BindError> {
    let limits = &store.manifest().limits;
    let mut layers = Vec::with_capacity(profile.layers.len());
    let mut zooms: Vec<Vec<Rule<'s>>> = Vec::new();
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
        for z in layer.min_zoom..=top {
            if let Some(rule) = shape.rule(z, &mut frame)? {
                if zooms.len() <= usize::from(z) {
                    zooms.resize_with(usize::from(z) + 1, Vec::new);
                }
                zooms[usize::from(z)].push(rule);
            }
        }
        layers.push(LayerOut {
            name: layer.name.clone(),
            min_zoom: layer.min_zoom,
            max_zoom: top,
            fields: shape.fields,
        });
    }
    Ok(BoundProfile { layers, zooms })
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
    knobs: Knobs,
    // None when the store holds none of the layer's datasets.
    bound: Option<Bound>,
}

struct Bound {
    program: Program,
    outputs: Outputs,
    sort: Option<SortKey>,
    // Per store path of the schema: the path when an expression reads it.
    paths: Vec<Option<String>>,
    stroke_rows: bool,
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
        let expr = |source| BindError::Expr {
            layer: layer.name.clone(),
            source,
        };
        let mut shape = Shape {
            profile,
            layer,
            index: index as u16,
            limits: &store.manifest().limits,
            fields: Vec::new(),
            knobs: Knobs::compile(profile, layer, registry).map_err(expr)?,
            bound: None,
            datasets,
        };
        if shape.datasets.is_empty() {
            // As the metadata lists it: every attribute a string.
            shape.fields = layer
                .attributes
                .iter()
                .map(|(name, _)| (name.clone(), OutType::Str))
                .collect();
            return Ok(shape);
        }
        let schema = LayerSchema::new(layer.kind, shared_paths(&shape.datasets));
        let (program, outputs, sort) = compile(profile, layer, &schema, registry).map_err(expr)?;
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
        shape.bound = Some(Bound {
            program,
            outputs,
            sort,
            paths: schema.used().map(|p| p.map(str::to_owned)).collect(),
            stroke_rows: layer.kind == GeomKind::Line && schema.reads_fact(),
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
            .at(k, z, frame)
            .ok_or_else(|| self.profile_err(format!("{} is null at zoom {z}", KNOBS[k])))
    }

    fn rule(&self, z: u8, frame: &mut Frame) -> Result<Option<Rule<'s>>, BindError> {
        let Some(b) = &self.bound else {
            return Ok(None);
        };
        let (layer, limits) = (self.layer, self.limits);
        let point = layer.kind == GeomKind::Point;
        let tolerance = self.knob(TOLERANCE, z, frame)?;
        let min_size = self.knob(MIN_SIZE, z, frame)?;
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
        let buffer_px = if point {
            0.0
        } else {
            self.knob(BUFFER, z, frame)?
        };
        // Keep the read within one tile, the tolerance inside the square, and the smallest shown hole below a tile.
        let caps = [
            (BUFFER, buffer_px, 128.0),
            (TOLERANCE, tolerance, 60.0),
            (MIN_SIZE, min_size, 240.0),
        ];
        if let Some((k, v, cap)) = caps.into_iter().find(|&(_, v, cap)| v > cap) {
            return Err(self.profile_err(format!(
                "{} = {v} at zoom {z} must be at most {cap}",
                KNOBS[k]
            )));
        }
        let grid = match (
            self.knobs.at(GRID_SIZE, z, frame),
            self.knobs.at(GRID_LIMIT, z, frame),
        ) {
            (Some(size), Some(limit)) => Some(
                label_cells(size, limit)
                    .map_err(|m| self.profile_err(format!("{m} at zoom {z}")))?,
            ),
            _ => None,
        };

        let at_zoom = b.program.specialize(
            &KnownRow {
                zoom: z,
                key: [None; 2],
            },
            Level(0),
        );
        let hoisted: Vec<Expr> = b.outputs.filter.map_or_else(Vec::new, |w| {
            at_zoom
                .conjuncts(w)
                .into_iter()
                .filter(|(level, _)| *level <= CLASS_LEVEL)
                .map(|(_, e)| e)
                .collect()
        });
        let mut programs = Vec::new();
        let mut by_key: BTreeMap<[Option<&'s [u8]>; 2], u32> = BTreeMap::new();
        let mut sources = Vec::new();
        for (ds, d) in &self.datasets {
            let mut shards = Vec::with_capacity(d.shards.len());
            for view in &d.shards {
                let codes = view.class_count();
                let mut class_program = Vec::with_capacity(codes);
                for code in 0..codes as u16 {
                    let key = view.class(code);
                    let p = *by_key.entry(key).or_insert_with(|| {
                        let known = KnownRow { zoom: z, key };
                        class_program_of(&at_zoom, &b.outputs, &hoisted, &known, frame).map_or(
                            NONE,
                            |cp| {
                                programs.push(cp);
                                programs.len() as u32 - 1
                            },
                        )
                    });
                    if p != NONE {
                        self.earliest(*ds, key, z)?;
                    }
                    class_program.push(p);
                }
                let line = layer.kind == GeomKind::Line;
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
                sources.push(Source { ds: *ds, shards });
            }
        }
        if sources.is_empty() {
            return Ok(None);
        }

        let vertex_t = KeepZoom::threshold(z, tolerance / limits.finest_tolerance_px);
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
                (buffer_px * world_per_px(z)).ceil() as i64,
                margin(limits.finest_tolerance_px, vertex_t),
            )
        };
        Ok(Some(Rule {
            layer: self.index,
            zoom: z,
            kind: layer.kind,
            extent: self.profile.extent,
            buffer,
            margin,
            part_t,
            vertex_t,
            merge: layer.merge && layer.kind == GeomKind::Polygon,
            ids: layer.feature_ids && !layer.merge && layer.kind != GeomKind::Line,
            sources,
            programs,
            outputs: b.outputs.clone(),
            sort: b.sort,
            stroke_rows: b.stroke_rows,
            grid,
        }))
    }

    fn earliest(&self, ds: DatasetId, key: [Option<&[u8]>; 2], z: u8) -> Result<(), BindError> {
        if self.limits.earliest_zoom.is_empty() {
            return Ok(());
        }
        let [subtype, class] = key.map(|v| v.map(|b| String::from_utf8_lossy(b).into_owned()));
        let key = ClassKey { subtype, class };
        if self.limits.earliest_zoom_for(ds, &key) <= z {
            return Ok(());
        }
        let mut name = ds.to_string();
        for part in [&key.subtype, &key.class].into_iter().flatten() {
            name = format!("{name}.{part}");
        }
        Err(self.limit(
            &format!("limits.earliest_zoom.\"{name}\""),
            z.to_string(),
            format!("class {name} shows from zoom {z}"),
        ))
    }
}

// None when no row of the class can pass: a hoisted `where` conjunct is not true, or a gate folds to a failing constant.
fn class_program_of(
    at_zoom: &Program,
    outputs: &Outputs,
    hoisted: &[Expr],
    known: &KnownRow<'_>,
    frame: &mut Frame,
) -> Option<ClassProgram> {
    if hoisted
        .iter()
        .any(|e| e.eval(known, frame) != Value::Bool(true))
    {
        return None;
    }
    let program = at_zoom.specialize(known, CLASS_LEVEL);
    let mut level = Level(0);
    let mut open = |out: Option<usize>, check: Check| -> Option<bool> {
        let Some(i) = out else {
            return Some(false);
        };
        match program.constant(i) {
            Some(v) => check.pass(v, known.zoom).then_some(false),
            None => {
                level = level.max(program.level(i));
                Some(true)
            }
        }
    };
    let filter = open(outputs.filter, Check::Filter)?;
    let min_zoom = open(outputs.min_zoom, Check::MinZoom)?;
    let max_zoom = open(outputs.max_zoom, Check::MaxZoom)?;
    Some(ClassProgram {
        program,
        gate: Gate {
            filter,
            min_zoom,
            max_zoom,
            level,
        },
    })
}

// The store paths readable in every dataset of the layer: present, not absent, of one type.
fn shared_paths(datasets: &[(DatasetId, DatasetView<'_>)]) -> Vec<(String, Type)> {
    let ty = |d: &DatasetManifest, path: &str| {
        let absent = d.absent.iter().any(|a| {
            path == a
                || path
                    .strip_prefix(a.as_str())
                    .is_some_and(|r| r.starts_with('.'))
        });
        let found = d.attributes.iter().find(|a| a.path == path);
        found.filter(|_| !absent).map(|a| expr_type(a.kind))
    };
    let Some(((_, first), rest)) = datasets.split_first() else {
        return Vec::new();
    };
    first
        .manifest
        .attributes
        .iter()
        .filter_map(|a| {
            let t = ty(first.manifest, &a.path)?;
            rest.iter()
                .all(|(_, d)| ty(d.manifest, &a.path) == Some(t))
                .then(|| (a.path.clone(), t))
        })
        .collect()
}

fn tables(unit: &mut Unit, profile: &Profile) {
    for t in &profile.tables {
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
) -> Result<(Program, Outputs, Option<SortKey>), ExprError> {
    let mut base = Unit::new();
    tables(&mut base, profile);
    for (name, source) in &layer.lets {
        base.define(name, source);
    }
    let mut unit = base.clone();
    let mut count = 0;
    let mut add = |unit: &mut Unit, name: &str, ty: Type, source: &str| {
        unit.output(name, ty, source);
        count += 1;
        count - 1
    };
    let mut outputs = Outputs {
        filter: None,
        min_zoom: None,
        max_zoom: None,
        columns: Vec::with_capacity(layer.attributes.len() + 1),
        attrs: layer.attributes.len(),
    };
    let gates = [
        (&mut outputs.filter, "where", &layer.filter, Type::Bool),
        (
            &mut outputs.min_zoom,
            "feature_min_zoom",
            &layer.feature_min_zoom,
            Type::Int,
        ),
        (
            &mut outputs.max_zoom,
            "feature_max_zoom",
            &layer.feature_max_zoom,
            Type::Int,
        ),
    ];
    for (slot, name, source, ty) in gates {
        *slot = source.as_deref().map(|s| add(&mut unit, name, ty, s));
    }
    let typed = layer
        .attributes
        .iter()
        .map(|(name, source)| (format!("attributes.{name}"), source.as_str()))
        .chain(
            layer
                .sort
                .iter()
                .map(|s| ("sort".to_owned(), s.expr.as_str())),
        );
    for (name, source) in typed {
        let ty = infer(&base, &name, source, schema, registry)?;
        outputs
            .columns
            .push((add(&mut unit, &name, ty, source), out_type(ty)));
    }
    let sort = layer.sort.as_ref().map(|s| SortKey {
        ty: outputs.columns[outputs.attrs].1,
        descending: s.descending,
    });
    Ok((Program::compile(&unit, schema, registry)?, outputs, sort))
}

// The first of str, int, float and bool the expression compiles to.
fn infer(
    base: &Unit,
    name: &str,
    source: &str,
    schema: &dyn Schema,
    registry: &Registry,
) -> Result<Type, ExprError> {
    let attempt = |ty: Type| {
        let mut unit = base.clone();
        unit.output(name, ty, source);
        Program::compile(&unit, schema, registry).map(|_| ty)
    };
    attempt(Type::Str).or_else(|e| {
        [Type::Int, Type::Float, Type::Bool]
            .into_iter()
            .find_map(|ty| attempt(ty).ok())
            .ok_or(e)
    })
}

const BUFFER: usize = 0;
const TOLERANCE: usize = 1;
const MIN_SIZE: usize = 2;
const GRID_SIZE: usize = 3;
const GRID_LIMIT: usize = 4;
const KNOBS: [&str; 5] = [
    "buffer_px",
    "tolerance_px",
    "min_size_px",
    "label_grid.size_px",
    "label_grid.limit",
];

// A layer's zoom-only numbers: constants, or outputs of one program over `zoom` and the tables.
struct Knobs {
    program: Program,
    values: [Option<Knob>; 5],
}

#[derive(Clone, Copy)]
enum Knob {
    Const(f64),
    Output(usize),
}

impl Knobs {
    fn compile(profile: &Profile, layer: &Layer, registry: &Registry) -> Result<Knobs, ExprError> {
        let grid = layer.label_grid.as_ref();
        let given = [
            layer.buffer_px.as_ref(),
            Some(&layer.tolerance_px),
            Some(&layer.min_size_px),
            grid.map(|g| &g.size_px),
            grid.map(|g| &g.limit),
        ];
        let mut unit = Unit::new();
        tables(&mut unit, profile);
        let mut outputs = 0;
        let mut values = [None; 5];
        for ((value, key), slot) in given.into_iter().zip(KNOBS).zip(&mut values) {
            *slot = value.map(|v| match v {
                ZoomValue::Number(x) => Knob::Const(*x),
                ZoomValue::Expr(source) => {
                    unit.output(key, Type::Float, source);
                    outputs += 1;
                    Knob::Output(outputs - 1)
                }
            });
        }
        Ok(Knobs {
            program: Program::compile(&unit, &ZoomSchema, registry)?,
            values,
        })
    }

    fn at(&self, k: usize, z: u8, frame: &mut Frame) -> Option<f64> {
        match self.values[k]? {
            Knob::Const(x) => Some(x),
            Knob::Output(i) => {
                let known = KnownRow {
                    zoom: z,
                    key: [None; 2],
                };
                match self.program.row(&known, frame).eval(i) {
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
