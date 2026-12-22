use std::collections::{HashMap, HashSet};

use crate::camera::View;
use crate::feel::{Ease, Feel, at_zoom};
use crate::globe::{MAX_LAT, world_x, world_y};
use crate::gpu::{DrawCall, DrawUniform, Geometry, GlowRow, GlowRows, Gpu, Pipe};

// A small point of light that faces the screen; where glows overlap they are stronger. It takes no room and no taps.
#[derive(Clone, Debug, PartialEq)]
pub struct Glow {
    pub id: String,
    pub lon: f64,
    pub lat: f64,
    // sRGB with straight alpha.
    pub colour: [u8; 4],
    // Its width in points, times the glow scale at the camera's zoom.
    pub size: f64,
    // 0 to 1.
    pub brightness: f64,
}

// Times a glow's size at a camera zoom; between stops it runs straight, and past the ends it holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlowStop {
    pub zoom: f64,
    pub scale: f64,
}

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum GlowError {
    #[error("two glows have the id {0:?}")]
    SameId(String),
    #[error("glow {0:?}: the place is not a finite longitude and a latitude within ±90")]
    Place(String),
    #[error(
        "glow {0:?}: the size is not a finite number above 0, or the brightness is not within 0 to 1"
    )]
    Number(String),
    #[error("the glow scale is not stops rising in zoom, each at least 0")]
    Scale,
}

pub(crate) struct Glows {
    time: f64,
    ease: Ease,
    now: f64,
    fading: bool,
    start: Option<f64>,
    scale: Vec<GlowStop>,
    // Each glow's row; one the app left out stays, fading to 0, until the set after its fade.
    ids: HashMap<String, usize>,
    rows: Vec<GlowRow>,
    held: Option<GlowRows>,
}

impl Glows {
    pub(crate) fn new() -> Glows {
        Glows {
            time: Feel::default().glow_fade,
            ease: Ease::default(),
            now: 0.0,
            fading: false,
            start: None,
            scale: Vec::new(),
            ids: HashMap::new(),
            rows: Vec::new(),
            held: None,
        }
    }

    pub(crate) fn set_feel(&mut self, feel: &Feel, transition: Ease) {
        self.time = transition.time(feel.glow_fade);
        self.ease = transition;
    }

    pub(crate) fn set_scale(&mut self, stops: Vec<GlowStop>) -> Result<(), GlowError> {
        let valid = |s: &GlowStop| s.zoom.is_finite() && s.scale.is_finite() && s.scale >= 0.0;
        let rising = stops.windows(2).all(|w| w[0].zoom < w[1].zoom);
        if !(stops.iter().all(valid) && rising) {
            return Err(GlowError::Scale);
        }
        self.scale = stops;
        Ok(())
    }

    // The whole set; a refused set keeps the one before. A glow that is not in a set counts as one of brightness 0.
    pub(crate) fn set_glows(&mut self, gpu: &Gpu, glows: Vec<Glow>) -> Result<(), GlowError> {
        let mut named = HashSet::with_capacity(glows.len());
        for g in &glows {
            if !(g.lon.is_finite() && g.lat.is_finite() && g.lat.abs() <= 90.0) {
                return Err(GlowError::Place(g.id.clone()));
            }
            if !(g.size.is_finite() && g.size > 0.0 && (0.0..=1.0).contains(&g.brightness)) {
                return Err(GlowError::Number(g.id.clone()));
            }
            if !named.insert(g.id.as_str()) {
                return Err(GlowError::SameId(g.id.clone()));
            }
        }
        let target = |id: &str| {
            self.ids
                .get(id)
                .map_or(0.0, |&i| self.rows[i].brightness[1])
        };
        let changed = glows.iter().any(|g| target(&g.id) != g.brightness as f32)
            || (self.ids.keys()).any(|id| !named.contains(id.as_str()) && target(id) != 0.0);
        let progress = self.progress(self.now);
        if changed {
            self.start = self.fading.then_some(self.now);
            self.fading = self.time > 0.0;
        }
        let from = |row: &GlowRow| match (changed, row.brightness) {
            (true, [from, to]) => (from + (to - from) * progress).max(0.0),
            (false, [from, _]) => from,
        };

        let mut before = std::mem::take(&mut self.ids);
        let old = std::mem::take(&mut self.rows);
        for g in glows {
            let from = before.remove(&g.id).map_or(0.0, |i| from(&old[i]));
            self.rows.push(GlowRow {
                at: [world_x(g.lon), world_y(g.lat.clamp(-MAX_LAT, MAX_LAT))],
                colour: gpu.colour_bytes(g.colour),
                size: g.size as f32,
                brightness: [from, g.brightness as f32],
            });
            self.ids.insert(g.id, self.rows.len() - 1);
        }
        if self.fading {
            for (id, i) in before {
                let from = from(&old[i]);
                if from > 0.0 {
                    self.rows.push(GlowRow {
                        brightness: [from, 0.0],
                        ..old[i]
                    });
                    self.ids.insert(id, self.rows.len() - 1);
                }
            }
        }
        self.held = gpu.glows(self.held.take(), &self.rows);
        Ok(())
    }

    pub(crate) fn busy(&self) -> bool {
        self.fading
    }

    pub(crate) fn frame(&mut self, now: f64) {
        self.now = now;
        if self.fading && now - *self.start.get_or_insert(now) >= self.time {
            self.fading = false;
        }
    }

    pub(crate) fn draw<'a>(
        &'a self,
        view: &View,
        light: f32,
        gamma: f32,
        out: &mut Vec<DrawCall<'a>>,
    ) {
        let scale = at_zoom(&self.scale, view.camera().zoom, |s| [s.zoom, s.scale]).unwrap_or(1.0);
        if let Some(rows) = &self.held
            && scale > 0.0
        {
            out.push(DrawCall {
                pipe: Pipe::Glows,
                paint: None,
                geometry: Geometry::Glows(rows),
                uniform: DrawUniform {
                    cap: [
                        (scale * view.scale()) as f32,
                        self.progress(self.now),
                        gamma,
                        light,
                    ],
                    ..DrawUniform::default()
                },
            });
        }
    }

    fn progress(&self, now: f64) -> f32 {
        match (self.fading, self.start) {
            (false, _) => 1.0,
            (true, None) => 0.0,
            (true, Some(start)) => self.ease.progress(now - start, self.time, 0.0) as f32,
        }
    }
}
