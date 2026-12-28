mod check;
mod enums;
mod schema;
mod taxonomy;
mod types;

use kiln_core::{DataType, GeomKind};
use kiln_expr::Type;

pub use check::{check_column, rejected_literals};
pub use schema::{LogicalSchema, UnionSchema};

pub const RELEASE: &str = "2026-11-18.0";

#[derive(Clone, Copy, Debug)]
pub struct TypeSpec {
    pub theme: &'static str,
    pub name: &'static str,
    pub geometry: &'static [GeomKind],
    pub subtypes: &'static [&'static str],
    pub classes: &'static [ClassSet],
    pub key: [&'static str; 2],
    pub columns: &'static [Column],
    pub divided: Option<Divided>,
}

#[derive(Clone, Copy, Debug)]
pub struct Divided {
    pub rules: &'static str,
    pub name: &'static str,
    pub routes: &'static str,
    pub link: (&'static str, &'static str),
    pub link_rules: &'static str,
    pub link_flag: (&'static str, &'static str),
}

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
    pub values: &'static [&'static str],
}

pub fn types() -> &'static [TypeSpec] {
    &types::TYPES
}

pub fn find(theme: &str, name: &str) -> Option<&'static TypeSpec> {
    types().iter().find(|t| t.theme == theme && t.name == name)
}

pub fn of(ty: DataType) -> &'static TypeSpec {
    find(ty.theme(), ty.name()).expect("every DataType has a spec")
}

pub const LANDCOVER_CLASSES: &[&str] =
    &["trees", "shrub", "grass", "crop", "urban", "barren", "snow"];

pub const NATURAL_EARTH_CLASSES: &[&str] = &[
    "ocean",
    "sea",
    "gulf",
    "bay",
    "strait",
    "sound",
    "channel",
    "fjord",
    "inlet",
    "lagoon",
    "reef",
    "river",
    "generic",
    "continent",
    "range_mtn",
    "foothills",
    "desert",
    "plateau",
    "plain",
    "basin",
    "lowland",
    "tundra",
    "valley",
    "delta",
    "wetlands",
    "depression",
    "gorge",
    "pen_cape",
    "peninsula",
    "isthmus",
    "island",
    "island_group",
    "geoarea",
    "coast",
    "lake",
    "dragons_be_here",
    "reservoir",
    "alkaline_lake",
    "river_intermittent",
    "lake_centerline",
    "canal",
];

pub const NE_PLACE: [(&str, Type); 2] = [("ne_min_zoom", Type::Float), ("ne_pop_max", Type::Int)];

pub const ANCESTORS: [&str; 9] = [
    "country",
    "country_name",
    "country_id",
    "region_name",
    "region_id",
    "county_name",
    "county_id",
    "locality_name",
    "locality_id",
];

pub fn ancestors(spec: &TypeSpec) -> &'static [&'static str] {
    match spec.name {
        "division" => &ANCESTORS,
        "division_area" | "division_boundary" | "address" | "daylight_landcover"
        | "natural_earth" => &[],
        _ => &ANCESTORS[..1],
    }
}

pub fn ne_place(spec: &TypeSpec) -> &'static [(&'static str, Type)] {
    match spec.name {
        "division" => &NE_PLACE,
        _ => &[],
    }
}
