import math

import kit

STEEL, CABLE, STONE = "steel", "lead", "granite"

CROWN, END_Z = 40.0, 0.3
GIRDER = 3.0
HALF = 16.7
STEP = 8.0
FADE = 60.0

TOWER = 1074.0 / 2
TRUE_DECK = 64.0
LEG_IN = 15.0
LEG_FOOT, LEG_HEAD = (21.5, 6.0), (19.6, 4.4)
LEG_TRUE = 162.0
BEAMS = [(104.0, 110.0, 3.6), (155.0, LEG_TRUE, 4.0)]
HOUSING = (161.0, 165.0, 8.0)

ANCHORS = {-1: 743.0, 1: 782.0}
BLOCK_LONG, BLOCK_IN, BLOCK_OUT, BLOCK_TOP = 16.0, 15.2, 21.0, 4.0
RUNOUT = 40.0
ENTRY = {sign: anchor - BLOCK_LONG / 2 for sign, anchor in ANCHORS.items()}
ENDS = {sign: anchor + BLOCK_LONG + RUNOUT for sign, anchor in ANCHORS.items()}

PIERS = {-1: (562.0, 612.0), 1: (585.0, 630.0)}
PIER_CLEAR, PIER_X, PIER_HALF = 2.0, 9.0, 1.75

CABLE_X, CABLE_R = 16.2, 0.75
SADDLE_TRUE, LOWEST_ABOVE = 163.0, 2.5
HANGER_R = 0.32
HANGERS = 60
PARAPET, RAIL = 1.2, 0.35
MEDIAN = 0.9


def side(y):
    return 1 if y >= 0 else -1


def road(y):
    s = 1.0 - abs(y) / ENDS[side(y)]
    return END_Z + (CROWN - END_Z) * (1.0 - math.cos(math.pi * s)) / 2.0


def lifted(sign, true_z):
    return true_z - TRUE_DECK + road(sign * TOWER)


def cable_z(y):
    sign = side(y)
    saddle = lifted(sign, SADDLE_TRUE)
    if abs(y) <= TOWER:
        lowest = road(0.0) + LOWEST_ABOVE
        return lowest + (saddle - lowest) * (y / TOWER) ** 2
    t = (abs(y) - TOWER) / (ENTRY[sign] - TOWER)
    return saddle + (BLOCK_TOP - saddle) * t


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
    rails = [(s * HALF, s * (HALF - RAIL), PARAPET) for s in (-1, 1)] + [(-0.4, 0.4, MEDIAN)]
    for a, b, high in rails:
        x0, x1 = sorted((a, b))
        band(ys, lambda y: road(y) - 0.1, lambda y, high=high: road(y) + high * fade(y), x0, x1, CABLE, CABLE)


def leg_section(true_z):
    t = true_z / LEG_TRUE
    return tuple(f + (h - f) * t for f, h in zip(LEG_FOOT, LEG_HEAD))


def tower(sign):
    y = sign * TOWER
    drop = TRUE_DECK - road(y)
    for s in (-1, 1):
        rings = []
        for z in (0.0, LEG_TRUE - drop):
            out, depth = leg_section(z + drop)
            x0, x1 = sorted((s * LEG_IN, s * out))
            rings.append((z, [(x0, y - depth / 2), (x1, y - depth / 2), (x1, y + depth / 2), (x0, y + depth / 2)]))
        kit.loft(rings, STEEL, cap=STEEL, base=STEEL, smooth=False)
        z0, z1, reach = HOUSING
        x0, x1 = sorted((s * (LEG_IN + 0.4), s * (LEG_HEAD[0] - 0.4)))
        kit.box(x0, y - reach, z0 - drop, x1, y + reach, z1 - drop, STEEL)
    for z0, z1, depth in BEAMS:
        kit.box(-LEG_IN - 0.5, y - depth / 2, z0 - drop, LEG_IN + 0.5, y + depth / 2, z1 - drop, STEEL)


def piers(sign):
    for station in PIERS[sign]:
        y = sign * station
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

kit.finish("bosphorus_bridge")
