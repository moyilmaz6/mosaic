import math

from mathutils import Vector

import kit

WALL, BEAST, PANEL, GLASS, ROOF, METAL = "concrete", "concrete", "verde", "glass", "lead", "anthracite"

# The plan in the model's frame (turn 126: +y toward Bankova Street), from OpenStreetMap's way 23708614 (Bankova 10).
CHORD = ((12.92, -2.39), (5.38, -8.08))
BULGE = 2.0
STAIR_FRONT, PORCH_FRONT, CABINET_FRONT = 14.2, 21.3, 23.62
PORCH_X, CABINET_X = (-8.53, 2.45), (2.45, 13.15)

PLINTH, CORNICE, EAVES, PARAPET, ROOF_TOP, ATTIC = 1.4, 13.8, 14.5, 16.2, 15.0, 18.2
FLOORS = [(2.1, 5.0), (6.4, 9.3), (10.6, 12.9)]
BALCONIES = (5.6, 9.9)

PORCH_CX, PORCH_W, PORCH_DEPTH = -4.4, 8.0, 1.5
PORCH_COLUMNS = (-7.9, -6.3, -2.5, -0.9)
CABINET_COLUMNS = (5.8, 9.4)
TOWER = (-0.4, 2.45, 19.4)
TOWER_FRONT = 21.8
DOME = (-9.0, 9.5, 3.2)


def arc(a, b, bulge, steps):
    a, b = Vector(a), Vector(b)
    d = b - a
    out = Vector((-d.y, d.x)).normalized()
    half = d.length / 2
    radius = (half * half + bulge * bulge) / (2 * bulge)
    centre = (a + b) / 2 - out * (radius - bulge)
    start = math.atan2(*(a - centre).yx)
    turn = math.atan2(*(b - centre).yx) - start
    turn = (turn + math.pi) % (2 * math.pi) - math.pi
    return [tuple(centre + Vector((math.cos(start + turn * i / steps), math.sin(start + turn * i / steps))) * radius) for i in range(steps + 1)]


ARC = arc(*CHORD, BULGE, 6)
OUTLINE = [
    (-12.97, STAIR_FRONT),
    (PORCH_X[0], STAIR_FRONT),
    (PORCH_X[0], PORCH_FRONT),
    (PORCH_X[1], PORCH_FRONT),
    (CABINET_X[0], CABINET_FRONT),
    (CABINET_X[1], CABINET_FRONT),
    *ARC,
    (5.6, -22.22),
    (-12.5, -23.5),
]
FACES = list(zip(OUTLINE, OUTLINE[1:] + OUTLINE[:1]))
STAIR, PORCH, CABINET, SIDE = 0, 2, 4, 5
WING, BACK, FLANK = 6 + len(ARC) - 1, 7 + len(ARC) - 1, 8 + len(ARC) - 1
ARC_FACES = range(6, 6 + len(ARC) - 1)


def length(i):
    a, b = FACES[i]
    return math.dist(a, b)


def at(i, u, v=0.0):
    a, b = (Vector(p) for p in FACES[i])
    d = (b - a).normalized()
    p = a + d * u + Vector((-d.y, d.x)) * v
    return (p.x, p.y)


def facing(i):
    a, b = FACES[i]
    return math.degrees(math.atan2(-(b[1] - a[1]), b[0] - a[0]))


def windows():
    side_us = [2.6 + 3.5 * k for k in range(7)]
    flank_us = [2.4 + 3.65 * k for k in range(10)]
    plan = {
        CABINET: [(u, 1.5) for u in (1.85, 8.35)] + [(5.15, 1.9)],
        SIDE: [(u, 1.5) for u in side_us],
        WING: [(u, 1.5) for u in (3.0, 7.0, 11.0)],
        BACK: [(u, 1.5) for u in (2.5, 6.0, 9.5, 12.7, 15.8)],
        FLANK: [(u, 1.5) for u in flank_us],
    }
    for face in ARC_FACES:
        plan[face] = [(length(face) / 2, 1.0)]
    return plan


def body():
    kit.prism(OUTLINE, 0.0, CORNICE, WALL)
    x0, x1, top = TOWER
    kit.box(x0, 18.2, 0.0, x1, TOWER_FRONT, top, WALL)


def cuts():
    for face, bays in windows().items():
        with kit.side(*FACES[face]):
            for u, w in bays:
                for sill, head in FLOORS:
                    kit.hole(kit.opening(w, sill, head, head, u=u), 0.5, WALL, GLASS)
    with kit.side(*FACES[PORCH]):
        u = PORCH_CX - PORCH_X[0]
        kit.hole(kit.opening(1.8, PLINTH, 5.2, 5.2, u=u), 0.6, WALL, GLASS)
    x0, x1, _ = TOWER
    with kit.side((x0, TOWER_FRONT), (x1, TOWER_FRONT)) as run:
        for sill, head in FLOORS:
            kit.hole(kit.opening(1.3, sill, head, head, u=run / 2), 0.5, WALL, GLASS)
    with kit.side(*FACES[STAIR]) as run:
        kit.hole(kit.opening(1.9, 6.0, 12.4, 13.0, u=run / 2), 0.5, WALL, GLASS)
        kit.hole(kit.opening(1.4, 2.1, 5.0, 5.0, u=run / 2), 0.5, WALL, GLASS)


def panels():
    picks = {SIDE: [4.35, 11.35, 18.35], WING: [5.0, 9.0], BACK: [4.25, 11.1], FLANK: [4.2, 11.5, 18.8, 26.1, 33.4]}
    for face, us in picks.items():
        with kit.side(*FACES[face]):
            for u in us:
                kit.relief(u - 0.6, u + 0.6, FLOORS[0][0], FLOORS[-1][1], 0.08, PANEL)


def shell():
    kit.prism(kit.offset(OUTLINE, 0.15), 0.0, 1.2, WALL)
    kit.prism(kit.offset(OUTLINE, 0.45), CORNICE, EAVES, WALL)
    kit.prism(kit.offset(OUTLINE, -0.3), EAVES, ROOF_TOP, ROOF)
    kit.wall(kit.Loop(OUTLINE), EAVES, PARAPET, 0.5, WALL)
    for i in (CABINET, SIDE):
        with kit.side(*FACES[i]) as run:
            u0, u1 = (0.0, run) if i == CABINET else (0.0, 4.5)
            kit.box(u0, -1.3, PARAPET, u1, 0.0, ATTIC - 0.3, WALL)
            kit.box(u0, -1.3, ATTIC - 0.3, u1, 0.15, ATTIC, WALL)
    with kit.side(*FACES[SIDE]):
        kit.box(10.5, -2.8, ROOF_TOP, 15.5, 0.0, 17.6, WALL)
        kit.box(10.3, -2.8, 17.6, 15.7, 0.15, 17.9, WALL)
    x0, x1, top = TOWER
    kit.box(x0 - 0.2, 18.0, top, x1 + 0.2, TOWER_FRONT + 0.2, top + 0.35, WALL)


def balconies():
    for z in BALCONIES:
        kit.strip(ARC, 0.0, 1.3, z, z + 0.3, WALL)
        kit.strip(ARC, 1.15, 1.3, z + 0.3, z + 1.3, METAL)


def porch():
    x0, x1 = PORCH_CX - PORCH_W / 2, PORCH_CX + PORCH_W / 2
    front = PORCH_FRONT + PORCH_DEPTH
    kit.box(x0, PORCH_FRONT - 0.1, 0.0, x1, front, PLINTH, WALL)
    for k in range(6):
        r, z = 1.6 + 0.42 * (k + 1), PLINTH * (6 - k) / 7
        half = [(PORCH_CX + r * math.cos(math.pi * i / 16), front - 0.05 + r * math.sin(math.pi * i / 16)) for i in range(17)]
        kit.prism(half, 0.0, z, WALL)
    for x in PORCH_COLUMNS:
        kit.column(x, front - 0.55, PLINTH, 8.8, 0.5, WALL, segments=12)
        finial(x, front - 0.55, 10.9)
    kit.box(x0, PORCH_FRONT - 0.1, 10.2, x1, front, 10.9, WALL)
    kit.box(x0, PORCH_FRONT - 0.1, 10.9, x1, PORCH_FRONT + 0.6, 12.0, WALL)


def finial(x, y, z):
    kit.lathe([(0.55, z), (0.6, z + 0.35), (0.45, z + 0.7), (0.5, z + 1.2), (0.25, z + 1.9), (0.0, z + 2.3)], BEAST, x, y, segments=10)


def cabinet_columns():
    for x in CABINET_COLUMNS:
        y = CABINET_FRONT + 0.3
        kit.column(x, y, 0.0, 10.2, 0.55, WALL, segments=12)
        seated(x, y + 0.1, 10.2, 1.7, 0.0)


def dome():
    x, y, r = DOME
    kit.cylinder(r + 0.2, ROOF_TOP - 0.2, ROOF_TOP + 1.2, WALL, x, y, segments=24, smooth=False)
    profile = [(r * math.cos(math.pi / 2 * i / 8), ROOF_TOP + 1.2 + 3.0 * math.sin(math.pi / 2 * i / 8)) for i in range(9)]
    kit.lathe(profile, METAL, x, y, segments=32)
    kit.ribs(profile[:-1], 12, 0.25, 0.15, METAL, x, y)
    kit.lathe([(0.35, ROOF_TOP + 4.1), (0.5, ROOF_TOP + 4.6), (0.0, ROOF_TOP + 5.2)], BEAST, x, y, segments=10)


# A figure `h` tall seated on a rock at (x, y, z), facing `turn`.
def seated(x, y, z, h, turn):
    with kit.frame(x, y, z, turn):
        kit.clumps([(0.0, 0.0, 0.2 * h, 0.35 * h, 0.3 * h, 0.22 * h), (0.0, 0.12 * h, 0.35 * h, 0.22 * h, 0.25 * h, 0.15 * h)], BEAST, frequency=2)
        kit.lathe([(0.2 * h, 0.35 * h), (0.17 * h, 0.7 * h), (0.07 * h, 0.78 * h), (0.11 * h, 0.85 * h), (0.0, h)], BEAST, segments=8, squash=0.75)


# A nereid riding a dolphin at (x, y, z), the dolphin's head toward `turn`, the woman `h` tall with her arms up.
def nereid(x, y, z, h, turn, arms=True):
    s = h / 3.0
    with kit.frame(x, y, z, turn):
        body = [(0.0, -1.7 * s, 0.9 * s), (0.0, -1.1 * s, 0.35 * s), (0.0, -0.2 * s, 0.4 * s), (0.0, 0.7 * s, 0.75 * s), (0.0, 1.3 * s, 0.55 * s), (0.0, 1.7 * s, 0.25 * s)]
        kit.tube(body, [0.2 * s, 0.45 * s, 0.55 * s, 0.5 * s, 0.32 * s, 0.12 * s], BEAST, segments=8)
        kit.prism([(-0.6 * s, 1.5 * s), (0.6 * s, 1.5 * s), (0.0, 0.8 * s)], -1.85 * s, -1.6 * s, BEAST, axis="y")
        kit.statue(0.0, -0.1 * s, 0.8 * s, 2.2 * s, BEAST, squash=0.7, segments=8)
        if arms:
            for sx in (1, -1):
                kit.tube([(sx * 0.3 * s, -0.1 * s, 2.45 * s), (sx * 0.55 * s, 0.0, 2.9 * s), (sx * 0.5 * s, 0.1 * s, 3.4 * s)], [0.14 * s, 0.12 * s, 0.1 * s], BEAST, segments=6, cap=True)


# A giant frog crouching at (x, y, z), `s` long, facing `turn`.
def frog(x, y, z, s, turn):
    with kit.frame(x, y, z, turn):
        lobes = [
            (0.0, -0.1 * s, 0.38 * s, 0.38 * s, 0.45 * s, 0.36 * s),
            (0.0, 0.25 * s, 0.7 * s, 0.33 * s, 0.27 * s, 0.24 * s),
            (0.18 * s, 0.3 * s, 0.93 * s, 0.12 * s, 0.12 * s, 0.12 * s),
            (-0.18 * s, 0.3 * s, 0.93 * s, 0.12 * s, 0.12 * s, 0.12 * s),
            (0.25 * s, 0.3 * s, 0.25 * s, 0.1 * s, 0.1 * s, 0.27 * s),
            (-0.25 * s, 0.3 * s, 0.25 * s, 0.1 * s, 0.1 * s, 0.27 * s),
            (0.38 * s, -0.3 * s, 0.2 * s, 0.2 * s, 0.35 * s, 0.2 * s),
            (-0.38 * s, -0.3 * s, 0.2 * s, 0.2 * s, 0.35 * s, 0.2 * s),
        ]
        kit.clumps(lobes, BEAST, frequency=2)


# An elephant's head on a wall face (inside kit.side), at u and z, `s` x life: ears out, trunk hanging, tusks forward.
def elephant(u, z, s):
    with kit.frame(u, 0.0, z):
        kit.clumps(
            [(0.0, 0.45 * s, 0.0, 0.5 * s, 0.5 * s, 0.55 * s), (0.6 * s, 0.25 * s, 0.05 * s, 0.45 * s, 0.14 * s, 0.6 * s), (-0.6 * s, 0.25 * s, 0.05 * s, 0.45 * s, 0.14 * s, 0.6 * s)],
            BEAST,
            frequency=2,
        )
        kit.tube([(0.0, 0.85 * s, -0.15 * s), (0.0, 1.0 * s, -0.6 * s), (0.0, 0.95 * s, -1.05 * s), (0.0, 1.15 * s, -1.35 * s)], [0.24 * s, 0.19 * s, 0.15 * s, 0.12 * s], BEAST, segments=6, cap=True)
        for sx in (1, -1):
            kit.tube([(sx * 0.22 * s, 0.75 * s, -0.35 * s), (sx * 0.28 * s, 1.15 * s, -0.5 * s), (sx * 0.3 * s, 1.4 * s, -0.25 * s)], [0.09 * s, 0.07 * s, 0.03 * s], BEAST, segments=5)


# A rhinoceros head on a wall face at u and z, `s` x life, its horn up.
def rhino(u, z, s):
    with kit.frame(u, 0.0, z):
        kit.clumps([(0.0, 0.5 * s, 0.0, 0.42 * s, 0.6 * s, 0.4 * s), (0.25 * s, 0.25 * s, 0.4 * s, 0.1 * s, 0.08 * s, 0.18 * s), (-0.25 * s, 0.25 * s, 0.4 * s, 0.1 * s, 0.08 * s, 0.18 * s)], BEAST, frequency=2)
        kit.tube([(0.0, 0.85 * s, 0.2 * s), (0.0, 1.05 * s, 0.6 * s), (0.0, 0.98 * s, 0.95 * s)], [0.2 * s, 0.11 * s, 0.0], BEAST, segments=6)


# An antelope's head on a wall face at u and z, `s` x life, its long horns swept up and back.
def antelope(u, z, s):
    with kit.frame(u, 0.0, z):
        kit.clumps([(0.0, 0.4 * s, 0.0, 0.3 * s, 0.35 * s, 0.4 * s), (0.0, 0.65 * s, -0.35 * s, 0.2 * s, 0.25 * s, 0.25 * s)], BEAST, frequency=2)
        for sx in (1, -1):
            kit.tube([(sx * 0.15 * s, 0.35 * s, 0.3 * s), (sx * 0.3 * s, 0.3 * s, 0.9 * s), (sx * 0.4 * s, 0.15 * s, 1.5 * s)], [0.12 * s, 0.09 * s, 0.0], BEAST, segments=5)


# An eagle with spread wings standing at (x, y, z), facing `turn`, `span` across.
def eagle(x, y, z, span, turn):
    s = span / 4.0
    with kit.frame(x, y, z, turn):
        kit.clumps([(0.0, 0.0, 0.7 * s, 0.4 * s, 0.4 * s, 0.75 * s), (0.0, 0.2 * s, 1.55 * s, 0.22 * s, 0.25 * s, 0.22 * s)], BEAST, frequency=2)
        for sx in (1, -1):
            wing = [(0.2 * s, 0.8 * s), (1.2 * s, 1.5 * s), (2.0 * s, 2.3 * s), (1.7 * s, 1.4 * s), (1.0 * s, 0.6 * s), (0.2 * s, 0.3 * s)]
            kit.prism([(sx * u, w) for u, w in wing], -0.12 * s, 0.12 * s, BEAST, axis="y")


# The great corner group over the Bankova front's south-west corner: a heap of sea beasts under a nereid, a fish's tail hanging down the corner.
def corner_group():
    x, y = CABINET_X[1], CABINET_FRONT
    kit.box(x - 2.8, y - 2.8, ROOF_TOP, x, y, ATTIC + 0.4, WALL)
    with kit.frame(x - 1.2, y - 1.2, ATTIC + 0.4, 45.0):
        kit.clumps([(0.0, 0.0, 0.6, 1.4, 1.4, 1.0), (0.8, 0.9, 1.1, 0.8, 0.8, 0.9), (-0.9, 0.4, 1.2, 0.7, 0.8, 0.8), (0.4, -0.8, 1.1, 0.8, 0.7, 0.8)], BEAST, frequency=2)
    nereid(x - 1.3, y - 1.3, ATTIC + 1.8, 3.8, 45.0)
    tail = [(x + 0.2, y + 0.2, 19.6), (x + 0.7, y + 0.7, 17.4), (x + 0.85, y + 0.85, 15.0), (x + 0.6, y + 0.6, 12.8), (x + 0.85, y + 0.85, 10.8), (x + 1.3, y + 1.3, 9.6)]
    kit.tube(tail, [0.7, 0.62, 0.55, 0.45, 0.35, 0.2], BEAST, segments=8)
    with kit.frame(x + 1.35, y + 1.35, 9.6, 45.0):
        kit.prism([(-1.0, -0.7), (1.0, -0.7), (0.0, 0.3)], -0.2, 0.2, BEAST, axis="x")


# Frogs `s` long crouching on blocks along the parapet of face i, at each u.
def frogs(i, us, s, z=PARAPET):
    with kit.side(*FACES[i]):
        for u in us:
            if z == PARAPET:
                kit.box(u - 0.7, -1.4, EAVES, u + 0.7, 0.0, PARAPET, WALL)
            frog(u, -0.6, z, s, 0.0)


def roofline():
    corner_group()
    frogs(CABINET, (1.8, 4.3, 6.8), 2.2, z=ATTIC)
    with kit.side(*FACES[CABINET]):
        seated(0.6, -0.6, ATTIC, 3.0, 0.0)
    x0, x1, top = TOWER
    for x in (x0 + 0.3, x1 - 0.3):
        kit.box(x - 0.5, TOWER_FRONT - 1.0, top + 0.35, x + 0.5, TOWER_FRONT, top + 0.9, WALL)
        kit.needle(x, TOWER_FRONT - 0.5, top + 0.9, top + 5.0, 0.55, BEAST)
    nereid((x0 + x1) / 2, 19.8, top + 0.35, 3.2, facing(PORCH))
    frogs(PORCH, (1.4, 4.1, 6.8), 1.9)
    frogs(SIDE, (6.5, 20.5), 2.0)
    with kit.side(*FACES[SIDE]):
        frog(11.6, -0.6, 17.9, 2.0, 0.0)
        frog(14.4, -0.6, 17.9, 2.0, 0.0)
        nereid(13.0, -1.7, 17.9, 3.4, 90.0)
    a = FACES[SIDE][1]
    kit.box(a[0] - 2.4, a[1], ROOF_TOP, a[0], a[1] + 2.4, 17.2, WALL)
    nereid(a[0] - 1.2, a[1] + 1.2, 17.2, 3.4, facing(SIDE) - 30.0)
    kit.box(3.3, -22.2, ROOF_TOP, 5.6, -19.9, 17.0, WALL)
    kit.box(-12.5, -23.4, ROOF_TOP, -10.2, -21.1, 17.0, WALL)
    nereid(4.45, -21.05, 17.0, 3.2, facing(BACK) + 50.0)
    seated(-11.35, -22.25, 17.0, 3.0, facing(BACK) - 40.0)
    frogs(BACK, (7.75, 11.1), 1.9)
    frogs(WING, (7.0,), 1.9)
    frogs(FLANK, (8.0, 15.5, 23.0, 30.5), 1.9)
    kit.box(-12.97, STAIR_FRONT - 2.2, PARAPET, -10.8, STAIR_FRONT, 17.0, WALL)
    seated(-11.9, STAIR_FRONT - 1.0, 17.0, 3.0, 0.0)
    eagle(-8.9, STAIR_FRONT - 0.3, PARAPET, 5.0, 0.0)


def beasts():
    with kit.side(*FACES[BACK]):
        for u in (4.25, 7.75, 14.25):
            elephant(u, 12.6, 1.3)
    with kit.side(*FACES[WING]):
        for u in (5.0, 9.0):
            elephant(u, 12.6, 1.3)
    with kit.side(*FACES[SIDE]):
        for u in (7.85, 14.85, 21.85):
            rhino(u, 8.6, 1.3)
    with kit.side(*FACES[FLANK]):
        for u in (7.875, 15.175, 22.475, 29.775):
            antelope(u, 8.6, 1.3)
    with kit.side(*FACES[CABINET]):
        for u in (0.6, 9.9):
            antelope(u, 9.2, 1.1)


kit.carve(body, cuts)
panels()
shell()
balconies()
porch()
cabinet_columns()
dome()
roofline()
beasts()

kit.finish("house_with_chimeras", cell=2.0)
