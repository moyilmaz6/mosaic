import math

import kit

PLINTH = 8.0
BATTER = 1.2
LEDGE = 0.1

OUTLINE = [
    (-12.6, -107.2),
    (-3.3, -95.7),
    (17.2, -102.8),
    (23.3, -98.3),
    (26.8, -83.8),
    (22.4, -82.0),
    (19.8, -66.2),
    (27.1, -34.6),
    (25.6, -26.0),
    (24.0, -15.0),
    (17.6, -7.9),
    (11.3, 9.5),
    (7.8, 27.7),
    (6.9, 70.3),
    (1.4, 98.8),
    (0.3, 106.8),
    (-22.3, 107.4),
    (-22.6, 82.8),
    (-10.1, 81.4),
    (-19.9, 55.9),
    (-19.2, 29.3),
    (-24.8, 29.5),
    (-27.4, 2.4),
    (-28.0, -51.7),
    (-25.0, -73.9),
    (-13.7, -84.3),
    (-17.6, -89.5),
    (-24.2, -98.7),
]
GATE_FACE = (24, 25)
ARCADE_FACE = (22, 23)
BATTERY_FACE = (16, 17)

TOWER = (-13.5, -98.5)


def area(points):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))


# A plan polygon as CCW (x, y, outer) corners: outer marks the edge from that corner as part of the castle's outline.
def polygon(points):
    poly = [(x, y, True) for x, y in points]
    return poly if area(points) > 0 else poly[::-1]


def plan(poly):
    return [(x, y) for x, y, _ in poly]


def clip(poly, nx, ny, d):
    out = []
    for i, p in enumerate(poly):
        q = poly[(i + 1) % len(poly)]
        dp, dq = nx * p[0] + ny * p[1] - d, nx * q[0] + ny * q[1] - d
        if dp <= 0:
            out.append(p)
        if (dp <= 0) != (dq <= 0):
            t = dp / (dp - dq)
            out.append((p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1]), dp > 0 and p[2]))
    return [p for i, p in enumerate(out) if math.dist(p[:2], out[i - 1][:2]) > 0.05]


def band(poly, y0, y1):
    return clip(clip(poly, 0.0, -1.0, -y0), 0.0, 1.0, y1)


def strip(poly, x0, x1):
    return clip(clip(poly, -1.0, 0.0, -x0), 1.0, 0.0, x1)


def edges(poly):
    for i, (ax, ay, outer) in enumerate(poly):
        bx, by, _ = poly[(i + 1) % len(poly)]
        length = math.hypot(bx - ax, by - ay)
        yield (ax, ay), (bx, by), outer, ((by - ay) / length, (ax - bx) / length), length


def seaward(normal):
    return normal[0] > -0.6


# The polygon drawn in by d along its outer edges that face the sea (all outer edges with everywhere=True).
def inset(poly, d, everywhere=False):
    lines = []
    for a, _, outer, n, _ in edges(poly):
        k = d if outer and (everywhere or seaward(n)) else 0.0
        lines.append(((a[0] - n[0] * k, a[1] - n[1] * k), (n[1], -n[0])))
    out = []
    for i, (x, y, outer) in enumerate(poly):
        (p, u), (q, v) = lines[i - 1], lines[i]
        det = u[0] * v[1] - u[1] * v[0]
        if abs(det) < 1e-9:
            out.append((q[0], q[1], outer))
            continue
        t = ((q[0] - p[0]) * v[1] - (q[1] - p[1]) * v[0]) / det
        out.append((p[0] + u[0] * t, p[1] + u[1] * t, outer))
    return out


def block(poly, z0, z1, rim=1.2):
    kit.prism(plan(poly), z0, z1, "ochre", cap="travertine")
    if rim:
        kit.wall(kit.Loop(plan(poly)), z1, z1 + rim, 0.6, "ochre")


# Rows of small arched windows along every edge of poly at least min_len long, one row per sill height.
def windows(poly, sills, spacing=4.6, width=1.3, tall=2.6, min_len=5.0, only_outer=False, skip=None):
    for a, b, outer, n, length in edges(poly):
        if length < min_len or (only_outer and not outer) or (skip and skip(a, b)):
            continue
        line = kit.Line((b[0] + n[0] * LEDGE, b[1] + n[1] * LEDGE), (a[0] + n[0] * LEDGE, a[1] + n[1] * LEDGE))
        count = max(1, round(length / spacing))
        for sill in sills:
            kit.openings(line, count, sill - 0.6, sill + tall + 0.6, width, sill, sill + tall, "ochre", "void", depth=0.7, back=0.3, arch=True, segments=4)


def arches(a, b, count, width, head, z1, depth=1.8):
    n = ((b[1] - a[1]), (a[0] - b[0]))
    s = LEDGE / math.hypot(*n)
    line = kit.Line((b[0] + n[0] * s, b[1] + n[1] * s), (a[0] + n[0] * s, a[1] + n[1] * s))
    kit.openings(line, count, 0.0, z1, width, 0.0, head, "ochre", "void", depth=depth, back=0.3, arch=True)


def merlons(poly, z, spacing=3.2, width=1.6, height=1.3, depth=0.6):
    for a, b, outer, _, length in edges(poly):
        if not outer or length < 2.5:
            continue
        count = max(1, round(length / spacing))
        with kit.side(b, a):
            for k in range(count):
                u = (k + 0.5) * length / count
                kit.box(u - width / 2, -depth, z, u + width / 2, 0.0, z + height, "ochre")


# A solid over plan points whose bottom and top run at per-corner heights (a ramp and its parapet).
def slab(points, bottoms, tops, top="travertine"):
    if area(points) < 0:
        points, bottoms, tops = points[::-1], bottoms[::-1], tops[::-1]
    kit.face([(x, y, z) for (x, y), z in zip(points, bottoms)], (0, 0, -1), "ochre")
    kit.face([(x, y, z) for (x, y), z in zip(points, tops)], (0, 0, 1), top)
    for i, (ax, ay) in enumerate(points):
        j = (i + 1) % len(points)
        bx, by = points[j]
        quad = [(ax, ay, bottoms[i]), (bx, by, bottoms[j]), (bx, by, tops[j]), (ax, ay, tops[i])]
        kit.face(quad, (by - ay, ax - bx, 0.0), "ochre")


def ring_merlons(x, y, r, z, count, width=1.6, height=1.3, depth=0.7):
    for k in range(count):
        a = 360.0 * (k + 0.5) / count
        with kit.frame(x + r * math.sin(math.radians(a)), y + r * math.cos(math.radians(a)), turn=a):
            kit.box(-width / 2, -depth, z, width / 2, 0.0, z + height, "ochre")


castle = polygon(OUTLINE)
top = inset(castle, BATTER)
corner = top if area(OUTLINE) > 0 else top[::-1]

kit.loft([(0.0, plan(castle)), (PLINTH, plan(top))], "ochre", cap="travertine", smooth=False)
arches(OUTLINE[ARCADE_FACE[0]], (-27.8, -32.0), 4, 4.4, 7.0, PLINTH - 0.4)
arches(OUTLINE[GATE_FACE[0]], OUTLINE[GATE_FACE[1]], 1, 4.2, 7.2, PLINTH - 0.4, depth=2.4)
arches(OUTLINE[BATTERY_FACE[0]], OUTLINE[BATTERY_FACE[1]], 2, 4.0, 6.0, PLINTH - 0.4)

# The seaward battery.
battery = band(top, corner[18][1], 200.0)
kit.wall(kit.Loop(plan(battery)), PLINTH, PLINTH + 1.2, 0.7, "ochre")
merlons(battery, PLINTH + 1.2)

# The south range, sheer to the sea.
SOUTH = max(corner[20][1], corner[21][1])
south = band(top, SOUTH, corner[18][1])
block(south, PLINTH, 38.0)
windows(south, [24.0, 31.0], only_outer=True)
south_up = band(south, 40.0, 64.0)
block(south_up, 38.0, 45.0)
windows(south_up, [40.5])
turret = polygon([(0.5, 62.0), (5.0, 62.0), (5.0, 67.0), (0.5, 67.0)])
block(turret, 45.0, 49.5, rim=0.0)
windows(turret, [45.4], min_len=4.0)

# The core: the east curtain, the west terrace, the middle and the highest terrace with its cupola.
NORTH = corner[7][1]
core = band(top, NORTH, SOUTH)
east = strip(core, -100.0, -21.0)
block(east, PLINTH, 22.0)
windows(east, [16.5], only_outer=True)
west = strip(core, 9.0, 100.0)
block(west, PLINTH, 22.0)
windows(west, [17.0], only_outer=True)
middle = strip(core, -21.0, 9.0)
block(middle, PLINTH, 47.0)
windows(middle, [36.0, 41.5], skip=lambda a, b: abs(a[0] - 9.0) < 0.01 and abs(b[0] - 9.0) < 0.01)
summit = strip(band(middle, -12.0, 24.0), -18.0, 6.0)
block(summit, 47.0, 51.0)
windows(summit, [47.6], spacing=4.0)
kit.openings(kit.Line((9.0 + LEDGE, -4.0), (9.0 + LEDGE, -26.0)), 3, 36.4, 45.4, 3.2, 37.0, 44.0, "ochre", "ochre_shade", depth=1.6, back=0.4, arch=True)
kit.lathe(
    [(3.0, 51.0), (3.0, 53.6), (3.3, 53.6), (3.3, 54.2), (2.9, 54.2), (2.6, 55.6), (1.8, 56.6), (0.9, 57.0), (0.0, 57.1)],
    "ochre",
    -6.0,
    5.0,
    segments=32,
)

# The north range: the ramp up the Borgo flank, the east range, a middle step, the west terrace and its block.
LANDWARD = -80.0
north = band(top, LANDWARD, NORTH)


def ramp(y):
    return PLINTH + (22.0 - PLINTH) * (y + 78.0) / (NORTH + 78.0)


climb = strip(north, -100.0, -21.0)
slab(plan(climb), [PLINTH] * len(climb), [ramp(y) for _, y, _ in climb])
for a, b, outer, n, _ in edges(climb):
    if outer:
        rail = [a, b, (b[0] - n[0] * 0.7, b[1] - n[1] * 0.7), (a[0] - n[0] * 0.7, a[1] - n[1] * 0.7)]
        slab(rail, [ramp(y) for _, y in rail], [ramp(y) + 1.3 for _, y in rail], top="ochre")
range_east = strip(north, -21.0, -10.0)
block(range_east, PLINTH, 45.0)
windows(range_east, [34.0, 39.5])
step = strip(north, -10.0, 3.0)
block(step, PLINTH, 40.0)
windows(step, [30.0, 35.5])
terrace = strip(north, 3.0, 100.0)
block(terrace, PLINTH, 24.0)
windows(terrace, [19.0], only_outer=True)
court = polygon([(3.0, -70.0), (16.0, -70.0), (16.0, -40.0), (3.0, -40.0)])
block(court, 24.0, 36.0)
windows(court, [27.0, 31.5])

# The landward end: the round tower, the NW bastion, the gate front between them and the high curtain behind.
end = band(top, -200.0, LANDWARD)
front = band(strip(end, -100.0, 9.0), -200.0, -88.0)
block(front, PLINTH, 20.0)
merlons(front, 21.2)
windows(front, [11.0, 15.5])
curtain = band(strip(end, -100.0, 9.0), -88.0, LANDWARD)
block(curtain, PLINTH, 44.0)
windows(curtain, [33.0, 39.0])

bastion = strip(band(castle, -200.0, LANDWARD), 9.0, 100.0)
SCARP = 20.0
upper = inset(bastion, 2.0)
kit.loft([(0.0, plan(bastion)), (SCARP, plan(upper))], "ochre", smooth=False)
kit.wall(kit.Loop(plan(upper)), SCARP, SCARP + 0.8, 0.8, "ochre", offset=0.4)
block(upper, SCARP, 45.0)
windows(upper, [40.0], spacing=7.0, width=1.6, only_outer=True)

R, CROWN = 8.2, 49.0
kit.lathe(
    [
        (R + 1.1, 0.0),
        (R, SCARP),
        (R + 0.4, SCARP),
        (R + 0.4, SCARP + 0.8),
        (R, SCARP + 0.8),
        (R, CROWN + 1.4),
        (R - 0.7, CROWN + 1.4),
        (R - 0.7, CROWN, "travertine"),
        (0.0, CROWN),
    ],
    "ochre",
    *TOWER,
    segments=48,
)
kit.openings(kit.Arc(R + LEDGE, x=TOWER[0], y=TOWER[1]), 14, 41.0, 46.4, 1.3, 41.6, 44.2, "ochre", "void", depth=0.7, back=0.3, arch=True, segments=4)
ring_merlons(*TOWER, R, CROWN + 1.4, 18)

kit.finish("castel_dell_ovo")
