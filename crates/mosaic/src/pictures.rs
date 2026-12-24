use std::collections::{HashMap, HashSet};

use crate::gpu::OWN_SIDE;
use crate::pins::PinError;

// Left, top, width, height.
type Rect = [u32; 4];

enum State {
    NotAsked,
    Asked,
    Held(Rect),
    Refused,
    NoRoom,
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
    frame: u64,
    asked: Vec<String>,
}

impl Pictures {
    pub(crate) fn name(&mut self, named: &HashSet<&str>) {
        self.entries.retain(|n, _| named.contains(n.as_str()));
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

    pub(crate) fn reset(&mut self) {
        for entry in self.entries.values_mut() {
            if !matches!(entry.state, State::Asked) {
                entry.state = State::NotAsked;
            }
        }
    }

    // Asks for these pictures, the most important first, each with its size: at least as many as fit when all are as
    // large as `largest`, and more while they leave a quarter of the texture for the gaps between them.
    pub(crate) fn want<'a>(
        &mut self,
        frame: u64,
        largest: [u32; 2],
        pictures: impl Iterator<Item = (&'a str, [u32; 2])>,
    ) {
        self.frame = frame;
        let sure = largest.iter().map(|&side| OWN_SIDE / side).product();
        let mut area = 0;
        let mut again = Vec::new();
        for (count, (name, [w, h])) in (0u32..).zip(pictures) {
            area += w * h;
            if count >= sure && area > OWN_SIDE * OWN_SIDE / 4 * 3 {
                break;
            }
            let Some(entry) = self.entries.get_mut(name) else {
                continue;
            };
            entry.wanted = frame;
            match entry.state {
                State::NotAsked => {
                    entry.state = State::Asked;
                    self.asked.push(name.to_owned());
                }
                State::NoRoom => again.push(name),
                _ => {}
            }
        }
        if !again.is_empty() && self.oldest().is_some() {
            for name in again {
                let entry = self.entries.get_mut(name).expect("found above");
                entry.state = State::Asked;
                self.asked.push(name.to_owned());
            }
        }
    }

    pub(crate) fn take_asked(&mut self) -> Vec<String> {
        std::mem::take(&mut self.asked)
    }

    pub(crate) fn held(&mut self, name: &str, frame: u64) -> Option<([u16; 4], [u32; 2])> {
        let entry = self.entries.get_mut(name)?;
        let State::Held(rect) = entry.state else {
            return None;
        };
        entry.used = frame;
        Some((rect.map(|v| v as u16), [rect[2], rect[3]]))
    }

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
        let place = match entry.state {
            State::Held(rect) if [rect[2], rect[3]] == size => Some(rect),
            _ => {
                entry.state = State::NotAsked;
                self.make_room(size)
            }
        };
        let frame = self.frame;
        let entry = self.entries.get_mut(name).expect("checked above");
        entry.used = frame;
        let Some(rect) = place else {
            entry.state = State::NoRoom;
            return Ok(Taken::Dropped);
        };
        entry.state = State::Held(rect);
        Ok(Taken::Store(rect.map(|v| v as u16)))
    }

    // A free place, letting go of what no pin in view wants until there is one.
    fn make_room(&mut self, size: [u32; 2]) -> Option<Rect> {
        loop {
            if let Some(rect) = self.free(size) {
                return Some(rect);
            }
            let name = self.oldest()?.to_owned();
            self.entries.get_mut(&name)?.state = State::NotAsked;
        }
    }

    // The highest free place for a picture of this size, and of those the leftmost.
    fn free(&self, [w, h]: [u32; 2]) -> Option<Rect> {
        let held: Vec<Rect> = self
            .entries
            .values()
            .filter_map(|e| match e.state {
                State::Held(rect) => Some(rect),
                _ => None,
            })
            .collect();
        let mut tops: Vec<u32> = held.iter().map(|r| r[1] + r[3]).chain([0]).collect();
        tops.sort_unstable();
        tops.dedup();
        for y in tops.into_iter().take_while(|y| y + h <= OWN_SIDE) {
            let mut x = 0;
            while x + w <= OWN_SIDE {
                let blocks =
                    |r: &&Rect| r[0] < x + w && x < r[0] + r[2] && r[1] < y + h && y < r[1] + r[3];
                match held.iter().find(blocks) {
                    Some(r) => x = r[0] + r[2],
                    None => return Some([x, y, w, h]),
                }
            }
        }
        None
    }

    // The held picture used longest ago of those no pin in view wants.
    fn oldest(&self) -> Option<&str> {
        self.entries
            .iter()
            .filter(|(_, e)| matches!(e.state, State::Held(_)) && e.wanted != self.frame)
            .min_by(|a, b| (a.1.used, a.0).cmp(&(b.1.used, b.0)))
            .map(|(n, _)| n.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Guards against one venue's picture written over another's, and against a large kind crowding out small ones.
    #[test]
    fn pictures_of_two_sizes_share_the_texture_without_overlap() {
        let (large, small) = ([420, 480], [180, 210]);
        let names: Vec<String> = (0..80).map(|i| i.to_string()).collect();
        let size = |i: usize| if i.is_multiple_of(8) { large } else { small };
        let mut pictures = Pictures::default();
        pictures.name(&names.iter().map(String::as_str).collect());

        for (frame, first) in [(1, 0), (2, 40), (3, 20)] {
            let wanted = || (first..first + 40).map(|i| (names[i].as_str(), size(i)));
            pictures.want(frame, large, wanted());
            for name in pictures.take_asked() {
                let [w, h] = size(name.parse().unwrap());
                let bytes = (w * h * 4) as usize;
                pictures.take(&name, [w, h], bytes, Some([w, h])).unwrap();
            }
            let held: Vec<[u16; 4]> = wanted()
                .map(|(name, _)| pictures.held(name, frame).expect("room").0)
                .collect();
            for (i, a) in held.iter().enumerate() {
                assert!(u32::from(a[0] + a[2]).max(u32::from(a[1] + a[3])) <= OWN_SIDE);
                for b in &held[i + 1..] {
                    let apart = a[0] + a[2] <= b[0]
                        || b[0] + b[2] <= a[0]
                        || a[1] + a[3] <= b[1]
                        || b[1] + b[3] <= a[1];
                    assert!(apart, "{a:?} covers {b:?}");
                }
            }
        }
    }
}
