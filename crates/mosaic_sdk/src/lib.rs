// One map on one surface, shared by every platform's binding: the frame, gestures, the animated move and the events.

mod columns;
mod input;
mod motion;

pub use columns::{
    bubble_from_columns, images_from_columns, pins_from_columns, pixels_len, split, text_len,
};
pub use mosaic::{Bubble, Camera, DeviceAsk, DeviceFont, FontData, Image, Pin, Range};
use mosaic::{Map, Picked, Report, points};

use crate::input::{Input, Lift};
use crate::motion::{Fling, Fly, Motion, Zoom};

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    PinTap(String),
    MapTap { lon: f64, lat: f64 },
    Camera(Camera),
    Report(String),
    PictureWanted(String),
    FontWanted(String),
    IconWanted(String),
    DeviceFontWanted(DeviceAsk),
    ModelWanted(String),
}

impl Event {
    // The kind every binding hands over (1 pin tap, 2 map tap, 3 camera, 4 report, 5 picture wanted, 6 font wanted, 7 icon wanted, 8 device font wanted, 9 model wanted), its text, its detail, and five numbers: lon, lat, zoom, bearing and tilt, or for kind 8 the id, weight, 1 or 0 for italic, and 0, 0.
    pub fn into_parts(self) -> (u32, String, String, [f64; 5]) {
        let none = String::new();
        match self {
            Event::PinTap(id) => (1, id, none, [0.0; 5]),
            Event::MapTap { lon, lat } => (2, none.clone(), none, [lon, lat, 0.0, 0.0, 0.0]),
            Event::Camera(c) => (
                3,
                none.clone(),
                none,
                [c.lon, c.lat, c.zoom, c.bearing, c.tilt],
            ),
            Event::Report(text) => (4, text, none, [0.0; 5]),
            Event::PictureWanted(name) => (5, name, none, [0.0; 5]),
            Event::FontWanted(name) => (6, name, none, [0.0; 5]),
            Event::IconWanted(name) => (7, name, none, [0.0; 5]),
            Event::ModelWanted(name) => (9, name, none, [0.0; 5]),
            Event::DeviceFontWanted(ask) => {
                let detail = match &ask.language {
                    Some(language) => format!("{} {language}", ask.script),
                    None => ask.script,
                };
                let numbers = [
                    f64::from(ask.id),
                    f64::from(ask.weight),
                    f64::from(u8::from(ask.italic)),
                    0.0,
                    0.0,
                ];
                (8, ask.sample, detail, numbers)
            }
        }
    }
}

pub struct MapView {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: Option<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
    view_format: wgpu::TextureFormat,
    backend: &'static str,
    map: Map,
    scale: f64,
    fit: f64,
    input: Input,
    motion: Option<Motion>,
    wanted: Vec<Range>,
    events: Vec<Event>,
    shown: Option<Camera>,
    dirty: bool,
    lost: bool,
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
        let scale = f64::from(points(scale)) * fit;
        let mut map = Map::new(&device, &queue, view_format);
        map.resize(fitted[0], fitted[1]);
        map.set_scale(scale as f32);
        surface.configure(&device, &config);
        let backend = backend_name(adapter.get_info().backend);
        Ok(MapView {
            instance,
            adapter,
            device,
            queue,
            surface: Some(surface),
            config,
            view_format,
            backend,
            map,
            scale,
            fit,
            input: Input::default(),
            motion: None,
            wanted: Vec::new(),
            events: Vec::new(),
            shown: None,
            dirty: true,
            lost: false,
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
                self.events.push(Event::Report(format!(
                    "surface: it cannot draw in {:?}",
                    self.config.format
                )));
            }
            fits
        });
        if let Some(surface) = &self.surface {
            surface.configure(&self.device, &self.config);
            self.dirty = true;
        }
        self.lost = false;
    }

    // In device pixels, and device pixels per point.
    pub fn resize(&mut self, width: u32, height: u32, scale: f32) {
        let (size, fit) = fitted(
            [width, height],
            self.device.limits().max_texture_dimension_2d,
        );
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
            }
            self.dirty = true;
        }
    }

    // Steps the moves and draws when anything changed, then gathers the events; true while the map wants another display frame, and once after every draw.
    pub fn frame(&mut self, now: f64) -> bool {
        let mut drawn = false;
        if self.surface.is_some() {
            let stepped = self.motion.as_mut().map(|m| m.step(&mut self.map, now));
            if stepped == Some(false) {
                self.motion = None;
            }
            if self.dirty || stepped.is_some() || self.map.busy() {
                self.dirty = false;
                let fresh = self.map.requests();
                self.wanted.extend(fresh);
                drawn = self.draw(now);
            }
        }
        let reports = self.map.reports();
        self.events
            .extend(reports.iter().map(|r| Event::Report(r.to_string())));
        let asks = self.map.asks().into_iter().map(|ask| match ask {
            mosaic::Ask::Picture(name) => Event::PictureWanted(name),
            mosaic::Ask::Font(name) => Event::FontWanted(name),
            mosaic::Ask::Icon(name) => Event::IconWanted(name),
            mosaic::Ask::DeviceFont(ask) => Event::DeviceFontWanted(ask),
            mosaic::Ask::Model(name) => Event::ModelWanted(name),
        });
        self.events.extend(asks);
        let camera = self.map.camera();
        if drawn && self.shown.replace(camera) != Some(camera) {
            self.events.push(Event::Camera(camera));
        }
        self.surface.is_some() && (drawn || self.dirty || self.motion.is_some() || self.map.busy())
    }

    // The ranges wanted since the last call, each once.
    pub fn requests(&mut self) -> Vec<Range> {
        std::mem::take(&mut self.wanted)
    }

    // Fewer bytes than asked means the archive ends early.
    pub fn deliver(&mut self, range: Range, bytes: &[u8]) {
        self.map.deliver(range, bytes);
        self.dirty = true;
    }

    // A range that could not be fetched: it is wanted again while the view needs it.
    pub fn fail(&mut self, range: Range) {
        self.map.fail(range);
        self.dirty = true;
    }

    // Forgets the archive; the ranges asked for before it are no longer wanted.
    pub fn reset_tiles(&mut self) {
        self.map.reset_archive();
        self.wanted.clear();
        self.dirty = true;
    }

    pub fn set_style(&mut self, text: &str) {
        match self.map.set_style(text) {
            Ok(()) => self.dirty = true,
            Err(e) => self.report(Report::Style(e)),
        }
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

    pub fn camera(&self) -> Camera {
        self.map.camera()
    }

    // Moves at once, stopping any move; a camera that is not finite is reported and ignored.
    pub fn set_camera(&mut self, camera: Camera) {
        if !self.finite(camera) {
            return;
        }
        self.motion = None;
        self.map.set_camera(camera);
        self.dirty = true;
    }

    // The animated move; it ends exactly at `camera` unless a press or `set_camera` stops it.
    pub fn fly_to(&mut self, camera: Camera) {
        if !self.finite(camera) {
            return;
        }
        let span = f64::from(self.config.width.max(self.config.height)) / self.scale;
        self.motion = Some(Motion::Fly(Fly::new(self.map.camera(), camera, span)));
    }

    pub fn set_images(&mut self, images: Vec<(String, Image)>) {
        match self.map.set_images(images) {
            Ok(()) => self.dirty = true,
            Err(e) => self.report(Report::Pins(e)),
        }
    }

    pub fn set_pins(&mut self, pins: Vec<Pin>) {
        match self.map.set_pins(pins) {
            Ok(()) => self.dirty = true,
            Err(e) => self.report(Report::Pins(e)),
        }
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

    // The language order, most preferred first; empty shows every label's local name.
    pub fn set_languages(&mut self, order: &[String]) {
        self.map.set_languages(order);
        self.dirty = true;
    }

    // The answer to a font event; `None`: it could not be read.
    pub fn set_font(&mut self, name: &str, data: Option<FontData>) {
        self.map.set_font(name, data);
        self.dirty = true;
    }

    // The answer to an icon event; `None`: it could not be read.
    pub fn set_icon(&mut self, name: &str, image: Option<Image>) {
        self.map.set_icon(name, image);
        self.dirty = true;
    }

    // The answer to a device font event, by its id; `None`: the device has none.
    pub fn set_device_font(&mut self, id: u32, font: Option<DeviceFont>) {
        self.map.set_device_font(id, font);
        self.dirty = true;
    }

    // The answer to a model event; `None`: it could not be read.
    pub fn set_model(&mut self, name: &str, bytes: Option<&[u8]>) {
        self.map.set_model(name, bytes);
        self.dirty = true;
    }

    // An own picture, RGBA8 sRGB with straight alpha, top row first, the size of its kind's picture.
    pub fn set_picture(&mut self, name: &str, width: u32, height: u32, pixels: &[u8]) {
        match self.map.set_picture(name, width, height, pixels) {
            Ok(()) => self.dirty = true,
            Err(e) => self.report(Report::Pins(e)),
        }
    }

    // Positions in device pixels of the surface; `turning` makes a one-pointer drag turn the map, as the right mouse button does. A press that stops a move is never a tap.
    pub fn press(&mut self, pointer: u32, at: [f64; 2], turning: bool, now: f64) {
        let stops = self.motion.take().is_some();
        let at = self.at(at);
        self.input.press(pointer, at, turning, stops, now);
    }

    pub fn drag(&mut self, pointer: u32, at: [f64; 2], now: f64) {
        let at = self.at(at);
        if self.input.drag(&mut self.map, pointer, at, now, self.scale) {
            self.dirty = true;
        }
    }

    pub fn release(&mut self, pointer: u32, at: [f64; 2], now: f64) {
        let at = self.at(at);
        if self.input.drag(&mut self.map, pointer, at, now, self.scale) {
            self.dirty = true;
        }
        match self.input.release(pointer, at, now, self.scale) {
            Lift::Tap { pressed } => self.tap(at, pressed, now),
            Lift::Fling(velocity) => {
                self.motion = Fling::new(at, velocity, now, self.scale).map(Motion::Fling);
            }
            Lift::Rest => {}
        }
    }

    // The pointer left without a release: no tap and no fling.
    pub fn cancel(&mut self, pointer: u32) {
        self.input.cancel(pointer);
    }

    // `by` is the wheel's delta in points, positive away from the user; `pinch` for a trackpad pinch, which the web sends as a wheel with ctrl.
    pub fn wheel(&mut self, at: [f64; 2], by: f64, pinch: bool) {
        let at = self.at(at);
        if Input::wheel(&mut self.map, at, by, pinch) {
            self.motion = None;
            self.dirty = true;
        }
    }

    // Safari's gesture events: a start, then changes with the scale and rotation since the start, then an end.
    pub fn gesture_start(&mut self) {
        self.input.gesture_start();
    }

    pub fn gesture(&mut self, at: [f64; 2], scale: f64, rotation: f64) {
        let at = self.at(at);
        if self.input.gesture(&mut self.map, at, scale, rotation) {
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
            Some(Picked::Bubble { lon, lat, zoom }) => {
                self.input.sprite_tap();
                let Camera { bearing, tilt, .. } = self.map.camera();
                self.fly_to(Camera {
                    lon,
                    lat,
                    zoom,
                    bearing,
                    tilt,
                });
            }
            None if self.input.map_tap(at, pressed, now, self.scale) => {
                self.motion = Some(Motion::Zoom(Zoom::new(self.map.camera(), at, now)));
            }
            None => {
                if let Some((lon, lat)) = self.map.view().unproject(at) {
                    self.events.push(Event::MapTap { lon, lat });
                }
            }
        }
    }

    fn draw(&mut self, now: f64) -> bool {
        let Some(surface) = &self.surface else {
            return false;
        };
        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Lost if self.lost => {
                self.surface = None;
                self.lost = false;
                self.events.push(Event::Report("surface: lost".to_owned()));
                return false;
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                surface.configure(&self.device, &self.config);
                self.lost = true;
                self.dirty = true;
                return false;
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                surface.configure(&self.device, &self.config);
                self.dirty = true;
                return false;
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                self.dirty = true;
                return false;
            }
            wgpu::CurrentSurfaceTexture::Validation => return false,
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.view_format),
            ..Default::default()
        });
        self.map.render(&view, now);
        self.queue.present(frame);
        self.lost = false;
        true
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
            self.events
                .push(Event::Report(format!("camera: {camera:?} is not finite")));
        }
        finite
    }

    fn report(&mut self, report: Report) {
        self.events.push(Event::Report(report.to_string()));
    }
}

// Our own executor for wgpu's futures on the phones, where they are ready at once or after a short wait.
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
