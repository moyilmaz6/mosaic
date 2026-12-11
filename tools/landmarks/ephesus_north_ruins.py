import math

import kit

MARBLE, MARBLE_SHADE = "marble", "marble_shade"
RUBBLE, RUBBLE_SHADE = "travertine", "travertine_shade"
FLOOR = "travertine_shade"
BRICK = "brick_ochre"
SLAB = 0.2
BRICK_FROM = 2.2

THEATRE_AT = (-36.87, -332.85, 286.0)

PALACE_AT = (-69.8, 68.6, 12.0)
PALACE_PLAN = [(-69.8, 68.6), (-57.0, 129.4), (-25.0, 122.8), (-37.7, 61.9)]
PX, PX_X0, PX_Y0 = 21.85, 180.0, 1460.0

MARKET_AT = (23.7, 296.7, 16.0)
MARKET_PLAN = [(95.4, 334.0), (80.4, 280.5), (23.7, 296.7), (38.9, 350.1)]
MARKET_SIZE = (58.9, 55.5)

SQUARE_PLAN = [(-108.7, -344.5), (-112.0, -350.8), (-121.6, -345.8), (-118.3, -339.6)]
SQUARE_AT = (-115.1, -345.2, 117.0)
RIM_PLAN = [(-11.8, -255.3), (-11.6, -249.6), (-7.1, -249.9), (-7.4, -255.5)]
RIM_AT = (-9.5, -252.6, 2.0)
STREET_PLAN = [(-38.9, -218.8), (-35.9, -214.9), (-34.0, -216.3), (-37.0, -220.3)]
STREET_AT = (-36.4, -217.6, 37.0)
WALL_PLAN = [(-17.6, -130.2), (-13.5, -118.2), (-9.2, -119.8), (-13.4, -131.7)]
WALL_AT = (-13.4, -125.0, 19.0)
STADIUM_PLANS = (
    [(125.1, 226.0), (120.5, 216.1), (113.2, 219.4), (117.8, 229.3)],
    [(122.4, 233.1), (115.7, 220.4), (111.9, 222.4), (118.5, 235.1)],
)
STADIUM_AT = (118.3, 225.0, 26.0)


def floor(plan, grow=0.0):
    kit.prism(kit.offset(plan, grow) if grow else plan, 0.0, SLAB, FLOOR)


def ragged(a, b, thick, heights, colour=RUBBLE, z0=SLAB):
    n = len(heights)
    for i, h in enumerate(heights):
        p = (a[0] + (b[0] - a[0]) * i / n, a[1] + (b[1] - a[1]) * i / n)
        q = (a[0] + (b[0] - a[0]) * (i + 1) / n, a[1] + (b[1] - a[1]) * (i + 1) / n)
        kit.strip([p, q], -thick / 2, thick / 2, z0, h, colour)


def banded(points, top):
    kit.prism(points, SLAB, min(top, BRICK_FROM), RUBBLE)
    if top > BRICK_FROM:
        kit.prism(points, BRICK_FROM, top, BRICK)


def column(x, y, z0, z1, colour=MARBLE):
    kit.cylinder(0.5, z0, z1, colour, x, y, segments=10)


def fountain():
    with kit.frame(*THEATRE_AT[:2], turn=THEATRE_AT[2]):
        kit.box(29.0, 43.6, 0.0, 36.8, 51.2, SLAB, FLOOR)
        kit.box(29.0, 43.6, SLAB, 36.4, 44.6, 4.7, MARBLE, top=MARBLE_SHADE)
        kit.box(30.0, 44.55, SLAB, 35.4, 44.65, 4.6, MARBLE_SHADE)
        for x0, x1 in ((29.0, 30.0), (35.4, 36.4)):
            kit.box(x0, 44.6, SLAB, x1, 48.8, 4.7, MARBLE)
        kit.box(30.0, 47.6, SLAB, 35.4, 49.0, 0.8, MARBLE)
        for x in (31.75, 33.65):
            kit.cylinder(0.62, 0.8, 1.0, MARBLE, x, 48.3, segments=10)
            column(x, 48.3, 1.0, 3.7)
            kit.box(x - 0.75, 47.8, 3.7, x + 0.75, 48.8, 4.0, MARBLE)
        kit.box(29.0, 47.4, 4.0, 36.4, 49.1, 4.55, MARBLE)
        kit.box(28.9, 47.3, 4.55, 36.5, 49.45, 4.9, MARBLE)
        kit.box(29.0, 48.8, SLAB, 29.8, 50.8, 3.4, MARBLE)
        kit.box(35.6, 48.8, SLAB, 36.4, 50.6, 3.0, MARBLE)
        kit.box(29.8, 49.6, SLAB, 35.6, 50.8, 0.45, MARBLE)
        column(31.3, 50.2, 0.45, 2.8)
        column(34.1, 50.2, 0.45, 2.3)


def px(x, y):
    return ((x - PX_X0) / PX, (PX_Y0 - y) / PX)


def pier(x0, x1, y0, y1, corner, r, top):
    corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    k = corners.index(corner)
    cx, cy = corner
    prev, nxt = corners[k - 1], corners[(k + 1) % 4]
    a0 = math.atan2(prev[1] - cy, prev[0] - cx)
    a1 = math.atan2(nxt[1] - cy, nxt[0] - cx)
    if a1 - a0 > math.pi:
        a1 -= 2 * math.pi
    elif a0 - a1 > math.pi:
        a1 += 2 * math.pi
    arc = [(cx + r * math.cos(a0 + (a1 - a0) * i / 8), cy + r * math.sin(a0 + (a1 - a0) * i / 8)) for i in range(9)]
    points = corners[:k] + arc + corners[k + 1 :]
    banded([px(*p) for p in points], top)


def apse(x0, x1, y0, y1, edge, cx, r, top):
    sign = 1 if edge == y0 else -1
    far = y1 if edge == y0 else y0
    arc = [(cx - r * math.cos(math.pi * i / 12), edge + sign * r * math.sin(math.pi * i / 12)) for i in range(13)]
    points = [(x0, edge)] + arc + [(x1, edge), (x1, far), (x0, far)]
    banded([px(*p) for p in points], top)


def pw(a, b, thick, heights):
    ragged(px(*a), px(*b), thick, heights)


def palace():
    floor(PALACE_PLAN)
    with kit.frame(*PALACE_AT[:2], turn=PALACE_AT[2]):
        apse(180.0, 420.0, 320.0, 470.0, 470.0, 295.0, 95.0, 5.2)
        apse(195.0, 400.0, 1300.0, 1410.0, 1300.0, 297.0, 80.0, 4.2)
        pw((190.0, 470.0), (190.0, 1300.0), 1.2, [2.0, 2.6, 1.6, 2.4, 1.8, 2.2])
        pw((380.0, 470.0), (380.0, 760.0), 1.2, [2.6, 2.0])
        pw((380.0, 805.0), (380.0, 1080.0), 1.2, [2.8, 1.8])
        pw((380.0, 1130.0), (380.0, 1300.0), 1.2, [2.2, 2.6])
        pier(480.0, 665.0, 875.0, 1060.0, (665.0, 1060.0), 140.0, 5.0)
        pier(720.0, 910.0, 870.0, 1060.0, (720.0, 1060.0), 140.0, 7.0)
        pier(485.0, 670.0, 1130.0, 1310.0, (670.0, 1130.0), 135.0, 6.0)
        pier(735.0, 910.0, 1130.0, 1300.0, (735.0, 1130.0), 125.0, 4.5)
        for y in (885.0, 1050.0, 1140.0, 1270.0):
            pw((390.0, y), (480.0, y), 1.2, [2.2])
        pw((900.0, 1060.0), (900.0, 1130.0), 1.2, [1.8])
        pw((500.0, 790.0), (905.0, 772.0), 1.4, [2.6, 3.2, 2.2, 2.8])
        pw((505.0, 690.0), (505.0, 790.0), 1.2, [2.4])
        pw((740.0, 690.0), (740.0, 780.0), 1.2, [2.0])
        pw((455.0, 195.0), (525.0, 610.0), 1.2, [2.4, 1.8, 2.6])
        pw((525.0, 610.0), (900.0, 540.0), 1.2, [2.0, 2.6, 1.8])
        pw((450.0, 190.0), (905.0, 125.0), 1.2, [1.8, 2.2, 1.6])
        pw((650.0, 150.0), (700.0, 520.0), 2.0, [3.2, 2.6])
        pw((800.0, 160.0), (880.0, 510.0), 1.6, [2.8, 3.4])
        pw((185.0, 320.0), (430.0, 320.0), 1.2, [3.0])
        pw((185.0, 190.0), (185.0, 320.0), 1.2, [2.0])
        pw((185.0, 190.0), (360.0, 175.0), 1.2, [1.6])
        pw((425.0, 150.0), (425.0, 470.0), 1.2, [2.6, 2.0])


def market():
    floor(MARKET_PLAN)
    w, d = MARKET_SIZE
    with kit.frame(*MARKET_AT[:2], turn=MARKET_AT[2]):
        t, e = 1.2, 1.0
        ragged((e, e), (e, 25.0), t, [1.8, 2.4, 1.6])
        ragged((e, 31.0), (e, d - e), t, [2.2, 1.7, 2.6])
        ragged((e, d - e), (w - e, d - e), t, [2.6, 1.8, 2.2, 1.6, 2.4])
        ragged((w - e, d - e), (w - e, e), t, [2.2, 1.6, 2.4, 1.8])
        ragged((w - e, e), (32.0, e), t, [2.0, 1.6, 2.6])
        ragged((27.0, e), (e, e), t, [1.8, 2.2])
        ragged((e + 7.0, d - e - 7.0), (w - e - 7.0, d - e - 7.0), 1.0, [1.7, 1.6, 1.9, 1.6])
        ragged((w - e - 7.0, d - e - 7.0), (w - e - 7.0, e + 7.0), 1.0, [1.6, 1.8, 1.6])
        for k in range(1, 8):
            u = e + 7.0 * k
            if u < w - e - 7.0:
                ragged((u, d - e), (u, d - e - 7.0), 0.9, [1.6 + 0.3 * (k % 2)])
        for k in range(1, 7):
            v = e + 7.0 * k
            if v < d - e - 7.0:
                ragged((w - e, v), (w - e - 7.0, v), 0.9, [1.9 - 0.3 * (k % 2)])


def square():
    floor(SQUARE_PLAN, 0.6)
    with kit.frame(*SQUARE_AT[:2], turn=SQUARE_AT[2]):
        ragged((-2.6, -4.6), (-2.6, 4.6), 1.4, [2.6, 1.8])
        ragged((-2.6, 4.6), (2.6, 4.6), 1.4, [2.2])
        ragged((2.6, 4.6), (2.6, -1.0), 1.4, [1.7])
        kit.box(-1.9, -4.8, SLAB, 3.0, -3.0, 0.9, MARBLE)


def rim():
    floor(RIM_PLAN, 0.8)
    with kit.frame(*RIM_AT[:2], turn=RIM_AT[2]):
        kit.box(-2.0, -2.6, SLAB, 2.0, 2.6, 1.8, RUBBLE)
        kit.box(-2.0, -2.6, 1.8, 0.8, 1.2, 3.0, RUBBLE)


def street():
    floor(STREET_PLAN, 0.8)
    with kit.frame(*STREET_AT[:2], turn=STREET_AT[2]):
        kit.box(-1.2, -2.5, SLAB, 1.2, 2.5, 0.6, MARBLE, top=MARBLE_SHADE)
        kit.box(-0.7, -1.9, 0.6, 0.7, -0.5, 1.0, MARBLE)
        column(0.0, -1.2, 1.0, 5.8)
        kit.box(-0.7, 0.6, 0.6, 0.7, 2.0, 1.8, MARBLE)


def wall():
    floor(WALL_PLAN, 0.6)
    with kit.frame(*WALL_AT[:2], turn=WALL_AT[2]):
        ragged((0.6, -6.2), (0.6, 6.2), 1.5, [2.2, 1.6, 2.4])
        ragged((0.6, -1.0), (-1.9, -1.0), 1.2, [1.7])


def stadium_mass():
    for plan in STADIUM_PLANS:
        floor(plan, 0.5)
    with kit.frame(*STADIUM_AT[:2], turn=STADIUM_AT[2]):
        kit.box(-1.6, -6.2, SLAB, 1.6, 6.2, 2.0, RUBBLE)
        kit.box(-1.4, -5.0, 2.0, 1.4, 1.5, 3.6, RUBBLE)
        kit.box(-1.4, 3.2, 2.0, 1.4, 5.6, 2.8, RUBBLE)
        kit.box(1.6, -1.5, SLAB, 3.4, 2.5, 1.6, RUBBLE)


fountain()
palace()
market()
square()
rim()
street()
wall()
stadium_mass()

kit.finish("ephesus_north_ruins", cell=1.0)
