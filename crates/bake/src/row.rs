use std::cell::Cell;

use kiln_core::GeomKind;
use kiln_expr::{Level, Row, Schema, Slot, Type, Value};
use kiln_settings::AttrKind;
use kiln_store::{Column, Value as Stored};

pub(crate) const ZOOM: Slot = Slot(0);
const CLASS: Slot = Slot(1);
const SUBTYPE: Slot = Slot(2);
// A polygon's area_m2 or a line stroke's length_m: the feature row's `fact`.
const FACT: Slot = Slot(3);
const PATHS: u32 = 4;

pub(crate) const CLASS_LEVEL: Level = Level(1);
pub(crate) const ROW_LEVEL: Level = Level(2);

// The names a layer's expressions read, and which of them they do read.
pub(crate) struct LayerSchema {
    kind: GeomKind,
    paths: Vec<(String, Type)>,
    used: Vec<Cell<bool>>,
    reads_fact: Cell<bool>,
}

impl LayerSchema {
    pub fn new(kind: GeomKind, paths: Vec<(String, Type)>) -> LayerSchema {
        LayerSchema {
            kind,
            used: paths.iter().map(|_| Cell::new(false)).collect(),
            paths,
            reads_fact: Cell::new(false),
        }
    }

    // The store paths the compiled expressions read, by path index.
    pub fn used(&self) -> impl Iterator<Item = Option<&str>> {
        self.paths
            .iter()
            .zip(&self.used)
            .map(|((p, _), u)| u.get().then_some(p.as_str()))
    }

    pub fn reads_fact(&self) -> bool {
        self.reads_fact.get()
    }
}

impl Schema for LayerSchema {
    fn slot(&self, name: &str) -> Option<(Slot, Type, Level)> {
        let fact = match self.kind {
            GeomKind::Polygon => "area_m2",
            GeomKind::Line => "length_m",
            GeomKind::Point => "",
        };
        Some(match name {
            "zoom" => (ZOOM, Type::Int, Level(0)),
            "class" => (CLASS, Type::Str, CLASS_LEVEL),
            "subtype" => (SUBTYPE, Type::Str, CLASS_LEVEL),
            _ if name == fact => {
                self.reads_fact.set(true);
                (FACT, Type::Float, ROW_LEVEL)
            }
            _ => {
                let i = self.paths.iter().position(|(p, _)| p == name)?;
                self.used[i].set(true);
                // A line's paths are its range tuples' fields, a level below the stroke row.
                let level = match self.kind {
                    GeomKind::Line => Level(3),
                    _ => ROW_LEVEL,
                };
                (Slot(PATHS + i as u32), self.paths[i].1, level)
            }
        })
    }
}

// Zoom-only expressions: geometry settings and the label grid.
pub(crate) struct ZoomSchema;

impl Schema for ZoomSchema {
    fn slot(&self, name: &str) -> Option<(Slot, Type, Level)> {
        (name == "zoom").then_some((ZOOM, Type::Int, Level(0)))
    }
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
