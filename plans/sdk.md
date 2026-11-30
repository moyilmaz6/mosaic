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
5. **What comes out:** a pin was tapped, the map was tapped at a place, the camera moved, the map wants a venue's
   own picture, something went wrong, and which graphics system the device gave.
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
- Lines and polygons are out: routes are routing.

Not decided yet: the exact calls and names, whether a marker has a heading, whether the app hears a marker tapped,
and how markers meet labels and accessibility (#30).

## Exact calls

Signed off by MOY on 28 November 2026 as built in step 3, on the web, the iOS simulator and the Android emulator.
The names are the same in Swift, Kotlin and TypeScript. Each language's types are in its SDK:
`sdk/swift/Sources/Mosaic`, `sdk/kotlin/src/main/kotlin/mosaic` and `sdk/typescript/src/mosaic.ts`. `languages` and a pin's `title` were signed off by MOY on 28 November 2026 as built in step 4
("Yes, you can."), on the web, the iOS simulator and the Android emulators.

The map is `MapView`, a view the app places on screen.

| The app sets | Meaning |
| --- | --- |
| `tiles` | Where the archive is. Setting it, even to the same place, starts the archive again |
| `look` | The look folder. Setting it, even to the same place, loads it again |
| `light` | 0 is night, 1 is day |
| `borderView` | A country code, or none: every disputed border drawn as disputed |
| `languages` | The language order, most preferred first, as the platform's language tags. It starts empty: every label shows its local name |
| `camera` | Read it; setting it moves at once |
| `flyTo(camera)` | The animated move to a place, at most 4 seconds |
| `pins` | All pins, each a `Pin` |
| `images` | All kind pictures, the bubble's and its digits', each a `PinImage`, by name |
| `bubble` | The bubble's image and the ten digit images, by name, or none: then nothing groups |
| `pinsFromZoom` | The zoom from which pins and bubbles show. It starts at 0 |
| `setPicture(name, image)` | Hands over one venue's own picture, when the map asked for it |

| The app hears | When |
| --- | --- |
| `onPinTap(id)` | A pin was tapped |
| `onMapTap(lon, lat)` | The map was tapped at a place, not on a pin or a bubble |
| `onCameraMove(camera)` | After a frame that shows a new camera |
| `onPictureWanted(name)` | The map wants a venue's own picture |
| `onReport(message)` | Something went wrong; the map keeps what it had |
| `backend` (read) | Which graphics system the device gave: `metal`, `vulkan`, `gles`, `webgpu` or `webgl2` |

| Value | Holds |
| --- | --- |
| `Camera` | `lon`, `lat`, `zoom`, `bearing`, `tilt` (degrees from straight down, 0 when not given) |
| `Pin` | `id`, `lon`, `lat`, `image` (its kind's picture), `picture` (its own, optional), `title` (the venue's name, optional), `importance` |
| `PinImage` | The platform's image and its anchor, `anchorX` and `anchorY` |
| `Bubble` | `image` and `digits`, ten names for 0 to 9 |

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
