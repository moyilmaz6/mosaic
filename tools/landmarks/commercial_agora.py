import math

import kit

MARBLE, MARBLE_SHADE = "marble", "marble_shade"
RUBBLE, RUBBLE_SHADE = "travertine", "travertine_shade"
BRICK, VOID = "brick_ochre", "void"

# The frame: +y along 14 degrees, the square's own axes from OpenStreetMap way 183304725; the gate of Mazeus and Mithridates at -y.
WEST, EAST, SOUTH, NORTH = -73.6, 73.0, -70.9, 71.0
COURT = (-55.5, 55.5, -53.5, 56.5)
SLAB = 0.2
STYLOBATE = (2.2, 0.45)
COLUMN_H, COLUMN_R = 6.4, 0.5

# The corner left to `library_of_celsus`: the gate stands at x 49..57, y -71..-68.
CORNER_X, CORNER_Y = 46.0, -58.0

SOUTH_FRONT = (-64.0, -62.5)
SOUTH_BACK = (-70.9, -69.7)
SOUTH_PARTS = [(WEST, -40.0, 4.5, "low"), (-40.0, 20.0, 7.2, "doors"), (20.0, CORNER_X, 8.0, "tall")]
BAY = 5.2
BAY0 = 43.2

NORTH_FRONT = (64.0, 64.9)
NORTH_BACK = (69.8, NORTH)
NORTH_GATE = (35.0, 42.4)

TERRACE_X = -57.7
TERRACE_Z = 1.5
WEST_GATE = (21.0, 35.0)

HALL_X = 67.2
PODIUM_Z = 1.8
PODIUM = [(59.3, 71.0), (59.3, 82.4), (80.8, 82.4), (80.5, -75.9), (62.1, -75.8), (62.1, -68.7), (HALL_X, -68.7), (HALL_X, 71.0)]
SHOPS = (-48.0, 59.7)

PILES = [(-31.3, 13.3, 4.4, 6.4, -1.0), (-26.8, 31.2, 7.4, 7.4, -2.0)]


def slab(x0, x1, y0, y1, z=SLAB, colour=RUBBLE_SHADE):
    kit.box(x0, y0, 0.0, x1, y1, z, RUBBLE, top=colour)


def column(x, y, z0, height=COLUMN_H):
    full = height >= COLUMN_H
    kit.column(x, y, z0, height, COLUMN_R, MARBLE, segments=10, capital=full)


def ring_floor():
    x0, x1, y0, y1 = COURT
    slab(WEST, CORNER_X, SOUTH, y0)
    slab(WEST, x1, y1, NORTH)
    slab(x1, HALL_X, CORNER_Y, NORTH)
    slab(x1 + 3.0, HALL_X, -68.7, CORNER_Y)


def stylobates():
    x0, x1, y0, y1 = COURT
    w, h = STYLOBATE
    kit.box(x1, CORNER_Y, SLAB, x1 + w, y1 + w, h, MARBLE, top=MARBLE_SHADE)
    kit.box(TERRACE_X, y0 - w, SLAB, CORNER_X, y0, h, MARBLE, top=MARBLE_SHADE)
    kit.box(x0 - w, y1, SLAB, x1, y1 + w, h, MARBLE, top=MARBLE_SHADE)


# Columns standing today, from the photographs: the east hall's two rows are fullest toward the library, the south row's west of it.
EAST_FULL = set(range(0, 13)) - {5} | {15, 18, 22, 26}
EAST_STUMPS = {14: 1.6, 17: 2.2, 20: 1.2, 24: 1.8, 28: 1.4, 30: 2.4, 32: 1.1}
EAST_INNER = set(range(1, 10)) - {4}
SOUTH_FULL = set(range(0, 12)) - {3}
SOUTH_STUMPS = {14: 1.5, 17: 2.0, 21: 1.2, 25: 1.7}
NORTH_STUMPS = [(-40.0, 1.3), (-22.0, 2.0), (-5.0, 1.1), (12.0, 1.7), (28.0, 1.4), (48.0, 2.2)]
WEST_STUMPS = [(-40.0, 1.2), (-18.0, 1.8), (5.0, 1.0), (45.0, 1.5)]


def colonnades():
    x0, x1, y0, y1 = COURT
    w, h = STYLOBATE
    for k in range(34):
        y = -56.0 + 3.3 * k
        if k in EAST_FULL:
            column(x1 + w / 2, y, h)
        elif k in EAST_STUMPS:
            column(x1 + w / 2, y, h, EAST_STUMPS[k])
        if k in EAST_INNER:
            column(x1 + 6.1, y, SLAB)
    for j in range(30):
        x = 44.0 - 3.4 * j
        if j in SOUTH_FULL:
            column(x, y0 - w / 2, h)
        elif j in SOUTH_STUMPS:
            column(x, y0 - w / 2, h, SOUTH_STUMPS[j])
    for x, height in NORTH_STUMPS:
        column(x, y1 + w / 2, h, height)
    for y, height in WEST_STUMPS:
        column(TERRACE_X - 1.1, y, TERRACE_Z, height)


def south_bays():
    out = []
    x = BAY0
    while x > WEST + 3.0:
        out.append(x)
        x -= BAY
    return out


def part(x):
    for x0, x1, top, kind in SOUTH_PARTS:
        if x0 <= x < x1:
            return top, kind
    return SOUTH_PARTS[-1][2], SOUTH_PARTS[-1][3]


def door(kind):
    if kind == "tall":
        return 3.2, 4.0, 5.6
    return 2.6, 2.8, 4.1


def south_wall():
    for x0, x1, top, _ in SOUTH_PARTS:
        kit.box(x0, SOUTH_FRONT[0], 0.0, x1, SOUTH_FRONT[1], top, RUBBLE)


def south_openings():
    y = SOUTH_FRONT[1]
    with kit.side((WEST, y), (CORNER_X, y)):
        for x in south_bays():
            _, kind = part(x)
            width, spring, crown = door(kind)
            u = x - WEST
            kit.hole(kit.opening(width, -0.5, spring, crown, u=u, steps=6), 1.0, RUBBLE_SHADE, VOID)
            if kind == "doors":
                kit.hole(kit.opening(1.3, 5.0, 5.8, 6.45, u=u, steps=4), 0.8, RUBBLE_SHADE, VOID)


def arch_ring(u, r, band, spring, segments=8):
    angles = [math.pi * i / segments for i in range(segments + 1)]
    outer = [(u + (r + band) * math.cos(a), spring + (r + band) * math.sin(a)) for a in angles]
    return outer + [(u + r * math.cos(a), spring + r * math.sin(a)) for a in reversed(angles)]


def south_shops():
    kit.carve(south_wall, south_openings)
    y = SOUTH_FRONT[1]
    with kit.side((WEST, y), (CORNER_X, y)):
        for x in south_bays():
            top, kind = part(x)
            width, spring, crown = door(kind)
            kit.prism(arch_ring(x - WEST, width / 2, min(0.45, top - crown - 0.1), crown - width / 2), -0.05, 0.12, BRICK, axis="y")
    for x0, x1, top, _ in SOUTH_PARTS:
        kit.box(x0, SOUTH_BACK[0], 0.0, x1, SOUTH_BACK[1], top, RUBBLE)
    walls = [WEST] + [x - BAY / 2 for i, x in enumerate(south_bays()) if i % 2 == 0][1:] + [CORNER_X - 1.0]
    for x in walls:
        top, _ = part(min(max(x, WEST), CORNER_X - 1.0))
        kit.box(x, SOUTH_BACK[1], 0.0, x + 1.0, SOUTH_FRONT[0], top - 0.6, RUBBLE)


def north_shops():
    x0, x1, _, _ = COURT
    for a, b in kit.spans(WEST, x1, [NORTH_GATE]):
        kit.box(a, NORTH_BACK[0], 0.0, b, NORTH_BACK[1], 2.2, RUBBLE)
    cells = [WEST + 5.6 * k for k in range(int((x1 - WEST) / 5.6) + 1)]
    doors = [(x + 1.9, x + 3.7) for x in cells] + [NORTH_GATE]
    for a, b in kit.spans(WEST, x1, doors):
        kit.box(a, NORTH_FRONT[0], 0.0, b, NORTH_FRONT[1], 1.6, RUBBLE)
    for x in cells[1:]:
        if not NORTH_GATE[0] - 1.0 < x < NORTH_GATE[1]:
            kit.box(x - 0.45, NORTH_FRONT[1], 0.0, x + 0.45, NORTH_BACK[0], 1.6, RUBBLE)
    for x in (NORTH_GATE[0] - 0.7, NORTH_GATE[1] + 0.7):
        kit.box(x - 0.7, NORTH_FRONT[0], 0.0, x + 0.7, NORTH_BACK[1], 2.8, RUBBLE)


def west_terrace():
    x0, _, y0, y1 = COURT
    kit.box(WEST, y0, 0.0, TERRACE_X, y1, TERRACE_Z, RUBBLE, top=RUBBLE_SHADE)
    kit.box(TERRACE_X, y0, 0.0, x0, y1, TERRACE_Z / 2, RUBBLE, top=RUBBLE_SHADE)
    for a, b in kit.spans(y0, y1, [WEST_GATE]):
        kit.box(WEST, a, TERRACE_Z, WEST + 1.0, b, TERRACE_Z + 0.8, RUBBLE)
    for y in WEST_GATE:
        kit.box(WEST, y - 0.8, TERRACE_Z, WEST + 1.6, y + 0.8, TERRACE_Z + 2.5, RUBBLE)


def east_block():
    kit.prism(PODIUM, 0.0, PODIUM_Z, RUBBLE, cap=RUBBLE_SHADE)
    y0, y1 = SHOPS
    kit.box(HALL_X - 0.3, y0, 0.0, HALL_X + 1.2, y1, 2.8, MARBLE)
    y = y0
    while y < y1 - 1.0:
        kit.box(HALL_X + 1.2, y, PODIUM_Z, 73.0, y + 0.8, 2.6, RUBBLE)
        y += 5.0
    kit.box(73.0, y0, PODIUM_Z, 73.8, y1, 2.4, RUBBLE)
    kit.box(80.0, -75.9, PODIUM_Z, 80.8, 82.4, 2.4, RUBBLE)
    k = 0
    y = -72.0
    while y < 79.0:
        column(78.6, y, PODIUM_Z, 0.8 + 0.5 * ((k * 7) % 4))
        y += 3.7
        k += 1
    for x0, x1, y0_, y1_ in ((59.3, 80.8, 76.0, 76.9), (66.0, 66.9, 71.0, 82.4), (72.5, 73.4, 71.0, 82.4)):
        kit.box(x0, y0_, PODIUM_Z, x1, y1_, 3.6, RUBBLE)
    for x0, x1, y0_, y1_ in ((62.1, 80.5, -64.0, -63.1), (70.0, 70.9, -75.9, -48.0)):
        kit.box(x0, y0_, PODIUM_Z, x1, y1_, 3.2, RUBBLE)


# A pile of salvaged blocks where our data has a small piece in the court, on its own floor the piece's size.
def pile(x, y, w, d, turn):
    with kit.frame(x, y, turn=turn):
        slab(-w / 2, w / 2, -d / 2, d / 2)
        rows = [(-0.45, 0.4, -0.45, 0.3, 0.0, 0.55), (-0.35, 0.2, -0.3, 0.45, 0.55, 1.0), (-0.2, 0.3, -0.2, 0.2, 1.0, 1.3)]
        for x0, x1, y0, y1, z0, z1 in rows:
            kit.box(x0 * w, y0 * d, SLAB + z0, x1 * w, y1 * d, SLAB + z1, MARBLE_SHADE, top=MARBLE)


ring_floor()
stylobates()
colonnades()
south_shops()
north_shops()
west_terrace()
east_block()
for p in PILES:
    pile(*p)

kit.finish("commercial_agora")
