use bytemuck::{Pod, Zeroable};

use crate::{Kind, relief_side};

pub const END_FIRST: u8 = 1;
pub const END_LAST: u8 = 2;
pub const END_CUT: u8 = 4;
pub const NO_LANGUAGE: u8 = 255;
pub const MAX_CANDIDATES: usize = 65535;

// One shape layer, as the three arrays the GPU takes as they are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShapeLayer {
    // Index into the manifest's layer list.
    pub layer: u16,
    pub corners: Vec<[u16; 2]>,
    pub classes: Vec<u32>,
    pub indices: Vec<u32>,
}

// One point of a line layer, laid out as the GPU's vertex buffer reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct LinePoint {
    pub at: [u16; 2],
    pub along: u32,
    pub class: u8,
    pub end: u8,
    pub level: i16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineLayer {
    // Index into the manifest's layer list.
    pub layer: u16,
    pub points: Vec<LinePoint>,
}

// One offered label: a point, or a path of `path` points that follow the previous candidate's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Candidate {
    pub id: u64,
    pub rank: u32,
    pub at: [i16; 2],
    pub path: u16,
    pub class: u8,
    // The language of the local name, or `NO_LANGUAGE`.
    pub local: u8,
}

// One column of texts: `at` holds ascending candidate indices, `ends` the cumulative end of each text in `bytes`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Texts {
    pub at: Vec<u16>,
    pub ends: Vec<u32>,
    pub bytes: Vec<u8>,
}

impl Texts {
    // The text of the `i`th entry, if the columns are consistent.
    pub fn get(&self, i: usize) -> Option<&[u8]> {
        let end = *self.ends.get(i)? as usize;
        let start = match i {
            0 => 0,
            _ => *self.ends.get(i - 1)? as usize,
        };
        self.bytes.get(start..end)
    }
}

// `texts` is the local names, then one column per manifest language in order, then the codes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LabelLayer {
    // Index into the manifest's layer list.
    pub layer: u16,
    pub candidates: Vec<Candidate>,
    pub path: Vec<[i16; 2]>,
    pub texts: Vec<Texts>,
}

// A volume corner as the GPU reads it: heights in `HEIGHT_STEP_M`, `wall` 1 when the edge to the next corner is real.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct VolumeCorner {
    pub at: [u16; 2],
    pub base: u16,
    pub top: u16,
    pub class: u16,
    pub wall: u16,
}

impl VolumeCorner {
    // The key a roof edge on a seam is matched by: class, base, top from the high bits down.
    pub fn seam_key(&self) -> u64 {
        u64::from(self.class) << 32 | u64::from(self.base) << 16 | u64::from(self.top)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VolumeLayer {
    // Index into the manifest's layer list.
    pub layer: u16,
    pub corners: Vec<VolumeCorner>,
    pub indices: Vec<u32>,
}

// A placed model as the GPU reads it: `turn` clockwise from north in 1/65,536 of a turn, `size` in 1/64 steps.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct ModelRow {
    pub at: [u16; 2],
    pub turn: u16,
    pub model: u8,
    pub size: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelLayer {
    // Index into the manifest's layer list.
    pub layer: u16,
    pub rows: Vec<ModelRow>,
}

// The heights in whole metres of the `(cells + 3)²` posts, row by row from the north-west apron post.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReliefLayer {
    // Index into the manifest's layer list.
    pub layer: u16,
    pub heights: Vec<i16>,
}

// The three lines of posts along each side, in `Side` order north, east, south, west; each line runs west to east or north to south.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReliefEdges {
    pub layer: u16,
    pub lines: [Vec<i16>; 4],
}

impl ReliefLayer {
    // Empty lines when the heights are not a `cells` grid.
    pub fn edges(&self, cells: u16) -> ReliefEdges {
        let side = relief_side(cells);
        let mut edges = ReliefEdges {
            layer: self.layer,
            lines: Default::default(),
        };
        if self.heights.len() != side * side {
            return edges;
        }
        let h = &self.heights;
        let rows = |from: usize| h[from * side..(from + 3) * side].to_vec();
        let columns = |from: usize| {
            (from..from + 3)
                .flat_map(|c| h.iter().skip(c).step_by(side).copied())
                .collect()
        };
        edges.lines = [rows(0), columns(side - 3), rows(side - 3), columns(0)];
        edges
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Layer {
    Shapes(ShapeLayer),
    Lines(LineLayer),
    Labels(LabelLayer),
    Volumes(VolumeLayer),
    Models(ModelLayer),
    Relief(ReliefLayer),
}

impl Layer {
    pub fn index(&self) -> u16 {
        match self {
            Layer::Shapes(l) => l.layer,
            Layer::Lines(l) => l.layer,
            Layer::Labels(l) => l.layer,
            Layer::Volumes(l) => l.layer,
            Layer::Models(l) => l.layer,
            Layer::Relief(l) => l.layer,
        }
    }

    pub fn kind(&self) -> Kind {
        match self {
            Layer::Shapes(_) => Kind::Shapes,
            Layer::Lines(_) => Kind::Lines,
            Layer::Labels(_) => Kind::Labels,
            Layer::Volumes(_) => Kind::Volumes,
            Layer::Models(_) => Kind::Models,
            Layer::Relief(_) => Kind::Relief,
        }
    }
}

// Layers ascend by manifest index.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tile {
    pub layers: Vec<Layer>,
}
