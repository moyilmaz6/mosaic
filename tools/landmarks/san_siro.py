import itertools
import math

from mathutils import Vector

import kit

CONCRETE, DARK, RED, SEATS, PANEL, FASCIA = "concrete", "anthracite", "girder_red", "seat_blue", "glass_light", "steel"

X0, X1, Y0, Y1 = -24.0, 50.0, -60.0, 64.0

# Offsets (west, east, south, north) of each tier's outer edge from the pitch's edge.
PITCH = (0.0, 0.0, 0.0, 0.0)
TIER1 = (24.0, 22.0, 21.3, 21.2)
TIER2 = (47.5, 43.7, 43.0, 42.0)
TIER3 = (71.0, 71.0, 64.8, 64.0)
GAP = (39.0, 61.0)

CORNERS = {
    "NE": (X1, Y1, 1, 1),
    "SE": (X1, Y0, 1, -1),
    "SW": (X0, Y0, -1, -1),
    "NW": (X0, Y1, -1, 1),
}
PHI = [0.0, 6.5, 13.0, 19.5, 26.0, 32.5, 39.0, 44.5, 50.0, 55.5, 61.0, 66.8, 72.6, 78.4, 84.2, 90.0]

R_TOWER, R_CORE = 10.3, 6.8
BAND, PITCH_TURN, TURN_STEPS = 1.4, 2.5, 24
CORNER_TOWERS = [(-62.1, 104.2), (89.2, 104.4), (90.5, -103.1), (-60.1, -103.5)]
SIDE_TOWERS = [(-87.9, 53.1), (-87.6, -1.7), (-87.2, -56.8), (-17.2, 119.1), (40.9, 119.3), (-15.4, -119.1), (43.4, -118.6)]
CORNER_TOP, SIDE_TOP, RAMP_TOP = 68.0, 30.5, 28.0
TOWER_NW, TOWER_NE, TOWER_SE, TOWER_SW = CORNER_TOWERS


# Points on a corner tower's circle from angle a0 down to a1 (degrees anticlockwise from east), at most 15 degrees apart.
def notch(centre, a0, a1):
    n = math.ceil((a0 - a1) / 15.0)
    angles = [math.radians(a0 + (a1 - a0) * i / n) for i in range(n + 1)]
    return [(centre[0] + R_TOWER * math.cos(t), centre[1] + R_TOWER * math.sin(t)) for t in angles]


ROOF_LOW, ROOF_TOP = 52.0, 55.0
NORTH, SOUTH = 129.5, -125.3
WEST_ROOF = [
    (-98.5, -101.0), *notch(TOWER_SW, 166.0, -76.2), (-57.6, -119.2), (-31.0, SOUTH), (X0, SOUTH), (X0, Y0), (X0, Y1),
    (X0, NORTH), (-59.7, NORTH), *notch(TOWER_NW, 76.0, -165.4), (-98.5, 101.5),
]
EAST_ROOF = [
    (X1, SOUTH), (88.4, -119.5), *notch(TOWER_SE, -101.8, -325.4), *notch(TOWER_NE, -27.6, -250.1), (86.0, NORTH),
    (X1, NORTH), (X1, Y1), (X1, Y0),
]

RIB, RIB_STEP = 0.6, 7.5
FRAME_LOW, FRAME_TOP = 56.0, 65.0
HORN = 45.0
TRUSSES = [
    ((-23.6, SOUTH), (-25.5, NORTH)),
    ((51.8, SOUTH), (49.8, NORTH)),
    ((14.1, SOUTH), (13.6, Y0 - 0.5)),
    ((12.7, Y1 + 0.5), (12.3, NORTH)),
    ((-98.5, 64.2), (98.6, 65.2)),
    ((-98.5, -61.1), (99.0, -60.3)),
    ((-98.5, 22.6), (-24.6, 22.9)),
    ((50.8, 23.1), (98.8, 23.3)),
    ((-98.5, -19.0), (-24.4, -18.8)),
    ((50.9, -18.5), (99.0, -18.4)),
]


def stations():
    out = [("NW", p) for p in PHI]
    out += [("N", X0 + (X1 - X0) * i / 10) for i in range(1, 10)]
    out += [("NE", p) for p in PHI[::-1]]
    out += [("E", Y1 + (Y0 - Y1) * i / 16) for i in range(1, 16)]
    out += [("SE", p) for p in PHI]
    out += [("S", X1 + (X0 - X1) * i / 10) for i in range(1, 10)]
    out += [("SW", p) for p in PHI[::-1]]
    out += [("W", Y0 + (Y1 - Y0) * i / 16) for i in range(1, 16)]
    return out


LOOP = stations()


def point(off, st):
    w, e, s, n = off
    kind, v = st
    if kind == "N":
        return Vector((v, Y1 + n))
    if kind == "S":
        return Vector((v, Y0 - s))
    if kind == "E":
        return Vector((X1 + e, v))
    if kind == "W":
        return Vector((X0 - w, v))
    cx, cy, sx, sy = CORNERS[kind]
    rx = e if sx > 0 else w
    ry = n if sy > 0 else s
    phi = math.radians(v)
    return Vector((cx + sx * rx * math.cos(phi), cy + sy * ry * math.sin(phi)))


def radial(st):
    return (point((10.0,) * 4, st) - point(PITCH, st)).normalized()


def at(entry, st):
    base, delta, z = entry[:3]
    p = point(tuple(v + delta for v in base), st)
    return (p.x, p.y, z)


def unique(points):
    out = []
    for p in points:
        if all((Vector(p) - Vector(q)).length > 1e-4 for q in out):
            out.append(p)
    return out


# Sweeps a section of (offsets, delta, z, colour) points round stations; colour i paints the band from point i to i + 1.
def sweep(profile, path, loop=True, ring=False):
    n, m = len(profile), len(path)
    with kit.welded():
        for i in range(n if ring else n - 1):
            a, b = profile[i], profile[(i + 1) % n]
            for j in range(m if loop else m - 1):
                s0, s1 = path[j], path[(j + 1) % m]
                quad = unique([at(a, s0), at(a, s1), at(b, s1), at(b, s0)])
                if len(quad) < 3:
                    continue
                r = (radial(s0) + radial(s1)).normalized()
                lo = (Vector(at(a, s0)) + Vector(at(a, s1))) / 2
                hi = (Vector(at(b, s0)) + Vector(at(b, s1))) / 2
                dd, dz = (hi - lo).xy.dot(r), hi.z - lo.z
                kit.face(quad, (-dz * r.x, -dz * r.y, dd), a[3], smooth=True)
        if not loop:
            for st, nxt in ((path[0], path[1]), (path[-1], path[-2])):
                t = point(TIER2, st) - point(TIER2, nxt)
                kit.face([at(p, st) for p in profile], (t.x, t.y, 0.0), profile[0][3])


BOWL = [
    (PITCH, 0.0, 0.0, CONCRETE),
    (PITCH, 0.0, 2.5, CONCRETE),
    (PITCH, 2.0, 2.5, SEATS),
    (TIER1, -4.0, 14.0, CONCRETE),
    (TIER1, -4.0, 15.0, CONCRETE),
    (TIER1, -7.0, 15.0, CONCRETE),
    (TIER1, -7.0, 18.0, CONCRETE),
    (TIER1, -6.0, 18.0, SEATS),
    (TIER2, -5.0, 30.0, CONCRETE),
    (TIER2, -5.0, 31.0, CONCRETE),
    (TIER2, -2.5, 31.0, DARK),
    (TIER2, -2.5, 0.0, DARK),
]

UPPER = [
    (TIER2, -6.0, 29.0, CONCRETE),
    (TIER2, -6.0, 34.5, CONCRETE),
    (TIER2, -5.0, 34.5, SEATS),
    (TIER3, -3.0, 47.0, CONCRETE),
    (TIER3, -3.0, 48.0, CONCRETE),
    (TIER3, 0.0, 48.0, CONCRETE),
    (TIER3, 0.0, 43.0, DARK),
    (TIER3, -2.0, 36.0, CONCRETE),
    (TIER3, -2.0, 30.0, CONCRETE),
]


def arcs():
    lo, hi = GAP
    west = [("SW", p) for p in PHI if p <= lo][::-1] + [s for s in LOOP if s[0] == "W"] + [("NW", p) for p in PHI if p <= lo]
    north = [("NW", p) for p in PHI if p >= hi] + [s for s in LOOP if s[0] == "N"] + [("NE", p) for p in PHI[::-1] if p >= hi]
    south = [("SE", p) for p in PHI if p >= hi] + [s for s in LOOP if s[0] == "S"] + [("SW", p) for p in PHI[::-1] if p >= hi]
    return west, north, south


# The raking beams under the third tier, standing below its soffit at each station.
def rakers(arc, depth=1.4, width=0.8):
    for st in arc[1:-1]:
        lo, hi = point(tuple(v - 2.0 for v in TIER3), st), point(TIER3, st)
        length = (hi - lo).length
        with kit.frame(lo.x, lo.y, turn=bearing(lo, hi)):
            kit.prism([(0.0, 36.0), (length, 43.0), (length, 43.0 - depth), (0.0, 36.0 - depth)], -width / 2, width / 2, CONCRETE, axis="x")


def bowl():
    sweep(BOWL, LOOP)
    for arc in arcs():
        sweep(UPPER, arc, loop=False, ring=True)
        rakers(arc)


def interpolate(path, cuts):
    out = []
    for (u0, p0, q0), (u1, p1, q1) in itertools.pairwise(path):
        out.append((u0, p0, q0))
        for c in cuts:
            if u0 < c < u1:
                t = (c - u0) / (u1 - u0)
                out.append((c, p0.lerp(p1, t), q0.lerp(q1, t)))
    return out


# The 1955 ramps: bands zig-zagging up and down the second tier's outer wall, proud of it.
def ramps(count=6, gap=4.0, base=1.0, rise=5.0, height=1.4, proud=2.5, run=55.0):
    stops = LOOP + LOOP[:1]
    path, u = [], 0.0
    for k, st in enumerate(stops):
        outer = point(TIER2, st)
        inner = point(tuple(v - proud for v in TIER2), st)
        if k:
            u += (outer - path[-1][1]).length
        path.append((u, outer, inner))
    halves = 2 * max(1, round(u / run / 2))
    span = u / halves
    path = interpolate(path, [span * k for k in range(1, halves)])

    def lift(v):
        f = (v / span) % 2.0
        return rise * (f if f <= 1.0 else 2.0 - f)

    for k in range(count):
        z0 = base + gap * k
        with kit.welded():
            for (u0, p0, q0), (u1, p1, q1) in itertools.pairwise(path):
                a, b = z0 + lift(u0), z0 + lift(u1)
                d = p1 - p0
                out = (-d.y, d.x, 0.0)
                kit.face([(*p0, a), (*p1, b), (*p1, b + height), (*p0, a + height)], out, CONCRETE, smooth=True)
                kit.face([(*p0, a + height), (*p1, b + height), (*q1, b + height), (*q0, a + height)], (0, 0, 1), CONCRETE)
                kit.face([(*p0, a), (*p1, b), (*q1, b), (*q0, a)], (0, 0, -1), CONCRETE)


def helix(x, y, z0, z1):
    turns = (z1 - z0 - BAND) / PITCH_TURN
    steps = max(1, round(turns * TURN_STEPS))
    rings = []
    for i in range(steps + 1):
        t = 2 * math.pi * i / TURN_STEPS
        z = z0 + (z1 - z0 - BAND) * i / steps
        c, s = math.cos(t), math.sin(t)
        rings.append(
            [(x + r * c, y + r * s, z + h) for r, h in ((R_CORE - 0.2, 0.0), (R_TOWER, 0.0), (R_TOWER, BAND), (R_CORE - 0.2, BAND))]
        )
    with kit.welded():
        for i, (lo, hi) in enumerate(itertools.pairwise(rings)):
            t = 2 * math.pi * (i + 0.5) / TURN_STEPS
            out = (math.cos(t), math.sin(t), 0.0)
            kit.face([lo[1], hi[1], hi[2], lo[2]], out, CONCRETE, smooth=True)
            kit.face([lo[2], hi[2], hi[3], lo[3]], (0, 0, 1), DARK, smooth=True)
            kit.face([lo[0], hi[0], hi[1], lo[1]], (0, 0, -1), CONCRETE, smooth=True)
    for ring, nxt in ((rings[0], rings[1]), (rings[-1], rings[-2])):
        kit.face(ring, tuple(Vector(ring[1]) - Vector(nxt[1])), CONCRETE)


def tower(x, y, top):
    kit.cylinder(R_CORE, 0.0, RAMP_TOP + BAND, DARK, x, y, segments=TURN_STEPS)
    helix(x, y, 0.5, RAMP_TOP + BAND)
    kit.lathe([(R_TOWER, RAMP_TOP + BAND), (R_TOWER, top), (0.0, top)], CONCRETE, x, y, segments=32)


def outline():
    w, e = WEST_ROOF.index((X0, SOUTH)), EAST_ROOF.index((X1, NORTH))
    return WEST_ROOF[: w + 1] + EAST_ROOF[: e + 1] + WEST_ROOF[WEST_ROOF.index((X0, NORTH)) :]


# The spans of the line where coordinate `axis` (0 x, 1 y) equals c that lie inside the ring.
def spans(ring, axis, c):
    cuts = []
    for a, b in zip(ring, ring[1:] + ring[:1]):
        if (a[axis] > c) != (b[axis] > c):
            t = (c - a[axis]) / (b[axis] - a[axis])
            cuts.append(a[1 - axis] + t * (b[1 - axis] - a[1 - axis]))
    cuts.sort()
    return list(zip(cuts[::2], cuts[1::2]))


# Seams between the roof's panels, running out from the opening to the roof's edge.
def seams():
    ring = outline()
    z0, z1 = ROOF_TOP - 0.1, ROOF_TOP + 0.4
    y = SOUTH + RIB_STEP / 2
    while y < NORTH:
        for a, b in spans(ring, 1, y):
            for lo, hi in ((a, min(b, X0)), (max(a, X1), b)):
                if hi - lo > 1.0:
                    kit.box(lo, y - RIB / 2, z0, hi, y + RIB / 2, z1, FASCIA)
        y += RIB_STEP
    x = X0 + (X1 - X0) / 20
    while x < X1:
        for a, b in spans(ring, 0, x):
            for lo, hi in ((a, min(b, Y0)), (max(a, Y1), b)):
                if hi - lo > 1.0:
                    kit.box(x - RIB / 2, lo, z0, x + RIB / 2, hi, z1, FASCIA)
        x += (X1 - X0) / 10


def roof():
    edge = outline()
    hole = [(X0, Y0), (X1, Y0), (X1, Y1), (X0, Y1)]
    pieces = [WEST_ROOF, EAST_ROOF, [(X0, Y1), (X1, Y1), (X1, NORTH), (X0, NORTH)], [(X0, SOUTH), (X1, SOUTH), (X1, Y0), (X0, Y0)]]
    with kit.welded():
        for piece in pieces:
            kit.face([(x, y, ROOF_TOP) for x, y in piece], (0, 0, 1), PANEL)
            kit.face([(x, y, ROOF_LOW) for x, y in piece], (0, 0, -1), DARK)
        for ring, sign, colour in ((edge, 1, FASCIA), (hole, -1, FASCIA)):
            area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(ring, ring[1:] + ring[:1]))
            for (ax, ay), (bx, by) in zip(ring, ring[1:] + ring[:1]):
                out = (by - ay, -(bx - ax), 0.0)
                out = tuple(c * sign * (1 if area > 0 else -1) for c in out)
                kit.face([(ax, ay, ROOF_LOW), (bx, by, ROOF_LOW), (bx, by, ROOF_TOP), (ax, ay, ROOF_TOP)], out, colour)


def bearing(a, b):
    return math.degrees(math.atan2(b[0] - a[0], b[1] - a[1]))


# A Warren truss from a to b: chords `chord` deep, the bottom climbing rise0 and the top rise1 over its length, diagonals in `planes` (x ranges across its width).
def truss(a, b, z0, z1, width, chord, planes, bar, panel, rise0=0.0, rise1=0.0):
    length = (Vector(b) - Vector(a)).length
    w = width / 2

    def low(y):
        return z0 + rise0 * y / length

    def high(y):
        return z1 + rise1 * y / length

    with kit.frame(a[0], a[1], turn=bearing(a, b)):
        kit.prism([(0.0, z0), (length, low(length)), (length, low(length) + chord), (0.0, z0 + chord)], -w, w, RED, axis="x")
        kit.prism([(0.0, z1 - chord), (length, high(length) - chord), (length, high(length)), (0.0, z1)], -w, w, RED, axis="x")
        n = max(1, round(length / panel))
        step = length / n
        for i in range(n):
            y0, y1 = i * step, (i + 1) * step
            if i % 2:
                y0, y1 = y1, y0
            zb, zt = low(y0) + chord / 2, high(y1) - chord / 2
            for xa, xb in planes:
                kit.prism([(y0 - bar / 2, zb), (y0 + bar / 2, zb), (y1 + bar / 2, zt), (y1 - bar / 2, zt)], xa, xb, RED, axis="x")


def horn(a, toward, length, chord=2.0):
    rise = 9.0 * length / HORN
    run, lift = length + 3.0, rise * 1.2 * (length + 3.0) / length
    tip = Vector(a) + (Vector(toward) - Vector(a)).normalized() * run
    truss(a, tip, FRAME_LOW, FRAME_TOP, 5.0, chord, [(-2.5, -1.7), (1.7, 2.5)], 1.0, 9.0, lift, rise)
    post = [(y, FRAME_LOW + lift * y / run) for y in (run, run - chord)] + [(y, FRAME_TOP + rise * y / run) for y in (run - chord, run)]
    with kit.frame(a[0], a[1], turn=bearing(a, toward)):
        kit.prism(post, -2.5, 2.5, RED, axis="x")


def frame():
    nw, ne, se, sw = CORNER_TOWERS
    for a, b in ((sw, nw), (se, ne), (nw, ne), (sw, se)):
        truss(a, b, FRAME_LOW, FRAME_TOP, 5.0, 2.0, [(-2.5, -1.7), (1.7, 2.5)], 1.0, 9.0)
    for a, b, length in ((nw, sw, HORN), (sw, nw, HORN), (ne, se, HORN), (se, ne, HORN), (nw, ne, HORN), (sw, se, HORN), (ne, nw, 8.5), (se, sw, 8.5)):
        horn(a, (2 * a[0] - b[0], 2 * a[1] - b[1]), length)
    for a, b in TRUSSES:
        truss(a, b, ROOF_TOP - 0.5, FRAME_TOP, 1.4, 1.2, [(-0.6, 0.6)], 0.8, 10.0)


bowl()
ramps()
for x, y in CORNER_TOWERS:
    tower(x, y, CORNER_TOP)
for x, y in SIDE_TOWERS:
    tower(x, y, SIDE_TOP)
roof()
seams()
frame()

kit.finish("san_siro")
