import math

import kit

STEEL, CABLE, STONE = "steel", "lead", "granite"

DECK = 3.0
HALF = 19.5
RAMP, END_Z = 40.0, 0.3

TOWER = 545.0
TOP = DECK + 105.0
LEG_X = 20.5
LEG_FOOT, LEG_HEAD = (3.0, 4.0), (2.5, 3.25)
BEAMS = [(TOP - 7.0, TOP, 2.5), (DECK + 41.0, DECK + 49.0, 2.2)]

ANCHORS = {-1: 755.0, 1: 720.0}
BLOCK_LONG, BLOCK_IN, BLOCK_OUT, BLOCK_TOP = 20.0, 18.0, 26.5, 6.0
ENTRY = {sign: anchor - 10.0 for sign, anchor in ANCHORS.items()}
ENDS = {sign: anchor + BLOCK_LONG for sign, anchor in ANCHORS.items()}

CABLE_X = 19.0
CABLE_R = 0.75
SADDLE = TOP + 0.5
LOWEST = DECK + 2.0
HANGER_R = 0.3
HANGERS = 60
PARAPET = 1.3
MEDIAN = 0.9


def cable_z(y):
    if abs(y) <= TOWER:
        return LOWEST + (SADDLE - LOWEST) * (y / TOWER) ** 2
    t = (abs(y) - TOWER) / (ENTRY[math.copysign(1, y)] - TOWER)
    return SADDLE + (BLOCK_TOP - SADDLE) * t


def wedge(sign, lift, x0, x1, colour, top):
    y0, y1 = sign * (ENDS[sign] - RAMP), sign * ENDS[sign]
    kit.prism([(y0, 0.0), (y1, 0.0), (y1, END_Z + lift), (y0, DECK + lift)], x0, x1, colour, axis="x", edges=[colour, colour, top, colour])


def deck():
    west, east = -(ENDS[-1] - RAMP), ENDS[1] - RAMP
    kit.box(-HALF, west, 0.0, HALF, east, DECK, STEEL, top=STONE)
    rails = [(side * HALF, side * (HALF - 0.4), PARAPET) for side in (-1, 1)] + [(-0.4, 0.4, MEDIAN)]
    for a, b, high in rails:
        x0, x1 = sorted((a, b))
        kit.box(x0, west, DECK, x1, east, DECK + high, CABLE)
    for sign in (-1, 1):
        wedge(sign, 0.0, -HALF, HALF, STEEL, STONE)
        for a, b, high in rails:
            x0, x1 = sorted((a, b))
            wedge(sign, high, x0, x1, CABLE, CABLE)


def leg(x, y):
    def plan(half):
        hx, hy = half
        return [(x - hx, y - hy), (x + hx, y - hy), (x + hx, y + hy), (x - hx, y + hy)]

    kit.loft([(0.0, plan(LEG_FOOT)), (TOP, plan(LEG_HEAD))], STEEL, cap=STEEL, base=STEEL, smooth=False)
    kit.box(x - 2.0, y - 2.6, TOP, x + 2.0, y + 2.6, TOP + 1.6, CABLE)


def half_width(z, foot, head):
    return foot + (head - foot) * z / TOP


def tower(y):
    for side in (-1, 1):
        leg(side * LEG_X, y)
    for z0, z1, depth in BEAMS:
        inner = LEG_X - half_width(z0, LEG_FOOT[0], LEG_HEAD[0]) + 0.3
        kit.box(-inner, y - depth, z0, inner, y + depth, z1, STEEL)


def anchorage(sign):
    y0, y1 = sorted((sign * (ANCHORS[sign] - BLOCK_LONG), sign * (ANCHORS[sign] + BLOCK_LONG)))
    for side in (-1, 1):
        x0, x1 = sorted((side * BLOCK_IN, side * BLOCK_OUT))
        kit.box(x0, y0, 0.0, x1, y1, BLOCK_TOP, STONE)


def cable(x):
    ys = [-ENTRY[-1] - 4.0, -ENTRY[-1]] + [TOWER * (2 * i / 120 - 1) for i in range(121)] + [ENTRY[1], ENTRY[1] + 4.0]
    points = []
    for y in ys:
        z = cable_z(y) if abs(y) <= ENTRY[math.copysign(1, y)] else BLOCK_TOP - 0.5
        points.append((x, y, z))
    kit.tube(points, [CABLE_R] * len(points), CABLE, segments=8)


def hangers(x):
    for k in range(1, HANGERS):
        y = -TOWER + 2 * TOWER * k / HANGERS
        top = cable_z(y)
        if top - CABLE_R - DECK - PARAPET < 0.5:
            continue
        kit.bar((x, y, DECK - 0.2), (x, y, top), HANGER_R, CABLE, sides=6, capped=False)


deck()
for sign in (-1, 1):
    tower(sign * TOWER)
    anchorage(sign)
for side in (-1, 1):
    cable(side * CABLE_X)
    hangers(side * CABLE_X)

kit.finish("fsm_bridge")
