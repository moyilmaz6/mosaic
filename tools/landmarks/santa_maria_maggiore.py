import math

import kit

RECESS = 0.9
WINDOW = 1.5
BAY = 4.0
TRIM = 1.4
ROWS = [(1.8, 5.6), (8.8, 13.0), (16.2, 20.2)]
REAR_ROWS = [(4.6, 9.0), (12.0, 15.6), (18.4, 21.6)]
COURSES = [7.2, 14.6]

NAVE_X, NAVE_BACK, NAVE_FRONT = 10.4, -31.2, 41.8
AISLE, EAVES, RIDGE = 15.0, 25.0, 28.0

LOGGIA_X, LOGGIA_FRONT, STEP = 14.5, 50.8, 0.6
ORDER, UPPER = 12.4, 23.0

TOWER = (-13.75, 37.75)
TOWER_HALF, TOWER_TOP, SPIRE, FINIAL = 4.25, 64.2, 72.6, 75.0

APSE = (0.0, -42.2)
APSE_R, APSE_TOP = 8.9, 20.6

DOMES = [(28.8, -15.4), (-28.8, -15.4)]
ATTIC, DRUM, DOME_BASE, DOME_TOP, LANTERN = 27.6, 34.0, 34.2, 44.0, 47.4

STAIR, STEPS, RISE, TREAD = -58.0, 12, 0.3, 0.55

# The basilica's outline in our data, in model metres; a part's edge on it faces the street and gets windows.
OUTLINE = [
    (-8.4, -42.5), (-16.2, -42.7), (-16.1, -44.2), (-22.2, -44.4), (-22.2, -42.5), (-37.1, -42.7), (-37.1, -28.0),
    (-37.2, -24.8), (-41.6, -24.9), (-41.9, -8.8), (-36.3, -8.7), (-36.3, -4.4), (-26.4, -4.2), (-26.6, 2.2),
    (-26.8, 12.0), (-27.0, 17.2), (-31.8, 17.1), (-41.0, 16.9), (-41.4, 29.7), (-41.7, 40.5), (-41.8, 41.4),
    (-37.7, 45.2), (-33.7, 48.9), (-19.4, 49.3), (-17.6, 49.3), (-14.3, 49.3), (-14.5, 50.6), (-11.0, 50.7),
    (-6.5, 50.7), (4.1, 50.8), (7.0, 50.9), (10.6, 50.9), (10.7, 49.6), (17.8, 49.8), (31.6, 49.8), (37.6, 43.7),
    (37.8, 32.2), (38.0, 9.6), (37.8, -1.1), (37.8, -2.7), (42.0, -6.2), (42.0, -8.0), (42.1, -22.7), (42.0, -24.4),
    (37.9, -28.0), (37.6, -41.2), (22.3, -41.5), (22.3, -43.6), (16.2, -43.8), (16.3, -41.9), (9.8, -42.0),
    (9.2, -45.3), (8.6, -46.3), (8.0, -47.3), (5.9, -49.3), (3.2, -50.6), (0.5, -50.9), (-2.1, -50.4),
    (-4.8, -49.0), (-6.9, -46.8), (-8.1, -44.3),
]

# The building parts of our data (height, outline); the loggia, nave, campanile and apse are drawn on their own.
PARTS = [
    (25, [(-14.5, 41.8), (-14.5, 49.3), (-33.7, 48.9), (-33.4, 41.4), (-29.3, 41.5)]),
    (27, [(-17.6, 41.8), (-29.3, 41.5), (-29.0, 29.9), (-17.6, 30.0)]),
    (23, [(-35.3, 29.8), (-41.4, 29.7), (-41.8, 41.4), (-33.7, 48.9), (-33.4, 41.4), (-29.3, 41.5), (-29.1, 36.5),
          (-35.5, 36.3)]),
    (25, [(-27.0, 17.2), (-27.2, 29.9), (-41.4, 29.7), (-41.0, 16.9)]),
    (27, [(-17.4, 17.6), (-17.6, 30.0), (-27.2, 29.9), (-27.0, 17.2)]),
    (15, [(-17.1, 2.5), (-17.4, 12.3), (-26.8, 12.0), (-26.6, 2.2)]),
    (12, [(-26.6, 2.2), (-26.4, -4.2), (-21.9, -4.2), (-21.8, -8.9), (-16.9, -8.8), (-17.1, 2.5)]),
    (12, [(-26.8, 12.0), (-27.0, 17.2), (-17.4, 17.6), (-17.4, 12.3)]),
    (AISLE, [(-10.4, NAVE_BACK), (-10.4, 33.5), (-17.6, 33.8), (-17.4, 17.6), (-17.1, 2.5), (-16.9, -8.8),
             (-16.5, -31.5)]),
    (AISLE, [(16.2, -30.9), (NAVE_X, NAVE_BACK), (NAVE_X, NAVE_FRONT), (15.1, 41.9), (15.3, 29.3), (15.6, 17.9),
             (25.0, 18.1), (25.1, 15.1), (15.5, 14.7), (15.7, -1.2), (15.8, -4.1)]),
    (25, [(38.0, 9.6), (37.8, -1.1), (15.7, -1.2), (15.5, 9.7)]),
    (24, [(32.7, -1.1), (15.7, -1.2), (15.8, -4.1), (32.7, -3.8)]),
    (18, [(42.0, -8.0), (36.5, -8.0), (36.5, -3.8), (32.7, -3.8), (32.7, -1.1), (37.8, -1.1), (37.8, -2.7),
          (42.0, -6.2)]),
    (18, [(42.0, -24.4), (37.9, -28.0), (37.8, -22.8), (42.1, -22.7)]),
    (25, [(38.0, 9.6), (37.6, 43.7), (31.6, 49.8), (14.5, 49.7), (14.5, 41.9), (30.2, 42.0), (30.4, 9.7)]),
    (27, [(30.1, 29.7), (20.9, 29.4), (20.7, 35.7), (24.8, 35.8), (24.7, 42.0), (30.2, 42.0)]),
    (26, [(20.9, 29.4), (15.3, 29.3), (15.2, 36.6), (20.7, 36.7)]),
    (26, [(20.7, 36.7), (15.2, 36.6), (15.1, 41.9), (20.6, 42.0)]),
    (18, [(20.9, 29.4), (15.3, 29.3), (15.6, 17.9), (21.1, 18.1)]),
    (18, [(30.1, 29.7), (24.9, 29.5), (25.0, 18.1), (30.4, 18.1)]),
    (16, [(25.0, 18.1), (21.1, 18.1), (20.9, 29.4), (24.9, 29.5)]),
    (25, [(-16.1, -44.2), (-22.2, -44.4), (-22.2, -42.5), (-22.5, -27.7), (-37.1, -28.0), (-37.2, -24.8),
          (-41.6, -24.9), (-41.9, -8.8), (-36.3, -8.7), (-36.3, -4.4), (-21.9, -4.2), (-21.8, -8.9), (-16.9, -8.8),
          (-16.3, -42.2)]),
    (25, [(16.2, -43.8), (22.3, -43.6), (22.3, -41.5), (22.2, -28.2), (37.9, -28.0), (37.8, -22.8), (42.1, -22.7),
          (42.0, -8.0), (36.5, -8.0), (36.5, -3.8), (15.8, -4.1), (16.3, -42.2)]),
    (18, [(-22.2, -42.5), (-22.5, -27.7), (-37.1, -28.0), (-37.1, -42.7)]),
    (18, [(22.3, -41.5), (22.2, -28.2), (37.9, -28.0), (37.6, -41.2)]),
    (25, [(16.3, NAVE_BACK), (-16.3, NAVE_BACK), (-16.3, -42.2), (-APSE_R, -42.2), (APSE_R, -42.2), (16.3, -42.2)]),
]


def ccw(points):
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))
    return list(points) if area > 0 else list(points)[::-1]


def inset(points, depths):
    lines = []
    for i, (a, b) in enumerate(zip(points, points[1:] + points[:1])):
        length = math.dist(a, b)
        ux, uy = (b[0] - a[0]) / length, (b[1] - a[1]) / length
        d = depths.get(i, 0.0)
        lines.append(((a[0] - uy * d, a[1] + ux * d), (ux, uy)))
    out = []
    for i in range(len(points)):
        (p, u), (q, v) = lines[i - 1], lines[i]
        cross = u[0] * v[1] - u[1] * v[0]
        if abs(cross) < 1e-6:
            out.append(q)
            continue
        t = ((q[0] - p[0]) * v[1] - (q[1] - p[1]) * v[0]) / cross
        out.append((p[0] + u[0] * t, p[1] + u[1] * t))
    return out


def gap(p, a, b):
    ax, ay = b[0] - a[0], b[1] - a[1]
    t = max(0.0, min(1.0, ((p[0] - a[0]) * ax + (p[1] - a[1]) * ay) / (ax * ax + ay * ay)))
    return math.dist(p, (a[0] + ax * t, a[1] + ay * t))


def outer(a, b):
    probes = [a, b, ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)]
    return all(min(gap(p, c, d) for c, d in zip(OUTLINE, OUTLINE[1:] + OUTLINE[:1])) < 0.6 for p in probes)


def bands(rows, top):
    rows = [r for r in rows if r[1] <= top - 0.6]
    cuts = [0.0] + [(h + s) / 2 for (_, h), (s, _) in zip(rows, rows[1:])] + [top]
    return [(cuts[i], cuts[i + 1], sill, head) for i, (sill, head) in enumerate(rows)]


def windows(path, top, rows, colour):
    count = max(1, round(path.length / BAY))
    for z0, z1, sill, head in bands(rows, top):
        kit.openings(path, count, z0, z1, WINDOW, sill, head, colour, "void", depth=0.5, back=RECESS - 0.5)


def part(height, points):
    points = ccw(points)
    top = height - TRIM
    wall = "travertine" if sum(y for _, y in points) / len(points) < -20 else "brick"
    edges = {
        i: (a, b)
        for i, (a, b) in enumerate(zip(points, points[1:] + points[:1]))
        if math.dist(a, b) >= 3.0 and outer(a, b)
    }
    kit.prism(inset(points, {i: RECESS for i in edges}), 0.0, top, wall)
    for a, b in edges.values():
        windows(kit.Line(b, a), top, REAR_ROWS if a[1] + b[1] < -80 else ROWS, wall)
    for z in COURSES:
        if z < top - 1.0:
            kit.prism(kit.offset(points, 0.2), z, z + 0.4, "travertine")
    kit.prism(kit.offset(points, 0.3), top, height, "travertine", cap="terracotta")


def statue(x, y, z):
    kit.box(x - 0.55, y - 0.55, z, x + 0.55, y + 0.55, z + 0.6, "travertine")
    kit.cylinder(0.45, z + 0.6, z + 2.8, "travertine", x, y, segments=6, top=0.3)


def segmental(x0, x1, y0, y1, z, rise, thickness=0.9):
    half = (x1 - x0) / 2
    radius = (half * half + rise * rise) / (2 * rise)
    spread = math.asin(half / radius)
    xm, zc = (x0 + x1) / 2, z + rise - radius
    angles = [-spread + 2 * spread * i / 8 for i in range(1, 8)]
    curve = [(xm + radius * math.sin(a), zc + radius * math.cos(a)) for a in angles]
    kit.prism([(x0, z)] + curve + [(x1, z)], y0, y1, "travertine", axis="y")
    kit.prism([(x0 + thickness, z), (x1 - thickness, z), (xm, z + rise - thickness)], y1 - 0.4, y1 - 0.1,
              "travertine_shade", axis="y")


def loggia():
    front, back = LOGGIA_FRONT, NAVE_FRONT
    kit.box(-LOGGIA_X, back, 0.0, LOGGIA_X, front - 1.2, UPPER, "travertine", top="terracotta")
    bay = 2 * LOGGIA_X / 5
    for k in range(5):
        x0, x1 = -LOGGIA_X + k * bay, -LOGGIA_X + (k + 1) * bay
        line = kit.Line((x0, front), (x1, front))
        kit.openings(line, 1, 0.0, ORDER, 3.4, STEP, 9.6, "travertine", "void", depth=1.0, back=0.2)
        width, head, shade = [(2.2, 19.2, "travertine_shade"), (3.2, 20.4, "void"), (4.2, 21.4, "void")][min(k, 4 - k)]
        kit.openings(line, 1, ORDER, UPPER, width, 14.0, head, "travertine", shade, depth=1.0, back=0.2, arch=True)
    for k in range(6):
        p = -LOGGIA_X + k * bay
        for x in (p - 0.75, p + 0.75):
            if abs(x) < LOGGIA_X:
                kit.column(x, front + 0.6, STEP, ORDER - 1.6 - STEP, 0.5, "travertine", segments=10)
                kit.column(x, front + 0.4, ORDER, UPPER - ORDER - 1.2, 0.4, "travertine", segments=10)
    kit.box(-LOGGIA_X - 0.1, front - 0.2, ORDER - 1.6, LOGGIA_X + 0.1, front + 1.4, ORDER, "travertine")
    kit.box(-LOGGIA_X - 0.1, front - 0.2, UPPER - 1.2, LOGGIA_X + 0.1, front + 1.0, UPPER, "travertine")
    for k in (0, 4):
        x0 = -LOGGIA_X + k * bay
        kit.pediment(x0 + 0.3, x0 + bay - 0.3, front - 0.2, front + 1.2, ORDER, 1.5, "travertine", "travertine",
                     "travertine_shade", depth=0.4, frame=0.5)
    segmental(-bay / 2 - 0.3, bay / 2 + 0.3, front - 0.2, front + 1.2, ORDER, 1.9)
    kit.box(-LOGGIA_X, front - 0.6, UPPER, LOGGIA_X, front + 0.2, UPPER + 1.4, "travertine")
    for x0 in (-LOGGIA_X, LOGGIA_X - 0.6):
        kit.box(x0, back, UPPER, x0 + 0.6, front - 0.6, UPPER + 1.4, "travertine")
    kit.pediment(-4.8, 4.8, front - 1.8, front + 0.3, UPPER + 1.4, 2.6, "travertine", "travertine",
                 "travertine_shade", depth=0.5, frame=0.6)
    statue(0.0, front - 0.6, UPPER + 3.9)
    for x in (4.6, 8.7, 14.0):
        for s in (1, -1):
            statue(s * x, front - 0.2, UPPER + 1.4 + (0.3 if x < 5 else 0.0))
    for k in range(3):
        kit.box(-LOGGIA_X - 0.4, front - 0.2, 0.0, LOGGIA_X + 0.4, front + 1.4 + 0.6 * k, STEP - 0.2 * k, "travertine")


def nave():
    kit.box(-NAVE_X, NAVE_BACK, 0.0, NAVE_X, NAVE_FRONT, AISLE, "brick")
    kit.box(-NAVE_X + RECESS, NAVE_BACK, AISLE, NAVE_X - RECESS, NAVE_FRONT, EAVES, "brick")
    for a, b in (((-NAVE_X, NAVE_BACK), (-NAVE_X, NAVE_FRONT)), ((NAVE_X, NAVE_FRONT), (NAVE_X, NAVE_BACK))):
        kit.openings(kit.Line(a, b), 13, AISLE, EAVES - 0.6, 1.6, 17.6, 22.6, "brick", "void", depth=0.5,
                     back=RECESS - 0.5, arch=True)
    kit.box(-NAVE_X - 0.3, NAVE_BACK, EAVES - 0.6, NAVE_X + 0.3, NAVE_FRONT, EAVES, "travertine")
    kit.gable(-NAVE_X - 0.3, NAVE_X + 0.3, NAVE_BACK, NAVE_FRONT, EAVES, RIDGE - EAVES, "brick", "terracotta")


def campanile():
    x, y = TOWER
    h = TOWER_HALF
    kit.box(x - h, y - h, 0.0, x + h, y + h, 52.5, "terracotta")
    kit.box(x - h + RECESS, y - h + RECESS, 52.5, x + h - RECESS, y + h - RECESS, TOWER_TOP - 1.0, "terracotta")
    corners = [(x + h, y - h), (x + h, y + h), (x - h, y + h), (x - h, y - h)]
    for a, b in zip(corners, corners[1:] + corners[:1]):
        for z0, z1 in ((52.5, 58.0), (58.0, TOWER_TOP - 1.0)):
            kit.openings(kit.Line(b, a), 2, z0, z1, 1.6, z0 + 0.9, z1 - 0.9, "terracotta", "void", depth=0.6,
                         back=RECESS - 0.6, arch=True)
    for z in (27.5, 34.5, 41.0, 47.0, 52.5, 58.0):
        kit.box(x - h - 0.3, y - h - 0.3, z - 0.25, x + h + 0.3, y + h + 0.3, z + 0.25, "travertine")
    kit.box(x - h - 0.5, y - h - 0.5, TOWER_TOP - 1.0, x + h + 0.5, y + h + 0.5, TOWER_TOP, "travertine")
    clock = [(x + 1.4 * math.cos(2 * math.pi * k / 16), 44.0 + 1.4 * math.sin(2 * math.pi * k / 16)) for k in range(16)]
    kit.prism(clock, y + h - 0.1, y + h + 0.25, "travertine", axis="y")
    with kit.frame(x, y, turn=45.0):
        kit.lathe([(3.6 * math.sqrt(2), TOWER_TOP), (0.0, SPIRE)], "lead", segments=4, smooth=False)
    kit.lathe([(0.0, SPIRE - 0.4), (0.6, SPIRE + 0.2), (0.6, SPIRE + 0.8), (0.2, SPIRE + 1.2), (0.0, FINIAL)], "lead",
              x, y, segments=8)


def octagon(apothem, x, y):
    r = apothem / math.cos(math.pi / 8)
    return [(x + r * math.cos(math.radians(22.5 + 45 * k)), y + r * math.sin(math.radians(22.5 + 45 * k)))
            for k in range(8)]


def dome(x, y):
    kit.prism(octagon(8.5, x, y), 25.0, ATTIC - 0.6, "brick")
    kit.prism(octagon(8.8, x, y), ATTIC - 0.6, ATTIC, "travertine")
    kit.prism(octagon(7.4 - RECESS, x, y), ATTIC, DRUM, "travertine")
    corners = octagon(7.4, x, y)
    for a, b in zip(corners, corners[1:] + corners[:1]):
        kit.openings(kit.Line(b, a), 1, ATTIC, DRUM - 0.6, 1.6, 29.2, 32.6, "travertine", "void", depth=0.5,
                     back=RECESS - 0.5, arch=True)
    r = 7.4 / math.cos(math.pi / 8)
    for k in range(8):
        with kit.frame(x, y, turn=90.0 - 22.5 - 45 * k):
            kit.box(-0.6, r - 1.0, ATTIC, 0.6, r + 0.3, DRUM - 0.6, "travertine")
    kit.prism(octagon(7.9, x, y), DRUM - 0.6, DOME_BASE, "travertine")
    rise = DOME_TOP - DOME_BASE
    kit.dome(7.2, DOME_BASE, rise, "lead", x, y, segments=48, steps=10)
    profile = [(7.2 * math.cos(math.pi / 2 * i / 8), DOME_BASE + rise * math.sin(math.pi / 2 * i / 8)) for i in range(7)]
    kit.ribs(profile, 8, 0.7, 0.3, "lead_shade", x, y, start=22.5)
    kit.cylinder(1.6, DOME_TOP - 0.8, LANTERN, "travertine", x, y, segments=16)
    kit.cylinder(1.9, LANTERN, LANTERN + 0.4, "travertine", x, y, segments=16)
    kit.lathe([(1.7, LANTERN + 0.4), (1.2, 48.9), (0.4, 49.6), (0.4, 50.4), (0.0, 51.5)], "lead", x, y, segments=16)


def apse():
    x, y = APSE
    kit.cylinder(APSE_R - RECESS, 0.0, APSE_TOP, "travertine", x, y, segments=48)
    arc = kit.Arc(APSE_R, 90.0, 270.0, x, y)
    kit.openings(arc, 5, 0.0, 11.0, 1.8, 4.8, 9.0, "travertine", "void", depth=0.5, back=RECESS - 0.5)
    kit.openings(arc, 5, 11.0, APSE_TOP - 1.0, 2.2, 12.6, 18.4, "travertine", "void", depth=0.5, back=RECESS - 0.5,
                 arch=True)
    for k in range(6):
        with kit.frame(x, y, turn=90.0 + 36.0 * k):
            kit.box(-0.7, APSE_R - 0.3, 3.6, 0.7, APSE_R + 0.4, APSE_TOP - 1.0, "travertine")
    kit.cylinder(APSE_R + 0.5, APSE_TOP - 1.0, APSE_TOP, "travertine", x, y, segments=48)
    kit.ring(APSE_R - 0.4, APSE_R + 0.1, APSE_TOP, APSE_TOP + 1.2, "travertine", x, y, segments=48)
    kit.lathe([(APSE_R - 0.4, APSE_TOP), (0.0, APSE_TOP + 2.8)], "terracotta", x, y, segments=48)
    for b in (126.0, 162.0, 198.0, 234.0):
        statue(x + APSE_R * math.sin(math.radians(b)) * 0.97, y + APSE_R * math.cos(math.radians(b)) * 0.97,
               APSE_TOP + 1.2)


def stair():
    back = NAVE_BACK
    plan = [(-36.6, back), (36.6, back), (36.6, -44.6), (28.0, STAIR), (-28.0, STAIR), (-36.6, -44.6)]
    kit.stepped(plan, 0.0, [(RISE, 0.0)] + [(RISE, TREAD)] * (STEPS - 1), "travertine")


for height, points in PARTS:
    part(height, points)
loggia()
nave()
campanile()
for x, y in DOMES:
    dome(x, y)
apse()
stair()

kit.finish("santa_maria_maggiore")
