#![cfg(target_arch = "wasm32")]

use std::collections::VecDeque;
use std::fmt::Display;

use mosaic_sdk::{Accessed, Bounds, Camera, Event, Limits, MapView, ReportKind};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

#[wasm_bindgen(start)]
fn start() {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&format!("mosaic: {info}").into());
    }));
}

#[wasm_bindgen(typescript_custom_section)]
const CORE_TYPES: &str = "export interface CoreEvent { kind: number; text: string; detail: string; numbers: Float64Array; }
export interface CoreAccessible { kind: number; id: string; label: string; rect: Float64Array; count: number; lon: number; lat: number; zoom: number; }
export interface CoreCredit { text: string; link: string; }
export interface CoreFetch { id: number; url: string; range: { offset: number; len: number } | null; fresh: boolean; ifRange: string | null; }";

#[wasm_bindgen]
pub struct MapViewCore {
    view: MapView,
    events: VecDeque<Event>,
}

#[wasm_bindgen]
impl MapViewCore {
    // The canvas is already sized in device pixels; WebGPU where the browser has it, else WebGL2.
    pub async fn create(canvas: HtmlCanvasElement) -> Result<MapViewCore, JsValue> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL;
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

    // A browser has no device fonts: each ask is answered with none at once.
    pub fn frame(&mut self, now: f64) -> bool {
        let more = self.view.frame(now);
        let asks = self.view.device_font_asks();
        for ask in &asks {
            self.view.set_device_font(ask.id, None);
        }
        more || !asks.is_empty()
    }

    #[wasm_bindgen(js_name = wakeAt)]
    pub fn wake_at(&self) -> Option<f64> {
        self.view.wake_at()
    }

    #[wasm_bindgen(unchecked_return_type = "CoreFetch[]")]
    pub fn fetches(&mut self) -> JsValue {
        let out = js_sys::Array::new();
        for f in self.view.fetches() {
            let range = f.range.map_or(JsValue::NULL, |r| {
                object([
                    ("offset", (r.offset as f64).into()),
                    ("len", (r.len as f64).into()),
                ])
            });
            out.push(&object([
                ("id", (f.id as f64).into()),
                ("url", f.url.into()),
                ("range", range),
                ("fresh", f.fresh.into()),
                ("ifRange", f.if_range.map_or(JsValue::NULL, JsValue::from)),
            ]));
        }
        out.into()
    }

    pub fn cancels(&mut self) -> Vec<f64> {
        self.view
            .cancels()
            .into_iter()
            .map(|id| id as f64)
            .collect()
    }

    // `tag`: the answer's ETag header, or none.
    pub fn deliver(&mut self, id: f64, bytes: &[u8], tag: Option<String>) {
        self.view.deliver(id as u64, bytes, tag.as_deref());
    }

    pub fn fail(&mut self, id: f64, retry: bool, why: &str) {
        self.view.fail(id as u64, retry, why);
    }

    // An absolute URL, or none.
    #[wasm_bindgen(js_name = setTiles)]
    pub fn set_tiles(&mut self, url: Option<String>) {
        self.view.set_tiles(url.as_deref());
    }

    // An absolute folder URL, or none.
    #[wasm_bindgen(js_name = setLook)]
    pub fn set_look(&mut self, url: Option<String>) {
        self.view.set_look(url.as_deref());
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

    // `duration` in seconds; none takes a time from the distance.
    #[wasm_bindgen(js_name = flyTo)]
    pub fn fly_to(
        &mut self,
        lon: f64,
        lat: f64,
        zoom: f64,
        bearing: f64,
        tilt: f64,
        duration: Option<f64>,
    ) {
        let camera = Camera {
            lon,
            lat,
            zoom,
            bearing,
            tilt,
        };
        self.view.fly_to(camera, duration);
    }

    // `bounds`: west, south, east and north, or empty for none.
    #[wasm_bindgen(js_name = setLimits)]
    pub fn set_limits(&mut self, min_zoom: f64, max_zoom: f64, bounds: &[f64]) {
        self.view.set_limits(Limits {
            min_zoom,
            max_zoom,
            bounds: bounds_of(bounds),
        });
    }

    #[wasm_bindgen(js_name = setInteractive)]
    pub fn set_interactive(&mut self, on: bool) {
        self.view.set_interactive(on);
    }

    #[wasm_bindgen(js_name = setRotates)]
    pub fn set_rotates(&mut self, on: bool) {
        self.view.set_rotates(on);
    }

    #[wasm_bindgen(js_name = setTilts)]
    pub fn set_tilts(&mut self, on: bool) {
        self.view.set_tilts(on);
    }

    // In points; longitude and latitude, or none off the globe.
    #[wasm_bindgen(js_name = placeAt)]
    pub fn place_at(&self, x: f64, y: f64) -> Option<Vec<f64>> {
        let (lon, lat) = self.view.place_at([x, y])?;
        Some(vec![lon, lat])
    }

    // In points, or none when the place is out of sight.
    #[wasm_bindgen(js_name = pointOf)]
    pub fn point_of(&self, lon: f64, lat: f64) -> Option<Vec<f64>> {
        self.view.point_of(lon, lat).map(Vec::from)
    }

    // `places` in longitude and latitude pairs, or empty with `bounds` (west, south, east, north); `padding`
    // top, left, bottom and right in points. Longitude, latitude, zoom, bearing and tilt, or none.
    #[wasm_bindgen(js_name = cameraFor)]
    pub fn camera_for(
        &self,
        places: &[f64],
        bounds: &[f64],
        padding: &[f64],
        bearing: Option<f64>,
        tilt: Option<f64>,
    ) -> Option<Vec<f64>> {
        let places = match bounds_of(bounds) {
            Some(b) => b.outline(),
            None => places
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&[a, b]| (a, b))
                .collect(),
        };
        let padding = <[f64; 4]>::try_from(padding).ok()?;
        let c = self.view.camera_for(&places, padding, bearing, tilt)?;
        Some(vec![c.lon, c.lat, c.zoom, c.bearing, c.tilt])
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
            Err(why) => self.view.report(ReportKind::Pins, why),
        }
    }

    // An empty entry in `pictures`, `titles` or `labels` means the pin has none.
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
        labels: &[u8],
        label_ends: &[u32],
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
            labels,
            label_ends,
        );
        match pins {
            Ok(pins) => self.view.set_pins(pins),
            Err(why) => self.view.report(ReportKind::Pins, why),
        }
    }

    // Strings as UTF-8 with their end offsets; `numbers` as `mosaic_sdk::markers_from_columns` reads them.
    #[wasm_bindgen(js_name = setMarkers)]
    #[allow(clippy::too_many_arguments)]
    pub fn set_markers(
        &mut self,
        ids: &[u8],
        id_ends: &[u32],
        names: &[u8],
        name_ends: &[u32],
        fills: &[u8],
        fill_ends: &[u32],
        outlines: &[u8],
        outline_ends: &[u32],
        labels: &[u8],
        label_ends: &[u32],
        numbers: &[f64],
    ) {
        let markers = mosaic_sdk::markers_from_columns(
            id_ends.len(),
            ids,
            id_ends,
            names,
            name_ends,
            fills,
            fill_ends,
            outlines,
            outline_ends,
            labels,
            label_ends,
            numbers,
        );
        match markers {
            Ok(markers) => self.view.set_markers(markers),
            Err(why) => self.view.report(ReportKind::Markers, why),
        }
    }

    // Names with their end offsets, then every file's bytes with their end offsets.
    #[wasm_bindgen(js_name = setMarkerModels)]
    pub fn set_marker_models(
        &mut self,
        names: &[u8],
        name_ends: &[u32],
        bytes: &[u8],
        byte_ends: &[u32],
    ) {
        match mosaic_sdk::models_from_columns(names, name_ends, bytes, byte_ends) {
            Ok(models) => self.view.set_marker_models(models),
            Err(why) => self.view.report(ReportKind::Markers, why),
        }
    }

    // An empty `image` means no bubble; `digits` holds ten names, for 0 to 9.
    #[wasm_bindgen(js_name = setBubble)]
    pub fn set_bubble(&mut self, image: String, digits: &[u8], digit_ends: &[u32]) {
        match mosaic_sdk::bubble_from_columns(image, digits, digit_ends) {
            Ok(bubble) => self.view.set_bubble(bubble),
            Err(why) => self.view.report(ReportKind::Pins, why),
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
            Err(why) => self
                .view
                .report(ReportKind::Languages, format!("languages: {why}")),
        }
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

    // Kind, text, detail and the ten numbers as `Event::into_parts` states them.
    #[wasm_bindgen(js_name = nextEvent, unchecked_return_type = "CoreEvent | undefined")]
    pub fn next_event(&mut self) -> JsValue {
        if self.events.is_empty() {
            self.events.extend(self.view.events());
        }
        self.events.pop_front().map_or(JsValue::UNDEFINED, event)
    }

    // Pins (kind 0), bubbles (1) and markers (2) on screen, boxes in points; undefined when unchanged.
    #[wasm_bindgen(unchecked_return_type = "CoreAccessible[] | undefined")]
    pub fn accessibles(&mut self) -> JsValue {
        let Some(list) = self.view.accessibles() else {
            return JsValue::UNDEFINED;
        };
        let out = js_sys::Array::new();
        for a in list {
            let (kind, id, count, [lon, lat, zoom]) = match a.what {
                Accessed::Pin(id) => (0, id, 1, [0.0; 3]),
                Accessed::Bubble {
                    count,
                    lon,
                    lat,
                    zoom,
                } => (1, String::new(), count, [lon, lat, zoom]),
                Accessed::Marker(id) => (2, id, 1, [0.0; 3]),
            };
            out.push(&object([
                ("kind", kind.into()),
                ("id", id.into()),
                ("label", a.label.into()),
                ("rect", js_sys::Float64Array::from(&a.rect[..]).into()),
                ("count", count.into()),
                ("lon", lon.into()),
                ("lat", lat.into()),
                ("zoom", zoom.into()),
            ]));
        }
        out.into()
    }

    // The archive's credits; undefined when unchanged.
    #[wasm_bindgen(unchecked_return_type = "CoreCredit[] | undefined")]
    pub fn credits(&mut self) -> JsValue {
        let Some(credits) = self.view.credits() else {
            return JsValue::UNDEFINED;
        };
        let out = js_sys::Array::new();
        for c in credits {
            out.push(&object([("text", c.text.into()), ("link", c.link.into())]));
        }
        out.into()
    }

    #[wasm_bindgen(js_name = openBubble)]
    pub fn open_bubble(&mut self, lon: f64, lat: f64, zoom: f64) {
        self.view.open_bubble(lon, lat, zoom);
    }

    pub fn backend(&self) -> String {
        self.view.backend().into()
    }
}

fn event(event: Event) -> JsValue {
    let (kind, text, detail, numbers) = event.into_parts();
    object([
        ("kind", kind.into()),
        ("text", text.into()),
        ("detail", detail.into()),
        ("numbers", js_sys::Float64Array::from(&numbers[..]).into()),
    ])
}

fn bounds_of(values: &[f64]) -> Option<Bounds> {
    let [west, south, east, north] = <[f64; 4]>::try_from(values).ok()?;
    Some(Bounds {
        west,
        south,
        east,
        north,
    })
}

fn object<const N: usize>(fields: [(&str, JsValue); N]) -> JsValue {
    let out = js_sys::Object::new();
    for (name, value) in fields {
        let _ = js_sys::Reflect::set(&out, &name.into(), &value);
    }
    out.into()
}

fn fail(e: impl Display) -> JsValue {
    JsError::new(&e.to_string()).into()
}
