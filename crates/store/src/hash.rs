use blake3::Hasher;
use kiln_core::{BASE_LEVEL, ClassCode, DatasetId, GeomKind};

use crate::reader::DsTables;
use crate::{Store, Value};

const FLUSH: usize = 1 << 16;

// Buffers small updates so blake3 sees long contiguous inputs; the hashed bytes are unchanged.
struct Feed {
    hasher: Hasher,
    buf: Vec<u8>,
}

impl Feed {
    fn new() -> Self {
        Self {
            hasher: Hasher::new(),
            buf: Vec::with_capacity(2 * FLUSH),
        }
    }

    fn update(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
        if self.buf.len() >= FLUSH {
            self.hasher.update(&self.buf);
            self.buf.clear();
        }
    }

    fn finish(mut self) -> u128 {
        self.hasher.update(&self.buf);
        truncate(&self.hasher)
    }
}

fn put_u64(h: &mut Feed, v: u64) {
    h.update(&v.to_le_bytes());
}

fn put_str(h: &mut Feed, s: &str) {
    put_u64(h, s.len() as u64);
    h.update(s.as_bytes());
}

fn put_opt_str(h: &mut Feed, s: Option<&str>) {
    h.update(&[u8::from(s.is_some())]);
    put_str(h, s.unwrap_or(""));
}

fn put_value(h: &mut Feed, v: Option<Value<'_>>) {
    match v {
        None => {
            h.update(&[0]);
        }
        Some(Value::Bool(b)) => {
            h.update(&[1, u8::from(b)]);
        }
        Some(Value::Int(i)) => {
            h.update(&[2]);
            h.update(&i.to_le_bytes());
        }
        Some(Value::Float(f)) => {
            h.update(&[3]);
            put_u64(h, f.to_bits());
        }
        Some(Value::Str(s)) => {
            h.update(&[4]);
            put_str(h, s);
        }
        Some(Value::StrList(list)) => {
            h.update(&[5]);
            put_u64(h, list.len() as u64);
            list.iter().for_each(|s| put_str(h, s));
        }
        Some(Value::StrMap(map)) => {
            h.update(&[6]);
            put_u64(h, map.len() as u64);
            map.iter().for_each(|(k, v)| {
                put_str(h, k);
                put_str(h, v);
            });
        }
    }
}

fn truncate(h: &Hasher) -> u128 {
    let digest = h.finalize();
    u128::from_le_bytes(digest.as_bytes()[..16].try_into().expect("32-byte digest"))
}

impl Store {
    fn hash_class(&self, h: &mut Feed, ds: DatasetId, class: u16) {
        let key = self.manifest().class_key(ds, ClassCode(class));
        put_opt_str(h, key.and_then(|k| k.subtype.as_deref()));
        put_opt_str(h, key.and_then(|k| k.class.as_deref()));
    }

    fn hash_feature(&self, h: &mut Feed, ds: DatasetId, t: &DsTables, feature: usize) {
        let r = &t.rows;
        self.hash_class(h, ds, r.class.as_slice()[feature]);
        put_u64(h, r.tiebreak.as_slice()[feature]);
        put_u64(h, r.area_m2.as_slice()[feature].to_bits());
        put_u64(h, r.length_m.as_slice()[feature].to_bits());
        put_u64(h, u64::from(r.part_count.as_slice()[feature]));
        for i in 0..r.attrs.len() {
            put_value(h, r.attrs.get_at(i, feature));
        }
        if t.kind == GeomKind::Line {
            let first = r.first_range.as_slice()[feature] as usize;
            let count = r.range_count.as_slice()[feature] as usize;
            put_u64(h, count as u64);
            for range in first..first + count {
                let tuple = r.range_tuple.as_slice()[range] as usize;
                put_u64(h, u64::from(r.range_start.as_slice()[range]));
                for i in 0..r.tuples.len() {
                    put_value(h, r.tuples.get_at(i, tuple));
                }
            }
        }
    }

    // Hashes the referenced feature (once per run of equal references) and the referenced part row.
    fn hash_reference(
        &self,
        h: &mut Feed,
        ds: DatasetId,
        t: &DsTables,
        feature: u64,
        part: u32,
        last: &mut Option<u64>,
    ) {
        let row = feature as usize;
        h.update(&t.rows.id.as_slice()[row].to_le_bytes());
        if *last != Some(feature) {
            self.hash_feature(h, ds, t, row);
            *last = Some(feature);
        }
        let p = t.rows.part(row, part);
        h.update(&p.keep.0.to_le_bytes());
        h.update(&[p.role as u8]);
        h.update(&p.polygon.to_le_bytes());
    }

    // Content hash of index row `i`, from values only: no row number or class code enters it.
    pub(crate) fn cell_hash(&self, i: usize) -> u128 {
        let ix = &self.index;
        let ds = self.by_code[usize::from(ix.dataset.as_slice()[i])];
        let t = &self.ds[&ds];
        let c = &t.cells;
        let mut h = Feed::new();
        let mut last = None;

        let (p0, pn) = (
            ix.piece_start.as_slice()[i] as usize,
            ix.piece_count.as_slice()[i] as usize,
        );
        let vn = ix.vertex_count.as_slice()[i] as usize;
        let starts = &c.piece_vertex_start.as_slice()[p0..p0 + pn];
        let v0 = starts.first().map_or(0, |&v| v as usize);
        put_u64(&mut h, pn as u64);
        for (k, p) in (p0..p0 + pn).enumerate() {
            let a = starts[k] as usize;
            let b = starts.get(k + 1).map_or(v0 + vn, |&v| v as usize);
            self.hash_reference(
                &mut h,
                ds,
                t,
                c.piece_feature.as_slice()[p],
                c.piece_part.as_slice()[p],
                &mut last,
            );
            self.hash_class(&mut h, ds, c.piece_class.as_slice()[p]);
            h.update(&c.piece_offset.as_slice()[p].to_le_bytes());
            h.update(&c.piece_left.as_slice()[p].to_le_bytes());
            h.update(&c.piece_right.as_slice()[p].to_le_bytes());
            put_u64(&mut h, (b - a) as u64);
            h.update(bytemuck::cast_slice(&c.vertex_x.as_slice()[a..b]));
            h.update(bytemuck::cast_slice(&c.vertex_y.as_slice()[a..b]));
            h.update(bytemuck::cast_slice(&c.vertex_keep.as_slice()[a..b]));
            if let Some(index) = c.vertex_index.as_slice().get(a..b) {
                h.update(bytemuck::cast_slice(index));
            }
        }

        let (j0, jn) = (
            ix.interior_start.as_slice()[i] as usize,
            ix.interior_count.as_slice()[i] as usize,
        );
        put_u64(&mut h, jn as u64);
        for j in j0..j0 + jn {
            self.hash_reference(
                &mut h,
                ds,
                t,
                c.interior_feature.as_slice()[j],
                c.interior_part.as_slice()[j],
                &mut last,
            );
        }
        h.finish()
    }

    // Merkle hashes by level: (hilbert, hash) of every node holding a cell or a descendant's cell.
    pub(crate) fn build_tree(&self, cell_hashes: &[u128]) -> Vec<Vec<(u64, u128)>> {
        let ix = &self.index;
        let mut own: Vec<Vec<(u64, u8, u8, u128)>> = vec![Vec::new(); usize::from(BASE_LEVEL) + 1];
        for (i, &hash) in cell_hashes.iter().enumerate() {
            own[usize::from(ix.level.as_slice()[i])].push((
                ix.hilbert.as_slice()[i],
                ix.read_level.as_slice()[i],
                ix.dataset.as_slice()[i],
                hash,
            ));
        }
        let mut levels: Vec<Vec<(u64, u128)>> = vec![Vec::new(); own.len()];
        for z in (0..own.len()).rev() {
            own[z].sort_unstable();
            let children: &[(u64, u128)] = levels.get(z + 1).map_or(&[], Vec::as_slice);
            let mut cells = own[z].iter().peekable();
            let mut kids = children.iter().peekable();
            let mut nodes = Vec::new();
            loop {
                let key = match (cells.peek(), kids.peek()) {
                    (None, None) => break,
                    (Some(c), None) => c.0,
                    (None, Some(k)) => k.0 >> 2,
                    (Some(c), Some(k)) => c.0.min(k.0 >> 2),
                };
                let mut h = Hasher::new();
                h.update(&[z as u8]);
                h.update(&key.to_le_bytes());
                while let Some(&(_, rl, ds, hash)) = cells.next_if(|c| c.0 == key) {
                    h.update(&[1, rl, ds]);
                    h.update(&hash.to_le_bytes());
                }
                while let Some(&(kh, hash)) = kids.next_if(|k| k.0 >> 2 == key) {
                    h.update(&[2, (kh & 3) as u8]);
                    h.update(&hash.to_le_bytes());
                }
                nodes.push((key, truncate(&h)));
            }
            levels[z] = nodes;
        }
        levels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every cache key depends on the buffered feed hashing the same bytes as the hasher.
    #[test]
    fn the_buffered_feed_matches_direct_hasher_updates() {
        let sizes = [
            0,
            1,
            7,
            100,
            FLUSH - 1,
            3,
            FLUSH,
            2 * FLUSH + 5,
            9,
            70_000,
            1,
        ];
        let mut state = 7u32;
        let inputs: Vec<Vec<u8>> = sizes
            .iter()
            .map(|&n| {
                (0..n)
                    .map(|_| {
                        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        (state >> 24) as u8
                    })
                    .collect()
            })
            .collect();
        let mut feed = Feed::new();
        let mut direct = Hasher::new();
        for input in &inputs {
            feed.update(input);
            direct.update(input);
        }
        assert_eq!(feed.finish(), truncate(&direct));
    }
}
