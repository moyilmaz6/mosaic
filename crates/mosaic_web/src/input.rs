use std::f64::consts::{PI, TAU};

use mosaic::Map;

const WHEEL_ZOOM: f64 = 1.0 / 450.0;
const PINCH_ZOOM: f64 = 1.0 / 100.0;
const LINE_PX: f64 = 16.0;
const TURN_MIN_PX: f64 = 8.0;

#[derive(Default)]
pub(crate) struct Input {
    down: Vec<(i32, [f64; 2])>,
    turning: bool,
    gesture: Option<[f64; 2]>,
}

impl Input {
    pub(crate) fn press(&mut self, id: i32, at: [f64; 2], turning: bool) {
        if self.down.is_empty() {
            self.turning = turning;
        }
        self.down.retain(|&(i, _)| i != id);
        self.down.push((id, at));
    }

    pub(crate) fn release(&mut self, id: i32) {
        self.down.retain(|&(i, _)| i != id);
    }

    pub(crate) fn drag(&mut self, map: &mut Map, id: i32, to: [f64; 2]) -> bool {
        let Some(at) = self.down.iter().position(|&(i, _)| i == id) else {
            return false;
        };
        let from = std::mem::replace(&mut self.down[at].1, to);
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
                if a[0].hypot(a[1]) < TURN_MIN_PX || b[0].hypot(b[1]) < TURN_MIN_PX {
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

    pub(crate) fn wheel(map: &mut Map, at: [f64; 2], dy: f64, mode: u32, pinch: bool) -> bool {
        let px = if mode == 0 { dy } else { dy * LINE_PX };
        let by = -px * if pinch { PINCH_ZOOM } else { WHEEL_ZOOM };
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

fn angle(v: [f64; 2]) -> f64 {
    v[1].atan2(v[0])
}

fn turn(a: f64, b: f64) -> f64 {
    (b - a + PI).rem_euclid(TAU) - PI
}
