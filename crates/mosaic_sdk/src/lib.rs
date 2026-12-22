// One map on one surface, shared by every platform's binding: the frame, gestures, the animated move and the events.

mod columns;
mod input;
mod load;
mod motion;
mod sight;

use std::sync::{Arc, Mutex};

pub use columns::{
    GLOW_NUMBERS, MARKER_GLIDES, MARKER_METRES, MARKER_NUMBERS, bubble_from_columns,
    curve_from_numbers, glow_scale_from_numbers, glows_from_columns, images_from_columns,
    markers_from_columns, models_from_columns, pins_from_columns, pixels_len, split, text_len,
};
pub use load::Fetch;
pub use mosaic::{
    Accessed, Accessible, Bounds, Bubble, Camera, Credit, Curve, DeviceAsk, DeviceFont, Feel,
    FontData, Glow, GlowStop, Image, Limits, Marker, MarkerShape, Pin, Range, Region, ReportKind,
    TILT_STOPS, TiltStop,
};
use mosaic::{Ease, Map, Picked, points};
#[cfg(target_arch = "wasm32")]
pub use mosaic::{HostJob, HostWorker};
pub use sight::{Sight, max_tilt};

use crate::input::{Input, Lift};
use crate::load::{File, Load};
use crate::motion::{Fling, Fly, Motion, Zoom, moved};

const RECENT: f64 = 0.1;

// Who moved the camera: the person, with a gesture or a tap, or the app, by setting it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Person,
    App,
}

// A camera a frame showed, what it shows, why it moved, and whether the move has stopped, glide included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraMove {
    pub camera: Camera,
    pub region: Region,
    pub cause: Cause,
    pub settled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    PinTap(String),
    MapTap { lon: f64, lat: f64 },
    Camera(CameraMove),
    Report { kind: ReportKind, message: String },
    PictureWanted(String),
    Lost,
    MarkerTap(String),
}

impl Event {
    // Kind, text, detail and ten numbers; a camera's are lon, lat, zoom, bearing, tilt, west, south, east, north, flags (1 globe, 2 app, 4 settled).
    pub fn into_parts(self) -> (u32, String, String, [f64; 10]) {
        let none = String::new();
        let mut numbers = [0.0; 10];
        let (kind, text, detail) = match self {
            Event::PinTap(id) => (1, id, none),
            Event::MapTap { lon, lat } => {
                numbers[..2].copy_from_slice(&[lon, lat]);
                (2, none.clone(), none)
            }
            Event::Camera(CameraMove {
                camera: c,
                region: Region { bounds: b, whole },
                cause,
                settled,
            }) => {
                let flags =
                    u8::from(whole) | u8::from(cause == Cause::App) << 1 | u8::from(settled) << 2;
                numbers = [
                    c.lon,
                    c.lat,
                    c.zoom,
                    c.bearing,
                    c.tilt,
                    b.west,
                    b.south,
                    b.east,
                    b.north,
                    f64::from(flags),
                ];
                (3, none.clone(), none)
            }
            Event::Report { kind, message } => (4, message, kind.name().to_owned()),
            Event::PictureWanted(name) => (5, name, none),
            Event::Lost => (6, none.clone(), none),
            Event::MarkerTap(id) => (7, id, none),
        };
        (kind, text, detail, numbers)
    }
}

#[cfg(not(target_arch = "wasm32"))]
const _: () = {
    const fn send<T: Send>() {}
    send::<MapView>();
};

pub struct MapView {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: Option<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
    configured: bool,
    view_format: wgpu::TextureFormat,
    backend: &'static str,
    map: Map,
    scale: f64,
    fit: f64,
    input: Input,
    motion: Option<Motion>,
    feel: Feel,
    ease: Ease,
    trace: [Option<(f64, Camera)>; 2],
    load: Load,
    now: f64,
    events: Vec<Event>,
    device_font_asks: Vec<DeviceAsk>,
    accessibles: Vec<Accessible>,
    credits: Vec<Credit>,
    shown: Option<Camera>,
    cause: Cause,
    settled: bool,
    interactive: bool,
    dirty: bool,
    surface_lost: bool,
    device_lost: Arc<Mutex<Option<String>>>,
    gone: bool,
}

impl MapView {
    // `size` in device pixels, `scale` in device pixels per point; an error when the device has no GPU for the surface.
    pub async fn new(
        instance: wgpu::Instance,
        surface: wgpu::Surface<'static>,
        size: [u32; 2],
        scale: f32,
    ) -> Result<MapView, String> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;
        let (device, queue) = adapter
            .request_device(&mosaic::device_descriptor(&adapter.limits()))
            .await
            .map_err(|e| e.to_string())?;

        let mut config = surface
            .get_default_config(&adapter, 1, 1)
            .ok_or_else(|| "the surface cannot draw with this adapter".to_owned())?;
        let caps = surface.get_capabilities(&adapter);
        if let Some(&srgb) = caps.formats.iter().find(|f| f.is_srgb()) {
            config.format = srgb;
        } else if adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS)
        {
            config.view_formats = vec![config.format.add_srgb_suffix()];
        }
        config.present_mode = wgpu::PresentMode::Fifo;
        if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque) {
            config.alpha_mode = wgpu::CompositeAlphaMode::Opaque;
        } else if let Some(&mode) = caps.alpha_modes.first() {
            config.alpha_mode = mode;
        }
        let view_format = config
            .view_formats
            .first()
            .copied()
            .unwrap_or(config.format);

        let most = device.limits().max_texture_dimension_2d;
        let (fitted, fit) = fitted(size, most);
        [config.width, config.height] = fitted;
        let load = Load::new(scale);
        let scale = f64::from(points(scale)) * fit;
        let mut map = Map::new(&device, &queue, view_format);
        map.resize(fitted[0], fitted[1]);
        map.set_scale(scale as f32);
        let backend = backend_name(adapter.get_info().backend);
        let device_lost = Arc::new(Mutex::new(None));
        let slot = Arc::clone(&device_lost);
        device.set_device_lost_callback(move |reason, why| {
            if let Ok(mut slot) = slot.lock() {
                slot.get_or_insert(format!("the device is lost ({reason:?}): {why}"));
            }
        });
        Ok(MapView {
            instance,
            adapter,
            device,
            queue,
            surface: Some(surface),
            config,
            configured: false,
            view_format,
            backend,
            map,
            scale,
            fit,
            input: Input::default(),
            motion: None,
            feel: Feel::default(),
            ease: Ease::default(),
            trace: [None; 2],
            load,
            now: 0.0,
            events: Vec::new(),
            device_font_asks: Vec::new(),
            accessibles: Vec::new(),
            credits: Vec::new(),
            shown: None,
            cause: Cause::App,
            settled: true,
            interactive: true,
            dirty: true,
            surface_lost: false,
            device_lost,
            gone: false,
        })
    }

    pub fn instance(&self) -> &wgpu::Instance {
        &self.instance
    }

    // `None` drops the surface and keeps the map; a surface the device cannot draw on is reported and dropped.
    pub fn set_surface(&mut self, surface: Option<wgpu::Surface<'static>>) {
        self.surface = surface.filter(|s| {
            let caps = s.get_capabilities(&self.adapter);
            let fits = caps.formats.contains(&self.config.format)
                && caps.alpha_modes.contains(&self.config.alpha_mode);
            if !fits {
                self.events.push(Event::Report {
                    kind: ReportKind::Gpu,
                    message: format!("surface: it cannot draw in {:?}", self.config.format),
                });
            }
            fits
        });
        if let Some(surface) = &self.surface {
            surface.configure(&self.device, &self.config);
            self.configured = true;
            self.dirty = true;
        }
        self.surface_lost = false;
    }

    // In device pixels, and device pixels per point.
    pub fn resize(&mut self, width: u32, height: u32, scale: f32) {
        let (size, fit) = fitted(
            [width, height],
            self.device.limits().max_texture_dimension_2d,
        );
        self.load.set_scale(scale);
        let scale = f64::from(points(scale)) * fit;
        self.fit = fit;
        if scale != self.scale {
            self.scale = scale;
            self.map.set_scale(scale as f32);
            self.dirty = true;
        }
        if size != [self.config.width, self.config.height] {
            [self.config.width, self.config.height] = size;
            self.map.resize(size[0], size[1]);
            if let Some(surface) = &self.surface {
                surface.configure(&self.device, &self.config);
                self.configured = true;
            }
            self.dirty = true;
        }
    }

    // Steps and draws when anything changed; true while another display frame is wanted, and after every draw.
    pub fn frame(&mut self, now: f64) -> bool {
        self.now = now;
        self.load.stamp(now);
        let lost = self
            .device_lost
            .lock()
            .ok()
            .and_then(|mut slot| slot.take());
        if let Some(why) = lost {
            self.lose(why);
        }
        if self.gone {
            return false;
        }
        self.dirty |= self.map.install();
        let mut drawn = false;
        if self.surface.is_some() {
            let stepped = self.motion.as_mut().map(|m| m.step(&mut self.map, now));
            if stepped == Some(false) {
                self.motion = None;
            }
            if self.dirty || stepped.is_some() || self.map.busy() {
                self.dirty = false;
                drawn = self.draw(now);
            }
        }
        for ask in self.map.asks() {
            match File::of(ask) {
                Ok(file) => self.load.ask(&mut self.map, file),
                Err(mosaic::Ask::Picture(name)) => self.events.push(Event::PictureWanted(name)),
                Err(mosaic::Ask::DeviceFont(ask)) => self.device_font_asks.push(ask),
                Err(_) => {}
            }
        }
        let reports = self
            .map
            .reports()
            .into_iter()
            .map(|r| (r.kind(), r.to_string()));
        self.events.extend(
            reports
                .chain(self.load.reports())
                .map(|(kind, message)| Event::Report { kind, message }),
        );
        let camera = self.map.camera();
        if self.trace[1].is_none_or(|(_, c)| c != camera) {
            self.trace = [self.trace[1], Some((now, camera))];
        }
        let moving = self.motion.is_some() || self.input.active();
        let changed = drawn && self.shown.replace(camera) != Some(camera);
        if let Some(camera) = self.shown
            && (changed || (!moving && !self.settled))
        {
            self.settled = !moving;
            self.events.push(Event::Camera(CameraMove {
                camera,
                region: self.map.view().region(),
                cause: self.cause,
                settled: !moving,
            }));
        }
        self.surface.is_some()
            && (drawn
                || self.dirty
                || self.motion.is_some()
                || self.map.busy()
                || self.map.decoding())
    }

    // The earliest time, on the clock of `frame`, at which the map wants a frame even with no input.
    pub fn wake_at(&self) -> Option<f64> {
        match self.gone {
            true => None,
            false => self.load.wake_at(self.now),
        }
    }

    // Most important first, at most 8 in flight; each is answered by `deliver` or `fail` unless cancelled.
    pub fn fetches(&mut self) -> Vec<Fetch> {
        match self.gone {
            true => Vec::new(),
            false => self.load.fetches(&mut self.map, self.now),
        }
    }

    // Fetches no longer wanted: the platform aborts them and reports nothing more of them.
    pub fn cancels(&mut self) -> Vec<u64> {
        self.load.cancels()
    }

    // For a ranged fetch, fewer bytes than asked means the archive ends early; `tag` is the answer's ETag header.
    pub fn deliver(&mut self, id: u64, bytes: &[u8], tag: Option<&str>) {
        self.load.deliver(&mut self.map, id, bytes, tag);
        self.dirty = true;
    }

    // The decoding jobs for the host's workers since the last call, in order.
    #[cfg(target_arch = "wasm32")]
    pub fn jobs(&mut self) -> Vec<HostJob> {
        self.map.jobs()
    }

    // A host worker's result for one of `jobs`; the next frame takes it in.
    #[cfg(target_arch = "wasm32")]
    pub fn done(&mut self, bytes: &[u8]) {
        self.map.done(bytes);
    }

    // `retry`: asked again later; otherwise not until `tiles` or `look` is set again.
    pub fn fail(&mut self, id: u64, retry: bool, why: &str) {
        self.load.fail(&mut self.map, id, retry, why);
        self.dirty = true;
    }

    // The host has no such file (HTTP 404, or no local file): a tile set's tile is empty, anything else fails for good.
    pub fn missing(&mut self, id: u64, why: &str) {
        self.load.missing(&mut self.map, id, why);
        self.dirty = true;
    }

    // A ranged fetch answered with the whole file: a replaced archive starts again, else the server is refused.
    pub fn whole(&mut self, id: u64) {
        self.load.whole(&mut self.map, id);
        self.dirty = true;
    }

    // The archive's absolute URL, or a tile set's ending in "/"; setting it, even to the same one, starts it again.
    pub fn set_tiles(&mut self, url: Option<&str>) {
        self.load.set_tiles(&mut self.map, url);
        self.dirty = true;
    }

    // The look folder's absolute URL; setting it, even to the same one, loads it again; `None` draws without a look.
    pub fn set_look(&mut self, url: Option<&str>) {
        if url.is_none() {
            self.map.clear_look();
        }
        self.load.set_look(url);
        self.dirty = true;
    }

    // A country code; `None` or an empty code draws every disputed border as disputed.
    pub fn set_border_view(&mut self, country: Option<&str>) {
        self.map.set_border_view(country.filter(|c| !c.is_empty()));
        self.dirty = true;
    }

    // 0 is night, 1 is day.
    pub fn set_light(&mut self, light: f32) {
        self.map.set_light(light);
        self.dirty = true;
    }

    // The colour drawn while there is no look, 0xRRGGBBAA; its alpha is not read.
    pub fn set_ground(&mut self, colour: u32) {
        let [r, g, b, _] = colour.to_be_bytes();
        self.map.set_ground([r, g, b]);
        self.dirty = true;
    }

    pub fn camera(&self) -> Camera {
        self.map.camera()
    }

    // Moves at once, stopping any move; a camera that is not finite is reported and ignored.
    pub fn set_camera(&mut self, camera: Camera) {
        if !self.finite(camera) {
            return;
        }
        self.motion = None;
        self.cause = Cause::App;
        self.map.set_camera(camera);
        self.dirty = true;
    }

    // Animated move to `camera` clamped to the limits; `duration` in seconds, at most the feel's longest move, 0 at once, `None` by distance; `curve` for this move, else the feel's.
    pub fn fly_to(&mut self, camera: Camera, duration: Option<f64>, curve: Option<Curve>) {
        if !self.finite(camera) {
            return;
        }
        if let Some(c) = curve.filter(|c| !c.is_valid()) {
            return self.report(
                ReportKind::Camera,
                format!("camera: the curve {c:?} is not a curve"),
            );
        }
        match duration {
            Some(d) if d.is_nan() || d < 0.0 => self.report(
                ReportKind::Camera,
                format!("camera: the duration {d} is not a time"),
            ),
            Some(0.0) => self.set_camera(camera),
            _ => {
                let ease = curve.map_or(self.ease, Ease::new);
                self.fly(camera, duration, Cause::App, ease);
            }
        }
    }

    // Every gesture, inertia, camera-move and transition value, set whole; one that is not valid is reported and ignored.
    pub fn set_feel(&mut self, feel: Feel) {
        if self.map.set_feel(&feel) {
            self.ease = Ease::new(feel.move_curve);
            self.feel = feel;
        }
        self.dirty = true;
    }

    pub fn feel(&self) -> &Feel {
        &self.feel
    }

    // The zoom range and the box the camera's centre stays in; refused limits are reported.
    pub fn set_limits(&mut self, limits: Limits) {
        self.cause = Cause::App;
        self.map.set_limits(limits);
        self.dirty = true;
    }

    // Off: the camera ignores the person; taps still reach pins, bubbles, markers and the map.
    pub fn set_interactive(&mut self, on: bool) {
        self.interactive = on;
        if !on {
            self.input.forget();
        }
    }

    // Off: gestures keep the bearing as it is.
    pub fn set_rotates(&mut self, on: bool) {
        self.input.fixed_bearing = !on;
    }

    // Off: gestures keep the tilt as it is.
    pub fn set_tilts(&mut self, on: bool) {
        self.input.fixed_tilt = !on;
    }

    // Screen points to places and back, and fitting, with the camera the last frame drew; fits keep to the limits.
    pub fn sight(&self) -> Sight {
        Sight::of(self.map.view(), self.map.limits(), self.scale)
    }

    pub fn set_images(&mut self, images: Vec<(String, Image)>) {
        self.map.set_images(images);
        self.dirty = true;
    }

    pub fn set_pins(&mut self, pins: Vec<Pin>) {
        self.map.set_pins(pins);
        self.dirty = true;
    }

    pub fn set_markers(&mut self, markers: Vec<Marker>) {
        self.map.set_markers(markers);
        self.dirty = true;
    }

    pub fn set_marker_models(&mut self, models: Vec<(String, Vec<u8>)>) {
        self.map.set_marker_models(models);
        self.dirty = true;
    }

    pub fn set_glows(&mut self, glows: Vec<Glow>) {
        self.map.set_glows(glows);
        self.dirty = true;
    }

    // Times every glow's size by the camera's zoom; no stops: 1.
    pub fn set_glow_scale(&mut self, stops: Vec<GlowStop>) {
        self.map.set_glow_scale(stops);
        self.dirty = true;
    }

    pub fn set_bubble(&mut self, bubble: Option<Bubble>) {
        self.map.set_bubble(bubble);
        self.dirty = true;
    }

    // Pins and bubbles show from this camera zoom; one that is not finite is reported and ignored.
    pub fn set_pins_from_zoom(&mut self, zoom: f64) {
        self.map.set_pins_from_zoom(zoom);
        self.dirty = true;
    }

    // Placed models cast from this zoom at them; `None` takes the look's. One outside 0 to 24 is reported and ignored.
    pub fn set_placed_shadows_from(&mut self, zoom: Option<f64>) {
        self.map.set_placed_shadows_from(zoom);
        self.dirty = true;
    }

    // The most triangles a frame draws of the tiles' raised layers.
    pub fn set_raised_triangle_limit(&mut self, limit: u32) {
        self.map.set_raised_triangle_limit(limit);
        self.dirty = true;
    }

    // The language order, most preferred first; empty shows every label's local name.
    pub fn set_languages(&mut self, order: &[String]) {
        self.map.set_languages(order);
        self.dirty = true;
    }

    // What the last frame shows of pins, bubbles and markers, boxes in points; `None` when unchanged since the last call.
    pub fn accessibles(&mut self) -> Option<Vec<Accessible>> {
        let scale = self.scale;
        let now: Vec<Accessible> = self
            .map
            .accessibles()
            .into_iter()
            .map(|a| Accessible {
                rect: a.rect.map(|v| v / scale),
                ..a
            })
            .collect();
        (now != self.accessibles).then(|| {
            self.accessibles = now.clone();
            now
        })
    }

    // The archive's credits, read-only, for the app to show as it likes; `None` when unchanged since the last call.
    pub fn credits(&mut self) -> Option<Vec<Credit>> {
        let now = self.map.credits();
        (now != self.credits).then(|| {
            self.credits = now.to_vec();
            self.credits.clone()
        })
    }

    // Activating a bubble: the camera flies to where it splits, as a tap on it does.
    pub fn open_bubble(&mut self, lon: f64, lat: f64, zoom: f64) {
        let Camera { bearing, tilt, .. } = self.map.camera();
        let to = Camera {
            lon,
            lat,
            zoom,
            bearing,
            tilt,
        };
        if self.finite(to) {
            self.fly(to, None, Cause::Person, self.ease);
        }
    }

    // The device fonts the map wants, each asked once; the platform answers each with `set_device_font`.
    pub fn device_font_asks(&mut self) -> Vec<DeviceAsk> {
        std::mem::take(&mut self.device_font_asks)
    }

    // The answer to a device font ask, by its id; `None`: the device has none.
    pub fn set_device_font(&mut self, id: u64, font: Option<DeviceFont>) {
        self.map.set_device_font(id, font);
        self.dirty = true;
    }

    // An own picture, RGBA8 sRGB with straight alpha, top row first, the size of its kind's picture.
    pub fn set_picture(&mut self, name: &str, width: u32, height: u32, pixels: &[u8]) {
        self.map.set_picture(name, width, height, pixels);
        self.dirty = true;
    }

    // A refusal by the platform's binding, such as columns that do not add up; it arrives as a report event.
    pub fn report(&mut self, kind: ReportKind, message: String) {
        self.events.push(Event::Report { kind, message });
    }

    // Device pixels; `turning` makes a one-pointer drag turn the map; a press that stops a move is no tap.
    pub fn press(&mut self, pointer: u32, at: [f64; 2], turning: bool, now: f64) {
        let stops = self.interactive && self.motion.is_some();
        if stops {
            self.motion = None;
        }
        if self.interactive {
            self.cause = Cause::Person;
        }
        let at = self.at(at);
        self.input.press(pointer, at, turning, stops, now);
    }

    pub fn drag(&mut self, pointer: u32, at: [f64; 2], now: f64) {
        let at = self.at(at);
        if !self.interactive {
            self.input.track(pointer, at, self.scale, &self.feel);
        } else if self
            .input
            .drag(&mut self.map, pointer, at, now, self.scale, &self.feel)
        {
            self.dirty = true;
        }
    }

    pub fn release(&mut self, pointer: u32, at: [f64; 2], now: f64) {
        self.drag(pointer, at, now);
        let at = self.at(at);
        match self.input.release(pointer, at, now, self.scale, &self.feel) {
            Lift::Tap { pressed } => self.tap(at, pressed, now),
            Lift::Fling { speed, glide } => {
                self.motion = Fling::new(speed, glide, now, &self.feel).map(Motion::Fling);
            }
            Lift::Rest => {}
        }
    }

    // The pointer left without a release: no tap and no fling.
    pub fn cancel(&mut self, pointer: u32) {
        self.input.cancel(pointer);
    }

    // `by` in points, positive away from the user; `pinch` for a trackpad pinch (on the web, a ctrl wheel).
    pub fn wheel(&mut self, at: [f64; 2], by: f64, pinch: bool) {
        if !self.interactive {
            return;
        }
        let at = self.at(at);
        if Input::wheel(&mut self.map, at, by, pinch, &self.feel) {
            self.cause = Cause::Person;
            self.motion = None;
            self.dirty = true;
        }
    }

    // Safari's gesture events: a start, then changes with the scale and rotation since the start, then an end.
    pub fn gesture_start(&mut self) {
        if self.interactive {
            self.input.gesture_start();
        }
    }

    pub fn gesture(&mut self, at: [f64; 2], scale: f64, rotation: f64) {
        let at = self.at(at);
        if self
            .input
            .gesture(&mut self.map, at, scale, rotation, &self.feel)
        {
            self.cause = Cause::Person;
            self.motion = None;
            self.dirty = true;
        }
    }

    pub fn gesture_end(&mut self) {
        self.input.gesture_end();
    }

    pub fn events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    // "metal", "vulkan", "gles", "webgpu" or "webgl2": what the device gave.
    pub fn backend(&self) -> &'static str {
        self.backend
    }

    fn tap(&mut self, at: [f64; 2], pressed: f64, now: f64) {
        match self.map.pick(at) {
            Some(Picked::Pin(id)) => {
                self.input.sprite_tap();
                self.events.push(Event::PinTap(id));
            }
            Some(Picked::Marker(id)) => {
                self.input.sprite_tap();
                self.events.push(Event::MarkerTap(id));
            }
            Some(Picked::Bubble { .. }) if !self.interactive => self.input.sprite_tap(),
            Some(Picked::Bubble { lon, lat, zoom }) => {
                self.input.sprite_tap();
                let Camera { bearing, tilt, .. } = self.map.camera();
                let to = Camera {
                    lon,
                    lat,
                    zoom,
                    bearing,
                    tilt,
                };
                self.fly(to, None, Cause::Person, self.ease);
            }
            None if self.interactive
                && self.input.map_tap(at, pressed, now, self.scale, &self.feel) =>
            {
                let (by, time) = (self.feel.double_tap_zoom, self.feel.double_tap_zoom_time);
                let zoom = Zoom::new(self.map.camera(), at, by, time, self.ease, now);
                self.motion = Some(Motion::Zoom(zoom));
            }
            None => {
                if let Some((lon, lat)) = self.map.view().unproject(at) {
                    self.events.push(Event::MapTap { lon, lat });
                }
            }
        }
    }

    fn fly(&mut self, camera: Camera, duration: Option<f64>, cause: Cause, ease: Ease) {
        let span = f64::from(self.config.width.max(self.config.height)) / self.scale;
        let to = self.map.limits().clamp(camera);
        let velocity = self.velocity();
        self.cause = cause;
        let fly = Fly::new(self.map.camera(), to, span, duration, &self.feel, ease);
        self.motion = Some(Motion::Fly(fly.keeping(velocity)));
    }

    // The camera's velocity while a move is in flight, as `moved` measures it per second.
    fn velocity(&self) -> Option<[f64; 3]> {
        let [Some((t0, c0)), Some((t1, c1))] = self.trace else {
            return None;
        };
        let fresh = self.motion.is_some() && self.now - t1 <= RECENT && t1 > t0;
        fresh.then(|| moved(c0, c1).map(|d| d / (t1 - t0)))
    }

    fn draw(&mut self, now: f64) -> bool {
        let Some(surface) = &self.surface else {
            return false;
        };
        if !self.configured {
            surface.configure(&self.device, &self.config);
            self.configured = true;
        }
        let view_format = self.view_format;
        let (mut frame, mut failed) = (None, None);
        self.map
            .render(now, || match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(t)
                | wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                    let view = t.texture.create_view(&wgpu::TextureViewDescriptor {
                        format: Some(view_format),
                        ..Default::default()
                    });
                    frame = Some(t);
                    Some(view)
                }
                other => {
                    failed = Some(other);
                    None
                }
            });
        if let Some(frame) = frame {
            self.queue.present(frame);
            self.surface_lost = false;
            return true;
        }
        match failed {
            Some(wgpu::CurrentSurfaceTexture::Lost) if self.surface_lost => {
                self.lose("the surface is lost".to_owned());
            }
            Some(wgpu::CurrentSurfaceTexture::Lost) => {
                surface.configure(&self.device, &self.config);
                self.surface_lost = true;
                self.dirty = true;
            }
            Some(wgpu::CurrentSurfaceTexture::Outdated) => {
                surface.configure(&self.device, &self.config);
                self.dirty = true;
            }
            Some(wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded) => {
                self.dirty = true
            }
            _ => {}
        }
        false
    }

    fn lose(&mut self, why: String) {
        if !std::mem::replace(&mut self.gone, true) {
            self.surface = None;
            self.report(ReportKind::Gpu, format!("gpu: {why}"));
            self.events.push(Event::Lost);
        }
    }

    fn at(&self, at: [f64; 2]) -> [f64; 2] {
        at.map(|v| v * self.fit)
    }

    fn finite(&mut self, camera: Camera) -> bool {
        let Camera {
            lon,
            lat,
            zoom,
            bearing,
            tilt,
        } = camera;
        let finite = [lon, lat, zoom, bearing, tilt]
            .iter()
            .all(|v| v.is_finite());
        if !finite {
            self.report(
                ReportKind::Camera,
                format!("camera: {camera:?} is not finite"),
            );
        }
        finite
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(out) = future.as_mut().poll(&mut cx) {
            return out;
        }
        std::thread::yield_now();
    }
}

fn fitted(size: [u32; 2], most: u32) -> ([u32; 2], f64) {
    let size = size.map(|v| f64::from(v.max(1)));
    let fit = (f64::from(most) / size[0])
        .min(f64::from(most) / size[1])
        .min(1.0);
    (size.map(|v| ((v * fit).round() as u32).clamp(1, most)), fit)
}

fn backend_name(backend: wgpu::Backend) -> &'static str {
    match backend {
        wgpu::Backend::Gl if cfg!(target_arch = "wasm32") => "webgl2",
        wgpu::Backend::Gl => "gles",
        other => other.to_str(),
    }
}
