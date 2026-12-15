use mosaic::{Camera, Feel, Limits, Tilts, View, points};

// What a view shows from a camera, with or without a GPU: screen points to places and back, and fitting.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    view: View,
    limits: Limits,
    scale: f64,
}

impl Sight {
    // `size` in device pixels, `scale` in device pixels per point; limits that are not valid are none.
    pub fn new(camera: Camera, limits: Limits, size: [u32; 2], scale: f32) -> Sight {
        let limits = match limits.is_valid() {
            true => limits,
            false => Limits::default(),
        };
        let scale = points(scale);
        Sight {
            view: View::new(camera, size[0], size[1], scale, limits),
            limits,
            scale: f64::from(scale),
        }
    }

    // The view as drawn; only what `camera_for` finds is held to `limits`.
    pub(crate) fn of(view: View, limits: Limits, scale: f64) -> Sight {
        Sight {
            view,
            limits,
            scale,
        }
    }

    // In points from the top left; `None` off the globe.
    pub fn place_at(&self, at: [f64; 2]) -> Option<(f64, f64)> {
        self.view.unproject(at.map(|v| v * self.scale))
    }

    // In points from the top left; `None` behind the globe or the eye.
    pub fn point_of(&self, lon: f64, lat: f64) -> Option<[f64; 2]> {
        let at = self.view.project(lon, lat)?;
        Some(at.map(|v| v / self.scale))
    }

    // The camera showing every place inside the view less `padding` (top, left, bottom, right points); `None` without places or room.
    pub fn camera_for(
        &self,
        places: &[(f64, f64)],
        padding: [f64; 4],
        bearing: Option<f64>,
        tilt: Option<f64>,
    ) -> Option<Camera> {
        if !places.iter().all(|p| p.0.is_finite() && p.1.is_finite()) {
            return None;
        }
        let now = self.view.camera();
        self.view.within(self.limits).fit(
            places,
            padding.map(|v| v * self.scale),
            bearing.unwrap_or(now.bearing),
            tilt.unwrap_or(now.tilt),
        )
    }
}

// The most tilt by zoom of a feel written as `Feel` writes one; the default feel's when the numbers are refused.
pub fn max_tilt(feel: &[f64]) -> Tilts {
    Tilts::of(&Feel::from_numbers(feel).unwrap_or_default().max_tilt)
}
