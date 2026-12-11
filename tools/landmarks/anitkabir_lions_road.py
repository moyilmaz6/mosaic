import math

from mathutils import Vector

import kit

STONE, DARK, ROOF, BRONZE, LION, JUNIPER, LAWN = "honey", "bronze_dark", "lead", "bronze_dark", "marble", "cypress", "birch"
WHITE = "travertine"
FIGURE, FIGURE_HEIGHT, ROSES = LION, 4.5, JUNIPER

P = 0.10
FL = P + 0.54
CORNICE = FL + 7.2

JOIN, RISERS, TREAD = 137.5, 6, 0.4
STEP_FOOT = JOIN - RISERS * TREAD
ROAD, BED, WALL, BELT = 6.4, 9.4, 10.0, 24.5
WALL_TOP, CROWN, BELT_END = 1.0, 6.5, 124.0
ROSE_IN, ROSE_TOP = 7.9, 0.45
STAIR_FOOT, STAIR_TOP = -137.6, -121.8
TOWER_X, TOWER_IN, TOWER_OUT = (STAIR_TOP, STAIR_TOP + 13.3), 13.75, 25.75
COURT_END = -107.3
GROUP_X, GROUP_Y, GROUP_BASE, GROUP_SLAB = (-111.9, COURT_END), (6.1, 8.9), 1.0, 0.2

PAIRS = [-77.62 + 36.32 * k for k in range(6)]
LION_Y, LION_GAP, PAIR_HALF = 7.65, 3.0, 3.5
PLINTH, SLAB, LION_RISE = 0.4, 0.17, 1.2


def _round(a, power):
    c, s = math.cos(a), math.sin(a)
    e = 2.0 / power
    return math.copysign(abs(c) ** e, c), math.copysign(abs(s) ** e, s)


# A tube along y through upright sections (y, z, half-width, half-height) centred on x, squared by `power` (2: an ellipse); a zero section closes it to a point.
def hull(sections, colour, x=0.0, segments=12, power=2.0):
    corners = [_round(2 * math.pi * j / segments, power) for j in range(segments)]
    rings = [[(x + w * c, y, z + h * s) for c, s in corners] for y, z, w, h in sections]
    with kit.welded():
        for (ya, za, *_), (yb, zb, *_), a, b in zip(sections, sections[1:], rings, rings[1:]):
            mid = Vector((x, (ya + yb) / 2, (za + zb) / 2))
            for j in range(segments):
                k = (j + 1) % segments
                quad = [a[j], a[k], b[k], b[j]]
                centre = sum((Vector(q) for q in quad), Vector()) / 4
                kit.face(quad, centre - mid, colour, smooth=True)


def rounded(cx, cy, rx, ry, power=3.0, n=16):
    return [(cx + rx * c, cy + ry * s) for c, s in (_round(2 * math.pi * k / n, power) for k in range(n))]


# The mane's plan rings (z, front, back, half-width): its front near upright behind the face, its back falling to the shoulders.
MANE = [(0.08, 0.92, 0.5, 0.4), (0.3, 0.98, 0.36, 0.45), (0.55, 1.0, 0.3, 0.47), (0.75, 1.0, 0.36, 0.46), (0.88, 0.99, 0.46, 0.44), (0.96, 0.97, 0.55, 0.4), (1.0, 0.93, 0.62, 0.33)]

# The body's sections (y, top, half-width) on the slab, the rump blunt and the haunch high, the back dipping to the mane.
BODY = [(-1.3, 0.72, 0.43), (-1.1, 0.76, 0.47), (-0.85, 0.74, 0.46), (-0.55, 0.63, 0.36), (-0.2, 0.58, 0.32), (0.1, 0.6, 0.35), (0.35, 0.64, 0.41)]
RUMP = [(-1.42, 0.36, 0.0, 0.0), (-1.415, 0.36, 0.2, 0.2), (-1.395, 0.36, 0.32, 0.3), (-1.36, 0.36, 0.38, 0.345)]
FORELEG = [(0.45, 0.11, 0.0, 0.0), (0.55, 0.11, 0.15, 0.11), (1.3, 0.11, 0.15, 0.11), (1.4, 0.105, 0.14, 0.1), (1.43, 0.1, 0.11, 0.08), (1.445, 0.1, 0.0, 0.0)]
FACE = [(0.85, 0.69, 0.0, 0.0), (0.9, 0.69, 0.26, 0.27), (1.15, 0.69, 0.255, 0.265), (1.21, 0.69, 0.235, 0.245), (1.235, 0.69, 0.18, 0.19), (1.245, 0.69, 0.0, 0.0)]
MUZZLE = [(1.0, 0.56, 0.0, 0.0), (1.05, 0.56, 0.17, 0.1), (1.27, 0.56, 0.16, 0.095), (1.31, 0.56, 0.12, 0.07), (1.32, 0.56, 0.0, 0.0)]


def _risen(sections):
    return [(y, z * LION_RISE, w, h * LION_RISE) for y, z, w, h in sections]


# A couchant lion on its slab top at z = 0, facing +y: the long body widening to its haunch, the square face framed by its mane, the open mouth dark, the forelegs flat before it.
def lion():
    hull(_risen(RUMP + [(y, top / 2, w, top / 2) for y, top, w in BODY] + [(0.45, 0.33, 0.0, 0.0)]), LION, segments=14, power=2.5)
    for sx in (1, -1):
        hull(_risen(FORELEG), LION, x=sx * 0.25, segments=8, power=3.0)
    kit.loft([(z * LION_RISE, rounded(0.0, (f + b) / 2, w, (f - b) / 2, power=4.0)) for z, f, b, w in MANE], LION, cap=LION)
    for sx in (1, -1):
        kit.blob(0.09, 0.1, LION, sx * 0.3, 0.86, 1.15, segments=8, steps=4)
    hull(_risen(FACE), LION, segments=12, power=3.5)
    hull(_risen(MUZZLE), LION, segments=10, power=3.0)
    kit.box(-0.09, 1.305, 0.63, 0.09, 1.325, 0.73, DARK)


def pedestal():
    kit.box(-0.8, -1.8, P, 0.8, 1.8, P + PLINTH, STONE)
    kit.box(-0.62, -1.58, P + PLINTH, 0.62, 1.58, P + PLINTH + SLAB, LION)


def spear(x, y, z):
    kit.lathe([(0.22, z), (0.22, z + 0.5), (0.5, z + 0.75), (0.42, z + 1.3), (0.0, z + 2.3)], BRONZE, x, y, segments=8, smooth=False)


def opening(a, b, u, width, sill, head, band):
    with kit.side(a, b):
        outline = kit.opening(width, sill, head, head, u=u)
        kit.prism(outline, 0.0, 0.08, DARK, axis="y")
        kit.surround(outline, band, 0.2, WHITE)
        top = head + band
        kit.prism(kit.opening(width + 2 * band, top, top, top + width / 2 + band, u=u), 0.0, 0.2, WHITE, axis="y")


def tower(x0, x1, y0, y1):
    kit.box(x0, y0, 0.0, x1, y1, CORNICE - 0.35, STONE)
    kit.box(x0 - 0.3, y0 - 0.3, CORNICE - 0.35, x1 + 0.3, y1 + 0.3, CORNICE, STONE)
    kit.box(x0 - 0.1, y0 - 0.1, CORNICE - 1.0, x1 + 0.1, y1 + 0.1, CORNICE - 0.35, WHITE)
    rise = 1.2
    kit.hip(x0 - 0.3, x1 + 0.3, y0 - 0.3, y1 + 0.3, CORNICE, rise, ROOF)
    spear((x0 + x1) / 2, (y0 + y1) / 2, CORNICE + rise - 0.1)


def _jitter(i, j):
    return math.sin(i * 12.9898 + j * 78.233) * 43758.5453 % 1.0


# A belt of conical crowns over x0..x1, y0..y1 in staggered rows `spacing` apart, about `height` tall, sampled every `step`, its sides upright.
def canopy(x0, x1, y0, y1, height, spacing, colour, step=1.0):
    y0, y1 = sorted((y0, y1))
    rows = max(1, round((y1 - y0) / spacing))
    crowns = {}
    for j in range(rows):
        cy = y0 + (y1 - y0) * (j + 0.5) / rows
        for i in range(round((x1 - x0) / spacing)):
            cx = x0 + spacing * (i + 0.5 * (j % 2) + 0.25)
            cx += spacing * 0.3 * (_jitter(i + 7, j) - 0.5)
            crowns.setdefault(round(cx / spacing), []).append((cx, cy + spacing * 0.25 * (_jitter(i, j + 5) - 0.5), height * (0.8 + 0.35 * _jitter(i, j)), spacing * (0.66 + 0.14 * _jitter(j, i))))

    def at(x, y):
        k = round(x / spacing)
        z = 0.0
        for c in crowns.get(k - 1, []) + crowns.get(k, []) + crowns.get(k + 1, []):
            t = math.hypot(x - c[0], y - c[1]) / c[3]
            if t < 1.0:
                z = max(z, c[2] * (1.0 - t ** 1.6) ** 0.7)
        return (x, y, max(z, 0.3 * height))

    nx, ny = max(2, round((x1 - x0) / step)), max(2, round((y1 - y0) / step))
    grid = [[at(x0 + (x1 - x0) * i / nx, y0 + (y1 - y0) * j / ny) for j in range(ny + 1)] for i in range(nx + 1)]
    with kit.welded():
        for i in range(nx):
            for j in range(ny):
                kit.face([grid[i][j], grid[i + 1][j], grid[i + 1][j + 1], grid[i][j + 1]], (0.0, 0.0, 1.0), colour, smooth=True)
    sides = [
        ([grid[i][0] for i in range(nx + 1)], (0.0, y0 - y1, 0.0)),
        ([grid[i][ny] for i in range(nx + 1)], (0.0, y1 - y0, 0.0)),
        ([grid[0][j] for j in range(ny + 1)], (-1.0, 0.0, 0.0)),
        ([grid[nx][j] for j in range(ny + 1)], (1.0, 0.0, 0.0)),
    ]
    for rim, out in sides:
        with kit.welded():
            for a, b in zip(rim, rim[1:]):
                kit.face([a, b, (b[0], b[1], 0.0), (a[0], a[1], 0.0)], out, colour)


def paving():
    kit.box(STAIR_FOOT, -TOWER_OUT, 0.0, STAIR_TOP, TOWER_OUT, P, WHITE)
    kit.box(STAIR_TOP, -TOWER_IN, 0.0, COURT_END, TOWER_IN, P, WHITE)
    kit.box(COURT_END, -ROAD, 0.0, STEP_FOOT, ROAD, P, WHITE)
    rise = (FL - P) / RISERS
    steps = [(STEP_FOOT, 0.0)]
    for k in range(RISERS):
        x, z = STEP_FOOT + k * TREAD, P + (k + 1) * rise
        steps += [(x, z), (x + TREAD, z)]
    kit.prism(steps + [(JOIN, 0.0)], -ROAD, ROAD, WHITE, axis="y")


# The road's two sides: lawn strips with roses along the low wall and the lions' paved bays, the wall, the junipers beyond.
def verges():
    edges = [COURT_END] + [e for c in PAIRS for e in (c - PAIR_HALF, c + PAIR_HALF)] + [JOIN]
    for s in (1, -1):
        y0, y1 = sorted((s * ROAD, s * BED))
        r0, r1 = sorted((s * ROSE_IN, s * BED))
        for a, b in zip(edges[::2], edges[1::2]):
            kit.box(a, y0, 0.0, b, y1, P, LAWN)
            kit.box(a + 0.4, r0, P, b - 0.4, r1, P + ROSE_TOP, ROSES)
        for c in PAIRS:
            kit.box(c - PAIR_HALF, y0, 0.0, c + PAIR_HALF, y1, P, WHITE)
        y0, y1 = sorted((s * BED, s * WALL))
        kit.box(COURT_END, y0, 0.0, STEP_FOOT, y1, WALL_TOP, STONE)
        canopy(COURT_END, BELT_END, s * WALL, s * BELT, CROWN, 3.0, JUNIPER)


def lions():
    for c in PAIRS:
        for x in (c - LION_GAP, c + LION_GAP):
            for s in (1, -1):
                with kit.frame(x, s * LION_Y, turn=0.0 if s < 0 else 180.0):
                    pedestal()
                    with kit.frame(z=PLINTH + SLAB):
                        lion()


BODIES = {
    "greatcoat": [(0.27, 0.3), (0.25, 0.7), (0.22, 0.98), (0.22, 1.04), (0.235, 1.26), (0.245, 1.41), (0.11, 1.49), (0.075, 1.53), (0.07, 1.58)],
    "coat": [(0.235, 0.55), (0.235, 0.75), (0.215, 0.98), (0.215, 1.04), (0.225, 1.26), (0.24, 1.41), (0.11, 1.49), (0.075, 1.53), (0.07, 1.58)],
    "cloak": [(0.37, 0.45), (0.36, 0.75), (0.34, 1.05), (0.32, 1.3), (0.32, 1.39), (0.27, 1.44), (0.11, 1.49), (0.075, 1.53), (0.07, 1.58)],
    "dress": [(0.27, 0.0), (0.26, 0.4), (0.22, 0.8), (0.19, 1.02), (0.205, 1.26), (0.21, 1.37), (0.09, 1.45), (0.07, 1.5), (0.068, 1.56)],
}


# A mourner `height` tall facing +y at the origin (its right at +x): soldier, youth (a book held to the chest), peasant (felt cloak, staff in the left hand), woman, weeping (a hand to her face), offering (a bowl held out); `wreath` 1 or -1 lowers the hand on that side to hold the garland.
def figure(kind, height, wreath=0):
    s = height / 1.8
    dress = {"soldier": "greatcoat", "youth": "coat", "peasant": "cloak"}.get(kind, "dress")

    def p(x, y, z):
        return (s * x, s * y, s * z)

    def limb(points, radii, cap=True, segments=8):
        kit.tube([p(*q) for q in points], [s * r for r in radii], FIGURE, segments=segments, cap=cap)

    if dress != "dress":
        for sx in (1, -1):
            limb([(sx * 0.1, 0.0, 0.95), (sx * 0.1, 0.0, 0.48), (sx * 0.1, 0.01, 0.06)], [0.125, 0.105, 0.09], cap=False)
            limb([(sx * 0.09, -0.05, 0.045), (sx * 0.09, 0.15, 0.045)], [0.07, 0.06])
    kit.lathe([(s * r * 1.15, s * z) for r, z in BODIES[dress]], FIGURE, segments=12, squash=0.84 if dress == "cloak" else 0.78)
    kit.blob(s * 0.098, s * 0.118, FIGURE, *p(0.0, 0.04, 1.64), segments=10, steps=5)
    if kind == "soldier":
        kit.lathe([(s * 0.15, s * 1.66), (s * 0.145, s * 1.7), (s * 0.125, s * 1.78), (s * 0.07, s * 1.83), (0.0, s * 1.84)], FIGURE, 0.0, s * 0.03, segments=12)
    elif kind == "youth":
        kit.blob(s * 0.104, s * 0.075, FIGURE, *p(0.0, 0.02, 1.69), segments=10, steps=4)
    elif kind == "peasant":
        kit.blob(s * 0.11, s * 0.09, FIGURE, *p(0.0, 0.03, 1.71), segments=10, steps=4)
    else:
        kit.lathe([(s * r, s * z) for r, z in ((0.24, 1.34), (0.2, 1.4), (0.165, 1.47), (0.155, 1.56), (0.15, 1.66), (0.13, 1.74), (0.08, 1.79), (0.0, 1.805))], FIGURE, 0.0, s * -0.07, segments=12, squash=0.8)
        kit.blob(s * 0.12, s * 0.13, FIGURE, *p(0.0, 0.05, 1.65), segments=12, steps=5)
    shoulder = 0.19 if dress == "dress" else 0.215
    for sx in (1, -1):
        if kind == "youth" and sx < 0:
            limb([(-shoulder, 0.0, 1.4), (-0.25, 0.06, 1.16), (-0.08, 0.2, 1.15)], [0.072, 0.064, 0.056])
            kit.box(*p(-0.15, 0.17, 1.0), *p(0.02, 0.25, 1.3), FIGURE)
        elif kind == "peasant":
            if sx < 0:
                limb([(-0.27, 0.06, 1.2), (-0.33, 0.13, 1.02)], [0.06, 0.055])
                kit.bar(p(-0.34, 0.14, 0.0), p(-0.34, 0.14, 1.5), s * 0.03, FIGURE, sides=6)
        elif kind == "weeping" and sx > 0:
            limb([(shoulder, 0.0, 1.37), (0.23, 0.14, 1.18), (0.05, 0.14, 1.6)], [0.065, 0.058, 0.05])
        elif kind == "offering" and sx > 0:
            limb([(shoulder, 0.0, 1.37), (0.22, 0.1, 1.14), (0.15, 0.42, 1.17)], [0.065, 0.058, 0.05])
            kit.lathe([(0.0, s * 1.15), (s * 0.12, s * 1.17), (s * 0.15, s * 1.25)], FIGURE, s * 0.15, s * 0.47, segments=12, smooth=False)
        else:
            hand = (sx * 0.31, 0.12, 0.95) if wreath == sx else (sx * 0.24, 0.06, 0.9)
            limb([(sx * shoulder, 0.0, 1.4 if dress != "dress" else 1.37), (sx * 0.27, 0.04, 1.15), hand], [0.072, 0.064, 0.056])


# A group's figures on their slab, facing +y with the viewer's left at +x: (kind, x, y, wreath); the women's garland of wheat hangs between the side women's inner hands.
GROUPS = {
    "men": [("youth", 1.3, 0.25, 0), ("peasant", 0.0, -0.4, 0), ("soldier", -1.3, 0.25, 0)],
    "women": [("offering", 1.4, 0.25, -1), ("weeping", 0.0, -0.35, 0), ("wreath", -1.4, 0.25, 1)],
}


def garland(height):
    s = height / 1.8
    half = [(1.4 - 0.31 * s, 0.25 + 0.12 * s, 0.95 * s), (0.62, 0.62, 1.55), (0.56, 0.68, 0.75), (0.47, 0.7, 0.3), (0.3, 0.7, 0.14)]
    points = half + [(0.0, 0.7, 0.13)] + [(-x, y, z) for x, y, z in reversed(half)]
    kit.tube(points, [0.1] + [0.14] * (len(points) - 2) + [0.1], FIGURE, segments=8, cap=True)


# The entrance: the Freedom (+y) and Independence (-y) towers, doors on their inner and outer faces and a window, the men's and the women's groups on their pedestals facing each other across the axis.
def entrance():
    x0, x1 = TOWER_X
    for s in (1, -1):
        y0, y1 = sorted((s * TOWER_IN, s * TOWER_OUT))
        tower(x0, x1, y0, y1)
        inner = ((x1, TOWER_IN), (x0, TOWER_IN)) if s > 0 else ((x0, -TOWER_IN), (x1, -TOWER_IN))
        opening(*inner, (x1 - x0) / 2, 2.2, FL, FL + 4.0, 0.35)
        front = ((x0, y0), (x0, y1))
        opening(*front, (TOWER_OUT - TOWER_IN) / 2, 2.2, FL, FL + 4.0, 0.35)
        y0, y1 = sorted((s * GROUP_Y[0], s * GROUP_Y[1]))
        gx = (GROUP_X[0] + GROUP_X[1]) / 2
        kit.box(GROUP_X[0], y0, 0.0, GROUP_X[1], y1, P + GROUP_BASE, STONE)
        kit.box(gx - 2.15, y0 + 0.35, P + GROUP_BASE, gx + 2.15, y1 - 0.35, P + GROUP_BASE + GROUP_SLAB, FIGURE)
        with kit.frame(gx, (y0 + y1) / 2, P + GROUP_BASE + GROUP_SLAB, turn=180.0 if s > 0 else 0.0):
            for kind, x, y, wreath in GROUPS["men" if s > 0 else "women"]:
                with kit.frame(x, y):
                    figure(kind, FIGURE_HEIGHT, wreath)
            if s < 0:
                garland(FIGURE_HEIGHT)


paving()
verges()
entrance()
lions()

kit.finish("anitkabir_lions_road")
