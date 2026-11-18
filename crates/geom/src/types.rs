use std::ops::Range;

use kiln_core::{GridRect, GridXY};

// One polygon feature's geometry in a unit's read region, in the unit frame (PLAN 4.3 D).
#[derive(Clone, Debug, Default)]
pub struct PiecesInRegion {
    pub xy: Vec<GridXY>,
    // The kept geometry: every chain of the present parts in the cells read, keep filter applied.
    pub chains: Vec<Chain>,
    // The same parts at every vertex the read level stores: with nothing kept crossing the square,
    // they decide its side.
    pub stored: Vec<Chain>,
    // Where `stored` is complete: the read cells' rectangle, shrunk at a low read level.
    pub complete: GridRect,
    // An interior record, or a piece of a hole too small to show, in a cell sharing area with the tile.
    pub held: bool,
}

impl PiecesInRegion {
    pub fn clear(&mut self) {
        self.xy.clear();
        self.chains.clear();
        self.stored.clear();
        self.held = false;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chain {
    // Indexes PiecesInRegion.xy, in ring direction.
    pub xy: Range<u32>,
    // True: a whole ring (unclosed); false: a stretch that enters and leaves the region.
    pub closed: bool,
}

// features -> polygons (first ring outer) -> unclosed rings -> xy; frame grid until `snap`, tile units after.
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

// Union input: each group is a range of `rings.features`; `union` writes one feature per group.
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

// Line features: features -> lines -> xy, same coordinate rule as `Rings`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lines {
    pub xy: Vec<GridXY>,
    pub lines: Vec<Range<u32>>,
    pub features: Vec<Range<u32>>,
}

impl Lines {
    pub fn clear(&mut self) {
        self.xy.clear();
        self.lines.clear();
        self.features.clear();
    }
}
