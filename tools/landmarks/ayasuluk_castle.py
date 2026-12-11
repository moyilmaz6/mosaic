import math

from mathutils import Vector

import kit

STONE, SHADE, VOID, BRICK, DOME, FLAG = "travertine", "travertine_shade", "void", "brick_ochre", "lead", "brick_vermilion"

OUTER = [
    (-31.2, -83.1), (-3.2, -80.2), (6.9, -77.2), (21.5, -73.5), (30.1, -68.4), (38.8, -61.1), (48.0, -53.8),
    (58.8, -43.7), (55.0, 7.0), (51.4, 12.1), (48.4, 26.9), (46.2, 32.0), (39.9, 39.9), (33.0, 47.2), (31.8, 48.6),
    (30.8, 50.3), (28.3, 54.2), (25.1, 57.9), (9.0, 68.9), (5.2, 70.6), (1.3, 72.0), (-1.7, 73.9), (-10.1, 77.8),
    (-23.7, 83.2), (-29.4, 86.6), (-39.7, 82.5), (-47.2, 80.0), (-51.1, 78.9), (-50.5, 75.2), (-47.9, 74.0),
    (-47.9, 64.7), (-51.7, 56.3), (-54.3, 44.2), (-56.7, 39.6), (-57.1, 30.4), (-55.8, 29.7), (-55.1, 22.2),
    (-50.6, 7.0), (-50.8, -3.6), (-55.9, -15.5), (-54.4, -28.1), (-51.5, -35.0), (-41.4, -50.1), (-39.5, -54.1),
    (-31.2, -75.9), (-34.9, -77.5),
]
INNER = [
    (-37.3, -52.7), (-51.4, -30.8), (-53.2, -16.2), (-48.6, -2.8), (-49.5, 11.1), (-52.2, 24.3), (-53.5, 30.3),
    (-53.7, 38.6), (-52.1, 38.9), (-52.2, 42.6), (-49.1, 55.6), (-44.6, 63.7), (-45.5, 77.5), (-28.2, 83.9),
    (-24.6, 81.5), (8.8, 66.1), (23.3, 55.9), (29.6, 48.5), (44.9, 30.6), (45.7, 26.7), (50.3, 7.7), (51.2, -7.3),
    (52.4, -27.4), (53.2, -41.0), (25.6, -65.7), (18.9, -68.3), (9.0, -72.0), (-16.0, -77.0), (-28.3, -77.5),
    (-28.9, -75.1),
]
WALK, PARAPET, PARAPET_T = 9.0, 1.0, 0.8
MERLON = dict(pitch=2.9, height=1.5, width=1.6, depth=0.8)

# Towers as OpenStreetMap draws their bumps on the outer face, walked from one end on the curtain to the other.
SQUARE = [
    ([(21.5, -73.5), (23.3, -76.9), (31.6, -72.7), (30.1, -68.4)], 12.5),
    ([(38.8, -61.1), (42.4, -63.1), (49.0, -56.7), (48.0, -53.8)], 12.5),
    ([(55.0, 7.0), (56.7, 7.8), (56.0, 12.9), (51.4, 12.1)], 12.0),
    ([(33.0, 47.2), (35.6, 48.6), (34.0, 51.2), (31.8, 48.6)], 12.0),
    ([(1.3, 72.0), (2.4, 75.0), (-1.4, 76.6), (-1.7, 73.9)], 12.0),
    ([(-23.7, 83.2), (-22.8, 86.7), (-28.6, 88.7), (-29.4, 86.6)], 12.5),
    ([(-54.3, 44.2), (-58.6, 43.8), (-59.2, 39.9), (-56.7, 39.6)], 12.5),
    ([(-54.4, -28.1), (-59.2, -29.2), (-58.0, -35.6), (-51.5, -35.0)], 12.5),
    ([(-41.4, -50.1), (-45.4, -52.1), (-43.2, -55.8), (-39.5, -54.1)], 13.0),
    ([(-31.2, -75.9), (-34.9, -77.5), (-31.2, -83.1)], 13.0),
]
ROUND = [((49.8, 30.3), 3.4), ((30.5, 53.0), 2.9), ((7.6, 71.2), 2.8), ((-49.0, 77.3), 3.3)]
ROUND_TOP = 12.5
KEEP = [(-3.2, -80.2), (-2.1, -85.5), (3.7, -88.7), (7.7, -83.7), (6.9, -77.2)]
KEEP_TOP = 16.5
INSET = 4.0

WEST_GATE = ((-31.2, -75.9), (-39.5, -54.1))
EAST_GATE = ((48.4, 26.9), (51.4, 12.1))

MOSQUE = [(-3.4, -10.8), (3.4, -13.1), (0.8, -20.8), (-6.0, -18.5)]
MOSQUE_WALL, MINARET_AT = 6.0, (-4.6, -9.9)
CISTERN_CHURCH = [(-33.4, 18.2), (-25.0, 20.7), (-22.5, 12.4), (-30.9, 9.9)]
KIOSK = (-45.6, -10.1, -35.4, 0.1)
CISTERNS = [(-33.0, -25.0, -59.0, -51.0), (34.0, 45.0, 4.0, 13.0)]
SLAB = 0.2


def edges(points):
    return list(zip(points, points[1:] + points[:1]))


def outward(plan):
    return plan[::-1] if sum(a[0] * b[1] - b[0] * a[1] for a, b in edges(plan)) > 0 else plan


def inside(p, plan):
    hit = False
    for (x0, y0), (x1, y1) in edges(plan):
        if (y0 > p[1]) != (y1 > p[1]) and p[0] < x0 + (p[1] - y0) * (x1 - x0) / (y1 - y0):
            hit = not hit
    return hit


# A bump on the outer face drawn in to INSET behind its chord, so the tower stands through the curtain.
def tower_plan(bump):
    s, e = Vector(bump[0]), Vector(bump[-1])
    d = (e - s).normalized()
    n = Vector((-d.y, d.x))
    if n.dot(-(s + e) / 2) < 0:
        n = -n
    return outward(bump + [tuple(e + n * INSET), tuple(s + n * INSET)])


def plans():
    return [tower_plan(b) for b, _ in SQUARE] + [tower_plan(KEEP)]


def battlement(path, z, pitch=None, width=None):
    m = dict(MERLON)
    m["pitch"] = pitch or m["pitch"]
    m["width"] = width or m["width"]
    if path.length > 1.5:
        kit.merlons(path, m["pitch"], z, m["height"], m["width"], m["depth"], STONE)


def gate(a, b, depth):
    with kit.side(a, b) as length:
        kit.hole(kit.opening(3.4, -0.5, 4.0, 5.7, u=length / 2, steps=6), depth, VOID, VOID)


def curtain():
    ring = outward(OUTER)
    top = WALK + PARAPET

    def body():
        kit.prism(ring, 0.0, top, STONE)

    def cuts():
        kit.prism(INNER, -1.0, top + 1.0, STONE)
        kit.prism(kit.offset(ring, -PARAPET_T), WALK, top + 1.0, STONE, base=SHADE)
        gate(*WEST_GATE, 4.0)
        gate(*EAST_GATE, 4.5)

    kit.carve(body, cuts)
    towers = plans()
    for a, b in edges(ring):
        mid = ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)
        if any(inside(mid, t) for t in towers) or any(math.dist(mid, c) < r for c, r in ROUND):
            continue
        battlement(kit.Line(a, b), top)


# A square-sided tower to `top`: its parapet and merlons, bands (z0, z1) of brick, windows (face, u, z) on its faces.
def tower(plan, top, bands=(), windows=()):
    faces = edges(plan)

    def body():
        cuts = sorted({0.0, top, *[z for band in bands for z in band]})
        rings = [(z, plan, BRICK if any(z == z0 for z0, _ in bands) else STONE) for z in cuts[:-1]] + [(top, plan)]
        kit.loft(rings, STONE, cap=SHADE, smooth=False, base=STONE)

    def holes():
        for k, u, z in windows:
            with kit.side(*faces[k]) as length:
                kit.hole(kit.opening(1.0, z, z + 1.6, z + 2.1, u=u * length), 0.8, SHADE, VOID, proud=0.4)

    if windows:
        kit.carve(body, holes)
    else:
        body()
    ring, inner = kit.offset(plan, 0.0), kit.offset(plan, -0.6)
    kit.loft([(top, ring), (top + 0.9, ring), (top + 0.9, inner), (top, inner)], STONE, smooth=False)
    for a, b in faces:
        battlement(kit.Line(a, b), top + 0.9, pitch=2.2, width=1.2)


def round_tower(centre, r, top):
    x, y = centre
    kit.cylinder(r, 0.0, top, STONE, x, y, segments=20)
    kit.ring(r - 0.6, r, top, top + 0.9, STONE, x, y, segments=20)
    battlement(kit.Arc(r, x=x, y=y), top + 0.9, pitch=2.2, width=1.2)


def keep():
    plan = tower_plan(KEEP)
    outer = [k for k, (a, b) in enumerate(edges(plan)) if a in KEEP and b in KEEP]
    windows = [(k, 0.5, z) for k in outer for z in (7.5, 12.5)]
    bands = [(z, z + 0.6) for z in (3.2, 6.4, 9.6, 12.8, 15.4)]
    tower(plan, KEEP_TOP, bands, windows)


def flag(x, y, z):
    kit.bar((x, y, z), (x, y, z + 6.0), 0.12, STONE, sides=6)
    kit.box(x + 0.1, y - 0.08, z + 3.8, x + 3.2, y + 0.08, z + 5.9, FLAG)


def slab(plan, grow=0.6):
    kit.prism(kit.offset(plan, grow), 0.0, SLAB, SHADE)


def mosque():
    plan = outward(MOSQUE)
    slab(plan)
    faces = edges(plan)
    cx = sum(p[0] for p in MOSQUE) / 4
    cy = sum(p[1] for p in MOSQUE) / 4

    def body():
        kit.prism(plan, SLAB, MOSQUE_WALL, STONE, cap=SHADE)

    def cuts():
        for k, (a, b) in enumerate(faces):
            with kit.side(a, b) as length:
                if {a, b} == {MOSQUE[0], MOSQUE[3]}:
                    kit.hole(kit.opening(1.6, SLAB, 2.6, 3.4, u=length / 2), 0.8, SHADE, VOID)
                else:
                    kit.hole(kit.opening(1.1, 2.0, 3.6, 4.15, u=length / 2), 0.6, SHADE, VOID)

    kit.carve(body, cuts)
    kit.prism(kit.offset(plan, -0.9), MOSQUE_WALL, MOSQUE_WALL + 0.5, BRICK)
    kit.domed(cx, cy, MOSQUE_WALL + 0.5, 2.7, 2.3, 1.0, BRICK, DOME, segments=24)
    x, y = MINARET_AT
    kit.prism(kit.trace(kit.Polygon(1.7, 8, start=22.5, x=x, y=y)), 0.0, MOSQUE_WALL + 0.8, STONE)
    kit.cylinder(1.25, MOSQUE_WALL + 0.8, 14.6, STONE, x, y, segments=16)
    kit.ring(1.25, 1.55, 12.4, 13.0, STONE, x, y, segments=16)


def church_cistern():
    slab(outward(CISTERN_CHURCH), grow=0.3)
    x = sum(p[0] for p in CISTERN_CHURCH) / 4
    y = sum(p[1] for p in CISTERN_CHURCH) / 4

    def body():
        kit.cylinder(4.4, SLAB, 5.6, STONE, x, y, segments=20)

    def cuts():
        with kit.frame(x, y, turn=200.0):
            kit.box(-1.0, 3.0, 0.0, 1.0, 5.0, 3.2, VOID)

    kit.carve(body, cuts)
    kit.cap(4.1, 5.6, 1.4, SHADE, x, y, segments=20, steps=5)


def kiosk():
    x0, y0, x1, y1 = KIOSK
    t, top, door = 1.0, 4.5, 1.8
    kit.box(x0 - 0.4, y0 - 0.4, 0.0, x1 + 0.4, y1 + 0.4, SLAB, SHADE)
    xm, ym = (x0 + x1) / 2, (y0 + y1) / 2
    kit.box(x0, y1 - t, SLAB, x1, y1, top, STONE)
    kit.box(x0, y0 + t, SLAB, x0 + t, y1 - t, top, STONE)
    for u0, u1 in kit.spans(x0, x1, [(xm - door, xm + door)]):
        kit.box(u0, y0, SLAB, u1, y0 + t, top, STONE)
    for u0, u1 in kit.spans(y0 + t, y1 - t, [(ym - door, ym + door)]):
        kit.box(x1 - t, u0, SLAB, x1, u1, top, STONE)
    kit.box(x0 + t, y0 + t, SLAB, x1 - t, y1 - t, SLAB + 0.3, SHADE)


def cisterns():
    for x0, x1, y0, y1 in CISTERNS:
        kit.box(x0 - 0.4, y0 - 0.4, 0.0, x1 + 0.4, y1 + 0.4, SLAB, SHADE)
        kit.box(x0, y0, SLAB, x1, y1, 1.4, STONE)
        kit.vault(x0, x1, y0, y1, 1.4, 1.3, SHADE, along="x", end=STONE)


curtain()
for bump, top in SQUARE:
    tower(tower_plan(bump), top)
for centre, r in ROUND:
    round_tower(centre, r, ROUND_TOP)
keep()
flag(28.3, -72.4, 12.5)
mosque()
church_cistern()
kiosk()
cisterns()

kit.finish("ayasuluk_castle")
