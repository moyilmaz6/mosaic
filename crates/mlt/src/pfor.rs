// FastPFOR over 256-value blocks with a VariableByte tail: MLT's `Composition(FastPFOR, VariableByte)`.

const BLOCK: usize = 256;
const PAGE: usize = 65_536;

pub(crate) struct Pfor {
    words: Vec<u32>,
    container: Vec<u8>,
    // Exception high bits by their width, `maxBits - b`.
    exceptions: [Vec<u32>; 33],
}

impl Default for Pfor {
    fn default() -> Pfor {
        Pfor {
            words: Vec::new(),
            container: Vec::new(),
            exceptions: std::array::from_fn(|_| Vec::new()),
        }
    }
}

impl Pfor {
    // The stream's u32 words, to be written big-endian.
    pub(crate) fn encode(&mut self, values: &[u32]) -> &[u32] {
        let Pfor {
            words,
            container,
            exceptions,
        } = self;
        words.clear();
        let aligned = values.len() - values.len() % BLOCK;
        words.push(aligned as u32);
        for page in values[..aligned].chunks(PAGE) {
            encode_page(page, words, container, exceptions);
        }
        variable_byte(&values[aligned..], words);
        words
    }
}

// The length in words of what `Pfor::encode` returns for `values`, without packing them.
pub(crate) fn words(values: &[u32]) -> usize {
    let aligned = values.len() - values.len() % BLOCK;
    let mut words = 1;
    for page in values[..aligned].chunks(PAGE) {
        let mut container = 0;
        let mut exceptions = [0; 33];
        for block in page.as_chunks::<BLOCK>().0 {
            let (b, max, count) = best_bits(block);
            words += BLOCK / 32 * usize::from(b);
            container += 2;
            if count > 0 {
                container += 1 + usize::from(count);
                exceptions[usize::from(max - b)] += usize::from(count);
            }
        }
        words += 3 + container.div_ceil(4);
        words += (2..=32)
            .filter(|&w| exceptions[w] > 0)
            .map(|w| 1 + (exceptions[w] * w).div_ceil(32))
            .sum::<usize>();
    }
    let tail: usize = values[aligned..]
        .iter()
        .map(|&v| (32 - (v | 1).leading_zeros() as usize).div_ceil(7))
        .sum();
    words + tail.div_ceil(4)
}

fn encode_page(
    page: &[u32],
    words: &mut Vec<u32>,
    container: &mut Vec<u8>,
    exceptions: &mut [Vec<u32>; 33],
) {
    let header = words.len();
    words.push(0);
    container.clear();
    exceptions.iter_mut().for_each(Vec::clear);
    for block in page.as_chunks::<BLOCK>().0 {
        let (b, max, count) = best_bits(block);
        container.extend([b, count]);
        if count > 0 {
            container.push(max);
            let width = usize::from(max - b);
            for (k, &v) in block.iter().enumerate() {
                if v >> b != 0 {
                    container.push(k as u8);
                    if width > 1 {
                        exceptions[width].push(v >> b);
                    }
                }
            }
        }
        pack(block, b, words);
    }
    words[header] = (words.len() - header) as u32;
    let byte_size = container.len();
    container.resize(byte_size.next_multiple_of(4), 0);
    words.push(byte_size as u32);
    words.extend(
        container
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&c| u32::from_le_bytes(c)),
    );
    let used = || (2..=32).filter(|&w| !exceptions[w].is_empty());
    words.push(used().fold(0, |m, w| m | 1 << (w - 1)));
    for w in used() {
        words.push(exceptions[w].len() as u32);
        pack(&exceptions[w], w as u8, words);
    }
}

// Lemire's cost in bits, from the widest value down; the first minimum wins.
fn best_bits(block: &[u32]) -> (u8, u8, u8) {
    let mut freqs = [0u32; 33];
    for &v in block {
        freqs[(32 - v.leading_zeros()) as usize] += 1;
    }
    let max = (0..=32u32)
        .rev()
        .find(|&b| freqs[b as usize] > 0)
        .unwrap_or(0);
    let (mut best, mut best_cost, mut best_count) = (max, 256 * max, 0);
    let mut count = 0;
    for b in (0..max).rev() {
        count += freqs[b as usize + 1];
        if count > 255 {
            break;
        }
        let width = max - b;
        let cost = 256 * b + 8 + count * (8 + width) - if width == 1 { count } else { 0 };
        if cost < best_cost {
            (best, best_cost, best_count) = (b, cost, count);
        }
    }
    (best as u8, max as u8, best_count as u8)
}

// The low `b` bits of each value, LSB first, into `ceil(len * b / 32)` words.
fn pack(values: &[u32], b: u8, words: &mut Vec<u32>) {
    if b == 0 {
        return;
    }
    let mask = u32::MAX >> (32 - b);
    let (mut acc, mut filled) = (0u64, 0u8);
    for &v in values {
        acc |= u64::from(v & mask) << filled;
        filled += b;
        if filled >= 32 {
            words.push(acc as u32);
            acc >>= 32;
            filled -= 32;
        }
    }
    if filled > 0 {
        words.push(acc as u32);
    }
}

// 7 bits per byte, low first, the last byte of a value marked with 0x80; bytes fill words little-endian.
fn variable_byte(values: &[u32], words: &mut Vec<u32>) {
    let (mut acc, mut at) = (0u32, 0);
    let mut push = |byte: u8| {
        acc |= u32::from(byte) << (8 * at);
        at += 1;
        if at == 4 {
            words.push(acc);
            (acc, at) = (0, 0);
        }
    };
    for &v in values {
        let mut v = v;
        while v >= 0x80 {
            push(v as u8 & 0x7f);
            v >>= 7;
        }
        push(v as u8 | 0x80);
    }
    if at > 0 {
        words.push(acc);
    }
}
