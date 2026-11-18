use arrow_array::cast::AsArray;
use arrow_array::types::{
    Float32Type, Float64Type, Int8Type, Int16Type, Int32Type, Int64Type, UInt8Type, UInt16Type,
    UInt32Type, UInt64Type,
};
use arrow_array::{Array, ArrayRef, ListArray, RecordBatch, StringViewArray, StructArray};
use arrow_buffer::{ArrowNativeType, NullBuffer};
use arrow_schema::DataType;
use kiln_settings::AttrKind;

use crate::chunk::{AttrColumn, AttrValues};

#[derive(Clone, Debug)]
pub(crate) struct AttrPath {
    pub root: String,
    pub tail: Vec<String>,
    pub kind: AttrKind,
}

impl AttrPath {
    pub fn new(path: &str, kind: AttrKind) -> AttrPath {
        let mut names = path.split('.').map(str::to_owned);
        AttrPath {
            root: names.next().unwrap_or_default(),
            tail: names.collect(),
            kind,
        }
    }
}

// Appends the values of `rows` (rows[0] is chunk feature `first`); a missing path or a leaf of another type gives nulls.
pub(crate) fn gather(
    batch: &RecordBatch,
    path: &AttrPath,
    rows: &[u32],
    first: usize,
    col: &mut AttrColumn,
) {
    col.valid.resize((first + rows.len()).div_ceil(64), 0);
    let Some(root) = batch.column_by_name(&path.root) else {
        return;
    };
    let mut out = Out {
        valid: &mut col.valid,
        len: &mut col.len,
        rows,
        first,
    };
    if path.kind == AttrKind::StringList {
        if let AttrValues::List {
            counts,
            lens,
            bytes,
        } = &mut col.values
        {
            let steps = steps(root, &path.tail);
            out.each(None, |r, _| {
                let n = lens.len();
                let any = collect(&steps, r, lens, bytes);
                if any {
                    counts.push((lens.len() - n) as u32);
                }
                any
            });
        }
        return;
    }
    let Some((leaf, valid)) = descend(root, &path.tail) else {
        return;
    };
    let valid = valid.as_ref();
    macro_rules! ints {
        ($get:ident) => {
            match leaf.data_type() {
                DataType::Int8 => $get!(leaf.as_primitive::<Int8Type>()),
                DataType::Int16 => $get!(leaf.as_primitive::<Int16Type>()),
                DataType::Int32 => $get!(leaf.as_primitive::<Int32Type>()),
                DataType::Int64 => $get!(leaf.as_primitive::<Int64Type>()),
                DataType::UInt8 => $get!(leaf.as_primitive::<UInt8Type>()),
                DataType::UInt16 => $get!(leaf.as_primitive::<UInt16Type>()),
                DataType::UInt32 => $get!(leaf.as_primitive::<UInt32Type>()),
                DataType::UInt64 => $get!(leaf.as_primitive::<UInt64Type>()),
                _ => {}
            }
        };
    }
    match (path.kind, &mut col.values) {
        (AttrKind::Bool, AttrValues::Bool(bits)) => {
            if let Some(a) = leaf.as_boolean_opt() {
                out.each(valid, |r, k| {
                    if k % 64 == 0 {
                        bits.push(0);
                    }
                    bits[k >> 6] |= u64::from(a.value(r)) << (k & 63);
                    true
                });
            }
        }
        (AttrKind::Int, AttrValues::Int(values)) => {
            macro_rules! get {
                ($a:expr) => {{
                    let a = $a;
                    out.each(valid, |r, _| {
                        a.value(r).to_i64().map(|v| values.push(v)).is_some()
                    })
                }};
            }
            ints!(get);
        }
        (AttrKind::Float, AttrValues::Float(values)) => {
            macro_rules! get {
                ($a:expr) => {{
                    let a = $a;
                    out.each(valid, |r, _| {
                        a.value(r).to_i64().map(|v| values.push(v as f64)).is_some()
                    })
                }};
            }
            match leaf.data_type() {
                DataType::Float64 => {
                    let a = leaf.as_primitive::<Float64Type>();
                    out.each(valid, |r, _| {
                        values.push(a.value(r));
                        true
                    });
                }
                DataType::Float32 => {
                    let a = leaf.as_primitive::<Float32Type>();
                    out.each(valid, |r, _| {
                        values.push(f64::from(a.value(r)));
                        true
                    });
                }
                _ => ints!(get),
            }
        }
        (AttrKind::String, AttrValues::Str { lens, bytes }) => {
            if let Some(a) = leaf.as_string_view_opt() {
                out.each(valid, |r, _| {
                    push_str(a.value(r).as_bytes(), lens, bytes);
                    true
                });
            } else if let Some(d) = leaf.as_dictionary_opt::<Int32Type>()
                && let Some(v) = d.values().as_string_opt::<i32>()
            {
                let keys = d.keys();
                out.each(valid, |r, _| {
                    let k = keys.value(r) as usize;
                    v.is_valid(k) && {
                        push_str(v.value(k).as_bytes(), lens, bytes);
                        true
                    }
                });
            }
        }
        (
            AttrKind::StringMap,
            AttrValues::List {
                counts,
                lens,
                bytes,
            },
        ) => {
            let Some(m) = leaf.as_map_opt() else {
                return;
            };
            let (Some(keys), Some(values)) = (
                m.keys().as_string_view_opt(),
                m.values().as_string_view_opt(),
            ) else {
                return;
            };
            let offsets = m.value_offsets();
            out.each(valid, |r, _| {
                let mut pairs = 0;
                for i in offsets[r] as usize..offsets[r + 1] as usize {
                    if keys.is_valid(i) && values.is_valid(i) {
                        push_str(keys.value(i).as_bytes(), lens, bytes);
                        push_str(values.value(i).as_bytes(), lens, bytes);
                        pairs += 1;
                    }
                }
                counts.push(pairs);
                true
            });
        }
        _ => {}
    }
}

struct Out<'a> {
    valid: &'a mut Vec<u64>,
    len: &'a mut u32,
    rows: &'a [u32],
    first: usize,
}

impl Out<'_> {
    // `push(row, k)` appends the row's value as value k, false when it has none.
    #[inline]
    fn each(&mut self, valid: Option<&NullBuffer>, mut push: impl FnMut(usize, usize) -> bool) {
        for (i, &r) in (self.first..).zip(self.rows) {
            let r = r as usize;
            if valid.is_none_or(|v| v.is_valid(r)) && push(r, *self.len as usize) {
                self.valid[i >> 6] |= 1 << (i & 63);
                *self.len += 1;
            }
        }
    }
}

fn push_str(s: &[u8], lens: &mut Vec<u32>, bytes: &mut Vec<u8>) {
    lens.push(s.len() as u32);
    bytes.extend_from_slice(s);
}

pub(crate) fn descend<'a>(
    root: &'a ArrayRef,
    tail: &[String],
) -> Option<(&'a ArrayRef, Option<NullBuffer>)> {
    let mut array = root;
    let mut valid = root.nulls().cloned();
    for name in tail {
        array = array.as_struct_opt()?.column_by_name(name)?;
        valid = NullBuffer::union(valid.as_ref(), array.nulls());
    }
    Some((array, valid))
}

enum Step<'a> {
    Struct(&'a StructArray),
    List(&'a ListArray),
    Strings(&'a ListArray, Option<&'a StringViewArray>),
    Leaf(Option<&'a StringViewArray>),
    Missing,
}

fn steps<'a>(root: &'a ArrayRef, mut names: &[String]) -> Vec<Step<'a>> {
    let mut steps = Vec::new();
    let mut array: &dyn Array = root.as_ref();
    loop {
        if let Some(list) = array.as_list_opt::<i32>() {
            if names.is_empty() {
                steps.push(Step::Strings(list, list.values().as_string_view_opt()));
                return steps;
            }
            steps.push(Step::List(list));
            array = list.values().as_ref();
            continue;
        }
        let Some((name, rest)) = names.split_first() else {
            steps.push(Step::Leaf(array.as_string_view_opt()));
            return steps;
        };
        let Some(s) = array.as_struct_opt() else {
            steps.push(Step::Missing);
            return steps;
        };
        steps.push(Step::Struct(s));
        let Some(child) = s.column_by_name(name) else {
            steps.push(Step::Missing);
            return steps;
        };
        array = child.as_ref();
        names = rest;
    }
}

// Appends the strings reached from row `i`; false when nothing non-null was reached.
fn collect(steps: &[Step], i: usize, lens: &mut Vec<u32>, bytes: &mut Vec<u8>) -> bool {
    match steps {
        [Step::Struct(s), rest @ ..] => s.is_valid(i) && collect(rest, i, lens, bytes),
        [Step::List(list), rest @ ..] => {
            if list.is_null(i) {
                return false;
            }
            let o = list.value_offsets();
            let mut any = false;
            for j in o[i] as usize..o[i + 1] as usize {
                any |= collect(rest, j, lens, bytes);
            }
            any
        }
        [Step::Strings(list, values), ..] => {
            if list.is_null(i) {
                return false;
            }
            if let Some(v) = values {
                let o = list.value_offsets();
                for j in (o[i] as usize..o[i + 1] as usize).filter(|&j| v.is_valid(j)) {
                    push_str(v.value(j).as_bytes(), lens, bytes);
                }
            }
            true
        }
        [Step::Leaf(Some(v)), ..] if v.is_valid(i) => {
            push_str(v.value(i).as_bytes(), lens, bytes);
            true
        }
        _ => false,
    }
}
