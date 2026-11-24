use kiln_core::DatasetId;
use kiln_expr::{ExprError, LiteralSite, Program, Registry, Schema, caret};
use kiln_overture::{LogicalSchema, UnionSchema, rejected_literals};

use crate::profile::{Layer, Table, layer_unit, zoom_unit};
use crate::zoom::ZoomSchema;

// A layer's program compiled against the union of its datasets' Overture schemas, as one of them sees it.
pub(crate) struct Compiled {
    pub dataset: DatasetId,
    // The dataset's own names: a name only another dataset has is not in it.
    pub schema: LogicalSchema,
    pub program: Program,
}

// Types every expression of the layer: the zoom-only numbers, then the unit once per dataset in
// `from`, whose class and subtype literals must be in the Overture vocabulary.
pub(crate) fn compile(
    tables: &[Table],
    shared: &[(String, String)],
    layer: &Layer,
    registry: &Registry,
) -> Result<Vec<Compiled>, String> {
    let blame = |e: ExprError| blame(layer, shared, &e);
    let knobs = zoom_unit(tables, shared, layer);
    Program::compile(&knobs, &ZoomSchema, registry).map_err(blame)?;

    let unit = layer_unit(tables, shared, layer);
    let mut datasets = layer.from.clone();
    datasets.dedup();
    let members = datasets
        .into_iter()
        .map(|d| {
            LogicalSchema::new(d)
                .map(|s| (d, s))
                .ok_or_else(|| format!("{d} is not an Overture dataset"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let compiled = (0..members.len())
        .map(|at| {
            let (dataset, schema) = members[at];
            let program = Program::compile(&unit, &UnionSchema::new(&members, at), registry)
                .map_err(blame)?;
            Ok(Compiled {
                dataset,
                schema,
                program,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    vocabulary(&compiled).map_err(blame)?;
    Ok(compiled)
}

// A literal compared with `class` or `subtype` that every dataset having that field rejects.
fn vocabulary(compiled: &[Compiled]) -> Result<(), ExprError> {
    let same = |a: &LiteralSite, b: &LiteralSite| (&a.item, &a.span) == (&b.item, &b.span);
    let rejected: Vec<_> = compiled
        .iter()
        .map(|c| rejected_literals(c.dataset, &c.schema, &c.program))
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

// The literals compared with the dataset's own `class` and `subtype`.
fn checked(c: &Compiled) -> Vec<LiteralSite> {
    ["class", "subtype"]
        .into_iter()
        .filter_map(|name| c.schema.slot(name))
        .flat_map(|(slot, ..)| c.program.literals_for(slot))
        .collect()
}

// The unit item of an error as the profile key it came from, and the source text under it.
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
        "sort" => &layer.sort.as_ref()?.expr,
        _ => {
            if let Some(name) = key.strip_prefix("attributes.") {
                let (_, source) = layer.attributes.iter().find(|(n, _)| n == name)?;
                source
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

// "where: message (bytes a..b)" and the source line with carets under the span.
fn blame(layer: &Layer, shared: &[(String, String)], e: &ExprError) -> String {
    let item = e.item.as_deref().unwrap_or("");
    let found = origin(layer, shared, item);
    let mut out = match &found {
        Some((key, _)) => key.clone(),
        None => item.to_owned(),
    };
    out.push_str(&format!(
        ": {} (bytes {}..{})",
        e.message, e.span.start, e.span.end
    ));
    if let Some((_, source)) = found
        && let Some(lines) = caret(source, &e.span)
    {
        out.push('\n');
        out.push_str(&lines);
    }
    out
}
