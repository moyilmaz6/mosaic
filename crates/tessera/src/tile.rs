use bytemuck::{Pod, Zeroable};

use crate::Kind;

pub const END_FIRST: u8 = 1;
pub const END_LAST: u8 = 2;
pub const END_CUT: u8 = 4;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Layer {
    Shapes(ShapeLayer),
    Lines(LineLayer),
}

impl Layer {
    pub fn index(&self) -> u16 {
        match self {
            Layer::Shapes(l) => l.layer,
            Layer::Lines(l) => l.layer,
        }
    }

    pub fn kind(&self) -> Kind {
        match self {
            Layer::Shapes(_) => Kind::Shapes,
            Layer::Lines(_) => Kind::Lines,
        }
    }
}

// Layers ascend by manifest index.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tile {
    pub layers: Vec<Layer>,
}
