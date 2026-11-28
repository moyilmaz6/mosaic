use std::collections::{BTreeSet, HashMap, HashSet};
use std::f32::consts::FRAC_PI_2;

use tessera::{Decoder, GRID, Layer, Manifest, Tile};

use crate::Report;
use crate::camera::{Camera, View, points};
use crate::globe::{MAX_LAT, TileKey};
use crate::gpu::{DrawCall, DrawUniform, Geometry, Gpu, Lines, Mesh, Pipe, grid};
use crate::look::Look;
use crate::pins::{Bubble, Image, Picked, Pin, PinError, Pins};
use crate::source::{Got, Lookup, Range, Source};
use crate::style::{Style, StyleError};

const HELD: usize = 768;
const CAP_COLS: u16 = 64;
const CAP_ROWS: u16 = 4;
const CAP_OVERLAP: f64 = 0.25;
const GLOBE: u32 = 0;
const NORTH_CAP: u32 = 1;
const SOUTH_CAP: u32 = 2;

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
    frame: u64,
    reports: Vec<Report>,
    grids: Vec<Mesh>,
    caps: [Mesh; 2],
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
            },
            size: [1, 1],
            scale: 1.0,
            pins: Pins::new(),
            tiles: HashMap::new(),
            frame: 0,
            reports: Vec::new(),
            grids,
            caps,
        }
    }

    // Refused if it misses the tileset, keeping the old one; a later manifest is checked then.
    pub fn set_style(&mut self, text: &str) -> Result<(), StyleError> {
        let mut look = Look::new(&self.gpu, Style::parse(text)?);
        if let Some(manifest) = &self.manifest {
            look.bind(&self.gpu, manifest, self.view.as_deref())?;
        }
        self.look = Some(look);
        Ok(())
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
    }

    // Device pixels per point; style pixels, the 512 of a tile and pin grouping are in points.
    pub fn set_scale(&mut self, scale: f32) {
        self.scale = points(scale);
        self.pins.set_scale(f64::from(self.scale));
    }

    pub fn view(&self) -> View {
        View::new(self.camera, self.size[0], self.size[1], self.scale)
    }

    // The whole set of kind pictures by name; a refused set keeps the one before.
    pub fn set_images(&mut self, images: Vec<(String, Image)>) -> Result<(), PinError> {
        self.pins.set_images(&mut self.gpu, images)
    }

    // The whole set of pins; a refused set keeps the one before.
    pub fn set_pins(&mut self, pins: Vec<Pin>) -> Result<(), PinError> {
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

    // Own pictures asked for since the last call.
    pub fn wanted(&mut self) -> Vec<String> {
        self.pins.wanted()
    }

    // The pin or bubble the last frame drew topmost at a point in device pixels.
    pub fn pick(&self, at: [f64; 2]) -> Option<Picked> {
        self.pins.pick(at)
    }

    // A slide is running, so another frame is wanted.
    pub fn busy(&self) -> bool {
        self.pins.busy()
    }

    // Forgets the archive; `requests` starts again from its first bytes.
    pub fn reset_archive(&mut self) {
        self.source = Source::default();
        self.manifest = None;
        self.tiles.clear();
        if let Some(look) = &mut self.look {
            look.layers.clear();
        }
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
        std::mem::take(&mut self.reports)
    }

    // Draws the view into `target`, which is the size given to `resize` in the map's format; `now` is in seconds on the host's monotonic clock.
    pub fn render(&mut self, target: &wgpu::TextureView, now: f64) {
        self.frame += 1;
        let view = self.view();
        let globals = view.globals();
        let sprites = self.pins.frame(&view, now);
        if self.look.is_none() {
            self.gpu
                .draw(target, self.size, [0.0; 4], &globals, &[], &sprites);
            return;
        }
        let plan = self.plan(&view);
        let chosen = self.choose(&plan);
        let look = self.look.as_mut().expect("checked above");
        let space = look.paint(&self.gpu, self.camera.zoom, self.light, self.scale);
        let look = self.look.as_ref().expect("checked above");
        let mut calls = Vec::new();
        let edge = (MAX_LAT - CAP_OVERLAP).to_radians() as f32;
        let rows = f32::from(CAP_ROWS);
        for (mesh, cap) in self
            .caps
            .iter()
            .zip([[FRAC_PI_2, edge, rows, 0.0], [-edge, -FRAC_PI_2, rows, 0.0]])
        {
            calls.push(DrawCall {
                pipe: Pipe::Cap,
                paint: look.base(),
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
                paint: look.base(),
                geometry: Geometry::Mesh(&self.grids[usize::from(key.z / 2).min(6)]),
                uniform: tile_uniform(*key),
            });
        }
        for (layer, keys) in look.layers.iter().zip(&chosen) {
            let paint = &layer.table.group;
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
        self.gpu
            .draw(target, self.size, space, &globals, &calls, &sprites);
        self.evict();
    }

    fn choose(&mut self, plan: &Plan) -> Vec<Vec<TileKey>> {
        let (Some(look), Some(manifest)) = (&self.look, &self.manifest) else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(look.layers.len());
        for layer in &look.layers {
            let min_zoom = manifest.layers[layer.layer].min_zoom;
            let mut seen = HashSet::new();
            let mut chosen = Vec::new();
            for &key in &plan.layers[layer.layer] {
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
        let zoom = view.tile_zoom();
        let bare = view.cover(zoom);
        let (Some(manifest), Some(head)) = (&self.manifest, self.source.header()) else {
            return Plan {
                bare,
                layers: Vec::new(),
            };
        };
        let zoom = zoom.min(head.max_zoom);
        let layers = manifest
            .layers
            .iter()
            .map(|info| {
                if zoom < info.min_zoom {
                    return Vec::new();
                }
                let z = zoom.min(info.max_zoom);
                let mut seen = HashSet::new();
                bare.iter()
                    .map(|t| t.ancestor(z))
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
    }

    fn decode(&mut self, key: TileKey, bytes: &[u8]) {
        let Some(manifest) = &self.manifest else {
            return;
        };
        let slot = match self.decoder.decode(bytes, manifest, &mut self.scratch) {
            Ok(()) => Slot::Ready(
                self.scratch
                    .layers
                    .iter()
                    .filter_map(|layer| match layer {
                        Layer::Shapes(l) if !l.indices.is_empty() => Some((
                            l.layer,
                            Drawn::Shapes(self.gpu.mesh(&l.corners, &l.classes, &l.indices)),
                        )),
                        Layer::Lines(l) if !l.points.is_empty() => {
                            Some((l.layer, Drawn::Lines(self.gpu.lines(&l.points))))
                        }
                        _ => None,
                    })
                    .collect(),
            ),
            Err(error) => {
                self.reports.push(Report::Tile { key, error });
                Slot::Bad
            }
        };
        self.tiles.insert(
            key,
            Held {
                slot,
                used: self.frame,
            },
        );
    }

    fn evict(&mut self) {
        if self.tiles.len() <= HELD {
            return;
        }
        let mut old: Vec<(u64, TileKey)> = self
            .tiles
            .iter()
            .filter(|(_, h)| h.used < self.frame && !matches!(h.slot, Slot::Loading))
            .map(|(k, h)| (h.used, *k))
            .collect();
        old.sort_unstable_by_key(|&(used, _)| used);
        for (_, key) in old.into_iter().take(self.tiles.len() - HELD) {
            self.tiles.remove(&key);
        }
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
