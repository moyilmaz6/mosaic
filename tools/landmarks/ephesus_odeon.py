import math

import kit

MARBLE, MARBLE_SHADE = "marble", "marble_shade"
RUBBLE, RUBBLE_SHADE = "travertine", "travertine_shade"
FLOOR, VOID = "travertine_shade", "void"

SLAB = 0.2
R = 22.3
END = 81.2
CHORD = 3.4
ORCH = 6.8
PODIUM = 1.2

LOWER_ROWS, LOWER_DEPTH, LOWER_RISE = 10, 0.7, 0.42
DIAZOMA, PRAECINCTIO = 1.0, 2.2
UPPER_ROWS, UPPER_DEPTH, UPPER_RISE = 7, 0.8, 0.45
PARAPET = 2.6

STAIRS = (-50.0, -15.0, 15.0, 50.0)
STAIR_W = 1.0

STAGE_X = 22.4
PLATFORM_X = 15.5
PULPITUM, PLATFORM = 7.6, 1.3
FRONS, FRONS_H = 8.8, 2.0
BACK, BACK_T, BACK_H = 11.0, 1.2, 3.0
DOORS = (-12.0, -6.0, 0.0, 6.0, 12.0)

PERISTYLE = [(25.0, 5.2), (56.1, 5.2), (56.1, -33.9), (25.0, -33.9)]
PRYTANEION = [(56.1, 5.2), (79.0, 5.2), (79.0, -42.2), (56.1, -42.2)]
BANQUET = [(79.0, 5.3), (124.9, 5.3), (124.9, -23.1), (79.0, -23.1)]
PLAN_X, PLAN_Y, PLAN_M = 79.0, 5.2, 10.0

COLUMNS = (61.65, 65.85)
EAST_ROW = (312, 350, 385, 420, 455, 484)
NORTH_ROW = (285, 320, 470)
SOUTH_ROW = (370, 415, 440, 462, 485, 510)


def rows():
    r, z = ORCH, PODIUM
    lower = []
    for k in range(LOWER_ROWS):
        lower.append((r, r + LOWER_DEPTH, z))
        r, z = r + LOWER_DEPTH, z + LOWER_RISE
    diazoma = (r, r + DIAZOMA, z)
    r += DIAZOMA
    z += PRAECINCTIO
    upper = []
    for k in range(UPPER_ROWS):
        upper.append((r, r + UPPER_DEPTH, z))
        r, z = r + UPPER_DEPTH, z + UPPER_RISE
    walk = (r, R - 1.4, z)
    return lower, diazoma, upper, walk


LOWER, DIAZ, UPPER, TOP = rows()
CREST = TOP[2] + PARAPET


# The cavea's section, v out from the outer wall, walked from the outer foot over the crest down to the orchestra.
def section():
    out = [(0.0, 0.0, RUBBLE), (0.0, CREST, RUBBLE), (TOP[1] - R, CREST, RUBBLE), (TOP[1] - R, TOP[2], RUBBLE)]
    for r0, r1, z in [TOP] + UPPER[::-1]:
        out += [(r1 - R, z, RUBBLE), (r0 - R, z, RUBBLE_SHADE)]
    r0, r1, z = DIAZ
    out += [(r1 - R, z + PRAECINCTIO, RUBBLE), (r1 - R, z, MARBLE), (r0 - R, z, MARBLE_SHADE)]
    for r0, r1, z in LOWER[::-1]:
        out += [(r1 - R, z, MARBLE), (r0 - R, z, MARBLE_SHADE)]
    out.append((ORCH - R, SLAB, FLOOR))
    clean = [out[0]]
    for p in out[1:]:
        if abs(p[0] - clean[-1][0]) > 1e-6 or abs(p[1] - clean[-1][1]) > 1e-6:
            clean.append(p)
        else:
            clean[-1] = p
    return clean


def polar(r, bearing, z=0.0):
    b = math.radians(bearing)
    return (r * math.sin(b), r * math.cos(b), z)


def floor():
    arc = [polar(R, END + (360.0 - 2 * END) * i / 48)[:2] for i in range(49)]
    plan = [(STAGE_X + 1.6, BACK), (STAGE_X + 1.6, CHORD)] + [p for p in arc] + [(-STAGE_X - 1.6, CHORD), (-STAGE_X - 1.6, BACK)]
    kit.prism(plan, 0.0, SLAB, FLOOR)
    for block in (PERISTYLE, PRYTANEION, BANQUET):
        kit.prism(block, 0.0, SLAB, FLOOR)


def cavea():
    path = kit.Arc(R, END, 360.0 - END)
    sec = section()
    kit.sweep(path, sec, RUBBLE, step=1.5)
    for u, toward in ((0.0, -1.0), (path.length, 1.0)):
        p, n = path.at(u)
        t = (n.y * toward, -n.x * toward, 0.0)
        pts = [(p.x + n.x * v, p.y + n.y * v, z) for v, z, _ in sec] + [(p.x + n.x * (ORCH - R), p.y + n.y * (ORCH - R), 0.0)]
        kit.face(pts, t, RUBBLE)


def stairs():
    for b in STAIRS:
        with kit.frame(turn=180.0 + b):
            for r0, r1, z in LOWER:
                kit.box(-STAIR_W / 2, (r0 + r1) / 2, z, STAIR_W / 2, r1, z + LOWER_RISE / 2, MARBLE)
    for b in (-35.0, 0.0, 35.0):
        with kit.frame(turn=180.0 + b):
            for r0, r1, z in UPPER:
                kit.box(-STAIR_W / 2, (r0 + r1) / 2, z, STAIR_W / 2, r1, z + UPPER_RISE / 2, RUBBLE)


def vomitoria():
    for b in (-62.0, 62.0):
        with kit.frame(turn=180.0 + b):
            y = TOP[1] - 1.2
            kit.openings(kit.Line((2.6, y), (-2.6, y)), 1, UPPER[-1][2], CREST + 0.3, 2.2, TOP[2], TOP[2] + 2.3, RUBBLE, VOID, depth=1.0, back=0.2, arch=True)


def stage():
    kit.box(-STAGE_X, 1.0, 0.0, STAGE_X, PULPITUM, SLAB + 0.1, MARBLE)
    kit.box(-PLATFORM_X, CHORD, 0.0, PLATFORM_X, PULPITUM, PLATFORM, MARBLE)
    for s0, s1 in kit.spans(-PLATFORM_X, PLATFORM_X, [(d - (1.6 if d == 0.0 else 1.1), d + (1.6 if d == 0.0 else 1.1)) for d in DOORS]):
        kit.box(s0, PULPITUM, 0.0, s1, FRONS, FRONS_H, RUBBLE)
    for s in (-1, 1):
        x0, x1 = sorted((s * STAGE_X, s * (STAGE_X + 1.6)))
        kit.box(x0, PULPITUM, 0.0, x1, BACK, 2.4, RUBBLE)
        kit.box(min(s * PLATFORM_X, s * STAGE_X), PULPITUM, 0.0, max(s * PLATFORM_X, s * STAGE_X), FRONS, FRONS_H, RUBBLE)
        a, b = (s * STAGE_X, CHORD), (s * STAGE_X, PULPITUM)
        kit.openings(kit.Line(*((a, b) if s > 0 else (b, a))), 1, 0.0, 4.2, 2.4, 0.0, 3.6, MARBLE, VOID, depth=1.2, back=0.4, arch=True)
    back = kit.Line((-STAGE_X - 1.6, BACK), (STAGE_X + 1.6, BACK))
    kit.openings(back, 7, 0.0, BACK_H, 1.8, 0.0, 2.4, MARBLE, VOID, depth=0.6, back=BACK_T - 0.6)


def doric(x, y, z0, shaft, r):
    kit.cylinder(r, z0, z0 + shaft, MARBLE, x, y, segments=12, top=0.88 * r)
    kit.lathe([(0.88 * r, z0 + shaft), (1.25 * r, z0 + shaft + 0.35)], MARBLE, x, y, segments=12)
    kit.box(x - 1.3 * r, y - 1.3 * r, z0 + shaft + 0.35, x + 1.3 * r, y + 1.3 * r, z0 + shaft + 0.6, MARBLE)
    return z0 + shaft + 0.6


# The site board's plan of the Prytaneion and the Rhodian Peristyle, in its pixels (10 to the metre, north up), as model metres.
def plan(px, py):
    return (PLAN_X - (px - 15) / PLAN_M, PLAN_Y - (490 - py) / PLAN_M)


def block(px0, py0, px1, py1, z0, z1, colour):
    (xa, ya), (xb, yb) = plan(px0, py0), plan(px1, py1)
    kit.box(min(xa, xb), min(ya, yb), z0, max(xa, xb), max(ya, yb), z1, colour)


def column(px, py, height, z0=SLAB, r=0.5, capital=True):
    x, y = plan(px, py)
    kit.box(x - 0.65, y - 0.65, 0.0, x + 0.65, y + 0.65, z0 + 0.3, MARBLE)
    if capital:
        kit.cylinder(r, z0 + 0.3, z0 + height - 0.5, MARBLE, x, y, segments=12, top=0.9 * r)
        kit.box(x - 0.8, y - 0.45, z0 + height - 0.5, x + 0.8, y + 0.45, z0 + height - 0.15, MARBLE)
        kit.box(x - 0.65, y - 0.65, z0 + height - 0.15, x + 0.65, y + 0.65, z0 + height, MARBLE)
    else:
        kit.cylinder(r, z0 + 0.3, z0 + height, MARBLE, x, y, segments=12)


def ring(x0, y0, x1, y1, t, height, colour):
    kit.box(x0, y0, 0.0, x1, y0 + t, height, colour)
    kit.box(x0, y1 - t, 0.0, x1, y1, height, colour)
    kit.box(x0, y0 + t, 0.0, x0 + t, y1 - t, height, colour)
    kit.box(x1 - t, y0 + t, 0.0, x1, y1 - t, height, colour)


def peristyle():
    x0, x1, y0, y1 = PERISTYLE[0][0], PERISTYLE[1][0], PERISTYLE[2][1], PERISTYLE[0][1]
    kit.box(x0, y0, 0.0, x1, y0 + 1.0, 1.4, RUBBLE)
    kit.box(x0, y0 + 1.0, 0.0, x0 + 1.0, plan(0, 272)[1] - 0.6, 1.4, RUBBLE)
    kit.box(x0 + 1.0, plan(0, 272)[1] - 0.6, 0.0, x1, plan(0, 272)[1] + 0.6, 0.6, MARBLE)
    kit.box(x0, y1 - 1.0, 0.0, x1, y1, 0.6, MARBLE)
    kit.box(x0, plan(0, 272)[1] + 0.6, 0.0, x0 + 2.6, y1 - 1.0, 0.6, MARBLE)
    block(265, 300, 440, 465, 0.0, 0.5, RUBBLE)
    block(275, 310, 430, 455, 0.5, 1.0, RUBBLE)
    block(290, 318, 415, 375, 1.0, 1.6, MARBLE)
    block(290, 395, 400, 440, 1.0, 1.6, MARBLE)
    block(383, 232, 393, 300, 0.0, 1.2, RUBBLE)
    block(360, 300, 372, 390, 0.0, 1.2, RUBBLE)
    block(245, 388, 340, 400, 0.0, 1.2, RUBBLE)
    block(300, 400, 312, 482, 0.0, 1.2, RUBBLE)
    for k, py in enumerate(EAST_ROW):
        column(537, py, 7.2 if k in (1, 2) else 2.4 if k % 2 else 1.6, 0.6, capital=k in (1, 2))
    for k, px in enumerate(NORTH_ROW):
        column(px, 272, 1.8 if k % 2 else 1.2, 0.6, capital=False)
    for k, px in enumerate(SOUTH_ROW):
        column(px, 484, 2.0 if k % 2 else 1.3, 0.6, capital=False)


def prytaneion():
    walls = [
        (15, 15, 25, 490, 1.8),
        (25, 478, 245, 490, 0.9),
        (240, 30, 252, 275, 2.4),
        (252, 130, 285, 140, 2.0),
        (275, 140, 285, 175, 2.0),
        (252, 165, 275, 175, 2.0),
        (252, 185, 280, 195, 1.6),
        (252, 230, 275, 240, 1.6),
        (88, 42, 155, 54, 2.8),
        (190, 42, 252, 54, 2.8),
        (55, 15, 65, 42, 2.0),
        (180, 15, 190, 42, 2.0),
        (95, 54, 107, 213, 2.8),
        (22, 105, 95, 115, 2.0),
        (22, 203, 95, 213, 2.0),
        (107, 203, 150, 213, 2.2),
        (185, 203, 240, 213, 2.2),
    ]
    for px0, py0, px1, py1, h in walls:
        block(px0, py0, px1, py1, 0.0, h, RUBBLE)
    for px, py in ((120, 75), (225, 75), (120, 185)):
        block(px - 7, py - 7, px + 7, py + 7, 0.0, 0.7, MARBLE)
    block(218, 178, 232, 192, 0.0, 5.6, MARBLE)
    block(160, 120, 185, 145, 0.0, 0.6, MARBLE)
    block(35, 275, 245, 292, 0.0, 0.5, MARBLE)
    block(65, 292, 195, 440, 0.0, 0.35, MARBLE)
    block(75, 302, 185, 430, 0.0, 0.4, FLOOR)
    y = plan(0, 207)[1]
    kit.box(COLUMNS[0] - 1.4, y - 1.0, 0.0, COLUMNS[1] + 1.4, y + 1.6, 0.5, MARBLE)
    top = 0.0
    for x in COLUMNS:
        top = doric(x, y + 0.3, 0.5, 6.9, 0.52)
    a, b = COLUMNS[0] - 0.75, COLUMNS[-1] + 0.75
    kit.box(a, y - 0.35, top, b, y + 0.95, top + 0.85, MARBLE)
    kit.box(a + 0.2, y - 0.2, top + 0.85, a + 1.6, y + 0.8, top + 1.7, MARBLE)
    x, yy = plan(85, 283)
    doric(x, yy, 0.5, 1.6, 0.5)


def banquet():
    x0, x1, y0, y1 = BANQUET[0][0], BANQUET[1][0], BANQUET[2][1], BANQUET[0][1]
    ring(x0 + 0.4, y0, x1, y1, 1.0, 1.6, RUBBLE)
    kit.box(x0 + 0.4, y0 + 11.0, 0.0, x0 + 14.0, y0 + 12.0, 1.6, RUBBLE)
    kit.box(x0 + 14.0, y0 + 1.0, 0.0, x0 + 15.0, y0 + 12.0, 1.6, RUBBLE)
    kit.box(x0 + 30.0, y0 + 1.0, 0.0, x0 + 31.0, y1 - 1.0, 1.2, RUBBLE)


floor()
cavea()
stairs()
vomitoria()
stage()
peristyle()
prytaneion()
banquet()
kit.finish("ephesus_odeon")
