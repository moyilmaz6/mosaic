use std::ops::Range;

use kiln_core::DatasetId;
use kiln_expr::{ExprError, LiteralSite, Program, Registry, Schema};
use kiln_overture::{ClassField, LogicalSchema, check_class};

use crate::profile::{Layer, Table, layer_unit, zoom_unit};
use crate::zoom::ZoomSchema;

// A layer's program compiled against the Overture schema of one of its datasets.
pub(crate) struct Compiled {
    pub dataset: DatasetId,
    pub schema: LogicalSchema,
    pub program: Program,
}

const FIELDS: [(ClassField, &str); 2] = [
    (ClassField::Class, "class"),
    (ClassField::Subtype, "subtype"),
];

// Types every expression of the layer: the zoom-only numbers, then the unit once per dataset in
// `from`, whose class and subtype literals must be in the Overture vocabulary.
pub(crate) fn compile(
    tables: &[Table],
    layer: &Layer,
    registry: &Registry,
) -> Result<Vec<Compiled>, String> {
    let knobs = zoom_unit(tables, layer);
    Program::compile(&knobs, &ZoomSchema, registry).map_err(|e| blame(layer, &e, None))?;

    let unit = layer_unit(tables, layer);
    let mut datasets = layer.from.clone();
    datasets.dedup();
    let many = datasets.len() > 1;
    let mut compiled: Vec<Compiled> = Vec::with_capacity(datasets.len());
    for dataset in datasets {
        let schema = LogicalSchema::new(dataset)
            .ok_or_else(|| format!("{dataset} is not an Overture dataset"))?;
        let program = Program::compile(&unit, &schema, registry)
            .map_err(|e| blame(layer, &e, many.then_some(dataset)))?;
        if let Some(first) = compiled.first() {
            same_types(layer, first, dataset, &program)?;
        }
        compiled.push(Compiled {
            dataset,
            schema,
            program,
        });
    }
    vocabulary(layer, &compiled)?;
    Ok(compiled)
}

// Every attribute and the sort key must have one type across the datasets.
fn same_types(
    layer: &Layer,
    first: &Compiled,
    dataset: DatasetId,
    program: &Program,
) -> Result<(), String> {
    let names = layer
        .attributes
        .iter()
        .map(|(name, _)| format!("attributes.{name}"))
        .chain(layer.sort.iter().map(|_| "sort".to_owned()));
    for name in names {
        let (Some(a), Some(b)) = (first.program.output(&name), program.output(&name)) else {
            continue;
        };
        let (ta, tb) = (first.program.output_type(a), program.output_type(b));
        if ta != tb {
            return Err(format!(
                "{name} is {ta} on {} but {tb} on {dataset}",
                first.dataset
            ));
        }
    }
    Ok(())
}

// A literal compared with `class` or `subtype` that every dataset's vocabulary rejects.
fn vocabulary(layer: &Layer, compiled: &[Compiled]) -> Result<(), String> {
    let rejected: Vec<_> = compiled.iter().map(rejections).collect();
    let Some((first, rest)) = rejected.split_first() else {
        return Ok(());
    };
    for (site, message) in first {
        let everywhere = rest.iter().all(|r| {
            r.iter()
                .any(|(s, _)| (&s.item, &s.span) == (&site.item, &site.span))
        });
        if everywhere {
            let e = ExprError {
                item: Some(site.item.clone()),
                span: site.span.clone(),
                message: message.clone(),
            };
            return Err(blame(layer, &e, None));
        }
    }
    Ok(())
}

fn rejections(c: &Compiled) -> Vec<(LiteralSite, String)> {
    let mut out = Vec::new();
    for (field, name) in FIELDS {
        let Some((slot, ..)) = c.schema.slot(name) else {
            continue;
        };
        for site in c.program.literals_for(slot) {
            // Table keys have no source to point at.
            if site.span.is_empty() {
                continue;
            }
            if let Err(message) = check_class(c.dataset.ty, field, &site.value) {
                out.push((site, message));
            }
        }
    }
    out
}

// The unit item of an error as the profile key it came from, and the source text under it.
fn origin<'l>(layer: &'l Layer, item: &str) -> Option<(String, &'l str)> {
    if let Some(name) = item.strip_prefix("let ") {
        let (_, source) = layer.lets.iter().find(|(n, _)| n == name)?;
        return Some((format!("let.{name}"), source));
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
fn blame(layer: &Layer, e: &ExprError, dataset: Option<DatasetId>) -> String {
    let item = e.item.as_deref().unwrap_or("");
    let found = origin(layer, item);
    let mut out = match &found {
        Some((key, _)) => key.clone(),
        None => item.to_owned(),
    };
    if let Some(ds) = dataset {
        out.push_str(&format!(" (on {ds})"));
    }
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

// The line of `source` holding the span's start, and a caret line under the part of the span on it.
pub(crate) fn caret(source: &str, span: &Range<usize>) -> Option<String> {
    if span.is_empty() || !source.is_char_boundary(span.start) || span.start > source.len() {
        return None;
    }
    let start = source[..span.start].rfind('\n').map_or(0, |i| i + 1);
    let end = source[span.start..]
        .find('\n')
        .map_or(source.len(), |i| span.start + i);
    let stop = span.end.min(end);
    if !source.is_char_boundary(stop) {
        return None;
    }
    let column = source[start..span.start].chars().count();
    let width = source[span.start..stop].chars().count().max(1);
    Some(format!(
        "    {}\n    {}{}",
        &source[start..end],
        " ".repeat(column),
        "^".repeat(width)
    ))
}
