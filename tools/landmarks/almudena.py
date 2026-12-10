import math

import kit

GREY, WHITE, STONE, SLATE, VOID, GOLD, TILE = "steel", "marble", "travertine", "anthracite", "void", "gilt", "tile"

TURN = 4.9

TW_IN, TW_OUT, TW_BACK, TW_FRONT = 12.2, 19.55, 43.4, 50.65
TW_X, TW_Y, TW_HALF = (TW_IN + TW_OUT) / 2, (TW_BACK + TW_FRONT) / 2, 3.3
WALL_Y, COL_Y, STEPS_Y = 47.2, 49.9, 53.0
COLS = [-11.4, -6.84, -2.28, 2.28, 6.84, 11.4]
BAYS_FRONT = [-9.12, -4.56, 0.0, 4.56, 9.12]
PODIUM, LOW_TOP, MID_TOP, HIGH_TOP, FRONT_TOP, BELL_TOP = 1.2, 12.0, 13.6, 24.0, 26.0, 37.2

NAVE, AISLE = 6.9, 18.9
NAVE_Y0 = 4.5
PIERS = [NAVE_Y0 + (TW_BACK - NAVE_Y0) * k / 4 for k in range(1, 4)]
CROSS_X, CROSS_Y0 = 12.5, -23.55
TRANS_Y0, TRANS_Y1, TRANS_WALL, TRANS_FACE = -16.2, -2.45, 33.4, 35.0
TRANS_MID = -9.5
AISLE_TOP, AISLE_RIDGE, EAVES, RIDGE, CROSS_TOP = 10.5, 13.5, 21.5, 25.8, 29.0

DOME_Y = -9.5
DRUM_R, DRUM_BASE, DRUM_TOP, DOME_R, DOME_BASE, DOME_RISE = 9.6, 31.0, 44.0, 9.9, 45.0, 13.0
LANTERN_R = 2.7
LANTERN_BASE = DOME_BASE + DOME_RISE * math.sin(math.acos(LANTERN_R / DOME_R))

APSE_Y, APSE_R, APSE_TOP, AMBULATORY_R, AMBULATORY_TOP = -32.5, 8.35, 22.0, 11.0, 10.5
SIDE_X, SIDE_Y = 18.5, -34.3
CHAPEL_RING, CHAPEL_R, CHAPEL_TOP = 14.0, 3.9, 9.0
CHAPELS = [180.0, 146.0, 214.0, 113.0, 247.0]
BUTTRESSES = [164.0, 196.0, 129.3, 230.7]

WING_TOP, WING_FRONT_TOP = 13.0, 14.2
WINGS = [
    (-1, -19.55, -54.6, -66.7, 36.0, 45.5, 34.85, 50.1),
    (1, 19.55, 55.4, 67.1, 36.2, 45.3, 36.2, 50.0),
]
ANNEX_X0, ANNEX_X1, ANNEX_Y0, ANNEX_Y1 = 34.2, 67.1, 3.1, 36.2
COURT_X0, COURT_X1, COURT_Y0, COURT_Y1 = 40.9, 59.4, 10.7, 29.2


def block(x0, y0, z0, x1, y1, z1, colour, top=None):
    kit.box(min(x0, x1), min(y0, y1), z0, max(x0, x1), max(y0, y1), z1, colour, top=top)


def bays(a, b, count):
    return [a + (b - a) * (k + 0.5) / count for k in range(count)]


def around(r, bearing, x=0.0, y=0.0):
    t = math.radians(bearing)
    return x + r * math.sin(t), y + r * math.cos(t)


def hole(w, sill, spring, crown, depth, reveal, back=VOID, u=0.0):
    kit.hole(kit.opening(w, sill, spring, crown, u=u, steps=3), depth, reveal, back)


def roundel(r, z, depth, reveal, back=VOID, u=0.0):
    kit.hole(kit.trace(kit.Polygon(r, 16, x=u, y=z)), depth, reveal, back)


def lean(x0, x1, y0, y1, z, rise, toward):
    if toward in ("+x", "-x"):
        hi, lo = (x0, x1) if toward == "+x" else (x1, x0)
        kit.prism([(hi, z), (lo, z), (hi, z + rise)], y0, y1, STONE, axis="y", edges=[STONE, SLATE, STONE])
    else:
        hi, lo = (y0, y1) if toward == "+y" else (y1, y0)
        kit.prism([(hi, z), (lo, z), (hi, z + rise)], x0, x1, STONE, axis="x", edges=[STONE, SLATE, STONE])


def cross(x, y, z, height, colour=SLATE, t=0.2):
    kit.box(x - t, y - t, z, x + t, y + t, z + height, colour)
    kit.box(x - 0.32 * height, y - t, z + 0.62 * height, x + 0.32 * height, y + t, z + 0.62 * height + 2 * t, colour)


def urn(x, y, z, size=1.0, colour=WHITE):
    kit.lathe([(0.3 * size, z), (0.45 * size, z + 0.45 * size), (0.3 * size, z + 0.95 * size), (0.0, z + 1.3 * size)], colour, x, y, segments=8)


def flyer(y0, z0, y1, z1, depth=1.2, thick=0.9):
    kit.prism([(y0, z0 - depth), (y1, z1 - depth), (y1, z1), (y0, z0)], -thick / 2, thick / 2, STONE, axis="x")


def chapel_plan(bearing):
    cx, cy = around(CHAPEL_RING, bearing, 0.0, APSE_Y)
    return kit.trace(kit.Polygon(CHAPEL_R, 8, start=bearing + 22.5, x=cx, y=cy)), (cx, cy)


def apse_plan(r):
    arc = [around(r, 90.0 + 18.0 * k, 0.0, APSE_Y) for k in range(11)]
    return [(r, CROSS_Y0)] + arc + [(-r, CROSS_Y0)]


def ambulatory_plan():
    arc = [around(AMBULATORY_R, 120.0 + 12.0 * k, 0.0, APSE_Y) for k in range(11)]
    return [(SIDE_X, CROSS_Y0), (-SIDE_X, CROSS_Y0), (-SIDE_X, SIDE_Y), (-14.5, SIDE_Y)] + arc[::-1] + [(14.5, SIDE_Y), (SIDE_X, SIDE_Y)]


def outer_chapel(s):
    plan = [(18.6, CROSS_Y0), (27.0, CROSS_Y0), (27.0, -36.2), (24.2, -39.0), (20.4, -39.0), (18.6, -37.1)]
    return [(s * x, y) for x, y in plan]


# The faces carrying openings: (x, y, outward bearing, half length, kind) in the model frame.
def wing_faces():
    for s, inner, pav, end, back, front, pav_back, pav_front in WINGS:
        mid = (inner + pav) / 2
        yield (mid, front, 0.0, abs(pav - inner) / 2, 8)
        yield (end, (pav_back + pav_front) / 2, 90.0 * s, (pav_front - pav_back) / 2, 3)
    yield (ANNEX_X1, (ANNEX_Y0 + 36.2) / 2, 90.0, (36.2 - ANNEX_Y0) / 2, 8)
    yield ((ANNEX_X0 + ANNEX_X1) / 2, ANNEX_Y0, 180.0, (ANNEX_X1 - ANNEX_X0) / 2, 7)


def front_masses():
    block(-TW_OUT, TW_BACK, 0.0, TW_OUT, WALL_Y, FRONT_TOP, GREY)
    for s in (1, -1):
        block(s * TW_IN, WALL_Y - 0.1, 0.0, s * TW_OUT, TW_FRONT, FRONT_TOP, GREY)
        x = s * TW_X
        kit.box(x - TW_HALF, TW_Y - TW_HALF, FRONT_TOP, x + TW_HALF, TW_Y + TW_HALF, BELL_TOP, GREY)
    kit.box(-3.9, 48.4, FRONT_TOP, 3.9, 50.5, 33.0, WHITE)
    kit.prism(kit.segmental(-3.9, 3.9, 33.0, 2.4, steps=8), 48.4, 50.5, WHITE, axis="y")


def wing_masses():
    for s, inner, pav, end, back, front, pav_back, pav_front in WINGS:
        block(inner, back, 0.0, pav, front, WING_TOP, GREY, top=SLATE)
        block(pav, pav_back, 0.0, end, pav_front, WING_TOP, GREY, top=SLATE)
    block(ANNEX_X0, ANNEX_Y0, 0.0, ANNEX_X1, COURT_Y0, WING_TOP, GREY, top=TILE)
    block(ANNEX_X0, COURT_Y1, 0.0, ANNEX_X1, ANNEX_Y1, WING_TOP, GREY, top=TILE)
    block(ANNEX_X0, COURT_Y0, 0.0, COURT_X0, COURT_Y1, WING_TOP, GREY, top=TILE)
    block(COURT_X1, COURT_Y0, 0.0, ANNEX_X1, COURT_Y1, WING_TOP, GREY, top=TILE)


def church_masses():
    block(-NAVE, NAVE_Y0, 0.0, NAVE, TW_BACK, EAVES, STONE)
    block(-CROSS_X, CROSS_Y0, 0.0, CROSS_X, NAVE_Y0, CROSS_TOP, STONE)
    for s in (1, -1):
        block(s * NAVE, NAVE_Y0, 0.0, s * AISLE, TW_BACK, AISLE_TOP, STONE)
        block(s * CROSS_X, TRANS_Y0, 0.0, s * TRANS_WALL, TRANS_Y1, EAVES, STONE)
        block(s * CROSS_X, CROSS_Y0, 0.0, s * TRANS_WALL, TRANS_Y0, AISLE_TOP, STONE)
        block(s * CROSS_X, TRANS_Y1, 0.0, s * TRANS_WALL, NAVE_Y0, AISLE_TOP, STONE)
        kit.prism(outer_chapel(s), 0.0, CHAPEL_TOP, STONE, cap=SLATE)
        with kit.frame(s * TRANS_FACE, TRANS_MID, turn=90.0 * s):
            kit.box(-14.05, -1.6, 0.0, 14.05, 0.0, MID_TOP, GREY)
            kit.box(-7.45, -1.6, MID_TOP, 7.45, 0.0, 22.0, GREY)
    block(-35.0, NAVE_Y0, 0.0, -25.2, 7.5, AISLE_TOP, STONE)
    kit.prism(ambulatory_plan(), 0.0, AMBULATORY_TOP, STONE, cap=SLATE)
    kit.prism(apse_plan(APSE_R), 0.0, APSE_TOP, STONE)
    for b in CHAPELS:
        kit.prism(chapel_plan(b)[0], 0.0, CHAPEL_TOP, STONE)
    kit.prism(kit.trace(kit.Polygon(10.6, 8, start=22.5, y=DOME_Y)), CROSS_TOP - 0.5, DRUM_BASE, STONE)
    kit.cylinder(DRUM_R, DRUM_BASE, DRUM_TOP, STONE, y=DOME_Y, segments=48)


def masses():
    front_masses()
    wing_masses()
    church_masses()


def front_cuts():
    with kit.frame(0.0, WALL_Y):
        for u in BAYS_FRONT:
            if u == 0.0:
                hole(3.2, PODIUM, 7.6, 7.6, 1.2, GREY, u=u)
                hole(2.2, 16.8, 21.0, 21.0, 0.8, GREY, u=u)
            elif abs(u) > 5.0:
                hole(2.6, PODIUM, 6.9, 6.9, 1.2, GREY, u=u)
            if abs(u) > 1.0:
                hole(1.6, 15.6, 19.4, 20.2, 0.7, GREY, u=u)
            hole(1.8, 9.0, 10.9, 10.9, 0.5, GREY, u=u)
    with kit.frame(0.0, 50.5):
        hole(2.0, 27.2, 31.4, 32.4, 0.9, WHITE)
    for s in (1, -1):
        x = s * TW_X
        faces = [(x, TW_FRONT, 0.0), (s * TW_OUT, TW_Y, 90.0 * s), (x, TW_BACK, 180.0)]
        for fx, fy, b in faces:
            with kit.frame(fx, fy, turn=b):
                hole(1.5, 15.3, 18.8, 18.8, 0.7, GREY)
        with kit.frame(x, TW_FRONT):
            hole(1.7, 2.2, 5.8, 6.65, 0.8, GREY)
        for b in (0.0, 90.0, 180.0, 270.0):
            fx, fy = around(TW_HALF, b, x, TW_Y)
            with kit.frame(fx, fy, turn=b):
                hole(2.3, 29.0, 32.9, 34.05, TW_HALF + 0.15, GREY)


def wing_cuts():
    for x, y, b, half, count in wing_faces():
        with kit.frame(x, y, turn=b):
            for u in bays(-half, half, count):
                hole(1.5, 1.3, 5.0, 5.0, 0.6, GREY, u=u)
                hole(1.4, 7.8, 10.6, 10.6, 0.6, GREY, u=u)
    for s, inner, pav, end, back, front, pav_back, pav_front in WINGS:
        with kit.frame((pav + end) / 2, pav_front):
            hole(3.4, 0.0, 6.2, 7.9, 1.6, GREY)


def church_cuts():
    for s in (1, -1):
        side = 90.0 * s
        for a, b in zip([NAVE_Y0] + PIERS, PIERS + [TW_BACK]):
            y = (a + b) / 2
            with kit.frame(s * NAVE, y, turn=side):
                roundel(1.7, 17.4, 0.8, STONE)
            with kit.frame(s * AISLE, y, turn=side):
                hole(2.0, 4.0, 7.6, 9.1, 0.8, STONE)
        for x in (17.7, 28.2):
            for y, b in ((TRANS_Y1, 0.0), (TRANS_Y0, 180.0)):
                with kit.frame(s * x, y, turn=b):
                    roundel(1.7, 17.4, 0.8, STONE)
        with kit.frame(s * TRANS_FACE, TRANS_MID, turn=side):
            hole(3.2, 0.0, 5.6, 7.2, 1.5, GREY)
            for u in (-10.5, 10.5):
                hole(1.6, 4.5, 8.5, 8.5, 0.8, GREY, u=u)
            hole(3.0, 15.0, 19.8, 19.8, 1.0, GREY)
            for u in (-4.6, 4.6):
                hole(1.3, 15.4, 18.6, 19.25, 0.6, GREY, u=u)
    for k in range(5):
        b = 108.0 + 36.0 * k
        x, y = around(APSE_R * math.cos(math.radians(18.0)), b, 0.0, APSE_Y)
        with kit.frame(x, y, turn=b):
            hole(1.8, 13.5, 18.5, 20.6, 0.8, STONE)
    for b in CHAPELS:
        x, y = around(CHAPEL_RING + CHAPEL_R * math.cos(math.radians(22.5)), b, 0.0, APSE_Y)
        with kit.frame(x, y, turn=b):
            hole(1.2, 3.0, 6.5, 7.4, 0.6, STONE)
    for k in range(8):
        b = 45.0 * k
        x, y = around(DRUM_R, b, 0.0, DOME_Y)
        with kit.frame(x, y, turn=b):
            hole(3.0, 33.6, 39.2, 40.7, 1.2, STONE)


def cuts():
    front_cuts()
    wing_cuts()
    church_cuts()


def portico():
    block(-TW_OUT, TW_FRONT, 0.0, TW_OUT, STEPS_Y, 0.3, GREY)
    for k in range(1, 4):
        block(-TW_OUT, TW_FRONT, 0.3 * k, TW_OUT, STEPS_Y - 0.6 * k, 0.3 * (k + 1), GREY)
    block(-TW_IN, WALL_Y, 0.0, TW_IN, TW_FRONT, PODIUM, GREY)
    for x in COLS:
        kit.column(x, COL_Y, PODIUM, LOW_TOP - PODIUM, 0.7, WHITE, segments=12)
        kit.column(x, COL_Y, MID_TOP, HIGH_TOP - MID_TOP, 0.6, WHITE, segments=12)
    block(-TW_IN, WALL_Y, LOW_TOP, TW_IN, TW_FRONT, MID_TOP, WHITE)
    block(-TW_IN, 50.0, MID_TOP, TW_IN, 50.5, 14.7, WHITE)
    block(-TW_IN, WALL_Y, HIGH_TOP, TW_IN, TW_FRONT, FRONT_TOP, WHITE)
    for u in BAYS_FRONT:
        if abs(u) > 1.0:
            kit.statue(u, WALL_Y - 0.35, 15.6, 2.6, WHITE)
    block(-TW_OUT - 0.4, TW_BACK - 0.4, 25.4, TW_OUT + 0.4, TW_FRONT + 0.4, FRONT_TOP, WHITE)
    block(-TW_IN, 47.4, FRONT_TOP, TW_IN, 50.9, 26.9, WHITE)
    for x in (-10.2, -6.3, 6.3, 10.2):
        kit.statue(x, 49.6, 26.9, 3.0, WHITE)
    kit.statue(0.0, 50.0, 27.2, 2.8, WHITE)
    for s in (1, -1):
        kit.prism([(s * 3.9, 26.9), (s * 6.2, 26.9), (s * 3.9, 30.4)], 48.6, 50.3, WHITE, axis="y")
    cross(0.0, 49.5, 35.3, 2.2, GOLD)


def quoins(x0, x1, y0, y1, z0, z1, width=1.0, proud=0.25):
    for cx, sx in ((x0, -1), (x1, 1)):
        for cy, sy in ((y0, -1), (y1, 1)):
            block(cx - sx * (width - proud), cy - sy * (width - proud), z0, cx + sx * proud, cy + sy * proud, z1, WHITE)


def towers():
    for s in (1, -1):
        x = s * TW_X
        lo, hi = x - TW_HALF - 0.375, x + TW_HALF + 0.375
        quoins(lo, hi, TW_BACK, TW_FRONT, 0.0, 25.4)
        with kit.frame(x, TW_FRONT):
            kit.box(-2.2, 0.0, 8.4, 2.2, 0.2, 11.6, WHITE)
            kit.statue(0.0, -0.4, 2.2, 2.6, WHITE)
        faces = [(x, TW_FRONT, 0.0), (s * TW_OUT, TW_Y, 90.0 * s), (x, TW_BACK, 180.0)]
        for fx, fy, b in faces:
            with kit.frame(fx, fy, turn=b):
                kit.surround(kit.opening(1.5, 15.3, 18.8, 18.8), 0.3, 0.2, WHITE)
                kit.prism(kit.trace(kit.Polygon(1.0, 16, y=22.3)), 0.0, 0.25, WHITE, axis="y")
                kit.surround(kit.trace(kit.Polygon(1.0, 16, y=22.3)), 0.3, 0.35, GREY)
        h = TW_HALF
        kit.box(x - h - 0.25, TW_Y - h - 0.25, FRONT_TOP, x + h + 0.25, TW_Y + h + 0.25, 27.3, WHITE)
        quoins(x - h, x + h, TW_Y - h, TW_Y + h, 27.3, 36.4, width=0.9, proud=0.2)
        for b in (0.0, 90.0, 180.0, 270.0):
            fx, fy = around(h, b, x, TW_Y)
            with kit.frame(fx, fy, turn=b):
                kit.surround(kit.opening(2.3, 29.0, 32.9, 34.05), 0.3, 0.2, WHITE)
        kit.lathe([(0.0, 30.0), (0.95, 30.0), (0.8, 30.6), (0.6, 31.7), (0.0, 32.0)], GOLD, x, TW_Y, segments=10)
        kit.box(x - h - 0.45, TW_Y - h - 0.45, 36.4, x + h + 0.45, TW_Y + h + 0.45, BELL_TOP, WHITE)
        kit.box(x - 2.9, TW_Y - 2.9, BELL_TOP, x + 2.9, TW_Y + 2.9, 39.2, WHITE)
        kit.box(x - 3.1, TW_Y - 3.1, 39.2, x + 3.1, TW_Y + 3.1, 39.6, WHITE)
        for dx in (-2.65, 2.65):
            for dy in (-2.65, 2.65):
                urn(x + dx, TW_Y + dy, 39.6)
        kit.lathe([(2.6, 39.6), (2.2, 40.5), (1.6, 41.5), (1.15, 42.4)], SLATE, x, TW_Y, segments=8)
        kit.needle(x, TW_Y, 42.4, 46.8, 1.1, SLATE)
        kit.blob(0.5, 0.5, GOLD, x, TW_Y, 47.15, segments=10, steps=5)
        cross(x, TW_Y, 47.6, 3.0)


def wings():
    for s, inner, pav, end, back, front, pav_back, pav_front in WINGS:
        edge = [(inner, back), (inner, front), (pav, front), (pav, pav_front), (end, pav_front), (end, pav_back), (pav, pav_back), (pav, back)]
        if s > 0:
            edge = [(inner, back), (inner, front), (pav, front), (pav, pav_front), (end, pav_front), (ANNEX_X1, ANNEX_Y0), (ANNEX_X0, ANNEX_Y0), (ANNEX_X0, ANNEX_Y1)]
        loop = kit.Loop(edge)
        kit.wall(loop, 6.6, 7.1, 0.5, WHITE, offset=0.15)
        kit.wall(loop, 12.3, WING_TOP, 0.8, WHITE, offset=0.35)
        kit.wall(loop, WING_TOP, WING_FRONT_TOP, 0.45, WHITE)
        kit.hip(min(inner, pav), max(inner, pav), back + 0.45, front - 0.45, WING_TOP, 1.6, SLATE)
        kit.hip(min(pav, end) + 0.45, max(pav, end) - 0.45, pav_back + 0.45, pav_front - 0.45, WING_TOP, 1.6, SLATE)
        cx = (pav + end) / 2
        with kit.frame(cx, pav_front):
            kit.box(-3.9, -0.1, 8.3, 3.9, 0.12, 12.0, GREY)
            kit.box(-3.6, 0.0, 8.6, 3.6, 0.3, 11.7, WHITE)
            kit.prism(kit.segmental(-3.6, 3.6, WING_FRONT_TOP, 2.4, steps=8), -0.6, 0.0, WHITE, axis="y")
            kit.box(-0.8, 0.6, 0.0, 0.8, 2.2, 1.1, WHITE)
            kit.statue(0.0, 1.4, 1.1, 3.0, SLATE)
    ring = kit.Loop([(37.55, 6.9), (63.25, 6.9), (63.25, 32.7), (37.55, 32.7)])
    kit.sweep(ring, [(3.45, WING_TOP), (0.0, 15.7), (-3.9, WING_TOP)], TILE, closed=True, smooth=False)


def church_roofs():
    kit.gable(-NAVE - 0.4, NAVE + 0.4, NAVE_Y0, TW_BACK, EAVES, RIDGE - EAVES, STONE, SLATE)
    for s in (1, -1):
        lean(*sorted((s * NAVE, s * AISLE)), NAVE_Y0, TW_BACK, AISLE_TOP, AISLE_RIDGE - AISLE_TOP, "+x" if s > 0 else "-x")
        lean(s * CROSS_X, s * TRANS_FACE, CROSS_Y0, TRANS_Y0, AISLE_TOP, AISLE_RIDGE - AISLE_TOP, "-y")
        lean(s * CROSS_X, s * TRANS_FACE, TRANS_Y1, NAVE_Y0, AISLE_TOP, AISLE_RIDGE - AISLE_TOP, "+y")
        kit.hip(*sorted((s * 18.6, s * 27.0)), -36.2, CROSS_Y0, CHAPEL_TOP, 2.6, SLATE)
    for s in (1, -1):
        x0, x1 = sorted((s * CROSS_X, s * TRANS_WALL))
        kit.prism([(TRANS_Y1 + 0.4, EAVES), (TRANS_Y0 - 0.4, EAVES), ((TRANS_Y0 + TRANS_Y1) / 2, RIDGE)], x0, x1, STONE, axis="x", edges=[STONE, SLATE, SLATE])
    kit.gable(-APSE_R - 0.3, APSE_R + 0.3, APSE_Y, CROSS_Y0, APSE_TOP, RIDGE - APSE_TOP, STONE, SLATE)
    eave = [(x, y, APSE_TOP) for x, y in apse_plan(APSE_R + 0.3)[1:-1]]
    apex = (0.0, APSE_Y, RIDGE)
    for a, b in zip(eave, eave[1:]):
        kit.face([a, b, apex], ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 - APSE_Y, 3.0), SLATE)
    for b in CHAPELS:
        _, (cx, cy) = chapel_plan(b)
        kit.lathe([(CHAPEL_R + 0.3, CHAPEL_TOP), (0.0, 12.0)], SLATE, cx, cy, segments=8)


def church_details():
    for s in (1, -1):
        for y in PIERS:
            block(s * (AISLE - 0.2), y - 0.8, 0.0, s * (AISLE + 0.8), y + 0.8, 12.0, STONE)
            block(s * 17.3, y - 0.7, 12.0, s * (AISLE + 0.6), y + 0.7, 14.6, STONE)
            kit.pinnacle(s * 18.3, y, 14.6, 16.0, 20.0, 1.4, STONE)
            with kit.frame(0.0, y, turn=90.0 * s):
                flyer(17.4, 14.4, NAVE, 19.2)
        for y in (CROSS_Y0 + 0.6, NAVE_Y0 - 0.6):
            kit.pinnacle(s * 34.3, y, MID_TOP, 15.0, 18.6, 1.2, WHITE, spikes=False)
        for y in (TRANS_Y0, TRANS_Y1):
            kit.pinnacle(s * 33.0, y, EAVES, 23.0, 26.6, 1.3, STONE)
        with kit.frame(s * TRANS_FACE, TRANS_MID, turn=90.0 * s):
            for u in (-6.8, -2.6, 2.6, 6.8):
                kit.column(u, 0.25, 0.0, 12.8, 0.55, GREY, segments=10)
            kit.box(-14.35, -0.3, 12.8, 14.35, 0.75, MID_TOP, WHITE)
            for u in (-7.0, -3.2, 3.2, 7.0):
                kit.box(u - 0.45, 0.0, MID_TOP, u + 0.45, 0.35, 21.4, GREY)
            kit.box(-7.75, -0.2, 21.4, 7.75, 0.6, 22.0, WHITE)
            for m in (1, -1):
                kit.prism([(m * 7.45, MID_TOP), (m * 11.6, MID_TOP), (m * 7.45, 18.2)], -1.3, -0.1, GREY, axis="y")
                kit.prism(kit.trace(kit.Polygon(1.0, 12, x=m * 8.7, y=15.0)), -0.05, 0.25, WHITE, axis="y")
                urn(m * 7.3, -0.4, 22.0, 1.2)
            kit.pediment(-7.75, 7.75, -1.6, 0.5, 22.0, 6.0, WHITE, WHITE, GREY, depth=0.5, frame=0.7)
            cross(0.0, -0.5, 27.6, 2.4)
            kit.surround(kit.opening(3.0, 15.0, 19.8, 19.8), 0.35, 0.2, WHITE)
            kit.prism(kit.segmental(-2.0, 2.0, 20.15, 0.8, steps=6), -0.1, 0.35, WHITE, axis="y")
            for u in (-4.6, 4.6):
                kit.statue(u, -0.3, 15.4, 2.6, WHITE)
    for b in BUTTRESSES:
        with kit.frame(0.0, APSE_Y, turn=b):
            kit.prism([(APSE_R - 0.3, 0.0), (17.4, 0.0), (17.4, 10.0), (APSE_R - 0.3, 21.0)], -0.65, 0.65, STONE, axis="x")
            kit.pinnacle(0.0, 16.7, 10.0, 12.0, 15.6, 1.3, STONE)
    for k in range(6):
        b = 90.0 + 36.0 * k
        x, y = around(APSE_R + 0.1, b, 0.0, APSE_Y)
        kit.pinnacle(x, y, APSE_TOP, 23.2, 26.2, 1.1, STONE, spikes=False)
    rim = [(-CROSS_X, CROSS_Y0), (CROSS_X, CROSS_Y0), (CROSS_X, NAVE_Y0), (-CROSS_X, NAVE_Y0)]
    kit.wall(kit.Loop(rim), CROSS_TOP, CROSS_TOP + 1.0, 0.4, STONE)
    for x in (-11.9, 0.0, 11.9):
        for y in (CROSS_Y0 + 0.6, DOME_Y, NAVE_Y0 - 0.6):
            if x or y != DOME_Y:
                kit.statue(x, y, CROSS_TOP, 3.0, WHITE)


def dome():
    for k in range(8):
        with kit.frame(0.0, DOME_Y, turn=22.5 + 45.0 * k):
            kit.box(-0.85, DRUM_R - 0.4, DRUM_BASE, 0.85, DRUM_R + 0.75, DRUM_TOP, STONE)
            kit.needle(0.0, DRUM_R + 0.4, DRUM_TOP + 1.0, DRUM_TOP + 3.0, 0.45, STONE, sides=4)
        with kit.frame(0.0, DOME_Y, turn=45.0 * k):
            kit.prism(kit.segmental(-2.0, 2.0, 40.9, 1.0, steps=6) + [(2.0, 40.4), (-2.0, 40.4)], DRUM_R - 0.3, DRUM_R + 0.35, STONE, axis="y")
            z = 50.3
            r = DOME_R * math.cos(math.asin((z - DOME_BASE) / DOME_RISE))
            kit.bar((0.0, r - 1.0, z), (0.0, r + 0.5, z), 0.95, WHITE, sides=12)
            kit.prism(kit.trace(kit.Polygon(0.6, 12, y=z)), r + 0.45, r + 0.56, VOID, axis="y")
    kit.cylinder(DRUM_R + 0.85, DRUM_TOP, DOME_BASE, STONE, y=DOME_Y, segments=48)
    top = math.acos(LANTERN_R / DOME_R)
    profile = [(DOME_R * math.cos(top * i / 12), DOME_BASE + DOME_RISE * math.sin(top * i / 12)) for i in range(13)]
    kit.lathe(profile, SLATE, y=DOME_Y, segments=48)
    base = LANTERN_BASE - 0.3
    kit.cylinder(3.0, base, base + 0.9, STONE, y=DOME_Y, segments=24)
    kit.cylinder(1.9, base + 0.9, base + 4.9, VOID, y=DOME_Y, segments=16)
    for k in range(8):
        with kit.frame(0.0, DOME_Y, turn=22.5 + 45.0 * k):
            kit.box(-0.55, 1.6, base + 0.9, 0.55, 2.8, base + 4.9, STONE)
    kit.cylinder(3.1, base + 4.9, base + 5.7, STONE, y=DOME_Y, segments=24)
    z = base + 5.7
    kit.lathe([(2.8, z), (2.7, z + 0.8), (2.2, z + 1.9), (1.4, z + 2.9), (0.75, z + 3.7)], SLATE, y=DOME_Y, segments=24)
    kit.needle(0.0, DOME_Y, z + 3.7, z + 6.5, 0.65, SLATE)
    kit.blob(0.55, 0.55, GOLD, 0.0, DOME_Y, z + 7.0, segments=10, steps=5)
    cross(0.0, DOME_Y, z + 7.5, 2.9)


with kit.frame(turn=TURN):
    kit.carve(masses, cuts)
    portico()
    towers()
    wings()
    church_roofs()
    church_details()
    dome()

kit.finish("almudena")
