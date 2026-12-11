import itertools
import math

import kit

WALL, GLASS, ROOF, RED, WHITE = "marble", "glass", "concrete", "crimson", "marble"

STOREY = 5.0
SILL, LINTEL, MIN_GLASS = 1.3, 1.2, 1.8
PROUD, PARAPET, RIM = 0.7, 0.6, 0.4
PITCH, PIER, FACE = 3.0, 0.6, 0.65
STEP, PROBE, EPS = 0.5, 0.4, 1e-3

# The building's parts (OpenStreetMap relation 1558382: 58 parts, and the mast's cabin; the mast is built below), in the look's frame: (from, to, plan).
PARTS = [
    (0.0, 5.0, [(4.1, 1.9), (5.5, 1.9), (5.6, -2.3), (4.0, -2.3)]),
    (0.0, 5.0, [(4.1, 15.8), (5.6, 15.8), (5.5, 11.0), (4.1, 11.0)]),
    (0.0, 8.0, [(0.4, 11.0), (5.5, 11.0), (5.5, 1.9), (0.3, 2.0)]),
    (0.0, 15.0, [(-30.7, 97.9), (-19.4, 93.3), (-16.8, 99.3), (-28.1, 104.1)]),
    (0.0, 15.0, [(-30.7, 97.9), (-35.4, 99.9), (-39.9, 89.1), (-29.8, 84.9), (-28.8, 87.3), (-34.2, 89.6)]),
    (0.0, 15.0, [(-38.6, -89.1), (-26.1, -84.2), (-24.1, -89.4), (-36.6, -94.2)]),
    (0.0, 15.0, [(-38.6, -89.1), (-42.4, -90.5), (-48.1, -76.2), (-33.8, -72.3), (-32.6, -76.3), (-42.1, -79.9)]),
    (0.0, 15.0, [(-4.9, 140.8), (1.5, 132.8), (5.2, 135.8), (1.4, 140.4), (6.1, 144.3), (3.5, 147.5)]),
    (0.0, 15.0, [(-50.4, 45.8), (-53.8, 46.6), (-49.3, 63.3), (-38.4, 60.3), (-39.3, 57.7), (-47.0, 59.6)]),
    (0.0, 15.0, [(-51.7, 40.9), (-43.1, 38.9), (-42.0, 43.7), (-50.4, 45.8)]),
    (0.0, 15.0, [(-52.4, -32.4), (-58.1, -33.3), (-55.6, -48.7), (-41.3, -44.8), (-42.1, -41.8), (-50.1, -43.5)]),
    (0.0, 15.0, [(-53.8, -25.9), (-40.9, -23.1), (-39.4, -29.6), (-52.4, -32.4)]),
    (0.0, 15.0, [(-8.9, -137.5), (-0.6, -129.2), (3.0, -132.9), (-3.8, -139.8), (-2.0, -141.5), (-3.4, -143.0)]),
    (10.0, 15.0, [(-39.9, 89.1), (-49.3, 63.3), (-38.4, 60.3), (-34.8, 72.4), (-29.8, 84.9)]),
    (10.0, 15.0, [(-48.1, -76.2), (-55.6, -48.7), (-41.3, -44.8), (-33.8, -72.3)]),
    (0.0, 25.0, [(-41.8, 19.0), (-42.9, 11.8), (-43.5, -0.2), (-43.0, -6.6), (-20.2, -3.6), (-19.9, 12.2), (-19.0, 18.0)]),
    (0.0, 25.0, [(4.1, 15.8), (4.1, 11.0), (0.4, 11.0), (0.3, 2.0), (4.1, 1.9), (4.0, -2.3), (-5.1, -2.2), (-5.0, 15.8)]),
    (20.0, 25.0, [(-8.0, 82.7), (-15.8, 57.2), (-18.0, 46.3), (-14.0, 45.5), (-3.7, 81.0)]),
    (20.0, 25.0, [(-8.3, -69.3), (-18.3, -34.0), (-12.2, -32.6), (-2.2, -67.6)]),
    (0.0, 30.0, [(-28.8, 87.3), (-34.2, 89.6), (-31.8, 95.4), (-26.4, 93.2)]),
    (0.0, 30.0, [(-3.8, -139.8), (12.0, -123.7), (19.0, -130.8), (3.2, -146.7)]),
    (0.0, 30.0, [(-32.6, -76.3), (-42.1, -79.9), (-39.9, -85.8), (-30.3, -82.3)]),
    (0.0, 30.0, [(-41.1, 25.1), (-22.6, 23.5), (5.6, 19.7), (5.6, 15.8), (-5.0, 15.8), (-5.1, -2.2), (5.6, -2.3), (5.6, -6.5), (-7.4, -7.2), (-42.4, -12.3), (-43.0, -6.6), (-20.2, -3.6), (-19.9, 12.2), (-19.0, 18.0), (-41.8, 19.0)]),
    (0.0, 30.0, [(-41.4, 49.2), (-49.1, 51.1), (-47.0, 59.6), (-39.3, 57.7)]),
    (0.0, 30.0, [(-43.4, -35.2), (-51.4, -36.9), (-50.1, -43.5), (-42.1, -41.8)]),
    (0.0, 30.0, [(1.4, 140.4), (14.6, 124.4), (23.1, 131.6), (10.0, 147.6)]),
    (0.0, 30.0, [(11.8, -76.3), (-3.3, -81.3), (-0.2, -86.9), (-4.9, -88.9), (-2.2, -94.8), (4.0, -104.2), (8.7, -109.7), (11.6, -107.2), (15.3, -111.4), (27.1, -99.7), (23.9, -96.3), (26.6, -93.8), (17.5, -79.3), (14.5, -80.5)]),
    (0.0, 30.0, [(15.8, 88.7), (4.0, 93.6), (6.0, 97.1), (4.1, 98.1), (8.2, 106.6), (14.9, 114.4), (16.8, 113.0), (19.4, 116.1), (28.1, 106.0), (26.5, 104.0), (27.4, 103.3), (22.6, 97.0), (18.3, 89.9), (16.8, 90.6)]),
    (0.0, 30.0, [(26.1, 62.8), (33.9, 60.1), (36.2, 65.6), (28.4, 68.7)]),
    (0.0, 30.0, [(27.1, 40.2), (25.9, 34.9), (17.1, 36.8), (18.2, 42.1)]),
    (0.0, 30.0, [(27.3, -26.6), (25.7, -21.3), (17.1, -23.8), (18.7, -29.1)]),
    (0.0, 30.0, [(27.7, -53.9), (36.0, -51.0), (38.5, -58.1), (30.2, -61.0)]),
    (0.0, 30.0, [(50.8, 84.6), (40.7, 96.8), (47.5, 102.6), (57.7, 90.3)]),
    (0.0, 30.0, [(51.1, -82.9), (40.7, -92.9), (47.8, -100.1), (58.1, -90.2)]),
    (25.0, 30.0, [(18.2, 42.1), (27.1, 40.2), (33.9, 60.1), (26.1, 62.8)]),
    (25.0, 30.0, [(18.7, -29.1), (27.3, -26.6), (36.0, -51.0), (27.7, -53.9)]),
    (0.0, 35.0, [(-30.7, 97.9), (-31.8, 95.4), (-26.4, 93.2), (-28.8, 87.3), (-14.9, 81.6), (-11.4, 90.0)]),
    (0.0, 35.0, [(-38.6, -89.1), (-39.9, -85.8), (-30.3, -82.3), (-32.6, -76.3), (-20.7, -72.0), (-17.7, -81.1)]),
    (0.0, 35.0, [(-50.4, 45.8), (-49.1, 51.1), (-41.4, 49.2), (-39.3, 57.7), (-28.1, 54.9), (-31.6, 41.1)]),
    (0.0, 35.0, [(-52.4, -32.4), (-51.4, -36.9), (-43.4, -35.2), (-42.1, -41.8), (-28.9, -38.8), (-31.5, -27.9)]),
    (0.0, 35.0, [(20.9, 64.8), (26.1, 62.8), (28.4, 68.7), (36.2, 65.6), (37.9, 69.8), (24.9, 74.9)]),
    (0.0, 35.0, [(22.8, -55.7), (27.7, -53.9), (30.2, -61.0), (38.5, -58.1), (39.8, -62.0), (26.6, -66.6)]),
    (0.0, 35.0, [(24.7, -17.9), (25.7, -21.3), (17.1, -23.8), (18.7, -29.1), (14.9, -30.2), (12.6, -21.5)]),
    (0.0, 35.0, [(25.0, 30.6), (25.9, 34.9), (17.1, 36.8), (18.2, 42.1), (11.5, 43.5), (9.5, 34.0)]),
    (0.0, 35.0, [(37.4, -89.6), (47.8, -100.1), (38.9, -108.8), (36.0, -105.9), (22.2, -119.5), (26.2, -123.7), (19.0, -130.8), (7.4, -119.1)]),
    (0.0, 35.0, [(37.9, 94.5), (47.5, 102.6), (40.1, 111.3), (37.1, 108.8), (25.7, 122.3), (28.8, 124.9), (23.1, 131.6), (13.4, 123.4)]),
    (0.0, 40.0, [(-20.4, 34.6), (-0.8, 30.9), (-2.8, 21.1), (-22.6, 23.5)]),
    (0.0, 40.0, [(-23.0, -9.3), (-7.4, -7.2), (-5.8, -16.6), (-21.5, -20.4)]),
    (0.0, 45.0, [(-14.9, 81.6), (-7.9, 98.5), (28.3, 83.6), (20.9, 64.8), (8.3, 69.6), (10.6, 75.1), (2.4, 78.5), (5.4, 85.7), (-5.0, 90.0), (-9.4, 79.3)]),
    (0.0, 45.0, [(-20.7, -72.0), (-16.2, -85.6), (28.0, -71.0), (22.8, -55.7), (8.7, -60.4), (9.8, -63.7), (2.6, -66.1), (4.3, -71.5), (-6.4, -75.0), (-8.6, -68.0)]),
    (0.0, 50.0, [(2.6, -66.1), (-8.3, -69.3), (-6.4, -75.0), (4.3, -71.5)]),
    (0.0, 50.0, [(5.4, 85.7), (-5.0, 90.0), (-8.0, 82.7), (2.4, 78.5)]),
    (0.0, 55.0, [(-20.4, 34.6), (-32.1, 37.1), (-28.1, 54.9), (-16.7, 52.3)]),
    (0.0, 55.0, [(-21.5, -20.4), (-32.6, -23.0), (-28.9, -38.8), (-17.8, -36.1)]),
    (0.0, 55.0, [(10.2, -12.5), (14.9, -30.2), (-1.1, -34.4), (-5.8, -16.6)]),
    (0.0, 55.0, [(8.6, 29.0), (11.5, 43.5), (2.1, 45.4), (-0.8, 30.9)]),
    (0.0, 58.0, [(-18.3, -34.0), (-21.5, -20.4), (-5.8, -16.6), (-2.3, -30.2)]),
    (0.0, 63.0, [(-18.0, 46.3), (-20.4, 34.6), (-0.8, 30.9), (1.5, 42.3)]),
    (63.0, 68.0, [(-12.2, 42.2), (-13.6, 36.1), (-6.5, 34.6), (-5.2, 40.7)]),
]

MAST, MAST_TURN = (-9.5, 38.9), 10.7
MAST_FOOT, MAST_WAIST, MAST_TOP, MAST_TIP = 68.6, 71.0, 96.0, 108.0
MAST_SPREAD, MAST_HALF, DECK_HALF, DECK = 1.8, 1.15, 2.3, 0.6
MAST_LEVELS = [68.6, 71.0, 76.0, 81.0, 86.0, 91.0, 96.0]
ARMS = (101.0, 104.5)


def clockwise(points):
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))
    return points[::-1] if area > 0 else points


PLANS = [(z0, z1, clockwise(plan)) for z0, z1, plan in PARTS]


def inside(p, plan):
    x, y = p
    hit = False
    for (x1, y1), (x2, y2) in zip(plan[-1:] + plan[:-1], plan):
        if (y1 > y) != (y2 > y) and x < x1 + (y - y1) * (x2 - x1) / (y2 - y1):
            hit = not hit
    return hit


def covered(p, za, zb, me):
    return any(q is not me and q[0] <= za + 0.01 and q[1] >= zb - 0.01 and inside(p, q[2]) for q in PLANS)


# The stretches (u0, u1) of the edge a to b whose outside no other part covers from za to zb.
def runs(part, a, b, za, zb):
    length = math.dist(a, b)
    dx, dy = (b[0] - a[0]) / length, (b[1] - a[1]) / length

    def open_at(u):
        return not covered((a[0] + dx * u - dy * PROBE, a[1] + dy * u + dx * PROBE), za, zb, part)

    n = max(1, round(length / STEP))
    us = [(k + 0.5) * length / n for k in range(n)]
    flags = [open_at(u) for u in us]

    def edge(lo, hi):
        want = open_at(lo)
        for _ in range(8):
            mid = (lo + hi) / 2
            lo, hi = (mid, hi) if open_at(mid) == want else (lo, mid)
        return (lo + hi) / 2

    out, start = [], None
    for k, flag in enumerate(flags):
        if flag and start is None:
            start = 0.0 if k == 0 else edge(us[k - 1], us[k])
        if not flag and start is not None:
            out.append((start, edge(us[k - 1], us[k])))
            start = None
    if start is not None:
        out.append((start, length))
    return [(u0, u1) for u0, u1 in out if u1 - u0 > 0.3]


def edges(plan):
    return [(plan[i], plan[(i + 1) % len(plan)]) for i in range(len(plan))]


def exposure(part, za, zb):
    return [runs(part, a, b, za, zb) for a, b in edges(part[2])]


# The open stretches of a plan's edges joined round its corners into chains of plan points, and whether the whole ring is open.
def chains(plan, per):
    sides = edges(plan)
    if all(len(r) == 1 and r[0][0] < EPS and r[0][1] > math.dist(a, b) - EPS for r, (a, b) in zip(per, sides)):
        return [], True
    out, joined = [], False
    for (a, b), rs in zip(sides, per):
        length = math.dist(a, b)

        def at(u):
            return (a[0] + (b[0] - a[0]) * u / length, a[1] + (b[1] - a[1]) * u / length)

        reached = False
        for u0, u1 in rs:
            if joined and u0 < EPS:
                out[-1].append(at(u1))
            else:
                out.append([at(u0), at(u1)])
            joined = reached = u1 > length - EPS
        if not reached:
            joined = False
    first = per[0]
    if joined and len(out) > 1 and first and first[0][0] < EPS:
        out[0] = out.pop() + out[0][1:]
    return out, False


def ccw(points):
    return points[::-1]


def band(part, za, zb, inner):
    found, whole = chains(part[2], exposure(part, za, min(zb, part[1])))
    if whole:
        plan = ccw(part[2])
        ring = kit.offset(plan, -inner) if inner else plan
        outer = kit.offset(plan, PROUD)
        kit.loft([(za, ring), (za, outer), (zb, outer), (zb, ring)], WALL, smooth=False)
        return
    for chain in found:
        kit.strip(chain, -inner, PROUD, za, zb, WALL)


# Glass from sill to lintel in each storey; between them, the concrete bands.
def windows(z0, z1):
    out, f = [], z0
    while f + STOREY <= z1 + 0.01:
        out.append((f + SILL, f + STOREY - LINTEL))
        f += STOREY
    if z1 - LINTEL - (f + SILL) >= MIN_GLASS:
        out.append((f + SILL, z1 - LINTEL))
    return out


# The piers between the windows: on each edge, through every run of storeys whose band is open there.
def piers(part, glass):
    plan = part[2]
    per = [exposure(part, za, zb) for za, zb in glass]
    sides = edges(plan)
    for i, (a, b) in enumerate(sides):
        length = math.dist(a, b)
        before, after = sides[i - 1][0], sides[(i + 1) % len(sides)][1]
        convex = [cross(before, a, b) < 0, cross(a, b, after) < 0]
        count = max(1, round(length / PITCH))
        with kit.side(a, b):
            for k in range(count + 1):
                u = min(max(k * length / count, PIER / 2), length - PIER / 2)
                lo, hi = u - PIER / 2, u + PIER / 2
                if k == 0 and convex[0]:
                    lo -= FACE
                if k == count and convex[1]:
                    hi += FACE
                flags = [any(r0 - 0.1 <= u <= r1 + 0.1 for r0, r1 in band_runs[i]) for band_runs in per]
                for start, stop in streaks(flags):
                    za, zb = glass[start][0], glass[stop][1]
                    kit.face([(lo, FACE, za), (hi, FACE, za), (hi, FACE, zb), (lo, FACE, zb)], (0, 1, 0), WALL)
                    kit.face([(lo, 0.0, za), (lo, FACE, za), (lo, FACE, zb), (lo, 0.0, zb)], (-1, 0, 0), WALL)
                    kit.face([(hi, 0.0, za), (hi, FACE, za), (hi, FACE, zb), (hi, 0.0, zb)], (1, 0, 0), WALL)


def cross(a, b, c):
    return (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])


def streaks(flags):
    out, start = [], None
    for k, flag in enumerate(flags + [False]):
        if flag and start is None:
            start = k
        if not flag and start is not None:
            out.append((start, k - 1))
            start = None
    return out


def part(p):
    z0, z1, plan = p
    kit.prism(ccw(plan), z0, z1, GLASS, cap=ROOF, base=WALL)
    glass = windows(z0, z1)
    lines = [z0] + [z for w in glass for z in w] + [z1 + PARAPET]
    for za, zb in zip(lines[::2], lines[1::2]):
        band(p, za, zb, RIM if zb > z1 else 0.0)
    piers(p, glass)


def mast():
    def corners(z):
        h = MAST_HALF + (MAST_SPREAD - MAST_HALF) * max(0.0, MAST_WAIST - z) / (MAST_WAIST - MAST_FOOT)
        return [(-h, -h, z), (h, -h, z), (h, h, z), (-h, h, z)]

    with kit.frame(*MAST, turn=MAST_TURN):
        for k, (za, zb) in enumerate(itertools.pairwise(MAST_LEVELS)):
            colour = RED if k % 2 else WHITE
            lo, hi = corners(za), corners(zb)
            for i in range(4):
                j = (i + 1) % 4
                kit.bar(lo[i], hi[i], 0.3, colour, capped=False)
                kit.bar(lo[i], hi[j], 0.15, colour, capped=False)
                kit.bar(lo[j], hi[i], 0.15, colour, capped=False)
                kit.bar(hi[i], hi[j], 0.2, colour, capped=False)
        kit.box(-DECK_HALF, -DECK_HALF, MAST_TOP - DECK, DECK_HALF, DECK_HALF, MAST_TOP, RED)
        kit.cylinder(0.35, MAST_TOP, ARMS[0], WHITE, segments=6, top=0.28)
        kit.cylinder(0.28, ARMS[0], MAST_TIP, RED, segments=6, top=0.12)
        for z in ARMS:
            kit.bar((-1.6, 0.0, z), (1.6, 0.0, z), 0.12, RED)
            kit.bar((0.0, -1.6, z), (0.0, 1.6, z), 0.12, RED)


for p in PLANS:
    part(p)
mast()
kit.finish("derzhprom")
