use std::collections::{HashMap, HashSet};

use tessera::LinePoint;

use crate::camera::View;
use crate::globe::{EARTH_RADIUS_M, MAX_LAT, lon_lat, point, world_x, world_y};
use crate::gpu::{
    CLASSES, DrawCall, DrawUniform, Geometry, Gpu, Lines, Mesh, ModelMesh, Paints, Palette, Pipe,
    Rows, Sprite, Table, TableKind,
};
use crate::model::{self, ModelData};
use crate::pins::{Pins, sprite};
use crate::smoothstep;
use crate::vec::Vec3;

const GLIDE: f64 = 0.5;
const TAP: f64 = 44.0;
const RING: u32 = 96;
const HALF: i64 = 1 << 15;
const MOST: usize = CLASSES;
const SIZE_ONE: u8 = tessera::SIZE_ONE;

// One of the app's own things on the map; it never groups, and draws above pins and bubbles.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub id: String,
    pub lon: f64,
    pub lat: f64,
    pub shape: MarkerShape,
    // An image's width, or a model's widest side, in points or `metres`; `None`: its own size.
    pub size: Option<f64>,
    pub metres: bool,
    // Degrees clockwise from north.
    pub heading: f64,
    // A new place is reached in a short glide; otherwise at once.
    pub glides: bool,
    // What assistive technology reads for it.
    pub accessibility_label: Option<String>,
}

// Colours are sRGB with straight alpha.
#[derive(Clone, Debug, PartialEq)]
pub enum MarkerShape {
    // An image of the image set, by name.
    Image(String),
    // A model the app handed over, by name.
    Model(String),
    // A circle on the ground: radius in metres, outline width in points.
    Circle {
        radius: f64,
        fill: [u8; 4],
        outline: [u8; 4],
        outline_width: f64,
    },
}

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum MarkerError {
    #[error("two markers have the id {0:?}")]
    SameId(String),
    #[error("marker {0:?}: the place is not a finite longitude and a latitude within ±90")]
    Place(String),
    #[error(
        "marker {0:?}: the size, heading, radius or outline width is not a finite number of the right sign"
    )]
    Number(String),
    #[error("marker {id:?} names image {name:?}, which is not in the images; it is not drawn")]
    NoImage { id: String, name: String },
    #[error("marker {id:?} names model {name:?}, which is not in the models; it is not drawn")]
    NoModel { id: String, name: String },
    #[error("model {name:?}: {why}")]
    Model { name: String, why: String },
    #[error("there are more than 256 circle or model markers")]
    TooMany,
    #[error("marker {0:?}: the circle reaches past a quarter of the world")]
    TooWide(String),
}

#[derive(Clone, Copy)]
struct Placed {
    place: Vec3,
    heading: f64,
}

struct Glide {
    from: Placed,
    start: Option<f64>,
}

struct Circle {
    marker: usize,
    mesh: Mesh,
    lines: Lines,
    origin: [u32; 4],
}

enum Hit {
    Rect([f64; 4]),
    Ground { place: Vec3, radius: f64 },
}

struct Model {
    mesh: ModelMesh,
    width: f64,
}

pub(crate) struct Markers {
    markers: Vec<Marker>,
    glides: HashMap<String, Glide>,
    models: HashMap<String, Model>,
    circles: Vec<Circle>,
    rows: Option<(Rows, Vec<(DrawUniform, String)>)>,
    fills: Option<Table>,
    paints: Option<Table>,
    tints: Option<Table>,
    stale: bool,
    hits: Vec<(Hit, usize)>,
    blocks: Vec<[f64; 4]>,
    shown: Vec<(usize, [f64; 4])>,
    reports: Vec<MarkerError>,
}

impl Markers {
    pub(crate) fn new() -> Markers {
        Markers {
            markers: Vec::new(),
            glides: HashMap::new(),
            models: HashMap::new(),
            circles: Vec::new(),
            rows: None,
            fills: None,
            paints: None,
            tints: None,
            stale: false,
            hits: Vec::new(),
            blocks: Vec::new(),
            shown: Vec::new(),
            reports: Vec::new(),
        }
    }

    // The whole set; a refused set keeps the one before. A marker named again at a new place glides if it says so.
    pub(crate) fn set_markers(
        &mut self,
        markers: Vec<Marker>,
        pins: &Pins,
    ) -> Result<(), MarkerError> {
        let mut ids = HashSet::with_capacity(markers.len());
        let mut counted = 0;
        for m in &markers {
            if !(m.lon.is_finite() && m.lat.is_finite() && m.lat.abs() <= 90.0) {
                return Err(MarkerError::Place(m.id.clone()));
            }
            let positive = |v: f64| v.is_finite() && v > 0.0;
            let numbers = m.heading.is_finite()
                && m.size.is_none_or(positive)
                && match m.shape {
                    MarkerShape::Circle {
                        radius,
                        outline_width,
                        ..
                    } => positive(radius) && outline_width.is_finite() && outline_width >= 0.0,
                    _ => true,
                };
            if !numbers {
                return Err(MarkerError::Number(m.id.clone()));
            }
            if !ids.insert(m.id.as_str()) {
                return Err(MarkerError::SameId(m.id.clone()));
            }
            counted += usize::from(!matches!(m.shape, MarkerShape::Image(_)));
        }
        if counted > MOST {
            return Err(MarkerError::TooMany);
        }
        let old: HashMap<&str, Placed> = self
            .markers
            .iter()
            .map(|m| (m.id.as_str(), self.placed(m)))
            .collect();
        let mut glides = HashMap::new();
        for m in markers.iter().filter(|m| m.glides) {
            let Some(&from) = old.get(m.id.as_str()) else {
                continue;
            };
            if from.place != place_of(m) || from.heading != m.heading {
                glides.insert(m.id.clone(), Glide { from, start: None });
            }
        }
        self.glides = glides;
        self.markers = markers;
        self.stale = true;
        self.check(pins);
        Ok(())
    }

    // The whole set of models by name, binary glTF; one that cannot be read is reported and left out.
    pub(crate) fn set_models(&mut self, gpu: &Gpu, models: Vec<(String, Vec<u8>)>, pins: &Pins) {
        self.models.clear();
        for (name, bytes) in models {
            match model::read(&bytes, gpu.format().is_srgb()) {
                Ok(data) => {
                    let width = width(&data);
                    self.models.insert(
                        name,
                        Model {
                            mesh: gpu.model(&data),
                            width,
                        },
                    );
                }
                Err(e) => self.reports.push(MarkerError::Model {
                    name,
                    why: e.to_string(),
                }),
            }
        }
        self.stale = true;
        self.check(pins);
    }

    // Names the image set or the models lack, reported for the set now held.
    pub(crate) fn check(&mut self, pins: &Pins) {
        for m in &self.markers {
            match &m.shape {
                MarkerShape::Image(name) if pins.image(name).is_none() => {
                    self.reports.push(MarkerError::NoImage {
                        id: m.id.clone(),
                        name: name.clone(),
                    })
                }
                MarkerShape::Model(name) if !self.models.contains_key(name) => {
                    self.reports.push(MarkerError::NoModel {
                        id: m.id.clone(),
                        name: name.clone(),
                    })
                }
                _ => {}
            }
        }
    }

    pub(crate) fn reports(&mut self) -> Vec<MarkerError> {
        std::mem::take(&mut self.reports)
    }

    // Model markers are on screen, to be lit and cast shadows with the raised layers.
    pub(crate) fn raised(&self) -> bool {
        self.rows.is_some()
    }

    pub(crate) fn busy(&self) -> bool {
        !self.glides.is_empty()
    }

    // Screen boxes of image and model markers the last frame drew, for labels to give way.
    pub(crate) fn blocks(&self) -> &[[f64; 4]] {
        &self.blocks
    }

    // Markers the last frame showed on screen, with their boxes in device pixels.
    pub(crate) fn shown(&self) -> impl Iterator<Item = (&Marker, [f64; 4])> {
        self.shown.iter().map(|&(i, rect)| (&self.markers[i], rect))
    }

    // Topmost first; a circle is hit inside its radius on the ground.
    pub(crate) fn pick(&self, view: &View, at: [f64; 2]) -> Option<String> {
        let ground = view
            .unproject(at)
            .map(|(lon, lat)| point(lon.to_radians(), lat.to_radians()));
        self.hits
            .iter()
            .rev()
            .find(|(hit, _)| match *hit {
                Hit::Rect([x0, y0, x1, y1]) => {
                    (x0..=x1).contains(&at[0]) && (y0..=y1).contains(&at[1])
                }
                Hit::Ground { place, radius } => {
                    ground.is_some_and(|g| g.dot(place).clamp(-1.0, 1.0).acos() <= radius)
                }
            })
            .map(|&(_, i)| self.markers[i].id.clone())
    }

    // Steps the glides, rebuilds what changed, and returns the image sprites, drawn over the pins.
    pub(crate) fn frame(&mut self, gpu: &Gpu, pins: &Pins, view: &View, now: f64) -> Vec<Sprite> {
        let gliding = !self.glides.is_empty();
        for glide in self.glides.values_mut() {
            glide.start.get_or_insert(now);
        }
        let placed: Vec<Placed> = self
            .markers
            .iter()
            .map(|m| self.placed_at(m, now))
            .collect();
        self.glides
            .retain(|_, g| g.start.is_some_and(|start| now - start < GLIDE));
        if self.stale || gliding {
            self.build(gpu, &placed);
            self.stale = false;
        }
        let scale = view.scale();
        let bearing = view.camera().bearing;
        let tap = TAP * scale;
        let (mut sprites, mut rows) = (Vec::new(), Vec::new());
        self.hits.clear();
        self.blocks.clear();
        self.shown.clear();
        let [w, h] = view.size();
        for (i, (m, p)) in self.markers.iter().zip(&placed).enumerate() {
            let (lon, lat) = lon_lat(p.place);
            let Some(at) = view.project(lon, lat) else {
                continue;
            };
            match &m.shape {
                MarkerShape::Circle { radius, .. } => {
                    let r = radius * metre_pixels(view, lon, lat);
                    self.shown
                        .push((i, [at[0] - r, at[1] - r, at[0] + r, at[1] + r]));
                    self.hits.push((
                        Hit::Ground {
                            place: p.place,
                            radius: radius / EARTH_RADIUS_M,
                        },
                        i,
                    ));
                }
                MarkerShape::Image(name) => {
                    let Some((size, anchor, rect)) = pins.image(name) else {
                        continue;
                    };
                    let width = match m.size {
                        None => f64::from(size[0]),
                        Some(s) if m.metres => s * metre_pixels(view, lon, lat),
                        Some(s) => s * scale,
                    };
                    let k = width / f64::from(size[0].max(1));
                    let wh = [f64::from(size[0]) * k, f64::from(size[1]) * k];
                    let pivot = [0, 1].map(|n| f64::from(anchor[n]) * wh[n]);
                    let corner = [at[0] - pivot[0], at[1] - pivot[1]];
                    let turn = (m.heading - bearing).to_radians();
                    sprites.push(Sprite {
                        size: wh.map(|v| v as f32),
                        turn: [turn.cos() as f32, turn.sin() as f32],
                        pivot: pivot.map(|v| v as f32),
                        ..sprite(corner.map(|v| v as f32), [0, 0], rect, 1.0, 0)
                    });
                    let half = [wh[0].max(tap) / 2.0, wh[1].max(tap) / 2.0];
                    let mid = [corner[0] + wh[0] / 2.0, corner[1] + wh[1] / 2.0];
                    let rect = [corner[0], corner[1], corner[0] + wh[0], corner[1] + wh[1]];
                    self.blocks.push(rect);
                    self.shown.push((i, rect));
                    self.hits.push((
                        Hit::Rect([
                            mid[0] - half[0],
                            mid[1] - half[1],
                            mid[0] + half[0],
                            mid[1] + half[1],
                        ]),
                        i,
                    ));
                }
                MarkerShape::Model(name) => {
                    let Some(model) = self.models.get(name) else {
                        continue;
                    };
                    let per_metre = metre_pixels(view, lon, lat);
                    let metres = match m.size {
                        None => model.width,
                        Some(s) if m.metres => s,
                        Some(s) => s * scale / per_metre,
                    };
                    let half = (metres * per_metre).max(tap) / 2.0;
                    let rect = [at[0] - half, at[1] - 2.0 * half, at[0] + half, at[1]];
                    self.blocks.push(rect);
                    self.shown.push((i, rect));
                    self.hits.push((Hit::Rect(rect), i));
                    let turn = (m.heading.rem_euclid(360.0) / 360.0 * 65_536.0) as u32 as u16;
                    let row = tessera::ModelRow {
                        at: [0, 0],
                        turn,
                        model: rows.len() as u8,
                        size: SIZE_ONE,
                    };
                    let uniform = DrawUniform {
                        origin: [world_x(lon), world_y(lat), 1, 0],
                        cap: [(metres / model.width) as f32, 0.0, 0.0, 0.0],
                        clip: [0.0; 4],
                    };
                    rows.push((row, (uniform, name.clone())));
                }
            }
        }
        self.shown
            .retain(|(_, r)| r[2] > 0.0 && r[0] < w && r[3] > 0.0 && r[1] < h);
        self.rows = match rows.is_empty() {
            true => None,
            false => {
                let (rows, uniforms): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
                Some((gpu.rows(&rows), uniforms))
            }
        };
        if let Some(paints) = &self.paints {
            let mut rows: Box<Paints> = Box::new([[[0.0; 4]; 3]; CLASSES]);
            for (class, c) in self.circles.iter().enumerate() {
                if let MarkerShape::Circle {
                    outline,
                    outline_width,
                    ..
                } = &self.markers[c.marker].shape
                {
                    let [r, g, b, _] = gpu.colour_bytes(*outline);
                    let half = (outline_width * scale / 2.0) as f32;
                    rows[class] = [[r, g, b, 0.0], [0.0; 4], [half, 1.0, 0.0, 0.0]];
                }
            }
            gpu.write(paints, &rows[..]);
        }
        sprites
    }

    // Circles, drawn over the flat layers.
    pub(crate) fn circles<'a>(&'a self, out: &mut Vec<DrawCall<'a>>) {
        let (Some(fills), Some(paints)) = (&self.fills, &self.paints) else {
            return;
        };
        for c in &self.circles {
            let uniform = DrawUniform {
                origin: c.origin,
                ..DrawUniform::default()
            };
            out.push(DrawCall {
                pipe: Pipe::Mark,
                paint: Some(&fills.group),
                geometry: Geometry::Mesh(&c.mesh),
                uniform,
            });
            for run in &c.lines.runs {
                out.push(DrawCall {
                    pipe: Pipe::Line,
                    paint: Some(&paints.group),
                    geometry: Geometry::Run(&c.lines, *run),
                    uniform,
                });
            }
        }
    }

    // Models, drawn and lit with the raised layers.
    pub(crate) fn models<'a>(&'a self, out: &mut Vec<DrawCall<'a>>) {
        let (Some((rows, uniforms)), Some(tints)) = (&self.rows, &self.tints) else {
            return;
        };
        for (run, (uniform, name)) in rows.runs.iter().zip(uniforms) {
            let Some(model) = self.models.get(name) else {
                continue;
            };
            out.push(DrawCall {
                pipe: Pipe::Model,
                paint: Some(&tints.group),
                geometry: Geometry::Model(&model.mesh, rows, *run),
                uniform: *uniform,
            });
        }
    }

    fn build(&mut self, gpu: &Gpu, placed: &[Placed]) {
        self.paints
            .get_or_insert_with(|| gpu.table(TableKind::Paints));
        let fills = self
            .fills
            .get_or_insert_with(|| gpu.table(TableKind::Palette));
        let tints = self
            .tints
            .get_or_insert_with(|| gpu.table(TableKind::Palette));
        gpu.write(tints, &[[1.0f32; 4]; CLASSES][..]);
        let mut colours: Box<Palette> = Box::new([[0.0; 4]; CLASSES]);
        let mut circles = Vec::new();
        for (i, (m, p)) in self.markers.iter().zip(placed).enumerate() {
            let MarkerShape::Circle { radius, fill, .. } = &m.shape else {
                continue;
            };
            let class = circles.len();
            match circle(gpu, i, p.place, radius / EARTH_RADIUS_M, class as u32) {
                Some(c) => {
                    colours[class] = gpu.colour_bytes(*fill);
                    circles.push(c);
                }
                None => self.reports.push(MarkerError::TooWide(m.id.clone())),
            }
        }
        gpu.write(fills, &colours[..]);
        self.circles = circles;
    }

    fn placed(&self, m: &Marker) -> Placed {
        Placed {
            place: place_of(m),
            heading: m.heading,
        }
    }

    fn placed_at(&self, m: &Marker, now: f64) -> Placed {
        let to = self.placed(m);
        let Some(Glide {
            from,
            start: Some(start),
        }) = self.glides.get(&m.id)
        else {
            return to;
        };
        let t = smoothstep((now - start) / GLIDE);
        let turn = (to.heading - from.heading + 540.0).rem_euclid(360.0) - 180.0;
        Placed {
            place: slerp(from.place, to.place, t),
            heading: from.heading + turn * t,
        }
    }
}

fn place_of(m: &Marker) -> Vec3 {
    point(
        m.lon.to_radians(),
        m.lat.clamp(-MAX_LAT, MAX_LAT).to_radians(),
    )
}

// Device pixels per metre on the ground at a place, along east, or along north near a pole.
fn metre_pixels(view: &View, lon: f64, lat: f64) -> f64 {
    const STEP_M: f64 = 10.0;
    let Some(a) = view.project(lon, lat) else {
        return 0.0;
    };
    let east = (STEP_M / (EARTH_RADIUS_M * lat.to_radians().cos().max(1e-6))).to_degrees();
    let north = (STEP_M / EARTH_RADIUS_M).to_degrees();
    [(lon + east, lat), (lon, (lat + north).min(90.0))]
        .iter()
        .filter_map(|&(lon, lat)| view.project(lon, lat))
        .map(|b| (b[0] - a[0]).hypot(b[1] - a[1]) / STEP_M)
        .fold(0.0, f64::max)
}

// A model's widest side across the ground, in its own metres.
fn width(data: &ModelData) -> f64 {
    let (lo, hi) = data.vertices.iter().fold(
        ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]),
        |(lo, hi), v| {
            let p = [v.position[0], v.position[2]];
            (
                [lo[0].min(p[0]), lo[1].min(p[1])],
                [hi[0].max(p[0]), hi[1].max(p[1])],
            )
        },
    );
    let w = f64::from((hi[0] - lo[0]).max(hi[1] - lo[1]));
    if w.is_finite() && w > 0.0 { w } else { 1.0 }
}

// A fan and its outline in a frame centred on the circle, whose steps are as fine as its size allows.
fn circle(gpu: &Gpu, marker: usize, centre: Vec3, radius: f64, class: u32) -> Option<Circle> {
    let (lon, lat) = lon_lat(centre);
    let (cx, cy) = (i64::from(world_x(lon)), i64::from(world_y(lat)));
    let north = Vec3::new(0.0, 0.0, 1.0);
    let east = cross(north, centre);
    let east = match east.length() > 1e-9 {
        true => east.normalised(),
        false => Vec3::new(0.0, 1.0, 0.0),
    };
    let up = cross(centre, east);
    let (s, c) = radius.sin_cos();
    let ring: Vec<(i64, i64)> = (0..RING)
        .map(|k| {
            let a = f64::from(k) / f64::from(RING) * std::f64::consts::TAU;
            let p = centre * c + (east * a.sin() + up * a.cos()) * s;
            let (lon, lat) = lon_lat(p);
            let dx = (i64::from(world_x(lon)) - cx + (1 << 31)).rem_euclid(1 << 32) - (1 << 31);
            let dy = i64::from(world_y(lat.clamp(-MAX_LAT, MAX_LAT))) - cy;
            (dx, dy)
        })
        .collect();
    let reach = ring
        .iter()
        .fold(0i64, |r, &(dx, dy)| r.max(dx.abs()).max(dy.abs() * 2));
    let shift = (1..=19u32).find(|&s| reach >> s < HALF - 2)?;
    let at = |(dx, dy): (i64, i64)| {
        [
            (HALF + (dx >> shift)) as u16,
            (HALF + (dy >> (shift - 1))) as u16,
        ]
    };
    let mut corners = vec![[HALF as u16; 2]];
    corners.extend(ring.iter().map(|&d| at(d)));
    let classes = vec![class; corners.len()];
    let indices: Vec<u32> = (1..=RING).flat_map(|k| [0, k, k % RING + 1]).collect();
    let points: Vec<LinePoint> = (0..=RING + 1)
        .map(|k| LinePoint {
            at: at(ring[(k % RING) as usize]),
            along: 0,
            class: class as u8,
            end: match k {
                0 => 1,
                k if k == RING + 1 => 2,
                _ => 0,
            },
            level: 0,
        })
        .collect();
    let origin = [
        (cx - (HALF << shift)) as u32,
        (cy - (HALF << (shift - 1))) as u32,
        shift,
        shift - 1,
    ];
    Some(Circle {
        marker,
        mesh: gpu.mesh(&corners, &classes, &indices),
        lines: gpu.lines(&points),
        origin,
    })
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

fn slerp(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    let angle = a.dot(b).clamp(-1.0, 1.0).acos();
    if angle < 1e-9 {
        return a;
    }
    let s = angle.sin();
    (a * (((1.0 - t) * angle).sin() / s) + b * ((t * angle).sin() / s)).normalised()
}
