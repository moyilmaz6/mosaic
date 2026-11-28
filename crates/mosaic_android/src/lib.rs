#![cfg(target_os = "android")]
#![allow(unsafe_code, non_snake_case)]

use std::collections::VecDeque;
use std::ffi::c_void;
use std::ptr::{NonNull, null_mut};

use jni_sys::{
    JNI_EDETACHED, JNI_OK, JNI_VERSION_1_6, JNIEnv, JNINativeInterface_, JavaVM, jarray, jboolean,
    jbyteArray, jclass, jdouble, jdoubleArray, jfloat, jfloatArray, jint, jintArray, jlong,
    jlongArray, jobject, jsize, jstring,
};
use mosaic_sdk::{Camera, DeviceFont, Event, FontData, Image, MapView, Range};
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
    fn report(&mut self, text: String) {
        self.events.push_back(Event::Report(text));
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
        // SAFETY: env and surface are live for this call.
        let window = unsafe { ndk_sys::ANativeWindow_fromSurface(env.0, surface) };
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

// The bytes of a direct ByteBuffer, kept alive by a global reference until the core drops them.
struct Held {
    vm: *mut JavaVM,
    buffer: jobject,
    bytes: *const u8,
    len: usize,
}

// SAFETY: nothing writes the bytes while they are held, and a global reference and the JavaVM are valid on every thread.
unsafe impl Send for Held {}
unsafe impl Sync for Held {}

impl AsRef<[u8]> for Held {
    fn as_ref(&self) -> &[u8] {
        // SAFETY: the global reference keeps the buffer, and so its len bytes, alive until this is dropped.
        unsafe { std::slice::from_raw_parts(self.bytes, self.len) }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let buffer = self.buffer;
        attached(self.vm, |env| {
            if let Some(delete) = env.api().DeleteGlobalRef {
                // SAFETY: buffer is the global reference made in Env::held, deleted once.
                unsafe { delete(env.0, buffer) };
            }
        });
    }
}

fn attached(vm: *mut JavaVM, f: impl FnOnce(Env)) {
    // SAFETY: vm came from GetJavaVM, and the JavaVM lives as long as the process.
    let api = unsafe { &**vm };
    let mut env: *mut c_void = null_mut();
    let Some(get) = api.GetEnv else { return };
    // SAFETY: env is written only on success.
    match unsafe { get(vm, &mut env, JNI_VERSION_1_6) } {
        JNI_OK => f(Env(env.cast())),
        JNI_EDETACHED => {
            let (Some(attach), Some(detach)) = (api.AttachCurrentThread, api.DetachCurrentThread)
            else {
                return;
            };
            // SAFETY: the thread is attached for the call only and detached after it.
            unsafe {
                if attach(vm, &mut env, null_mut()) == JNI_OK {
                    f(Env(env.cast()));
                    detach(vm);
                }
            }
        }
        _ => {}
    }
}

#[derive(Clone, Copy)]
struct Env(*mut JNIEnv);

type Region<J> = Option<unsafe extern "system" fn(*mut JNIEnv, jarray, jsize, jsize, *mut J)>;

impl Env {
    fn api(self) -> &'static JNINativeInterface_ {
        // SAFETY: env is this call's JNIEnv, whose function table the JVM keeps for its whole life.
        unsafe { &**self.0 }
    }

    fn len(self, array: jarray) -> usize {
        let Some(get) = self.api().GetArrayLength.filter(|_| !array.is_null()) else {
            return 0;
        };
        // SAFETY: array is a live array reference this call handed over.
        usize::try_from(unsafe { get(self.0, array) }).unwrap_or(0)
    }

    fn region<T: Copy + Default, J>(self, array: jarray, get: Region<J>) -> Vec<T> {
        const { assert!(size_of::<T>() == size_of::<J>()) };
        let len = self.len(array);
        let mut out = vec![T::default(); len];
        if let (Some(get), Ok(count)) = (get, jsize::try_from(len))
            && count > 0
        {
            // SAFETY: out holds exactly the array's length of elements of the same size as J.
            unsafe { get(self.0, array, 0, count, out.as_mut_ptr().cast()) };
        }
        out
    }

    fn bytes(self, array: jbyteArray) -> Vec<u8> {
        self.region(array, self.api().GetByteArrayRegion)
    }

    fn ints(self, array: jintArray) -> Vec<u32> {
        self.region(array, self.api().GetIntArrayRegion)
    }

    fn floats(self, array: jfloatArray) -> Vec<f32> {
        self.region(array, self.api().GetFloatArrayRegion)
    }

    fn doubles(self, array: jdoubleArray) -> Vec<f64> {
        self.region(array, self.api().GetDoubleArrayRegion)
    }

    fn text(self, array: jbyteArray) -> String {
        String::from_utf8_lossy(&self.bytes(array)).into_owned()
    }

    fn string(self, string: jstring) -> String {
        let api = self.api();
        let (Some(chars), Some(utf), Some(get)) = (
            api.GetStringLength,
            api.GetStringUTFLength,
            api.GetStringUTFRegion,
        ) else {
            return String::new();
        };
        if string.is_null() {
            return String::new();
        }
        // SAFETY: string is a live String reference this call handed over.
        let (chars, len) = unsafe { (chars(self.0, string), utf(self.0, string)) };
        let mut out = vec![0u8; usize::try_from(len).unwrap_or(0) + 1];
        // SAFETY: out has room for the string's modified UTF-8 and a closing zero.
        unsafe { get(self.0, string, 0, chars, out.as_mut_ptr().cast()) };
        out.truncate(out.len() - 1);
        String::from_utf8_lossy(&out).into_owned()
    }

    fn held(self, buffer: jobject) -> Option<Held> {
        let api = self.api();
        let (Some(address), Some(capacity), Some(global), Some(get_vm)) = (
            api.GetDirectBufferAddress,
            api.GetDirectBufferCapacity,
            api.NewGlobalRef,
            api.GetJavaVM,
        ) else {
            return None;
        };
        if buffer.is_null() {
            return None;
        }
        // SAFETY: buffer is a live ByteBuffer reference this call handed over.
        let (bytes, len) = unsafe { (address(self.0, buffer), capacity(self.0, buffer)) };
        let len = usize::try_from(len).ok()?;
        let mut vm: *mut JavaVM = null_mut();
        // SAFETY: vm is written only on success.
        if bytes.is_null() || unsafe { get_vm(self.0, &mut vm) } != JNI_OK || vm.is_null() {
            return None;
        }
        // SAFETY: buffer is live for this call; the global reference outlives it.
        let buffer = unsafe { global(self.0, buffer) };
        (!buffer.is_null()).then(|| Held {
            vm,
            buffer,
            bytes: bytes.cast_const().cast(),
            len,
        })
    }

    fn put_bytes(self, array: jbyteArray, bytes: &[u8]) {
        let len = bytes.len().min(self.len(array));
        if let (Some(set), Ok(count)) = (self.api().SetByteArrayRegion, jsize::try_from(len))
            && count > 0
        {
            // SAFETY: count fits both the array and bytes.
            unsafe { set(self.0, array, 0, count, bytes.as_ptr().cast()) };
        }
    }

    fn put_doubles(self, array: jdoubleArray, values: &[f64]) {
        let len = values.len().min(self.len(array));
        if let (Some(set), Ok(count)) = (self.api().SetDoubleArrayRegion, jsize::try_from(len))
            && count > 0
        {
            // SAFETY: count fits both the array and values.
            unsafe { set(self.0, array, 0, count, values.as_ptr()) };
        }
    }

    fn new_bytes(self, bytes: &[u8]) -> jbyteArray {
        let (Some(new), Ok(count)) = (self.api().NewByteArray, jsize::try_from(bytes.len())) else {
            return null_mut();
        };
        // SAFETY: a null array means the JVM is out of memory and has thrown.
        let array = unsafe { new(self.0, count) };
        self.put_bytes(array, bytes);
        array
    }

    fn new_longs(self, values: &[i64]) -> jlongArray {
        let api = self.api();
        let (Some(new), Some(set), Ok(count)) = (
            api.NewLongArray,
            api.SetLongArrayRegion,
            jsize::try_from(values.len()),
        ) else {
            return null_mut();
        };
        // SAFETY: the region is written only into a live array of count elements.
        unsafe {
            let array = new(self.0, count);
            if !array.is_null() && count > 0 {
                set(self.0, array, 0, count, values.as_ptr());
            }
            array
        }
    }

    fn new_doubles(self, values: &[f64]) -> jdoubleArray {
        let (Some(new), Ok(count)) = (self.api().NewDoubleArray, jsize::try_from(values.len()))
        else {
            return null_mut();
        };
        // SAFETY: a null array means the JVM is out of memory and has thrown.
        let array = unsafe { new(self.0, count) };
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
    u8::from(view(handle).is_some_and(|view| view.map.frame(now)))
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

// Longitude, latitude, zoom, bearing and tilt.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_camera(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
) -> jdoubleArray {
    let c = view(handle).map(|view| view.map.camera());
    let values = c.map_or([0.0; 5], |c| [c.lon, c.lat, c.zoom, c.bearing, c.tilt]);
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
    tilt: jdouble,
) {
    if let Some(view) = view(handle) {
        view.map.set_camera(Camera {
            lon,
            lat,
            zoom,
            bearing,
            tilt,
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
    tilt: jdouble,
) {
    if let Some(view) = view(handle) {
        view.map.fly_to(Camera {
            lon,
            lat,
            zoom,
            bearing,
            tilt,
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
    let images = mosaic_sdk::images_from_columns(
        usize::try_from(count).unwrap_or(usize::MAX),
        &env.bytes(names),
        &env.ints(name_ends),
        &env.ints(sizes),
        &env.floats(anchors),
        &env.bytes(pixels),
    );
    match images {
        Ok(images) => view.map.set_images(images),
        Err(why) => view.report(why),
    }
}

// An empty entry in `pictures` or `titles` means the pin has none.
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
    titles: jbyteArray,
    title_ends: jintArray,
    importance: jfloatArray,
) {
    let Some(view) = view(handle) else { return };
    let env = Env(env);
    let pins = mosaic_sdk::pins_from_columns(
        usize::try_from(count).unwrap_or(usize::MAX),
        &env.bytes(ids),
        &env.ints(id_ends),
        &env.doubles(lon),
        &env.doubles(lat),
        &env.bytes(images),
        &env.ints(image_ends),
        &env.bytes(pictures),
        &env.ints(picture_ends),
        &env.bytes(titles),
        &env.ints(title_ends),
        &env.floats(importance),
    );
    match pins {
        Ok(pins) => view.map.set_pins(pins),
        Err(why) => view.report(why),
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
    match mosaic_sdk::bubble_from_columns(
        env.text(image),
        &env.bytes(digits),
        &env.ints(digit_ends),
    ) {
        Ok(bubble) => view.map.set_bubble(bubble),
        Err(why) => view.report(why),
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setPinsFromZoom(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    zoom: jdouble,
) {
    if let Some(view) = view(handle) {
        view.map.set_pins_from_zoom(zoom);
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

// Tags as UTF-8 with their end offsets, most preferred first.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setLanguages(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    tags: jbyteArray,
    tag_ends: jintArray,
) {
    let Some(view) = view(handle) else { return };
    let env = Env(env);
    match mosaic_sdk::split(&env.bytes(tags), &env.ints(tag_ends)) {
        Ok(tags) => view.map.set_languages(&tags),
        Err(why) => view.report(format!("languages: {why}")),
    }
}

// `data` is a direct ByteBuffer, held until the core drops it; null or not direct: it could not be read.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setFont(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    name: jbyteArray,
    data: jobject,
) {
    let Some(view) = view(handle) else { return };
    let env = Env(env);
    let data = env.held(data).map(FontData::new);
    view.map.set_font(&env.text(name), data);
}

// Null data: the model file could not be read.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setModel(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    name: jbyteArray,
    data: jbyteArray,
) {
    let Some(view) = view(handle) else { return };
    let env = Env(env);
    let bytes = (!data.is_null()).then(|| env.bytes(data));
    view.map.set_model(&env.text(name), bytes.as_deref());
}

// Null pixels: the icon is missing.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setIcon(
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
    let image = (!pixels.is_null()).then(|| Image {
        width: u32::try_from(width).unwrap_or(0),
        height: u32::try_from(height).unwrap_or(0),
        pixels: env.bytes(pixels),
        anchor: [0.5, 0.5],
    });
    view.map.set_icon(&env.text(name), image);
}

// `data` as for setFont, with the face's index in a collection and its axis values, each tag four ASCII bytes, the first highest; null: none.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setDeviceFont(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    id: jint,
    data: jobject,
    index: jint,
    axis_tags: jintArray,
    axis_values: jfloatArray,
) {
    let Some(view) = view(handle) else { return };
    let Ok(id) = u32::try_from(id) else { return };
    let env = Env(env);
    let font = env.held(data).map(|held| DeviceFont {
        data: FontData::new(held),
        index: u32::try_from(index).unwrap_or(0),
        name: String::new(),
        axes: env
            .ints(axis_tags)
            .into_iter()
            .map(u32::to_be_bytes)
            .zip(env.floats(axis_values))
            .collect(),
    });
    view.map.set_device_font(id, font);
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

// Null when there is no event; else the kind (as `Event::into_parts` numbers it), the UTF-8 text, a 0 byte and the UTF-8 detail, with the five numbers written to `numbers`.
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
    let (kind, text, detail, values) = event.into_parts();
    let env = Env(env);
    env.put_doubles(numbers, &values);
    let mut bytes = Vec::with_capacity(2 + text.len() + detail.len());
    bytes.push(u8::try_from(kind).unwrap_or(0));
    bytes.extend_from_slice(text.as_bytes());
    bytes.push(0);
    bytes.extend_from_slice(detail.as_bytes());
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
