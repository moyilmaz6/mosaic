use std::cell::{Cell, OnceCell};
use std::fmt::{self, Display, Formatter};
use std::io::Write;

use kiln_core::{
    ALTITUDE, CLIMATE, DatasetId, GAP_M, GeomKind, GersId, MERCATOR_SCALE, SPLIT_ZOOM,
    tiebreak_scale,
};
use kiln_expr::{Level, Row, Schema, Slot, Type, Value};
use kiln_overture::LogicalSchema;
use kiln_profile::{ClassSchema, ZoomSchema};
use kiln_settings::AttrKind;
use kiln_store::{Column, DatasetView, Value as Stored};

use crate::altitude::Altitudes;
use crate::climate::climate;

pub(crate) const ZOOM: Slot = ZoomSchema::ZOOM;
const CLASS: Slot = ClassSchema::CLASS;
const SUBTYPE: Slot = ClassSchema::SUBTYPE;
const ROLES: [(&str, Slot); 2] = [("subtype", SUBTYPE), ("class", CLASS)];
// The feature row's `fact`, named by `DatasetId::fact`: a polygon's or label's area_m2, a line stroke's length_m.
pub(crate) const FACT: Slot = Slot(3);
pub(crate) const SCALE: Slot = Slot(4);
// The feature's GERS id as text, lowercase with dashes.
pub(crate) const ID: Slot = Slot(5);
pub(crate) const CLIMATE_SLOT: Slot = Slot(6);
pub(crate) const ALTITUDE_SLOT: Slot = Slot(7);
const PATHS: u32 = 8;
const ID_LEN: usize = 36;

pub(crate) const CLASS_LEVEL: Level = ClassSchema::LEVEL;
pub(crate) const ROW_LEVEL: Level = Level(2);

// Datasets' facts, key columns (hiding a same-path attribute) and stored paths.
pub(crate) struct LayerSchema {
    kind: GeomKind,
    datasets: Vec<DatasetId>,
    absent: Vec<Vec<String>>,
    names: Vec<Name>,
    facts: usize,
    used: Vec<Cell<bool>>,
    // The layer's datasets the store lacks: a name only they have reads as null.
    elsewhere: Vec<LogicalSchema>,
}

struct Name {
    name: String,
    held: Vec<Option<Held>>,
}

#[derive(Clone, Copy, PartialEq)]
enum Held {
    Key(Slot),
    Value(Type),
}

impl Held {
    fn ty(self) -> Type {
        match self {
            Held::Key(_) => Type::Str,
            Held::Value(ty) => ty,
        }
    }
}

impl Display for Held {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Held::Key(slot) => {
                let (role, _) = ROLES.iter().find(|(_, s)| s == slot).expect("a role slot");
                write!(f, "the {role} key")
            }
            Held::Value(ty) => write!(f, "{ty}"),
        }
    }
}

impl Name {
    fn held(&self) -> Option<Held> {
        let mut held = self.held.iter().flatten();
        let first = *held.next()?;
        held.all(|&h| h == first).then_some(first)
    }
}

impl LayerSchema {
    pub fn new(
        kind: GeomKind,
        datasets: &[(DatasetId, DatasetView<'_>)],
        elsewhere: Vec<LogicalSchema>,
    ) -> LayerSchema {
        let n = datasets.len();
        let mut names: Vec<Name> = Vec::new();
        let hold = |names: &mut Vec<Name>, start: usize, name: &str, d: usize, held: Held| {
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
            names[i].held[d] = Some(held);
        };
        for (d, (id, _)) in datasets.iter().enumerate() {
            if let Some(fact) = id.fact() {
                hold(&mut names, 0, fact, d, Held::Value(Type::Float));
            }
        }
        let facts = names.len();
        for (d, (_, view)) in datasets.iter().enumerate() {
            let m = view.manifest;
            let key = m.key.roles();
            for ((role, slot), path) in ROLES.into_iter().zip(key) {
                if let Some(path) = path.filter(|&p| p != role) {
                    hold(&mut names, facts, path, d, Held::Key(slot));
                }
            }
            for a in &m.attributes {
                if !covers(&m.absent, &a.path) && !key.contains(&Some(a.path.as_str())) {
                    hold(
                        &mut names,
                        facts,
                        &a.path,
                        d,
                        Held::Value(expr_type(a.kind)),
                    );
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
            elsewhere,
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
            .map(|(n, u)| {
                let value = matches!(n.held(), Some(Held::Value(_)));
                (u.get() && value).then_some(n.name.as_str())
            })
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
            MERCATOR_SCALE => (SCALE, Type::Float, ROW_LEVEL),
            "id" => (ID, Type::Str, ROW_LEVEL),
            CLIMATE => (CLIMATE_SLOT, Type::Str, ROW_LEVEL),
            ALTITUDE => (ALTITUDE_SLOT, Type::Int, ROW_LEVEL),
            _ => {
                let Some(i) = self.names.iter().position(|n| n.name == name) else {
                    let (_, ty, _) = self.elsewhere.iter().find_map(|s| s.slot(name))?;
                    return Some((Slot::NULL, ty, Level(0)));
                };
                let held = self.names[i].held()?;
                let ty = held.ty();
                if at.is_some_and(|d| self.names[i].held[d].is_none()) {
                    return Some((Slot::NULL, ty, Level(0)));
                }
                self.used[i].set(true);
                if let Held::Key(slot) = held {
                    return Some((slot, ty, CLASS_LEVEL));
                }
                if i < self.facts {
                    return Some((FACT, ty, ROW_LEVEL));
                }
                let level = match self.kind {
                    GeomKind::Line => Level(3),
                    _ => ROW_LEVEL,
                };
                (Slot(PATHS + (i - self.facts) as u32), ty, level)
            }
        })
    }

    fn missing_name(&self, name: &str) -> String {
        self.conflict(name).unwrap_or_else(|| {
            let list = |ds: Vec<&DatasetId>| {
                ds.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
            };
            let absent: Vec<_> = (self.datasets.iter().zip(&self.absent))
                .filter(|(_, a)| covers(a, name))
                .map(|(d, _)| d)
                .collect();
            let was = if self.datasets.len() == 1 { "was" } else { "were" };
            let ingested = list(self.datasets.iter().collect());
            if [SPLIT_ZOOM, GAP_M].contains(&name) {
                format!(
                    "`{name}` is not in the store: {ingested} {was} ingested without centre lines; set `centre` on the line dataset in the ingest settings"
                )
            } else if absent.is_empty() {
                format!(
                    "`{name}` is not in the store: {ingested} {was} ingested without it; add it to the attributes in the ingest settings"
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
            .filter_map(|(d, h)| Some((d, (*h)?)));
        let (a, ha) = held.next()?;
        let (b, hb) = held.find(|(_, h)| *h != ha)?;
        Some(format!("`{name}` is {ha} in {a} but {hb} in {b}"))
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

// One stored row: a feature row, or in a line layer a range tuple row with its stroke's length, tiebreak and id.
pub(crate) struct StoreRow<'a, 's> {
    pub columns: &'a [Column<'s>],
    pub row: u32,
    pub fact: f64,
    pub tiebreak: u64,
    pub id: Option<u128>,
    pub text: OnceCell<[u8; ID_LEN]>,
    pub altitudes: Option<&'a Altitudes>,
}

impl<'a, 's> StoreRow<'a, 's> {
    pub fn new(
        columns: &'a [Column<'s>],
        row: u32,
        fact: f64,
        tiebreak: u64,
        id: Option<u128>,
        altitudes: Option<&'a Altitudes>,
    ) -> StoreRow<'a, 's> {
        StoreRow {
            columns,
            row,
            fact,
            tiebreak,
            id,
            text: OnceCell::new(),
            altitudes,
        }
    }

    fn id_text(&self) -> Value<'_> {
        let Some(id) = self.id else {
            return Value::Null;
        };
        Value::Str(self.text.get_or_init(|| {
            let mut text = [0; ID_LEN];
            write!(&mut text[..], "{}", GersId(id)).expect("a GERS id is 36 bytes");
            text
        }))
    }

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
        if slot == SCALE {
            return Value::Float(tiebreak_scale(self.tiebreak));
        }
        if slot == ID {
            return self.id_text();
        }
        if slot == CLIMATE_SLOT {
            return Value::Str(climate(self.tiebreak).as_bytes());
        }
        if slot == ALTITUDE_SLOT {
            return self
                .altitudes
                .and_then(|a| a.at(self.tiebreak))
                .map_or(Value::Null, Value::Int);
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
            Some(Stored::List(mut l)) => l
                .next()
                .filter(|s| !s.is_empty())
                .map_or(Value::Null, Value::Str),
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
