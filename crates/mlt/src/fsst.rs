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
    // Codes by first byte, longest first: those starting with b are `by_first[starts[b]..starts[b + 1]]`.
    by_first: Vec<u8>,
    starts: [u16; 257],
    counts: [u32; 512],
    pairs: Vec<u32>,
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
            by_first: Vec::new(),
            starts: [0; 257],
            counts: [0; 512],
            pairs: Vec::new(),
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
        self.symbols.clear();
        self.lens.clear();
        self.index();
        for generation in 0..GENERATIONS {
            self.generation(bytes, stride, generation + 1 < GENERATIONS);
        }

        self.counts.fill(0);
        for i in 0..self.strings.len() {
            let r = self.strings[i].clone();
            self.parse(&bytes[r.start as usize..r.end as usize], |f, code, _| {
                f.counts[code] += 1;
            });
        }
        self.cands.clear();
        let Fsst {
            symbols,
            lens,
            counts,
            cands,
            ..
        } = self;
        let used = (0..symbols.len()).filter(|&c| counts[c] > 0);
        cands.extend(used.map(|c| (0, lens[c], symbols[c])));
        self.cands
            .sort_unstable_by_key(|&(_, len, sym)| (Reverse(len), sym.swap_bytes()));
        self.adopt();

        self.corpus.clear();
        for i in 0..self.strings.len() {
            let r = self.strings[i].clone();
            self.parse(&bytes[r.start as usize..r.end as usize], |f, code, byte| {
                if code < PSEUDO {
                    f.corpus.push(code as u8);
                } else {
                    f.corpus.extend([ESCAPE, byte]);
                }
            });
        }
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
        self.pairs.sort_unstable();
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
        self.cands.sort_unstable_by_key(|&(_, len, sym)| (len, sym));
        self.cands.dedup_by(|later, kept| {
            let same = (later.1, later.2) == (kept.1, kept.2);
            if same {
                kept.0 += later.0;
            }
            same
        });
        self.cands.sort_unstable_by_key(|&(gain, len, sym)| {
            (Reverse(gain), Reverse(len), sym.swap_bytes())
        });
        self.cands.truncate(MAX_SYMBOLS);
        self.adopt();
    }

    // The candidates become the table, in their order.
    fn adopt(&mut self) {
        self.symbols.clear();
        self.symbols.extend(self.cands.iter().map(|c| c.2));
        self.lens.clear();
        self.lens.extend(self.cands.iter().map(|c| c.1));
        self.index();
    }

    fn index(&mut self) {
        let Fsst {
            symbols,
            lens,
            by_first,
            starts,
            ..
        } = self;
        by_first.clear();
        by_first.extend(0..symbols.len() as u8);
        by_first.sort_unstable_by_key(|&c| (symbols[c as usize] as u8, Reverse(lens[c as usize])));
        for (b, start) in starts.iter_mut().enumerate() {
            *start =
                by_first.partition_point(|&c| usize::from(symbols[c as usize] as u8) < b) as u16;
        }
    }

    // Greedy longest match: `each(self, code, first byte)` per symbol or pseudo-code, in order.
    fn parse(&mut self, s: &[u8], mut each: impl FnMut(&mut Fsst, usize, u8)) {
        let mut i = 0;
        while i < s.len() {
            let rest = &s[i..];
            let n = rest.len().min(8);
            let mut word = [0; 8];
            word[..n].copy_from_slice(&rest[..n]);
            let word = u64::from_le_bytes(word);
            let b = usize::from(rest[0]);
            let codes =
                &self.by_first[usize::from(self.starts[b])..usize::from(self.starts[b + 1])];
            let (code, len) = codes
                .iter()
                .map(|&c| (usize::from(c), usize::from(self.lens[usize::from(c)])))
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

fn mask(len: u8) -> u64 {
    u64::MAX >> (64 - 8 * u32::from(len))
}
