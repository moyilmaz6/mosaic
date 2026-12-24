use kiln_store::ClassEntry;

use crate::chunk::{Chunk, ClassDict};
use crate::{IngestError, Result};

// The shard's class dictionary: the sorted union of the chunks' keys, so codes order as their strings do.
pub(crate) struct Classes {
    // Shard code by `base[chunk] + chunk code`.
    pub map: Vec<u16>,
    pub base: Vec<u32>,
    pub(super) entries: Vec<ClassEntry>,
    pub(super) bytes: Vec<u8>,
}

pub(crate) fn class_keys(d: &ClassDict) -> impl Iterator<Item = [Option<&[u8]>; 2]> {
    let mut at = 0;
    d.lens.iter().map(move |lens| {
        lens.map(|len| {
            (len != ClassDict::NONE).then(|| {
                let b = &d.bytes[at..at + len as usize];
                at += len as usize;
                b
            })
        })
    })
}

impl Classes {
    pub(super) fn new(chunks: &[Chunk]) -> Result<Classes> {
        Classes::of(chunks.iter().map(|c| &c.classes))
    }

    pub fn of<'a>(dicts: impl Iterator<Item = &'a ClassDict>) -> Result<Classes> {
        let mut base = Vec::new();
        let mut keys = Vec::new();
        for d in dicts {
            base.push(keys.len() as u32);
            keys.extend(class_keys(d));
        }
        let mut sorted: Vec<u32> = (0..keys.len() as u32).collect();
        sorted.sort_unstable_by_key(|&k| keys[k as usize]);
        let mut map = vec![0u16; keys.len()];
        let (mut entries, mut bytes) = (Vec::new(), Vec::new());
        let mut last = None;
        for k in sorted {
            let key = keys[k as usize];
            if last != Some(key) {
                let mut put = |v: Option<&[u8]>| {
                    v.map_or([0, ClassEntry::NONE], |b| {
                        bytes.extend_from_slice(b);
                        [(bytes.len() - b.len()) as u32, b.len() as u32]
                    })
                };
                let subtype = put(key[0]);
                entries.push(ClassEntry {
                    subtype,
                    class: put(key[1]),
                });
                last = Some(key);
            }
            map[k as usize] = u16::try_from(entries.len() - 1)
                .map_err(|_| IngestError::Data("more than 65536 classes in a shard".into()))?;
        }
        Ok(Classes {
            map,
            base,
            entries,
            bytes,
        })
    }

    #[inline]
    pub fn code(&self, chunk: usize, local: u16) -> u16 {
        self.map[self.base[chunk] as usize + usize::from(local)]
    }

    // The keys in code order.
    pub fn keys(&self) -> impl Iterator<Item = [Option<&[u8]>; 2]> {
        self.entries.iter().map(|e| {
            [e.subtype, e.class].map(|[start, len]| {
                (len != ClassEntry::NONE)
                    .then(|| &self.bytes[start as usize..(start + len) as usize])
            })
        })
    }
}
