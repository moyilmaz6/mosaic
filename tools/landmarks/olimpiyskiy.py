import bisect
import math

from mathutils import Vector

import kit

MEMBRANE, SKYLIGHT, STRUCTURE, DARK, BLUE, YELLOW = "marble", "marble", "concrete", "anthracite", "seat_blue", "seat_yellow"
FACADE, MAST, TRACK = "glass_pale", MEMBRANE, "seat_blue_deep"

# The roof's outer edge and the podium (OpenStreetMap way 4319883), in the look's frame.
OUTER = [
    (101.5, -70.4), (103.5, -63.0), (106.4, -52.3), (108.0, -33.7), (108.3, -24.4), (108.3, -17.9), (108.4, 23.9),
    (108.0, 35.6), (106.1, 54.2), (100.9, 72.2), (92.7, 89.0), (81.6, 104.1), (68.4, 117.2), (52.9, 127.8),
    (35.9, 135.5), (17.7, 140.2), (12.6, 140.6), (6.9, 141.0), (-1.2, 141.6), (-9.6, 140.8), (-19.5, 139.9),
    (-37.6, 134.9), (-47.4, 130.3), (-52.0, 128.1), (-58.2, 124.3), (-69.8, 116.2), (-83.0, 102.9), (-85.9, 98.8),
    (-89.2, 94.0), (-92.4, 89.4), (-101.7, 70.6), (-104.7, 59.8), (-106.0, 54.7), (-107.0, 48.1), (-107.6, 40.6),
    (-108.2, 33.9), (-108.2, -33.5), (-107.7, -40.8), (-106.3, -53.9), (-102.0, -68.9), (-100.1, -74.0),
    (-97.6, -79.1), (-92.9, -88.7), (-82.0, -103.9), (-68.6, -117.0), (-53.1, -127.5), (-36.1, -135.2),
    (-27.5, -137.4), (-17.9, -139.9), (0.7, -141.4), (14.3, -140.1), (19.4, -139.6), (37.4, -134.7), (53.1, -127.3),
    (69.6, -115.9), (82.8, -102.6), (93.5, -87.3),
]
# The stands' front, the running track's outer edge (way 166555280): straights at x0 +- half from y0 to y1, ends half ellipses `end` deep; and the grass (way 119390033).
TRACK_EDGE = (-0.6, 56.6, -41.7, 47.9, 52.8)
PITCH = [(-36.1, 56.8), (-35.7, -51.0), (35.4, -50.8), (35.1, 57.0)]

# The roof's opening, measured from the aerials: an ellipse round the track's centre.
OPENING = (52.0, 71.5, -0.5, 3.0)

MASTS = 80
ROWS = 8
SHRINK = 0.906
PER_BAY = 3

PODIUM, BAND_LO, BAND_HI, FACADE_IN = 10.0, 5.5, 9.0, 4.0
EAVE, CROWN_IN, SKIN, TRUSS = 33.5, 36.0, 1.2, 3.2
RING_Z, RING_DEPTH, RING_V, RING_W = 49.0, 1.4, -1.2, 1.6
MAST_V, MAST_R, MAST_TOP_R = -1.2, 0.8, 0.55
CABLE_T, CABLE_R = 0.3, 0.3
TENT, SWELL, LIGHT, LIGHT_RISE = 0.3, (0.5, 0.8), 0.2, 0.45
BANDS_Z, BAND = (15.5, 21.5, 27.5), 0.7
APRON, TRACK_Z = 3.5, 0.12

# The bowl from the podium's foot up the façade, under the roof and down the two tiers to the track: (fraction from the front to the outline, offset out, z, colour).
UPPER, LOWER = "upper", "lower"
BOWL = [
    (1.0, 0.0, 0.0, STRUCTURE),
    (1.0, 0.0, BAND_LO, DARK),
    (1.0, 0.0, BAND_HI, STRUCTURE),
    (1.0, 0.0, PODIUM, STRUCTURE),
    (1.0, -FACADE_IN, PODIUM, FACADE),
    *((1.0, -FACADE_IN, z + dz, c) for z in BANDS_Z for dz, c in ((0.0, STRUCTURE), (BAND, FACADE))),
    (1.0, -FACADE_IN, EAVE - SKIN, STRUCTURE),
    (0.88, 0.0, EAVE - SKIN, DARK),
    (0.88, 0.0, 30.5, UPPER),
    (0.52, 0.0, 16.0, STRUCTURE),
    (0.52, 0.0, 14.8, DARK),
    (0.52, 0.0, 11.8, STRUCTURE),
    (0.47, 0.0, 11.8, LOWER),
    (0.03, 0.0, 1.4, STRUCTURE),
    (0.0, 0.0, 1.4, STRUCTURE),
    (0.0, 0.0, 0.0, None),
]
# Share of yellow seats in each band of a tier, from its back to its front.
BANDS = {UPPER: [0.2, 0.3, 0.4, 0.5, 0.6], LOWER: [0.6, 0.7, 0.75, 0.8, 0.85]}


def clockwise(points):
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))
    return [Vector(p) for p in (points[::-1] if area > 0 else points)]


OUT = clockwise(OUTER)
EDGES = [0.0]
for a, b in zip(OUT, OUT[1:] + OUT[:1]):
    EDGES.append(EDGES[-1] + (b - a).length)
LENGTH = EDGES[-1]


def walk(s):
    s %= LENGTH
    i = min(bisect.bisect_right(EDGES, s) - 1, len(OUT) - 1)
    return OUT[i].lerp(OUT[(i + 1) % len(OUT)], (s - EDGES[i]) / (EDGES[i + 1] - EDGES[i]))


# Arc length along the outline where it crosses the axis at the north end, so mast 0 stands on the axis.
def north():
    for i, (a, b) in enumerate(zip(OUT, OUT[1:] + OUT[:1])):
        if a.y > 0 and (a.x <= 0.0 < b.x):
            return EDGES[i] + (b - a).length * (-a.x / (b.x - a.x))
    raise ValueError("the outline does not cross the axis")


START = north()


def track_edge(steps=400):
    x0, half, y0, y1, end = TRACK_EDGE
    north_end = [(x0 + half * math.sin(t), y1 + end * math.cos(t)) for t in (math.pi * (k / steps - 0.5) for k in range(steps + 1))]
    south_end = [(x0 + half * math.sin(t), y0 + end * math.cos(t)) for t in (math.pi * (k / steps + 0.5) for k in range(steps + 1))]
    east = [(x0 + half, y1 + (y0 - y1) * k / steps) for k in range(1, steps)]
    west = [(x0 - half, y0 + (y1 - y0) * k / steps) for k in range(1, steps)]
    return [Vector(p) for p in north_end + east + south_end + west]


FRONT = track_edge()


def outline(n):
    return [walk(START + LENGTH * k / n) for k in range(n)]


def nearest(polygon, p):
    best = None
    for a, b in zip(polygon, polygon[1:] + polygon[:1]):
        e = b - a
        q = a + e * max(0.0, min(1.0, (p - a).dot(e) / e.length_squared))
        if best is None or (q - p).length < (best - p).length:
            best = q
    return best


# Faces between closed rings of 3D points, each ring a row of the section walked up the outside with the solid on its left; `outward[j]` is station j's horizontal direction out, colour(i, j) paints the cell above row i.
def skin(rows, outward, colour, smooth=True):
    n = len(rows[0])
    with kit.welded():
        for i in range(len(rows) - 1):
            lo, hi = rows[i], rows[i + 1]
            for j in range(n):
                c = colour(i, j)
                if c is None:
                    continue
                k = (j + 1) % n
                u = (outward[j] + outward[k]).normalized()
                a, b = (lo[j] + lo[k]) / 2, (hi[j] + hi[k]) / 2
                dr, dz = (b - a).xy.dot(u), b.z - a.z
                kit.face([lo[j], lo[k], hi[k], hi[j]], (u.x * dz, u.y * dz, -dr), c, smooth)


def hashed(i, j):
    x = math.sin(i * 127.1 + j * 311.7) * 43758.5453
    return x - math.floor(x)


def bowl():
    outer = outline(MASTS * PER_BAY)
    inner = [nearest(FRONT, p) for p in outer]
    outward = [(o - i).normalized() for o, i in zip(outer, inner)]
    rows, paint = [], []
    for idx, (f, d, z, c) in enumerate(BOWL):
        nxt = BOWL[idx + 1] if idx + 1 < len(BOWL) else None
        bands = len(BANDS[c]) if c in BANDS else 1
        for b in range(bands):
            t = b / bands
            ff = f + (nxt[0] - f) * t if nxt else f
            dd = d + (nxt[1] - d) * t if nxt else d
            zz = z + (nxt[2] - z) * t if nxt else z
            rows.append([(i + (o - i) * ff + u * dd).to_3d() + Vector((0.0, 0.0, zz)) for o, i, u in zip(outer, inner, outward)])
            paint.append((c, BANDS[c][b] if c in BANDS else None))

    def colour(i, j):
        c, share = paint[i]
        if share is None:
            return c
        return YELLOW if hashed(i, j) < share else BLUE

    skin(rows, outward, colour)
    return outer, inner, outward


def track(inner, outward):
    centre = sum((Vector(p) for p in PITCH), Vector((0.0, 0.0))) / 4
    pitch = [Vector(p) for p in PITCH]
    edge = [i - u * APRON for i, u in zip(inner, outward)]

    def hit(p):
        d = (p - centre).normalized()
        best = None
        for a, b in zip(pitch, pitch[1:] + pitch[:1]):
            e = b - a
            den = d.x * e.y - d.y * e.x
            if abs(den) < 1e-12:
                continue
            w = a - centre
            s = (w.x * e.y - w.y * e.x) / den
            f = (w.x * d.y - w.y * d.x) / den
            if s > 0 and -1e-9 <= f <= 1 + 1e-9 and (best is None or s < best):
                best = s
        return centre + d * best

    def angle(p):
        return math.atan2(p.y - centre.y, p.x - centre.x)

    def up(p, z=TRACK_Z):
        return Vector((p.x, p.y, z))

    hole = [hit(p) for p in edge]
    corners = [(angle(c), c) for c in pitch]
    n = len(edge)
    with kit.welded():
        for j in range(n):
            k = (j + 1) % n
            kit.face([up(inner[j]), up(inner[k]), up(edge[k]), up(edge[j])], (0, 0, 1), STRUCTURE)
            a0, a1 = angle(hole[j]), angle(hole[k])
            span = (a0 - a1) % (2 * math.pi)
            span = span if span < math.pi else 0.0
            between = sorted((c for c in corners if 0 < (a0 - c[0]) % (2 * math.pi) < span), key=lambda c: (a0 - c[0]) % (2 * math.pi))
            ring = [hole[j], *(c for _, c in between), hole[k]]
            kit.face([up(edge[j]), up(edge[k]), *(up(p) for p in ring[::-1])], (0, 0, 1), TRACK)
    for a, b in zip(pitch, pitch[1:] + pitch[:1]):
        out = Vector((a.y - b.y, b.x - a.x)).normalized()
        out = out if out.dot(a - centre) < 0 else -out
        kit.face([up(a, 0.0), up(b, 0.0), up(b), up(a)], (out.x, out.y, 0.0), BLUE)


def roof_stations():
    a, b, x, y = OPENING
    hole = kit.Ellipse(a, b, x=x, y=y)
    n = MASTS * 2
    outer = outline(n)
    inner = [Vector(hole.point(hole.length * k / n)) for k in range(n)]
    return outer, inner


def rows_t():
    lengths = [SHRINK**i for i in range(ROWS)]
    total = sum(lengths)
    ts = [0.0]
    for length in lengths:
        ts.append(ts[-1] + length / total)
    return ts


def roof():
    outer, inner = roof_stations()
    n = len(outer)
    outward = [(o - i).normalized() for o, i in zip(outer, inner)]
    ts = rows_t()

    def base(t):
        return EAVE + (CROWN_IN - EAVE) * t

    def at(j, t):
        p = outer[j % n] + (inner[j % n] - outer[j % n]) * t
        return Vector((p.x, p.y, base(t)))

    with kit.welded():
        for bay in range(MASTS):
            j = 2 * bay
            for r in range(ROWS):
                t0, t1 = ts[r], ts[r + 1]
                tm = (t0 + t1) / 2
                loop = [at(j, t0), at(j + 1, t0), at(j + 2, t0), at(j + 2, tm), at(j + 2, t1), at(j + 1, t1), at(j, t1), at(j, tm)]
                centre = at(j + 1, tm)
                width = min((at(j + 2, tm) - at(j, tm)).length, (at(j + 1, t1) - at(j + 1, t0)).length)
                rise, light = TENT * width, LIGHT * width
                reach = sum(((q - centre).xy.length for q in loop), 0.0) / len(loop)
                top = centre + Vector((0.0, 0.0, rise))
                ring = [top + (q - centre).xy.to_3d() * (light / reach) for q in loop]
                swell = [centre + (q - centre).xy.to_3d() * (1.0 - SWELL[0]) + Vector((0.0, 0.0, SWELL[1] * rise)) for q in loop]
                inner_ring = [top + (q - centre).xy.to_3d() * (0.6 * light / reach) + Vector((0.0, 0.0, 0.75 * light * LIGHT_RISE)) for q in loop]
                apex = top + Vector((0.0, 0.0, light * LIGHT_RISE))
                for m in range(8):
                    k = (m + 1) % 8
                    kit.face([loop[m], loop[k], swell[k], swell[m]], (0, 0, 1), MEMBRANE, smooth=True)
                    kit.face([swell[m], swell[k], ring[k], ring[m]], (0, 0, 1), MEMBRANE, smooth=True)
                    kit.face([ring[m], ring[k], inner_ring[k], inner_ring[m]], (0, 0, 1), SKYLIGHT, smooth=True)
                    kit.face([inner_ring[m], inner_ring[k], apex], (0, 0, 1), SKYLIGHT, smooth=True)

    def ring_at(t, z):
        return [Vector((p.x, p.y, z)) for p in (o + (i - o) * t for o, i in zip(outer, inner))]

    shell = [ring_at(1.0, CROWN_IN), ring_at(1.0, CROWN_IN - SKIN), ring_at(0.0, EAVE - SKIN), ring_at(0.0, EAVE)]
    skin(shell, outward, lambda i, j: STRUCTURE)
    hang = [
        [p - u.to_3d() * 0.4 for p, u in zip(ring_at(1.0, CROWN_IN - SKIN), outward)],
        [p - u.to_3d() * 0.4 for p, u in zip(ring_at(1.0, CROWN_IN - SKIN - TRUSS), outward)],
        [p + u.to_3d() * 0.6 for p, u in zip(ring_at(1.0, CROWN_IN - SKIN - TRUSS), outward)],
        [p + u.to_3d() * 0.6 for p, u in zip(ring_at(1.0, CROWN_IN - SKIN), outward)],
    ]
    skin(hang, outward, lambda i, j: DARK, smooth=False)
    return outer, inner, outward, at


def masts(outer, outward, at):
    tops = []
    for m in range(MASTS):
        j = 2 * m
        p = outer[j] + outward[j] * MAST_V
        kit.cylinder(MAST_R, PODIUM, RING_Z - RING_DEPTH, MAST, p.x, p.y, segments=8, top=MAST_TOP_R)
        top = Vector((p.x, p.y, RING_Z - RING_DEPTH))
        kit.bar(top, at(j, CABLE_T), CABLE_R, MAST, capped=False)
        tops.append(top)
    lo = [p + u * (RING_V - RING_W / 2) for p, u in zip(outer, outward)]
    hi = [p + u * (RING_V + RING_W / 2) for p, u in zip(outer, outward)]
    rows = [
        [Vector((p.x, p.y, RING_Z - RING_DEPTH)) for p in lo],
        [Vector((p.x, p.y, RING_Z - RING_DEPTH)) for p in hi],
        [Vector((p.x, p.y, RING_Z)) for p in hi],
        [Vector((p.x, p.y, RING_Z)) for p in lo],
        [Vector((p.x, p.y, RING_Z - RING_DEPTH)) for p in lo],
    ]
    skin(rows, outward, lambda i, j: MAST, smooth=False)


_, front, out = bowl()
track(front, out)
outer, inner, outward, at = roof()
masts(outer, outward, at)
kit.finish("olimpiyskiy")
