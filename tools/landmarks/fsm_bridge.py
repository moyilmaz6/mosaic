import math

import kit

STEEL, CABLE, STONE = "steel", "lead", "granite"

CROWN, END_Z = 40.0, 0.3
GIRDER = 3.0
HALF = 19.5
STEP = 8.0
FADE = 60.0

TOWER = 545.0
ABOVE = 105.0
LEG_X = 20.5
LEG_FOOT, LEG_HEAD = (3.0, 4.0), (2.5, 3.25)

ANCHORS = {-1: 755.0, 1: 720.0}
BLOCK_LONG, BLOCK_IN, BLOCK_OUT, BLOCK_TOP = 20.0, 18.0, 26.5, 4.0
RUNOUT = 40.0
ENTRY = {sign: anchor - 10.0 for sign, anchor in ANCHORS.items()}
ENDS = {sign: anchor + BLOCK_LONG + RUNOUT for sign, anchor in ANCHORS.items()}

PIER_STEP, PIER_CLEAR, PIER_X, PIER_HALF = 52.5, 2.0, 11.0, 1.4

CABLE_X = 19.0
CABLE_R = 0.75
LOWEST_ABOVE = 2.0
HANGER_R = 0.3
HANGERS = 60
PARAPET = 1.3
MEDIAN = 0.9


def side(y):
    return 1 if y >= 0 else -1


def road(y):
    s = 1.0 - abs(y) / ENDS[side(y)]
    return END_Z + (CROWN - END_Z) * (1.0 - math.cos(math.pi * s)) / 2.0


def top(sign):
    return road(sign * TOWER) + ABOVE


def saddle(sign):
    return top(sign) + 0.5


def cable_z(y):
    sign = side(y)
    if abs(y) <= TOWER:
        lowest = road(0.0) + LOWEST_ABOVE
        return lowest + (saddle(sign) - lowest) * (y / TOWER) ** 2
    t = (abs(y) - TOWER) / (ENTRY[sign] - TOWER)
    return saddle(sign) + (BLOCK_TOP - saddle(sign)) * t


def stations():
    west, east = -ENDS[-1], ENDS[1]
    count = math.ceil((east - west) / STEP)
    return [west + (east - west) * i / count for i in range(count + 1)]


def band(ys, lower, upper, x0, x1, colour, cap):
    low = [(y, lower(y)) for y in ys]
    high = [(y, upper(y)) for y in reversed(ys)]
    edges = [colour] * len(low) + [cap] * (len(high) - 1) + [colour]
    kit.prism(low + high, x0, x1, colour, axis="x", edges=edges)


def fade(y):
    return min(1.0, (ENDS[side(y)] - abs(y)) / FADE)


def deck():
    ys = stations()
    band(ys, lambda y: max(0.0, road(y) - GIRDER), road, -HALF, HALF, STEEL, STONE)
    rails = [(s * HALF, s * (HALF - 0.4), PARAPET) for s in (-1, 1)] + [(-0.4, 0.4, MEDIAN)]
    for a, b, high in rails:
        x0, x1 = sorted((a, b))
        band(ys, lambda y: road(y) - 0.1, lambda y, high=high: road(y) + high * fade(y), x0, x1, CABLE, CABLE)


def leg(x, y, height):
    def plan(half):
        hx, hy = half
        return [(x - hx, y - hy), (x + hx, y - hy), (x + hx, y + hy), (x - hx, y + hy)]

    kit.loft([(0.0, plan(LEG_FOOT)), (height, plan(LEG_HEAD))], STEEL, cap=STEEL, base=STEEL, smooth=False)
    kit.box(x - 2.0, y - 2.6, height, x + 2.0, y + 2.6, height + 1.6, CABLE)


def tower(sign):
    y, deck_z, height = sign * TOWER, road(sign * TOWER), top(sign)
    for s in (-1, 1):
        leg(s * LEG_X, y, height)
    foot, head = LEG_FOOT[0], LEG_HEAD[0]
    for z0, z1, depth in [(height - 7.0, height, 2.5), (deck_z + 41.0, deck_z + 49.0, 2.2)]:
        inner = LEG_X - (foot + (head - foot) * z0 / height) + 0.3
        kit.box(-inner, y - depth, z0, inner, y + depth, z1, STEEL)


def piers(sign):
    for k in range(1, math.ceil((ENDS[sign] - TOWER) / PIER_STEP)):
        y = sign * (TOWER + k * PIER_STEP)
        under = road(y) - GIRDER
        if under < PIER_CLEAR:
            continue
        for x in (-PIER_X, PIER_X):
            kit.box(x - PIER_HALF, y - PIER_HALF, 0.0, x + PIER_HALF, y + PIER_HALF, under, STEEL)


def anchorage(sign):
    y0, y1 = sorted((sign * (ANCHORS[sign] - BLOCK_LONG), sign * (ANCHORS[sign] + BLOCK_LONG)))
    for s in (-1, 1):
        x0, x1 = sorted((s * BLOCK_IN, s * BLOCK_OUT))
        kit.box(x0, y0, 0.0, x1, y1, BLOCK_TOP, STONE)


def cable(x):
    ys = [-ENTRY[-1] - 4.0, -ENTRY[-1]] + [TOWER * (2 * i / 120 - 1) for i in range(121)] + [ENTRY[1], ENTRY[1] + 4.0]
    points = []
    for y in ys:
        z = cable_z(y) if abs(y) <= ENTRY[side(y)] else BLOCK_TOP - 0.5
        points.append((x, y, z))
    kit.tube(points, [CABLE_R] * len(points), CABLE, segments=8)


def hangers(x):
    for k in range(1, HANGERS):
        y = -TOWER + 2 * TOWER * k / HANGERS
        above = cable_z(y)
        if above - CABLE_R - road(y) - PARAPET < 0.5:
            continue
        kit.bar((x, y, road(y) - 0.2), (x, y, above), HANGER_R, CABLE, sides=6, capped=False)


deck()
for sign in (-1, 1):
    tower(sign)
    piers(sign)
    anchorage(sign)
for x in (-CABLE_X, CABLE_X):
    cable(x)
    hangers(x)

kit.finish("fsm_bridge")
