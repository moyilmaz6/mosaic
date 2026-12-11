import math
from dataclasses import dataclass

import kit

STONE, REVEAL, GLASS, ROOF, DOOR = "travertine", "travertine_shade", "glass", "copper_dark", "gilt"

LAYER = 0.6
EAVES_OUT = 1.0
BAY, WIDTH = 4.2, 1.6
FIVE = [(1.2, 3.8), (6.0, 8.4), (10.2, 12.6), (14.4, 16.8), (18.6, 20.8)]
FOUR = FIVE[:4]
TALL, LOW = 22.0, 17.8

TERRACE = 2.4
HALL_TOP = 26.4
PORTICO = (-26.2, 26.2)
PORTICO_WALL, PILLAR_FRONT, PILLAR_DEPTH = 20.5, 24.2, 2.2
PILLAR_TOP = 20.2
PORTICO_ROWS = [(TERRACE, 7.6), (9.6, 12.4), (14.0, 16.8)]

APSE = (-47.0, -39.4)
APSE_R = 20.6


@dataclass
class Mass:
    x0: float
    x1: float
    y0: float
    y1: float
    top: float
    rows: list
    base: float = 0.0
    roof: bool = True
    front: bool = False


def bridge(x0, x1, y0, y1):
    return Mass(x0, x1, y0, y1, TALL, FIVE[2:], base=8.6, roof=False)


MASSES = [
    Mass(-44.0, 42.0, 4.0, 19.7, TALL, FIVE),
    Mass(PORTICO[0], PORTICO[1], -6.0, PORTICO_WALL, HALL_TOP, PORTICO_ROWS, front=True),
    Mass(-13.0, 13.0, -45.0, -6.0, HALL_TOP, FIVE + [(22.4, 24.4)]),
    Mass(-38.7, -26.0, -45.0, 4.0, TALL, FIVE),
    Mass(26.0, 38.2, -45.0, 4.0, TALL, FIVE),
    Mass(-38.9, 38.7, -73.5, -45.0, TALL, FIVE),
    Mass(-26.9, 26.0, -86.6, -73.5, TALL, FIVE),
    Mass(-9.8, 10.3, -92.8, -86.6, TALL, FIVE),
    Mass(APSE[0], -38.7, APSE[1] - APSE_R, APSE[1] + APSE_R, LOW, FOUR, roof=False),
    Mass(38.7, 86.6, -56.0, -23.5, LOW, FOUR),
    Mass(-58.0, -38.7, 3.5, 18.5, TALL, FIVE),
    Mass(38.0, 61.7, -0.8, 15.4, TALL, FIVE),
    Mass(-60.3, -44.0, 18.5, 40.0, TALL, FIVE, roof=False),
    bridge(-60.3, -44.0, 40.0, 56.0),
    Mass(-60.3, -44.0, 56.0, 82.0, TALL, FIVE, roof=False),
    Mass(-106.4, -60.3, 63.7, 93.6, LOW, FOUR),
    Mass(-123.0, -58.0, 18.3, 33.0, TALL, FIVE),
    Mass(-123.0, -109.0, 3.0, 18.3, TALL, FIVE),
    Mass(41.8, 59.4, 15.4, 40.0, TALL, FIVE, roof=False),
    bridge(41.8, 59.4, 40.0, 56.0),
    Mass(41.8, 59.4, 56.0, 83.7, TALL, FIVE, roof=False),
    Mass(58.2, 105.8, 76.6, 92.9, LOW, FOUR),
    Mass(87.7, 105.8, 66.0, 76.6, LOW, FOUR),
    Mass(59.4, 123.8, 15.4, 33.5, TALL, FIVE),
    Mass(106.0, 123.8, -1.2, 15.4, TALL, FIVE),
]

# The forward wings carry one roof over their bridges.
WING_ROOFS = [(-60.3, -44.0, 18.5, 82.0), (41.8, 59.4, 15.4, 83.7)]

# What hides a face without being a Mass: the apse's half drum.
BLOCKERS = [Mass(APSE[0] - 19.0, APSE[0], APSE[1] - 19.0, APSE[1] + 19.0, LOW, [])]


def rect(x0, y0, x1, y1, grow=0.0):
    return [(x0 - grow, y0 - grow), (x1 + grow, y0 - grow), (x1 + grow, y1 + grow), (x0 - grow, y1 + grow)]


# The four faces of a mass as (a, b, axis of the face line, line, outward sign), outside on the left of a to b.
def faces(m):
    return [
        ((m.x1, m.y0), (m.x0, m.y0), "y", m.y0, -1),
        ((m.x1, m.y1), (m.x1, m.y0), "x", m.x1, 1),
        ((m.x0, m.y1), (m.x1, m.y1), "y", m.y1, 1),
        ((m.x0, m.y0), (m.x0, m.y1), "x", m.x0, -1),
    ]


# The stretches (u0, u1) of a face, u from a, that no other mass stands against between za and zb.
def exposed(m, a, b, axis, line, sign, za, zb):
    length = math.dist(a, b)
    along = 0 if axis == "y" else 1
    step = 1.0 if b[along] > a[along] else -1.0
    gaps = []
    for o in MASSES + BLOCKERS:
        if o is m or o.base > za + 0.01 or o.top < zb - 0.01:
            continue
        lo, hi = (o.y0, o.y1) if axis == "y" else (o.x0, o.x1)
        if sign > 0 and not (lo <= line + 0.05 and hi >= line + 0.3):
            continue
        if sign < 0 and not (hi >= line - 0.05 and lo <= line - 0.3):
            continue
        p, q = (o.x0, o.x1) if axis == "y" else (o.y0, o.y1)
        u0, u1 = sorted(((p - a[along]) * step, (q - a[along]) * step))
        gaps.append((u0, u1))
    return kit.spans(0.0, length, gaps, least=0.5)


# Inside a side frame: one window row from za to zb over u0..u1, piers LAYER proud, each window backed in colour.
def row(u0, u1, za, zb, centres, width, colour):
    edges = [u0 - LAYER]
    for c in centres:
        edges += [c - width / 2, c + width / 2]
    edges.append(u1 + LAYER)
    for p, q in zip(edges[::2], edges[1::2]):
        kit.face([(p, LAYER, za), (q, LAYER, za), (q, LAYER, zb), (p, LAYER, zb)], (0, 1, 0), STONE)
    for c in centres:
        l, r = c - width / 2, c + width / 2
        kit.face([(l, 0.0, za), (r, 0.0, za), (r, 0.0, zb), (l, 0.0, zb)], (0, 1, 0), colour)
        kit.face([(l, 0.0, za), (l, LAYER, za), (l, LAYER, zb), (l, 0.0, zb)], (1, 0, 0), REVEAL)
        kit.face([(r, 0.0, za), (r, LAYER, za), (r, LAYER, zb), (r, 0.0, zb)], (-1, 0, 0), REVEAL)


def windows(m):
    for k, (a, b, axis, line, sign) in enumerate(faces(m)):
        with kit.side(a, b):
            for i, (za, zb) in enumerate(m.rows):
                if za < m.base:
                    continue
                for u0, u1 in exposed(m, a, b, axis, line, sign, za, zb):
                    if m.front and k == 2:
                        spec = PORTICO_FRONT[i]
                        row(u0, u1, za, zb, [c - m.x0 for c in BAYS], spec[0], spec[1])
                        continue
                    n = round((u1 - u0) / BAY)
                    if n == 0 or (u1 - u0) / n < WIDTH + 1.2:
                        row(u0, u1, za, zb, [], WIDTH, GLASS)
                        continue
                    row(u0, u1, za, zb, [u0 + (j + 0.5) * (u1 - u0) / n for j in range(n)], WIDTH, GLASS)


def bands(m):
    outer, inner = rect(m.x0, m.y0, m.x1, m.y1, LAYER), rect(m.x0, m.y0, m.x1, m.y1)
    levels = [m.base] + [z for r in m.rows if r[0] >= m.base for z in r] + [m.top]
    for za, zb in zip(levels[::2], levels[1::2]):
        rings = [(za, outer), (zb, outer)] + ([(zb, inner)] if zb < m.top else [])
        kit.loft(rings, STONE, smooth=False)
    eave = rect(m.x0, m.y0, m.x1, m.y1, EAVES_OUT)
    kit.loft([(m.top - 0.7, eave), (m.top, eave)], STONE, smooth=False)


def hip(x0, x1, y0, y1, z):
    rise = min(2.0, 0.08 * min(x1 - x0, y1 - y0))
    g = EAVES_OUT
    kit.hip(x0 - g, x1 + g, y0 - g, y1 + g, z, rise, ROOF)


# Pillar centres of the Honour Entrance: two broad corner piers and eight between, nine bays.
PILLARS = [PORTICO[0] + 1.3 + k * (PORTICO[1] - PORTICO[0] - 2.6) / 9 for k in range(10)]
BAYS = [(p + q) / 2 for p, q in zip(PILLARS, PILLARS[1:])]
PORTICO_FRONT = [(2.8, DOOR), (1.8, GLASS), (1.8, GLASS)]


def portico():
    for k, x in enumerate(PILLARS):
        w = 1.3 if k in (0, 9) else 1.0
        kit.box(x - w, PILLAR_FRONT - PILLAR_DEPTH, TERRACE, x + w, PILLAR_FRONT, PILLAR_TOP, STONE)
    x0, x1 = PORTICO
    kit.box(x0 - 0.4, PORTICO_WALL, PILLAR_TOP, x1 + 0.4, PILLAR_FRONT + 0.4, HALL_TOP - 0.8, STONE)
    kit.box(x0 - 1.0, PORTICO_WALL, HALL_TOP - 0.8, x1 + 1.0, PILLAR_FRONT + 1.0, HALL_TOP, STONE)
    for x in PILLARS:
        kit.box(x - 0.6, PILLAR_FRONT + 0.4, HALL_TOP - 3.0, x + 0.6, PILLAR_FRONT + 1.0, HALL_TOP - 0.8, STONE)


def stair(x0, x1, y0, y1, z, steps):
    run = (y1 - y0) / steps
    rise = z / steps
    profile = [(y0, 0.0), (y1, 0.0)]
    for i in range(steps):
        profile += [(y1 - i * run, (i + 1) * rise), (y1 - (i + 1) * run, (i + 1) * rise)]
    kit.prism(profile[:-1] + [(y0, z)], x0, x1, STONE, axis="x")


def terrace():
    kit.box(-44.0, 19.7, 0.0, 42.0, 31.0, TERRACE, STONE)
    for x0, x1 in ((-38.0, -3.0), (3.0, 38.0)):
        stair(x0, x1, 31.0, 38.0, TERRACE, 12)
    kit.box(-3.0, 31.0, 0.0, 3.0, 38.0, TERRACE + 0.8, STONE)
    for x0, x1 in ((-44.0, -38.0), (38.0, 42.0)):
        kit.box(x0, 31.0, 0.0, x1, 38.0, TERRACE + 1.2, STONE)
    kit.box(-44.0, 19.7, TERRACE, -38.0, 31.0, TERRACE + 1.2, STONE)
    kit.box(38.0, 19.7, TERRACE, 42.0, 31.0, TERRACE + 1.2, STONE)


def piers():
    for m in MASSES:
        if m.base == 0.0:
            continue
        for y in (m.y0 + (m.y1 - m.y0) / 3, m.y0 + 2 * (m.y1 - m.y0) / 3):
            for x in (m.x0 + 1.0, m.x1 - 1.0):
                kit.box(x - 0.9, y - 0.9, 0.0, x + 0.9, y + 0.9, m.base, STONE)


def apse():
    cx, cy = APSE
    inner = APSE_R - 1.6
    disc = [(cx + inner * math.sin(math.radians(b)), cy + inner * math.cos(math.radians(b))) for b in range(180, 361, 6)]
    kit.prism(disc, 0.0, LOW, STONE)
    arc = kit.Arc(APSE_R, 180.0, 360.0, x=cx, y=cy)
    kit.openings(arc, 9, 0.0, LOW - 0.7, 1.8, 3.0, 15.4, STONE, GLASS, depth=0.8, back=0.8)
    kit.wall(kit.Arc(APSE_R + 0.4, 180.0, 360.0, x=cx, y=cy), LOW - 0.7, LOW, 1.4, STONE)
    rim = [(cx + (APSE_R + 0.4) * math.sin(math.radians(b)), cy + (APSE_R + 0.4) * math.cos(math.radians(b))) for b in range(180, 361, 6)]
    rim += [(-37.7, cy + APSE_R + 0.4), (-37.7, cy - APSE_R - 0.4)]
    apex = (cx, cy, LOW + 3.0)
    for p, q in zip(rim, rim[1:] + rim[:1]):
        mid = ((p[0] + q[0]) / 2 - cx, (p[1] + q[1]) / 2 - cy)
        kit.face([(*p, LOW), (*q, LOW), apex], (mid[0], mid[1], 20.0), ROOF)


for m in MASSES:
    bands(m)
    windows(m)
    if m.roof:
        hip(m.x0, m.x1, m.y0, m.y1, m.top)
for x0, x1, y0, y1 in WING_ROOFS:
    hip(x0, x1, y0, y1, TALL)
portico()
terrace()
piers()
apse()

kit.finish("tbmm")
