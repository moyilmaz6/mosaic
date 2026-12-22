#ifndef MOSAIC_H
#define MOSAIC_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct MosaicView MosaicView;
typedef struct { double lon, lat, zoom, bearing, tilt; } MosaicCamera;
typedef struct { uint64_t offset, len; } MosaicRange;
// Degrees; `west` past `east` crosses the date line.
typedef struct { double west, south, east, north; } MosaicBounds;
typedef struct { const uint8_t *ptr; size_t len; } MosaicText;
// What a view shows with no map yet: camera, limits (`bounds` only when `bounded`), size in device pixels, scale per point, and `feel_len` numbers of the feel as `mosaic_set_feel` takes them.
typedef struct {
    MosaicCamera camera;
    double min_zoom, max_zoom;
    MosaicBounds bounds;
    bool bounded;
    uint32_t width, height;
    float scale;
    const double *feel;
    size_t feel_len;
} MosaicSight;
// `range` holds only when `ranged`; `fresh`: revalidate with the server; `if_range`: the If-Range header, or none.
typedef struct { uint64_t id; MosaicText url; MosaicRange range; bool ranged; bool fresh; MosaicText if_range; } MosaicFetch;
enum { MOSAIC_PIN_TAP = 1, MOSAIC_MAP_TAP = 2, MOSAIC_CAMERA = 3, MOSAIC_REPORT = 4, MOSAIC_PICTURE_WANTED = 5 };
enum { MOSAIC_LOST = 6, MOSAIC_MARKER_TAP = 7 };
// `numbers`: a map tap's lon, lat; a camera's lon, lat, zoom, bearing, tilt, west, south, east, north, flags (1 globe, 2 app, 4 settled).
typedef struct { uint32_t kind; MosaicText text; MosaicText detail; double numbers[10]; } MosaicEvent;
// `script` is an ISO 15924 code; `language` a language tag, or none (NULL `ptr`); `sample` text the font must draw.
typedef struct {
    uint64_t id;
    MosaicText script;
    MosaicText language;
    MosaicText sample;
    uint16_t weight;
    bool italic;
} MosaicDeviceFontAsk;
// `kind` 0 pin, 1 bubble, 2 marker; `id` is `bubble-` plus its top pin's for a bubble; `rect` in points; a bubble's `count`, opening `lon`, `lat`, `zoom`.
typedef struct {
    uint32_t kind;
    MosaicText id;
    MosaicText label;
    double rect[4];
    uint32_t count;
    double lon, lat, zoom;
} MosaicAccessible;
// One source's credit: its text and an https link.
typedef struct { MosaicText text; MosaicText link; } MosaicCredit;
// Called once with its `keep` when the core no longer needs the bytes, on any thread.
typedef void (*MosaicRelease)(void *keep);

// Every `view` is live from mosaic_create, or NULL; mosaic_create may run on any thread, and the view is then used from one thread; a MosaicText has `len` readable bytes at `ptr` or a NULL `ptr`; other pointers may be NULL.

// `metal_layer` is a live CAMetalLayer; `reason` has `reason_cap` writable bytes. NULL and a reason when no GPU.
MosaicView *mosaic_create(void *metal_layer, uint32_t width, uint32_t height, float scale,
                          uint8_t *reason, size_t reason_cap);
void mosaic_destroy(MosaicView *view);
void mosaic_resize(MosaicView *view, uint32_t width, uint32_t height, float scale);
bool mosaic_frame(MosaicView *view, double now);
// False when no wake is due; else `at` on the clock of mosaic_frame.
bool mosaic_wake_at(const MosaicView *view, double *at);
// Takes the fetches to start now; each is read with mosaic_fetch, its url valid until the next mosaic_fetches.
size_t mosaic_fetches(MosaicView *view);
MosaicFetch mosaic_fetch(const MosaicView *view, size_t at);
// Takes the ids of fetches to abort; each is read with mosaic_cancelled until the next mosaic_cancels.
size_t mosaic_cancels(MosaicView *view);
uint64_t mosaic_cancelled(const MosaicView *view, size_t at);
// `bytes` has `len` readable bytes; `tag` is the answer's ETag header, or none (NULL `ptr`).
void mosaic_deliver(MosaicView *view, uint64_t id, const uint8_t *bytes, size_t len, MosaicText tag);
// `retry`: the failure may pass.
void mosaic_fail(MosaicView *view, uint64_t id, bool retry, MosaicText why);
// The host has no such file: HTTP 404, or no local file.
void mosaic_missing(MosaicView *view, uint64_t id, MosaicText why);
// A ranged fetch was answered with the whole file.
void mosaic_whole(MosaicView *view, uint64_t id);
// An absolute URL; an empty one means none.
void mosaic_set_tiles(MosaicView *view, MosaicText url);
// An absolute folder URL; an empty one means none.
void mosaic_set_look(MosaicView *view, MosaicText url);
// An empty country means none.
void mosaic_set_border_view(MosaicView *view, MosaicText country);
void mosaic_set_light(MosaicView *view, float light);
// Drawn while there is no look, 0xRRGGBBAA; its alpha is not read.
void mosaic_set_ground(MosaicView *view, uint32_t colour);
MosaicCamera mosaic_camera(const MosaicView *view);
void mosaic_set_camera(MosaicView *view, MosaicCamera camera);
// `duration` in seconds, NULL: a time from the distance; `curve` five numbers as the feel writes one, NULL: the feel's move curve.
void mosaic_fly_to(MosaicView *view, MosaicCamera camera, const double *duration, const double *curve);
// `len` numbers in the feel's order, a curve as five and the most tilt as a count then zoom and degree pairs.
void mosaic_set_feel(MosaicView *view, const double *numbers, size_t len);
// `bounds` NULL: none.
void mosaic_set_limits(MosaicView *view, double min_zoom, double max_zoom, const MosaicBounds *bounds);
void mosaic_set_interactive(MosaicView *view, bool on);
void mosaic_set_rotates(MosaicView *view, bool on);
void mosaic_set_tilts(MosaicView *view, bool on);
// These three read `view` when it is not NULL, else `sight`; false with neither.
// Points from the top left; false off the globe.
bool mosaic_place_at(const MosaicView *view, const MosaicSight *sight, double x, double y, double *lon,
                     double *lat);
// Points from the top left; false out of sight.
bool mosaic_point_of(const MosaicView *view, const MosaicSight *sight, double lon, double lat, double *x,
                     double *y);
// The places are `count` `lon`, `lat` items, or `bounds` when not NULL; `padding` is top, left, bottom, right in points; NULL `bearing`, `tilt`: current.
bool mosaic_camera_for(const MosaicView *view, const MosaicSight *sight, size_t count, const double *lon,
                       const double *lat, const MosaicBounds *bounds, const double *padding,
                       const double *bearing, const double *tilt, MosaicCamera *out);
// `name_ends` has `count` items, `sizes` and `anchors` 2 * `count`, `margins` 4 * `count` (top, left, bottom, right in points), `widths` `count` (in points, NaN: its own pixels), `names` up to the last end, `pixels` the sum of width * height * 4.
void mosaic_set_images(MosaicView *view, size_t count, const uint8_t *names, const uint32_t *name_ends,
                       const uint32_t *sizes, const float *anchors, const float *margins, const float *widths,
                       const uint8_t *pixels);
// Every `_ends`, `lon`, `lat`, `importance`, `scales`, `flags` and `smaller_counts` has `count` items but `smaller_ends`, which has the counts' sum, each string column up to its last end; an empty picture, title, detail or label is none; `flags` 1 joins bubbles and crowding, 2 quiet.
void mosaic_set_pins(MosaicView *view, size_t count, const uint8_t *ids, const uint32_t *id_ends,
                     const double *lon, const double *lat, const uint8_t *images, const uint32_t *image_ends,
                     const uint8_t *pictures, const uint32_t *picture_ends, const uint8_t *titles,
                     const uint32_t *title_ends, const uint8_t *details, const uint32_t *detail_ends,
                     const float *importance, const float *scales, const uint8_t *flags, const uint8_t *labels,
                     const uint32_t *label_ends, const uint8_t *smaller, const uint32_t *smaller_ends,
                     const uint32_t *smaller_counts);
// `digit_ends` has `count` items, ten for 0 to 9; an empty image is no bubble; `label` replaces `{count}` with the count, empty: none.
void mosaic_set_bubble(MosaicView *view, MosaicText image, size_t count, const uint8_t *digits,
                       const uint32_t *digit_ends, MosaicText label);
// `numbers` has 9 * `count`: lon, lat, size (NaN: own), heading (NaN: none), radius, outline width, fill, outline (0xRRGGBBAA), flags (0 image, 1 model, 2 circle; 4 metres; 8 glides).
void mosaic_set_markers(MosaicView *view, size_t count, const uint8_t *ids, const uint32_t *id_ends,
                        const uint8_t *names, const uint32_t *name_ends, const uint8_t *labels,
                        const uint32_t *label_ends, const double *numbers);
// `numbers` has 5 * `count`: lon, lat, size, brightness, colour (0xRRGGBBAA).
void mosaic_set_glows(MosaicView *view, size_t count, const uint8_t *ids, const uint32_t *id_ends,
                      const double *numbers);
// `len` numbers: zoom and scale pairs; none: 1 at every zoom.
void mosaic_set_glow_scale(MosaicView *view, const double *numbers, size_t len);
// `name_ends` and `byte_ends` have `count` items; `bytes` holds every binary glTF file in turn.
void mosaic_set_marker_models(MosaicView *view, size_t count, const uint8_t *names, const uint32_t *name_ends,
                              const uint8_t *bytes, const uint32_t *byte_ends);
void mosaic_set_pins_from_zoom(MosaicView *view, double zoom);
// `zoom` NULL: the look's.
void mosaic_set_placed_shadows_from(MosaicView *view, const double *zoom);
void mosaic_set_raised_triangle_limit(MosaicView *view, uint32_t limit);
// `pixels` has width * height * 4 readable bytes.
void mosaic_set_picture(MosaicView *view, MosaicText name, uint32_t width, uint32_t height,
                        const uint8_t *pixels);
// `tag_ends` has `count` items and `tags` up to the last end; most preferred first, none: local names.
void mosaic_set_languages(MosaicView *view, size_t count, const uint8_t *tags, const uint32_t *tag_ends);
// Takes the device font asks since the last call; each is read with mosaic_device_font_ask, valid until the next call.
size_t mosaic_device_font_asks(MosaicView *view);
MosaicDeviceFontAsk mosaic_device_font_ask(const MosaicView *view, size_t at);
// The answer to an ask by its id; `bytes` unchanged until `release(keep)`, NULL: none; `axis_tags`, `axis_values` have `axis_count` items.
void mosaic_set_device_font(MosaicView *view, uint64_t id, const uint8_t *bytes, size_t len, uint32_t index,
                            MosaicText postscript_name, size_t axis_count, const uint32_t *axis_tags,
                            const float *axis_values, void *keep, MosaicRelease release);
void mosaic_press(MosaicView *view, uint32_t pointer, double x, double y, double now);
void mosaic_drag(MosaicView *view, uint32_t pointer, double x, double y, double now);
void mosaic_release(MosaicView *view, uint32_t pointer, double x, double y, double now);
void mosaic_cancel(MosaicView *view, uint32_t pointer);
// Takes the events since the last call; each is read with mosaic_event, its text valid until the next mosaic_events.
size_t mosaic_events(MosaicView *view);
MosaicEvent mosaic_event(const MosaicView *view, size_t at);
// True when what is on screen changed since the last call: `count` items, each read with mosaic_accessible.
bool mosaic_accessibles(MosaicView *view, size_t *count);
MosaicAccessible mosaic_accessible(const MosaicView *view, size_t at);
// True when the archive's credits changed since the last call: `count` items, each read with mosaic_credit.
bool mosaic_credits(MosaicView *view, size_t *count);
MosaicCredit mosaic_credit(const MosaicView *view, size_t at);
// Activating a bubble: the camera flies to where it opens.
void mosaic_open_bubble(MosaicView *view, double lon, double lat, double zoom);
MosaicText mosaic_backend(const MosaicView *view);

#endif
