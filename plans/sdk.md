# The SDK

What an app says to the map and what it hears back. Written with MOY on 27 November 2026; every part here was agreed
by MOY before it was written. A part that is not here is not designed: it goes to MOY as a question and is never
assumed. `plans/mosaic.md` is the north star this file serves.

## Rules

1. **One shape, three languages.** Swift, Kotlin and TypeScript use the same names and differ only where a language
   forces it.
2. **The app states what it wants, whole.** It says "here are all my pins" or "here is my language order", and
   Mosaic works out what changed. The app keeps no add-and-remove bookkeeping. The one exception is a venue's own
   picture: the map asks for it when it is needed, and the app hands over that one picture.
3. **Nothing to wait for.** A map is usable from the moment it exists and draws what it has.
4. **What goes in:** where the tiles are, the look (`plans/look.md`), the config (border view, day or night, the
   zoom pins show from), the pins with their images, the markers, and the language order.
5. **What comes out:** a pin or a marker was tapped, the map was tapped at a place, the camera moved, the map wants
   a venue's own picture, something went wrong, which graphics system the device gave, and the archive's credits.
6. **The camera can be read and set,** including an animated move to a place.
7. **The Rust core never talks to the network.** Each platform's SDK fetches bytes with the platform's own
   networking and hands them over. No networking library enters the Rust code.

It is display only: no search, no routing, and nothing about what is under a point beyond the place.

## Pins

- The app supplies every pin: where it is, its image and its importance.
- A pin may carry its venue's name. The map draws it under the pin from the zoom the look sets.
- Pin images come from the app at runtime. They are not part of the look.
- A pin's image is the picture of its kind, such as a cafe or a bar. A venue may also name its own picture. The map
  asks the app for it when that venue is about to show as its own pin, and draws the kind's picture until it
  arrives.

## Crowded pins

Mosaic groups pins that crowd together into count bubbles.

- A bubble shows how many venues it stands for, so every venue is counted on screen wherever pins show.
- Pins and bubbles show only from a zoom the app sets. Below it the map draws none.
- Bubbles split and merge smoothly as the camera zooms.
- The app sends its pins once. It supplies each pin's importance, the bubble's image and the ten digit images its
  count is drawn with.
- It is one behaviour, built once in Mosaic, the same on every platform.

## Markers

Decided by MOY on 30 November 2026, from issues #28 and #29: "I do want to let people still be able to see where
they are whether as a 3D asset or as a "circle" or whatever image we want", and "Yes, one set".

- Markers are the app's own few things on the map, such as where the person is. They are one set, apart from the
  venue pins.
- A marker never groups into a bubble. Markers draw above pins and bubbles.
- The app states all its markers whole, as it does its pins (rule 2), as often as they move.
- A marker is an image, a 3D model or a circle.
  - An image is the platform's image, as in `PinImage`. Each platform turns SVG and vector images into it; the core
    reads no SVG.
  - A model is a binary glTF file, read and lit as the look's models are (`plans/look.md`).
  - A circle has a centre and a radius in metres, a fill colour, an outline colour and an outline width in points.
    It draws above the ground and below pins and labels, and follows tilt and the globe.
- Size: a circle is always in metres. An image or a model is in points, the same size on screen at every zoom, or
  in metres, true to scale; points unless the app says otherwise. MOY: "Both as you proposed".
- Movement: when the app states a marker in a new place, the marker either glides there in a short time on one
  curve fixed in Mosaic, or jumps there at once. The app chooses per marker. MOY: "we should support glide and jump
  both!"
- A marker has a heading, in degrees clockwise from north, that turns its image or model. It glides or jumps as the
  place does.
- The app hears a marker tapped, with its id.
- Labels under a marker give way, as they do under a pin.
- Lines and polygons are out: routes are routing.
- Model markers have no cap. Decided by MOY on 8 December 2026, asked whether to lift the cap of 256 on the app's
  model markers: "yes, we can raise the limit on it too".

## Decided on 30 November 2026

MOY accepted these from the open issues, each as proposed ("Accept all", "Add a kind", "Duration only", "Archive
carries them"). Their exact calls are signed off as built, like the table below.

- **Visible region (#24).** The camera event carries a lon/lat box that covers what is on screen, and says when the
  view shows the whole globe or a pole. A separate read-only call turns a screen point into a place and back, with
  the camera Mosaic draws with.
- **Cause and settle (#25).** One camera event says why the camera moved, the person or the app, and whether the move
  has settled, glide included.
- **Gesture switches (#26).** `MapView` config: all gestures on or off, rotation on or off, tilt on or off. With
  rotation or tilt off, two fingers still pan and pinch, and bearing or tilt stays 0. The app can always set the
  camera. Defaults are today's behaviour.
- **Camera limits (#27).** A least and a most zoom, and a lon/lat box the camera's centre may not leave. A camera set
  beyond them is clamped and the app hears the clamped camera.
- **Timed moves (#31).** The animated move takes a duration, at most 4 seconds; 0 moves at once and stops any glide or
  move in flight. Pins have no entrance animation.
- **Fit a box (#32).** A call with no side effect returns the camera that shows a lon/lat box or a set of points
  inside the view, with padding in points. It keeps the current bearing and tilt unless the app gives others.
- **Accessibility (#30).** Every SDK exposes each pin, bubble and marker on screen as an accessible element: a label
  from its title or one the app gives, an id the app gives that platform tests can find, and an activate action that
  taps it. A bubble reads its count. There is no cap: what is on screen is the bound. On the web they are real DOM
  buttons reachable by keyboard. The map has a label the app sets. MOY: "we need complete accessibility across all
  SDKs so that I can automate testing!"
- **Reports (#38).** The core has one error style: it reports, and no setter returns an error. `onReport` carries a
  kind as well as the message, so an app tells a tile failure from a bad pin without reading text.
- **Credits (#33).** The app hears the archive's credits, read-only, and shows them as it likes (`plans/tessera.md`).
- **Replies carry a generation (#35).** The core gives each ask a generation and drops a reply from an older one. The
  SDKs keep no counters of their own.
- **A lost GPU device (#36).** The map recovers by building its core again from what the app has set, as when a view
  comes back to the window. The app hears a report.
- **Ranges (#37).** A server that answers a range with the whole file is refused with a report. Every range after the
  first is asked with `If-Range`, so an archive replaced on the server is never read as a mix of two.
- **The event wire (#39).** The device-font ask is its own typed call. Pin and marker ids refuse control characters,
  as titles do.

## Answers of 30 November 2026

The questions the stacked PRs #40 to #46 raised. MOY: "handle all of this with your recommendations".

- Report kinds are the nine in the table below. Kotlin writes enum values in capitals, as its language does.
- An archive replaced on the server starts again by itself, and the app hears a report. The archive's host must send
  a strong ETag; `Last-Modified` never stands in, and an archive without an ETag is refused with a report. On the
  web the host must also allow `If-Range` and `Range` in CORS and expose `ETag`.
- After a lost GPU device the map rebuilds after a wait that doubles from one second. After three losses within a
  minute it stops and reports; setting `tiles` or `look` again, or the view coming back to the window, tries again.
- With `interactive` off, taps on pins, bubbles, markers and the map still reach the app; only the camera ignores
  the person.
- `placeAt`, `pointOf` and `cameraFor` answer as soon as the view has a size, whether or not the GPU is ready.
- `cameraFor` keeps every place inside the view less its padding, even when tilt makes the fit lopsided.
- An image or model marker sized in metres lies on the ground and tilts with it; one in points faces the screen.
- A circle's colours are the platform's colour type: `UIColor` in Swift, a colour `Int` in Kotlin, a CSS colour
  string in TypeScript. Outlines keep their alpha, as fills do.
- Markers jump unless they glide; a glide lasts one second.
- Model markers draw once a look has loaded. Circles do not push labels away; image and model markers do.
- Accessibility: tests find a pin or marker by its `id`, and a bubble by `bubble-` and the `id` of its most important
  pin. A bubble reads the app's `accessibilityLabel` on `bubble`, with `{count}` replaced by its count, else the
  count. An element with no label reads its kind's image name. Assistive technology reaches markers first, then pins
  and bubbles by importance, the same on every platform.
- Credits (`plans/tessera.md`): Overture's credit names OpenStreetMap contributors; the elevation credit names the
  sources Terrain Tiles asks to be named; Natural Earth's is "Made with Natural Earth". A credit for a source the
  profile never reads is refused, and so is a credit link that is not https. A bake credits only the datasets its
  store holds, and Kiln writes the manifest only through its checked path.

## Exact calls

Signed off by MOY on 28 November 2026 as built in step 3, on the web, the iOS simulator and the Android emulator.
The names are the same in Swift, Kotlin and TypeScript. Each language's types are in its SDK:
`sdk/swift/Sources/Mosaic`, `sdk/kotlin/src/main/kotlin/mosaic` and `sdk/typescript/src/mosaic.ts`. `languages` and a pin's `title` were signed off by MOY on 28 November 2026 as built in step 4
("Yes, you can."), on the web, the iOS simulator and the Android emulators.

The map is `MapView`, a view the app places on screen.

| The app sets | Meaning |
| --- | --- |
| `tiles` | Where the tiles are. Setting it, even to the same place, starts them again. A URL ending in `/` is a tile set: the map reads `manifest.json` (the archive's metadata with a top-level `max_zoom`) and each tile at `<z>/<x>/<y>` under it, and a tile the host answers 404 is empty. Any other URL is an archive; its host sends a strong ETag, and an archive replaced on the server starts again by itself |
| `look` | The look folder. Setting it, even to the same place, loads it again |
| `light` | 0 is night, 1 is day |
| `borderView` | A country code, or none: every disputed border drawn as disputed |
| `languages` | The language order, most preferred first, as the platform's language tags. It starts empty: every label shows its local name |
| `camera` | Read it; setting it moves at once |
| `flyTo(camera, duration)` | The animated move to a place. `duration` in seconds, at most 4; 0 moves at once and stops any move; none takes a time from the distance |
| `interactive`, `rotates`, `tilts` | Gestures on or off; turning by gesture; tilting by gesture. All start on. With `interactive` off the camera ignores the person; taps on pins, bubbles, markers and the map still reach the app |
| `minZoom`, `maxZoom`, `cameraBounds` | The least and most zoom (0 and 22 to start), and a `Bounds` the camera's centre may not leave, or none. A camera beyond them is clamped |
| `placeAt(x, y)` | The `Place` at a point on screen, in points from the top left, or none off the globe. It answers once the view has a size, GPU or not |
| `pointOf(lon, lat)` | The `ScreenPoint` of a place, in points, or none out of sight. It answers once the view has a size, GPU or not |
| `cameraFor(bounds or places, padding, bearing, tilt)` | The `Camera` that shows a `Bounds` or a list of `Place` inside the view less `padding`, at the current bearing and tilt unless given, even when tilt makes the fit lopsided. It moves nothing, and answers once the view has a size, GPU or not |
| `pins` | All pins, each a `Pin` |
| `images` | All kind pictures, the bubble's and its digits', each a `PinImage`, by name |
| `bubble` | The bubble's image and the ten digit images, by name, or none: then nothing groups |
| `markers` | All markers, each a `Marker` |
| `models` | The markers' binary glTF files, by name |
| `pinsFromZoom` | The zoom from which pins and bubbles show. It starts at 0 |
| `placedShadowsFrom` | The zoom, as seen at a placed model (a tree), from which it casts its shadow and soft shade; unset, the look's `shadows_from`. 0: always; 24: never. A value outside 0 to 24 is reported (kind `map`) and the one before kept |
| `raisedTriangleLimit` | The most triangles a frame draws of the tiles' raised layers; over it, far trees drop first. It starts at 2,000,000 |
| `accessibilityLabel` | What assistive technology reads for the map as a whole. Each pin, bubble and marker on screen is an accessible button: it reads its `accessibilityLabel`, else a pin's `title`, else its kind's image name (a circle: its `id`); a bubble reads `bubble`'s `accessibilityLabel` with `{count}` replaced by its count, else the count. Tests find a pin or marker by its `id`, and a bubble by `bubble-` and the `id` of its most important pin (`accessibilityIdentifier` on iOS, the view id on Android, `data-testid` on the web); activating it taps it. Markers come first, then pins and bubbles by importance. On the web they are real buttons, reachable by keyboard |
| `setPicture(name, image)` | Hands over one venue's own picture, when the map asked for it |

| The app hears | When |
| --- | --- |
| `onPinTap(id)` | A pin was tapped |
| `onMarkerTap(id)` | A marker was tapped |
| `onMapTap(lon, lat)` | The map was tapped at a place, not on a pin, a bubble or a marker |
| `onCameraMove(move)` | After a frame that shows a new camera, and once more when the move settles; `move` is a `CameraMove` |
| `onPictureWanted(name)` | The map wants a venue's own picture |
| `onReport(kind, message)` | Something went wrong; the map keeps what it had. `kind` is a `ReportKind` |
| `onCredits(credits)` | The archive's credits arrived or changed |
| `credits` (read) | The archive's credits, each a `Credit`, one per source its bake used; empty until the archive's manifest arrives |
| `backend` (read) | Which graphics system the device gave: `metal`, `vulkan`, `gles`, `webgpu` or `webgl2` |

| Value | Holds |
| --- | --- |
| `Camera` | `lon`, `lat`, `zoom`, `bearing`, `tilt` (degrees from straight down, 0 when not given) |
| `Pin` | `id`, `lon`, `lat`, `image` (its kind's picture), `picture` (its own, optional), `title` (the venue's name, optional), `importance`, `accessibilityLabel` (optional) |
| `PinImage` | The platform's image and its anchor, `anchorX` and `anchorY` |
| `Bubble` | `image` and `digits`, ten names for 0 to 9, and `accessibilityLabel` (optional, `{count}` is its count) |
| `Marker` | `id`, `lon`, `lat`, `shape` (a `MarkerShape`), `size` (an image's width or a model's widest side in `unit`; none: its own size), `unit` (a `MarkerUnit`, points to start), `heading` (degrees clockwise from north, 0 to start), `glides` (a new place is reached in a one-second glide, or at once; at once to start), `accessibilityLabel` (optional) |
| `MarkerShape` | `image` (a name in `images`), `model` (a name in `models`) or `circle` (`radius` in metres, `fill` and `outline` as the platform's colour, alpha kept: `UIColor`, a colour `Int`, a CSS colour string; `outlineWidth` in points) |
| `MarkerUnit` | `points` (an image or model faces the screen) or `metres` (it lies on the ground and tilts with it); in Kotlin in capitals |
| `CameraMove` | `camera`, `region` (a `Region`), `cause` (a `Cause`) and `settled` (the move has stopped, glide included) |
| `Region` | `bounds`, a `Bounds` covering what is on screen, and `whole`, true when the whole globe shows. A pole in view reaches ±90 all round |
| `Bounds` | `west`, `south`, `east`, `north` in degrees; `west` past `east` crosses the date line |
| `Cause` | `person` or `app` (in Kotlin in capitals) |
| `Place` | `lon`, `lat` |
| `ScreenPoint` | `x`, `y` in points |
| `Padding` | `top`, `left`, `bottom`, `right` in points |
| `Credit` | `text` and `link` (https) |
| `ReportKind` | What a report is about: `tiles`, `look`, `view`, `languages`, `camera`, `pins`, `markers`, `gpu` or `map` (in Kotlin in capitals) |

- No call throws. Everything that goes wrong arrives through `onReport`.
- Tapping a bubble flies the camera to where it splits. The app hears only that the camera moved.
- One finger pans, two fingers pan, pinch and turn, a quick drag keeps the map gliding, and a double tap zooms in
  by one.
- Two fingers dragged up or down together tilt. On the web a drag with the right button, or with a modifier key held, turns and tilts.
  Signed off by MOY on 28 November 2026 as built in step 5 ("Yes, you can"), with `tilt`.
- The most tilt grows with zoom: none up to zoom 4, 40 degrees at zoom 10, 60 from zoom 16. A camera set beyond
  it is clamped, and the app hears the clamped camera. The curve is the main session's choice, shown to MOY.
- A size the app or the style gives is in points, the same on every screen.
- The SDKs are built for iOS 18 and Android 10 and newer.
- The SDK fetches the look's fonts, icons and models and reads the device's fonts itself, when the map asks. The app
  hears nothing of it, except a report when one cannot be read.

## Production

Decided by MOY on 30 November 2026: "We want one way of everything ... clean, proper, production ready setup that
anybody can use as a reliable dependency."

- One lifecycle in all three: a hidden or detached map pauses and keeps what it has; `destroy()` frees it. On iOS
  the map also frees itself when it is released. MOY chose "Pause + destroy()".
- No backend choice in the SDKs: the map takes the best the device has. MOY chose "Remove it".
- Android ships for arm64 by default; the ABI list is a build setting. MOY: "emulator on my mac is fine with arm
  ... Can we just make it a config?"
- Each SDK builds into a complete package from one command; publishing comes later. MOY chose "Make buildable,
  publish later".
