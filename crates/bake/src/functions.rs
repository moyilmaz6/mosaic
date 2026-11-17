use kiln_core::ClassKey;
use kiln_store::{FeatureView, TupleView, Value};

use crate::features::{OutValue, TupleFn};

// The type of an output attribute column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OutType {
    Bool,
    I64,
    F64,
    Str,
}

impl OutType {
    // The field type of TileJSON `vector_layers`.
    pub fn field_type(self) -> &'static str {
        match self {
            OutType::Bool => "Boolean",
            OutType::I64 | OutType::F64 => "Number",
            OutType::Str => "String",
        }
    }
}

pub(crate) type FeatureFn = fn(&FeatureView<'_>, &ClassKey) -> Option<OutValue>;

// A `fn:<name>` of the profile: the store paths it reads, its output type, and its forms.
pub(crate) struct Function {
    pub name: &'static str,
    pub reads: &'static [&'static str],
    pub ty: OutType,
    pub feature: FeatureFn,
    // None: not available in line layers.
    pub tuple: Option<TupleFn>,
}

pub(crate) fn function(name: &str) -> Option<&'static Function> {
    FUNCTIONS.iter().find(|f| f.name == name)
}

static FUNCTIONS: [Function; 5] = [
    Function {
        name: "clean_name",
        reads: &[NAME],
        ty: OutType::Str,
        feature: |f, _| clean_name(f),
        tuple: Some(|t| clean_name(t)),
    },
    Function {
        name: "structure",
        reads: &[ROAD_FLAGS, RAIL_FLAGS],
        ty: OutType::Str,
        feature: |f, _| structure(f),
        tuple: Some(|t| structure(t)),
    },
    Function {
        name: "capital",
        reads: &[CAPITAL_OF],
        ty: OutType::I64,
        feature: |f, _| capital(f),
        tuple: None,
    },
    Function {
        name: "script_ok",
        reads: &[NAME],
        ty: OutType::Bool,
        feature: |f, _| script_ok(f),
        tuple: Some(|t| script_ok(t)),
    },
    Function {
        name: "place_rank",
        reads: &[PROMINENCE],
        ty: OutType::I64,
        feature: place_rank,
        tuple: None,
    },
];

const NAME: &str = "names.primary";
const ROAD_FLAGS: &str = "road_flags";
const RAIL_FLAGS: &str = "rail_flags";
const CAPITAL_OF: &str = "capital_of_divisions.division_id";
const PROMINENCE: &str = "cartography.prominence";

// A feature row or a range tuple.
trait Attrs {
    fn get(&self, path: &str) -> Option<Value<'_>>;
}

impl Attrs for FeatureView<'_> {
    fn get(&self, path: &str) -> Option<Value<'_>> {
        self.attr(path)
    }
}

impl Attrs for TupleView<'_> {
    fn get(&self, path: &str) -> Option<Value<'_>> {
        self.attr(path)
    }
}

fn name(a: &impl Attrs) -> Option<String> {
    let Some(Value::Str(raw)) = a.get(NAME) else {
        return None;
    };
    let clean = raw
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (!clean.is_empty()).then_some(clean)
}

fn clean_name(a: &impl Attrs) -> Option<OutValue> {
    name(a).map(OutValue::Str)
}

// "bridge" or "tunnel" from the road or rail flags in effect on the stretch.
fn structure(a: &impl Attrs) -> Option<OutValue> {
    let has = |flag: &str| {
        [ROAD_FLAGS, RAIL_FLAGS].iter().any(
            |path| matches!(a.get(path), Some(Value::StrList(l)) if l.iter().any(|f| f == flag)),
        )
    };
    let s = if has("is_bridge") {
        "bridge"
    } else if has("is_tunnel") {
        "tunnel"
    } else {
        return None;
    };
    Some(OutValue::Str(s.to_owned()))
}

// 1 when the division is the capital of another division.
fn capital(a: &impl Attrs) -> Option<OutValue> {
    let Some(Value::StrList(of)) = a.get(CAPITAL_OF) else {
        return None;
    };
    (!of.is_empty()).then_some(OutValue::I64(1))
}

// Whether every letter of the name is Latin, Greek or Cyrillic.
fn script_ok(a: &impl Attrs) -> Option<OutValue> {
    let name = name(a)?;
    let ok = name
        .chars()
        .filter(|c| c.is_alphabetic())
        .all(|c| matches!(u32::from(c), 0..=0x052F | 0x1D00..=0x1FFF | 0x2C60..=0x2C7F | 0xA640..=0xA7FF));
    Some(OutValue::Bool(ok))
}

// Ascending importance: country 0, region 1, others 2 + (100 - prominence).
fn place_rank(f: &FeatureView<'_>, class: &ClassKey) -> Option<OutValue> {
    let rank = match class.subtype.as_deref() {
        Some("country") => 0,
        Some("region") => 1,
        _ => {
            let prominence = match f.attr(PROMINENCE) {
                Some(Value::Int(p)) => p,
                Some(Value::Float(p)) => p as i64,
                _ => 0,
            };
            2 + 100 - prominence.clamp(0, 100)
        }
    };
    Some(OutValue::I64(rank))
}
