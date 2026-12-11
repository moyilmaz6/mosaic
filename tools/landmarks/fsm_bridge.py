import math

import kit

STEEL, STEEL_SHADE, STONE = "lead", "lead_shade", "granite"

DECK = 64.0
GIRDER = 3.0
HALF = 19.5
BOX = 16.9
SOFFIT = 12.5

TOWER = 545.0
TOP = DECK + 105.0
LEG_X = 20.5
LEG_FOOT, LEG_HEAD = (3.0, 4.0), (2.5, 3.25)
BEAMS = [(TOP - 7.0, TOP, 2.5), (DECK + 41.0, DECK + 49.0, 2.2), (DECK - GIRDER - 6.0, DECK - GIRDER, 2.5)]
PLINTH = (5.5, 6.0, 3.0)

ANCHORS = {-1: 755.0, 1: 720.0}
BLOCK_LONG, BLOCK_WIDE = 20.0, 25.0
ENTRY = {sign: anchor - 10.0 for sign, anchor in ANCHORS.items()}

CABLE_X = 19.0
CABLE_R = 0.75
SADDLE = TOP + 0.5
LOWEST = DECK + 2.0
HANGER_R = 0.3
HANGERS = 60
PARAPET = 1.3


def cable_z(y):
    if abs(y) <= TOWER:
        return LOWEST + (SADDLE - LOWEST) * (y / TOWER) ** 2
    t = (abs(y) - TOWER) / (ENTRY[math.copysign(1, y)] - TOWER)
    return SADDLE + (DECK - SADDLE) * t


def deck():
    section = [
        (HALF, DECK), (-HALF, DECK), (-HALF, DECK - 0.6), (-BOX, DECK - 0.7), (-SOFFIT, DECK - GIRDER),
        (SOFFIT, DECK - GIRDER), (BOX, DECK - 0.7), (HALF, DECK - 0.6),
    ]
    edges = [STONE, STEEL, STEEL, STEEL, STEEL_SHADE, STEEL, STEEL, STEEL]
    west, east = -(ANCHORS[-1] - BLOCK_LONG), ANCHORS[1] - BLOCK_LONG
    kit.prism(section, west, east, STEEL, axis="y", edges=edges)
    for side in (-1, 1):
        x0, x1 = sorted((side * HALF, side * (HALF - 0.4)))
        kit.box(x0, west, DECK, x1, east, DECK + PARAPET, STEEL)
    kit.box(-0.4, west, DECK, 0.4, east, DECK + 0.9, STEEL)


def leg(x, y):
    def plan(half):
        hx, hy = half
        return [(x - hx, y - hy), (x + hx, y - hy), (x + hx, y + hy), (x - hx, y + hy)]

    kit.loft([(0.0, plan(LEG_FOOT)), (TOP, plan(LEG_HEAD))], STEEL, cap=STEEL, base=STEEL, smooth=False)
    px, py, pz = PLINTH
    kit.box(x - px, y - py, 0.0, x + px, y + py, pz, STONE)
    kit.box(x - 2.0, y - 2.6, TOP, x + 2.0, y + 2.6, TOP + 1.6, STEEL_SHADE)


def half_width(z, foot, head):
    return foot + (head - foot) * z / TOP


def tower(y):
    for side in (-1, 1):
        leg(side * LEG_X, y)
    for z0, z1, depth in BEAMS:
        inner = LEG_X - half_width(z0, LEG_FOOT[0], LEG_HEAD[0]) + 0.3
        kit.box(-inner, y - depth, z0, inner, y + depth, z1, STEEL)
        kit.box(-inner + 1.0, y - depth - 0.25, z0 + 1.2, inner - 1.0, y + depth + 0.25, z1 - 1.2, STEEL_SHADE)


def anchorage(sign):
    y0, y1 = sorted((sign * (ANCHORS[sign] - BLOCK_LONG), sign * (ANCHORS[sign] + BLOCK_LONG)))
    kit.box(-BLOCK_WIDE, y0, 0.0, BLOCK_WIDE, y1, DECK, STONE)
    kit.box(-BLOCK_WIDE - 1.5, y0 - 1.5, 0.0, BLOCK_WIDE + 1.5, y1 + 1.5, 4.0, STONE)
    for side in (-1, 1):
        x0, x1 = sorted((side * (CABLE_X - 2.5), side * (CABLE_X + 2.5)))
        e0, e1 = sorted((sign * (ENTRY[sign] - 6.0), sign * (ENTRY[sign] + 4.0)))
        kit.box(x0, e0, DECK - 0.5, x1, e1, DECK + 2.2, STONE)


def cable(x):
    ys = [-ENTRY[-1] - 4.0, -ENTRY[-1]] + [TOWER * (2 * i / 120 - 1) for i in range(121)] + [ENTRY[1], ENTRY[1] + 4.0]
    points = []
    for y in ys:
        z = cable_z(y) if abs(y) <= ENTRY[math.copysign(1, y)] else DECK - 0.5
        points.append((x, y, z))
    kit.tube(points, [CABLE_R] * len(points), STEEL, segments=8)


def hangers(x):
    for k in range(1, HANGERS):
        y = -TOWER + 2 * TOWER * k / HANGERS
        top = cable_z(y)
        if top - CABLE_R - DECK - PARAPET < 0.5:
            continue
        kit.bar((x, y, DECK - 0.2), (x, y, top), HANGER_R, STEEL, sides=6, capped=False)


deck()
for sign in (-1, 1):
    tower(sign * TOWER)
    anchorage(sign)
for side in (-1, 1):
    cable(side * CABLE_X)
    hangers(side * CABLE_X)

kit.finish("fsm_bridge")
