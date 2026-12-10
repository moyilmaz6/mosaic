import math

from mathutils import Vector

import kit

MARBLE, SHADE, GREEN, PINK, TILE, GOLD, VOID = "marble", "marble_shade", "verde_dark", "rose", "tile", "gilt", "void"

AXIS = 1.0
Y0 = -29.8

FRONT, FACADE, FACADE_BACK = 78.1, 77.4, 75.4
HALF, NAVE = 22.1, 11.4
NAVE_START = Y0 + 27.6
NAVE_END = Y0 + 18.3
BAY = (FACADE_BACK - NAVE_START) / 4
AISLE, PARAPET, AISLE_ROOF, CLERESTORY, RIDGE = 24.0, 25.8, 29.0, 39.5, 43.5

SIDE_TOP, UPPER, UPPER_TOP, GABLE, APEX = 34.0, 11.1, 50.8, 7.5, 55.0
BUTTRESSES = [(17.5, 22.1), (5.9, 11.7)]
SIDE_DOOR = 14.6

OCT, DRUM_TOP, BAND, BAND_TOP, SPRING = 26.5, 49.0, 49.8, 54.4, 55.0
OCULUS_Z = 45.0
RHO, R0, TOP = 39.5, 27.6, 89.0

TRIBUNE = [(-18.3, 20.0), (-18.3, 37.4), (-7.6, 48.1), (7.6, 48.1), (18.3, 37.4), (18.3, 20.0)]
TRIBUNE_C, TRIBUNE_IN = 30.0, 10.6
CHAPELS, UPPER_WALL, UPPER_CORNICE, TRIBUNE_DOME = 25.0, 31.0, 31.6, 39.5

EAST_BLOCK = [(18.0, -18.0), (26.5, -18.0), (26.5, -22.5), (22.5, -26.5), (18.0, -26.5)]
WEST_BLOCK = [(18.0, 18.0), (27.5, 18.0), (27.5, 22.7), (23.5, 26.8), (21.5, 27.6), (18.0, 27.6)]
EXEDRA_R, EXEDRA_TOP = 6.6, 31.5


def octagon(apothem, x=0.0, y=0.0):
    r = apothem / math.cos(math.pi / 8)
    return [(x + r * math.sin(math.radians(22.5 + 45 * k)), y + r * math.cos(math.radians(22.5 + 45 * k))) for k in range(8)]


def area(points):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))


def outside(points):
    pts = list(points) if area(points) < 0 else list(points)[::-1]
    return list(zip(pts, pts[1:] + pts[:1]))


def spans(a, b, blocked):
    out, at = [], a
    for lo, hi in sorted(blocked):
        if hi <= at or lo >= b:
            continue
        if lo > at:
            out.append((at, lo))
        at = max(at, hi)
    if at < b:
        out.append((at, b))
    return [(p, q) for p, q in out if q - p > 0.3]


# Inside a side frame: verde strips framing white panels, verticals about `step` apart and horizontals at `levels`, kept out of each (u0, u1, z0, z1).
def panels(length, z0, z1, step, levels, keep=(), width=0.38, proud=0.12, colour=GREEN):
    half = width / 2
    count = max(1, round(length / step))
    for i in range(count + 1):
        u = min(max(length * i / count, half), length - half)
        blocked = [(k[2], k[3]) for k in keep if k[0] - half < u < k[1] + half]
        for a, b in spans(z0, z1, blocked):
            kit.box(u - half, -0.05, a, u + half, proud, b, colour)
    for z in levels:
        blocked = [(k[0], k[1]) for k in keep if k[2] - half < z < k[3] + half]
        for a, b in spans(0.0, length, blocked):
            kit.box(a, -0.05, z - half, b, proud, z + half, colour)


def roundel(u, z, r, steps=20):
    return kit.trace(kit.Polygon(r, steps, x=u, y=z))


def oculus(u, z, r, band, rim=PINK):
    kit.surround(roundel(u, z, r), band, 0.35, MARBLE)
    kit.surround(roundel(u, z, r + band), 0.4, 0.3, rim)


def gabled(u, half, shoulder, apex):
    return [(u - half, 0.0), (u + half, 0.0), (u + half, shoulder), (u, apex), (u - half, shoulder)]


def portal_cut(u, width, door, lunette, depth):
    kit.hole(kit.opening(width, 0.0, door, door, u=u), depth, SHADE, VOID, proud=1.5)
    kit.hole(kit.opening(width, door + 0.3, lunette - width / 2, lunette, u=u), 0.5, SHADE, GOLD, proud=1.5)


def aisle_bays():
    return [(i + 0.5) * BAY for i in range(4)]


def aisle_body():
    kit.box(-HALF, NAVE_END, 0.0, HALF, FACADE_BACK + 0.2, AISLE, MARBLE)
    kit.box(-NAVE, NAVE_END, AISLE, NAVE, FACADE_BACK + 0.2, CLERESTORY, MARBLE)
    for s in (False, True):
        with kit.frame(mirror=s), kit.side((HALF, FACADE_BACK), (HALF, NAVE_START)):
            for i in (0, 3):
                kit.prism(gabled(aisle_bays()[i], 2.8, 10.0, 13.0), -0.2, 0.7, MARBLE, axis="y")


def aisle_cuts():
    for s in (False, True):
        with kit.frame(mirror=s):
            with kit.side((HALF, FACADE_BACK), (HALF, NAVE_START)):
                for i, u in enumerate(aisle_bays()):
                    kit.hole(kit.opening(3.4, 14.0, 19.8, 22.6, u=u), 1.0, SHADE, VOID)
                    if i in (0, 3):
                        portal_cut(u, 2.8, 7.2, 9.8, 1.6)
            with kit.side((NAVE, FACADE_BACK), (NAVE, NAVE_END)):
                for u in aisle_bays():
                    kit.hole(roundel(u, 34.5, 1.7), 0.8, SHADE, VOID)


def aisle_dress():
    for s in (False, True):
        with kit.frame(mirror=s):
            with kit.side((HALF, FACADE_BACK), (HALF, NAVE_START)) as length:
                keep = []
                for i, u in enumerate(aisle_bays()):
                    kit.surround(kit.opening(3.4, 14.0, 19.8, 22.6, u=u), 0.45, 0.25, GREEN)
                    keep.append((u - 2.4, u + 2.4, 13.4, 23.4))
                    if i in (0, 3):
                        keep.append((u - 3.1, u + 3.1, 0.0, 13.6))
                for k in range(5):
                    u = min(max(k * BAY, 1.0), length - 1.0)
                    kit.box(u - 1.0, -0.1, 0.0, u + 1.0, 0.9, AISLE - 0.8, MARBLE)
                    keep.append((u - 1.2, u + 1.2, 0.0, AISLE))
                panels(length, 0.0, AISLE - 0.8, 3.9, [1.2, 6.5, 13.2, 22.8], keep)
                kit.box(0.0, -0.6, AISLE - 0.8, length, 0.5, PARAPET, MARBLE)
                kit.box(0.0, -0.05, PARAPET - 1.2, length, 0.58, PARAPET - 0.8, GREEN)
            with kit.side((NAVE, FACADE_BACK), (NAVE, NAVE_END)) as length:
                keep = []
                for u in aisle_bays():
                    oculus(u, 34.5, 1.7, 0.9, GREEN)
                    keep.append((u - 3.2, u + 3.2, 31.3, 37.7))
                panels(length, AISLE_ROOF - 1.0, CLERESTORY - 0.4, 3.9, [30.0, 39.0], keep)
                kit.box(0.0, -0.3, CLERESTORY - 0.4, length, 0.5, CLERESTORY + 0.4, MARBLE)
            kit.prism([(NAVE - 0.1, AISLE), (HALF - 0.6, AISLE), (NAVE - 0.1, AISLE_ROOF)], NAVE_END, FACADE_BACK + 0.2, MARBLE, axis="y", edges=[MARBLE, TILE, MARBLE])
    kit.gable(-NAVE - 0.6, NAVE + 0.6, NAVE_END, FACADE_BACK + 0.2, CLERESTORY + 0.4, RIDGE - CLERESTORY - 0.4, MARBLE, TILE)


def facade_body():
    outline = [(-HALF, 0.0), (HALF, 0.0), (HALF, SIDE_TOP), (UPPER, SIDE_TOP), (UPPER, UPPER_TOP), (GABLE, UPPER_TOP), (0.0, APEX)]
    outline += [(-x, z) for x, z in reversed(outline[1:-1])]
    kit.prism(outline, FACADE_BACK, FACADE, MARBLE, axis="y")
    for s in (1, -1):
        for x0, x1 in BUTTRESSES:
            kit.box(min(s * x0, s * x1), FACADE - 0.2, 0.0, max(s * x0, s * x1), FRONT, 35.6, MARBLE)
    with kit.side((-HALF, FACADE), (HALF, FACADE)):
        kit.prism(gabled(HALF, 4.6, 17.5, 25.0), -0.2, FRONT - FACADE, MARBLE, axis="y")
        for s in (1, -1):
            kit.prism(gabled(HALF + s * SIDE_DOOR, 2.9, 12.5, 18.0), -0.2, FRONT - FACADE, MARBLE, axis="y")


def niches():
    return [x for x in (-4.4, -2.2, 0.0, 2.2, 4.4)] + [s * x for s in (1, -1) for x in (12.9, 14.6, 16.3)]


def tabernacles():
    return [(s * (x0 + x1) / 2, z) for s in (1, -1) for x0, x1 in BUTTRESSES for z in (13.5, 20.6)]


def facade_cuts():
    with kit.side((-HALF, FACADE), (HALF, FACADE)):
        portal_cut(HALF, 5.0, 11.5, 16.4, 1.6)
        for s in (1, -1):
            portal_cut(HALF + s * SIDE_DOOR, 3.2, 8.6, 11.8, 1.4)
            kit.hole(roundel(HALF + s * SIDE_DOOR, 22.2, 1.7), 0.9, SHADE, VOID)
        kit.hole(roundel(HALF, 40.5, 3.0, 28), 1.0, SHADE, VOID)
        for x in niches():
            kit.hole(kit.opening(1.3, 27.2, 30.75, 31.4, u=HALF + x), 0.7, SHADE, SHADE)
        for x, z in tabernacles():
            kit.hole(kit.opening(1.5, z, z + 4.05, z + 4.8, u=HALF + x), FACADE - FRONT + 0.65, SHADE, SHADE, proud=1.5)


def facade_dress():
    for s in (1, -1):
        for x0, x1 in BUTTRESSES:
            a, b = sorted((s * x0, s * x1))
            kit.box(a - 0.2, FACADE - 0.4, 35.6, b + (0.2 if b < HALF else 0.0), FRONT + 0.3, 36.6, MARBLE)
            for x in (a + 0.55, b - 0.55):
                kit.box(x - 0.22, FRONT - 0.05, 0.6, x + 0.22, FRONT + 0.1, 35.0, GREEN)
            kit.box(a + 1.0, FRONT - 0.05, 2.0, b - 1.0, FRONT + 0.08, 11.0, PINK)
            kit.box(a + 1.0, FRONT - 0.05, 27.0, b - 1.0, FRONT + 0.08, 33.5, PINK)
        kit.box(min(s * 7.5, s * UPPER), FACADE - 0.2, SIDE_TOP, max(s * 7.5, s * UPPER), FACADE + 0.5, 52.0, MARBLE)
        kit.box(min(s * 7.2, s * 11.4), FACADE - 0.5, 52.0, max(s * 7.2, s * 11.4), FACADE + 0.8, 53.4, MARBLE)
        for x in (7.9, 10.7):
            kit.box(s * x - 0.2, FACADE + 0.45, 35.0, s * x + 0.2, FACADE + 0.58, 51.4, GREEN)
        kit.box(min(s * 11.7, s * 17.5), FACADE - 0.2, 32.6, max(s * 11.7, s * 17.5), FACADE + 0.6, SIDE_TOP, MARBLE)
    kit.box(-UPPER - 0.3, FACADE - 0.2, UPPER_TOP - 1.0, UPPER + 0.3, FACADE + 0.6, UPPER_TOP, MARBLE)
    kit.prism([(-GABLE - 0.4, UPPER_TOP), (GABLE + 0.4, UPPER_TOP), (0.0, APEX + 0.3)], FACADE, FACADE + 0.4, MARBLE, axis="y")
    with kit.side((-HALF, FACADE), (HALF, FACADE)) as length:
        oculus(HALF, 40.5, 3.0, 1.3)
        for s in (1, -1):
            oculus(HALF + s * SIDE_DOOR, 22.2, 1.7, 0.8)
        panels(length, 0.0, 0.0, 99.0, [26.4], [], width=0.6, colour=PINK)
        panels(length, 0.0, 0.0, 99.0, [32.0], [], width=0.5)
        for z in (46.4, 47.6):
            kit.box(HALF - UPPER, -0.05, z - 0.25, HALF + UPPER, 0.12, z + 0.25, GREEN)
        for x in (-5.4, 5.4):
            kit.box(HALF + x - 0.25, -0.05, 34.4, HALF + x + 0.25, 0.12, 49.8, GREEN)
    for x in niches():
        kit.statue(x, FACADE - 0.45, 27.25, 2.9, MARBLE, squash=0.7)
    for x, z in tabernacles():
        kit.statue(x, FRONT - 0.35, z + 0.05, 3.1, MARBLE, squash=0.7)


def drum_faces(apothem):
    corners = octagon(apothem)
    return list(zip(corners, corners[1:] + corners[:1]))


def drum_body():
    kit.prism(octagon(OCT), 0.0, DRUM_TOP, MARBLE)
    kit.prism(octagon(OCT - 0.2), BAND, BAND_TOP, SHADE)


def drum_cuts():
    for a, b in drum_faces(OCT):
        with kit.side(a, b) as length:
            kit.hole(roundel(length / 2, OCULUS_Z, 2.1), 1.2, SHADE, VOID)
    for a, b in drum_faces(OCT - 0.2):
        with kit.side(a, b) as length:
            for u in (length * 0.3, length * 0.7):
                kit.hole(kit.opening(1.1, 51.4, 53.0, 53.0, u=u), 0.6, SHADE, VOID)


def drum_dress():
    for a, b in drum_faces(OCT):
        with kit.side(a, b) as length:
            oculus(length / 2, OCULUS_Z, 2.1, 1.0, GREEN)
            keep = [(length / 2 - 3.9, length / 2 + 3.9, OCULUS_Z - 3.9, OCULUS_Z + 3.9)]
            panels(length, 24.0, DRUM_TOP, 2.75, [25.0, 32.5, 40.6, 48.6], keep)
    kit.prism(octagon(OCT + 0.5), DRUM_TOP, BAND, MARBLE)
    kit.prism(octagon(OCT + 0.1), BAND_TOP, SPRING, SHADE)


def dome_ring(r, w=1.3, h=0.8):
    corners = [Vector((r * math.sin(math.radians(22.5 + 45 * k)), r * math.cos(math.radians(22.5 + 45 * k)))) for k in range(8)]
    ring = []
    for k in range(8):
        p, prev, nxt = corners[k], corners[k - 1], corners[(k + 1) % 8]
        n_prev = Vector((math.sin(math.radians(45 * k)), math.cos(math.radians(45 * k))))
        n_next = Vector((math.sin(math.radians(45 * k + 45)), math.cos(math.radians(45 * k + 45))))
        out = p.normalized() * (h / math.cos(math.pi / 8))
        a = p + (prev - p).normalized() * w
        b = p + (nxt - p).normalized() * w
        ring += [a, a + n_prev * h, p + out, b + n_next * h, b]
    return [tuple(v) for v in ring]


def dome():
    c = RHO - R0
    top = math.asin((TOP - SPRING) / RHO)
    rows = []
    for i in range(19):
        t = top * i / 18
        rows.append((SPRING + RHO * math.sin(t), dome_ring(RHO * math.cos(t) - c)))
    kit.loft(rows, TILE, edges=[MARBLE, MARBLE, MARBLE, MARBLE, None] * 8, cap=MARBLE)
    kit.wall(kit.Loop(octagon(7.4)), TOP - 0.2, TOP + 1.0, 0.5, MARBLE)


def lantern_body():
    kit.prism(octagon(4.0), TOP - 0.5, 98.6, MARBLE)


def lantern_cuts():
    for a, b in drum_faces(4.0):
        with kit.side(a, b) as length:
            kit.hole(kit.opening(1.3, 90.6, 95.9, 96.55, u=length / 2), 0.6, SHADE, VOID)


def lantern():
    for k in range(8):
        with kit.frame(turn=22.5 + 45 * k):
            kit.prism([(3.6, TOP), (7.2, TOP), (7.2, 90.6), (5.4, 95.6), (4.6, 98.0), (3.6, 98.6)], -0.5, 0.5, MARBLE, axis="x")
    kit.prism(octagon(4.6), 98.6, 99.6, MARBLE)
    kit.prism(octagon(3.6), 99.6, 100.6, MARBLE)
    kit.lathe([(3.4, 100.6), (2.2, 103.0), (1.0, 105.6), (0.35, 106.9)], MARBLE, segments=16)
    kit.lathe([(0.0, 106.6)] + [(1.25 * math.sin(math.pi * i / 8), 108.0 - 1.25 * math.cos(math.pi * i / 8)) for i in range(1, 8)] + [(0.0, 109.25)], GOLD, segments=16)
    kit.box(-0.28, -0.28, 109.1, 0.28, 0.28, 114.5, GOLD)
    kit.box(-1.3, -0.28, 112.3, 1.3, 0.28, 112.9, GOLD)


TRIBUNES = [90.0, 270.0, 180.0]


def tribune_body():
    kit.prism(TRIBUNE, 0.0, CHAPELS, MARBLE)
    kit.prism(octagon(TRIBUNE_IN, 0.0, TRIBUNE_C), 22.0, UPPER_WALL, MARBLE)


def tribune_windows():
    faces = list(zip(TRIBUNE, TRIBUNE[1:]))
    for i, (a, b) in enumerate(faces):
        length = math.dist(a, b)
        u = {0: 12.45, 4: 4.95}.get(i, length / 2)
        yield a, b, u


def upper_faces():
    corners = octagon(TRIBUNE_IN, 0.0, TRIBUNE_C)
    return [(corners[k], corners[(k + 1) % 8]) for k in (5, 6, 7, 0, 1)]


def tribune_cuts():
    for a, b, u in tribune_windows():
        with kit.side(a, b):
            kit.hole(kit.opening(2.8, 10.0, 18.5, 21.0, u=u), 1.0, SHADE, VOID)
    for a, b in upper_faces():
        with kit.side(a, b) as length:
            kit.hole(kit.opening(1.8, 27.6, 29.4, 30.4, u=length / 2), 0.7, SHADE, VOID)


def tribune_dress():
    for a, b, u in tribune_windows():
        with kit.side(a, b) as length:
            kit.surround(kit.opening(2.8, 10.0, 18.5, 21.0, u=u), 0.45, 0.25, GREEN)
            kit.prism([(u - 2.1, 21.4), (u + 2.1, 21.4), (u, 24.0)], -0.1, 0.35, MARBLE, axis="y")
            keep = [(u - 2.6, u + 2.6, 9.4, 24.2)]
            panels(length, 0.0, CHAPELS - 1.4, 3.6, [1.2, 6.0, 9.2], keep)
    kit.wall(kit.Loop(TRIBUNE), CHAPELS - 1.4, CHAPELS + 0.4, 1.2, MARBLE, offset=0.45)
    upper = octagon(TRIBUNE_IN, 0.0, TRIBUNE_C)
    low = kit.offset(TRIBUNE, -0.6)[::-1]
    high = [(-TRIBUNE_IN, 20.0), upper[6], upper[7], upper[0], upper[1], (TRIBUNE_IN, 20.0)]
    kit.loft([(CHAPELS, low), (27.4, high)], TILE)
    for a, b in upper_faces():
        with kit.side(a, b) as length:
            kit.surround(kit.opening(1.8, 27.6, 29.4, 30.4, u=length / 2), 0.4, 0.2, GREEN)
            panels(length, 27.0, UPPER_WALL, 99.0, [27.6], [(length / 2 - 1.5, length / 2 + 1.5, 0.0, 40.0)])
    kit.prism(octagon(TRIBUNE_IN + 0.5, 0.0, TRIBUNE_C), UPPER_WALL, UPPER_CORNICE, MARBLE)
    r = TRIBUNE_IN / math.cos(math.pi / 8)
    rows = [(UPPER_CORNICE + (TRIBUNE_DOME - UPPER_CORNICE) * math.sin(t), octagon(r * math.cos(t) * math.cos(math.pi / 8), 0.0, TRIBUNE_C)) for t in (math.radians(a) for a in range(0, 90, 10))]
    kit.loft(rows, TILE, cap=TILE)
    kit.lathe([(0.0, TRIBUNE_DOME - 0.3), (0.8, TRIBUNE_DOME - 0.1), (0.5, TRIBUNE_DOME + 0.6), (0.0, TRIBUNE_DOME + 1.4)], MARBLE, 0.0, TRIBUNE_C, segments=8)


def blocks():
    for points in (EAST_BLOCK, WEST_BLOCK):
        for s in (False, True):
            with kit.frame(mirror=s):
                kit.prism(points, 0.0, AISLE - 0.8, MARBLE, cap=TILE)
                kit.wall(kit.Loop(points), AISLE - 0.8, AISLE + 0.6, 1.0, MARBLE, offset=0.45)
                for a, b in outside(points):
                    mx, my = (a[0] + b[0]) / 2, (a[1] + b[1]) / 2
                    if math.hypot(mx, my) > 32.0 and not (mx < HALF and my > 27.0):
                        with kit.side(a, b) as length:
                            panels(length, 0.0, AISLE - 0.8, 3.6, [1.2, 6.5, 13.2, 21.0])


EXEDRAE = [45.0, 135.0, 225.0, 315.0]


def exedra_centre(bearing):
    b = math.radians(bearing)
    return OCT * math.sin(b), OCT * math.cos(b)


def exedra_body():
    for bearing in EXEDRAE:
        x, y = exedra_centre(bearing)
        kit.cylinder(EXEDRA_R, AISLE - 1.0, EXEDRA_TOP, MARBLE, x, y, segments=32)


def exedra_cuts():
    for bearing in EXEDRAE:
        x, y = exedra_centre(bearing)
        for d in (-64.0, -32.0, 0.0, 32.0, 64.0):
            t = math.radians(bearing + d)
            with kit.frame(x + EXEDRA_R * math.sin(t), y + EXEDRA_R * math.cos(t), turn=bearing + d):
                kit.hole(kit.opening(1.8, 25.4, 29.4, 30.3), 1.0, SHADE, SHADE)


def exedrae():
    for bearing in EXEDRAE:
        x, y = exedra_centre(bearing)
        kit.cylinder(EXEDRA_R + 0.45, EXEDRA_TOP, EXEDRA_TOP + 0.8, MARBLE, x, y, segments=32)
        kit.lathe([(EXEDRA_R + 0.1, EXEDRA_TOP + 0.8), (6.2, 33.9), (5.0, 35.6), (3.2, 36.9), (1.0, 37.6), (0.0, 37.7)], TILE, x, y, segments=32)
        kit.cylinder(0.7, 37.5, 38.6, MARBLE, x, y, segments=8)
        kit.lathe([(0.9, 38.6), (0.0, 39.4)], MARBLE, x, y, segments=8)


def body():
    aisle_body()
    facade_body()
    with kit.frame(y=Y0):
        drum_body()
        exedra_body()
        lantern_body()
        for turn in TRIBUNES:
            with kit.frame(turn=turn):
                tribune_body()


def cuts():
    aisle_cuts()
    facade_cuts()
    with kit.frame(y=Y0):
        drum_cuts()
        exedra_cuts()
        lantern_cuts()
        for turn in TRIBUNES:
            with kit.frame(turn=turn):
                tribune_cuts()


with kit.frame(x=AXIS):
    kit.carve(body, cuts)
    aisle_dress()
    facade_dress()
    with kit.frame(y=Y0):
        drum_dress()
        dome()
        lantern()
        exedrae()
        blocks()
        for turn in TRIBUNES:
            with kit.frame(turn=turn):
                tribune_dress()

kit.finish("duomo_florence")
