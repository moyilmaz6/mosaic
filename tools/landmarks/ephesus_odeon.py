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

PRYTANEION = [(25.0, 5.2), (56.1, 5.2), (56.1, -33.9), (25.0, -33.9)]
HALL = -14.0
COLUMNS = (38.5, 42.6)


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
    kit.prism(PRYTANEION, 0.0, SLAB, FLOOR)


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


def prytaneion():
    x0, x1, y0, y1 = PRYTANEION[0][0], PRYTANEION[1][0], PRYTANEION[2][1], PRYTANEION[0][1]
    t = 1.0
    kit.box(x0, y0, 0.0, x1, y0 + t, 3.2, RUBBLE)
    kit.box(x0, y0 + t, 0.0, x0 + t, y1, 1.8, RUBBLE)
    kit.box(x1 - t, y0 + t, 0.0, x1, y1, 2.2, RUBBLE)
    for s0, s1 in kit.spans(x0 + t, x1 - t, [(38.0, 43.0)]):
        kit.box(s0, y1 - t, 0.0, s1, y1, 1.0, RUBBLE)
    for x in (33.0, 48.0):
        kit.box(x - 0.5, y0 + t, 0.0, x + 0.5, HALL, 2.6, RUBBLE)
    for s0, s1 in kit.spans(x0 + t, x1 - t, [(36.5, 44.5)]):
        kit.box(s0, HALL - 1.0, 0.0, s1, HALL, 2.0, RUBBLE)
    kit.box(34.0, HALL, 0.0, 47.0, HALL + 2.6, 0.5, MARBLE)
    kit.box(30.0, HALL + 2.6, 0.0, 51.0, HALL + 9.0, SLAB + 0.15, MARBLE)
    top = 0.0
    for x in COLUMNS:
        top = doric(x, HALL + 1.3, 0.5, 6.9, 0.52)
    a, b = COLUMNS[0] - 0.75, COLUMNS[-1] + 0.75
    kit.box(a, HALL + 0.65, top, b, HALL + 1.95, top + 0.85, MARBLE)
    kit.box(b - 1.6, HALL + 0.8, top + 0.85, b - 0.2, HALL + 1.8, top + 1.7, MARBLE)
    doric(46.5, HALL + 3.6, SLAB + 0.15, 1.6, 0.5)
    kit.box(29.0, HALL - 6.0, 0.0, 30.0, HALL - 5.0, 5.4, MARBLE)


floor()
cavea()
stairs()
vomitoria()
stage()
prytaneion()
kit.finish("ephesus_odeon")
