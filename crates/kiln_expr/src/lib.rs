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
mod translit;

use std::fmt;
use std::ops::Range;

pub use compile::Unit;
pub use eval::{Eval, Frame, Saved, Scratch};
pub use func::{Function, Param, Registry, Signature};
pub use node::{Expr, LiteralSite, Program};
pub use translit::{Position, Transliteration};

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

impl Slot {
    // A name the schema knows that has no value here: rows read null from slots they do not hold.
    pub const NULL: Slot = Slot(u32::MAX);
}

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

    // Why `name` has no slot, where the schema can say more than that the name is unknown.
    fn missing(&self, _name: &str) -> Option<String> {
        None
    }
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

    // "message (bytes a..b)", then the line of `source` holding the span with carets under it; the
    // span 0..0 is the whole item, and adds nothing.
    pub fn render(&self, source: &str) -> String {
        let mut out = self.message.clone();
        if self.span != (0..0) {
            out.push_str(&format!(" (bytes {}..{})", self.span.start, self.span.end));
        }
        if let Some(lines) = caret(source, &self.span) {
            out.push('\n');
            out.push_str(&lines);
        }
        out
    }
}

// The line of `source` holding the span's start, and a caret line under the part of the span on it.
fn caret(source: &str, span: &Range<usize>) -> Option<String> {
    if span.is_empty() || span.end > source.len() || !source.is_char_boundary(span.start) {
        return None;
    }
    let start = source[..span.start].rfind('\n').map_or(0, |i| i + 1);
    let end = source[span.start..]
        .find('\n')
        .map_or(source.len(), |i| span.start + i);
    let stop = span.end.min(end);
    if !source.is_char_boundary(stop) {
        return None;
    }
    let column = source[start..span.start].chars().count();
    let width = source[span.start..stop].chars().count().max(1);
    Some(format!(
        "    {}\n    {}{}",
        &source[start..end],
        " ".repeat(column),
        "^".repeat(width)
    ))
}

impl fmt::Display for ExprError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(item) = &self.item {
            write!(f, "{item}: ")?;
        }
        f.write_str(&self.render(""))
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
