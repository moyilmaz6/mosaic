#![cfg(target_arch = "wasm32")]

use std::collections::VecDeque;
use std::fmt::Display;

use mosaic_sdk::{Camera, Event, FontData, Image, MapView, Range};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

#[wasm_bindgen(start)]
fn start() {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&format!("mosaic: {info}").into());
    }));
}

#[wasm_bindgen(typescript_custom_section)]
const CORE_EVENT: &str = "export interface CoreEvent { kind: number; text: string; detail: string; lon: number; lat: number; zoom: number; bearing: number; tilt: number; }";

#[wasm_bindgen]
pub struct MapViewCore {
    view: MapView,
    events: VecDeque<Event>,
}

#[wasm_bindgen]
impl MapViewCore {
    // `backend` is "auto" (WebGPU where the browser has it, else WebGL2) or "webgl2"; the canvas is already sized in device pixels.
    pub async fn create(
        canvas: HtmlCanvasElement,
        backend: String,
    ) -> Result<MapViewCore, JsValue> {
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
        let size = [canvas.width(), canvas.height()];
        let scale = web_sys::window().map_or(1.0, |w| w.device_pixel_ratio()) as f32;
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
            .map_err(fail)?;
        let view = MapView::new(instance, surface, size, scale)
            .await
            .map_err(fail)?;
        Ok(MapViewCore {
            view,
            events: VecDeque::new(),
        })
    }

    pub fn resize(&mut self, width: u32, height: u32, scale: f32) {
        self.view.resize(width, height, scale);
    }

    pub fn frame(&mut self, now: f64) -> bool {
        self.view.frame(now)
    }

    // The ranges wanted since the last call, as offset, length, offset, length…
    pub fn requests(&mut self) -> Vec<f64> {
        self.view
            .requests()
            .into_iter()
            .flat_map(|r| [r.offset as f64, r.len as f64])
            .collect()
    }

    pub fn deliver(&mut self, offset: f64, len: f64, bytes: &[u8]) {
        self.view.deliver(range(offset, len), bytes);
    }

    pub fn fail(&mut self, offset: f64, len: f64) {
        self.view.fail(range(offset, len));
    }

    #[wasm_bindgen(js_name = resetTiles)]
    pub fn reset_tiles(&mut self) {
        self.view.reset_tiles();
    }

    #[wasm_bindgen(js_name = setStyle)]
    pub fn set_style(&mut self, text: &str) {
        self.view.set_style(text);
    }

    #[wasm_bindgen(js_name = setBorderView)]
    pub fn set_border_view(&mut self, country: Option<String>) {
        self.view.set_border_view(country.as_deref());
    }

    #[wasm_bindgen(js_name = setLight)]
    pub fn set_light(&mut self, light: f32) {
        self.view.set_light(light);
    }

    // Longitude, latitude, zoom, bearing and tilt.
    pub fn camera(&self) -> Vec<f64> {
        let c = self.view.camera();
        vec![c.lon, c.lat, c.zoom, c.bearing, c.tilt]
    }

    #[wasm_bindgen(js_name = setCamera)]
    pub fn set_camera(&mut self, lon: f64, lat: f64, zoom: f64, bearing: f64, tilt: f64) {
        self.view.set_camera(Camera {
            lon,
            lat,
            zoom,
            bearing,
            tilt,
        });
    }

    #[wasm_bindgen(js_name = flyTo)]
    pub fn fly_to(&mut self, lon: f64, lat: f64, zoom: f64, bearing: f64, tilt: f64) {
        self.view.fly_to(Camera {
            lon,
            lat,
            zoom,
            bearing,
            tilt,
        });
    }

    // Names as UTF-8 with their end offsets; `sizes` and `anchors` in pairs; `pixels` the images one after another.
    #[wasm_bindgen(js_name = setImages)]
    pub fn set_images(
        &mut self,
        names: &[u8],
        name_ends: &[u32],
        sizes: &[u32],
        anchors: &[f32],
        pixels: &[u8],
    ) {
        let count = name_ends.len();
        match mosaic_sdk::images_from_columns(count, names, name_ends, sizes, anchors, pixels) {
            Ok(images) => self.view.set_images(images),
            Err(why) => self.report(why),
        }
    }

    // An empty entry in `pictures` or `titles` means the pin has none.
    #[wasm_bindgen(js_name = setPins)]
    #[allow(clippy::too_many_arguments)]
    pub fn set_pins(
        &mut self,
        ids: &[u8],
        id_ends: &[u32],
        lon: &[f64],
        lat: &[f64],
        images: &[u8],
        image_ends: &[u32],
        pictures: &[u8],
        picture_ends: &[u32],
        titles: &[u8],
        title_ends: &[u32],
        importance: &[f32],
    ) {
        let pins = mosaic_sdk::pins_from_columns(
            id_ends.len(),
            ids,
            id_ends,
            lon,
            lat,
            images,
            image_ends,
            pictures,
            picture_ends,
            titles,
            title_ends,
            importance,
        );
        match pins {
            Ok(pins) => self.view.set_pins(pins),
            Err(why) => self.report(why),
        }
    }

    // An empty `image` means no bubble; `digits` holds ten names, for 0 to 9.
    #[wasm_bindgen(js_name = setBubble)]
    pub fn set_bubble(&mut self, image: String, digits: &[u8], digit_ends: &[u32]) {
        match mosaic_sdk::bubble_from_columns(image, digits, digit_ends) {
            Ok(bubble) => self.view.set_bubble(bubble),
            Err(why) => self.report(why),
        }
    }

    #[wasm_bindgen(js_name = setPinsFromZoom)]
    pub fn set_pins_from_zoom(&mut self, zoom: f64) {
        self.view.set_pins_from_zoom(zoom);
    }

    #[wasm_bindgen(js_name = setPicture)]
    pub fn set_picture(&mut self, name: &str, width: u32, height: u32, pixels: &[u8]) {
        self.view.set_picture(name, width, height, pixels);
    }

    // The language tags as UTF-8 with their end offsets, most preferred first.
    #[wasm_bindgen(js_name = setLanguages)]
    pub fn set_languages(&mut self, tags: &[u8], ends: &[u32]) {
        match mosaic_sdk::split(tags, ends) {
            Ok(order) => self.view.set_languages(&order),
            Err(why) => self.report(format!("languages: {why}")),
        }
    }

    // `bytes` absent: the font could not be read.
    #[wasm_bindgen(js_name = setFont)]
    pub fn set_font(&mut self, name: &str, bytes: Option<Vec<u8>>) {
        self.view.set_font(name, bytes.map(FontData::new));
    }

    // `pixels` absent: the icon could not be read; otherwise RGBA8 with straight alpha, drawn centred.
    #[wasm_bindgen(js_name = setIcon)]
    pub fn set_icon(&mut self, name: &str, width: u32, height: u32, pixels: Option<Vec<u8>>) {
        let image = pixels.map(|pixels| Image {
            width,
            height,
            pixels,
            anchor: [0.5, 0.5],
        });
        self.view.set_icon(name, image);
    }

    // `bytes` absent: the model file could not be read.
    #[wasm_bindgen(js_name = setModel)]
    pub fn set_model(&mut self, name: &str, bytes: Option<Vec<u8>>) {
        self.view.set_model(name, bytes.as_deref());
    }

    // A browser has no device fonts: the answer is always none.
    #[wasm_bindgen(js_name = setDeviceFont)]
    pub fn set_device_font(&mut self, id: u32) {
        self.view.set_device_font(id, None);
    }

    pub fn press(&mut self, pointer: u32, x: f64, y: f64, turning: bool, now: f64) {
        self.view.press(pointer, [x, y], turning, now);
    }

    pub fn drag(&mut self, pointer: u32, x: f64, y: f64, now: f64) {
        self.view.drag(pointer, [x, y], now);
    }

    pub fn release(&mut self, pointer: u32, x: f64, y: f64, now: f64) {
        self.view.release(pointer, [x, y], now);
    }

    pub fn cancel(&mut self, pointer: u32) {
        self.view.cancel(pointer);
    }

    // `by` in points, positive away from the user.
    pub fn wheel(&mut self, x: f64, y: f64, by: f64, pinch: bool) {
        self.view.wheel([x, y], by, pinch);
    }

    #[wasm_bindgen(js_name = gestureStart)]
    pub fn gesture_start(&mut self) {
        self.view.gesture_start();
    }

    pub fn gesture(&mut self, x: f64, y: f64, scale: f64, rotation: f64) {
        self.view.gesture([x, y], scale, rotation);
    }

    #[wasm_bindgen(js_name = gestureEnd)]
    pub fn gesture_end(&mut self) {
        self.view.gesture_end();
    }

    // Kinds as `Event::into_parts` states them; `lon`, `lat`, `zoom` and `bearing` and `tilt` hold its five numbers.
    #[wasm_bindgen(js_name = nextEvent, unchecked_return_type = "CoreEvent | undefined")]
    pub fn next_event(&mut self) -> JsValue {
        if self.events.is_empty() {
            self.events.extend(self.view.events());
        }
        self.events.pop_front().map_or(JsValue::UNDEFINED, event)
    }

    pub fn backend(&self) -> String {
        self.view.backend().into()
    }
}

impl MapViewCore {
    fn report(&mut self, text: String) {
        self.events.push_back(Event::Report(text));
    }
}

fn event(event: Event) -> JsValue {
    let (kind, text, detail, [lon, lat, zoom, bearing, tilt]) = event.into_parts();
    let out = js_sys::Object::new();
    let fields: [(&str, JsValue); 8] = [
        ("kind", kind.into()),
        ("text", text.into()),
        ("detail", detail.into()),
        ("lon", lon.into()),
        ("lat", lat.into()),
        ("zoom", zoom.into()),
        ("bearing", bearing.into()),
        ("tilt", tilt.into()),
    ];
    for (name, value) in fields {
        let _ = js_sys::Reflect::set(&out, &name.into(), &value);
    }
    out.into()
}

fn range(offset: f64, len: f64) -> Range {
    Range {
        offset: offset as u64,
        len: len as u64,
    }
}

fn fail(e: impl Display) -> JsValue {
    JsError::new(&e.to_string()).into()
}
