use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::f32::consts::FRAC_PI_2;

use tessera::{Decoder, GRID, Layer, Manifest, Tile, relief_side};

use crate::Report;
use crate::camera::{Camera, View, points};
use crate::globe::{MAX_LAT, TileKey};
use crate::gpu::{
    self, DrawCall, DrawUniform, Geometry, Gpu, Lighting, Lines, Mesh, ModelMesh, Overlay, Pipe,
    Rows, SkyPass, Sprite, Volumes, grid,
};
use crate::labels::{self, Labels, Scene, Stats, TileLabels};
use crate::look::{LayerLook, Look};
use crate::model;
use crate::pins::{Bubble, Image, Picked, Pin, PinError, Pins};
use crate::relief;
use crate::source::{Got, Lookup, Range, Source};
use crate::style::{Style, StyleError};
use crate::text::{Ask, DeviceFont, FontData, GlyphInstance, Text};

const HELD: usize = 768;
const RELIEF_HELD: u64 = 32 << 20;
const CAP_COLS: u16 = 64;
const CAP_ROWS: u16 = 4;
const CAP_OVERLAP: f64 = 0.25;
const GLOBE: u32 = 0;
const NORTH_CAP: u32 = 1;
const SOUTH_CAP: u32 = 2;
const RAISED_BUDGET: u64 = 2_000_000;

// What the last frame drew of the raised layers: tiles, triangles in the main pass, and model rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Raised {
    pub tiles: usize,
    pub triangles: u64,
    pub models: u64,
}

pub struct Map {
    gpu: Gpu,
    source: Source,
    decoder: Decoder,
    scratch: Tile,
    manifest: Option<Manifest>,
    look: Option<Look>,
    view: Option<String>,
    light: f32,
    camera: Camera,
    size: [u32; 2],
    scale: f32,
    pins: Pins,
    tiles: HashMap<TileKey, Held>,
    relief_bytes: u64,
    frame: u64,
    reports: Vec<Report>,
    grids: Vec<Mesh>,
    caps: [Mesh; 2],
    text: Text,
    labels: Labels,
    languages: Vec<String>,
    columns: Vec<usize>,
    asked: Vec<Ask>,
    models: HashMap<String, ModelSlot>,
    raised: Raised,
}

enum ModelSlot {
    Asked,
    Ready(ModelMesh),
    Refused,
}

struct Held {
    slot: Slot,
    used: u64,
}

enum Slot {
    Loading,
    Ready(Vec<(u16, Drawn)>),
    Bad,
}

enum Drawn {
    Shapes(Mesh),
    Lines(Lines),
    Labels(TileLabels),
    Volumes(Volumes),
    Models(Rows),
    Relief(gpu::Relief),
}

struct Plan {
    bare: Vec<TileKey>,
    layers: Vec<Vec<TileKey>>,
}

impl Map {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Map {
        let gpu = Gpu::new(device, queue, format);
        let grids = (0..7)
            .map(|i| {
                let cells = 64u16 >> i;
                let (c, k, ix) = grid(cells, cells, [GRID / cells; 2], GLOBE);
                gpu.mesh(&c, &k, &ix)
            })
            .collect();
        let cap = |paint| {
            let (c, k, ix) = grid(CAP_COLS, CAP_ROWS, [GRID / CAP_COLS, 1], paint);
            gpu.mesh(&c, &k, &ix)
        };
        let caps = [cap(NORTH_CAP), cap(SOUTH_CAP)];
        let text = Text::new(gpu.device(), gpu.format(), gpu.frame_layout());
        Map {
            gpu,
            source: Source::default(),
            decoder: Decoder::default(),
            scratch: Tile::default(),
            manifest: None,
            look: None,
            view: None,
            light: 1.0,
            camera: Camera {
                lon: 0.0,
                lat: 0.0,
                zoom: 0.0,
                bearing: 0.0,
                tilt: 0.0,
            },
            size: [1, 1],
            scale: 1.0,
            pins: Pins::new(),
            tiles: HashMap::new(),
            relief_bytes: 0,
            frame: 0,
            reports: Vec::new(),
            grids,
            caps,
            text,
            labels: Labels::default(),
            languages: Vec::new(),
            columns: Vec::new(),
            asked: Vec::new(),
            models: HashMap::new(),
            raised: Raised::default(),
        }
    }

    // Refused if it misses the tileset, keeping the old one; a later manifest is checked then. A new look asks again for its fonts, icons and models.
    pub fn set_style(&mut self, text: &str) -> Result<(), StyleError> {
        let mut look = Look::new(&self.gpu, Style::parse(text)?);
        if let Some(manifest) = &self.manifest {
            look.bind(&self.gpu, manifest, self.view.as_deref())?;
        }
        self.text.set_faces(look.faces().to_vec());
        self.asked.clear();
        self.models.clear();
        self.labels.forget_icons();
        self.pins.forget_icons();
        self.look = Some(look);
        self.labels.invalidate();
        Ok(())
    }

    // The app's language order, most preferred first; empty shows every label's local name.
    pub fn set_languages(&mut self, order: &[String]) {
        self.languages = order.to_vec();
        self.match_languages();
        self.labels.invalidate();
    }

    // A look font the map asked for; `None`: it could not be read.
    pub fn set_font(&mut self, name: &str, data: Option<FontData>) {
        self.text.set_font(name, data);
        self.labels.invalidate();
    }

    // The device font for an ask by its id; `None`: the device has none.
    pub fn set_device_font(&mut self, id: u32, font: Option<DeviceFont>) {
        self.text.set_device_font(id, font);
        self.labels.invalidate();
    }

    // A look icon the map asked for, an image as for pins, drawn centred; `None`: it could not be read.
    pub fn set_icon(&mut self, name: &str, image: Option<Image>) {
        let refused = match image {
            None => Some("missing".to_owned()),
            Some(image) => self
                .pins
                .set_icon(&mut self.gpu, name, image)
                .err()
                .map(|e| e.to_string()),
        };
        self.labels.icon_answered(name, refused.is_none());
        if let Some(why) = refused {
            self.reports
                .push(Report::Text(format!("icon {name}: {why}")));
        }
    }

    // A model file the map asked for, copied; `None`: it could not be read. One it did not ask for is dropped.
    pub fn set_model(&mut self, name: &str, bytes: Option<&[u8]>) {
        if !matches!(self.models.get(name), Some(ModelSlot::Asked)) {
            return;
        }
        let read = match bytes {
            None => Err("missing".to_owned()),
            Some(bytes) => {
                model::read(bytes, self.gpu.format().is_srgb()).map_err(|e| e.to_string())
            }
        };
        let slot = match read {
            Ok(data) => ModelSlot::Ready(self.gpu.model(&data)),
            Err(why) => {
                self.reports.push(Report::Model(format!("{name}: {why}")));
                ModelSlot::Refused
            }
        };
        self.models.insert(name.to_owned(), slot);
    }

    pub fn raised(&self) -> Raised {
        self.raised
    }

    // What the map wants from its host since the last call, each asked once: own pictures, look fonts, icons and models, device fonts.
    pub fn asks(&mut self) -> Vec<Ask> {
        self.gather();
        let mut out: Vec<Ask> = self.pins.wanted().into_iter().map(Ask::Picture).collect();
        out.append(&mut self.asked);
        out.extend(self.labels.icon_asks().into_iter().map(Ask::Icon));
        out
    }

    // The label work since the last call.
    pub fn stats(&mut self) -> Stats {
        Stats {
            glyphs: self.text.made(),
            ..self.labels.stats()
        }
    }

    // The border view by country code; `None` draws every disputed border as disputed, and so does a code the tileset has no table for, which is reported.
    pub fn set_border_view(&mut self, country: Option<&str>) {
        self.view = country.map(str::to_owned);
        if let Some(manifest) = &self.manifest {
            self.view = held_view(manifest, self.view.take(), &mut self.reports);
            if let Some(look) = &mut self.look {
                look.set_view(manifest, self.view.as_deref());
            }
        }
        self.labels.invalidate();
    }

    // 0 is night and 1 is day; between them the colours blend.
    pub fn set_light(&mut self, light: f32) {
        self.light = if light >= 0.0 { light.min(1.0) } else { 0.0 };
    }

    pub fn camera(&self) -> Camera {
        self.camera
    }

    pub fn set_camera(&mut self, camera: Camera) {
        self.camera = camera.normalised();
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.size = [width.max(1), height.max(1)];
        self.labels.invalidate();
    }

    // Device pixels per point; style pixels, the 512 of a tile and pin grouping are in points.
    pub fn set_scale(&mut self, scale: f32) {
        self.scale = points(scale);
        self.pins.set_scale(f64::from(self.scale));
        self.labels.invalidate();
    }

    pub fn view(&self) -> View {
        View::new(self.camera, self.size[0], self.size[1], self.scale)
    }

    // The whole set of kind pictures by name; a refused set keeps the one before.
    pub fn set_images(&mut self, images: Vec<(String, Image)>) -> Result<(), PinError> {
        self.labels.invalidate();
        self.pins.set_images(&mut self.gpu, images)
    }

    // The whole set of pins; a refused set keeps the one before.
    pub fn set_pins(&mut self, pins: Vec<Pin>) -> Result<(), PinError> {
        self.labels.invalidate();
        self.pins.set_pins(pins)
    }

    pub fn set_bubble(&mut self, bubble: Option<Bubble>) {
        self.pins.set_bubble(bubble);
    }

    // Pins and bubbles show from this camera zoom, fading in and out as it is crossed; one that is not finite is reported and ignored.
    pub fn set_pins_from_zoom(&mut self, zoom: f64) {
        self.pins.set_from(zoom);
    }

    // One own picture: `Ok` when held or quietly dropped, `Err` when refused for its size.
    pub fn set_picture(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result<(), PinError> {
        self.pins
            .set_picture(&mut self.gpu, name, [width, height], pixels)
    }

    // The pin or bubble the last frame drew topmost at a point in device pixels, or the pin of a venue name drawn there.
    pub fn pick(&self, at: [f64; 2]) -> Option<Picked> {
        self.pins
            .pick(at)
            .or_else(|| self.labels.pick(at).map(Picked::Pin))
    }

    // A slide, a fade or a placement is running, so another frame is wanted.
    pub fn busy(&self) -> bool {
        self.pins.busy() || (self.look.is_some() && self.labels.busy())
    }

    // Forgets the archive; `requests` starts again from its first bytes.
    pub fn reset_archive(&mut self) {
        self.source = Source::default();
        self.manifest = None;
        self.tiles.clear();
        self.relief_bytes = 0;
        if let Some(look) = &mut self.look {
            look.layers.clear();
            look.labels.clear();
        }
        self.labels.invalidate();
    }

    // The ranges the view needs that were not asked for before; each range is asked once.
    pub fn requests(&mut self) -> Vec<Range> {
        self.source.start();
        let plan = self.plan(&self.view());
        let mut seen = HashSet::new();
        for &key in plan.layers.iter().flatten() {
            if !seen.insert(key) || self.tiles.contains_key(&key) {
                continue;
            }
            let slot = match self.source.lookup(key) {
                Lookup::Asked => Slot::Loading,
                Lookup::Missing => Slot::Ready(Vec::new()),
                Lookup::Wait => continue,
            };
            self.tiles.insert(
                key,
                Held {
                    slot,
                    used: self.frame,
                },
            );
        }
        self.source.take_fresh()
    }

    // A range `requests` asked for that the host could not fetch: `requests` asks for it again while the view needs it.
    pub fn fail(&mut self, range: Range) {
        for key in self.source.fail(range) {
            if self
                .tiles
                .get(&key)
                .is_some_and(|h| matches!(h.slot, Slot::Loading))
            {
                self.tiles.remove(&key);
            }
        }
    }

    // The bytes of a range `requests` asked for; fewer than asked means the archive ends early.
    pub fn deliver(&mut self, range: Range, bytes: &[u8]) {
        for got in self.source.deliver(range, bytes) {
            match got {
                Got::Manifest(manifest) => self.arrived(manifest),
                Got::Tile(key, bytes) => self.decode(key, bytes),
                Got::Bad(message) => self.reports.push(Report::Archive(message)),
            }
        }
    }

    // What went wrong since the last call; the map keeps drawing what it has.
    pub fn reports(&mut self) -> Vec<Report> {
        let pins = self.pins.reports().into_iter().map(Report::Pins);
        self.reports.extend(pins);
        let gpu = self.gpu.errors().into_iter().map(Report::Gpu);
        self.reports.extend(gpu);
        let text = self.text.reports().into_iter().map(Report::Text);
        self.reports.extend(text);
        std::mem::take(&mut self.reports)
    }

    // Draws the view into `target`, which is the size given to `resize` in the map's format; `now` is in seconds on the host's monotonic clock.
    pub fn render(&mut self, target: &wgpu::TextureView, now: f64) {
        self.frame += 1;
        let view = self.view();
        let mut globals = view.globals();
        let sprites = self.pins.frame(&view, now);
        self.text.begin();
        self.raised = Raised::default();
        let Some(look) = &self.look else {
            let overlay = Overlay {
                sprites: &sprites,
                icons: 0,
                text: None,
            };
            let lighting = Lighting::default();
            self.gpu.draw(
                target,
                self.size,
                [0.0; 4],
                &globals,
                &lighting,
                &[],
                overlay,
            );
            return;
        };
        let drawn: Vec<usize> = look.layers.iter().map(|l| l.layer).collect();
        let labelled: Vec<usize> = look.labels.iter().map(|l| l.layer).collect();
        let plan = self.plan(&view);
        let chosen = self.choose(&plan, &drawn);
        let label_tiles = self.choose(&plan, &labelled);
        let (glyphs, mut icons) = self.place(&view, &label_tiles, now);
        self.text
            .prepare(self.gpu.device(), self.gpu.queue(), &glyphs);
        let below = icons.len();
        icons.extend(sprites);
        self.gather();
        let look = self.look.as_mut().expect("checked above");
        let edge_depth = view.edge_depth();
        let space = look.paint(&self.gpu, self.camera, self.light, self.scale, edge_depth);
        let light = look.light(self.camera.zoom, self.light);
        let look = self.look.as_ref().expect("checked above");
        let mut found = raised_tiles(look, &chosen, &self.tiles);
        let (kept, raised) = budget(&view, look, &found, &self.models);
        found.retain(|(_, key, _)| kept.contains(key));
        self.raised = raised;
        let mut wanted: Vec<&str> = found
            .iter()
            .flat_map(|&(i, _, d)| {
                match d {
                    Drawn::Models(rows) => rows.runs.as_slice(),
                    _ => &[],
                }
                .iter()
                .filter_map(move |run| look.file(&look.layers[i], run.model))
            })
            .filter(|file| !self.models.contains_key(*file))
            .collect();
        wanted.sort_unstable();
        wanted.dedup();
        for file in wanted {
            self.models.insert(file.to_owned(), ModelSlot::Asked);
            self.asked.push(Ask::Model(file.to_owned()));
        }
        let casts = !found.is_empty() && light.shadow > 0.0;
        globals.sun = light.sun(casts);
        if casts {
            [globals.shadow_x, globals.shadow_y, globals.shadow_z] = light.rows(&view);
        }
        let shades = !found.is_empty() && (light.shadow > 0.0 || light.occlusion > 0.0);
        let lighting = light.lighting(&view, self.gpu.gamma());
        let mut calls = Vec::new();
        let sky = |pass| DrawCall {
            pipe: Pipe::Sky(pass),
            paint: Some(look.sky()),
            geometry: Geometry::Screen,
            uniform: DrawUniform::default(),
        };
        if look.stars() && edge_depth < 0.0 {
            calls.push(sky(SkyPass::Stars));
        }
        let edge = (MAX_LAT - CAP_OVERLAP).to_radians() as f32;
        let rows = f32::from(CAP_ROWS);
        for (mesh, cap) in self
            .caps
            .iter()
            .zip([[FRAC_PI_2, edge, rows, 0.0], [-edge, -FRAC_PI_2, rows, 0.0]])
        {
            calls.push(DrawCall {
                pipe: Pipe::Cap,
                paint: Some(look.base()),
                geometry: Geometry::Mesh(mesh),
                uniform: DrawUniform {
                    origin: [0; 4],
                    cap,
                },
            });
        }
        for key in &plan.bare {
            calls.push(DrawCall {
                pipe: Pipe::Tile,
                paint: Some(look.base()),
                geometry: Geometry::Mesh(&self.grids[usize::from(key.z / 2).min(6)]),
                uniform: tile_uniform(*key),
            });
        }
        for (layer, keys) in look.layers.iter().zip(&chosen) {
            if layer.raised || layer.hidden {
                continue;
            }
            let paint = Some(&layer.table.group);
            let drawn: Vec<(TileKey, &Drawn)> = keys
                .iter()
                .filter_map(|key| match self.tiles.get(key) {
                    Some(Held {
                        slot: Slot::Ready(drawn),
                        ..
                    }) => drawn
                        .iter()
                        .find(|(l, _)| usize::from(*l) == layer.layer)
                        .map(|(_, d)| (*key, d)),
                    _ => None,
                })
                .collect();
            let mut levels = BTreeSet::new();
            for (key, d) in &drawn {
                match d {
                    Drawn::Shapes(mesh) => calls.push(DrawCall {
                        pipe: Pipe::Tile,
                        paint,
                        geometry: Geometry::Mesh(mesh),
                        uniform: tile_uniform(*key),
                    }),
                    Drawn::Lines(lines) => levels.extend(lines.runs.iter().map(|r| r.level)),
                    Drawn::Relief(relief) => calls.push(DrawCall {
                        pipe: Pipe::Relief,
                        paint,
                        geometry: Geometry::Relief(
                            &self.grids[usize::from(key.z / 2).min(6)],
                            relief,
                        ),
                        uniform: DrawUniform {
                            origin: key.origin(),
                            cap: [relief.base, 0.0, 0.0, 0.0],
                        },
                    }),
                    Drawn::Labels(_) | Drawn::Volumes(_) | Drawn::Models(_) => {}
                }
            }
            for level in levels {
                let passes: &[Pipe] = match layer.edges {
                    true => &[Pipe::Edge, Pipe::Line],
                    false => &[Pipe::Line],
                };
                for &pipe in passes {
                    for (key, d) in &drawn {
                        let Drawn::Lines(lines) = d else { continue };
                        if let Some(run) = lines.runs.iter().find(|r| r.level == level) {
                            calls.push(DrawCall {
                                pipe,
                                paint,
                                geometry: Geometry::Run(lines, *run),
                                uniform: tile_uniform(*key),
                            });
                        }
                    }
                }
            }
        }
        if shades {
            for key in &plan.bare {
                calls.push(DrawCall {
                    pipe: Pipe::Shade,
                    paint: None,
                    geometry: Geometry::Mesh(&self.grids[usize::from(key.z / 2).min(6)]),
                    uniform: tile_uniform(*key),
                });
            }
        }
        for (i, layer) in look.layers.iter().enumerate() {
            for pipe in [Pipe::Roof, Pipe::Wall, Pipe::Model] {
                for &(_, key, drawn) in found.iter().filter(|(l, _, _)| *l == i) {
                    let mut push = |geometry| {
                        calls.push(DrawCall {
                            pipe,
                            paint: Some(&layer.table.group),
                            geometry,
                            uniform: tile_uniform(key),
                        });
                    };
                    match (pipe, drawn) {
                        (Pipe::Roof, Drawn::Volumes(v)) => push(Geometry::Roofs(v)),
                        (Pipe::Wall, Drawn::Volumes(v)) => push(Geometry::Walls(v)),
                        (Pipe::Model, Drawn::Models(rows)) => {
                            for run in &rows.runs {
                                if let Some(mesh) = ready(look, layer, run.model, &self.models) {
                                    push(Geometry::Model(mesh, rows, *run));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if look.glow_width(self.camera.zoom) > 0.0 && edge_depth < 0.0 {
            calls.push(sky(SkyPass::Glow));
        }
        let overlay = Overlay {
            sprites: &icons,
            icons: below,
            text: Some(&self.text),
        };
        self.gpu.draw(
            target, self.size, space, &globals, &lighting, &calls, overlay,
        );
        self.evict();
    }

    fn place(
        &mut self,
        view: &View,
        chosen: &[Vec<TileKey>],
        now: f64,
    ) -> (Vec<GlyphInstance>, Vec<Sprite>) {
        let Some(look) = &self.look else {
            return (Vec::new(), Vec::new());
        };
        let sources = look
            .labels
            .iter()
            .zip(chosen)
            .map(|(look, keys)| {
                let mut tiles: Vec<(TileKey, &TileLabels)> = keys
                    .iter()
                    .filter_map(|key| match self.tiles.get(key) {
                        Some(Held {
                            slot: Slot::Ready(drawn),
                            ..
                        }) => drawn.iter().find_map(|(_, d)| match d {
                            Drawn::Labels(t) if usize::from(t.layer()) == look.layer => {
                                Some((*key, t))
                            }
                            _ => None,
                        }),
                        _ => None,
                    })
                    .collect();
                tiles.sort_by_key(|(key, _)| Reverse(key.z));
                labels::Source { look, tiles }
            })
            .collect();
        let scene = Scene {
            view,
            sources,
            languages: self.manifest.as_ref().map_or(&[], |m| &m.languages[..]),
            columns: &self.columns,
            pins: &self.pins,
            title: look.title(),
            light: self.light,
        };
        self.labels.frame(&scene, &mut self.text, &self.gpu, now)
    }

    fn gather(&mut self) {
        self.asked.append(&mut self.text.asks());
    }

    fn match_languages(&mut self) {
        self.columns = match &self.manifest {
            Some(m) => matched(&self.languages, &m.languages),
            None => Vec::new(),
        };
    }

    fn choose(&mut self, plan: &Plan, layers: &[usize]) -> Vec<Vec<TileKey>> {
        let Some(manifest) = &self.manifest else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(layers.len());
        for &layer in layers {
            let min_zoom = manifest.layers[layer].min_zoom;
            let mut seen = HashSet::new();
            let mut chosen = Vec::new();
            for &key in &plan.layers[layer] {
                let mut up = Some(key);
                while let Some(t) = up.filter(|t| t.z >= min_zoom) {
                    if let Some(held) = self.tiles.get_mut(&t) {
                        held.used = self.frame;
                        if matches!(held.slot, Slot::Ready(_)) {
                            if seen.insert(t) {
                                chosen.push(t);
                            }
                            break;
                        }
                    }
                    up = t.parent();
                }
            }
            chosen.retain(|t: &TileKey| {
                let mut up = t.parent();
                while let Some(p) = up.filter(|p| p.z >= min_zoom) {
                    if seen.contains(&p) {
                        return false;
                    }
                    up = p.parent();
                }
                true
            });
            out.push(chosen);
        }
        out
    }

    fn plan(&self, view: &View) -> Plan {
        let bare = view.cover();
        let (Some(manifest), Some(head)) = (&self.manifest, self.source.header()) else {
            return Plan {
                bare,
                layers: Vec::new(),
            };
        };
        let layers = manifest
            .layers
            .iter()
            .map(|info| {
                let mut seen = HashSet::new();
                bare.iter()
                    .filter_map(|t| {
                        let z = t.z.min(head.max_zoom);
                        (z >= info.min_zoom).then(|| t.ancestor(z.min(info.max_zoom)))
                    })
                    .filter(|t| seen.insert(*t))
                    .collect()
            })
            .collect();
        Plan { bare, layers }
    }

    fn arrived(&mut self, manifest: Manifest) {
        self.view = held_view(&manifest, self.view.take(), &mut self.reports);
        if let Some(look) = &mut self.look
            && let Err(e) = look.bind(&self.gpu, &manifest, self.view.as_deref())
        {
            self.look = None;
            self.reports.push(Report::Style(e));
        }
        self.manifest = Some(manifest);
        self.match_languages();
        self.labels.invalidate();
    }

    fn decode(&mut self, key: TileKey, bytes: &[u8]) {
        let Some(manifest) = &self.manifest else {
            return;
        };
        let cells = |layer: u16| manifest.layers[usize::from(layer)].cells;
        let slot = match self.decoder.decode(bytes, manifest, &mut self.scratch) {
            Ok(()) => Slot::Ready(
                self.scratch
                    .layers
                    .iter_mut()
                    .filter_map(|layer| match layer {
                        Layer::Shapes(l) if !l.indices.is_empty() => Some((
                            l.layer,
                            Drawn::Shapes(self.gpu.mesh(&l.corners, &l.classes, &l.indices)),
                        )),
                        Layer::Lines(l) if !l.points.is_empty() => {
                            Some((l.layer, Drawn::Lines(self.gpu.lines(&l.points))))
                        }
                        Layer::Labels(l) if !l.candidates.is_empty() => Some((
                            l.layer,
                            Drawn::Labels(TileLabels::new(key, std::mem::take(l))),
                        )),
                        Layer::Volumes(l) if !l.corners.is_empty() => Some((
                            l.layer,
                            Drawn::Volumes(self.gpu.volumes(&l.corners, &l.indices)),
                        )),
                        Layer::Models(l) if !l.rows.is_empty() => {
                            Some((l.layer, Drawn::Models(self.gpu.rows(&l.rows))))
                        }
                        Layer::Relief(l) => cells(l.layer).map(|cells| {
                            let (texels, base) = relief::texels(&l.heights);
                            let side = relief_side(cells) as u32;
                            (l.layer, Drawn::Relief(self.gpu.relief(&texels, side, base)))
                        }),
                        _ => None,
                    })
                    .collect(),
            ),
            Err(error) => {
                self.reports.push(Report::Tile { key, error });
                Slot::Bad
            }
        };
        let held = Held {
            slot,
            used: self.frame,
        };
        self.relief_bytes += held.relief_bytes();
        if let Some(old) = self.tiles.insert(key, held) {
            self.relief_bytes -= old.relief_bytes();
        }
    }

    fn evict(&mut self) {
        if self.tiles.len() <= HELD && self.relief_bytes <= RELIEF_HELD {
            return;
        }
        let mut old: Vec<(u64, TileKey)> = self
            .tiles
            .iter()
            .filter(|(_, h)| h.used < self.frame && !matches!(h.slot, Slot::Loading))
            .map(|(k, h)| (h.used, *k))
            .collect();
        old.sort_unstable_by_key(|&(used, _)| used);
        for (_, key) in old {
            if self.tiles.len() <= HELD && self.relief_bytes <= RELIEF_HELD {
                break;
            }
            if let Some(held) = self.tiles.remove(&key) {
                self.relief_bytes -= held.relief_bytes();
            }
        }
    }
}

impl Held {
    fn relief_bytes(&self) -> u64 {
        match &self.slot {
            Slot::Ready(drawn) => drawn
                .iter()
                .map(|(_, d)| match d {
                    Drawn::Relief(r) => r.bytes,
                    _ => 0,
                })
                .sum(),
            _ => 0,
        }
    }
}

fn raised_tiles<'a>(
    look: &Look,
    chosen: &[Vec<TileKey>],
    tiles: &'a HashMap<TileKey, Held>,
) -> Vec<(usize, TileKey, &'a Drawn)> {
    let mut out = Vec::new();
    for (i, (layer, keys)) in look.layers.iter().zip(chosen).enumerate() {
        if !layer.raised {
            continue;
        }
        for key in keys {
            if let Some(Held {
                slot: Slot::Ready(drawn),
                ..
            }) = tiles.get(key)
                && let Some((_, d)) = drawn.iter().find(|(l, _)| usize::from(*l) == layer.layer)
            {
                out.push((i, *key, d));
            }
        }
    }
    out
}

// The tiles kept under `RAISED_BUDGET`, nearest the eye first, and what they draw; the first tile over it and every farther one are left out.
fn budget(
    view: &View,
    look: &Look,
    found: &[(usize, TileKey, &Drawn)],
    models: &HashMap<String, ModelSlot>,
) -> (HashSet<TileKey>, Raised) {
    let mut costs: HashMap<TileKey, (u64, u64)> = HashMap::new();
    for &(i, key, drawn) in found {
        let cost = costs.entry(key).or_default();
        match drawn {
            Drawn::Volumes(v) => cost.0 += v.triangles,
            Drawn::Models(rows) => {
                for run in &rows.runs {
                    if let Some(mesh) = ready(look, &look.layers[i], run.model, models) {
                        cost.0 += mesh.triangles() * u64::from(run.count);
                        cost.1 += u64::from(run.count);
                    }
                }
            }
            _ => {}
        }
    }
    let mut order: Vec<(f64, TileKey)> = costs.keys().map(|&k| (view.distance(k), k)).collect();
    order.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then((a.1.z, a.1.y, a.1.x).cmp(&(b.1.z, b.1.y, b.1.x)))
    });
    let mut kept = HashSet::new();
    let mut raised = Raised::default();
    for (_, key) in order {
        let (triangles, rows) = costs[&key];
        if raised.triangles + triangles > RAISED_BUDGET {
            break;
        }
        raised.tiles += 1;
        raised.triangles += triangles;
        raised.models += rows;
        kept.insert(key);
    }
    (kept, raised)
}

fn ready<'a>(
    look: &Look,
    layer: &LayerLook,
    class: u8,
    models: &'a HashMap<String, ModelSlot>,
) -> Option<&'a ModelMesh> {
    match models.get(look.file(layer, class)?) {
        Some(ModelSlot::Ready(mesh)) => Some(mesh),
        _ => None,
    }
}

fn tile_uniform(key: TileKey) -> DrawUniform {
    DrawUniform {
        origin: key.origin(),
        cap: [0.0; 4],
    }
}

fn held_view(
    manifest: &Manifest,
    view: Option<String>,
    reports: &mut Vec<Report>,
) -> Option<String> {
    let view = view?;
    if manifest.views.contains_key(&view) {
        return Some(view);
    }
    reports.push(Report::View(view));
    None
}

// Manifest language indices for the app's order: each tag matches exactly, ignoring case, then as Chinese by region, then without its last part.
fn matched(order: &[String], tags: &[String]) -> Vec<usize> {
    let find = |tag: &str| tags.iter().position(|t| t.eq_ignore_ascii_case(tag));
    let mut out = Vec::new();
    for tag in order {
        let tag = tag.replace('_', "-");
        let chinese = match tag.split('-').collect::<Vec<_>>()[..] {
            [zh, region] if zh.eq_ignore_ascii_case("zh") && region.len() == 2 => {
                match region.to_ascii_uppercase().as_str() {
                    "CN" | "SG" => Some("zh-Hans"),
                    "TW" | "HK" | "MO" => Some("zh-Hant"),
                    _ => None,
                }
            }
            _ => None,
        };
        let shorter = tag.rsplit_once('-').map(|(head, _)| head);
        let found = [Some(tag.as_str()), chinese, shorter]
            .into_iter()
            .flatten()
            .find_map(find);
        if let Some(i) = found
            && !out.contains(&i)
        {
            out.push(i);
        }
    }
    out
}
