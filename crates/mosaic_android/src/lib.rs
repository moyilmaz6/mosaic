#![cfg(target_os = "android")]
#![allow(unsafe_code, non_snake_case)]

use std::collections::VecDeque;
use std::ptr::{NonNull, null_mut};

use jni_sys::{
    JNIEnv, jarray, jboolean, jbyteArray, jclass, jdouble, jdoubleArray, jfloat, jfloatArray, jint,
    jintArray, jlong, jlongArray, jobject, jsize, jstring,
};
use mosaic_sdk::{Bubble, Camera, Event, Image, MapView, Pin, Range};
use wgpu::rwh::{AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle};

const BACKENDS: &[(&str, wgpu::Backends)] = &[
    ("vulkan", wgpu::Backends::VULKAN),
    ("gles", wgpu::Backends::GL),
];

struct View {
    map: MapView,
    window: Option<Window>,
    events: VecDeque<Event>,
}

impl View {
    fn report(&mut self, text: impl Into<String>) {
        self.events.push_back(Event::Report(text.into()));
    }
}

impl Drop for View {
    fn drop(&mut self) {
        self.map.set_surface(None);
        self.window = None;
    }
}

// A window acquired from a Java Surface, released when dropped; any wgpu surface made from it is dropped first.
struct Window(NonNull<ndk_sys::ANativeWindow>);

impl Window {
    fn new(env: Env, surface: jobject) -> Option<Window> {
        if surface.is_null() {
            return None;
        }
        // SAFETY: env and surface are live for this call; ndk-sys names the same JNIEnv through an older jni-sys.
        let window = unsafe { ndk_sys::ANativeWindow_fromSurface(env.0.cast(), surface.cast()) };
        NonNull::new(window).map(Window)
    }

    fn surface(&self, instance: &wgpu::Instance) -> Result<wgpu::Surface<'static>, String> {
        let target = wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(RawDisplayHandle::Android(AndroidDisplayHandle::new())),
            raw_window_handle: RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(
                self.0.cast(),
            )),
        };
        // SAFETY: every owner drops the surface before this window, which stays acquired until then.
        unsafe { instance.create_surface_unsafe(target) }.map_err(|e| e.to_string())
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: the window was acquired once by ANativeWindow_fromSurface and is released once.
        unsafe { ndk_sys::ANativeWindow_release(self.0.as_ptr()) }
    }
}

#[derive(Clone, Copy)]
struct Env(*mut JNIEnv);

type Region<J> = unsafe extern "system" fn(*mut JNIEnv, jarray, jsize, jsize, *mut J);

impl Env {
    fn len(self, array: jarray) -> usize {
        if array.is_null() {
            return 0;
        }
        // SAFETY: env is this call's JNIEnv and array a live array reference it handed over.
        let len = unsafe { ((**self.0).v1_6.GetArrayLength)(self.0, array) };
        usize::try_from(len).unwrap_or(0)
    }

    fn region<T: Copy + Default, J>(self, array: jarray, get: Region<J>) -> Vec<T> {
        const { assert!(size_of::<T>() == size_of::<J>()) };
        let len = self.len(array);
        let mut out = vec![T::default(); len];
        if let Ok(count) = jsize::try_from(len)
            && count > 0
        {
            // SAFETY: out holds exactly the array's length of elements of the same size as J.
            unsafe { get(self.0, array, 0, count, out.as_mut_ptr().cast()) };
        }
        out
    }

    fn bytes(self, array: jbyteArray) -> Vec<u8> {
        // SAFETY: env is this call's JNIEnv.
        self.region(array, unsafe { (**self.0).v1_6.GetByteArrayRegion })
    }

    fn ints(self, array: jintArray) -> Vec<u32> {
        // SAFETY: env is this call's JNIEnv.
        self.region(array, unsafe { (**self.0).v1_6.GetIntArrayRegion })
    }

    fn floats(self, array: jfloatArray) -> Vec<f32> {
        // SAFETY: env is this call's JNIEnv.
        self.region(array, unsafe { (**self.0).v1_6.GetFloatArrayRegion })
    }

    fn doubles(self, array: jdoubleArray) -> Vec<f64> {
        // SAFETY: env is this call's JNIEnv.
        self.region(array, unsafe { (**self.0).v1_6.GetDoubleArrayRegion })
    }

    fn text(self, array: jbyteArray) -> String {
        String::from_utf8_lossy(&self.bytes(array)).into_owned()
    }

    fn string(self, string: jstring) -> String {
        if string.is_null() {
            return String::new();
        }
        // SAFETY: env is this call's JNIEnv and string a live String reference.
        let (chars, len) = unsafe {
            (
                ((**self.0).v1_6.GetStringLength)(self.0, string),
                ((**self.0).v1_6.GetStringUTFLength)(self.0, string),
            )
        };
        let mut out = vec![0u8; usize::try_from(len).unwrap_or(0) + 1];
        // SAFETY: out has room for the string's modified UTF-8 and a closing zero.
        unsafe {
            ((**self.0).v1_6.GetStringUTFRegion)(self.0, string, 0, chars, out.as_mut_ptr().cast())
        };
        out.truncate(out.len() - 1);
        String::from_utf8_lossy(&out).into_owned()
    }

    fn put_bytes(self, array: jbyteArray, bytes: &[u8]) {
        let len = bytes.len().min(self.len(array));
        if let Ok(count) = jsize::try_from(len)
            && count > 0
        {
            // SAFETY: count fits both the array and bytes.
            unsafe {
                ((**self.0).v1_6.SetByteArrayRegion)(self.0, array, 0, count, bytes.as_ptr().cast())
            };
        }
    }

    fn put_doubles(self, array: jdoubleArray, values: &[f64]) {
        let len = values.len().min(self.len(array));
        if let Ok(count) = jsize::try_from(len)
            && count > 0
        {
            // SAFETY: count fits both the array and values.
            unsafe {
                ((**self.0).v1_6.SetDoubleArrayRegion)(self.0, array, 0, count, values.as_ptr())
            };
        }
    }

    fn new_bytes(self, bytes: &[u8]) -> jbyteArray {
        let Ok(count) = jsize::try_from(bytes.len()) else {
            return null_mut();
        };
        // SAFETY: env is this call's JNIEnv; a null array means the JVM is out of memory and has thrown.
        let array = unsafe { ((**self.0).v1_6.NewByteArray)(self.0, count) };
        self.put_bytes(array, bytes);
        array
    }

    fn new_longs(self, values: &[i64]) -> jlongArray {
        let Ok(count) = jsize::try_from(values.len()) else {
            return null_mut();
        };
        // SAFETY: env is this call's JNIEnv; the region is written only into an array of count elements.
        unsafe {
            let array = ((**self.0).v1_6.NewLongArray)(self.0, count);
            if !array.is_null() && count > 0 {
                ((**self.0).v1_6.SetLongArrayRegion)(self.0, array, 0, count, values.as_ptr());
            }
            array
        }
    }

    fn new_doubles(self, values: &[f64]) -> jdoubleArray {
        let Ok(count) = jsize::try_from(values.len()) else {
            return null_mut();
        };
        // SAFETY: env is this call's JNIEnv; a null array means the JVM is out of memory and has thrown.
        let array = unsafe { ((**self.0).v1_6.NewDoubleArray)(self.0, count) };
        self.put_doubles(array, values);
        array
    }
}

fn view<'a>(handle: jlong) -> Option<&'a mut View> {
    // SAFETY: a nonzero handle is a View from create that destroy has not freed, used on the main thread only.
    unsafe { (handle as *mut View).as_mut() }
}

// `backend` is "auto" (Vulkan, else GL) or "gles"; 0 and the reason in `reason` when the device has no GPU for the surface.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_create(
    env: *mut JNIEnv,
    _class: jclass,
    surface: jobject,
    width: jint,
    height: jint,
    scale: jfloat,
    backend: jstring,
    reason: jbyteArray,
) -> jlong {
    let env = Env(env);
    let size = [width, height].map(|v| u32::try_from(v).unwrap_or(0).max(1));
    match create(env, surface, size, scale, &env.string(backend)) {
        Ok(view) => Box::into_raw(Box::new(view)) as jlong,
        Err(why) => {
            env.put_bytes(reason, why.as_bytes());
            0
        }
    }
}

fn create(
    env: Env,
    surface: jobject,
    size: [u32; 2],
    scale: f32,
    backend: &str,
) -> Result<View, String> {
    let tries = match backend {
        "auto" => BACKENDS,
        "gles" => &BACKENDS[1..],
        other => return Err(format!("backend {other:?} is neither auto nor gles")),
    };
    let window = Window::new(env, surface).ok_or("the surface has no window")?;
    let mut why = Vec::new();
    for &(name, backends) in tries {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = backends;
        let instance = wgpu::Instance::new(desc);
        let made = window
            .surface(&instance)
            .and_then(|s| mosaic_sdk::block_on(MapView::new(instance, s, size, scale)));
        match made {
            Ok(map) => {
                return Ok(View {
                    map,
                    window: Some(window),
                    events: VecDeque::new(),
                });
            }
            Err(e) => why.push(format!("{name}: {e}")),
        }
    }
    Err(why.join("; "))
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_destroy(_env: *mut JNIEnv, _class: jclass, handle: jlong) {
    if handle != 0 {
        // SAFETY: the handle came from Box::into_raw in create and is freed once.
        drop(unsafe { Box::from_raw(handle as *mut View) });
    }
}

// A null surface detaches the window and keeps the map.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setSurface(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    surface: jobject,
) {
    let Some(view) = view(handle) else { return };
    view.map.set_surface(None);
    view.window = None;
    let Some(window) = Window::new(Env(env), surface) else {
        return;
    };
    match window.surface(view.map.instance()) {
        Ok(surface) => {
            view.map.set_surface(Some(surface));
            view.window = Some(window);
        }
        Err(e) => view.report(format!("surface: {e}")),
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_resize(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    width: jint,
    height: jint,
    scale: jfloat,
) {
    if let Some(view) = view(handle) {
        let [width, height] = [width, height].map(|v| u32::try_from(v).unwrap_or(0).max(1));
        view.map.resize(width, height, scale);
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_frame(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    now: jdouble,
) -> jboolean {
    view(handle).is_some_and(|view| view.map.frame(now))
}

// Offset and length pairs.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_requests(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
) -> jlongArray {
    let pairs: Vec<i64> = view(handle)
        .map(|view| view.map.requests())
        .unwrap_or_default()
        .into_iter()
        .flat_map(|r| [r.offset as i64, r.len as i64])
        .collect();
    Env(env).new_longs(&pairs)
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_deliver(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    offset: jlong,
    len: jlong,
    bytes: jbyteArray,
) {
    if let Some(view) = view(handle) {
        view.map.deliver(range(offset, len), &Env(env).bytes(bytes));
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_fail(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    offset: jlong,
    len: jlong,
) {
    if let Some(view) = view(handle) {
        view.map.fail(range(offset, len));
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_resetTiles(_env: *mut JNIEnv, _class: jclass, handle: jlong) {
    if let Some(view) = view(handle) {
        view.map.reset_tiles();
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setStyle(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    text: jbyteArray,
) {
    if let Some(view) = view(handle) {
        view.map.set_style(&Env(env).text(text));
    }
}

// An empty country means none.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setBorderView(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    country: jbyteArray,
) {
    if let Some(view) = view(handle) {
        view.map.set_border_view(Some(&Env(env).text(country)));
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setLight(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    light: jfloat,
) {
    if let Some(view) = view(handle) {
        view.map.set_light(light);
    }
}

// Longitude, latitude, zoom and bearing.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_camera(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
) -> jdoubleArray {
    let c = view(handle).map(|view| view.map.camera());
    let values = c.map_or([0.0; 4], |c| [c.lon, c.lat, c.zoom, c.bearing]);
    Env(env).new_doubles(&values)
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setCamera(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    lon: jdouble,
    lat: jdouble,
    zoom: jdouble,
    bearing: jdouble,
) {
    if let Some(view) = view(handle) {
        view.map.set_camera(Camera {
            lon,
            lat,
            zoom,
            bearing,
        });
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_flyTo(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    lon: jdouble,
    lat: jdouble,
    zoom: jdouble,
    bearing: jdouble,
) {
    if let Some(view) = view(handle) {
        view.map.fly_to(Camera {
            lon,
            lat,
            zoom,
            bearing,
        });
    }
}

// Names as UTF-8 with their end offsets; `sizes` and `anchors` in pairs; `pixels` the images one after another.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setImages(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    count: jint,
    names: jbyteArray,
    name_ends: jintArray,
    sizes: jintArray,
    anchors: jfloatArray,
    pixels: jbyteArray,
) {
    let Some(view) = view(handle) else { return };
    let env = Env(env);
    let names = split(&env.bytes(names), &env.ints(name_ends));
    let images = names.and_then(|names| {
        let sizes = env.ints(sizes);
        let anchors = env.floats(anchors);
        images(count, names, &sizes, &anchors, &env.bytes(pixels))
    });
    match images {
        Some(images) => view.map.set_images(images),
        None => view.report("images: the columns do not match"),
    }
}

// An empty entry in `pictures` means the pin has no own picture.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
extern "system" fn Java_mosaic_Native_setPins(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    count: jint,
    ids: jbyteArray,
    id_ends: jintArray,
    lon: jdoubleArray,
    lat: jdoubleArray,
    images: jbyteArray,
    image_ends: jintArray,
    pictures: jbyteArray,
    picture_ends: jintArray,
    importance: jfloatArray,
) {
    let Some(view) = view(handle) else { return };
    let env = Env(env);
    let pins = pins(
        count,
        split(&env.bytes(ids), &env.ints(id_ends)),
        env.doubles(lon),
        env.doubles(lat),
        split(&env.bytes(images), &env.ints(image_ends)),
        split(&env.bytes(pictures), &env.ints(picture_ends)),
        env.floats(importance),
    );
    match pins {
        Some(pins) => view.map.set_pins(pins),
        None => view.report("pins: the columns do not match"),
    }
}

// An empty `image` means no bubble; `digits` holds ten names, for 0 to 9.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setBubble(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    image: jbyteArray,
    digits: jbyteArray,
    digit_ends: jintArray,
) {
    let Some(view) = view(handle) else { return };
    let env = Env(env);
    let image = env.text(image);
    if image.is_empty() {
        return view.map.set_bubble(None);
    }
    let digits = split(&env.bytes(digits), &env.ints(digit_ends))
        .and_then(|d| <[String; 10]>::try_from(d).ok());
    match digits {
        Some(digits) => view.map.set_bubble(Some(Bubble { image, digits })),
        None => view.report("bubble: it needs ten digit names"),
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setPicture(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    name: jbyteArray,
    width: jint,
    height: jint,
    pixels: jbyteArray,
) {
    let Some(view) = view(handle) else { return };
    let env = Env(env);
    let [width, height] = [width, height].map(|v| u32::try_from(v).unwrap_or(0));
    view.map
        .set_picture(&env.text(name), width, height, &env.bytes(pixels));
}

// Positions in device pixels of the surface, time in seconds on the monotonic clock.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_press(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    pointer: jint,
    x: jdouble,
    y: jdouble,
    now: jdouble,
) {
    if let Some(view) = view(handle) {
        view.map.press(pointer as u32, [x, y], false, now);
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_drag(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    pointer: jint,
    x: jdouble,
    y: jdouble,
    now: jdouble,
) {
    if let Some(view) = view(handle) {
        view.map.drag(pointer as u32, [x, y], now);
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_release(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    pointer: jint,
    x: jdouble,
    y: jdouble,
    now: jdouble,
) {
    if let Some(view) = view(handle) {
        view.map.release(pointer as u32, [x, y], now);
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_cancel(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    pointer: jint,
) {
    if let Some(view) = view(handle) {
        view.map.cancel(pointer as u32);
    }
}

// Null when there is no event; else the kind (1 pin tap, 2 map tap, 3 camera, 4 report, 5 picture wanted) and the UTF-8 text, with lon, lat, zoom and bearing written to `numbers`.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_nextEvent(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    numbers: jdoubleArray,
) -> jbyteArray {
    let Some(view) = view(handle) else {
        return null_mut();
    };
    if view.events.is_empty() {
        let events = view.map.events();
        view.events.extend(events);
    }
    let Some(event) = view.events.pop_front() else {
        return null_mut();
    };
    let (kind, text, values) = match event {
        Event::PinTap(id) => (1, id, [0.0; 4]),
        Event::MapTap { lon, lat } => (2, String::new(), [lon, lat, 0.0, 0.0]),
        Event::Camera(c) => (3, String::new(), [c.lon, c.lat, c.zoom, c.bearing]),
        Event::Report(text) => (4, text, [0.0; 4]),
        Event::PictureWanted(name) => (5, name, [0.0; 4]),
    };
    let env = Env(env);
    env.put_doubles(numbers, &values);
    let mut bytes = Vec::with_capacity(1 + text.len());
    bytes.push(kind);
    bytes.extend_from_slice(text.as_bytes());
    env.new_bytes(&bytes)
}

// "vulkan" or "gles".
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_backend(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
) -> jbyteArray {
    let name = view(handle).map_or("", |view| view.map.backend());
    Env(env).new_bytes(name.as_bytes())
}

fn range(offset: jlong, len: jlong) -> Range {
    Range {
        offset: u64::try_from(offset).unwrap_or(0),
        len: u64::try_from(len).unwrap_or(0),
    }
}

fn images(
    count: jint,
    names: Vec<String>,
    sizes: &[u32],
    anchors: &[f32],
    pixels: &[u8],
) -> Option<Vec<(String, Image)>> {
    let n = names.len();
    if usize::try_from(count).ok() != Some(n) || sizes.len() != n * 2 || anchors.len() != n * 2 {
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

fn pins(
    count: jint,
    ids: Option<Vec<String>>,
    lon: Vec<f64>,
    lat: Vec<f64>,
    images: Option<Vec<String>>,
    pictures: Option<Vec<String>>,
    importance: Vec<f32>,
) -> Option<Vec<Pin>> {
    let (ids, images, pictures) = (ids?, images?, pictures?);
    let n = usize::try_from(count).ok()?;
    let lens = [
        ids.len(),
        lon.len(),
        lat.len(),
        images.len(),
        pictures.len(),
        importance.len(),
    ];
    if lens.iter().any(|&len| len != n) {
        return None;
    }
    let pins = ids
        .into_iter()
        .zip(images)
        .zip(pictures)
        .zip(lon.into_iter().zip(lat))
        .zip(importance)
        .map(|((((id, image), picture), (lon, lat)), importance)| Pin {
            id,
            lon,
            lat,
            image,
            picture: Some(picture).filter(|p| !p.is_empty()),
            importance,
        })
        .collect();
    Some(pins)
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
