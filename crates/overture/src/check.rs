use kiln_core::{DatasetId, OvertureType};
use kiln_expr::{LiteralSite, Program, Schema};

use crate::of;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassField {
    Subtype,
    Class,
}

impl ClassField {
    fn name(self) -> &'static str {
        match self {
            ClassField::Subtype => "subtype",
            ClassField::Class => "class",
        }
    }
}

// Checks `value` against the type's vocabulary; a class vocabulary of any subtype is accepted.
pub fn check_class(ty: OvertureType, field: ClassField, value: &str) -> Result<(), String> {
    let spec = of(ty);
    let (what, name) = (field.name(), ty.name());
    let mut open = false;
    let mut known: Vec<&str> = Vec::new();
    match field {
        ClassField::Subtype => known.extend(spec.subtypes),
        ClassField::Class => {
            for set in spec.classes {
                open |= set.classes.is_empty();
                known.extend(set.classes);
            }
        }
    }
    if open || known.contains(&value) {
        return Ok(());
    }
    if known.is_empty() {
        return Err(format!("{name} has no {what}"));
    }
    Err(match nearest(known.iter().copied(), value) {
        Some(k) => format!("unknown {name} {what} '{value}'; did you mean '{k}'?"),
        None if known.len() <= 16 => {
            format!(
                "unknown {name} {what} '{value}'; one of {}",
                known.join(", ")
            )
        }
        None => format!("unknown {name} {what} '{value}'"),
    })
}

const FIELDS: [(ClassField, &str); 2] = [
    (ClassField::Class, "class"),
    (ClassField::Subtype, "subtype"),
];

// The literals compared with `class` or `subtype` that the dataset's vocabulary rejects, with the reason.
pub fn rejected_literals(
    dataset: DatasetId,
    schema: &dyn Schema,
    program: &Program,
) -> Vec<(LiteralSite, String)> {
    let mut out = Vec::new();
    for (field, name) in FIELDS {
        let Some((slot, ..)) = schema.slot(name) else {
            continue;
        };
        for site in program.literals_for(slot) {
            // Table keys have no source to point at.
            if site.span.is_empty() {
                continue;
            }
            if let Err(message) = check_class(dataset.ty, field, &site.value) {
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
