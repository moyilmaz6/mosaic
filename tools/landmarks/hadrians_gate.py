import math

import kit

STONE, STONE_SHADE = "travertine", "travertine_shade"
COLUMN = "marble"
TOWER, TOWER_SHADE, VOID = "limestone", "limestone_shade", "void"

GATE_X, GATE_Y = 0.3, -0.45
HALF_W, HALF_D, BURY = 9.4, 2.3, 0.25

ARCH_W, SPRING, CROWN = 3.9, 4.1, 6.05
ARCHES = (-5.7, 0.0, 5.7)
COLUMNS = (-8.525, -2.85, 2.85, 8.525)
COLUMN_OUT = 1.9

PEDESTAL = (0.35, 2.0, 2.3)
SHAFT = (2.55, 5.95)
CAPITAL = 6.45
ABACUS = 6.65
FRIEZE = 7.4
CORNICE = 7.95
BLOCK = 8.35

NORTH = [(-17.7, 4.5), (-9.1, 4.5), (-9.1, -9.9), (-17.7, -9.9)]
SOUTH = [(9.7, 4.3), (18.1, 4.3), (18.1, -10.1), (9.7, -10.1)]


def edges(points):
    return list(zip(points, points[1:] + points[:1]))


def outward(plan):
    return plan[::-1] if sum(a[0] * b[1] - b[0] * a[1] for a, b in edges(plan)) > 0 else plan


# Everything built inside stands on the outer face (s = 1, +y) or the city face (s = -1), its outward normal along +y.
def facing(s):
    return kit.frame(turn=0.0 if s > 0 else 180.0)


def ring(x, r, band, spring, segments=12):
    angles = [math.pi * i / segments for i in range(segments + 1)]
    outer = [(x + (r + band) * math.cos(a), spring + (r + band) * math.sin(a)) for a in angles]
    return outer + [(x + r * math.cos(a), spring + r * math.sin(a)) for a in reversed(angles)]


def gate_body():
    kit.box(-HALF_W - BURY, -HALF_D, 0.0, HALF_W + BURY, HALF_D, CORNICE, STONE)


def gate_cuts():
    for x in ARCHES:
        kit.prism(kit.opening(ARCH_W, -1.0, SPRING, CROWN, u=x, steps=8), -HALF_D - 1.0, HALF_D + 1.0, STONE_SHADE, axis="y")


def piers():
    edges_x = [-HALF_W] + [e for x in ARCHES for e in (x - ARCH_W / 2, x + ARCH_W / 2)] + [HALF_W]
    for x0, x1 in zip(edges_x[::2], edges_x[1::2]):
        kit.box(x0 - (BURY if x0 <= -HALF_W else 0.0), HALF_D - 0.1, SPRING - 0.35, x1 + (BURY if x1 >= HALF_W else 0.0), HALF_D + 0.15, SPRING, STONE)
    for x in ARCHES:
        kit.prism(ring(x, ARCH_W / 2, 0.45, SPRING), HALF_D - 0.05, HALF_D + 0.18, STONE, axis="y")
    kit.box(-HALF_W - BURY, HALF_D - 0.1, ABACUS, HALF_W + BURY, HALF_D + 0.12, ABACUS + 0.4, STONE)
    kit.box(-HALF_W - BURY, HALF_D - 0.1, FRIEZE, HALF_W + BURY, HALF_D + 0.5, CORNICE, STONE)


def order(x):
    y = HALF_D + COLUMN_OUT
    kit.box(x - 0.55, HALF_D - 0.1, 0.0, x + 0.55, HALF_D + 0.2, ABACUS, STONE)
    kit.box(x - 0.72, y - 0.72, 0.0, x + 0.72, y + 0.72, PEDESTAL[0], STONE)
    kit.box(x - 0.6, y - 0.6, PEDESTAL[0], x + 0.6, y + 0.6, PEDESTAL[1], STONE)
    kit.box(x - 0.72, y - 0.72, PEDESTAL[1], x + 0.72, y + 0.72, PEDESTAL[2], STONE)
    kit.lathe([(0.46, PEDESTAL[2]), (0.46, PEDESTAL[2] + 0.1), (0.36, SHAFT[0])], COLUMN, x, y, segments=16)
    kit.cylinder(0.34, SHAFT[0], SHAFT[1], COLUMN, x, y, segments=16, top=0.3)
    kit.lathe([(0.3, SHAFT[1]), (0.46, CAPITAL - 0.1), (0.56, CAPITAL)], COLUMN, x, y, segments=16)
    kit.box(x - 0.62, y - 0.62, CAPITAL, x + 0.62, y + 0.62, ABACUS, COLUMN)
    kit.box(x - 0.68, HALF_D - 0.1, ABACUS, x + 0.68, y + 0.68, FRIEZE, STONE)
    kit.box(x - 0.92, HALF_D - 0.1, FRIEZE, x + 0.92, y + 0.92, CORNICE, STONE)
    kit.box(x - 0.68, HALF_D - 0.1, CORNICE, x + 0.68, y + 0.68, BLOCK, STONE)


def gate():
    with kit.frame(GATE_X, GATE_Y):
        kit.carve(gate_body, gate_cuts)
        for s in (1, -1):
            with facing(s):
                piers()
                for x in COLUMNS:
                    order(x)


# Merlons along a parapet's outer edge a to b, a square one on the corner at b, the rest spaced evenly between the corners.
def battlement(a, b, z, height, corner=1.2, width=1.2, gap=0.9, depth=0.9):
    with kit.side(a, b) as length:
        kit.box(length - corner, -corner, z, length, 0.0, z + height, TOWER)
        free = length - 2 * corner
        count = max(0, round((free - gap) / (width + gap)))
        space = (free - count * width) / (count + 1)
        for k in range(count):
            u = corner + space + k * (width + space)
            kit.box(u, -depth, z, u + width, 0.0, z + height, TOWER)


def tower(plan, walk, parapet, crest, windows, side_window, string=False):
    plan = outward(plan)
    ring, inner = kit.offset(plan, 0.0), kit.offset(plan, -0.9)

    def body():
        kit.prism(plan, 0.0, walk, TOWER, cap=TOWER)

    def cuts():
        for a, b in edges(plan):
            with kit.side(a, b) as length:
                for u in windows:
                    if u is not None:
                        kit.hole(kit.opening(0.9, walk - 2.3, walk - 1.3, walk - 1.3, u=u * length), 0.8, TOWER_SHADE, VOID, proud=0.4)
        a, b, u = side_window
        with kit.side(a, b):
            kit.hole(kit.opening(0.9, 9.6, 10.6, 11.05, u=u, steps=4), 0.8, TOWER_SHADE, VOID, proud=0.4)

    kit.carve(body, cuts)
    kit.loft([(walk, ring), (parapet, ring), (parapet, inner), (walk, inner)], TOWER, smooth=False)
    for a, b in edges(plan):
        battlement(a, b, parapet, crest - parapet)
    if string:
        kit.prism(kit.offset(plan, 0.25), parapet - 2.0, parapet - 1.7, TOWER)


gate()
tower(NORTH, 19.3, 19.9, 21.5, (0.33, 0.67), ((-9.1, 4.5), (-9.1, -9.9), 2.2))
tower(SOUTH, 17.9, 18.4, 20.0, (), ((9.7, -10.1), (9.7, 4.3), 12.2), string=True)

kit.finish("hadrians_gate", cell=1.0)
