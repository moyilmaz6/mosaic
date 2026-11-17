#![allow(dead_code)] // skeleton: remove once the unit uses it

use kiln_core::{GeomKind, GersId, GridXY};
use kiln_geom::{Lines, Rings};
use kiln_store::TupleView;

// One output attribute value; becomes a kiln_mlt column at encode.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum OutValue {
    Bool(bool),
    I64(i64),
    F64(f64),
    Str(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OutFeature {
    pub id: GersId,
    pub tiebreak: u64,
    // Index of the matched [[layer.class]] rule, for "$class_order".
    pub class_order: u16,
    // Index-parallel with the rule's output attributes.
    pub attrs: Vec<Option<OutValue>>,
    // Index into UnitFeatures.rings.features, .lines.features or .points, by kind.
    pub geom: u32,
}

// One unit's features between select and encode; geometry by the layer's kind.
#[derive(Clone, Debug)]
pub(crate) struct UnitFeatures {
    pub kind: GeomKind,
    pub features: Vec<OutFeature>,
    pub rings: Rings,
    pub lines: Lines,
    pub points: Vec<GridXY>,
}

impl UnitFeatures {
    pub fn new(kind: GeomKind) -> UnitFeatures {
        UnitFeatures {
            kind,
            features: Vec::new(),
            rings: Rings::default(),
            lines: Lines::default(),
            points: Vec::new(),
        }
    }

    pub fn clear(&mut self, kind: GeomKind) {
        self.kind = kind;
        self.features.clear();
        self.rings.clear();
        self.lines.clear();
        self.points.clear();
    }
}

// A profile function over one range tuple, e.g. fn:structure.
pub(crate) type TupleFn = fn(&TupleView<'_>) -> Option<OutValue>;
