use kiln_core::{CLIMATE, KOPPEN};
use kiln_expr::{LiteralSite, Program, Schema, Type};

use crate::{LogicalSchema, TypeSpec};

// The known values of a string column and whether others may occur; None when the type has no such column.
pub(crate) fn vocabulary(spec: &TypeSpec, path: &str) -> Option<(Vec<&'static str>, bool)> {
    match path {
        "subtype" => (!spec.subtypes.is_empty()).then(|| (spec.subtypes.to_vec(), false)),
        "class" => (!spec.classes.is_empty()).then(|| {
            let known = spec.classes.iter().flat_map(|set| set.classes).copied();
            let open = spec.classes.iter().any(|set| set.classes.is_empty());
            (known.collect(), open)
        }),
        CLIMATE => Some((KOPPEN.to_vec(), false)),
        _ => {
            let column = spec.columns.iter().find(|c| c.path == path)?;
            Some((column.values.to_vec(), column.values.is_empty()))
        }
    }
}

// Checks `value` against the vocabulary of column `path`; a class vocabulary of any subtype is accepted.
pub(crate) fn check_value(spec: &TypeSpec, path: &str, value: &str) -> Result<(), String> {
    let name = spec.name;
    let Some((known, open)) = vocabulary(spec, path) else {
        return Err(format!("{name} has no {path}"));
    };
    if open || known.contains(&value) {
        return Ok(());
    }
    let what = match path {
        CLIMATE => CLIMATE.to_owned(),
        _ => format!("{name} {path}"),
    };
    Err(match nearest(known.iter().copied(), value) {
        Some(k) => format!("unknown {what} '{value}'; did you mean '{k}'?"),
        None if known.len() <= 16 => {
            format!("unknown {what} '{value}'; one of {}", known.join(", "))
        }
        None => format!("unknown {what} '{value}'"),
    })
}

// Checks that the type has a column at `path` that holds `ty`.
pub fn check_column(spec: &TypeSpec, path: &str, ty: Type) -> Result<(), String> {
    let name = spec.name;
    match spec.columns.iter().find(|c| c.path == path) {
        Some(c) if c.ty == ty => Ok(()),
        Some(c) => Err(format!("`{path}` is {} in {name}, not {ty}", c.ty)),
        None => {
            let near = nearest(spec.columns.iter().map(|c| c.path), path)
                .map(|k| format!("; did you mean `{k}`?"))
                .unwrap_or_default();
            Err(format!("{name} has no column `{path}`{near}"))
        }
    }
}

// The literals compared with a name that has a vocabulary that the vocabulary rejects, with the reason; of table keys, only climate's.
pub fn rejected_literals(schema: &LogicalSchema, program: &Program) -> Vec<(LiteralSite, String)> {
    let climate = schema.slot(CLIMATE).map(|(slot, ..)| slot);
    let mut out = Vec::new();
    for (slot, path) in schema.vocabularies() {
        for site in program.literals_for(slot) {
            let key = site.span.is_empty();
            if key && Some(slot) != climate {
                continue;
            }
            if let Err(message) = schema.check(path, &site.value) {
                let message = match key {
                    true => format!("a table indexed by climate: {message}"),
                    false => message,
                };
                out.push((site, message));
            }
        }
    }
    out
}

// The candidate closest to `value` by edit distance, when it is close enough to be a typo.
pub(crate) fn nearest<'k>(
    candidates: impl Iterator<Item = &'k str>,
    value: &str,
) -> Option<&'k str> {
    candidates
        .map(|k| (distance(k, value), k))
        .min_by_key(|&(d, _)| d)
        .filter(|&(d, _)| d <= (value.len() / 3).max(2))
        .map(|(_, k)| k)
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (diagonal + usize::from(ca != cb))
                .min(above + 1)
                .min(row[j] + 1);
            diagonal = above;
        }
    }
    row[b.len()]
}
