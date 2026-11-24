use kiln_core::{DatasetId, GeomKind};
use kiln_expr::{Level, Schema, Slot, Type};

use crate::check::nearest;
use crate::{TypeSpec, of};

const ZOOM: Slot = Slot(0);
const CLASS: Slot = Slot(1);
const SUBTYPE: Slot = Slot(2);
// The dataset's stored per-feature number (`DatasetId::fact`).
const FACT: Slot = Slot(3);
const COLUMNS: u32 = 4;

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
}

impl LogicalSchema {
    // None when Overture has no such geometry for the type.
    pub fn new(dataset: DatasetId) -> Option<LogicalSchema> {
        let spec = of(dataset.ty);
        spec.geometry
            .contains(&dataset.kind)
            .then_some(LogicalSchema {
                spec,
                kind: dataset.geom(),
                fact: dataset.fact(),
            })
    }

    pub fn spec(&self) -> &'static TypeSpec {
        self.spec
    }

    // Every name `slot` may resolve, maps without their keys.
    fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        ["zoom", "class", "subtype"]
            .into_iter()
            .filter(|n| self.slot(n).is_some())
            .chain(self.fact)
            .chain(self.spec.columns.iter().map(|c| c.path))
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
            "class" => (!self.spec.classes.is_empty()).then_some((CLASS, Type::Str, CLASS_LEVEL)),
            "subtype" => {
                (!self.spec.subtypes.is_empty()).then_some((SUBTYPE, Type::Str, CLASS_LEVEL))
            }
            _ if Some(name) == self.fact => Some((FACT, Type::Float, ROW_LEVEL)),
            _ => {
                let i = self.spec.columns.iter().position(|c| c.path == name)?;
                let column = &self.spec.columns[i];
                // A line's columns are all range tuple fields: a stroke keeps only dataset and class.
                let level = match self.kind {
                    GeomKind::Line => RANGE_LEVEL,
                    _ => ROW_LEVEL,
                };
                Some((Slot(COLUMNS + i as u32), column.ty, level))
            }
        }
    }
}
