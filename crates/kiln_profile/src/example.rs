use std::collections::HashMap;
use std::fmt::Write;

use kiln_core::{ALTITUDE, MERCATOR_SCALE};
use kiln_expr::{Frame, Row, Schema, Slot, Type, Value};

use crate::gate::Check;
use crate::profile::Layer;
use crate::source::ExampleSource;
use crate::typed::Compiled;

// Runs each example through the layer's program, logically: a mock row from `feature`, no store.
pub(crate) fn check(
    layer: &Layer,
    compiled: &[Compiled],
    examples: &[ExampleSource],
) -> Result<(), String> {
    for (i, example) in examples.iter().enumerate() {
        run(layer, compiled, example)
            .map_err(|e| format!("example {} (zoom {}): {e}", i + 1, example.zoom))?;
    }
    Ok(())
}

fn run(layer: &Layer, compiled: &[Compiled], example: &ExampleSource) -> Result<(), String> {
    if !(layer.min_zoom..=layer.max_zoom).contains(&example.zoom) {
        return Err(format!(
            "zoom is outside the layer's zooms {}..={}",
            layer.min_zoom, layer.max_zoom
        ));
    }
    let expect = match (&example.expect, example.drop) {
        (Some(_), true) => return Err("give either expect or drop = true, not both".to_owned()),
        (None, false) => return Err("needs expect = { .. } or drop = true".to_owned()),
        (expect, _) => expect.as_ref(),
    };
    let (c, row) = mock(compiled, example)?;
    let p = &c.program;
    let mut frame = Frame::new();
    let mut e = p.row(&row, &mut frame);
    for (name, check) in [
        ("where", Check::Filter),
        ("feature_min_zoom", Check::MinZoom),
        ("feature_max_zoom", Check::MaxZoom),
    ] {
        let Some(i) = p.output(name) else { continue };
        let v = e.eval(i);
        if !check.pass(v, example.zoom) {
            return match expect {
                None => Ok(()),
                Some(_) => Err(format!(
                    "expected the feature to be kept, but {name} is {} at zoom {}",
                    show(v),
                    example.zoom
                )),
            };
        }
    }
    let Some(expect) = expect else {
        let mut kept = String::new();
        for (j, (name, _)) in layer.attributes.iter().enumerate() {
            let i = p.output(&format!("attributes.{name}")).expect("compiled");
            let sep = if j == 0 { "" } else { ", " };
            write!(kept, "{sep}{name} = {}", show(e.eval(i))).expect("string");
        }
        return Err(format!(
            "expected the feature to be dropped, but it is kept with {{ {kept} }}"
        ));
    };
    let mut wrong = Vec::new();
    for (name, want) in expect {
        let Some(i) = p.output(&format!("attributes.{name}")) else {
            return Err(format!(
                "expect has `{name}`, which is not an attribute of the layer"
            ));
        };
        let got = e.eval(i);
        if !matches(want, got)? {
            wrong.push(format!("expected {name} = {want}, got {}", show(got)));
        }
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(wrong.join("; "))
    }
}

fn matches(want: &toml::Value, got: Value<'_>) -> Result<bool, String> {
    Ok(match (want, got) {
        (toml::Value::String(a), Value::Str(b)) => a.as_bytes() == b,
        (toml::Value::Boolean(a), Value::Bool(b)) => *a == b,
        (toml::Value::Integer(a), Value::Int(b)) => *a == b,
        (toml::Value::Integer(a), Value::Float(b)) => *a as f64 == b,
        (toml::Value::Float(a), Value::Float(b)) => *a == b,
        (toml::Value::Float(a), Value::Int(b)) => *a == b as f64,
        (toml::Value::Array(_) | toml::Value::Table(_) | toml::Value::Datetime(_), _) => {
            return Err(format!(
                "expect value {want} is not a string, number or boolean"
            ));
        }
        _ => false,
    })
}

fn show(v: Value<'_>) -> String {
    match v {
        Value::Null => "null".to_owned(),
        Value::Bool(b) => b.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(x) => format!("{x:?}"),
        Value::Str(s) => format!("{:?}", String::from_utf8_lossy(s)),
    }
}

// The first dataset whose schema knows every key of the example's feature, with the row it makes.
fn mock<'c>(
    compiled: &'c [Compiled],
    example: &ExampleSource,
) -> Result<(&'c Compiled, MockRow), String> {
    let mut first_error = None;
    for c in compiled {
        match MockRow::new(c, example) {
            Ok(row) => return Ok((c, row)),
            Err(e) => {
                first_error.get_or_insert(e);
            }
        }
    }
    Err(first_error.unwrap_or_else(|| "the layer has no dataset".to_owned()))
}

#[derive(PartialEq)]
enum Held {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(Vec<String>),
    Map(Vec<(String, String)>),
}

struct MockRow {
    zoom: Slot,
    level: i64,
    held: HashMap<Slot, Held>,
}

impl MockRow {
    fn new(c: &Compiled, example: &ExampleSource) -> Result<MockRow, String> {
        let (zoom, ..) = c.schema.slot("zoom").expect("every schema has zoom");
        let mut row = MockRow {
            zoom,
            level: i64::from(example.zoom),
            held: HashMap::new(),
        };
        for (key, value) in &example.feature {
            if key == "zoom" {
                return Err("feature cannot set zoom; the example has its own zoom".to_owned());
            }
            row.fill(c, key, value)?;
        }
        if let Some((slot, ..)) = c.schema.slot(MERCATOR_SCALE) {
            row.held.entry(slot).or_insert(Held::Float(1.0));
        }
        // An example stands at the equator and at sea level unless it says otherwise.
        if let Some((slot, ..)) = c.schema.slot(ALTITUDE) {
            row.held.entry(slot).or_insert(Held::Int(0));
        }
        Ok(row)
    }

    fn fill(&mut self, c: &Compiled, path: &str, value: &toml::Value) -> Result<(), String> {
        if let Some((slot, ty, _)) = c.schema.slot(path) {
            let held = hold(ty, value).map_err(|e| format!("feature {path}: {e}"))?;
            if let Held::Str(text) = &held
                && c.schema.vocabularies().iter().any(|(s, _)| *s == slot)
            {
                c.schema
                    .check(path, text)
                    .map_err(|e| format!("feature {path}: {e}"))?;
            }
            if self.held.get(&slot).is_some_and(|h| *h != held) {
                return Err(format!(
                    "feature {path}: another name for the same key column has another value"
                ));
            }
            self.held.insert(slot, held);
            return Ok(());
        }
        if let toml::Value::Table(table) = value {
            for (key, value) in table {
                self.fill(c, &format!("{path}.{key}"), value)?;
            }
            return Ok(());
        }
        if let Some((prefix, key)) = path.rsplit_once('.')
            && let Some((slot, Type::StrMap, _)) = c.schema.slot(prefix)
        {
            let toml::Value::String(text) = value else {
                return Err(format!("feature {path}: expected a string"));
            };
            let entry = (key.to_owned(), text.clone());
            match self
                .held
                .entry(slot)
                .or_insert_with(|| Held::Map(Vec::new()))
            {
                Held::Map(items) => items.push(entry),
                _ => unreachable!("a map slot holds a map"),
            }
            return Ok(());
        }
        Err(format!("feature {path} is not a field of {}", c.dataset))
    }
}

fn hold(ty: Type, value: &toml::Value) -> Result<Held, String> {
    let wrong = |want: &str| Err(format!("expected {want}, found {}", value.type_str()));
    match (ty, value) {
        (Type::Bool, toml::Value::Boolean(b)) => Ok(Held::Bool(*b)),
        (Type::Int, toml::Value::Integer(i)) => Ok(Held::Int(*i)),
        (Type::Float, toml::Value::Float(x)) => Ok(Held::Float(*x)),
        (Type::Float, toml::Value::Integer(i)) => Ok(Held::Float(*i as f64)),
        (Type::Str, toml::Value::String(s)) => Ok(Held::Str(s.clone())),
        (Type::StrList, toml::Value::Array(items)) => items
            .iter()
            .map(|v| v.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .map(Held::List)
            .ok_or_else(|| "expected an array of strings".to_owned()),
        (Type::StrMap, toml::Value::Table(table)) => table
            .iter()
            .map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_owned())))
            .collect::<Option<Vec<_>>>()
            .map(Held::Map)
            .ok_or_else(|| "expected a table of strings".to_owned()),
        (Type::Bool, _) => wrong("a boolean"),
        (Type::Int, _) => wrong("an integer"),
        (Type::Float, _) => wrong("a number"),
        (Type::Str, _) => wrong("a string"),
        (Type::StrList, _) => wrong("an array of strings"),
        (Type::StrMap, _) => wrong("a table of strings"),
    }
}

impl Row for MockRow {
    fn get(&self, slot: Slot) -> Value<'_> {
        if slot == self.zoom {
            return Value::Int(self.level);
        }
        match self.held.get(&slot) {
            Some(Held::Bool(b)) => Value::Bool(*b),
            Some(Held::Int(i)) => Value::Int(*i),
            Some(Held::Float(x)) => Value::Float(*x),
            Some(Held::Str(s)) => Value::Str(s.as_bytes()),
            _ => Value::Null,
        }
    }

    fn map_get(&self, slot: Slot, key: &[u8]) -> Value<'_> {
        match self.held.get(&slot) {
            Some(Held::Map(items)) => items
                .iter()
                .find(|(k, _)| k.as_bytes() == key)
                .map_or(Value::Null, |(_, v)| Value::Str(v.as_bytes())),
            _ => Value::Null,
        }
    }

    fn list_first(&self, slot: Slot) -> Value<'_> {
        match self.held.get(&slot) {
            Some(Held::List(items)) => items
                .first()
                .filter(|v| !v.is_empty())
                .map_or(Value::Null, |v| Value::Str(v.as_bytes())),
            _ => Value::Null,
        }
    }

    fn list_contains(&self, slot: Slot, needle: &[u8]) -> Option<bool> {
        match self.held.get(&slot) {
            Some(Held::List(items)) => Some(items.iter().any(|v| v.as_bytes() == needle)),
            _ => None,
        }
    }
}
