import math

import kit

MARBLE, MARBLE_SHADE = "marble", "marble_shade"
STONE, STONE_SHADE = "travertine", "travertine_shade"
BRICK = "brick_ochre"
FLOOR, SLAB = STONE_SHADE, 0.2

AXIS, HALF = -0.1, 4.8
X0, X1 = AXIS - HALF, AXIS + HALF
FRONT, DOOR, BACK = 5.5, 0.2, -4.5
STEPS = ((FRONT, 0.25), (5.15, 0.5))
PORCH = 0.5

PILLAR_X, PILLAR = 4.43, 0.365
COLUMN_X, COLUMN_R = 1.87, 0.26
ROW_Y = 4.5
BASE, NECK, CAPITAL, ABACUS = 0.8, 4.71, 5.2, 5.34
ENTABLATURE = (4.0, 5.0)
FRIEZE_TOP, CORNICE_TOP = 5.94, 6.2
FRAGMENT = (3.2, 6.75, 7.15)

ARCH_IN, ARCH_OUT, ARCH_RIM = 1.5, 2.3, 2.55
BUST = [(0.3, 0.0), (0.33, 0.18), (0.24, 0.34), (0.13, 0.4), (0.15, 0.55), (0.1, 0.66), (0.0, 0.7)]

WALL = 0.8
DOOR_FACE = DOOR + 0.45
DOOR_W, DOOR_TOP = 2.33, 3.8
FRAME = 0.4
DOOR_WALL_TOP, FRIEZE_BAND = 4.2, 3.65
LUNETTE = 1.3
CELLA_TOPS = ((DOOR - 0.45, 3.9, ABACUS), (-2.0, DOOR - 0.45, 4.6), (BACK, -2.0, 3.6))

# The baths in their own grid: a across (0 on Bath Street, falling west), b along the long axis into the hill.
BATHS_AT, BATHS_TURN = (-35.3, 3.6), 149.7
BATHS = [
    (0.0, 0.0), (0.8, 16.2), (0.55, 35.5), (0.0, 78.4), (-22.8, 78.2), (-22.9, 84.3), (-38.1, 83.6),
    (-37.6, 60.0), (-37.3, 35.6), (-17.0, 35.4), (-16.8, 30.2), (-16.5, 9.6),
]

# Outline corners i to j, thickness inward, top steps (fraction, height), openings (fraction, width, sill, spring, crown), end extensions.
OUTER = [
    (0, 1, 1.0, [(0.45, 2.2), (1.0, 2.8)], [], (0.0, 0.0)),
    (1, 2, 1.0, [(0.6, 3.0), (1.0, 3.6)], [], (0.0, 0.0)),
    (2, 3, 1.4, [(0.35, 5.0), (0.75, 5.8), (1.0, 6.2)], [(0.55, 2.2, 3.4, 4.5, 5.6)], (0.0, 0.0)),
    (3, 4, 1.4, [(0.4, 6.5), (0.7, 5.6), (1.0, 6.8)], [(0.5, 2.4, 3.6, 4.8, 6.0)], (0.0, 1.4)),
    (4, 5, 1.4, [(1.0, 6.8)], [], (0.0, 0.0)),
    (5, 6, 1.4, [(0.5, 6.5), (1.0, 5.9)], [], (0.0, 0.0)),
    (6, 7, 1.4, [(0.3, 6.2), (0.65, 6.6), (1.0, 5.4)], [(0.3, 2.4, 3.4, 4.6, 5.8), (0.72, 2.4, 3.0, 4.2, 5.4)], (0.0, 0.0)),
    (7, 8, 1.2, [(0.4, 4.6), (1.0, 3.8)], [], (0.0, 0.0)),
    (8, 9, 1.2, [(0.5, 3.6), (1.0, 4.2)], [(0.62, 2.4, 0.0, 2.6, 3.8)], (0.0, 1.2)),
    (9, 10, 1.0, [(1.0, 2.6)], [], (0.0, 0.0)),
    (10, 11, 1.0, [(0.5, 2.4), (1.0, 3.0)], [], (0.0, 0.0)),
]
FRONT_WALL = ((-16.5, 9.6), (0.0, 0.0), 1.4, [(0.12, 3.6), (0.55, 4.1), (1.0, 3.2)])
FRONT_DOORS = ((0.23, 2.2), (0.42, 2.2))
FRONT_DOOR_TOP = 3.0

INNER = [
    ((-17.0, 35.4), (-10.0, 35.5), 1.2, [(1.0, 4.0)], []),
    ((-26.3, 45.0), (-8.8, 45.2), 1.2, [(0.3, 5.2), (1.0, 4.6)], [(0.5, 2.4, 0.0, 2.8, 4.0)]),
    ((-4.3, 45.2), (0.5, 45.4), 1.0, [(1.0, 4.4)], []),
    ((-26.4, 45.0), (-26.5, 60.1), 1.2, [(0.6, 5.0), (1.0, 5.6)], [(0.4, 2.4, 0.0, 2.8, 4.0)]),
    ((-37.6, 60.0), (-20.7, 60.1), 1.2, [(0.5, 5.6), (1.0, 6.0)], [(0.62, 2.6, 0.0, 3.0, 4.3)]),
    ((-20.8, 60.1), (-20.9, 78.1), 1.2, [(0.45, 6.2), (1.0, 5.4)], [(0.55, 2.6, 0.0, 3.0, 4.3)]),
    ((-13.3, 45.1), (-13.5, 61.6), 1.2, [(0.5, 5.6), (1.0, 4.9)], [(0.35, 2.4, 0.0, 2.8, 4.0)]),
    ((-13.5, 61.6), (0.3, 61.7), 1.2, [(0.6, 5.8), (1.0, 6.3)], [(0.45, 2.4, 0.0, 2.8, 4.0)]),
    ((-37.1, 42.0), (-28.6, 42.0), 1.0, [(1.0, 3.0)], []),
    ((-4.5, 21.6), (0.7, 21.6), 0.9, [(1.0, 2.4)], []),
    ((-4.5, 25.8), (0.7, 25.9), 0.9, [(1.0, 2.6)], []),
    ((-4.6, 31.0), (0.5, 31.1), 0.9, [(1.0, 2.4)], []),
    ((-4.4, 35.6), (0.5, 35.6), 0.9, [(1.0, 3.0)], []),
]
HYPOCAUST = ((-36.2, 61.2), (-22.0, 82.2), 2.0, 1.0, 0.8)


def mirrored(xs):
    return [AXIS + s * x for x in xs for s in (-1, 1)]


def half_ring(cx, z, r_in, r_out, segments=16):
    angles = [math.pi * i / segments for i in range(segments + 1)]
    outer = [(cx + r_out * math.cos(a), z + r_out * math.sin(a)) for a in angles]
    return outer + [(cx + r_in * math.cos(a), z + r_in * math.sin(a)) for a in reversed(angles)]


def half_disc(cx, z, r, segments=16):
    return [(cx + r * math.cos(math.pi * i / segments), z + r * math.sin(math.pi * i / segments)) for i in range(segments + 1)]


def steps():
    z0 = 0.0
    for y, z in STEPS:
        kit.box(X0, BACK, z0, X1, y, z, MARBLE)
        z0 = z


def pillar(x):
    y = ROW_Y
    kit.box(x - 0.45, y - 0.45, PORCH, x + 0.45, y + 0.45, BASE, MARBLE)
    kit.box(x - PILLAR, y - PILLAR, BASE, x + PILLAR, y + PILLAR, NECK, MARBLE)
    kit.box(x - 0.42, y - 0.42, NECK, x + 0.42, y + 0.42, CAPITAL, MARBLE)
    kit.box(x - 0.47, y - 0.47, CAPITAL, x + 0.47, y + 0.47, ABACUS, MARBLE)


def column(x):
    y, r = ROW_Y, COLUMN_R
    kit.box(x - 0.4, y - 0.4, PORCH, x + 0.4, y + 0.4, PORCH + 0.12, MARBLE)
    kit.lathe([(r + 0.1, PORCH + 0.12), (r + 0.1, PORCH + 0.2), (r, BASE)], MARBLE, x, y, segments=16)
    kit.cylinder(r, BASE, NECK, MARBLE, x, y, segments=16, top=0.88 * r)
    kit.lathe([(0.88 * r, NECK), (0.3, NECK + 0.25), (0.38, CAPITAL)], MARBLE, x, y, segments=16)
    kit.box(x - 0.42, y - 0.42, CAPITAL, x + 0.42, y + 0.42, ABACUS, MARBLE)


def entablature():
    y0, y1 = ENTABLATURE
    for s in (-1, 1):
        a, b = sorted((AXIS + s * COLUMN_X, AXIS + s * HALF))
        kit.box(a, y0, ABACUS, b, y1, FRIEZE_TOP, MARBLE)
        kit.box(a, y0, FRIEZE_TOP, b, y1 + 0.15, CORNICE_TOP, MARBLE)
        a, b = sorted((AXIS + s * (HALF - WALL), AXIS + s * HALF))
        kit.box(a, DOOR_FACE, ABACUS, b, y0, CORNICE_TOP, MARBLE)
        inner, outer = AXIS + s * FRAGMENT[0], AXIS + s * HALF
        kit.prism([(inner, CORNICE_TOP), (outer, CORNICE_TOP), (outer, FRAGMENT[1]), (inner, FRAGMENT[2])], y0 + 0.1, y1 + 0.1, MARBLE, axis="y")


def arch():
    y0, y1 = ENTABLATURE
    kit.prism(half_ring(AXIS, ABACUS, ARCH_IN, ARCH_OUT), y0 + 0.05, y1 - 0.05, MARBLE, axis="y")
    kit.prism(half_ring(AXIS, ABACUS, ARCH_OUT, ARCH_RIM), y0 - 0.05, y1 + 0.15, MARBLE, axis="y")
    kit.statue(AXIS, y1 - 0.05, ABACUS + ARCH_IN + 0.08, BUST[-1][1], MARBLE, squash=0.7, segments=10, profile=BUST)


def door_wall():
    def body():
        kit.box(X0 + 0.1, DOOR - 0.45, PORCH - 0.05, X1 - 0.1, DOOR_FACE, DOOR_WALL_TOP, MARBLE)

    def cuts():
        kit.box(AXIS - DOOR_W / 2, DOOR - 1.0, PORCH - 0.5, AXIS + DOOR_W / 2, DOOR_FACE + 1.0, DOOR_TOP, MARBLE_SHADE)

    kit.carve(body, cuts)
    with kit.side((X0, DOOR_FACE), (X1, DOOR_FACE)) as length:
        door = kit.opening(DOOR_W, PORCH, DOOR_TOP, DOOR_TOP, u=length / 2)
        kit.surround(door, FRAME, 0.15, MARBLE)
        kit.relief(WALL, length - WALL, FRIEZE_BAND, DOOR_WALL_TOP, 0.2, MARBLE, bottom=True)
    kit.prism(half_ring(AXIS, DOOR_WALL_TOP, LUNETTE, LUNETTE + 0.22), DOOR - 0.1, DOOR_FACE + 0.3, MARBLE, axis="y")
    kit.prism(half_disc(AXIS, DOOR_WALL_TOP, LUNETTE), DOOR - 0.1, DOOR_FACE + 0.05, MARBLE_SHADE, axis="y")


def cella():
    for y0, y1, top in CELLA_TOPS:
        kit.box(X0, y0, PORCH - 0.05, X0 + WALL, y1, top, STONE)
        kit.box(X1 - WALL, y0, PORCH - 0.05, X1, y1, top, STONE)
    kit.box(X0, BACK, PORCH - 0.05, X1, BACK + WALL, CELLA_TOPS[-1][2], STONE)


def temple():
    steps()
    cella()
    door_wall()
    for x in mirrored([PILLAR_X]):
        pillar(x)
    for x in mirrored([COLUMN_X]):
        column(x)
    entablature()
    arch()


def elevation(length, top, e0, e1):
    points = [(-e0, 0.0), (length + e1, 0.0)]
    bounds = [-e0] + [f * length for f, _ in top[:-1]] + [length + e1]
    for i in reversed(range(len(top))):
        points += [(bounds[i + 1], top[i][1]), (bounds[i], top[i][1])]
    return [p for i, p in enumerate(points) if p != points[i - 1]]


# A straight wall a to b, y0..y1 across it (+y is left of a to b), its top stepped as `top`, its openings cut through.
def wall(a, b, y0, y1, top, openings=(), ends=(0.0, 0.0), colour=STONE, reveal=BRICK):
    with kit.side(a, b) as length:
        outline = elevation(length, top, *ends)

        def body():
            kit.prism(outline, y0, y1, colour, axis="y")

        def cuts():
            for f, width, sill, spring, crown in openings:
                kit.prism(kit.opening(width, sill if sill > 0 else -1.0, spring, crown, u=f * length, steps=6), y0 - 1.0, y1 + 1.0, reveal, axis="y")

        if openings:
            kit.carve(body, cuts)
        else:
            body()


def baths():
    with kit.frame(*BATHS_AT, turn=BATHS_TURN):
        kit.prism(BATHS, 0.0, SLAB, FLOOR)
        for i, j, t, top, openings, ends in OUTER:
            wall(BATHS[i], BATHS[j % len(BATHS)], 0.0, t, top, openings, ends)
        a, b, t, top = FRONT_WALL
        doors = [(f, w, 0.0, FRONT_DOOR_TOP, FRONT_DOOR_TOP) for f, w in FRONT_DOORS]
        wall(a, b, 0.0, t, top, doors, reveal=MARBLE)
        with kit.side(a, b) as length:
            for f, w in FRONT_DOORS:
                u0, u1 = f * length - w / 2, f * length + w / 2
                kit.box(u0 - 0.35, -0.15, 0.0, u0, 0.05, FRONT_DOOR_TOP + 0.4, MARBLE)
                kit.box(u1, -0.15, 0.0, u1 + 0.35, 0.05, FRONT_DOOR_TOP + 0.4, MARBLE)
                kit.box(u0 - 0.5, -0.2, FRONT_DOOR_TOP, u1 + 0.5, 0.05, FRONT_DOOR_TOP + 0.45, MARBLE)
        for a, b, t, top, openings in INNER:
            wall(a, b, -t / 2, t / 2, top, openings)
        (a0, b0), (a1, b1), pitch, side, z = HYPOCAUST
        rows, cols = int((b1 - b0) // pitch), int((a1 - a0) // pitch)
        for i in range(cols):
            for j in range(rows):
                a, b = a0 + pitch * (i + 0.5), b0 + pitch * (j + 0.5)
                kit.box(a - side / 2, b - side / 2, SLAB - 0.05, a + side / 2, b + side / 2, z, BRICK)


temple()
baths()

kit.finish("temple_of_hadrian", cell=1.0)
