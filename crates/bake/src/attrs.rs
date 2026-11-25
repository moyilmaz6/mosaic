use std::cmp::Ordering;
use std::ops::Range;

use kiln_core::Counts;
use kiln_expr::{Frame, Saved, Value};
use kiln_mlt::{AttrView, OutType};

use crate::row::StoreRow;
use crate::rule::{LayerOut, NONE, Rule};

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

// The id a multipoint's part carries: part 0 is the GERS id itself, later parts mix in the part index.
#[inline]
pub(crate) fn part_gers(gers: u128, part: u32) -> u128 {
    let m = u128::from(mix64(u64::from(part)));
    gers ^ (m << 64 | m)
}

// One unit's attribute and sort columns: a present bit and a value word per row; strings are byte-ordered dictionary codes.
#[derive(Default)]
pub(crate) struct Columns {
    n: usize,
    // Attributes, and all columns with the sort key.
    count: usize,
    width: usize,
    words: usize,
    present: Vec<u64>,
    values: Vec<u64>,
    // Rows that passed the per-range gate.
    shown: Vec<bool>,
    // Before coding, a string row holds its index in its column's `strings`; a repeat of the last value is not stored again.
    arena: Vec<u8>,
    strings: Vec<Vec<Range<u32>>>,
    remap: Vec<u32>,
    // Per column: its range of `dict`.
    dict_at: Vec<Range<u32>>,
    dict: Vec<Range<u32>>,
    sort: Vec<u32>,
    // The rows `expand` reads from.
    spare_present: Vec<u64>,
    spare_values: Vec<u64>,
}

impl Columns {
    // Row i is evaluated over `at(i)`: its class program, the id of its lets in `saved` (or NONE)
    // and the row; a row failing its per-range gate is left empty and not shown.
    pub fn fill<'r, 's: 'r>(
        &mut self,
        rule: &'r Rule<'s>,
        frame: &mut Frame,
        saved: &Saved,
        counts: &mut Counts,
        n: usize,
        at: impl Fn(usize) -> (u32, u32, StoreRow<'r, 's>),
    ) {
        let columns = &rule.outputs.columns;
        let (width, words) = (columns.len(), n.div_ceil(64));
        self.n = n;
        self.count = rule.outputs.attrs;
        self.width = width;
        self.words = words;
        self.present.clear();
        self.present.resize(width * words, 0);
        self.values.clear();
        self.values.resize(width * n, 0);
        self.shown.clear();
        self.arena.clear();
        self.strings
            .resize_with(width.max(self.strings.len()), Vec::new);
        self.strings.iter_mut().for_each(Vec::clear);
        self.dict.clear();
        self.dict_at.clear();
        for fi in 0..n {
            let (p, id, row) = at(fi);
            let cp = &rule.programs[p as usize];
            let mut e = match id {
                NONE => cp.program.row(&row, frame),
                id => cp.program.resume(&row, frame, saved, id),
            };
            let on = rule.passes(&cp.gate.range, &mut e, counts);
            self.shown.push(on);
            if !on {
                continue;
            }
            for (ci, &(out, ty)) in columns.iter().enumerate() {
                let word = match e.eval(out) {
                    Value::Null => continue,
                    Value::Bool(b) => u64::from(b),
                    Value::Int(i) => i as u64,
                    Value::Float(x) if ty == OutType::F32 => match x as f32 {
                        y if y.is_finite() => (f64::from(y) + 0.0).to_bits(),
                        _ => continue,
                    },
                    Value::Float(x) => x.to_bits(),
                    Value::Str(s) => self.intern(ci, s),
                };
                self.set(ci, fi, word);
            }
        }
        for (ci, &(_, ty)) in columns.iter().enumerate() {
            let at = self.dict.len() as u32;
            if ty == OutType::Str {
                self.code(ci, at);
            }
            self.dict_at.push(at..self.dict.len() as u32);
        }
    }

    // Line units: the range tuple rows become one row per output feature, `rows[i]` being feature i's.
    pub fn expand(&mut self, rows: &[u32]) {
        let (old_n, old_words) = (self.n, self.words);
        std::mem::swap(&mut self.present, &mut self.spare_present);
        std::mem::swap(&mut self.values, &mut self.spare_values);
        let n = rows.len();
        self.n = n;
        self.words = n.div_ceil(64);
        self.present.clear();
        self.present.resize(self.width * self.words, 0);
        self.values.clear();
        self.values.resize(self.width * n, 0);
        for ci in 0..self.width {
            for (fi, &r) in rows.iter().enumerate() {
                let r = r as usize;
                if self.spare_present[ci * old_words + r / 64] >> (r % 64) & 1 != 0 {
                    let word = self.spare_values[ci * old_n + r];
                    self.set(ci, fi, word);
                }
            }
        }
    }

    #[inline]
    fn intern(&mut self, column: usize, s: &[u8]) -> u64 {
        let strings = &mut self.strings[column];
        let arena = &mut self.arena;
        if strings
            .last()
            .is_none_or(|r| &arena[r.start as usize..r.end as usize] != s)
        {
            let start = arena.len() as u32;
            arena.extend_from_slice(s);
            strings.push(start..arena.len() as u32);
        }
        strings.len() as u64 - 1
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

    // The sort key's column.
    #[inline]
    pub fn sort_column(&self) -> usize {
        self.count
    }

    #[inline]
    pub fn shown(&self, f: u32) -> bool {
        self.shown[f as usize]
    }

    // Two features' rows are equal in every attribute.
    #[inline]
    pub fn same_row(&self, a: u32, b: u32) -> bool {
        (0..self.count).all(|i| self.get(i, a) == self.get(i, b))
    }

    // Two filled rows continue one line span: both hidden, or both shown with equal attributes.
    #[inline]
    pub fn same_span(&self, a: u32, b: u32) -> bool {
        let shown = self.shown(a);
        shown == self.shown(b) && (!shown || self.same_row(a, b))
    }

    // Two features' rows of value words, attribute by attribute, a null first.
    pub fn cmp_rows(&self, a: u32, b: u32) -> Ordering {
        (0..self.count)
            .map(|i| self.get(i, a).cmp(&self.get(i, b)))
            .find(|o| o.is_ne())
            .unwrap_or(Ordering::Equal)
    }

    // Two rows of value words in every column, the sort key included, a null first.
    pub fn cmp_all(&self, a: u32, b: u32) -> Ordering {
        (0..self.width)
            .map(|i| self.get(i, a).cmp(&self.get(i, b)))
            .find(|o| o.is_ne())
            .unwrap_or(Ordering::Equal)
    }

    // Codes column `a`'s strings: distinct strings sorted by bytes, equal ones one entry.
    fn code(&mut self, a: usize, at: u32) {
        let Columns {
            n,
            words,
            present,
            values,
            arena,
            strings,
            remap,
            dict,
            sort,
            ..
        } = self;
        let strings = &strings[a];
        let bytes =
            |i: u32| &arena[strings[i as usize].start as usize..strings[i as usize].end as usize];
        sort.clear();
        sort.extend(0..strings.len() as u32);
        sort.sort_unstable_by(|&x, &y| bytes(x).cmp(bytes(y)).then(x.cmp(&y)));
        remap.clear();
        remap.resize(strings.len(), 0);
        let mut last: Option<u32> = None;
        for &i in sort.iter() {
            if last.is_none_or(|l| bytes(l) != bytes(i)) {
                dict.push(strings[i as usize].clone());
                last = Some(i);
            }
            remap[i as usize] = dict.len() as u32 - 1 - at;
        }
        let n = *n;
        let bits = &present[a * *words..(a + 1) * *words];
        for (f, v) in values[a * n..(a + 1) * n].iter_mut().enumerate() {
            if bits[f / 64] >> (f % 64) & 1 != 0 {
                *v = u64::from(remap[*v as usize]);
            }
        }
    }

    // The attribute columns as the encoder reads them, in `out`'s allocation.
    pub fn views<'a>(&'a self, layer: &'a LayerOut, out: Vec<AttrView<'_>>) -> Vec<AttrView<'a>> {
        let mut out = recycle(out);
        out.extend(layer.fields.iter().enumerate().map(|(ai, (name, ty))| {
            let r = &self.dict_at[ai];
            AttrView {
                name,
                ty: *ty,
                present: &self.present[ai * self.words..(ai + 1) * self.words],
                values: &self.values[ai * self.n..(ai + 1) * self.n],
                dict: &self.dict[r.start as usize..r.end as usize],
                bytes: &self.arena[..],
            }
        }));
        out
    }
}

// The vector emptied, its allocation kept under another lifetime.
pub(crate) fn recycle<'b>(mut v: Vec<AttrView<'_>>) -> Vec<AttrView<'b>> {
    v.clear();
    v.into_iter().map(|_| unreachable!()).collect()
}
