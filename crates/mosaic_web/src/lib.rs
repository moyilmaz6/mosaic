#![cfg(target_arch = "wasm32")]

use std::collections::VecDeque;
use std::fmt::Display;

use mosaic_sdk::{Accessed, Bounds, Camera, Event, HostWorker, Limits, MapView, ReportKind, Sight};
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
export interface CoreFetch { id: number; url: string; range: { offset: number; len: number } | null; fresh: boolean; ifRange: string | null; }
export interface CoreJob { bytes: Uint8Array; all: boolean; }";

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

    // Decoding jobs for the `DecodeWorker`s, in order: `all` goes to every worker, any other to one.
    #[wasm_bindgen(unchecked_return_type = "CoreJob[]")]
    pub fn jobs(&mut self) -> JsValue {
        let out = js_sys::Array::new();
        for job in self.view.jobs() {
            out.push(&object([
                ("bytes", js_sys::Uint8Array::from(&job.bytes[..]).into()),
                ("all", job.all.into()),
            ]));
        }
        out.into()
    }

    // A `DecodeWorker`'s result for one of `jobs`.
    pub fn done(&mut self, bytes: &[u8]) {
        self.view.done(bytes);
    }

    // The host has no such file: HTTP 404.
    pub fn missing(&mut self, id: f64, why: &str) {
        self.view.missing(id as u64, why);
    }

    // A ranged fetch was answered with the whole file.
    pub fn whole(&mut self, id: f64) {
        self.view.whole(id as u64);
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

    // 0xRRGGBBAA; its alpha is not read.
    #[wasm_bindgen(js_name = setGround)]
    pub fn set_ground(&mut self, colour: u32) {
        self.view.set_ground(colour);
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

    // `duration` in seconds, none takes a time from the distance; `curve` five numbers as the feel writes one, or empty for the feel's.
    #[wasm_bindgen(js_name = flyTo)]
    #[allow(clippy::too_many_arguments)]
    pub fn fly_to(
        &mut self,
        lon: f64,
        lat: f64,
        zoom: f64,
        bearing: f64,
        tilt: f64,
        duration: Option<f64>,
        curve: &[f64],
    ) {
        let camera = Camera {
            lon,
            lat,
            zoom,
            bearing,
            tilt,
        };
        match mosaic_sdk::curve_from_numbers(curve) {
            Ok(curve) => self.view.fly_to(camera, duration, curve),
            Err(why) => self.view.report(ReportKind::Camera, why),
        }
    }

    // The feel's numbers in its order.
    #[wasm_bindgen(js_name = setFeel)]
    pub fn set_feel(&mut self, numbers: &[f64]) {
        match mosaic_sdk::Feel::from_numbers(numbers) {
            Ok(feel) => self.view.set_feel(feel),
            Err(why) => self.view.report(ReportKind::Map, why),
        }
    }

    // `bounds`: west, south, east and north, or empty for none.
    #[wasm_bindgen(js_name = setLimits)]
    pub fn set_limits(&mut self, min_zoom: f64, max_zoom: f64, bounds: &[f64]) {
        self.view.set_limits(Limits {
            min_zoom,
            max_zoom,
            bounds: bounds_of(bounds),
            ..Limits::default()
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
        place_at(self.view.sight(), x, y)
    }

    // In points, or none when the place is out of sight.
    #[wasm_bindgen(js_name = pointOf)]
    pub fn point_of(&self, lon: f64, lat: f64) -> Option<Vec<f64>> {
        self.view.sight().point_of(lon, lat).map(Vec::from)
    }

    // `places` lon, lat pairs or `bounds` (west, south, east, north); `padding` top, left, bottom, right in points; returns the camera.
    #[wasm_bindgen(js_name = cameraFor)]
    pub fn camera_for(
        &self,
        places: &[f64],
        bounds: &[f64],
        padding: &[f64],
        bearing: Option<f64>,
        tilt: Option<f64>,
    ) -> Option<Vec<f64>> {
        camera_for(self.view.sight(), places, bounds, padding, bearing, tilt)
    }

    // Names as UTF-8 with their end offsets; `sizes` and `anchors` in pairs, `margins` in fours, `widths` in points (NaN: its own pixels); `pixels` the images one after another.
    #[wasm_bindgen(js_name = setImages)]
    #[allow(clippy::too_many_arguments)]
    pub fn set_images(
        &mut self,
        names: &[u8],
        name_ends: &[u32],
        sizes: &[u32],
        anchors: &[f32],
        margins: &[f32],
        widths: &[f32],
        pixels: &[u8],
    ) {
        let count = name_ends.len();
        match mosaic_sdk::images_from_columns(
            count, names, name_ends, sizes, anchors, margins, widths, pixels,
        ) {
            Ok(images) => self.view.set_images(images),
            Err(why) => self.view.report(ReportKind::Pins, why),
        }
    }

    // Strings as UTF-8 with their end offsets; the columns as `mosaic_sdk::pins_from_columns` reads them.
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
        details: &[u8],
        detail_ends: &[u32],
        importance: &[f32],
        scales: &[f32],
        flags: &[u8],
        labels: &[u8],
        label_ends: &[u32],
        smaller: &[u8],
        smaller_ends: &[u32],
        smaller_counts: &[u32],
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
            details,
            detail_ends,
            importance,
            scales,
            flags,
            labels,
            label_ends,
            smaller,
            smaller_ends,
            smaller_counts,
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
            labels,
            label_ends,
            numbers,
        );
        match markers {
            Ok(markers) => self.view.set_markers(markers),
            Err(why) => self.view.report(ReportKind::Markers, why),
        }
    }

    // `ids` as UTF-8 with their end offsets; `numbers` as `mosaic_sdk::glows_from_columns` reads them.
    #[wasm_bindgen(js_name = setGlows)]
    pub fn set_glows(&mut self, ids: &[u8], id_ends: &[u32], numbers: &[f64]) {
        match mosaic_sdk::glows_from_columns(id_ends.len(), ids, id_ends, numbers) {
            Ok(glows) => self.view.set_glows(glows),
            Err(why) => self.view.report(ReportKind::Glows, why),
        }
    }

    // Zoom and scale pairs.
    #[wasm_bindgen(js_name = setGlowScale)]
    pub fn set_glow_scale(&mut self, numbers: &[f64]) {
        match mosaic_sdk::glow_scale_from_numbers(numbers) {
            Ok(stops) => self.view.set_glow_scale(stops),
            Err(why) => self.view.report(ReportKind::Glows, why),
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

    // An empty `image` means no bubble; `digits` holds ten names, for 0 to 9; an empty `label` is none.
    #[wasm_bindgen(js_name = setBubble)]
    pub fn set_bubble(&mut self, image: String, digits: &[u8], digit_ends: &[u32], label: String) {
        match mosaic_sdk::bubble_from_columns(image, digits, digit_ends, label) {
            Ok(bubble) => self.view.set_bubble(bubble),
            Err(why) => self.view.report(ReportKind::Pins, why),
        }
    }

    #[wasm_bindgen(js_name = setPinsFromZoom)]
    pub fn set_pins_from_zoom(&mut self, zoom: f64) {
        self.view.set_pins_from_zoom(zoom);
    }

    #[wasm_bindgen(js_name = setPlacedShadowsFrom)]
    pub fn set_placed_shadows_from(&mut self, zoom: Option<f64>) {
        self.view.set_placed_shadows_from(zoom);
    }

    #[wasm_bindgen(js_name = setRaisedTriangleLimit)]
    pub fn set_raised_triangle_limit(&mut self, limit: u32) {
        self.view.set_raised_triangle_limit(limit);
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
            let (kind, count, [lon, lat, zoom]) = match a.what {
                Accessed::Pin => (0, 1, [0.0; 3]),
                Accessed::Bubble {
                    count,
                    lon,
                    lat,
                    zoom,
                } => (1, count, [lon, lat, zoom]),
                Accessed::Marker => (2, 1, [0.0; 3]),
            };
            out.push(&object([
                ("kind", kind.into()),
                ("id", a.id.into()),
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

// Decodes the jobs of a `MapViewCore`, in a Worker of its own.
#[wasm_bindgen]
#[derive(Default)]
pub struct DecodeWorker(HostWorker);

#[wasm_bindgen]
impl DecodeWorker {
    #[wasm_bindgen(constructor)]
    pub fn new() -> DecodeWorker {
        DecodeWorker::default()
    }

    // The result for `MapViewCore.done`; none for a job every worker takes.
    pub fn run(&mut self, job: &[u8]) -> Option<Vec<u8>> {
        self.0.run(job)
    }
}

// Before the map is ready: lon, lat, zoom, bearing, tilt, min zoom, max zoom, west, south, east, north (NaN: none), width, height, scale, then the feel's numbers.
#[wasm_bindgen(js_name = placeAtSight)]
pub fn place_at_sight(sight: &[f64], x: f64, y: f64) -> Option<Vec<f64>> {
    place_at(sight_of(sight)?, x, y)
}

#[wasm_bindgen(js_name = pointOfSight)]
pub fn point_of_sight(sight: &[f64], lon: f64, lat: f64) -> Option<Vec<f64>> {
    sight_of(sight)?.point_of(lon, lat).map(Vec::from)
}

#[wasm_bindgen(js_name = cameraForSight)]
pub fn camera_for_sight(
    sight: &[f64],
    places: &[f64],
    bounds: &[f64],
    padding: &[f64],
    bearing: Option<f64>,
    tilt: Option<f64>,
) -> Option<Vec<f64>> {
    camera_for(sight_of(sight)?, places, bounds, padding, bearing, tilt)
}

fn sight_of(values: &[f64]) -> Option<Sight> {
    let [
        lon,
        lat,
        zoom,
        bearing,
        tilt,
        min_zoom,
        max_zoom,
        w,
        s,
        e,
        n,
        width,
        height,
        scale,
    ] = <[f64; 14]>::try_from(values.get(..14)?).ok()?;
    let camera = Camera {
        lon,
        lat,
        zoom,
        bearing,
        tilt,
    };
    let limits = Limits {
        min_zoom,
        max_zoom,
        bounds: bounds_of(&[w, s, e, n]).filter(|_| !w.is_nan()),
        max_tilt: mosaic_sdk::max_tilt(&values[14..]),
    };
    let size = [width, height].map(|v| v as u32);
    Some(Sight::new(camera, limits, size, scale as f32))
}

fn place_at(sight: Sight, x: f64, y: f64) -> Option<Vec<f64>> {
    let (lon, lat) = sight.place_at([x, y])?;
    Some(vec![lon, lat])
}

fn camera_for(
    sight: Sight,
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
    let c = sight.camera_for(&places, padding, bearing, tilt)?;
    Some(vec![c.lon, c.lat, c.zoom, c.bearing, c.tilt])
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
