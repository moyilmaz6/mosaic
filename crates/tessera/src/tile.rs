use bytemuck::{Pod, Zeroable};

use crate::Kind;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Layer {
    Shapes(ShapeLayer),
    Lines(LineLayer),
    Labels(LabelLayer),
}

impl Layer {
    pub fn index(&self) -> u16 {
        match self {
            Layer::Shapes(l) => l.layer,
            Layer::Lines(l) => l.layer,
            Layer::Labels(l) => l.layer,
        }
    }

    pub fn kind(&self) -> Kind {
        match self {
            Layer::Shapes(_) => Kind::Shapes,
            Layer::Lines(_) => Kind::Lines,
            Layer::Labels(_) => Kind::Labels,
        }
    }
}

// Layers ascend by manifest index.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tile {
    pub layers: Vec<Layer>,
}
