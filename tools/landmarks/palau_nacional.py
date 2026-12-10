import math

import kit

STONE, SHADE, TRIM, ROOF, SLATE, TILE, GLASS = "ochre", "ochre_shade", "travertine", "lead", "lead_shade", "tile", "glass"

AXIS = 0.5
EAVES = 19.4
STRING = (8.8, 9.4)
CORNICE = (18.6, 19.8)
ROOF_BASE = CORNICE[1]
BODY_TOP, ATTIC_TOP = 22.8, 25.2
SIDE_TOP = 22.0

TOWER_HALF, TOWER_TOP = 6.3, 36.0
FRONT_TOWER, REAR_TOWER = (43.3, 24.3), (43.9, -45.25)

DOME_Y, DOME_HALF, DOME_BASE_TOP = 41.05, 12.05, 29.0
DOME_R, DOME_SPRING, DOME_RISE, LANTERN_R = 9.8, 45.4, 12.6, 2.5

OVAL_A, OVAL_B, OVAL_Y = 44.2, 30.0, -9.2
DRUM_TOP, OVAL_RIM, OVAL_RISE = 24.8, 25.5, 5.5
LANTERN_HALF, LANTERN_END, LANTERN_Y = 13.6, 7.7, -8.6

SHAPE = [(0.0, 1.0), (0.1, 0.993), (0.2, 0.975), (0.3, 0.948), (0.4, 0.912), (0.5, 0.865), (0.6, 0.81), (0.7, 0.74), (0.8, 0.64), (0.9, 0.49)]


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


# A plan symmetric about x = 0 from its right half, which runs from a point on the axis to another.
def mirrored(half):
    return half + [(-x, y) for x, y in reversed(half[1:-1])]


# The lunette on each face of the great dome's base: a half circle on a flat sill.
def lunette(u):
    points = kit.opening(11.0, 23.6, 23.6, 29.1, u=u)
    return [p for i, p in enumerate(points) if math.dist(p, points[i - 1]) > 1e-6]


def centres(length, count):
    return [length * (k + 0.5) / count for k in range(count)]


def profile(r, z, rise, top):
    return [(r * s, z + rise * f) for f, s in SHAPE] + [(top, z + rise)]


OUTLINE = mirrored(
    [(0.0, 73.2), (21.6, 73.2), (21.6, 65.0), (64.5, 65.0), (64.5, 71.2), (79.0, 71.2), (79.0, 66.7), (78.2, 66.7),
     (78.2, 11.1), (64.5, 11.1), (64.5, 18.0), (49.1, 18.0), (49.1, -2.5), (52.6, -2.5), (52.6, -19.4), (49.1, -19.4),
     (49.1, -39.0), (50.2, -39.0), (50.2, -51.5), (37.6, -51.5), (37.6, -49.6), (15.4, -49.6), (15.4, -61.1),
     (17.2, -61.1), (17.2, -73.9), (4.9, -73.9), (4.9, -73.0), (0.0, -73.0)]
)
FRONT_BODY = mirrored([(0.0, 69.9), (11.0, 69.9), (11.0, 73.2), (21.6, 73.2), (21.6, 53.1), (0.0, 53.1)])
CORE = rect(-12.3, 18.0, 12.3, 53.1)
STRIP = rect(12.3, 18.0, 20.3, 27.2)
WELL = rect(12.3, 27.2, 20.3, 53.1)
tx0, tx1 = FRONT_TOWER[0] - TOWER_HALF, FRONT_TOWER[0] + TOWER_HALF
WING = [(20.3, 18.0), (tx0, 18.0), (tx0, FRONT_TOWER[1] + TOWER_HALF), (tx1, FRONT_TOWER[1] + TOWER_HALF), (tx1, 18.0),
        (64.5, 18.0), (64.5, 65.0), (21.6, 65.0), (21.6, 53.1), (20.3, 53.1)]
END_PAVILION = [(64.5, 11.1), (78.2, 11.1), (78.2, 66.7), (79.0, 66.7), (79.0, 71.2), (64.5, 71.2)]
SIDE_PAVILION = rect(78.2, 31.8, 84.2, 50.5)
CENTRAL = mirrored(
    [(0.0, 18.0), (49.1, 18.0), (49.1, -2.5), (52.6, -2.5), (52.6, -19.4), (49.1, -19.4), (49.1, -39.0), (37.6, -39.0),
     (37.6, -49.6), (0.0, -49.6)]
)
REAR_PAVILION = mirrored(
    [(0.0, -49.6), (15.4, -49.6), (15.4, -61.1), (17.2, -61.1), (17.2, -73.9), (4.9, -73.9), (4.9, -73.0), (0.0, -73.0)]
)
RECESS = rect(-11.0, 69.9, 11.0, 73.2)
DOME_BASE = rect(-DOME_HALF, DOME_Y - DOME_HALF, DOME_HALF, DOME_Y + DOME_HALF)


def square(u, width, sill, head, depth=0.5, back=GLASS):
    return (kit.opening(width, sill, head, head, u=u), depth, back)


def arched(u, width, sill, crown, depth=0.7, back=GLASS):
    return (kit.opening(width, sill, crown - width / 2, crown, u=u), depth, back)


def wing_bays(length, count):
    return [op for u in centres(length, count) for op in (square(u, 1.8, 2.6, 6.4), square(u, 3.0, 10.2, 17.2, 0.45, SHADE))]


def rear_bays(length, count):
    return [op for u in centres(length, count) for op in (square(u, 1.8, 2.6, 6.4), arched(u, 2.2, 10.2, 16.4))]


def pavilion_front(length):
    m = length / 2
    return [square(m, 2.2, 2.6, 6.4), square(m - 4.6, 1.2, 2.6, 6.4), square(m + 4.6, 1.2, 2.6, 6.4), arched(m, 3.2, 10.4, 17.2, 0.9)]


def pier(length):
    m = length / 2
    return [square(m, 1.8, 2.6, 6.4), arched(m, 2.4, 10.4, 17.4, 0.9, SHADE)]


def temple_front(length):
    m = length / 2
    doors = [square(m + d, 2.4, 0.0, 5.8, 0.9) for d in (-4.0, 0.0, 4.0)]
    upper = [square(m + d, 1.6, 15.8, 19.6) for d in (-4.0, 0.0, 4.0)]
    return doors + upper + [arched(m, 6.0, 7.4, 14.4, 1.0)]


# Each wall face of the right half: (a, b, openings along a to b, pilasters), the outside on the left of a to b.
FACES = [
    ((21.6, 65.0), (64.5, 65.0), lambda n: wing_bays(n, 7), (7, True)),
    ((78.2, 31.8), (78.2, 11.1), lambda n: wing_bays(n, 3), (3, True)),
    ((78.2, 66.7), (78.2, 50.5), lambda n: wing_bays(n, 3), (3, True)),
    ((64.5, 71.2), (79.0, 71.2), pavilion_front, (1, True)),
    ((11.0, 73.2), (21.6, 73.2), pier, (1, True)),
    ((84.2, 50.5), (84.2, 31.8), temple_front, None),
    ((21.6, 73.2), (21.6, 65.0), lambda n: rear_bays(n, 1), (1, False)),
    ((64.5, 18.0), (tx1, 18.0), lambda n: rear_bays(n, 2), (2, False)),
    ((78.2, 11.1), (64.5, 11.1), lambda n: rear_bays(n, 2), (2, False)),
    ((49.1, 18.0), (49.1, -2.5), lambda n: rear_bays(n, 3), (3, False)),
    ((52.6, -2.5), (52.6, -19.4), lambda n: rear_bays(n, 3), (3, False)),
    ((49.1, -19.4), (49.1, -39.0), lambda n: rear_bays(n, 3), (3, False)),
    ((37.6, -49.6), (15.4, -49.6), lambda n: rear_bays(n, 4), (4, False)),
    ((15.4, -49.6), (15.4, -61.1), lambda n: rear_bays(n, 2), (2, False)),
    ((17.2, -61.1), (17.2, -73.9), lambda n: rear_bays(n, 2), (2, False)),
    ((17.2, -73.9), (4.9, -73.9), lambda n: rear_bays(n, 2), (2, False)),
]
CENTRE_FACES = [
    ((-11.0, 69.9), (11.0, 69.9), lambda n: [arched(u, 3.2, 10.2, 17.4, 0.9) for u in (5.5, 11.0, 16.5)]),
    ((-11.0, 73.2), (11.0, 73.2), lambda n: [arched(u, 3.6, 0.0, 7.2, 2.4) for u in (5.5, 11.0, 16.5)]),
    ((4.9, -73.0), (-4.9, -73.0), lambda n: [arched(n / 2, 3.4, 0.0, 7.6, 1.0), arched(n / 2, 2.6, 10.2, 16.6)]),
]
DOME_FACES = [(DOME_BASE[i], DOME_BASE[i - 1]) for i in range(4)]


def halves():
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            yield


def body():
    kit.prism(FRONT_BODY, 0.0, BODY_TOP, STONE)
    kit.prism(CORE, 0.0, EAVES, STONE)
    kit.prism(CENTRAL, 0.0, EAVES, STONE)
    kit.prism(REAR_PAVILION, 0.0, EAVES, STONE)
    kit.prism(RECESS, 0.0, STRING[1], STONE)
    kit.prism(RECESS, CORNICE[0], BODY_TOP, STONE)
    kit.prism(DOME_BASE, EAVES, DOME_BASE_TOP, STONE)
    for a, b in DOME_FACES:
        with kit.side(a, b) as length:
            kit.prism(kit.segmental(0.0, length, DOME_BASE_TOP, 3.5), -1.4, 0.0, STONE, axis="y")
    for _ in halves():
        kit.prism(STRIP, 0.0, EAVES, STONE)
        kit.prism(WING, 0.0, EAVES, STONE)
        kit.prism(END_PAVILION, 0.0, EAVES, STONE)
        kit.prism(SIDE_PAVILION, 0.0, SIDE_TOP, STONE)


def cut(a, b, openings):
    with kit.side(a, b) as length:
        for outline, depth, back in openings(length):
            kit.hole(outline, depth, SHADE, back)


def cuts():
    for _ in halves():
        for a, b, openings, _ in FACES:
            cut(a, b, openings)
    for a, b, openings in CENTRE_FACES:
        cut(a, b, openings)
    for a, b in DOME_FACES:
        cut(a, b, lambda n: [(lunette(n / 2), 0.8, GLASS)])


def pilasters(a, b, count, paired):
    with kit.side(a, b) as length:
        for k in range(count + 1):
            u = length * k / count
            single = not paired or k in (0, count)
            half = 0.5 if single else 0.35
            for o in (0.0,) if single else (-0.55, 0.55):
                c = min(max(u + o, half), length - half)
                kit.box(c - half, -0.05, STRING[1], c + half, 0.35, CORNICE[0], STONE)


def bands():
    outline = kit.Loop(OUTLINE)
    kit.wall(outline, *CORNICE, 1.6, STONE, offset=0.8)
    kit.wall(outline, *STRING, 0.8, STONE, offset=0.4)
    kit.wall(outline, ROOF_BASE, ROOF_BASE + 0.2, 0.8, TRIM, offset=-0.2)
    kit.wall(outline, ROOF_BASE + 0.2, ROOF_BASE + 0.95, 0.5, SHADE, offset=-0.35)
    kit.wall(outline, ROOF_BASE + 0.95, ROOF_BASE + 1.2, 0.9, TRIM, offset=-0.15)
    front = kit.Loop(rect(-21.6, 53.1, 21.6, 73.2))
    kit.wall(front, BODY_TOP - 0.8, BODY_TOP + 0.2, 1.4, STONE, offset=0.7)
    kit.wall(front, BODY_TOP + 0.2, ATTIC_TOP, 0.9, STONE)
    for x in (-21.0, -11.4, 11.4, 21.0):
        kit.statue(x, 72.7, ATTIC_TOP, 3.4, TRIM)
    for _ in halves():
        kit.wall(kit.Loop(WELL), *CORNICE, 0.8, STONE)
        for a, b, _, rhythm in FACES:
            if rhythm:
                pilasters(a, b, *rhythm)


def portico():
    for x in (-8.25, -2.75, 2.75, 8.25):
        kit.column(x, 72.3, STRING[1], CORNICE[0] - STRING[1], 0.7, STONE, segments=10)
    with kit.side((-11.0, 69.9), (11.0, 69.9)) as length:
        for u in (5.5, 11.0, 16.5):
            for d in (-0.5, 0.5):
                kit.box(u + d - 0.12, -0.6, 10.2, u + d + 0.12, -0.45, 17.4, STONE)


def roofs():
    kit.hip(-49.1, 49.1, -49.6, 18.0, ROOF_BASE, 3.5, TILE)
    kit.hip(-15.4, 15.4, -73.9, -49.6, ROOF_BASE, 2.8, TILE)
    for _ in halves():
        kit.hip(21.6, 64.5, 18.0, 65.0, ROOF_BASE, 3.5, SLATE)
        kit.box(28.85, 38.3, ROOF_BASE, 59.05, 47.75, 23.6, SLATE)
        with kit.frame(turn=90.0):
            kit.gable(-47.75, -38.3, 28.85, 59.05, 23.6, 1.8, SLATE, GLASS)
        kit.hip(64.5, 78.2, 11.1, 60.0, ROOF_BASE, 3.0, SLATE)
        kit.pediment(64.5, 79.0, 60.0, 71.6, ROOF_BASE, 3.2, STONE, SLATE, SHADE)
        with kit.frame(turn=180.0):
            kit.pediment(-17.2, -4.9, 64.2, 74.2, ROOF_BASE, 2.8, STONE, TILE, SHADE)


def side_pavilion():
    for _ in halves():
        kit.box(84.2, 31.8, 14.6, 85.6, 50.5, 15.0, STONE)
        for d in (-6.0, -2.0, 2.0, 6.0):
            kit.column(84.8, 41.15 + d, 15.0, 6.0, 0.5, STONE, segments=8)
        kit.box(84.2, 31.8, 21.0, 85.6, 50.5, SIDE_TOP, STONE)
        with kit.frame(turn=90.0):
            kit.pediment(-50.5, -31.8, 76.0, 85.6, SIDE_TOP, 3.0, STONE, SLATE, SHADE)


def tower(cx, cy, z0):
    h = TOWER_HALF
    shaft = rect(cx - h, cy - h, cx + h, cy + h)
    kit.openings(kit.Loop(shaft), 12, z0, TOWER_TOP, 2.3, z0 + 2.0, 34.0, STONE, SHADE, depth=0.45, back=0.8)
    kit.prism(kit.offset(shaft, -1.25), z0, TOWER_TOP, STONE)
    for i in range(4):
        with kit.side(shaft[i], shaft[i - 1]) as length:
            for u in centres(length, 3):
                for z in (25.0, 31.0):
                    kit.box(u - 0.55, -0.5, z, u + 0.55, -0.38, z + 1.2, GLASS)
    kit.box(cx - h - 0.6, cy - h - 0.6, TOWER_TOP, cx + h + 0.6, cy + h + 0.6, TOWER_TOP + 1.2, STONE)
    z = TOWER_TOP + 1.2
    belfry = rect(cx - 4.6, cy - 4.6, cx + 4.6, cy + 4.6)
    kit.openings(kit.Loop(belfry), 4, z, 44.0, 2.6, z + 1.2, 42.8, STONE, GLASS, depth=0.8, back=1.2, arch=True)
    kit.prism(kit.offset(belfry, -2.0), z, 44.0, STONE)
    for sx in (-1, 1):
        for sy in (-1, 1):
            kit.pinnacle(cx + sx * 5.9, cy + sy * 5.9, z, z + 1.2, 41.6, 1.1, STONE, spikes=False)
            kit.pinnacle(cx + sx * 4.6, cy + sy * 4.6, 44.7, 45.5, 47.2, 0.8, STONE, spikes=False)
    kit.box(cx - 5.2, cy - 5.2, 44.0, cx + 5.2, cy + 5.2, 44.7, STONE)
    for r, z0, z1 in ((3.5, 44.7, 47.2), (2.5, 47.7, 49.9)):
        kit.prism(kit.trace(kit.Polygon(r, 8, start=22.5, x=cx, y=cy)), z0, z1, STONE)
        kit.prism(kit.trace(kit.Polygon(r + 0.35, 8, start=22.5, x=cx, y=cy)), z1, z1 + 0.5, STONE)
    kit.openings(kit.Polygon(1.5, 8, start=22.5, x=cx, y=cy), 8, 50.4, 52.6, 0.6, 50.8, 52.1, STONE, GLASS, depth=0.25, back=0.35, arch=True)
    kit.prism(kit.trace(kit.Polygon(1.8, 8, start=22.5, x=cx, y=cy)), 52.6, 53.0, STONE)
    kit.needle(cx, cy, 53.0, 57.6, 1.3, STONE)


def great_dome():
    y = DOME_Y
    for sx in (-1, 1):
        for sy in (-1, 1):
            x0, y0 = sx * DOME_HALF, y + sy * DOME_HALF
            x1, y1 = sx * (DOME_HALF - 5.5), y + sy * (DOME_HALF - 5.5)
            kit.hip(min(x0, x1), max(x0, x1), min(y0, y1), max(y0, y1), DOME_BASE_TOP, 2.0, TILE)
            kit.statue(sx * (DOME_HALF - 0.7), y + sy * (DOME_HALF - 0.7), DOME_BASE_TOP, 3.0, TRIM)
    for a, b in DOME_FACES:
        with kit.side(a, b) as length:
            kit.surround(lunette(length / 2), 0.7, 0.3, STONE)
            for d in (-2.0, 2.0):
                kit.box(length / 2 + d - 0.2, -0.7, 23.6, length / 2 + d + 0.2, -0.55, 23.6 + math.sqrt(5.5**2 - d * d), STONE)
    kit.cylinder(11.4, DOME_BASE_TOP, 31.0, STONE, 0.0, y, segments=48)
    kit.openings(kit.Arc(10.2, start=-11.25, end=348.75, y=y), 16, 31.0, 43.0, 1.9, 33.2, 40.8, STONE, GLASS, depth=0.6, back=0.8, arch=True)
    for k in range(16):
        with kit.frame(0.0, y, turn=-11.25 + 22.5 * k):
            kit.box(-1.25, 9.7, 31.0, 1.25, 10.7, 43.0, STONE)
            for x in (-0.75, 0.75):
                kit.column(x, 11.05, 31.0, 12.0, 0.4, STONE, segments=8, base=False, capital=False)
            kit.needle(0.0, 11.2, 44.0, 46.4, 0.45, TRIM, sides=6)
    kit.cylinder(11.7, 43.0, 44.0, STONE, 0.0, y, segments=48)
    kit.cylinder(10.3, 44.0, DOME_SPRING, STONE, 0.0, y, segments=48)
    shell = profile(DOME_R, DOME_SPRING, DOME_RISE, LANTERN_R)
    kit.lathe(shell, TRIM, 0.0, y, segments=48)
    kit.ribs(shell, 16, 0.9, 0.45, STONE, 0.0, y, start=101.25)
    top = DOME_SPRING + DOME_RISE
    kit.cylinder(2.9, top - 0.2, top + 0.6, STONE, 0.0, y, segments=24)
    kit.openings(kit.Arc(2.3, y=y), 8, top + 0.6, top + 4.0, 0.8, top + 1.2, top + 3.4, TRIM, GLASS, depth=0.3, back=0.4, arch=True)
    kit.cylinder(2.7, top + 4.0, top + 4.5, STONE, 0.0, y, segments=24)
    kit.lathe([(2.3, top + 4.5), (1.6, top + 5.6), (0.8, top + 6.4), (0.0, top + 6.8)], ROOF, 0.0, y, segments=24)
    kit.needle(0.0, y, top + 6.6, top + 8.6, 0.3, TRIM)


# A small dome on a drum of `windows` arched openings from z: drum radius r, `drum` tall, the shell `rise` high.
def cupola(x, y, z, r, drum, rise, windows, columns=True):
    kit.openings(kit.Arc(r, x=x, y=y), windows, z, z + drum, 1.3, z + 0.6, z + drum - 0.6, STONE, GLASS, depth=0.5, back=0.6, arch=True)
    if columns:
        for k in range(windows):
            b = math.radians(360.0 * k / windows)
            kit.column(x + (r + 0.3) * math.sin(b), y + (r + 0.3) * math.cos(b), z, drum, 0.3, STONE, segments=6, base=False, capital=False)
    z += drum
    kit.cylinder(r + 0.5, z, z + 0.6, STONE, x, y, segments=32)
    z += 0.6
    shell = profile(r + 0.1, z, rise, 1.0)
    kit.lathe(shell, TRIM, x, y, segments=32)
    kit.ribs(shell, windows, 0.5, 0.25, STONE, x, y, start=90.0)
    z += rise
    kit.cylinder(1.0, z, z + 2.2, TRIM, x, y, segments=12)
    kit.lathe([(1.25, z + 2.2), (0.0, z + 3.4)], ROOF, x, y, segments=12)
    kit.needle(x, y, z + 3.2, z + 6.0, 0.3, TRIM)


def oval_hall():
    oval = kit.Ellipse(OVAL_A, OVAL_B, y=OVAL_Y)
    kit.openings(oval, 48, EAVES, DRUM_TOP, 2.4, 20.4, 23.9, STONE, GLASS, depth=0.6, back=0.8, arch=True)
    kit.sweep(oval, [(-2.0, DRUM_TOP), (0.6, DRUM_TOP), (0.6, OVAL_RIM), (-2.0, OVAL_RIM)], STONE, closed=True)
    squash = OVAL_B / OVAL_A
    rim = OVAL_A - 0.8
    shell = [(rim * math.cos(math.pi / 2 * i / 12), OVAL_RIM + OVAL_RISE * math.sin(math.pi / 2 * i / 12)) for i in range(13)]
    shell[-1] = (0.0, shell[-1][1])
    kit.lathe(shell, ROOF, 0.0, OVAL_Y, segments=72, squash=squash)
    for k in range(24):
        t = 2 * math.pi * (k + 0.5) / 24
        points = [(r * math.cos(t), OVAL_Y + squash * r * math.sin(t), z) for r, z in shell[:-3]]
        kit.tube(points, [0.55] * len(points), SLATE, segments=4, smooth=False, cap=True)
    ends = [(LANTERN_HALF + LANTERN_END * math.cos(a), LANTERN_Y + LANTERN_END * math.sin(a))
            for a in (math.pi / 2 - math.pi * i / 8 for i in range(9))]
    stadium = ends + [(-x, y) for x, y in reversed(ends)]
    kit.prism(stadium, 29.8, 30.8, STONE)
    kit.prism(kit.offset(stadium, -0.4), 30.8, 32.6, GLASS)
    loop = kit.Loop(stadium)
    for k in range(32):
        u = loop.length * k / 32
        x, y = loop.point(u, -0.3)
        _, n = loop.at(u)
        with kit.frame(x, y, turn=math.degrees(math.atan2(n.x, n.y))):
            kit.box(-0.35, -0.3, 30.8, 0.35, 0.3, 32.6, STONE)
    kit.prism(kit.offset(stadium, 0.3), 32.6, 33.2, STONE, cap=ROOF)
    kit.wall(loop, 33.2, 33.9, 0.4, TRIM, offset=0.2)


with kit.frame(x=AXIS):
    kit.carve(body, cuts)
    bands()
    portico()
    roofs()
    side_pavilion()
    great_dome()
    oval_hall()
    for _ in halves():
        tower(*FRONT_TOWER, EAVES)
        tower(*REAR_TOWER, 0.0)
        kit.box(66.6, 35.7, ROOF_BASE, 77.0, 46.1, 24.6, STONE)
        kit.box(66.2, 35.3, 24.6, 77.4, 46.5, 25.2, STONE)
        cupola(71.8, 40.9, 25.2, 4.9, 3.4, 5.0, 8)
    cupola(0.0, -46.6, EAVES, 4.4, 4.0, 3.7, 8, columns=False)
    kit.cylinder(2.8, BODY_TOP, 24.4, STONE, 0.0, 63.1, segments=24)
    kit.cap(2.8, 24.4, 1.6, TRIM, 0.0, 63.1, segments=24, steps=4)

kit.finish("palau_nacional", cell=10.0)
