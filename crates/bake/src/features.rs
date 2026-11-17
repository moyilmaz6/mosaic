use kiln_core::{GeomKind, GersId, GridXY};
use kiln_geom::{Lines, Rings};
use kiln_settings::AttrKind;
use kiln_store::{TupleView, Value};

use crate::functions::OutType;

// The output type of a stored attribute kind (PLAN 2.6, output values).
pub(crate) fn out_type(kind: AttrKind) -> OutType {
    match kind {
        AttrKind::Bool => OutType::Bool,
        AttrKind::Int | AttrKind::RulesInt => OutType::I64,
        AttrKind::Float => OutType::F64,
        AttrKind::String
        | AttrKind::RulesString
        | AttrKind::StringList
        | AttrKind::Flags
        | AttrKind::StringMap => OutType::Str,
    }
}

// A stored value as it goes into a tile, for feature attributes and spans alike: a list becomes a
// JSON array of its strings, a map a JSON object in stored order.
pub(crate) fn out_value(v: Value<'_>) -> OutValue {
    let json = |s: &str| serde_json::Value::from(s).to_string();
    match v {
        Value::Bool(b) => OutValue::Bool(b),
        Value::Int(i) => OutValue::I64(i),
        Value::Float(x) => OutValue::F64(x),
        Value::Str(s) => OutValue::Str(s.to_owned()),
        Value::StrList(l) => {
            let items: Vec<String> = l.iter().map(json).collect();
            OutValue::Str(format!("[{}]", items.join(",")))
        }
        Value::StrMap(m) => {
            let items: Vec<String> = m
                .iter()
                .map(|(k, v)| format!("{}:{}", json(k), json(v)))
                .collect();
            OutValue::Str(format!("{{{}}}", items.join(",")))
        }
    }
}

// One output attribute value; becomes a kiln_mlt column at encode.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum OutValue {
    Bool(bool),
    I64(i64),
    F64(f64),
    Str(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OutFeature {
    pub id: GersId,
    pub tiebreak: u64,
    // Index of the matched [[layer.class]] rule, for "$class_order".
    pub class_order: u16,
    // Index-parallel with the rule's output attributes.
    pub attrs: Vec<Option<OutValue>>,
    // Index into UnitFeatures.rings.features, .lines.features or .points, by kind.
    pub geom: u32,
}

// One unit's features between select and encode; geometry by the layer's kind.
#[derive(Clone, Debug)]
pub(crate) struct UnitFeatures {
    pub kind: GeomKind,
    pub features: Vec<OutFeature>,
    pub rings: Rings,
    pub lines: Lines,
    pub points: Vec<GridXY>,
}

impl UnitFeatures {
    pub fn new(kind: GeomKind) -> UnitFeatures {
        UnitFeatures {
            kind,
            features: Vec::new(),
            rings: Rings::default(),
            lines: Lines::default(),
            points: Vec::new(),
        }
    }

    pub fn clear(&mut self, kind: GeomKind) {
        self.kind = kind;
        self.features.clear();
        self.rings.clear();
        self.lines.clear();
        self.points.clear();
    }
}

// A profile function over one range tuple, e.g. fn:structure.
pub(crate) type TupleFn = fn(&TupleView<'_>) -> Option<OutValue>;
