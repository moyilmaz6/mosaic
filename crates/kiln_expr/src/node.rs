use std::fmt;
use std::sync::Arc;

use crate::eval::Frame;
use crate::func::Function;
use std::ops::Range;

use crate::{Level, Row, Slot, Type, Value};

pub(crate) type Id = u32;

// The static type of a node; Null is the type of the `null` literal, which fits anywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ty {
    Null,
    Bool,
    Int,
    Float,
    Str,
    StrList,
    StrMap,
}

impl From<Type> for Ty {
    fn from(t: Type) -> Self {
        match t {
            Type::Bool => Ty::Bool,
            Type::Int => Ty::Int,
            Type::Float => Ty::Float,
            Type::Str => Ty::Str,
            Type::StrList => Ty::StrList,
            Type::StrMap => Ty::StrMap,
        }
    }
}

impl Ty {
    // The output type of a node; None for the untyped `null`.
    pub(crate) fn output(self) -> Option<Type> {
        match self {
            Ty::Null => None,
            Ty::Bool => Some(Type::Bool),
            Ty::Int => Some(Type::Int),
            Ty::Float => Some(Type::Float),
            Ty::Str => Some(Type::Str),
            Ty::StrList => Some(Type::StrList),
            Ty::StrMap => Some(Type::StrMap),
        }
    }
}

impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Ty::Null => "null",
            Ty::Bool => "bool",
            Ty::Int => "int",
            Ty::Float => "float",
            Ty::Str => "str",
            Ty::StrList => "list",
            Ty::StrMap => "map",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Const {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    // Offset and length in the program's string pool.
    Str(u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arith {
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cmp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Path {
    pub slot: Slot,
    pub level: Level,
    pub label: u32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Op {
    Const(Const),
    Load(Path),
    MapGet(Path, Id),
    ListFirst(Path),
    ListHas(Path, Id),
    ListAny(Path),
    Let(u32),
    Not(Id),
    Neg(Id),
    Widen(Id),
    Has(Id),
    Arith(Arith, Id, Id),
    Cmp(Cmp, Id, Id),
    And(Id, Id),
    Or(Id, Id),
    Coalesce(Id, Id),
    Cond(Id, Id, Id),
    InSet(Id, u32),
    InRange(Id, u32),
    Lookup(u32, Id),
    // Function, first argument in `edges`, argument count.
    Call(u32, u32, u32),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Node {
    pub op: Op,
    pub ty: Ty,
    pub level: Level,
}

#[derive(Clone, Debug)]
pub(crate) enum Set {
    Int(Vec<i64>),
    Float(Vec<f64>),
    Str(Vec<(u32, u32)>),
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Bounds {
    Int(i64, i64, bool),
    Float(f64, f64, bool),
}

#[derive(Clone, Debug)]
pub(crate) struct Table {
    pub name: String,
    pub ty: Ty,
    // Sorted by key bytes; values[i] belongs to keys[i].
    pub keys: Vec<(u32, u32)>,
    pub values: Vec<Const>,
}

#[derive(Clone, Debug)]
pub(crate) struct LetDef {
    pub name: String,
    pub root: Id,
}

#[derive(Clone, Debug)]
pub(crate) struct Literal {
    pub slot: Slot,
    pub item: String,
    pub value: String,
    pub span: Range<usize>,
}

// A string literal compared with a schema slot, and where it was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiteralSite {
    // The unit item holding it, as in `ExprError::item`.
    pub item: String,
    pub value: String,
    // Byte span in the item's source; 0..0 for a table key.
    pub span: Range<usize>,
}

// Where a table read takes its key: a schema slot, or the value read from another table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyFrom {
    Slot(Slot),
    Table(String),
}

#[derive(Clone, Debug)]
pub(crate) struct Out {
    pub name: String,
    pub ty: Type,
    pub root: Id,
}

// What every specialization of a unit shares.
#[derive(Default)]
pub(crate) struct Fixed {
    pub pool: Vec<u8>,
    pub sets: Vec<Set>,
    pub ranges: Vec<Bounds>,
    pub tables: Vec<Table>,
    pub functions: Vec<Arc<dyn Function>>,
    pub labels: Vec<String>,
    pub shared: Vec<String>,
}

impl Fixed {
    #[inline]
    pub(crate) fn bytes(&self, offset: u32, len: u32) -> &[u8] {
        &self.pool[offset as usize..(offset + len) as usize]
    }

    #[inline]
    pub(crate) fn value(&self, c: Const) -> Value<'_> {
        match c {
            Const::Null => Value::Null,
            Const::Bool(b) => Value::Bool(b),
            Const::Int(i) => Value::Int(i),
            Const::Float(f) => Value::Float(f),
            Const::Str(o, l) => Value::Str(self.bytes(o, l)),
        }
    }

    pub(crate) fn intern(&mut self, bytes: &[u8]) -> Const {
        let offset = self.pool.len() as u32;
        self.pool.extend_from_slice(bytes);
        Const::Str(offset, bytes.len() as u32)
    }
}

// A compiled unit: typed nodes in an arena, with lets computed at most once per row.
#[derive(Clone, Default)]
pub struct Program {
    pub(crate) fixed: Arc<Fixed>,
    pub(crate) nodes: Vec<Node>,
    pub(crate) edges: Vec<Id>,
    // Strings folded by `specialize`, addressed after the fixed pool.
    pub(crate) local: Vec<u8>,
    pub(crate) lets: Vec<LetDef>,
    pub(crate) outputs: Vec<Out>,
    // Empty after `specialize`.
    pub(crate) literals: Vec<Literal>,
    pub(crate) keyed: Vec<(String, KeyFrom)>,
    pub(crate) passed: Vec<(String, String)>,
}

impl Program {
    // The index of the named output, in the order the unit declared them.
    pub fn output(&self, name: &str) -> Option<usize> {
        self.outputs.iter().position(|o| o.name == name)
    }

    pub fn output_type(&self, output: usize) -> Type {
        self.outputs[output].ty
    }

    // The shared lets the unit read, directly or through each other, in the unit's order.
    pub fn shared_lets(&self) -> &[String] {
        &self.fixed.shared
    }

    // String literals compared with `slot`, then keys of tables indexed by it; table keys have span 0..0.
    pub fn literals_for(&self, slot: Slot) -> Vec<LiteralSite> {
        self.literals
            .iter()
            .filter(|l| l.slot == slot)
            .map(|l| LiteralSite {
                item: l.item.clone(),
                value: l.value.clone(),
                span: l.span.clone(),
            })
            .collect()
    }

    // The tables read with a slot or another table's value as key, lets seen through.
    pub fn table_keys(&self) -> &[(String, KeyFrom)] {
        &self.keyed
    }

    // The tables whose value is passed straight to `function` as its first argument, lets seen through.
    pub fn tables_into<'p>(&'p self, function: &'p str) -> impl Iterator<Item = &'p str> {
        self.passed
            .iter()
            .filter(move |(f, _)| f == function)
            .map(|(_, table)| table.as_str())
    }

    pub fn level(&self, output: usize) -> Level {
        self.nodes[self.outputs[output].root as usize].level
    }

    // The output's value when it no longer depends on any row, as after `specialize`.
    pub fn constant(&self, output: usize) -> Option<Value<'_>> {
        match self.nodes[self.outputs[output].root as usize].op {
            Op::Const(c) => Some(self.value(c)),
            _ => None,
        }
    }

    #[inline]
    pub(crate) fn bytes(&self, offset: u32, len: u32) -> &[u8] {
        let (o, l) = (offset as usize, len as usize);
        match o.checked_sub(self.fixed.pool.len()) {
            Some(o) => &self.local[o..o + l],
            None => &self.fixed.pool[o..o + l],
        }
    }

    #[inline]
    pub(crate) fn value(&self, c: Const) -> Value<'_> {
        match c {
            Const::Str(o, l) => Value::Str(self.bytes(o, l)),
            c => self.fixed.value(c),
        }
    }

    pub(crate) fn intern(&mut self, bytes: &[u8]) -> Const {
        let offset = (self.fixed.pool.len() + self.local.len()) as u32;
        self.local.extend_from_slice(bytes);
        Const::Str(offset, bytes.len() as u32)
    }
}

impl fmt::Debug for Program {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Program")
            .field("outputs", &self.outputs)
            .field("lets", &self.lets)
            .field("nodes", &self.nodes.len())
            .finish_non_exhaustive()
    }
}

impl Set {
    #[inline]
    pub(crate) fn contains(&self, p: &Fixed, v: Value<'_>) -> Value<'static> {
        let hit = match (self, v) {
            (Set::Str(keys), Value::Str(s)) => keys
                .binary_search_by(|&(o, l)| p.bytes(o, l).cmp(s))
                .is_ok(),
            (Set::Int(xs), Value::Int(i)) => xs.binary_search(&i).is_ok(),
            (Set::Float(xs), Value::Float(f)) => xs.contains(&f),
            _ => return Value::Null,
        };
        Value::Bool(hit)
    }
}

impl Bounds {
    #[inline]
    pub(crate) fn contains(self, v: Value<'_>) -> Value<'static> {
        let hit = match (self, v) {
            (Bounds::Int(lo, hi, inclusive), Value::Int(x)) => {
                x >= lo && (x < hi || (inclusive && x == hi))
            }
            (Bounds::Float(lo, hi, inclusive), Value::Float(x)) => {
                x >= lo && (x < hi || (inclusive && x == hi))
            }
            _ => return Value::Null,
        };
        Value::Bool(hit)
    }
}

impl Table {
    #[inline]
    pub(crate) fn get<'p>(&self, p: &'p Fixed, key: &[u8]) -> Value<'p> {
        match self.keys.binary_search_by(|&(o, l)| p.bytes(o, l).cmp(key)) {
            Ok(i) => p.value(self.values[i]),
            Err(_) => Value::Null,
        }
    }
}

// One compiled expression, such as a conjunct split off an output.
#[derive(Clone, Debug)]
pub struct Expr(pub(crate) Program);

impl Expr {
    pub fn level(&self) -> Level {
        self.0.level(0)
    }

    pub fn constant(&self) -> Option<Value<'_>> {
        self.0.constant(0)
    }

    pub fn eval<'a>(&'a self, row: &'a dyn Row, frame: &'a mut Frame) -> Value<'a> {
        self.0.row(row, frame).eval(0)
    }

    pub fn specialize(&self, known: &dyn Row, upto: Level) -> Expr {
        Expr(self.0.specialize(known, upto))
    }
}
