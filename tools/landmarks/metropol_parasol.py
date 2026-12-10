import math

import kit

WOOD, WALK, RAIL, PAVING, WALL, GLASS, WHITE, STEP = "travertine", "concrete", "concrete", "concrete", "marble", "glass", "marble", "concrete"

# The canopy's outline in the look's frame (OpenStreetMap way 138602581, "Setas de Sevilla"); +y is south.
CANOPY = [
    (38.6, -60.6), (36.1, -64.0), (33.5, -66.3), (30.4, -68.1), (26.8, -68.8), (23.2, -68.8), (18.9, -67.9),
    (15.1, -65.6), (12.5, -62.8), (10.8, -59.9), (9.1, -54.4), (6.9, -50.5), (3.9, -48.2), (-0.1, -47.0),
    (-3.4, -47.6), (-5.4, -49.2), (-7.4, -50.7), (-8.2, -52.5), (-9.2, -55.9), (-9.7, -60.2), (-9.5, -64.9),
    (-9.9, -67.7), (-10.6, -70.4), (-12.0, -72.5), (-13.7, -74.4), (-15.9, -76.1), (-18.5, -77.4), (-22.0, -78.1),
    (-26.1, -78.1), (-29.6, -76.9), (-32.4, -75.1), (-34.3, -73.6), (-37.2, -70.3), (-39.5, -65.8), (-39.8, -61.9),
    (-39.0, -58.2), (-37.5, -55.0), (-35.3, -52.2), (-32.8, -49.1), (-30.8, -45.6), (-30.3, -42.3), (-30.4, -38.4),
    (-31.7, -34.4), (-32.6, -31.9), (-33.5, -25.3), (-33.3, -22.1), (-33.1, -19.3), (-31.5, -15.1), (-26.9, -11.4),
    (-23.8, -8.9), (-18.6, -7.8), (-16.5, -6.4), (-16.5, -4.5), (-17.7, -2.1), (-17.9, 0.9), (-16.3, 4.8),
    (-17.5, 7.7), (-20.8, 11.9), (-22.3, 16.3), (-22.1, 20.6), (-20.7, 25.1), (-17.5, 29.3), (-12.8, 32.2),
    (-8.1, 36.4), (-4.3, 42.6), (-3.8, 51.0), (-4.9, 60.0), (-3.9, 68.4), (-1.1, 73.0), (2.9, 76.5), (8.0, 78.0),
    (13.6, 77.8), (20.1, 75.1), (25.1, 69.8), (26.6, 62.5), (25.2, 54.9), (20.7, 48.5), (13.7, 43.7), (10.1, 40.3),
    (7.5, 36.9), (5.4, 32.5), (4.5, 26.6), (5.0, 21.5), (7.3, 16.7), (8.7, 13.5), (11.0, 11.7), (13.5, 11.0),
    (22.5, 9.1), (29.2, 6.9), (33.9, 4.2), (36.2, 0.4), (38.5, -3.3), (39.8, -6.7), (39.7, -11.7), (39.1, -16.1),
    (38.0, -20.3), (36.2, -23.8), (31.7, -27.7), (29.2, -32.2), (29.4, -36.1), (30.8, -38.4), (34.5, -41.7),
    (37.0, -43.8), (39.9, -49.3), (40.1, -55.5),
]

# The market hall under the raised plaza (OpenStreetMap way 197560721, "Plaza de Abastos"), simplified.
PODIUM = [
    (9.3, 11.7), (4.1, 8.8), (0.4, 3.3), (-1.1, 2.6),
    (-3.7, 4.3), (-7.8, 7.1), (-11.7, 8.0), (-16.8, 6.9), (-21.3, 3.6), (-23.2, 0.4), (-26.1, -7.1), (-27.6, -15.2),
    (-26.9, -21.2), (-29.7, -28.4), (-29.9, -32.4), (-33.1, -37.4), (-32.2, -45.4), (-33.3, -51.9), (-33.2, -58.4),
    (-36.9, -58.2), (-38.8, -61.9), (-37.6, -69.5), (-29.1, -69.7), (-25.6, -71.5), (-24.1, -74.7), (-22.0, -76.1),
    (-18.9, -76.4), (-16.1, -75.1), (-13.8, -72.1), (-13.5, -69.2), (-11.7, -69.2), (-11.4, -62.4), (-11.3, -56.0),
    (-8.5, -55.2), (-6.5, -58.7), (-0.5, -64.0), (7.9, -65.5), (13.1, -63.4), (15.5, -62.3), (19.5, -63.2),
    (25.1, -65.2), (34.5, -64.2), (34.5, -41.7), (22.1, -38.4), (21.4, -36.5), (22.3, -35.1), (29.3, -35.0),
    (31.8, -32.9), (34.8, -25.0), (36.3, -20.9), (35.9, -18.1), (30.4, -17.8), (26.0, -15.6), (26.9, -11.1),
    (33.7, -9.2), (41.1, -8.5), (42.5, 5.8),
]
# The great stair down from the plaza's south edge to the street (OpenStreetMap steps 22,27-19,10 and 33,25-30,8).
STAIR_TOP, STAIR_DOWN, STAIR_STEPS = ((9.3, 11.7), (42.5, 5.8)), (3.0, 17.0), 12

PLAZA_Z, SHOP_Z, SHOP_IN = 5.0, 3.6, 1.2

# The walkway on the caps (OpenStreetMap footways on layers 4 to 6).
WALKS = [
    [(11.0, 2.9), (9.6, 4.2), (6.0, 7.5), (3.6, 10.2), (1.5, 13.2), (0.5, 15.2), (-0.7, 19.5), (-1.1, 21.6),
     (-1.4, 24.5), (-2.1, 26.4), (-3.2, 27.9), (-4.7, 28.7), (-6.4, 28.9), (-8.1, 28.8), (-9.9, 27.9), (-12.4, 25.5),
     (-13.6, 23.4), (-14.5, 20.8), (-14.7, 18.3), (-14.1, 15.3), (-12.3, 12.5), (-8.3, 9.1), (-6.6, 7.1),
     (-5.1, 3.8), (-4.6, 1.7), (-4.9, -1.1), (-5.7, -3.5), (-6.8, -7.0), (-7.9, -11.2), (-7.9, -13.6), (-7.5, -15.0),
     (-6.4, -16.8), (-5.2, -17.6), (-2.7, -18.5), (-0.4, -18.7), (2.5, -18.1), (5.4, -16.1), (8.6, -12.6),
     (10.5, -11.1), (13.9, -9.7), (17.0, -9.5), (18.9, -10.5), (20.4, -11.9), (20.9, -14.2), (20.9, -16.9),
     (20.2, -18.7), (18.2, -20.7), (14.7, -22.0), (12.2, -22.1), (8.2, -22.7), (5.7, -23.5), (3.3, -25.0),
     (1.1, -27.3), (0.3, -29.1), (0.2, -32.8), (1.4, -35.7), (3.1, -37.5), (6.4, -39.5), (9.2, -40.9), (11.8, -42.8),
     (14.0, -45.4), (15.2, -47.9), (15.5, -52.3), (15.6, -54.3), (16.2, -57.1), (17.4, -59.1), (19.0, -60.6),
     (21.1, -61.5), (22.9, -61.6), (25.1, -61.3), (27.0, -60.3), (28.1, -59.1), (29.0, -57.7), (29.7, -56.3),
     (30.0, -53.9), (29.8, -52.0), (29.0, -49.7), (27.4, -47.7), (24.8, -45.6), (22.9, -44.0), (21.3, -42.3),
     (19.6, -38.9), (19.0, -36.0), (19.3, -33.2), (20.2, -30.8), (28.0, -23.9), (31.5, -19.7), (32.1, -17.9),
     (33.3, -13.6), (33.4, -10.8), (32.3, -7.4), (29.7, -3.6), (27.5, -1.6), (26.2, -1.2), (23.3, -0.3), (15.5, -0.2),
     (11.0, 2.9)],
    [(15.5, -0.2), (13.2, -1.8), (9.8, -5.8), (7.9, -8.2), (5.4, -11.2), (0.7, -15.4), (-8.7, -18.0), (-17.0, -21.2),
     (-20.4, -26.3), (-21.5, -32.6), (-21.7, -39.1), (-21.7, -47.2), (-22.3, -50.2), (-24.8, -53.1), (-28.0, -58.0),
     (-29.6, -60.7), (-30.9, -63.6), (-31.0, -65.4), (-30.7, -67.3), (-30.0, -68.8), (-27.1, -70.8), (-25.4, -71.0),
     (-23.9, -70.9), (-21.5, -69.7), (-20.0, -67.7), (-19.6, -64.8), (-19.7, -62.8), (-20.5, -59.6), (-21.1, -57.2),
     (-21.8, -53.9), (-22.3, -50.2)],
]
WALK_W, WALK_T, WALK_UP, RAIL_W, RAIL_H = 2.8, 0.5, 1.2, 0.3, 0.8

# The six parasols: trunk centre (x, y), foot z, waist radius, cap top z, cap reach.
PARASOLS = [
    (-25.0, -62.0, PLAZA_Z, 4.5, 21.0, 16.0),
    (23.0, -53.0, PLAZA_Z, 4.5, 22.5, 16.0),
    (-17.0, -28.0, PLAZA_Z, 5.0, 25.5, 18.0),
    (21.0, -14.0, PLAZA_Z, 5.0, 25.0, 19.0),
    (-8.0, 16.0, 0.0, 4.5, 23.5, 16.0),
    (11.0, 60.0, 0.0, 4.5, 20.0, 16.0),
]
# The sunken tops ringed by the walkway: centre (x, y), radius, depth.
DISHES = [(-25.5, -61.0, 6.5, 3.5), (22.5, -53.0, 6.5, 3.5), (-8.0, 18.5, 6.0, 3.0)]
RIM, THINNEST, LIFT, SWEEP = 3.0, 1.5, 2.5, 0.4
CELL, PLATE, STEEP = 2.5, 0.5, 2.0
BASE_H, BASE_OUT = 3.8, 1.2


def weights(x, y):
    return [math.exp(-3.0 * (math.hypot(x - px, y - py) / reach) ** 2) + 1e-9 for px, py, _, _, _, reach in PARASOLS]


def top(x, y):
    ws = weights(x, y)
    zs = [
        h + LIFT * min(1.0, math.hypot(x - px, y - py) / reach) ** 2 for (px, py, _, _, h, reach) in PARASOLS
    ]
    dish = sum(depth * max(0.0, 1.0 - (math.hypot(x - dx, y - dy) / r) ** 2) ** 2 for dx, dy, r, depth in DISHES)
    return sum(w * z for w, z in zip(ws, zs)) / sum(ws) - dish


def flare(p, d):
    _, _, foot, waist, h, reach = p
    return foot + (h - RIM - foot) * (max(0.0, d - waist) / (reach - waist)) ** SWEEP


def under(x, y):
    low = min(flare(p, math.hypot(x - p[0], y - p[1])) for p in PARASOLS)
    return min(low, top(x, y) - THINNEST)


def crossings(c, along):
    k = 0 if along == "y" else 1
    out = []
    for a, b in zip(CANOPY, CANOPY[1:] + CANOPY[:1]):
        if (a[k] - c) * (b[k] - c) < 0:
            f = (c - a[k]) / (b[k] - a[k])
            out.append(a[1 - k] + f * (b[1 - k] - a[1 - k]))
    out.sort()
    return list(zip(out[::2], out[1::2]))


def samples(u0, u1, point):
    nodes = (CELL * (k + 0.5) for k in range(math.floor(u0 / CELL), math.ceil(u1 / CELL)))
    us = [u0] + [u for u in nodes if u0 < u < u1] + [u1]
    fine = [u0]
    for a, b in zip(us, us[1:]):
        drop = abs(under(*point(a)) - under(*point(b)))
        n = min(6, max(1, math.ceil(drop / STEEP)))
        fine += [a + (b - a) * i / n for i in range(1, n + 1)]
    return fine


def plate(c, u0, u1, along):
    def point(u):
        return (c, u) if along == "y" else (u, c)

    us = samples(u0, u1, point)
    outline = [(u, top(*point(u))) for u in us] + [(u, under(*point(u))) for u in us[::-1]]
    kit.prism(outline, c - PLATE / 2, c + PLATE / 2, WOOD, axis="x" if along == "y" else "y", smooth=True)


def waffle():
    xs = [CELL * (k + 0.5) for k in range(-18, 18)]
    ys = [CELL * (k + 0.5) for k in range(-33, 33)]
    for x in xs:
        for u0, u1 in crossings(x, "y"):
            if u1 - u0 > 0.5:
                plate(x, u0, u1, "y")
    for y in ys:
        for u0, u1 in crossings(y, "x"):
            if u1 - u0 > 0.5:
                plate(y, u0, u1, "x")


def trunks():
    for p in PARASOLS:
        x, y, foot, waist, h, _ = p
        rings = []
        for k in range(9):
            r = waist * (1.0 + 1.2 * (k / 8) ** 2)
            z = flare(p, r)
            rings.append((r - 0.4, z))
        kit.lathe([(waist - 0.4, foot)] + rings[1:] + [(0.0, rings[-1][1])], WOOD, x=x, y=y, segments=24)
        kit.cylinder(waist + BASE_OUT, foot, foot + BASE_H, WHITE, x=x, y=y, segments=32)


def podium():
    kit.prism(kit.offset(PODIUM, -SHOP_IN), 0.0, SHOP_Z, GLASS)
    kit.prism(PODIUM, SHOP_Z, PLAZA_Z, WALL, cap=PAVING)
    (ax, ay), (bx, by) = STAIR_TOP
    dx, dy = STAIR_DOWN
    for k in range(STAIR_STEPS):
        f0, f1 = k / STAIR_STEPS, (k + 1) / STAIR_STEPS
        z = PLAZA_Z * (1.0 - f0)
        kit.prism([(ax + dx * f0, ay + dy * f0), (bx + dx * f0, by + dy * f0), (bx + dx * f1, by + dy * f1),
                   (ax + dx * f1, ay + dy * f1)], 0.0, z, STEP)


def _centre(points):
    return [sum(c) / len(points) for c in zip(*points)]


# A deck along plan points (a loop when the last is the first), held `WALK_UP` over the caps, a low rail along each edge.
def walkway(points):
    loop = points[0] == points[-1]
    if loop:
        points = points[:-1]
    n = len(points)

    def near(i):
        return points[i % n] if loop else points[min(max(i, 0), n - 1)]

    raw = [top(x, y) + WALK_UP for x, y in points]
    zs = [sum(raw[(i + k) % n] if loop else raw[min(max(i + k, 0), n - 1)] for k in range(-2, 3)) / 5 for i in range(n)]
    sides = []
    for i, (x, y) in enumerate(points):
        (ax, ay), (bx, by) = near(i - 1), near(i + 1)
        length = math.hypot(bx - ax, by - ay)
        sides.append((-(by - ay) / length, (bx - ax) / length))
    for v0, v1, rise, colour in (
        (-WALK_W / 2, WALK_W / 2, 0.0, WALK),
        (-WALK_W / 2, -WALK_W / 2 + RAIL_W, RAIL_H, RAIL),
        (WALK_W / 2 - RAIL_W, WALK_W / 2, RAIL_H, RAIL),
    ):
        rows = [
            [(x + nx * v, y + ny * v, z + dz) for v, dz in ((v0, -WALK_T), (v1, -WALK_T), (v1, rise), (v0, rise))]
            for (x, y), (nx, ny), z in zip(points, sides, zs)
        ]
        if loop:
            rows.append(rows[0])
        with kit.welded():
            for r0, r1 in zip(rows, rows[1:]):
                centre = _centre(r0 + r1)
                for j in range(4):
                    quad = [r0[j], r0[(j + 1) % 4], r1[(j + 1) % 4], r1[j]]
                    kit.face(quad, [m - c for m, c in zip(_centre(quad), centre)], colour)
            if not loop:
                for end, inner in ((rows[0], rows[1]), (rows[-1], rows[-2])):
                    kit.face(end, [a - b for a, b in zip(_centre(end), _centre(inner))], colour)


waffle()
trunks()
podium()
for walk in WALKS:
    walkway(walk)
kit.finish("metropol_parasol", cell=40.0)
