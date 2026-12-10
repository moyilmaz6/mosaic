import math

import kit

STONE, SHADE = "granite", "piperno"
WHITE = "marble"
ROOF = "lead"

END_X, CORE_X = 21.0, 8.2
WALL = {1: 3.7, -1: 2.7}
CORE = {1: 5.0, -1: 5.2}

COLUMN_R = 0.6
COLUMN_X = (4.0, 5.6, 7.1, 14.4, 20.2)
PEDESTAL = 1.6
SHAFT = (1.95, 9.8)
CAPITAL = 10.7
FRIEZE = 12.6
CORNICE = 14.0
PARAPET = 15.0
ATTIC_BASE = 15.2
ATTIC_X = 6.4
ATTIC = 19.0
ATTIC_CORNICE = 19.7
CROWN = 21.95
PEDIMENT_X, PEDIMENT_RISE = 5.4, 2.2

FLAT_X, FLAT_W, FLAT_HEAD = 17.3, 3.4, 5.6
ARCHES = [(0.0, 5.0), (10.6, 4.8), (-10.6, 4.8)]
SPRING = 6.4
IMPOST = (6.0, 6.4)
PANEL = (7.0, 9.5)


def rect(x0, z0, x1, z1):
    return [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]


# Everything built inside stands on the east face (s = 1, +y) or the west face (s = -1), the face's outward normal along +y.
def facing(s):
    return kit.frame(turn=0.0 if s > 0 else 180.0)


def wall_at(s, x):
    return CORE[s] if abs(x) < CORE_X else WALL[s]


def columns(s):
    return [(sx * x, i < 2 or s > 0) for i, x in enumerate(COLUMN_X) for sx in (1, -1)]


def column_y(s, x):
    return wall_at(s, x) + 0.3


def entablature(s, x0, x1, face, front):
    kit.box(x0, 0.0, CAPITAL, x1, front, FRIEZE, STONE)
    kit.box(x0 - 0.4, 0.0, FRIEZE, x1 + 0.4, front + 0.4, 13.2, STONE)
    kit.box(x0 - 1.0, 0.0, 13.2, x1 + 1.0, front + 0.9, CORNICE, STONE)


def body():
    for s in (1, -1):
        with facing(s):
            wall, core = WALL[s], CORE[s]
            kit.box(-END_X, 0.0, 0.0, END_X, wall, CORNICE, STONE)
            kit.box(-CORE_X, 0.0, 0.0, CORE_X, core, CORNICE, STONE)
            kit.box(-END_X - 0.12, 0.0, 0.0, END_X + 0.12, wall + 0.12, 0.5, STONE)
            kit.box(-CORE_X - 0.12, 0.0, 0.0, CORE_X + 0.12, core + 0.12, 0.5, STONE)
            kit.box(-END_X, 0.0, IMPOST[0], END_X, wall + 0.1, IMPOST[1], STONE)
            kit.box(-CORE_X, 0.0, IMPOST[0], CORE_X, core + 0.1, IMPOST[1], STONE)
            end_front = wall + 0.8 if s > 0 else wall + 0.25
            core_front = column_y(s, 0.0) + 0.52
            entablature(s, -END_X, END_X, wall, end_front)
            entablature(s, -CORE_X, CORE_X, core, core_front)


def cuts():
    for sx in (1, -1):
        x = sx * FLAT_X
        kit.prism(kit.opening(FLAT_W, -1.0, FLAT_HEAD, FLAT_HEAD, u=x), -10.0, 10.0, SHADE, axis="y")
        for s in (1, -1):
            with facing(s):
                kit.prism(rect(x - FLAT_W / 2 - 0.25, -1.0, x + FLAT_W / 2 + 0.25, IMPOST[0]), WALL[s] - 0.3, WALL[s] + 1.0, STONE, axis="y")
    for x, w in ARCHES:
        kit.prism(kit.opening(w, -1.0, SPRING, SPRING + w / 2, u=x, steps=12), -10.0, 10.0, SHADE, axis="y")


def archivolts(s):
    for x, w in ARCHES:
        face = wall_at(s, x)
        r, band = w / 2, 0.5
        angles = [math.pi * i / 16 for i in range(17)]
        ring = [(x + (r + band) * math.cos(a), SPRING + (r + band) * math.sin(a)) for a in angles]
        ring += [(x + r * math.cos(a), SPRING + r * math.sin(a)) for a in reversed(angles)]
        kit.prism(ring, face - 0.05, face + 0.15, STONE, axis="y")
        crown = SPRING + r
        kit.prism([(x - 0.42, crown - 0.3), (x + 0.42, crown - 0.3), (x + 0.6, crown + 1.0), (x - 0.6, crown + 1.0)], face - 0.05, face + 0.4, WHITE, axis="y")
        kit.blob(0.36, 0.42, WHITE, x, face + 0.4, crown + 0.4, segments=8)


# A Ionic capital on (x, y) from z: an echinus, then the abacus with its two volutes looking along y.
def capital(x, y):
    kit.lathe([(0.52, SHAFT[1]), (0.66, SHAFT[1] + 0.35)], WHITE, x, y, segments=16)
    kit.box(x - 0.72, y - 0.7, SHAFT[1] + 0.3, x + 0.72, y + 0.7, CAPITAL - 0.2, WHITE)
    for sx in (1, -1):
        kit.prism(disc(x + sx * 0.72, SHAFT[1] + 0.32, 0.34, 10), y - 0.72, y + 0.72, WHITE, axis="y")
    kit.box(x - 0.85, y - 0.85, CAPITAL - 0.2, x + 0.85, y + 0.85, CAPITAL, WHITE)


def disc(u, z, r, sides=12):
    return [(u + r * math.cos(2 * math.pi * k / sides), z + r * math.sin(2 * math.pi * k / sides)) for k in range(sides)]


def column(x, y):
    kit.box(x - 0.8, 0.0, 0.0, x + 0.8, y + 0.8, PEDESTAL - 0.15, STONE)
    kit.box(x - 0.9, 0.0, PEDESTAL - 0.15, x + 0.9, y + 0.9, PEDESTAL, STONE)
    kit.lathe([(0.8, PEDESTAL), (0.8, PEDESTAL + 0.15), (0.64, SHAFT[0])], STONE, x, y, segments=16)
    kit.cylinder(COLUMN_R, SHAFT[0], SHAFT[1], STONE, x, y, segments=16, top=0.87 * COLUMN_R)
    capital(x, y)


def pilaster(x, face):
    kit.box(x - 0.85, 0.0, 0.0, x + 0.85, face + 0.45, PEDESTAL, STONE)
    kit.box(x - 0.7, 0.0, PEDESTAL, x + 0.7, face + 0.25, SHAFT[1], STONE)
    kit.box(x - 0.8, 0.0, SHAFT[1], x + 0.8, face + 0.4, CAPITAL, WHITE)
    for sx in (1, -1):
        kit.prism(disc(x + sx * 0.72, SHAFT[1] + 0.3, 0.3, 10), face, face + 0.5, WHITE, axis="y")


# The tablet over a flat opening: a white stone panel carrying a garland swag between two knots.
def tablet(x, face):
    z0, z1 = PANEL
    kit.box(x - 1.55, face - 0.1, z0, x + 1.55, face + 0.1, z1, WHITE)
    kit.box(x - 1.3, face, z0 + 0.25, x + 1.3, face + 0.14, z1 - 0.25, "marble_shade")
    swag = [(x - 1.15, face + 0.2, z1 - 0.55), (x - 0.6, face + 0.28, z0 + 0.75), (x, face + 0.3, z0 + 0.55), (x + 0.6, face + 0.28, z0 + 0.75), (x + 1.15, face + 0.2, z1 - 0.55)]
    kit.tube(swag, [0.0, 0.32, 0.36, 0.32, 0.0], WHITE, segments=6)
    for sx in (1, -1):
        kit.blob(0.3, 0.3, WHITE, x + sx * 1.0, face + 0.2, z1 - 0.55, segments=6, steps=3)


# Two banners on poles fanning out from (x, y, z), their cloths hanging inward from the tips.
def flags(x, y, z, spread, height, cloth=1.0):
    for k in (-1, 1):
        tip = (x + k * spread, y, z + height)
        kit.bar((x + k * 0.15, y, z), tip, 0.1, WHITE, sides=4)
        with kit.frame(*tip):
            kit.prism([(0.0, 0.05), (-k * 0.1, -cloth), (-k * 0.9 * cloth, -0.75 * cloth), (-k * 0.8 * cloth, 0.15)], -0.1, 0.1, WHITE, axis="y")


# A child beside a trophy of arms: helmet, round shield and two banners.
def child_group(x, y, z):
    kit.box(x - 1.0, y - 0.6, z, x + 1.0, y + 0.6, z + 0.35, WHITE)
    kit.statue(x - 0.45, y + 0.1, z + 0.35, 1.9, WHITE, squash=0.8, width=1.4, segments=8)
    kit.lathe([(0.45, z + 0.35), (0.35, z + 1.2), (0.5, z + 1.7), (0.3, z + 1.95), (0.0, z + 2.0)], WHITE, x + 0.45, y - 0.1, segments=8, squash=0.7)
    kit.prism(disc(x + 0.45, z + 1.05, 0.6, 12), y + 0.15, y + 0.35, WHITE, axis="y")
    kit.blob(0.32, 0.38, WHITE, x + 0.45, y - 0.1, z + 2.3, segments=8)
    flags(x + 0.45, y - 0.2, z + 1.6, 1.1, 1.5)


# An empty armour raised as a trophy: the cuirass, the crested helmet and banners spread like wings.
def armour(x, y, z):
    kit.box(x - 1.1, y - 0.75, z, x + 1.1, y + 0.75, z + 0.45, WHITE)
    kit.lathe([(0.7, z + 0.45), (0.55, z + 0.95), (0.75, z + 1.8), (0.5, z + 2.15), (0.0, z + 2.2)], WHITE, x, y, segments=10, squash=0.7)
    kit.blob(0.38, 0.45, WHITE, x, y, z + 2.6, segments=8)
    kit.prism([(-0.12, z + 2.8), (0.12, z + 2.8), (0.3, z + 3.5), (-0.35, z + 3.3)], y - 0.12, y + 0.12, WHITE, axis="y")
    flags(x, y - 0.25, z + 1.2, 1.5, 1.6, cloth=1.2)


# The royal arms over the east pediment: the crowned shield on its cartouche between Fame and a child.
def royal_arms(y):
    apex = ATTIC_CORNICE + PEDIMENT_RISE
    z0 = apex - 0.9
    kit.box(-1.3, y - 0.6, z0, 1.3, y + 0.45, z0 + 0.7, WHITE)
    kit.prism(disc(0.0, z0 + 1.95, 1.5, 20), y - 0.55, y - 0.3, WHITE, axis="y")
    shield = [(0.0, z0 + 0.55), (0.75, z0 + 0.75), (1.15, z0 + 1.3), (1.2, z0 + 2.95), (-1.2, z0 + 2.95), (-1.15, z0 + 1.3), (-0.75, z0 + 0.75)]
    kit.prism(shield, y - 0.3, y + 0.25, WHITE, axis="y")
    kit.lathe([(0.8, z0 + 2.95), (0.9, z0 + 3.35), (0.0, z0 + 3.35)], WHITE, 0.0, y - 0.1, segments=12, squash=0.6)
    for k in range(5):
        a = math.pi * (0.1 + 0.2 * k)
        kit.needle(0.75 * math.cos(a), y - 0.1 + 0.45 * math.sin(a), z0 + 3.3, z0 + 3.75, 0.16, WHITE, sides=4)
    kit.bar((0.0, y - 0.1, z0 + 3.3), (0.0, y - 0.1, z0 + 3.95), 0.12, WHITE, sides=4)
    kit.blob(0.2, 0.2, WHITE, 0.0, y - 0.1, z0 + 4.0, segments=6, steps=3)
    slope = PEDIMENT_RISE / PEDIMENT_X
    fame_x, child_x = -2.1, 2.0
    fz = apex - slope * abs(fame_x) - 0.2
    kit.statue(fame_x, y - 0.3, fz, 2.8, WHITE, squash=0.7, width=1.25, segments=8)
    with kit.frame(fame_x, y - 0.6, fz):
        kit.prism([(0.1, 1.5), (-0.9, 2.2), (-1.4, 3.3), (-0.5, 2.7), (0.2, 2.2)], -0.1, 0.1, WHITE, axis="y")
    kit.bar((fame_x + 0.35, y - 0.3, fz + 2.2), (fame_x + 1.0, y - 0.3, fz + 3.0), 0.14, WHITE, sides=6)
    kit.statue(child_x, y - 0.2, apex - slope * abs(child_x) - 0.2, 1.7, WHITE, squash=0.8, width=1.35, segments=8)


# A warrior reclining on the slope of the west pediment, its head toward the middle (side = 1: the +x slope).
def reclining(side, y):
    slope = PEDIMENT_RISE / PEDIMENT_X

    def on(x):
        return ATTIC_CORNICE + PEDIMENT_RISE - slope * abs(x)

    x0, x1 = side * 4.6, side * 1.9
    kit.tube([(x0, y, on(x0) + 0.1), (x0 * 0.8 + x1 * 0.2, y, on(x0) + 0.4), (x1 + side * 0.6, y, on(x1) + 0.55), (x1, y, on(x1) + 0.6)], [0.0, 0.4, 0.5, 0.0], WHITE, segments=8)
    kit.lathe([(0.55, on(x1) + 0.1), (0.6, on(x1) + 0.9), (0.38, on(x1) + 1.6), (0.0, on(x1) + 1.7)], WHITE, x1 + side * 0.3, y, segments=10, squash=0.75)
    kit.blob(0.33, 0.4, WHITE, x1 + side * 0.3, y, on(x1) + 2.05, segments=8)
    kit.prism([(-0.1, on(x1) + 2.2), (0.1, on(x1) + 2.2), (0.2, on(x1) + 2.85), (-0.25, on(x1) + 2.65)], y - 0.1, y + 0.1, WHITE, axis="y")
    kit.prism(disc(x1 + side * 1.2, on(x1) + 0.4, 0.6, 12), y + 0.25, y + 0.45, WHITE, axis="y")
    kit.bar((x1 + side * 0.9, y - 0.1, on(x1) + 0.6), (x1 + side * 2.4, y - 0.1, on(x1) + 2.0), 0.1, WHITE, sides=4)
    with kit.frame(x1 + side * 2.4, y - 0.1, on(x1) + 2.0):
        kit.prism([(0.0, 0.0), (side * 0.2, -0.9), (side * 0.95, -0.55), (side * 0.8, 0.2)], -0.08, 0.08, WHITE, axis="y")


def attic(s):
    core = CORE[s]
    kit.box(-ATTIC_X - 0.6, 0.0, CORNICE, ATTIC_X + 0.6, core + 0.4, ATTIC_BASE, STONE)
    kit.box(-ATTIC_X, 0.0, ATTIC_BASE, ATTIC_X, core + 0.1, ATTIC, STONE)
    for x in (-5.9, -3.9, 3.9, 5.9):
        kit.box(x - 0.5, 0.0, ATTIC_BASE, x + 0.5, core + 0.35, ATTIC, STONE)
    for x in (-3.9, 3.9):
        kit.box(x - 0.28, core, 16.0, x + 0.28, core + 0.42, 18.1, WHITE)
        kit.box(x - 0.35, core, 18.4, x + 0.35, core + 0.5, ATTIC, WHITE)
    kit.box(-2.3, core, 16.2, 2.3, core + 0.18, 17.9, WHITE)
    kit.box(-ATTIC_X - 0.3, 0.0, ATTIC, ATTIC_X + 0.3, core + 0.45, ATTIC + 0.35, STONE)
    kit.box(-ATTIC_X - 0.6, 0.0, ATTIC + 0.35, ATTIC_X + 0.6, core + 0.75, ATTIC_CORNICE, STONE)
    for sx in (1, -1):
        scroll = [(ATTIC_X - 0.1, ATTIC_BASE), (ATTIC_X + 1.15, ATTIC_BASE), (ATTIC_X + 1.15, ATTIC_BASE + 0.45)]
        scroll += [(ATTIC_X + 0.15 + math.cos(a) * 1.0, ATTIC_BASE + 0.45 + math.sin(a) * 1.3) for a in (0.3, 0.7, 1.1, 1.5)]
        scroll += [(ATTIC_X - 0.1, ATTIC_BASE + 1.9)]
        with kit.frame(mirror=sx < 0):
            kit.prism(scroll, 0.0, core - 0.3, STONE, axis="y")
            kit.prism(disc(ATTIC_X + 0.55, ATTIC_BASE + 0.65, 0.4, 12), core - 0.3, core - 0.1, WHITE, axis="y")
    kit.pediment(-PEDIMENT_X, PEDIMENT_X, core - 1.2, core + 0.65, ATTIC_CORNICE, PEDIMENT_RISE, STONE, ROOF, SHADE, depth=0.45, frame=0.42)


def roof():
    arc = kit.segmental(-ATTIC_X - 0.3, ATTIC_X + 0.3, ATTIC_CORNICE, CROWN - ATTIC_CORNICE, steps=16)
    edges = [ROOF] * (len(arc) - 1) + [STONE]
    kit.prism(arc, -CORE[-1] + 0.2, CORE[1] - 0.2, ROOF, axis="y", cap=STONE, base=STONE, edges=edges)


def parapet():
    for sx in (1, -1):
        x0, x1 = sorted((sx * (CORE_X - 0.5), sx * END_X))
        kit.box(x0, -WALL[-1], CORNICE, x1, WALL[1], PARAPET, STONE)
        kit.box(x0 - (0.1 if sx < 0 else 0.0), -WALL[-1] - 0.1, PARAPET, x1 + (0.1 if sx > 0 else 0.0), WALL[1] + 0.1, ATTIC_BASE, STONE)


def face(s):
    archivolts(s)
    for x, free in columns(s):
        if free:
            column(x, column_y(s, x))
        else:
            pilaster(x, wall_at(s, x))
    for sx in (1, -1):
        tablet(sx * FLAT_X, WALL[s])
    attic(s)
    for x in (-20.2, -14.4, 14.4, 20.2):
        if s > 0:
            child_group(x, WALL[s] - 0.8, ATTIC_BASE)
        else:
            armour(x, WALL[s] - 1.0, ATTIC_BASE)
    if s > 0:
        royal_arms(CORE[s] - 0.2)
    else:
        for side in (1, -1):
            reclining(side, CORE[s] - 0.6)


kit.carve(body, cuts)
parapet()
roof()
for s in (1, -1):
    with facing(s):
        face(s)

kit.finish("puerta_de_alcala", cell=1.0)
