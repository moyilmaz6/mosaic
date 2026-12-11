import math

from mathutils import Vector

import kit

ROOF, STRUCT, GLASS, SEATS, AISLE, DARK, TRUSS = "travertine", "concrete", "glass", "seat_navy", "seat_yellow", "anthracite", "steel"

# The stand fronts and the roof's edge (OpenStreetMap relation 1735806) as rounded rectangles: centre, half-sizes, corner radius.
INNER = (1.0, 0.5, 41.3, 61.0, 9.0)
OUTER = (0.3, -0.4, 82.4, 101.2, 33.5)
DEPTH = 40.0

# Bays along each of the eight segments (end, corner, side, corner, end, corner, side, corner), clockwise from the +y end.
BAYS = [11, 6, 15, 6, 11, 6, 15, 6]

BASE_V, FACE_V, BASE_TOP, FACE_TOP = 37.0, 35.0, 8.0, 28.5
WINDOWS = (3.2, 3.0, 5.6)

# The stands from the deck over the façade and down the tiers to the pitch: (v from the stand front, z on the sides, z at the ends, colour).
STANDS = [
    (FACE_V, BASE_TOP, BASE_TOP, STRUCT),
    (FACE_V, 9.5, 9.5, GLASS),
    (FACE_V, 22.0, 22.0, ROOF),
    (FACE_V, FACE_TOP, FACE_TOP, STRUCT),
    (33.5, FACE_TOP, FACE_TOP, STRUCT),
    (33.5, FACE_TOP, 24.0, SEATS),
    (14.0, 14.5, 14.5, DARK),
    (14.0, 13.0, 13.0, STRUCT),
    (21.0, 13.0, 13.0, GLASS),
    (21.0, 9.5, 9.5, STRUCT),
    (20.0, 9.5, 9.5, SEATS),
    (1.0, 2.0, 2.0, STRUCT),
    (0.0, 2.0, 2.0, STRUCT),
    (0.0, 0.0, 0.0, STRUCT),
]
TIERS = [(STANDS[5], STANDS[6]), (STANDS[10], STANDS[11])]

# The roof's closed section: (v, z, barrel bulge or not, colour).
BULGE = 1.0
ROOF_SECTION = [
    (DEPTH, 32.5, 0, ROOF),
    (DEPTH, 34.0, 0, ROOF),
    (DEPTH - 3.0, 34.3, 1, ROOF),
    (11.0, 36.7, 1, ROOF),
    (8.0, 37.0, 0, ROOF),
    (8.0, 34.5, 0, ROOF),
]

TOWER = (8.0, 4.0, 3.5, FACE_TOP)
COLUMN_R, COLUMN_BACK = 1.8, 5.5
TRUSS_Z, TRUSS_H, TRUSS_W, TRUSS_RUN = 36.0, 9.0, 3.4, 6.0


def rect_at(rect, seg, t):
    cx, cy, hx, hy, r = rect
    if seg % 2 == 0:
        a, b, n = {
            0: ((cx - hx + r, cy + hy), (cx + hx - r, cy + hy), (0.0, 1.0)),
            2: ((cx + hx, cy + hy - r), (cx + hx, cy - hy + r), (1.0, 0.0)),
            4: ((cx + hx - r, cy - hy), (cx - hx + r, cy - hy), (0.0, -1.0)),
            6: ((cx - hx, cy - hy + r), (cx - hx, cy + hy - r), (-1.0, 0.0)),
        }[seg]
        return Vector(a).lerp(Vector(b), t), Vector(n)
    sx, sy, a0 = {1: (1, 1, 90.0), 3: (1, -1, 0.0), 5: (-1, -1, -90.0), 7: (-1, 1, 180.0)}[seg]
    a = math.radians(a0 - 90.0 * t)
    n = Vector((math.cos(a), math.sin(a)))
    return Vector((cx + sx * (hx - r), cy + sy * (hy - r))) + n * r, n


def blend(f):
    return tuple(i + (o - i) * f for i, o in zip(INNER, OUTER))


def seg_length(rect, seg):
    _, _, hx, hy, r = rect
    return (2 * (hx - r), math.pi * r / 2, 2 * (hy - r))[0 if seg % 4 == 0 else 1 if seg % 2 else 2]


# A closed path round a rounded rectangle, clockwise and facing out, for the kit's path helpers.
class Round:
    closed = True

    def __init__(self, rect):
        self.rect = rect
        self.ends = [0.0]
        for seg in range(8):
            self.ends.append(self.ends[-1] + seg_length(rect, seg))
        self.length = self.ends[-1]

    def at(self, u):
        u = min(max(u, 0.0), self.length)
        seg = next(i for i in range(8) if u <= self.ends[i + 1])
        span = self.ends[seg + 1] - self.ends[seg]
        return rect_at(self.rect, seg, (u - self.ends[seg]) / span if span else 0.0)

    def point(self, u, v=0.0):
        p, n = self.at(u)
        return tuple(p + n * v)


def stations(per_bay):
    return [(seg, k / (bays * per_bay)) for seg, bays in enumerate(BAYS) for k in range(bays * per_bay)]


# How far a station is toward a long side (1) from an end (0).
def side_weight(seg, t):
    if seg % 2 == 0:
        return 1.0 if seg in (2, 6) else 0.0
    s = math.sin(math.pi * t / 2) ** 2
    return s if seg in (1, 5) else 1.0 - s


def ground(st, v):
    i, _ = rect_at(INNER, *st)
    o, _ = rect_at(OUTER, *st)
    return i.lerp(o, v / DEPTH)


def outward(st):
    return (rect_at(OUTER, *st)[0] - rect_at(INNER, *st)[0]).normalized()


def lift(st, v, z):
    p = ground(st, v)
    return (p.x, p.y, z)


# Faces between rows of points round the ring, the section walked up the outside with the solid on its left.
def ring(sts, section, closed=False):
    m = len(sts)
    rows = [[lift(st, v, z) for st, z in zip(sts, zs)] for v, zs, _ in section]
    dirs = [outward(st) for st in sts]
    with kit.welded():
        for i in range(len(section) if closed else len(section) - 1):
            j1 = (i + 1) % len(section)
            dv = section[j1][0] - section[i][0]
            for j in range(m):
                k = (j + 1) % m
                quad = [rows[i][j], rows[i][k], rows[j1][k], rows[j1][j]]
                dz = (rows[j1][j][2] - rows[i][j][2] + rows[j1][k][2] - rows[i][k][2]) / 2
                n = (dirs[j] + dirs[k]).normalized()
                kit.face(quad, (n.x * dz, n.y * dz, -dv), section[i][2], smooth=True)


def stands():
    sts = stations(2)
    weights = [side_weight(*st) for st in sts]
    ring(sts, [(v, [ze + (zs - ze) * w for w in weights], c) for v, zs, ze, c in STANDS])


def base():
    width, sill, head = WINDOWS
    path = Round(blend(BASE_V / DEPTH))
    kit.openings(path, round(path.length / 6.0), 0.0, BASE_TOP, width, sill, head, STRUCT, GLASS, depth=0.6, back=1.5)


def roof():
    per = 6
    sts = stations(per)
    bulge = [BULGE * math.sin(math.pi * (k % per) / per) for k in range(len(sts))]
    section = [(v, [z + b * up for up in bulge], c) for v, z, b, c in ROOF_SECTION]
    ring(sts, section, closed=True)


# A raised stair band down a tier's rake at a station, `half` wide each side.
def aisle(st, lo, hi, half=0.55, lift_by=0.15, below=0.3):
    (v0, z0s, z0e, _), (v1, z1s, z1e, _) = lo, hi
    w = side_weight(*st)
    z0, z1 = z0e + (z0s - z0e) * w, z1e + (z1s - z1e) * w
    p0, p1 = ground(st, v0), ground(st, v1)
    d = (p1 - p0).normalized()
    side = Vector((-d.y, d.x)) * half
    top = [(*(p0 - side), z0 + lift_by), (*(p1 - side), z1 + lift_by), (*(p1 + side), z1 + lift_by), (*(p0 + side), z0 + lift_by)]
    bottom = [(x, y, z - lift_by - below) for x, y, z in top]
    rise = Vector((p1.x - p0.x, p1.y - p0.y, z1 - z0))
    normal = Vector((-d.x * (z1 - z0), -d.y * (z1 - z0), (p1 - p0).length)).normalized()
    with kit.welded():
        kit.face(top, normal, AISLE)
        for a, b in ((0, 1), (2, 3)):
            out = Vector(top[a][:2]) - Vector(top[3 - a][:2])
            kit.face([top[a], top[b], bottom[b], bottom[a]], (out.x, out.y, 0.0), AISLE)
        kit.face([top[0], top[3], bottom[3], bottom[0]], -rise, AISLE)
        kit.face([top[1], top[2], bottom[2], bottom[1]], rise, AISLE)


def aisles():
    for seg, bays in enumerate(BAYS):
        for k in range(bays):
            st = (seg, (k + 0.5) / bays)
            for lo, hi in TIERS:
                aisle(st, lo, hi)


def corners():
    half, back, out, top = TOWER
    columns = []
    for seg in (1, 3, 5, 7):
        p, n = ground((seg, 0.5), FACE_V), outward((seg, 0.5))
        with kit.frame(p.x, p.y, turn=math.degrees(math.atan2(n.x, n.y))):
            kit.box(-half, -back, 0.0, half, out, top, DARK)
        c = p - n * COLUMN_BACK
        kit.cylinder(COLUMN_R, 0.0, TRUSS_Z, STRUCT, c.x, c.y, segments=16)
        kit.cylinder(COLUMN_R * 0.6, TRUSS_Z, TRUSS_Z + TRUSS_H, TRUSS, c.x, c.y, segments=12)
        columns.append(c)
    return columns


def trusses(columns):
    tr, br, bl, tl = columns
    half = TRUSS_W / 2
    for a, b in ((tr, br), (bl, tl), (tl, tr), (br, bl)):
        d = (b - a).normalized() * TRUSS_RUN
        kit.truss(tuple(a - d), tuple(b + d), TRUSS_Z, TRUSS_Z + TRUSS_H, TRUSS_W, 1.2, TRUSS, panel=9.0, brace=1.0, webs=[(-half, -half + 0.7), (half - 0.7, half)])


base()
stands()
aisles()
roof()
trusses(corners())
kit.finish("fenerbahce_stadium")
