use crate::eval::Scratch;
use crate::func::{Function, Param, Signature};
use crate::{Type, Value, script, text};

type Call = for<'a> fn(&[Value<'a>], &'a Scratch) -> Value<'a>;

#[derive(Clone, Copy)]
pub(crate) struct Builtin {
    name: &'static str,
    params: &'static [Param],
    variadic: bool,
    returns: Param,
    call: Call,
}

impl Function for Builtin {
    fn name(&self) -> &str {
        self.name
    }

    fn signature(&self) -> Signature {
        Signature {
            params: self.params.to_vec(),
            variadic: self.variadic,
            returns: self.returns,
        }
    }

    fn call<'a>(&self, args: &[Value<'a>], scratch: &'a Scratch) -> Value<'a> {
        (self.call)(args, scratch)
    }
}

const STR: Param = Param::Type(Type::Str);
const FLOAT: Param = Param::Type(Type::Float);

pub(crate) const BUILTINS: &[Builtin] = &[
    Builtin {
        name: "lower",
        params: &[STR],
        variadic: false,
        returns: STR,
        call: |args, scratch| match args {
            [Value::Str(s)] => Value::Str(text::lower(s, scratch)),
            _ => Value::Null,
        },
    },
    Builtin {
        name: "squash_spaces",
        params: &[STR],
        variadic: false,
        returns: STR,
        call: |args, scratch| match args {
            [Value::Str(s)] => text::squash_spaces(s, scratch),
            _ => Value::Null,
        },
    },
    Builtin {
        name: "before",
        params: &[STR, STR],
        variadic: false,
        returns: STR,
        call: |args, _| match *args {
            [Value::Str(s), Value::Str(sep)] => text::split_at_first(s, sep, true),
            _ => Value::Null,
        },
    },
    Builtin {
        name: "after",
        params: &[STR, STR],
        variadic: false,
        returns: STR,
        call: |args, _| match *args {
            [Value::Str(s), Value::Str(sep)] => text::split_at_first(s, sep, false),
            _ => Value::Null,
        },
    },
    Builtin {
        name: "clean_name",
        params: &[STR],
        variadic: false,
        returns: STR,
        call: |args, scratch| match args {
            [Value::Str(s)] => text::clean_name(s, scratch),
            _ => Value::Null,
        },
    },
    Builtin {
        name: "script_ok",
        params: &[STR, STR],
        variadic: false,
        returns: Param::Type(Type::Bool),
        call: |args, _| match args {
            [Value::Str(name), country] => {
                let country = match country {
                    Value::Str(c) => c,
                    _ => &[][..],
                };
                Value::Bool(script::script_ok(name, country))
            }
            _ => Value::Null,
        },
    },
    Builtin {
        name: "script",
        params: &[STR],
        variadic: false,
        returns: STR,
        call: |args, _| match args {
            [Value::Str(s)] => {
                script::script_name(s).map_or(Value::Null, |n| Value::Str(n.as_bytes()))
            }
            _ => Value::Null,
        },
    },
    Builtin {
        name: "nullif",
        params: &[STR, STR],
        variadic: false,
        returns: STR,
        call: |args, _| match *args {
            [Value::Str(a), Value::Str(b)] if a == b => Value::Null,
            [a, _] => a,
            _ => Value::Null,
        },
    },
    Builtin {
        name: "min",
        params: &[Param::Number, Param::Number],
        variadic: true,
        returns: Param::Number,
        call: |args, _| fold(args, i64::min, f64::min),
    },
    Builtin {
        name: "max",
        params: &[Param::Number, Param::Number],
        variadic: true,
        returns: Param::Number,
        call: |args, _| fold(args, i64::max, f64::max),
    },
    Builtin {
        name: "clamp",
        params: &[Param::Number, Param::Number, Param::Number],
        variadic: false,
        returns: Param::Number,
        call: |args, _| match *args {
            [Value::Int(x), Value::Int(lo), Value::Int(hi)] => Value::Int(x.max(lo).min(hi)),
            [Value::Float(x), Value::Float(lo), Value::Float(hi)] => {
                Value::Float(x.max(lo).min(hi))
            }
            _ => Value::Null,
        },
    },
    Builtin {
        name: "log2",
        params: &[FLOAT],
        variadic: false,
        returns: FLOAT,
        call: |args, _| match *args {
            [Value::Float(x)] => finite(kiln_math::log2(x)),
            _ => Value::Null,
        },
    },
    Builtin {
        name: "round",
        params: &[FLOAT],
        variadic: false,
        returns: Param::Type(Type::Int),
        call: |args, _| match *args {
            [Value::Float(x)] => int(x.round()),
            _ => Value::Null,
        },
    },
    Builtin {
        name: "floor",
        params: &[FLOAT],
        variadic: false,
        returns: Param::Type(Type::Int),
        call: |args, _| match *args {
            [Value::Float(x)] => int(x.floor()),
            _ => Value::Null,
        },
    },
    // A number in [0, 1) spread evenly by its arguments, the same on every run and machine.
    Builtin {
        name: "hash",
        params: &[STR],
        variadic: true,
        returns: FLOAT,
        call: |args, _| unit_hash(args),
    },
    // The first kind of "kind weight, kind weight, …" whose running weight passes x times the total; x in [0, 1).
    Builtin {
        name: "choose",
        params: &[STR, FLOAT],
        variadic: false,
        returns: STR,
        call: |args, _| match *args {
            [Value::Str(mix), Value::Float(x)] => choose(mix, x).map_or(Value::Null, Value::Str),
            _ => Value::Null,
        },
    },
];

fn choose(mix: &[u8], x: f64) -> Option<&[u8]> {
    if !(0.0..1.0).contains(&x) {
        return None;
    }
    let entries = mix
        .split(|&b| b == b',')
        .map(|entry| {
            let entry = std::str::from_utf8(entry).ok()?.trim();
            let (kind, weight) = entry.split_once(char::is_whitespace)?;
            let weight: f64 = weight.trim().parse().ok()?;
            (!kind.is_empty() && weight.is_finite() && weight > 0.0).then_some((kind, weight))
        })
        .collect::<Option<Vec<_>>>()?;
    let target = x * entries.iter().map(|&(_, w)| w).sum::<f64>();
    let mut total = 0.0;
    let chosen = entries.iter().find(|&&(_, weight)| {
        total += weight;
        total > target
    });
    chosen.or(entries.last()).map(|&(kind, _)| kind.as_bytes())
}

fn unit_hash(args: &[Value<'_>]) -> Value<'static> {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for arg in args {
        let Value::Str(s) = arg else {
            return Value::Null;
        };
        for &b in s.iter().chain(&[0xff]) {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^= h >> 31;
    Value::Float((h >> 11) as f64 / (1u64 << 53) as f64)
}

fn int(r: f64) -> Value<'static> {
    if (-9.223_372_036_854_776e18..9.223_372_036_854_776e18).contains(&r) {
        Value::Int(r as i64)
    } else {
        Value::Null
    }
}

fn finite(x: f64) -> Value<'static> {
    if x.is_finite() {
        Value::Float(x)
    } else {
        Value::Null
    }
}

fn fold<'a>(args: &[Value<'a>], int: fn(i64, i64) -> i64, float: fn(f64, f64) -> f64) -> Value<'a> {
    let Some((&first, rest)) = args.split_first() else {
        return Value::Null;
    };
    rest.iter().fold(first, |acc, &v| match (acc, v) {
        (Value::Int(a), Value::Int(b)) => Value::Int(int(a, b)),
        (Value::Float(a), Value::Float(b)) => Value::Float(float(a, b)),
        _ => Value::Null,
    })
}
