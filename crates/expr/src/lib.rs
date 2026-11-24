mod builtin;
mod compile;
mod display;
mod eval;
mod func;
mod lex;
mod node;
mod parse;
mod rebuild;
mod script;
mod text;

use std::fmt;
use std::ops::Range;

pub use compile::Unit;
pub use eval::{Eval, Frame, Scratch};
pub use func::{Function, Param, Registry, Signature};
pub use node::{Expr, LiteralSite, Program};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    Bool,
    Int,
    Float,
    Str,
    StrList,
    StrMap,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Level(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Slot(pub u32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value<'a> {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(&'a [u8]),
}

// Parses `source` without resolving names or types, as a loader does before any schema is known.
pub fn check_syntax(source: &str) -> Result<(), ExprError> {
    parse::parse(source).map(drop)
}

pub trait Schema {
    fn slot(&self, name: &str) -> Option<(Slot, Type, Level)>;
}

pub trait Row {
    fn get(&self, slot: Slot) -> Value<'_>;
    fn map_get(&self, slot: Slot, key: &[u8]) -> Value<'_>;
    fn list_first(&self, slot: Slot) -> Value<'_>;
    // None when the list itself is null.
    fn list_contains(&self, slot: Slot, needle: &[u8]) -> Option<bool>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExprError {
    // The unit item at fault, as "table civic", "let name" or "output kind"; None for a function.
    pub item: Option<String>,
    // Byte span in the item's source.
    pub span: Range<usize>,
    pub message: String,
}

impl ExprError {
    pub(crate) fn new(span: Range<usize>, message: impl Into<String>) -> Self {
        Self {
            item: None,
            span,
            message: message.into(),
        }
    }
}

impl fmt::Display for ExprError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(item) = &self.item {
            write!(f, "{item}: ")?;
        }
        write!(
            f,
            "{} (bytes {}..{})",
            self.message, self.span.start, self.span.end
        )
    }
}

impl std::error::Error for ExprError {}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Type::Bool => "bool",
            Type::Int => "int",
            Type::Float => "float",
            Type::Str => "str",
            Type::StrList => "list",
            Type::StrMap => "map",
        })
    }
}
