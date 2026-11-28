# Build step 3

The working plan for step 3 of `plans/mosaic.md`: pins and the three SDKs. MOY sees the venues on the map, on an
iPhone and an Android phone.

This file decides nothing. Decisions live in `plans/mosaic.md`, `plans/tessera.md`, `plans/look.md`, `plans/sdk.md`
and `AGENTS.md`; where this file differs, they win. It says how step 3 is built, who builds which piece and how it is
checked. Anything it does not cover goes back to the main session, never assumed. `plans/step1.md`, `plans/step2.md`
and their follow-up files hold what steps 1 and 2 built and learned; this step keeps all of it. Kiln gains nothing:
there is no ingest and no bake, and no piece connects to the server.

## Waiting on MOY

Nothing below is answered yet. Items 1 to 9 are answered before any piece starts. Item 10 is signed off at the end,
with the demo on both phones, as the field widths and the style entries were in steps 1 and 2.

1. **What a pixel is on a phone.** Recommended: a pixel in the style, and the 512 of a tile, is a point (a CSS pixel
   on the web, a point on iOS, a dp on Android). Each surface tells the core its scale in device pixels per point.
   Everything is still drawn in device pixels, so it stays sharp. Today a style pixel is a device pixel. So a 1-pixel
   line on a 3x iPhone is a third as wide as on a 1x screen, and one zoom shows nine times the area. `plans/look.md`
   says only "pixels".

   | Trade-off | Recommended: a style pixel is a point | As built: a style pixel is a device pixel |
   | --- | --- | --- |
   | Efficiency | A 3x phone loads the tiles a 1x screen loads for the same view | A 3x phone shows nine times the area at a zoom, so up to nine times the tiles |
   | Performance | The same tiles and draws on every screen | More tiles and draws on dense screens |
   | Accuracy | Widths, pins and zooms look the same on every screen | A line or pin is a third as large on a 3x phone as on a 1x screen |
   | Elegance | One number per surface, `scale`, given by each binding; `mosaic shot --scale` | Nothing new |

2. **How pins group into count bubbles.** Recommended:
   - Pins crowd when their images would overlap. The grouping distance is the larger side of the largest pin image.
   - Grouping is computed once for every whole zoom from 0 to 20, on the sphere. Each zoom groups the groups of the
     zoom above it, so a bubble only ever splits into its own parts. Above zoom 20, every pin draws on its own.
   - Importance orders it. The most important pin not yet grouped seeds a group. That group takes every ungrouped pin
     or group within the distance of it. The bubble sits on the seed's place and ranks by its importance. The same
     pins give the same bubbles, in whatever order the app lists them.
   - The map shows the whole zoom nearest the camera's. It changes only once the camera is 0.6 past it, so a pinch
     held near a half does not flicker.
   - When the shown zoom changes, the parts of a splitting bubble move out from its place over 0.25 s. Merging parts
     move into their bubble's place over the same time.
   - Tapping a bubble flies the camera to the bubble's place at the zoom where it splits. The app hears only that the
     camera moved, since `plans/sdk.md` names no bubble event.

   | Trade-off | Recommended: a short move when the shown zoom changes | Alternative: positions follow the zoom, with no clock |
   | --- | --- | --- |
   | Efficiency | Groups kept for 21 zooms: a few MB for 50,000 pins | The same |
   | Performance | One grouping pass per pins or images change, timed in "Verification"; frames do no grouping | The same |
   | Accuracy | Every venue is in exactly one pin or bubble at every zoom; a bubble sits on a real venue | The same, but a pinch that stops mid-split leaves bubbles half split |
   | Elegance | The core gains a clock (`render` takes the time), which the camera's animated move needs anyway | No clock in the core for pins |

3. **How a bubble shows its count.** `plans/sdk.md` asks for the count, but text arrives with labels at step 4.
   Recommended: the exact count, drawn from ten digit images the app hands over with the bubble image. The bubble
   image fits one digit. Each further digit widens it by that digit's width, by repeating its middle column of pixels.

   | Trade-off | Recommended: digit images from the app | Each SDK writes the number with the platform's font | No number until step 4 |
   | --- | --- | --- | --- |
   | Efficiency | Ten small images in the atlas | One image per distinct count, made on the platform | Nothing |
   | Performance | Digits are drawn like pins | Each new count draws text, then uploads an image | Nothing |
   | Accuracy | The app's own art, the same on every platform | Fonts differ by platform | Breaks `plans/sdk.md`: "A bubble shows how many venues it stands for" |
   | Elegance | One way of drawing an image; the bubble names ten more images | Text drawing written three times, outside the core | Nothing new |

4. **Pin images.** Recommended:
   - The app hands over named images, whole, the way it hands over pins. Pins and the bubble name their images.
   - Each SDK turns the platform's own image (`UIImage`, `Bitmap`, `ImageBitmap`) into pixels with the platform's own
     decoder. The core reads no image format.
   - An image is drawn pixel for pixel at a whole-pixel position, so the app supplies it for the screen's scale.
   - Pin images are a small set (kinds of venue, a selected state). They all fit in one texture of up to 2048 pixels
     a side, the size every WebGL2 device has. A set that does not fit is refused, naming the image. A picture per
     venue, thousands of logos, would need another design.
   - Pins are drawn as given, by day and by night. An app that wants night pins hands over night images.

5. **The bindings, written by hand.** Recommended: Swift calls a C interface and Kotlin calls JNI functions. Both are
   written by hand over one shared Rust layer, with a hand-written C header and no binding generator. The Android
   binding uses `jni-sys` and `ndk-sys` directly: the C declarations of JNI and of the NDK. Both are already compiled
   into the Android build through wgpu's GL backend, so no new code enters. The workspace denies `unsafe` code. The
   two phone binding crates allow it, in their C and JNI functions only.

   | Trade-off | Recommended: C interface and JNI by hand | UniFFI generates the Swift and Kotlin glue |
   | --- | --- | --- |
   | Efficiency | Arrays cross as they are: columns of numbers and UTF-8 | Arguments are serialised into buffers per call. JNA, a Java library with its own native part, ships in every Android app |
   | Performance | Plain C and JNI calls, including the per-frame and per-touch ones | JNA calls cost several times a JNI call |
   | Accuracy | Memory safety at about 30 functions per platform rests on review and the simulator and emulator runs | The generated glue is tested upstream. The Android surface still needs a hand-written JNI call, because JNA has no JNIEnv for `ANativeWindow_fromSurface` |
   | Elegance | Two thin crates and one header, each mirroring the shared layer call by call | One Rust definition makes Swift and Kotlin, but no TypeScript. A generator step and its crates (`uniffi` and `uniffi_bindgen` with template and object-file parsers) enter the repository |

6. **Android's GPU path.** Recommended: Vulkan first, falling back to OpenGL ES 3 through wgpu's GL backend, the one
   WebGL2 uses. That is the web's shape: aim for the best, fall back to GL. Vulkan brings four crates into the
   Android build that are not in `Cargo.lock` today: `ash` (Vulkan's declarations), `gpu-allocator`, `presser` and
   `ordered-float`. GL brings none.

   | Trade-off | Recommended: Vulkan, falling back to GL | GL only |
   | --- | --- | --- |
   | Efficiency | The Android library grows by the Vulkan backend and naga's SPIR-V writer | The smallest library |
   | Performance | Vulkan's lower driver cost on the phones where it works | GL through wgpu's emulation on every phone |
   | Accuracy | Two paths to keep equal, as WebGPU and WebGL2 are; Android's Vulkan drivers vary by vendor | One path, the one WebGL2 already proves |
   | Elegance | The same shape as the web | One path |

7. **Tools and installs.** Recommended:
   - Android: the SDK and the demo are built by two shell scripts with the Android SDK's own tools, all already on
     the Mac: kotlinc, d8, aapt2, zipalign, apksigner and the NDK's linker. No Gradle, Android Gradle Plugin or Maven.
   - iOS: an Xcode project for the demo app, so MOY can sign it for their own iPhone with their own team in Xcode.
     The XCFramework is built with `xcodebuild`, which is part of Xcode.
   - TypeScript: compiled by `tsc` 7.0.2, already on the Mac. The package has no npm dependencies.
   - Installs on the Mac: Rust's `aarch64-apple-ios`, `aarch64-apple-ios-sim` and `aarch64-linux-android` targets
     for 1.100.0, downloaded by rustup and listed in `rust-toolchain.toml`. One iPhone 17 simulator and one arm64
     Android 36 emulator, made from what is already installed, with nothing downloaded. Nothing else.
   - `ANDROID_NDK_HOME` names NDK 27.0.12077973, which is not installed. The scripts name the installed
     28.2.13676358; MOY's shell profile can follow.

   | Trade-off | Recommended: scripts over the SDK's own tools | Gradle with the Android Gradle Plugin |
   | --- | --- | --- |
   | Efficiency | No Gradle daemon, no Maven cache | Gradle and the plugin's tree of Maven artifacts (cached on this Mac today) |
   | Performance | A build is the Rust build plus seconds | Gradle starts and configures on every build |
   | Accuracy | The same APK; we own the packaging steps (manifest, dex, align, sign) | The standard path, with less of the packaging to get wrong |
   | Elegance | Two scripts of a few dozen lines, not how Android teams usually build. The company's apps still take the AAR into their own Gradle builds | Build files every Android developer knows, and Maven downloads: the supply chain `AGENTS.md` starts from |

8. **Which phones.** Recommended: 64-bit ARM only, so `arm64` iPhones and `arm64-v8a` Android phones, with no 32-bit
   or x86 phone builds. iOS 17 and Android 10 or newer, unless the company's apps already support older versions.
9. **Phone gestures.** Today's gestures stay: one finger pans; two fingers pan, pinch and turn; the mouse turns with
   a modifier or the right button. Recommended: add a fling, which keeps the map moving after a quick drag, and a
   double tap, which zooms in by one about the tapped point. Both go in the shared layer, so every platform feels the
   same. Apple Maps has both.
10. **The SDK's exact calls.** These are under "Proposed calls" below. They are signed off at the end with the demo,
    then written into `plans/sdk.md`. Three points need a close read:
    - `plans/sdk.md` fixes every call at step 3. Language order (labels, step 4) and "limits" (named in
      `plans/mosaic.md` and defined nowhere) have no behaviour to build or check yet. Recommended: name each when its
      behaviour is built, and amend that sentence.
    - Two additions to what comes out. `onReport` says what went wrong: a refused style, a bad tile, refused pins.
      `backend` says what the device gave. The viewer has both today.
    - The look folder holds `style.toml` at its root. That is the folder's first fixed entry (`plans/look.md`,
      "Exact entries").

## What exists at the end

- The core draws the app's pins and count bubbles over the map on the globe. It groups them per zoom, splits and
  merges them with a short move, hides those beyond the horizon, and says which pin or bubble is under a point.
- One shared Rust layer, `mosaic_sdk`, holds what every platform needs: the surface, the frame, gestures, the
  animated camera move, and the events.
- Three SDKs with the same calls:
  - `sdk/swift`: a Swift package over an XCFramework, drawing with Metal.
  - `sdk/kotlin`: an AAR, drawing with Vulkan and falling back to GL.
  - `sdk/typescript`: an ES module with its types, drawing with WebGPU and falling back to WebGL2.
- Two demo apps, internal tooling and never the product: `tools/demo/ios` and `tools/demo/android`. The viewer page
  becomes the web demo, built on the TypeScript SDK and showing the venues.
- `mosaic shot` draws pins (`--venues`, `--scale`).
- Made-up venues and their images come from `tools/venues/make.swift`.

## Facts the design rests on

Checked on 28 November 2026, on this Mac.

- Apple:
  - Xcode 27.2 (27B52), with the iOS 27.2 and iOS Simulator 27.2 SDKs, and Swift 6.4.2.
  - One simulator runtime, iOS 27.0, and no simulator device. Device types go up to iPhone 18 Pro.
- Rust: 1.100.0 has the darwin, linux and wasm32 targets, and no iOS or Android target.
- Android, in `~/Library/Android/sdk`:
  - NDK 28.2.13676358, with linker wrappers `aarch64-linux-android24-clang` to `35` as universal binaries.
  - Platforms android-31 to android-37.1. Build-tools 34 to 36, with aapt2, d8, zipalign and apksigner.
  - Emulator 37.1.11. System images android-36 and android-37.0 (Google Play, arm64-v8a). cmdline-tools with
    avdmanager.
  - No emulator device (AVD) exists. `~/.android/debug.keystore` exists.
  - `ANDROID_NDK_HOME` names `ndk/27.0.12077973`, which is not there.
- JVM and Android tools:
  - Temurin 21.0.13.1 is on the path, and 23.0.2 is also installed. Gradle 9.2.1.
  - kotlinc 2.3.0, which ships `kotlin-stdlib.jar`. AGP 9.5.1 is in the Gradle cache.
  - cargo-ndk 4.1.2 in `~/.cargo/bin`. adb 37.0.1, with no device attached. No Android Studio.
- Web tools: Node 26.13.1, npm 11.20.0, tsc 7.0.2, and wasm-bindgen 0.2.130, equal to `Cargo.lock`.
- wgpu 30.0.2:
  - iOS: `SurfaceTargetUnsafe::CoreAnimationLayer(*mut c_void)`, with the `metal` feature the workspace already has.
  - Android: `SurfaceTargetUnsafe::RawHandle` takes raw-window-handle 0.6's Android window and display handles. The
    window comes from `ANativeWindow_fromSurface(env, surface)`, which `ndk-sys` declares.
  - On Android, feature `gles` brings `glow`, `khronos-egl`, `libloading` and `ndk-sys` 0.6, which brings `jni-sys`
    0.3.1 and 0.4.1. All of them are in `Cargo.lock`.
  - Feature `vulkan` brings `ash` 0.38, `gpu-allocator` 0.28 (with `presser`) and `ordered-float`, which are not in
    `Cargo.lock`.
  - `Limits::downlevel_webgl2_defaults` gives 2048-pixel textures and no storage buffers. Every device gets those
    limits, with the adapter's own largest texture (`mosaic::device_descriptor`).
- The workspace denies `unsafe_code`. A function exported by name for C, a raw pointer read and
  `create_surface_unsafe` all need it.
- `kiln_pmtiles` builds its file part (`blake3`, `kiln_core` with `rayon`, `memmap2`, `serde_json`) on every target
  except wasm32. Through `mosaic`, it would enter the phone builds.
- `mosaic_web` owns the canvas, the input (pointer, wheel, Safari gestures) and the frame loop. Its gesture rules are
  in `crates/mosaic_web/src/input.rs`. The core has no clock: `Map::render(target)`.
- Pixel scale: the canvas is sized in device pixels, a tile is 512 of them, and style widths are device pixels
  (`camera.rs`, `look.rs`, `fit` in `mosaic_web`).
- The archives from the step 2 bakes are on the Mac in `tools/viewer/tiles/`, which git ignores:
  `world.pmtiles` 18.2 MB, `rome.pmtiles` 9.9 MB and `rome-region.pmtiles` 78.8 MB.
- `serve.py` answers range requests on 127.0.0.1:8765 only.
- Release builds use fat LTO, one codegen unit and `panic = "abort"`, so a Rust panic ends the app.

Not checked yet: that wgpu 30 draws on the iOS simulator's Metal and on the Android emulator's Vulkan. The bare
clear-colour frame each phone piece starts with settles it.

## Where it runs

Everything runs on the Mac. No piece runs Kiln or connects to the server.

- The demos use `world.pmtiles` and `rome.pmtiles` from `tools/viewer/tiles/` as they are. The build scripts copy
  them into the apps. A real phone never talks to the Mac or the server.
- The iOS simulator and the Android emulator can also read an archive over HTTP from `serve.py`: the simulator at
  `http://localhost:8765/`, the emulator at `http://10.0.2.2:8765/`. This is only so the native HTTP fetching is
  checked.
- The main session does the Mac setup in item 7 once MOY approves it, before pieces 3 and 4 start.

## Sample venues

`tools/venues/make.swift` is run with `swift`. It writes `tools/venues/out/`, which git ignores. All its art is its
own vector shapes, with no system font or symbol, so no Apple licence travels into the Android and web demos.

- `venues.json`: `{ "images": { name: { "anchor": [x, y] } }, "bubble": { "image", "digits" }, "pins": [ { "id",
  "lon", "lat", "image", "importance" } ] }`. The same shape as the SDK's three properties.
- By default, 2,000 made-up venues in Rome's box `12.35,41.78,12.65,42.00` and 18,000 around about 150 world cities.
  The kinds are `cafe`, `restaurant` and `bar`; ids run `v00001` upwards; importance is from 0 to 1. It always uses
  the same seed. `--count <n>` scales the world part, for timing.
- `images/<name>@<n>x.png` for n = 1, 2, 3:
  - a pin per kind, anchored at its bottom tip;
  - `bubble`, anchored at its centre;
  - `0` to `9`, drawn as rounded strokes.

## Shared names

These are fixed here so pieces can be built side by side. "Proposed calls" gives the rest.

| Name | Is |
| --- | --- |
| `crates/mosaic_sdk`, package `mosaic_sdk` | The shared layer: one `MapView` per surface. No platform code, no `unsafe` |
| `crates/mosaic_ios`, package `mosaic_ios` | `staticlib`; the C interface; `#![cfg(target_os = "ios")]` |
| `crates/mosaic_ios/include/mosaic.h`, `module.modulemap` | The hand-written header; module `MosaicCore` |
| `crates/mosaic_android`, package `mosaic_android` | `cdylib` `libmosaic_android.so`; JNI; `#![cfg(target_os = "android")]` |
| `crates/mosaic_web` | wasm-bindgen over `mosaic_sdk`; exports class `MapViewCore` |
| `sdk/swift/Package.swift` | Library `Mosaic` (Swift target `Mosaic`), binary target `MosaicCore` at `sdk/swift/MosaicCore.xcframework` |
| `sdk/swift/build.sh` | Builds both iOS targets and the XCFramework |
| `sdk/kotlin/`, package `mosaic` | Kotlin sources and `AndroidManifest.xml`; `sdk/kotlin/build.sh` writes `sdk/kotlin/out/mosaic.aar` |
| `sdk/typescript/`, package `mosaic` | TypeScript sources; `sdk/typescript/build.sh` writes `dist/` (`mosaic.js`, `mosaic.d.ts`, the wasm files) |
| `tools/demo/ios/MosaicDemo.xcodeproj` | Bundle id `mosaic.demo`; launch arguments `-tiles <url>`, `-camera lon,lat,zoom,bearing`, `-backend <name>` |
| `tools/demo/android/build.sh` | Writes `tools/demo/android/out/demo.apk`; application id `mosaic.demo`; intent extras `tiles`, `camera`, `backend` |
| `tools/venues/make.swift`, `tools/venues/out/` | Sample venues and images, as above |
| Viewer URL | `?tiles=<archive>&look=<folder>&venues=<folder>&backend=auto\|webgl2&view=<code>&light=<0..1>`; `look` defaults to `../../examples/look/`, `venues` to `../venues/out/` |
| `mosaic shot ... --venues <folder> --scale <n>` | Draws the folder's pins with `images/<name>@<round(n)>x.png`; `--scale` defaults to 1 |
| Image pixels | RGBA8, sRGB, straight alpha, top row first, `width * height * 4` bytes |
| Anchor | The point on the image that sits on the place, as fractions of its width and height from the top left |
| Backend names | `"metal"`, `"vulkan"`, `"gles"`, `"webgpu"`, `"webgl2"` |
| Time | Seconds as `f64` on the host's monotonic clock: `CADisplayLink.timestamp`, `Choreographer` frame time, `requestAnimationFrame`'s time |
| Screen points in calls | Device pixels of the surface, from its top left |
| `.gitignore` | Gains `/sdk/swift/MosaicCore.xcframework/`, `/sdk/kotlin/out/`, `/sdk/typescript/dist/`, `/tools/demo/*/out/`, `/tools/venues/out/`; `/tools/viewer/pkg/` goes |

## Pins in the core

### What a pin is

- A pin has an id (the app's, a string), a place, the name of its image and its importance (a number, where higher
  is more important).
- The app hands over all its pins at once. A set is refused whole, naming the first cause, when two pins share an id
  or a place is not a finite longitude and a latitude within ±90. The pins before stay.
- A pin whose image is not in the image set still counts in bubbles but is not drawn. It is reported once for each
  pins or images change.
- Pins draw with or without a style or tiles. A map draws what it has.

### Images and the atlas

- The core packs the named images into one `Rgba8UnormSrgb` texture, row by row. The texture starts at 512 pixels a
  side and doubles up to 2048. It is rebuilt from the images whenever the image set changes. A set that does not fit
  is refused, naming the first image that does not fit, and the images before stay.
- Sprites are sampled with a nearest sampler and blended with straight alpha in the same 4x pass as the map.

### Groups

- One pass builds the groups for every whole zoom from 20 down to 0, whenever the pins or the images change.
- Places are unit vectors. The distance at zoom z is the grouping distance in points, turned into an angle by the
  globe's scale at z: `512 * 2^z / 2π` points per radian.
- Neighbours are found in a 3D grid of cells one distance wide, so the date line and the poles need no special case.
- At each zoom, the items (pins at zoom 20, then the groups of the zoom above) are taken by importance, high first,
  ties by id. Each one not yet taken seeds a group and takes every untaken item within the distance of it.
- A group keeps its seed's place and importance, its count (the sum of its members) and its members at the zoom
  above.
- The shown zoom and the 0.25 s moves are as in item 2. Each move goes along the great circle and is projected every
  frame, so it follows the camera.

### Drawing

- Pins and bubbles draw after every map layer, ordered by importance from low to high, ties by id. The most
  important draws on top.
- A pin or a bubble whose place is beyond the horizon is not drawn and cannot be tapped.
- Every frame, the core projects the shown groups in view with `View::project`. To find them, it looks only at the
  zoom-6 cells the view covers.
- It writes one instance buffer and draws it in one call:
  - The template is a quad of 6 vertices.
  - An instance holds its top left and size in pixels (`Float32x2`, `Float32x2`), its atlas rectangle (`Uint16x4`)
    and its opacity (`Float32`). That makes 4 attributes and a stride of 28. There are no storage buffers, so
    WebGL2 is fine.
  - A sprite's top left is rounded to a whole device pixel.
- A bubble is three sprites (its left half, its middle column stretched, its right half), then one sprite per digit.
  The number is centred on the image.
- A pin draws its image at its anchor.

### Taps

- `pick` looks at what the last frame drew, topmost first.
- A sprite's tap area is its rectangle, grown to at least 44 points square about its centre.
- `pick` answers with the pin's id, or with the bubble's place and the zoom where it splits, which is the first zoom
  where its group has two or more parts. Bubbles that never split say 21.

## The shared layer, `mosaic_sdk`

What every platform shares, written once.

- **Surface.** `MapView::new` takes a wgpu instance and a surface. It asks for an adapter compatible with the
  surface and the device `mosaic::device_descriptor` gives. It picks an sRGB format (the logic moves from
  `mosaic_web`) and configures Fifo and opaque. Sizes are clamped to the device's largest texture. `set_surface(None)`
  drops the surface and keeps the map, for Android in the background.
- **Frame.** `frame(now)` runs only when something changed:
  - It steps the camera move and draws.
  - It gathers the ranges the map wants and the events: camera moved, taps, reports.
  - It returns `true` while the map wants another display frame: a move or a transition is running, or a change is
    waiting.
- **Gestures.** The rules in `crates/mosaic_web/src/input.rs` move here unchanged, with the web's wheel and Safari
  gesture calls.
  - A press and release of one pointer within 0.3 s, moving less than 8 points, is a tap. A pin gives `PinTap`. A
    bubble flies the camera to its split. Otherwise, on the globe, a tap gives `MapTap`.
  - Item 9's fling and double tap are built here if MOY takes them.
- **Animated move.** `fly_to` follows van Wijk and Nuij's smooth zoom-and-pan path along the great circle. Mosaic
  picks the duration from the path's length. The move ends exactly at the target. A press or `set_camera` stops it.
- **Refusals.** A refused style, pins or images become `Event::Report`, and what was there stays. The shared layer
  never panics on what an app hands over.
- **Native waiting.** `block_on` (native only, our own, as in `mosaic_cli`) for the two phone bindings.

## The platforms

Each SDK is a thin layer in its own language over `mosaic_sdk`. Each one holds:

- the view and its surface;
- the frame loop;
- the input;
- the fetching of tile bytes and of the look;
- turning images into pixels;
- the whole state the app set, replayed when the GPU becomes ready;
- handing events to the app.

Rust never calls out. After each frame, each layer drains the wanted ranges and the events. It asks for a frame after
every call.

| | iOS (`sdk/swift`) | Android (`sdk/kotlin`) | Web (`sdk/typescript`) |
| --- | --- | --- | --- |
| View | `MapView: UIView`, `layerClass` `CAMetalLayer` | `MapView: SurfaceView` | `MapView` over an `HTMLCanvasElement` |
| GPU | Metal | Vulkan, else GLES 3 (item 6) | WebGPU, else WebGL2 |
| Surface | The layer's pointer | `ANativeWindow_fromSurface`; detached in `surfaceDestroyed`, attached again in `surfaceCreated` | The canvas |
| Frame loop | `CADisplayLink`, paused when not wanted and while the app is in the background | `Choreographer` | `requestAnimationFrame` |
| Input | `touchesBegan/Moved/Ended/Cancelled` | `onTouchEvent` | Pointer, wheel and Safari gesture events |
| Scale | `contentScaleFactor` | `displayMetrics.density` | `devicePixelRatio` |
| HTTP | `URLSession`, `Range` header | `HttpURLConnection` on four background threads | `fetch` |
| Files | `FileHandle` (bundle URLs) | `RandomAccessFile`; `file:///android_asset/` through `AssetManager.openFd`, archives stored uncompressed | The page's origin, over HTTP |
| Image to pixels | `CGContext` (premultiplied), then divided back to straight | `Bitmap.getPixels` (straight ARGB), reordered | `OffscreenCanvas` `getImageData` |
| Main thread | Every call; fetch results come back with `DispatchQueue.main` | Every call; results come back with a main-looper `Handler` | One thread |

- A range that fails is handed back with `fail`, one second later, as the viewer does now.
- Bytes from tiles set before the last `tiles` change are dropped.
- A server that answers 200 instead of 206 is sliced to the range asked for.

## Proposed calls

### The core (`crates/mosaic`)

```rust
pub struct Pin { pub id: String, pub lon: f64, pub lat: f64, pub image: String, pub importance: f32 }
pub struct Image { pub width: u32, pub height: u32, pub pixels: Vec<u8>, pub anchor: [f32; 2] }
pub struct Bubble { pub image: String, pub digits: [String; 10] }
pub enum Picked { Pin(String), Bubble { lon: f64, lat: f64, zoom: f64 } }
pub enum PinError { .. }                       // names the pin id or image name; Display for reports

impl Map {
    pub fn set_images(&mut self, images: Vec<(String, Image)>) -> Result<(), PinError>; // whole set
    pub fn set_pins(&mut self, pins: Vec<Pin>) -> Result<(), PinError>;                 // whole set
    pub fn set_bubble(&mut self, bubble: Option<Bubble>);
    pub fn set_scale(&mut self, scale: f32);          // device pixels per point
    pub fn pick(&self, at: [f64; 2]) -> Option<Picked>;
    pub fn render(&mut self, target: &wgpu::TextureView, now: f64);
    pub fn busy(&self) -> bool;                        // a transition is running
    pub fn reset_archive(&mut self);                   // forgets the archive; `requests` starts again
    pub fn set_border_view(&mut self, country: Option<&str>); // was `set_view`
}
// View::new(camera, width, height, scale); Report gains Pins(PinError).
```

### The shared layer (`crates/mosaic_sdk`)

```rust
pub struct MapView { .. }
pub enum Event { PinTap(String), MapTap { lon: f64, lat: f64 }, Camera(Camera), Report(String) }

impl MapView {
    pub async fn new(instance: wgpu::Instance, surface: wgpu::Surface<'static>, size: [u32; 2], scale: f32)
        -> Result<MapView, String>;
    pub fn instance(&self) -> &wgpu::Instance;
    pub fn set_surface(&mut self, surface: Option<wgpu::Surface<'static>>);
    pub fn resize(&mut self, width: u32, height: u32, scale: f32);
    pub fn frame(&mut self, now: f64) -> bool;
    pub fn requests(&mut self) -> Vec<Range>;
    pub fn deliver(&mut self, range: Range, bytes: &[u8]);
    pub fn fail(&mut self, range: Range);
    pub fn reset_tiles(&mut self);
    pub fn set_style(&mut self, text: &str);
    pub fn set_border_view(&mut self, country: Option<&str>);
    pub fn set_light(&mut self, light: f32);
    pub fn camera(&self) -> Camera;
    pub fn set_camera(&mut self, camera: Camera);
    pub fn fly_to(&mut self, camera: Camera);
    pub fn set_images(&mut self, images: Vec<(String, Image)>);
    pub fn set_pins(&mut self, pins: Vec<Pin>);
    pub fn set_bubble(&mut self, bubble: Option<Bubble>);
    pub fn press(&mut self, pointer: u32, at: [f64; 2], turning: bool, now: f64);
    pub fn drag(&mut self, pointer: u32, at: [f64; 2], now: f64);
    pub fn release(&mut self, pointer: u32, at: [f64; 2], now: f64);
    pub fn cancel(&mut self, pointer: u32);
    pub fn wheel(&mut self, at: [f64; 2], by: f64, pinch: bool);
    pub fn gesture(&mut self, at: [f64; 2], scale: f64, rotation: f64); // Safari; gesture_start, gesture_end
    pub fn events(&mut self) -> Vec<Event>;
    pub fn backend(&self) -> &'static str;
}
```

### The SDK, language-neutral

Every name is the same in the three languages.

| Call | Meaning |
| --- | --- |
| `MapView` | The map, in a view the app places on screen. Usable at once: it keeps what it is given and draws when it can |
| `backend` option at creation | `"auto"` or the fallback (`"gles"`, `"webgl2"`), for checks; iOS has none |
| `tiles` | Where the archive is: `https:`, `http:` or `file:`, and on Android `file:///android_asset/`. Setting it, even to the same URL, starts the archive again |
| `look` | The look folder; Mosaic reads `style.toml` in it. Setting it, even to the same URL, loads it again |
| `borderView` | A country code, or none: every disputed border drawn as disputed |
| `light` | 0 is night, 1 is day |
| `camera` | Read; setting it moves at once |
| `flyTo(camera)` | The animated move to a place |
| `images` | All named images, each a `PinImage` |
| `pins` | All pins, each a `Pin` |
| `bubble` | The bubble's image and the ten digit images, by name, or none |
| `onPinTap(id)` | A pin was tapped |
| `onMapTap(lon, lat)` | The map was tapped at a place, not on a pin or bubble |
| `onCameraMove(camera)` | After a frame that shows a new camera |
| `onReport(message)` | What went wrong; the map keeps what it had |
| `backend` (read) | What the device gave |
| `Camera(lon, lat, zoom, bearing)` | Degrees and zoom, as in the core |
| `Pin(id, lon, lat, image, importance)` | `image` names an entry of `images` |
| `PinImage(image, anchorX, anchorY)` | The platform's image and its anchor |
| `Bubble(image, digits)` | `digits`: ten names, for 0 to 9 |

No call throws. Everything that goes wrong arrives through `onReport`.

### How each language spells it

| | Swift | Kotlin | TypeScript |
| --- | --- | --- | --- |
| View | `final class MapView: UIView`, `init(frame:)` | `class MapView(context: Context) : SurfaceView` | `class MapView`, `new MapView(canvas, { backend })` |
| Properties | `var tiles: URL?`, `var look: URL?`, `var borderView: String?`, `var light: Double`, `var camera: Camera`, `var images: [String: PinImage]`, `var pins: [Pin]`, `var bubble: Bubble?` | `var tiles: String?`, `var look: String?`, `var borderView: String?`, `var light: Double`, `var camera: Camera`, `var images: Map<String, PinImage>`, `var pins: List<Pin>`, `var bubble: Bubble?` | `tiles: string \| null`, `look: string \| null`, `borderView: string \| null`, `light: number`, `camera: Camera`, `images: Map<string, PinImage>`, `pins: Pin[]`, `bubble: Bubble \| null` |
| Move | `func flyTo(_ camera: Camera)` | `fun flyTo(camera: Camera)` | `flyTo(camera: Camera): void` |
| Events | `var onPinTap: ((String) -> Void)?`, `onMapTap: ((Double, Double) -> Void)?`, `onCameraMove: ((Camera) -> Void)?`, `onReport: ((String) -> Void)?` | `var onPinTap: ((String) -> Unit)?`, and the same for the others | `onPinTap: ((id: string) => void) \| null`, and the same for the others |
| Backend | `var backend: String { get }` | `val backend: String` | `readonly backend: string` |
| Values | `struct Camera`, `struct Pin`, `struct PinImage { image: UIImage; anchorX, anchorY: Double }`, `struct Bubble` | `data class Camera`, `data class Pin`, `class PinImage(val bitmap: Bitmap, val anchorX: Double, val anchorY: Double)`, `data class Bubble` | `interface Camera`, `interface Pin`, `interface PinImage { image: ImageBitmap; anchorX: number; anchorY: number }`, `interface Bubble` |
| End | The view's lifetime | The view's lifetime | `destroy(): void` (the page owns the canvas) |

Swift takes its backend from the platform. Kotlin's `backend` option is set with `MapView.backend = "gles"` before
first layout. The TypeScript constructor takes an options object, as the viewer does now.

### The bindings

Each binding mirrors `mosaic_sdk::MapView`, call for call. Strings cross as UTF-8 with lengths. A list of strings
crosses as one byte array plus an array of end offsets. Lists of pins and images cross as columns.

`crates/mosaic_ios/include/mosaic.h`:

```c
typedef struct MosaicView MosaicView;
typedef struct { double lon, lat, zoom, bearing; } MosaicCamera;
typedef struct { uint64_t offset, len; } MosaicRange;
typedef struct { const uint8_t *ptr; size_t len; } MosaicText;
enum { MOSAIC_PIN_TAP = 1, MOSAIC_MAP_TAP = 2, MOSAIC_CAMERA = 3, MOSAIC_REPORT = 4 };
typedef struct { uint32_t kind; MosaicText text; double lon, lat; MosaicCamera camera; } MosaicEvent;

MosaicView *mosaic_create(void *metal_layer, uint32_t width, uint32_t height, float scale,
                          uint8_t *reason, size_t reason_cap);           // NULL and a reason when no GPU
void mosaic_destroy(MosaicView *view);
void mosaic_resize(MosaicView *view, uint32_t width, uint32_t height, float scale);
bool mosaic_frame(MosaicView *view, double now);
size_t mosaic_requests(MosaicView *view, MosaicRange *out, size_t cap);
void mosaic_deliver(MosaicView *view, MosaicRange range, const uint8_t *bytes, size_t len);
void mosaic_fail(MosaicView *view, MosaicRange range);
void mosaic_reset_tiles(MosaicView *view);
void mosaic_set_style(MosaicView *view, MosaicText text);
void mosaic_set_border_view(MosaicView *view, MosaicText country);       // empty: none
void mosaic_set_light(MosaicView *view, float light);
MosaicCamera mosaic_camera(const MosaicView *view);
void mosaic_set_camera(MosaicView *view, MosaicCamera camera);
void mosaic_fly_to(MosaicView *view, MosaicCamera camera);
void mosaic_set_images(MosaicView *view, size_t count, const uint8_t *names, const uint32_t *name_ends,
                       const uint32_t *sizes, const float *anchors, const uint8_t *pixels);
void mosaic_set_pins(MosaicView *view, size_t count, const uint8_t *ids, const uint32_t *id_ends,
                     const double *lon, const double *lat, const uint8_t *images, const uint32_t *image_ends,
                     const float *importance);
void mosaic_set_bubble(MosaicView *view, MosaicText image, const uint8_t *digits, const uint32_t *digit_ends);
void mosaic_press(MosaicView *view, uint32_t pointer, double x, double y, double now);
void mosaic_drag(MosaicView *view, uint32_t pointer, double x, double y, double now);
void mosaic_release(MosaicView *view, uint32_t pointer, double x, double y, double now);
void mosaic_cancel(MosaicView *view, uint32_t pointer);
bool mosaic_next_event(MosaicView *view, MosaicEvent *out); // text is valid until the next call on the view
MosaicText mosaic_backend(const MosaicView *view);
```

- `sizes` holds width and height pairs, `anchors` holds x and y pairs, and `pixels` holds the images one after
  another.
- An empty `image` in `mosaic_set_bubble` means no bubble.
- `mosaic_press` passes `turning` as false.

JNI, in `crates/mosaic_android`: `Java_mosaic_Native_<name>`, behind `internal object Native` in `sdk/kotlin`.

- The view is a `Long` handle; 0 means none.
- Types map to `ByteArray`, `IntArray`, `LongArray`, `FloatArray` and `DoubleArray`, with the same names and order
  as the C calls, written in camelCase.
- Three calls differ:
  - `create(surface: Surface, width: Int, height: Int, scale: Float, backend: String, reason: ByteArray): Long`.
  - `setSurface(view: Long, surface: Surface?)` (Android only).
  - `requests(view: Long): LongArray`, as offset and length pairs.
- `nextEvent(view: Long, numbers: DoubleArray): ByteArray?` gives null when there is no event. Otherwise its first
  byte is the kind and the rest is the UTF-8 text, and `numbers` gets lon, lat, zoom and bearing.

wasm, in `crates/mosaic_web`: class `MapViewCore` with the same calls in camelCase.

- `create(canvas, backend)` is async.
- Arrays cross as typed arrays.
- `requests()` returns a `Float64Array`.
- `nextEvent()` returns `{ kind, text, lon, lat, zoom, bearing }` or `undefined`.
- Web-only calls: `press(pointer, x, y, turning, now)`, `wheel`, and `gesture`, `gestureStart` and `gestureEnd`.

## Pieces

Each piece has one owner.

- Pieces 0, 1 and 5 run side by side against the names above.
- Pieces 2, 3 and 4 run side by side once 0 and 1 are in and the Mac setup is done.
- The main session edits `rust-toolchain.toml` and `.gitignore` first.

### 0. Core pins (`crates/mosaic`, `crates/mosaic_cli`, `crates/pmtiles`)

- **Scale.** Item 1: `Map::set_scale`, and `View::new` taking it. Style pixels, the 512 of a tile and the grouping
  distance are in points. Draws are in device pixels. Tile choice stays as it is, in points.
- **Pins.** Images and the atlas, groups, transitions, drawing, `pick`, `busy`, `render(now)`, `reset_archive`,
  `Report::Pins`. The sprite pipeline goes in `gpu.rs` and `shader.wgsl`.
- **Rename.** `set_view` becomes `set_border_view`.
- **Old call sites.** Piece 0 makes the one-line changes `mosaic_web` needs to keep building for wasm until piece 2
  rewrites it.
- **`mosaic shot`.** `--venues` and `--scale`, with our own PNG reader over `flate2`: 8-bit RGBA and RGB, not
  interlaced, the form `make.swift` writes. It renders the settled state at time 0.
- **`kiln_pmtiles`.** Its file part builds only where Kiln runs: `cfg(any(target_os = "macos", target_os =
  "linux"))`.

### 1. The shared layer (`crates/mosaic_sdk`, workspace `Cargo.toml`)

- `MapView` as in "Proposed calls": surface, frame, gestures, taps, `fly_to`, events, `backend`, `block_on`.
- The gesture rules from `crates/mosaic_web/src/input.rs`, plus item 9 if MOY takes it.

### 2. Web (`crates/mosaic_web`, `sdk/typescript`, `tools/viewer`)

- **The binding.** `mosaic_web` becomes `MapViewCore` over `mosaic_sdk`. `input.rs`, `Viewer` and the DOM event
  wiring go, and `web-sys` keeps only what the canvas needs.
- **The SDK.** The TypeScript `MapView` does the canvas sizing, the input, `requestAnimationFrame`, fetching, image
  pixels and events. `build.sh` runs cargo, `wasm-bindgen --target web` with types, and `tsc`.
- **The viewer.** It is rebuilt on the SDK: URL as in "Shared names", venues on by default, live reload of the look
  and the archive by setting `look` and `tiles` again. Taps and reports show in its notes. `tools/viewer/build.sh`
  calls the SDK's build, and `pkg/` goes.

### 3. iOS (`crates/mosaic_ios`, `sdk/swift`, `tools/demo/ios`)

- **First.** A bare clear-colour frame in the simulator, which proves wgpu's Metal path there.
- **The binding.** The C interface and the header. `build.sh` builds `aarch64-apple-ios` and `aarch64-apple-ios-sim`
  with `IPHONEOS_DEPLOYMENT_TARGET` from item 8, then the XCFramework.
- **The SDK.** The Swift package and `MapView`. Rendering stops in the background.
- **The demo.** Full screen, with a World and Rome switch, a day and night switch, and one line showing the last
  event.
  - The archives, `tools/venues/out/` and the look are copied in by a build phase. The build phase names any file
    that is missing.
  - `Info.plist` has `NSAllowsLocalNetworking` (for `serve.py`) and `CADisableMinimumFrameDurationOnPhone` (120 Hz).

### 4. Android (`crates/mosaic_android`, `sdk/kotlin`, `tools/demo/android`, workspace `Cargo.toml`)

- **First.** A bare clear-colour frame in the emulator, on Vulkan and on GL.
- **The binding.** The JNI functions. The surface comes through `ANativeWindow_fromSurface` and is released after
  the wgpu surface is dropped. It tries Vulkan and falls back to GL.
- **The build.** `aarch64-linux-android` is linked with the NDK's `aarch64-linux-android29-clang` (item 8's floor)
  and 16 KB pages (`-z max-page-size=16384`).
- **The SDK.** `MapView`, plus `build.sh`: kotlinc against `platforms/android-36/android.jar`, then the AAR with
  `classes.jar`, the manifest and `jni/arm64-v8a/`.
- **The demo.** The same screen as iOS. `build.sh` uses kotlinc, d8 with `kotlin-stdlib.jar`, aapt2, the archives
  stored uncompressed in `assets/`, zipalign and apksigner with `~/.android/debug.keystore`. The manifest allows
  cleartext for the emulator's `10.0.2.2`.

### 5. Sample venues (`tools/venues`)

- `make.swift` and its output, as in "Sample venues".

## Verification

Kept to this, run once the pieces are in, failures fixed in one pass.

1. **Mac.**
   - `cargo fmt --all --check`.
   - `cargo clippy --workspace --all-targets -- -D warnings`.
   - `cargo clippy -D warnings` for `mosaic_web` on `wasm32-unknown-unknown`, for `mosaic_ios` on `aarch64-apple-ios`
     and `aarch64-apple-ios-sim`, and for `mosaic_android` on `aarch64-linux-android`.
   - `cargo test --workspace`.
   - `swift tools/venues/make.swift`.
   - The four build scripts: `sdk/swift`, `sdk/kotlin`, `sdk/typescript`, `tools/demo/android`.
   - `xcodebuild` of the iOS demo for the simulator.
2. **`mosaic shot`.** With the default venues, the main session looks at:
   - the world archive at zoom 1.5 from Europe and from the Pacific: bubbles with counts, nothing on the far side;
   - Rome at zooms 11, 13 and 16 at scale 2: bubbles giving way to pins;
   - Rome at zoom 13 at light 0: the pins unchanged over the night map;
   - the same view at scale 1 and at scale 3: the same map, sharper.

   The main session also times `mosaic shot` with 50,000 venues against none, and reports the difference.
3. **Browser.** One subagent opens the viewer and forces each backend once. On each it taps one pin and checks that
   the notes show its id. It returns one half-scale screenshot of each backend.
4. **iOS simulator.** One subagent builds and launches the demo on the iPhone 17 simulator with the bundled
   archives. It returns three screenshots: the globe with bubbles, Rome at zoom 13, and Rome at zoom 16. It taps a
   pin and a bubble, and reports the event line and the camera. It launches once more with `-tiles` pointed at
   `serve.py`, and reports the backend.
5. **Android emulator.** One subagent does the same on the arm64 Android 36 emulator. It installs with `adb`, taps
   with `adb shell input tap` and takes screenshots with `adb exec-out screencap -p`. It launches once with `tiles`
   pointed at `serve.py` and once with `backend` set to `gles`, and reports the backend each time.
6. **On the phones, by MOY.**
   - MOY signs the iOS demo with their own team in Xcode and runs it on an iPhone. MOY turns on USB debugging on the
     Android phone, and the main session installs the APK with `adb`.
   - Only a real phone shows how sharp the pins are at 3x, how smooth pans, pinches and splits are, what the frame
     rate is, and how the touch feels. The simulator and the emulator draw with the Mac's GPU.

Build agents write code only: no tests, no docs, and a comment only as one line at an API boundary whose behaviour
is not clear from the code.

One Review after all six pieces returns an ordered list of issues and proposed tests. One Follow-up pass fixes the
issues and writes the tests MOY approves.
