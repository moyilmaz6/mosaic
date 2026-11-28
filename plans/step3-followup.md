# Step 3: follow-up

The one Follow-up pass for build step 3, after the review of `d4491e7..60d38f1`. It serves `plans/step3.md`; where
this file changes a rule of that plan, this file is the newer one.

## Agreed by MOY

On 28 November 2026:

- Every issue of the review is fixed, in one pass. That includes building for Android 37, since the rule is "always
  the latest stable".
- A flight of the camera takes at most 4 seconds.
- No more work on bubbles that overlap. MOY: at the whole globe "they will not see any pins", so the views where
  bubbles still overlap are not views MOY's users get. The fix that merges a grown bubble into a neighbour is not
  built, and the squeeze at the globe's edge stays.
- Pins and bubbles show only from a zoom the app sets. Below it the map draws none.
- Tests 1 and 2 below are written. The third the review proposed, on the own-picture budget, is not.

## Not asked

Chosen by the main session, not by MOY:

- With no bubble picture set, nothing groups: every pin draws on its own. As built, crowded pins merge into groups
  that are then never drawn.
- Grouping stays on the main thread, as one pass per change (fix 1).

## New: the zoom pins show from

- The app sets one number, the camera zoom from which pins and bubbles show. Below it no pin or bubble is drawn,
  none can be tapped, and no own picture is asked for.
- Crossing it fades them in or out over 0.25 s, with the opacity the slides use. `busy` is true during the fade.
- It starts at 0, so everything shows until the app sets it. A value that is not finite is refused with a report.
- Names, the same on every platform:

| Layer | Name |
| --- | --- |
| Core | `Map::set_pins_from_zoom(&mut self, zoom: f64)` |
| Shared layer | `MapView::set_pins_from_zoom(&mut self, zoom: f64)` |
| C | `void mosaic_set_pins_from_zoom(MosaicView *view, double zoom);` |
| JNI | `setPinsFromZoom(view: Long, zoom: Double)` |
| wasm | `setPinsFromZoom(zoom: number)` |
| SDK | `pinsFromZoom`: Swift `var pinsFromZoom: Double`, Kotlin `var pinsFromZoom: Double`, TypeScript `pinsFromZoom: number` |
| `mosaic shot` | `--pins-from <zoom>`, 0 when not given |
| Viewer URL | `&pins=<zoom>`, 4 when not given |
| Both phone demos | Set `pinsFromZoom = 4` |

- Each SDK replays it with the rest of the state when the GPU becomes ready.

## Fixes

Line numbers are at `60d38f1`.

1. Grouping runs once per change, not up to three times. `set_images`, `set_pins`, `set_bubble` and `set_scale`
   (`crates/mosaic/src/pins.rs:222`, `:257`, `:264`, `:271`) only mark the groups stale; the next frame rebuilds
   them once. The missing-image and missing-bubble reports are raised there too, once per rebuild.
2. The Kotlin SDK keeps every call on the main thread (`sdk/kotlin/.../MapView.kt`, against
   `crates/mosaic_android/src/lib.rs:201-204`). A call from another thread reports through `onReport` and does
   nothing, or returns the stored value. No call throws.
3. Swift refuses the whole image set when one image cannot be turned into pixels
   (`sdk/swift/Sources/Mosaic/MapView.swift:350-355`), as Kotlin and TypeScript do.
4. Pins near the poles draw. When the grown view shows the north or the south pole, `Pins::frame`
   (`pins.rs:355-360`) adds all 64 cells of row 0 or row 63.
5. No bubble picture, no grouping, as under "Not asked" (`pins.rs:489`, `crates/mosaic/src/groups.rs:98-103`).
6. A pinch never flings (`crates/mosaic_sdk/src/input.rs:81-84`, `:124`): a gesture that ever had two pointers
   down gives no fling when its last finger lifts.
7. The map, and with it the GPU error handler, exists before the surface is configured
   (`crates/mosaic_sdk/src/lib.rs:89-91`).
8. A lost surface is reconfigured once. Lost again on the next frame, it is dropped with one report,
   `surface: lost` (`lib.rs:387-391`). Android attaches a new one in `surfaceCreated`.
9. Reports and wanted pictures are gathered before `frame` returns early, and each draw asks for exactly one more
   frame, which draws nothing and only gathers (`lib.rs:172-181`). A GPU error from the last frame then surfaces.
10. Wheel page mode scrolls by the canvas's height in points; line mode stays 16, pixel mode 1
    (`sdk/typescript/src/mosaic.ts:522`).
11. One rule for a failed tile range on all three SDKs: the first failure after each `tiles` change is reported,
    later ones retry silently (`MapView.swift:276-284`, `MapView.kt:280`, `mosaic.ts:364`).
12. The iOS display link is paused whenever the view has no window (`MapView.swift:114-117`).
13. Gradle downloads nothing from a third host: `android.builder.sdkDownload=false` in a `gradle.properties` in
    `sdk/kotlin` and in `tools/demo/android`.
14. The C header states, in one line per function that takes a pointer, how many bytes or items must be readable
    (`crates/mosaic_ios/include/mosaic.h`). The binding's safety note points at it.
15. `compileSdk` and `targetSdk` are 37 (`sdk/kotlin/build.gradle.kts:12`, `tools/demo/android/build.gradle.kts:8`,
    `:13`). `minSdk` stays 29. If the pinned plugin refuses 37, report it; do not change a version.
16. The iOS demo takes no `-backend` argument (`tools/demo/ios/MosaicDemo/DemoController.swift:77-78`), and the
    row in `plans/step3.md` "Shared names" loses it.
17. A flight takes at most 4 seconds: a longer path moves faster (`crates/mosaic_sdk/src/motion.rs:88-90`).
18. The TypeScript SDK puts back the canvas's own `touch-action` in `destroy()` (`mosaic.ts:95`, `:212`).
19. The web follows a change of `devicePixelRatio` that comes with no resize, such as a move to another monitor
    (`mosaic.ts:557`).
20. The three SDKs behave one way:
    - An app's event handler is never wrapped: each SDK asks for the next frame before it hands out events, and
      catches nothing. The TypeScript catch goes.
    - Creating the map is tried again on the next size change, on all three. A failure is reported with the prefix
      `map: `.
    - With no `onReport` set, a report is logged: `os_log`, `Log.w`, `console.warn`.
    - `Pin.picture` is optional with no value by default, on all three.
    - A bubble without ten digit names is refused by the core, with the core's message, on all three.
    - Both phone demos start at the same cameras, world `12.5, 42, 1.5, 0` and Rome `12.4964, 41.9028, 13, 0`, and
      their event line reads `<backend> · <last tap or report>`. Every event is still printed to the log.
21. Clean-ups:
    - Turning columns into pins, images and names is written once, safely, in `mosaic_sdk`
      (`pins_from_columns`, `images_from_columns`, `split`), with one validation. The three bindings only turn
      pointers and arrays into slices. The event kind numbers 1 to 5 live once, in `mosaic_sdk`.
    - `points()` and the smoothstep easing each exist once (`crates/mosaic/src/camera.rs` and
      `crates/mosaic_sdk/src/lib.rs:452`; `pins.rs:347` and `motion.rs:181`).
    - Comments go where they are not one line at an API boundary whose behaviour is not clear from the code:
      `groups.rs`, `pictures.rs`, `pins.rs:323`, `gpu.rs` (`Sprite`, `set_atlas`, `write_own`), `input.rs:37`,
      `Source.kt:21`, `MapView.swift:438`, `mosaic.ts:315` and `:561`, the Gradle task comments.
    - Android binds one `jni-sys`, 0.3.1, the one `ndk-sys` uses, so the cast between two `JNIEnv` types goes
      (`crates/mosaic_android/src/lib.rs:47`, workspace `Cargo.toml`). No package enters `Cargo.lock`.
    - `plans/step3.md` "Shared names" gains `/sdk/swift/.build/` in its `.gitignore` row.

## Tests

Each carries one line saying why it exists.

1. `columns_refuse_bad_input_without_panicking` (`crates/mosaic_sdk`): these functions are the memory-safety
   contract at the Swift and Kotlin boundaries. Ends out of order, an end past the bytes, trailing bytes, a
   `width * height * 4` that overflows, short pixels, counts that do not match: each is refused, none panics.
2. `groups_ignore_listing_order_and_hold_every_pin_once` (`crates/mosaic/src/groups.rs`): the plan states both as
   strict contracts. The same pins in two orders give the same groups, and at every zoom from 0 to 21 the counts
   sum to the number of pins.

## Verification

Run once, after the fixes are in. Failures are fixed in one pass before anything runs again. Everything is
headless, as `plans/step3.md` "Verification" says.

- Mac, by the Follow-up agent: `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`;
  clippy with `-D warnings` for `mosaic_web` and `mosaic_sdk` on `wasm32-unknown-unknown`, `mosaic_ios` on both
  iOS targets and `mosaic_android` on `aarch64-linux-android`; `cargo test --workspace`; `sdk/typescript/build.sh`
  and `tools/viewer/build.sh`; `sdk/swift/build.sh` and `xcodebuild` of the iOS demo for the simulator;
  `gradle -p tools/demo/android assembleRelease`.
- Then, by the main session and one subagent per platform: steps 2 to 5 of `plans/step3.md` "Verification", with
  two changes. The globe at zoom 1.5 shows no pin and no bubble, and pins and bubbles appear from zoom 4. The
  Android pass runs on an Android 37 emulator made from the image already installed.
