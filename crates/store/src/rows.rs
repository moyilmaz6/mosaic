use kiln_core::KeepZoom;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PartRole {
    Outer = 0,
    Inner = 1,
    Line = 2,
    Point = 3,
}

impl PartRole {
    pub(crate) fn from_code(code: u8) -> PartRole {
        match code {
            0 => PartRole::Outer,
            1 => PartRole::Inner,
            2 => PartRole::Line,
            _ => PartRole::Point,
        }
    }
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
        match self {
            Value::Bool(v) => AttrValue::Bool(v),
            Value::Int(v) => AttrValue::Int(v),
            Value::Float(v) => AttrValue::Float(v),
            Value::Str(v) => AttrValue::Str(v.to_owned()),
            Value::StrList(list) => AttrValue::StrList(list.iter().map(str::to_owned).collect()),
            Value::StrMap(map) => AttrValue::StrMap(
                map.iter()
                    .map(|(k, v)| (k.to_owned(), v.to_owned()))
                    .collect(),
            ),
        }
    }
}

pub(crate) fn str_at<'a>(heap: &'a [u8], offsets: &[u64], i: usize) -> &'a str {
    std::str::from_utf8(&heap[offsets[i] as usize..offsets[i + 1] as usize])
        .expect("store strings are UTF-8")
}

#[derive(Clone, Copy, Debug)]
pub struct StrList<'a> {
    heap: &'a [u8],
    offsets: &'a [u64],
}

impl<'a> StrList<'a> {
    pub(crate) fn new(heap: &'a [u8], offsets: &'a [u64]) -> StrList<'a> {
        StrList { heap, offsets }
    }

    pub fn len(&self) -> usize {
        self.offsets.len().saturating_sub(1)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = &'a str> + 'a {
        let (heap, offsets) = (self.heap, self.offsets);
        (0..self.len()).map(move |i| str_at(heap, offsets, i))
    }
}

// Entries in stored order.
#[derive(Clone, Copy, Debug)]
pub struct StrMap<'a> {
    heap: &'a [u8],
    offsets: &'a [u64],
}

impl<'a> StrMap<'a> {
    pub(crate) fn new(heap: &'a [u8], offsets: &'a [u64]) -> StrMap<'a> {
        StrMap { heap, offsets }
    }

    pub fn len(&self) -> usize {
        self.offsets.len().saturating_sub(1) / 2
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get(&self, key: &str) -> Option<&'a str> {
        self.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
        let (heap, offsets) = (self.heap, self.offsets);
        (0..self.len()).map(move |i| {
            (
                str_at(heap, offsets, 2 * i),
                str_at(heap, offsets, 2 * i + 1),
            )
        })
    }
}
