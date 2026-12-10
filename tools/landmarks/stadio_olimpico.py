import itertools
import math

from mathutils import Vector

import kit

ROOF, ROOF_UNDER, STEEL = "marble", "marble_shade", "marble"
SEATS, CONCRETE, DARK, TRACK = "seat_blue", "concrete", "anthracite", "glass_pale"

A, B, POWER = 116.0, 152.0, 2.3
BAYS = 78
TABLE = 4096

TRUSS_OUT, TRUSS_IN = 3.0, -3.0
CHORD_Z, TOP_Z, TOP_V = 24.3, 31.5, 1.0
EDGE = -54.5
ROOF_OUT_Z, ROOF_IN_Z = 24.9, 27.4
SKIN = 0.4
ROWS = 5
TENT = 1.0
RIDGE = (0.25, 0.75)

PYLONS = [2.40, 7.17, 11.50, 16.73, 23.19, 28.50, 32.94, 37.85]
PYLON_V, PYLON_R = 2.5, 0.9

BOWL = [
    (-2.0, 20.0, CONCRETE),
    (-5.0, 20.0, CONCRETE),
    (-5.0, 19.4, SEATS),
    (-27.0, 11.4, CONCRETE),
    (-30.0, 11.4, SEATS),
    (-52.5, 3.0, CONCRETE),
    (EDGE, 3.0, CONCRETE),
    (EDGE, 0.0, CONCRETE),
]
UPPER, LOWER = (BOWL[2], BOWL[3]), (BOWL[4], BOWL[5])

PITCH = [(31.4, -54.6), (36.1, 50.4), (-31.9, 53.5), (-36.6, -51.5)]
TRACK_Z = 0.1


def _power(s, e):
    return math.copysign(abs(s) ** e, s)


# The stands' outer face as a superellipse, offset `v` along its normal (out positive); u is arc length on the face.
class Oval:
    closed = True

    def __init__(self, v=0.0):
        self.v = v
        ts = [2 * math.pi * i / TABLE for i in range(TABLE + 1)]
        self.ts, self.us = ts, [0.0]
        for a, b in itertools.pairwise(ts):
            self.us.append(self.us[-1] + (self.base(b) - self.base(a)).length)
        self.length = self.us[-1]

    @staticmethod
    def base(t):
        return Vector((A * _power(math.sin(t), 2 / POWER), B * _power(math.cos(t), 2 / POWER)))

    @staticmethod
    def normal(t):
        p = Oval.base(t)
        g = Vector((_power(p.x / A, POWER - 1) / A, _power(p.y / B, POWER - 1) / B))
        return g.normalized() if g.length > 1e-12 else Vector((math.sin(t), math.cos(t)))

    def t(self, u):
        u %= self.length
        lo, hi = 0, TABLE
        while hi - lo > 1:
            mid = (lo + hi) // 2
            lo, hi = (mid, hi) if self.us[mid] <= u else (lo, mid)
        f = (u - self.us[lo]) / (self.us[hi] - self.us[lo])
        return self.ts[lo] + f * (self.ts[hi] - self.ts[lo])

    def at(self, u):
        t = self.t(u)
        n = self.normal(t)
        return self.base(t) + n * self.v, n

    def point(self, u, v=0.0):
        p, n = self.at(u)
        return tuple(p + n * v)


FACE = Oval()
BAY = FACE.length / BAYS
BOUNDS = [FACE.t(k * BAY) for k in range(BAYS)]
MIDS = [FACE.t((k + 0.5) * BAY) for k in range(BAYS)]
RING = [t for pair in zip(BOUNDS, MIDS) for t in pair]


def at(t, v, z):
    p = Oval.base(t) + Oval.normal(t) * v
    return Vector((p.x, p.y, z))


# A section of (v, z[, colour]) points swept round the oval through ts; each segment faces right of its walk.
def sweep(section, ts=RING, closed=False):
    pts = [(p[0], p[1], p[2] if len(p) > 2 else STEEL) for p in section]
    pairs = list(itertools.pairwise(pts + pts[:1] if closed else pts))
    with kit.welded():
        for ta, tb in itertools.pairwise(ts + ts[:1]):
            tb = tb + 2 * math.pi if tb < ta else tb
            n = Oval.normal((ta + tb) / 2)
            for (v0, z0, colour), (v1, z1, _) in pairs:
                toward = (n.x * (z1 - z0), n.y * (z1 - z0), -(v1 - v0))
                quad = [at(ta, v0, z0), at(tb, v0, z0), at(tb, v1, z1), at(ta, v1, z1)]
                kit.face(quad, toward, colour, smooth=True)


def tube(v, z, r, colour=STEEL, sides=8):
    ring = [(v + r * math.cos(2 * math.pi * i / sides), z + r * math.sin(2 * math.pi * i / sides)) for i in range(sides)]
    sweep([(a, b, colour) for a, b in ring], closed=True)


def _cross(d):
    side = Vector((0.0, 0.0, 1.0)).cross(d)
    side = side.normalized() if side.length > 1e-6 else Vector((1.0, 0.0, 0.0))
    return side, d.cross(side).normalized()


# A round bar from p to q of radius r; capped, unless its ends are buried in what it joins.
def bar(p, q, r, colour=STEEL, sides=4, capped=True):
    p, q = Vector(p), Vector(q)
    d = (q - p).normalized()
    side, up = _cross(d)
    angles = [2 * math.pi * (i + 0.5) / sides for i in range(sides)]
    rings = [[c + (side * math.cos(a) + up * math.sin(a)) * r for a in angles] for c in (p, q)]
    with kit.welded():
        for i in range(sides):
            j = (i + 1) % sides
            quad = [rings[0][i], rings[0][j], rings[1][j], rings[1][i]]
            kit.face(quad, sum(quad, Vector()) / 4 - (p + q) / 2, colour, smooth=True)
        if capped:
            kit.face(rings[0], -d, colour)
            kit.face(rings[1], d, colour)


# A flat strip from p to q, `width` across and `thick` along `up`, its faces flat.
def strip(p, q, width, thick, up, colour):
    p, q, up = Vector(p), Vector(q), Vector(up).normalized()
    d = (q - p).normalized()
    side = d.cross(up).normalized() * (width / 2)
    lift = d.cross(side).normalized()
    lift = lift if lift.dot(up) > 0 else -lift
    lo = [p - side, p + side, q + side, q - side]
    hi = [c + lift * thick for c in lo]
    kit.face(hi, lift, colour)
    for i in range(4):
        j = (i + 1) % 4
        quad = [lo[i], lo[j], hi[j], hi[i]]
        kit.face(quad, sum(quad, Vector()) / 4 - (p + q + lift * thick) / 2, colour)


def roof_z(v):
    return ROOF_OUT_Z + (ROOF_IN_Z - ROOF_OUT_Z) * (TRUSS_OUT - v) / (TRUSS_OUT - EDGE)


def membrane():
    vs = [TRUSS_OUT + (EDGE - TRUSS_OUT) * j / ROWS for j in range(ROWS + 1)]
    for k in range(BAYS):
        ta, tb = BOUNDS[k], BOUNDS[(k + 1) % BAYS] + (2 * math.pi if k == BAYS - 1 else 0.0)
        for va, vb in itertools.pairwise(vs):
            a, b, c, d = at(ta, va, roof_z(va)), at(tb, va, roof_z(va)), at(tb, vb, roof_z(vb)), at(ta, vb, roof_z(vb))
            r0, r1 = (at(MIDS[k], v, roof_z(v) + TENT) for v in (va + (vb - va) * RIDGE[0], va + (vb - va) * RIDGE[1]))
            for face in ([a, b, r0], [b, c, r1, r0], [c, d, r1], [d, a, r0, r1]):
                kit.face(face, (0, 0, 1), ROOF)
    zi, zo = roof_z(EDGE), roof_z(TRUSS_OUT)
    sweep([(EDGE, zi, ROOF_UNDER), (EDGE, zi - SKIN, ROOF_UNDER), (TRUSS_OUT, zo - SKIN, ROOF_UNDER), (TRUSS_OUT, zo)], BOUNDS)


def truss():
    for v in (TRUSS_OUT, TRUSS_IN):
        tube(v, CHORD_Z, 0.7)
    tube(TOP_V, TOP_Z, 0.9)
    tube(EDGE, ROOF_IN_Z - 0.3, 0.6)
    for k in range(BAYS):
        top = at(MIDS[k], TOP_V, TOP_Z)
        for v in (TRUSS_OUT, TRUSS_IN):
            bar(at(BOUNDS[k], v, CHORD_Z), top, 0.6, sides=6, capped=False)
            bar(top, at(BOUNDS[(k + 1) % BAYS], v, CHORD_Z), 0.6, sides=6, capped=False)
        t = BOUNDS[k]
        bar(at(t, TRUSS_IN, CHORD_Z), at(t, EDGE, ROOF_IN_Z - 0.3), 0.22, capped=False)


def pylons():
    for u in PYLONS + [p + BAYS / 2 for p in PYLONS]:
        x, y = FACE.point(u * BAY, PYLON_V)
        kit.cylinder(PYLON_R, 0.0, CHORD_Z, STEEL, x, y, segments=10)


def bowl():
    sweep(BOWL)
    for k in range(BAYS):
        t = BOUNDS[k]
        for (v0, z0, _), (v1, z1, _) in (UPPER, LOWER):
            up = Vector((*(Oval.normal(t) * (z1 - z0)), -(v1 - v0)))
            strip(at(t, v0, z0), at(t, v1, z1), 1.4, 0.25, up, CONCRETE)
        if k % 2:
            vomitory(MIDS[k])


def vomitory(t):
    (v0, z0, _), (v1, z1, _) = UPPER
    n = Oval.normal(t)
    d = Vector((n.y, -n.x, 0.0)) * 2.0
    front, back, z = v1 - 0.6, v1 + 3.0, z1 + 2.4
    lo = [at(t, front, z1 - 0.01) - d, at(t, front, z1 - 0.01) + d]
    hi = [at(t, front, z) - d, at(t, front, z) + d]
    rear = [at(t, back, z) - d, at(t, back, z) + d]
    sunk = [at(t, back, z1 + (z0 - z1) * (back - v1) / (v0 - v1) - 0.3) + e for e in (-d, d)]
    inward = Vector((-n.x, -n.y, 0.0))
    kit.face([lo[0], lo[1], hi[1], hi[0]], inward, DARK)
    kit.face([hi[0], hi[1], rear[1], rear[0]], (0, 0, 1), CONCRETE)
    for s, sign in ((0, -1), (1, 1)):
        kit.face([lo[s], hi[s], rear[s], sunk[s]], d * sign, CONCRETE)


def facade():
    kit.openings(FACE, BAYS, 0.0, 5.5, 7.5, 0.0, 4.5, CONCRETE, DARK, depth=1.5, back=0.5)
    kit.wall(FACE, 5.5, 13.5, 2.0, CONCRETE, step=BAY / 2)
    kit.openings(FACE, BAYS, 13.5, 20.0, 9.2, 14.6, 19.0, CONCRETE, DARK, depth=1.8, back=0.2)


def _hit(origin, direction, polygon):
    best = None
    for a, b in itertools.pairwise(polygon + polygon[:1]):
        e = b - a
        den = direction.x * e.y - direction.y * e.x
        if abs(den) < 1e-12:
            continue
        w = a - origin
        s = (w.x * e.y - w.y * e.x) / den
        f = (w.x * direction.y - w.y * direction.x) / den
        if s > 0 and -1e-9 <= f <= 1 + 1e-9 and (best is None or s < best):
            best = s
    return origin + direction * best


def track():
    pitch = [Vector(p) for p in PITCH]
    centre = sum(pitch, Vector((0.0, 0.0))) / 4
    edge = [at(t, EDGE, 0.0).xy for t in RING]
    inner = [_hit(centre, (p - centre).normalized(), pitch) for p in edge]
    corners = [(math.atan2(c.y - centre.y, c.x - centre.x), c) for c in pitch]

    def angle(p):
        return math.atan2(p.y - centre.y, p.x - centre.x)

    def lift(p, z=TRACK_Z):
        return Vector((p.x, p.y, z))

    with kit.welded():
        for i in range(len(edge)):
            j = (i + 1) % len(edge)
            a0, a1 = angle(inner[i]), angle(inner[j])
            span = (a0 - a1) % (2 * math.pi)
            between = sorted(
                (c for c in corners if 0 < (a0 - c[0]) % (2 * math.pi) < span), key=lambda c: (a0 - c[0]) % (2 * math.pi)
            )
            hole = [inner[i], *(c for _, c in between), inner[j]]
            kit.face([lift(edge[i]), lift(edge[j]), *(lift(p) for p in hole[::-1])], (0, 0, 1), TRACK)
    for a, b in itertools.pairwise(pitch + pitch[:1]):
        out = Vector((a.y - b.y, b.x - a.x)).normalized()
        out = out if out.dot(a - centre) < 0 else -out
        kit.face([lift(a, 0.0), lift(b, 0.0), lift(b), lift(a)], (out.x, out.y, 0.0), TRACK)


membrane()
truss()
pylons()
bowl()
facade()
track()
kit.finish("stadio_olimpico")
