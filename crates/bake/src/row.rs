use std::cell::Cell;

use kiln_core::{DatasetId, GeomKind};
use kiln_expr::{Level, Row, Schema, Slot, Type, Value};
use kiln_profile::ZoomSchema;
use kiln_settings::AttrKind;
use kiln_store::{Column, DatasetView, Value as Stored};

pub(crate) const ZOOM: Slot = ZoomSchema::ZOOM;
const CLASS: Slot = Slot(1);
const SUBTYPE: Slot = Slot(2);
// The feature row's `fact`, named by `DatasetId::fact`: a polygon's or label's area_m2, a line stroke's length_m.
pub(crate) const FACT: Slot = Slot(3);
const PATHS: u32 = 4;

pub(crate) const CLASS_LEVEL: Level = Level(1);
pub(crate) const ROW_LEVEL: Level = Level(2);

// The names a layer's expressions read: the union of its datasets' facts and stored paths, and
// which of them the expressions do read.
pub(crate) struct LayerSchema {
    kind: GeomKind,
    datasets: Vec<DatasetId>,
    // Per dataset, the listed attribute paths no file of the release had.
    absent: Vec<Vec<String>>,
    // The fact names, then the paths.
    names: Vec<Name>,
    facts: usize,
    used: Vec<Cell<bool>>,
}

struct Name {
    name: String,
    // Per dataset, its type there; None where the dataset lacks it.
    held: Vec<Option<Type>>,
}

impl Name {
    // None when the datasets type it differently.
    fn ty(&self) -> Option<Type> {
        let mut types = self.held.iter().flatten();
        let ty = *types.next()?;
        types.all(|&t| t == ty).then_some(ty)
    }
}

impl LayerSchema {
    pub fn new(kind: GeomKind, datasets: &[(DatasetId, DatasetView<'_>)]) -> LayerSchema {
        let n = datasets.len();
        let mut names: Vec<Name> = Vec::new();
        let hold = |names: &mut Vec<Name>, start: usize, name: &str, d: usize, ty: Type| {
            let i = match names[start..].iter().position(|x| x.name == name) {
                Some(i) => start + i,
                None => {
                    names.push(Name {
                        name: name.to_owned(),
                        held: vec![None; n],
                    });
                    names.len() - 1
                }
            };
            names[i].held[d] = Some(ty);
        };
        for (d, (id, _)) in datasets.iter().enumerate() {
            if let Some(fact) = id.fact() {
                hold(&mut names, 0, fact, d, Type::Float);
            }
        }
        let facts = names.len();
        for (d, (_, view)) in datasets.iter().enumerate() {
            let m = view.manifest;
            for a in &m.attributes {
                if !covers(&m.absent, &a.path) {
                    hold(&mut names, facts, &a.path, d, expr_type(a.kind));
                }
            }
        }
        LayerSchema {
            kind,
            datasets: datasets.iter().map(|(id, _)| *id).collect(),
            absent: datasets
                .iter()
                .map(|(_, v)| v.manifest.absent.clone())
                .collect(),
            used: names.iter().map(|_| Cell::new(false)).collect(),
            names,
            facts,
        }
    }

    // The schema as dataset `d` sees it: a name only other datasets hold reads as null.
    pub fn seen_from(&self, d: usize) -> DatasetSchema<'_> {
        DatasetSchema {
            layer: self,
            at: Some(d),
        }
    }

    // The store paths the compiled expressions read, by path index.
    pub fn used(&self) -> impl Iterator<Item = Option<&str>> {
        self.names[self.facts..]
            .iter()
            .zip(&self.used[self.facts..])
            .map(|(n, u)| u.get().then_some(n.name.as_str()))
    }

    // The names read that dataset `d` lacks, by index.
    pub fn lacks(&self, d: usize) -> Vec<usize> {
        (0..self.names.len())
            .filter(|&i| self.used[i].get() && self.names[i].held[d].is_none())
            .collect()
    }

    fn resolve(&self, name: &str, at: Option<usize>) -> Option<(Slot, Type, Level)> {
        Some(match name {
            "zoom" => (ZOOM, Type::Int, Level(0)),
            "class" => (CLASS, Type::Str, CLASS_LEVEL),
            "subtype" => (SUBTYPE, Type::Str, CLASS_LEVEL),
            _ => {
                let i = self.names.iter().position(|n| n.name == name)?;
                let ty = self.names[i].ty()?;
                if at.is_some_and(|d| self.names[i].held[d].is_none()) {
                    return Some((Slot::NULL, ty, Level(0)));
                }
                self.used[i].set(true);
                if i < self.facts {
                    return Some((FACT, ty, ROW_LEVEL));
                }
                // A line's paths are its range tuples' fields, a level below the stroke row.
                let level = match self.kind {
                    GeomKind::Line => Level(3),
                    _ => ROW_LEVEL,
                };
                (Slot(PATHS + (i - self.facts) as u32), ty, level)
            }
        })
    }

    // A name the profile's vocabulary knows but the store does not hold as one type.
    fn missing_name(&self, name: &str) -> String {
        self.conflict(name).unwrap_or_else(|| {
            let list = |ds: Vec<&DatasetId>| {
                ds.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
            };
            let absent: Vec<_> = (self.datasets.iter().zip(&self.absent))
                .filter(|(_, a)| covers(a, name))
                .map(|(d, _)| d)
                .collect();
            if absent.is_empty() {
                let was = if self.datasets.len() == 1 { "was" } else { "were" };
                format!(
                    "`{name}` is not in the store: {} {was} ingested without it; add it to the attributes in the ingest settings",
                    list(self.datasets.iter().collect())
                )
            } else {
                format!(
                    "`{name}` is not in the store: the release has none in {}",
                    list(absent)
                )
            }
        })
    }

    fn conflict(&self, name: &str) -> Option<String> {
        let n = self.names.iter().find(|n| n.name == name)?;
        let mut held = self
            .datasets
            .iter()
            .zip(&n.held)
            .filter_map(|(d, t)| Some((d, (*t)?)));
        let (a, ta) = held.next()?;
        let (b, tb) = held.find(|(_, t)| *t != ta)?;
        Some(format!("`{name}` is {ta} in {a} but {tb} in {b}"))
    }
}

impl Schema for LayerSchema {
    fn slot(&self, name: &str) -> Option<(Slot, Type, Level)> {
        self.resolve(name, None)
    }

    fn missing(&self, name: &str) -> Option<String> {
        Some(self.missing_name(name))
    }
}

// A layer's schema as one of its datasets sees it.
pub(crate) struct DatasetSchema<'a> {
    layer: &'a LayerSchema,
    at: Option<usize>,
}

impl Schema for DatasetSchema<'_> {
    fn slot(&self, name: &str) -> Option<(Slot, Type, Level)> {
        self.layer.resolve(name, self.at)
    }

    fn missing(&self, name: &str) -> Option<String> {
        Some(self.layer.missing_name(name))
    }
}

// `path` is one of `paths`, or a field under one.
fn covers(paths: &[String], path: &str) -> bool {
    paths.iter().any(|x| {
        path == x
            || path
                .strip_prefix(x.as_str())
                .is_some_and(|r| r.starts_with('.'))
    })
}

pub(crate) fn expr_type(kind: AttrKind) -> Type {
    match kind.stored() {
        AttrKind::Bool => Type::Bool,
        AttrKind::Int => Type::Int,
        AttrKind::Float => Type::Float,
        AttrKind::String => Type::Str,
        AttrKind::StringMap => Type::StrMap,
        _ => Type::StrList,
    }
}

// What bind knows at one zoom of one class key.
pub(crate) struct KnownRow<'a> {
    pub zoom: u8,
    pub key: [Option<&'a [u8]>; 2],
}

impl Row for KnownRow<'_> {
    fn get(&self, slot: Slot) -> Value<'_> {
        fn text(b: Option<&[u8]>) -> Value<'_> {
            b.map_or(Value::Null, Value::Str)
        }
        match slot {
            ZOOM => Value::Int(i64::from(self.zoom)),
            SUBTYPE => text(self.key[0]),
            CLASS => text(self.key[1]),
            _ => Value::Null,
        }
    }

    fn map_get(&self, _: Slot, _: &[u8]) -> Value<'_> {
        Value::Null
    }

    fn list_first(&self, _: Slot) -> Value<'_> {
        Value::Null
    }

    fn list_contains(&self, _: Slot, _: &[u8]) -> Option<bool> {
        None
    }
}

// One stored row: a feature row, or in a line layer a range tuple row with its stroke's length.
pub(crate) struct StoreRow<'a, 's> {
    pub columns: &'a [Column<'s>],
    pub row: u32,
    pub fact: f64,
}

impl<'s> StoreRow<'_, 's> {
    #[inline]
    fn stored(&self, slot: Slot) -> Option<Stored<'s>> {
        let i = slot.0.checked_sub(PATHS)?;
        self.columns.get(i as usize)?.get(self.row)
    }
}

impl Row for StoreRow<'_, '_> {
    #[inline]
    fn get(&self, slot: Slot) -> Value<'_> {
        if slot == FACT {
            return Value::Float(self.fact);
        }
        match self.stored(slot) {
            Some(Stored::Bool(b)) => Value::Bool(b),
            Some(Stored::Int(i)) => Value::Int(i),
            Some(Stored::Float(x)) => Value::Float(x),
            Some(Stored::Str(s)) => Value::Str(s),
            _ => Value::Null,
        }
    }

    #[inline]
    fn map_get(&self, slot: Slot, key: &[u8]) -> Value<'_> {
        let Some(Stored::Map(mut items)) = self.stored(slot) else {
            return Value::Null;
        };
        while let (Some(k), Some(v)) = (items.next(), items.next()) {
            if k == key {
                return Value::Str(v);
            }
        }
        Value::Null
    }

    #[inline]
    fn list_first(&self, slot: Slot) -> Value<'_> {
        match self.stored(slot) {
            Some(Stored::List(mut l)) => l.next().map_or(Value::Null, Value::Str),
            _ => Value::Null,
        }
    }

    #[inline]
    fn list_contains(&self, slot: Slot, needle: &[u8]) -> Option<bool> {
        match self.stored(slot) {
            Some(Stored::List(mut l)) => Some(l.any(|x| x == needle)),
            _ => None,
        }
    }
}
