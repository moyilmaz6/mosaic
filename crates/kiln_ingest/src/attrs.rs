use arrow_array::cast::AsArray;
use arrow_array::types::{
    Float32Type, Float64Type, Int8Type, Int16Type, Int32Type, Int64Type, UInt8Type, UInt16Type,
    UInt32Type, UInt64Type,
};
use arrow_array::{Array, ArrayRef, ListArray, RecordBatch, StringViewArray, StructArray};
use arrow_buffer::{ArrowNativeType, NullBuffer};
use arrow_schema::DataType;
use kiln_core::{Counter, Counts, Pos};
use kiln_settings::AttrKind;

use std::ops::Range;
use std::sync::Arc;

use crate::chunk::{AttrColumn, AttrValues, RangedRec, Way};
use crate::country::{Countries, Lookup};
use crate::natural_earth::Places;
use crate::plan::CentrePlan;
use crate::tuple::{self, put_str};

#[derive(Clone, Debug)]
pub(crate) struct AttrPath {
    pub root: String,
    pub tail: Vec<String>,
    pub kind: AttrKind,
    // An ancestor column, by its index in `kiln_overture::ANCESTORS`: derived, not read from the row.
    pub ancestor: Option<u8>,
    // A Natural Earth place column, by its index in `kiln_overture::NE_PLACE`: derived, not read from the row.
    pub ne_place: Option<u8>,
}

impl AttrPath {
    pub fn new(path: &str, kind: AttrKind) -> AttrPath {
        let mut names = path.split('.').map(str::to_owned);
        AttrPath {
            root: names.next().unwrap_or_default(),
            tail: names.collect(),
            kind,
            ancestor: None,
            ne_place: None,
        }
    }

    // Read from the row, not derived.
    pub fn is_read(&self) -> bool {
        self.ancestor.is_none() && self.ne_place.is_none()
    }

    pub fn dotted(&self) -> String {
        std::iter::once(&self.root)
            .chain(&self.tail)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(".")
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
                let (n, b) = (lens.len(), bytes.len());
                let any = collect(&steps, r, false, lens, bytes);
                if any {
                    counts.push((lens.len() - n) as u32);
                } else {
                    lens.truncate(n);
                    bytes.truncate(b);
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
            if let Some(list) = leaf.as_list_opt::<i32>() {
                variants(list, valid, &mut out, counts, lens, bytes);
                return;
            }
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

const LEVELS: [&[u8]; 3] = [b"region", b"county", b"locality"];

struct Hierarchies<'a> {
    outer: &'a ListArray,
    inner: &'a ListArray,
    entries: &'a StructArray,
    ids: &'a ArrayRef,
    subtypes: &'a ArrayRef,
    names: &'a ArrayRef,
}

impl<'a> Hierarchies<'a> {
    fn new(batch: &'a RecordBatch) -> Option<Hierarchies<'a>> {
        let outer = batch.column_by_name("hierarchies")?.as_list_opt::<i32>()?;
        let inner = outer.values().as_list_opt::<i32>()?;
        let entries = inner.values().as_struct_opt()?;
        Some(Hierarchies {
            outer,
            inner,
            entries,
            ids: entries.column_by_name("division_id")?,
            subtypes: entries.column_by_name("subtype")?,
            names: entries.column_by_name("name")?,
        })
    }

    fn of(&self, r: usize, out: &mut Vec<Range<usize>>) {
        out.clear();
        if self.outer.is_null(r) {
            return;
        }
        let (o, e) = (self.outer.value_offsets(), self.inner.value_offsets());
        out.extend((o[r] as usize..o[r + 1] as usize).map(|h| {
            if self.inner.is_valid(h) {
                e[h] as usize..e[h + 1] as usize
            } else {
                0..0
            }
        }));
    }

    fn find(&self, h: &Range<usize>, subtype: &[u8], last: bool) -> Option<usize> {
        let mut found = h
            .clone()
            .filter(|&e| self.entries.is_valid(e) && text(self.subtypes, e) == Some(subtype));
        if last {
            found.next_back()
        } else {
            found.next()
        }
    }

    fn root(&self, h: &Range<usize>) -> Option<usize> {
        self.find(h, b"dependency", true)
            .or_else(|| self.find(h, b"country", false))
    }
}

pub(crate) fn gather_hierarchy(
    batch: &RecordBatch,
    paths: &[AttrPath],
    rows: &[u32],
    first: usize,
    countries: &Countries,
    cols: &mut [AttrColumn],
    counts: &mut Counts,
) {
    if paths.iter().all(|p| p.ancestor.is_none()) {
        return;
    }
    let own = batch.column_by_name("country");
    let tree = Hierarchies::new(batch);
    for col in cols.iter_mut() {
        col.valid.resize((first + rows.len()).div_ceil(64), 0);
    }
    let mut hierarchies = Vec::new();
    for (i, &r) in (first..).zip(rows) {
        let r = r as usize;
        match &tree {
            Some(t) => t.of(r, &mut hierarchies),
            None => hierarchies.clear(),
        }
        let mut unknown = 0;
        let (_, n, code) = hierarchies
            .iter()
            .enumerate()
            .map(|(n, h)| {
                let code = tree
                    .as_ref()
                    .and_then(|t| countries.code_of(text(t.ids, t.root(h)?)?));
                unknown += usize::from(code.is_none());
                let rank = code.map_or(usize::MAX, |c| countries.preference(c));
                (rank, n, code)
            })
            .min_by_key(|&(rank, n, _)| (rank, n))
            .unwrap_or((usize::MAX, 0, None));
        if n != 0 {
            counts[Counter::HierarchyPreferred] += 1;
        }
        if hierarchies.len() >= 2 && unknown > 0 {
            counts[Counter::HierarchyUnknown] += 1;
        }
        let h = hierarchies.get(n);
        for (path, col) in paths.iter().zip(cols.iter_mut()) {
            let Some(k) = path.ancestor else {
                continue;
            };
            let value = match (k, tree.as_ref().zip(h)) {
                (0, _) => code
                    .as_ref()
                    .map(<[u8; 2]>::as_slice)
                    .or_else(|| own.and_then(|o| text(o, r))),
                (_, None) => None,
                (k, Some((t, h))) => {
                    let entry = match usize::from(k - 1) / 2 {
                        0 => t.root(h),
                        level => t.find(h, LEVELS[level - 1], true),
                    };
                    let field = if k % 2 == 1 { t.names } else { t.ids };
                    entry.and_then(|e| text(field, e))
                }
            };
            if let Some(v) = value {
                col.put_str(i, v);
            }
        }
    }
}

// A locality whose `wikidata` is a Natural Earth place's id gets that place's columns; other rows get nulls.
pub(crate) fn gather_natural_earth(
    batch: &RecordBatch,
    paths: &[AttrPath],
    rows: &[u32],
    first: usize,
    places: &Places,
    cols: &mut [AttrColumn],
    counts: &mut Counts,
) {
    if paths.iter().all(|p| p.ne_place.is_none()) {
        return;
    }
    for (path, col) in paths.iter().zip(cols.iter_mut()) {
        if path.ne_place.is_some() {
            col.valid.resize((first + rows.len()).div_ceil(64), 0);
        }
    }
    let (Some(subtypes), Some(ids)) = (
        batch.column_by_name("subtype"),
        batch.column_by_name("wikidata"),
    ) else {
        return;
    };
    for (i, &r) in (first..).zip(rows) {
        let r = r as usize;
        if text(subtypes, r) != Some(b"locality") {
            continue;
        }
        let Some(place) = text(ids, r).and_then(|id| places.get(id)) else {
            continue;
        };
        counts[Counter::NaturalEarthMatched] += 1;
        for (path, col) in paths.iter().zip(cols.iter_mut()) {
            match (path.ne_place, place.min_zoom, place.pop_max) {
                (Some(0), Some(zoom), _) => col.put_float(i, zoom),
                (Some(1), _, Some(pop)) => col.put_int(i, pop),
                _ => {}
            }
        }
    }
}

pub(crate) fn fill_country(
    points: &[Option<Pos>],
    first: usize,
    countries: &Countries,
    paths: &[AttrPath],
    cols: &mut [AttrColumn],
    counts: &mut Counts,
) {
    let Some(col) = paths
        .iter()
        .zip(cols)
        .find_map(|(p, c)| (p.ancestor == Some(0)).then_some(c))
    else {
        return;
    };
    col.valid.resize((first + points.len()).div_ceil(64), 0);
    for (i, p) in (first..).zip(points) {
        let area = match p.map_or(Lookup::None, |p| countries.country(p)) {
            Lookup::None => {
                counts[Counter::CountryNone] += 1;
                None
            }
            Lookup::One(a) => Some(a),
            Lookup::Disputed(a) => {
                counts[Counter::CountryDisputed] += 1;
                Some(a)
            }
        };
        if let Some(a) = area {
            col.put_str(i, &countries.code(a));
        }
    }
}

// A list of name rules as a map from each rule's variant to its value, rules without a language first.
fn variants(
    list: &ListArray,
    valid: Option<&NullBuffer>,
    out: &mut Out,
    counts: &mut Vec<u32>,
    lens: &mut Vec<u32>,
    bytes: &mut Vec<u8>,
) {
    let Some(items) = list.values().as_struct_opt() else {
        return;
    };
    let (Some(variant), Some(value)) = (
        items.column_by_name("variant"),
        items.column_by_name("value"),
    ) else {
        return;
    };
    let language = items.column_by_name("language");
    let offsets = list.value_offsets();
    out.each(valid, |r, _| {
        if list.is_null(r) {
            return false;
        }
        let mut pairs = 0;
        for neutral in [true, false] {
            for i in offsets[r] as usize..offsets[r + 1] as usize {
                if items.is_null(i) || language.is_none_or(|l| l.is_null(i)) != neutral {
                    continue;
                }
                if let (Some(k), Some(v)) = (text(variant, i), text(value, i)) {
                    push_str(k, lens, bytes);
                    push_str(v, lens, bytes);
                    pairs += 1;
                }
            }
        }
        pairs > 0 && {
            counts.push(pairs);
            true
        }
    });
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

// Appends the strings reached from row `i`; false when nothing non-null was reached. Under a list (`listed`),
// a null leaf of a non-null item appends an empty string, so the lists of an item's fields stay aligned.
fn collect(
    steps: &[Step],
    i: usize,
    listed: bool,
    lens: &mut Vec<u32>,
    bytes: &mut Vec<u8>,
) -> bool {
    match steps {
        [Step::Struct(s), rest @ ..] => s.is_valid(i) && collect(rest, i, listed, lens, bytes),
        [Step::List(list), rest @ ..] => {
            if list.is_null(i) {
                return false;
            }
            let o = list.value_offsets();
            let mut any = false;
            for j in o[i] as usize..o[i + 1] as usize {
                any |= collect(rest, j, true, lens, bytes);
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
        [Step::Leaf(Some(_)), ..] if listed => {
            push_str(b"", lens, bytes);
            false
        }
        _ => false,
    }
}

// Appends the entries of a rules or flags list column for `rows` (rows[0] is line row `first`): each non-null entry
// with a non-null value and, where entries have a variant, the common one, its value bytes untagged and its `between`
// when it has two fractions.
pub(crate) fn gather_rules(
    batch: &RecordBatch,
    path: &AttrPath,
    rows: &[u32],
    first: usize,
    attr: u16,
    out: &mut Vec<RangedRec>,
    values: &mut Vec<u8>,
) {
    let Some(root) = batch.column_by_name(&path.root) else {
        return;
    };
    let Some((leaf, valid)) = descend(root, &path.tail) else {
        return;
    };
    let Some(list) = leaf.as_list_opt::<i32>() else {
        return;
    };
    let Some(items) = list.values().as_struct_opt() else {
        return;
    };
    let field = if path.kind == AttrKind::Flags {
        "values"
    } else {
        "value"
    };
    let Some(value) = items.column_by_name(field) else {
        return;
    };
    let variant = items.column_by_name("variant");
    let between = items
        .column_by_name("between")
        .and_then(|b| b.as_list_opt::<i32>())
        .and_then(|b| Some((b, b.values().as_primitive_opt::<Float64Type>()?)));
    let flags = value
        .as_list_opt::<i32>()
        .map(|l| (l, l.values().as_string_view_opt()));
    let offsets = list.value_offsets();
    for (j, &r) in (first..).zip(rows) {
        let r = r as usize;
        if valid.as_ref().is_some_and(|v| v.is_null(r)) || list.is_null(r) {
            continue;
        }
        for i in offsets[r] as usize..offsets[r + 1] as usize {
            if items.is_null(i)
                || value.is_null(i)
                || variant.is_some_and(|v| text(v, i).is_some_and(|t| t != b"common"))
            {
                continue;
            }
            let start = values.len();
            match path.kind {
                AttrKind::Flags => {
                    let Some((l, Some(strs))) = flags else {
                        continue;
                    };
                    let o = l.value_offsets();
                    let at = values.len();
                    values.extend_from_slice(&0u32.to_le_bytes());
                    let mut n = 0u32;
                    for k in (o[i] as usize..o[i + 1] as usize).filter(|&k| strs.is_valid(k)) {
                        put_str(values, strs.value(k).as_bytes());
                        n += 1;
                    }
                    values[at..at + 4].copy_from_slice(&n.to_le_bytes());
                }
                AttrKind::RulesInt => match int_at(value, i) {
                    Some(v) => values.extend_from_slice(&v.to_le_bytes()),
                    None => continue,
                },
                _ => match value.as_string_view_opt() {
                    Some(a) => put_str(values, a.value(i).as_bytes()),
                    None => continue,
                },
            }
            let span = between.and_then(|(b, v)| {
                let o = b.value_offsets();
                let (lo, hi) = (o[i] as usize, o[i + 1] as usize);
                (b.is_valid(i) && hi - lo == 2).then(|| [v.value(lo), v.value(lo + 1)])
            });
            out.push(RangedRec {
                between: span.unwrap_or([0.0, 1.0]),
                value: start as u32,
                len: (values.len() - start) as u32,
                row: j as u32,
                attr,
                whole: u16::from(span.is_none()),
            });
        }
    }
}

fn int_at(a: &ArrayRef, i: usize) -> Option<i64> {
    macro_rules! get {
        ($($t:ty),*) => {$(
            if let Some(p) = a.as_primitive_opt::<$t>() {
                return p.value(i).to_i64();
            }
        )*};
    }
    get!(
        Int64Type, Int32Type, Int16Type, Int8Type, UInt64Type, UInt32Type, UInt16Type, UInt8Type
    );
    None
}

// Appends one way per row of `rows`: its travel direction from the access rules, where a whole-row
// denial whose condition is a heading alone closes that heading; the hash of its name; the hashes of
// the whole-row routes with a ref, by network and ref, appended to `refs`; and whether it is a ramp.
pub(crate) fn gather_ways(
    batch: &RecordBatch,
    plan: &CentrePlan,
    rows: &[u32],
    out: &mut Vec<Way>,
    refs: &mut Vec<u64>,
) {
    let leaf = |path: &AttrPath| {
        let root = batch.column_by_name(&path.root)?;
        descend(root, &path.tail)
    };
    let valid_at = |v: &Option<NullBuffer>, r: usize| v.as_ref().is_none_or(|v| v.is_valid(r));
    let names = leaf(&plan.name);
    let (link_path, link_value) = &plan.link;
    let links = leaf(link_path);
    let structs = |path: &AttrPath| {
        leaf(path).and_then(|(list, valid)| {
            let list = list.as_list_opt::<i32>()?;
            let items = list.values().as_struct_opt()?;
            Some((list, valid, items))
        })
    };
    let link_rules = structs(&plan.link_rules).and_then(|(list, valid, items)| {
        Some((list, valid, items, items.column_by_name("value")?))
    });
    let (flag_path, flag) = &plan.link_flag;
    let link_flags = structs(flag_path).and_then(|(list, valid, items)| {
        let values = items.column_by_name("values")?.as_list_opt::<i32>()?;
        Some((list, valid, items, values))
    });
    let rules = leaf(&plan.rules).and_then(|(list, valid)| {
        let list = list.as_list_opt::<i32>()?;
        let items = list.values().as_struct_opt()?;
        let access = items.column_by_name("access_type")?;
        let when = items.column_by_name("when")?.as_struct_opt()?;
        let heading = when.column_by_name("heading")?;
        Some((list, valid, items, access, when, heading))
    });
    let routes = leaf(&plan.routes).and_then(|(list, valid)| {
        let list = list.as_list_opt::<i32>()?;
        let items = list.values().as_struct_opt()?;
        let network = items.column_by_name("network");
        let reference = items.column_by_name("ref")?;
        Some((list, valid, items, network, reference))
    });
    let mut key = Vec::new();
    for &r in rows {
        let r = r as usize;
        let name = names
            .as_ref()
            .filter(|(_, valid)| valid_at(valid, r))
            .and_then(|(leaf, _)| text(leaf, r))
            .map_or(0, |n| tuple::hash(n).max(1));
        let link = links
            .as_ref()
            .filter(|(_, valid)| valid_at(valid, r))
            .and_then(|(leaf, _)| text(leaf, r))
            .is_some_and(|v| v == link_value.as_bytes())
            || link_rules
                .as_ref()
                .is_some_and(|(list, valid, items, value)| {
                    whole(list, valid, items, r)
                        .any(|i| text(value, i) == Some(link_value.as_bytes()))
                })
            || link_flags
                .as_ref()
                .is_some_and(|(list, valid, items, values)| {
                    whole(list, valid, items, r).any(|i| {
                        let o = values.value_offsets();
                        values.is_valid(i)
                            && (o[i] as usize..o[i + 1] as usize)
                                .any(|k| text(values.values(), k) == Some(flag.as_bytes()))
                    })
                });
        let mut closed = [false; 2];
        if let Some((list, valid, items, access, when, heading)) = &rules
            && valid_at(valid, r)
            && list.is_valid(r)
        {
            let o = list.value_offsets();
            for i in o[r] as usize..o[r + 1] as usize {
                let whole = items.column_by_name("between").is_none_or(|b| b.is_null(i));
                let alone = when.is_valid(i)
                    && when
                        .columns()
                        .iter()
                        .all(|c| Arc::ptr_eq(c, heading) || c.is_null(i));
                if !(items.is_valid(i) && whole && alone && text(access, i) == Some(b"denied")) {
                    continue;
                }
                match text(heading, i) {
                    Some(b"backward") => closed[1] = true,
                    Some(b"forward") => closed[0] = true,
                    _ => {}
                }
            }
        }
        let oneway = match closed {
            [false, true] => 1,
            [true, false] => -1,
            _ => 0,
        };
        let start = refs.len();
        if let Some((list, valid, items, network, reference)) = &routes
            && valid_at(valid, r)
            && list.is_valid(r)
        {
            let o = list.value_offsets();
            for i in o[r] as usize..o[r + 1] as usize {
                let whole = items.column_by_name("between").is_none_or(|b| b.is_null(i));
                let Some(reference) = text(reference, i).filter(|_| items.is_valid(i) && whole)
                else {
                    continue;
                };
                key.clear();
                key.extend_from_slice(network.and_then(|n| text(n, i)).unwrap_or_default());
                key.push(0);
                key.extend_from_slice(reference);
                refs.push(tuple::hash(&key));
            }
        }
        refs[start..].sort_unstable();
        let n_refs = dedup_tail(refs, start);
        out.push(Way {
            name,
            refs: start as u32,
            n_refs,
            oneway,
            link: u8::from(link),
        });
    }
}

// The non-null items of row `r` of a list of structs that have no `between`, so apply to the whole row.
fn whole<'a>(
    list: &'a ListArray,
    valid: &Option<NullBuffer>,
    items: &'a StructArray,
    r: usize,
) -> impl Iterator<Item = usize> + 'a {
    let o = list.value_offsets();
    let rows = if valid.as_ref().is_none_or(|v| v.is_valid(r)) && list.is_valid(r) {
        o[r] as usize..o[r + 1] as usize
    } else {
        0..0
    };
    let between = items.column_by_name("between");
    rows.filter(move |&i| items.is_valid(i) && between.is_none_or(|b| b.is_null(i)))
}

// Drops repeats from the sorted tail `v[start..]`; returns its length.
fn dedup_tail(v: &mut Vec<u64>, start: usize) -> u16 {
    let mut w = start;
    for i in start..v.len() {
        if w == start || v[w - 1] != v[i] {
            v[w] = v[i];
            w += 1;
        }
    }
    v.truncate(w);
    (w - start) as u16
}

// The string at `i`, from a string view, string or string dictionary array.
pub(crate) fn text(a: &ArrayRef, i: usize) -> Option<&[u8]> {
    if a.is_null(i) {
        return None;
    }
    if let Some(v) = a.as_string_view_opt() {
        return Some(v.value(i).as_bytes());
    }
    if let Some(v) = a.as_string_opt::<i32>() {
        return Some(v.value(i).as_bytes());
    }
    let d = a.as_dictionary_opt::<Int32Type>()?;
    let k = d.keys().value(i) as usize;
    let v = d.values().as_string_opt::<i32>()?;
    v.is_valid(k).then(|| v.value(k).as_bytes())
}
