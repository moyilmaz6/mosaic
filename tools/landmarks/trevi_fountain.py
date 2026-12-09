import math
import random

import kit

STUCCO = "brick"
ROOF = "terracotta"
FRONT = "marble"

AXIS = -13.6
FACE = -12.7
HALF = 24.9

BASE = 3.1
NOBILE = 10.3
ORDER = 15.9
FRIEZE = 18.2
CORNICE = 18.6
WING_TOP = 20.4
WING_CAP = 20.7
ATTIC = 24.5
ATTIC_CAP = 24.9
BALUSTRADE = 26.3
EAVES = 20.4

CENTRE = 1.0
COLUMNS = (5.1, 10.8)
COLUMN_R = 0.8
COLUMN_V = CENTRE + 0.45
BLOCK = 11.6
BAYS = [10.8 + 4.4667 * k for k in range(4)]

OUTLINE = [
    (-38.45, -11.6), (-38.3, 0.3), (-38.1, 14.3), (-21.3, 14.1), (-21.3, 11.2), (-19.0, 11.2), (-19.2, -1.2),
    (-11.8, -1.3), (-11.5, 12.4), (-5.6, 12.3), (-5.1, 23.3), (8.7, 22.4), (5.8, 13.8), (14.5, 13.1),
    (13.9, 7.9), (12.0, 7.7), (11.35, -11.6), (AXIS + 4.0, -11.6), (AXIS + 4.0, -8.9),
    (AXIS - 4.0, -8.9), (AXIS - 4.0, -11.6),
]
ROOFS = [
    (-38.45, -11.6, 11.35, -1.2),
    (-38.3, -1.2, -19.2, 14.2),
    (-11.6, -1.3, 12.3, 12.4),
    (-5.4, 12.3, 6.0, 22.8),
]
WATER = [
    (-29.4, FACE), (-29.4, -24.6), (-28.9, -27.4), (-27.5, -30.0), (-25.3, -32.2), (-22.6, -33.3), (-21.7, -33.5),
    (-4.1, -33.5), (-1.0, -32.9), (0.8, -31.6), (2.1, -29.9), (2.8, -28.1), (4.1, -24.5), (4.1, -20.5),
    (4.6, -16.5), (4.9, -14.0), (4.9, FACE),
]
RIM, RIM_H = 0.8, 0.8
SIDES = [((-38.6, -10.9), (-38.25, 14.3), 6), ((12.15, 7.7), (11.5, -10.9), 4)]
FLOORS = [(0.0, 3.6, 1.4, 0.6, 2.8), (3.6, 10.0, 1.6, 5.2, 8.2), (10.0, 15.6, 1.5, 11.4, 14.0), (15.6, EAVES, 1.3, 16.6, 18.8)]

ROCKS = [(0.0, 11.6), (3.0, 11.2), (6.0, 10.6), (9.0, 10.0), (11.5, 9.0), (13.2, 7.0), (14.3, 4.0), (14.8, 1.5), (15.0, 0.0)]


def hip(x0, y0, x1, y1, z, rise, colour):
    along = x1 - x0 >= y1 - y0
    h = (min(x1 - x0, y1 - y0)) / 2
    if along:
        ym = (y0 + y1) / 2
        r0, r1 = (x0 + h, ym, z + rise), (x1 - h, ym, z + rise)
    else:
        xm = (x0 + x1) / 2
        r0, r1 = (xm, y0 + h, z + rise), (xm, y1 - h, z + rise)
    a, b, c, d = (x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)
    verts = kit._Verts()
    if along:
        faces = [([a, b, r1, r0], (0, -1, 1)), ([c, d, r0, r1], (0, 1, 1)), ([d, a, r0], (-1, 0, 1)), ([b, c, r1], (1, 0, 1))]
    else:
        faces = [([b, c, r1, r0], (1, 0, 1)), ([d, a, r0, r1], (-1, 0, 1)), ([a, b, r0], (0, -1, 1)), ([c, d, r1], (0, 1, 1))]
    for points, toward in faces:
        unique = [p for n, p in enumerate(points) if p not in points[:n]]
        kit._facing(unique, toward, colour, verts)
    kit._facing([a, d, c, b], (0, 0, -1), colour, verts)


def figure(x, y, z, height, colour="marble", width=1.0, segments=8):
    s, w = height / 3.6, width
    profile = [
        (0.55 * w, 0.0), (0.5 * w, 0.25), (0.42 * w, 0.5), (0.5 * w, 1.6), (0.55 * w, 2.5), (0.4 * w, 2.85),
        (0.18 * w, 2.95), (0.26 * w, 3.15), (0.2 * w, 3.45), (0.0, 3.6),
    ]
    kit.lathe([(r * s, z + h * s) for r, h in profile], colour, x, y, segments)


def rock(x, y, height, radius, rnd, colour="travertine"):
    sides = rnd.choice((5, 6, 7))
    start = rnd.uniform(0, 2 * math.pi)
    angles = [start + 2 * math.pi * (k + rnd.uniform(-0.2, 0.2)) / sides for k in range(sides)]
    low = [(x + radius * f * math.cos(t), y + radius * f * math.sin(t), 0.0) for t, f in ((t, rnd.uniform(0.8, 1.15)) for t in angles)]
    shoulder = height * rnd.uniform(0.5, 0.75)
    high = [(x + (p[0] - x) * rnd.uniform(0.55, 0.8), y + (p[1] - y) * rnd.uniform(0.55, 0.8), shoulder * rnd.uniform(0.85, 1.1)) for p in low]
    apex = (x + radius * rnd.uniform(-0.3, 0.3), y + radius * rnd.uniform(-0.3, 0.3), height)
    verts = kit._Verts()
    for i in range(sides):
        j = (i + 1) % sides
        out = ((low[i][0] + low[j][0]) / 2 - x, (low[i][1] + low[j][1]) / 2 - y, 0.3)
        kit._facing([low[i], low[j], high[j], high[i]], out, colour, verts)
        mid = ((high[i][0] + high[j][0]) / 2 - x, (high[i][1] + high[j][1]) / 2 - y, 1.0)
        kit._facing([high[i], high[j], apex], mid, colour, verts)


def outset(points, d):
    out = []
    for i, p in enumerate(points):
        a, b = points[max(0, i - 1)], points[min(len(points) - 1, i + 1)]
        dx, dy = b[0] - a[0], b[1] - a[1]
        n = math.hypot(dx, dy)
        out.append((p[0] + d * dy / n, p[1] - d * dx / n))
    return out


def front(u):
    u = abs(u)
    for (u0, v0), (u1, v1) in zip(ROCKS, ROCKS[1:]):
        if u0 <= u <= u1:
            return v0 + (v1 - v0) * (u - u0) / (u1 - u0)
    return 0.0


def palace():
    kit.prism(OUTLINE, 0.0, EAVES, STUCCO, cap=ROOF)
    for a, b, count in SIDES:
        for z0, z1, width, sill, head in FLOORS:
            kit.openings(kit.Line(a, b), count, z0, z1, width, sill, head, STUCCO, "void", depth=0.4, back=0.3)
    for x0, y0, x1, y1 in ROOFS:
        hip(x0, y0, x1, y1, EAVES - 0.05, 0.25 * min(x1 - x0, y1 - y0), ROOF)


def wings():
    for s in (-1, 1):
        def band(z0, z1, width, sill, head, depth=0.5):
            line = kit.Line((BAYS[0], 0.0), (BAYS[-1], 0.0)) if s > 0 else kit.Line((-BAYS[-1], 0.0), (-BAYS[0], 0.0))
            kit.openings(line, 3, z0, z1, width, sill, head, FRONT, "void", depth=depth, back=1.8 - depth)

        band(0.0, BASE, 1.3, 0.4, 2.5)
        band(BASE, NOBILE, 1.8, 5.6, 8.5)
        band(NOBILE, ORDER, 1.7, 12.6, 15.0)
        band(CORNICE, WING_TOP, 1.2, 18.9, 20.0, depth=0.4)
        lo, hi = sorted((s * BAYS[-1], s * HALF))
        kit.box(lo, -1.8, 0.0, hi, 0.0, WING_TOP, FRONT)
        lo, hi = sorted((s * BAYS[0], s * HALF))
        kit.box(lo, -1.8, ORDER, hi, 0.25, FRIEZE, FRONT)
        kit.box(lo, -1.8, FRIEZE, hi, 0.8, CORNICE, FRONT)
        kit.box(lo, -1.8, WING_TOP, hi, 0.4, WING_CAP, FRONT)
        kit.box(lo, -1.8, BASE - 0.35, hi, 0.3, BASE, FRONT)
        for u in BAYS[1:]:
            u = s * min(u, HALF - 0.7)
            kit.box(u - 0.8, 0.0, 0.0, u + 0.8, 0.55, BASE, FRONT)
            kit.box(u - 0.65, 0.0, BASE, u + 0.65, 0.4, ORDER - 1.3, FRONT)
            kit.box(u - 0.85, 0.0, ORDER - 1.3, u + 0.85, 0.6, ORDER, FRONT)
        for a, b in zip(BAYS, BAYS[1:]):
            u = s * (a + b) / 2
            kit.box(u - 1.25, 0.0, 3.6, u + 1.25, 0.35, 5.5, FRONT)
            with kit.frame(u, 0.0):
                kit.prism([(-1.4, 8.8), (1.4, 8.8), (0.0, 9.9)], 0.0, 0.4, FRONT, axis="y")
            kit.box(u - 1.2, 0.0, 11.1, u + 1.2, 0.55, 12.5, FRONT)


def centre():
    for s in (-1, 1):
        lo, hi = sorted((s * COLUMNS[0], s * COLUMNS[1]))
        line = kit.Line((lo, CENTRE), (hi, CENTRE))
        kit.openings(line, 1, 0.0, NOBILE, 2.6, 3.6, 9.4, FRONT, "travertine_shade", depth=1.2, back=2.0)
        kit.openings(line, 1, NOBILE, ORDER, 3.0, 11.0, 14.4, FRONT, "marble", depth=0.3, back=2.9)
        lo, hi = sorted((s * COLUMNS[1], s * BLOCK))
        kit.box(lo, -2.6, 0.0, hi, CENTRE, ORDER, FRONT)
        figure(s * 7.95, CENTRE - 0.75, 3.7, 5.2, width=1.15)
        lo, hi = sorted((s * COLUMNS[0], s * BLOCK))
        kit.box(lo, -2.6, NOBILE - 0.35, hi, CENTRE + 0.3, NOBILE, FRONT)
        lo, hi = sorted((s * 2.4, s * 3.8))
        kit.box(lo, -3.0, NOBILE, hi, CENTRE, NOBILE + 0.7, FRONT)
    kit.openings(
        kit.Line((-COLUMNS[0], CENTRE), (COLUMNS[0], CENTRE)), 1, 0.0, ORDER, 7.6, 0.0, 14.6,
        FRONT, "travertine_shade", depth=3.6, back=0.6, arch=True, segments=12,
    )
    for s in (-1, 1):
        for u in COLUMNS:
            u *= s
            kit.box(u - 1.15, CENTRE - 0.2, 0.0, u + 1.15, COLUMN_V + 1.15, BASE, FRONT)
            kit.column(u, COLUMN_V, BASE, ORDER - BASE, COLUMN_R, FRONT, segments=12)
            kit.box(u - 1.2, CENTRE, ORDER, u + 1.2, COLUMN_V + 1.05, FRIEZE, FRONT)
            kit.box(u - 1.4, CENTRE, FRIEZE, u + 1.4, COLUMN_V + 1.35, CORNICE, FRONT)
            figure(u, COLUMN_V + 0.4, CORNICE, 3.6)
            kit.box(u - 1.1, CENTRE, CORNICE, u + 1.1, CENTRE + 0.4, ATTIC, FRONT)
        for v in (0.1, -1.7):
            kit.column(s * 3.0, v, BASE, NOBILE - BASE, 0.42, FRONT, segments=10)
    kit.box(-BLOCK - 0.3, -2.6, ORDER, BLOCK + 0.3, CENTRE + 0.3, FRIEZE, FRONT)
    kit.box(-BLOCK - 0.6, -2.6, FRIEZE, BLOCK + 0.6, CENTRE + 0.7, CORNICE, FRONT)
    kit.box(-3.8, -3.0, 0.0, 3.8, CENTRE, 2.6, "travertine_shade")


def attic():
    for lo, hi, width, sill, head in ((-BLOCK, -COLUMNS[0], 3.0, 20.0, 22.6), (-COLUMNS[0], COLUMNS[0], 8.0, 20.3, 23.0), (COLUMNS[0], BLOCK, 3.0, 20.0, 22.6)):
        kit.openings(kit.Line((lo, CENTRE), (hi, CENTRE)), 1, CORNICE, ATTIC, width, sill, head, FRONT, "travertine_shade", depth=0.3, back=3.3)
    kit.box(-BLOCK - 0.4, -3.3, ATTIC, BLOCK + 0.4, CENTRE + 0.5, ATTIC_CAP, FRONT)
    kit.openings(
        kit.Line((-BLOCK, CENTRE), (BLOCK, CENTRE)), 9, ATTIC_CAP, BALUSTRADE, 1.6, ATTIC_CAP + 0.25, BALUSTRADE - 0.3,
        FRONT, "travertine_shade", depth=0.3, back=0.25,
    )
    for s in (-1, 1):
        kit.box(s * BLOCK - 0.55, -3.0, ATTIC_CAP, s * BLOCK, CENTRE, BALUSTRADE, FRONT)
    kit.box(-BLOCK, -3.0, ATTIC_CAP, BLOCK, -2.45, BALUSTRADE, FRONT)
    kit.box(-3.6, -0.8, ATTIC_CAP, 3.6, CENTRE + 0.3, 27.0, "marble")
    with kit.frame(0.0, CENTRE - 0.2):
        shield = [(1.15 * math.sin(math.radians(a)), 28.3 + 1.5 * math.cos(math.radians(a))) for a in range(0, 360, 30)]
        kit.prism(shield, -0.4, 0.5, "marble", axis="y")
    kit.lathe([(0.75, 29.6), (0.6, 30.3), (0.3, 30.8), (0.0, 31.0)], "marble", 0.0, CENTRE, segments=8)
    for s in (-1, 1):
        kit.clumps([(0.0, 0.0, 0.0, 1.25, 0.8, 0.9), (s * -0.4, 0.0, 1.1, 0.6, 0.5, 0.8)], "marble", s * 3.0, CENTRE - 0.1, 27.9)


def scogliera():
    rnd = random.Random(7)
    outline = [(-15.0, -0.5)] + [(-u, v) for u, v in reversed(ROCKS[1:])] + ROCKS + [(15.0, -0.5)]
    kit.prism(outline, 0.0, 0.9, "travertine_shade")
    for r, top in ((7.4, 0.7), (5.8, 1.5), (4.3, 2.3), (3.0, 3.0)):
        arc = [(r * math.sin(math.radians(a)), 4.0 + r * math.cos(math.radians(a))) for a in range(-90, 91, 15)]
        kit.prism([(-r, 1.0)] + arc + [(r, 1.0)], 0.0, top, "travertine")
    v = 1.0
    while v < 11.5:
        u = -14.0 + rnd.uniform(0.0, 1.0)
        while u < 14.0:
            x, y = u + rnd.uniform(-0.6, 0.6), v + rnd.uniform(-0.5, 0.5)
            edge_v = front(x)
            cascade = abs(x) < 4.8 and y > 3.2
            if y < edge_v - 0.6 and not cascade:
                t = max(0.0, y) / max(edge_v, 1.0)
                near = 5.4 if abs(x) > 9.0 else 4.0
                h = (near + (1.0 - near) * t) * rnd.uniform(0.8, 1.15)
                rock(x, y, h, rnd.uniform(1.4, 2.0), rnd)
            u += rnd.uniform(2.0, 2.6)
        v += 2.1
    kit.clumps([(0.0, 0.0, 0.0, 2.0, 1.5, 0.6)], "marble", 0.0, 1.8, 3.1)
    figure(0.0, -0.6, 3.4, 5.8, width=1.5)
    for s in (-1, 1):
        kit.clumps([(0.0, 0.0, 0.0, 0.85, 1.7, 0.85), (0.0, 1.5, 1.1, 0.5, 0.7, 1.0)], "marble", s * 4.8, 5.8, 3.2)
        kit.clumps([(0.0, 0.0, 0.0, 0.7, 0.7, 1.1)], "marble", s * 7.6, 6.4, 3.0)


def rim():
    kit.prism(WATER + outset(WATER, RIM)[::-1], 0.0, RIM_H, "travertine")


palace()
rim()
with kit.frame(AXIS, FACE, turn=180):
    wings()
    centre()
    attic()
    scogliera()

kit.finish("trevi_fountain")
