use kiln_mlt::OutType;
use kiln_store::Value;

use crate::rule::ShardRule;

// A `fn:` attribute of the profile, compiled once per layer to the store paths it reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Func {
    CleanName,
    Capital,
    PlaceRank,
    Structure,
}

// Path indexes of a function's store paths; a one-path function repeats its path.
pub(crate) type Paths = [usize; 2];

// The function of a `fn:<name>` built so far: its store paths, its output type, and whether line
// layers (whose rows are range tuples) may use it.
pub(crate) fn function(name: &str) -> Option<(Func, &'static [&'static str], OutType, bool)> {
    Some(match name {
        "clean_name" => (Func::CleanName, &[NAME], OutType::Str, true),
        "capital" => (Func::Capital, &[CAPITAL_OF], OutType::I64, false),
        "place_rank" => (Func::PlaceRank, &[PROMINENCE], OutType::I64, false),
        "structure" => (
            Func::Structure,
            &[ROAD_FLAGS, RAIL_FLAGS],
            OutType::Str,
            true,
        ),
        _ => return None,
    })
}

pub(crate) const NOT_BUILT: [&str; 1] = ["script_ok"];

const NAME: &str = "names.primary";
const CAPITAL_OF: &str = "capital_of_divisions.division_id";
const PROMINENCE: &str = "cartography.prominence";
const ROAD_FLAGS: &str = "road_flags";
const RAIL_FLAGS: &str = "rail_flags";

// The per class code input of `place_rank`: 0 country, 1 region, 2 anything else.
pub(crate) fn subtype_rank(subtype: Option<&[u8]>) -> u8 {
    match subtype {
        Some(b"country") => 0,
        Some(b"region") => 1,
        _ => 2,
    }
}

impl Func {
    // Whether the function has a value for this row.
    #[inline]
    pub fn present(self, shard: &ShardRule<'_>, paths: Paths, row: u32) -> bool {
        let v = shard.columns[paths[0]].get(row);
        match self {
            Func::CleanName => matches!(v, Some(Value::Str(raw)) if has_name(raw)),
            Func::Capital => matches!(v, Some(Value::List(l)) if l.len() > 0),
            Func::PlaceRank => true,
            Func::Structure => structure(shard, paths, row).is_some(),
        }
    }

    // The value word of the row (a string is appended to `arena`), or None.
    #[inline]
    pub fn word(
        self,
        shard: &ShardRule<'_>,
        paths: Paths,
        row: u32,
        arena: &mut Vec<u8>,
    ) -> Option<u64> {
        let v = shard.columns[paths[0]].get(row);
        match self {
            Func::CleanName => match v {
                Some(Value::Str(raw)) => clean_name(raw, arena).then_some(0),
                _ => None,
            },
            Func::Capital => matches!(v, Some(Value::List(l)) if l.len() > 0).then_some(1),
            Func::PlaceRank => {
                let class = shard.view.feature(row).class;
                Some(place_rank(shard.subtype_rank[usize::from(class)], v) as u64)
            }
            Func::Structure => {
                arena.extend_from_slice(structure(shard, paths, row)?);
                Some(0)
            }
        }
    }
}

// "bridge" or "tunnel" from the road or rail flags in effect on the stretch.
fn structure(shard: &ShardRule<'_>, paths: Paths, row: u32) -> Option<&'static [u8]> {
    let has = |flag: &[u8]| {
        paths.iter().any(|&p| {
            matches!(shard.columns[p].get(row), Some(Value::List(l)) if l.clone().any(|f| f == flag))
        })
    };
    if has(b"is_bridge") {
        Some(b"bridge")
    } else if has(b"is_tunnel") {
        Some(b"tunnel")
    } else {
        None
    }
}

#[inline]
fn separator(c: char) -> bool {
    c.is_whitespace() || c.is_control()
}

fn has_name(raw: &[u8]) -> bool {
    match std::str::from_utf8(raw) {
        Ok(s) => s.chars().any(|c| !separator(c)),
        Err(_) => !raw.is_empty(),
    }
}

// The name's words joined by one space; false when none is left.
fn clean_name(raw: &[u8], out: &mut Vec<u8>) -> bool {
    let start = out.len();
    let Ok(s) = std::str::from_utf8(raw) else {
        out.extend_from_slice(raw);
        return !raw.is_empty();
    };
    for word in s.split(separator).filter(|w| !w.is_empty()) {
        if out.len() > start {
            out.push(b' ');
        }
        out.extend_from_slice(word.as_bytes());
    }
    out.len() > start
}

// Ascending importance: country 0, region 1, others 2 + (100 - prominence).
fn place_rank(subtype_rank: u8, prominence: Option<Value<'_>>) -> i64 {
    if subtype_rank < 2 {
        return i64::from(subtype_rank);
    }
    let p = match prominence {
        Some(Value::Int(p)) => p,
        Some(Value::Float(p)) => p as i64,
        _ => 0,
    };
    2 + 100 - p.clamp(0, 100)
}
