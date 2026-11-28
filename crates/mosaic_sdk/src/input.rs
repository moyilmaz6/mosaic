use std::f64::consts::{PI, TAU};

use mosaic::Map;

const WHEEL_ZOOM: f64 = 1.0 / 450.0;
const PINCH_ZOOM: f64 = 1.0 / 100.0;
const TURN_MIN: f64 = 8.0;
const TAP_TIME: f64 = 0.3;
const TAP_SLOP: f64 = 8.0;
const DOUBLE_TIME: f64 = 0.3;
const DOUBLE_REACH: f64 = 24.0;
const TRAIL: f64 = 0.1;

#[derive(Default)]
pub(crate) struct Input {
    down: Vec<(u32, [f64; 2])>,
    turning: bool,
    gesture: Option<[f64; 2]>,
    press: Option<Press>,
    map_tap: Option<(f64, [f64; 2])>,
    trail: Vec<(f64, [f64; 2])>,
    pinched: bool,
}

struct Press {
    pointer: u32,
    at: [f64; 2],
    time: f64,
}

pub(crate) enum Lift {
    Tap { pressed: f64 },
    Fling([f64; 2]),
    Rest,
}

impl Input {
    pub(crate) fn press(
        &mut self,
        pointer: u32,
        at: [f64; 2],
        turning: bool,
        stops: bool,
        now: f64,
    ) {
        if self.down.is_empty() {
            self.turning = turning;
            self.pinched = false;
        }
        if stops {
            self.map_tap = None;
        }
        self.down.retain(|&(i, _)| i != pointer);
        self.down.push((pointer, at));
        self.pinched |= self.down.len() > 1;
        self.press = (self.down.len() == 1 && !self.turning && !stops).then_some(Press {
            pointer,
            at,
            time: now,
        });
        self.trail.clear();
    }

    pub(crate) fn drag(
        &mut self,
        map: &mut Map,
        pointer: u32,
        to: [f64; 2],
        now: f64,
        scale: f64,
    ) -> bool {
        let Some(at) = self.down.iter().position(|&(i, _)| i == pointer) else {
            return false;
        };
        let from = std::mem::replace(&mut self.down[at].1, to);
        if self
            .press
            .as_ref()
            .is_some_and(|p| p.pointer == pointer && distance(p.at, to) >= TAP_SLOP * scale)
        {
            self.press = None;
        }
        if self.down.len() == 1 && !self.turning {
            self.trail.retain(|&(t, _)| t >= now - TRAIL);
            self.trail.push((now, to));
        }
        if from == to {
            return false;
        }
        match (self.down.len(), at) {
            (1, _) if self.turning => {
                let view = map.view();
                let centre = view
                    .project(view.camera().lon, view.camera().lat)
                    .unwrap_or_default();
                let (a, b) = (sub(from, centre), sub(to, centre));
                let least = TURN_MIN * scale;
                if a[0].hypot(a[1]) < least || b[0].hypot(b[1]) < least {
                    return false;
                }
                let swept = turn(angle(a), angle(b));
                map.set_camera(view.rotate_about(centre, -swept.to_degrees()));
            }
            (1, _) => map.set_camera(map.view().pan(from, to)),
            (_, 0 | 1) => {
                let other = self.down[1 - at].1;
                let (m0, m1) = (mid(from, other), mid(to, other));
                let (d0, d1) = (sub(from, other), sub(to, other));
                map.set_camera(map.view().pan(m0, m1));
                let (l0, l1) = (d0[0].hypot(d0[1]), d1[0].hypot(d1[1]));
                if l0 > 0.0 && l1 > 0.0 {
                    map.set_camera(map.view().zoom_about(m1, (l1 / l0).log2()));
                }
                let swept = turn(angle(d0), angle(d1));
                map.set_camera(map.view().rotate_about(m1, -swept.to_degrees()));
            }
            _ => return false,
        }
        true
    }

    pub(crate) fn release(&mut self, pointer: u32, at: [f64; 2], now: f64, scale: f64) -> Lift {
        let Some(i) = self.down.iter().position(|&(p, _)| p == pointer) else {
            return Lift::Rest;
        };
        let panning = self.down.len() == 1 && !self.turning;
        self.down.remove(i);
        let tap = match &self.press {
            Some(p) if p.pointer == pointer => self.press.take(),
            _ => None,
        }
        .filter(|p| now - p.time <= TAP_TIME && distance(p.at, at) < TAP_SLOP * scale);
        let trail = std::mem::take(&mut self.trail);
        if let Some(p) = tap {
            return Lift::Tap { pressed: p.time };
        }
        let (Some(&(t0, p0)), Some(&(t1, p1))) =
            (trail.iter().find(|&&(t, _)| t >= now - TRAIL), trail.last())
        else {
            return Lift::Rest;
        };
        if !panning || self.pinched || t1 <= t0 {
            return Lift::Rest;
        }
        Lift::Fling([(p1[0] - p0[0]) / (t1 - t0), (p1[1] - p0[1]) / (t1 - t0)])
    }

    pub(crate) fn cancel(&mut self, pointer: u32) {
        self.down.retain(|&(i, _)| i != pointer);
        if self.press.as_ref().is_some_and(|p| p.pointer == pointer) {
            self.press = None;
        }
        self.trail.clear();
    }

    pub(crate) fn map_tap(&mut self, at: [f64; 2], pressed: f64, now: f64, scale: f64) -> bool {
        match self.map_tap.take() {
            Some((t, p))
                if pressed - t <= DOUBLE_TIME && distance(p, at) <= DOUBLE_REACH * scale =>
            {
                true
            }
            _ => {
                self.map_tap = Some((now, at));
                false
            }
        }
    }

    pub(crate) fn sprite_tap(&mut self) {
        self.map_tap = None;
    }

    pub(crate) fn wheel(map: &mut Map, at: [f64; 2], by: f64, pinch: bool) -> bool {
        let by = -by * if pinch { PINCH_ZOOM } else { WHEEL_ZOOM };
        if by == 0.0 {
            return false;
        }
        map.set_camera(map.view().zoom_about(at, by));
        true
    }

    pub(crate) fn gesture_start(&mut self) {
        self.gesture = Some([1.0, 0.0]);
    }

    pub(crate) fn gesture_end(&mut self) {
        self.gesture = None;
    }

    pub(crate) fn gesture(
        &mut self,
        map: &mut Map,
        at: [f64; 2],
        scale: f64,
        rotation: f64,
    ) -> bool {
        let Some([s0, r0]) = self.gesture.replace([scale, rotation]) else {
            return false;
        };
        if self.down.len() > 1 || scale <= 0.0 || s0 <= 0.0 {
            return false;
        }
        map.set_camera(map.view().zoom_about(at, (scale / s0).log2()));
        map.set_camera(map.view().rotate_about(at, r0 - rotation));
        true
    }
}

fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn mid(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = sub(a, b);
    d[0].hypot(d[1])
}

fn angle(v: [f64; 2]) -> f64 {
    v[1].atan2(v[0])
}

fn turn(a: f64, b: f64) -> f64 {
    (b - a + PI).rem_euclid(TAU) - PI
}
