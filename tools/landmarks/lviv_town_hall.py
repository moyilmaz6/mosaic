import math
from contextlib import contextmanager

import kit

WALL, TRIM, STONE, ROOF, BRICK, BLUE, YELLOW = "stucco_pale", "marble", "travertine", "anthracite", "brick_red", "seat_blue_deep", "seat_yellow"
GLASS = ROOF

XL, XR1, XR2, YT, YB, YM = -32.05, 28.3, 27.5, 38.7, -39.6, -0.65
RX, RY0, RY1 = 32.7, -13.3, 12.0
OUTER = [(XL, YT), (XR1, YT), (XR1, RY1), (RX, RY1), (RX, RY0), (XR2, RY0), (XR2, YB), (XL, YB)]
COURT = [
    (-18.75, -18.6), (-4.54, -18.6), (-4.56, -23.85), (6.77, -23.9), (6.78, -18.25), (14.44, -18.25),
    (14.44, -11.0), (8.22, -11.0), (8.22, 9.05), (14.75, 9.05), (14.75, 18.66), (-18.72, 18.66),
]
COURT_BOX = (-18.75, 14.75, 14.44, 18.66, -18.6)
TOWER_BASE = [(-4.56, -23.88), (6.8, -23.9), (6.81, -10.24), (-4.5, -10.2)]
INNER_BLOCK = (8.0, 14.6, -11.2, 9.25)

# Fronts walked with the outside on the left: (from, to, bays, margin at start, margin at end, five-bay centre).
FRONTS = [
    (OUTER[0], OUTER[1], 15, 2.05, 2.05, True),
    (OUTER[1], OUTER[2], 7, 2.0, 1.2, False),
    (OUTER[3], OUTER[4], 5, 1.4, 1.4, True),
    (OUTER[5], OUTER[6], 7, 1.2, 2.0, False),
    (OUTER[6], OUTER[7], 15, 2.05, 2.05, True),
    (OUTER[7], OUTER[0], 19, 2.0, 2.0, True),
]
FLOORS = [(1.5, 2.2, 5.0), (1.6, 8.8, 11.4), (1.5, 13.4, 15.6), (1.4, 17.9, 19.6)]
COURT_FLOORS = [(1.3, 1.9, 4.6), (1.3, 8.8, 11.2), (1.3, 13.4, 15.5), (1.2, 17.9, 19.5)]
ARCADE = (2.7, -0.5, 4.55, 5.9)
ARCHED = (1.8, 8.6, 11.1, 12.0)
WALL_TOP, STRING, PLINTH = 20.6, (6.75, 7.2), 0.8
BALCONY, BALUSTRADE = (7.0, 7.35, 1.1), 8.45
PILASTER, ENTABLATURE = (7.35, 16.9), (16.9, 17.8)
CORNICE = [(20.3, 20.75, 0.3), (20.75, 21.4, 0.85)]
EAVE, RIDGE, COURT_EAVE, COURT_OUT = 21.4, 27.9, 20.8, 0.35
RIDGE_RING = (-25.4, 21.5, 21.0, 28.7, -29.1)
PEDIMENT_BACK, PEDIMENT_RISE = 23.0, 4.6
CHIMNEYS = [(x, y, 0.8, 0.45) for x in (-18.0, -8.0, 2.0, 12.0) for y in (RIDGE_RING[3], RIDGE_RING[4])] + [
    (x, y, 0.45, 0.8) for y in (-18.0, -6.0, 6.0, 18.0) for x in (RIDGE_RING[0], RIDGE_RING[1])
]

TX, TY = 1.12, -17.05
LOW_HALF, LOW_TOP, UP_HALF, UP_TOP = 4.9, 46.3, 4.25, 61.3
TOWER_WINDOW = (2.4, 31.0, 36.7, 37.9)
MEDALLION = (41.8, 1.4, 0.7)
GALLERY = (47.6, 48.4, 5.55)
RAIL_HALF, RAIL_TOP = 5.4, 49.45
CLOCK_Z, CLOCK_R, CLOCK_FRAME = 55.1, 1.35, 1.8
DOOR, TOP_WINDOW = (1.3, 48.4, 51.0), (0.9, 58.8, 59.5)
TOP_CORNICE = (61.7, 62.7, 63.4, 5.05)
PARAPET = (63.4, 64.4, 65.0, 4.95)
POLE_TOP, FLAG = 73.5, (2.4, 0.8, 73.0)
DORMER = (2.2, 1.5, 1.6)


def rect(u0, u1, z0, z1):
    return [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]


def square(h, x=TX, y=TY):
    return [(x - h, y - h), (x + h, y - h), (x + h, y + h), (x - h, y + h)]


def circle(r, z, n=24):
    return [(r * math.sin(2 * math.pi * i / n), z + r * math.cos(2 * math.pi * i / n)) for i in range(n)]


def bays(length, n, m0, m1):
    pitch = (length - m0 - m1) / n
    return [m0 + pitch * (k + 0.5) for k in range(n)], pitch


def centre(n):
    return range((n - 5) // 2, (n - 5) // 2 + 5)


def window(u, w, sill, head):
    return kit.opening(w, sill, head, head, u=u)


# Inside: u along tower face k (k quarter turns clockwise from the +y face) from its centre, y out of it, z up.
@contextmanager
def tface(k, half):
    with kit.frame(TX, TY, turn=90.0 * k), kit.side((-half, half), (half, half)), kit.frame(x=half):
        yield


def block_body():
    kit.prism(OUTER, 0.0, WALL_TOP, WALL)


def block_cuts():
    kit.prism(COURT, -1.0, WALL_TOP + 5.0, WALL)
    for a, b, n, m0, m1, centred in FRONTS:
        with kit.side(a, b) as length:
            us, _ = bays(length, n, m0, m1)
            mid = centre(n) if centred else ()
            for k, u in enumerate(us):
                for i, (w, sill, head) in enumerate(FLOORS):
                    if k in mid and i == 0:
                        kit.hole(kit.opening(ARCADE[0], *ARCADE[1:], u=u), 1.8, STONE, GLASS)
                    elif k in mid and i == 1:
                        kit.hole(kit.opening(ARCHED[0], *ARCHED[1:], u=u), 0.35, TRIM, GLASS)
                    else:
                        kit.hole(window(u, w, sill, head), 0.35, TRIM, GLASS)
    for i, (a, b) in enumerate(zip(COURT, COURT[1:] + COURT[:1])):
        if i in (1, 2, 3):
            continue
        with kit.side(a, b) as length:
            n = max(1, int((length - 1.6) / 3.3))
            us, _ = bays(length, n, 0.8, 0.8)
            for u in us:
                for w, sill, head in COURT_FLOORS:
                    kit.hole(window(u, w, sill, head), 0.3, WALL, GLASS)


def wing_dress(us):
    for u in us:
        w, sill, head = FLOORS[1]
        kit.surround(window(u, w, sill, head), 0.22, 0.12, TRIM)
        kit.relief(u - 1.2, u + 1.2, head + 0.25, head + 0.45, 0.3, TRIM, bottom=True)
        kit.prism([(u - 1.25, head + 0.45), (u + 1.25, head + 0.45), (u, head + 1.1)], -0.05, 0.28, TRIM, axis="y")
        w, sill, head = FLOORS[2]
        kit.surround(window(u, w, sill, head), 0.2, 0.1, TRIM)
        kit.relief(u - 1.05, u + 1.05, head + 0.2, head + 0.45, 0.25, TRIM, bottom=True)
        w, sill, head = FLOORS[3]
        kit.surround(window(u, w, sill, head), 0.18, 0.1, TRIM)


def centre_dress(us, pitch):
    u0, u1 = us[0] - pitch / 2, us[-1] + pitch / 2
    for u in us:
        kit.surround(kit.opening(ARCHED[0], *ARCHED[1:], u=u), 0.22, 0.12, TRIM)
        for w, sill, head in FLOORS[2:]:
            kit.surround(window(u, w, sill, head), 0.2, 0.1, TRIM)
    for j in range(6):
        u = u0 + pitch * j
        kit.relief(u - 0.4, u + 0.4, PILASTER[0], PILASTER[1] - 0.45, 0.3, TRIM)
        kit.relief(u - 0.5, u + 0.5, PILASTER[1] - 0.45, PILASTER[1], 0.4, TRIM, bottom=True)
    kit.relief(u0 - 0.7, u1 + 0.7, *ENTABLATURE, 0.45, TRIM, bottom=True)
    z0, z1, out = BALCONY
    kit.relief(u0 - 0.5, u1 + 0.5, z0, z1, out, TRIM, bottom=True)
    rail = kit.Line((u0 - 0.4, out - 0.05), (u1 + 0.4, out - 0.05))
    kit.openings(rail, round(rail.length / 0.55), z1, BALUSTRADE, 0.3, z1 + 0.15, BALUSTRADE - 0.2, TRIM, GLASS, depth=0.1, back=0.15)
    for u in us:
        kit.relief(u - ARCADE[0] / 2 - 0.25, u - ARCADE[0] / 2, 0.0, ARCADE[2], 0.15, STONE)
        kit.relief(u + ARCADE[0] / 2, u + ARCADE[0] / 2 + 0.25, 0.0, ARCADE[2], 0.15, STONE)


def fronts():
    for a, b, n, m0, m1, centred in FRONTS:
        with kit.side(a, b) as length:
            us, pitch = bays(length, n, m0, m1)
            mid = centre(n) if centred else ()
            wing_dress([u for k, u in enumerate(us) if k not in mid])
            if centred:
                centre_dress([us[k] for k in mid], pitch)
            gaps = [(us[k] - ARCADE[0] / 2 - 0.25, us[k] + ARCADE[0] / 2 + 0.25) for k in mid]
            for s0, s1 in kit.spans(-0.15, length + 0.15, gaps):
                kit.relief(s0, s1, 0.0, PLINTH, 0.15, STONE)
    for a, b in ((OUTER[2], OUTER[3]), (OUTER[4], OUTER[5])):
        with kit.side(a, b) as length:
            kit.relief(-0.15, length + 0.15, 0.0, PLINTH, 0.15, STONE)
    outline = kit.Loop(OUTER)
    kit.wall(outline, *STRING, 0.6, TRIM, offset=0.2)
    for z0, z1, out in CORNICE:
        kit.wall(outline, z0, z1, out + 0.55, TRIM, offset=out)


def court():
    kit.wall(kit.Loop(COURT), 19.9, 20.4, 0.6, TRIM, offset=0.35)
    x0, x1, y0, y1 = INNER_BLOCK
    kit.hip(x0, x1, y0, y1, 20.4, 3.2, ROOF)


def ring(xl, xr1, xr2, yt, yb, z):
    return (z, [(xl, yt), (xr1, yt), (xr1, YM), (xr2, YM), (xr2, yb), (xl, yb)])


def dormers(us, run):
    inset, width, height = DORMER
    y = CORNICE[-1][2] - inset
    z = EAVE + (RIDGE - EAVE) * inset / run
    for u in us:
        kit.box(u - width / 2, y - 3.0, z - 0.6, u + width / 2, y, z + height, ROOF)
        with kit.frame(y=y):
            kit.relief(u - width / 2 + 0.15, u + width / 2 - 0.15, z, z + height - 0.25, 0.06, TRIM)
            kit.relief(u - width / 2 + 0.3, u + width / 2 - 0.3, z + 0.15, z + height - 0.4, 0.1, GLASS)


def roof():
    d = CORNICE[-1][2]
    xl, xr1, xr2, yt, yb = COURT_BOX

    def inner(v, z):
        return ring(xl - v, xr1 + v, xr2 + v, yt + v, yb - v, z)

    rings = [
        ring(XL - d, XR1 + d, XR2 + d, YT + d, YB - d, EAVE),
        ring(*RIDGE_RING, RIDGE),
        inner(-COURT_OUT, COURT_EAVE),
        inner(-COURT_OUT, COURT_EAVE - 0.3),
        inner(0.3, COURT_EAVE - 0.3),
    ]
    kit.loft(rings, ROOF, smooth=False)
    out = RX + d
    with kit.frame(turn=90.0):
        kit.pediment(-(RY1 + d), -(RY0 - d), PEDIMENT_BACK, out, EAVE, PEDIMENT_RISE, TRIM, ROOF, WALL, depth=0.8, frame=0.9)
    ym = (RY0 + RY1) / 2
    kit.box(out - 1.0, ym - 1.0, EAVE + 0.45, out - 0.55, ym + 1.0, EAVE + 2.6, TRIM)
    kit.box(out - 1.0, ym - 0.55, EAVE + 2.6, out - 0.55, ym + 0.55, EAVE + 3.1, TRIM)
    rl, rr1, rr2, rt, rb = RIDGE_RING
    runs = [YT - rt, XR1 - rr1, None, XR2 - rr2, rb - YB, rl - XL]
    for (a, b, n, m0, m1, _), run in zip(FRONTS, runs):
        if run is None:
            continue
        with kit.side(a, b) as length:
            us, _ = bays(length, n, m0, m1)
            dormers(us[1::2], run + d)
    for x, y, hx, hy in CHIMNEYS:
        kit.box(x - hx, y - hy, RIDGE - 1.2, x + hx, y + hy, RIDGE + 1.3, BRICK)


def tower_body():
    kit.prism(square(LOW_HALF), 20.5, LOW_TOP, STONE)
    kit.prism(square(UP_HALF), LOW_TOP - 0.1, UP_TOP, STONE)


def tower_cuts():
    for k in range(4):
        with tface(k, LOW_HALF):
            kit.hole(kit.opening(TOWER_WINDOW[0], *TOWER_WINDOW[1:]), 0.9, STONE, GLASS)
        with tface(k, UP_HALF):
            kit.hole(window(0.0, *DOOR), 0.4, TRIM, GLASS)
            kit.hole(window(0.0, *TOP_WINDOW), 0.3, TRIM, GLASS)


def brackets(half, z0, z1, out, count, width):
    for k in range(4):
        with tface(k, half):
            for j in range(count):
                u = -half + 0.6 + (2 * half - 1.2) * j / (count - 1)
                kit.box(u - width / 2, -0.05, z0, u + width / 2, out, z1, TRIM)


def tower():
    kit.prism(TOWER_BASE, 0.0, 21.0, STONE, cap=ROOF)
    kit.carve(tower_body, tower_cuts)
    kit.prism(square(LOW_HALF + 0.2), 29.6, 30.2, STONE)
    for k in range(4):
        with tface(k, LOW_HALF):
            kit.surround(kit.opening(TOWER_WINDOW[0], *TOWER_WINDOW[1:]), 0.35, 0.15, TRIM)
            w = TOWER_WINDOW[0] / 2
            kit.box(-w, -0.9, TOWER_WINDOW[1], w, -0.5, TOWER_WINDOW[1] + 1.1, TRIM)
            z, half, r = MEDALLION
            kit.surround(rect(-half, half, z - half, z + half), 0.25, 0.12, TRIM)
            kit.prism(circle(r, z), -0.05, 0.15, TRIM, axis="y")
    kit.prism(square(LOW_HALF + 0.1), LOW_TOP, GALLERY[0], STONE)
    brackets(LOW_HALF + 0.1, LOW_TOP + 0.2, GALLERY[0], 0.45, 7, 0.35)
    kit.prism(square(GALLERY[2]), GALLERY[0], GALLERY[1], TRIM)
    rail = kit.Loop(square(RAIL_HALF))
    kit.wall(rail, RAIL_TOP - 0.15, RAIL_TOP, 0.12, GLASS)
    kit.wall(rail, GALLERY[1], GALLERY[1] + 0.12, 0.12, GLASS)
    for k in range(4):
        with tface(k, RAIL_HALF):
            for j in range(10):
                u = -RAIL_HALF + 2 * RAIL_HALF * j / 10
                kit.box(u - 0.06, -0.12, GALLERY[1], u + 0.06, 0.0, RAIL_TOP - 0.1, GLASS)
        with tface(k, UP_HALF):
            for s in (-1, 1):
                kit.relief(min(s * UP_HALF, s * (UP_HALF - 0.9)), max(s * UP_HALF, s * (UP_HALF - 0.9)), GALLERY[1], UP_TOP, 0.15, STONE)
            kit.surround(window(0.0, *DOOR), 0.2, 0.1, TRIM)
            kit.surround(window(0.0, *TOP_WINDOW), 0.15, 0.1, TRIM)
            f = CLOCK_FRAME
            kit.surround(rect(-f, f, CLOCK_Z - f, CLOCK_Z + f), 0.2, 0.12, TRIM)
            kit.prism(circle(CLOCK_R, CLOCK_Z, 32), -0.05, 0.12, GLASS, axis="y")
            kit.surround(circle(CLOCK_R, CLOCK_Z, 32), 0.15, 0.17, TRIM)
    kit.prism(square(UP_HALF + 0.15), UP_TOP, TOP_CORNICE[0], STONE)
    brackets(UP_HALF + 0.15, TOP_CORNICE[0] - 0.1, TOP_CORNICE[1], 0.55, 8, 0.4)
    kit.prism(square(TOP_CORNICE[3]), TOP_CORNICE[1], TOP_CORNICE[2], TRIM)
    z0, z1, z2, half = PARAPET
    kit.prism(square(half - 0.3), z0 - 0.1, z0 + 0.4, ROOF)
    parapet = kit.Loop(square(half))
    kit.wall(parapet, z0, z1, 0.45, STONE)
    kit.merlons(parapet, 0.7, z1, z2 - z1, 0.38, 0.45, STONE)
    kit.cylinder(0.13, z0 + 0.3, POLE_TOP, GLASS, x=TX, y=TY, segments=8, top=0.08)
    kit.blob(0.25, 0.25, YELLOW, x=TX, y=TY, z=POLE_TOP, segments=8, steps=4)
    width, band, top = FLAG
    kit.box(TX - 0.1 - width, TY - 0.05, top - band, TX - 0.1, TY + 0.05, top, BLUE)
    kit.box(TX - 0.1 - width, TY - 0.05, top - 2 * band, TX - 0.1, TY + 0.05, top - band, YELLOW)


kit.carve(block_body, block_cuts)
fronts()
court()
roof()
tower()

kit.finish("lviv_town_hall")
