#![cfg(target_os = "android")]
#![allow(unsafe_code, non_snake_case)]

use std::collections::VecDeque;
use std::ffi::c_void;
use std::ptr::{NonNull, null_mut};

use jni_sys::{
    JNI_EDETACHED, JNI_OK, JNI_VERSION_1_6, JNIEnv, JNINativeInterface_, JavaVM, jarray, jboolean,
    jbyteArray, jclass, jdouble, jdoubleArray, jfloat, jfloatArray, jint, jintArray, jlong,
    jlongArray, jobject, jsize,
};
use mosaic_sdk::{
    Accessed, Bounds, Camera, DeviceAsk, DeviceFont, Event, Fetch, FontData, Limits, MapView,
    ReportKind, Sight,
};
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

impl Drop for View {
    fn drop(&mut self) {
        self.map.set_surface(None);
        self.window = None;
    }
}

const _: () = {
    const fn send<T: Send>() {}
    send::<View>();
};

struct Window(NonNull<ndk_sys::ANativeWindow>);

// SAFETY: an ANativeWindow is reference counted and safe to use and release from any thread.
unsafe impl Send for Window {}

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

struct Held {
    vm: *mut JavaVM,
    buffer: jobject,
    bytes: *const u8,
    len: usize,
}

// SAFETY: nothing writes the bytes while held; a global reference and the JavaVM are valid on any thread.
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

    fn optional_text(self, array: jbyteArray) -> Option<String> {
        (!array.is_null()).then(|| self.text(array))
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
    // SAFETY: a nonzero handle is a View from create that destroy has not freed, created on any thread, then used from one thread.
    unsafe { (handle as *mut View).as_mut() }
}

// 0 and the reason in `reason` when the device has no GPU for the surface.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_create(
    env: *mut JNIEnv,
    _class: jclass,
    surface: jobject,
    width: jint,
    height: jint,
    scale: jfloat,
    reason: jbyteArray,
) -> jlong {
    let env = Env(env);
    let size = [width, height].map(|v| u32::try_from(v).unwrap_or(0).max(1));
    match create(env, surface, size, scale) {
        Ok(view) => Box::into_raw(Box::new(view)) as jlong,
        Err(why) => {
            env.put_bytes(reason, why.as_bytes());
            0
        }
    }
}

fn create(env: Env, surface: jobject, size: [u32; 2], scale: f32) -> Result<View, String> {
    let window = Window::new(env, surface).ok_or("the surface has no window")?;
    let mut why = Vec::new();
    for &(name, backends) in BACKENDS {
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
        Err(e) => view.map.report(ReportKind::Gpu, format!("surface: {e}")),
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

// Seconds on the clock of `frame`; NaN when nothing is due.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_wakeAt(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
) -> jdouble {
    view(handle)
        .and_then(|view| view.map.wake_at())
        .unwrap_or(f64::NAN)
}

// Little-endian: id, offset, length (i64), ranged, fresh (u8), then the URL and If-Range (empty: none), each an i32 length and UTF-8.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_fetches(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
) -> jbyteArray {
    let fetches = view(handle)
        .map(|view| view.map.fetches())
        .unwrap_or_default();
    let mut out = Vec::new();
    for Fetch {
        id,
        url,
        range,
        fresh,
        if_range,
    } in fetches
    {
        let (offset, len) = range.map_or((0, 0), |r| (r.offset, r.len));
        for value in [id, offset, len] {
            out.extend_from_slice(&i64::try_from(value).unwrap_or(i64::MAX).to_le_bytes());
        }
        out.extend([u8::from(range.is_some()), u8::from(fresh)]);
        for text in [url, if_range.unwrap_or_default()] {
            out.extend_from_slice(&i32::try_from(text.len()).unwrap_or(0).to_le_bytes());
            out.extend_from_slice(text.as_bytes());
        }
    }
    Env(env).new_bytes(&out)
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_cancels(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
) -> jlongArray {
    let ids: Vec<i64> = view(handle)
        .map(|view| view.map.cancels())
        .unwrap_or_default()
        .into_iter()
        .map(|id| i64::try_from(id).unwrap_or(i64::MAX))
        .collect();
    Env(env).new_longs(&ids)
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_deliver(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    id: jlong,
    bytes: jbyteArray,
    tag: jbyteArray,
) {
    if let (Some(view), Ok(id)) = (view(handle), u64::try_from(id)) {
        let env = Env(env);
        view.map
            .deliver(id, &env.bytes(bytes), env.optional_text(tag).as_deref());
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_fail(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    id: jlong,
    retry: jboolean,
    why: jbyteArray,
) {
    if let (Some(view), Ok(id)) = (view(handle), u64::try_from(id)) {
        view.map.fail(id, retry != 0, &Env(env).text(why));
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_missing(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    id: jlong,
    why: jbyteArray,
) {
    if let (Some(view), Ok(id)) = (view(handle), u64::try_from(id)) {
        view.map.missing(id, &Env(env).text(why));
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_whole(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    id: jlong,
) {
    if let (Some(view), Ok(id)) = (view(handle), u64::try_from(id)) {
        view.map.whole(id);
    }
}

// A null URL: none.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setTiles(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    url: jbyteArray,
) {
    if let Some(view) = view(handle) {
        view.map.set_tiles(Env(env).optional_text(url).as_deref());
    }
}

// A null URL: no look.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setLook(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    url: jbyteArray,
) {
    if let Some(view) = view(handle) {
        view.map.set_look(Env(env).optional_text(url).as_deref());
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

// 0xRRGGBBAA; its alpha is not read.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setGround(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    colour: jint,
) {
    if let Some(view) = view(handle) {
        view.map.set_ground(colour as u32);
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

// `curve`: five numbers as the feel writes a curve, or null for the feel's move curve.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
extern "system" fn Java_mosaic_Native_flyTo(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    lon: jdouble,
    lat: jdouble,
    zoom: jdouble,
    bearing: jdouble,
    tilt: jdouble,
    timed: jboolean,
    duration: jdouble,
    curve: jdoubleArray,
) {
    let Some(view) = view(handle) else { return };
    let camera = Camera {
        lon,
        lat,
        zoom,
        bearing,
        tilt,
    };
    let curve = match curve.is_null() {
        true => Vec::new(),
        false => Env(env).doubles(curve),
    };
    match mosaic_sdk::curve_from_numbers(&curve) {
        Ok(curve) => view
            .map
            .fly_to(camera, (timed != 0).then_some(duration), curve),
        Err(why) => view.map.report(ReportKind::Camera, why),
    }
}

// The feel's numbers in its order.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setFeel(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    numbers: jdoubleArray,
) {
    let Some(view) = view(handle) else { return };
    match mosaic_sdk::Feel::from_numbers(&Env(env).doubles(numbers)) {
        Ok(feel) => view.map.set_feel(feel),
        Err(why) => view.map.report(ReportKind::Map, why),
    }
}

// `bounds`: west, south, east and north, or null for none.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setLimits(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    min_zoom: jdouble,
    max_zoom: jdouble,
    bounds: jdoubleArray,
) {
    let Some(view) = view(handle) else { return };
    let bounds = (!bounds.is_null()).then(|| Env(env).doubles(bounds));
    view.map.set_limits(Limits {
        min_zoom,
        max_zoom,
        bounds: bounds.as_deref().and_then(bounds_of),
        ..Limits::default()
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setInteractive(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    on: jboolean,
) {
    if let Some(view) = view(handle) {
        view.map.set_interactive(on != 0);
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setRotates(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    on: jboolean,
) {
    if let Some(view) = view(handle) {
        view.map.set_rotates(on != 0);
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setTilts(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    on: jboolean,
) {
    if let Some(view) = view(handle) {
        view.map.set_tilts(on != 0);
    }
}

// The view's own sight when `handle` is not 0, else `sight`: camera, zoom limits, bounds (NaN: none), size, scale, then the feel's numbers.
fn sight_of(env: Env, handle: jlong, sight: jdoubleArray) -> Option<Sight> {
    if let Some(view) = view(handle) {
        return Some(view.map.sight());
    }
    let numbers = env.doubles(sight);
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
    ] = <[f64; 14]>::try_from(numbers.get(..14)?).ok()?;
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
        bounds: (!w.is_nan()).then_some(Bounds {
            west: w,
            south: s,
            east: e,
            north: n,
        }),
        max_tilt: mosaic_sdk::max_tilt(&numbers[14..]),
    };
    let size = [width, height].map(|v| v as u32);
    Some(Sight::new(camera, limits, size, scale as f32))
}

// In points; longitude and latitude, or null off the globe.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_placeAt(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    sight: jdoubleArray,
    x: jdouble,
    y: jdouble,
) -> jdoubleArray {
    let env = Env(env);
    match sight_of(env, handle, sight).and_then(|sight| sight.place_at([x, y])) {
        Some((lon, lat)) => env.new_doubles(&[lon, lat]),
        None => null_mut(),
    }
}

// In points, or null out of sight.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_pointOf(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    sight: jdoubleArray,
    lon: jdouble,
    lat: jdouble,
) -> jdoubleArray {
    let env = Env(env);
    match sight_of(env, handle, sight).and_then(|sight| sight.point_of(lon, lat)) {
        Some(at) => env.new_doubles(&at),
        None => null_mut(),
    }
}

// `places` lon, lat pairs, or `bounds` (west, south, east, north) when not null; `padding` t, l, b, r in points; NaN `bearing`, `tilt`: current.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
extern "system" fn Java_mosaic_Native_cameraFor(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    sight: jdoubleArray,
    places: jdoubleArray,
    bounds: jdoubleArray,
    padding: jdoubleArray,
    bearing: jdouble,
    tilt: jdouble,
) -> jdoubleArray {
    let env = Env(env);
    let Some(sight) = sight_of(env, handle, sight) else {
        return null_mut();
    };
    let given = (!bounds.is_null()).then(|| env.doubles(bounds));
    let places = match given.as_deref().and_then(bounds_of) {
        Some(b) => b.outline(),
        None => {
            let values = env.doubles(places);
            values
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&[a, b]| (a, b))
                .collect()
        }
    };
    let Ok(padding) = <[f64; 4]>::try_from(env.doubles(padding)) else {
        return null_mut();
    };
    let given = |v: f64| (!v.is_nan()).then_some(v);
    match sight.camera_for(&places, padding, given(bearing), given(tilt)) {
        Some(c) => env.new_doubles(&[c.lon, c.lat, c.zoom, c.bearing, c.tilt]),
        None => null_mut(),
    }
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
    margins: jfloatArray,
    widths: jfloatArray,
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
        &env.floats(margins),
        &env.floats(widths),
        &env.bytes(pixels),
    );
    match images {
        Ok(images) => view.map.set_images(images),
        Err(why) => view.map.report(ReportKind::Pins, why),
    }
}

// Strings as UTF-8 with their end offsets; the columns as `mosaic_sdk::pins_from_columns` reads them.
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
    details: jbyteArray,
    detail_ends: jintArray,
    importance: jfloatArray,
    scales: jfloatArray,
    flags: jbyteArray,
    labels: jbyteArray,
    label_ends: jintArray,
    smaller: jbyteArray,
    smaller_ends: jintArray,
    smaller_counts: jintArray,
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
        &env.bytes(details),
        &env.ints(detail_ends),
        &env.floats(importance),
        &env.floats(scales),
        &env.bytes(flags),
        &env.bytes(labels),
        &env.ints(label_ends),
        &env.bytes(smaller),
        &env.ints(smaller_ends),
        &env.ints(smaller_counts),
    );
    match pins {
        Ok(pins) => view.map.set_pins(pins),
        Err(why) => view.map.report(ReportKind::Pins, why),
    }
}

// An empty `image` means no bubble; `digits` holds ten names, for 0 to 9; an empty `label` is none.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setBubble(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    image: jbyteArray,
    digits: jbyteArray,
    digit_ends: jintArray,
    label: jbyteArray,
) {
    let Some(view) = view(handle) else { return };
    let env = Env(env);
    match mosaic_sdk::bubble_from_columns(
        env.text(image),
        &env.bytes(digits),
        &env.ints(digit_ends),
        env.text(label),
    ) {
        Ok(bubble) => view.map.set_bubble(bubble),
        Err(why) => view.map.report(ReportKind::Pins, why),
    }
}

// Strings as UTF-8 with their end offsets; `numbers` as `mosaic_sdk::markers_from_columns` reads them.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
extern "system" fn Java_mosaic_Native_setMarkers(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    ids: jbyteArray,
    id_ends: jintArray,
    names: jbyteArray,
    name_ends: jintArray,
    labels: jbyteArray,
    label_ends: jintArray,
    numbers: jdoubleArray,
) {
    let Some(view) = view(handle) else { return };
    let env = Env(env);
    let id_ends = env.ints(id_ends);
    let markers = mosaic_sdk::markers_from_columns(
        id_ends.len(),
        &env.bytes(ids),
        &id_ends,
        &env.bytes(names),
        &env.ints(name_ends),
        &env.bytes(labels),
        &env.ints(label_ends),
        &env.doubles(numbers),
    );
    match markers {
        Ok(markers) => view.map.set_markers(markers),
        Err(why) => view.map.report(ReportKind::Markers, why),
    }
}

// `ids` as UTF-8 with their end offsets; `numbers` as `mosaic_sdk::glows_from_columns` reads them.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setGlows(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    ids: jbyteArray,
    id_ends: jintArray,
    numbers: jdoubleArray,
) {
    let Some(view) = view(handle) else { return };
    let env = Env(env);
    let id_ends = env.ints(id_ends);
    let glows = mosaic_sdk::glows_from_columns(
        id_ends.len(),
        &env.bytes(ids),
        &id_ends,
        &env.doubles(numbers),
    );
    match glows {
        Ok(glows) => view.map.set_glows(glows),
        Err(why) => view.map.report(ReportKind::Glows, why),
    }
}

// Zoom and scale pairs.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setGlowScale(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    numbers: jdoubleArray,
) {
    let Some(view) = view(handle) else { return };
    match mosaic_sdk::glow_scale_from_numbers(&Env(env).doubles(numbers)) {
        Ok(stops) => view.map.set_glow_scale(stops),
        Err(why) => view.map.report(ReportKind::Glows, why),
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setMarkerModels(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    names: jbyteArray,
    name_ends: jintArray,
    bytes: jbyteArray,
    byte_ends: jintArray,
) {
    let Some(view) = view(handle) else { return };
    let env = Env(env);
    let models = mosaic_sdk::models_from_columns(
        &env.bytes(names),
        &env.ints(name_ends),
        &env.bytes(bytes),
        &env.ints(byte_ends),
    );
    match models {
        Ok(models) => view.map.set_marker_models(models),
        Err(why) => view.map.report(ReportKind::Markers, why),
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
extern "system" fn Java_mosaic_Native_setPlacedShadowsFrom(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    set: jboolean,
    zoom: jdouble,
) {
    if let Some(view) = view(handle) {
        view.map.set_placed_shadows_from((set != 0).then_some(zoom));
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setRaisedTriangleLimit(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    limit: jint,
) {
    let Some(view) = view(handle) else { return };
    match u32::try_from(limit) {
        Ok(limit) => view.map.set_raised_triangle_limit(limit),
        Err(_) => view.map.report(
            ReportKind::Map,
            format!(
                "map: the raised triangle limit {limit} is negative, so the one before is kept"
            ),
        ),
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
        Err(why) => view
            .map
            .report(ReportKind::Languages, format!("languages: {why}")),
    }
}

// Each ask: id i64, weight u16, italic u8, then script, language (empty: none) and sample, each an i32 length and UTF-8.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_deviceFontAsks(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
) -> jbyteArray {
    let asks = view(handle)
        .map(|view| view.map.device_font_asks())
        .unwrap_or_default();
    let mut out = Vec::new();
    for DeviceAsk {
        id,
        script,
        language,
        sample,
        weight,
        italic,
    } in asks
    {
        out.extend_from_slice(&i64::try_from(id).unwrap_or(i64::MAX).to_le_bytes());
        out.extend_from_slice(&weight.to_le_bytes());
        out.push(u8::from(italic));
        for text in [script, language.unwrap_or_default(), sample] {
            out.extend_from_slice(&i32::try_from(text.len()).unwrap_or(0).to_le_bytes());
            out.extend_from_slice(text.as_bytes());
        }
    }
    Env(env).new_bytes(&out)
}

// `data` a direct ByteBuffer held until released; axis tags four ASCII bytes, first highest; null: none.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_setDeviceFont(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    id: jlong,
    data: jobject,
    index: jint,
    axis_tags: jintArray,
    axis_values: jfloatArray,
) {
    let Some(view) = view(handle) else { return };
    let Ok(id) = u64::try_from(id) else { return };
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

// Null when none; else kind (`Event::into_parts`), UTF-8 text, a 0 byte, UTF-8 detail; numbers to `numbers`.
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

// Null when unchanged; else each: kind u8 (0 pin, 1 bubble, 2 marker), count u32, box in points, a bubble's lon, lat, zoom f64, id, label.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_accessibles(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
) -> jbyteArray {
    let Some(list) = view(handle).and_then(|view| view.map.accessibles()) else {
        return null_mut();
    };
    let mut out = Vec::new();
    for a in list {
        let (kind, count, place) = match a.what {
            Accessed::Pin => (0u8, 1, [0.0; 3]),
            Accessed::Bubble {
                count,
                lon,
                lat,
                zoom,
            } => (1, count, [lon, lat, zoom]),
            Accessed::Marker => (2, 1, [0.0; 3]),
        };
        out.push(kind);
        out.extend_from_slice(&count.to_le_bytes());
        for v in a.rect.into_iter().chain(place) {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for text in [a.id, a.label] {
            out.extend_from_slice(&i32::try_from(text.len()).unwrap_or(0).to_le_bytes());
            out.extend_from_slice(text.as_bytes());
        }
    }
    Env(env).new_bytes(&out)
}

// Null when unchanged; else each credit's text and link, each an i32 length and UTF-8.
#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_credits(
    env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
) -> jbyteArray {
    let Some(credits) = view(handle).and_then(|view| view.map.credits()) else {
        return null_mut();
    };
    let mut out = Vec::new();
    for text in credits.iter().flat_map(|c| [&c.text, &c.link]) {
        out.extend_from_slice(&i32::try_from(text.len()).unwrap_or(0).to_le_bytes());
        out.extend_from_slice(text.as_bytes());
    }
    Env(env).new_bytes(&out)
}

#[unsafe(no_mangle)]
extern "system" fn Java_mosaic_Native_openBubble(
    _env: *mut JNIEnv,
    _class: jclass,
    handle: jlong,
    lon: jdouble,
    lat: jdouble,
    zoom: jdouble,
) {
    if let Some(view) = view(handle) {
        view.map.open_bubble(lon, lat, zoom);
    }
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
