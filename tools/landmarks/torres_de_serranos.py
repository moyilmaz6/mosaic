import math

from mathutils import Vector

import kit

STONE, SHADE, VOID, GOLD, RED, BLUE = "travertine", "travertine_shade", "void", "gilt", "girder_red", "seat_blue_deep"

WEST = [(-6.4, -10.3), (-6.4, 1.6), (-9.7, 5.2), (-15.0, 5.2), (-18.6, 1.6), (-18.6, -10.3)]
EAST = [(19.0, -10.4), (19.0, 2.0), (15.4, 5.3), (9.4, 5.3), (5.8, 2.0), (5.8, -10.4)]
TERRACE, PARAPET, CREST = 30.7, 31.3, 33.0
STRING = (11.3, 11.8)

CENTRE_X0, CENTRE_X1, CENTRE_BACK, CENTRE_FRONT, CENTRE_ROOF = -6.4, 5.8, -10.4, -3.7, 23.0
BLOCK_X0, BLOCK_X1, BLOCK_Y0, BLOCK_TOP = -4.9, 5.0, -15.2, 12.8
GATE_X = -0.6

GALLERY = [
    (-18.6, -8.4), (-18.6, 1.6), (-15.0, 5.2), (-9.7, 5.2), (-6.4, 1.6), (-6.4, -3.7),
    (5.8, -3.7), (5.8, 2.0), (9.4, 5.3), (15.4, 5.3), (19.0, 2.0), (19.0, -8.0),
]
CORBEL, SPRING, FLOOR, WALK, GALLERY_TOP = 17.6, 19.4, 21.3, 22.4, 24.0
PROUD, LIP, BURY = 1.3, 0.5, 0.3
CORBEL_PITCH, CORBEL_W = 2.3, 1.0

STAIR_X0, STAIR_X1, LANDING_X, STAIR_Y0, STAIR_Y1, LANDING = -25.0, -4.9, -9.5, -14.2, -10.3, 12.2

WEST_MOAT = [(-6.4, 1.6), (-6.4, 12.9), (-7.3, 14.2), (-18.8, 14.6), (-27.9, 5.8), (-28.0, -6.0), (-18.6, -8.6), (-18.6, 1.6), (-15.0, 5.2), (-9.7, 5.2)]
EAST_MOAT = [(5.8, 2.0), (9.4, 5.3), (15.4, 5.3), (19.0, 2.0), (19.0, -7.9), (28.2, -7.9), (28.3, 5.4), (19.3, 14.5), (7.7, 14.7), (6.0, 13.1)]
WEST_MOAT_WALL = [(-6.4, 1.6), (-6.4, 12.9), (-7.3, 14.2), (-18.8, 14.6), (-27.9, 5.8), (-28.0, -6.0), (-18.6, -8.6)]
EAST_MOAT_WALL = [(19.0, -7.9), (28.2, -7.9), (28.3, 5.4), (19.3, 14.5), (7.7, 14.7), (6.0, 13.1), (5.8, 2.0)]


def normal(a, b):
    d = (Vector(b) - Vector(a)).normalized()
    return Vector((-d.y, d.x))


# An open polyline moved d to its left, its corners mitred.
def shifted(points, d):
    out = []
    for i, p in enumerate(points):
        ns = [normal(points[j], points[j + 1]) for j in (i - 1, i) if 0 <= j < len(points) - 1]
        mid = sum(ns, Vector((0.0, 0.0))).normalized()
        out.append(tuple(Vector(p) + mid * (d / mid.dot(ns[0]))))
    return out


# A band along a polyline, from v0 to v1 to its left (the outside), z0 to z1.
def strip(points, v0, v1, z0, z1, colour, base=None, cap=None):
    kit.prism(shifted(points, v1) + shifted(points, v0)[::-1], z0, z1, colour, base=base, cap=cap)


def edges(points):
    return list(zip(points, points[1:] + points[:1]))


def turned(n):
    return math.degrees(math.atan2(n.x, n.y))


def corbel(reach):
    w = CORBEL_W / 2
    for k, (z0, z1) in enumerate(((CORBEL, 18.9), (18.9, 20.1), (20.1, FLOOR))):
        kit.box(-w, -BURY, z0, w, reach * (k + 1) / 3, z1, STONE)


def gallery():
    strip(GALLERY, -BURY, PROUD, FLOOR, WALK, STONE, base=SHADE)
    strip(GALLERY, PROUD - LIP, PROUD, WALK, GALLERY_TOP, STONE)
    n = len(GALLERY) - 1
    w = CORBEL_W / 2

    def convex(i):
        if i <= 0 or i >= n:
            return False
        p, q = normal(GALLERY[i - 1], GALLERY[i]), normal(GALLERY[i], GALLERY[i + 1])
        return p.x * q.y - p.y * q.x < 0

    for i in range(n):
        a, b = GALLERY[i], GALLERY[i + 1]
        length = math.dist(a, b)
        count = max(1, round(length / CORBEL_PITCH))
        us = [length * k / count for k in range(count + 1)]
        f = normal(a, b)
        if convex(i):
            mid = (normal(GALLERY[i - 1], a) + f).normalized()
            with kit.frame(*a, turn=turned(mid)):
                corbel(PROUD / mid.dot(f))
        straight = us[1:-1] + ([w] if i == 0 else []) + ([length - w] if i == n - 1 else [])
        for u in straight:
            at = Vector(a).lerp(Vector(b), u / length)
            with kit.frame(at.x, at.y, turn=turned(f)):
                corbel(PROUD)
        first = 2 * w if i == 0 else w if convex(i) else PROUD
        last = length - (2 * w if i == n - 1 else w if convex(i + 1) else PROUD)
        with kit.side(a, b):
            for k in range(count):
                ua = first if k == 0 else us[k] + w
                ub = last if k == count - 1 else us[k + 1] - w
                arc = kit.opening(ub - ua, 0.0, SPRING, 21.05, u=(ua + ub) / 2, steps=4)[2:]
                kit.prism(arc + [(ua, FLOOR), (ub, FLOOR)], PROUD - LIP, PROUD, STONE, axis="y", base=SHADE)
                kit.prism(kit.opening(ub - ua, SPRING, SPRING, 21.05, u=(ua + ub) / 2, steps=4), -0.1, 0.06, SHADE, axis="y")


def outward(plan):
    return plan[::-1] if sum(a[0] * b[1] - b[0] * a[1] for a, b in edges(plan)) > 0 else plan


def tower(plan, back, door=None):
    ring = kit.offset(plan, 0.0)
    inner = kit.offset(plan, -0.7)
    halls = ((7.3, 12.0, 17.0, 21.1), (6.8, 23.0, 26.8, 29.9))

    def body():
        kit.prism(ring, 0.0, TERRACE, STONE, cap=STONE)

    def cuts():
        with kit.side(*back) as length:
            for width, sill, spring, crown in halls:
                kit.hole(kit.opening(width, sill, spring, crown, u=length / 2, steps=6), 10.0, SHADE, VOID, proud=0.4)
            if door:
                kit.hole(kit.opening(2.0, -0.5, 2.8, 3.9, u=door), 1.2, SHADE, VOID, proud=0.4)

    kit.carve(body, cuts)
    with kit.side(*back) as length:
        for width, sill, spring, crown in halls:
            kit.surround(kit.opening(width, sill, spring, crown, u=length / 2, steps=6), 0.55, 0.2, STONE)
    kit.loft([(TERRACE, ring), (PARAPET, ring), (PARAPET, inner), (TERRACE, inner)], STONE, smooth=False)
    for a, b in edges(outward(plan)):
        kit.merlons(kit.Line(a, b), 2.6, PARAPET, CREST - PARAPET, 1.4, 0.7, STONE)
    kit.prism(kit.offset(plan, 0.25), *STRING, STONE)


def turret(x, y):
    kit.cylinder(1.1, TERRACE, 33.3, STONE, x, y, segments=16)
    kit.cylinder(1.3, 33.3, 33.6, STONE, x, y, segments=16)
    kit.dome(1.2, 33.6, 1.1, STONE, x, y, segments=16, steps=4)


def centre():
    front = ((CENTRE_X0, CENTRE_FRONT), (CENTRE_X1, CENTRE_FRONT))
    rear = ((CENTRE_X1, CENTRE_BACK), (CENTRE_X0, CENTRE_BACK))
    block_rear = ((BLOCK_X1, BLOCK_Y0), (BLOCK_X0, BLOCK_Y0))
    hall = (7.6, BLOCK_TOP, 17.6, 21.6)

    def body():
        kit.box(CENTRE_X0, CENTRE_BACK, 0.0, CENTRE_X1, CENTRE_FRONT, CENTRE_ROOF, STONE)
        kit.box(BLOCK_X0, BLOCK_Y0, 0.0, BLOCK_X1, CENTRE_BACK + 0.2, BLOCK_TOP, STONE)

    def cuts():
        with kit.side(*front):
            kit.hole(kit.opening(5.0, -0.5, 4.0, 6.5, u=GATE_X - CENTRE_X0, steps=6), 7.0, SHADE, VOID)
            kit.hole([(0.9, 11.9), (11.3, 11.9), (11.3, 16.6), (0.9, 16.6)], 0.2, STONE, STONE, proud=0.3)
        with kit.side(*block_rear):
            kit.hole(kit.opening(5.6, -0.5, 6.4, 9.6, u=BLOCK_X1 - GATE_X, steps=6), 9.0, SHADE, VOID)
        with kit.side(*rear):
            kit.hole(kit.opening(hall[0], *hall[1:], u=CENTRE_X1 - GATE_X, steps=6), 3.6, SHADE, VOID, proud=0.3)

    def tracery():
        with kit.side(*front):
            for k in range(9):
                u = 1.5 + k * 1.15
                kit.hole(kit.opening(0.75, 12.3, 14.6, 15.4, u=u, steps=3), 0.55, SHADE, SHADE, proud=0.3)
            for k in range(8):
                kit.hole(kit.trace(kit.Polygon(0.42, 10, x=2.075 + k * 1.15, y=16.0)), 0.55, SHADE, SHADE, proud=0.3)

    def all_cuts():
        cuts()
        tracery()

    kit.carve(body, all_cuts)
    with kit.side(*front):
        kit.box(0.0, -0.05, STRING[0], CENTRE_X1 - CENTRE_X0, 0.25, STRING[1], STONE)
        u = GATE_X - CENTRE_X0
        kit.box(u - 0.7, -0.05, 7.3, u + 0.7, 0.3, 9.1, STONE)
        for du in (-2.3, 2.3):
            kit.box(u + du - 0.5, -0.05, 7.6, u + du + 0.5, 0.25, 8.9, STONE)
    with kit.side(*rear):
        kit.surround(kit.opening(hall[0], *hall[1:], u=CENTRE_X1 - GATE_X, steps=6), 0.55, 0.2, STONE)
    strip([(BLOCK_X1, CENTRE_BACK), (BLOCK_X1, BLOCK_Y0), (BLOCK_X0, BLOCK_Y0), (BLOCK_X0, CENTRE_BACK)], -0.4, 0.0, BLOCK_TOP, BLOCK_TOP + 0.9, STONE)
    strip([rear[0], rear[1]], -0.4, 0.0, CENTRE_ROOF, CENTRE_ROOF + 0.8, STONE)
    front_edge = CENTRE_FRONT + PROUD
    kit.merlons(kit.Line((CENTRE_X0 + PROUD, front_edge), (CENTRE_X1 - PROUD, front_edge)), 2.0, GALLERY_TOP, 1.9, 1.3, LIP, STONE)


def stair():
    count = 31
    run, rise = (LANDING_X - STAIR_X0) / count, LANDING / count
    steps = []
    for k in range(count):
        x, z = STAIR_X0 + k * run, k * rise
        steps += [(x, z + rise), (x + run, z + rise)]

    def body():
        kit.prism([(STAIR_X1, 0.0), (STAIR_X1, LANDING)] + steps[::-1] + [(STAIR_X0, 0.0)], STAIR_Y0, STAIR_Y1, STONE, axis="y")

    def cuts():
        with kit.side((STAIR_X1, STAIR_Y0), (STAIR_X0, STAIR_Y0)):
            for x, width, crown in ((-18.6, 2.4, 3.6), (-13.6, 3.0, 6.6), (-8.0, 3.4, 9.0)):
                kit.hole(kit.opening(width, -0.5, crown - width * 0.75, crown, u=STAIR_X1 - x, steps=4), 1.0, SHADE, SHADE, proud=0.3)

    kit.carve(body, cuts)
    kit.prism([(STAIR_X0, 0.0), (LANDING_X, LANDING), (STAIR_X1, LANDING), (STAIR_X1, LANDING + 1.0), (LANDING_X, LANDING + 1.0), (STAIR_X0, 1.0)], STAIR_Y0, STAIR_Y0 + 0.4, STONE, axis="y")


def moat():
    for plan, wall in ((WEST_MOAT, WEST_MOAT_WALL), (EAST_MOAT, EAST_MOAT_WALL)):
        kit.prism(plan, 0.0, 0.2, VOID)
        strip(wall, 0.0, 0.45, 0.0, 1.0, STONE)


def senyera(x, y):
    kit.bar((x, y, TERRACE), (x, y, 40.6), 0.18, STONE, sides=6)
    top, height, length, hoist = 40.3, 3.0, 4.5, 1.1
    band = height / 9
    kit.box(x, y - 0.07, top - height, x + hoist, y + 0.07, top, BLUE)
    for k in range(9):
        kit.box(x + hoist, y - 0.07, top - (k + 1) * band, x + length, y + 0.07, top - k * band, RED if k % 2 else GOLD)


tower(WEST, ((-6.4, -10.3), (-18.6, -10.3)))
tower(EAST, ((19.0, -10.4), (5.8, -10.4)), door=6.6)
turret(-8.4, -5.5)
turret(8.2, -5.7)
gallery()
centre()
stair()
moat()
senyera(12.4, -2.5)

kit.finish("torres_de_serranos")
