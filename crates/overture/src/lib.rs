mod check;
mod enums;
mod schema;
mod types;

use kiln_core::{GeomKind, OvertureType};
use kiln_expr::Type;

pub use check::{ClassField, check_class, rejected_literals};
pub use schema::{LogicalSchema, UnionSchema};

// The release whose vocabulary (types, subtypes, classes) this crate holds.
pub const RELEASE: &str = "2026-11-18.0";

#[derive(Clone, Copy, Debug)]
pub struct TypeSpec {
    pub theme: &'static str,
    pub name: &'static str,
    pub geometry: &'static [GeomKind],
    pub subtypes: &'static [&'static str],
    pub classes: &'static [ClassSet],
    pub columns: &'static [Column],
}

// The classes of one subtype, or of any subtype when `subtype` is None; no classes means open.
#[derive(Clone, Copy, Debug)]
pub struct ClassSet {
    pub subtype: Option<&'static str>,
    pub classes: &'static [&'static str],
}

#[derive(Clone, Copy, Debug)]
pub struct Column {
    pub path: &'static str,
    pub ty: Type,
    pub per_range: bool,
}

pub fn types() -> &'static [TypeSpec] {
    &types::TYPES
}

pub fn find(theme: &str, name: &str) -> Option<&'static TypeSpec> {
    types().iter().find(|t| t.theme == theme && t.name == name)
}

pub fn of(ty: OvertureType) -> &'static TypeSpec {
    find(ty.theme(), ty.name()).expect("every OvertureType has a spec")
}
