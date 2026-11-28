#![cfg(target_os = "ios")]
#![allow(unsafe_code)]
// The safety contract of every C function is the one `include/mosaic.h` states.
#![allow(clippy::missing_safety_doc)]

use std::collections::VecDeque;
use std::ffi::c_void;

use mosaic_sdk::{Camera, DeviceFont, Event, FontData, Image, MapView, Range};

const DEVICE_FONT_WANTED: u32 = 8;

pub struct MosaicView {
    map: MapView,
    ranges: VecDeque<Range>,
    events: VecDeque<Event>,
    text: String,
    detail: String,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MosaicCamera {
    lon: f64,
    lat: f64,
    zoom: f64,
    bearing: f64,
    tilt: f64,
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
    detail: MosaicText,
}

pub type MosaicRelease = Option<unsafe extern "C" fn(keep: *mut c_void)>;

struct Kept {
    bytes: *const u8,
    len: usize,
    keep: *mut c_void,
    release: MosaicRelease,
}

// SAFETY: the header binds the host to leave the bytes unchanged until released, and to accept the release on any thread.
unsafe impl Send for Kept {}
// SAFETY: as for `Send`; the bytes are only ever read.
unsafe impl Sync for Kept {}

impl AsRef<[u8]> for Kept {
    fn as_ref(&self) -> &[u8] {
        // SAFETY: the host hands `len` readable bytes that live until `release`, which runs only on drop.
        unsafe { slice(self.bytes, self.len) }
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        if let Some(release) = self.release {
            // SAFETY: the host's release, called once with its own `keep`.
            unsafe { release(self.keep) };
        }
    }
}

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
            detail: String::new(),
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
    let total = match mosaic_sdk::pixels_len(sizes) {
        Ok(total) => total,
        Err(why) => return view.refuse(why),
    };
    let names_len = mosaic_sdk::text_len(name_ends);
    // SAFETY: the caller hands the names up to their last end, and every image's pixels one after another.
    let (names, pixels) = unsafe { (slice(names, names_len), slice(pixels, total)) };
    match mosaic_sdk::images_from_columns(count, names, name_ends, sizes, anchors, pixels) {
        Ok(images) => view.map.set_images(images),
        Err(why) => view.refuse(why),
    }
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
    titles: *const u8,
    title_ends: *const u32,
    importance: *const f32,
) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    // SAFETY: the caller hands `count` entries in every column.
    let (id_ends, lon, lat, image_ends, picture_ends, title_ends, importance) = unsafe {
        (
            slice(id_ends, count),
            slice(lon, count),
            slice(lat, count),
            slice(image_ends, count),
            slice(picture_ends, count),
            slice(title_ends, count),
            slice(importance, count),
        )
    };
    let len = mosaic_sdk::text_len;
    // SAFETY: the caller hands each string column up to its last end.
    let (ids, images, pictures, titles) = unsafe {
        (
            slice(ids, len(id_ends)),
            slice(images, len(image_ends)),
            slice(pictures, len(picture_ends)),
            slice(titles, len(title_ends)),
        )
    };
    let pins = mosaic_sdk::pins_from_columns(
        count,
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
        Ok(pins) => view.map.set_pins(pins),
        Err(why) => view.refuse(why),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_bubble(
    view: *mut MosaicView,
    image: MosaicText,
    count: usize,
    digits: *const u8,
    digit_ends: *const u32,
) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    // SAFETY: the caller hands `image.len` readable bytes, `count` ends, and the digits' names up to the last end.
    let (image, digits, digit_ends) = unsafe {
        let ends = slice(digit_ends, count);
        (
            string(image),
            slice(digits, mosaic_sdk::text_len(ends)),
            ends,
        )
    };
    match mosaic_sdk::bubble_from_columns(image, digits, digit_ends) {
        Ok(bubble) => view.map.set_bubble(bubble),
        Err(why) => view.refuse(why),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_pins_from_zoom(view: *mut MosaicView, zoom: f64) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.set_pins_from_zoom(zoom);
    }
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
    let len = match mosaic_sdk::pixels_len(&[width, height]) {
        Ok(len) => len,
        Err(why) => return view.refuse(why),
    };
    // SAFETY: the caller hands `width * height * 4` readable bytes.
    let pixels = unsafe { slice(pixels, len) };
    view.map.set_picture(&name, width, height, pixels);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_languages(
    view: *mut MosaicView,
    count: usize,
    tags: *const u8,
    tag_ends: *const u32,
) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    // SAFETY: the caller hands `count` ends and the tags up to the last end.
    let (tags, tag_ends) = unsafe {
        let ends = slice(tag_ends, count);
        (slice(tags, mosaic_sdk::text_len(ends)), ends)
    };
    match mosaic_sdk::split(tags, tag_ends) {
        Ok(order) => view.map.set_languages(&order),
        Err(why) => view.refuse(format!("languages: {why}")),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_font(
    view: *mut MosaicView,
    name: MosaicText,
    bytes: *const u8,
    len: usize,
    keep: *mut c_void,
    release: MosaicRelease,
) {
    let kept = Kept {
        bytes,
        len,
        keep,
        release,
    };
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    // SAFETY: the caller hands `name.len` readable bytes.
    let name = unsafe { string(name) };
    let data = match bytes.is_null() {
        true => None,
        false => Some(FontData::new(kept)),
    };
    view.map.set_font(&name, data);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_model(
    view: *mut MosaicView,
    name: MosaicText,
    bytes: *const u8,
    len: usize,
) {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    // SAFETY: the caller hands `name.len` readable bytes.
    let name = unsafe { string(name) };
    let data = match bytes.is_null() {
        true => None,
        // SAFETY: the caller hands `len` readable bytes.
        false => Some(unsafe { slice(bytes, len) }),
    };
    view.map.set_model(&name, data);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_icon(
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
    let image = match pixels.is_null() {
        true => None,
        false => {
            let len = match mosaic_sdk::pixels_len(&[width, height]) {
                Ok(len) => len,
                Err(why) => return view.refuse(why),
            };
            // SAFETY: the caller hands `width * height * 4` readable bytes.
            let pixels = unsafe { slice(pixels, len) }.to_vec();
            Some(Image {
                width,
                height,
                pixels,
                anchor: [0.5, 0.5],
            })
        }
    };
    view.map.set_icon(&name, image);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_device_font(
    view: *mut MosaicView,
    id: u32,
    bytes: *const u8,
    len: usize,
    index: u32,
    postscript_name: MosaicText,
    axis_count: usize,
    axis_tags: *const u32,
    axis_values: *const f32,
    keep: *mut c_void,
    release: MosaicRelease,
) {
    let kept = Kept {
        bytes,
        len,
        keep,
        release,
    };
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    let font = match bytes.is_null() {
        true => None,
        false => {
            // SAFETY: the caller hands `postscript_name.len` readable bytes, and `axis_count` tags and values.
            let (name, tags, values) = unsafe {
                (
                    string(postscript_name),
                    slice(axis_tags, axis_count),
                    slice(axis_values, axis_count),
                )
            };
            Some(DeviceFont {
                data: FontData::new(kept),
                index,
                name,
                axes: tags
                    .iter()
                    .zip(values)
                    .map(|(tag, value)| (tag.to_be_bytes(), *value))
                    .collect(),
            })
        }
    };
    view.map.set_device_font(id, font);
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
    let (kind, text, detail, [lon, lat, zoom, bearing, tilt]) = event.into_parts();
    view.text = text;
    view.detail = detail;
    let camera = match kind {
        DEVICE_FONT_WANTED => MosaicCamera {
            lon: zoom,
            ..MosaicCamera::default()
        },
        _ => MosaicCamera {
            lon,
            lat,
            zoom,
            bearing,
            tilt,
        },
    };
    *out = MosaicEvent {
        kind,
        text: MosaicText::of(&view.text),
        lon,
        lat,
        camera,
        detail: MosaicText::of(&view.detail),
    };
    true
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_backend(view: *const MosaicView) -> MosaicText {
    // SAFETY: the caller hands a view from `mosaic_create`, or NULL.
    let backend = unsafe { view.as_ref() }.map_or("", |view| view.map.backend());
    MosaicText::of(backend)
}

impl MosaicText {
    fn of(text: &str) -> MosaicText {
        MosaicText {
            ptr: text.as_ptr(),
            len: text.len(),
        }
    }
}

impl MosaicView {
    fn refuse(&mut self, why: String) {
        self.events.push_back(Event::Report(why));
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
            tilt: c.tilt,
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
            tilt: c.tilt,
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
