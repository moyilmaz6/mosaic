// The tile format is private to this crate: callers hand over columns and get one layer frame.

mod encode;

pub use encode::encode_layer;
use kiln_core::GeomKind;

// One unit's features in final order: rings unclosed and wound, vertices in tile extent units.
// Offsets are n + 1 long. Point: one xy per feature, no offsets. Line: geom_offsets feature -> lines,
// ring_offsets line -> xy. Polygon: geom_offsets feature -> polygons, part_offsets polygon -> rings,
// ring_offsets ring -> xy. Unused offsets are empty; single or multi geometry is the encoder's choice.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerColumns {
    pub name: String,
    pub extent: u32,
    pub kind: GeomKind,
    pub geom_offsets: Vec<u32>,
    pub part_offsets: Vec<u32>,
    pub ring_offsets: Vec<u32>,
    pub xy: Vec<[i32; 2]>,
    pub attrs: Vec<AttrColumn>,
}

impl LayerColumns {
    // Keeps `kind`.
    pub fn clear(&mut self) {
        self.name.clear();
        self.extent = 0;
        self.geom_offsets.clear();
        self.part_offsets.clear();
        self.ring_offsets.clear();
        self.xy.clear();
        self.attrs.clear();
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AttrColumn {
    pub name: String,
    pub values: AttrValues,
}

// One value per feature; None = null.
#[derive(Clone, Debug, PartialEq)]
pub enum AttrValues {
    Bool(Vec<Option<bool>>),
    I64(Vec<Option<i64>>),
    F64(Vec<Option<f64>>),
    Str(Vec<Option<String>>),
}
