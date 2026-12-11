import math

import kit

WALL, SHADE, GOLD, ROOF, CUPOLA, GLASS = "marble", "marble_shade", "gold", "lead", "lead_shade", "glass"

TY = -16.4
BASE_X, BASE_W, BASE_E, BASE_TOP, BASE_RISE = 15.8, -26.3, -6.7, 16.2, 3.5
BASE_CORNICE = 17.0
BY = (BASE_W + BASE_E) / 2
PORTICO, PORTICO_FRONT, PILASTERS = 7.3, -27.1, (-6.0, -2.3, 2.3, 6.0)

PODIUM, PODIUM_TOP = 9.0, 21.3
T1_HALF, T1_TOP, T1_ENT, T1_CORNICE, T1_RISE = 6.7, 34.3, 35.0, 35.4, 3.6
T1_COLS, T1_OUT, T1_R = (-5.55, -3.0, 3.0, 5.55), 7.75, 0.62
T1_ARCH = (3.4, PODIUM_TOP, 29.6, 31.3)

T2_PLINTH, T2_FOOT = 6.0, 39.8
T2_HALF, T2_TOP, T2_ENT, T2_RISE = 4.7, 48.6, 49.5, 2.0
T2_COLS, T2_OUT, T2_R = (-2.15, 2.15), 5.45, 0.55
T2_ARCH = (2.3, T2_FOOT, 44.6, 45.75)

R_PODIUM, R_FOOT = 5.0, 53.2
R_CORE, R_COL, R_COL_R, R_CAP = 3.5, 4.4, 0.48, 61.4
R_ARCH = (2.0, R_FOOT, 58.6, 59.6)
R_BEARINGS = (20.0, 45.0, 70.0, 110.0, 135.0, 160.0, 200.0, 225.0, 250.0, 290.0, 315.0, 340.0)

CLOCK_R, CLOCK_FOOT, CLOCK_TOP, CLOCK_Z = 4.4, 64.0, 71.8, 70.0
DOME_FOOT = 72.4
DOME = [(4.4, 0.0), (4.55, 0.45), (4.65, 1.2), (4.65, 1.9), (4.5, 2.6), (4.2, 3.35), (3.7, 4.1), (2.95, 4.75), (2.1, 5.2), (1.5, 5.45), (1.25, 5.6)]
LANTERN_R, LANTERN_FOOT, LANTERN_TOP = 1.35, 77.8, 80.4
BULB = [(0.9, 0.0), (1.2, 0.35), (1.3, 0.75), (1.15, 1.2), (0.75, 1.65), (0.35, 2.05), (0.2, 2.3)]
TOP = 89.5

CY = 12.5
HALF_PLAN = [
    (0.0, 27.0), (6.6, 27.0), (7.2, 25.9), (11.3, 25.9), (13.6, 24.0), (13.6, 19.4), (14.3, 19.4), (14.3, 5.2),
    (13.6, 5.2), (13.6, 0.4), (12.6, 0.4), (12.6, -6.7), (0.0, -6.7),
]
FOOT = HALF_PLAN[1:-1] + [(-x, y) for x, y in reversed(HALF_PLAN[1:-1])]
PLINTH, STRING, EAVES, CORNICE, PARAPET = 1.0, (7.4, 7.9), 15.4, 16.2, 17.0
LOWER = (1.5, 2.4, 5.8, 5.8)
UPPER = (1.6, 9.0, 12.2, 13.0)
DOOR = (2.4, 0.0, 4.6, 5.8)
GABLE_WINDOW = (3.0, 7.6, 12.6, 14.1)

DRUM_R, DRUM_FOOT, DRUM_TOP, MAIN_DOME = 6.1, 18.4, 27.4, 28.3
MAIN_SHELL = [(6.35, 0.0), (6.3, 0.8), (6.05, 1.9), (5.6, 2.9), (4.9, 3.8), (4.0, 4.6), (2.9, 5.2), (2.0, 5.5)]
MAIN_LANTERN_R, MAIN_LANTERN_TOP = 2.1, 37.6
ONION = [(0.6, 0.0), (0.75, 0.05), (0.93, 0.14), (1.0, 0.25), (0.97, 0.37), (0.85, 0.5), (0.66, 0.62), (0.45, 0.73), (0.27, 0.83), (0.14, 0.91), (0.07, 0.96), (0.0, 1.0)]

TURRETS = [(8.3, 4.4), (8.3, 20.5), (-8.3, 4.4), (-8.3, 20.5)]
TURRET_R, TURRET_TOP, TURRET_CAP, TURRET_LANTERN, TURRET_LANTERN_TOP = 2.9, 24.2, 24.7, 1.15, 29.6


def both(build):
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            build()


def tier_face(k, half, y=TY):
    return kit.frame(y=y, turn=90.0 * k), kit.side((-half, half), (half, half))


# An Orthodox cross h tall standing on (x, y, z), its bars t thick, its arms across x.
def cross(x, y, z, h, t):
    kit.box(x - t / 2, y - t / 2, z, x + t / 2, y + t / 2, z + h, GOLD)
    kit.box(x - 0.26 * h, y - t / 2, z + 0.66 * h - t / 2, x + 0.26 * h, y + t / 2, z + 0.66 * h + t / 2, GOLD)
    kit.box(x - 0.14 * h, y - t / 2, z + 0.86 * h - t / 2, x + 0.14 * h, y + t / 2, z + 0.86 * h + t / 2, GOLD)
    kit.bar((x - 0.17 * h, y, z + 0.36 * h), (x + 0.17 * h, y, z + 0.26 * h), t / 2, GOLD)


# A gilt onion of greatest radius r and height h from z on (x, y), a cross of height c above it.
def onion(x, y, z, r, h, c):
    kit.lathe([(r * a, z + h * b) for a, b in ONION], GOLD, x, y, segments=24)
    kit.cylinder(0.12 * r, z + 0.92 * h, z + h + 0.15 * r, GOLD, x, y, segments=8)
    cross(x, y, z + h + 0.1 * r, c, max(0.22, 0.13 * r))


# A round drum on (x, y) from z0 to z1 of radius r, `count` arched windows, pilasters between, and its cornice.
def drum(x, y, z0, z1, r, count, window):
    width, sill, head = window
    kit.openings(kit.Arc(r, x=x, y=y), count, z0, z1, width, sill, head, WALL, GLASS, depth=0.4, back=0.6, arch=True)
    for k in range(count):
        b = 360.0 * (k + 0.5) / count
        with kit.frame(x + r * math.sin(math.radians(b)), y + r * math.cos(math.radians(b)), turn=b):
            kit.box(-0.25 * r / 3, -0.3, z0, 0.25 * r / 3, 0.22, z1, WALL)
    kit.cylinder(r + 0.25, z1, z1 + 0.35, WALL, x, y, segments=32)
    kit.cylinder(r + 0.45, z1 + 0.35, z1 + 0.7, WALL, x, y, segments=32)


def body():
    kit.box(-BASE_X, BASE_W, 0.0, BASE_X, BASE_E, BASE_TOP, WALL)
    kit.box(-PODIUM, TY - PODIUM, BASE_TOP, PODIUM, TY + PODIUM, PODIUM_TOP, WALL)
    kit.box(-T1_HALF, TY - T1_HALF, PODIUM_TOP - 0.05, T1_HALF, TY + T1_HALF, T1_TOP, WALL)
    kit.box(-T2_HALF, TY - T2_HALF, T2_FOOT - 0.05, T2_HALF, TY + T2_HALF, T2_TOP, WALL)
    kit.cylinder(R_CORE, R_FOOT - 0.05, R_CAP + 0.1, WALL, 0.0, TY, segments=32)
    kit.prism(FOOT, 0.0, CORNICE, WALL)


# Faces of the cathedral's south half (a, b, bays), walked with the outside on the left; the middle bay of the risalit is the door.
def faces():
    yield (7.2, 25.9), (11.3, 25.9), 1
    yield (13.6, 24.0), (13.6, 19.4), 1
    yield (14.3, 19.4), (14.3, 5.2), 3
    yield (13.6, 5.2), (13.6, 0.4), 1
    yield (12.6, 0.4), (12.6, -6.7), 1


def bays(length, count):
    return [length * (i + 0.5) / count for i in range(count)]


def cuts():
    def half():
        for a, b, n in faces():
            with kit.side(a, b) as length:
                for i, u in enumerate(bays(length, n)):
                    lower = DOOR if n == 3 and i == 1 else LOWER
                    kit.hole(kit.opening(*lower, u=u), 0.7, SHADE, GLASS)
                    kit.hole(kit.opening(*UPPER, u=u), 0.6, SHADE, GLASS)
        with kit.side((BASE_X, BASE_E), (BASE_X, BASE_W)) as length:
            kit.hole(kit.opening(*GABLE_WINDOW, u=length / 2), 0.8, SHADE, GLASS)
            kit.hole(kit.opening(*LOWER, u=length / 2), 0.6, SHADE, GLASS)

    both(half)
    with kit.side((-6.6, 27.0), (6.6, 27.0)) as length:
        for u in bays(length, 3):
            kit.hole(kit.opening(*LOWER, u=u), 0.6, SHADE, GLASS)
            kit.hole(kit.opening(*UPPER, u=u), 0.6, SHADE, GLASS)
    with kit.side((BASE_X, BASE_W), (-BASE_X, BASE_W)) as length:
        kit.hole(kit.opening(3.0, 0.0, 5.4, 6.9, u=length / 2), 0.9, SHADE, GLASS)
        kit.hole(kit.opening(1.8, 9.0, 12.6, 13.5, u=length / 2), 0.6, SHADE, GLASS)
        for u in (length / 2 - 4.15, length / 2 + 4.15, 4.3, length - 4.3):
            kit.hole(kit.opening(*LOWER, u=u), 0.6, SHADE, GLASS)
            kit.hole(kit.opening(*UPPER, u=u), 0.6, SHADE, GLASS)
    for k in range(4):
        frame, side = tier_face(k, T1_HALF)
        with frame, side:
            kit.hole(kit.opening(*T1_ARCH, u=T1_HALF, steps=6), 1.6, SHADE, GLASS)
        frame, side = tier_face(k, T2_HALF)
        with frame, side:
            kit.hole(kit.opening(*T2_ARCH, u=T2_HALF, steps=6), 1.4, SHADE, GLASS)
        frame, side = tier_face(k, R_CORE + 0.4)
        with frame, side:
            kit.hole(kit.opening(*R_ARCH, u=R_CORE + 0.4, steps=6), 1.7, SHADE, GLASS)


def hood(u, head, triangle):
    if triangle:
        kit.prism([(u - 1.25, head + 0.3), (u + 1.25, head + 0.3), (u, head + 1.0)], -0.05, 0.3, WALL, axis="y")
        kit.relief(u - 1.25, u + 1.25, head + 0.1, head + 0.3, 0.32, WALL, bottom=True)
    else:
        kit.relief(u - 1.15, u + 1.15, head + 0.25, head + 0.6, 0.3, WALL, bottom=True)


def window_dress(u, lower, upper=UPPER):
    kit.surround(kit.opening(lower[0], max(lower[1], 0.3), *lower[2:], u=u), 0.25, 0.14, WALL)
    hood(u, lower[3], True)
    kit.surround(kit.opening(*upper, u=u), 0.25, 0.14, WALL)
    hood(u, upper[3], False)


def cathedral_dress():
    def half():
        for a, b, n in faces():
            with kit.side(a, b) as length:
                us = bays(length, n)
                for i, u in enumerate(us):
                    window_dress(u, DOOR if n == 3 and i == 1 else LOWER)
                for u in [0.45, length - 0.45] + [(p + q) / 2 for p, q in zip(us, us[1:])]:
                    kit.relief(u - 0.45, u + 0.45, PLINTH, EAVES, 0.22, WALL)

    both(half)
    with kit.side((-6.6, 27.0), (6.6, 27.0)) as length:
        us = bays(length, 3)
        for u in us:
            window_dress(u, LOWER)
        for u in [0.45, length - 0.45] + [(p + q) / 2 for p, q in zip(us, us[1:])]:
            kit.relief(u - 0.45, u + 0.45, PLINTH, EAVES, 0.22, WALL)
    kit.prism(kit.offset(FOOT, 0.15), 0.0, PLINTH, SHADE)
    kit.prism(kit.offset(FOOT, 0.12), *STRING, WALL)
    kit.prism(kit.offset(FOOT, 0.1), EAVES, EAVES + 0.4, WALL)
    kit.prism(kit.offset(FOOT, 0.5), EAVES + 0.4, CORNICE, WALL)
    kit.prism(kit.offset(FOOT, 0.1), CORNICE, PARAPET, WALL)
    kit.hip(-13.2, 13.2, -6.3, 25.5, PARAPET - 0.3, 2.6, ROOF)


def base_dress():
    kit.box(-BASE_X - 0.15, BASE_W - 0.15, 0.0, BASE_X + 0.15, BASE_E, PLINTH, SHADE)
    kit.box(-BASE_X - 0.1, BASE_W - 0.1, STRING[0], BASE_X + 0.1, BASE_E, STRING[1], WALL)
    kit.box(-BASE_X - 0.45, BASE_W - 0.45, BASE_TOP - 0.6, BASE_X + 0.45, BASE_E, BASE_TOP, WALL)
    kit.box(-BASE_X - 0.15, BASE_W - 0.15, BASE_TOP, BASE_X + 0.15, BASE_E, BASE_CORNICE, WALL)
    for turn in (90.0, 270.0):
        with kit.frame(y=BY, turn=turn):
            half = (BASE_E - BASE_W) / 2
            kit.pediment(-half - 0.3, half + 0.3, 0.0, BASE_X + 0.45, BASE_CORNICE, BASE_RISE, WALL, ROOF, SHADE, depth=0.6, frame=0.55)

    def side():
        with kit.side((BASE_X, BASE_E), (BASE_X, BASE_W)) as length:
            window_dress(length / 2, LOWER, GABLE_WINDOW)
            for u in (0.7, length - 0.7):
                kit.relief(u - 0.7, u + 0.7, PLINTH, BASE_TOP - 0.6, 0.3, WALL)

    both(side)
    with kit.side((BASE_X, BASE_W), (-BASE_X, BASE_W)) as length:
        for u in (length / 2 - 4.15, length / 2 + 4.15, 4.3, length - 4.3):
            window_dress(u, LOWER)
        kit.surround(kit.opening(3.0, 0.4, 5.4, 6.9, u=length / 2), 0.35, 0.2, WALL)
        kit.surround(kit.opening(1.8, 9.0, 12.6, 13.5, u=length / 2), 0.3, 0.15, WALL)
        for x in PILASTERS:
            u = length / 2 - x
            kit.relief(u - 0.75, u + 0.75, PLINTH, BASE_TOP - 0.6, 0.75, WALL)
        kit.relief(0.0, 0.9, PLINTH, BASE_TOP - 0.6, 0.25, WALL)
        kit.relief(length - 0.9, length, PLINTH, BASE_TOP - 0.6, 0.25, WALL)
    with kit.frame(turn=180.0):
        kit.pediment(-PORTICO, PORTICO, -BY, -PORTICO_FRONT, BASE_CORNICE, BASE_RISE, WALL, ROOF, SHADE, depth=0.7, frame=0.6)


def tier1():
    for k in range(4):
        frame, side = tier_face(k, T1_HALF)
        with frame, side:
            kit.surround(kit.opening(T1_ARCH[0], T1_ARCH[1] + 0.4, *T1_ARCH[2:], u=T1_HALF, steps=6), 0.4, 0.2, WALL)
            kit.relief(T1_HALF - 2.3, T1_HALF + 2.3, T1_ARCH[3] + 0.4, T1_ARCH[3] + 0.9, 0.3, WALL, bottom=True)
        with kit.frame(y=TY, turn=90.0 * k):
            for u in T1_COLS:
                kit.column(u, T1_OUT, PODIUM_TOP, T1_TOP - PODIUM_TOP, T1_R, WALL, segments=12)
            kit.pediment(-T1_HALF - 0.5, T1_HALF + 0.5, 0.0, T1_OUT + 1.1, T1_CORNICE, T1_RISE, WALL, ROOF, SHADE, depth=0.6, frame=0.55)
    edge = T1_OUT + 1.4 * T1_R
    kit.box(-PODIUM - 0.3, TY - PODIUM - 0.3, PODIUM_TOP - 0.5, PODIUM + 0.3, TY + PODIUM + 0.3, PODIUM_TOP, WALL)
    kit.box(-edge, TY - edge, T1_TOP, edge, TY + edge, T1_ENT, WALL)
    kit.box(-edge - 0.3, TY - edge - 0.3, T1_ENT, edge + 0.3, TY + edge + 0.3, T1_CORNICE, WALL, top=ROOF)
    kit.box(-T2_PLINTH, TY - T2_PLINTH, T1_CORNICE, T2_PLINTH, TY + T2_PLINTH, T2_FOOT, WALL)


def tier2():
    for k in range(4):
        frame, side = tier_face(k, T2_HALF)
        with frame, side:
            kit.surround(kit.opening(T2_ARCH[0], T2_ARCH[1] + 0.3, *T2_ARCH[2:], u=T2_HALF, steps=6), 0.3, 0.15, WALL)
            kit.relief(0.0, 0.8, T2_FOOT, T2_TOP, 0.25, WALL)
            kit.relief(2 * T2_HALF - 0.8, 2 * T2_HALF, T2_FOOT, T2_TOP, 0.25, WALL)
        with kit.frame(y=TY, turn=90.0 * k):
            for u in T2_COLS:
                kit.column(u, T2_OUT, T2_FOOT, T2_TOP - T2_FOOT, T2_R, WALL, segments=12)
            kit.pediment(-3.3, 3.3, 0.0, T2_OUT + 0.95, T2_ENT, T2_RISE, WALL, ROOF, SHADE, depth=0.5, frame=0.4)
    edge = T2_OUT + 1.4 * T2_R
    kit.box(-edge, TY - edge, T2_TOP, edge, TY + edge, T2_ENT, WALL, top=ROOF)
    kit.hip(-T2_HALF - 0.3, T2_HALF + 0.3, TY - T2_HALF - 0.3, TY + T2_HALF + 0.3, T2_ENT, 2.4, ROOF)


def rotunda():
    kit.cylinder(R_PODIUM, T2_ENT, R_FOOT - 0.5, WALL, 0.0, TY, segments=40)
    kit.cylinder(R_PODIUM + 0.3, R_FOOT - 0.5, R_FOOT, WALL, 0.0, TY, segments=40)
    for b in R_BEARINGS:
        t = math.radians(b)
        kit.column(R_COL * math.sin(t), TY + R_COL * math.cos(t), R_FOOT, R_CAP - R_FOOT, R_COL_R, WALL, segments=10)
    kit.cylinder(R_COL + 0.65, R_CAP, R_CAP + 0.9, WALL, 0.0, TY, segments=40)
    kit.cylinder(R_COL + 0.95, R_CAP + 0.9, R_CAP + 1.5, WALL, 0.0, TY, segments=40)
    kit.cylinder(CLOCK_R + 0.25, R_CAP + 1.5, CLOCK_FOOT, WALL, 0.0, TY, segments=40)


def clock_drum():
    kit.cylinder(CLOCK_R, CLOCK_FOOT, CLOCK_TOP, WALL, 0.0, TY, segments=40)
    kit.cylinder(CLOCK_R + 0.2, CLOCK_FOOT, CLOCK_FOOT + 0.5, WALL, 0.0, TY, segments=40)
    kit.cylinder(CLOCK_R + 0.35, CLOCK_TOP, CLOCK_TOP + 0.3, WALL, 0.0, TY, segments=40)
    kit.cylinder(CLOCK_R + 0.6, CLOCK_TOP + 0.3, DOME_FOOT, WALL, 0.0, TY, segments=40)
    for k in range(4):
        with kit.frame(y=TY, turn=90.0 * k + 45.0):
            kit.box(-0.35, CLOCK_R - 0.3, CLOCK_FOOT, 0.35, CLOCK_R + 0.25, CLOCK_TOP, WALL)
        with kit.frame(y=TY, turn=90.0 * k):
            kit.bar((0.0, CLOCK_R - 0.3, CLOCK_Z), (0.0, CLOCK_R + 0.12, CLOCK_Z), 1.15, WALL, sides=20)
            kit.bar((0.0, CLOCK_R - 0.3, CLOCK_Z), (0.0, CLOCK_R + 0.06, CLOCK_Z), 1.35, GOLD, sides=20)
            kit.box(-0.08, CLOCK_R + 0.1, CLOCK_Z - 0.08, 0.08, CLOCK_R + 0.2, CLOCK_Z + 0.85, GOLD)
            kit.box(-0.08, CLOCK_R + 0.1, CLOCK_Z - 0.08, 0.6, CLOCK_R + 0.2, CLOCK_Z + 0.08, GOLD)


def crown():
    kit.lathe([(r, DOME_FOOT + z) for r, z in DOME], GOLD, 0.0, TY, segments=48)
    sides = 8
    k = 1.0 / math.cos(math.pi / sides)
    with kit.frame(y=TY, turn=22.5):
        kit.lathe([(k * LANTERN_R, LANTERN_FOOT), (k * LANTERN_R, LANTERN_TOP), (k * (LANTERN_R + 0.25), LANTERN_TOP), (k * (LANTERN_R + 0.25), LANTERN_TOP + 0.3), (0.0, LANTERN_TOP + 0.3)], GOLD, segments=sides, smooth=False)
    for j in range(sides):
        with kit.frame(y=TY, turn=45.0 * j):
            kit.box(-0.25, LANTERN_R - 0.1, LANTERN_FOOT + 0.7, 0.25, LANTERN_R + 0.04, LANTERN_TOP - 0.5, GLASS)
    z = LANTERN_TOP + 0.3
    kit.lathe([(r, z + h) for r, h in BULB], GOLD, 0.0, TY, segments=24)
    z += BULB[-1][1]
    kit.cylinder(0.18, z - 0.1, z + 2.3, GOLD, 0.0, TY, segments=8)
    kit.blob(0.38, 0.38, GOLD, y=TY, z=z + 2.0, segments=12, steps=6)
    cross(0.0, TY, z + 2.3, TOP - z - 2.3, 0.4)


def main_dome():
    x, y = 0.0, CY
    kit.cylinder(DRUM_R + 0.4, PARAPET - 0.5, DRUM_FOOT, WALL, x, y, segments=48)
    drum(x, y, DRUM_FOOT, DRUM_TOP, DRUM_R, 8, (1.5, 19.6, 25.6))
    kit.lathe([(r, MAIN_DOME + z) for r, z in MAIN_SHELL], CUPOLA, x, y, segments=48)
    for k in range(4):
        with kit.frame(x, y, turn=90.0 * k):
            kit.bar((0.0, 4.6, MAIN_DOME + 2.0), (0.0, 6.5, MAIN_DOME + 2.0), 0.75, CUPOLA, sides=16)
            kit.bar((0.0, 6.3, MAIN_DOME + 2.0), (0.0, 6.7, MAIN_DOME + 2.0), 0.9, GOLD, sides=16)
            kit.bar((0.0, 6.6, MAIN_DOME + 2.0), (0.0, 6.76, MAIN_DOME + 2.0), 0.55, GLASS, sides=16)
    top = MAIN_DOME + MAIN_SHELL[-1][1]
    drum(x, y, top - 0.3, MAIN_LANTERN_TOP, MAIN_LANTERN_R, 8, (0.55, top + 0.6, MAIN_LANTERN_TOP - 0.6))
    onion(x, y, MAIN_LANTERN_TOP + 0.7, 2.5, 5.0, 3.4)


def turret(x, y):
    kit.cylinder(TURRET_R + 0.3, PARAPET - 0.5, PARAPET + 0.6, WALL, x, y, segments=32)
    drum(x, y, PARAPET + 0.6, TURRET_TOP, TURRET_R, 8, (0.8, PARAPET + 1.6, TURRET_TOP - 0.8))
    z = TURRET_TOP + 0.7
    kit.lathe([(TURRET_R + 0.2, z), (TURRET_R, z + 0.35), (2.6, z + 0.8), (2.0, z + 1.2), (1.3, z + 1.45), (1.0, z + 1.5)], CUPOLA, x, y, segments=32)
    drum(x, y, z + 1.3, TURRET_LANTERN_TOP, TURRET_LANTERN, 4, (0.45, z + 1.9, TURRET_LANTERN_TOP - 0.5))
    onion(x, y, TURRET_LANTERN_TOP + 0.7, 1.45, 3.4, 2.2)


kit.carve(body, cuts)
cathedral_dress()
base_dress()
tier1()
tier2()
rotunda()
clock_drum()
crown()
main_dome()
for x, y in TURRETS:
    turret(x, y)

kit.finish("dormition_cathedral_kharkiv")
