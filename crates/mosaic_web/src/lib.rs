#![cfg(target_arch = "wasm32")]

use std::collections::VecDeque;
use std::fmt::Display;

use mosaic_sdk::{Bubble, Camera, Event, Image, MapView, Pin, Range};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

#[wasm_bindgen(start)]
fn start() {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&format!("mosaic: {info}").into());
    }));
}

#[wasm_bindgen(typescript_custom_section)]
const CORE_EVENT: &str = "export interface CoreEvent { kind: number; text: string; lon: number; lat: number; zoom: number; bearing: number; }";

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

    // Longitude, latitude, zoom and bearing.
    pub fn camera(&self) -> Vec<f64> {
        let c = self.view.camera();
        vec![c.lon, c.lat, c.zoom, c.bearing]
    }

    #[wasm_bindgen(js_name = setCamera)]
    pub fn set_camera(&mut self, lon: f64, lat: f64, zoom: f64, bearing: f64) {
        self.view.set_camera(Camera {
            lon,
            lat,
            zoom,
            bearing,
        });
    }

    #[wasm_bindgen(js_name = flyTo)]
    pub fn fly_to(&mut self, lon: f64, lat: f64, zoom: f64, bearing: f64) {
        self.view.fly_to(Camera {
            lon,
            lat,
            zoom,
            bearing,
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
        match images(names, name_ends, sizes, anchors, pixels) {
            Some(images) => self.view.set_images(images),
            None => self.report("images: the columns do not match"),
        }
    }

    // An empty entry in `pictures` means the pin has no own picture.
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
        importance: &[f32],
    ) {
        let count = id_ends.len();
        let columns = (
            split(ids, id_ends),
            split(images, image_ends),
            split(pictures, picture_ends),
        );
        let (Some(ids), Some(images), Some(pictures)) = columns else {
            return self.report("pins: the columns do not match");
        };
        if [
            lon.len(),
            lat.len(),
            images.len(),
            pictures.len(),
            importance.len(),
        ]
        .iter()
        .any(|&n| n != count)
        {
            return self.report("pins: the columns do not match");
        }
        let pins = ids
            .into_iter()
            .zip(images)
            .zip(pictures)
            .enumerate()
            .map(|(i, ((id, image), picture))| Pin {
                id,
                lon: lon[i],
                lat: lat[i],
                image,
                picture: Some(picture).filter(|p| !p.is_empty()),
                importance: importance[i],
            })
            .collect();
        self.view.set_pins(pins);
    }

    // An empty `image` means no bubble; `digits` holds ten names, for 0 to 9.
    #[wasm_bindgen(js_name = setBubble)]
    pub fn set_bubble(&mut self, image: &str, digits: &[u8], digit_ends: &[u32]) {
        if image.is_empty() {
            return self.view.set_bubble(None);
        }
        let digits = split(digits, digit_ends).and_then(|d| <[String; 10]>::try_from(d).ok());
        match digits {
            Some(digits) => self.view.set_bubble(Some(Bubble {
                image: image.to_owned(),
                digits,
            })),
            None => self.report("bubble: it needs ten digit names"),
        }
    }

    #[wasm_bindgen(js_name = setPicture)]
    pub fn set_picture(&mut self, name: &str, width: u32, height: u32, pixels: &[u8]) {
        self.view.set_picture(name, width, height, pixels);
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

    // Kind 1 pin tap, 2 map tap, 3 camera, 4 report, 5 picture wanted; `text` holds the id, the report or the picture's name.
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
    fn report(&mut self, text: &str) {
        self.events.push_back(Event::Report(text.into()));
    }
}

fn images(
    names: &[u8],
    name_ends: &[u32],
    sizes: &[u32],
    anchors: &[f32],
    pixels: &[u8],
) -> Option<Vec<(String, Image)>> {
    let names = split(names, name_ends)?;
    if sizes.len() != names.len() * 2 || anchors.len() != names.len() * 2 {
        return None;
    }
    let mut start = 0usize;
    let images = names
        .into_iter()
        .zip(
            sizes
                .as_chunks::<2>()
                .0
                .iter()
                .zip(anchors.as_chunks::<2>().0),
        )
        .map(|(name, (&[width, height], &[x, y]))| {
            let len = (width as usize)
                .checked_mul(height as usize)?
                .checked_mul(4)?;
            let end = start.checked_add(len)?;
            let image = Image {
                width,
                height,
                pixels: pixels.get(start..end)?.to_vec(),
                anchor: [x, y],
            };
            start = end;
            Some((name, image))
        })
        .collect::<Option<Vec<_>>>()?;
    (start == pixels.len()).then_some(images)
}

fn split(bytes: &[u8], ends: &[u32]) -> Option<Vec<String>> {
    let mut start = 0usize;
    let strings = ends
        .iter()
        .map(|&end| {
            let end = end as usize;
            let text = String::from_utf8_lossy(bytes.get(start..end)?).into_owned();
            start = end;
            Some(text)
        })
        .collect::<Option<Vec<_>>>()?;
    (start == bytes.len()).then_some(strings)
}

fn event(event: Event) -> JsValue {
    let (kind, text, [lon, lat, zoom, bearing]) = match event {
        Event::PinTap(id) => (1, id, [0.0; 4]),
        Event::MapTap { lon, lat } => (2, String::new(), [lon, lat, 0.0, 0.0]),
        Event::Camera(c) => (3, String::new(), [c.lon, c.lat, c.zoom, c.bearing]),
        Event::Report(text) => (4, text, [0.0; 4]),
        Event::PictureWanted(name) => (5, name, [0.0; 4]),
    };
    let out = js_sys::Object::new();
    let fields: [(&str, JsValue); 6] = [
        ("kind", kind.into()),
        ("text", text.into()),
        ("lon", lon.into()),
        ("lat", lat.into()),
        ("zoom", zoom.into()),
        ("bearing", bearing.into()),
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
