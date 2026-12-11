import math

import kit

MARBLE, MARBLE_SHADE = "marble", "marble_shade"
RUBBLE, RUBBLE_SHADE = "travertine", "travertine_shade"
BRICK, VOID = "brick_ochre", "void"

SLAB = 0.2
COLUMN_R, COLUMN_H = 0.5, 5.8

# The frame: +y along 105 degrees, the square's own axes from OpenStreetMap way 244758793; north (the Basilica Stoa) at -x.
BATHS = [(-11.6, 171.6), (-54.2, 170.6), (-52.5, 99.4), (-9.8, 100.5)]
TEMPLE = [(-16.3, -32.7), (-16.8, -12.0), (-0.2, -11.5), (0.4, -32.3)]
CORNER = [(-56.9, -90.5), (-56.9, -72.5), (-35.4, -72.5), (-35.4, -90.5)]
POLLIO = [(-30.0, -79.9), (-29.9, -69.9), (-11.5, -70.0), (-11.5, -79.9)]
BASSUS = [(37.2, -70.3), (37.3, -59.5), (51.1, -59.6), (51.0, -70.4)]

# The Basilica Stoa's two rows, each clear of the map's footway along x -47.
STOA_ROWS = (-50.5, -42.0)
STOA_Y = (-68.0, 84.0)
STOA_BAY = 4.0
STYLOBATE = (1.4, 0.35)

# The square's edges and the south street's row.
NORTH_EDGE, SOUTH_EDGE, WEST_EDGE, EAST_EDGE = -36.0, 21.8, -69.3, 83.6
STREET_ROW = 52.5

# The baths in their own frame: u south from the outline's north edge, v east from its west edge.
BATHS_AT, BATHS_TURN = (-52.5, 99.4), -1.4
FRONT = (16.6, 19.6)
FRONT_TOP = 6.6
ARCHES = [(4.5, 3.4, 3.8), (11.1, 3.4, 3.8), (16.7, 3.4, 3.8), (22.8, 2.6, 3.0)]
FACE = 30.0
LUMPS = [(7.8, 9.9), (13.4, 10.5), (19.9, 10.1)]


def floor(points):
    kit.prism(points, 0.0, SLAB, RUBBLE, cap=RUBBLE_SHADE)


def column(x, y, z0, height):
    kit.column(x, y, z0, height, COLUMN_R, MARBLE, segments=10, capital=height >= COLUMN_H)


def stylobate(x0, x1, y0, y1):
    kit.box(x0, y0, 0.0, x1, y1, STYLOBATE[1], MARBLE, top=MARBLE_SHADE)


def edge(x0, x1, y0, y1, height=0.8):
    kit.box(x0, y0, 0.0, x1, y1, height, RUBBLE, top=RUBBLE_SHADE)


# Standing heights along a row, from the photographs: broken shafts of 1.4 to 3.8 m, gaps, a run re-erected to full height in front of the Odeon.
def stoa_height(row, k):
    if row == 1 and 22 <= k <= 31 and k % 3 != 1:
        return COLUMN_H if k % 3 == 0 else 4.4
    if (k * 7 + row * 3) % 5 == 0:
        return 0.0
    return 1.4 + 0.6 * ((k * 5 + row * 2) % 5)


def stoa():
    w = STYLOBATE[0] / 2
    count = int((STOA_Y[1] - STOA_Y[0]) / STOA_BAY) + 1
    for row, x in enumerate(STOA_ROWS):
        stylobate(x - w, x + w, STOA_Y[0] - 1.0, STOA_Y[0] + STOA_BAY * (count - 1) + 1.0)
        for k in range(count):
            height = stoa_height(row, k)
            if height:
                column(x, STOA_Y[0] + STOA_BAY * k, STYLOBATE[1], height)


def edges():
    edge(NORTH_EDGE - 0.8, NORTH_EDGE + 0.8, WEST_EDGE, EAST_EDGE)
    edge(SOUTH_EDGE - 0.8, SOUTH_EDGE + 0.8, WEST_EDGE, EAST_EDGE)
    for a, b in kit.spans(NORTH_EDGE, SOUTH_EDGE, [(-30.5, -11.0)]):
        edge(a, b, WEST_EDGE - 0.8, WEST_EDGE + 0.8)
    edge(NORTH_EDGE, SOUTH_EDGE, EAST_EDGE - 0.8, EAST_EDGE + 0.8)
    w = STYLOBATE[0] / 2
    stylobate(STREET_ROW - w, STREET_ROW + w, -58.0, 88.0)
    for k in range(39):
        y = -56.0 + 3.8 * k
        if (k * 3) % 7 != 2:
            column(STREET_ROW, y, STYLOBATE[1], 0.8 + 0.5 * ((k * 4) % 5))


def temple():
    floor(TEMPLE)
    kit.prism(kit.offset(TEMPLE, -0.6), SLAB, 0.8, RUBBLE, cap=RUBBLE_SHADE)
    kit.prism(kit.offset(TEMPLE, -1.8), 0.8, 1.4, MARBLE, cap=MARBLE_SHADE)
    cella = kit.offset(TEMPLE, -5.0)
    kit.prism(cella, 1.4, 2.4, RUBBLE, cap=RUBBLE_SHADE)
    kit.prism(kit.offset(TEMPLE, -6.2), 1.4, 2.45, RUBBLE_SHADE)


# A wall broken along its length: segments about 4 m long whose tops fall between 0.65 and 1.0 of `top`.
def ragged(x0, y0, x1, y1, top, seed=0):
    along_y = y1 - y0 > x1 - x0
    a0, a1 = (y0, y1) if along_y else (x0, x1)
    count = max(1, round((a1 - a0) / 4.0))
    step = (a1 - a0) / count
    for k in range(count):
        h = SLAB + (top - SLAB) * (0.65 + 0.35 * (((k + seed) * 7 + 3) % 5) / 4)
        b0, b1 = a0 + step * k, a0 + step * (k + 1)
        if along_y:
            kit.box(x0, b0, SLAB, x1, b1, h, RUBBLE)
        else:
            kit.box(b0, y0, SLAB, b1, y1, h, RUBBLE)


def arch_ring(u, r, band, spring, segments=8):
    angles = [math.pi * i / segments for i in range(segments + 1)]
    outer = [(u + (r + band) * math.cos(a), spring + (r + band) * math.sin(a)) for a in angles]
    return outer + [(u + r * math.cos(a), spring + r * math.sin(a)) for a in reversed(angles)]


def baths_front():
    u0, u1 = FRONT

    def body():
        kit.box(u0, 2.0, 0.0, u1, 25.2, FRONT_TOP, RUBBLE)
        kit.box(u0, 25.2, 0.0, u1, 28.5, 4.6, RUBBLE)

    def cuts():
        with kit.side((u1, FACE), (u1, 0.0)):
            for v, width, spring in ARCHES:
                kit.hole(kit.opening(width, -0.5, spring, spring + width / 2, u=FACE - v, steps=6), 2.2, RUBBLE_SHADE, VOID)

    kit.carve(body, cuts)
    with kit.side((u1, FACE), (u1, 0.0)):
        for v, width, spring in ARCHES:
            kit.prism(arch_ring(FACE - v, width / 2, 0.8, spring), -0.05, 0.15, RUBBLE, axis="y")
    for k, (v, top) in enumerate(LUMPS):
        kit.box(u0 - 0.8, v - 1.8, FRONT_TOP - 0.5, u1, v + 1.8, top - 1.3, RUBBLE)
        lobes = [(0.0, 0.0, 0.0, 2.1, 1.9, 0.9), (0.2, 0.5 - 0.5 * k, 0.5, 1.5, 1.3, 0.8), (-0.4, -0.6, 0.3, 1.4, 1.2, 0.8)]
        kit.crown(lobes, RUBBLE, x=(u0 + u1) / 2 - 0.4, y=v, z=top - 1.3, frequency=2, wobble=0.25, seed=1.3 * k, smooth=False)


def baths():
    floor(BATHS)
    with kit.frame(*BATHS_AT, turn=BATHS_TURN):
        baths_front()
        ragged(0.3, 2.0, 2.6, 28.5, 4.6, 1)
        ragged(0.3, 2.0, FRONT[0], 4.4, 5.2, 2)
        ragged(0.3, 26.2, FRONT[0], 28.5, 5.8, 3)
        for v in (9.3, 15.5):
            kit.box(2.6, v - 1.2, SLAB, 5.2, v + 1.2, 6.0, RUBBLE)
        for u0, u1, v0, v1 in ((FRONT[1], 37.0, 0.3, 1.6), (FRONT[1], 37.0, 12.0, 13.2), (FRONT[1], 37.0, 24.4, 25.6), (35.8, 37.0, 0.3, 25.6)):
            kit.box(u0, v0, SLAB, u1, v1, 2.4, RUBBLE, top=RUBBLE_SHADE)
        kit.box(41.0, 0.3, SLAB, 42.6, 70.9, 1.8, RUBBLE, top=RUBBLE_SHADE)
        for k, (u0, u1, v0, v1, top) in enumerate(((0.3, 2.3, 28.5, 70.9, 4.0), (19.0, 20.4, 28.5, 70.9, 2.8), (0.3, 20.4, 37.0, 38.6, 3.4),
                                                   (0.3, 20.4, 50.0, 51.6, 3.2), (0.3, 20.4, 63.5, 65.1, 3.0), (20.4, 41.0, 69.3, 70.9, 2.0))):
            ragged(u0, v0, u1, v1, top, k)
        kit.box(0.3, 52.0, SLAB, 8.0, 56.5, 5.4, RUBBLE)


# The fountain's rubble back with its high vaulted niche toward Domitian Square (-y), and the re-erected arch before it.
def pollio():
    floor(POLLIO)
    x0, x1, y0, y1 = -27.0, -14.5, -75.0, -70.4
    niche = -20.8

    def body():
        kit.box(x0, y0, SLAB, x1, y1, 5.6, RUBBLE)
        kit.box(niche - 4.2, y0, 5.6, niche + 3.6, y1, 7.6, RUBBLE)

    def cuts():
        with kit.side((x1, y0), (x0, y0)) as length:
            kit.hole(kit.opening(4.2, 2.8, 5.0, 7.1, u=x1 - niche, steps=6), 3.0, RUBBLE_SHADE, VOID)

    kit.carve(body, cuts)
    with kit.side((x1, y0), (x0, y0)):
        kit.prism(arch_ring(x1 - niche, 2.1, 0.5, 5.0), -0.05, 0.15, RUBBLE_SHADE, axis="y")
    for x, w in ((-28.8, 1.6), (-12.7, 1.6)):
        kit.box(x - w / 2, -79.5, SLAB, x + w / 2, y1, 2.6, RUBBLE, top=RUBBLE_SHADE)
    gate_y, half, pier = -78.4, 1.8, 0.9
    for x in (niche - half - pier / 2, niche + half + pier / 2):
        kit.box(x - pier / 2, gate_y - 0.6, SLAB, x + pier / 2, gate_y + 0.6, 3.6, MARBLE)
    kit.prism(arch_ring(niche, half, pier, 3.6), gate_y - 0.6, gate_y + 0.6, MARBLE, axis="y")


# The Hydrekdocheion of Laecanius Bassus: a basin walled on three sides, its parapet toward the square.
def bassus():
    floor(BASSUS)
    for x0, x1, y0, y1, top in ((49.6, 51.0, -70.3, -59.6, 2.2), (37.4, 49.6, -70.3, -69.0, 1.7), (37.4, 49.6, -60.9, -59.6, 1.7)):
        kit.box(x0, y0, SLAB, x1, y1, top, RUBBLE, top=RUBBLE_SHADE)
    kit.box(37.4, -69.0, SLAB, 38.6, -60.9, 1.0, MARBLE, top=MARBLE_SHADE)


def corner():
    floor(CORNER)
    for x0, x1, y0, y1 in ((-56.9, -55.7, -90.5, -31.1), (-56.9, -35.4, -73.7, -72.5), (-56.9, -52.3, -90.5, -89.3),
                           (-43.1, -41.9, -90.5, -72.5), (-49.1, -47.9, -90.5, -79.0), (-56.9, -42.5, -79.6, -78.4)):
        ragged(x0, y0, x1, y1, 2.2, round(x0))


# A pile of fallen blocks where our data has a small unnamed piece at the square's west edge, on its own floor the piece's size.
def pile(x, y, w, d, turn):
    with kit.frame(x, y, turn=turn):
        kit.box(-w / 2, -d / 2, 0.0, w / 2, d / 2, SLAB, RUBBLE, top=RUBBLE_SHADE)
        for x0, x1, y0, y1, z0, z1 in ((-0.45, 0.4, -0.45, 0.3, 0.0, 0.55), (-0.35, 0.2, -0.3, 0.45, 0.55, 1.0), (-0.2, 0.3, -0.2, 0.2, 1.0, 1.3)):
            kit.box(x0 * w, y0 * d, SLAB + z0, x1 * w, y1 * d, SLAB + z1, MARBLE_SHADE, top=MARBLE)


stoa()
edges()
temple()
baths()
pollio()
bassus()
corner()
pile(-0.4, -75.7, 3.2, 6.4, 62.0)

kit.finish("state_agora")
