# The SDK surface

Status: accepted by MOY (decision 32); reviewed with the other contracts once all are drafted. Governs: the SDK surface contract (the one Rust API and its
three SDKs), the tile door, and the byte source each platform supplies. Depends on: the board, `pipeline.md`,
`mosaic.md`, `tessera.md`, `style.md`, `assets.md`. Not covered: binding mechanics (`mosaic_ffi`, `mosaic_web`),
default values and budgets (`numbers.md`).

Normative once accepted. Every name here is the name in all three SDKs, cased the language's way (`set_pins` in Rust,
`setPins` in Swift, Kotlin and TypeScript).

## K1. One shape

- One Rust API, the `Map` in the `mosaic` crate, carried into Swift, Kotlin and TypeScript. The SDKs add only what a
  platform forces: the host view, the byte source, delivering events on the app's thread.
- The app states what it wants; the engine works out the difference. Every setter takes a full statement, never a
  patch: the whole pin list, the whole settings, the whole language order.
- Everything is valid from the moment the map is created. There are no ready states and no call order.
- No call blocks and every call is safe from any thread. Work happens on the engine's threads; results come back as
  events.
- The engine calls app code only through the provider and the event stream.
- No search call: search is the app's.

## K2. The map

| Call | Does |
| --- | --- |
| `Map::new(host, settings, style)` | Creates a map drawing into a host view, with its first style. Draws space and an empty globe in that style until data arrives (decision 37) |
| `close()` | Stops cleanly, even mid-work; every later call is ignored |

An app may create several maps. Each is independent, with its own caches.

## K3. The host view

One per platform, owned by its SDK: `MosaicView` on iOS (a `UIView` over a Metal layer), on Android (a `SurfaceView`),
and on the web (a `<canvas>` handed to the engine's worker as an `OffscreenCanvas`).

- Owns the drawing surface and its size and scale.
- Forwards raw touches and display ticks, nothing interpreted: gestures live in the engine.
- Follows the platform lifecycle itself: the app forwards no lifecycle calls. In the background, drawing stops and the
  engine sheds caches.
- Gives the platform's screen reader the pins on screen.

## K4. State setters

Each replaces the whole of what it sets.

| Setter | Takes |
| --- | --- |
| `set_tiles(source)` | A tile source: `Source::location(text)`, a file path or URL of an archive, or `Source::provider(p)`, an app's byte reader (K8) |
| `set_bundle(source)` | The asset bundle, the same way |
| `set_style(document)` | A new style document's text. Each call is a new revision (`style.md` S8) |
| `set_languages(list)` | Language order, most preferred first |
| `set_pins(list)` | Every pin: id, position, image id, optional label, priority |
| `set_pin_images(list)` | Every pin image: id, RGBA pixels, scale. Bubble images are pin images too |
| `set_selection(id or none)` | The one selected pin |
| `set_border_view(country or none)` | Whose view of disputed borders to show; none is the tileset's default |
| `set_settings(settings)` | Frame-rate cap, memory budget, effect level, daylight (0 night to 1 day, set by the app), tilt and zoom limits, camera bounds, gestures on, ground flat |

## K5. The camera

| Call | Does |
| --- | --- |
| `camera()` | The camera now: point, distance, heading, tilt |
| `set_camera(camera, motion)` | Moves there, `Motion::instant` or `Motion::animated(seconds)`; beyond the limits it is clamped |
| `stop_motion()` | Stops any animation or momentum |

Distance and zoom are one scale: zoom z is the distance at which a zoom-z tile under the camera, viewed straight
down, spans 512 points across. Zoom limits are given in zoom.

The camera is the single truth: gestures and calls move the same camera, and a touch interrupts any motion.

## K6. Queries

| Call | Answers |
| --- | --- |
| `to_screen(place)` | Where a place on the raised ground is on screen, or none when hidden |
| `to_place(point)` | The place on the raised ground under a screen point, or none in space |
| `capabilities()` | The GPU backend, the effect levels it can run, the recommended level |
| `credits()` | The credit texts of the tileset's sources; the app shows them |

## K7. Events

One ordered stream, delivered on the app's thread.

| Event | Carries |
| --- | --- |
| `pin_tapped` | Pin id |
| `bubble_tapped` | The pin ids inside it |
| `map_tapped` | The place on the raised ground |
| `camera_changed` | The camera, at most once a frame |
| `camera_settled` | The camera, once motion ends |
| `selected_position` | The selected pin's screen position, every frame it moves |
| `pins_on_screen` | Ids and screen positions, for screen readers |
| `error` | Kind and a clear message (K10) |

## K8. The tile door

Decisions 29 and 30. One crate, `door`, under all three SDKs and outside Mosaic's engine: it depends on `tessera` and
`bundle`, never on `mosaic_core`. The `Map` joins the door to the engine's tile source.

- **Archive.** PMTiles, read by our own code: its header, directories and the manifest, then tiles by range.
- **Bundle.** Reads the bundle's index, then parts by name: one script's font, one model, one piece of artwork.
- **Cache.** In memory only, inside the memory budget the engine accounts. A part or tile dropped can be read again.
  Persistence across launches is the platform's own HTTP cache behind the byte source.
- **Requests.** Ordered by the engine's priority, what is on screen first; cancelled when no longer wanted; repeated
  requests for the same bytes are joined.
- **Provider** (decision 38). An app that holds its data its own way implements the byte source's shape (K9):
  `read(location, offset, length) -> bytes or error`, with `cancel`, serving the bytes of a PMTiles archive or a
  bundle. The door reads it exactly like a file or URL. A failure is a provider error.
- The door never opens a file or a socket: every byte comes from the byte source or the provider.

## K9. The byte source

Each SDK supplies one, using the platform's own file and network stack; the app never sees it.

- `read(location, offset, length) -> bytes or error`, asynchronous, with `cancel`.
- Locations are file paths or URLs; the byte source decides which stack serves each.
- No HTTP or TLS in Rust. On the web the byte source is `fetch` with range requests.
- The engine never reads a clock: daylight comes from the app, so replay stays exact.

## K10. Errors

- Every error is an event with a kind and a clear message; the engine never crashes the app.
- Kinds: tileset refused (version or digest), tile invalid, bundle refused, part missing, style invalid, provider
  failed, byte source failed, GPU lost.
- The same cause is reported once, not every frame.
- A refused tileset, bundle or style leaves the working one in place.

## K11. Versions

- The surface freezes as version 1 at the end of stage 7. Until then there is no backwards compatibility.
- After the freeze it grows only within a major version; removing or renaming anything is a new major version.

## K12. Proof

- A surface snapshot shows any change as a difference in all three SDKs.
- One sample app per platform, using only the public surface.
- A background-and-foreground cycling test.
- One scripted session produces the same events everywhere.
