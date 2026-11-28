# Build step 3

The working plan for step 3 of `plans/mosaic.md`: pins and the three SDKs. MOY sees the venues on the map, on an
iPhone and an Android phone.

This file decides nothing. Decisions live in `plans/mosaic.md`, `plans/tessera.md`, `plans/look.md`, `plans/sdk.md`
and `AGENTS.md`; where this file differs, they win. It says how step 3 is built, who builds which piece and how it is
checked. Anything it does not cover goes back to the main session, never assumed. `plans/step1.md`, `plans/step2.md`
and their follow-up files hold what steps 1 and 2 built and learned; this step keeps all of it. Kiln gains nothing:
there is no ingest and no bake, and no piece connects to the server.

## Settled with MOY

MOY answered items 1 to 9 and 11 on 28 November 2026, and signed off item 10 the same day, after the demo. Where this plan goes
beyond an answer, the detail is the plan's design, not MOY's decision, and the sections below say so.

1. **A style pixel is a point**: a CSS pixel on the web, a point on iOS, a dp on Android. Agreed. "Points and
   pixels" below builds it.

   | Trade-off | Settled: a style pixel is a point | Not taken: a style pixel is a device pixel |
   | --- | --- | --- |
   | Efficiency | A 3x phone loads the tiles a 1x screen loads for the same view | A 3x phone shows nine times the area at a zoom, so up to nine times the tiles |
   | Performance | The same tiles and draws on every screen | More tiles and draws on dense screens |
   | Accuracy | Widths, pins and zooms look the same on every screen | A line or pin is a third as large on a 3x phone as on a 1x screen |
   | Elegance | One number per surface, `scale`, given by each binding; `mosaic shot --scale` | Nothing new |

2. **Count bubbles.** Grouping as proposed, with the quick slide (0.25 s) when a bubble splits or merges. Agreed.
   "Groups" below holds the rules.

   | Trade-off | Settled: a short slide when the shown zoom changes | Not taken: positions follow the zoom, with no clock |
   | --- | --- | --- |
   | Efficiency | Groups kept for 21 zooms: a few MB for 50,000 pins | The same |
   | Performance | One grouping pass per pins or images change, timed in "Verification"; frames do no grouping | The same |
   | Accuracy | Every venue is in exactly one pin or bubble at every zoom; a bubble sits on a real venue | The same, but a pinch that stops mid-split leaves bubbles half split |
   | Elegance | The core gains a clock (`render` takes the time), which the animated camera move needs anyway | No clock in the core for pins |

3. **A bubble's count is drawn from ten digit pictures the app supplies.** Agreed. "Drawing" below holds the rule.

   | Trade-off | Settled: digit pictures from the app | Not taken: each SDK writes the number with the platform's font | Not taken: no number until step 4 |
   | --- | --- | --- | --- |
   | Efficiency | Ten small pictures in the atlas | One picture per distinct count, made on the platform | Nothing |
   | Performance | Digits are drawn like pins | Each new count draws text, then uploads a picture | Nothing |
   | Accuracy | The app's own art, the same on every platform | Fonts differ by platform | Breaks `plans/sdk.md`: "A bubble shows how many venues it stands for" |
   | Elegance | One way of drawing an image; the bubble names ten more pictures | Text drawing written three times, outside the core | Nothing new |

4. **Pin pictures: changed.** MOY wants both. A venue can carry its own picture, and its kind's picture is the
   fallback while its own is not supplied. MOY left the mechanism open. The main session chose it: the map asks the
   app for a venue's own picture when that venue is about to show as its own pin, draws the kind's picture until the
   app hands it over, and forgets own pictures long out of view. It works for tens of thousands of venues and costs
   one more SDK event. The details in "Own pictures" below are this plan's design.

   | Trade-off | Settled: own pictures, with the kind's picture as fallback | Not taken: kind pictures only |
   | --- | --- | --- |
   | Efficiency | One more 2048 by 2048 texture (16 MB) once the first own picture arrives; one small entry per named picture | Nothing |
   | Performance | One event per picture asked for; each arrives as one texture write. Frames choose what to ask among the pins in view only | Nothing |
   | Accuracy | A venue shows its own art when in view and within the budget, its kind's art otherwise. Grouping and taps never wait for a picture | Every venue of a kind looks the same |
   | Elegance | A second texture in the same sprite draw, one event and one call | Nothing new |

5. **Bindings written by hand**: a C interface for Swift, JNI for Kotlin, no generator. `unsafe` is allowed in the
   two phone binding crates only. Agreed.

   | Trade-off | Settled: C interface and JNI by hand | Not taken: UniFFI generates the Swift and Kotlin glue |
   | --- | --- | --- |
   | Efficiency | Arrays cross as they are: columns of numbers and UTF-8 | Arguments are serialised into buffers per call. JNA, a Java library with its own native part, ships in every Android app |
   | Performance | Plain C and JNI calls, including the per-frame and per-touch ones | JNA calls cost several times a JNI call |
   | Accuracy | Memory safety at about 30 functions per platform rests on review and the simulator and emulator runs | The generated glue is tested upstream. The Android surface still needs a hand-written JNI call, because JNA has no JNIEnv for `ANativeWindow_fromSurface` |
   | Elegance | Two thin crates and one header, each mirroring the shared layer call by call | One Rust definition makes Swift and Kotlin, but no TypeScript. A generator step and its crates enter the repository |

6. **Android draws with Vulkan first and falls back to OpenGL ES 3** through wgpu's GL backend, the one WebGL2 uses.
   Agreed, with the four crates Vulkan brings: `ash`, `gpu-allocator`, `presser` and `ordered-float`.
   Piece 4's first build found that Vulkan brings three more, which cannot be switched off: `spirv`, a second
   `hashbrown` (0.16, beside 0.17) and `allocator-api2`. It also found that turning on `gles` lists
   `wgpu-core-deps-emscripten` in `Cargo.lock`, a crate of the wgpu project that is never compiled for Android.
   Asked on 28 November 2026 whether these come in, MOY said: "yes bring them in, keep Vulkan".

   | Trade-off | Settled: Vulkan, falling back to GL | Not taken: GL only |
   | --- | --- | --- |
   | Efficiency | The Android library grows by the Vulkan backend and naga's SPIR-V writer | The smallest library |
   | Performance | Vulkan's lower driver cost on the phones where it works | GL through wgpu's emulation on every phone |
   | Accuracy | Two paths to keep equal, as WebGPU and WebGL2 are; Android's Vulkan drivers vary by vendor | One path, the one WebGL2 already proves |
   | Elegance | The same shape as the web | One path |

7. **Tools.**
   - Android: Gradle with the Android Gradle Plugin, for the Android SDK and the Android demo only. Gradle may
     download its Android and Kotlin plugins from Google's Maven and Maven Central when they are not cached. The
     Rust side takes nothing from Gradle. "The Android build" below holds the layout.
   - iOS: an Xcode project for the demo, and `xcodebuild`, as proposed.
   - TypeScript: `tsc`, as proposed.
   - The Mac setup is approved: Rust's `aarch64-apple-ios`, `aarch64-apple-ios-sim` and `aarch64-linux-android`
     targets, one iPhone 17 simulator and one arm64 Android 36 emulator. The main session does it.

   | Trade-off | Settled: Gradle with the Android Gradle Plugin | Not taken: scripts over the SDK's own tools |
   | --- | --- | --- |
   | Efficiency | A Gradle daemon and the plugin's tree of Maven artifacts, partly cached on this Mac | No daemon, no Maven cache |
   | Performance | Gradle starts and configures on every build; the Rust build still dominates | The Rust build plus seconds |
   | Accuracy | The standard packaging path: manifest, dex, alignment, signing | We own the packaging steps |
   | Elegance | Build files every Android developer knows; downloads from two named repositories only | Two short scripts, not how Android teams build |

8. **Minimum versions: iOS 18 and Android 10** (API level 29). Agreed. Building for 64-bit ARM only (`arm64`
   iPhones, `arm64-v8a` Android phones, no 32-bit or x86 phone builds) is this plan's proposal. MOY was told and has
   not objected, but did not confirm it separately.
9. **Fling and double tap to zoom: added.** Agreed. "The shared layer" below holds the rules.
11. **Always the latest stable.** Asked which Gradle runs the Android builds, MOY said: "Always the latest stable!
    You can upgrade my gradle if needed as well". On 28 November 2026 the main session installed Gradle 9.9.3
    through SDKMAN and made it the Mac's default; 9.2.1 stays installed. The Android builds pin the latest stable
    plugins of that day: Android Gradle Plugin 9.5.3 and Kotlin Gradle Plugin 2.4.21. No Gradle wrapper is checked
    in.

## Waiting on MOY

Nothing waits. MOY signed off item 10 on 28 November 2026 ("nothing missing, sign it off"), with `pinsFromZoom`
added to the calls below, and the calls are written into `plans/sdk.md`. Asked about the two config entries that
have no behaviour yet, MOY said: "yes move it to step 4, drop limits". So language order is named at step 4, and
"limits" is gone from `plans/sdk.md` and `plans/mosaic.md`. The item stays here as the record of what was asked.

10. **The SDK's exact calls.** They are under "Proposed calls" below. They are signed off at the end, with the demo
    on both phones, as the field widths and the style entries were in steps 1 and 2, then written into
    `plans/sdk.md`. Four points need a close read:
    - `plans/sdk.md` fixes every call at step 3. Language order (labels, step 4) and "limits" (named in
      `plans/mosaic.md` and defined nowhere) have no behaviour to build or check yet. Recommended: name each when its
      behaviour is built, and amend that sentence.
    - Three additions to what comes out (`plans/sdk.md` rule 5). `onReport` says what went wrong: a refused style, a
      bad tile, refused pins or pictures. `backend` says what the device gave. `onPictureWanted` asks for a venue's
      own picture (item 4).
    - `plans/sdk.md` rule 2 says the app states what it wants whole. `setPicture` hands over one picture, when the
      map asks for it. Recommended: amend rule 2 to name this one exception.
    - The look folder holds `style.toml` at its root. That is the folder's first fixed entry (`plans/look.md`,
      "Exact entries").

    | Trade-off | Recommended: sign off the calls, amending `plans/sdk.md` as above | Alternative: keep `plans/sdk.md` as written |
    | --- | --- | --- |
    | Efficiency | Own pictures are asked for one at a time, only for venues about to show | Every own picture handed over whole, up front: tens of thousands of pictures decoded and held |
    | Performance | Nothing waits on pictures nobody sees | The app decodes every picture before the map can use one |
    | Accuracy | Every call has behaviour that is built and checked at this step | Two config entries with no behaviour to check |
    | Elegance | Rule 2 gains one named exception | No exception, but empty calls and a memory budget the app must manage |

## What exists at the end

- The core draws the app's pins and count bubbles over the map on the globe. It groups them per zoom, splits and
  merges them with a short slide, hides those beyond the horizon, and says which pin or bubble is under a point.
- A pin draws its venue's own picture when the app has handed it over, and its kind's picture otherwise.
- One shared Rust layer, `mosaic_sdk`, holds what every platform needs: the surface, the frame, gestures, the
  animated camera move, and the events.
- Three SDKs with the same calls:
  - `sdk/swift`: a Swift package over an XCFramework, drawing with Metal.
  - `sdk/kotlin`: an AAR built by Gradle, drawing with Vulkan and falling back to GL.
  - `sdk/typescript`: an ES module with its types, drawing with WebGPU and falling back to WebGL2.
- Two demo apps, internal tooling and never the product: `tools/demo/ios` and `tools/demo/android`. The viewer page
  becomes the web demo, built on the TypeScript SDK and showing the venues.
- `mosaic shot` draws pins (`--venues`, `--scale`).
- Made-up venues and their pictures come from `tools/venues/make.swift`.

## Facts the design rests on

Checked on 28 November 2026, on this Mac.

- Apple:
  - Xcode 27.2 (27B52), with the iOS 27.2 and iOS Simulator 27.2 SDKs, and Swift 6.4.2.
  - One simulator runtime, iOS 27.0, and no simulator device. Device types go up to iPhone 18 Pro.
- Rust: 1.100.0 has the darwin, linux and wasm32 targets, and no iOS or Android target.
- Android, in `~/Library/Android/sdk`, which `ANDROID_HOME` names:
  - NDK 28.2.13676358, with linker wrappers `aarch64-linux-android21-clang` to `35` as universal binaries, in
    `toolchains/llvm/prebuilt/darwin-x86_64/bin`.
  - Platforms android-31 to android-37.1. Build-tools 34.0.0, 35.0.0 and 36.0.0.
  - Emulator 37.1.11. System images android-36 and android-37.0 (Google Play, arm64-v8a). cmdline-tools with
    avdmanager.
  - No emulator device (AVD) exists. `~/.android/debug.keystore` exists.
  - `ANDROID_NDK_HOME` names `ndk/27.0.12077973`, which is not there.
- JVM and Gradle:
  - Temurin 21.0.13.1 is `JAVA_HOME` and runs Gradle. Temurin 23.0.2 and 25 are also installed, and Gradle once
    provisioned a Temurin 17 into `~/.gradle/jdks`.
  - Gradle 9.9.3 is installed through SDKMAN and is the default (item 11); 9.2.1 is also installed.
  - The latest stable Android Gradle Plugin is 9.5.3. Version 9.5.1 is in the Gradle cache; 9.5.3 is not. 9.5.1
    requires Gradle 9.6.0 or newer and a JDK of 17 or newer. Its defaults are NDK 28.2.13676358 and build-tools 36.0.0, both installed. Its Kotlin is built in: it
    brings the Kotlin Gradle Plugin 2.2.10, which is not cached.
  - The Kotlin Gradle Plugin 2.4.21, the latest stable, is cached, with its build for Gradle 9.6 and newer, and `kotlin-stdlib` 2.4.21.
    Its compiler (`kotlin-compiler-embeddable` 2.4.21) is not; 2.4.10's is.
  - Not in the cache: the plugin marker files for `com.android.library`, `com.android.application` and
    `org.jetbrains.kotlin.android`, aapt2 for macOS, and R8. More of the plugin's tree may be missing; only a build
    tells.
  - kotlinc 2.3.0 and cargo-ndk 4.1.2 are installed and not used. adb 37.0.1, with no device attached. No Android
    Studio.
- Web tools: Node 26.13.1, npm 11.20.0, tsc 7.0.2, and wasm-bindgen 0.2.130, equal to `Cargo.lock`.
- wgpu 30.0.2:
  - iOS: `SurfaceTargetUnsafe::CoreAnimationLayer(*mut c_void)`, with the `metal` feature the workspace already has.
  - Android: `SurfaceTargetUnsafe::RawHandle` takes raw-window-handle 0.6's Android window and display handles. The
    window comes from `ANativeWindow_fromSurface(env, surface)`, which `ndk-sys` declares.
  - On Android, feature `gles` brings `glow`, `khronos-egl`, `libloading` and `ndk-sys` 0.6, which brings `jni-sys`
    0.3.1 and 0.4.1. All of them are in `Cargo.lock`.
  - Feature `vulkan` brings `ash` 0.38, `gpu-allocator` 0.28 (with `presser`) and `ordered-float`, which are not in
    `Cargo.lock`.
  - `Limits::downlevel_webgl2_defaults` gives 2048-pixel textures, no storage buffers and 16 sampled textures per
    shader stage. Every device gets those limits, with the adapter's own largest texture
    (`mosaic::device_descriptor`).
- The workspace denies `unsafe_code`. A function exported by name for C, a raw pointer read and
  `create_surface_unsafe` all need it.
- `kiln_pmtiles` builds its file part (`blake3`, `kiln_core` with `rayon`, `memmap2`, `serde_json`) on every target
  except wasm32. Through `mosaic`, it would enter the phone builds.
- `mosaic_web` owns the canvas, the input (pointer, wheel, Safari gestures) and the frame loop. Its gesture rules are
  in `crates/mosaic_web/src/input.rs`. The core has no clock: `Map::render(target)`.
- Pixel scale today: the canvas is sized in device pixels, a tile is 512 of them, and style widths are device pixels
  (`camera.rs`, `look.rs`, `fit` in `mosaic_web`).
- `.cargo/config.toml` puts the workspace's target directory at `target/`, from any directory.
- The archives from the step 2 bakes are on the Mac in `tools/viewer/tiles/`, which git ignores:
  `world.pmtiles` 18.2 MB, `rome.pmtiles` 9.9 MB and `rome-region.pmtiles` 78.8 MB.
- `serve.py` answers range requests on 127.0.0.1:8765 only.
- Release builds use fat LTO, one codegen unit and `panic = "abort"`, so a Rust panic ends the app.

Not checked yet:

- That wgpu 30 draws on the iOS simulator's Metal and on the Android emulator's Vulkan. The bare clear-colour frame
  each phone piece starts with settles it.
- That the Android Gradle Plugin 9.5.3 with the Kotlin Gradle Plugin 2.4.21 builds on Gradle 9.9.3 here, and what
  the first build downloads. Piece 4's first build settles both.

## Where it runs

Everything runs on the Mac. No piece runs Kiln or connects to the server.

- The demos use `world.pmtiles` and `rome.pmtiles` from `tools/viewer/tiles/` as they are. The demo builds copy
  them into the apps. A real phone never talks to the Mac or the server.
- The iOS simulator and the Android emulator can also read an archive over HTTP from `serve.py`: the simulator at
  `http://localhost:8765/`, the emulator at `http://10.0.2.2:8765/`. This is only so the native HTTP fetching is
  checked.
- The main session does the approved Mac setup (items 7 and 11) before pieces 3 and 4 start.

## Sample venues

`tools/venues/make.swift` is run with `swift`. It writes `tools/venues/out/`, which git ignores. All its art is its
own vector shapes, with no system font or symbol, so no Apple licence travels into the Android and web demos.

- `venues.json`: `{ "images": { name: { "anchor": [x, y] } }, "bubble": { "image", "digits" }, "pins": [ { "id",
  "lon", "lat", "image", "picture", "importance" } ] }`. `picture` is left out when a venue has no own picture. The
  same shape as the SDK's `images`, `bubble` and `pins`.
- By default, 2,000 made-up venues in Rome's box `12.35,41.78,12.65,42.00` and 18,000 around about 150 world cities.
  The kinds are `cafe`, `restaurant` and `bar`; ids run `v00001` upwards; importance is from 0 to 1. It always uses
  the same seed. `--count <n>` scales the world part, for timing.
- Own pictures, so the demo shows both cases and the fallback:
  - Every restaurant in Rome names its own picture, its id (`v00042`): the restaurant pin with a mark drawn from the
    id, so each one differs. These are many distinct pictures in one city, which exercises the budget.
  - Everywhere, one cafe or bar in five names a chain's picture, shared by the chain's venues. `chain-1` to
    `chain-5` are supplied. `chain-slow` is supplied, and the demos answer it two seconds late. `chain-none` has no
    file and is never answered. `chain-wrong` is 4 pixels wider than its kind's picture, so it is refused.
- `images/<name>@<n>x.png` for n = 1, 2, 3:
  - a pin per kind, anchored at its bottom tip; the three kinds share one size;
  - `bubble`, anchored at its centre;
  - `0` to `9`, drawn as rounded strokes.
- `pictures/<name>@<n>x.png` for n = 1, 2, 3: the own pictures above, each the size of its kind's pin.
- Answering, the same in every demo, the viewer and `mosaic shot`: `onPictureWanted(name)` loads
  `pictures/<name>@<n>x.png` for the screen's scale, n being the scale rounded and held between 1 and 3, and hands it
  over with `setPicture`. A missing file gets no answer. A name ending in `-slow` is answered two seconds after it
  is asked for, except by `mosaic shot`, which has no clock.

## Shared names

These are fixed here so pieces can be built side by side. "Proposed calls" gives the rest.

| Name | Is |
| --- | --- |
| `crates/mosaic_sdk`, package `mosaic_sdk` | The shared layer: one `MapView` per surface. No platform code, no `unsafe` |
| `crates/mosaic_ios`, package `mosaic_ios` | `staticlib`; the C interface; `#![cfg(target_os = "ios")]` |
| `crates/mosaic_ios/include/mosaic.h`, `module.modulemap` | The hand-written header; module `MosaicCore` |
| `crates/mosaic_android`, package `mosaic_android` | `cdylib` `libmosaic_android.so`; JNI; `#![cfg(target_os = "android")]` |
| `crates/mosaic_web` | wasm-bindgen over `mosaic_sdk`; exports class `MapViewCore` |
| `sdk/swift/Package.swift` | Library `Mosaic` (Swift target `Mosaic`), binary target `MosaicCore` at `sdk/swift/MosaicCore.xcframework`; platform `.iOS(.v18)` |
| `sdk/swift/build.sh` | Builds both iOS targets and the XCFramework |
| `sdk/kotlin/settings.gradle.kts` | Gradle build `mosaic` (`rootProject.name = "mosaic"`); the two repositories |
| `sdk/kotlin/build.gradle.kts` | `com.android.library`, `namespace = "mosaic"`, `group = "mosaic"`; task `cargoBuild` |
| `sdk/kotlin/src/main/AndroidManifest.xml`, `sdk/kotlin/src/main/kotlin/mosaic/` | The Kotlin sources, package `mosaic`; `internal object Native` holds the JNI declarations |
| `sdk/kotlin/build/outputs/aar/mosaic-release.aar` | The AAR, from `gradle -p sdk/kotlin assembleRelease` |
| `sdk/typescript/`, package `mosaic` | TypeScript sources; `sdk/typescript/build.sh` writes `sdk/typescript/dist/` (`mosaic.js`, `mosaic.d.ts`, the wasm files) |
| `tools/demo/ios/MosaicDemo.xcodeproj` | Bundle id `mosaic.demo`, deployment target 18.0; launch arguments `-tiles <url>`, `-camera lon,lat,zoom,bearing`; built with `-derivedDataPath tools/demo/ios/out` |
| `tools/demo/android/settings.gradle.kts` | Gradle build `demo` (`rootProject.name = "demo"`); `includeBuild("../../../sdk/kotlin")`; the two repositories |
| `tools/demo/android/build.gradle.kts` | `com.android.application`, `namespace` and `applicationId` `mosaic.demo`; depends on `"mosaic:mosaic"`; task `demoAssets` |
| `tools/demo/android/build/outputs/apk/release/demo-release.apk` | The APK, from `gradle -p tools/demo/android assembleRelease`; intent extras `tiles`, `camera`, `backend` |
| `tools/venues/make.swift`, `tools/venues/out/` | Sample venues and pictures, as above |
| Viewer URL | `?tiles=<archive>&look=<folder>&venues=<folder>&backend=auto\|webgl2&view=<code>&light=<0..1>`; `look` defaults to `../../examples/look/`, `venues` to `../venues/out/` |
| `mosaic shot ... --venues <folder> --scale <n>` | Draws the folder's pins with `images/<name>@<round(n)>x.png` and answers wants from `pictures/`; `--scale` defaults to 1 |
| Image pixels | RGBA8, sRGB, straight alpha, top row first, `width * height * 4` bytes; for kind and own pictures alike |
| Anchor | The point on the image that sits on the place, as fractions of its width and height from the top left |
| Backend names | `"metal"`, `"vulkan"`, `"gles"`, `"webgpu"`, `"webgl2"` |
| Event kinds across the bindings | `1` pin tap, `2` map tap, `3` camera, `4` report, `5` picture wanted |
| Time | Seconds as `f64` on the host's monotonic clock: `CADisplayLink.timestamp`, `Choreographer` frame time, `requestAnimationFrame`'s time |
| Screen positions in calls | Device pixels of the surface, from its top left |
| Versions | iOS 18.0; Android `minSdk = 29`, `compileSdk = 36`, `targetSdk = 36`; `ndkVersion = "28.2.13676358"`; Android Gradle Plugin `9.5.3`; Kotlin Gradle Plugin `2.4.21` |
| `.gitignore` | Gains `/sdk/swift/MosaicCore.xcframework/`, `/sdk/kotlin/build/`, `/sdk/kotlin/.gradle/`, `/sdk/kotlin/.kotlin/`, `/sdk/typescript/dist/`, `/tools/demo/android/build/`, `/tools/demo/android/.gradle/`, `/tools/demo/android/.kotlin/`, `/tools/demo/ios/out/`, `/tools/venues/out/`, `/sdk/swift/.build/`; `/tools/viewer/pkg/` goes |

## Points and pixels

Item 1. A point is `1 / scale` of the screen, where `scale` is the surface's device pixels per point.

- Each binding gives the core its scale: `contentScaleFactor` on iOS, `displayMetrics.density` on Android,
  `devicePixelRatio` on the web. `mosaic shot` takes `--scale`.
- In points: style widths and dashes, the 512 of a tile, the grouping distance, the 44-point tap area, and every
  gesture distance.
- In device pixels: everything drawn, and the screen positions that cross the calls. Each SDK turns its platform's
  positions into device pixels: iOS multiplies its points by the scale, Android's are already device pixels, and the
  web multiplies CSS pixels by `devicePixelRatio`.
- Tile choice stays as it is, in points. A 3x phone loads the tiles a 1x screen loads for the same view.
- A picture is drawn pixel for pixel, so the app supplies it for the screen's scale. Its size in points is its size
  in pixels over the scale.

## Pins in the core

### What a pin is

- A pin has an id (the app's, a string), a place, the name of its kind's picture (`image`), optionally the name of
  its own picture (`picture`), and its importance (a number, where higher is more important).
- Many pins may name the same own picture: a chain's venues share one.
- The app hands over all its pins at once. A set is refused whole, naming the first cause, when two pins share an id
  or a place is not a finite longitude and a latitude within ±90. The pins before stay.
- A pin whose `image` is not in the image set still counts in bubbles but is not drawn, and its own picture is never
  asked for. It is reported once for each pins or images change.
- Pins draw with or without a style or tiles. A map draws what it has.

### Kind pictures and the atlas

As proposed in item 4, kept whole for kind pictures:

- The app hands over its named kind pictures, whole, the way it hands over pins: `images`. Pins and the bubble name
  them.
- Each SDK turns the platform's own image (`UIImage`, `Bitmap`, `ImageBitmap`) into pixels with the platform's own
  decoder. The core reads no image format.
- Kind pictures are a small set: kinds of venue, the bubble, its digits. The core packs them into one
  `Rgba8UnormSrgb` texture, row by row. The texture starts at 512 pixels a side and doubles up to 2048, the size
  every WebGL2 device has. It is rebuilt whenever the image set changes. A set that does not fit is refused, naming
  the first picture that does not fit, and the pictures before stay.
- Pins are drawn as given, by day and by night. An app that wants night pins hands over night pictures.
- Sprites are sampled with a nearest sampler and blended with straight alpha in the same 4x pass as the map.

### Own pictures

Item 4. This section is the plan's design.

- **Size.** An own picture replaces its kind's picture pixel for pixel. It must have exactly the width and height of
  its pin's kind picture, and it takes that picture's anchor. So the grouping distance and the tap areas come from
  kind pictures only and never wait for an own picture. An app that wants a smaller mark pads it with transparent
  pixels.
- **What the core keeps per name.** One small entry per own picture name that some pin names: not asked, asked,
  held, or refused. Setting `pins` keeps the entry of every name still named and drops the rest.
- **Slots.** Own pictures live in a second `Rgba8UnormSrgb` texture of 2048 by 2048 (16 MB): the fixed budget. It is
  made when the first own picture is held; until then a 1-pixel texture stands in. It is a grid of equal slots, each
  as wide as the widest picture in `images` and as tall as the tallest. The number of slots S is
  `floor(2048 / slot width) * floor(2048 / slot height)`: 357 for a 96 by 120 pin at 3x, 3,264 for a 32 by 40 pin
  at 1x. Pixels go straight to the GPU; no copy stays on the CPU.
- **Asking.** In each frame, the core takes the pins drawn on their own (groups of one) that name an own picture, at
  the shown zoom and at the zoom above it, in the view grown by a quarter of its size on each side. In order of
  importance, high first, ties by id, their first S distinct names are the wanted set. Each name in it that is not
  asked yet is asked for once: `Map::wanted` gives it, and the shared layer turns it into `Event::PictureWanted`.
  A name that is asked is never asked again while it stays asked. An app that never answers leaves the kind's
  picture in place.
- **Answering.** `set_picture(name, width, height, pixels)`:
  - A picture no pin names is dropped, with no report: it may arrive after the pins changed.
  - Its size is checked against the kind picture of the most important pin that names it. A picture of another size
    is refused: one report names the picture, its size and the kind's size, the name becomes refused, and its pins
    keep their kind's picture.
  - Otherwise it goes into a free slot. With no free slot, the least recently drawn held picture outside the wanted
    set is forgotten and its slot reused. If every held picture is in the wanted set, the new picture is dropped and
    its name goes back to not asked.
  - A picture handed over before it is asked for is taken the same way.
- **Drawing.** A pin drawn on its own whose own picture is held draws it, in its kind picture's place. A pin of
  another kind size than its held picture draws its kind's picture. Everything else is unchanged: bubbles, order,
  slides and opacity.
- **Forgetting.** A forgotten picture's name goes back to not asked, so it is asked for again when its venue next
  shows. The least recently drawn picture is the one longest out of view, so pictures long out of view go first.
  Setting `images` or changing the scale forgets every own picture and sets every refused name back to not asked,
  since slot sizes and the screen's pictures change with them.
- **Cost.** Per frame, asking looks only at the pins the frame already finds in and near the view. The asked set
  never holds more than the names that were once in a wanted set, so tens of thousands of venues cost tens of
  thousands of small entries at most.

### Groups

Item 2, as proposed:

- Pins and bubbles crowd when they would overlap on screen. Every item has a size in points: a pin's is the larger
  side of its kind picture, and a group's is the width of its bubble with its count's digits, or the bubble's height
  if larger. Two items crowd at zoom z when their places are closer than half the sum of their sizes times 2^0.6.
  The factor is there because zoom z stays shown until the camera is 0.6 below it, where everything is that much
  closer together. The first renders of piece 0, with one distance for every item, showed three- and four-digit
  bubbles overlapping across the globe.
- One pass builds the groups for every whole zoom from 20 down to 0, on the sphere, whenever the pins or the images
  change. Each zoom groups the groups of the zoom above it, so a bubble only ever splits into its own parts. Above
  zoom 20, every pin draws on its own.
- Places are unit vectors. The distance at zoom z is the grouping distance in points, turned into an angle by the
  globe's scale at z: `512 * 2^z / 2π` points per radian.
- Neighbours are found in a 3D grid of cells one distance wide, so the date line and the poles need no special case.
- At each zoom, the items (pins at zoom 20, then the groups of the zoom above) are taken by importance, high first,
  ties by id. Each one not yet taken seeds a group and takes every untaken item that crowds it. When what it took gives its
  count another digit, it takes again with its new size, until it takes no more. The same
  pins give the same bubbles, in whatever order the app lists them.
- A group keeps its seed's place and importance, its count (the sum of its members) and its members at the zoom
  above.
- The map shows the whole zoom nearest the camera's. It changes only once the camera is 0.6 past it, so a pinch
  held near a half does not flicker.
- When the shown zoom changes, the parts of a splitting bubble slide out from its place over 0.25 s. Merging parts
  slide into their bubble's place over the same time. Each slide goes along the great circle and is projected every
  frame, so it follows the camera.
- Tapping a bubble flies the camera to the bubble's place at the zoom where it splits. The app hears only that the
  camera moved, since `plans/sdk.md` names no bubble event.

### Drawing

- Pins and bubbles draw after every map layer, ordered by importance from low to high, ties by id. The most
  important draws on top.
- A pin or a bubble whose place is beyond the horizon is not drawn and cannot be tapped.
- Every frame, the core projects the shown groups in view with `View::project`. To find them, it looks only at the
  zoom-6 cells the view covers, grown by the asking margin.
- It writes one instance buffer and draws it in one call:
  - The template is a quad of 6 vertices.
  - An instance holds its top left and size in pixels (`Float32x2`, `Float32x2`), its rectangle in its texture
    (`Uint16x4`), its opacity (`Float32`) and its texture (`Uint32`: 0 the kind atlas, 1 the own pictures). That
    makes 5 attributes and a stride of 32.
  - One bind group holds both textures and the sampler. The fragment shader reads both with `textureSampleLevel` at
    level 0 and keeps the one the instance names. That is valid outside uniform control flow, needs no storage
    buffer, and uses 2 of WebGL2's 16 texture units, so WebGL2 is fine.
  - A sprite's top left is rounded to a whole device pixel.
- One draw call keeps one importance order across kind and own pictures. A 2D array texture was weighed instead of
  two textures: its layers share one size, so the kind atlas could no longer start at 512.
- A pin draws its picture at its anchor.
- Item 3: a bubble shows its exact count, drawn from ten digit pictures the app hands over with the bubble picture.
  The bubble picture fits one digit. Each further digit widens it by that digit's width, by repeating its middle
  column of pixels. A bubble is three sprites (its left half, its middle column stretched, its right half), then one
  sprite per digit. The number is centred on the picture.

### Taps

- `pick` looks at what the last frame drew, topmost first.
- A sprite's tap area is its kind picture's rectangle, grown to at least 44 points square about its centre.
- `pick` answers with the pin's id, or with the bubble's place and the zoom where it splits, which is the first zoom
  where its group has two or more parts. Bubbles that never split say 21.

## The shared layer, `mosaic_sdk`

What every platform shares, written once.

- **Surface.** `MapView::new` takes a wgpu instance and a surface. It asks for an adapter compatible with the
  surface and the device `mosaic::device_descriptor` gives. It picks an sRGB format (the logic moves from
  `mosaic_web`) and configures Fifo and opaque. Sizes are clamped to the device's largest texture. `set_surface(None)`
  drops the surface and keeps the map, for Android in the background.
- **Frame.** `frame(now)` runs only when something changed:
  - It steps the camera move, the fling and the zoom of a double tap, and draws.
  - It gathers the ranges the map wants and the events: camera moved, taps, pictures wanted, reports.
  - It returns `true` while the map wants another display frame: a move, a fling or a slide is running, or a change
    is waiting.
- **Gestures.** The rules in `crates/mosaic_web/src/input.rs` move here unchanged, with the web's wheel and Safari
  gesture calls. One finger pans; two fingers pan, pinch and turn; the mouse turns with a modifier or the right
  button. Their distances are in points.
  - A press and release of one pointer within 0.3 s, moving less than 8 points, is a tap. A pin gives `PinTap`. A
    bubble flies the camera to its split. Otherwise, on the globe, a tap gives `MapTap`.
  - **Double tap** (item 9). A second tap on the map within 0.3 s of the first and within 24 points of it zooms in
    by one about the second tap's point, eased over 0.25 s. The first tap gives its event at once, so no tap ever
    waits; the second gives none. Taps on a pin or a bubble never make a double tap. A press stops the zoom.
  - **Fling** (item 9). When the last finger lifts after a pan, the pan's speed over its last 0.1 s carries on.
    The speed falls by a factor of 0.998 per millisecond, the rate of iOS scroll views, and the fling ends below 10
    points per second. A fling starts only from 100 points per second up. A press, `set_camera` or `fly_to` stops
    it. Pinches and turns do not fling.
- **Animated move.** `fly_to` follows van Wijk and Nuij's smooth zoom-and-pan path along the great circle. Mosaic
  picks the duration from the path's length. The move ends exactly at the target. A press or `set_camera` stops it.
  A press that stops a fly, a fling or a double tap's zoom is never a tap: it gives no `PinTap` and no `MapTap`.
- **Refusals.** A refused style, pins, images or picture become `Event::Report`, and what was there stays. The shared
  layer never panics on what an app hands over.
- **Native waiting.** `block_on` (native only, our own, as in `mosaic_cli`) for the two phone bindings.

## The platforms

Each SDK is a thin layer in its own language over `mosaic_sdk`. Each one holds:

- the view and its surface;
- the frame loop;
- the input;
- the fetching of tile bytes and of the look;
- turning images into pixels;
- the whole state the app set, replayed when the GPU becomes ready; own pictures are not kept, since the map asks
  for them again;
- handing events to the app.

Rust never calls out. After each frame, each layer drains the wanted ranges and the events. It asks for a frame after
every call.

| | iOS (`sdk/swift`) | Android (`sdk/kotlin`) | Web (`sdk/typescript`) |
| --- | --- | --- | --- |
| Builds for | iOS 18 and newer, `arm64` devices and the `arm64` simulator | Android 10 (API 29) and newer, `arm64-v8a` | Browsers with WebGPU or WebGL2 |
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
- `setPicture` turns the image into pixels at once and hands them over; the SDK keeps neither.

## The Android build

Item 7 settles Gradle; this section is the plan's layout for it. Gradle 9.9.3 runs it (item 11).

- **Two Gradle builds.** `sdk/kotlin` is a build of its own, so the AAR is made without the demo.
  `tools/demo/android` is a second build that includes the first (`includeBuild`), so one command builds the Rust
  library, the AAR and the APK. Each is a single project: no subprojects, no `buildSrc`, no version catalog.
- **Repositories.** Both `settings.gradle.kts` files name Google's Maven and Maven Central only, for plugins
  (`pluginManagement`) and for dependencies (`dependencyResolutionManagement`, with `FAIL_ON_PROJECT_REPOS`).
  Google's Maven is asked only for groups matching `com\.android.*`, `androidx.*` and `com\.google.*`. No Gradle
  Plugin Portal.
- **Plugins, pinned exactly.** `id("com.android.library") version "9.5.3"` in the SDK and
  `id("com.android.application") version "9.5.3"` in the demo, the latest stable. The plugin's Kotlin is built in,
  so neither build applies a Kotlin plugin. `id("org.jetbrains.kotlin.android") version "2.4.21" apply false` in
  both puts the latest stable Kotlin Gradle Plugin on the build's classpath in place of the older one the plugin
  brings. No other plugin.
- **No library dependencies.** The SDK and the demo use only the Android platform and the Kotlin standard library.
  No AndroidX. The AAR carries no dependency list, so an app that takes it brings its own Kotlin standard library,
  as every Kotlin app does.
- **One build.** `AGENTS.md` has no build variants, so each build turns its debug variant off
  (`androidComponents.beforeVariants`) and keeps `release` only. The Rust library is always cargo's release build.
  The demo's release is signed with `~/.android/debug.keystore` through the plugin's `debug` signing config, and is
  not minified.
- **The Rust library.** The SDK's `build.gradle.kts` holds a task class `CargoBuild` and its task `cargoBuild`. It
  runs, from the repository root, `cargo build --release -p mosaic_android --target aarch64-linux-android`, with:
  - `CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER` set to the NDK's
    `toolchains/llvm/prebuilt/darwin-x86_64/bin/aarch64-linux-android29-clang`; the NDK's directory comes from the
    plugin (`androidComponents.sdkComponents.ndkDirectory`) for `ndkVersion` 28.2.13676358, so
    `ANDROID_NDK_HOME` is not read;
  - `CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS` set to `-C link-arg=-Wl,-z,max-page-size=16384`, for 16 KB pages;
  - `cargo` from the `PATH` Gradle runs with; rustup reads `rust-toolchain.toml`.

  It copies `target/aarch64-linux-android/release/libmosaic_android.so` to `arm64-v8a/` in its output directory.
  That directory is added to the variant's `jniLibs` with `sources.jniLibs.addGeneratedSourceDirectory`. The task
  is never up to date in Gradle's eyes: cargo decides what to rebuild. No Gradle plugin for Rust.
- **The demo's assets.** Task `demoAssets` copies `world.pmtiles` and `rome.pmtiles` from `tools/viewer/tiles/`,
  `tools/venues/out/` as `venues/` and `examples/look/` as `look/` into its output directory, added with
  `sources.assets.addGeneratedSourceDirectory`. It fails naming the first missing file. `androidResources.noCompress`
  holds `pmtiles`, so the archives are stored uncompressed.
- **The demo's manifest** allows cleartext to `10.0.2.2` only, through a network security config.
- **Commands.** `gradle -p sdk/kotlin assembleRelease` writes the AAR. `gradle -p tools/demo/android
  assembleRelease` writes the APK, building the AAR on the way.
- **Downloads.** Whatever the cache lacks comes from the two repositories on the first build: the Android Gradle
  Plugin 9.5.3 and its tree, the plugin marker files, aapt2 for macOS, R8 and the Kotlin 2.4.21 compiler. Piece 4
  lists in its report what the first build downloaded.

## Proposed calls

### The core (`crates/mosaic`)

```rust
pub struct Pin {
    pub id: String,
    pub lon: f64,
    pub lat: f64,
    pub image: String,           // the kind's picture, an entry of the image set
    pub picture: Option<String>, // the venue's own picture
    pub importance: f32,
}
pub struct Image { pub width: u32, pub height: u32, pub pixels: Vec<u8>, pub anchor: [f32; 2] }
pub struct Bubble { pub image: String, pub digits: [String; 10] }
pub enum Picked { Pin(String), Bubble { lon: f64, lat: f64, zoom: f64 } }
pub enum PinError { .. }                       // names the pin id or picture name; Display for reports

impl Map {
    pub fn set_images(&mut self, images: Vec<(String, Image)>) -> Result<(), PinError>; // whole set
    pub fn set_pins(&mut self, pins: Vec<Pin>) -> Result<(), PinError>;                 // whole set
    pub fn set_bubble(&mut self, bubble: Option<Bubble>);
    pub fn set_picture(&mut self, name: &str, width: u32, height: u32, pixels: &[u8]) -> Result<(), PinError>;
    pub fn wanted(&mut self) -> Vec<String>;          // own pictures asked for since the last call
    pub fn set_scale(&mut self, scale: f32);          // device pixels per point
    pub fn pick(&self, at: [f64; 2]) -> Option<Picked>;
    pub fn render(&mut self, target: &wgpu::TextureView, now: f64);
    pub fn busy(&self) -> bool;                        // a slide is running
    pub fn reset_archive(&mut self);                   // forgets the archive; `requests` starts again
    pub fn set_border_view(&mut self, country: Option<&str>); // was `set_view`
}
// View::new(camera, width, height, scale); Report gains Pins(PinError).
```

`set_picture` returns `Ok` when the picture is held or quietly dropped, and `Err` when it is refused.

### The shared layer (`crates/mosaic_sdk`)

```rust
pub struct MapView { .. }
pub enum Event {
    PinTap(String),
    MapTap { lon: f64, lat: f64 },
    Camera(Camera),
    Report(String),
    PictureWanted(String),
}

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
    pub fn set_picture(&mut self, name: &str, width: u32, height: u32, pixels: &[u8]);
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
| `images` | All kind pictures by name, each a `PinImage` |
| `pins` | All pins, each a `Pin` |
| `bubble` | The bubble's picture and the ten digit pictures, by name, or none |
| `setPicture(name, image)` | Hands over one own picture, the platform's image, the size of its kind's picture |
| `onPinTap(id)` | A pin was tapped |
| `onMapTap(lon, lat)` | The map was tapped at a place, not on a pin or bubble |
| `onCameraMove(camera)` | After a frame that shows a new camera |
| `onPictureWanted(name)` | The map asks for an own picture; answer with `setPicture`, or never, and the kind's picture stays |
| `onReport(message)` | What went wrong; the map keeps what it had |
| `backend` (read) | What the device gave |
| `Camera(lon, lat, zoom, bearing)` | Degrees and zoom, as in the core |
| `Pin(id, lon, lat, image, picture, importance)` | `image` names an entry of `images`; `picture` names the venue's own picture, or none |
| `PinImage(image, anchorX, anchorY)` | The platform's image and its anchor |
| `Bubble(image, digits)` | `digits`: ten names, for 0 to 9 |

No call throws. Everything that goes wrong arrives through `onReport`.

### How each language spells it

| | Swift | Kotlin | TypeScript |
| --- | --- | --- | --- |
| View | `final class MapView: UIView`, `init(frame:)` | `class MapView(context: Context) : SurfaceView` | `class MapView`, `new MapView(canvas, { backend })` |
| Properties | `var tiles: URL?`, `var look: URL?`, `var borderView: String?`, `var light: Double`, `var camera: Camera`, `var images: [String: PinImage]`, `var pins: [Pin]`, `var bubble: Bubble?` | `var tiles: String?`, `var look: String?`, `var borderView: String?`, `var light: Double`, `var camera: Camera`, `var images: Map<String, PinImage>`, `var pins: List<Pin>`, `var bubble: Bubble?` | `tiles: string \| null`, `look: string \| null`, `borderView: string \| null`, `light: number`, `camera: Camera`, `images: Map<string, PinImage>`, `pins: Pin[]`, `bubble: Bubble \| null` |
| Move | `func flyTo(_ camera: Camera)` | `fun flyTo(camera: Camera)` | `flyTo(camera: Camera): void` |
| Own picture | `func setPicture(_ name: String, _ image: UIImage)` | `fun setPicture(name: String, bitmap: Bitmap)` | `setPicture(name: string, image: ImageBitmap): void` |
| Events | `var onPinTap: ((String) -> Void)?`, `onMapTap: ((Double, Double) -> Void)?`, `onCameraMove: ((Camera) -> Void)?`, `onPictureWanted: ((String) -> Void)?`, `onReport: ((String) -> Void)?` | `var onPinTap: ((String) -> Unit)?`, and the same for the others | `onPinTap: ((id: string) => void) \| null`, `onPictureWanted: ((name: string) => void) \| null`, and the same for the others |
| Backend | `var backend: String { get }` | `val backend: String` | `readonly backend: string` |
| Values | `struct Camera`, `struct Pin` (`picture: String?`), `struct PinImage { image: UIImage; anchorX, anchorY: Double }`, `struct Bubble` | `data class Camera`, `data class Pin` (`picture: String?`), `class PinImage(val bitmap: Bitmap, val anchorX: Double, val anchorY: Double)`, `data class Bubble` | `interface Camera`, `interface Pin` (`picture?: string`), `interface PinImage { image: ImageBitmap; anchorX: number; anchorY: number }`, `interface Bubble` |
| End | The view's lifetime | The view's lifetime | `destroy(): void` (the page owns the canvas) |

Swift takes its backend from the platform. Kotlin's `backend` option is set with `MapView.backend = "gles"` before
first layout. The TypeScript constructor takes an options object, as the viewer does now.

### The bindings

Item 5. Each binding is written by hand and mirrors `mosaic_sdk::MapView`, call for call. The Android binding uses
`jni-sys` and `ndk-sys` directly, the C declarations of JNI and of the NDK, already in `Cargo.lock` through wgpu's GL
backend. The workspace denies `unsafe` code; `mosaic_ios` and `mosaic_android` allow it, in their C and JNI functions
only.

Strings cross as UTF-8 with lengths. A list of strings crosses as one byte array plus an array of end offsets; an
empty string in it means none. Lists of pins and images cross as columns.

`crates/mosaic_ios/include/mosaic.h`:

```c
typedef struct MosaicView MosaicView;
typedef struct { double lon, lat, zoom, bearing; } MosaicCamera;
typedef struct { uint64_t offset, len; } MosaicRange;
typedef struct { const uint8_t *ptr; size_t len; } MosaicText;
enum { MOSAIC_PIN_TAP = 1, MOSAIC_MAP_TAP = 2, MOSAIC_CAMERA = 3, MOSAIC_REPORT = 4, MOSAIC_PICTURE_WANTED = 5 };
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
                     const uint8_t *pictures, const uint32_t *picture_ends, const float *importance);
void mosaic_set_bubble(MosaicView *view, MosaicText image, const uint8_t *digits, const uint32_t *digit_ends);
void mosaic_set_picture(MosaicView *view, MosaicText name, uint32_t width, uint32_t height,
                        const uint8_t *pixels);
void mosaic_press(MosaicView *view, uint32_t pointer, double x, double y, double now);
void mosaic_drag(MosaicView *view, uint32_t pointer, double x, double y, double now);
void mosaic_release(MosaicView *view, uint32_t pointer, double x, double y, double now);
void mosaic_cancel(MosaicView *view, uint32_t pointer);
bool mosaic_next_event(MosaicView *view, MosaicEvent *out); // text is valid until the next call on the view
MosaicText mosaic_backend(const MosaicView *view);
```

- `sizes` holds width and height pairs, `anchors` holds x and y pairs, and `pixels` holds the images one after
  another.
- An empty entry in `pictures` means the pin has no own picture.
- An empty `image` in `mosaic_set_bubble` means no bubble.
- `mosaic_press` passes `turning` as false.
- A `MOSAIC_PICTURE_WANTED` event carries the picture's name in `text`.

JNI, in `crates/mosaic_android`: `Java_mosaic_Native_<name>`, behind `internal object Native` in `sdk/kotlin`.

- The view is a `Long` handle; 0 means none.
- Types map to `ByteArray`, `IntArray`, `LongArray`, `FloatArray` and `DoubleArray`, with the same names and order
  as the C calls, written in camelCase: `setPicture(view: Long, name: ByteArray, width: Int, height: Int, pixels:
  ByteArray)`, and `setPins` with `pictures` and `pictureEnds` after `imageEnds`.
- Three calls differ:
  - `create(surface: Surface, width: Int, height: Int, scale: Float, backend: String, reason: ByteArray): Long`.
  - `setSurface(view: Long, surface: Surface?)` (Android only).
  - `requests(view: Long): LongArray`, as offset and length pairs.
- `nextEvent(view: Long, numbers: DoubleArray): ByteArray?` gives null when there is no event. Otherwise its first
  byte is the kind (as in C) and the rest is the UTF-8 text, and `numbers` gets lon, lat, zoom and bearing.

wasm, in `crates/mosaic_web`: class `MapViewCore` with the same calls in camelCase.

- `create(canvas, backend)` is async.
- Arrays cross as typed arrays; `setPicture(name, width, height, pixels: Uint8Array)`.
- `requests()` returns a `Float64Array`.
- `nextEvent()` returns `{ kind, text, lon, lat, zoom, bearing }` or `undefined`, `kind` as in C.
- Web-only calls: `press(pointer, x, y, turning, now)`, `wheel`, and `gesture`, `gestureStart` and `gestureEnd`.

## Pieces

Each piece has one owner.

- The main session edits `rust-toolchain.toml` and `.gitignore` first, as in "Shared names".
- Pieces 0, 1 and 5 run side by side against the names above.
- Pieces 2, 3 and 4 run side by side once 0 and 1 are in and the Mac setup is done.

### 0. Core pins (`crates/mosaic`, `crates/mosaic_cli`, `crates/pmtiles`)

- **Scale.** "Points and pixels": `Map::set_scale`, and `View::new` taking it. Style pixels, the 512 of a tile and
  the grouping distance are in points. Draws are in device pixels. Tile choice stays as it is, in points.
- **Pins.** Kind pictures and the atlas, own pictures, groups, slides, drawing, `pick`, `busy`, `render(now)`,
  `wanted`, `set_picture`, `reset_archive`, `Report::Pins`. The sprite pipeline goes in `gpu.rs` and
  `shader.wgsl`.
- **Rename.** `set_view` becomes `set_border_view`.
- **Old call sites.** Piece 0 makes the one-line changes `mosaic_web` needs to keep building for wasm until piece 2
  rewrites it.
- **`mosaic shot`.** `--venues` and `--scale`, with our own PNG reader over `flate2`: 8-bit RGBA and RGB, not
  interlaced, the form `make.swift` writes. It renders the settled state at time 0: it draws a frame, answers the
  wants it can from `pictures/`, and draws again. It prints how many own pictures were asked for, held and refused.
- **`kiln_pmtiles`.** Its file part builds only where Kiln runs: `cfg(any(target_os = "macos", target_os =
  "linux"))`.

### 1. The shared layer (`crates/mosaic_sdk`, workspace `Cargo.toml`)

- `MapView` as in "Proposed calls": surface, frame, gestures, taps, `fly_to`, events (with `PictureWanted`),
  `set_picture`, `backend`, `block_on`.
- The gesture rules from `crates/mosaic_web/src/input.rs`, plus the double tap and the fling.

### 2. Web (`crates/mosaic_web`, `sdk/typescript`, `tools/viewer`)

- **The binding.** `mosaic_web` becomes `MapViewCore` over `mosaic_sdk`. `input.rs`, `Viewer` and the DOM event
  wiring go, and `web-sys` keeps only what the canvas needs.
- **The SDK.** The TypeScript `MapView` does the canvas sizing, the input, `requestAnimationFrame`, fetching, image
  pixels, `setPicture` and events. `build.sh` runs cargo, `wasm-bindgen --target web` with types, and `tsc`.
- **The viewer.** It is rebuilt on the SDK: URL as in "Shared names", venues on by default, live reload of the look
  and the archive by setting `look` and `tiles` again. It answers `onPictureWanted` as "Sample venues" says. Taps,
  reports and the number of own pictures asked for show in its notes. `tools/viewer/build.sh` calls the SDK's
  build, and `pkg/` goes.

### 3. iOS (`crates/mosaic_ios`, `sdk/swift`, `tools/demo/ios`)

- **First.** A bare clear-colour frame in the simulator, which proves wgpu's Metal path there.
- **The binding.** The C interface and the header. `build.sh` builds `aarch64-apple-ios` and `aarch64-apple-ios-sim`
  with `IPHONEOS_DEPLOYMENT_TARGET=18.0`, then the XCFramework.
- **The SDK.** The Swift package and `MapView`, for iOS 18. Rendering stops in the background.
- **The demo.** Full screen, with a World and Rome switch, a day and night switch, and one line showing the last
  event. It answers `onPictureWanted` as "Sample venues" says.
  - The archives, `tools/venues/out/` and the look are copied in by a build phase. The build phase names any file
    that is missing.
  - `Info.plist` has `NSAllowsLocalNetworking` (for `serve.py`) and `CADisableMinimumFrameDurationOnPhone` (120 Hz).

### 4. Android (`crates/mosaic_android`, `sdk/kotlin`, `tools/demo/android`, workspace `Cargo.toml`)

- **First.** A bare clear-colour frame in the emulator, on Vulkan and on GL.
- **The binding.** The JNI functions. The surface comes through `ANativeWindow_fromSurface` and is released after
  the wgpu surface is dropped. It tries Vulkan and falls back to GL. wgpu's `vulkan` and `gles` features are turned
  on for Android only.
- **The build.** "The Android build": both Gradle builds, `cargoBuild` and `demoAssets`.
- **The SDK.** `MapView` and `Native`, for Android 10 and newer.
- **The demo.** The same screen as iOS, one `Activity`, answering `onPictureWanted` as "Sample venues" says.

### 5. Sample venues (`tools/venues`)

- `make.swift` and its output, as in "Sample venues", own pictures included.

## Verification

Kept to this, run once the pieces are in, failures fixed in one pass.

MOY asked on 28 November 2026 that things run headless where possible. No check opens a window on the Mac:

- The iOS simulator is booted with `xcrun simctl boot`. The Simulator app is never opened. Screenshots and taps go
  to the device directly.
- The Android emulator is started with `-no-window`, and driven and captured through `adb`. Piece 4's bare frame
  proves it still draws with Vulkan that way.
- The browser check runs in a background tab of the in-app browser.

1. **Mac.**
   - `cargo fmt --all --check`.
   - `cargo clippy --workspace --all-targets -- -D warnings`.
   - `cargo clippy -D warnings` for `mosaic_web` on `wasm32-unknown-unknown`, for `mosaic_ios` on `aarch64-apple-ios`
     and `aarch64-apple-ios-sim`, and for `mosaic_android` on `aarch64-linux-android`.
   - `cargo test --workspace`.
   - `swift tools/venues/make.swift`.
   - `sdk/swift/build.sh` and `sdk/typescript/build.sh`.
   - `gradle -p tools/demo/android assembleRelease`, which builds the AAR too.
   - `xcodebuild` of the iOS demo for the simulator.
2. **`mosaic shot`.** With the default venues, the main session looks at:
   - the world archive at zoom 1.5 from Europe and from the Pacific: bubbles with counts, nothing on the far side;
   - Rome at zooms 11, 13 and 16 at scale 2: bubbles giving way to pins;
   - Rome at zoom 16 at scale 2: restaurants with their own pictures, chain pictures, and `chain-none` and
     `chain-wrong` venues with their kind's pin; one refusal reported for `chain-wrong`;
   - Rome at zoom 13 at light 0: the pins unchanged over the night map;
   - the same view at scale 1 and at scale 3: the same map, sharper.

   The main session also times `mosaic shot` with 50,000 venues against none, and reports the difference.
3. **Browser.** One subagent opens the viewer and forces each backend once. On each it taps one pin and checks that
   the notes show its id. On WebGPU it also opens Rome at zoom 16, checks that `chain-slow` venues show their kind's
   pin and then their own within three seconds, pans away across new venues and back, and reports the notes' count
   of pictures asked for after each move. It returns one half-scale screenshot of each backend.
4. **iOS simulator.** One subagent builds and launches the demo on the iPhone 17 simulator with the bundled
   archives. It returns three screenshots: the globe with bubbles, Rome at zoom 13, and Rome at zoom 16 with own
   pictures. It taps a pin and a bubble, double-taps the map, and reports the event line and the camera. It launches
   once more with `-tiles` pointed at `serve.py`, and reports the backend.
5. **Android emulator.** One subagent does the same on the arm64 Android 36 emulator. It installs
   `demo-release.apk` with `adb`, taps with `adb shell input tap` and takes screenshots with `adb exec-out screencap
   -p`. It launches once with `tiles` pointed at `serve.py` and once with `backend` set to `gles`, and reports the
   backend each time.
6. **On the phones, by MOY.**
   - MOY signs the iOS demo with their own team in Xcode and runs it on an iPhone. MOY turns on USB debugging on the
     Android phone, and the main session installs the APK with `adb`.
   - Only a real phone shows how sharp the pins are at 3x, how smooth pans, flings, pinches and splits are, what the
     frame rate is, and how the touch feels. The simulator and the emulator draw with the Mac's GPU.

Build agents write code only: no tests, no docs, and a comment only as one line at an API boundary whose behaviour
is not clear from the code.

One Review after all six pieces returns an ordered list of issues and proposed tests. One Follow-up pass fixes the
issues and writes the tests MOY approves.

## As built

Built, reviewed and followed up on 28 November 2026, commits `812d0cb` to this one. `plans/step3-followup.md` holds
the review's fixes and what MOY decided after it. The SDK's calls (item 10) still wait for MOY's sign-off.

What differs from the sections above:

- Pins and bubbles show only from a zoom the app sets, `pinsFromZoom`, on every layer. Both demos and the viewer set
  4, so the whole globe shows none.
- Bubbles group by their own size (the "Groups" rule above). MOY stopped further work on overlap: a bubble that
  grows can still touch a neighbour, and the globe's edge still squeezes them.
- A flight takes at most 4 seconds. A press that stops a move is not a tap. A pinch never flings.
- Grouping runs once per change, in the next frame: 85 ms for 50,000 pins on the Mac.
- With no bubble picture, nothing groups.
- `mosaic_set_bubble` takes a `count` before `digits`, so the ten-digit check is made once, in Rust.
- Column decoding for pins, images and names lives once in `mosaic_sdk` (`columns.rs`).
- `compileSdk` and `targetSdk` are 37. Android binds `jni-sys` 0.3.1.
- The Android demo declares and asks for `ACCESS_LOCAL_NETWORK` when its `tiles` is an `http:` URL: Android 17
  blocks local addresses, such as the emulator's `10.0.2.2`, without it.
- The iOS demo takes no `-backend` argument.

Checked, all headless:

- Mac: `cargo fmt`, clippy on the workspace and on the wasm, iOS and Android targets, and 34 tests pass.
- `mosaic shot`: the globe with no pins, Europe at zoom 4.5 and Rome at zooms 11 to 16 with bubbles, pins and own
  pictures, at scales 1 to 3 and by night.
- Browser, WebGPU and WebGL2: Rome draws with bubbles, pins and own pictures; a pin tap gives its id; a bubble
  click flies in; a double click zooms by one; the map glides after a quick drag; the globe shows no pins.
- iOS simulator (iPhone 17, iOS 27.0), Metal: the same views by day and night, a pin tap, a bubble tap, a double
  tap, and the archive over HTTP.
- Android emulators: Android 16 on Vulkan and Android 17 on OpenGL ES. The same views, a pin tap, a bubble tap, a
  double tap, night, the archive over HTTP on both, and Home and return on both backends.

Not proven:

- Vulkan on Android 17. The API 37 emulator image's Vulkan driver reports no conformance version, so wgpu hides
  it and Mosaic falls back to OpenGL ES; forcing it crashes inside that driver. A real phone settles it.
- One launch on the Android 17 emulator drew Europe's bubbles over an empty map. It did not happen again in 13
  launches, and its cause is not known.
- A fling on the phones: `adb` swipes do not end like a finger, and the iOS pass did not fling.
- Everything only a real phone shows: sharpness at 3x, frame rate, and how touch feels.
- When Vulkan fails and OpenGL ES works, the reason Vulkan failed is not reported.
