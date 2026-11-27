use std::collections::{HashMap, HashSet};
use std::f32::consts::FRAC_PI_2;

use tessera::{Decoder, GRID, Manifest, Tile};

use crate::Report;
use crate::camera::{Camera, View};
use crate::globe::{MAX_LAT, TileKey};
use crate::gpu::{DrawCall, DrawUniform, Gpu, Mesh, Shape, Vertex, grid};
use crate::source::{Got, Lookup, Range, Source};
use crate::style::{Style, StyleError};

const HELD: usize = 768;
const CAP_COLS: u16 = 64;
const CAP_ROWS: u16 = 4;
const CAP_OVERLAP: f64 = 0.25;
const GLOBE: u32 = 0;
const NORTH_CAP: u32 = 1;
const SOUTH_CAP: u32 = 2;

// A camera on a viewport, a style, and the archive as far as the host has delivered it.
pub struct Map {
    gpu: Gpu,
    source: Source,
    decoder: Decoder,
    scratch: Tile,
    manifest: Option<Manifest>,
    style: Option<Style>,
    look: Option<Look>,
    camera: Camera,
    size: [u32; 2],
    tiles: HashMap<TileKey, Held>,
    frame: u64,
    reports: Vec<Report>,
    grids: Vec<Mesh>,
    caps: [Mesh; 2],
}

struct Look {
    space: [f32; 4],
    base: wgpu::BindGroup,
    layers: Option<Vec<(usize, wgpu::BindGroup)>>,
}

struct Held {
    slot: Slot,
    used: u64,
}

enum Slot {
    Loading,
    Ready(Vec<(u16, Mesh)>),
    Bad,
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
                let (v, ix) = grid(cells, cells, [GRID / cells; 2], GLOBE);
                gpu.mesh(&v, &ix)
            })
            .collect();
        let cap = |paint| {
            let (v, ix) = grid(CAP_COLS, CAP_ROWS, [GRID / CAP_COLS, 1], paint);
            gpu.mesh(&v, &ix)
        };
        let caps = [cap(NORTH_CAP), cap(SOUTH_CAP)];
        Map {
            gpu,
            source: Source::default(),
            decoder: Decoder::default(),
            scratch: Tile::default(),
            manifest: None,
            style: None,
            look: None,
            camera: Camera {
                lon: 0.0,
                lat: 0.0,
                zoom: 0.0,
                bearing: 0.0,
            },
            size: [1, 1],
            tiles: HashMap::new(),
            frame: 0,
            reports: Vec::new(),
            grids,
            caps,
        }
    }

    // Refused if it misses the tileset, keeping the old one; a later manifest is checked then.
    pub fn set_style(&mut self, text: &str) -> Result<(), StyleError> {
        let style = Style::parse(text)?;
        let layers = match &self.manifest {
            Some(manifest) => Some(style.check(manifest)?),
            None => None,
        };
        let gpu = &self.gpu;
        self.look = Some(Look {
            space: gpu.colour(Some(style.space.0)),
            base: gpu.paint(&[
                Some(style.globe.0),
                Some(style.north_cap.0),
                Some(style.south_cap.0),
            ]),
            layers: layers.map(|layers| {
                layers
                    .iter()
                    .map(|l| (usize::from(l.layer), gpu.paint(&l.fills)))
                    .collect()
            }),
        });
        self.style = Some(style);
        Ok(())
    }

    pub fn camera(&self) -> Camera {
        self.camera
    }

    pub fn set_camera(&mut self, camera: Camera) {
        self.camera = camera.normalised();
    }

    // The size in pixels of the target `render` draws into.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.size = [width.max(1), height.max(1)];
    }

    pub fn view(&self) -> View {
        View::new(self.camera, self.size[0], self.size[1])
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

    pub fn waiting(&self) -> bool {
        self.source.waiting()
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
        std::mem::take(&mut self.reports)
    }

    // Draws the view into `target`, which is the size given to `resize` in the map's format.
    pub fn render(&mut self, target: &wgpu::TextureView) {
        self.frame += 1;
        let view = self.view();
        let globals = view.globals();
        if self.look.is_none() {
            self.gpu.draw(target, self.size, [0.0; 4], &globals, &[]);
            return;
        }
        let plan = self.plan(&view);
        let chosen = self.choose(&plan);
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
                shape: Shape::Cap,
                paint: &look.base,
                mesh,
                uniform: DrawUniform {
                    origin: [0; 4],
                    cap,
                },
            });
        }
        for key in &plan.bare {
            calls.push(DrawCall {
                shape: Shape::Tile,
                paint: &look.base,
                mesh: &self.grids[usize::from(key.z / 2).min(6)],
                uniform: DrawUniform {
                    origin: key.origin(),
                    cap: [0.0; 4],
                },
            });
        }
        let layers = look.layers.as_deref().unwrap_or_default();
        for (at, key) in chosen {
            let (layer, paint) = &layers[at];
            let Some(Held {
                slot: Slot::Ready(meshes),
                ..
            }) = self.tiles.get(&key)
            else {
                continue;
            };
            if let Some((_, mesh)) = meshes.iter().find(|(l, _)| usize::from(*l) == *layer) {
                calls.push(DrawCall {
                    shape: Shape::Tile,
                    paint,
                    mesh,
                    uniform: DrawUniform {
                        origin: key.origin(),
                        cap: [0.0; 4],
                    },
                });
            }
        }
        self.gpu
            .draw(target, self.size, look.space, &globals, &calls);
        self.evict();
    }

    fn choose(&mut self, plan: &Plan) -> Vec<(usize, TileKey)> {
        let (Some(look), Some(manifest)) = (&self.look, &self.manifest) else {
            return Vec::new();
        };
        let Some(layers) = &look.layers else {
            return Vec::new();
        };
        let mut chosen = Vec::new();
        for (at, (layer, _)) in layers.iter().enumerate() {
            let min_zoom = manifest.layers[*layer].min_zoom;
            let mut seen = HashSet::new();
            for &key in &plan.layers[*layer] {
                let mut up = Some(key);
                while let Some(t) = up.filter(|t| t.z >= min_zoom) {
                    if let Some(held) = self.tiles.get_mut(&t) {
                        held.used = self.frame;
                        if matches!(held.slot, Slot::Ready(_)) {
                            if seen.insert(t) {
                                chosen.push((at, t));
                            }
                            break;
                        }
                    }
                    up = t.parent();
                }
            }
        }
        chosen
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
        if let Some(style) = &self.style {
            match style.check(&manifest) {
                Ok(layers) => {
                    let gpu = &self.gpu;
                    if let Some(look) = &mut self.look {
                        look.layers = Some(
                            layers
                                .iter()
                                .map(|l| (usize::from(l.layer), gpu.paint(&l.fills)))
                                .collect(),
                        );
                    }
                }
                Err(e) => {
                    self.style = None;
                    self.look = None;
                    self.reports.push(Report::Style(e));
                }
            }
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
                    .filter(|l| !l.indices.is_empty())
                    .map(|l| {
                        let vertices: Vec<Vertex> = l
                            .corners
                            .iter()
                            .zip(&l.classes)
                            .map(|(&corner, &class)| Vertex {
                                corner,
                                paint: u32::from(class),
                            })
                            .collect();
                        (l.layer, self.gpu.mesh(&vertices, &l.indices))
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
