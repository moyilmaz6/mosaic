import math
import random

from mathutils import Vector

import kit

WALL, TOWER, SHADE, VOID, BRICK, GOLD, BLUE = (
    "brick_red", "brick_ochre", "brick_red_shade", "void", "brick_vermilion", "albero", "seat_blue_deep",
)

RING = [
    (-12.8, 56.4), (8.9, 56.5), (9.0, 52.5), (9.0, 33.5), (4.8, 33.0), (6.9, 20.6), (7.4, 13.5), (3.1, 10.2),
    (7.7, -2.5), (10.3, -9.5), (20.8, -32.0), (23.2, -37.2), (26.1, -42.8), (25.6, -45.3), (21.9, -49.5),
    (9.4, -48.7), (-6.5, -46.6), (-21.5, -44.1), (-25.4, -36.0), (-21.1, 15.2), (-20.7, 24.0), (-20.3, 34.3),
    (-25.8, 37.6), (-24.6, 45.4), (-23.9, 51.3), (-13.3, 51.4),
]
CHORDS = {5, 8, 10, 13, 15, 17, 19, 22}
WALK, THICK, PARAPET, MERLON = 10.0, 2.4, 0.6, 1.4

OUTER = [
    (20.9, 52.8), (23.5, 23.1), (24.7, 13.3), (27.8, 5.3), (25.1, 3.4), (37.0, -22.8), (47.8, -42.8),
    (50.8, -42.8), (47.9, -57.6), (47.0, -59.7),
]
OUTER_WALK, OUTER_THICK = 6.0, 1.6

VELA = [(3.9, 38.6), (3.9, 53.8), (-10.6, 53.8), (-10.6, 38.6)]
TERRACE = 26.8
HOMENAJE = [(21.9, -49.5), (21.3, -55.9), (33.2, -56.9), (34.1, -46.1), (25.6, -45.3), (22.3, -45.1)]
QUEBRADA = [(9.4, -48.7), (8.8, -53.1), (-7.1, -50.6), (-5.7, -41.5), (10.2, -44.1)]
HUECA = [(-21.5, -44.1), (-21.8, -45.8), (-31.6, -44.1), (-30.0, -35.1), (-25.4, -36.0), (-20.2, -36.9)]
HIDALGOS = [(20.9, 52.8), (20.6, 63.0), (8.7, 62.8), (8.9, 56.5), (9.0, 52.5)]
ARMAS = [(34.0, 14.0), (33.2, 23.8), (23.5, 23.1), (24.7, 13.3)]
PASSAGE = [(23.6, 21.8), (6.9, 20.6), (7.4, 13.5), (24.5, 14.7)]
POLVORA = [(-24.6, 45.4), (-32.4, 46.6), (-33.6, 38.7), (-25.8, 37.6)]
SULTANA = [(-20.7, 24.0), (-22.7, 24.2), (-23.5, 15.4), (-19.2, 15.1), (-18.4, 23.8)]
ALQUIZA = [(10.3, -0.8), (6.3, -3.5), (9.1, -10.2), (13.5, -7.3)]
CRIADO = [(24.5, -30.3), (19.2, -32.8), (21.6, -37.7), (27.0, -35.2)]
CUBO_X, CUBO_Y, CUBO_RX, CUBO_RY, CUBO_FLAT, CUBO_TOP = 40.2, -60.8, 6.8, 6.9, 34.2, 11.2

PLAZA = [
    (23.6, -45.2), (22.3, -42.2), (9.1, -13.7), (-0.2, 11.7), (-4.1, 38.6), (-10.7, 38.8), (-16.6, 37.7),
    (-19.1, 37.5), (-19.4, 34.5), (-19.5, 23.9), (-18.4, 23.8), (-19.2, 15.1), (-20.0, 15.2), (-22.7, -36.4),
    (-20.2, -36.9), (-20.6, -39.2), (-5.7, -41.5), (10.2, -44.1), (22.3, -45.1),
]
HOUSES = [
    (22.3, -42.2), (9.1, -13.7), (-0.2, 11.7), (-4.1, 38.6), (-19.1, 37.5), (-19.6, 15.1), (-22.7, -36.4),
    (-20.6, -39.2), (10.2, -44.1),
]
HOUSES_Y, PATH_NEAR, PATH_FAR, PATH_HALF = (-34.0, 24.0), (-10.7, 24.0), (-2.4, -34.0), 1.5
FLOOR, STUB, STUB_W, PITCH_X, PITCH_Y = 0.25, 1.0, 0.7, 3.4, 3.1

ARCADE = ((-6.5, -46.6), (-21.5, -44.1))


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


def strip(points, v0, v1, z0, z1, colour):
    kit.prism(shifted(points, v1) + shifted(points, v0)[::-1], z0, z1, colour)


def edges(points):
    return list(zip(points, points[1:] + points[:1]))


def outward(plan):
    return plan[::-1] if sum(a[0] * b[1] - b[0] * a[1] for a, b in edges(plan)) > 0 else plan


def battlement(a, b, z, colour, pitch=2.1, width=1.1, height=MERLON):
    if math.dist(a, b) > 1.5:
        kit.merlons(kit.Line(a, b), pitch, z, height, width, 0.6, colour)


def curtain():
    outer, inner = kit.offset(RING, 0.0), kit.offset(RING, -THICK)
    rim = kit.offset(RING, -PARAPET)
    kit.loft([(0.0, outer), (WALK, outer), (WALK, inner), (0.0, inner)], WALL, smooth=False)
    kit.loft([(WALK, outer), (WALK + PARAPET, outer), (WALK + PARAPET, rim), (WALK, rim)], WALL, smooth=False)
    for i, (a, b) in enumerate(edges(RING)):
        if i not in CHORDS:
            battlement(a, b, WALK + PARAPET, WALL)


def outer_wall():
    strip(OUTER, -OUTER_THICK, 0.0, 0.0, OUTER_WALK, WALL)
    strip(OUTER, -PARAPET, 0.0, OUTER_WALK, OUTER_WALK + 0.5, WALL)
    for a, b in zip(OUTER, OUTER[1:]):
        battlement(a, b, OUTER_WALK + 0.5, WALL)


# A crenellated tower to `top`: its windows (z, count) on every face and a gate (face, u).
def tower(plan, top, colour=TOWER, windows=(), gate=None, merlons=True):
    plan = outward(plan)
    faces = edges(plan)

    def body():
        kit.prism(plan, 0.0, top, colour)

    def cuts():
        for k, (a, b) in enumerate(faces):
            with kit.side(a, b) as length:
                for z, count in windows:
                    for n in range(count):
                        kit.hole(kit.opening(0.9, z, z + 1.5, z + 1.5, u=length * (n + 1) / (count + 1)), 0.7, SHADE, VOID)
                if gate and gate[0] == k:
                    kit.hole(kit.opening(2.8, -0.5, 3.4, 4.8, u=gate[1], steps=6), 2.5, SHADE, VOID)

    if windows or gate:
        kit.carve(body, cuts)
    else:
        body()
    ring, inner = kit.offset(plan, 0.0), kit.offset(plan, -0.6)
    rise = 0.8 if merlons else 0.9
    kit.loft([(top, ring), (top + rise, ring), (top + rise, inner), (top, inner)], colour, smooth=False)
    if merlons:
        for a, b in faces:
            battlement(a, b, top + rise, colour, pitch=1.9, width=1.1, height=1.6)


def belfry():
    x0, x1, y0, y1 = -4.6, -1.8, 51.7, 53.4
    z0, ledge, z1 = TERRACE, TERRACE + 2.6, TERRACE + 6.2
    xm = (x0 + x1) / 2

    def body():
        kit.box(x0, y0, z0, x1, y1, z1, BRICK)

    def cuts():
        with kit.side((x0, y1), (x1, y1)):
            kit.hole(kit.opening(1.5, ledge + 0.4, ledge + 1.9, ledge + 2.65, u=xm - x0, steps=6), 3.0, BRICK, BRICK)

    kit.carve(body, cuts)
    kit.box(x0 - 0.15, y0 - 0.15, ledge, x1 + 0.15, y1 + 0.15, ledge + 0.3, TOWER)
    kit.box(x0 - 0.15, y0 - 0.15, z1, x1 + 0.15, y1 + 0.15, z1 + 0.3, TOWER)
    top = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    for a, b in edges(outward(top)):
        kit.merlons(kit.Line(a, b), 0.6, z1 + 0.3, 0.6, 0.4, 0.4, BRICK)
    bell = ledge + 1.0
    kit.lathe([(0.6, bell, VOID), (0.45, bell + 0.4), (0.35, bell + 1.0), (0.0, bell + 1.15)], VOID, xm, (y0 + y1) / 2, segments=12)
    kit.bar((xm, (y0 + y1) / 2, bell + 1.1), (xm, (y0 + y1) / 2, ledge + 2.0), 0.08, VOID)


def flag(x, y, bands):
    top, length, height = TERRACE + 7.0, 2.0, 1.3
    kit.bar((x, y, TERRACE), (x, y, top + 0.3), 0.12, TOWER, sides=6)
    z = top
    for colour, share in bands:
        kit.box(x - 0.06, y - length, z - share * height, x + 0.06, y - 0.1, z, colour)
        z -= share * height


def vela():
    tower(VELA, TERRACE, windows=((21.0, 1), (14.5, 2)), merlons=False)
    belfry()
    flag(0.1, 52.6, [(BLUE, 1.0)])
    flag(1.7, 52.6, [(BRICK, 0.25), (GOLD, 0.5), (BRICK, 0.25)])
    flag(3.2, 52.6, [(BRICK, 1.0)])


def cubo():
    arc = [
        (CUBO_X + CUBO_RX * math.cos(math.radians(t)), CUBO_Y + CUBO_RY * math.sin(math.radians(t)))
        for t in range(90, -91, -10)
    ]
    plan = [(CUBO_FLAT, CUBO_Y - CUBO_RY), (CUBO_FLAT, CUBO_Y + CUBO_RY)] + arc
    kit.prism(plan, 0.0, CUBO_TOP, WALL, smooth=True)
    band, inner = kit.offset(plan, 0.3), kit.offset(plan, -0.6)
    kit.prism(band, CUBO_TOP, CUBO_TOP + 0.4, WALL, smooth=True)
    kit.loft([(CUBO_TOP + 0.4, plan), (CUBO_TOP + 1.8, plan), (CUBO_TOP + 1.8, inner), (CUBO_TOP + 0.4, inner)], WALL, smooth=False)


def arcade():
    a, b = ARCADE
    n = normal(a, b)
    ia, ib = Vector(a) - n * (THICK + 0.4), Vector(b) - n * (THICK + 0.4)
    with kit.side(tuple(ib), tuple(ia)) as length:
        kit.openings(kit.Line((1.0, 0.0), (length - 1.0, 0.0)), 5, 0.0, 7.5, 2.0, 1.4, 5.6, WALL, VOID, depth=0.9, back=0.5, arch=True)


def crossings(poly, k, c):
    ts = []
    for a, b in edges(poly):
        if (a[k] - c) * (b[k] - c) < 0:
            ts.append(a[1 - k] + (c - a[k]) / (b[k] - a[k]) * (b[1 - k] - a[1 - k]))
    ts.sort()
    return list(zip(ts[::2], ts[1::2]))


def path_x(y):
    (xa, ya), (xb, yb) = PATH_NEAR, PATH_FAR
    return xa + (y - ya) / (yb - ya) * (xb - xa)


def path_y(x):
    (xa, ya), (xb, yb) = PATH_NEAR, PATH_FAR
    return ya + (x - xa) / (xb - xa) * (yb - ya)


# Knee-high house foundations on a grid over the plaza, a seeded share of cell sides left out.
def houses():
    kit.prism(PLAZA, 0.0, FLOOR, SHADE)
    zone = kit.offset(HOUSES, -3.0)
    pick = random.Random(1238)
    w = STUB_W / 2
    xs = [min(p[0] for p in zone) + 1.5 + PITCH_X * k for k in range(30)]
    ys = [HOUSES_Y[0] + PITCH_Y * k for k in range(round((HOUSES_Y[1] - HOUSES_Y[0]) / PITCH_Y) + 1)]

    def lay(k, c, lo, hi, gaps, cuts):
        for s0, s1 in crossings(zone, k, c):
            for u0, u1 in kit.spans(max(s0, lo), min(s1, hi), gaps):
                inner = [t for t in cuts if u0 < t < u1]
                bounds = [u0] + inner + [u1]
                kept = [pick.random() > 0.3 for _ in bounds[1:]]
                start = None
                for i, keep in enumerate(kept + [False]):
                    if keep and start is None:
                        start = bounds[i]
                    if not keep and start is not None:
                        end = bounds[i]
                        if end - start > 1.0:
                            if k == 0:
                                kit.box(c - w, start - w, 0.0, c + w, end + w, STUB, TOWER)
                            else:
                                kit.box(start - w, c - w, 0.0, end + w, c + w, STUB, TOWER)
                        start = None

    for x in xs:
        lay(0, x, *HOUSES_Y, [tuple(sorted(path_y(x + s) for s in (-PATH_HALF, PATH_HALF)))], ys)
    for y in ys:
        lay(1, y, -1e9, 1e9, [(path_x(y) - PATH_HALF, path_x(y) + PATH_HALF)], xs)


curtain()
outer_wall()
vela()
tower(HOMENAJE, 23.6, windows=((19.5, 1), (14.0, 1)))
tower(QUEBRADA, 20.6, windows=((17.0, 2), (12.5, 1)))
tower(HUECA, 13.0)
tower(HIDALGOS, 13.0)
tower(ARMAS, 13.2, gate=(2, 4.9))
tower(PASSAGE, 6.0, colour=WALL)
tower(POLVORA, 10.4)
tower(SULTANA, 11.0)
tower(ALQUIZA, 11.4)
tower(CRIADO, 11.4)
cubo()
arcade()
houses()

kit.finish("alcazaba_granada")
