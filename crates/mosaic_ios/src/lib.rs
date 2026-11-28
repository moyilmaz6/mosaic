#![cfg(target_os = "ios")]
#![allow(unsafe_code)]
// The safety contract of every C function is the one `include/mosaic.h` states.
#![allow(clippy::missing_safety_doc)]

use std::collections::VecDeque;
use std::ffi::c_void;

use mosaic_sdk::{Bubble, Camera, Event, Image, MapView, Pin, Range};

pub struct MosaicView {
    map: MapView,
    ranges: VecDeque<Range>,
    events: VecDeque<Event>,
    text: String,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MosaicCamera {
    lon: f64,
    lat: f64,
    zoom: f64,
    bearing: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MosaicRange {
    offset: u64,
    len: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MosaicText {
    ptr: *const u8,
    len: usize,
}

#[repr(C)]
pub struct MosaicEvent {
    kind: u32,
    text: MosaicText,
    lon: f64,
    lat: f64,
    camera: MosaicCamera,
}

const PIN_TAP: u32 = 1;
const MAP_TAP: u32 = 2;
const CAMERA: u32 = 3;
const REPORT: u32 = 4;
const PICTURE_WANTED: u32 = 5;

// NULL when there is no GPU for the layer, with the reason written NUL-terminated and cut to `reason_cap`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_create(
    metal_layer: *mut c_void,
    width: u32,
    height: u32,
    scale: f32,
    reason: *mut u8,
    reason_cap: usize,
) -> *mut MosaicView {
    let made = if metal_layer.is_null() {
        Err("no layer".to_owned())
    } else {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let target = wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(metal_layer);
        // SAFETY: the caller hands the view's live CAMetalLayer, which wgpu retains for the surface's lifetime.
        let surface = unsafe { instance.create_surface_unsafe(target) };
        match surface {
            Ok(surface) => {
                mosaic_sdk::block_on(MapView::new(instance, surface, [width, height], scale))
            }
            Err(e) => Err(e.to_string()),
        }
    };
    match made {
        Ok(map) => Box::into_raw(Box::new(MosaicView {
            map,
            ranges: VecDeque::new(),
            events: VecDeque::new(),
            text: String::new(),
        })),
        Err(why) => {
            if !reason.is_null() && reason_cap > 0 {
                let mut end = why.len().min(reason_cap - 1);
                while !why.is_char_boundary(end) {
                    end -= 1;
                }
                // SAFETY: the caller hands `reason_cap` writable bytes; `end + 1` is at most that.
                let out = unsafe { std::slice::from_raw_parts_mut(reason, end + 1) };
                out[..end].copy_from_slice(&why.as_bytes()[..end]);
                out[end] = 0;
            }
            std::ptr::null_mut()
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_destroy(view: *mut MosaicView) {
    if !view.is_null() {
        // SAFETY: a non-null view comes from `mosaic_create` and is destroyed once.
        drop(unsafe { Box::from_raw(view) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_resize(view: *mut MosaicView, width: u32, height: u32, scale: f32) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.resize(width, height, scale);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_frame(view: *mut MosaicView, now: f64) -> bool {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    unsafe { view.as_mut() }.is_some_and(|view| view.map.frame(now))
}

// Writes up to `cap` ranges and returns how many; the rest wait for the next call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_requests(
    view: *mut MosaicView,
    out: *mut MosaicRange,
    cap: usize,
) -> usize {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    let Some(view) = (unsafe { view.as_mut() }) else {
        return 0;
    };
    view.ranges.extend(view.map.requests());
    if out.is_null() {
        return 0;
    }
    let n = cap.min(view.ranges.len());
    // SAFETY: the caller hands `cap` writable ranges; `n` is at most that.
    let out = unsafe { std::slice::from_raw_parts_mut(out, n) };
    for (slot, range) in out.iter_mut().zip(view.ranges.drain(..n)) {
        *slot = MosaicRange {
            offset: range.offset,
            len: range.len,
        };
    }
    n
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_deliver(
    view: *mut MosaicView,
    range: MosaicRange,
    bytes: *const u8,
    len: usize,
) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    // SAFETY: the caller hands `len` readable bytes.
    let bytes = unsafe { slice(bytes, len) };
    view.map.deliver(range.into(), bytes);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_fail(view: *mut MosaicView, range: MosaicRange) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.fail(range.into());
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_reset_tiles(view: *mut MosaicView) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    if let Some(view) = unsafe { view.as_mut() } {
        view.ranges.clear();
        view.map.reset_tiles();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_style(view: *mut MosaicView, text: MosaicText) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    // SAFETY: the caller hands `text.len` readable bytes.
    let text = unsafe { string(text) };
    view.map.set_style(&text);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_border_view(view: *mut MosaicView, country: MosaicText) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    // SAFETY: the caller hands `country.len` readable bytes.
    let country = unsafe { string(country) };
    view.map.set_border_view(Some(&country));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_light(view: *mut MosaicView, light: f32) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.set_light(light);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_camera(view: *const MosaicView) -> MosaicCamera {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    unsafe { view.as_ref() }.map_or_else(MosaicCamera::default, |view| view.map.camera().into())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_camera(view: *mut MosaicView, camera: MosaicCamera) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.set_camera(camera.into());
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_fly_to(view: *mut MosaicView, camera: MosaicCamera) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.fly_to(camera.into());
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_images(
    view: *mut MosaicView,
    count: usize,
    names: *const u8,
    name_ends: *const u32,
    sizes: *const u32,
    anchors: *const f32,
    pixels: *const u8,
) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    let pairs = count.saturating_mul(2);
    // SAFETY: the caller hands `count` ends and `count` pairs of sizes and of anchors.
    let (name_ends, sizes, anchors) = unsafe {
        (
            slice(name_ends, count),
            slice(sizes, pairs),
            slice(anchors, pairs),
        )
    };
    let (sizes, anchors) = (sizes.as_chunks::<2>().0, anchors.as_chunks::<2>().0);
    let Some(total) = sizes
        .iter()
        .try_fold(0usize, |sum, &[w, h]| sum.checked_add(bytes_of(w, h)?))
    else {
        return view.refuse("images: their sizes overflow");
    };
    // SAFETY: the caller hands the names up to their last end, and every image's pixels one after another.
    let (names, pixels) = unsafe { (slice(names, last(name_ends)), slice(pixels, total)) };
    let Some(names) = strings(names, name_ends) else {
        return view.refuse("images: their name ends are out of order");
    };
    let mut start = 0;
    let images = names
        .into_iter()
        .zip(sizes.iter().zip(anchors))
        .map(|(name, (&[width, height], &anchor))| {
            let end = start + bytes_of(width, height).unwrap_or(0);
            let image = Image {
                width,
                height,
                pixels: pixels.get(start..end).unwrap_or_default().to_vec(),
                anchor,
            };
            start = end;
            (name, image)
        })
        .collect();
    view.map.set_images(images);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_pins(
    view: *mut MosaicView,
    count: usize,
    ids: *const u8,
    id_ends: *const u32,
    lon: *const f64,
    lat: *const f64,
    images: *const u8,
    image_ends: *const u32,
    pictures: *const u8,
    picture_ends: *const u32,
    importance: *const f32,
) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    // SAFETY: the caller hands `count` entries in every column.
    let (id_ends, lon, lat, image_ends, picture_ends, importance) = unsafe {
        (
            slice(id_ends, count),
            slice(lon, count),
            slice(lat, count),
            slice(image_ends, count),
            slice(picture_ends, count),
            slice(importance, count),
        )
    };
    // SAFETY: the caller hands each string column up to its last end.
    let (ids, images, pictures) = unsafe {
        (
            slice(ids, last(id_ends)),
            slice(images, last(image_ends)),
            slice(pictures, last(picture_ends)),
        )
    };
    let (Some(ids), Some(images), Some(pictures)) = (
        strings(ids, id_ends),
        strings(images, image_ends),
        strings(pictures, picture_ends),
    ) else {
        return view.refuse("pins: their string ends are out of order");
    };
    let pins = ids
        .into_iter()
        .zip(images.into_iter().zip(pictures))
        .zip(lon.iter().zip(lat).zip(importance))
        .map(
            |((id, (image, picture)), ((&lon, &lat), &importance))| Pin {
                id,
                lon,
                lat,
                image,
                picture: Some(picture).filter(|p| !p.is_empty()),
                importance,
            },
        )
        .collect();
    view.map.set_pins(pins);
}

// An empty image means no bubble; otherwise `digits` holds ten names, for 0 to 9.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_bubble(
    view: *mut MosaicView,
    image: MosaicText,
    digits: *const u8,
    digit_ends: *const u32,
) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    // SAFETY: the caller hands `image.len` readable bytes.
    let image = unsafe { string(image) };
    if image.is_empty() {
        return view.map.set_bubble(None);
    }
    // SAFETY: the caller hands ten ends, and the digits' names up to the last of them.
    let (digits, digit_ends) = unsafe {
        let digit_ends = slice(digit_ends, 10);
        (slice(digits, last(digit_ends)), digit_ends)
    };
    let Some(Ok(digits)) = strings(digits, digit_ends).map(<[String; 10]>::try_from) else {
        return view.refuse("bubble: it needs ten digit names, in order");
    };
    view.map.set_bubble(Some(Bubble { image, digits }));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_picture(
    view: *mut MosaicView,
    name: MosaicText,
    width: u32,
    height: u32,
    pixels: *const u8,
) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    // SAFETY: the caller hands `name.len` readable bytes.
    let name = unsafe { string(name) };
    let Some(len) = bytes_of(width, height) else {
        return view.refuse("picture: its size overflows");
    };
    // SAFETY: the caller hands `width * height * 4` readable bytes.
    let pixels = unsafe { slice(pixels, len) };
    view.map.set_picture(&name, width, height, pixels);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_press(
    view: *mut MosaicView,
    pointer: u32,
    x: f64,
    y: f64,
    now: f64,
) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.press(pointer, [x, y], false, now);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_drag(
    view: *mut MosaicView,
    pointer: u32,
    x: f64,
    y: f64,
    now: f64,
) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.drag(pointer, [x, y], now);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_release(
    view: *mut MosaicView,
    pointer: u32,
    x: f64,
    y: f64,
    now: f64,
) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.release(pointer, [x, y], now);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_cancel(view: *mut MosaicView, pointer: u32) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.cancel(pointer);
    }
}

// The event's text stays valid until the next call on the view.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_next_event(view: *mut MosaicView, out: *mut MosaicEvent) -> bool {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL, and a writable event, or NULL.
    let (Some(view), Some(out)) = (unsafe { view.as_mut() }, unsafe { out.as_mut() }) else {
        return false;
    };
    if view.events.is_empty() {
        view.events.extend(view.map.events());
    }
    let Some(event) = view.events.pop_front() else {
        return false;
    };
    let none = MosaicCamera::default();
    let (kind, text, [lon, lat], camera) = match event {
        Event::PinTap(id) => (PIN_TAP, id, [0.0; 2], none),
        Event::MapTap { lon, lat } => (MAP_TAP, String::new(), [lon, lat], none),
        Event::Camera(camera) => (CAMERA, String::new(), [0.0; 2], camera.into()),
        Event::Report(message) => (REPORT, message, [0.0; 2], none),
        Event::PictureWanted(name) => (PICTURE_WANTED, name, [0.0; 2], none),
    };
    view.text = text;
    *out = MosaicEvent {
        kind,
        text: MosaicText {
            ptr: view.text.as_ptr(),
            len: view.text.len(),
        },
        lon,
        lat,
        camera,
    };
    true
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_backend(view: *const MosaicView) -> MosaicText {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    let backend = unsafe { view.as_ref() }.map_or("", |view| view.map.backend());
    MosaicText {
        ptr: backend.as_ptr(),
        len: backend.len(),
    }
}

impl MosaicView {
    fn refuse(&mut self, why: &str) {
        self.events.push_back(Event::Report(why.to_owned()));
    }
}

impl From<MosaicRange> for Range {
    fn from(range: MosaicRange) -> Range {
        Range {
            offset: range.offset,
            len: range.len,
        }
    }
}

impl From<MosaicCamera> for Camera {
    fn from(c: MosaicCamera) -> Camera {
        Camera {
            lon: c.lon,
            lat: c.lat,
            zoom: c.zoom,
            bearing: c.bearing,
        }
    }
}

impl From<Camera> for MosaicCamera {
    fn from(c: Camera) -> MosaicCamera {
        MosaicCamera {
            lon: c.lon,
            lat: c.lat,
            zoom: c.zoom,
            bearing: c.bearing,
        }
    }
}

// Safe when `ptr` is NULL or points at `len` readable values that outlive the slice.
unsafe fn slice<'a, T>(ptr: *const T, len: usize) -> &'a [T] {
    match ptr.is_null() || len == 0 {
        true => &[],
        // SAFETY: as the function's contract says.
        false => unsafe { std::slice::from_raw_parts(ptr, len) },
    }
}

unsafe fn string(text: MosaicText) -> String {
    // SAFETY: as the function's contract says.
    String::from_utf8_lossy(unsafe { slice(text.ptr, text.len) }).into_owned()
}

fn last(ends: &[u32]) -> usize {
    ends.last().map_or(0, |&end| end as usize)
}

// Splits one byte array at its end offsets; `None` when an end goes backwards or past the bytes.
fn strings(bytes: &[u8], ends: &[u32]) -> Option<Vec<String>> {
    let mut start = 0;
    ends.iter()
        .map(|&end| {
            let part = bytes.get(start..end as usize)?;
            start = end as usize;
            Some(String::from_utf8_lossy(part).into_owned())
        })
        .collect()
}

fn bytes_of(width: u32, height: u32) -> Option<usize> {
    (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)
}
