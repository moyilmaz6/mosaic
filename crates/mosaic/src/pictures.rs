use std::collections::{HashMap, HashSet};

use crate::gpu::OWN_SIDE;
use crate::pins::PinError;

enum State {
    NotAsked,
    Asked,
    Held { slot: u32, size: [u32; 2] },
    Refused,
}

struct Entry {
    state: State,
    used: u64,
    wanted: u64,
}

pub(crate) enum Taken {
    Dropped,
    Store([u16; 4]),
}

#[derive(Default)]
pub(crate) struct Pictures {
    entries: HashMap<String, Entry>,
    slot: [u32; 2],
    slots: u32,
    fresh: u32,
    free: Vec<u32>,
    frame: u64,
    asked: Vec<String>,
}

impl Pictures {
    // Keeps the entry of every name still named and adds the new ones as not asked.
    pub(crate) fn name(&mut self, named: &HashSet<&str>) {
        let gone: Vec<String> = self
            .entries
            .keys()
            .filter(|n| !named.contains(n.as_str()))
            .cloned()
            .collect();
        for name in gone {
            if let Some(Entry {
                state: State::Held { slot, .. },
                ..
            }) = self.entries.remove(&name)
            {
                self.free.push(slot);
            }
        }
        for name in named {
            if !self.entries.contains_key(*name) {
                self.entries.insert(
                    (*name).to_owned(),
                    Entry {
                        state: State::NotAsked,
                        used: 0,
                        wanted: 0,
                    },
                );
            }
        }
        self.asked.retain(|n| named.contains(n.as_str()));
    }

    // Forgets every held picture and every refusal; slots become `slot` pixels each.
    pub(crate) fn reset(&mut self, slot: [u32; 2]) {
        for entry in self.entries.values_mut() {
            if matches!(entry.state, State::Held { .. } | State::Refused) {
                entry.state = State::NotAsked;
            }
        }
        self.slot = slot;
        self.slots = match slot {
            [0, _] | [_, 0] => 0,
            [w, h] => (OWN_SIDE / w.min(OWN_SIDE)) * (OWN_SIDE / h.min(OWN_SIDE)),
        };
        self.fresh = 0;
        self.free.clear();
    }

    pub(crate) fn budget(&self) -> usize {
        self.slots as usize
    }

    // The wanted set of this frame, distinct names in order, at most `budget`; asks each not asked yet.
    pub(crate) fn want<'a>(&mut self, frame: u64, names: impl Iterator<Item = &'a str>) {
        self.frame = frame;
        for name in names {
            let Some(entry) = self.entries.get_mut(name) else {
                continue;
            };
            entry.wanted = frame;
            if matches!(entry.state, State::NotAsked) {
                entry.state = State::Asked;
                self.asked.push(name.to_owned());
            }
        }
    }

    pub(crate) fn take_asked(&mut self) -> Vec<String> {
        std::mem::take(&mut self.asked)
    }

    // The slot rectangle and size of a held picture, marked as drawn in `frame`.
    pub(crate) fn held(&mut self, name: &str, frame: u64) -> Option<([u16; 4], [u32; 2])> {
        let entry = self.entries.get_mut(name)?;
        let State::Held { slot, size } = entry.state else {
            return None;
        };
        entry.used = frame;
        Some((self.rect(slot, size), size))
    }

    // `kind` is the size of the kind picture of the most important drawn pin naming it.
    pub(crate) fn take(
        &mut self,
        name: &str,
        size: [u32; 2],
        bytes: usize,
        kind: Option<[u32; 2]>,
    ) -> Result<Taken, PinError> {
        let (Some(entry), Some(kind)) = (self.entries.get_mut(name), kind) else {
            return Ok(Taken::Dropped);
        };
        if u64::try_from(bytes).ok() != Some(u64::from(size[0]) * u64::from(size[1]) * 4) {
            entry.state = State::Refused;
            return Err(PinError::Pixels {
                name: name.to_owned(),
                width: size[0],
                height: size[1],
                len: bytes,
            });
        }
        if size != kind {
            entry.state = State::Refused;
            return Err(PinError::PictureSize {
                name: name.to_owned(),
                size,
                kind,
            });
        }
        let slot = match entry.state {
            State::Held { slot, .. } => Some(slot),
            _ => self.free_slot(),
        };
        let frame = self.frame;
        let entry = self.entries.get_mut(name).expect("checked above");
        let Some(slot) = slot else {
            entry.state = State::NotAsked;
            return Ok(Taken::Dropped);
        };
        entry.state = State::Held { slot, size };
        entry.used = frame;
        Ok(Taken::Store(self.rect(slot, size)))
    }

    fn free_slot(&mut self) -> Option<u32> {
        if let Some(slot) = self.free.pop() {
            return Some(slot);
        }
        if self.fresh < self.slots {
            self.fresh += 1;
            return Some(self.fresh - 1);
        }
        let frame = self.frame;
        let name = self
            .entries
            .iter()
            .filter(|(_, e)| matches!(e.state, State::Held { .. }) && e.wanted != frame)
            .min_by(|a, b| (a.1.used, a.0).cmp(&(b.1.used, b.0)))
            .map(|(n, _)| n.clone())?;
        let oldest = self.entries.get_mut(&name)?;
        let State::Held { slot, .. } = oldest.state else {
            return None;
        };
        oldest.state = State::NotAsked;
        Some(slot)
    }

    fn rect(&self, slot: u32, size: [u32; 2]) -> [u16; 4] {
        let cols = OWN_SIDE / self.slot[0];
        let (x, y) = ((slot % cols) * self.slot[0], (slot / cols) * self.slot[1]);
        [x, y, size[0], size[1]].map(|v| v as u16)
    }
}
