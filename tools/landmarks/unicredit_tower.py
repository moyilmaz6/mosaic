import itertools
import math

import kit

WALL, CORE_WALL, BAND, LOBBY, ROOF = "lead_pale", "glass_pale", "steel", "glass", "concrete"
SPIRE, CAGE = "steel", "glass"

PARK = ((53.12, -0.68), 70.37)
PIAZZA = ((58.94, -0.57), 46.96)
CORE = ((9.38, 29.06), 5.44)
PARK_TIPS = ((-6.40, -38.34), (-5.35, 38.37))
PIAZZA_TIPS = ((17.06, 21.0), (17.31, -22.0))
CORE_ENDS = ((4.71, 31.84), (11.61, 24.09))
CHAMFER = (-4.97, -34.48)
STEP = 2.0

ROOF_Z = 146.0
CROWN_Z, CROWN_DEPTH = 150.0, 12.0
CORE_Z = 162.0
LOBBY_Z, LOBBY_IN = 8.0, 1.5
BAND_H, GLASS_IN = 0.8, 0.3
FLOORS = 31
PITCH = (ROOF_Z - BAND_H - LOBBY_Z) / FLOORS

FINS, FIN_W = 12, 0.8
CAGE_R, FIN_R, CAGE_TOP = 4.2, 5.0, 177.0
SPIRE_PROFILE = [
    (CAGE_R, CORE_Z, CAGE),
    (CAGE_R, CAGE_TOP, SPIRE),
    (3.6, CAGE_TOP, SPIRE),
    (3.4, 187.0, SPIRE),
    (3.0, 187.0, SPIRE),
    (2.8, 197.0, SPIRE),
    (1.6, 197.0, SPIRE),
    (1.4, 226.0, SPIRE),
    (0.9, 226.0, SPIRE),
    (0.0, 231.0, SPIRE),
]


def angle(circle, p):
    (cx, cy), _ = circle
    return math.degrees(math.atan2(p[1] - cy, p[0] - cx))


def arc(circle, a0, a1, step=STEP):
    (cx, cy), r = circle
    n = max(2, math.ceil(abs(a1 - a0) * math.pi / 180 * r / step))
    return [
        (cx + r * math.cos(math.radians(a0 + (a1 - a0) * i / n)), cy + r * math.sin(math.radians(a0 + (a1 - a0) * i / n)))
        for i in range(n + 1)
    ]


def outline():
    a, b = (angle(PIAZZA, p) % 360 for p in PIAZZA_TIPS)
    piazza = arc(PIAZZA, a, b)
    a, b = (angle(PARK, p) % 360 for p in PARK_TIPS)
    park = arc(PARK, a, b)
    a, b = (angle(CORE, p) for p in CORE_ENDS)
    core = arc(CORE, a, b, step=1.0)
    clockwise = piazza + [CHAMFER] + park + core
    return clockwise[::-1], set(range(len(core) - 1))


def circle(c, segments=40):
    (cx, cy), r = c
    return [(cx + r * math.cos(2 * math.pi * i / segments), cy + r * math.sin(2 * math.pi * i / segments)) for i in range(segments)]


def distance(c, p):
    return math.hypot(p[0] - c[0][0], p[1] - c[0][1])


def crossing(c, p, q, r):
    lo, hi = 0.0, 1.0
    outside = distance(c, p) >= r
    for _ in range(40):
        t = (lo + hi) / 2
        m = (p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t)
        lo, hi = (t, hi) if (distance(c, m) >= r) == outside else (lo, t)
    return (p[0] + (q[0] - p[0]) * lo, p[1] + (q[1] - p[1]) * lo)


# The part of a CCW outline lying at least r from the circle's centre, closed by an arc of radius r; one piece only.
def beyond(points, c, r):
    n = len(points)
    far = [distance(c, p) >= r for p in points]
    start = next(i for i in range(n) if far[i] and not far[i - 1])
    kept = [crossing(c, points[start - 1], points[start], r)]
    i = start
    while far[i % n]:
        kept.append(points[i % n])
        i += 1
    kept.append(crossing(c, points[(i - 1) % n], points[i % n], r))
    a0, a1 = (angle(c, p) % 360 for p in (kept[-1], kept[0]))
    return kept + arc((c[0], r), a0, a1)[1:-1]


# A closed shell swept round a CCW outline: profile (v, z) walks up the outside, v outward from the outline; colours[i] paints step i, the wall colour `alt` on edges `alt_edges`.
def sweep(points, profile, colours, cap=None, alt=None, alt_edges=()):
    rings = {v: kit.offset(points, v) for v, _ in profile}
    assert sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1])) > 0, "outline must be counter-clockwise"
    n = len(points)
    normals = []
    for i in range(n):
        (ax, ay), (bx, by) = points[i], points[(i + 1) % n]
        length = math.hypot(bx - ax, by - ay)
        normals.append(((by - ay) / length, -(bx - ax) / length))
    for s, ((va, za), (vb, zb)) in enumerate(itertools.pairwise(profile)):
        lo, hi = rings[va], rings[vb]
        dv, dz = vb - va, zb - za
        for i in range(n):
            j = (i + 1) % n
            nx, ny = normals[i]
            quad = [(*lo[i], za), (*lo[j], za), (*hi[j], zb), (*hi[i], zb)]
            colour = alt if alt and colours[s] == WALL and i in alt_edges else colours[s]
            kit.face(quad, (nx * dz, ny * dz, -dv), colour, smooth=True)
    if cap:
        v, z = profile[-1]
        kit.face([(x, y, z) for x, y in rings[v]], (0, 0, 1), cap)


# A curtain wall from z0 at v0: a flush steel band at each of `bands`, glass set back between them; the last band ends at the top.
def banded(z0, bands, v0=-GLASS_IN, first=WALL):
    profile, colours, run = [(v0, z0)], [], first
    for zb in bands:
        profile += [(profile[-1][0], zb), (0.0, zb), (0.0, zb + BAND_H), (-GLASS_IN, zb + BAND_H)]
        colours += [run, BAND, BAND, BAND]
        run = WALL
    return profile[:-1], colours[:-1]


def body(points, core_edges):
    bands = [LOBBY_Z + k * PITCH for k in range(FLOORS + 1)]
    sweep(points, *banded(0.0, bands, -LOBBY_IN, LOBBY), cap=ROOF, alt=CORE_WALL, alt_edges=core_edges)


def crown(points):
    strip = beyond(points, PARK, PARK[1] - CROWN_DEPTH)
    sweep(strip, *banded(ROOF_Z, [CROWN_Z - BAND_H]), cap=ROOF)


def core():
    bands = []
    z = LOBBY_Z + (FLOORS + 1) * PITCH
    while z < CORE_Z - BAND_H - 1.5:
        bands.append(z)
        z += PITCH
    ring = circle(CORE)
    sweep(ring, *banded(ROOF_Z, bands + [CORE_Z - BAND_H]), cap=BAND, alt=CORE_WALL, alt_edges=range(len(ring)))


def spire():
    (cx, cy), _ = CORE
    kit.lathe(SPIRE_PROFILE, SPIRE, cx, cy, segments=32)
    for k in range(FINS):
        with kit.frame(cx, cy, turn=360 * k / FINS):
            kit.box(-FIN_W / 2, CAGE_R - 0.2, CORE_Z, FIN_W / 2, FIN_R, CAGE_TOP, SPIRE)


plan, core_edges = outline()
with kit.welded():
    body(plan, core_edges)
with kit.welded():
    crown(plan)
with kit.welded():
    core()
spire()

kit.finish("unicredit_tower")
