use std::borrow::Cow;
use std::cmp::Ordering;
use std::ops::Range;

use kiln_mlt::{AttrView, OutType};
use kiln_store::{StrList, Value};

use crate::rule::{AttrSource, LayerOut, Rule};
use crate::unit::OutFeat;

// The splitmix64 finalizer: every input bit moves every output bit.
#[inline]
pub(crate) fn mix64(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

// A tile feature id: 53 bits mixed from the GERS id, exact as a JavaScript number and the same in
// every tile, zoom and bake.
#[inline]
pub(crate) fn feature_id(gers: u128) -> u64 {
    let (lo, hi) = (gers as u64, (gers >> 64) as u64);
    mix64(lo ^ mix64(hi)) >> 11
}

// The output attribute columns of one unit: per attribute a present bit and a value word per feature;
// a string is a code into the unit's dictionary, whose codes follow byte order.
#[derive(Default)]
pub(crate) struct Columns {
    n: usize,
    count: usize,
    words: usize,
    present: Vec<u64>,
    values: Vec<u64>,
    // Strings of the unit, one span per (string attribute, feature) before coding.
    arena: Vec<u8>,
    spans: Vec<Range<u32>>,
    // Per attribute: its range of `dict`.
    dict_at: Vec<Range<u32>>,
    dict: Vec<Range<u32>>,
    sort: Vec<u32>,
    // The rows `expand` reads from.
    spare_present: Vec<u64>,
    spare_values: Vec<u64>,
}

impl Columns {
    // Fills every column for the unit's features; with `tuples`, `row` is a range tuple row and a
    // feature has no area.
    pub fn fill(&mut self, rule: &Rule<'_>, feats: &[OutFeat], tuples: bool) {
        let n = feats.len();
        let words = n.div_ceil(64);
        let count = rule.attrs.len();
        self.n = n;
        self.count = count;
        self.words = words;
        self.present.clear();
        self.present.resize(count * words, 0);
        self.values.clear();
        self.values.resize(count * n, 0);
        self.arena.clear();
        self.dict.clear();
        self.dict_at.clear();
        for (ai, a) in rule.attrs.iter().enumerate() {
            let at = self.dict.len() as u32;
            if a.ty == OutType::Str && a.source != AttrSource::Class {
                self.spans.clear();
                self.spans.resize(n, 0..0);
            }
            for (fi, f) in feats.iter().enumerate() {
                let src = &rule.sources[usize::from(f.src)].shards[usize::from(f.shard)];
                let area = if tuples {
                    0.0
                } else {
                    src.view.feature(f.row).fact
                };
                let value = match a.source {
                    AttrSource::Class => {
                        let code = rule.classes[usize::from(f.class)].out;
                        self.set(ai, fi, u64::from(code));
                        continue;
                    }
                    AttrSource::Path(p) => {
                        if !rule.attr_active(a, area) {
                            continue;
                        }
                        src.columns[p].get(f.row)
                    }
                    AttrSource::Fn(func, p) => {
                        if !rule.attr_active(a, area) {
                            continue;
                        }
                        let start = self.arena.len() as u32;
                        let Some(word) = func.word(src, p, f.row, &mut self.arena) else {
                            continue;
                        };
                        if a.ty == OutType::Str {
                            self.spans[fi] = start..self.arena.len() as u32;
                        }
                        self.set(ai, fi, word);
                        continue;
                    }
                };
                let word = match (a.ty, value) {
                    (OutType::Bool, Some(Value::Bool(b))) => u64::from(b),
                    (OutType::I64, Some(Value::Int(i))) => i as u64,
                    (OutType::F64, Some(Value::Float(x))) => x.to_bits(),
                    (OutType::Str, Some(v @ (Value::Str(_) | Value::List(_) | Value::Map(_)))) => {
                        let start = self.arena.len() as u32;
                        write_str(&mut self.arena, v);
                        self.spans[fi] = start..self.arena.len() as u32;
                        0
                    }
                    _ => continue,
                };
                self.set(ai, fi, word);
            }
            if a.ty == OutType::Str && a.source != AttrSource::Class {
                self.code(ai, at);
            }
            self.dict_at.push(at..self.dict.len() as u32);
        }
    }

    // Line units: the rows filled for range tuples become one row per output feature, `rows[i]`
    // being feature i's; "class" comes from the feature. Dictionaries stay as they are.
    pub fn expand(&mut self, rule: &Rule<'_>, feats: &[OutFeat], rows: &[u32]) {
        let (old_n, old_words) = (self.n, self.words);
        std::mem::swap(&mut self.present, &mut self.spare_present);
        std::mem::swap(&mut self.values, &mut self.spare_values);
        let n = feats.len();
        self.n = n;
        self.words = n.div_ceil(64);
        self.present.clear();
        self.present.resize(self.count * self.words, 0);
        self.values.clear();
        self.values.resize(self.count * n, 0);
        for (ai, a) in rule.attrs.iter().enumerate() {
            let class = a.source == AttrSource::Class;
            for (fi, (f, &r)) in feats.iter().zip(rows).enumerate() {
                let word = if class {
                    Some(u64::from(rule.classes[usize::from(f.class)].out))
                } else {
                    let r = r as usize;
                    let on = self.spare_present[ai * old_words + r / 64] >> (r % 64) & 1 != 0;
                    on.then(|| self.spare_values[ai * old_n + r])
                };
                if let Some(word) = word {
                    self.set(ai, fi, word);
                }
            }
        }
    }

    #[inline]
    fn set(&mut self, a: usize, f: usize, word: u64) {
        self.present[a * self.words + f / 64] |= 1 << (f % 64);
        self.values[a * self.n + f] = word;
    }

    #[inline]
    pub fn get(&self, a: usize, f: u32) -> Option<u64> {
        let f = f as usize;
        let on = self.present[a * self.words + f / 64] >> (f % 64) & 1 != 0;
        on.then(|| self.values[a * self.n + f])
    }

    // Two features' rows are equal in every attribute.
    #[inline]
    pub fn same_row(&self, a: u32, b: u32) -> bool {
        (0..self.count).all(|i| self.get(i, a) == self.get(i, b))
    }

    // Two features' rows of value words, attribute by attribute, a null first.
    pub fn cmp_rows(&self, a: u32, b: u32) -> Ordering {
        (0..self.count)
            .map(|i| self.get(i, a).cmp(&self.get(i, b)))
            .find(|o| o.is_ne())
            .unwrap_or(Ordering::Equal)
    }

    // Codes attribute `a`'s strings: features sorted by bytes, equal neighbours one entry.
    fn code(&mut self, a: usize, at: u32) {
        let Columns {
            n,
            words,
            present,
            values,
            arena,
            spans,
            dict,
            sort,
            ..
        } = self;
        let n = *n;
        sort.clear();
        let bits = &present[a * *words..(a + 1) * *words];
        sort.extend((0..n as u32).filter(|&f| bits[f as usize / 64] >> (f % 64) & 1 != 0));
        let bytes =
            |f: u32| &arena[spans[f as usize].start as usize..spans[f as usize].end as usize];
        sort.sort_unstable_by(|&x, &y| bytes(x).cmp(bytes(y)).then(x.cmp(&y)));
        let mut last: Option<u32> = None;
        for &f in sort.iter() {
            if last.is_none_or(|l| bytes(l) != bytes(f)) {
                dict.push(spans[f as usize].clone());
                last = Some(f);
            }
            values[a * n + f as usize] = u64::from(dict.len() as u32 - 1 - at);
        }
    }

    // The attribute columns as the encoder reads them.
    pub fn views<'a>(&'a self, rule: &'a Rule<'_>, layer: &'a LayerOut) -> Vec<AttrView<'a>> {
        rule.attrs
            .iter()
            .enumerate()
            .map(|(ai, a)| {
                let (dict, bytes) = match a.source {
                    AttrSource::Class => (&layer.class_dict[..], &layer.class_bytes[..]),
                    AttrSource::Path(_) | AttrSource::Fn(..) => {
                        let r = &self.dict_at[ai];
                        (
                            &self.dict[r.start as usize..r.end as usize],
                            &self.arena[..],
                        )
                    }
                };
                AttrView {
                    name: &a.name,
                    ty: a.ty,
                    present: &self.present[ai * self.words..(ai + 1) * self.words],
                    values: &self.values[ai * self.n..(ai + 1) * self.n],
                    dict,
                    bytes,
                }
            })
            .collect()
    }
}

// A stored string as it goes into a tile: a list becomes a JSON array of its strings, a map a JSON
// object in stored order.
fn write_str(out: &mut Vec<u8>, v: Value<'_>) {
    let json = |out: &mut Vec<u8>, s: &[u8]| {
        let s: Cow<'_, str> = String::from_utf8_lossy(s);
        _ = serde_json::to_writer(&mut *out, s.as_ref());
    };
    let items = |out: &mut Vec<u8>, l: StrList<'_>, map: bool| {
        for (i, item) in l.enumerate() {
            if i > 0 {
                out.push(if map && i % 2 == 1 { b':' } else { b',' });
            }
            json(out, item);
        }
    };
    match v {
        Value::Str(s) => out.extend_from_slice(s),
        Value::List(l) => {
            out.push(b'[');
            items(out, l, false);
            out.push(b']');
        }
        Value::Map(l) => {
            out.push(b'{');
            items(out, l, true);
            out.push(b'}');
        }
        _ => {}
    }
}
