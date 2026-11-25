use kiln_core::{DatasetId, GAP_M, GeomKind, MERCATOR_SCALE, Role, SPLIT_ZOOM};
use kiln_expr::{Level, Schema, Slot, Type};

use crate::check::{check_value, nearest, vocabulary};
use crate::{TypeSpec, ancestors, of};

const ZOOM: Slot = Slot(0);
const CLASS: Slot = Slot(1);
const SUBTYPE: Slot = Slot(2);
// The key's roles, subtype then class, by name and slot.
const ROLES: [&str; 2] = ["subtype", "class"];
const ROLE_SLOTS: [Slot; 2] = [SUBTYPE, CLASS];
// The dataset's stored per-feature number (`DatasetId::fact`).
const FACT: Slot = Slot(3);
const SCALE: Slot = Slot(4);
const COLUMNS: u32 = 5;

const CLASS_LEVEL: Level = Level(1);
const ROW_LEVEL: Level = Level(2);
const RANGE_LEVEL: Level = Level(3);

// The names a profile may read for one dataset, with kiln's levels, resolvable without a store.
#[derive(Clone, Copy, Debug)]
pub struct LogicalSchema {
    spec: &'static TypeSpec,
    // The stored geometry: a label dataset's rows are points with its source's columns.
    kind: GeomKind,
    fact: Option<&'static str>,
    // The split zoom and gap ingest derives for a line dataset, before the ancestors the type has no column of.
    centre: &'static [(&'static str, Type)],
    // The columns read as the subtype and the class; each reads by its role's name and by its own.
    key: [&'static str; 2],
}

// A line dataset of a type with one-way rules may have centre lines; its stretches carry the split
// zoom, and centre lines also the gap.
const SPLIT: &[(&str, Type)] = &[(SPLIT_ZOOM, Type::Int)];
const CENTRE: &[(&str, Type)] = &[(SPLIT_ZOOM, Type::Int), (GAP_M, Type::Float)];

impl LogicalSchema {
    // None when Overture has no such geometry for the type, or no one-way rules for centre lines. The key is the type's own.
    pub fn new(dataset: DatasetId) -> Option<LogicalSchema> {
        let spec = of(dataset.ty);
        let centre = match (dataset.role, dataset.kind, spec.divided) {
            (Role::Centre, _, None) => return None,
            (Role::Centre, ..) => CENTRE,
            (Role::Native, GeomKind::Line, Some(_)) => SPLIT,
            _ => &[],
        };
        spec.geometry
            .contains(&dataset.kind)
            .then_some(LogicalSchema {
                spec,
                kind: dataset.geom(),
                fact: dataset.fact(),
                centre,
                key: spec.key,
            })
    }

    // As `new`, with a role that `key` names read from that column: a string column of the type, set per feature.
    pub fn keyed(dataset: DatasetId, key: [Option<&str>; 2]) -> Result<LogicalSchema, String> {
        let mut schema = LogicalSchema::new(dataset)
            .ok_or_else(|| format!("{dataset} is not an Overture dataset"))?;
        let spec = schema.spec;
        let keyable = || {
            let columns = spec.columns.iter();
            let strings = columns.filter(|c| c.ty == Type::Str && !c.per_range);
            ROLES
                .into_iter()
                .filter(|&r| vocabulary(spec, r).is_some())
                .chain(strings.map(|c| c.path))
        };
        for ((role, path), own) in ROLES.into_iter().zip(key).zip(&mut schema.key) {
            // A role set to the type's own column is as if unset, also where the type has no such column.
            let Some(path) = path.filter(|&p| p != *own) else {
                continue;
            };
            *own = keyable().find(|&k| k == path).ok_or_else(|| {
                let near = nearest(keyable(), path)
                    .map(|k| format!("; did you mean {k:?}?"))
                    .unwrap_or_default();
                format!(
                    "key.{role} = {path:?}: {} has no string column of that name{near}",
                    spec.name
                )
            })?;
        }
        Ok(schema)
    }

    pub fn spec(&self) -> &'static TypeSpec {
        self.spec
    }

    // The columns read as the subtype and the class.
    pub fn key(&self) -> [&'static str; 2] {
        self.key
    }

    // Checks a literal compared with `name`, a key role or a column, against that column's vocabulary.
    pub fn check(&self, name: &str, value: &str) -> Result<(), String> {
        let path = self.role(name).map_or(name, |r| self.key[r]);
        check_value(self.spec, path, value).map_err(|e| {
            let other = self.key.into_iter().find(|&k| {
                k != path
                    && vocabulary(self.spec, k).is_some_and(|(known, _)| known.contains(&value))
            });
            match other {
                Some(k) => format!("{e}; '{value}' is a {k}"),
                None => e,
            }
        })
    }

    // Each slot whose literals are checked, with the column whose vocabulary applies.
    pub fn vocabularies(&self) -> Vec<(Slot, &'static str)> {
        let columns = self.spec.columns.iter().filter(|c| !c.values.is_empty());
        let mut out: Vec<(Slot, &'static str)> = Vec::new();
        for name in ROLES.into_iter().chain(columns.map(|c| c.path)) {
            if let Some((slot, ..)) = self.slot(name)
                && !out.iter().any(|(s, _)| *s == slot)
            {
                let path = self.role(name).map_or(name, |r| self.key[r]);
                out.push((slot, path));
            }
        }
        out
    }

    // The stored column or derived name behind `slot`; None for zoom, the roles, the fact and the scale.
    pub fn stored(&self, slot: Slot) -> Option<&'static str> {
        let i = slot.0.checked_sub(COLUMNS)? as usize;
        match self.spec.columns.get(i) {
            Some(column) => Some(column.path),
            None => self.derived().nth(i - self.spec.columns.len()).map(|d| d.0),
        }
    }

    // The names ingest derives after the type's columns: the centre line fields, then the ancestors it has no column of.
    fn derived(&self) -> impl Iterator<Item = (&'static str, Type)> + use<> {
        let columns = self.spec.columns;
        let own = ancestors(self.spec)
            .iter()
            .filter(move |&&a| columns.iter().all(|c| c.path != a));
        self.centre
            .iter()
            .copied()
            .chain(own.map(|&a| (a, Type::Str)))
    }

    // The level of a row's own values: a line's are all range tuple fields, as a stroke keeps only dataset and class.
    fn row_level(&self) -> Level {
        match self.kind {
            GeomKind::Line => RANGE_LEVEL,
            _ => ROW_LEVEL,
        }
    }

    // The role `name` reads: its own name or its key column's.
    fn role(&self, name: &str) -> Option<usize> {
        let by_role = ROLES.iter().position(|&r| r == name);
        by_role.or_else(|| self.key.iter().position(|&k| k == name))
    }

    // Every name `slot` may resolve, maps without their keys.
    fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        ["zoom", "class", "subtype", MERCATOR_SCALE]
            .into_iter()
            .filter(|n| self.slot(n).is_some())
            .chain(self.fact)
            .chain(self.spec.columns.iter().map(|c| c.path))
            .chain(self.derived().map(|(name, _)| name))
    }
}

// A layer's datasets as one of them sees them: a name only the others have reads as null here,
// and a name they type differently is an error.
#[derive(Clone, Copy, Debug)]
pub struct UnionSchema<'a> {
    members: &'a [(DatasetId, LogicalSchema)],
    at: usize,
}

impl<'a> UnionSchema<'a> {
    pub fn new(members: &'a [(DatasetId, LogicalSchema)], at: usize) -> UnionSchema<'a> {
        UnionSchema { members, at }
    }

    // The members that have `name`, with its type in each.
    fn typed(&self, name: &str) -> impl Iterator<Item = (DatasetId, Type)> + '_ {
        let name = name.to_owned();
        self.members
            .iter()
            .filter_map(move |(d, s)| s.slot(&name).map(|(_, ty, _)| (*d, ty)))
    }
}

impl Schema for UnionSchema<'_> {
    fn slot(&self, name: &str) -> Option<(Slot, Type, Level)> {
        let mut typed = self.typed(name);
        let (_, ty) = typed.next()?;
        if typed.any(|(_, t)| t != ty) {
            return None;
        }
        let own = self.members[self.at].1.slot(name);
        Some(own.unwrap_or((Slot::NULL, ty, Level(0))))
    }

    fn missing(&self, name: &str) -> Option<String> {
        let mut typed = self.typed(name);
        if let Some((a, ta)) = typed.next() {
            let (b, tb) = typed.find(|(_, t)| *t != ta)?;
            return Some(format!("`{name}` is {ta} in {a} but {tb} in {b}"));
        }
        let names = self.members.iter().flat_map(|(_, s)| s.names());
        let near = nearest(names, name)?;
        Some(format!("unknown name `{name}`; did you mean `{near}`?"))
    }
}

impl Schema for LogicalSchema {
    fn slot(&self, name: &str) -> Option<(Slot, Type, Level)> {
        match name {
            "zoom" => Some((ZOOM, Type::Int, Level(0))),
            MERCATOR_SCALE => Some((SCALE, Type::Float, ROW_LEVEL)),
            _ if let Some(r) = self.role(name) => vocabulary(self.spec, self.key[r])
                .is_some()
                .then_some((ROLE_SLOTS[r], Type::Str, CLASS_LEVEL)),
            _ if Some(name) == self.fact => Some((FACT, Type::Float, ROW_LEVEL)),
            _ if let Some((i, (_, ty))) = self.derived().enumerate().find(|(_, d)| d.0 == name) => {
                let at = COLUMNS + (self.spec.columns.len() + i) as u32;
                Some((Slot(at), ty, self.row_level()))
            }
            _ => {
                let i = self.spec.columns.iter().position(|c| c.path == name)?;
                let column = &self.spec.columns[i];
                Some((Slot(COLUMNS + i as u32), column.ty, self.row_level()))
            }
        }
    }
}
