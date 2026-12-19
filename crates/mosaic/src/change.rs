use std::collections::{HashMap, HashSet};

use crate::feel::Ease;

#[derive(Clone, Copy)]
struct Change {
    from: f64,
    to: f64,
    start: Option<f64>,
}

// Numbers of at least 0 the app set by id, that run to a new value instead of jumping; a run starts on the first frame that asks for it.
#[derive(Default)]
pub(crate) struct Changes {
    time: f64,
    ease: Ease,
    running: HashMap<String, Change>,
}

impl Changes {
    // `time` in seconds on `ease`; 0 is at once.
    pub(crate) fn set_feel(&mut self, time: f64, ease: Ease) {
        self.time = ease.time(time);
        self.ease = ease;
    }

    // The number of `id` was set to `was` before and to `to` now; the same again leaves a run as it is.
    pub(crate) fn set(&mut self, id: &str, was: f64, to: f64, now: f64) {
        if was == to {
            return;
        }
        let from = self.running.get(id).map_or(was, |c| self.value(c, now));
        self.jump(id);
        if self.time > 0.0 {
            let start = None;
            self.running
                .insert(id.to_owned(), Change { from, to, start });
        }
    }

    pub(crate) fn jump(&mut self, id: &str) {
        self.running.remove(id);
    }

    pub(crate) fn keep(&mut self, ids: &HashSet<&str>) {
        self.running.retain(|id, _| ids.contains(id.as_str()));
    }

    // The value a run of `id` has at `now`; `None` when none runs.
    pub(crate) fn at(&mut self, id: &str, now: f64) -> Option<f64> {
        let change = self.running.get_mut(id)?;
        let start = *change.start.get_or_insert(now);
        let change = *change;
        if now - start < self.time {
            return Some(self.value(&change, now));
        }
        self.jump(id);
        None
    }

    pub(crate) fn busy(&self) -> bool {
        !self.running.is_empty()
    }

    fn value(&self, c: &Change, now: f64) -> f64 {
        let k = c
            .start
            .map_or(0.0, |start| self.ease.progress(now - start, self.time, 0.0));
        (c.from + (c.to - c.from) * k).max(0.0)
    }
}
