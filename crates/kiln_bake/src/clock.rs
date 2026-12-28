use std::time::Instant;

use kiln_core::{Counter, Node};

use crate::attrs::mix64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Find,
    Polygons,
    Union,
    Merge,
    Lines,
    Points,
    Attributes,
    Order,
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

pub(crate) const FULL_ZOOM: u8 = 10;
pub(crate) const MAX_SHIFT: u32 = 6;

pub(crate) fn sample_shift(z: u8) -> u32 {
    u32::from(z.saturating_sub(FULL_ZOOM)).min(MAX_SHIFT)
}

pub(crate) fn sampled(tile: Node, shift: u32) -> bool {
    mix64(tile.tile_id()) & ((1 << shift) - 1) == 0
}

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

    #[inline]
    pub fn end(&mut self) -> [u64; PHASES] {
        if self.on {
            self.ns[self.phase as usize] += self.at.elapsed().as_nanos() as u64;
            self.on = false;
        }
        std::mem::take(&mut self.ns)
    }
}
