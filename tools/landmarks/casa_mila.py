import bisect
import math

from mathutils import Vector

import kit

STONE, REVEAL, VOID = "travertine", "travertine_shade", "void"
IRON, CREST, TERRACE = "anthracite", "marble", "ochre"

# The plan in the look's frame (turn 227: +y south-west along Carrer de Provença toward the Passeig, +x north-west).
# The street front from the Provença party wall round the chamfer to the Passeig party wall, the street on its left.
FRONT = [
    (-15.31, -29.57), (-15.20, -28.58), (-15.14, -27.58), (-15.12, -26.58), (-15.12, -25.58), (-15.14, -24.58),
    (-15.15, -23.58), (-15.15, -22.58), (-15.16, -21.58), (-15.19, -20.58), (-15.24, -19.59), (-15.30, -18.59),
    (-15.36, -17.59), (-15.44, -16.59), (-15.55, -15.60), (-15.67, -14.61), (-15.77, -13.61), (-15.83, -12.62),
    (-15.84, -11.62), (-15.80, -10.62), (-15.68, -9.63), (-15.46, -8.65), (-15.18, -7.69), (-14.98, -6.71),
    (-14.98, -5.72), (-15.19, -4.74), (-15.48, -3.78), (-15.73, -2.82), (-15.89, -1.83), (-15.97, -0.83),
    (-16.01, 0.16), (-16.05, 1.16), (-16.06, 2.16), (-16.05, 3.16), (-16.03, 4.16), (-16.01, 5.16),
    (-16.05, 6.16), (-16.16, 7.15), (-16.34, 8.14), (-16.54, 9.12), (-16.72, 10.10), (-16.85, 11.09),
    (-16.90, 12.09), (-16.84, 13.08), (-16.61, 14.06), (-16.21, 14.97), (-15.65, 15.80), (-14.99, 16.55),
    (-14.29, 17.26), (-13.57, 17.95), (-12.85, 18.64), (-12.13, 19.34), (-11.41, 20.04), (-10.69, 20.73),
    (-9.98, 21.43), (-9.26, 22.12), (-8.54, 22.82), (-7.82, 23.51), (-7.10, 24.21), (-6.39, 24.91),
    (-5.68, 25.61), (-4.96, 26.30), (-4.19, 26.94), (-3.33, 27.45), (-2.39, 27.78), (-1.40, 27.92),
    (-0.40, 27.95), (0.60, 27.95), (1.60, 27.93), (2.60, 27.91), (3.59, 27.89), (4.59, 27.84),
    (5.59, 27.78), (6.59, 27.70), (7.58, 27.63), (8.58, 27.58), (9.58, 27.57), (10.58, 27.60),
    (11.58, 27.67), (12.57, 27.76), (13.57, 27.85), (14.57, 27.92), (15.57, 27.96), (16.56, 27.99),
    (17.56, 28.04),
]
# The back on the block's inner court, from the Passeig party wall's end to the Provença party wall's.
REAR = [
    (17.56, -3.97), (16.60, -3.74), (15.74, -3.25), (14.89, -2.75), (13.93, -2.58), (13.19, -3.18),
    (13.01, -4.15), (12.99, -5.14), (12.91, -6.13), (12.73, -7.11), (12.51, -8.07), (12.34, -9.05),
    (12.35, -10.04), (12.56, -11.01), (12.86, -11.95), (13.12, -12.91), (13.26, -13.89), (13.27, -14.88),
    (13.19, -15.86), (13.07, -16.85), (12.95, -17.83), (12.82, -18.82), (12.72, -19.80), (12.69, -20.79),
    (12.72, -21.78), (12.77, -22.77), (12.87, -23.76), (13.08, -24.73), (13.36, -25.68), (13.58, -26.64),
    (13.67, -27.63), (13.63, -28.62),
]

# The front's end normals run along the two party walls, so its ends stop in their planes.
PARTY = ((FRONT[0][0] - REAR[-1][0], FRONT[0][1] - REAR[-1][1]), (0.0, 1.0))

GROUND, STOREY, UPPER = 6.4, 3.15, 5
LIPS = [GROUND + STOREY * k for k in range(UPPER + 1)]
ATTIC = LIPS[-1]
ROOF = 24.6
CREST_Z, CREST_SWELL, CREST_NOSE = 25.4, 0.55, 0.12

BAYS, NOSE_BAY = 24, 15
GATES = (6, 21)
BULGE, DIP, WAVE = 1.0, 0.28, 0.22
REAR_BAYS = 9

ROUND = (3.55, 12.9, 5.35)
# The round court's stair to the principal floor fills it beyond this chord, as the data's courtyard does.
STAIR = ((-0.3, 12.9), (6.6, 17.5), LIPS[0] + 1.0)
OVAL = (-1.5, -11.8, 4.3, 8.9)

TOWERS = [
    ((-6.9, 14.4), 1.0, CREST, [(2.3, 0.0), (2.45, 1.0), (2.35, 2.0), (1.95, 3.0), (1.4, 3.9), (1.0, 4.6), (1.15, 5.1), (0.95, 5.6), (0.45, 6.0), (0.0, 6.1)]),
    ((-7.8, 7.0), 0.85, TERRACE, [(2.8, 0.0), (3.0, 1.1), (2.7, 2.3), (2.0, 3.4), (1.3, 4.2), (1.1, 4.7), (1.3, 5.1), (0.0, 5.5)]),
    ((-9.6, -0.5), 1.0, CREST, [(2.2, 0.0), (2.3, 1.0), (2.0, 2.2), (1.5, 3.2), (1.1, 3.9), (1.3, 4.3), (0.8, 4.8), (0.0, 5.0)]),
    ((-9.0, -23.3), 0.9, TERRACE, [(2.4, 0.0), (2.5, 1.2), (2.1, 2.5), (1.4, 3.6), (0.9, 4.3), (1.1, 4.7), (0.0, 5.0)]),
    ((3.1, 1.7), 1.0, CREST, [(1.8, 0.0), (1.9, 1.0), (1.6, 2.2), (1.0, 3.2), (0.8, 3.7), (0.95, 4.0), (0.0, 4.3)]),
    ((8.5, 21.5), 0.9, CREST, [(2.0, 0.0), (2.2, 1.0), (2.0, 2.2), (1.4, 3.4), (1.0, 4.1), (1.2, 4.6), (0.0, 5.0)]),
]
# Chimney clusters: (x, y, chimneys, bearing of the row in the frame).
CHIMNEYS = [
    (16.0, 7.4, 4, 0.0), (16.0, 17.5, 4, 0.0), (4.0, -27.6, 4, 90.0), (-4.5, -27.6, 4, 90.0),
    (8.5, -27.3, 3, 90.0), (13.5, 22.5, 3, 90.0), (-11.5, -9.0, 3, 0.0), (-1.0, 21.5, 3, 135.0),
]
WARRIOR = [(0.42, 0.0), (0.36, 1.3), (0.5, 1.6), (0.58, 1.95), (0.42, 2.2), (0.5, 2.45), (0.34, 2.8), (0.0, 3.25)]


# An open path through plan points, faced to the left of the walk, its normals blended across the corners; first and last set the end normals.
class Trail:
    closed = False

    def __init__(self, points, first=None, last=None):
        self.points = [Vector(p) for p in points]
        self.bends = [0.0]
        for a, b in zip(self.points, self.points[1:]):
            self.bends.append(self.bends[-1] + (b - a).length)
        self.length = self.bends[-1]
        sides = [Vector((a.y - b.y, b.x - a.x)).normalized() for a, b in zip(self.points, self.points[1:])]
        self.normals = [sides[0]] + [(s + t).normalized() for s, t in zip(sides, sides[1:])] + [sides[-1]]
        if first:
            self.normals[0] = Vector(first).normalized()
        if last:
            self.normals[-1] = Vector(last).normalized()

    def at(self, u):
        u = min(max(u, 0.0), self.length)
        i = min(bisect.bisect_right(self.bends, u) - 1, len(self.points) - 2)
        f = (u - self.bends[i]) / (self.bends[i + 1] - self.bends[i])
        return self.points[i].lerp(self.points[i + 1], f), self.normals[i].lerp(self.normals[i + 1], f).normalized()

    def point(self, u, v=0.0):
        p, n = self.at(u)
        return tuple(p + n * v)


def nose(s):
    return 0.5 + 0.5 * math.cos(math.pi * (s * BAYS - NOSE_BAY - 0.5))


def wave(s, k):
    return WAVE * math.sin(2.0 * math.pi * s * BAYS / 3.0 + 1.3 * k)


def waved():
    base = Trail(FRONT, *PARTY)
    n = math.ceil(base.length / 0.6)
    points = []
    for i in range(n + 1):
        u = base.length * i / n
        edge = min(1.0, u / 6.0, (base.length - u) / 6.0)
        taper = edge * edge * (3.0 - 2.0 * edge)
        points.append(base.point(u, BULGE * (nose(u / base.length) - 0.5) * taper))
    return Trail(points, *PARTY)


FRONT_PATH = waved()
REAR_PATH = Trail(REAR)
L = FRONT_PATH.length


def lip_z(s, k):
    return LIPS[k] + wave(s, k) - DIP * nose(s)


def reach(s):
    return 0.4 + 0.85 * nose(s) ** 2


def _area(points):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))


# A solid swept along a path from u0 to u1: section(u) gives its closed ring of (v, z) points there, so it may change as it goes.
def ribbon(path, u0, u1, section, colour, step=0.6, ends=True, smooth=True):
    n = max(2, math.ceil((u1 - u0) / step))
    us = [u0 + (u1 - u0) * i / n for i in range(n + 1)]
    rows, outs = [], []
    for u in us:
        p, normal = path.at(u)
        ring = section(u)
        rows.append([(p.x + normal.x * v, p.y + normal.y * v, z) for v, z in ring])
        outs.append(normal)
    m = len(rows[0])
    turn = 1.0 if _area(section(u0)) > 0 else -1.0
    with kit.welded():
        for i in range(n):
            ring = section((us[i] + us[i + 1]) / 2)
            normal = (outs[i] + outs[i + 1]).normalized()
            for j in range(m):
                k = (j + 1) % m
                dv, dz = ring[k][0] - ring[j][0], ring[k][1] - ring[j][1]
                ov, oz = dz * turn, -dv * turn
                toward = (normal.x * ov, normal.y * ov, oz)
                kit.face([rows[i][j], rows[i + 1][j], rows[i + 1][k], rows[i][k]], toward, colour, smooth)
        if ends:
            for u, row, sign in ((us[0], rows[0], -1.0), (us[-1], rows[-1], 1.0)):
                a, b = Vector(path.point(max(0.0, u - 0.05))), Vector(path.point(min(path.length, u + 0.05)))
                t = (b - a).normalized() * sign
                kit.face(row, (t.x, t.y, 0.0), colour)


# A rounded window outline (u, z) from z0 to z1, `width` wide round u; flat below with `flat`, for a door.
def pebble(u, z0, z1, width, flat=False, power=3.2, steps=12):
    a, b = width / 2, (z1 - z0) / 2
    e = 2.0 / power

    def sign(x):
        return math.copysign(abs(x) ** e, x)

    if flat:
        head = min(1.1, z1 - z0)
        top = [(u + a * sign(math.cos(math.pi * i / 8)), z1 - head + head * sign(math.sin(math.pi * i / 8))) for i in range(9)]
        return [(u - a, z0), (u + a, z0)] + top
    zc = (z0 + z1) / 2
    return [(u + a * sign(math.cos(2 * math.pi * i / steps)), zc + b * sign(math.sin(2 * math.pi * i / steps))) for i in range(steps)]


# kit.hole with its reveals smooth-shaded, so a rounded opening's reveal reads as one curve.
def recess(outline, depth, proud):
    kit.prism(outline, -depth, proud, REVEAL, axis="y", base=VOID, smooth=True)


def bay(j, count=BAYS, length=None):
    return ((j + 0.5) / count) * (length if length is not None else L)


def window_at(path, u, outline, depth=0.9, proud=0.9, half=None):
    half = half or max(p for p, _ in outline) - u + 0.4
    with kit.side(path.point(u - half), path.point(u + half)) as chord:
        shifted = [(p - u + chord / 2, z) for p, z in outline]
        recess(shifted, depth, proud)


def front_windows():
    for j in range(BAYS):
        u = bay(j)
        s = u / L
        if j in GATES:
            window_at(FRONT_PATH, u, pebble(u, -0.6, 5.7, 4.0, flat=True))
        else:
            head = 5.1 + 0.5 * wave(s, 0) - 0.2 * nose(s)
            window_at(FRONT_PATH, u, pebble(u, -0.6, head, 2.9, flat=True))
        balcony = nose(s) > 0.5
        for r in range(1, UPPER + 1):
            sill = lip_z(s, r - 1) + (0.1 if balcony else 0.8)
            head = lip_z(s, r) - 0.85
            width = (2.2 if balcony else 1.6) + 0.25 * math.sin(2.3 * j + 1.7 * r)
            shift = 0.0 if balcony else 0.3 * math.sin(1.9 * j + 2.9 * r)
            window_at(FRONT_PATH, u + shift, pebble(u + shift, sill, head, width))


def rear_windows():
    length = REAR_PATH.length
    for j in range(REAR_BAYS):
        u = bay(j, REAR_BAYS, length)
        window_at(REAR_PATH, u, pebble(u, 1.0, 4.4, 1.7), depth=0.7)
        for r in range(1, UPPER + 1):
            window_at(REAR_PATH, u, pebble(u, LIPS[r - 1] + 0.7, LIPS[r] - 0.6, 1.6), depth=0.7)
        window_at(REAR_PATH, u, pebble(u, ATTIC + 0.7, ATTIC + 1.6, 1.0), depth=0.6)


def courts():
    return [kit.Arc(ROUND[2], x=ROUND[0], y=ROUND[1]), kit.Superellipse(OVAL[2], OVAL[3], 2.3, x=OVAL[0], y=OVAL[1])]


def court_windows(path, count):
    rows = [(0.8, 4.4, 1.6)] + [(LIPS[r - 1] + 0.7, LIPS[r] - 0.6, 1.4) for r in range(1, UPPER + 1)] + [(ATTIC + 0.7, ATTIC + 1.5, 0.9)]
    for i in range(count):
        u = path.length * (i + 0.5) / count
        with kit.side(path.point(u + 1.1), path.point(u - 1.1)) as chord:
            for z0, z1, width in rows:
                recess(pebble(chord / 2, z0, z1, width, steps=10), 0.7, 1.0)


def ring():
    return kit.trace(FRONT_PATH, step=0.6) + [tuple(p) for p in REAR_PATH.points]


def body():
    kit.prism(ring(), 0.0, ROOF, STONE, cap=TERRACE, smooth=True)


def cuts():
    for path, count in zip(courts(), (9, 12)):
        kit.prism(kit.trace(path, step=1.0), -1.0, ROOF + 2.0, TERRACE, smooth=True)
        court_windows(path, count)
    front_windows()
    rear_windows()


def lips():
    for k in range(len(LIPS)):

        def section(u, k=k):
            s = u / L
            z, p = lip_z(s, k), reach(s)
            return [(-0.5, z - 0.5), (0.5 * p, z - 0.46), (p, z - 0.2), (p, z + 0.08), (0.6 * p, z + 0.3), (-0.5, z + 0.36)]

        ribbon(FRONT_PATH, 0.0, L, section, STONE)


def balconies():
    for j in range(BAYS):
        u = bay(j)
        if nose(u / L) <= 0.5:
            continue
        for r in range(1, UPPER + 1):

            def section(w, r=r):
                s = w / L
                z, p = lip_z(s, r - 1), reach(s)
                top = z + 0.95 + 0.15 * math.sin(5.0 * w + r)
                return [(p - 0.32, z + 0.1), (p - 0.1, z + 0.1), (p - 0.1, top), (p - 0.32, top)]

            ribbon(FRONT_PATH, u - 1.6, u + 1.6, section, IRON, step=0.4)


def crest(u):
    s = u / L
    return CREST_Z + CREST_SWELL * math.sin(2.0 * math.pi * s * BAYS / 6.0 + 0.7) + CREST_NOSE * nose(s)


def attic_section(u):
    c = crest(u)
    return [
        (-0.8, ATTIC - 0.4), (0.15, ATTIC - 0.4), (0.3, ATTIC + 0.6), (0.3, ATTIC + 1.6), (0.1, c - 0.8),
        (-0.45, c - 0.25), (-1.2, c), (-2.2, c - 0.1), (-3.2, ROOF - 0.3),
    ]


def attic():
    ribbon(FRONT_PATH, 0.0, L, attic_section, CREST, step=0.5)


def attic_windows():
    count = round(L / 1.9)
    for i in range(count):
        u = L * (i + 0.5) / count
        if 0.8 < u < L - 0.8:
            window_at(FRONT_PATH, u, pebble(u, ATTIC + 0.55, ATTIC + 1.2, 0.65), depth=0.25, proud=1.2, half=0.8)
        if i % 2 and 0.8 < u < L - 0.8:
            window_at(FRONT_PATH, u, pebble(u, ATTIC + 1.85, ATTIC + 2.3, 0.6), depth=0.4, proud=1.4, half=0.8)


def parapets():
    for path in courts():
        length = path.length

        def section(u, length=length):
            top = ROOF + 0.75 + 0.35 * math.sin(2.0 * math.pi * 5.0 * u / length)
            return [(0.0, ROOF - 0.3), (0.45, ROOF - 0.3), (0.45, top), (0.0, top)]

        ribbon(path, 0.0, length, section, TERRACE, step=0.8, ends=False)


# The walkway round the terrace behind the crest, climbing and falling over the attic's arches.
def walkway():
    def section(u):
        top = ROOF + 0.55 + 0.5 * math.sin(2.0 * math.pi * (u / L) * BAYS / 3.0 + 0.4)
        return [(-2.9, ROOF - 0.3), (-2.9, top), (-8.0, top), (-8.0, ROOF - 0.3)]

    ribbon(FRONT_PATH, 3.0, L - 3.0, section, TERRACE, step=0.7)


def stair():
    (ax, ay), (bx, by), top = STAIR
    cx, cy, r = ROUND
    d = Vector((bx - ax, by - ay)).normalized()
    n = Vector((-d.y, d.x))
    if n.dot(Vector((ax - cx, ay - cy))) < 0:
        n = -n
    a = Vector((ax - cx, ay - cy))
    half = math.sqrt(r * r - a.dot(n) ** 2)
    mid = a.dot(d)
    ends = [a + d * (half - mid), a - d * (half + mid)]
    t0, t1 = (math.atan2(e.y, e.x) for e in ends)
    sweep = (t1 - t0) % (2 * math.pi)
    if Vector((math.cos(t0 + sweep / 2), math.sin(t0 + sweep / 2))).dot(n) < 0:
        sweep -= 2 * math.pi
    arc = [(cx + (r + 0.3) * math.cos(t0 + sweep * i / 12), cy + (r + 0.3) * math.sin(t0 + sweep * i / 12)) for i in range(13)]
    kit.prism(arc, 0.0, top, STONE)


def towers():
    for (x, y), squash, colour, profile in TOWERS:
        kit.lathe([(r, ROOF - 0.3 + z) for r, z in profile], colour, x, y, segments=24, squash=squash)
    (x, y), _, colour, profile = TOWERS[0]
    top = ROOF - 0.3 + profile[-1][1]
    kit.box(x - 0.25, y - 0.25, top - 0.3, x + 0.25, y + 0.25, top + 1.7, colour)
    kit.box(x - 0.8, y - 0.22, top + 0.75, x + 0.8, y + 0.22, top + 1.2, colour)
    kit.box(x - 0.22, y - 0.8, top + 0.75, x + 0.22, y + 0.8, top + 1.2, colour)


def chimneys():
    for x, y, count, turn in CHIMNEYS:
        spread = 0.95 * (count - 1) / 2
        with kit.frame(x, y, ROOF - 0.3, turn=turn - 90.0):
            kit.lathe([(spread + 0.9, 0.0), (spread + 0.75, 1.0), (0.0, 1.1)], TERRACE, segments=16, squash=0.9 / (spread + 0.9))
            for i in range(count):
                cx = -spread + 0.95 * i
                kit.lathe([(r, 0.9 + z) for r, z in WARRIOR], TERRACE, cx, 0.0, segments=8)


kit.carve(body, cuts)
kit.carve(attic, attic_windows)
lips()
balconies()
parapets()
walkway()
stair()
towers()
chimneys()

kit.finish("casa_mila")
