import math

import kit

WALL, TRIM, ROOF, DOME, GOLD, GLASS, PLINTH = "honey", "marble", "lead_shade", "anthracite", "gold", "glass", "brick_vermilion_shade"

FRONT, HALF, NAVE = -31.0, 13.75, 9.85
TR0, TR1, TRANSEPT = -7.0, 8.4, 19.9
STEP, STEP_END, CHOIR, APSE_Y, APSE_R = 12.0, 13.0, 10.1, 21.5, 10.1
CROSSING = (TR0 + TR1) / 2
TOWER_BACK = -24.0

PLINTH_TOP, ARCHITRAVE, CORNICE, EAVES, RISE = 0.8, 13.9, 14.85, 15.4, 4.0

DOOR = (2.4, 0.0, 4.6, 4.6)
SIDE_DOOR = (1.6, 0.0, 3.4, 3.4)
LUNETTE = (5.0, 9.4, 9.4, 11.9)
TALL = (2.2, 6.6, 10.2, 11.3)
SMALL = (1.6, 6.6, 9.6, 10.4)
TOWER_LOW = (1.4, 2.4, 4.6, 5.3)
TOWER_HIGH = (1.5, 7.4, 10.2, 10.95)
PANEL = 4.0, 12.2

TOWER_X, TOWER_Y = 9.6, -27.3
T_PLINTH, T_PLINTH_TOP = 3.6, 17.3
T_BELFRY, T_BELFRY_TOP, T_ENT = 3.3, 23.4, 24.0
T_ARCH = (1.9, 18.2, 21.6, 22.55)
T_ATTIC, T_ATTIC_TOP, T_ATTIC_CAP, T_RISE, OCULUS = 2.4, 27.9, 28.35, 2.0, 26.6
T_DOME = [(2.35, 0.0), (2.35, 0.25), (2.32, 0.7), (2.22, 1.25), (2.0, 1.8), (1.65, 2.3), (1.15, 2.65), (0.55, 2.85), (0.0, 2.9)]
NECK = [(0.4, 0.0), (0.55, 0.25), (0.58, 0.5), (0.42, 0.8), (0.2, 1.0), (0.12, 1.1)]

MAIN, DRUM_R = (0.0, CROSSING), 6.4
SIDE_DOMES = [(0.0, -15.7), (0.0, 19.0)]


def both(build):
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            build()


def arc(cx, cy, r, b0, b1, steps):
    return [(cx + r * math.sin(math.radians(b)), cy + r * math.cos(math.radians(b))) for b in (b0 + (b1 - b0) * i / steps for i in range(steps + 1))]


HALF_PLAN = [(HALF, FRONT), (HALF, TR0), (TRANSEPT, TR0), (TRANSEPT, TR1), (STEP, TR1), (STEP, STEP_END), (CHOIR, STEP_END)]
FOOT = HALF_PLAN + arc(0.0, APSE_Y, APSE_R, 90.0, -90.0, 24) + [(-x, y) for x, y in reversed(HALF_PLAN)]


def tangent(bearing, half):
    d = math.degrees(half / APSE_R)
    return arc(0.0, APSE_Y, APSE_R, bearing - d, bearing + d, 1)


# The south half's wall faces (a, b) with their openings (u or None for the middle, outline), planar first.
def faces():
    yield (TRANSEPT, TR1), (TRANSEPT, TR0), [(None, DOOR), (None, TALL)]
    yield (HALF, TR0), (HALF, TOWER_BACK), [(None, SIDE_DOOR), (None, LUNETTE)]
    yield (HALF, TOWER_BACK), (HALF, FRONT), [(None, TOWER_LOW), (None, TOWER_HIGH)]
    yield (STEP, STEP_END), (STEP, TR1), [(None, SMALL)]
    yield (CHOIR, APSE_Y), (CHOIR, STEP_END), [(None, TALL)]
    yield *tangent(58.0, 2.8), [(None, SIDE_DOOR), (None, LUNETTE)]


PLANAR = 5
AXIS_FRONT = ((HALF, FRONT), (-HALF, FRONT))
ROSE_Z, ROSE_R = 10.3, 1.6


def roundel(u, z, r):
    return kit.trace(kit.Polygon(r, 20, x=u, y=z))


# The tower's octagonal attic round (x, y), its flats `out` beyond the attic's.
def attic(x, y, out):
    return kit.trace(kit.Polygon((T_ATTIC + out) / math.cos(math.pi / 8), 8, start=22.5, x=x, y=y))


def tower_face(k, half):
    return kit.frame(TOWER_X, TOWER_Y, turn=90.0 * k), kit.side((-half, half), (half, half))


def body():
    kit.prism(FOOT, 0.0, EAVES, WALL, cap=ROOF)
    kit.prism(kit.offset(FOOT, 0.2), 0.0, PLINTH_TOP, PLINTH)
    kit.prism(kit.offset(FOOT, 0.14), PLINTH_TOP, PLINTH_TOP + 0.25, TRIM)

    def tower():
        x, y = TOWER_X, TOWER_Y
        kit.box(x - T_PLINTH, y - T_PLINTH, EAVES - 0.1, x + T_PLINTH, y + T_PLINTH, T_PLINTH_TOP, WALL)
        kit.box(x - T_BELFRY, y - T_BELFRY, T_PLINTH_TOP - 0.05, x + T_BELFRY, y + T_BELFRY, T_BELFRY_TOP, WALL)
        kit.prism(attic(x, y, 0.0), T_ENT - 0.05, T_ATTIC_TOP, WALL)

    both(tower)


def cut(a, b, items):
    with kit.side(a, b) as length:
        for u, w in items:
            kit.hole(kit.opening(*w, u=length / 2 if u is None else u, steps=6), 0.9 if w[1] <= 0 else 0.7, WALL, GLASS)


def cuts():
    def half():
        for a, b, items in faces():
            cut(a, b, items)

    both(half)
    cut(*tangent(0.0, 2.8), [(None, LUNETTE)])
    with kit.side(*AXIS_FRONT) as length:
        kit.hole(kit.opening(*DOOR, u=length / 2), 0.9, WALL, GLASS)
        kit.hole(roundel(length / 2, ROSE_Z, ROSE_R), 0.6, WALL, GLASS)

    def tower():
        for k in range(4):
            frame, side = tower_face(k, T_BELFRY)
            with frame, side:
                kit.hole(kit.opening(*T_ARCH, u=T_BELFRY, steps=6), 1.3, WALL, GLASS)
            frame, side = tower_face(k, T_ATTIC)
            with frame, side:
                kit.hole(roundel(T_ATTIC, OCULUS, 0.5), 0.4, WALL, GLASS)

    both(tower)


# The outline a surround `band` wide is drawn round, its sill lifted so the band stays above the plinth.
def framed(w, u, band):
    width, sill, spring, crown = w
    return kit.opening(width, max(sill, PLINTH_TOP + 0.25 + band), spring, crown, u=u, steps=6)


def pilaster(u, width, z0, z1, out=0.3):
    kit.relief(u - width / 2, u + width / 2, z0, z1, out, TRIM)
    kit.relief(u - width / 2 - 0.15, u + width / 2 + 0.15, z1 - 0.7, z1, out + 0.15, TRIM)


def dress_face(a, b, items, proud):
    with kit.side(a, b) as length:
        for u, w in items:
            u = length / 2 if u is None else u
            kit.surround(framed(w, u, 0.3), 0.3, proud, TRIM)
            kit.relief(u - w[0] / 2 - 0.5, u + w[0] / 2 + 0.5, w[3] + 0.3, w[3] + 0.7, proud + 0.08, TRIM, bottom=True)
        return length


def dress():
    def half():
        for k, (a, b, items) in enumerate(faces()):
            length = dress_face(a, b, items, 0.14 if k < PLANAR else 0.45)
            if k == 0:
                with kit.side(a, b):
                    for u in (0.55, 1.7, length / 2 - 2.4, length / 2 + 2.4, length - 1.7, length - 0.55):
                        pilaster(u, 0.9, PLINTH_TOP + 0.25, ARCHITRAVE)
        with kit.side((TRANSEPT, TR0), (HALF, TR0)) as length:
            for u in (0.55, length - 0.55):
                pilaster(u, 0.9, PLINTH_TOP + 0.25, ARCHITRAVE)
        with kit.side((STEP, TR1), (TRANSEPT, TR1)) as length:
            pilaster(length - 0.55, 0.9, PLINTH_TOP + 0.25, ARCHITRAVE)

    both(half)
    dress_face(*tangent(0.0, 2.8), [(None, LUNETTE)], 0.45)
    kit.prism(kit.offset(FOOT, 0.15), ARCHITRAVE, CORNICE, TRIM)
    kit.prism(kit.offset(FOOT, 0.55), CORNICE, EAVES + 0.05, TRIM, cap=ROOF)
    front()


def front():
    with kit.side(*AXIS_FRONT) as length:
        mid = length / 2
        for x in (3.45, 8.35):
            for s in (-1, 1):
                pilaster(mid + s * x, 1.2, PLINTH_TOP + 0.25, ARCHITRAVE, 0.35)
        for u in (0.45, length - 0.45):
            pilaster(u, 0.9, PLINTH_TOP + 0.25, ARCHITRAVE)
        for x, w in ((5.9, 2.7), (11.05, 2.3)):
            for s in (-1, 1):
                kit.surround(kit.opening(w, PANEL[0], PANEL[1], PANEL[1], u=mid + s * x), 0.22, 0.1, TRIM)
        kit.surround(framed(DOOR, mid, 0.4), 0.4, 0.2, TRIM)
        kit.box(mid - 2.3, -0.05, DOOR[2] + 0.4, mid + 2.3, 0.4, DOOR[2] + 0.95, TRIM)
        kit.prism([(mid - 2.45, DOOR[2] + 0.95), (mid + 2.45, DOOR[2] + 0.95), (mid, DOOR[2] + 2.0)], -0.05, 0.45, TRIM, axis="y")
        kit.surround(roundel(mid, ROSE_Z, ROSE_R), 0.4, 0.22, TRIM)


def gables():
    with kit.frame(turn=180.0):
        kit.pediment(-NAVE - 0.3, NAVE + 0.3, -CROSSING, -FRONT + 0.45, EAVES, RISE, TRIM, ROOF, WALL, depth=0.7, frame=0.6)

    def arm():
        w = (TR1 - TR0) / 2
        with kit.frame(y=CROSSING, turn=90.0):
            kit.pediment(-w - 0.3, w + 0.3, 0.0, TRANSEPT + 0.45, EAVES, RISE, TRIM, ROOF, WALL, depth=0.6, frame=0.55)

    both(arm)
    kit.gable(-CHOIR, CHOIR, CROSSING, APSE_Y, EAVES, RISE, WALL, ROOF)
    half_cone(APSE_Y, CHOIR, EAVES, RISE)
    tympanum = FRONT - 0.45 + 0.7
    kit.lathe([(0.8, 16.35), (0.85, 16.65), (0.95, 17.1), (0.62, 17.25), (0.6, 17.45), (0.3, 17.6), (0.0, 17.7)], GOLD, 0.0, tympanum, segments=16)
    for s in (-1, 1):
        kit.bar((-1.9 * s, tympanum - 0.1, 15.95), (1.9 * s, tympanum - 0.1, 17.85), 0.15, GOLD)


# The apse's roof: a half cone over the semicircle beyond y, its section the gable's triangle.
def half_cone(y, r, z, rise, steps=24):
    apex = (0.0, y, z + rise)
    rim = [(px, py, z) for px, py in arc(0.0, y, r, 90.0, -90.0, steps)]
    with kit.welded():
        for p, q in zip(rim, rim[1:]):
            mx, my = (p[0] + q[0]) / 2, (p[1] + q[1]) / 2 - y
            kit.face([p, q, apex], (mx * rise / r, my * rise / r, r), ROOF, smooth=True)
    kit.face(rim, (0.0, 0.0, -1.0), ROOF)


def tower():
    x, y = TOWER_X, TOWER_Y
    kit.box(x - T_PLINTH - 0.25, y - T_PLINTH - 0.25, T_PLINTH_TOP - 0.5, x + T_PLINTH + 0.25, y + T_PLINTH + 0.25, T_PLINTH_TOP, TRIM, top=ROOF)
    for k in range(4):
        frame, side = tower_face(k, T_BELFRY)
        with frame, side:
            kit.surround(kit.opening(T_ARCH[0], T_ARCH[1] + 0.3, *T_ARCH[2:], u=T_BELFRY, steps=6), 0.3, 0.15, TRIM)
            for u, w in ((0.4, 0.7), (2 * T_BELFRY - 0.4, 0.7), (T_BELFRY - 1.55, 0.5), (T_BELFRY + 1.55, 0.5)):
                pilaster(u, w, T_PLINTH_TOP, T_BELFRY_TOP, 0.25)
        frame, side = tower_face(k, T_ATTIC)
        with frame, side:
            kit.surround(roundel(T_ATTIC, OCULUS, 0.5), 0.2, 0.12, TRIM)
        with kit.frame(x, y, turn=90.0 * k):
            kit.pediment(-T_BELFRY - 0.35, T_BELFRY + 0.35, 0.0, T_BELFRY + 0.35, T_ENT, T_RISE, TRIM, ROOF, WALL, depth=0.4, frame=0.35)
    kit.box(x - T_BELFRY - 0.35, y - T_BELFRY - 0.35, T_BELFRY_TOP, x + T_BELFRY + 0.35, y + T_BELFRY + 0.35, T_ENT, TRIM, top=ROOF)
    kit.prism(attic(x, y, 0.2), T_ATTIC_TOP - 0.25, T_ATTIC_TOP, TRIM)
    kit.prism(attic(x, y, 0.4), T_ATTIC_TOP, T_ATTIC_CAP, TRIM, cap=ROOF)
    z = T_ATTIC_CAP
    kit.lathe([(r, z + h) for r, h in T_DOME], DOME, x, y, segments=32)
    top = z + T_DOME[-1][1]
    kit.lathe([(r, top - 0.1 + h) for r, h in NECK], DOME, x, y, segments=12)
    finial(x, y, top - 0.1 + NECK[-1][1], 0.32, 2.0, 0.32)


def finial(x, y, z, ball, height, t):
    kit.blob(ball, ball, GOLD, x=x, y=y, z=z + ball * 0.8, segments=12, steps=6)
    cross(x, y, z + ball * 1.6, height, t)


def cross(x, y, z, h, t):
    kit.box(x - t / 2, y - t / 2, z, x + t / 2, y + t / 2, z + h, GOLD)
    kit.box(x - 0.3 * h, y - t / 2, z + 0.66 * h - t / 2, x + 0.3 * h, y + t / 2, z + 0.66 * h + t / 2, GOLD)
    for dx, dz in ((-0.3 * h, 0.66 * h), (0.3 * h, 0.66 * h), (0.0, h)):
        kit.box(x + dx - 0.7 * t, y - t / 2, z + dz - 0.7 * t, x + dx + 0.7 * t, y + t / 2, z + dz + 0.7 * t, GOLD)


# A dark dome of radius r rising `rise` from z on (x, y), its ribs; returns the height of its shell at radius `at`.
def shell(x, y, z, r, rise, ribs, at):
    steps = 16
    curve = [(r * math.cos(math.pi / 2 * i / steps), z + rise * math.sin(math.pi / 2 * i / steps)) for i in range(steps + 1)]
    kit.lathe(curve, DOME, x, y, segments=48)
    kit.ribs([p for p in curve if p[0] > at + 0.2], ribs, 0.3, 0.12, DOME, x, y)
    return z + rise * math.sqrt(1.0 - (at / r) ** 2)


# A lantern of radius r from z0 to z1 on (x, y): arched windows between pilasters, a cornice, its small dome and the cross.
def lantern(x, y, z0, z1, r, count, cross_h):
    kit.cylinder(r, z0 - 0.4, z0, WALL, x, y, segments=24)
    kit.openings(kit.Arc(r, x=x, y=y), count, z0, z1, 0.45 * 2 * math.pi * r / count, z0 + 0.5, z1 - 0.5, WALL, GLASS, depth=0.3, back=0.4, arch=True)
    for k in range(count):
        b = 360.0 * k / count
        with kit.frame(x + r * math.sin(math.radians(b)), y + r * math.cos(math.radians(b)), turn=b):
            kit.box(-0.22, -0.3, z0, 0.22, 0.15, z1, TRIM)
    kit.cylinder(r + 0.3, z1, z1 + 0.4, TRIM, x, y, segments=24)
    cap = [((r + 0.15) * math.cos(math.pi / 2 * i / 8), z1 + 0.4 + 0.55 * r * math.sin(math.pi / 2 * i / 8)) for i in range(9)]
    kit.lathe(cap, DOME, x, y, segments=24)
    top = cap[-1][1]
    kit.cylinder(0.12, top - 0.1, top + 0.3, GOLD, x, y, segments=8)
    finial(x, y, top + 0.2, 0.3, cross_h, 0.3)


def main_dome():
    x, y = MAIN
    kit.cylinder(DRUM_R + 0.9, EAVES - 0.3, 22.1, WALL, x, y, segments=48)
    kit.cylinder(DRUM_R + 1.15, 22.1, 22.6, TRIM, x, y, segments=48)
    drum = kit.Arc(DRUM_R, start=-18.0, end=342.0, x=x, y=y)
    kit.openings(drum, 10, 22.6, 30.4, 1.7, 23.6, 29.0, WALL, GLASS, depth=0.5, back=0.8, arch=True)
    for k in range(10):
        b = -18.0 + 36.0 * k
        with kit.frame(x + DRUM_R * math.sin(math.radians(b)), y + DRUM_R * math.cos(math.radians(b)), turn=b):
            for dx in (-0.6, 0.6):
                kit.box(dx - 0.28, -0.4, 22.6, dx + 0.28, 0.22, 30.4, TRIM)
    kit.cylinder(DRUM_R + 0.4, 30.4, 30.9, TRIM, x, y, segments=48)
    kit.cylinder(DRUM_R + 0.65, 30.9, 31.2, TRIM, x, y, segments=48)
    foot = shell(x, y, 31.2, DRUM_R + 0.4, 6.6, 24, 2.0)
    lantern(x, y, foot - 0.2, foot + 3.9, 2.0, 8, 1.9)


def side_dome(x, y):
    kit.cylinder(5.0, EAVES - 0.3, 20.8, WALL, x, y, segments=48)
    kit.cylinder(5.15, 20.8, 21.7, TRIM, x, y, segments=48)
    kit.cylinder(5.4, 21.7, 22.0, TRIM, x, y, segments=48)
    foot = shell(x, y, 22.0, 4.8, 4.5, 16, 1.5)
    lantern(x, y, foot - 0.2, foot + 2.3, 1.5, 6, 1.5)


kit.carve(body, cuts)
dress()
gables()
both(tower)
main_dome()
for x, y in SIDE_DOMES:
    side_dome(x, y)

kit.finish("holy_spirit_cathedral")
