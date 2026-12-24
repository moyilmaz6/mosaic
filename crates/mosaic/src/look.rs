use std::sync::Arc;

use bytemuck::Pod;
use tessera::{LayerInfo, Manifest, ModelRow};

use crate::camera::{Camera, MAX_TILT};
use crate::gpu::{CLASSES, Gpu, Rows, Shading, Sky, Table, TableKind, linear};
use crate::light::Light;
use crate::relief::{DEPTH_HALF_M, SEABED_SHADE, exaggeration};
use crate::style::{End, LabelStyle, LandmarkLook, Paint, Rgb, Stops, Style, StyleError, Title};
use crate::text::FaceSpec;

const GLOW_PEAK: f32 = 0.8;

pub(crate) struct Look {
    style: Style,
    base: Table,
    sky: Table,
    pub layers: Vec<LayerLook>,
    pub labels: Vec<LabelLook>,
    // One row per landmark at [0, 0], each its own run; `None` for an empty list.
    landmark_rows: Option<Rows>,
    landmark_paints: Vec<ModelPaint>,
    // The zoom, light and scale of the tables as last painted, and the colours at that light.
    painted: Option<(f64, f32, f32)>,
    colours: Vec<Rgb>,
}

pub(crate) struct LayerLook {
    pub layer: usize,
    style: usize,
    plain: Vec<Option<usize>>,
    shows: Vec<Option<usize>>,
    pub edges: bool,
    // A volume or model layer, drawn after every ground layer.
    pub raised: bool,
    pub hidden: bool,
    // `None` in a model layer, whose draws each carry their tint.
    pub table: Option<Table>,
    // A model layer's paint per style entry.
    models: Vec<ModelPaint>,
    // Per tile class, whether a line is hidden where a drawn landmark covers it; empty outside line layers.
    pub under_landmark: Vec<bool>,
}

// A model entry's colours as last painted, in the target's space: its tint, and its floodlight where it is lit.
#[derive(Clone, Copy)]
pub(crate) struct ModelPaint {
    pub tint: [f32; 4],
    pub flood: Option<[f32; 3]>,
}

impl ModelPaint {
    fn new(
        gpu: &Gpu,
        tint: &Stops<usize>,
        floodlight: Option<&Stops<usize>>,
        z: f32,
        colours: &[Rgb],
    ) -> ModelPaint {
        ModelPaint {
            tint: gpu.colour(tint.colour(z, colours)),
            flood: floodlight.and_then(|f| {
                let rgb = f.colour(z, colours);
                let [r, g, b, _] = gpu.colour(rgb);
                rgb.iter().any(|&c| c > 0.0).then_some([r, g, b])
            }),
        }
    }
}

impl LayerLook {
    pub(crate) fn hides_under_landmarks(&self) -> bool {
        self.under_landmark.contains(&true)
    }

    fn write<T: Pod>(&self, gpu: &Gpu, rows: &[T]) {
        if let Some(table) = &self.table {
            gpu.write(table, rows);
        }
    }
}

pub(crate) struct LabelLook {
    pub layer: usize,
    pub spacing_px: Option<u16>,
    plain: Vec<Option<usize>>,
    shows: Vec<Option<usize>>,
    entries: Vec<Arc<LabelStyle>>,
}

impl LabelLook {
    // The look a candidate's class shows with under the border view; `None` is hidden.
    pub(crate) fn class(&self, class: u8) -> Option<&Arc<LabelStyle>> {
        let entry = (*self.shows.get(usize::from(class))?)?;
        self.entries.get(entry)
    }
}

impl Look {
    pub(crate) fn new(gpu: &Gpu, style: Style) -> Look {
        let rows: Vec<ModelRow> = style
            .landmarks
            .iter()
            .enumerate()
            .map(|(i, l)| ModelRow {
                at: [0, 0],
                turn: l.turn,
                size: l.size,
                model: i as u32,
            })
            .collect();
        Look {
            style,
            base: gpu.table(TableKind::Palette),
            sky: gpu.table(TableKind::Sky),
            layers: Vec::new(),
            labels: Vec::new(),
            landmark_rows: (!rows.is_empty()).then(|| gpu.rows(&rows)),
            landmark_paints: Vec::new(),
            painted: None,
            colours: Vec::new(),
        }
    }

    pub(crate) fn landmarks(&self) -> &[LandmarkLook] {
        &self.style.landmarks
    }

    pub(crate) fn landmark_rows(&self) -> Option<&Rows> {
        self.landmark_rows.as_ref()
    }

    // A landmark's paint as last painted.
    pub(crate) fn landmark_paint(&self, entry: usize) -> Option<ModelPaint> {
        self.landmark_paints.get(entry).copied()
    }

    pub(crate) fn base(&self) -> &wgpu::BindGroup {
        &self.base.group
    }

    pub(crate) fn sky(&self) -> &wgpu::BindGroup {
        &self.sky.group
    }

    pub(crate) fn stars(&self) -> bool {
        self.style.stars.is_some()
    }

    pub(crate) fn glow_width(&self, zoom: f64) -> f32 {
        self.style.atmosphere.width.at(zoom as f32)
    }

    pub(crate) fn clouds(&self, zoom: f64) -> bool {
        self.style
            .clouds
            .as_ref()
            .is_some_and(|c| c.strength.at(zoom as f32) > 0.0)
    }

    pub(crate) fn lines(&self, layer: &LayerLook) -> bool {
        matches!(self.style.layers[layer.style].paint, Paint::Line(_))
    }

    pub(crate) fn faces(&self) -> &[FaceSpec] {
        &self.style.faces
    }

    pub(crate) fn titles(&self) -> &[Arc<Title>] {
        &self.style.titles
    }

    // The light at the camera's zoom, its tints as last painted.
    pub(crate) fn light(&self, zoom: f64) -> Light {
        Light::new(&self.style.light, zoom as f32, &self.colours)
    }

    // The haze colour as last painted, in the target's space, and its strength at the camera's tilt, 0 untilted.
    pub(crate) fn haze(&self, gpu: &Gpu, camera: Camera) -> [f32; 4] {
        let z = camera.zoom as f32;
        let haze = &self.style.haze;
        let tilted = camera.tilt.to_radians().sin() / MAX_TILT.to_radians().sin();
        let [r, g, b, _] = gpu.colour(haze.colour.colour(z, &self.colours));
        [r, g, b, haze.strength.at(z) * tilted as f32]
    }

    // The model file a model layer's class draws and its paint as last painted, when it is shown.
    pub(crate) fn model(&self, layer: &LayerLook, class: u32) -> Option<(&str, ModelPaint)> {
        let Paint::Model(models) = &self.style.layers[layer.style].paint else {
            return None;
        };
        let entry = (*layer.shows.get(class as usize)?)?;
        let paint = *layer.models.get(entry)?;
        Some((&models[entry].file, paint))
    }

    // The zoom at a model layer's trees from which they cast; `None` casts at every distance.
    pub(crate) fn shadows_from(&self, layer: &LayerLook) -> Option<f32> {
        self.style.layers[layer.style].shadows_from
    }

    pub(crate) fn bind(
        &mut self,
        gpu: &Gpu,
        manifest: &Manifest,
        view: Option<&str>,
    ) -> Result<(), StyleError> {
        self.layers.clear();
        self.labels.clear();
        for b in self.style.bind(manifest)? {
            match &self.style.layers[b.style].paint {
                Paint::Label(entries) => self.labels.push(LabelLook {
                    layer: b.layer,
                    spacing_px: manifest.layers[b.layer].spacing_px,
                    shows: b.classes.clone(),
                    plain: b.classes,
                    entries: entries.clone(),
                }),
                paint => {
                    let kind = match paint {
                        Paint::Line(_) => Some(TableKind::Paints),
                        Paint::Volume(_) => Some(TableKind::Tints),
                        Paint::Relief(_) => Some(TableKind::Shading),
                        Paint::Model(_) => None,
                        _ => Some(TableKind::Palette),
                    };
                    self.layers.push(LayerLook {
                        layer: b.layer,
                        style: b.style,
                        shows: b.classes.clone(),
                        plain: b.classes,
                        edges: false,
                        raised: matches!(paint, Paint::Volume(_) | Paint::Model(_)),
                        hidden: false,
                        table: kind.map(|k| gpu.table(k)),
                        models: Vec::new(),
                        under_landmark: Vec::new(),
                    });
                }
            }
        }
        self.set_view(manifest, view);
        Ok(())
    }

    // Applies the country's view table to every layer with view classes; `None` shows each as its no-view class.
    pub(crate) fn set_view(&mut self, manifest: &Manifest, view: Option<&str>) {
        self.painted = None;
        let tables = view.and_then(|c| manifest.views.get(c));
        let shows = |info: &LayerInfo, plain: &[Option<usize>]| -> Vec<Option<usize>> {
            let table = tables.and_then(|t| t.get(&info.name));
            let index = |name: &String| info.classes.iter().position(|c| c == name);
            info.classes
                .iter()
                .zip(plain)
                .map(|(class, &p)| {
                    let Some(base) = info.disputed.get(class) else {
                        return p;
                    };
                    let target = match table {
                        Some(t) => t.get(class).and_then(Option::as_ref),
                        None => Some(base),
                    };
                    target.and_then(index).and_then(|i| plain[i])
                })
                .collect()
        };
        for l in &mut self.layers {
            l.shows = shows(&manifest.layers[l.layer], &l.plain);
            l.under_landmark = match &self.style.layers[l.style].paint {
                Paint::Line(lines) => (l.shows.iter())
                    .map(|s| s.is_some_and(|i| lines[i].under_landmark))
                    .collect(),
                _ => Vec::new(),
            };
        }
        for l in &mut self.labels {
            l.shows = shows(&manifest.layers[l.layer], &l.plain);
        }
    }

    // Writes the sky, and every table when the zoom, light, scale or view changed, and gives the clear colour.
    pub(crate) fn paint(
        &mut self,
        gpu: &Gpu,
        camera: Camera,
        light: f32,
        scale: f32,
        edge_depth: f64,
    ) -> [f32; 4] {
        let painted = Some((camera.zoom, light, scale));
        if self.painted != painted {
            self.painted = painted;
            self.colours = self.style.blend(light);
            self.paint_tables(gpu, camera.zoom, scale);
        }
        let z = camera.zoom as f32;
        let (s, colours) = (&self.style, &self.colours);
        let (lon, lat) = (camera.lon.to_radians(), camera.lat.to_radians());
        let glow = gpu.colour(s.atmosphere.colour.colour(z, colours));
        let star = s
            .stars
            .as_ref()
            .map_or([0.0; 4], |stars| gpu.colour(stars.colour(z, colours)));
        let width = s.atmosphere.width.at(z);
        let fade = if width > 0.0 {
            (-edge_depth as f32 / width).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let clouds = s.clouds.as_ref().map_or([0.0; 4], |c| {
            let [r, g, b, _] = gpu.colour(c.colour.colour(z, colours));
            [r, g, b, c.strength.at(z)]
        });
        let sky = Sky {
            stars: [star[0], star[1], star[2], (0.5 * scale).max(0.6)],
            glow: [glow[0], glow[1], glow[2], width],
            world: [
                lon.cos() as f32,
                lon.sin() as f32,
                lat.sin() as f32,
                lat.cos() as f32,
            ],
            fade: [GLOW_PEAK * fade, 0.0, 0.0, 0.0],
            clouds,
        };
        gpu.write(&self.sky, &[sky]);
        gpu.colour(s.space.colour(z, colours))
    }

    // Style pixels are points.
    fn paint_tables(&mut self, gpu: &Gpu, zoom: f64, scale: f32) {
        let z = zoom as f32;
        let (s, colours) = (&self.style, &self.colours);
        let mut rows = vec![[0.0; 4]; CLASSES];
        for (row, stops) in rows.iter_mut().zip([&s.globe, &s.north_cap, &s.south_cap]) {
            *row = gpu.colour(stops.colour(z, colours));
        }
        gpu.write(&self.base, &rows);
        let along_per_point = (19.0 - zoom).exp2();
        for l in &mut self.layers {
            match &s.layers[l.style].paint {
                Paint::Fill(fills) => {
                    let values: Vec<[f32; 4]> = fills
                        .iter()
                        .map(|f| gpu.colour(f.colour(z, colours)))
                        .collect();
                    write_palette(gpu, l, &values);
                }
                Paint::Model(models) => {
                    l.models.clear();
                    l.models.extend(
                        models.iter().map(|m| {
                            ModelPaint::new(gpu, &m.tint, m.floodlight.as_ref(), z, colours)
                        }),
                    );
                }
                Paint::Volume(volumes) => {
                    let mut rows = vec![[0.0; 4]; 2 * CLASSES];
                    for (class, shows) in l.shows.iter().enumerate() {
                        if let Some(v) = shows.map(|i| &volumes[i]) {
                            rows[class] = gpu.colour(v.roof.colour(z, colours));
                            rows[CLASSES + class] = gpu.colour(v.wall.colour(z, colours));
                        }
                    }
                    l.write(gpu, &rows);
                }
                Paint::Line(lines) => {
                    let values: Vec<[[f32; 4]; 3]> = lines
                        .iter()
                        .map(|line| {
                            let [r, g, b, _] = gpu.colour(line.colour.colour(z, colours));
                            let end = match line.end {
                                End::Round => 0.0,
                                End::Butt => 1.0,
                                End::Square => 2.0,
                            };
                            let (edge, width) = match &line.edge {
                                Some((w, c)) => (gpu.colour(c.colour(z, colours)), w.at(z) * scale),
                                None => ([0.0; 4], 0.0),
                            };
                            let (on, inv, high) = match &line.dash {
                                Some([on, off]) => {
                                    let (on, off) = (f64::from(on.at(z)), f64::from(off.at(z)));
                                    let period = (on + off) * along_per_point;
                                    (
                                        (on / (on + off)) as f32,
                                        (1.0 / period) as f32,
                                        (65536.0 / period).fract() as f32,
                                    )
                                }
                                None => (1.0, 0.0, 0.0),
                            };
                            [
                                [r, g, b, end],
                                [edge[0], edge[1], edge[2], width],
                                [line.width.at(z) / 2.0 * scale, on, inv, high],
                            ]
                        })
                        .collect();
                    let mut rows = vec![[0.0; 4]; 3 * CLASSES];
                    l.edges = false;
                    for (row, shows) in rows.as_chunks_mut::<3>().0.iter_mut().zip(&l.shows) {
                        if let Some(i) = shows {
                            *row = values[*i];
                            l.edges |= row[1][3] > 0.0 && row[2][0] > 0.0;
                        }
                    }
                    l.write(gpu, &rows);
                }
                Paint::Relief(relief) => {
                    let strength = relief.strength.at(z);
                    let [r, g, b] = linear(relief.depth.colour(z, colours));
                    l.hidden = strength <= 0.0;
                    let shading = Shading {
                        depth: [r, g, b, strength],
                        shape: [
                            exaggeration(z),
                            1.0 / DEPTH_HALF_M,
                            gpu.gamma(),
                            SEABED_SHADE,
                        ],
                    };
                    l.write(gpu, &[shading]);
                }
                Paint::Label(_) => {}
            }
        }
        self.landmark_paints.clear();
        self.landmark_paints.extend(
            s.landmarks
                .iter()
                .map(|l| ModelPaint::new(gpu, &l.tint, l.floodlight.as_ref(), z, colours)),
        );
    }
}

fn write_palette(gpu: &Gpu, layer: &LayerLook, values: &[[f32; 4]]) {
    let mut rows = vec![[0.0; 4]; CLASSES];
    for (row, shows) in rows.iter_mut().zip(&layer.shows) {
        if let Some(i) = shows {
            *row = values[*i];
        }
    }
    layer.write(gpu, &rows);
}
