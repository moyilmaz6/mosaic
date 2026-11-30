mod check;
mod enums;
mod schema;
mod taxonomy;
mod types;

use kiln_core::{DataType, GeomKind};
use kiln_expr::Type;

pub use check::{check_column, rejected_literals};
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
    // The columns read as the subtype and the class: `subtype` and `class`, except where the type has none.
    pub key: [&'static str; 2],
    pub columns: &'static [Column],
    // What centre matching reads of a line row; None when the type has no one-way rules.
    pub divided: Option<Divided>,
}

// The columns that tell the two one-way sides of a divided road, read for matching only: `rules`, access
// rules of which a whole-row denial by `when.heading` alone makes a row one-way; `name`, which both sides
// share when named alike; `routes`, a list of routes whose `network` and `ref` both sides share
// otherwise; and what marks a ramp, which never pairs: `link`, a column and its value, that value as a
// whole-row rule of `link_rules`, or `link_flag`, a flags column and a flag set on the whole row.
#[derive(Clone, Copy, Debug)]
pub struct Divided {
    pub rules: &'static str,
    pub name: &'static str,
    pub routes: &'static str,
    pub link: (&'static str, &'static str),
    pub link_rules: &'static str,
    pub link_flag: (&'static str, &'static str),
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
    // The values a string column holds; empty is open.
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

// Daylight's land cover classes, in the order of its `label`, 1 to 7.
pub const LANDCOVER_CLASSES: &[&str] =
    &["trees", "shrub", "grass", "crop", "urban", "barren", "snow"];

// Natural Earth's `featurecla` in lower case, `/`, space and `-` as `_`, parentheses dropped: the marine polygons',
// the regions', the lakes', then the rivers'.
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

// The columns ingest derives on divisions from Natural Earth's populated places, after the ancestors.
pub const NE_PLACE: [(&str, Type); 2] = [("ne_min_zoom", Type::Float), ("ne_pop_max", Type::Int)];

// The columns ingest may derive from a feature's country and, on divisions, from its chosen hierarchy.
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

// The ancestors a type may list: all on divisions, none on types with a country of their own, else `country`.
pub fn ancestors(spec: &TypeSpec) -> &'static [&'static str] {
    match spec.name {
        "division" => &ANCESTORS,
        "division_area" | "division_boundary" | "address" | "daylight_landcover"
        | "natural_earth" => &[],
        _ => &ANCESTORS[..1],
    }
}

// The Natural Earth place columns a type may list: all on divisions, none elsewhere.
pub fn ne_place(spec: &TypeSpec) -> &'static [(&'static str, Type)] {
    match spec.name {
        "division" => &NE_PLACE,
        _ => &[],
    }
}
