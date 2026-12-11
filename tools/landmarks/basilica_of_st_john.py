import math

import kit

MARBLE, MARBLE_SHADE = "marble", "marble_shade"
RUBBLE, RUBBLE_SHADE = "travertine", "travertine_shade"
BRICK, VOID = "brick_red", "void"

SLAB = 0.2
COLUMN_R = 0.5
STYLOBATE = 0.45
LOWER = 5.6
UPPER = 3.4

# The frame: +y along 84 degrees (the apse), +x along 174 (the south transept); the church's own axis runs at x = AXIS.
AXIS = 7.4

# The church's cross from OpenStreetMap way 277610262, the atrium's north side widened to its outer corridor as the published plan has it.
CHURCH = [
    (15.5, 62.2), (-1.0, 62.0), (-0.8, 39.4), (-22.9, 39.2), (-22.8, 31.9), (-28.9, 31.8), (-28.9, 24.5), (-40.1, 24.4),
    (-40.0, 11.8), (-31.9, 11.9), (-31.6, -23.1), (-11.4, -22.9), (-11.4, -28.7), (-14.2, -28.7), (-14.2, -62.2),
    (32.3, -61.8), (32.0, -28.3), (24.9, -28.4), (24.5, 15.6), (40.9, 15.8), (40.6, 39.8), (31.9, 39.7), (31.7, 62.3),
]
# Ruins our data holds as blocks of their own: the east end's aisles and annexes, rooms south of the transept.
EAST_NORTH = [(-15.0, 39.3), (-0.8, 39.4), (-1.0, 62.0), (-15.0, 62.0)]
EAST_SOUTH = [(31.9, 39.7), (41.0, 39.7), (41.0, 64.0), (31.7, 64.0), (31.7, 62.3)]
SOUTH_ANNEX = [(40.9, 21.0), (47.0, 21.0), (47.0, 37.0), (40.7, 37.0)]
SOUTH_ROOM = [(31.5, 8.0), (38.0, 8.0), (38.0, 14.6), (31.5, 14.6)]
# A tower of the enclosure wall south of the atrium, on the wall's line from OpenStreetMap way 372692771.
WALL_TOWER = [(35.5, -34.2), (47.7, -34.2), (47.7, -25.9), (35.5, -25.9)]
APSE_Y, APSE_R = 61.0, 8.25


def mirror(x0, x1):
    return 2 * AXIS - x1, 2 * AXIS - x0


def slab(points):
    kit.prism(points, 0.0, SLAB, RUBBLE, cap=RUBBLE_SHADE)


CREST = (0.0, -0.6, 0.3, -1.0, 0.4, -0.3, -0.8, 0.2)


def ragged(length, v0, v1, height, colour=RUBBLE, step=4.0, seed=0):
    count = max(1, round(length / step))
    for k in range(count):
        top = max(SLAB + 0.8, height + CREST[(k + seed) % len(CREST)])
        kit.box(length * k / count, v0, SLAB, length * (k + 1) / count, v1, top, colour)


# Ruined walls inside a plan's edges: runs of (from, to, height), indices of its points; crests broken every few metres.
def walls(points, runs, thickness=1.2):
    ccw = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1])) > 0
    for n, (i, j, height) in enumerate(runs):
        a, b = points[i], points[j % len(points)]
        with kit.side(*((b, a) if ccw else (a, b))) as length:
            ragged(length, -thickness, 0.0, height, seed=3 * n)


def ruin(x0, x1, y0, y1, top, drops=(0.0, 1.1, 0.5)):
    base = top - max(drops) - 0.3
    kit.box(x0, y0, SLAB, x1, y1, base, RUBBLE)
    along_y = y1 - y0 >= x1 - x0
    for k, drop in enumerate(drops):
        a, b = k / len(drops), (k + 1) / len(drops)
        if along_y:
            kit.box(x0, y0 + (y1 - y0) * a, base, x1, y0 + (y1 - y0) * b, top - drop, RUBBLE)
        else:
            kit.box(x0 + (x1 - x0) * a, y0, base, x0 + (x1 - x0) * b, y1, top - drop, RUBBLE)


def pier(x0, x1, y0, y1, stone, top=None):
    kit.box(x0, y0, SLAB, x1, y1, stone, RUBBLE)
    if top:
        kit.box(x0 + 0.15, y0 + 0.15, stone, x1 - 0.15, y1 - 0.15, top, BRICK)


def banded(x0, x1, y0, y1, top):
    z = SLAB
    for z1, colour in ((2.4, BRICK), (2.9, RUBBLE), (4.6, BRICK), (5.1, RUBBLE), (top, BRICK)):
        if z1 > z:
            kit.box(x0, y0, z, x1, y1, min(z1, top), colour)
            z = z1
        if z >= top:
            break


def column(x, y, z0, height):
    full = height >= LOWER - 0.5
    kit.column(x, y, z0, height, COLUMN_R, MARBLE, segments=10, capital=full)


# Columns spaced evenly between two pier faces on a stylobate, one per height (0: fallen).
def colonnade_y(x, y0, y1, heights, z0=SLAB):
    step = (y1 - y0) / (len(heights) + 1)
    kit.box(x - 0.9, y0, z0, x + 0.9, y1, z0 + STYLOBATE, MARBLE, top=MARBLE_SHADE)
    for k, height in enumerate(heights):
        if height:
            column(x, y0 + step * (k + 1), z0 + STYLOBATE, height)


def colonnade_x(y, x0, x1, heights, z0=SLAB):
    step = (x1 - x0) / (len(heights) + 1)
    kit.box(x0, y - 0.9, z0, x1, y + 0.9, z0 + STYLOBATE, MARBLE, top=MARBLE_SHADE)
    for k, height in enumerate(heights):
        if height:
            column(x0 + step * (k + 1), y, z0 + STYLOBATE, height)


# From the published plan (board at the site, M. Büyükkolancı): north side's x, y, then (stone, brick) heights north and south, mirrored about AXIS.
NAVE_PIERS = [
    ((-4.0, 1.0), (-21.1, -17.7), (3.2, None), (2.6, None)),
    ((-3.6, 0.6), (-15.2, -12.2), (4.6, None), (6.2, 7.4)),
    ((-3.8, 0.4), (-0.5, 3.2), (7.7, 10.2), (5.4, None)),
    ((-3.6, 0.4), (14.5, 17.3), (4.2, None), (3.6, None)),
    ((-4.3, 0.4), (19.7, 24.4), (6.0, 7.2), (4.8, None)),
    ((-4.3, 0.4), (37.1, 41.8), (5.2, None), (6.4, 7.6)),
    ((-3.3, 0.3), (54.0, 60.6), (3.4, None), (3.8, None)),
]
ROW = -1.7
NAVE_BAYS = [
    ((-12.2, -0.5), [LOWER, LOWER, LOWER, LOWER], [LOWER, 0.0, LOWER, 1.6]),
    ((3.2, 14.5), [LOWER, LOWER, 2.2, LOWER], [LOWER, LOWER, LOWER, 1.4]),
    ((41.8, 54.0), [LOWER, 1.4, LOWER, 0.0], [2.0, LOWER, 0.0, LOWER]),
]


def piers():
    for (x0, x1), (y0, y1), north, south in NAVE_PIERS:
        pier(x0, x1, y0, y1, *north)
        pier(*mirror(x0, x1), y0, y1, *south)


def nave_columns():
    for (y0, y1), north, south in NAVE_BAYS:
        colonnade_y(ROW, y0, y1, north)
        colonnade_y(2 * AXIS - ROW, y0, y1, south)


def gallery(x, y0, y1, count):
    step = (y1 - y0) / (count + 1)
    z = SLAB + STYLOBATE + LOWER
    width = step - 1.1
    floor = z + width / 2 + 0.9

    def body():
        kit.box(x - 0.6, y0, z - 0.3, x + 0.6, y1, floor, BRICK)

    def cuts():
        for k in range(count + 1):
            kit.prism(kit.opening(width, z - 2.0, z, z + width / 2, u=y0 + step * (k + 0.5), steps=6), x - 1.0, x + 1.0, BRICK, axis="x")

    kit.carve(body, cuts)
    kit.box(x - 0.8, y0, floor, x + 0.8, y1, floor + 0.35, MARBLE)
    for k in range(count):
        column(x, y0 + step * (k + 1), floor + 0.35, UPPER)


def tomb():
    kit.box(4.9, 28.3, SLAB, 9.5, 33.5, SLAB + 0.5, MARBLE, top=MARBLE_SHADE)
    for x in (5.6, 8.8):
        for y in (29.0, 32.8):
            kit.column(x, y, SLAB + 0.5, 2.4, 0.45, MARBLE, segments=10)


def synthronon():
    for r, z1 in ((7.2, 0.5), (6.2, 1.0), (5.2, 1.5)):
        arc = [(AXIS + r * math.cos(math.pi * i / 12), 39.0 + 0.75 * r * math.sin(math.pi * i / 12)) for i in range(13)]
        inner = [(AXIS + (r - 1.0) * math.cos(math.pi * i / 12), 39.0 + 0.75 * (r - 1.0) * math.sin(math.pi * i / 12)) for i in range(12, -1, -1)]
        kit.prism(arc + inner, SLAB, SLAB + z1, MARBLE, cap=MARBLE_SHADE)


def apse():
    kit.wall(kit.Arc(APSE_R, start=270.0, end=90.0, x=AXIS, y=APSE_Y), SLAB, 2.8, 1.3, BRICK)
    kit.wall(kit.Arc(APSE_R - 2.6, start=270.0, end=90.0, x=AXIS, y=APSE_Y), SLAB, 1.6, 0.9, BRICK)
    for x0, x1 in ((-1.0, 1.4), mirror(-1.0, 1.4)):
        kit.box(x0, APSE_Y - 1.4, SLAB, x1, APSE_Y + 0.4, 3.0, MARBLE, top=MARBLE_SHADE)


CHURCH_WALLS = [
    (2, 3, 3.6), (3, 4, 4.4), (6, 7, 2.4), (7, 8, 2.8), (8, 9, 2.4), (10, 11, 3.0), (13, 14, 2.4), (14, 15, 2.6),
    (15, 16, 2.4), (16, 17, 3.0), (17, 18, 3.4), (18, 19, 2.6), (19, 20, 3.8), (20, 21, 3.2), (21, 22, 2.4), (22, 0, 2.6),
    (0, 1, 2.2),
]


def transepts():
    for flip in (False, True):
        def xs(x0, x1):
            return mirror(x0, x1) if flip else (x0, x1)
        heights = [[LOWER, 1.8, LOWER], [2.4, LOWER, 0.0]][flip]
        for y in (22.0, 39.4):
            colonnade_x(y, *xs(-16.7, -4.3), heights)
        end = xs(-19.4, -17.6)
        colonnade_y((end[0] + end[1]) / 2, 24.4, 37.1, [[LOWER, 0.0, 2.0], [1.2, LOWER, LOWER]][flip])
        for y0, y1, top in ((20.3, 24.4, 3.6), (37.1, 41.2, 4.4)):
            pier(*xs(-20.4, -16.7), y0, y1, top)


NARTHEX = (-28.6, -27.2)
DOORS = (-1.6, AXIS, 16.4)


def narthex():
    y0, y1 = NARTHEX

    def body():
        kit.box(-11.4, y0, SLAB, 24.9, y1, 6.4, BRICK)

    def cuts():
        for x in DOORS:
            kit.prism(kit.opening(3.2, SLAB - 1.0, 4.8, 4.8, u=x), y0 - 1.0, y1 + 1.0, VOID, axis="y")

    kit.carve(body, cuts)
    for x in DOORS:
        with kit.side((x + 2.0, y0), (x - 2.0, y0)):
            for u0, u1, z0, z1 in ((-0.05, 0.4, SLAB, 4.8), (3.6, 4.05, SLAB, 4.8), (-0.05, 4.05, 4.8, 5.3)):
                kit.relief(u0, u1, z0, z1, 0.18, MARBLE)
    ring = [(AXIS + r * math.cos(math.pi * i / 12), 5.6 + r * math.sin(math.pi * i / 12)) for r, order in ((3.9, 1), (3.1, -1)) for i in range(13)[::order]]
    kit.prism(ring, y0 + 0.1, y1 - 0.1, BRICK, axis="y")


BAPTISTERY = (-21.6, -6.1)


def baptistery():
    cx, cy = BAPTISTERY
    kit.openings(kit.Arc(7.4, x=cx, y=cy, inward=True), 8, SLAB, 5.4, 3.0, SLAB + 0.7, 4.6, RUBBLE, BRICK, depth=0.9, back=0.9, arch=True)
    kit.prism(kit.trace(kit.Polygon(7.0, 8, start=22.5, x=cx, y=cy)), SLAB, SLAB + 0.1, MARBLE)
    for x0, x1, y0, y1 in ((cx - 3.2, cx + 3.2, cy - 0.8, cy + 0.8), (cx - 0.8, cx + 0.8, cy - 2.2, cy + 2.2)):
        kit.box(x0, y0, SLAB + 0.1, x1, y1, SLAB + 0.12, VOID)


ATRIUM = (-8.2, 24.3, -56.6, -29.4)


def atrium():
    x0, x1, y0, y1 = ATRIUM
    colonnade_y(x1, y0 + 1.4, y1 - 1.4, [6.2, 6.2, 0.0, 6.0, 6.2, 1.6, 6.2, 6.0])
    colonnade_y(x0, y0 + 1.4, y1 - 1.4, [1.2, 6.0, 0.0, 1.8, 6.2, 0.0, 1.4, 6.0])
    colonnade_x(y0, x0 + 1.4, x1 - 1.4, [1.4, 0.0, 6.0, 0.0, 1.2, 0.0, 1.8, 0.0, 6.0])
    for x in (x0, x1):
        for y in (y0, y1):
            banded(x - 1.4, x + 1.4, y - 1.4, y + 1.4, 6.6 if y == y1 else 3.4)


def annexes():
    for points in (EAST_NORTH, EAST_SOUTH, SOUTH_ANNEX, SOUTH_ROOM):
        slab(points)
    walls(EAST_NORTH, [(0, 1, 2.2), (2, 3, 1.4), (3, 0, 1.8)])
    walls(EAST_SOUTH, [(0, 1, 2.0), (1, 2, 1.6), (2, 3, 1.2)])
    slab(WALL_TOWER)
    walls(WALL_TOWER, [(0, 1, 4.2), (1, 2, 3.4), (2, 3, 2.6), (3, 0, 3.8)], thickness=1.8)
    walls(SOUTH_ANNEX, [(0, 1, 1.6), (1, 2, 1.8), (2, 3, 1.4)])
    walls(SOUTH_ROOM, [(0, 1, 1.4), (1, 2, 2.0), (2, 3, 1.6), (3, 0, 1.2)], thickness=1.0)
    kit.box(-15.0, 45.4, SLAB, -0.8, 47.0, 2.6, RUBBLE)
    kit.box(15.5, 45.4, SLAB, 41.0, 47.0, 2.4, RUBBLE)


# The Gate of Persecution 110 m south, from OpenStreetMap ways 1410584401..1410584403 and the walls either side of it (1410584396, 1410584397); its outer face looks south, +x.
GATE_FRONT = [
    (110.5, -16.3), (118.2, -16.3), (118.2, -7.4), (114.2, -7.4), (114.2, 10.3), (118.3, 10.3), (118.3, 19.9), (114.1, 19.9),
    (114.1, 30.4), (118.4, 30.4), (118.4, 39.6), (113.9, 39.6), (113.9, 67.5), (118.6, 67.5), (118.6, 76.5), (108.3, 76.5),
    (108.3, 67.5), (110.8, 67.5), (110.8, 66.6), (97.0, 66.6), (97.0, 47.4), (110.8, 47.4), (110.8, 39.6), (110.7, 10.3),
    (110.7, -7.4), (110.5, -7.4),
]
TOWERS = [((110.7, 118.3), (10.3, 19.9), 13.8), ((110.8, 118.4), (30.4, 39.6), 13.0)]
END_TOWERS = [((110.5, 118.2), (-16.3, -7.4), 7.5), ((108.3, 118.6), (67.5, 76.5), 8.0)]
CURTAINS = [((110.7, 114.2), (-7.4, 10.3), 6.0), ((110.8, 113.9), (39.6, 67.5), 6.5)]
OUTER_WALL_PLAN = [(118.6, 69.7), (130.0, 69.7), (130.0, 76.5), (118.6, 76.5)]
OUTER_WALL = ((119.3, 130.0), (69.7, 76.3), 5.0)
GATE_WALL = ((110.7, 114.1), (19.9, 30.4), 11.5)
GATE_ARCH = (25.15, 4.2, 4.0)
COURT_ROOMS = (97.0, 110.8, 47.4, 66.6, 7.2)
INNER_GATE = [((82.6, 86.0), (27.5, 31.0)), ((81.9, 85.3), (20.3, 23.8))]


def gate():
    slab(GATE_FRONT)
    slab(OUTER_WALL_PLAN)
    for (x0, x1), (y0, y1), top in END_TOWERS + CURTAINS + [OUTER_WALL]:
        ruin(x0, x1, y0, y1, top, (0.4, 1.6, 0.0, 0.9))
    for (x0, x1), (y0, y1), top in TOWERS:
        tower(x0, x1, y0, y1, top)
    (x0, x1), (y0, y1), top = GATE_WALL
    y, width, spring = GATE_ARCH

    def body():
        kit.box(x0, y0, SLAB, x1, y1, top, RUBBLE)
        kit.box(x1, y - 4.6, SLAB, x1 + 0.3, y + 4.6, 9.0, MARBLE)

    def cuts():
        kit.prism(kit.opening(width, -1.0, spring, spring + width / 2, u=y, steps=8), x0 - 1.0, x1 + 1.0, RUBBLE_SHADE, axis="x")

    kit.carve(body, cuts)
    kit.box(x1 + 0.3, y - 4.6, 8.1, x1 + 0.55, y + 4.6, 8.9, MARBLE_SHADE)
    court_rooms()
    for (x0, x1), (y0, y1) in INNER_GATE:
        slab([(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
        ruin(x0 + 0.2, x1 - 0.2, y0 + 0.2, y1 - 0.2, 3.2, (0.0, 0.8))


def tower(x0, x1, y0, y1, top):
    def body():
        ruin(x0, x1, y0, y1, top)

    def cuts():
        for z in (6.0, 9.6):
            for y in (y0 + (y1 - y0) * 0.3, y0 + (y1 - y0) * 0.7):
                kit.box(x1 - 0.8, y - 0.35, z, x1 + 1.0, y + 0.35, z + 1.6, VOID)

    kit.carve(body, cuts)


def court_rooms():
    x0, x1, y0, y1, top = COURT_ROOMS

    def body():
        kit.box(x0, y0, SLAB, x1, y1, top, RUBBLE)

    def cuts():
        kit.box(x0 + 1.4, y0 + 1.4, SLAB + 0.6, x1 - 1.4, y1 - 1.4, top + 2.0, RUBBLE_SHADE)
        for yc in ((y0 + y1) / 2 - 5.0, (y0 + y1) / 2 + 5.0):
            kit.prism(kit.opening(3.6, SLAB - 1.0, 3.6, 5.4, u=yc, steps=6), x0 - 1.0, x0 + 2.0, VOID, axis="x")

    kit.carve(body, cuts)


slab(CHURCH)
walls(CHURCH, CHURCH_WALLS)
piers()
nave_columns()
gallery(ROW, -12.2, -0.5, 4)
transepts()
tomb()
synthronon()
apse()
narthex()
baptistery()
atrium()
annexes()
gate()

kit.finish("basilica_of_st_john")
