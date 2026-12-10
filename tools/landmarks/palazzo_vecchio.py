import math

import kit

STONE, STONE_SHADE, VOID, ROOF, PLASTER, LEAD, GILT = (
    "brick", "brick_shade", "void", "tile", "travertine", "lead", "gilt",
)

SKIN = 0.15

FRONT_AT, FRONT_TURN = (-37.5, 45.4), -13.45
FORT = [(0.0, 0.0), (45.1, 0.0), (44.7, -28.9), (-5.9, -28.9)]

CORBEL, ARCADE, ARCH_HEAD, GALLERY = 26.6, 29.6, 32.4, 33.0
PARAPET, MERLON = 40.6, 42.6
PROUD = 1.6

TX0, TX1, TY0, TY1 = 12.0, 22.9, -7.2, PROUD
T_CORBEL, T_ARCADE, T_ARCH_HEAD, T_GALLERY, T_PARAPET = 59.0, 61.6, 64.2, 64.8, 69.3
T_PROUD = 1.3
B_SPRING, B_TOP, COL_R = 78.7, 83.1, 0.65
COLUMNS = [(13.2, 0.4), (21.7, 0.4), (21.7, -6.0), (13.2, -6.0)]
SPIRE = (17.45, -2.8)

REAR = [(-36.5, 15.9), (12.7, 27.7), (27.6, -5.9), (43.0, -55.4), (-15.0, -55.6), (-42.6, -49.2), (-35.6, -20.4), (-36.6, 0.1)]
PLASTERED = {4, 5}
COURT = [(12.7, -36.8), (7.4, -16.1), (-7.9, -19.8), (-11.8, -36.9)]
EAVE, EAVE_OVER, RIDGE, REAR_INSET, COURT_INSET = 27.0, 1.2, 30.6, 8.0, 6.0
SALONE = (-35.0, 19.0, -14.0, 10.0)
SALONE_EAVE = 31.0
CORNER = 1.2

FORT_ROWS = [(10.8, 16.4, 2.4, 11.6, 15.8, True), (20.1, 25.7, 2.4, 20.9, 25.1, True)]
GROUND_ROW = (3.8, 7.8, 1.3, 4.6, 7.0, False)
REAR_ROWS = [(4.6, 9.0, 1.6, 5.2, 8.2), (11.0, 15.8, 1.6, 11.6, 15.0), (17.2, 21.0, 1.5, 17.8, 20.4), (22.0, 25.4, 1.3, 22.6, 24.8)]


def area(points):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))


def spans(u0, u1, gaps):
    edges, u = [], u0
    for g0, g1 in sorted(gaps):
        edges.append((u, g0))
        u = g1
    edges.append((u, u1))
    return [(a, b) for a, b in edges if b - a > 0.05]


def row(parts, z0, z1, width, sill, head, colour, count=None, pitch=5.0, arch=False, depth=0.6):
    for a, b in parts:
        n = count or max(1, round((b - a) / pitch))
        kit.openings(kit.Line((a, SKIN), (b, SKIN)), n, z0, z1, width, sill, head, colour, VOID, depth=depth, back=0.45, arch=arch, segments=4)


def merlons(a, b, z, height, proud, width, pitch):
    n = max(1, round((b - a) / pitch))
    step = (b - a) / n
    for k in range(n):
        u = a + (k + 0.5) * step
        kit.box(u - width / 2, proud - 0.8, z, u + width / 2, proud, z + height, STONE)


def swallowtails(a, b, z, height, proud, width, pitch, notch=0.7, depth=0.6):
    n = max(1, round((b - a) / pitch))
    step = (b - a) / n
    for k in range(n):
        u, h = a + (k + 0.5) * step, width / 2
        tail = [(u - h, z), (u + h, z), (u + h, z + height), (u, z + height - notch), (u - h, z + height)]
        kit.prism(tail, proud - depth, proud, STONE, axis="y")


# Inside a side frame: corbels carrying an arcade band `proud` off the face, then the gallery wall with its windows, then the battlements.
def crown(length, proud, bay, pier, levels, windows, battlement, skip=()):
    corbel, arcade, arch_head, gallery, parapet = levels
    u0, u1 = -proud, length + proud
    n = max(1, round((u1 - u0) / bay))
    step = (u1 - u0) / n
    line = kit.Line((u0, proud), (u1, proud))
    kit.openings(line, n, arcade, gallery, step - pier, arcade, arch_head, STONE, STONE_SHADE, depth=proud - 0.1, back=0.1, arch=True, segments=4)
    knee = arcade - (arcade - corbel) / 3
    for k in range(n + 1):
        u = u0 + k * step
        a, b = max(u0, u - pier / 2), min(u1, u + pier / 2)
        kit.prism([(0.0, corbel), (0.3, corbel), (proud, knee), (proud, arcade), (0.0, arcade)], a, b, STONE, axis="x")
    width, sill, head, pitch, arch = windows
    for a, b in spans(u0, u1, skip):
        count = max(1, round((b - a) / pitch))
        kit.openings(kit.Line((a, proud), (b, proud)), count, gallery, parapet, width, sill, head, STONE, VOID, depth=0.4, back=proud - 0.4, arch=arch, segments=4)
        battlement(a, b)


def fortress():
    kit.prism(FORT, 0.0, PARAPET, STONE, cap=ROOF)
    kit.hip(0.6, 44.2, -28.3, -0.6, PARAPET, 4.6, ROOF)
    levels = (CORBEL, ARCADE, ARCH_HEAD, GALLERY, PARAPET)
    windows = (1.1, 35.0, 37.8, 3.5, True)

    def battlement(a, b):
        merlons(a, b, PARAPET, MERLON - PARAPET, PROUD, 1.4, 2.4)

    sides = list(zip(FORT, FORT[1:] + FORT[:1]))
    for k, (a, b) in enumerate(sides):
        with kit.side(a, b) as length:
            crown(length, PROUD, 2.65, 0.9, levels, windows, battlement, skip=[(TX0, TX1)] if k == 0 else ())
            if k == 2:
                continue
            for z in (10.9, 20.2):
                kit.box(-0.3, -0.2, z, length + 0.3, 0.3, z + 0.35, STONE)
            count = 8 if k == 0 else 5
            for z0, z1, width, sill, head, arch in FORT_ROWS:
                row([(0.0, length)], z0, z1, width, sill, head, STONE, count=count, arch=arch)
            z0, z1, width, sill, head, arch = GROUND_ROW
            if k == 0:
                row([(0.0, 8.6), (13.4, length)], z0, z1, width, sill, head, STONE, pitch=length / 8)
                kit.openings(kit.Line((9.0, SKIN), (13.0, SKIN)), 1, 0.0, 9.0, 3.4, 0.0, 7.6, STONE, VOID, depth=1.4, back=0.45, arch=True, segments=6)
                kit.box(8.6, 0.0, 9.3, 13.4, 0.45, 11.4, PLASTER)
            else:
                row([(0.0, length)], z0, z1, width, sill, head, STONE, count=count)


def tower():
    kit.box(TX0, TY0, GALLERY, TX1, TY1, T_PARAPET, STONE)
    levels = (T_CORBEL, T_ARCADE, T_ARCH_HEAD, T_GALLERY, T_PARAPET)

    def battlement(a, b):
        swallowtails(a, b, T_PARAPET, 3.0, T_PROUD, 1.0, 1.9)

    corners = [(TX0, TY1), (TX1, TY1), (TX1, TY0), (TX0, TY0)]
    for k, (a, b) in enumerate(zip(corners, corners[1:] + corners[:1])):
        with kit.side(a, b) as length:
            windows = (0.9, 66.0, 68.0, length / 3 if k % 2 == 0 else length / 2, False)
            crown(length, T_PROUD, 1.7, 0.6, levels, windows, battlement)
            middle = length / 2
            row([(middle - 1.0, middle + 1.0)], 54.0, 57.2, 0.9, 54.6, 56.6, STONE, count=1, arch=True)
            if k == 0:
                dial = kit.trace(kit.Polygon(2.1, 24, x=middle, y=47.5))
                kit.prism(dial, 0.0, 0.25, PLASTER, axis="y")
                kit.surround(dial, 0.35, 0.35, STONE_SHADE)


# Inside a side frame between two column centres: the band over them with a round arch on its underside.
def lintel(length):
    half = length / 2 - COL_R
    arc = kit.opening(2 * half, B_SPRING, B_SPRING, B_SPRING + half, u=length / 2)[2:]
    outline = arc + [(-COL_R, B_SPRING), (-COL_R, B_TOP), (length + COL_R, B_TOP), (length + COL_R, B_SPRING)]
    kit.prism(outline, -COL_R, COL_R, STONE, axis="y")


def belfry():
    for x, y in COLUMNS:
        kit.cylinder(COL_R, T_PARAPET, B_SPRING, STONE, x, y, segments=12)
    for a, b in zip(COLUMNS, COLUMNS[1:] + COLUMNS[:1]):
        with kit.side(a, b) as length:
            lintel(length)
    (x0, y1), (x1, y0) = COLUMNS[0], COLUMNS[2]
    kit.box(x0, y0, B_TOP - 0.6, x1, y1, B_TOP, STONE)
    rim = [(x0 - 0.9, y1 + 0.9), (x1 + 0.9, y1 + 0.9), (x1 + 0.9, y0 - 0.9), (x0 - 0.9, y0 - 0.9)]
    kit.box(rim[0][0], rim[2][1], B_TOP, rim[1][0], rim[0][1], B_TOP + 0.6, STONE)
    for a, b in zip(rim, rim[1:] + rim[:1]):
        with kit.side(a, b) as length:
            swallowtails(0.0, length, B_TOP + 0.6, 1.6, 0.0, 0.9, 1.8, notch=0.5, depth=0.5)
    x, y = SPIRE
    kit.needle(x, y, B_TOP + 0.6, 89.2, 2.4, LEAD)
    kit.bar((x, y, 88.4), (x, y, 94.0), 0.22, GILT, sides=6)
    kit.blob(0.6, 0.6, GILT, x, y, 90.6, segments=12, steps=6)
    kit.box(x + 0.2, y - 0.2, 92.0, x + 1.8, y + 0.2, 93.4, GILT)


def offsets(points, d):
    return [tuple(p) for p in kit.offset(points, d)]


# One polygon through an outer ring (counter-clockwise) and a hole (clockwise), joined by a slit at their nearest corners.
def keyhole(outer, hole):
    i, j = min(((i, j) for i in range(len(outer)) for j in range(len(hole))), key=lambda ij: math.dist(outer[ij[0]], hole[ij[1]]))
    return outer[i:] + outer[:i] + [outer[i]] + hole[j:] + hole[:j] + [hole[j]]


# Quads between two rings, each facing along toward(midpoint).
def band(lo, z0, hi, z1, colour, toward):
    n = len(lo)
    for j in range(n):
        k = (j + 1) % n
        quad = [(*lo[j], z0), (*lo[k], z0), (*hi[k], z1), (*hi[j], z1)]
        mid = [sum(p[i] for p in quad) / 4 for i in range(3)]
        kit.face(quad, toward(mid), colour)


def rear():
    outer = REAR[::-1]
    court = COURT if area(COURT) > 0 else COURT[::-1]
    colours = {frozenset((REAR[i], REAR[(i + 1) % len(REAR)])): PLASTER if i in PLASTERED else STONE for i in range(len(REAR))}
    points = keyhole(outer, court[::-1])
    edges = [colours.get(frozenset((p, q)), PLASTER) for p, q in zip(points, points[1:] + points[:1])]
    kit.prism(points, 0.0, EAVE, STONE, cap=ROOF, edges=edges)

    eave, top = offsets(outer, EAVE_OVER), offsets(outer, -REAR_INSET)
    kit.loft([(EAVE, outer, STONE_SHADE), (EAVE, eave, STONE_SHADE), (EAVE + 0.4, eave, ROOF), (RIDGE, top)], ROOF, smooth=False)

    cx, cy = (sum(p[0] for p in court) / len(court), sum(p[1] for p in court) / len(court))

    def inward(lift):
        return lambda m: (cx - m[0], cy - m[1], lift)

    lip, rise = offsets(court, -1.0), offsets(court, COURT_INSET)
    band(court, EAVE, lip, EAVE, STONE_SHADE, lambda m: (0.0, 0.0, -1.0))
    band(lip, EAVE, lip, EAVE + 0.4, STONE_SHADE, inward(0.0))
    band(lip, EAVE + 0.4, rise, RIDGE, ROOF, inward(30.0))
    flat = keyhole(top, rise[::-1])
    kit.face([(x, y, RIDGE) for x, y in flat], (0.0, 0.0, 1.0), ROOF)

    for i, (a, b) in enumerate(zip(REAR, REAR[1:] + REAR[:1])):
        if i == 0:
            continue
        colour = PLASTER if i in PLASTERED else STONE
        with kit.side(a, b) as length:
            for k, (z0, z1, width, sill, head) in enumerate(REAR_ROWS):
                arch = colour == PLASTER and k >= 2
                if k == 3 and i == 4:
                    row([(CORNER, length - 13.0)], z0, z1, width, sill, head, colour, pitch=5.0, arch=True)
                    row([(length - 13.0, length - CORNER)], 21.6, 26.4, 3.0, 22.2, 26.0, colour, count=3, depth=2.6)
                elif k == 3 and i == 5:
                    row([(CORNER, 8.6)], 21.6, 26.4, 3.0, 22.2, 26.0, colour, count=2, depth=2.6)
                    row([(8.6, length - CORNER)], z0, z1, width, sill, head, colour, pitch=5.0, arch=True)
                else:
                    row([(CORNER, length - CORNER)], z0, z1, width, sill, head, colour, pitch=5.0, arch=arch)

    for a, b in zip(court, court[1:] + court[:1]):
        with kit.side(a, b) as length:
            for z0, z1, width, sill, head in REAR_ROWS[1:]:
                row([(CORNER, length - CORNER)], z0, z1, width, sill, head, PLASTER, pitch=4.5)


def salone():
    x0, x1, y0, y1 = SALONE
    kit.box(x0, y0, 20.0, x1, y1, SALONE_EAVE, STONE)
    kit.hip(x0 - 0.6, x1 + 0.6, y0 - 0.6, y1 + 0.6, SALONE_EAVE, 5.2, ROOF)


with kit.frame(*FRONT_AT, turn=FRONT_TURN):
    fortress()
    tower()
    belfry()
rear()
salone()

kit.finish("palazzo_vecchio")
