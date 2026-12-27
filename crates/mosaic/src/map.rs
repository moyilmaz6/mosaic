use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::f32::consts::FRAC_PI_2;
use std::f64::consts::{SQRT_2, TAU};
use std::sync::Arc;

use tessera::{GRID, Kind, Layer, Manifest, SIZE_ONE};

use crate::Report;
use crate::camera::{Camera, Limits, View, points};
use crate::feel::{Ease, Feel, Tilts};
use crate::globe::{ALL, EARTH_RADIUS_M, MAX_LAT, Pick, TileKey, point, tile_point};
use crate::glows::{Glow, GlowStop, Glows};
use crate::gpu::{
    self, CLASSES, DrawCall, DrawUniform, Geometry, Gpu, Lighting, Lines, Mesh, ModelMesh, Overlay,
    Pipe, Rows, SkyPass, Sprite, Table, TableKind, Volumes, grid,
};
use crate::labels::{self, Labels, Landmark, Scene, Stats, TileLabels};
use crate::landmarks::{self, Footprint, LANDMARK_ASK_REACH_M};
use crate::look::{LayerLook, Look, ModelPaint};
use crate::markers::{Marker, Markers};
use crate::model::{ModelError, Outline};
use crate::pins::{Bubble, Image, Picked, Pin, Pins};
use crate::source::{Got, Lookup, Part, Source, Wanted};
use crate::style::Style;
use crate::text::{Ask, DeviceFont, FontData, GlyphInstance, LookFile, Text};
use crate::vec::Vec3;
#[cfg(target_arch = "wasm32")]
use crate::work::HostJob;
use crate::work::{Decoded, Done, Job, Read, Work};

const HELD: usize = 768;
const RELIEF_HELD: u64 = 32 << 20;
const CAP_COLS: u16 = 64;
const CAP_ROWS: u16 = 4;
const CAP_OVERLAP: f64 = 0.25;
const GLOBE: u32 = 0;
const NORTH_CAP: u32 = 1;
const SOUTH_CAP: u32 = 2;
const RAISED_TRIANGLE_LIMIT: u64 = 2_000_000;
const SHADOW_GROWTH: f64 = 0.5;
const COARSE: u8 = 2;
const INSTALL_BYTES: usize = 1 << 19;

// What the last frame drew of the raised layers: tile parts, triangles in the main pass, and model rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Raised {
    pub tiles: usize,
    pub triangles: u64,
    pub models: u64,
}

// A pin, bubble or marker on screen for the accessibility tree; `rect` in device pixels, `id` `bubble-` + top pin's.
#[derive(Clone, Debug, PartialEq)]
pub struct Accessible {
    pub id: String,
    pub what: Accessed,
    pub label: String,
    pub rect: [f64; 4],
}

// A bubble holds `count` venues and opens by flying to its split.
#[derive(Clone, Debug, PartialEq)]
pub enum Accessed {
    Pin,
    Bubble {
        count: u32,
        lon: f64,
        lat: f64,
        zoom: f64,
    },
    Marker,
}

pub struct Map {
    gpu: Gpu,
    source: Source,
    source_generation: u64,
    work: Work,
    flight: HashSet<TileKey>,
    manifest: Option<Arc<Manifest>>,
    look: Option<Look>,
    generation: u64,
    view: Option<String>,
    light: f32,
    ground: [f32; 4],
    // The ground as a paint, once the app has set one.
    loading: Option<Table>,
    camera: Camera,
    limits: Limits,
    size: [u32; 2],
    scale: f32,
    pins: Pins,
    markers: Markers,
    glows: Glows,
    cache: Cache,
    plan: Plan,
    planned: Option<(Camera, [u32; 2], f32)>,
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
    // The ground plans of the landmarks whose models are read, in list order.
    footprints: Vec<Footprint>,
    split: landmarks::Scratch,
    // This frame's drawn footprints, their keys, and the stale tiles chosen outside the fetch list.
    shown: Vec<usize>,
    drawn_keys: HashSet<u64>,
    stand_ins: Vec<TileKey>,
    raised: Raised,
    placed_shadows_from: Option<f64>,
    raised_triangle_limit: u64,
}

enum ModelSlot {
    Asked,
    Ready(ModelMesh, Outline),
    Refused,
}

struct Held {
    slot: Slot,
    used: u64,
    // The keys of every landmark footprint that met the tile when it was read, if it holds volumes or lines.
    seen: Option<Vec<u64>>,
}

enum Slot {
    Ready(Vec<(u16, Drawn)>),
    Bad,
}

#[derive(Default)]
struct Cache {
    tiles: HashMap<TileKey, Held>,
    below: HashMap<TileKey, u32>,
    relief_bytes: u64,
    // Held tiles a landmark's model met after they were read, asked for again.
    stale: HashSet<TileKey>,
}

enum Drawn {
    Shapes(Mesh),
    Lines(Lines),
    Labels(TileLabels),
    Volumes(Volumes),
    Models(Rows),
    Relief(gpu::Relief),
}

#[derive(Default)]
struct Plan {
    bare: Vec<TileKey>,
    layers: Vec<Vec<TileKey>>,
    fetch: Vec<TileKey>,
    // The deepest zoom every shapes layer reaches: a tile held there or above, or all of them below, leaves none out.
    shapes: u8,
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
            source: Source::archive(),
            source_generation: crate::generation(),
            work: Work::new(),
            flight: HashSet::new(),
            manifest: None,
            look: None,
            generation: crate::generation(),
            view: None,
            light: 1.0,
            ground: [0.0, 0.0, 0.0, 1.0],
            loading: None,
            camera: Camera {
                lon: 0.0,
                lat: 0.0,
                zoom: 0.0,
                bearing: 0.0,
                tilt: 0.0,
            },
            limits: Limits::default(),
            size: [1, 1],
            scale: 1.0,
            pins: Pins::new(),
            markers: Markers::new(),
            glows: Glows::new(),
            cache: Cache::default(),
            plan: Plan::default(),
            planned: None,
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
            footprints: Vec::new(),
            split: landmarks::Scratch::default(),
            shown: Vec::new(),
            drawn_keys: HashSet::new(),
            stand_ins: Vec::new(),
            raised: Raised::default(),
            placed_shadows_from: None,
            raised_triangle_limit: RAISED_TRIANGLE_LIMIT,
        }
    }

    // Refused and reported if it misses the tileset, keeping the old look; a new look asks again for its files.
    pub fn set_style(&mut self, text: &str) {
        let look = Style::parse(text).and_then(|style| {
            let mut look = Look::new(&self.gpu, style);
            if let Some(manifest) = &self.manifest {
                look.bind(&self.gpu, manifest, self.view.as_deref())?;
            }
            Ok(look)
        });
        let look = match look {
            Ok(look) => look,
            Err(e) => return self.reports.push(Report::Style(e)),
        };
        self.generation = crate::generation();
        self.text.set_faces(look.faces().to_vec(), self.generation);
        self.asked.clear();
        self.models.clear();
        self.footprints.clear();
        self.cache.stale.clear();
        self.labels.forget_icons();
        self.pins.forget_icons();
        self.look = Some(look);
        self.labels.invalidate();
    }

    // Changes with every look taken, and with `clear_look`; look asks carry it.
    pub fn look_generation(&self) -> u64 {
        self.generation
    }

    // No look: the map draws as it does before any style is set.
    pub fn clear_look(&mut self) {
        self.generation = crate::generation();
        self.text.set_faces(Vec::new(), self.generation);
        self.asked.clear();
        self.models.clear();
        self.footprints.clear();
        self.cache.stale.clear();
        self.labels.forget_icons();
        self.pins.forget_icons();
        self.look = None;
        self.labels.invalidate();
    }

    // The app's language order, most preferred first; empty shows every label's local name.
    pub fn set_languages(&mut self, order: &[String]) {
        self.languages = order.to_vec();
        self.match_languages();
        self.labels.invalidate();
    }

    // A look font the map asked for; `None`: it could not be read.
    pub fn set_font(&mut self, file: &LookFile, data: Option<FontData>) {
        if file.generation == self.generation {
            self.text.set_font(&file.name, data);
            self.labels.invalidate();
        }
    }

    // The device font for an ask by its id; `None`: the device has none.
    pub fn set_device_font(&mut self, id: u64, font: Option<DeviceFont>) {
        self.text.set_device_font(id, font);
        self.labels.invalidate();
    }

    // An image as for pins, drawn centred; `None`: it could not be read, which the host reports.
    pub fn set_icon(&mut self, file: &LookFile, image: Option<Image>) {
        if file.generation != self.generation {
            return;
        }
        let name = file.name.as_str();
        let refused = image.map(|image| self.pins.set_icon(&mut self.gpu, name, image));
        self.labels
            .icon_answered(name, matches!(refused, Some(Ok(()))));
        if let Some(Err(why)) = refused {
            self.reports
                .push(Report::Text(format!("icon {name}: {why}")));
        }
    }

    // Copied; `None`: it could not be read, which the host reports; one not asked for is dropped.
    pub fn set_model(&mut self, file: &LookFile, bytes: Option<&[u8]>) {
        let name = file.name.as_str();
        if file.generation != self.generation
            || !matches!(self.models.get(name), Some(ModelSlot::Asked))
        {
            return;
        }
        let Some(bytes) = bytes else {
            self.models.insert(name.to_owned(), ModelSlot::Refused);
            return;
        };
        let landmark = self
            .look
            .as_ref()
            .is_some_and(|look| look.landmarks().iter().any(|l| l.file == name));
        self.work.submit(
            Job::Model {
                name: name.to_owned(),
                srgb: self.gpu.format().is_srgb(),
                landmark,
                generation: self.generation,
            },
            bytes,
        );
    }

    pub fn raised(&self) -> Raised {
        self.raised
    }

    // Each asked once since the last call: own pictures, look fonts, icons and models, device fonts.
    pub fn asks(&mut self) -> Vec<Ask> {
        self.gather();
        let mut out: Vec<Ask> = self.pins.wanted().into_iter().map(Ask::Picture).collect();
        out.append(&mut self.asked);
        let generation = self.generation;
        out.extend(
            self.labels
                .icon_asks()
                .into_iter()
                .map(|name| Ask::Icon(LookFile { name, generation })),
        );
        out
    }

    // The label work since the last call.
    pub fn stats(&mut self) -> Stats {
        Stats {
            glyphs: self.text.made(),
            ..self.labels.stats()
        }
    }

    // By country code; `None`, or a code the tileset has no table for (reported), draws disputed borders.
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

    // The sRGB colour drawn while there is no look, and then where no tile has come yet; until set, black and then the look's globe.
    pub fn set_ground(&mut self, [r, g, b]: [u8; 3]) {
        self.ground = self.gpu.colour_bytes([r, g, b, 255]);
        let loading = (self.loading).get_or_insert_with(|| self.gpu.table(TableKind::Palette));
        self.gpu.write(loading, &[self.ground; CLASSES]);
    }

    pub fn camera(&self) -> Camera {
        self.camera
    }

    // Clamped to the limits.
    pub fn set_camera(&mut self, camera: Camera) {
        self.camera = self.limits.clamp(camera);
    }

    // Limits that are not valid are reported and ignored; the camera is clamped to new ones. The most tilt is the feel's.
    pub fn set_limits(&mut self, limits: Limits) {
        if !limits.is_valid() {
            return self.reports.push(Report::Camera(format!(
                "limits: {limits:?} are not a zoom range within 0 to 22 and a box within ±180 and ±90"
            )));
        }
        self.limits = Limits {
            max_tilt: self.limits.max_tilt,
            ..limits
        };
        self.camera = self.limits.clamp(self.camera);
    }

    // A feel that is not valid is reported and ignored; true when taken.
    pub fn set_feel(&mut self, feel: &Feel) -> bool {
        if let Err(why) = feel.check() {
            self.reports
                .push(Report::Map(format!("{why}; the feel before is kept")));
            return false;
        }
        self.limits.max_tilt = Tilts::of(&feel.max_tilt);
        self.camera = self.limits.clamp(self.camera);
        let transition = Ease::new(feel.transition_curve);
        self.pins
            .set_feel(feel, transition, Ease::new(feel.pin_curve));
        self.markers.set_feel(feel, transition);
        self.glows.set_feel(feel, transition);
        self.labels.set_fade(feel.label_fade, transition);
        true
    }

    pub fn limits(&self) -> Limits {
        self.limits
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
        View::new(
            self.camera,
            self.size[0],
            self.size[1],
            self.scale,
            self.limits,
        )
    }

    // The whole set of kind pictures by name; a refused set is reported and keeps the one before.
    pub fn set_images(&mut self, images: Vec<(String, Image)>) {
        match self.pins.set_images(&mut self.gpu, images) {
            Ok(true) => self.labels.invalidate(),
            Ok(false) => {}
            Err(e) => self.reports.push(Report::Pins(e)),
        }
        self.markers.check(&self.pins);
    }

    // The whole set of markers; a refused set is reported and keeps the one before.
    pub fn set_markers(&mut self, markers: Vec<Marker>) {
        if let Err(e) = self.markers.set_markers(markers, &self.pins) {
            self.reports.push(Report::Markers(e));
        }
    }

    // The markers' models by name, binary glTF read as the look's are; one that cannot be read is reported.
    pub fn set_marker_models(&mut self, models: Vec<(String, Vec<u8>)>) {
        self.markers.set_models(&self.gpu, models, &self.pins);
    }

    // The whole set of glows; a refused set is reported and keeps the one before.
    pub fn set_glows(&mut self, glows: Vec<Glow>) {
        if let Err(e) = self.glows.set_glows(&self.gpu, glows) {
            self.reports.push(Report::Glows(e));
        }
    }

    // Times every glow's size by the camera's zoom; no stops: 1. Refused stops are reported and keep the ones before.
    pub fn set_glow_scale(&mut self, stops: Vec<GlowStop>) {
        if let Err(e) = self.glows.set_scale(stops) {
            self.reports.push(Report::Glows(e));
        }
    }

    // The whole set of pins; a refused set is reported and keeps the one before.
    pub fn set_pins(&mut self, pins: Vec<Pin>) {
        self.labels.invalidate();
        if let Err(e) = self.pins.set_pins(pins) {
            self.reports.push(Report::Pins(e));
        }
    }

    pub fn set_bubble(&mut self, bubble: Option<Bubble>) {
        self.pins.set_bubble(bubble);
    }

    // Pins and bubbles fade in and out across this camera zoom; one not finite is reported and ignored.
    pub fn set_pins_from_zoom(&mut self, zoom: f64) {
        self.pins.set_from(zoom);
    }

    // The zoom at placed models from which they cast, over the look's; `None` takes the look's. Refused outside 0 to 24.
    pub fn set_placed_shadows_from(&mut self, zoom: Option<f64>) {
        if let Some(z) = zoom
            && !(0.0..=24.0).contains(&z)
        {
            return self.reports.push(Report::Map(format!(
                "placed shadows from {z}: not a zoom from 0 to 24, so the one before is kept"
            )));
        }
        self.placed_shadows_from = zoom;
    }

    // The most triangles a frame draws of the tiles' raised layers, nearest first.
    pub fn set_raised_triangle_limit(&mut self, limit: u32) {
        self.raised_triangle_limit = u64::from(limit);
    }

    // One own picture, held or quietly dropped; one refused for its size is reported.
    pub fn set_picture(&mut self, name: &str, width: u32, height: u32, pixels: &[u8]) {
        if let Err(e) = self
            .pins
            .set_picture(&mut self.gpu, name, [width, height], pixels)
        {
            self.reports.push(Report::Pins(e));
        }
    }

    // The archive's credits, one per source its bake used; none before its manifest arrives.
    pub fn credits(&self) -> &[tessera::Credit] {
        self.manifest.as_ref().map_or(&[], |m| &m.credits)
    }

    // Everything the last frame drew, uncapped: markers first, then pins and bubbles by importance.
    pub fn accessibles(&self) -> Vec<Accessible> {
        let [w, h] = self.size.map(f64::from);
        let on_screen = |r: &[f64; 4]| r[2] > 0.0 && r[0] < w && r[3] > 0.0 && r[1] < h;
        let markers = self.markers.shown().map(|(m, rect)| Accessible {
            id: m.id.clone(),
            what: Accessed::Marker,
            label: m
                .accessibility_label
                .clone()
                .unwrap_or_else(|| m.shape.name().unwrap_or("circle").to_owned()),
            rect,
        });
        let mut pins: Vec<_> = self
            .pins
            .drawn()
            .iter()
            .filter(|d| on_screen(&d.rect))
            .collect();
        pins.sort_by_key(|d| self.pins.rank(d.pin));
        let pins = pins.into_iter().map(|d| {
            let pin = self.pins.pin(d.pin);
            match d.count {
                1 => Accessible {
                    id: pin.id.clone(),
                    what: Accessed::Pin,
                    label: pin
                        .accessibility_label
                        .clone()
                        .or_else(|| pin.read())
                        .unwrap_or_else(|| pin.image.clone()),
                    rect: d.rect,
                },
                count => Accessible {
                    id: format!("bubble-{}", pin.id),
                    what: Accessed::Bubble {
                        count,
                        lon: d.split[0],
                        lat: d.split[1],
                        zoom: d.split[2],
                    },
                    label: self.pins.bubble_label(count),
                    rect: d.rect,
                },
            }
        });
        markers.chain(pins).collect()
    }

    // Topmost in the last frame at a point in device pixels, or the pin of a venue name drawn there.
    pub fn pick(&self, at: [f64; 2]) -> Option<Picked> {
        let circle = || self.markers.pick_circle(&self.view(), at);
        (self.markers.pick(at).map(Picked::Marker))
            .or_else(|| self.pins.pick(at))
            .or_else(|| self.labels.pick(at).map(Picked::Pin))
            .or_else(|| circle().map(Picked::Marker))
    }

    // A slide, a fade or a placement is running, so another frame is wanted.
    pub fn busy(&self) -> bool {
        self.pins.busy()
            || self.markers.busy()
            || self.glows.busy()
            || (self.look.is_some() && self.labels.busy())
    }

    // A tile or model is being decoded: keep calling `install` until this is false.
    pub fn decoding(&self) -> bool {
        self.work.pending()
    }

    // The jobs for the host's workers since the last call, in order.
    #[cfg(target_arch = "wasm32")]
    pub fn jobs(&mut self) -> Vec<HostJob> {
        self.work.jobs()
    }

    // A host worker's result for one of `jobs`; `install` takes it in.
    #[cfg(target_arch = "wasm32")]
    pub fn done(&mut self, bytes: &[u8]) {
        if !self.work.done(bytes) {
            self.reports.push(Report::Map(
                "a decoding worker's reply cannot be read, so its tile or model is dropped"
                    .to_owned(),
            ));
        }
    }

    // Forgets the tiles; `wanted` starts again from the archive's first bytes.
    pub fn reset_archive(&mut self) {
        self.reset(Source::archive());
    }

    // Forgets the tiles; `wanted` starts again from the tile set's manifest.
    pub fn reset_tile_set(&mut self) {
        self.reset(Source::tile_set());
    }

    fn reset(&mut self, source: Source) {
        self.source = source;
        self.source_generation = crate::generation();
        self.flight.clear();
        self.manifest = None;
        self.cache = Cache::default();
        self.planned = None;
        if let Some(look) = &mut self.look {
            look.layers.clear();
            look.labels.clear();
        }
        self.labels.invalidate();
    }

    // Parts the view lacks, most important first: directories or manifest, the cover two zooms up, then centre out.
    pub fn wanted(&mut self) -> Wanted {
        let needs = self.source.needs();
        if !needs.is_empty() || self.manifest.is_none() {
            return Wanted {
                structure: needs.len(),
                parts: needs,
            };
        }
        self.replan();
        let (mut leaves, mut tiles) = (Vec::new(), Vec::new());
        let mut listed = HashSet::new();
        for &key in self.plan.fetch.iter().chain(&self.stand_ins) {
            if let Some(held) = self.cache.tiles.get_mut(&key) {
                held.used = self.frame;
                if !self.cache.stale.contains(&key) {
                    continue;
                }
            }
            if self.flight.contains(&key) {
                continue;
            }
            match self.source.lookup(key) {
                Lookup::Leaf(part, at) => {
                    self.source.ask_leaf(part, at);
                    if listed.insert(part) {
                        leaves.push(part);
                    }
                }
                Lookup::Tile(part) => {
                    self.source.ask_tile(part, key);
                    if listed.insert(part) {
                        tiles.push(part);
                    }
                }
                Lookup::Missing => {
                    self.cache
                        .insert(key, Slot::Ready(Vec::new()), None, self.frame)
                }
            }
        }
        self.source.settle(&listed);
        let structure = leaves.len();
        leaves.extend(tiles);
        Wanted {
            parts: leaves,
            structure,
        }
    }

    // The bytes of a part `wanted` listed, now or before; a short range means the archive ends early, no bytes for a tile set's tile an empty tile.
    pub fn deliver(&mut self, part: Part, bytes: &[u8]) {
        for got in self.source.deliver(part, bytes) {
            match got {
                Got::Manifest(manifest) => self.arrived(manifest),
                Got::Tile(key, _) | Got::Empty(key)
                    if self.flight.contains(&key)
                        || self.cache.tiles.contains_key(&key)
                            && !self.cache.stale.contains(&key) => {}
                Got::Tile(key, bytes) => self.decode(key, bytes),
                Got::Empty(key) => {
                    self.cache
                        .insert(key, Slot::Ready(Vec::new()), None, self.frame)
                }
                Got::Bad(message) => self.reports.push(Report::Archive(message)),
            }
        }
    }

    // What went wrong since the last call; the map keeps drawing what it has.
    pub fn reports(&mut self) -> Vec<Report> {
        let pins = self.pins.reports().into_iter().map(Report::Pins);
        self.reports.extend(pins);
        let markers = self.markers.reports().into_iter().map(Report::Markers);
        self.reports.extend(markers);
        let gpu = self.gpu.errors().into_iter().map(Report::Gpu);
        self.reports.extend(gpu);
        let text = self.text.reports().into_iter().map(Report::Text);
        self.reports.extend(text);
        std::mem::take(&mut self.reports)
    }

    // `now` in seconds on the host's clock; `target`, sized by `resize`, is taken after the CPU work; `None` draws nothing.
    pub fn render(&mut self, now: f64, target: impl FnOnce() -> Option<wgpu::TextureView>) {
        self.frame += 1;
        let view = self.view();
        let mut globals = view.globals();
        let markers = self.markers.frame(&self.gpu, &self.pins, &view, now);
        let mut sprites = self.pins.frame(&view, now, self.markers.blocks());
        sprites.extend(markers);
        self.glows.frame(now);
        self.text.begin();
        self.raised = Raised::default();
        let Some(look) = &self.look else {
            let overlay = Overlay {
                sprites: &sprites,
                icons: 0,
                text: None,
            };
            let lighting = Lighting::default();
            let mut calls = Vec::new();
            self.markers.circles(&mut calls);
            self.glows.draw(&view, self.gpu.gamma(), &mut calls);
            if let Some(target) = target() {
                self.gpu.draw(
                    &target,
                    self.size,
                    self.ground,
                    &globals,
                    &lighting,
                    &calls,
                    overlay,
                );
            }
            return;
        };
        let drawn: Vec<usize> = look.layers.iter().map(|l| l.layer).collect();
        let labelled: Vec<usize> = look.labels.iter().map(|l| l.layer).collect();
        self.replan();
        let chosen = self.choose(&drawn);
        let label_tiles = self.choose(&labelled);
        let come: Vec<Vec<TileKey>> = (self.plan.bare.iter())
            .map(|&key| self.cache.come(key, self.plan.shapes, self.frame))
            .collect();
        let mut shown = std::mem::take(&mut self.shown);
        self.shown_landmarks(&chosen, &mut shown);
        self.stand_ins.clear();
        for pick in chosen.iter().flatten() {
            if self.cache.stale.contains(&pick.key)
                && !self.plan.fetch.contains(&pick.key)
                && !self.stand_ins.contains(&pick.key)
            {
                self.stand_ins.push(pick.key);
            }
        }
        let (glyphs, mut icons) = self.place(&view, &label_tiles, &shown, now);
        self.text
            .prepare(self.gpu.device(), self.gpu.queue(), &glyphs);
        let below = icons.len();
        icons.extend(sprites);
        self.gather();
        let look = self.look.as_mut().expect("checked above");
        let edge_depth = view.edge_depth();
        let space = look.paint(&self.gpu, self.camera, self.light, self.scale, edge_depth);
        let light = look.light(self.camera.zoom);
        let look = self.look.as_ref().expect("checked above");
        globals.haze = look.haze(&self.gpu, view.camera());
        let mut drawn_keys = std::mem::take(&mut self.drawn_keys);
        drawn_keys.clear();
        drawn_keys.extend(shown.iter().map(|&i| self.footprints[i].key));
        let in_picture: Vec<usize> = (shown.iter().copied())
            .filter(|&i| {
                let footprint = &self.footprints[i];
                let l = &look.landmarks()[footprint.entry];
                let Some(ModelSlot::Ready(mesh, ..)) = self.models.get(&l.file) else {
                    return false;
                };
                let foot = point(l.at[0].to_radians(), l.at[1].to_radians());
                let rise = f64::from(mesh.top) * f64::from(l.size) / f64::from(SIZE_ONE);
                let spread = footprint.reach_m() * SQRT_2 + light.darkens_m(rise);
                view.meets(foot, spread / EARTH_RADIUS_M, rise)
            })
            .collect();
        let first = in_picture.iter().fold(Raised::default(), |r, &i| {
            let file = &look.landmarks()[self.footprints[i].entry].file;
            match self.models.get(file) {
                Some(ModelSlot::Ready(mesh, ..)) => Raised {
                    triangles: r.triangles + mesh.triangles(),
                    models: r.models + 1,
                    ..r
                },
                _ => r,
            }
        });
        let mut found = raised_tiles(look, &chosen, &self.cache);
        let limit = self.raised_triangle_limit;
        let (kept, raised) = budget(&view, look, &found, &self.models, &drawn_keys, first, limit);
        found.retain(|(i, pick, _)| kept.contains(&(*i, pick.key)));
        self.raised = raised;
        let mut wanted: Vec<&str> = found
            .iter()
            .flat_map(|&(i, _, d)| {
                match d {
                    Drawn::Models(rows) => rows.runs.as_slice(),
                    _ => &[],
                }
                .iter()
                .filter_map(move |run| look.model(&look.layers[i], run.model).map(|(f, _)| f))
            })
            .collect();
        wanted.sort_unstable();
        wanted.dedup();
        let zoom = self.camera.zoom;
        let centre = point(self.camera.lon.to_radians(), self.camera.lat.to_radians());
        let mut near: Vec<(f64, &str)> = look
            .landmarks()
            .iter()
            .filter(|l| !self.models.contains_key(&l.file) && zoom >= f64::from(l.from) - 1.0)
            .filter(|l| {
                let asked = landmarks::asked(l);
                self.plan.bare.iter().any(|&k| landmarks::meets(asked, k))
            })
            .map(|l| {
                let at = point(l.at[0].to_radians(), l.at[1].to_radians());
                ((at - centre).length(), l.file.as_str())
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for file in wanted.into_iter().chain(near.into_iter().map(|(_, f)| f)) {
            if self.models.contains_key(file) {
                continue;
            }
            self.models.insert(file.to_owned(), ModelSlot::Asked);
            self.asked.push(Ask::Model(LookFile {
                name: file.to_owned(),
                generation: self.generation,
            }));
        }
        let raising = !found.is_empty() || !in_picture.is_empty() || self.markers.raised();
        let casts = raising && light.strongest() > 0.0;
        globals.sun = light.sun(casts);
        if casts {
            [globals.shadow_x, globals.shadow_y, globals.shadow_z] = light.rows(&view);
        }
        let shades = raising && (light.shadow > 0.0 || light.occlusion > 0.0);
        let lighting = light.lighting(&view, self.gpu.gamma());
        let mut calls = Vec::new();
        for (i, layer) in look.layers.iter().enumerate() {
            let from = self
                .placed_shadows_from
                .or(look.shadows_from(layer).map(f64::from));
            for pipe in [Pipe::Roof, Pipe::Wall, Pipe::Model] {
                for &(_, pick, drawn) in found.iter().filter(|(l, _, _)| *l == i) {
                    let volume = |geometry| DrawCall {
                        pipe,
                        paint: layer.table.as_ref().map(|t| &t.group),
                        geometry,
                        uniform: DrawUniform {
                            cap: [1.0, 0.0, 0.0, 1.0],
                            ..uniform(pick)
                        },
                    };
                    match (pipe, drawn) {
                        (Pipe::Roof, Drawn::Volumes(v)) => {
                            calls.push(volume(Geometry::Roofs(v, &drawn_keys)));
                        }
                        (Pipe::Wall, Drawn::Volumes(v)) => {
                            calls.push(volume(Geometry::Walls(v, &drawn_keys)));
                        }
                        (Pipe::Model, Drawn::Models(rows)) => {
                            let reach = reach(&view, from, pick.key);
                            for run in &rows.runs {
                                if let Some((mesh, paint)) =
                                    ready(look, layer, run.model, &self.models)
                                {
                                    let geometry = Geometry::Model(mesh, rows, *run);
                                    calls.push(model_call(
                                        geometry,
                                        mesh.top,
                                        paint,
                                        DrawUniform {
                                            reach,
                                            ..uniform(pick)
                                        },
                                    ));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if let Some(rows) = look.landmark_rows() {
            for &i in &in_picture {
                let entry = self.footprints[i].entry;
                let l = &look.landmarks()[entry];
                if let (Some(ModelSlot::Ready(mesh, ..)), Some(paint)) =
                    (self.models.get(&l.file), look.landmark_paint(entry))
                {
                    let geometry = Geometry::Model(mesh, rows, rows.runs[entry]);
                    let at = DrawUniform {
                        origin: [l.world[0], l.world[1], 0, 0],
                        ..DrawUniform::default()
                    };
                    let mut call = model_call(geometry, mesh.top, paint, at);
                    call.uniform.cap[2] = 1.0;
                    calls.push(call);
                }
            }
        }
        let sky = |pass| DrawCall {
            pipe: Pipe::Sky(pass),
            paint: Some(look.sky()),
            geometry: Geometry::Screen,
            uniform: DrawUniform::default(),
        };
        if look.stars() && edge_depth < 0.0 {
            calls.push(sky(SkyPass::Stars));
        }
        let loading = self.loading.as_ref().map_or(look.base(), |t| &t.group);
        let edge = (MAX_LAT - CAP_OVERLAP).to_radians() as f32;
        let rows = f32::from(CAP_ROWS);
        for (mesh, (cap, south)) in self.caps.iter().zip([
            ([FRAC_PI_2, edge, rows, 0.0], 0),
            ([-edge, -FRAC_PI_2, rows, 0.0], 1),
        ]) {
            let waits = (self.plan.bare.iter().zip(&come)).any(|(&key, come)| {
                let beside = ((1 << key.z) - 1) * south;
                key.y == beside && *come != [key]
            });
            calls.push(DrawCall {
                pipe: Pipe::Cap,
                paint: Some(if waits { loading } else { look.base() }),
                geometry: Geometry::Mesh(mesh),
                uniform: DrawUniform {
                    cap,
                    ..DrawUniform::default()
                },
            });
        }
        let bare = |key: TileKey, paint| DrawCall {
            pipe: Pipe::Tile,
            paint: Some(paint),
            geometry: Geometry::Mesh(&self.grids[usize::from(key.z / 2).min(6)]),
            uniform: uniform(Pick::whole(key)),
        };
        for (&key, come) in self.plan.bare.iter().zip(&come) {
            if *come != [key] {
                calls.push(bare(key, loading));
            }
            calls.extend(come.iter().map(|&k| bare(k, look.base())));
        }
        let mut clouds = look.clouds(self.camera.zoom);
        for (layer, picks) in look.layers.iter().zip(&chosen) {
            if layer.raised || layer.hidden {
                continue;
            }
            if clouds && look.lines(layer) {
                calls.push(sky(SkyPass::Clouds));
                clouds = false;
            }
            let paint = layer.table.as_ref().map(|t| &t.group);
            let drawn: Vec<(Pick, &Drawn)> = picks
                .iter()
                .filter_map(|&pick| self.cache.layer(pick.key, layer.layer).map(|d| (pick, d)))
                .collect();
            let mut levels = BTreeSet::new();
            for &(pick, d) in &drawn {
                match d {
                    Drawn::Shapes(mesh) => calls.push(DrawCall {
                        pipe: Pipe::Tile,
                        paint,
                        geometry: Geometry::Mesh(mesh),
                        uniform: uniform(pick),
                    }),
                    Drawn::Lines(lines) => levels.extend(lines.runs.iter().map(|r| r.level)),
                    Drawn::Relief(relief) => calls.push(DrawCall {
                        pipe: Pipe::Relief,
                        paint,
                        geometry: Geometry::Relief(
                            &self.grids[usize::from(pick.key.z / 2).min(6)],
                            relief,
                        ),
                        uniform: DrawUniform {
                            cap: [relief.base, 0.0, 0.0, 0.0],
                            ..uniform(pick)
                        },
                    }),
                    Drawn::Labels(_) | Drawn::Volumes(..) | Drawn::Models(_) => {}
                }
            }
            for level in levels {
                let passes: &[Pipe] = match layer.edges {
                    true => &[Pipe::Edge, Pipe::Line],
                    false => &[Pipe::Line],
                };
                for &pipe in passes {
                    for &(pick, d) in &drawn {
                        let Drawn::Lines(lines) = d else { continue };
                        if let Some(run) = lines.runs.iter().find(|r| r.level == level) {
                            calls.push(DrawCall {
                                pipe,
                                paint,
                                geometry: Geometry::Run(
                                    lines,
                                    *run,
                                    &drawn_keys,
                                    &layer.under_landmark,
                                ),
                                uniform: uniform(pick),
                            });
                        }
                    }
                }
            }
        }
        if clouds {
            calls.push(sky(SkyPass::Clouds));
        }
        if shades {
            for &key in &self.plan.bare {
                calls.push(DrawCall {
                    pipe: Pipe::Shade,
                    paint: None,
                    geometry: Geometry::Mesh(&self.grids[usize::from(key.z / 2).min(6)]),
                    uniform: uniform(Pick::whole(key)),
                });
            }
        }
        if globals.haze[3] > 0.0 {
            calls.push(sky(SkyPass::Haze));
        }
        self.markers.circles(&mut calls);
        self.glows.draw(&view, self.gpu.gamma(), &mut calls);
        self.markers.models(&mut calls);
        if look.glow_width(self.camera.zoom) > 0.0 && edge_depth < 0.0 {
            calls.push(sky(SkyPass::Glow));
        }
        let overlay = Overlay {
            sprites: &icons,
            icons: below,
            text: Some(&self.text),
        };
        if let Some(target) = target() {
            self.gpu.draw(
                &target, self.size, space, &globals, &lighting, &calls, overlay,
            );
        }
        self.cache.evict(self.frame);
        self.shown = shown;
        self.drawn_keys = drawn_keys;
    }

    fn place(
        &mut self,
        view: &View,
        label_tiles: &[Vec<Pick>],
        shown: &[usize],
        now: f64,
    ) -> (Vec<GlyphInstance>, Vec<Sprite>) {
        let Some(look) = &self.look else {
            return (Vec::new(), Vec::new());
        };
        let sources = look
            .labels
            .iter()
            .zip(label_tiles)
            .map(|(look, picks)| {
                let mut tiles: Vec<(Pick, &TileLabels)> = picks
                    .iter()
                    .filter_map(|&pick| match self.cache.layer(pick.key, look.layer) {
                        Some(Drawn::Labels(t)) => Some((pick, t)),
                        _ => None,
                    })
                    .collect();
                tiles.sort_by_key(|(pick, _)| Reverse(pick.key.z));
                labels::Source { look, tiles }
            })
            .collect();
        let scene = Scene {
            view,
            sources,
            languages: self.manifest.as_ref().map_or(&[], |m| &m.languages[..]),
            columns: &self.columns,
            pins: &self.pins,
            blocks: self.markers.blocks(),
            titles: look.titles(),
            light: self.light,
            landmarks: landmarks(look, &self.footprints, shown, &self.models),
        };
        self.labels.frame(&scene, &mut self.text, &self.gpu, now)
    }

    // The footprints of the landmarks drawn this frame: at or past their zoom, their models read, in view, and
    // every chosen volume or line tile they meet read with them.
    fn shown_landmarks(&self, chosen: &[Vec<Pick>], shown: &mut Vec<usize>) {
        shown.clear();
        let Some(look) = &self.look else {
            return;
        };
        let zoom = self.camera.zoom;
        shown.extend((0..self.footprints.len()).filter(|&i| {
            let f = &self.footprints[i];
            let l = &look.landmarks()[f.entry];
            zoom >= f64::from(l.from)
                && matches!(self.models.get(&l.file), Some(ModelSlot::Ready(..)))
                && self.plan.bare.iter().any(|&k| f.meets(k))
        }));
        for (layer, picks) in look.layers.iter().zip(chosen) {
            if !(layer.raised || layer.hides_under_landmarks()) {
                continue;
            }
            for p in picks {
                if let Some(seen) = self.cache.tiles.get(&p.key).and_then(|h| h.seen.as_ref()) {
                    shown.retain(|&i| {
                        let f = &self.footprints[i];
                        !f.meets(p.key) || seen.contains(&f.key)
                    });
                }
            }
        }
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

    fn choose(&mut self, layers: &[usize]) -> Vec<Vec<Pick>> {
        let (Some(manifest), Some(max_zoom)) = (&self.manifest, self.source.max_zoom()) else {
            return Vec::new();
        };
        self.cache
            .choose(&self.plan, manifest, max_zoom, layers, self.frame)
    }

    fn replan(&mut self) {
        let stamp = (self.camera, self.size, self.scale);
        if self.planned == Some(stamp) {
            return;
        }
        self.planned = Some(stamp);
        self.plan = plan(
            &self.view(),
            self.manifest.as_deref(),
            self.source.max_zoom(),
        );
    }

    fn arrived(&mut self, manifest: Manifest) {
        self.view = held_view(&manifest, self.view.take(), &mut self.reports);
        if let Some(look) = &mut self.look
            && let Err(e) = look.bind(&self.gpu, &manifest, self.view.as_deref())
        {
            self.look = None;
            self.footprints.clear();
            self.cache.stale.clear();
            self.reports.push(Report::Style(e));
        }
        self.manifest = Some(Arc::new(manifest));
        self.planned = None;
        self.match_languages();
        self.labels.invalidate();
    }

    fn decode(&mut self, key: TileKey, bytes: &[u8]) {
        let Some(manifest) = &self.manifest else {
            return;
        };
        let sent = self.work.submit(
            Job::Tile {
                key,
                manifest: Arc::clone(manifest),
                generation: self.source_generation,
            },
            bytes,
        );
        if sent {
            self.flight.insert(key);
        }
    }

    // Takes in what the workers decoded, up to about `INSTALL_BYTES` a call so no frame is long; true when anything changed, so a frame is wanted.
    pub fn install(&mut self) -> bool {
        let mut installed = false;
        let mut bytes = 0;
        while bytes < INSTALL_BYTES
            && let Some(done) = self.work.finished()
        {
            bytes += done.bytes();
            match done {
                Done::Tile {
                    key,
                    generation,
                    layers,
                } if generation == self.source_generation => {
                    self.flight.remove(&key);
                    self.install_tile(key, layers);
                    installed = true;
                }
                Done::Model {
                    name,
                    generation,
                    read,
                } if generation == self.generation => {
                    self.install_model(name, read);
                    installed = true;
                }
                Done::Tile { .. } | Done::Model { .. } => {}
            }
        }
        installed
    }

    fn install_tile(&mut self, key: TileKey, layers: Result<Vec<Decoded>, String>) {
        let mut seen = None;
        let slot = match layers {
            Ok(layers) => Slot::Ready(
                layers
                    .into_iter()
                    .filter_map(|layer| match layer {
                        Decoded::Layer(Layer::Shapes(l)) if !l.indices.is_empty() => Some((
                            l.layer,
                            Drawn::Shapes(self.gpu.mesh(&l.corners, &l.classes, &l.indices)),
                        )),
                        Decoded::Layer(Layer::Lines(mut l)) if !l.points.is_empty() => {
                            let (stretches, met) =
                                landmarks::clip(&mut l, key, &self.footprints, &mut self.split);
                            seen = Some(met);
                            Some((l.layer, Drawn::Lines(self.gpu.lines(&l.points, stretches))))
                        }
                        Decoded::Layer(Layer::Labels(l)) if !l.candidates.is_empty() => {
                            Some((l.layer, Drawn::Labels(TileLabels::new(key, l))))
                        }
                        Decoded::Layer(Layer::Volumes(mut l)) if !l.corners.is_empty() => {
                            let (groups, met) =
                                landmarks::split(&mut l, key, &self.footprints, &mut self.split);
                            seen = Some(met);
                            let volumes = self.gpu.volumes(&l.corners, &l.indices, groups);
                            Some((l.layer, Drawn::Volumes(volumes)))
                        }
                        Decoded::Layer(Layer::Models(l)) if !l.rows.is_empty() => {
                            Some((l.layer, Drawn::Models(self.gpu.rows(&l.rows))))
                        }
                        Decoded::Relief {
                            layer,
                            texels,
                            side,
                            base,
                        } => Some((layer, Drawn::Relief(self.gpu.relief(&texels, side, base)))),
                        Decoded::Layer(_) => None,
                    })
                    .collect(),
            ),
            Err(error) => {
                self.reports.push(Report::Tile { key, error });
                Slot::Bad
            }
        };
        self.cache.insert(key, slot, seen, self.frame);
    }

    fn install_model(&mut self, name: String, read: Result<Read, ModelError>) {
        if !matches!(self.models.get(&name), Some(ModelSlot::Asked)) {
            return;
        }
        let slot = match read {
            Ok(read) => {
                if let (Some(look), Some(plan)) = (&self.look, &read.plan) {
                    for (entry, l) in look.landmarks().iter().enumerate() {
                        if l.file == name {
                            let footprint = Footprint::new(entry, l, plan);
                            let reach = footprint.reach_m();
                            if reach > LANDMARK_ASK_REACH_M {
                                self.reports.push(Report::Model(format!(
                                    "{name}: reaches {reach:.0} m from its at, past the {LANDMARK_ASK_REACH_M:.0} m within which a landmark is asked"
                                )));
                            }
                            self.cache.mark_stale(&footprint);
                            let at = self.footprints.partition_point(|f| f.entry < entry);
                            self.footprints.insert(at, footprint);
                        }
                    }
                }
                ModelSlot::Ready(self.gpu.model(&read.data), read.outline)
            }
            Err(why) => {
                self.reports.push(Report::Model(format!("{name}: {why}")));
                ModelSlot::Refused
            }
        };
        self.models.insert(name, slot);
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
            Slot::Bad => 0,
        }
    }
}

impl Cache {
    fn layer(&self, key: TileKey, layer: usize) -> Option<&Drawn> {
        match &self.tiles.get(&key)?.slot {
            Slot::Ready(drawn) => drawn
                .iter()
                .find(|(l, _)| usize::from(*l) == layer)
                .map(|(_, d)| d),
            Slot::Bad => None,
        }
    }

    fn insert(&mut self, key: TileKey, slot: Slot, seen: Option<Vec<u64>>, frame: u64) {
        self.remove(key);
        let held = Held {
            slot,
            used: frame,
            seen,
        };
        self.relief_bytes += held.relief_bytes();
        if matches!(held.slot, Slot::Ready(_)) {
            let mut up = key.parent();
            while let Some(t) = up {
                *self.below.entry(t).or_default() += 1;
                up = t.parent();
            }
        }
        self.tiles.insert(key, held);
    }

    fn remove(&mut self, key: TileKey) {
        self.stale.remove(&key);
        let Some(held) = self.tiles.remove(&key) else {
            return;
        };
        self.relief_bytes -= held.relief_bytes();
        if matches!(held.slot, Slot::Ready(_)) {
            let mut up = key.parent();
            while let Some(t) = up {
                if let Some(n) = self.below.get_mut(&t) {
                    *n -= 1;
                    if *n == 0 {
                        self.below.remove(&t);
                    }
                }
                up = t.parent();
            }
        }
    }

    // Marks each held volume or line tile the footprint meets and was not read with.
    fn mark_stale(&mut self, footprint: &Footprint) {
        for (&key, held) in &self.tiles {
            let unread = held
                .seen
                .as_ref()
                .is_some_and(|seen| !seen.contains(&footprint.key));
            if unread && footprint.meets(key) {
                self.stale.insert(key);
            }
        }
    }

    fn evict(&mut self, frame: u64) {
        if self.tiles.len() <= HELD && self.relief_bytes <= RELIEF_HELD {
            return;
        }
        let mut old: Vec<(u64, TileKey)> = self
            .tiles
            .iter()
            .filter(|(_, h)| h.used < frame)
            .map(|(k, h)| (h.used, *k))
            .collect();
        old.sort_unstable_by_key(|&(used, _)| used);
        for (_, key) in old {
            if self.tiles.len() <= HELD && self.relief_bytes <= RELIEF_HELD {
                break;
            }
            self.remove(key);
        }
    }

    fn ready(&mut self, key: TileKey, frame: u64) -> bool {
        self.tiles.get_mut(&key).is_some_and(|held| {
            held.used = frame;
            matches!(held.slot, Slot::Ready(_))
        })
    }

    fn choose(
        &mut self,
        plan: &Plan,
        manifest: &Manifest,
        max_zoom: u8,
        layers: &[usize],
        frame: u64,
    ) -> Vec<Vec<Pick>> {
        let mut out = Vec::with_capacity(layers.len());
        for &layer in layers {
            let info = &manifest.layers[layer];
            let mut whole = Vec::new();
            let mut under: HashMap<TileKey, Vec<TileKey>> = HashMap::new();
            for &key in plan.layers.get(layer).map_or(&[][..], Vec::as_slice) {
                if self.ready(key, frame) {
                    whole.push(Pick::whole(key));
                    continue;
                }
                let deepest = baked(manifest, key, max_zoom).min(info.max_zoom);
                let mut open = Vec::new();
                self.descend(key, deepest, frame, &mut whole, &mut open);
                if open.is_empty() {
                    continue;
                }
                let mut up = key.parent().filter(|t| t.z >= info.min_zoom);
                while let Some(t) = up
                    && !self.ready(t, frame)
                {
                    up = t.parent().filter(|t| t.z >= info.min_zoom);
                }
                if let Some(ancestor) = up {
                    under.entry(ancestor).or_default().append(&mut open);
                }
            }
            let mut picks: Vec<Pick> = under
                .into_iter()
                .flat_map(|(tile, keys)| parts(tile, &keys))
                .collect();
            picks.sort_unstable_by_key(|p| {
                let (k, s) = (p.key, p.square);
                (k.z, k.y, k.x, s.z, s.y, s.x)
            });
            picks.append(&mut whole);
            out.push(picks);
        }
        out
    }

    // The parts of a view tile whose tiles have come: all of it under a held tile, else the held tiles below it.
    fn come(&mut self, tile: TileKey, deepest: u8, frame: u64) -> Vec<TileKey> {
        let key = tile.ancestor(deepest);
        let mut up = Some(key);
        while let Some(t) = up {
            if self.ready(t, frame) {
                return vec![tile];
            }
            up = t.parent();
        }
        let mut below = Vec::new();
        self.descend(key, deepest, frame, &mut below, &mut Vec::new());
        below.into_iter().map(|pick| pick.key).collect()
    }

    fn descend(
        &mut self,
        key: TileKey,
        deepest: u8,
        frame: u64,
        out: &mut Vec<Pick>,
        open: &mut Vec<TileKey>,
    ) {
        if key.z >= deepest || !self.below.contains_key(&key) {
            open.push(key);
            return;
        }
        for child in key.children() {
            if self.ready(child, frame) {
                out.push(Pick::whole(child));
            } else {
                self.descend(child, deepest, frame, out, open);
            }
        }
    }
}

fn parts(tile: TileKey, under: &[TileKey]) -> Vec<Pick> {
    let mut squares: HashMap<TileKey, u8> = HashMap::new();
    let mut rising = under.to_vec();
    while let Some(key) = rising.pop() {
        let Some(square) = key.parent() else {
            continue;
        };
        let quadrants = squares.entry(square).or_default();
        *quadrants |= 1 << key.quadrant();
        if *quadrants == ALL && square != tile {
            squares.remove(&square);
            rising.push(square);
        }
    }
    squares
        .into_iter()
        .map(|(square, quadrants)| Pick {
            key: tile,
            square,
            quadrants,
        })
        .collect()
}

fn plan(view: &View, manifest: Option<&Manifest>, max_zoom: Option<u8>) -> Plan {
    let bare = view.cover();
    let (Some(manifest), Some(max_zoom)) = (manifest, max_zoom) else {
        return Plan {
            bare,
            ..Plan::default()
        };
    };
    let layers: Vec<Vec<TileKey>> = manifest
        .layers
        .iter()
        .map(|info| {
            let mut seen = HashSet::new();
            bare.iter()
                .filter_map(|t| {
                    let z = t.z.min(asked(manifest, *t, max_zoom)).min(info.max_zoom);
                    let drawn = z.min(baked(manifest, *t, max_zoom));
                    (drawn >= info.min_zoom).then(|| t.ancestor(z))
                })
                .filter(|t| seen.insert(*t))
                .collect()
        })
        .collect();
    let (mut coarse, mut fine) = (Vec::new(), Vec::new());
    for (info, keys) in manifest.layers.iter().zip(&layers) {
        for &key in keys {
            coarse.push(key.ancestor(key.z.saturating_sub(COARSE).max(info.min_zoom)));
            fine.push(key.ancestor(baked(manifest, key, max_zoom)));
        }
    }
    let camera = view.camera();
    let centre = point(camera.lon.to_radians(), camera.lat.to_radians());
    let mut seen = HashSet::new();
    let fetch = nearest(coarse, centre)
        .into_iter()
        .chain(nearest(fine, centre))
        .filter(|t| seen.insert(*t))
        .collect();
    let shapes = (manifest.layers.iter())
        .filter(|info| info.kind == Kind::Shapes)
        .map(|info| info.max_zoom)
        .fold(max_zoom, u8::min);
    Plan {
        bare,
        layers,
        fetch,
        shapes,
    }
}

// The deepest zoom baked over a tile: its detail box's or the base's, at most the archive's.
fn baked(manifest: &Manifest, t: TileKey, max_zoom: u8) -> u8 {
    manifest.deepest(t.z, t.x, t.y).min(max_zoom)
}

// The zoom a view tile is asked at: what is baked over it, but outside every box at least the boxes' first zoom, so no
// base tile drawn whole straddles a box; `choose` draws such a key from its baked ancestor, clipped, and it is never fetched.
fn asked(manifest: &Manifest, t: TileKey, max_zoom: u8) -> u8 {
    let deepest = baked(manifest, t, max_zoom);
    let first = manifest.detail.iter().map(|d| d.r#box.zoom).min();
    first.map_or(deepest, |f| deepest.max(f.min(max_zoom)))
}

fn nearest(mut keys: Vec<TileKey>, centre: Vec3) -> Vec<TileKey> {
    let place = |k: &TileKey| (k.z, k.y, k.x);
    keys.sort_unstable_by_key(place);
    keys.dedup();
    let mut by: Vec<(f64, TileKey)> = keys
        .into_iter()
        .map(|k| {
            let mid = tile_point(k.z, f64::from(k.x) + 0.5, f64::from(k.y) + 0.5);
            ((mid - centre).length(), k)
        })
        .collect();
    by.sort_by(|a, b| a.0.total_cmp(&b.0));
    by.into_iter().map(|(_, k)| k).collect()
}

fn raised_tiles<'a>(
    look: &Look,
    chosen: &[Vec<Pick>],
    cache: &'a Cache,
) -> Vec<(usize, Pick, &'a Drawn)> {
    let mut out = Vec::new();
    for (i, (layer, picks)) in look.layers.iter().zip(chosen).enumerate() {
        if !layer.raised {
            continue;
        }
        for &pick in picks {
            if let Some(d) = cache.layer(pick.key, layer.layer) {
                out.push((i, pick, d));
            }
        }
    }
    out
}

// Which raised layers of which tiles a frame draws after the landmarks in `first`: layers later in the style first,
// each from its nearest tile.
fn budget(
    view: &View,
    look: &Look,
    found: &[(usize, Pick, &Drawn)],
    models: &HashMap<String, ModelSlot>,
    drawn: &HashSet<u64>,
    first: Raised,
    limit: u64,
) -> (HashSet<(usize, TileKey)>, Raised) {
    let mut costs: HashMap<(usize, TileKey), (f64, u64, u64)> = HashMap::new();
    for &(i, pick, d) in found {
        let near = view.distance(pick.square);
        if let Some(cost) = costs.get_mut(&(i, pick.key)) {
            cost.0 = cost.0.min(near);
            continue;
        }
        let mut cost = (near, 0, 0);
        match d {
            Drawn::Volumes(v) => cost.1 = v.shown_triangles(drawn),
            Drawn::Models(rows) => {
                for run in &rows.runs {
                    if let Some((mesh, _)) = ready(look, &look.layers[i], run.model, models) {
                        cost.1 += mesh.triangles() * u64::from(run.count);
                        cost.2 += u64::from(run.count);
                    }
                }
            }
            _ => {}
        }
        costs.insert((i, pick.key), cost);
    }
    let mut order: Vec<_> = costs.into_iter().collect();
    order.sort_by(|((i, k), a), ((j, l), b)| {
        j.cmp(i)
            .then(a.0.total_cmp(&b.0))
            .then((k.z, k.y, k.x).cmp(&(l.z, l.y, l.x)))
    });
    let mut kept = HashSet::new();
    let mut tiles = HashSet::new();
    let mut raised = first;
    for ((i, key), (_, triangles, rows)) in order {
        if raised.triangles + triangles > limit {
            break;
        }
        raised.triangles += triangles;
        raised.models += rows;
        tiles.insert(key);
        kept.insert((i, key));
    }
    raised.tiles = tiles.len();
    (kept, raised)
}

// The landmarks drawn, with their outlines.
fn landmarks<'a>(
    look: &Look,
    footprints: &[Footprint],
    shown: &[usize],
    models: &'a HashMap<String, ModelSlot>,
) -> Vec<Landmark<'a>> {
    shown
        .iter()
        .filter_map(|&i| {
            let l = &look.landmarks()[footprints[i].entry];
            let Some(ModelSlot::Ready(_, outline)) = models.get(&l.file) else {
                return None;
            };
            Some(Landmark {
                anchor: point(l.at[0].to_radians(), l.at[1].to_radians()),
                turn: f64::from(l.turn) * TAU / 65_536.0,
                scale: f64::from(l.size) / f64::from(SIZE_ONE),
                outline,
            })
        })
        .collect()
}

fn ready<'a>(
    look: &Look,
    layer: &LayerLook,
    class: u32,
    models: &'a HashMap<String, ModelSlot>,
) -> Option<(&'a ModelMesh, ModelPaint)> {
    let (file, paint) = look.model(layer, class)?;
    match models.get(file) {
        Some(ModelSlot::Ready(mesh, ..)) => Some((mesh, paint)),
        _ => None,
    }
}

// A model draw, floodlit where its paint is lit.
fn model_call<'a>(
    geometry: Geometry<'a>,
    top: f32,
    paint: ModelPaint,
    uniform: DrawUniform,
) -> DrawCall<'a> {
    let (pipe, flood) = match paint.flood {
        Some([r, g, b]) => (Pipe::Floodlit, [r, g, b, top]),
        None => (Pipe::Model, [0.0; 4]),
    };
    DrawCall {
        pipe,
        paint: None,
        geometry,
        uniform: DrawUniform {
            cap: [1.0, 0.0, 0.0, 1.0],
            tint: paint.tint,
            flood,
            ..uniform
        },
    }
}

fn uniform(pick: Pick) -> DrawUniform {
    DrawUniform {
        origin: pick.key.origin(),
        cap: [0.0; 4],
        clip: pick.clip(),
        tint: [0.0; 4],
        flood: [0.0; 4],
        reach: [0.0; 4],
    }
}

fn reach(view: &View, from: Option<f64>, key: TileKey) -> [f32; 4] {
    let Some(from) = from else {
        return [0.0; 4];
    };
    [
        view.depth_at(from + SHADOW_GROWTH) as f32,
        view.depth_at(from) as f32,
        view.least_depth(key) as f32,
        0.0,
    ]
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::landmarks::tests::{TILE, footprint};

    // Guards against a landmark that never shows, and against a tile read again forever.
    #[test]
    fn a_tile_read_before_a_model_is_read_again_once() {
        let landmark = footprint(0, [4096, 4096], 100.0);
        let ready = || Slot::Ready(Vec::new());
        let mut cache = Cache::default();

        cache.insert(TILE, ready(), Some(Vec::new()), 0);
        cache.mark_stale(&landmark);
        assert!(cache.stale.contains(&TILE));

        cache.insert(TILE, ready(), Some(vec![landmark.key]), 1);
        assert!(!cache.stale.contains(&TILE));
        cache.mark_stale(&landmark);
        assert!(!cache.stale.contains(&TILE));

        cache.remove(TILE);
        cache.insert(TILE, ready(), Some(vec![landmark.key]), 2);
        cache.mark_stale(&landmark);
        assert!(cache.stale.is_empty());
    }

    // Guards against land still on its way drawn in the globe's colour, a sea's.
    #[test]
    fn only_a_tile_that_has_come_bares_the_globe() {
        let mut cache = Cache::default();
        assert!(cache.come(TILE, TILE.z, 0).is_empty());

        let child = TILE.children()[2];
        cache.insert(child, Slot::Ready(Vec::new()), None, 0);
        assert_eq!(cache.come(TILE, child.z, 0), [child]);
        assert!(cache.come(TILE, TILE.z, 0).is_empty());

        cache.insert(TILE.ancestor(2), Slot::Ready(Vec::new()), None, 0);
        assert_eq!(cache.come(TILE, TILE.z, 0), [TILE]);
    }

    fn block_on<F: Future>(future: F) -> F::Output {
        let mut future = std::pin::pin!(future);
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        loop {
            if let std::task::Poll::Ready(out) = future.as_mut().poll(&mut cx) {
                return out;
            }
            std::thread::yield_now();
        }
    }

    // Guards against a tile decoded off the map's thread that is installed but never drawn, the host having stopped ticking.
    #[test]
    fn a_decoded_tile_keeps_the_host_ticking_until_it_is_drawn() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = block_on(instance.request_adapter(&Default::default())).expect("a GPU");
        let (device, queue) =
            block_on(adapter.request_device(&crate::device_descriptor(&adapter.limits())))
                .expect("a device");
        let mut map = Map::new(&device, &queue, wgpu::TextureFormat::Rgba8UnormSrgb);
        map.resize(64, 64);
        map.reset_tile_set();

        let layer = tessera::LayerInfo {
            name: "earth".to_owned(),
            kind: tessera::Kind::Shapes,
            min_zoom: 0,
            max_zoom: 0,
            classes: vec!["land".to_owned()],
            disputed: Default::default(),
            spacing_px: None,
            cells: None,
        };
        let manifest = Manifest::new(1, vec![layer]);
        let mut json: serde_json::Value =
            serde_json::from_slice(&manifest.to_json().unwrap()).unwrap();
        json["max_zoom"] = 0.into();
        let mut tile = Vec::new();
        tessera::encode(&manifest, &tessera::Tile::default(), &mut tile).unwrap();

        let structure = map.wanted().parts;
        assert_eq!(structure.len(), 1);
        map.deliver(structure[0], &serde_json::to_vec(&json).unwrap());
        let tiles = map.wanted().parts;
        assert!(!tiles.is_empty());
        for part in tiles {
            map.deliver(part, &tile);
        }
        assert!(map.decoding());

        let (mut ticks, mut drawn) = (0, 0);
        while map.decoding() {
            if map.install() {
                map.render(f64::from(ticks), || None);
                drawn += 1;
            }
            assert!(map.wanted().parts.is_empty());
            ticks += 1;
            std::thread::yield_now();
        }
        assert!(drawn > 0);
        assert!(!map.install());
    }
}
