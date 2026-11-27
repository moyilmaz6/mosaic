use std::time::Instant;

use kiln_core::{Counter, Node};

use crate::attrs::mix64;

// What a unit's thread wall time is spent on; the phases of one unit never overlap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    // Window cells, block and piece box tests, interior records: finding what a unit reads.
    Find,
    // Polygon features: class rules, the common-path ring, clip, snap, validity.
    Polygons,
    // Every union, in repair and in merge.
    Union,
    // Merge groups, boxes and pass-through, without the union; line joins.
    Merge,
    // Line features: class rules, strokes, chains, spans, clip, snap.
    Lines,
    // Point features: class rules, the point tests, the label grid.
    Points,
    // Attribute columns and feature ids.
    Attributes,
    Order,
    // Shape features: cut into cells and triangulated.
    Shapes,
}

pub(crate) const PHASES: usize = Phase::ALL.len();

impl Phase {
    pub const ALL: [Phase; 9] = [
        Phase::Find,
        Phase::Polygons,
        Phase::Union,
        Phase::Merge,
        Phase::Lines,
        Phase::Points,
        Phase::Attributes,
        Phase::Order,
        Phase::Shapes,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Phase::Find => "find",
            Phase::Polygons => "polygons",
            Phase::Union => "union",
            Phase::Merge => "merge",
            Phase::Lines => "lines",
            Phase::Points => "points",
            Phase::Attributes => "attributes",
            Phase::Order => "order",
            Phase::Shapes => "shapes",
        }
    }

    pub const fn counter(self) -> Counter {
        match self {
            Phase::Find => Counter::NsFind,
            Phase::Polygons => Counter::NsPolygons,
            Phase::Union => Counter::NsUnion,
            Phase::Merge => Counter::NsMerge,
            Phase::Lines => Counter::NsLines,
            Phase::Points => Counter::NsPoints,
            Phase::Attributes => Counter::NsAttributes,
            Phase::Order => Counter::NsOrder,
            Phase::Shapes => Counter::NsShapes,
        }
    }
}

// Timed units and their phase times, scaled to stand for every unit.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Timed {
    pub units: u64,
    pub ns: [u64; PHASES],
}

impl std::ops::AddAssign<&Timed> for Timed {
    fn add_assign(&mut self, t: &Timed) {
        self.units += t.units;
        self.ns.iter_mut().zip(t.ns).for_each(|(a, b)| *a += b);
    }
}

// Every unit of a zoom up to this one is timed.
pub(crate) const FULL_ZOOM: u8 = 10;
// Above FULL_ZOOM one tile in 2^(z - FULL_ZOOM) is timed, at most one in 2^MAX_SHIFT.
pub(crate) const MAX_SHIFT: u32 = 6;

// Timed tiles of zoom z stand for 2^sample_shift(z) tiles each.
pub(crate) fn sample_shift(z: u8) -> u32 {
    u32::from(z.saturating_sub(FULL_ZOOM)).min(MAX_SHIFT)
}

// Whether the units of `tile` are timed: a hash of its id, so the choice is the same in every bake.
pub(crate) fn sampled(tile: Node, shift: u32) -> bool {
    mix64(tile.tile_id()) & ((1 << shift) - 1) == 0
}

// Splits one unit's thread wall time into phases; a unit that is not timed reads no clock.
pub(crate) struct Clock {
    on: bool,
    phase: Phase,
    at: Instant,
    ns: [u64; PHASES],
}

impl Default for Clock {
    fn default() -> Clock {
        Clock {
            on: false,
            phase: Phase::Find,
            at: Instant::now(),
            ns: [0; PHASES],
        }
    }
}

impl Clock {
    // Starts a unit in `Phase::Find`.
    #[inline]
    pub fn begin(&mut self, on: bool) {
        self.on = on;
        self.phase = Phase::Find;
        if on {
            self.at = Instant::now();
        }
    }

    #[inline]
    pub fn to(&mut self, phase: Phase) {
        if self.on && phase != self.phase {
            let now = Instant::now();
            self.ns[self.phase as usize] += now.duration_since(self.at).as_nanos() as u64;
            self.at = now;
        }
        self.phase = phase;
    }

    // Ends the unit: its phase times, then zero.
    #[inline]
    pub fn end(&mut self) -> [u64; PHASES] {
        if self.on {
            self.ns[self.phase as usize] += self.at.elapsed().as_nanos() as u64;
            self.on = false;
        }
        std::mem::take(&mut self.ns)
    }
}
