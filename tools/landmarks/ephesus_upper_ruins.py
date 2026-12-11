import math

import kit

MARBLE, MARBLE_SHADE = "marble", "marble_shade"
RUBBLE, RUBBLE_SHADE = "travertine", "travertine_shade"
FLOOR = "travertine_shade"
BRICK = "brick_ochre"
VOID = "void"
SLAB = 0.2
COLUMN_R = 0.5

# Frame north-up at the look's `at`; plans are our data's pieces and OpenStreetMap's walls, in metres.
TEMPLE = [(-110.7, -11.0), (-113.6, -24.0), (-134.6, -19.3), (-131.7, -6.3)]
TEMPLE_AT = (-122.65, -15.15, 13.0)
TERRACE_NW, TERRACE_NE, TERRACE_SE = (-145.0, 11.0), (-70.0, -11.0), (-82.0, -53.0)
CHAMBER_DEPTH, CHAMBER_BAY = 6.0, 5.0
NORTH_ROW = 40.0
FACADE_BAYS = 4

AQUEDUCT = [(55.1, -111.9), (50.6, -129.6), (11.0, -119.7), (15.4, -102.0)]
AQUEDUCT_AT = (33.05, -115.8, 14.0)
AQUEDUCT_HALF = (20.0, 8.7)

LUKE = [(202.4, -230.9), (200.1, -228.7), (199.0, -225.9), (198.7, -222.7), (199.4, -219.7), (201.1, -217.3), (203.4, -215.4),
        (206.3, -214.4), (209.2, -214.4), (212.0, -215.3), (214.4, -217.0), (216.2, -219.4), (217.1, -222.2), (217.0, -225.2),
        (215.9, -228.1), (213.9, -230.6), (211.3, -232.2), (208.3, -232.8), (205.1, -232.3)]
LUKE_AT = (208.0, -223.6)

LATRINES = [(-192.7, 237.7), (-197.0, 222.3), (-208.6, 235.1), (-206.8, 241.6)]

PLEASURE = [(-213.4, 307.4), (-201.5, 304.9), (-205.6, 287.0), (-192.3, 283.8), (-195.2, 269.2), (-186.2, 267.0), (-189.9, 246.6),
            (-228.4, 257.9), (-217.1, 303.4), (-214.4, 303.0)]
PLEASURE_WALLS = [
    [(-193.0, 263.0), (-188.0, 262.0)],
    [(-195.0, 269.0), (-196.0, 264.0)],
    [(-202.0, 259.0), (-189.0, 256.0)],
    [(-201.0, 265.0), (-196.0, 264.0)],
    [(-205.0, 272.0), (-207.0, 259.0)],
    [(-216.0, 266.0), (-214.0, 274.0), (-205.0, 272.0), (-195.0, 269.0)],
    [(-226.0, 263.0), (-216.0, 266.0)],
    [(-218.0, 296.0), (-204.0, 296.0)],
    [(-210.5, 288.5), (-210.5, 296.0)],
]
COURT_AT = (-209.5, 281.5, 14.0)
COURT_HALF = (5.5, 4.5)

TRIODOS = [(-257.2, 258.7), (-257.6, 252.1), (-264.4, 252.5), (-263.8, 259.2)]
TRIODOS_AT = (-260.75, 255.6, 3.4)


def floor(plan):
    kit.prism(plan, 0.0, SLAB, FLOOR)


def lerp(p, q, f):
    return (p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f)


def height(k, lo, hi):
    return lo + (hi - lo) * ((k * 7 + 3) % 5) / 4


# A wall broken along its path into pieces of about `piece` m with tops between lo and hi; every `gap`-th piece is fallen.
def broken(points, lo, hi, thick=1.0, seed=0, piece=3.5, gap=0, colour=RUBBLE, closed=False):
    path = list(points) + list(points[:1]) if closed else list(points)
    k = seed
    for p, q in zip(path, path[1:]):
        length = math.dist(p, q)
        count = max(1, round(length / piece))
        reach = thick / 2 / length
        for i in range(count):
            k += 1
            if gap and k % gap == 0:
                continue
            a = lerp(p, q, i / count - (reach if i == 0 else 0.0))
            b = lerp(p, q, (i + 1) / count + (reach if i == count - 1 else 0.0))
            kit.strip([a, b], -thick / 2, thick / 2, SLAB, height(k, lo, hi), colour)


def along(a, b, u, v=0.0):
    d = math.dist(a, b)
    ex, ey = (b[0] - a[0]) / d, (b[1] - a[1]) / d
    return (a[0] + ex * u - ey * v, a[1] + ey * u + ex * v)


def bearing(a, b):
    return math.degrees(math.atan2(b[0] - a[0], b[1] - a[1]))


def stump(x, y, h, full=False):
    if full:
        kit.column(x, y, SLAB, h, COLUMN_R, MARBLE, segments=10)
    else:
        kit.cylinder(COLUMN_R, SLAB, h, MARBLE, x, y, segments=10)


def block(x, y, w, d, h, turn, colour=MARBLE, z=SLAB):
    with kit.frame(x, y, turn=turn):
        kit.box(-w / 2, -d / 2, z, w / 2, d / 2, z + h, colour)


# Vaulted chambers under the terrace's edge a->b, inside to the right: an outer wall on the edge, an inner one CHAMBER_DEPTH in, cross walls.
def chambers(a, b, seed, arches=0):
    length = math.dist(a, b)
    floor([along(a, b, 0.0), along(a, b, length), along(a, b, length, -CHAMBER_DEPTH - 0.6), along(a, b, 0.0, -CHAMBER_DEPTH - 0.6)])
    front = 0.0
    if arches:
        front = arches * CHAMBER_BAY
        kit.openings(kit.Line(along(a, b, length - front), b), arches, SLAB, 5.2, 3.2, SLAB, 4.0, RUBBLE, VOID, depth=1.0, back=0.2, arch=True)
    broken([along(a, b, 0.0, -0.6), along(a, b, length - front, -0.6)], 2.2, 4.6, thick=1.2, seed=seed, gap=6)
    broken([along(a, b, 0.0, -CHAMBER_DEPTH), along(a, b, length, -CHAMBER_DEPTH)], 2.0, 3.6, thick=1.0, seed=seed + 2, gap=5)
    for k in range(int(length / CHAMBER_BAY) + 1):
        u = min(k * CHAMBER_BAY, length - 0.5)
        broken([along(a, b, u, -1.2), along(a, b, u, -CHAMBER_DEPTH + 0.5)], 1.8, 4.2, thick=0.9, seed=seed + k, piece=5.0)


# The re-erected trial of the terrace's two-storey front: two pillars on a pedestal, a lintel, the upper pillars.
def front_trial(x, y, turn):
    with kit.frame(x, y, turn=turn):
        kit.box(-2.4, -0.9, SLAB, 2.4, 0.9, 1.4, MARBLE, top=MARBLE_SHADE)
        for s in (-1, 1):
            kit.box(s * 1.4 - 0.5, -0.5, 1.4, s * 1.4 + 0.5, 0.5, 4.6, MARBLE)
            kit.box(s * 1.4 - 0.4, -0.4, 5.3, s * 1.4 + 0.4, 0.4, 7.3, MARBLE)
            kit.box(s * 1.4 - 0.55, -0.55, 7.3, s * 1.4 + 0.55, 0.55, 7.65, MARBLE)
        kit.box(-2.1, -0.6, 4.6, 2.1, 0.6, 5.3, MARBLE)


# Domitian's temple: the platform's rubble core where the six-stepped substructure stood, a marble step left on its east end; the terrace's chambers.
def domitian():
    floor(TEMPLE)
    with kit.frame(*TEMPLE_AT[:2], turn=TEMPLE_AT[2]):
        kit.box(-10.4, -6.3, SLAB, 10.4, 6.3, 0.9, RUBBLE, top=RUBBLE_SHADE)
        tops = [0.9 + height(k, 0.8, 1.6) for k in range(4)]
        for (x0, x1), top in zip(((-9.4, -4.8), (-4.8, -0.6), (-0.6, 4.2), (4.2, 8.6)), tops):
            kit.box(x0, -5.3, 0.9, x1, 5.3, top, RUBBLE)
        kit.box(8.6, -5.3, 0.9, 9.6, 5.3, 1.35, MARBLE)
        kit.box(9.6, -6.0, 0.6, 10.6, 6.0, 0.9, MARBLE)
        for k, x, y, turn in ((0, -7.0, 2.0, 10.0), (2, 1.5, -2.5, -25.0), (3, 6.0, 3.0, 40.0)):
            block(x, y, 1.6, 1.0, 0.8, turn, z=tops[k])
    north = math.dist(TERRACE_NW, TERRACE_NE)
    west = along(TERRACE_NW, TERRACE_NE, north - NORTH_ROW)
    chambers(west, TERRACE_NE, 1, arches=FACADE_BAYS)
    chambers(TERRACE_NE, TERRACE_SE, 4)
    floor([along(TERRACE_NW, TERRACE_NE, 0.0), west, along(TERRACE_NW, TERRACE_NE, north - NORTH_ROW, -1.6), along(TERRACE_NW, TERRACE_NE, 0.0, -1.6)])
    broken([along(TERRACE_NW, TERRACE_NE, 0.0, -0.6), along(TERRACE_NW, TERRACE_NE, north - NORTH_ROW, -0.6)], 1.8, 2.8, thick=1.2, seed=7, gap=4)
    x, y = along(TERRACE_NW, TERRACE_NE, north - 10.0, 2.4)
    floor([along(TERRACE_NW, TERRACE_NE, north - 13.0, 0.0), along(TERRACE_NW, TERRACE_NE, north - 7.0, 0.0),
           along(TERRACE_NW, TERRACE_NE, north - 7.0, 3.6), along(TERRACE_NW, TERRACE_NE, north - 13.0, 3.6)])
    front_trial(x, y, bearing(TERRACE_NW, TERRACE_NE) - 90.0)


# The "Aqueduct": a water building fed at the city's upper edge, its rubble back wall banded in brick, basins divided by low walls.
def aqueduct():
    floor(AQUEDUCT)
    hx, hy = AQUEDUCT_HALF
    with kit.frame(*AQUEDUCT_AT[:2], turn=AQUEDUCT_AT[2]):
        back = [(-hx, -hy + 0.6), (hx, -hy + 0.6)]
        broken(back, 2.8, 4.2, thick=1.2, seed=2)
        for z in (1.4, 2.5):
            kit.box(-hx + 0.05, -hy - 0.05, z, hx - 0.05, -hy + 1.25, z + 0.25, BRICK)
        broken([(-hx + 0.6, -hy + 1.2), (-hx + 0.6, hy - 0.6)], 2.2, 3.2, thick=1.2, seed=5)
        broken([(hx - 0.6, -hy + 1.2), (hx - 0.6, hy - 0.6)], 1.8, 3.0, thick=1.2, seed=3, gap=3)
        broken([(-hx + 1.2, hy - 0.6), (hx - 1.2, hy - 0.6)], 1.0, 1.6, thick=1.0, seed=1, gap=5)
        for x in (-7.0, 6.0):
            broken([(x, -hy + 1.2), (x, hy - 1.1)], 1.6, 2.4, thick=1.0, seed=round(x))
        for x, y, turn, h in ((-13.0, -4.5, 12.0, 3.4), (2.0, -5.0, -8.0, 2.9), (14.0, -4.0, 20.0, 2.4)):
            block(x, y, 3.0, 2.6, h, turn, RUBBLE)


def arc_wall(x, y, r0, r1, a0, a1, z0, z1, colour):
    steps = max(2, round((a1 - a0) / 8))
    angles = [math.radians(a0 + (a1 - a0) * i / steps) for i in range(steps + 1)]
    outer = [(x + r1 * math.sin(a), y + r1 * math.cos(a)) for a in angles]
    inner = [(x + r0 * math.sin(a), y + r0 * math.cos(a)) for a in reversed(angles)]
    kit.prism(outer + inner, z0, z1, colour)


# The so-called Tomb of St Luke: a round podium of marble blocks, its rubble drum broken, the church's square chamber inside, one stacked pier.
def luke():
    floor(LUKE)
    x, y = LUKE_AT
    kit.prism(kit.trace(kit.Polygon(8.9, 32, x=x, y=y)), SLAB, 0.7, MARBLE, cap=MARBLE_SHADE)
    for k, a0 in enumerate(range(-80, 250, 30)):
        top = height(k, 1.9, 3.0)
        arc_wall(x, y, 6.6, 8.4, a0, a0 + 30, 0.7, top, RUBBLE)
        if k % 3 != 1:
            arc_wall(x, y, 6.5, 8.6, a0 + 2, a0 + 28, top, top + 0.4, MARBLE)
    kit.prism([(x - 3.6, y - 3.4), (x + 3.4, y - 3.6), (x + 3.6, y + 3.4), (x - 3.4, y + 3.6)], 0.7, 1.0, RUBBLE_SHADE)
    broken([(x - 3.0, y - 3.0), (x + 3.0, y - 3.0), (x + 3.0, y + 3.0), (x - 3.0, y + 3.0)], 1.8, 2.6, thick=1.0, seed=3, piece=3.0, gap=4, closed=True)
    px, py = x + 7.5 * math.sin(math.radians(244)), y + 7.5 * math.cos(math.radians(244))
    kit.box(px - 0.75, py - 0.75, 0.7, px + 0.75, py + 0.75, 3.7, MARBLE)
    kit.box(px - 0.95, py - 0.95, 3.7, px + 0.95, py + 0.95, 4.3, MARBLE)
    for bx, by, turn in ((x - 4.6, y + 4.2, 20.0), (x + 4.8, y - 4.0, -15.0)):
        block(bx, by, 1.8, 1.0, 0.9, turn, z=0.7)


# The plan drawn in by d, each corner kept in the order given.
def inset(points, d):
    out = kit.offset(points, -d)
    return [min(out, key=lambda o: math.dist(o, p)) for p in points]


def centroid(points):
    return (sum(p[0] for p in points) / len(points), sum(p[1] for p in points) / len(points))


def scaled(points, f):
    cx, cy = centroid(points)
    return [(cx + (p[0] - cx) * f, cy + (p[1] - cy) * f) for p in points]


# The public latrines: walls standing to about 4 m on the street sides, marble seats along them, the open court with four column stumps.
def latrines():
    floor(LATRINES)
    ring = inset(LATRINES, 0.5)
    broken([ring[3], ring[0], ring[1]], 3.0, 4.4, thick=1.0, seed=1, piece=3.0)
    broken(ring[1:], 2.2, 3.4, thick=1.0, seed=4, piece=3.0, gap=4)
    seat = inset(LATRINES, 1.45)
    for p, q in zip(seat, seat[1:] + seat[:1]):
        kit.strip([p, q], -0.45, 0.45, SLAB, 0.75, MARBLE)
    court = scaled(LATRINES, 0.42)
    kit.prism(court, SLAB, 0.5, MARBLE, cap=MARBLE_SHADE)
    for k, (cx, cy) in enumerate(scaled(LATRINES, 0.52)):
        stump(cx, cy, (1.8, 2.6, 1.6, 2.2)[k])


# The so-called House of Pleasure: low walls of the peristyle house on OpenStreetMap's lines, its court with column stumps, two shafts standing.
def pleasure():
    floor(PLEASURE)
    broken(kit.offset(PLEASURE, -0.45), 1.6, 3.0, thick=0.9, seed=2, gap=5, closed=True)
    for k, wall in enumerate(PLEASURE_WALLS):
        broken(wall, 1.4, 2.6, thick=0.9, seed=k * 3, gap=4)
    hx, hy = COURT_HALF
    with kit.frame(*COURT_AT[:2], turn=COURT_AT[2]):
        kit.box(-hx - 0.6, -hy - 0.6, SLAB, hx + 0.6, hy + 0.6, 0.45, MARBLE, top=MARBLE_SHADE)
        posts = [(-hx, -hy), (0.0, -hy), (hx, -hy), (hx, 0.0), (hx, hy), (0.0, hy), (-hx, hy), (-hx, 0.0)]
        for k, (x, y) in enumerate(posts):
            if k in (2, 3):
                stump(x, y, 3.6, full=True)
            elif k != 6:
                stump(x, y, height(k, 1.6, 2.2))


# A square monument base on the Triodos, west of Hadrian's Gate: marble foot and cornice round a rubble core.
def triodos():
    floor(kit.offset(TRIODOS, 0.8))
    with kit.frame(*TRIODOS_AT[:2], turn=TRIODOS_AT[2]):
        kit.box(-3.5, -3.5, SLAB, 3.5, 3.5, 0.6, MARBLE, top=MARBLE_SHADE)
        kit.box(-3.0, -3.0, 0.6, 3.0, 3.0, 1.9, RUBBLE)
        kit.box(-3.25, -3.25, 1.9, 3.25, 3.25, 2.3, MARBLE)


domitian()
aqueduct()
luke()
latrines()
pleasure()
triodos()

kit.finish("ephesus_upper_ruins", cell=1.0)
