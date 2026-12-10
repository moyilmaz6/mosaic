import itertools
import math

from mathutils import Vector

import kit

CONCRETE, CREAM, SEATS, UNDER, ROOF, DARK = "concrete", "travertine", "seat_violet", "ochre", "concrete", "anthracite"
AISLE = UNDER

NORTH, EAST, WEST = 135.5, 72.5, -70.0
R_EAST, R_WEST = 65.0, 25.5

DEPTH, WALK = 23.0, 2.5
RIM, PARAPET, FRONT_Z = 12.0, 12.6, 1.6
SOFFIT_V, SOFFIT_Z = -16.0, 10.8
INNER_V = -9.0
FRONT_V = -DEPTH + 1.2
BREAK = -15.5
BAY = 8.0

STAND_Y = 97.5
BACK, FACE, LIP = -72.7, -66.5, -48.1
BLOCK_Z = 15.5
SLAB_BACK, SLAB_FRONT, SLAB = 19.9, 19.3, 0.7
RIBS, RIB_DEEP, RIB_TIP, RIB_W = 27, 6.0, 0.4, 0.8

TOWER = (78.5, 0.0)
TOWER_Z, POLE_Z = 55.0, 64.0
STAIRS = [(-79.5, 101.0), (-79.5, -101.0)]
MAST_Z = 42.0


# The D's outer edge: lines and arcs (centre, radius, bearings) walked clockwise from the north end, facing out.
class Plan:
    closed = True

    def __init__(self):
        e, w = EAST - R_EAST, WEST + R_WEST
        ye, yw = NORTH - R_EAST, NORTH - R_WEST
        self.pieces = [
            ("line", Vector((w, NORTH)), Vector((e, NORTH))),
            ("arc", Vector((e, ye)), R_EAST, 0.0, 90.0),
            ("line", Vector((EAST, ye)), Vector((EAST, -ye))),
            ("arc", Vector((e, -ye)), R_EAST, 90.0, 180.0),
            ("line", Vector((e, -NORTH)), Vector((w, -NORTH))),
            ("arc", Vector((w, -yw)), R_WEST, 180.0, 270.0),
            ("line", Vector((WEST, -yw)), Vector((WEST, yw))),
            ("arc", Vector((w, yw)), R_WEST, 270.0, 360.0),
        ]
        self.ends = [0.0]
        for p in self.pieces:
            span = (p[2] - p[1]).length if p[0] == "line" else math.radians(p[4] - p[3]) * p[2]
            self.ends.append(self.ends[-1] + span)
        self.length = self.ends[-1]

    def at(self, u):
        u = min(max(u, 0.0), self.length)
        i = min(next(k for k in range(len(self.pieces)) if u <= self.ends[k + 1]), len(self.pieces) - 1)
        f = (u - self.ends[i]) / (self.ends[i + 1] - self.ends[i])
        p = self.pieces[i]
        if p[0] == "line":
            d = (p[2] - p[1]).normalized()
            return p[1].lerp(p[2], f), Vector((-d.y, d.x))
        b = math.radians(p[3] + (p[4] - p[3]) * f)
        n = Vector((math.sin(b), math.cos(b)))
        return p[1] + n * p[2], n

    def point(self, u, v=0.0):
        p, n = self.at(u)
        return tuple(p + n * v)


PLAN = Plan()


def terrace(v):
    return RIM + (v + WALK) * (RIM - FRONT_Z) / (FRONT_V + WALK)


def soffit(v):
    return SOFFIT_Z * (v - SOFFIT_V) / -SOFFIT_V


SECTION = [
    (INNER_V, 0.0, CONCRETE),
    (INNER_V, soffit(INNER_V), CONCRETE),
    (0.0, SOFFIT_Z, CREAM),
    (0.0, PARAPET, CONCRETE),
    (-WALK, PARAPET, CONCRETE),
    (-WALK, RIM, CONCRETE),
    (BREAK, terrace(BREAK), SEATS),
    (FRONT_V, FRONT_Z, CONCRETE),
    (-DEPTH, FRONT_Z, CREAM),
    (-DEPTH, 0.0, CONCRETE),
]


def stations():
    n = round(PLAN.length / BAY)
    for k in range(n):
        p, normal = PLAN.at(k * PLAN.length / n)
        yield k, p, math.degrees(math.atan2(normal.x, normal.y))


def under_stand(p):
    return p.x < WEST + 5.0 and abs(p.y) < STAND_Y + 1.0


def bowl():
    kit.sweep(PLAN, SECTION, CONCRETE, closed=True)
    for k, p, bearing in stations():
        with kit.frame(p.x, p.y, turn=bearing):
            if k % 2 == 0:
                aisle = [(-WALK - 0.1, RIM + 0.12), (FRONT_V, FRONT_Z + 0.12), (FRONT_V, FRONT_Z - 0.2), (-WALK - 0.1, RIM - 0.2)]
                kit.prism(aisle, -0.7, 0.7, AISLE, axis="x")
            if under_stand(p):
                continue
            kit.box(-0.45, -1.65, 0.0, 0.45, -0.75, soffit(-0.75) + 0.5, CONCRETE)
            v0, v1 = INNER_V, -0.75
            raker = [(v0, soffit(v0)), (v1, soffit(v1)), (v1, soffit(v1) - 0.9), (v0, soffit(v0) - 0.9)]
            kit.prism(raker, -0.3, 0.3, CONCRETE, axis="x")


def main_stand():
    kit.box(-71.2, -STAND_Y, 0.0, FACE, STAND_Y, 11.0, CREAM)
    kit.box(-71.2, -STAND_Y, 11.0, FACE - 1.4, STAND_Y, BLOCK_Z, CREAM)
    kit.openings(kit.Line((FACE, STAND_Y), (FACE, -STAND_Y)), 52, 11.0, BLOCK_Z, 2.4, 11.8, 14.6, CREAM, DARK, depth=1.0, back=0.4)
    kit.openings(kit.Line((BACK, -STAND_Y), (BACK, STAND_Y)), 26, 0.0, BLOCK_Z, 3.2, 1.5, 12.5, CREAM, DARK, depth=1.0, back=0.5)


def canopy():
    slab = [(BACK, SLAB_BACK), (LIP, SLAB_FRONT), (LIP, SLAB_FRONT + SLAB), (BACK, SLAB_BACK + SLAB)]
    kit.prism(slab, -STAND_Y, STAND_Y, CREAM, axis="y", edges=[UNDER, CREAM, ROOF, CREAM])
    steps = 12
    top, bottom = [], []
    for i in range(steps + 1):
        f = i / steps
        x = BACK + (LIP - 0.2 - BACK) * f
        under = SLAB_BACK + (SLAB_FRONT - SLAB_BACK) * (x - BACK) / (LIP - BACK)
        bottom.append((x, under - RIB_TIP - (RIB_DEEP - RIB_TIP) * (1 - f) ** 2))
        top.append((x, under + 0.2))
    rib = bottom + top[::-1]
    for k in range(RIBS):
        y = -STAND_Y + 0.4 + (2 * STAND_Y - 0.8) * k / (RIBS - 1)
        kit.prism(rib, y - RIB_W / 2, y + RIB_W / 2, UNDER, axis="y")


# A helical ramp round (x, y): a band from radius r0 to r1, `thick` deep, its top climbing z0 to z1 over `turns`.
def helix(x, y, z0, z1, r0, r1, turns, start=0.0, thick=1.0, steps=28):
    n = max(1, round(turns * steps))
    angles = [math.radians(start) + 2 * math.pi * turns * i / n for i in range(n + 1)]
    rings = []
    for i, t in enumerate(angles):
        z = z0 + (z1 - z0) * i / n
        s, c = math.sin(t), math.cos(t)
        rings.append([(x + r * s, y + r * c, z + h) for r, h in ((r0, -thick), (r1, -thick), (r1, 0.0), (r0, 0.0))])
    with kit.welded():
        for i, (lo, hi) in enumerate(itertools.pairwise(rings)):
            t = (angles[i] + angles[i + 1]) / 2
            out = Vector((math.sin(t), math.cos(t), 0.0))
            kit.face([lo[1], hi[1], hi[2], lo[2]], out, CREAM, smooth=True)
            kit.face([lo[2], hi[2], hi[3], lo[3]], (0, 0, 1), CREAM, smooth=True)
            kit.face([lo[3], hi[3], hi[0], lo[0]], -out, CREAM, smooth=True)
            kit.face([lo[0], hi[0], hi[1], lo[1]], (0, 0, -1), CREAM, smooth=True)
    for ring, nxt in ((rings[0], rings[1]), (rings[-1], rings[-2])):
        kit.face(ring, Vector(ring[1]) - Vector(nxt[1]), CREAM)


def tower():
    x, y = TOWER
    foot = [(x - 1.5, y - 2.1), (x + 1.5, y - 2.1), (x + 1.5, y + 2.1), (x - 1.5, y + 2.1)]
    head = [(x - 1.2, y - 1.7), (x + 1.2, y - 1.7), (x + 1.2, y + 1.7), (x - 1.2, y + 1.7)]
    kit.loft([(0.0, foot), (TOWER_Z, head)], CREAM, cap=CREAM, smooth=False)
    kit.bar((x, y, TOWER_Z), (x, y, POLE_Z), 0.35, CREAM, sides=8)
    kit.cylinder(7.2, PARAPET - 1.0, PARAPET, CREAM, x, y, segments=40)
    helix(x, y, 1.0, PARAPET - 1.0, 2.7, 7.0, 1.25, start=270.0)


def stairs():
    for x, y in STAIRS:
        kit.cylinder(1.0, 0.0, PARAPET, CREAM, x, y, segments=16)
        helix(x, y, 1.0, PARAPET, 1.0, 5.0, 1.5, start=90.0)
        kit.cylinder(5.0, PARAPET - 1.0, PARAPET, CREAM, x, y, segments=32)
        kit.box(x + 4.0, y - 1.6, PARAPET - 1.0, WEST + 0.5, y + 1.6, PARAPET, CREAM)


def masts():
    e, w = EAST - R_EAST, WEST + R_WEST
    ye, yw = NORTH - R_EAST, NORTH - R_WEST
    corners = [((e, ye), R_EAST, 45.0), ((e, -ye), R_EAST, 135.0), ((w, -yw), R_WEST, 225.0), ((w, yw), R_WEST, 315.0)]
    for (cx, cy), r, b in corners:
        x, y = cx + (r + 3.0) * math.sin(math.radians(b)), cy + (r + 3.0) * math.cos(math.radians(b))
        kit.cylinder(0.9, 0.0, MAST_Z, CONCRETE, x, y, segments=10, top=0.6)
        with kit.frame(x, y, turn=math.degrees(math.atan2(-x, -y))):
            kit.box(-4.0, -0.6, MAST_Z - 1.0, 4.0, 0.6, MAST_Z + 5.0, DARK)


bowl()
main_stand()
canopy()
tower()
stairs()
masts()
kit.finish("stadio_franchi")
