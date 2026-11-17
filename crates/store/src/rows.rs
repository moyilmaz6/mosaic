#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::KeepZoom;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PartRole {
    Outer = 0,
    Inner = 1,
    Line = 2,
    Point = 3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartRow {
    // Presence of the whole part: from `size` and size_floor_px for rings and lines, from thinning for points.
    pub keep: KeepZoom,
    pub role: PartRole,
    // Part index of this part's outer ring (its own index for an outer ring, a line or a point).
    pub polygon: u32,
    // Planar size on the world grid before simplification: ring area (units^2), line length (units), 0 for a point.
    pub size: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RangeRow {
    // Stroke-vertex index where the range starts.
    pub start: u32,
    pub tuple: u32,
}

// Flags are a StrList of flag names; in a range tuple rules_int is Int and rules_string is Str.
#[derive(Clone, Debug, PartialEq)]
pub enum AttrValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    StrList(Vec<String>),
    StrMap(Vec<(String, String)>),
}

// A borrowed attribute value read from the store.
#[derive(Clone, Copy, Debug)]
pub enum Value<'a> {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(&'a str),
    StrList(StrList<'a>),
    StrMap(StrMap<'a>),
}

impl Value<'_> {
    pub fn to_attr(self) -> AttrValue {
        todo!()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct StrList<'a> {
    heap: &'a [u8],
    offsets: &'a [u64],
}

impl<'a> StrList<'a> {
    pub fn len(&self) -> usize {
        todo!()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = &'a str> + 'a {
        std::iter::from_fn(|| todo!())
    }
}

// Entries in stored order.
#[derive(Clone, Copy, Debug)]
pub struct StrMap<'a> {
    heap: &'a [u8],
    offsets: &'a [u64],
}

impl<'a> StrMap<'a> {
    pub fn len(&self) -> usize {
        todo!()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get(&self, key: &str) -> Option<&'a str> {
        todo!()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
        std::iter::from_fn(|| todo!())
    }
}
