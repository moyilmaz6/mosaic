use std::ops::Range;

use kiln_core::{GridRect, GridXY, KeepZoom, Node, WorldXY};

// One part on the world grid: a ring (unclosed, oriented), a line, or a single point.
// `index`: the part-vertex index of each xy (never-kept vertices already dropped); index-parallel.
#[derive(Clone, Copy, Debug)]
pub struct PartGeom<'a> {
    pub xy: &'a [WorldXY],
    pub index: &'a [u32],
    pub closed: bool,
}

// One polygon on the world grid: rings[0] is the outer ring, the rest its holes; ranges index `xy`.
#[derive(Clone, Copy, Debug)]
pub struct PolygonGeom<'a> {
    pub xy: &'a [WorldXY],
    pub rings: &'a [Range<u32>],
}

// Output of `cut`; each piece is [left staircase][inside][right staircase], all in part direction.
#[derive(Clone, Debug, Default)]
pub struct PieceSink {
    pub pieces: Vec<CutPiece>,
    pub xy: Vec<WorldXY>,
    pub keep: Vec<KeepZoom>,
    // The part-vertex index of each vertex (index-parallel with xy).
    pub index: Vec<u32>,
}

impl PieceSink {
    pub fn clear(&mut self) {
        self.pieces.clear();
        self.xy.clear();
        self.keep.clear();
        self.index.clear();
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutPiece {
    // The cell at the cut's grid level.
    pub node: Node,
    // Part-vertex index of the first vertex after the left staircase: the first inside vertex,
    // or, with no inside vertex, the first right-staircase vertex.
    pub offset: u32,
    pub left: u16,
    pub right: u16,
    // Indexes PieceSink.xy / PieceSink.keep.
    pub xy: Range<u32>,
}

// One polygon feature's geometry in a unit's read region, in the unit frame, keep filter applied.
#[derive(Clone, Debug, Default)]
pub struct PiecesInRegion {
    pub xy: Vec<GridXY>,
    // Every chain of the feature in the cells read, also those that never reach the square:
    // with nothing crossing the square, they decide its side (PLAN 4.3 D).
    pub chains: Vec<Chain>,
    // Interior nodes of the feature that touch the region, as frame rectangles.
    pub interiors: Vec<GridRect>,
}

impl PiecesInRegion {
    pub fn clear(&mut self) {
        self.xy.clear();
        self.chains.clear();
        self.interiors.clear();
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
