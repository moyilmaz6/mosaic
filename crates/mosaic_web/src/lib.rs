#![cfg(target_arch = "wasm32")]

mod input;

use std::cell::{OnceCell, RefCell};
use std::fmt::Display;
use std::rc::{Rc, Weak};

use mosaic::{Camera, Map, Range};
use wasm_bindgen::convert::FromWasmAbi;
use wasm_bindgen::prelude::*;
use web_sys::{EventTarget, HtmlCanvasElement, MouseEvent, PointerEvent, WheelEvent};

use crate::input::Input;

#[wasm_bindgen(start)]
fn start() {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&format!("mosaic: {info}").into());
    }));
}

#[wasm_bindgen]
pub struct Viewer {
    shared: Rc<Shared>,
}

struct Shared {
    state: RefCell<State>,
    tick: OnceCell<Closure<dyn FnMut()>>,
}

struct State {
    canvas: HtmlCanvasElement,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    view_format: wgpu::TextureFormat,
    device: wgpu::Device,
    queue: wgpu::Queue,
    backend: &'static str,
    map: Map,
    style: Option<String>,
    view: Option<String>,
    light: f32,
    input: Input,
    wanted: Vec<Range>,
    shown: Option<Camera>,
    dirty: bool,
    scheduled: bool,
    on_requests: Option<js_sys::Function>,
    on_camera: Option<js_sys::Function>,
}

#[wasm_bindgen]
impl Viewer {
    // `backend` is "auto" (WebGPU where the browser has it, else WebGL2) or "webgl2".
    pub async fn create(canvas: HtmlCanvasElement, backend: String) -> Result<Viewer, JsValue> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = match backend.as_str() {
            "auto" => wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL,
            "webgl2" => wgpu::Backends::GL,
            other => {
                return Err(fail(format!(
                    "backend {other:?} is neither auto nor webgl2"
                )));
            }
        };
        let instance = wgpu::util::new_instance_with_webgpu_detection(desc).await;
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
            .map_err(fail)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(fail)?;
        let (device, queue) = adapter
            .request_device(&mosaic::device_descriptor(&adapter.limits()))
            .await
            .map_err(fail)?;
        let backend = match adapter.get_info().backend {
            wgpu::Backend::BrowserWebGpu => "webgpu",
            wgpu::Backend::Gl => "webgl2",
            _ => "other",
        };

        let mut config = surface
            .get_default_config(&adapter, 1, 1)
            .ok_or_else(|| fail("the canvas cannot draw with this adapter"))?;
        let formats = surface.get_capabilities(&adapter).formats;
        if let Some(&srgb) = formats.iter().find(|f| f.is_srgb()) {
            config.format = srgb;
        } else if adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS)
        {
            config.view_formats = vec![config.format.add_srgb_suffix()];
        }
        let view_format = config
            .view_formats
            .first()
            .copied()
            .unwrap_or(config.format);

        let map = Map::new(&device, &queue, view_format);
        let shared = Rc::new(Shared {
            state: RefCell::new(State {
                canvas: canvas.clone(),
                surface,
                config,
                view_format,
                device,
                queue,
                backend,
                map,
                style: None,
                view: None,
                light: 1.0,
                input: Input::default(),
                wanted: Vec::new(),
                shown: None,
                dirty: true,
                scheduled: false,
                on_requests: None,
                on_camera: None,
            }),
            tick: OnceCell::new(),
        });
        let weak = Rc::downgrade(&shared);
        let _ = shared.tick.set(Closure::new(move || {
            if let Some(shared) = weak.upgrade() {
                shared.frame();
            }
        }));
        shared.listen(&canvas)?;
        shared.state.borrow_mut().fit();
        shared.schedule();
        Ok(Viewer { shared })
    }

    // "webgpu" or "webgl2": what the browser gave.
    pub fn backend(&self) -> String {
        self.shared.state.borrow().backend.into()
    }

    // A refused style keeps the one before.
    #[wasm_bindgen(js_name = setStyle)]
    pub fn set_style(&self, text: &str) -> Result<(), JsValue> {
        {
            let mut state = self.shared.state.borrow_mut();
            state.map.set_style(text).map_err(fail)?;
            state.style = Some(text.into());
        }
        self.shared.changed();
        Ok(())
    }

    // A border view by country code; empty or absent draws every disputed border as disputed.
    #[wasm_bindgen(js_name = setView)]
    pub fn set_view(&self, country: Option<String>) {
        {
            let mut state = self.shared.state.borrow_mut();
            state.view = country.filter(|c| !c.is_empty());
            let state = &mut *state;
            state.map.set_border_view(state.view.as_deref());
        }
        self.shared.changed();
    }

    // 0 is night and 1 is day.
    #[wasm_bindgen(js_name = setLight)]
    pub fn set_light(&self, light: f32) {
        {
            let mut state = self.shared.state.borrow_mut();
            state.light = light;
            state.map.set_light(light);
        }
        self.shared.changed();
    }

    // Forgets the archive and asks for it again from the start, keeping the camera, the style, the view and the light.
    #[wasm_bindgen(js_name = resetArchive)]
    pub fn reset_archive(&self) {
        {
            let state = &mut *self.shared.state.borrow_mut();
            let mut map = Map::new(&state.device, &state.queue, state.view_format);
            map.resize(state.config.width, state.config.height);
            map.set_camera(state.map.camera());
            if let Some(style) = &state.style {
                let _ = map.set_style(style);
            }
            map.set_border_view(state.view.as_deref());
            map.set_light(state.light);
            state.map = map;
            state.wanted.clear();
        }
        self.shared.changed();
    }

    // The ranges wanted since the last call, as offset, length, offset, length…
    pub fn requests(&self) -> Vec<f64> {
        let mut state = self.shared.state.borrow_mut();
        state
            .wanted
            .drain(..)
            .flat_map(|r| [r.offset as f64, r.len as f64])
            .collect()
    }

    // The bytes of one wanted range; fewer than asked means the archive ends early.
    pub fn deliver(&self, offset: f64, len: f64, bytes: &[u8]) {
        let range = Range {
            offset: offset as u64,
            len: len as u64,
        };
        self.shared.state.borrow_mut().map.deliver(range, bytes);
        self.shared.changed();
    }

    // A wanted range that could not be fetched: it is wanted again while the view needs it.
    pub fn fail(&self, offset: f64, len: f64) {
        let range = Range {
            offset: offset as u64,
            len: len as u64,
        };
        self.shared.state.borrow_mut().map.fail(range);
        self.shared.changed();
    }

    // What went wrong since the last call: bad tiles, a bad archive, a style the tileset refused, a view with no table, a GPU error.
    pub fn reports(&self) -> Vec<String> {
        let mut state = self.shared.state.borrow_mut();
        state
            .map
            .reports()
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    // Longitude, latitude, zoom and bearing, in degrees.
    pub fn camera(&self) -> Vec<f64> {
        let c = self.shared.state.borrow().map.camera();
        vec![c.lon, c.lat, c.zoom, c.bearing]
    }

    #[wasm_bindgen(js_name = setCamera)]
    pub fn set_camera(&self, lon: f64, lat: f64, zoom: f64, bearing: f64) {
        self.shared.state.borrow_mut().map.set_camera(Camera {
            lon,
            lat,
            zoom,
            bearing,
        });
        self.shared.changed();
    }

    // Called with no arguments when `requests` has ranges to fetch.
    #[wasm_bindgen(js_name = onRequests)]
    pub fn on_requests(&self, f: js_sys::Function) {
        self.shared.state.borrow_mut().on_requests = Some(f);
        self.shared.changed();
    }

    // Called with no arguments after a frame that shows a new camera.
    #[wasm_bindgen(js_name = onCamera)]
    pub fn on_camera(&self, f: js_sys::Function) {
        self.shared.state.borrow_mut().on_camera = Some(f);
    }
}

impl Shared {
    fn changed(&self) {
        self.state.borrow_mut().dirty = true;
        self.schedule();
    }

    fn schedule(&self) {
        let mut state = self.state.borrow_mut();
        if state.scheduled {
            return;
        }
        if let (Some(tick), Some(window)) = (self.tick.get(), web_sys::window()) {
            state.scheduled = window
                .request_animation_frame(tick.as_ref().unchecked_ref())
                .is_ok();
        }
    }

    fn frame(&self) {
        let (wanted, moved, again) = {
            let state = &mut *self.state.borrow_mut();
            state.scheduled = false;
            state.fit();
            if !state.dirty {
                return;
            }
            state.dirty = false;
            let fresh = state.map.requests();
            let wanted = !fresh.is_empty();
            state.wanted.extend(fresh);
            state.draw();
            let camera = state.map.camera();
            let moved = state.shown.replace(camera) != Some(camera);
            (
                state.on_requests.clone().filter(|_| wanted),
                state.on_camera.clone().filter(|_| moved),
                state.dirty,
            )
        };
        if again {
            self.schedule();
        }
        for f in [wanted, moved].into_iter().flatten() {
            if let Err(e) = f.call0(&JsValue::NULL) {
                web_sys::console::error_1(&e);
            }
        }
    }

    fn listen(self: &Rc<Self>, canvas: &HtmlCanvasElement) -> Result<(), JsValue> {
        let target: &EventTarget = canvas.as_ref();
        self.on(target, "pointerdown", |shared, e: PointerEvent| {
            e.prevent_default();
            let state = &mut *shared.state.borrow_mut();
            let _ = state.canvas.set_pointer_capture(e.pointer_id());
            let turning =
                e.button() == 2 || e.shift_key() || e.alt_key() || e.ctrl_key() || e.meta_key();
            let at = state.point(&e);
            state.input.press(e.pointer_id(), at, turning);
        })?;
        self.on(target, "pointermove", |shared, e: PointerEvent| {
            let moved = {
                let state = &mut *shared.state.borrow_mut();
                let at = state.point(&e);
                state.input.drag(&mut state.map, e.pointer_id(), at)
            };
            if moved {
                shared.changed();
            }
        })?;
        for kind in ["pointerup", "pointercancel"] {
            self.on(target, kind, |shared, e: PointerEvent| {
                shared.state.borrow_mut().input.release(e.pointer_id());
            })?;
        }
        self.on(target, "wheel", |shared, e: WheelEvent| {
            e.prevent_default();
            let moved = {
                let state = &mut *shared.state.borrow_mut();
                let at = state.point(&e);
                Input::wheel(
                    &mut state.map,
                    at,
                    e.delta_y(),
                    e.delta_mode(),
                    e.ctrl_key(),
                )
            };
            if moved {
                shared.changed();
            }
        })?;
        self.on(target, "contextmenu", |_, e: web_sys::Event| {
            e.prevent_default();
        })?;
        self.on(target, "gesturestart", |shared, e: web_sys::Event| {
            e.prevent_default();
            shared.state.borrow_mut().input.gesture_start();
        })?;
        self.on(target, "gesturechange", |shared, e: web_sys::Event| {
            e.prevent_default();
            let field = |name: &str| {
                js_sys::Reflect::get(&e, &name.into())
                    .ok()
                    .and_then(|v| v.as_f64())
            };
            let (Some(x), Some(y), Some(scale), Some(rotation)) = (
                field("clientX"),
                field("clientY"),
                field("scale"),
                field("rotation"),
            ) else {
                return;
            };
            let moved = {
                let state = &mut *shared.state.borrow_mut();
                let at = state.canvas_point(x, y);
                state.input.gesture(&mut state.map, at, scale, rotation)
            };
            if moved {
                shared.changed();
            }
        })?;
        self.on(target, "gestureend", |shared, e: web_sys::Event| {
            e.prevent_default();
            shared.state.borrow_mut().input.gesture_end();
        })?;
        if let Some(window) = web_sys::window() {
            self.on(window.as_ref(), "resize", |shared, _: web_sys::Event| {
                shared.changed();
            })?;
        }
        Ok(())
    }

    fn on<E: FromWasmAbi + 'static>(
        self: &Rc<Self>,
        target: &EventTarget,
        kind: &str,
        handle: impl Fn(&Shared, E) + 'static,
    ) -> Result<(), JsValue> {
        let weak: Weak<Shared> = Rc::downgrade(self);
        let closure = Closure::<dyn FnMut(E)>::new(move |e: E| {
            if let Some(shared) = weak.upgrade() {
                handle(&shared, e);
            }
        });
        let options = web_sys::AddEventListenerOptions::new();
        options.set_passive(false);
        target.add_event_listener_with_callback_and_add_event_listener_options(
            kind,
            closure.as_ref().unchecked_ref(),
            &options,
        )?;
        closure.forget();
        Ok(())
    }
}

impl State {
    fn fit(&mut self) {
        let ratio = web_sys::window().map_or(1.0, |w| w.device_pixel_ratio());
        let css =
            [self.canvas.client_width(), self.canvas.client_height()].map(|v| f64::from(v.max(1)));
        let most = self.device.limits().max_texture_dimension_2d;
        let scale = ratio
            .min(f64::from(most) / css[0])
            .min(f64::from(most) / css[1]);
        let [width, height] = css.map(|v| ((v * scale).round() as u32).clamp(1, most));
        if [width, height] == [self.config.width, self.config.height] {
            return;
        }
        self.canvas.set_width(width);
        self.canvas.set_height(height);
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.map.resize(width, height);
        self.dirty = true;
    }

    fn draw(&mut self) {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                self.dirty = true;
                return;
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                self.dirty = true;
                return;
            }
            wgpu::CurrentSurfaceTexture::Validation => return,
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.view_format),
            ..Default::default()
        });
        self.map.render(&view, js_sys::Date::now() / 1000.0);
        self.queue.present(frame);
    }

    fn point(&self, e: &MouseEvent) -> [f64; 2] {
        self.canvas_point(f64::from(e.client_x()), f64::from(e.client_y()))
    }

    fn canvas_point(&self, x: f64, y: f64) -> [f64; 2] {
        let rect = self.canvas.get_bounding_client_rect();
        let sx = f64::from(self.canvas.width()) / rect.width().max(1.0);
        let sy = f64::from(self.canvas.height()) / rect.height().max(1.0);
        [(x - rect.left()) * sx, (y - rect.top()) * sy]
    }
}

fn fail(e: impl Display) -> JsValue {
    JsError::new(&e.to_string()).into()
}
