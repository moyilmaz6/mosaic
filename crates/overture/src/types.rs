use kiln_core::GeomKind::{self, Line, Point, Polygon};
use kiln_expr::Type::{self, Bool, Float, Int, Str, StrList, StrMap};

use crate::enums::*;
use crate::taxonomy::{BASIC_CATEGORIES, TAXONOMY_PRIMARY};
use crate::{ClassSet, Column, Divided, LANDCOVER_CLASSES, NATURAL_EARTH_CLASSES, TypeSpec};

const fn col(path: &'static str, ty: Type) -> Column {
    Column {
        path,
        ty,
        per_range: false,
        values: &[],
    }
}

const fn range(path: &'static str, ty: Type) -> Column {
    Column {
        path,
        ty,
        per_range: true,
        values: &[],
    }
}

const fn one_of(path: &'static str, values: &'static [&'static str]) -> Column {
    Column {
        path,
        ty: Str,
        per_range: false,
        values,
    }
}

const fn any(classes: &'static [&'static str]) -> ClassSet {
    ClassSet {
        subtype: None,
        classes,
    }
}

const fn of(subtype: &'static str, classes: &'static [&'static str]) -> ClassSet {
    ClassSet {
        subtype: Some(subtype),
        classes,
    }
}

const fn spec(
    theme: &'static str,
    name: &'static str,
    geometry: &'static [GeomKind],
    subtypes: &'static [&'static str],
    classes: &'static [ClassSet],
    columns: &'static [Column],
) -> TypeSpec {
    TypeSpec {
        theme,
        name,
        geometry,
        subtypes,
        classes,
        key: ["subtype", "class"],
        columns,
        divided: None,
    }
}

const BUILDING_COLUMNS: &[Column] = &[
    col("names.primary", Str),
    col("names.common", StrMap),
    col("names.rules", StrMap),
    col("height", Float),
    col("num_floors", Int),
    col("num_floors_underground", Int),
    col("min_height", Float),
    col("min_floor", Int),
    col("is_underground", Bool),
    col("level", Int),
    col("has_parts", Bool),
    col("facade_color", Str),
    col("facade_material", Str),
    col("roof_material", Str),
    col("roof_shape", Str),
    col("roof_direction", Float),
    col("roof_orientation", Str),
    col("roof_color", Str),
    col("roof_height", Float),
    col("version", Int),
    col("sources.dataset", StrList),
];

const BUILDING_PART_COLUMNS: &[Column] = &[
    col("names.primary", Str),
    col("names.common", StrMap),
    col("names.rules", StrMap),
    col("height", Float),
    col("min_height", Float),
    col("is_underground", Bool),
    col("num_floors", Int),
    col("num_floors_underground", Int),
    col("min_floor", Int),
    col("facade_color", Str),
    col("facade_material", Str),
    col("roof_material", Str),
    col("roof_shape", Str),
    col("roof_direction", Float),
    col("roof_orientation", Str),
    col("roof_color", Str),
    col("roof_height", Float),
    col("level", Int),
    col("building_id", Str),
    col("version", Int),
];

const WATER_COLUMNS: &[Column] = &[
    col("names.primary", Str),
    col("names.common", StrMap),
    col("names.rules", StrMap),
    col("level", Int),
    col("is_salt", Bool),
    col("is_intermittent", Bool),
    col("wikidata", Str),
    col("source_tags", StrMap),
    col("version", Int),
];

const LAND_COLUMNS: &[Column] = &[
    col("names.primary", Str),
    col("names.common", StrMap),
    col("names.rules", StrMap),
    col("elevation", Int),
    col("surface", Str),
    col("level", Int),
    col("wikidata", Str),
    col("source_tags", StrMap),
    col("version", Int),
];

const INFRASTRUCTURE_COLUMNS: &[Column] = &[
    col("names.primary", Str),
    col("names.common", StrMap),
    col("names.rules", StrMap),
    col("level", Int),
    col("height", Float),
    col("surface", Str),
    col("wikidata", Str),
    col("source_tags", StrMap),
    col("version", Int),
];

const CARTOGRAPHY_COLUMNS: &[Column] = &[
    col("cartography.prominence", Int),
    col("cartography.min_zoom", Int),
    col("cartography.max_zoom", Int),
    col("cartography.sort_key", Int),
    col("version", Int),
];

const BATHYMETRY_COLUMNS: &[Column] = &[
    col("depth", Int),
    col("cartography.prominence", Int),
    col("cartography.min_zoom", Int),
    col("cartography.max_zoom", Int),
    col("cartography.sort_key", Int),
    col("version", Int),
];

const SEGMENT_COLUMNS: &[Column] = &[
    col("names.primary", Str),
    col("names.common", StrMap),
    col("routes.network", StrList),
    col("routes.ref", StrList),
    col("version", Int),
    range("subclass", Str),
    range("subclass_rules", Str),
    range("road_flags", StrList),
    range("rail_flags", StrList),
    range("road_surface", Str),
    range("level_rules", Int),
    range("names.rules", Str),
];

const DIVISION_COLUMNS: &[Column] = &[
    col("names.primary", Str),
    col("names.common", StrMap),
    col("names.rules", StrMap),
    col("country", Str),
    col("region", Str),
    col("admin_level", Int),
    col("population", Int),
    col("parent_division_id", Str),
    col("wikidata", Str),
    col("local_type", StrMap),
    col("perspectives.mode", Str),
    col("perspectives.countries", StrList),
    col("hierarchies.division_id", StrList),
    col("norms.driving_side", Str),
    col("capital_division_ids", StrList),
    col("capital_of_divisions.division_id", StrList),
    col("capital_of_divisions.subtype", StrList),
    col("cartography.prominence", Int),
    col("cartography.min_zoom", Int),
    col("cartography.max_zoom", Int),
    col("cartography.sort_key", Int),
    col("version", Int),
];

const DIVISION_AREA_COLUMNS: &[Column] = &[
    col("names.primary", Str),
    col("names.common", StrMap),
    col("names.rules", StrMap),
    col("country", Str),
    col("region", Str),
    col("admin_level", Int),
    col("is_land", Bool),
    col("is_territorial", Bool),
    col("division_id", Str),
    col("version", Int),
];

const DIVISION_BOUNDARY_COLUMNS: &[Column] = &[
    col("country", Str),
    col("region", Str),
    col("admin_level", Int),
    col("is_land", Bool),
    col("is_territorial", Bool),
    col("is_disputed", Bool),
    col("division_ids", StrList),
    col("perspectives.mode", Str),
    col("perspectives.countries", StrList),
    col("version", Int),
];

const PLACE_COLUMNS: &[Column] = &[
    col("names.primary", Str),
    col("names.common", StrMap),
    col("names.rules", StrMap),
    one_of("basic_category", BASIC_CATEGORIES),
    one_of("taxonomy.primary", TAXONOMY_PRIMARY),
    col("taxonomy.hierarchy", StrList),
    col("taxonomy.alternates", StrList),
    col("confidence", Float),
    col("operating_status", Str),
    col("brand.names.primary", Str),
    col("brand.names.common", StrMap),
    col("brand.names.rules", StrMap),
    col("brand.wikidata", Str),
    col("websites", StrList),
    col("socials", StrList),
    col("emails", StrList),
    col("phones", StrList),
    col("addresses.freeform", StrList),
    col("addresses.locality", StrList),
    col("addresses.postcode", StrList),
    col("addresses.region", StrList),
    col("addresses.country", StrList),
    col("version", Int),
];

const ADDRESS_COLUMNS: &[Column] = &[
    col("number", Str),
    col("street", Str),
    col("unit", Str),
    col("postcode", Str),
    col("postal_city", Str),
    col("address_levels.value", StrList),
    col("country", Str),
    col("version", Int),
];

const NATURAL_EARTH_COLUMNS: &[Column] = &[
    col("names.primary", Str),
    col("names.common", StrMap),
    col("scalerank", Int),
    col("min_label", Float),
    col("min_zoom", Float),
];

const VERSION_ONLY: &[Column] = &[col("version", Int)];

const ALL_GEOMETRIES: &[GeomKind] = &[Point, Line, Polygon];

pub(crate) static TYPES: [TypeSpec; 17] = [
    spec("addresses", "address", &[Point], &[], &[], ADDRESS_COLUMNS),
    spec(
        "base",
        "bathymetry",
        &[Polygon],
        &[],
        &[],
        BATHYMETRY_COLUMNS,
    ),
    spec(
        "buildings",
        "building",
        &[Polygon],
        BUILDING_SUBTYPES,
        &[any(BUILDING_CLASSES)],
        BUILDING_COLUMNS,
    ),
    spec(
        "buildings",
        "building_part",
        &[Polygon],
        &[],
        &[],
        BUILDING_PART_COLUMNS,
    ),
    spec(
        "divisions",
        "division",
        &[Point],
        DIVISION_SUBTYPES,
        &[of("locality", LOCALITY_CLASSES)],
        DIVISION_COLUMNS,
    ),
    spec(
        "divisions",
        "division_area",
        &[Polygon],
        DIVISION_SUBTYPES,
        &[any(AREA_CLASSES)],
        DIVISION_AREA_COLUMNS,
    ),
    spec(
        "divisions",
        "division_boundary",
        &[Line],
        DIVISION_SUBTYPES,
        &[any(AREA_CLASSES)],
        DIVISION_BOUNDARY_COLUMNS,
    ),
    spec(
        "base",
        "infrastructure",
        ALL_GEOMETRIES,
        INFRA_SUBTYPES,
        &[any(INFRA_CLASSES)],
        INFRASTRUCTURE_COLUMNS,
    ),
    spec(
        "base",
        "land",
        ALL_GEOMETRIES,
        LAND_SUBTYPES,
        &[any(LAND_CLASSES)],
        LAND_COLUMNS,
    ),
    spec(
        "base",
        "land_cover",
        &[Polygon],
        LAND_COVER_SUBTYPES,
        &[],
        CARTOGRAPHY_COLUMNS,
    ),
    spec(
        "base",
        "land_use",
        ALL_GEOMETRIES,
        LAND_USE_SUBTYPES,
        &[any(LAND_USE_CLASSES)],
        LAND_COLUMNS,
    ),
    TypeSpec {
        key: ["basic_category", "taxonomy.primary"],
        ..spec("places", "place", &[Point], &[], &[], PLACE_COLUMNS)
    },
    spec(
        "transportation",
        "connector",
        &[Point],
        &[],
        &[],
        VERSION_ONLY,
    ),
    TypeSpec {
        divided: Some(Divided {
            rules: "access_restrictions",
            name: "names.primary",
            routes: "routes",
            link: ("subclass", "link"),
            link_rules: "subclass_rules",
            link_flag: ("road_flags", "is_link"),
        }),
        ..spec(
            "transportation",
            "segment",
            &[Line],
            SEGMENT_SUBTYPES,
            &[of("road", ROAD_CLASSES), of("rail", RAIL_CLASSES)],
            SEGMENT_COLUMNS,
        )
    },
    spec(
        "base",
        "water",
        ALL_GEOMETRIES,
        WATER_SUBTYPES,
        &[any(WATER_CLASSES)],
        WATER_COLUMNS,
    ),
    // Land cover: Daylight Map Distribution landcover, ODbL (https://daylightmap.org/attribution.html); derived from ESA WorldCover 2020, CC BY 4.0: © ESA WorldCover project 2020 / Contains modified Copernicus Sentinel data (2020) processed by ESA WorldCover consortium
    spec(
        "daylight",
        "daylight_landcover",
        &[Polygon],
        &[],
        &[any(LANDCOVER_CLASSES)],
        &[],
    ),
    // Natural Earth 5.1.2, public domain (https://www.naturalearthdata.com/about/terms-of-use/)
    spec(
        "natural_earth",
        "natural_earth",
        &[Line, Polygon],
        &[],
        &[any(NATURAL_EARTH_CLASSES)],
        NATURAL_EARTH_COLUMNS,
    ),
];
