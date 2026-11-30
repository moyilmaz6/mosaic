use std::collections::{HashMap, HashSet};

use crate::camera::View;
use crate::globe::{EARTH_RADIUS_M, MAX_LAT, lon_lat, point, world_x, world_y};
use crate::gpu::{
    CLASSES, DrawCall, DrawUniform, Geometry, Gpu, Mesh, ModelMesh, Palette, Pipe, Rows, Sprite,
    Table, TableKind,
};
use crate::model::{self, ModelData};
use crate::pins::{Pins, sprite};
use crate::smoothstep;
use crate::vec::Vec3;

const GLIDE: f64 = 1.0;
const TAP: f64 = 44.0;
const RING: u32 = 96;
const HALF: i64 = 1 << 15;
const MOST_MODELS: usize = CLASSES;
const MOST_CIRCLES: usize = CLASSES / 2;
const REBUILD: f64 = 0.02;
const SIZE_ONE: u8 = tessera::SIZE_ONE;

// One of the app's own things on the map; it never groups, and draws above pins and bubbles.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub id: String,
    pub lon: f64,
    pub lat: f64,
    pub shape: MarkerShape,
    // An image's width, or a model's widest side, in points or `metres`; `None`: its own size. In metres an image
    // lies on the ground and a model stands on it; in points both face the screen.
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

impl MarkerShape {
    // The image's or the model's name; a circle has none.
    pub fn name(&self) -> Option<&str> {
        match self {
            MarkerShape::Image(name) | MarkerShape::Model(name) => Some(name),
            MarkerShape::Circle { .. } => None,
        }
    }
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
    #[error("there are more than 128 circle markers or more than 256 model markers")]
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
    origin: [u32; 4],
    // The outline's width on the ground, in metres, the mesh was built for.
    outline_m: f64,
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
        let (mut circles, mut models) = (0, 0);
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
            match m.shape {
                MarkerShape::Circle { .. } => circles += 1,
                MarkerShape::Model(_) => models += 1,
                MarkerShape::Image(_) => {}
            }
        }
        if circles > MOST_CIRCLES || models > MOST_MODELS {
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
        let widened = !self.stale
            && self.circles.iter().any(|c| {
                let width = outline_m(&self.markers[c.marker], placed[c.marker], view);
                (width - c.outline_m).abs() > REBUILD * width.max(c.outline_m)
            });
        if self.stale || gliding || widened {
            self.build(gpu, &placed, view);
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
                    let wide = f64::from(size[0].max(1));
                    let (sin, cos) = p.heading.to_radians().sin_cos();
                    let axes = match m.size {
                        Some(s) if m.metres => {
                            let Some((east, north)) = ground_axes(view, lon, lat) else {
                                continue;
                            };
                            let k = s / wide;
                            let right = [0, 1].map(|n| (east[n] * cos - north[n] * sin) * k);
                            let down = [0, 1].map(|n| -(east[n] * sin + north[n] * cos) * k);
                            [right[0], right[1], down[0], down[1]]
                        }
                        size => {
                            let k = size.map_or(1.0, |s| s * scale / wide);
                            let (sin, cos) = (p.heading - bearing).to_radians().sin_cos();
                            [cos * k, sin * k, -sin * k, cos * k]
                        }
                    };
                    let wh = size.map(f64::from);
                    let pivot = [0, 1].map(|n| f64::from(anchor[n]) * wh[n]);
                    let on_screen = |[x, y]: [f64; 2]| {
                        let d = [x - pivot[0], y - pivot[1]];
                        [
                            at[0] + axes[0] * d[0] + axes[2] * d[1],
                            at[1] + axes[1] * d[0] + axes[3] * d[1],
                        ]
                    };
                    let corners = [[0.0, 0.0], [wh[0], 0.0], [0.0, wh[1]], wh].map(on_screen);
                    let bounds = corners.iter().fold(
                        [
                            f64::INFINITY,
                            f64::INFINITY,
                            f64::NEG_INFINITY,
                            f64::NEG_INFINITY,
                        ],
                        |r, c| {
                            [
                                r[0].min(c[0]),
                                r[1].min(c[1]),
                                r[2].max(c[0]),
                                r[3].max(c[1]),
                            ]
                        },
                    );
                    sprites.push(Sprite {
                        size: wh.map(|v| v as f32),
                        axes: axes.map(|v| v as f32),
                        pivot: pivot.map(|v| v as f32),
                        ..sprite(
                            [at[0] - pivot[0], at[1] - pivot[1]].map(|v| v as f32),
                            [0, 0],
                            rect,
                            1.0,
                            0,
                        )
                    });
                    let mid = [(bounds[0] + bounds[2]) / 2.0, (bounds[1] + bounds[3]) / 2.0];
                    let half = [
                        (bounds[2] - bounds[0]).max(tap) / 2.0,
                        (bounds[3] - bounds[1]).max(tap) / 2.0,
                    ];
                    self.blocks.push(bounds);
                    self.shown.push((i, bounds));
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
                    let turn = (p.heading.rem_euclid(360.0) / 360.0 * 65_536.0) as u32 as u16;
                    let row = tessera::ModelRow {
                        at: [0, 0],
                        turn,
                        model: rows.len() as u8,
                        size: SIZE_ONE,
                    };
                    let faces_screen = f32::from(u8::from(!m.metres));
                    let uniform = DrawUniform {
                        origin: [world_x(lon), world_y(lat), 1, 0],
                        cap: [(metres / model.width) as f32, faces_screen, 0.0, 0.0],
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
        sprites
    }

    // Circles with their outlines, drawn over the flat layers.
    pub(crate) fn circles<'a>(&'a self, out: &mut Vec<DrawCall<'a>>) {
        let Some(fills) = &self.fills else {
            return;
        };
        for c in &self.circles {
            out.push(DrawCall {
                pipe: Pipe::Mark,
                paint: Some(&fills.group),
                geometry: Geometry::Mesh(&c.mesh),
                uniform: DrawUniform {
                    origin: c.origin,
                    ..DrawUniform::default()
                },
            });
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

    fn build(&mut self, gpu: &Gpu, placed: &[Placed], view: &View) {
        let fills = self
            .fills
            .get_or_insert_with(|| gpu.table(TableKind::Palette));
        let tints = self
            .tints
            .get_or_insert_with(|| gpu.table(TableKind::Palette));
        gpu.write(tints, &[[1.0f32; 4]; CLASSES][..]);
        let mut colours: Box<Palette> = Box::new([[0.0; 4]; CLASSES]);
        let mut circles = Vec::new();
        for (i, (m, &p)) in self.markers.iter().zip(placed).enumerate() {
            let MarkerShape::Circle {
                radius,
                fill,
                outline,
                ..
            } = &m.shape
            else {
                continue;
            };
            let class = 2 * circles.len();
            let width = outline_m(m, p, view);
            let rings = [radius / EARTH_RADIUS_M, width / EARTH_RADIUS_M];
            match circle(gpu, i, p.place, rings, class as u32, width) {
                Some(c) => {
                    colours[class] = gpu.colour_bytes(*fill);
                    colours[class + 1] = gpu.colour_bytes(*outline);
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
    ground_axes(view, lon, lat).map_or(0.0, |(east, north)| {
        east[0].hypot(east[1]).max(north[0].hypot(north[1]))
    })
}

// Where a metre east and a metre north of a place go on screen, in device pixels; `None` out of sight.
fn ground_axes(view: &View, lon: f64, lat: f64) -> Option<([f64; 2], [f64; 2])> {
    const STEP_M: f64 = 10.0;
    let a = view.project(lon, lat)?;
    let east = (STEP_M / (EARTH_RADIUS_M * lat.to_radians().cos().max(1e-6))).to_degrees();
    let north = (STEP_M / EARTH_RADIUS_M).to_degrees();
    let along = |b: Option<[f64; 2]>, sign: f64| {
        b.map_or([0.0; 2], |b| [0, 1].map(|n| (b[n] - a[n]) * sign / STEP_M))
    };
    let north = match lat + north <= 90.0 {
        true => along(view.project(lon, lat + north), 1.0),
        false => along(view.project(lon, lat - north), -1.0),
    };
    Some((along(view.project(lon + east, lat), 1.0), north))
}

// A circle's outline width on the ground, in metres, at its place in this view; 0 out of sight.
fn outline_m(m: &Marker, p: Placed, view: &View) -> f64 {
    let MarkerShape::Circle { outline_width, .. } = m.shape else {
        return 0.0;
    };
    let (lon, lat) = lon_lat(p.place);
    match metre_pixels(view, lon, lat) {
        per_metre if per_metre > 0.0 => outline_width * view.scale() / per_metre,
        _ => 0.0,
    }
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

// A fan and, when it has a width, its outline ring across the circle's edge, in a frame centred on the circle whose
// steps are as fine as its size allows; `rings` are the radius and the outline's width in radians.
fn circle(
    gpu: &Gpu,
    marker: usize,
    centre: Vec3,
    rings: [f64; 2],
    class: u32,
    outline_m: f64,
) -> Option<Circle> {
    let [radius, width] = rings;
    let (lon, lat) = lon_lat(centre);
    let (cx, cy) = (i64::from(world_x(lon)), i64::from(world_y(lat)));
    let north = Vec3::new(0.0, 0.0, 1.0);
    let east = cross(north, centre);
    let east = match east.length() > 1e-9 {
        true => east.normalised(),
        false => Vec3::new(0.0, 1.0, 0.0),
    };
    let up = cross(centre, east);
    let ring = |radius: f64| -> Vec<(i64, i64)> {
        let (s, c) = radius.sin_cos();
        (0..RING)
            .map(|k| {
                let a = f64::from(k) / f64::from(RING) * std::f64::consts::TAU;
                let p = centre * c + (east * a.sin() + up * a.cos()) * s;
                let (lon, lat) = lon_lat(p);
                let dx = (i64::from(world_x(lon)) - cx + (1 << 31)).rem_euclid(1 << 32) - (1 << 31);
                let dy = i64::from(world_y(lat.clamp(-MAX_LAT, MAX_LAT))) - cy;
                (dx, dy)
            })
            .collect()
    };
    let fill = ring(radius);
    let outlined = width > 0.0;
    let edges = match outlined {
        true => [
            ring((radius - width / 2.0).max(0.0)),
            ring(radius + width / 2.0),
        ],
        false => [Vec::new(), Vec::new()],
    };
    let reach = fill
        .iter()
        .chain(&edges[1])
        .fold(0i64, |r, &(dx, dy)| r.max(dx.abs()).max(dy.abs() * 2));
    let shift = (1..=19u32).find(|&s| reach >> s < HALF - 2)?;
    let at = |(dx, dy): (i64, i64)| {
        [
            (HALF + (dx >> shift)) as u16,
            (HALF + (dy >> (shift - 1))) as u16,
        ]
    };
    let mut corners = vec![[HALF as u16; 2]];
    corners.extend(fill.iter().map(|&d| at(d)));
    let mut classes = vec![class; corners.len()];
    let mut indices: Vec<u32> = (1..=RING).flat_map(|k| [0, k, k % RING + 1]).collect();
    if outlined {
        let inner = corners.len() as u32;
        let outer = inner + RING;
        corners.extend(edges.iter().flatten().map(|&d| at(d)));
        classes.resize(corners.len(), class + 1);
        indices.extend((0..RING).flat_map(|k| {
            let next = (k + 1) % RING;
            [
                inner + k,
                outer + k,
                outer + next,
                inner + k,
                outer + next,
                inner + next,
            ]
        }));
    }
    let origin = [
        (cx - (HALF << shift)) as u32,
        (cy - (HALF << (shift - 1))) as u32,
        shift,
        shift - 1,
    ];
    Some(Circle {
        marker,
        mesh: gpu.mesh(&corners, &classes, &indices),
        origin,
        outline_m,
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
