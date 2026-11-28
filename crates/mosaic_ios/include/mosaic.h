#ifndef MOSAIC_H
#define MOSAIC_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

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
size_t mosaic_requests(MosaicView *view, MosaicRange *out, size_t cap); // up to cap; the rest wait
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

#endif
