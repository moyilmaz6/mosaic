import math

import kit

MARBLE, MARBLE_SHADE = "marble", "marble_shade"
RUBBLE, RUBBLE_SHADE = "travertine", "travertine_shade"
BRICK, VOID = "brick_ochre", "void"

# The frame: +y along 16 degrees, OpenStreetMap way 244582427's rectangle (74.8 x 131.3 m); the palaestra at -x, the bath block at +x against the hill.
HALF_X, HALF_Y = 37.4, 65.6
SLAB = 0.2

# The tribune along the palaestra's east side, its rows rising toward the bath block.
SEAT_FRONT, SEAT_BACK = -4.6, 1.0
TREAD, RISE = 0.8, 0.42
SEATS = [(-54.0, -44.0, 3), (-44.0, -21.0, 7), (-18.0, 6.0, 7), (9.0, 30.0, 6), (30.0, 44.0, 7), (44.0, 52.0, 4)]
TERRACE = (SEAT_BACK, 2.6, 3.4)

COLUMN_R = 0.5
COLUMNS = [(-7.2, -31.0, 4.6), (-7.2, -9.5, 2.1), (-7.2, 14.0, 4.4), (-7.2, 37.0, 2.6)]

OUTER, OUTER_Z = 1.4, 1.6
WEST_GATE = (-30.0, -25.0)

BATH_WEST = 9.0
WALL = 1.4
# The bath block's wall stumps among the grass: (x, y0, y1, height) along y and (y, x0, x1, height) along x; the east wall (y0, y1, height).
ALONG_Y = [
    (BATH_WEST, -62.0, -40.0, 2.6), (BATH_WEST, -34.0, -12.0, 2.2), (BATH_WEST, 2.0, 8.0, 1.8), (BATH_WEST, 46.0, 62.0, 2.4),
    (22.0, -58.0, -44.0, 2.0), (22.0, -26.0, -4.0, 2.8), (22.0, 18.0, 36.0, 2.4), (22.0, 48.0, 60.0, 1.8),
]
ALONG_X = [
    (-48.0, BATH_WEST, 30.0, 2.4), (-30.0, 13.0, 36.0, 3.0), (-6.0, BATH_WEST, 20.0, 2.0), (-6.0, 26.0, 36.0, 2.6),
    (16.0, 22.0, 36.0, 3.2), (36.0, BATH_WEST, 18.0, 2.2), (36.0, 24.0, 36.0, 2.0), (52.0, 12.0, 36.0, 2.6),
]
EAST = [(-64.2, -20.0, 2.8), (-14.0, 30.0, 2.4), (36.0, 64.2, 3.0)]

# Ashlar piers (x, y, width along y, depth along x, height) and the brick vault springers left on two of them.
PIERS = [(6.5, 41.0, 6.0, 5.0, 5.0, False), (8.0, 27.0, 5.0, 4.0, 4.0, True), (8.0, 12.5, 5.0, 4.0, 4.2, True), (16.0, -18.0, 4.0, 4.0, 3.6, False)]
SPRINGER = 3.2

# The stone depot: rows of salvaged drums and blocks laid along x, (x0, x1, y0, rows, pitch, height).
DEPOT = [(-32.0, -9.0, -58.0, 9, 2.5, 1.2), (-31.0, -12.0, 22.0, 9, 2.8, 1.6)]
FRONT_ROW = (-9.2, -7.8, -46.0, 46.0, 1.1)


def noise(k):
    return math.sin(k * 12.9898 + 78.233) * 43758.5453 % 1.0


def floor():
    kit.box(-HALF_X, -HALF_Y, 0.0, HALF_X, HALF_Y, SLAB, RUBBLE_SHADE)


def seats():
    for y0, y1, rows in SEATS:
        points = [(SEAT_FRONT, SLAB)]
        edges = []
        for k in range(rows):
            z = SLAB + (k + 1) * RISE
            x = SEAT_FRONT + (k + 1) * TREAD if k < rows - 1 else SEAT_BACK
            points += [(SEAT_FRONT + k * TREAD, z), (x, z)]
            edges += [MARBLE_SHADE, MARBLE]
        points.append((SEAT_BACK, SLAB))
        edges += [RUBBLE, RUBBLE]
        kit.prism(points, y0, y1, MARBLE, axis="y", edges=edges)
    x0, x1, z = TERRACE
    for a, b in kit.spans(SEATS[0][0], SEATS[-1][1], [(-21.0, -18.0), (6.0, 9.0)]):
        kit.box(x0, a, SLAB, x1, b, z, RUBBLE, top=RUBBLE_SHADE)
    for x, y, height in COLUMNS:
        kit.column(x, y, SLAB, height, COLUMN_R, MARBLE, segments=10, capital=False)


def outer_walls():
    for a, b in kit.spans(-HALF_Y, HALF_Y, [WEST_GATE]):
        kit.box(-HALF_X, a, 0.0, -HALF_X + OUTER, b, OUTER_Z, RUBBLE)
    for y0, y1 in ((-HALF_Y, -HALF_Y + OUTER), (HALF_Y - OUTER, HALF_Y)):
        kit.box(-HALF_X + OUTER, y0, 0.0, BATH_WEST, y1, OUTER_Z, RUBBLE)
        kit.box(BATH_WEST, y0, 0.0, HALF_X, y1, 2.2, RUBBLE)
    for y0, y1, top in EAST:
        kit.box(HALF_X - WALL, y0, 0.0, HALF_X, y1, top, RUBBLE)


def bath_walls():
    for x, y0, y1, top in ALONG_Y:
        kit.box(x - WALL / 2, y0, SLAB, x + WALL / 2, y1, top, RUBBLE)
    for y, x0, x1, top in ALONG_X:
        kit.box(x0, y - WALL / 2, SLAB, x1, y + WALL / 2, top, RUBBLE)


def piers():
    for x, y, width, depth, height, springer in PIERS:
        kit.box(x - depth / 2, y - width / 2, SLAB, x + depth / 2, y + width / 2, height, RUBBLE)
        if not springer:
            continue

        def body(x=x, y=y, width=width, depth=depth, height=height):
            top = [(y + width / 2, height + SPRINGER), (y, height + SPRINGER + 0.4), (y - width / 2, height + SPRINGER - 0.8)]
            kit.prism([(y - width / 2, height), (y + width / 2, height)] + top, x - depth / 2, x + depth / 2, BRICK, axis="x")

        def cuts(x=x, y=y, depth=depth, height=height):
            arch = kit.opening(2.8, height + 0.3, height + 0.9, height + 2.3, u=y, steps=6)
            kit.prism(arch, x - depth / 2 - 1.0, x - depth / 2 + 1.2, BRICK, axis="x", cap=VOID)

        kit.carve(body, cuts)


def depot_row(x0, x1, y, width, height, k):
    x = x0
    i = 0
    while x < x1 - 1.0:
        length = 2.0 + 3.0 * noise(k + i)
        end = min(x + length, x1)
        z = SLAB + height * (0.75 + 0.35 * noise(k + i + 50))
        kit.box(x, y - width / 2, SLAB, end, y + width / 2, z, MARBLE_SHADE, top=MARBLE)
        x = end + 0.5 + 0.8 * noise(k + i + 90)
        i += 1


def depot():
    for f, (x0, x1, y0, rows, pitch, height) in enumerate(DEPOT):
        for r in range(rows):
            depot_row(x0, x1, y0 + pitch * r, 1.4, height, 100 * f + 13 * r)
    x0, x1, y0, y1, height = FRONT_ROW
    y = y0
    i = 0
    while y < y1:
        length = 3.0 + 3.0 * noise(500 + i)
        z = SLAB + height * (0.7 + 0.4 * noise(600 + i))
        kit.box(x0, y, SLAB, x1, min(y + length, y1), z, MARBLE_SHADE, top=MARBLE)
        y += length + 0.6 + 1.2 * noise(700 + i)
        i += 1


floor()
seats()
outer_walls()
bath_walls()
piers()
depot()

kit.finish("theatre_gymnasium")
