#![cfg(target_os = "ios")]
#![allow(unsafe_code)]
// The safety contract of every C function is the one `include/mosaic.h` states.
#![allow(clippy::missing_safety_doc)]

use std::ffi::c_void;

use mosaic_sdk::{
    Accessed, Accessible, Bounds, Camera, Credit, DeviceAsk, DeviceFont, Event, Fetch, FontData,
    Limits, MapView, Range, ReportKind, Sight,
};

pub struct MosaicView {
    map: MapView,
    events: Vec<(u32, String, String, [f64; 10])>,
    fetches: Vec<Fetch>,
    cancels: Vec<u64>,
    device_font_asks: Vec<DeviceAsk>,
    accessibles: Vec<Accessible>,
    credits: Vec<Credit>,
}

const _: () = {
    const fn send<T: Send>() {}
    send::<MosaicView>();
};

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
#[derive(Clone, Copy, Default)]
pub struct MosaicBounds {
    west: f64,
    south: f64,
    east: f64,
    north: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MosaicSight {
    camera: MosaicCamera,
    min_zoom: f64,
    max_zoom: f64,
    bounds: MosaicBounds,
    bounded: bool,
    width: u32,
    height: u32,
    scale: f32,
    feel: *const f64,
    feel_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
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
pub struct MosaicFetch {
    id: u64,
    url: MosaicText,
    range: MosaicRange,
    ranged: bool,
    fresh: bool,
    if_range: MosaicText,
}

#[repr(C)]
pub struct MosaicDeviceFontAsk {
    id: u64,
    script: MosaicText,
    language: MosaicText,
    sample: MosaicText,
    weight: u16,
    italic: bool,
}

#[repr(C)]
pub struct MosaicAccessible {
    kind: u32,
    id: MosaicText,
    label: MosaicText,
    rect: [f64; 4],
    count: u32,
    lon: f64,
    lat: f64,
    zoom: f64,
}

#[repr(C)]
pub struct MosaicCredit {
    text: MosaicText,
    link: MosaicText,
}

#[repr(C)]
pub struct MosaicEvent {
    kind: u32,
    text: MosaicText,
    detail: MosaicText,
    numbers: [f64; 10],
}

pub type MosaicRelease = Option<unsafe extern "C" fn(keep: *mut c_void)>;

struct Kept {
    bytes: *const u8,
    len: usize,
    keep: *mut c_void,
    release: MosaicRelease,
}

// SAFETY: per the header the host leaves the bytes unchanged until released, and takes release on any thread.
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
            events: Vec::new(),
            fetches: Vec::new(),
            cancels: Vec::new(),
            device_font_asks: Vec::new(),
            accessibles: Vec::new(),
            credits: Vec::new(),
        })),
        Err(why) => {
            if !reason.is_null() && reason_cap > 0 {
                let mut end = why.len().min(reason_cap - 1);
                while !why.is_char_boundary(end) {
                    end -= 1;
                }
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
        drop(unsafe { Box::from_raw(view) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_resize(view: *mut MosaicView, width: u32, height: u32, scale: f32) {
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.resize(width, height, scale);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_frame(view: *mut MosaicView, now: f64) -> bool {
    unsafe { view.as_mut() }.is_some_and(|view| view.map.frame(now))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_wake_at(view: *const MosaicView, at: *mut f64) -> bool {
    let (Some(view), Some(at)) = (unsafe { view.as_ref() }, unsafe { at.as_mut() }) else {
        return false;
    };
    view.map.wake_at().map(|wake| *at = wake).is_some()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_fetches(view: *mut MosaicView) -> usize {
    let Some(view) = (unsafe { view.as_mut() }) else {
        return 0;
    };
    view.fetches = view.map.fetches();
    view.fetches.len()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_fetch(view: *const MosaicView, at: usize) -> MosaicFetch {
    let fetch = unsafe { view.as_ref() }.and_then(|view| view.fetches.get(at));
    match fetch {
        Some(fetch) => MosaicFetch {
            id: fetch.id,
            url: MosaicText::of(&fetch.url),
            range: fetch.range.map(Into::into).unwrap_or_default(),
            ranged: fetch.range.is_some(),
            fresh: fetch.fresh,
            if_range: fetch
                .if_range
                .as_deref()
                .map_or(MosaicText::NONE, MosaicText::of),
        },
        None => MosaicFetch {
            id: 0,
            url: MosaicText::NONE,
            range: MosaicRange::default(),
            ranged: false,
            fresh: false,
            if_range: MosaicText::NONE,
        },
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_cancels(view: *mut MosaicView) -> usize {
    let Some(view) = (unsafe { view.as_mut() }) else {
        return 0;
    };
    view.cancels = view.map.cancels();
    view.cancels.len()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_cancelled(view: *const MosaicView, at: usize) -> u64 {
    unsafe { view.as_ref() }
        .and_then(|view| view.cancels.get(at).copied())
        .unwrap_or(0)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_deliver(
    view: *mut MosaicView,
    id: u64,
    bytes: *const u8,
    len: usize,
    tag: MosaicText,
) {
    if let Some(view) = unsafe { view.as_mut() } {
        let tag = (!tag.ptr.is_null()).then(|| unsafe { string(tag) });
        view.map
            .deliver(id, unsafe { slice(bytes, len) }, tag.as_deref());
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_fail(view: *mut MosaicView, id: u64, retry: bool, why: MosaicText) {
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.fail(id, retry, &unsafe { string(why) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_missing(view: *mut MosaicView, id: u64, why: MosaicText) {
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.missing(id, &unsafe { string(why) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_whole(view: *mut MosaicView, id: u64) {
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.whole(id);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_tiles(view: *mut MosaicView, url: MosaicText) {
    if let Some(view) = unsafe { view.as_mut() } {
        let url = unsafe { string(url) };
        view.map
            .set_tiles(Some(url.as_str()).filter(|url| !url.is_empty()));
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_look(view: *mut MosaicView, url: MosaicText) {
    if let Some(view) = unsafe { view.as_mut() } {
        let url = unsafe { string(url) };
        view.map
            .set_look(Some(url.as_str()).filter(|url| !url.is_empty()));
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_border_view(view: *mut MosaicView, country: MosaicText) {
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.set_border_view(Some(&unsafe { string(country) }));
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_light(view: *mut MosaicView, light: f32) {
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.set_light(light);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_ground(view: *mut MosaicView, colour: u32) {
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.set_ground(colour);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_camera(view: *const MosaicView) -> MosaicCamera {
    unsafe { view.as_ref() }.map_or_else(MosaicCamera::default, |view| view.map.camera().into())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_camera(view: *mut MosaicView, camera: MosaicCamera) {
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.set_camera(camera.into());
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_fly_to(
    view: *mut MosaicView,
    camera: MosaicCamera,
    duration: *const f64,
    curve: *const f64,
) {
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    match mosaic_sdk::curve_from_numbers(unsafe { slice(curve, 5) }) {
        Ok(curve) => {
            let duration = unsafe { duration.as_ref() }.copied();
            view.map.fly_to(camera.into(), duration, curve);
        }
        Err(why) => view.map.report(ReportKind::Camera, why),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_feel(view: *mut MosaicView, numbers: *const f64, len: usize) {
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    match mosaic_sdk::Feel::from_numbers(unsafe { slice(numbers, len) }) {
        Ok(feel) => view.map.set_feel(feel),
        Err(why) => view.map.report(ReportKind::Map, why),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_limits(
    view: *mut MosaicView,
    min_zoom: f64,
    max_zoom: f64,
    bounds: *const MosaicBounds,
) {
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.set_limits(Limits {
            min_zoom,
            max_zoom,
            bounds: unsafe { bounds.as_ref() }.map(|&b| b.into()),
            ..Limits::default()
        });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_interactive(view: *mut MosaicView, on: bool) {
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.set_interactive(on);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_rotates(view: *mut MosaicView, on: bool) {
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.set_rotates(on);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_tilts(view: *mut MosaicView, on: bool) {
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.set_tilts(on);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_place_at(
    view: *const MosaicView,
    sight: *const MosaicSight,
    x: f64,
    y: f64,
    lon: *mut f64,
    lat: *mut f64,
) -> bool {
    let (Some(sight), Some(lon), Some(lat)) =
        (unsafe { (sight_of(view, sight), lon.as_mut(), lat.as_mut()) })
    else {
        return false;
    };
    sight
        .place_at([x, y])
        .map(|place| (*lon, *lat) = place)
        .is_some()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_point_of(
    view: *const MosaicView,
    sight: *const MosaicSight,
    lon: f64,
    lat: f64,
    x: *mut f64,
    y: *mut f64,
) -> bool {
    let (Some(sight), Some(x), Some(y)) =
        (unsafe { (sight_of(view, sight), x.as_mut(), y.as_mut()) })
    else {
        return false;
    };
    sight
        .point_of(lon, lat)
        .map(|[a, b]| (*x, *y) = (a, b))
        .is_some()
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn mosaic_camera_for(
    view: *const MosaicView,
    sight: *const MosaicSight,
    count: usize,
    lon: *const f64,
    lat: *const f64,
    bounds: *const MosaicBounds,
    padding: *const f64,
    bearing: *const f64,
    tilt: *const f64,
    out: *mut MosaicCamera,
) -> bool {
    let (Some(sight), Some(out)) = (unsafe { sight_of(view, sight) }, unsafe { out.as_mut() })
    else {
        return false;
    };
    let places = match unsafe { bounds.as_ref() } {
        Some(&b) => Bounds::from(b).outline(),
        None => {
            let (lon, lat) = unsafe { (slice(lon, count), slice(lat, count)) };
            lon.iter().copied().zip(lat.iter().copied()).collect()
        }
    };
    let Ok(padding) = <[f64; 4]>::try_from(unsafe { slice(padding, 4) }) else {
        return false;
    };
    let (bearing, tilt) = unsafe { (bearing.as_ref().copied(), tilt.as_ref().copied()) };
    sight
        .camera_for(&places, padding, bearing, tilt)
        .map(|c| *out = c.into())
        .is_some()
}

// The view's own sight when there is a view, else the one the platform describes.
unsafe fn sight_of(view: *const MosaicView, sight: *const MosaicSight) -> Option<Sight> {
    if let Some(view) = unsafe { view.as_ref() } {
        return Some(view.map.sight());
    }
    let s = unsafe { sight.as_ref() }?;
    let limits = Limits {
        min_zoom: s.min_zoom,
        max_zoom: s.max_zoom,
        bounds: s.bounded.then(|| s.bounds.into()),
        max_tilt: mosaic_sdk::max_tilt(unsafe { slice(s.feel, s.feel_len) }),
    };
    Some(Sight::new(
        s.camera.into(),
        limits,
        [s.width, s.height],
        s.scale,
    ))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_images(
    view: *mut MosaicView,
    count: usize,
    names: *const u8,
    name_ends: *const u32,
    sizes: *const u32,
    anchors: *const f32,
    margins: *const f32,
    widths: *const f32,
    pixels: *const u8,
) {
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    let pairs = count.saturating_mul(2);
    let (name_ends, sizes, anchors, margins, widths) = unsafe {
        (
            slice(name_ends, count),
            slice(sizes, pairs),
            slice(anchors, pairs),
            slice(margins, pairs.saturating_mul(2)),
            slice(widths, count),
        )
    };
    let total = match mosaic_sdk::pixels_len(sizes) {
        Ok(total) => total,
        Err(why) => return view.map.report(ReportKind::Pins, why),
    };
    let names_len = mosaic_sdk::text_len(name_ends);
    let (names, pixels) = unsafe { (slice(names, names_len), slice(pixels, total)) };
    match mosaic_sdk::images_from_columns(
        count, names, name_ends, sizes, anchors, margins, widths, pixels,
    ) {
        Ok(images) => view.map.set_images(images),
        Err(why) => view.map.report(ReportKind::Pins, why),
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
    details: *const u8,
    detail_ends: *const u32,
    importance: *const f32,
    scales: *const f32,
    flags: *const u8,
    labels: *const u8,
    label_ends: *const u32,
    smaller: *const u8,
    smaller_ends: *const u32,
    smaller_counts: *const u32,
) {
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    let (id_ends, lon, lat, image_ends, picture_ends, title_ends, detail_ends) = unsafe {
        (
            slice(id_ends, count),
            slice(lon, count),
            slice(lat, count),
            slice(image_ends, count),
            slice(picture_ends, count),
            slice(title_ends, count),
            slice(detail_ends, count),
        )
    };
    let (importance, scales, flags, label_ends, smaller_counts) = unsafe {
        (
            slice(importance, count),
            slice(scales, count),
            slice(flags, count),
            slice(label_ends, count),
            slice(smaller_counts, count),
        )
    };
    let named = smaller_counts.iter().map(|&n| n as usize).sum();
    let smaller_ends = unsafe { slice(smaller_ends, named) };
    let len = mosaic_sdk::text_len;
    let (ids, images, pictures, titles, details, labels, smaller) = unsafe {
        (
            slice(ids, len(id_ends)),
            slice(images, len(image_ends)),
            slice(pictures, len(picture_ends)),
            slice(titles, len(title_ends)),
            slice(details, len(detail_ends)),
            slice(labels, len(label_ends)),
            slice(smaller, len(smaller_ends)),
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
        Ok(pins) => view.map.set_pins(pins),
        Err(why) => view.map.report(ReportKind::Pins, why),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_bubble(
    view: *mut MosaicView,
    image: MosaicText,
    count: usize,
    digits: *const u8,
    digit_ends: *const u32,
    label: MosaicText,
) {
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    let (image, digits, digit_ends, label) = unsafe {
        let ends = slice(digit_ends, count);
        (
            string(image),
            slice(digits, mosaic_sdk::text_len(ends)),
            ends,
            string(label),
        )
    };
    match mosaic_sdk::bubble_from_columns(image, digits, digit_ends, label) {
        Ok(bubble) => view.map.set_bubble(bubble),
        Err(why) => view.map.report(ReportKind::Pins, why),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_markers(
    view: *mut MosaicView,
    count: usize,
    ids: *const u8,
    id_ends: *const u32,
    names: *const u8,
    name_ends: *const u32,
    labels: *const u8,
    label_ends: *const u32,
    numbers: *const f64,
) {
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    let ends = unsafe { [id_ends, name_ends, label_ends].map(|ends| slice(ends, count)) };
    let len = mosaic_sdk::text_len;
    let [ids, names, labels] = unsafe {
        [
            slice(ids, len(ends[0])),
            slice(names, len(ends[1])),
            slice(labels, len(ends[2])),
        ]
    };
    let numbers = unsafe { slice(numbers, count.saturating_mul(mosaic_sdk::MARKER_NUMBERS)) };
    let markers = mosaic_sdk::markers_from_columns(
        count, ids, ends[0], names, ends[1], labels, ends[2], numbers,
    );
    match markers {
        Ok(markers) => view.map.set_markers(markers),
        Err(why) => view.map.report(ReportKind::Markers, why),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_glows(
    view: *mut MosaicView,
    count: usize,
    ids: *const u8,
    id_ends: *const u32,
    numbers: *const f64,
) {
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    let id_ends = unsafe { slice(id_ends, count) };
    let ids = unsafe { slice(ids, mosaic_sdk::text_len(id_ends)) };
    let numbers = unsafe { slice(numbers, count.saturating_mul(mosaic_sdk::GLOW_NUMBERS)) };
    match mosaic_sdk::glows_from_columns(count, ids, id_ends, numbers) {
        Ok(glows) => view.map.set_glows(glows),
        Err(why) => view.map.report(ReportKind::Glows, why),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_glow_scale(
    view: *mut MosaicView,
    numbers: *const f64,
    len: usize,
) {
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    match mosaic_sdk::glow_scale_from_numbers(unsafe { slice(numbers, len) }) {
        Ok(stops) => view.map.set_glow_scale(stops),
        Err(why) => view.map.report(ReportKind::Glows, why),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_marker_models(
    view: *mut MosaicView,
    count: usize,
    names: *const u8,
    name_ends: *const u32,
    bytes: *const u8,
    byte_ends: *const u32,
) {
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    let (name_ends, byte_ends) = unsafe { (slice(name_ends, count), slice(byte_ends, count)) };
    let len = mosaic_sdk::text_len;
    let (names, bytes) = unsafe { (slice(names, len(name_ends)), slice(bytes, len(byte_ends))) };
    match mosaic_sdk::models_from_columns(names, name_ends, bytes, byte_ends) {
        Ok(models) => view.map.set_marker_models(models),
        Err(why) => view.map.report(ReportKind::Markers, why),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_pins_from_zoom(view: *mut MosaicView, zoom: f64) {
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.set_pins_from_zoom(zoom);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_placed_shadows_from(view: *mut MosaicView, zoom: *const f64) {
    if let Some(view) = unsafe { view.as_mut() } {
        view.map
            .set_placed_shadows_from(unsafe { zoom.as_ref() }.copied());
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_raised_triangle_limit(view: *mut MosaicView, limit: u32) {
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.set_raised_triangle_limit(limit);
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
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    let name = unsafe { string(name) };
    let len = match mosaic_sdk::pixels_len(&[width, height]) {
        Ok(len) => len,
        Err(why) => return view.map.report(ReportKind::Pins, why),
    };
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
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    let (tags, tag_ends) = unsafe {
        let ends = slice(tag_ends, count);
        (slice(tags, mosaic_sdk::text_len(ends)), ends)
    };
    match mosaic_sdk::split(tags, tag_ends) {
        Ok(order) => view.map.set_languages(&order),
        Err(why) => view
            .map
            .report(ReportKind::Languages, format!("languages: {why}")),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_device_font_asks(view: *mut MosaicView) -> usize {
    let Some(view) = (unsafe { view.as_mut() }) else {
        return 0;
    };
    view.device_font_asks = view.map.device_font_asks();
    view.device_font_asks.len()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_device_font_ask(
    view: *const MosaicView,
    at: usize,
) -> MosaicDeviceFontAsk {
    let ask = unsafe { view.as_ref() }.and_then(|view| view.device_font_asks.get(at));
    match ask {
        Some(ask) => MosaicDeviceFontAsk {
            id: ask.id,
            script: MosaicText::of(&ask.script),
            language: ask
                .language
                .as_deref()
                .map_or(MosaicText::NONE, MosaicText::of),
            sample: MosaicText::of(&ask.sample),
            weight: ask.weight,
            italic: ask.italic,
        },
        None => MosaicDeviceFontAsk {
            id: 0,
            script: MosaicText::NONE,
            language: MosaicText::NONE,
            sample: MosaicText::NONE,
            weight: 0,
            italic: false,
        },
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_set_device_font(
    view: *mut MosaicView,
    id: u64,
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
    let Some(view) = (unsafe { view.as_mut() }) else {
        return;
    };
    let font = match bytes.is_null() {
        true => None,
        false => {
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
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.release(pointer, [x, y], now);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_cancel(view: *mut MosaicView, pointer: u32) {
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.cancel(pointer);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_events(view: *mut MosaicView) -> usize {
    let Some(view) = (unsafe { view.as_mut() }) else {
        return 0;
    };
    view.events = view
        .map
        .events()
        .into_iter()
        .map(Event::into_parts)
        .collect();
    view.events.len()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_event(view: *const MosaicView, at: usize) -> MosaicEvent {
    let event = unsafe { view.as_ref() }.and_then(|view| view.events.get(at));
    match event {
        Some((kind, text, detail, numbers)) => MosaicEvent {
            kind: *kind,
            text: MosaicText::of(text),
            detail: MosaicText::of(detail),
            numbers: *numbers,
        },
        None => MosaicEvent {
            kind: 0,
            text: MosaicText::NONE,
            detail: MosaicText::NONE,
            numbers: [0.0; 10],
        },
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_accessibles(view: *mut MosaicView, count: *mut usize) -> bool {
    let (Some(view), Some(count)) = (unsafe { view.as_mut() }, unsafe { count.as_mut() }) else {
        return false;
    };
    let Some(list) = view.map.accessibles() else {
        return false;
    };
    view.accessibles = list;
    *count = view.accessibles.len();
    true
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_accessible(view: *const MosaicView, at: usize) -> MosaicAccessible {
    let found = unsafe { view.as_ref() }.and_then(|view| view.accessibles.get(at));
    let Some(a) = found else {
        return MosaicAccessible {
            kind: 0,
            id: MosaicText::NONE,
            label: MosaicText::NONE,
            rect: [0.0; 4],
            count: 0,
            lon: 0.0,
            lat: 0.0,
            zoom: 0.0,
        };
    };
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
    MosaicAccessible {
        kind,
        id: MosaicText::of(&a.id),
        label: MosaicText::of(&a.label),
        rect: a.rect,
        count,
        lon,
        lat,
        zoom,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_credits(view: *mut MosaicView, count: *mut usize) -> bool {
    let (Some(view), Some(count)) = (unsafe { view.as_mut() }, unsafe { count.as_mut() }) else {
        return false;
    };
    let Some(credits) = view.map.credits() else {
        return false;
    };
    view.credits = credits;
    *count = view.credits.len();
    true
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_credit(view: *const MosaicView, at: usize) -> MosaicCredit {
    match unsafe { view.as_ref() }.and_then(|view| view.credits.get(at)) {
        Some(c) => MosaicCredit {
            text: MosaicText::of(&c.text),
            link: MosaicText::of(&c.link),
        },
        None => MosaicCredit {
            text: MosaicText::NONE,
            link: MosaicText::NONE,
        },
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_open_bubble(view: *mut MosaicView, lon: f64, lat: f64, zoom: f64) {
    if let Some(view) = unsafe { view.as_mut() } {
        view.map.open_bubble(lon, lat, zoom);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mosaic_backend(view: *const MosaicView) -> MosaicText {
    let backend = unsafe { view.as_ref() }.map_or("", |view| view.map.backend());
    MosaicText::of(backend)
}

impl MosaicText {
    const NONE: MosaicText = MosaicText {
        ptr: std::ptr::null(),
        len: 0,
    };

    fn of(text: &str) -> MosaicText {
        MosaicText {
            ptr: text.as_ptr(),
            len: text.len(),
        }
    }
}

impl From<Range> for MosaicRange {
    fn from(range: Range) -> MosaicRange {
        MosaicRange {
            offset: range.offset,
            len: range.len,
        }
    }
}

impl From<MosaicBounds> for Bounds {
    fn from(b: MosaicBounds) -> Bounds {
        Bounds {
            west: b.west,
            south: b.south,
            east: b.east,
            north: b.north,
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
        false => unsafe { std::slice::from_raw_parts(ptr, len) },
    }
}

unsafe fn string(text: MosaicText) -> String {
    String::from_utf8_lossy(unsafe { slice(text.ptr, text.len) }).into_owned()
}
