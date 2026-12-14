use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::sync::Arc;

use kiln_core::{ALTITUDE, CLIMATE, DatasetId, KOPPEN};
use kiln_expr::{
    ExprError, KeyFrom, Level, LiteralSite, Program, Registry, Schema, Slot, Transliteration, Type,
    mix_entries,
};
use kiln_overture::{LogicalSchema, UnionSchema, rejected_literals};

use crate::Check;
use crate::profile::{Keys, Layer, Table, layer_unit, zoom_unit};
use crate::source::Scalar;
use crate::zoom::{ClassSchema, ZoomRow, ZoomSchema};

// A layer's program compiled against the union of its datasets' Overture schemas, as one of them sees it.
pub(crate) struct Compiled {
    pub dataset: DatasetId,
    // The dataset's own names: a name only another dataset has is not in it.
    pub schema: LogicalSchema,
    pub program: Program,
    pub reads: BTreeSet<&'static str>,
    pub climate: bool,
    pub altitude: bool,
}

impl Compiled {
    // False where the zoom alone already fails `where` or a feature zoom for every row of the dataset.
    pub(crate) fn shows_at(&self, z: u8) -> bool {
        let p = self.program.specialize(&ZoomRow(z), Level(0));
        [
            ("where", Check::Filter),
            ("feature_min_zoom", Check::MinZoom),
            ("feature_max_zoom", Check::MaxZoom),
        ]
        .into_iter()
        .all(|(name, check)| {
            p.output(name)
                .and_then(|i| p.constant(i))
                .is_none_or(|v| check.pass(v, z))
        })
    }
}

struct Recording<'a> {
    schema: UnionSchema<'a>,
    own: LogicalSchema,
    read: RefCell<BTreeSet<&'static str>>,
    climate: Cell<bool>,
    altitude: Cell<bool>,
}

impl Schema for Recording<'_> {
    fn slot(&self, name: &str) -> Option<(Slot, Type, Level)> {
        let found = self.schema.slot(name);
        if let Some((slot, ..)) = found
            && let Some(stored) = self.own.stored(slot)
        {
            self.read.borrow_mut().insert(stored);
        }
        if name == CLIMATE && found.is_some() {
            self.climate.set(true);
        }
        if name == ALTITUDE && found.is_some() {
            self.altitude.set(true);
        }
        found
    }

    fn missing(&self, name: &str) -> Option<String> {
        self.schema.missing(name)
    }
}

// Literals compared with the key or another closed column must be in the Overture vocabulary.
pub(crate) fn compile(
    tables: &[Table],
    shared: &[(String, String)],
    translit: Option<&Arc<Transliteration>>,
    layer: &Layer,
    registry: &Registry,
    keys: &Keys,
) -> Result<Vec<Compiled>, String> {
    let blame = |e: ExprError| render(layer, shared, &e);
    let knobs = zoom_unit(tables, shared, translit, layer, false);
    Program::compile(&knobs, &ZoomSchema, registry).map_err(blame)?;
    let per_class = zoom_unit(tables, shared, translit, layer, true);
    Program::compile(&per_class, &ClassSchema, registry).map_err(blame)?;

    let unit = layer_unit(tables, shared, translit, layer);
    let mut datasets = layer.from.clone();
    datasets.dedup();
    let members = datasets
        .into_iter()
        .map(|d| {
            let schema = match keys.get(&d.source()) {
                None => {
                    LogicalSchema::new(d).ok_or_else(|| format!("{d} is not an Overture dataset"))
                }
                Some([s, c]) => LogicalSchema::keyed(d, [s.as_deref(), c.as_deref()])
                    .map_err(|e| format!("dataset.\"{}\".{e}", d.source())),
            };
            schema.map(|s| (d, s))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let compiled = (0..members.len())
        .map(|at| {
            let (dataset, schema) = members[at];
            let recording = Recording {
                schema: UnionSchema::new(&members, at),
                own: schema,
                read: RefCell::default(),
                climate: Cell::default(),
                altitude: Cell::default(),
            };
            let program = Program::compile(&unit, &recording, registry).map_err(blame)?;
            Ok(Compiled {
                dataset,
                schema,
                program,
                reads: recording.read.into_inner(),
                climate: recording.climate.get(),
                altitude: recording.altitude.get(),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    vocabulary(&compiled).map_err(blame)?;
    table_values(tables, layer, &compiled)?;
    Ok(compiled)
}

fn table_values(tables: &[Table], layer: &Layer, compiled: &[Compiled]) -> Result<(), String> {
    let table = |name: &str| tables.iter().find(|t| t.name == name);
    let has = |t: &Table, key: &str| t.entries.iter().any(|(k, _)| k == key);
    for c in compiled {
        let climate = c.schema.slot(CLIMATE).map(|(slot, ..)| KeyFrom::Slot(slot));
        let keys = c.program.table_keys();
        for (name, _) in keys
            .iter()
            .filter(|(_, from)| Some(from) == climate.as_ref())
        {
            let Some(t) = table(name) else { continue };
            if let Some(k) = KOPPEN.iter().find(|k| !has(t, k)) {
                return Err(format!(
                    "tables.{name} is indexed by climate and has no key {k:?}; it needs all {} Köppen–Geiger symbols",
                    KOPPEN.len()
                ));
            }
            let into = KeyFrom::Table(name.clone());
            for (outer, _) in keys.iter().filter(|(_, from)| *from == into) {
                let Some(o) = table(outer) else { continue };
                for (k, v) in &t.entries {
                    if let Scalar::Str(v) = v
                        && !has(o, v)
                    {
                        return Err(format!(
                            "tables.{name}.{k} = {v:?} is not a key of tables.{outer}, which it indexes"
                        ));
                    }
                }
            }
        }
        for name in c.program.tables_into("choose") {
            let Some(t) = table(name) else { continue };
            for (k, v) in &t.entries {
                let Scalar::Str(mix) = v else { continue };
                for entry in mix_entries(mix.as_bytes()) {
                    let Some((kind, _)) = entry else {
                        return Err(format!(
                            "tables.{name}.{k} = {mix:?} is not a mix \"kind weight, …\" of positive weights"
                        ));
                    };
                    if !layer.classes.iter().any(|c| c == kind) {
                        return Err(format!("tables.{name}.{k}: {kind:?} is not in classes"));
                    }
                }
            }
        }
    }
    Ok(())
}

fn vocabulary(compiled: &[Compiled]) -> Result<(), ExprError> {
    let same = |a: &LiteralSite, b: &LiteralSite| (&a.item, &a.span) == (&b.item, &b.span);
    let rejected: Vec<_> = compiled
        .iter()
        .map(|c| rejected_literals(&c.schema, &c.program))
        .collect();
    for (site, message) in rejected.iter().flatten() {
        let everywhere = compiled.iter().zip(&rejected).all(|(c, r)| {
            r.iter().any(|(s, _)| same(s, site)) || !checked(c).iter().any(|s| same(s, site))
        });
        if everywhere {
            return Err(ExprError {
                item: Some(site.item.clone()),
                span: site.span.clone(),
                message: message.clone(),
            });
        }
    }
    Ok(())
}

fn checked(c: &Compiled) -> Vec<LiteralSite> {
    c.schema
        .vocabularies()
        .into_iter()
        .flat_map(|(slot, _)| c.program.literals_for(slot))
        .collect()
}

// "where: message (bytes a..b)" under the profile key the error's item came from, and its source line.
pub(crate) fn render(layer: &Layer, shared: &[(String, String)], e: &ExprError) -> String {
    let item = e.item.as_deref().unwrap_or("");
    match origin(layer, shared, item) {
        Some((key, source)) => format!("{key}: {}", e.render(source)),
        None => format!("{item}: {}", e.render("")),
    }
}

fn origin<'l>(
    layer: &'l Layer,
    shared: &'l [(String, String)],
    item: &str,
) -> Option<(String, &'l str)> {
    if let Some(name) = item.strip_prefix("let ") {
        if let Some((_, source)) = layer.lets.iter().find(|(n, _)| n == name) {
            return Some((format!("let.{name}"), source));
        }
        let (_, source) = shared.iter().find(|(n, _)| n == name)?;
        return Some((format!("shared let.{name}"), source));
    }
    let key = item.strip_prefix("output ")?;
    let source = match key {
        "where" => layer.filter.as_deref()?,
        "feature_min_zoom" => layer.feature_min_zoom.as_deref()?,
        "feature_max_zoom" => layer.feature_max_zoom.as_deref()?,
        "rank" => layer.rank.as_deref()?,
        _ => {
            if let Some(name) = key.strip_prefix("attributes.") {
                let (_, a) = layer.attributes.iter().find(|(n, _)| n == name)?;
                if layer.labels.is_some() || layer.raised.is_some() {
                    let key = if name == Layer::NAME {
                        "local_name"
                    } else {
                        name
                    };
                    return Some((key.to_owned(), &a.expr));
                }
                &a.expr
            } else {
                let i = Layer::KNOBS.iter().position(|k| *k == key)?;
                match layer.knobs()[i]? {
                    crate::ZoomValue::Expr(source) => source,
                    crate::ZoomValue::Number(_) => return None,
                }
            }
        }
    };
    Some((key.to_owned(), source))
}
