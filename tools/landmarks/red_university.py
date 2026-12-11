import math

import kit

WALL, BLACK, GLASS, ROOF, STONE = "crimson", "bronze_dark", "glass_pale", "lead_pale", "granite"

EAVE, RIDGE = 17.4, 21.4
PLINTH = 0.8
BELTS = ((4.4, 4.7), (8.6, 8.9))
PITCH = 4.4
# (width, sill, head, arched)
ROWS = ((1.5, 1.4, 3.4, False), (1.7, 5.0, 7.8, False), (1.8, 9.6, 13.6, True))
FRIEZE = (1.2, 15.15, 15.95, False)

FRONT_Y, BACK_Y = 56.8, -50.0
NORTH_X, NORTH_IN, SOUTH_X, SOUTH_IN = -72.9, -69.7, 73.3, 70.4
CX0, CX1, CY0, CY1 = -47.0, 44.7, -30.2, 34.8
BX0, BX1, BY0, BY1 = (NORTH_IN + CX0) / 2, (SOUTH_IN + CX1) / 2, (BACK_Y + CY0) / 2, (FRONT_Y + CY1) / 2

PORTICO = (-16.3, 18.4)
PORTICO_Y = 62.3
AXIS, SPAN = 1.05, 4.45
COLUMNS = [AXIS + SPAN * (k - 3.5) for k in range(8)]
COLUMN_Y, FLOOR, PEDESTAL, CAPITAL = 60.3, 1.0, 4.0, 15.0

WEST = (-11.4, 13.2, -54.0)
APSES = [(-57.8, -54.4), (58.4, -54.6)]
APSE_R, APSE_Y, APSE_TOP = 8.4, -54.0, 20.8

FRONT_RANGE = [(NORTH_X, CY1), (-17.9, CY1), (-17.9, 27.8), (17.0, 27.8), (17.0, CY1), (SOUTH_X, CY1),
               (SOUTH_X, FRONT_Y), (NORTH_X, FRONT_Y)]
NORTH_RANGE = [(NORTH_X, CY0), (CX0, CY0), (CX0, CY1), (NORTH_X, CY1), (NORTH_X, 32.9), (NORTH_IN, 32.9),
               (NORTH_IN, -25.5), (NORTH_X, -25.5)]
SOUTH_RANGE = [(CX1, CY0), (SOUTH_X, CY0), (SOUTH_X, -26.2), (SOUTH_IN, -26.2), (SOUTH_IN, 32.5), (SOUTH_X, 32.5),
               (SOUTH_X, CY1), (CX1, CY1)]
BACK_RANGE = [(NORTH_X, CY0), (-19.1, CY0), (-19.1, -25.2), (16.7, -25.2), (16.7, CY0), (SOUTH_X, CY0),
              (SOUTH_X, BACK_Y), (67.7, BACK_Y), (67.7, -54.6), (44.2, -54.6), (44.2, BACK_Y), (WEST[1], BACK_Y),
              (WEST[1], WEST[2]), (WEST[0], WEST[2]), (WEST[0], BACK_Y), (-46.9, BACK_Y), (-46.9, -54.4),
              (-70.2, -54.4), (-70.2, BACK_Y), (NORTH_X, BACK_Y)]
RANGES = [FRONT_RANGE, NORTH_RANGE, SOUTH_RANGE, BACK_RANGE]

OUTER = [(NORTH_X, FRONT_Y), (SOUTH_X, FRONT_Y), (SOUTH_X, 32.5), (SOUTH_IN, 32.5), (SOUTH_IN, -26.2),
         (SOUTH_X, -26.2), (SOUTH_X, BACK_Y), (67.7, BACK_Y), (67.7, -54.6), (44.2, -54.6), (44.2, BACK_Y),
         (WEST[1], BACK_Y), (WEST[1], WEST[2]), (WEST[0], WEST[2]), (WEST[0], BACK_Y), (-46.9, BACK_Y),
         (-46.9, -54.4), (-70.2, -54.4), (-70.2, BACK_Y), (NORTH_X, BACK_Y), (NORTH_X, -25.5), (NORTH_IN, -25.5),
         (NORTH_IN, 32.9), (NORTH_X, 32.9)]
COURT = [(CX0, CY0), (-19.1, CY0), (-19.1, -25.2), (16.7, -25.2), (16.7, CY0), (CX1, CY0), (CX1, CY1),
         (17.0, CY1), (17.0, 27.8), (-17.9, 27.8), (-17.9, CY1), (CX0, CY1)]


def area(points):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1])) / 2


# Edges walked with the wall's open side on the left of a to b (kit.side's frame).
def edges(points, outward=True):
    pts = list(points) if (area(points) < 0) == outward else list(points)[::-1]
    return list(zip(pts, pts[1:] + pts[:1]))


def window(u, width, sill, head, arched):
    if arched:
        return kit.opening(width, sill, head - width / 2, head, u=u, steps=3)
    return kit.opening(width, sill, head, head, u=u)


def bays(u0, u1, count=None):
    n = count or max(1, round((u1 - u0) / PITCH))
    return [u0 + (u1 - u0) * (k + 0.5) / n for k in range(n)]


def front_bays(a, length):
    x0 = a[0]
    p0, p1 = PORTICO[0] - x0, PORTICO[1] - x0
    side = bays(0.0, p0) + bays(p1, length)
    middle = [c - x0 for c in COLUMNS]
    between = [(u + v) / 2 for u, v in zip(middle, middle[1:])]
    return side, between


def face_windows(a, b, outer):
    length = math.dist(a, b)
    ny = (b[0] - a[0]) / length
    if length < 3.4:
        return
    west = outer and abs(a[1] - WEST[2]) < 0.1 and abs(b[1] - WEST[2]) < 0.1
    if outer and ny < -0.9 and min(a[1], b[1]) < BACK_Y - 3.0 and not west:
        return
    if outer and ny > 0.9:
        side, between = front_bays(a, length)
        for u in side:
            for row in ROWS:
                kit.hole(window(u, *row), 0.5, WALL, GLASS)
        for u in between:
            for row in ROWS[1:]:
                kit.hole(window(u, *row), 0.5, WALL, GLASS)
        door = between[len(between) // 2]
        kit.hole(kit.opening(2.6, FLOOR, 4.6, 4.6, u=door), 0.7, WALL, GLASS)
        return
    rows = ROWS + (FRIEZE,) if outer and ny < -0.9 else ROWS
    for u in bays(0.0, length, 5 if west else None):
        for row in rows:
            kit.hole(window(u, *row), 0.5, WALL, GLASS)


def body():
    for plan in RANGES:
        kit.prism(plan, 0.0, EAVE, WALL)


def cuts():
    for points, outer in ((OUTER, True), (COURT, False)):
        for a, b in edges(points, outer):
            with kit.side(a, b):
                face_windows(a, b, outer)


def band(z0, z1, out, colour):
    return [(-0.4, z0, colour), (out, z0, colour), (out, z1, colour), (-0.4, z1, colour)]


CORNICE = [(-0.4, 14.8), (0.12, 14.8), (0.12, 15.1), (0.06, 15.1), (0.06, 16.3), (0.3, 16.3, BLACK),
           (0.3, 16.55), (0.75, 16.55), (0.75, EAVE), (-0.4, EAVE)]
MOULDINGS = [band(0.0, PLINTH, 0.12, STONE)] + [band(z0, z1, 0.15, WALL) for z0, z1 in BELTS] + [CORNICE]


def inward(section):
    pts = section[::-1]
    return [(-p[0], p[1], *pts[(j + 1) % len(pts)][2:]) for j, p in enumerate(pts)]


def mouldings():
    for points, flip in ((OUTER, False), (COURT, True)):
        path = kit.Loop(points)
        for section in MOULDINGS:
            section = inward(section) if flip else section
            kit.sweep(path, section, WALL, closed=True, smooth=False)


# An Ionic column from z0 to z1 facing local +y, its volutes at either side: black base and capital, red shaft.
def column(x, y, z0, z1, r, turn=0.0):
    zc = z1 - 1.55 * r
    with kit.frame(x, y, turn=turn):
        kit.lathe([(1.3 * r, z0), (1.3 * r, z0 + 0.38 * r), (1.08 * r, z0 + 0.65 * r), (1.18 * r, z0 + 0.9 * r),
                   (r, z0 + 1.15 * r)], BLACK, segments=16)
        kit.lathe([(r, z0 + 1.15 * r), (0.86 * r, zc)], WALL, segments=16)
        kit.lathe([(0.86 * r, zc), (1.02 * r, zc + 0.35 * r), (1.08 * r, zc + 0.6 * r)], BLACK, segments=16)
        top = z1 - 0.32 * r
        kit.box(-1.3 * r, -0.95 * r, zc + 0.6 * r, 1.3 * r, 0.95 * r, top, BLACK)
        for s in (-1.0, 1.0):
            kit.bar((s * 1.3 * r, -1.0 * r, zc + 0.62 * r), (s * 1.3 * r, 1.0 * r, zc + 0.62 * r), 0.5 * r, BLACK, sides=8)
        kit.box(-1.4 * r, -1.4 * r, top, 1.4 * r, 1.4 * r, z1, BLACK)


def portico():
    x0, x1 = PORTICO
    for k, depth in enumerate((0.0, 0.4, 0.8)):
        kit.box(x0, FRONT_Y - 0.2, FLOOR * k / 3, x1, PORTICO_Y - depth, FLOOR * (k + 1) / 3, STONE)
    for x in COLUMNS:
        colour = BLACK if x in (COLUMNS[0], COLUMNS[-1]) else WALL
        kit.box(x - 1.0, COLUMN_Y - 1.0, FLOOR, x + 1.0, COLUMN_Y + 1.0, PEDESTAL - 0.35, colour)
        kit.box(x - 1.12, COLUMN_Y - 1.12, PEDESTAL - 0.35, x + 1.12, COLUMN_Y + 1.12, PEDESTAL, colour)
        column(x, COLUMN_Y, PEDESTAL, CAPITAL, 0.65)
    back = FRONT_Y - 0.1
    kit.box(x0, back, CAPITAL, x1, 61.4, 15.9, WALL)
    kit.box(x0, back, 15.9, x1, 61.3, 16.3, WALL)
    kit.box(x0 - 0.1, back, 16.3, x1 + 0.1, 61.6, 16.55, BLACK)
    kit.box(x0 - 0.3, back, 16.55, x1 + 0.3, PORTICO_Y, EAVE, WALL)
    kit.box(x0, back, EAVE, x1, 61.6, 20.0, WALL)
    kit.box(x0 - 0.2, back, 20.0, x1 + 0.2, 61.85, 20.4, WALL)
    kit.box(-10.6, 57.6, 20.4, 12.7, 61.0, 21.4, WALL)
    kit.box(-10.8, 57.4, 21.4, 12.9, 61.2, 21.7, WALL)


def west_front():
    x0, x1, y = WEST
    with kit.side((x1, y), (x0, y)) as length:
        for k in range(6):
            u = min(max(length * k / 5, 0.65), length - 0.65)
            kit.relief(u - 0.65, u + 0.65, PLINTH, 14.8, 0.35, WALL)
    with kit.frame(turn=180.0):
        kit.pediment(-x1, -x0, -CY0 - 5.0, -y + 0.3, EAVE, 4.6, WALL, ROOF, WALL, depth=0.8, frame=0.9)


def apse(x, face):
    start = math.degrees(math.acos((face - APSE_Y) / APSE_R))
    path = kit.Arc(APSE_R, start, 360.0 - start, x=x, y=APSE_Y)
    bands = [(0.0, BELTS[0][0], ROWS[0]), (BELTS[0][0], BELTS[1][0], ROWS[1]), (BELTS[1][0], 14.8, ROWS[2])]
    for z0, z1, (width, sill, head, arched) in bands:
        kit.openings(path, 5, z0, z1, width, sill, head, WALL, GLASS, depth=0.5, back=0.6, arch=arched, segments=6)
    kit.wall(path, 14.8, EAVE, 1.1, WALL)
    for section in MOULDINGS:
        kit.sweep(path, section, WALL, closed=True)
    for k in range(1, 5):
        u = path.length * k / 5
        px, py = path.point(u, 0.2)
        _, n = path.at(u)
        column(px, py, BELTS[0][0], 14.8, 0.5, turn=math.degrees(math.atan2(n.x, n.y)))
    kit.cylinder(APSE_R, EAVE, APSE_TOP - 0.5, WALL, x, APSE_Y, segments=48)
    kit.cylinder(APSE_R + 0.3, APSE_TOP - 0.5, APSE_TOP, WALL, x, APSE_Y, segments=48)
    kit.cap(APSE_R, APSE_TOP, 1.3, ROOF, x, APSE_Y, segments=48, steps=6)


def ridge_of(p, x0, x1, y0, y1):
    return (min(max(p[0], x0), x1), min(max(p[1], y0), y1))


def roof():
    eaves = [p for p in OUTER if p not in ((WEST[1], BACK_Y), (WEST[1], WEST[2]), (WEST[0], WEST[2]), (WEST[0], BACK_Y))]
    ridge = [ridge_of(p, BX0, BX1, BY0, BY1) for p in eaves]
    court = [ridge_of(p, CX0, CX1, CY0, CY1) for p in eaves]
    kit.loft([(EAVE, eaves), (RIDGE, ridge), (EAVE, court)], ROOF, smooth=False)
    kit.hip(-17.9, 17.6, 27.8, FRONT_Y, EAVE, 5.5, ROOF)
    kit.hip(-19.1, 16.7, BY0, -25.2, EAVE, 4.0, ROOF)


kit.carve(body, cuts)
mouldings()
portico()
west_front()
for x, face in APSES:
    apse(x, face)
roof()

kit.finish("red_university")
