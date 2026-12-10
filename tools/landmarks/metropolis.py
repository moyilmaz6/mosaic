import math
from contextlib import contextmanager

from mathutils import Vector

import kit

# The look turns the model 247 degrees; the rotunda truly points along 80, at the junction with Gran Vía.
TURN = 80.0

STONE, SHADE, VOID = "marble", "marble_shade", "void"
SLATE, GILT, BRONZE = "anthracite", "gilt", "bronze"

# The plan in the rotunda's frame (+y along TURN, x to its right), metres from `at`: the left front (on the
# Caballero de Gracia side) from the party wall to the rotunda, the chord behind the rotunda, the Alcalá front
# back to the party wall, then the party walls shared with the ministry.
PLAN = [
    (-10.67, -15.6), (-3.4, 13.69), (12.04, 13.78), (19.42, -17.45),
    (14.87, -18.44), (0.65, -21.53), (-0.7, -13.91), (-6.84, -14.95),
]
COURT = [
    (0.29, -3.27), (1.63, -3.34), (2.48, -3.11), (3.45, -3.44), (4.56, -3.48), (5.86, -3.04), (7.09, -3.45),
    (7.93, -3.38), (8.85, -7.24), (8.93, -8.87), (8.49, -10.46), (7.41, -11.84), (6.32, -12.74), (7.22, -16.31),
    (3.46, -17.23), (2.4, -12.63), (1.49, -12.28), (0.19, -11.09), (-0.5, -9.73), (-0.73, -8.06), (-0.32, -5.7),
]
# Each front: its end at the rotunda, its end at the party wall, the party wall's next corner, and whether
# the street lies to the right of rotunda-to-back.
FRONTS = [
    (PLAN[1], PLAN[0], PLAN[7], True),
    (PLAN[2], PLAN[3], PLAN[4], False),
]
FRONT_EDGES = {0, 2}

CX, CY = 4.0, 16.1

FLOORS = [6.0, 9.4, 12.8, 16.2]
EAVES, RIDGE = 20.2, 25.6
NEAR, FAR = 4.4, 6.0
DEEP = 3.2

R_BASE, R_WALL, R_COL, R_UP, R_DRUM = 6.9, 6.8, 7.55, 6.5, 6.0
PAIRS = [-82.5, -27.5, 27.5, 82.5]
BAYS = [0.0, -55.0, 55.0]
SIDE_BAYS = [-105.0, 105.0]

DOME = [
    (5.9, 30.35), (5.88, 31.3), (5.75, 32.3), (5.45, 33.3), (5.0, 34.3), (4.4, 35.3),
    (3.7, 36.2), (2.95, 37.0), (2.35, 37.7), (2.0, 38.3), (1.85, 38.8),
]
CROWN = [(2.1, 38.6), (2.2, 39.0), (1.6, 39.45), (1.05, 39.65), (0.9, 40.0), (0.0, 40.05)]
WING = [(0.2, 42.4), (0.9, 42.95), (1.6, 43.55), (2.2, 44.3), (2.55, 45.2), (2.05, 45.0), (1.4, 44.6), (0.75, 44.15), (0.2, 43.8)]


def inside(points):
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))
    return 1.0 if area > 0 else -1.0


# The polygon with edge i (point i to i + 1) moved inward by ds[i]; corners where the moved edges meet.
def inset(points, ds):
    sign, n = inside(points), len(points)
    lines = []
    for i in range(n):
        a, b = Vector(points[i]), Vector(points[(i + 1) % n])
        d = (b - a).normalized()
        normal = Vector((-d.y, d.x)) * sign
        lines.append((a + normal * ds[i], d))
    out = []
    for i in range(n):
        (p, d), (q, e) = lines[i - 1], lines[i]
        t = ((q - p).x * e.y - (q - p).y * e.x) / (d.x * e.y - d.y * e.x)
        out.append(tuple(p + d * t))
    return out


def unit(a, b):
    return (Vector(b) - Vector(a)).normalized()


# How far the party wall runs back toward the rotunda per metre inward, at the front's far end.
def slant(rot, back, nxt, flip):
    t = unit(rot, back)
    outward = Vector((t.y, -t.x)) if flip else Vector((-t.y, t.x))
    d = unit(back, nxt)
    return max(0.0, -d.dot(t) / d.dot(-outward))


# Inside, x runs along a street front from its rotunda end, y out into the street, z up; yields its length.
@contextmanager
def street(rot, back, flip):
    with kit.side(rot, back) as length, kit.frame(turn=180.0 if flip else 0.0, mirror=flip):
        yield length


# Inside, the rotunda's wall at bearing `bearing` (clockwise from its axis): x along it, y out, z up.
@contextmanager
def round_at(bearing, r=0.0):
    with kit.frame(CX, CY, turn=bearing), kit.frame(0.0, r):
        yield


def layout(length, e):
    far = length - FAR
    count = round((far - NEAR) / 3.1)
    bay = (far - NEAR) / count
    centres = [NEAR + bay * (k + 0.5) for k in range(count)]
    return far, bay, centres, (far + length - e) / 2


def sector(r0, r1, a0, a1, steps=8):
    outer = [(CX + r1 * math.sin(math.radians(a0 + (a1 - a0) * i / steps)), CY + r1 * math.cos(math.radians(a0 + (a1 - a0) * i / steps))) for i in range(steps + 1)]
    inner = [(CX + r0 * math.sin(math.radians(a1 + (a0 - a1) * i / steps)), CY + r0 * math.cos(math.radians(a1 + (a0 - a1) * i / steps))) for i in range(steps + 1)]
    return outer + inner


def roof():
    rings = []
    for z, d in ((EAVES, 0.15), (RIDGE - 0.7, 1.7), (RIDGE, 2.7)):
        ds = [d if i in FRONT_EDGES else 0.0 for i in range(len(PLAN))]
        rings.append((z, inset(PLAN, ds), SLATE))
    edges = [None if i in FRONT_EDGES else STONE for i in range(len(PLAN))]
    kit.loft(rings, SLATE, edges=edges, cap=STONE, smooth=False)


def pavilions(rot, back, nxt, flip):
    e = slant(rot, back, nxt, flip)
    with street(rot, back, flip) as length:
        far, _, centres, _ = layout(length, e)
        kit.box(0.0, -DEEP, 0.0, NEAR, 0.3, RIDGE + 0.05, STONE)
        kit.prism([(0.0, 0.3), (NEAR, 0.3), (NEAR, -DEEP), (0.0, -DEEP)], RIDGE + 0.05, RIDGE + 0.4, STONE)
        kit.prism(kit.segmental(0.1, NEAR - 0.1, RIDGE + 0.4, 0.8), -1.2, 0.45, STONE, axis="y")
        kit.prism([(far, 0.3), (length + 0.3 * e, 0.3), (length - DEEP * e, -DEEP), (far, -DEEP)], 0.0, RIDGE + 0.4, STONE)
        kit.prism(kit.segmental(far + 0.1, length - 1.2 * e - 0.1, RIDGE + 0.4, 1.5), -1.2, 0.45, STONE, axis="y")
        for c in centres:
            kit.prism(kit.opening(1.7, EAVES + 0.1, 23.6, 24.45, u=c), -2.6, -0.35, STONE, axis="y")


def body():
    kit.prism(PLAN, 0.0, EAVES, STONE)
    roof()
    for front in FRONTS:
        pavilions(*front)
    profile = []
    for k in range(7):
        z = 0.75 * k
        profile += [(R_BASE, z), (R_BASE, z + 0.65), (R_BASE - 0.12, z + 0.65), (R_BASE - 0.12, z + 0.75)]
    profile += [(R_BASE, 5.25), (R_BASE, 5.4)]
    kit.lathe(profile, STONE, CX, CY, segments=64, smooth=False)
    kit.cylinder(R_WALL, 5.4, 17.8, STONE, CX, CY, segments=64)
    kit.cylinder(R_UP, 19.0, 25.5, STONE, CX, CY, segments=64)
    kit.cylinder(R_DRUM, 26.1, 29.9, STONE, CX, CY, segments=64)


def front_cuts(rot, back, nxt, flip):
    e = slant(rot, back, nxt, flip)
    with street(rot, back, flip) as length:
        _, _, centres, mid = layout(length, e)
        columns = [(NEAR / 2, 1.4), (mid, 1.8)] + [(c, 1.3) for c in centres]
        for c, w in columns:
            arch = w + 1.0
            kit.hole(kit.opening(arch, -0.5, 4.95 - arch / 2, 4.95, u=c), 0.7, SHADE, VOID)
            for k, f in enumerate(FLOORS):
                sill = f + (0.08 if k < 3 else 0.5)
                head = f + (2.6 if k < 3 else 2.3)
                kit.hole(kit.opening(w, sill, head, head, u=c), 0.55, SHADE, VOID)
        kit.hole(kit.opening(1.4, EAVES + 0.8, 23.4, 24.1, u=NEAR / 2), 0.5, SHADE, VOID)
        kit.hole(kit.opening(1.8, EAVES + 0.8, 23.4, 24.3, u=mid), 0.5, SHADE, VOID)
        kit.hole(kit.trace(kit.Polygon(0.55, 16, x=mid, y=RIDGE + 0.95)), 0.4, SHADE, VOID)
        for c in centres:
            with kit.frame(0.0, -0.35):
                kit.hole(kit.opening(0.95, EAVES + 0.7, 23.1, 23.58, u=c), 0.45, SHADE, VOID)


def round_cuts():
    for b in BAYS:
        with round_at(b, R_BASE):
            kit.hole(kit.opening(2.4, -0.5, 3.6, 4.8), 0.9, SHADE, VOID)
    for b in SIDE_BAYS:
        with round_at(b, R_BASE):
            kit.hole(kit.opening(1.5, -0.5, 3.4, 4.15), 0.9, SHADE, VOID)
    for b in BAYS + SIDE_BAYS:
        with round_at(b, R_WALL):
            kit.hole(kit.opening(1.3, 7.5, 10.2, 10.2), 0.6, SHADE, VOID)
            kit.hole(kit.opening(1.3, 11.9, 15.0, 15.0), 0.6, SHADE, VOID)
    for b in BAYS + [-100.0, 100.0]:
        with round_at(b, R_UP):
            kit.hole(kit.opening(1.3, 20.9, 23.5, 24.15), 0.6, SHADE, VOID)
    for b in (-50.0, 50.0, -130.0, 130.0):
        with round_at(b, R_DRUM):
            kit.hole(kit.trace(kit.Polygon(0.6, 16, y=28.0)), 0.4, SHADE, VOID)


def cuts():
    kit.prism(COURT, -1.0, 40.0, SHADE)
    for front in FRONTS:
        front_cuts(*front)
    round_cuts()


def front_dress(rot, back, nxt, flip):
    e = slant(rot, back, nxt, flip)
    with street(rot, back, flip) as length:
        far, bay, centres, mid = layout(length, e)
        end = length - 0.6 * e
        kit.prism([(-0.6, 18.8), (0.25, 18.8), (0.25, 19.2), (0.55, 19.45), (0.9, 19.8), (0.9, EAVES + 0.05), (-0.6, EAVES + 0.05)], 0.0, end, STONE, axis="x")
        kit.prism([(-0.3, 5.55), (0.35, 5.55), (0.5, 5.8), (0.5, 6.0), (-0.3, 6.0)], 0.0, end, STONE, axis="x")
        kit.prism([(-0.3, RIDGE - 0.25), (0.65, RIDGE - 0.25), (0.65, RIDGE + 0.05), (-0.3, RIDGE + 0.05)], 0.0, NEAR, STONE, axis="x")
        kit.prism([(-0.3, RIDGE - 0.25), (0.65, RIDGE - 0.25), (0.65, RIDGE + 0.05), (-0.3, RIDGE + 0.05)], far, length - 0.3 * e, STONE, axis="x")
        kit.box(NEAR, -0.1, 5.8, far, 0.95, 6.08, STONE)
        kit.box(NEAR, 0.83, 6.08, far, 0.95, 7.05, SLATE)
        for k in range(1, len(centres)):
            u = NEAR + bay * k
            kit.box(u - 0.28, -0.1, 6.08, u + 0.28, 0.2, 18.8, STONE)
        for c in centres + [NEAR / 2, mid]:
            for f in FLOORS[1:3]:
                kit.box(c - 0.95, -0.1, f - 0.2, c + 0.95, 0.65, f + 0.05, STONE)
                kit.box(c - 0.95, 0.55, f + 0.05, c + 0.95, 0.65, f + 1.0, SLATE)
            kit.box(c - 0.8, -0.1, FLOORS[3] + 0.3, c + 0.8, 0.35, FLOORS[3] + 0.5, STONE)
        for c in (NEAR / 2, mid):
            kit.box(c - 1.2, 0.3, FLOORS[0] - 0.2, c + 1.2, 1.1, FLOORS[0] + 0.08, STONE)
            kit.box(c - 1.2, 0.95, FLOORS[0] + 0.08, c + 1.2, 1.1, FLOORS[0] + 1.0, STONE)
        kit.box(NEAR / 2 - 0.7, -0.9, RIDGE + 0.9, NEAR / 2 + 0.7, -0.1, RIDGE + 1.4, STONE)
        kit.statue(NEAR / 2 + 0.3, -0.5, RIDGE + 1.4, 2.6, STONE, width=1.15)
        kit.statue(NEAR / 2 - 0.45, -0.4, RIDGE + 1.4, 1.8, STONE, width=1.3, squash=1.2)


def rotunda():
    kit.lathe([(R_BASE + 0.35, 5.4), (R_BASE + 0.35, 5.85), (R_WALL + 0.05, 6.0), (R_WALL - 0.3, 6.0), (R_WALL - 0.3, 5.4)], STONE, CX, CY, segments=64, closed=True, smooth=False)
    kit.lathe([(R_WALL - 0.4, 17.6), (8.15, 17.6), (8.15, 19.2), (8.6, 19.55), (8.6, EAVES), (R_UP - 0.4, EAVES), (R_UP - 0.4, 17.6)], STONE, CX, CY, segments=64, closed=True, smooth=False)
    kit.lathe([(R_UP - 0.4, 25.4), (R_UP + 0.1, 25.4), (7.0, 25.75), (7.0, 26.2), (R_DRUM - 0.4, 26.2), (R_DRUM - 0.4, 25.4)], STONE, CX, CY, segments=64, closed=True, smooth=False)
    kit.lathe([(R_DRUM - 0.4, 29.8), (R_DRUM + 0.05, 29.8), (6.35, 30.0), (6.35, 30.4), (5.5, 30.4), (5.5, 29.8)], STONE, CX, CY, segments=64, closed=True, smooth=False)
    for a in PAIRS:
        with round_at(a):
            kit.box(-1.3, R_WALL - 0.2, 6.0, 1.3, R_COL + 0.65, 7.4, STONE)
            for s in (-0.62, 0.62):
                kit.column(s, R_COL, 7.4, 10.2, 0.42, STONE, segments=12)
            kit.box(-1.15, 7.0, EAVES, 1.15, 8.2, EAVES + 0.8, STONE)
            kit.statue(0.4, 7.6, EAVES + 0.8, 3.1, STONE, width=1.15)
            kit.statue(-0.5, 7.7, EAVES + 0.8, 2.2, STONE, width=1.35, squash=1.2)
    for b in BAYS + SIDE_BAYS:
        for z in (7.3, 11.7):
            with round_at(b, R_WALL):
                kit.box(-0.95, -0.1, z, 0.95, 0.65, z + 0.2, STONE)
                kit.box(-0.95, 0.55, z + 0.2, 0.95, 0.65, z + 1.15, SLATE)
    kit.prism(sector(R_DRUM - 0.2, R_DRUM + 0.18, -21.0, 21.0), 27.4, 28.85, SLATE, smooth=True)


def group():
    with round_at(0.0, 5.95):
        kit.box(-1.3, -0.9, 30.4, 1.3, 0.45, 31.7, STONE)
        kit.statue(0.0, 0.0, 31.7, 3.0, STONE, width=1.25)
        for s in (-1.0, 1.0):
            with kit.frame(s * 2.2, -0.45, turn=s * 14.0):
                kit.blob(1.4, 0.75, STONE, z=31.0, segments=10, steps=4)
                kit.statue(s * 0.45, 0.05, 30.9, 2.3, STONE, width=1.3)


def dome_r(z):
    for (r0, z0), (r1, z1) in zip(DOME, DOME[1:]):
        if z0 <= z <= z1:
            return r0 + (r1 - r0) * (z - z0) / (z1 - z0)
    return DOME[-1][0]


def garland(z, dip, swags, r, phase=22.5):
    points = []
    for i in range(181):
        phi = 2.0 * i
        h = z - dip * math.sin(math.pi * (phi - phase) * swags / 360.0) ** 2
        d = dome_r(h) + 0.1
        points.append((CX + d * math.sin(math.radians(phi)), CY + d * math.cos(math.radians(phi)), h))
    kit.tube(points, [r] * len(points), GILT, segments=6)


def cartouche(bearing, z, a, b):
    d = dome_r(z)
    slope = math.atan2(dome_r(z - 0.5) - dome_r(z + 0.5), 1.0)
    points = []
    for i in range(25):
        t = 2.0 * math.pi * i / 24
        u, h = a * math.cos(t), b * math.sin(t)
        r = dome_r(z + h * math.cos(slope)) + 0.12
        phi = math.radians(bearing) + u / r
        points.append((CX + r * math.sin(phi), CY + r * math.cos(phi), z + h * math.cos(slope)))
    kit.tube(points, [0.17] * len(points), GILT, segments=6)
    with round_at(bearing, d - 0.2):
        kit.blob(0.35, 0.3, GILT, y=0.25, z=z, segments=8, steps=3)


def dome():
    kit.lathe(DOME, SLATE, CX, CY, segments=64)
    kit.ribs([p for p in DOME if p[1] <= 38.6], 8, 0.38, 0.16, GILT, x=CX, y=CY, start=67.5)
    garland(33.3, 0.75, 8, 0.24)
    garland(37.35, 0.35, 16, 0.18)
    for b in (45.0, 135.0, 225.0, 315.0):
        cartouche(b, 35.2, 0.75, 0.55)
    kit.lathe(CROWN, GILT, CX, CY, segments=32)


def victory():
    kit.lathe([(0.85, 39.95), (0.9, 40.25), (0.6, 40.45), (0.0, 40.5)], BRONZE, CX, CY, segments=16)
    kit.statue(CX, CY, 40.35, 4.2, BRONZE, width=1.0, squash=0.8)
    kit.bar((CX + 0.45, CY + 0.05, 43.15), (CX + 0.65, CY + 1.1, 42.4), 0.18, BRONZE, sides=6)
    kit.bar((CX - 0.45, CY - 0.05, 43.15), (CX - 0.8, CY + 0.2, 41.8), 0.17, BRONZE, sides=6)
    for s in (-1.0, 1.0):
        with kit.frame(CX + 0.1 * s, CY - 0.25, turn=20.0 * s, mirror=s < 0):
            kit.prism(WING, -0.18, 0.18, BRONZE, axis="y")


with kit.frame(turn=TURN - kit.placement("metropolis")["turn"]):
    kit.carve(body, cuts)
    for front in FRONTS:
        front_dress(*front)
    rotunda()
    group()
    dome()
    victory()

kit.finish("metropolis")
