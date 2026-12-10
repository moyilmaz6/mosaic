import math

import kit

STONE, SHADE, GLASS, VOID, GOLD = "marble", "marble_shade", "glass", "void", "gilt"

FRONT = 78.2
FACADE = 75.8
FACADE_BACK = 73.5
BAYS = 8
BAY = (FACADE_BACK + 3.2) / BAYS
PIERS = [FACADE_BACK - k * BAY for k in range(BAYS + 1)]
WEST_AISLE, CROSS_W, CROSS_E, EAST_AISLE = PIERS[-1], -12.8, -32.2, -41.8
CROSS_Y = (CROSS_W + CROSS_E) / 2
CHOIR = [EAST_AISLE, -51.9, -62.0]
APSE_OUT = [(19.3, -62.0), (8.0, -73.3)]
APSE_IN = [(9.5, -62.0), (4.9, -68.5)]

NAVE, INNER, OUTER, BUTTRESS = 9.5, 19.3, 30.5, 33.3
TRANSEPT, TRANSEPT_BUTTRESS = 42.0, 44.6

OUTER_TOP, INNER_TOP, EAVES, RIDGE = 31.0, 40.0, 46.0, 49.5
TIBURIO_R, TIBURIO_TOP, LANTERN_R, LANTERN_TOP = 9.3, 64.0, 6.4, 70.0
TOWER_R, TOWER_TOP, NEEDLE_BASE, NEEDLE_TOP, MADONNINA = 4.6, 88.0, 92.5, 103.8, 4.2


def octagon(r, x=0.0, y=0.0, start=22.5):
    return [(x + r * math.cos(math.radians(start + 45 * k)), y + r * math.sin(math.radians(start + 45 * k))) for k in range(8)]


def mirrored(points):
    return [(x, y) for x, y in points] + [(-x, y) for x, y in reversed(points)]


# A pointed (or flat, when crown == spring) opening's outline in (u, z), u across the wall.
def opening(w, sill, spring, crown, steps=3):
    b = w / 2
    h = crown - spring
    if h <= 1e-3:
        return [(-b, sill), (b, sill), (b, spring), (-b, spring)]
    c = (b * b - h * h) / (2 * b)
    r = b - c
    top = math.atan2(h, -c)
    right = [(c + r * math.cos(top * i / steps), spring + r * math.sin(top * i / steps)) for i in range(steps)]
    left = [(-u, z) for u, z in reversed(right)]
    return [(-b, sill), (b, sill)] + right + [(0.0, crown)] + left


def hole(x, y, turn, w, sill, spring, crown, depth=1.2, back=GLASS):
    with kit.frame(x, y, turn=turn):
        kit.prism(opening(w, sill, spring, crown), -depth, 0.8, SHADE, axis="y", base=back)


def wall_box(x0, y0, z0, x1, y1, z1):
    kit.box(min(x0, x1), min(y0, y1), z0, max(x0, x1), max(y0, y1), z1, STONE)


def facade_profile():
    half = [(OUTER, 0.0), (OUTER, 37.0), (INNER, 43.5), (NAVE, 49.5), (5.0, 49.5), (0.0, 55.0)]
    return half + [(-x, z) for x, z in reversed(half[:-1])]


def apse(outline, z0, z1):
    kit.prism(mirrored(outline[::-1]), z0, z1, STONE)


def masses():
    wall_box(-OUTER, WEST_AISLE - 1.0, 0.0, OUTER, FACADE_BACK + 0.5, OUTER_TOP)
    wall_box(-INNER, CHOIR[-1], 0.0, INNER, FACADE_BACK + 0.5, INNER_TOP)
    wall_box(-NAVE, CHOIR[-1], 0.0, NAVE, FACADE_BACK + 0.5, EAVES)
    kit.prism([(-NAVE, EAVES), (NAVE, EAVES), (0.0, RIDGE)], CHOIR[-1], FACADE_BACK + 0.5, STONE, axis="y")
    wall_box(-TRANSEPT, EAST_AISLE, 0.0, TRANSEPT, WEST_AISLE, INNER_TOP)
    wall_box(-TRANSEPT, CROSS_E, 0.0, TRANSEPT, CROSS_W, EAVES)
    kit.prism([(CROSS_E, EAVES), (CROSS_W, EAVES), (CROSS_Y, RIDGE)], -TRANSEPT, TRANSEPT, STONE, axis="x")
    for s in (1, -1):
        wall_box(s * INNER, CHOIR[-1], 0.0, s * OUTER, EAST_AISLE + 1.0, OUTER_TOP)
    apse([(APSE_OUT[0][0], APSE_OUT[0][1] + 1.0)] + APSE_OUT, 0.0, INNER_TOP)
    apse([(APSE_IN[0][0], APSE_IN[0][1] + 1.0)] + APSE_IN, 0.0, EAVES)
    apse_roof()
    kit.prism(facade_profile(), FACADE_BACK - 0.5, FACADE, STONE, axis="y")
    buttresses()
    kit.prism(octagon(TIBURIO_R, 0.0, CROSS_Y), EAVES - 2.0, TIBURIO_TOP, STONE)
    kit.prism(octagon(LANTERN_R, 0.0, CROSS_Y), TIBURIO_TOP, LANTERN_TOP, STONE)
    kit.prism(octagon(TOWER_R, 0.0, CROSS_Y), LANTERN_TOP, TOWER_TOP, STONE)


def apse_roof():
    (x0, y0), (x1, y1) = APSE_IN
    apex = (0.0, y0, RIDGE)
    eave = [(x0, y0, EAVES), (x1, y1, EAVES), (-x1, y1, EAVES), (-x0, y0, EAVES)]
    for a, b in zip(eave, eave[1:]):
        mid = ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)
        kit.face([a, b, apex], (mid[0], mid[1] - y0, 4.0), STONE)
    kit.face([eave[0], eave[-1], apex], (0, 1, 0), STONE)
    kit.face(eave, (0, 0, -1), STONE)


def buttresses():
    for s in (1, -1):
        for y in PIERS[1:]:
            wall_box(s * (OUTER - 0.2), y - 1.3, 0.0, s * BUTTRESS, y + 1.3, OUTER_TOP)
        for y in CHOIR[1:]:
            wall_box(s * (OUTER - 0.2), y - 1.3, 0.0, s * BUTTRESS, y + 1.3, OUTER_TOP)
        wall_box(s * OUTER, CHOIR[-1] - 2.6, 0.0, s * (OUTER - 2.6), CHOIR[-1] + 0.2, OUTER_TOP)
        for y, top in ((WEST_AISLE, INNER_TOP), (CROSS_W, EAVES), (CROSS_E, EAVES), (EAST_AISLE, INNER_TOP)):
            wall_box(s * (TRANSEPT - 0.2), y - 1.3, 0.0, s * TRANSEPT_BUTTRESS, y + 1.3, top)
        wall_box(s * 28.4, FACADE_BACK - 1.0, 0.0, s * 33.9, FRONT, 40.0)
        wall_box(s * 18.0, FACADE - 0.2, 0.0, s * 20.6, FRONT, 46.5)
        wall_box(s * 7.6, FACADE - 0.2, 0.0, s * 11.4, FRONT, 52.0)
    for (x, y), turn in ((APSE_OUT[0], 135.0), (APSE_OUT[1], 157.5)):
        for s in (1, -1):
            with kit.frame(s * x, y, turn=180.0 + s * (turn - 180.0)):
                wall_box(-1.3, -1.0, 0.0, 1.3, 4.6, INNER_TOP)


def cuts():
    for s in (1, -1):
        side = 90.0 * s
        for a, b in zip(PIERS, PIERS[1:]):
            y = (a + b) / 2
            hole(s * OUTER, y, side, 5.0, 6.0, 21.0, 25.5)
            hole(s * INNER, y, side, 2.6, 33.0, 36.5, 38.6, depth=0.8)
            hole(s * NAVE, y, side, 2.2, 41.2, 43.6, 45.2, depth=0.6)
        for a, b in zip(CHOIR, CHOIR[1:]):
            y = (a + b) / 2
            hole(s * OUTER, y, side, 4.4, 6.0, 21.0, 25.5)
            hole(s * NAVE, y, side, 2.2, 41.2, 43.6, 45.2, depth=0.6)
        hole(s * 24.9, CHOIR[-1], 180.0, 4.4, 6.0, 21.0, 25.5)
        for y, w, spring, crown in ((-8.0, 4.6, 26.0, 31.0), (CROSS_Y, 7.4, 31.0, 38.0), (-37.0, 4.6, 26.0, 31.0)):
            hole(s * TRANSEPT, y, side, w, 7.0, spring, crown)
        hole(s * 36.3, WEST_AISLE, 0.0, 4.4, 7.0, 23.0, 28.0)
        hole(s * 36.3, EAST_AISLE, 180.0, 4.4, 7.0, 23.0, 28.0)
        hole(s * 14.4, FACADE, 0.0, 4.0, 0.0, 9.5, 9.5, depth=1.4, back=VOID)
        hole(s * 24.6, FACADE, 0.0, 4.0, 0.0, 9.5, 9.5, depth=1.4, back=VOID)
        for x in (14.4, 24.6):
            hole(s * x, FACADE, 0.0, 2.8, 13.5, 18.5, 18.5, depth=0.8)
            hole(s * x, FACADE, 0.0, 2.8, 21.5, 26.5, 26.5, depth=0.8)
        hole(s * 14.6, FACADE, 0.0, 3.6, 30.5, 35.5, 38.5, depth=0.8)
        (x0, y0), (x1, y1) = APSE_OUT
        mid = ((x0 + x1) / 2, (y0 + y1) / 2)
        hole(s * mid[0], mid[1], 180.0 - s * 45.0, 6.4, 7.0, 28.0, 35.0)
    hole(0.0, FACADE, 0.0, 7.2, 0.0, 12.5, 12.5, depth=1.6, back=VOID)
    hole(0.0, FACADE, 0.0, 3.6, 15.5, 21.0, 21.0, depth=0.8)
    hole(0.0, FACADE, 0.0, 4.4, 24.0, 31.0, 31.0, depth=0.8)
    hole(0.0, FACADE, 0.0, 5.4, 35.0, 42.0, 46.0, depth=0.8)
    hole(0.0, APSE_OUT[1][1], 180.0, 7.0, 7.0, 28.0, 35.0)
    for k in range(8):
        a = 45.0 * k
        r = TIBURIO_R * math.cos(math.radians(22.5))
        hole(r * math.sin(math.radians(a)), CROSS_Y + r * math.cos(math.radians(a)), a, 2.4, 52.0, 58.0, 60.6, depth=0.8)
        r = TOWER_R * math.cos(math.radians(22.5))
        hole(r * math.sin(math.radians(a)), CROSS_Y + r * math.cos(math.radians(a)), a, 1.2, 73.0, 84.0, 85.6, depth=0.6, back=VOID)


FIGURE = [(0.42, 0.0), (0.46, 1.4), (0.55, 2.3), (0.22, 2.6), (0.28, 2.9), (0.0, 3.3)]


def needle(x, y, z0, z1, r, sides=8):
    apex = (x, y, z1)
    ring = [(x + r * math.cos(2 * math.pi * (k + 0.5) / sides), y + r * math.sin(2 * math.pi * (k + 0.5) / sides), z0) for k in range(sides)]
    for a, b in zip(ring, ring[1:] + ring[:1]):
        kit.face([a, b, apex], ((a[0] + b[0]) / 2 - x, (a[1] + b[1]) / 2 - y, 0.3), STONE)


def shaft(x, y, z0, z1, h):
    corners = [(x - h, y - h), (x + h, y - h), (x + h, y + h), (x - h, y + h)]
    for (ax, ay), (bx, by) in zip(corners, corners[1:] + corners[:1]):
        kit.face([(ax, ay, z0), (bx, by, z0), (bx, by, z1), (ax, ay, z1)], ((ax + bx) / 2 - x, (ay + by) / 2 - y, 0.0), STONE)
    kit.face([(cx, cy, z1) for cx, cy in corners], (0, 0, 1), STONE)


# A pinnacle on (x, y) from z0: a square shaft w wide to z1, four corner spikes, an octagonal needle and a statue to tip.
def pinnacle(x, y, z0, z1, tip, w, statue=True, spikes=True):
    h = w / 2
    shaft(x, y, z0, z1, h)
    top = tip - (3.3 if statue else 0.0)
    if spikes:
        for dx in (-1, 1):
            for dy in (-1, 1):
                needle(x + dx * 0.8 * h, y + dy * 0.8 * h, z1, z1 + 0.3 * (top - z1), 0.2 * h * 1.41, sides=4)
    needle(x, y, z1, top, 0.5 * h)
    if statue:
        kit.statue(x, y, top - 0.4, 3.7, STONE, segments=6, profile=FIGURE)


def gables(a, b, z, normal, count, height=2.6, thick=0.5):
    ax, ay = a
    bx, by = b
    nx, ny = normal
    for k in range(count):
        u0, u1 = k / count, (k + 1) / count
        um = (u0 + u1) / 2
        p0 = (ax + (bx - ax) * u0, ay + (by - ay) * u0)
        p1 = (ax + (bx - ax) * u1, ay + (by - ay) * u1)
        pm = (ax + (bx - ax) * um, ay + (by - ay) * um)
        front = [(p0[0], p0[1], z), (p1[0], p1[1], z), (pm[0], pm[1], z + height)]
        back = [(px - nx * thick, py - ny * thick, pz) for px, py, pz in front]
        kit.face(front, (nx, ny, 0), STONE)
        kit.face(back, (-nx, -ny, 0), STONE)
        tx, ty = bx - ax, by - ay
        for i, j in ((0, 2), (2, 1)):
            quad = [front[i], front[j], back[j], back[i]]
            out = (front[i][0] + front[j][0]) / 2 - pm[0], (front[i][1] + front[j][1]) / 2 - pm[1]
            kit.face(quad, (out[0], out[1], 1.0), STONE)


def flyer(x0, z0, x1, z1, y, depth=1.2, thick=0.7):
    kit.prism([(x0, z0 - depth), (x1, z1 - depth), (x1, z1), (x0, z0)], y - thick / 2, y + thick / 2, STONE, axis="y")


def crowns():
    for s in (1, -1):
        for a, b in zip(PIERS, PIERS[1:]):
            gables((s * OUTER, a - 1.3), (s * OUTER, b + 1.3), OUTER_TOP, (s, 0), 3)
            gables((s * INNER, a - 1.1), (s * INNER, b + 1.1), INNER_TOP, (s, 0), 3)
        for a, b in zip(CHOIR, CHOIR[1:]):
            gables((s * OUTER, a - 1.3), (s * OUTER, b + 1.3), OUTER_TOP, (s, 0), 3)
        gables((s * OUTER, CHOIR[-1]), (s * INNER, CHOIR[-1]), OUTER_TOP, (0, -1), 4)
        for a, b in ((WEST_AISLE, CROSS_W), (CROSS_W, CROSS_E), (CROSS_E, EAST_AISLE)):
            gables((s * TRANSEPT, a - 1.3), (s * TRANSEPT, b + 1.3), INNER_TOP if a in (WEST_AISLE, CROSS_E) else EAVES, (s, 0), 3)
        gables((s * OUTER, WEST_AISLE), (s * TRANSEPT, WEST_AISLE), INNER_TOP, (0, 1), 4)
        gables((s * OUTER, EAST_AISLE), (s * TRANSEPT, EAST_AISLE), INNER_TOP, (0, -1), 4)


def forest():
    for s in (1, -1):
        for y in PIERS[1:]:
            pinnacle(s * 31.9, y, OUTER_TOP, 36.5, 47.0, 2.2)
            pinnacle(s * (INNER + 1.0), y, OUTER_TOP, 42.5, 53.0, 2.0)
            pinnacle(s * (NAVE + 1.0), y, INNER_TOP, 49.0, 62.0, 2.0)
            flyer(s * 31.0, 35.8, s * (INNER + 1.9), 41.2, y)
            flyer(s * INNER, 44.2, s * (NAVE + 1.9), 48.2, y)
        for y in CHOIR[1:]:
            pinnacle(s * 31.9, y, OUTER_TOP, 36.5, 47.0, 2.2)
            pinnacle(s * (INNER + 1.0), y, OUTER_TOP, 42.5, 53.0, 2.0)
            pinnacle(s * (NAVE + 1.0), y, INNER_TOP, 49.0, 62.0, 2.0)
            flyer(s * 31.0, 35.8, s * (INNER + 1.9), 41.2, y)
            flyer(s * INNER, 44.2, s * (NAVE + 1.9), 48.2, y)
        pinnacle(s * 29.2, CHOIR[-1] - 1.2, OUTER_TOP, 37.0, 48.0, 2.4)
        pinnacle(s * (NAVE + 1.0), EAST_AISLE + 1.4, INNER_TOP, 49.0, 62.0, 2.0)
        for y, z in ((WEST_AISLE, INNER_TOP), (CROSS_W, EAVES), (CROSS_E, EAVES), (EAST_AISLE, INNER_TOP)):
            pinnacle(s * 43.3, y, z, z + 6.0, z + 17.0, 2.2)
        pinnacle(s * APSE_IN[1][0], APSE_IN[1][1] - 0.8, INNER_TOP, 49.0, 62.0, 2.0)
        for (x, y), turn in ((APSE_OUT[0], 135.0), (APSE_OUT[1], 157.5)):
            t = math.radians(180.0 + s * (turn - 180.0))
            px, py = s * x + 3.2 * math.sin(t), y + 3.2 * math.cos(t)
            pinnacle(px, py, INNER_TOP, 46.0, 56.0, 2.2)
    facade_top()
    tiburio()


def facade_top():
    y = (FACADE + FRONT) / 2
    mid = (FACADE_BACK + FACADE) / 2
    for s in (1, -1):
        for dx in (0.0, 1.6, -1.6):
            pinnacle(s * (31.2 + dx), FRONT - 2.4 - abs(dx) * 1.1, 40.0, 44.0 if dx else 46.0, 51.0 if dx else 56.0, 1.6 if dx else 2.6)
        pinnacle(s * 19.3, y, 46.5, 51.0, 60.0, 2.4)
        for dx in (-0.95, 0.95):
            pinnacle(s * (9.5 + dx), y, 52.0, 55.5, 64.0, 1.7)
        for x0, z0, x1, z1 in ((30.5, 37.0, INNER, 43.5), (INNER, 43.5, NAVE, 49.5)):
            n = 5
            for k in range(1, n):
                t = k / n
                needle(s * (x0 + (x1 - x0) * t), mid, z0 + (z1 - z0) * t - 0.3, z0 + (z1 - z0) * t + 4.5, 0.6, sides=4)
        for x in (2.5, 6.5):
            needle(s * x, mid, 49.3, 54.0, 0.6, sides=4)
    pinnacle(0.0, mid, 54.5, 56.0, 60.5, 1.2, statue=False, spikes=False)


def tiburio():
    for k in range(8):
        a = math.radians(22.5 + 45 * k)
        x, y = TIBURIO_R * math.cos(a), CROSS_Y + TIBURIO_R * math.sin(a)
        pinnacle(x, y, 58.0, TIBURIO_TOP + 2.5, 72.0, 1.6, statue=False)
        with kit.frame(0.0, CROSS_Y, turn=90.0 - math.degrees(a)):
            kit.prism([(TIBURIO_R - 0.6, 67.0), (TOWER_R - 0.1, 82.0), (TOWER_R - 0.1, 84.0), (TIBURIO_R - 0.6, 69.5)], -0.35, 0.35, STONE, axis="x")
    for sx in (1, -1):
        for sy in (1, -1):
            pinnacle(sx * 9.0, CROSS_Y + sy * 9.0, EAVES, 66.0, 80.0, 2.8)
    kit.prism(octagon(TIBURIO_R + 0.7, 0.0, CROSS_Y), TIBURIO_TOP - 1.0, TIBURIO_TOP, STONE)
    gallery = octagon(TOWER_R + 0.8, 0.0, CROSS_Y)
    for z in (78.5, TOWER_TOP):
        kit.prism(gallery, z, z + 0.9, STONE)
        for gx, gy in gallery:
            needle(gx, gy, z + 0.9, z + 3.4, 0.3, sides=4)
    kit.prism(octagon(3.4, 0.0, CROSS_Y), TOWER_TOP + 0.9, NEEDLE_BASE, STONE)
    needle(0.0, CROSS_Y, NEEDLE_BASE, NEEDLE_TOP, 2.7)
    kit.lathe([(0.0, NEEDLE_TOP - 0.6), (0.7, NEEDLE_TOP - 0.3), (0.6, NEEDLE_TOP + 0.2), (0.0, NEEDLE_TOP + 0.3)], STONE, 0.0, CROSS_Y, segments=8)
    kit.statue(0.0, CROSS_Y, NEEDLE_TOP + 0.2, MADONNINA, GOLD, segments=10)


kit.carve(masses, cuts)
crowns()
forest()

kit.finish("duomo_milan")
