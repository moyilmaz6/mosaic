import math

import kit

WALL, RED, ROOF, GLASS, GOLD, BLUE, YELLOW = "marble", "crimson", "granite", "glass", "gold", "seat_blue_deep", "seat_yellow"

# Frame: turn 233, so +x is the boulevard front (bearing 323) and -y the sea side (bearing 53).
BACK, FRONT, PAV, LOGGIA = -3.7, 33.7, 40.0, 29.4
Y0, Y1, PY0, PY1 = -24.5, 24.1, -16.2, 15.8
WING = (-39.0, -15.6)
ROT_X, ROT_Y, ROT_A, ROT_B = -3.2, -1.0, 10.1, 10.2

PLINTH, STRING, TOP = 0.9, (5.3, 5.6), 11.6
ARCHITRAVE, CORNICE = (9.8, 10.4), (11.0, TOP)
PARAPET, PAV_TOP = 12.9, 14.0
FLOOR = 1.0
PITCH = 3.6
# (width, sill, head)
ROWS = ((1.5, 1.4, 4.2), (1.6, 6.3, 9.0))
WING_ROWS = ((1.3, 1.3, 3.5), (1.3, 4.7, 7.1), (1.2, 8.2, 9.9))
WING_TOP = 11.0

FRONT_ROW, BACK_ROW, COLUMN_R = 33.0, 30.4, 0.5
COLUMNS = [PY0 + 1.1 + (PY1 - PY0 - 2.2) * k / 11 for k in range(12)]
RED_BAYS = range(2, 9)

NICHE = (2.0, 1.5, 5.4, 6.4)
PLAQUE = (2.6, 7.3, 8.5)
ROOF_TOP, SKY = 16.6, (6.0, 22.0, -9.0, 9.0)
CLOCK = (33.75, 3.6, 13.7, 12.75, 0.75)
POLE, FLAG = (29.6, 0.0, 23.0), (2.6, 0.85)


def area(points):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1])) / 2


# Edges walked with the outside on the left of a to b (kit.side's frame).
def edges(points):
    pts = list(points) if area(points) < 0 else list(points)[::-1]
    return list(zip(pts, pts[1:] + pts[:1]))


def normal(a, b):
    d = math.dist(a, b)
    return -(b[1] - a[1]) / d, (b[0] - a[0]) / d


def near(p, q, tol=0.1):
    return abs(p - q) < tol


OUTER = [(BACK, Y0), (PAV, Y0), (PAV, PY0), (LOGGIA, PY0), (LOGGIA, PY1), (PAV, PY1), (PAV, Y1), (BACK, Y1)]
SKIRT = [(BACK, Y0), (PAV, Y0), (PAV, PY0), (FRONT, PY0), (FRONT, PY1), (PAV, PY1), (PAV, Y1), (BACK, Y1)]
WING_PLAN = [(WING[0], Y0), (BACK + 0.5, Y0), (BACK + 0.5, WING[1]), (WING[0], WING[1])]


def bays(length, pitch=PITCH, margin=0.0):
    n = max(1, round((length - 2 * margin) / pitch))
    step = (length - 2 * margin) / n
    return [margin + step * (k + 0.5) for k in range(n)]


def window(u, width, sill, head):
    return kit.opening(width, sill, head, head, u=u)


def body():
    kit.prism(OUTER, 0.0, TOP, WALL)
    kit.prism(WING_PLAN, 0.0, WING_TOP, WALL)


def main_cuts(a, b, length):
    nx, ny = normal(a, b)
    if nx > 0.9 and near(a[0], PAV):
        kit.hole(kit.opening(NICHE[0], *NICHE[1:], u=length / 2), 0.9, RED, RED)
        w, z0, z1 = PLAQUE
        kit.hole([(length / 2 - w / 2, z0), (length / 2 + w / 2, z0), (length / 2 + w / 2, z1), (length / 2 - w / 2, z1)], 0.12, WALL, RED)
        return
    if nx > 0.9 and near(a[0], LOGGIA):
        for k in list(range(0, 2)) + list(range(9, 11)):
            u = (COLUMNS[k] + COLUMNS[k + 1]) / 2 - a[1] if a[1] < b[1] else a[1] - (COLUMNS[k] + COLUMNS[k + 1]) / 2
            for row in ROWS:
                kit.hole(window(u, *row), 0.4, WALL, GLASS)
        return
    if nx < -0.9:
        for u in bays(length):
            y = a[1] + (b[1] - a[1]) * u / length
            if ROT_Y - ROT_B - 1.0 < y < ROT_Y + ROT_B + 1.0 or y < WING[1] + 1.0:
                continue
            for row in ROWS:
                kit.hole(window(u, *row), 0.4, WALL, GLASS)
        return
    if abs(ny) > 0.9 and (near(a[1], Y0) or near(a[1], Y1)):
        for u in bays(length, margin=0.6):
            for row in ROWS:
                kit.hole(window(u, *row), 0.4, WALL, GLASS)


def wing_cuts(a, b, length):
    if min(a[0], b[0]) > BACK:
        return
    for u in bays(length, 3.4, 0.5):
        for row in WING_ROWS:
            kit.hole(window(u, *row), 0.35, WALL, GLASS)


def cuts():
    for a, b in edges(OUTER):
        with kit.side(a, b) as length:
            main_cuts(a, b, length)
    for a, b in edges(WING_PLAN):
        with kit.side(a, b) as length:
            wing_cuts(a, b, length)


def band(z0, z1, out, colour):
    return [(-0.4, z0, colour), (out, z0, colour), (out, z1, colour), (-0.4, z1, colour)]


MOULDINGS = [
    band(0.0, PLINTH, 0.12, ROOF),
    band(*STRING, 0.12, WALL),
    band(*ARCHITRAVE, 0.08, WALL),
    [(-0.4, CORNICE[0]), (0.15, CORNICE[0]), (0.15, 11.25), (0.4, 11.25), (0.4, 11.4), (0.6, 11.4), (0.6, TOP), (-0.4, TOP)],
]


AROUND = [(FRONT, PY0), (PAV, PY0), (PAV, Y0), (BACK, Y0), (BACK, Y1), (PAV, Y1), (PAV, PY1), (FRONT, PY1)]


def mouldings():
    for z0, z1, colour in ((0.0, PLINTH, ROOF), (*STRING, WALL)):
        kit.strip(AROUND, -0.4, 0.12, z0, z1, colour)
    path = kit.Loop(SKIRT)
    for section in MOULDINGS[2:]:
        kit.sweep(path, section, WALL, closed=True, smooth=False)
    path = kit.Loop(WING_PLAN)
    for section in MOULDINGS[:2]:
        kit.sweep(path, section, WALL, closed=True, smooth=False)
    wing = kit.Loop(WING_PLAN)
    kit.sweep(wing, [(-0.4, 10.4), (0.1, 10.4), (0.1, 10.7), (0.45, 10.7), (0.45, WING_TOP), (-0.4, WING_TOP)], WALL, closed=True, smooth=False)


# Window dress on the long fronts: a frame and a cornice cap over each.
def dressing():
    for a, b in edges(OUTER):
        nx, ny = normal(a, b)
        if not (abs(ny) > 0.9 and (near(a[1], Y0) or near(a[1], Y1))):
            continue
        with kit.side(a, b) as length:
            for u in bays(length, margin=0.6):
                for w, sill, head in ROWS:
                    kit.surround(window(u, w, sill, head), 0.2, 0.1, WALL)
                    kit.relief(u - w / 2 - 0.35, u + w / 2 + 0.35, head + 0.2, head + 0.45, 0.25, WALL, bottom=True)


def pilasters():
    for a, b in edges(OUTER):
        nx, _ = normal(a, b)
        if not (nx > 0.9 and near(a[0], PAV)):
            continue
        with kit.side(a, b) as length:
            for u0, u1 in ((0.15, 1.05), (length - 1.05, length - 0.15)):
                kit.relief(u0, u1, PLINTH, 9.2, 0.22, WALL)
                kit.relief(u0 - 0.12, u1 + 0.12, 9.2, ARCHITRAVE[0], 0.32, WALL, bottom=True)
            kit.relief(length / 2 - 1.6, length / 2 + 1.6, NICHE[1] - 0.25, NICHE[1], 0.2, WALL, bottom=True)
            kit.surround([(length / 2 - PLAQUE[0] / 2, PLAQUE[1]), (length / 2 + PLAQUE[0] / 2, PLAQUE[1]),
                          (length / 2 + PLAQUE[0] / 2, PLAQUE[2]), (length / 2 - PLAQUE[0] / 2, PLAQUE[2])], 0.2, 0.1, WALL)


# A Corinthian column from z0 to z1: a moulded base, a tapering shaft, a flared bell capital under its abacus.
def column(x, y, z0, z1, r, colour=WALL):
    zc = z1 - 2.5 * r
    kit.lathe([(1.3 * r, z0), (1.3 * r, z0 + 0.3 * r), (1.08 * r, z0 + 0.5 * r), (1.15 * r, z0 + 0.7 * r), (r, z0 + 0.9 * r),
               (0.88 * r, zc), (0.95 * r, zc + 0.2 * r), (1.12 * r, zc + 1.2 * r), (1.32 * r, zc + 2.1 * r)],
              colour, x=x, y=y, segments=12)
    kit.box(x - 1.42 * r, y - 1.42 * r, zc + 2.1 * r, x + 1.42 * r, y + 1.42 * r, z1, colour)


def portico():
    kit.box(LOGGIA, PY0, 0.0, FRONT, PY1, FLOOR, ROOF)
    for k in range(4):
        kit.box(FRONT - 0.1, PY0, FLOOR * k / 4, FRONT + 0.75 * (4 - k), PY1, FLOOR * (k + 1) / 4, ROOF)
    for y in COLUMNS:
        column(FRONT_ROW, y, FLOOR, ARCHITRAVE[0], COLUMN_R)
        column(BACK_ROW, y, FLOOR, ARCHITRAVE[0], COLUMN_R * 0.92)
    kit.box(LOGGIA - 0.05, PY0, ARCHITRAVE[0], FRONT, PY1, TOP, WALL)
    with kit.side((LOGGIA, PY1), (LOGGIA, PY0)) as length:
        for k in RED_BAYS:
            u0, u1 = PY1 - COLUMNS[k + 1] + 0.55, PY1 - COLUMNS[k] - 0.55
            kit.relief(u0, u1, FLOOR, ARCHITRAVE[0] - 0.3, 0.05, RED)
        door = PY1 - (COLUMNS[5] + COLUMNS[6]) / 2
        kit.relief(door - 1.2, door + 1.2, FLOOR, 5.2, 0.12, GLASS)
        kit.relief(door - 1.45, door + 1.45, 5.2, 5.5, 0.18, WALL, bottom=True)
        kit.relief(-0.1, length + 0.1, ARCHITRAVE[0] - 0.3, ARCHITRAVE[0], 0.15, WALL, bottom=True)


def attic():
    kit.wall(kit.Loop(SKIRT), TOP, PARAPET, 0.45, WALL, offset=-0.1)
    kit.wall(kit.Loop(SKIRT), PARAPET, PARAPET + 0.2, 0.65, WALL, offset=0.0)
    with kit.side((FRONT - 0.1, PY1), (FRONT - 0.1, PY0)) as length:
        for u in bays(length, 2.9, 0.3):
            if abs(u - length / 2) < CLOCK[1] + 0.8:
                continue
            kit.relief(u - 1.05, u + 1.05, TOP + 0.35, PARAPET - 0.25, 0.06, ROOF)
    for y0, y1 in ((Y0, PY0), (PY1, Y1)):
        kit.box(31.5, y0, TOP, PAV, y1, PAV_TOP, WALL)
        kit.box(31.3, y0 - 0.2, PAV_TOP, PAV + 0.2, y1 + 0.2, PAV_TOP + 0.3, WALL)
        with kit.side((PAV, y1), (PAV, y0)) as length:
            kit.relief(0.7, length - 0.7, PAV_TOP - 1.4, PAV_TOP - 0.35, 0.06, ROOF)
        a, b = ((PAV, y0), (31.5, y0)) if y0 < 0 else ((31.5, y1), (PAV, y1))
        with kit.side(a, b) as length:
            kit.relief(0.7, length - 0.7, PAV_TOP - 1.4, PAV_TOP - 0.35, 0.06, ROOF)


def statues():
    for y0, y1 in ((Y0, PY0), (PY1, Y1)):
        y = (y0 + y1) / 2
        kit.box(PAV - 0.85, y - 0.55, NICHE[1], PAV - 0.15, y + 0.55, NICHE[1] + 0.35, WALL)
        kit.statue(PAV - 0.45, y, NICHE[1] + 0.35, 3.3, WALL, squash=0.7, width=1.25)


# A reclining figure lying along `side` (+1 or -1 in y) from the clock: legs out, torso raised toward the middle.
def reclining(side, z):
    s = side
    body = [(33.0, s * 3.3, z + 0.25), (33.05, s * 2.3, z + 0.35), (33.1, s * 1.5, z + 0.5), (32.95, s * 1.15, z + 1.2),
            (32.85, s * 0.95, z + 1.75)]
    kit.tube(body, [0.28, 0.33, 0.45, 0.42, 0.36], WALL, segments=8, cap=True)
    kit.blob(0.3, 0.3, WALL, x=33.0, y=s * 3.4, z=z + 0.25, segments=6, steps=3)
    kit.blob(0.3, 0.36, WALL, x=32.85, y=s * 0.88, z=z + 2.2, segments=8, steps=4)
    kit.bar((32.95, s * 1.1, z + 1.55), (33.25, s * 1.9, z + 0.9), 0.14, WALL, sides=6)


def clock_group():
    x, half, top, cz, cr = CLOCK
    kit.box(31.6, -half, TOP, x, half, top, WALL)
    kit.box(31.45, -half - 0.15, top, x + 0.15, half + 0.15, top + 0.25, WALL)
    with kit.side((x, half), (x, -half)) as length:
        ring = [(length / 2 + (cr + 0.2) * math.sin(2 * math.pi * i / 24), cz + (cr + 0.2) * math.cos(2 * math.pi * i / 24)) for i in range(24)]
        face = [(length / 2 + cr * math.sin(2 * math.pi * i / 24), cz + cr * math.cos(2 * math.pi * i / 24)) for i in range(24)]
        kit.prism(ring, -0.05, 0.12, GOLD, axis="y")
        kit.prism(face, 0.1, 0.16, GLASS, axis="y")
    for s in (-1, 1):
        reclining(s, top + 0.25)
        z = PARAPET + 0.2
        kit.lathe([(0.0, z), (0.35, z), (0.35, z + 0.25), (0.2, z + 0.4), (0.45, z + 0.9), (0.3, z + 1.3),
                   (0.1, z + 1.45), (0.0, z + 1.5)], WALL, x=33.35, y=s * (half + 0.9), segments=10)


def flag():
    px, py, top = POLE
    w, h = FLAG
    kit.cylinder(0.14, TOP, top, WALL, x=px, y=py, segments=8, top=0.09)
    kit.blob(0.22, 0.22, GOLD, x=px, y=py, z=top, segments=8, steps=4)
    kit.box(px - 0.05, py + 0.12, top - 0.6 - h, px + 0.05, py + 0.12 + w, top - 0.6, BLUE)
    kit.box(px - 0.05, py + 0.12, top - 0.6 - 2 * h, px + 0.05, py + 0.12 + w, top - 0.6 - h, YELLOW)


def roof():
    x0, x1, y0, y1 = SKY
    base = [(BACK + 0.4, Y0 + 0.4), (FRONT - 0.5, Y0 + 0.4), (FRONT - 0.5, Y1 - 0.4), (BACK + 0.4, Y1 - 0.4)]
    top = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    kit.loft([(TOP - 0.2, base), (ROOF_TOP, top)], ROOF, cap=GLASS, smooth=False)
    kit.hip(WING[0] + 0.3, BACK + 0.3, Y0 + 0.3, WING[1] - 0.3, WING_TOP, 2.2, ROOF)


def rotunda():
    path = kit.Ellipse(ROT_A, ROT_B, 180.0, 360.0, x=ROT_X, y=ROT_Y)
    kit.openings(path, 8, 0.0, STRING[0], ROWS[0][0], ROWS[0][1], ROWS[0][2], WALL, GLASS, depth=0.4, back=0.8)
    kit.openings(path, 8, STRING[0], ARCHITRAVE[0], ROWS[1][0], ROWS[1][1], ROWS[1][2], WALL, GLASS, depth=0.4, back=0.8)
    kit.wall(path, ARCHITRAVE[0], TOP, 1.2, WALL)
    for section in MOULDINGS:
        kit.sweep(path, section, WALL, smooth=True)
    eave = kit.trace(path, 0.6, step=1.5)
    kit.prism(eave, TOP - 0.25, TOP, WALL)
    peak = [(ROT_X + 0.15 * (px - ROT_X), ROT_Y + 0.15 * (py - ROT_Y)) for px, py in eave]
    kit.loft([(TOP, kit.trace(path, 0.3, step=1.5)), (TOP + 1.1, peak)], ROOF, cap=ROOF)


kit.carve(body, cuts)
mouldings()
dressing()
pilasters()
portico()
attic()
statues()
clock_group()
flag()
roof()
rotunda()

kit.finish("odesa_city_hall")
