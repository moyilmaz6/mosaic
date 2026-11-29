// Canonical value bytes of tuple fields: equal values have equal bytes, so a tuple is interned by its bytes.
// A field is 0 (null) or 1 then its value by stored kind: bool 1 byte; int, float 8 bytes LE;
// string u32 length and bytes; list u32 item count, then each item as a string (a map's items are its keys and values in turn).

use kiln_settings::AttrKind;

use crate::chunk::{AttrColumn, AttrValues};

// A sequential reader of one column's values.
#[derive(Clone, Copy, Default)]
struct Cursor {
    k: usize,
    item: usize,
    byte: usize,
}

#[inline]
pub(crate) fn put_str(out: &mut Vec<u8>, s: &[u8]) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s);
}

#[inline]
pub(crate) fn take_u32(b: &mut &[u8]) -> u32 {
    let (head, rest) = b.split_first_chunk::<4>().expect("canonical bytes");
    *b = rest;
    u32::from_le_bytes(*head)
}

#[inline]
pub(crate) fn take_str<'a>(b: &mut &'a [u8]) -> &'a [u8] {
    let n = take_u32(b) as usize;
    let (s, rest) = b.split_at(n);
    *b = rest;
    s
}

fn per_item(kind: AttrKind) -> usize {
    if kind == AttrKind::StringMap { 2 } else { 1 }
}

impl Cursor {
    // Appends the next value's bytes, untagged.
    fn value(&mut self, col: &AttrColumn, kind: AttrKind, out: &mut Vec<u8>) {
        let k = self.k;
        self.k += 1;
        match &col.values {
            AttrValues::Bool(b) => out.push((b[k >> 6] >> (k & 63) & 1) as u8),
            AttrValues::Int(v) => out.extend_from_slice(&v[k].to_le_bytes()),
            AttrValues::Float(v) => out.extend_from_slice(&v[k].to_bits().to_le_bytes()),
            AttrValues::Str { lens, bytes } => {
                let n = lens[k] as usize;
                put_str(out, &bytes[self.byte..self.byte + n]);
                self.byte += n;
            }
            AttrValues::List {
                counts,
                lens,
                bytes,
            } => {
                let n = counts[k] as usize * per_item(kind);
                out.extend_from_slice(&(n as u32).to_le_bytes());
                for &len in &lens[self.item..self.item + n] {
                    put_str(out, &bytes[self.byte..self.byte + len as usize]);
                    self.byte += len as usize;
                }
                self.item += n;
            }
        }
    }
}

#[inline]
fn valid(col: &AttrColumn, row: usize) -> bool {
    col.valid
        .get(row >> 6)
        .is_some_and(|w| w >> (row & 63) & 1 != 0)
}

// Per row, the tagged field bytes of every column in order, appended to `out`; `ends` gets each row's end.
pub(crate) fn encode_rows(
    kinds: &[AttrKind],
    cols: &[AttrColumn],
    rows: usize,
    out: &mut Vec<u8>,
    ends: &mut Vec<u32>,
) {
    let mut cursors = vec![Cursor::default(); cols.len()];
    for row in 0..rows {
        for ((col, &kind), cur) in cols.iter().zip(kinds).zip(&mut cursors) {
            if valid(col, row) {
                out.push(1);
                cur.value(col, kind, out);
            } else {
                out.push(0);
            }
        }
        ends.push(out.len() as u32);
    }
}

// Rows `keep`, ascending, of columns over `rows` rows, as new columns.
pub(crate) fn select_rows(
    kinds: &[AttrKind],
    cols: &[AttrColumn],
    rows: usize,
    keep: &[u32],
) -> Vec<AttrColumn> {
    let (mut bytes, mut ends) = (Vec::new(), Vec::new());
    encode_rows(kinds, cols, rows, &mut bytes, &mut ends);
    let mut out: Vec<AttrColumn> = kinds
        .iter()
        .map(|&kind| AttrColumn::new(kind, keep.len()))
        .collect();
    for (row, &r) in keep.iter().enumerate() {
        let start = r.checked_sub(1).map_or(0, |p| ends[p as usize] as usize);
        let mut b = &bytes[start..ends[r as usize] as usize];
        for (col, &kind) in out.iter_mut().zip(kinds) {
            push_field(col, kind, row, &mut b);
        }
    }
    out
}

// Per non-null row of one column, `f(row, value bytes)` with the untagged bytes in `scratch`.
pub(crate) fn each_value(
    col: &AttrColumn,
    kind: AttrKind,
    rows: usize,
    scratch: &mut Vec<u8>,
    mut f: impl FnMut(usize, &[u8]),
) {
    let mut cur = Cursor::default();
    for row in (0..rows).filter(|&r| valid(col, r)) {
        scratch.clear();
        cur.value(col, kind, scratch);
        f(row, scratch);
    }
}

// Appends one field of tuple row `row` from its tagged bytes, advancing `b` past them.
pub(crate) fn push_field(col: &mut AttrColumn, kind: AttrKind, row: usize, b: &mut &[u8]) {
    col.valid.resize((row + 1).div_ceil(64), 0);
    let (&tag, rest) = b.split_first().expect("canonical bytes");
    *b = rest;
    if tag == 0 {
        return;
    }
    col.valid[row >> 6] |= 1 << (row & 63);
    let k = col.len as usize;
    col.len += 1;
    let word = |b: &mut &[u8]| {
        let (head, rest) = b.split_first_chunk::<8>().expect("canonical bytes");
        *b = rest;
        u64::from_le_bytes(*head)
    };
    match &mut col.values {
        AttrValues::Bool(bits) => {
            let (&v, rest) = b.split_first().expect("canonical bytes");
            *b = rest;
            if k.is_multiple_of(64) {
                bits.push(0);
            }
            bits[k >> 6] |= u64::from(v) << (k & 63);
        }
        AttrValues::Int(v) => v.push(word(b) as i64),
        AttrValues::Float(v) => v.push(f64::from_bits(word(b))),
        AttrValues::Str { lens, bytes } => {
            let s = take_str(b);
            lens.push(s.len() as u32);
            bytes.extend_from_slice(s);
        }
        AttrValues::List {
            counts,
            lens,
            bytes,
        } => {
            let n = take_u32(b) as usize;
            counts.push((n / per_item(kind)) as u32);
            for _ in 0..n {
                let s = take_str(b);
                lens.push(s.len() as u32);
                bytes.extend_from_slice(s);
            }
        }
    }
}

// Distinct byte strings by dense id, each with its hash.
#[derive(Default)]
pub(crate) struct Table {
    hashes: Vec<u64>,
    ends: Vec<u32>,
    bytes: Vec<u8>,
}

impl Table {
    pub fn len(&self) -> usize {
        self.ends.len()
    }

    #[inline]
    pub fn get(&self, id: usize) -> &[u8] {
        let start = if id == 0 { 0 } else { self.ends[id - 1] };
        &self.bytes[start as usize..self.ends[id] as usize]
    }

    #[inline]
    pub fn hash(&self, id: usize) -> u64 {
        self.hashes[id]
    }
}

// Distinct byte strings to dense ids in first-seen order, by an open-addressed table over one hash per lookup.
#[derive(Default)]
pub(crate) struct Interner {
    slots: Vec<u32>,
    table: Table,
}

impl Interner {
    pub fn len(&self) -> usize {
        self.table.len()
    }

    // The id of `key`.
    pub fn intern(&mut self, key: &[u8]) -> u32 {
        self.intern_hashed(key, hash(key))
    }

    // The id of `key` whose `hash` is known.
    pub fn intern_hashed(&mut self, key: &[u8], h: u64) -> u32 {
        if 2 * (self.len() + 1) > self.slots.len() {
            self.grow();
        }
        let mask = self.slots.len() - 1;
        let mut i = h as usize & mask;
        let t = &mut self.table;
        loop {
            match self.slots[i] {
                0 => break,
                s => {
                    let id = (s - 1) as usize;
                    if t.hashes[id] == h && t.get(id) == key {
                        return id as u32;
                    }
                }
            }
            i = (i + 1) & mask;
        }
        let id = t.len() as u32;
        self.slots[i] = id + 1;
        t.hashes.push(h);
        t.bytes.extend_from_slice(key);
        t.ends.push(t.bytes.len() as u32);
        id
    }

    pub fn into_table(self) -> Table {
        self.table
    }

    fn grow(&mut self) {
        let size = (self.slots.len() * 2).max(64);
        self.slots.clear();
        self.slots.resize(size, 0);
        let mask = size - 1;
        for (id, &h) in self.table.hashes.iter().enumerate() {
            let mut i = h as usize & mask;
            while self.slots[i] != 0 {
                i = (i + 1) & mask;
            }
            self.slots[i] = id as u32 + 1;
        }
    }
}

const K0: u64 = 0x243f_6a88_85a3_08d3;
const K1: u64 = 0x1319_8a2e_0370_7344;

#[inline]
fn fold(x: u64, y: u64) -> u64 {
    let m = u128::from(x) * u128::from(y);
    m as u64 ^ (m >> 64) as u64
}

pub(crate) fn hash(b: &[u8]) -> u64 {
    let (words, tail) = b.as_chunks::<8>();
    let mut h = fold(K0 ^ b.len() as u64, K1);
    for w in words {
        h = fold(h ^ u64::from_le_bytes(*w), K1);
    }
    let mut last = [0u8; 8];
    last[..tail.len()].copy_from_slice(tail);
    fold(h ^ u64::from_le_bytes(last), K0)
}
