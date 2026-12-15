use std::f64::consts::{PI, TAU};

use mosaic::{Camera, Feel, Map};

const TURN_MIN: f64 = 8.0;
const TILT_MIN: f64 = 4.0;

#[derive(Default)]
pub(crate) struct Input {
    pub(crate) fixed_bearing: bool,
    pub(crate) fixed_tilt: bool,
    down: Vec<(u32, [f64; 2])>,
    turning: bool,
    gesture: Option<[f64; 2]>,
    press: Option<Press>,
    map_tap: Option<(f64, [f64; 2])>,
    trail: Vec<(f64, [f64; 2], Camera)>,
    pinched: bool,
    pair: Pair,
}

#[derive(Clone, Copy, Default)]
enum Pair {
    #[default]
    Free,
    Undecided([[f64; 2]; 2]),
    Tilt,
}

struct Press {
    pointer: u32,
    at: [f64; 2],
    time: f64,
}

pub(crate) enum Lift {
    Tap { pressed: f64 },
    Fling { speed: f64, glide: [f64; 2] },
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
        match self.down.len() {
            2 => self.pair = Pair::Undecided([self.down[0].1, self.down[1].1]),
            0 | 1 => self.pair = Pair::Free,
            _ => {}
        }
        self.press = (self.down.len() == 1 && !self.turning && !stops).then_some(Press {
            pointer,
            at,
            time: now,
        });
        self.trail.clear();
    }

    pub(crate) fn forget(&mut self) {
        *self = Input {
            fixed_bearing: self.fixed_bearing,
            fixed_tilt: self.fixed_tilt,
            ..Input::default()
        };
    }

    pub(crate) fn active(&self) -> bool {
        !self.down.is_empty() || self.gesture.is_some()
    }

    pub(crate) fn drag(
        &mut self,
        map: &mut Map,
        pointer: u32,
        to: [f64; 2],
        now: f64,
        scale: f64,
        feel: &Feel,
    ) -> bool {
        let Some(at) = self.down.iter().position(|&(i, _)| i == pointer) else {
            return false;
        };
        let from = std::mem::replace(&mut self.down[at].1, to);
        self.stray(pointer, to, scale, feel);
        let panning = self.down.len() == 1 && !self.turning;
        if panning {
            if from != to {
                map.set_camera(map.view().pan(from, to));
            }
            self.trail.retain(|&(t, _, _)| t >= now - feel.fling_window);
            self.trail.push((now, to, map.view().camera()));
            return from != to;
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
                if !self.fixed_bearing && a[0].hypot(a[1]) >= least && b[0].hypot(b[1]) >= least {
                    let swept = turn(angle(a), angle(b));
                    map.set_camera(view.rotate_about(centre, -swept.to_degrees()));
                }
                if !self.fixed_tilt {
                    map.set_camera(
                        map.view()
                            .tilt_by(-(to[1] - from[1]) / scale * feel.tilt_rate),
                    );
                }
            }
            (_, 0 | 1) => match self.pair {
                Pair::Undecided(starts) => {
                    let now_at = [self.down[0].1, self.down[1].1];
                    let d = [sub(now_at[0], starts[0]), sub(now_at[1], starts[1])];
                    let moved = d.map(|d| d[0].hypot(d[1]));
                    let (lead, rest) = if moved[0] >= moved[1] { (0, 1) } else { (1, 0) };
                    if moved[lead] < feel.tilt_slop * scale {
                        return false;
                    }
                    let upright = |d: [f64; 2]| d[1].abs() >= 2.0 * d[0].abs();
                    if !self.fixed_tilt
                        && upright(d[lead])
                        && moved[rest] < TILT_MIN * scale
                        && moved[lead] < feel.tilt_wait * scale
                    {
                        return false;
                    }
                    let vertical = !self.fixed_tilt
                        && d[0][1] * d[1][1] > 0.0
                        && d.iter()
                            .all(|&d| d[1].abs() >= TILT_MIN * scale && upright(d));
                    if vertical {
                        self.pair = Pair::Tilt;
                        let by = -(d[0][1] + d[1][1]) / scale * feel.tilt_rate / 2.0;
                        map.set_camera(map.view().tilt_by(by));
                    } else {
                        self.pair = Pair::Free;
                        two_fingers(map, starts, now_at, self.fixed_bearing);
                    }
                }
                Pair::Tilt => {
                    map.set_camera(
                        map.view()
                            .tilt_by(-(to[1] - from[1]) / scale * feel.tilt_rate / 2.0),
                    );
                }
                Pair::Free => {
                    let other = self.down[1 - at].1;
                    let (mut before, mut after) = ([other; 2], [other; 2]);
                    (before[at], after[at]) = (from, to);
                    two_fingers(map, before, after, self.fixed_bearing);
                }
            },
            _ => return false,
        }
        true
    }

    // Follows a pointer without moving the camera, so that a press that strays is no tap.
    pub(crate) fn track(&mut self, pointer: u32, to: [f64; 2], scale: f64, feel: &Feel) {
        if let Some(at) = self.down.iter().position(|&(i, _)| i == pointer) {
            self.down[at].1 = to;
            self.stray(pointer, to, scale, feel);
        }
    }

    fn stray(&mut self, pointer: u32, to: [f64; 2], scale: f64, feel: &Feel) {
        if self
            .press
            .as_ref()
            .is_some_and(|p| p.pointer == pointer && distance(p.at, to) >= feel.tap_slop * scale)
        {
            self.press = None;
        }
    }

    pub(crate) fn release(
        &mut self,
        pointer: u32,
        at: [f64; 2],
        now: f64,
        scale: f64,
        feel: &Feel,
    ) -> Lift {
        let Some(i) = self.down.iter().position(|&(p, _)| p == pointer) else {
            return Lift::Rest;
        };
        let panning = self.down.len() == 1 && !self.turning;
        self.down.remove(i);
        if self.down.len() < 2 {
            self.pair = Pair::Free;
        }
        let tap = match &self.press {
            Some(p) if p.pointer == pointer => self.press.take(),
            _ => None,
        }
        .filter(|p| now - p.time <= feel.tap_time && distance(p.at, at) < feel.tap_slop * scale);
        let trail = std::mem::take(&mut self.trail);
        if let Some(p) = tap {
            return Lift::Tap { pressed: p.time };
        }
        let recent = &trail[trail.partition_point(|&(t, _, _)| t < now - feel.fling_window)..];
        let (Some(&(t0, p0, _)), Some(&(t1, p1, _))) = (recent.first(), recent.last()) else {
            return Lift::Rest;
        };
        if !panning || self.pinched || t1 <= t0 {
            return Lift::Rest;
        }
        let glide = recent.windows(2).fold([0.0; 2], |sum, w| {
            let (a, b) = (w[0].2, w[1].2);
            let east = (b.lon - a.lon + 540.0).rem_euclid(360.0) - 180.0;
            let north = b.lat - a.lat;
            [
                sum[0] + east * ((a.lat + b.lat) / 2.0).to_radians().cos(),
                sum[1] + north,
            ]
        });
        Lift::Fling {
            speed: distance(p0, p1) / (t1 - t0) / scale,
            glide: glide.map(|d| d / (t1 - t0)),
        }
    }

    pub(crate) fn cancel(&mut self, pointer: u32) {
        self.down.retain(|&(i, _)| i != pointer);
        if self.down.len() < 2 {
            self.pair = Pair::Free;
        }
        if self.press.as_ref().is_some_and(|p| p.pointer == pointer) {
            self.press = None;
        }
        self.trail.clear();
    }

    pub(crate) fn map_tap(
        &mut self,
        at: [f64; 2],
        pressed: f64,
        now: f64,
        scale: f64,
        feel: &Feel,
    ) -> bool {
        match self.map_tap.take() {
            Some((t, p))
                if pressed - t <= feel.double_tap_time
                    && distance(p, at) <= feel.double_tap_reach * scale =>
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

    pub(crate) fn wheel(map: &mut Map, at: [f64; 2], by: f64, pinch: bool, feel: &Feel) -> bool {
        let by = -by
            * if pinch {
                feel.trackpad_zoom_rate
            } else {
                feel.wheel_zoom_rate
            };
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
        if !self.fixed_bearing {
            map.set_camera(map.view().rotate_about(at, r0 - rotation));
        }
        true
    }
}

fn two_fingers(map: &mut Map, before: [[f64; 2]; 2], after: [[f64; 2]; 2], fixed_bearing: bool) {
    let (m0, m1) = (mid(before[0], before[1]), mid(after[0], after[1]));
    let (d0, d1) = (sub(before[0], before[1]), sub(after[0], after[1]));
    map.set_camera(map.view().pan(m0, m1));
    let (l0, l1) = (d0[0].hypot(d0[1]), d1[0].hypot(d1[1]));
    if l0 > 0.0 && l1 > 0.0 {
        map.set_camera(map.view().zoom_about(m1, (l1 / l0).log2()));
    }
    if !fixed_bearing {
        let swept = turn(angle(d0), angle(d1));
        map.set_camera(map.view().rotate_about(m1, -swept.to_degrees()));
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
