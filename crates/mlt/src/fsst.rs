// An FSST symbol table trained on one string column's dictionary, and the dictionary compressed with it.

use std::cmp::Reverse;
use std::ops::Range;

const MAX_SYMBOLS: usize = 255;
const ESCAPE: u8 = 255;
const SAMPLE_BYTES: usize = 16 * 1024;
const GENERATIONS: usize = 5;
// Codes 256 + b stand for the byte b where no symbol matches.
const PSEUDO: usize = 256;
const BIGRAMS: usize = 65_536;

pub(crate) struct Fsst {
    // Symbol bytes little-endian in a word, by code.
    symbols: Vec<u64>,
    lens: Vec<u8>,
    // In training, codes by first byte b, longest first, are `starts[b]..starts[b + 1]`.
    starts: [u16; 257],
    // Candidate indices, longest first.
    longest: Vec<u8>,
    counts: [u32; 512],
    // `prev << 9 | code` per adjacent pair, and room to sort them.
    pairs: Vec<u32>,
    sorted: Vec<u32>,
    // (gain, length, symbol)
    cands: Vec<(u64, u8, u64)>,
    strings: Vec<Range<u32>>,
    corpus: Vec<u8>,
    // Bigrams seen by `floor`, one bit each.
    bigrams: Vec<u64>,
}

impl Default for Fsst {
    fn default() -> Fsst {
        Fsst {
            symbols: Vec::new(),
            lens: Vec::new(),
            starts: [0; 257],
            longest: Vec::new(),
            counts: [0; 512],
            pairs: Vec::new(),
            sorted: Vec::new(),
            cands: Vec::new(),
            strings: Vec::new(),
            corpus: Vec::new(),
            bigrams: Vec::new(),
        }
    }
}

impl Fsst {
    // Trains on a stride sample of `strings` (ranges of `bytes`), then compresses all of them, in order.
    pub(crate) fn build(&mut self, bytes: &[u8], strings: impl Iterator<Item = Range<u32>>) {
        self.strings.clear();
        self.strings.extend(strings);
        let total: usize = self.strings.iter().map(|r| r.len()).sum();
        let stride = total.div_ceil(SAMPLE_BYTES).max(1);
        self.cands.clear();
        self.adopt();
        for generation in 0..GENERATIONS {
            self.generation(bytes, stride, generation + 1 < GENERATIONS);
        }

        self.counts.fill(0);
        self.corpus.clear();
        for i in 0..self.strings.len() {
            let r = self.strings[i].clone();
            self.parse(&bytes[r.start as usize..r.end as usize], |f, code, byte| {
                f.counts[code] += 1;
                if code < PSEUDO {
                    f.corpus.push(code as u8);
                } else {
                    f.corpus.extend([ESCAPE, byte]);
                }
            });
        }

        let Fsst {
            symbols,
            lens,
            counts,
            cands,
            corpus,
            ..
        } = self;
        cands.clear();
        let used = (0..symbols.len()).filter(|&c| counts[c] > 0);
        cands.extend(used.map(|c| (c as u64, lens[c], symbols[c])));
        cands.sort_unstable_by_key(|&(_, len, sym)| (Reverse(len), sym.swap_bytes()));
        let mut renumber = [0; MAX_SYMBOLS];
        for (code, &(old, ..)) in cands.iter().enumerate() {
            renumber[old as usize] = code as u8;
        }
        let mut i = 0;
        while i < corpus.len() {
            if corpus[i] == ESCAPE {
                i += 2;
            } else {
                corpus[i] = renumber[usize::from(corpus[i])];
                i += 1;
            }
        }
        symbols.clear();
        symbols.extend(cands.iter().map(|c| c.2));
        lens.clear();
        lens.extend(cands.iter().map(|c| c.1));
    }

    // At most the table plus corpus bytes `build` makes: a code per string and new bigram.
    pub(crate) fn floor<'b>(&mut self, strings: impl Iterator<Item = &'b [u8]>) -> usize {
        self.bigrams.clear();
        self.bigrams.resize(BIGRAMS / 64, 0);
        let mut floor = 0;
        for s in strings.filter(|s| !s.is_empty()) {
            floor += 1;
            for w in s.windows(2) {
                let b = usize::from(u16::from_le_bytes([w[0], w[1]]));
                let word = &mut self.bigrams[b / 64];
                floor += usize::from(*word >> (b % 64) & 1 == 0);
                *word |= 1 << (b % 64);
            }
        }
        floor
    }

    pub(crate) fn symbol_lens(&self) -> &[u8] {
        &self.lens
    }

    pub(crate) fn symbol_bytes(&self) -> impl Iterator<Item = u8> + '_ {
        self.symbols
            .iter()
            .zip(&self.lens)
            .flat_map(|(s, &len)| s.to_le_bytes().into_iter().take(usize::from(len)))
    }

    pub(crate) fn corpus(&self) -> &[u8] {
        &self.corpus
    }

    // Parses the sample with the current table and replaces it by the 255 candidates of most gain:
    // the used symbols and, while `pairs`, each adjacent pair joined.
    fn generation(&mut self, bytes: &[u8], stride: usize, pairs: bool) {
        self.counts.fill(0);
        self.pairs.clear();
        for i in (0..self.strings.len()).step_by(stride) {
            let r = self.strings[i].clone();
            let mut prev = None;
            self.parse(&bytes[r.start as usize..r.end as usize], |f, code, _| {
                f.counts[code] += 1;
                if pairs && let Some(p) = prev {
                    f.pairs.push((p << 9 | code) as u32);
                }
                prev = Some(code);
            });
        }
        self.cands.clear();
        for code in 0..self.counts.len() {
            if self.counts[code] > 0 {
                let (sym, len) = self.symbol(code);
                let gain = u64::from(self.counts[code]) * u64::from(len);
                self.cands.push((gain, len, sym));
            }
        }
        sort_pairs(&mut self.pairs, &mut self.sorted);
        for run in self.pairs.chunk_by(|a, b| a == b) {
            let (a, b) = (
                self.symbol((run[0] >> 9) as usize),
                self.symbol(run[0] as usize & 511),
            );
            let len = (a.1 + b.1).min(8);
            let sym = if a.1 == 8 {
                a.0
            } else {
                (a.0 | b.0 << (8 * a.1)) & mask(len)
            };
            self.cands
                .push((run.len() as u64 * u64::from(len), len, sym));
        }
        // Only 8-byte candidates repeat: a shorter repeat would have parsed as one longer symbol.
        let mut short = 0;
        for i in 0..self.cands.len() {
            if self.cands[i].1 < 8 {
                self.cands.swap(short, i);
                short += 1;
            }
        }
        self.cands[short..].sort_unstable_by_key(|c| c.2);
        self.cands.dedup_by(|later, kept| {
            let same = (later.1, later.2) == (kept.1, kept.2);
            if same {
                kept.0 += later.0;
            }
            same
        });
        if self.cands.len() > MAX_SYMBOLS {
            self.cands
                .select_nth_unstable_by_key(MAX_SYMBOLS, |&(gain, len, sym)| {
                    (Reverse(gain), Reverse(len), sym.swap_bytes())
                });
            self.cands.truncate(MAX_SYMBOLS);
        }
        self.adopt();
    }

    // The candidates become the table, grouped by first byte and longest first.
    fn adopt(&mut self) {
        let Fsst {
            symbols,
            lens,
            starts,
            longest,
            cands,
            ..
        } = self;
        let mut at = [0; 9];
        for c in cands.iter() {
            at[usize::from(c.1)] += 1;
        }
        let mut first = 0;
        for len in (1..=8).rev() {
            (at[len], first) = (first, first + at[len]);
        }
        longest.resize(cands.len(), 0);
        for (i, c) in cands.iter().enumerate() {
            let slot = &mut at[usize::from(c.1)];
            longest[*slot] = i as u8;
            *slot += 1;
        }
        starts.fill(0);
        for c in cands.iter() {
            starts[usize::from(c.2 as u8) + 1] += 1;
        }
        for b in 1..starts.len() {
            starts[b] += starts[b - 1];
        }
        symbols.resize(cands.len(), 0);
        lens.resize(cands.len(), 0);
        let mut next = *starts;
        for &i in longest.iter() {
            let (_, len, sym) = cands[usize::from(i)];
            let code = &mut next[usize::from(sym as u8)];
            (symbols[usize::from(*code)], lens[usize::from(*code)]) = (sym, len);
            *code += 1;
        }
    }

    // Greedy longest match: `each(self, code, first byte)` per symbol or pseudo-code, in order.
    fn parse(&mut self, s: &[u8], mut each: impl FnMut(&mut Fsst, usize, u8)) {
        let mut i = 0;
        while i < s.len() {
            let rest = &s[i..];
            let n = rest.len().min(8);
            let word = u64::from_le_bytes(rest.first_chunk().copied().unwrap_or_else(|| {
                let mut word = [0; 8];
                word[..n].copy_from_slice(rest);
                word
            }));
            let b = usize::from(rest[0]);
            let codes = usize::from(self.starts[b])..usize::from(self.starts[b + 1]);
            let (code, len) = codes
                .map(|c| (c, usize::from(self.lens[c])))
                .find(|&(c, len)| len <= n && word & mask(len as u8) == self.symbols[c])
                .unwrap_or((PSEUDO + b, 1));
            each(self, code, rest[0]);
            i += len;
        }
    }

    fn symbol(&self, code: usize) -> (u64, u8) {
        match code.checked_sub(PSEUDO) {
            Some(byte) => (byte as u64, 1),
            None => (self.symbols[code], self.lens[code]),
        }
    }
}

// Two counting passes, by code then by the code before it.
fn sort_pairs(pairs: &mut Vec<u32>, sorted: &mut Vec<u32>) {
    for shift in [0, 9] {
        let mut at = [0; 513];
        for &p in pairs.iter() {
            at[(p >> shift & 511) as usize + 1] += 1;
        }
        for i in 1..at.len() {
            at[i] += at[i - 1];
        }
        sorted.resize(pairs.len(), 0);
        for &p in pairs.iter() {
            let slot = &mut at[(p >> shift & 511) as usize];
            sorted[*slot] = p;
            *slot += 1;
        }
        std::mem::swap(pairs, sorted);
    }
}

fn mask(len: u8) -> u64 {
    u64::MAX >> (64 - 8 * u32::from(len))
}
