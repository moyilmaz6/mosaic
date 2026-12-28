use std::ops::Range;

use crate::labels::place::{Grid, NO_OWNER, Rect, grow, side};

pub(crate) type Step = Option<usize>;

pub(crate) struct Candidate {
    pub boxes: Range<usize>,
    pub last: Step,
    pub forced: bool,
}

pub(crate) fn choose(candidates: &[Candidate], boxes: &[Rect], taken: &mut Grid) -> Vec<Step> {
    candidates
        .iter()
        .map(|c| {
            let boxes = &boxes[c.boxes.clone()];
            let step = boxes.iter().enumerate().position(|(step, &r)| {
                let rises = c.last.is_none_or(|last| step < last);
                let room = if rises { grow(r, side(r) / 10.0) } else { r };
                c.forced || !taken.hits(room, NO_OWNER)
            })?;
            taken.insert(boxes[step], NO_OWNER);
            Some(step)
        })
        .collect()
}

#[derive(Clone, Copy)]
pub(crate) struct Showing {
    pub step: Step,
    pub from: Step,
    pub to: Step,
    start: f64,
}

impl Showing {
    pub(crate) fn at(step: Step) -> Showing {
        Showing {
            step,
            from: step,
            to: step,
            start: 0.0,
        }
    }

    pub(crate) fn turn(&mut self, step: Step, now: f64, time: f64) -> Option<f64> {
        if time <= 0.0 {
            *self = Showing::at(step);
            return None;
        }
        self.step = step;
        let mut done = match self.from == self.to {
            true => 1.0,
            false => ((now - self.start) / time).clamp(0.0, 1.0),
        };
        if step != self.to && (done >= 1.0 || step == self.from) {
            (self.from, self.to) = (self.to, step);
            done = 1.0 - done;
            self.start = now - done * time;
        } else if done >= 1.0 {
            self.from = self.to;
        }
        (self.from != self.to).then_some(done)
    }
}
