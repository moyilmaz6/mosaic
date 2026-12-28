use std::ops::Range;

use kiln_core::GridXY;

#[derive(Clone, Debug, Default)]
pub struct Chains {
    pub xy: Vec<GridXY>,
    pub chains: Vec<Chain>,
}

impl Chains {
    pub fn clear(&mut self) {
        self.xy.clear();
        self.chains.clear();
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chain {
    pub xy: Range<u32>,
    pub closed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rings {
    pub xy: Vec<GridXY>,
    pub rings: Vec<Range<u32>>,
    pub polygons: Vec<Range<u32>>,
    pub features: Vec<Range<u32>>,
}

impl Rings {
    pub fn clear(&mut self) {
        self.xy.clear();
        self.rings.clear();
        self.polygons.clear();
        self.features.clear();
    }
}

#[derive(Clone, Debug, Default)]
pub struct RingGroups {
    pub rings: Rings,
    pub groups: Vec<Range<u32>>,
}

impl RingGroups {
    pub fn clear(&mut self) {
        self.rings.clear();
        self.groups.clear();
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lines {
    pub xy: Vec<GridXY>,
    pub along: Vec<u32>,
    pub lines: Vec<Range<u32>>,
    pub cuts: Vec<[bool; 2]>,
}

impl Lines {
    pub fn clear(&mut self) {
        self.xy.clear();
        self.along.clear();
        self.lines.clear();
        self.cuts.clear();
    }
}
