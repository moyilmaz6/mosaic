import math

import kit

WALL, GLASS, TRIM, ROOF, DOME, FIG, GOLD = "honey", "glass", "marble", "lead", "anthracite", "copper_dark", "gold"

PLINTH, BASE_TOP, ORDER_TOP, ENTABLATURE, ATTIC = 0.8, 6.0, 15.0, 17.0, 21.0
EAVES, PARAPET, WING_ATTIC = 16.0, 17.2, 18.8
PITCH, DEPTH = 4.6, 0.7

FRONT = [(-14.4, -43.1), (-9.4, -43.1), (-9.4, -42.05), (9.4, -42.05), (9.4, -43.1), (14.4, -43.1), (14.4, -29.1), (-14.4, -29.1)]
WINGS = [(14.4, -37.2, 19.8, -29.1), (-19.8, -37.2, -14.4, -29.1)]
BODY = [
    (-21.55, -29.4), (21.55, -29.4), (21.55, -12.8), (20.25, -12.8), (20.25, 7.85), (18.75, 7.85), (18.75, 29.05),
    (17.25, 29.05), (17.25, 41.2), (6.45, 41.2), (6.45, 42.1), (-6.45, 42.1), (-6.45, 41.2), (-17.25, 41.2),
    (-17.25, 29.05), (-18.75, 29.05), (-18.75, 7.85), (-20.25, 7.85), (-20.25, -12.8), (-21.55, -12.8),
]
PORCH_X = 21.0
RISALIT = (-6.45, 36.0, 6.45, 42.1)
RISALIT_TOP, RISALIT_RISE = 19.0, 4.6
STAGE = (-14.5, 4.5, 14.5, 29.5)
STAGE_TOP = 25.0

LOGGIA = (0.0, -6.75, 6.75)
PAIRS = (2.75, 4.05, 9.55, 10.7)
CORNER_COLUMN = 14.6
COLUMN_Y, COLUMN_R = -43.7, 0.5

PED_X0, PED_X1, PED_Y0, PED_Y1, PED_TOP = 11.3, 14.3, -43.1, -40.1, 25.0
PEDIMENT_HALF, PEDIMENT_RISE, PEDIMENT_Y = 11.0, 5.6, -42.6

DOME_Y, DOME_A, DOME_B, DOME_R = 17.0, 13.2, 11.6, 3.0
DOME_BASE, DOME_RISE, DOME_POWER = 25.6, 9.6, 0.6
LANTERN_R = 2.4

SIDE_ROWS = [("flat", 1.4, 2.2, 4.4, DEPTH), ("arch", 1.8, 7.6, 11.6, DEPTH), ("flat", 1.4, 12.8, 14.4, DEPTH)]
PORCH_ROWS = [("flat", 2.6, 0.0, 4.6, 1.8), ("arch", 1.8, 7.6, 11.6, DEPTH), ("flat", 1.4, 12.8, 14.4, DEPTH)]
STAGE_ROWS = [("flat", 1.4, 18.2, 22.4, DEPTH)]


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def outside(points):
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))
    pts = list(points) if area < 0 else list(points)[::-1]
    return list(zip(pts, pts[1:] + pts[:1]))


def ring_of(points):
    pts = [a for a, _ in outside(points)]
    return pts + pts[:1]


# The stretches (u0, u1) of the face a to b lying inside any of the rectangles: where another block covers it.
def covered(a, b, rects, pad=0.05):
    length = math.dist(a, b)
    out = []
    for x0, y0, x1, y1 in rects:
        t0, t1 = 0.0, 1.0
        for p, q in ((a[0] - b[0], a[0] - x0 + pad), (b[0] - a[0], x1 + pad - a[0]), (a[1] - b[1], a[1] - y0 + pad), (b[1] - a[1], y1 + pad - a[1])):
            if abs(p) < 1e-9:
                if q < 0:
                    t0, t1 = 1.0, 0.0
            elif p < 0:
                t0 = max(t0, q / p)
            else:
                t1 = min(t1, q / p)
        if t1 > t0:
            out.append((t0 * length, t1 * length))
    return out


def bay_centres(length, gaps, pitch, least):
    for u0, u1 in kit.spans(0.0, length, gaps):
        if u1 - u0 < least:
            continue
        n = max(1, round((u1 - u0) / pitch))
        yield u0, u1, [u0 + (u1 - u0) * (k + 0.5) / n for k in range(n)]


def outline(kind, width, sill, head, u):
    if kind == "arch":
        return kit.opening(width, sill, head - width / 2, head, u=u)
    if kind == "flat":
        return kit.opening(width, sill, head, head, u=u)
    return kit.trace(kit.Polygon(width, 16, x=u, y=sill))


def rows_for(a, b):
    return PORCH_ROWS if abs(a[0]) > PORCH_X and abs(b[0]) > PORCH_X else SIDE_ROWS


def body_gaps():
    return [(-14.45, -44.0, 14.45, -29.0), (-19.85, -38.0, 19.85, -29.0), RISALIT]


def cut_face(a, b, rows, rects, pitch=PITCH, least=3.0):
    with kit.side(a, b):
        for _, _, us in bay_centres(math.dist(a, b), covered(a, b, rects), pitch, least):
            for u in us:
                for kind, width, sill, head, depth in rows:
                    kit.hole(outline(kind, width, sill, head, u), depth, WALL, GLASS)


def dress_face(a, b, rects, top, pitch=PITCH, least=3.0, sills=True):
    with kit.side(a, b):
        for u0, u1, us in bay_centres(math.dist(a, b), covered(a, b, rects), pitch, least):
            n = len(us)
            for k in range(n + 1):
                u = u0 + (u1 - u0) * k / n
                kit.relief(u - 0.4, u + 0.4, BASE_TOP, top, 0.25, WALL)
            if sills:
                for u in us:
                    kit.relief(u - 1.25, u + 1.25, 7.25, 7.6, 0.25, TRIM, bottom=True)
                    kit.prism([(u - 1.3, 11.9), (u + 1.3, 11.9), (u, 12.6)], -0.05, 0.35, TRIM, axis="y")


def bands(points, levels):
    for z0, z1, out in levels:
        kit.strip(ring_of(points), -0.1, out, z0, z1, TRIM)


def front_body():
    kit.prism(FRONT, 0.0, ATTIC, WALL)
    kit.box(-9.45, -43.1, ORDER_TOP, 9.45, -42.0, ATTIC, WALL)
    for wing in WINGS:
        kit.box(*wing[:2], 0.0, *wing[2:], WING_ATTIC, WALL)


def front_cuts():
    with kit.side((9.4, -42.05), (-9.4, -42.05)) as length:
        for x in LOGGIA:
            u = 9.4 - x
            kit.hole(kit.opening(3.6, 0.0, 3.6, 5.4, u=u), 1.6, WALL, GLASS)
            kit.hole(kit.opening(4.4, 7.0, 11.9, 14.1, u=u), 2.2, WALL, GLASS)
    for s in (-1, 1):
        a, b = ((s * 14.4, -43.1), (s * 9.4, -43.1))[:: s]
        with kit.side(a, b) as length:
            kit.hole(kit.opening(1.4, 1.6, 4.6, 4.6, u=length / 2), 0.6, WALL, GLASS)
            kit.hole(kit.opening(2.4, 7.4, 10.8, 12.0, u=length / 2), 1.2, WALL, GLASS)
        x0, x1 = s * 14.4, s * 19.8
        a, b = ((x0, -37.2), (x1, -37.2))[:: -s]
        with kit.side(a, b) as length:
            u = length / 2 - 0.6
            kit.hole(kit.opening(1.4, 2.2, 4.4, 4.4, u=u), DEPTH, WALL, GLASS)
            kit.hole(kit.opening(1.7, 7.8, 12.6, 12.6, u=u), DEPTH, WALL, GLASS)
        a, b = ((x1, -37.2), (x1, -29.1))[:: -s] if s < 0 else ((x1, -29.1), (x1, -37.2))
        with kit.side(a, b) as length:
            kit.hole(kit.opening(1.4, 2.2, 4.4, 4.4, u=length / 2), DEPTH, WALL, GLASS)
            kit.hole(kit.opening(2.2, 7.8, 12.1, 13.2, u=length / 2), DEPTH, WALL, GLASS)
        a, b = ((s * 14.4, -37.2), (s * 14.4, -43.1)) if s > 0 else ((s * 14.4, -43.1), (s * 14.4, -37.2))
        with kit.side(a, b) as length:
            kit.hole(kit.opening(1.4, 2.2, 4.4, 4.4, u=length / 2), DEPTH, WALL, GLASS)
            kit.hole(kit.opening(1.8, 7.6, 10.7, 11.6, u=length / 2), DEPTH, WALL, GLASS)


def front_dress():
    for s in (-1, 1):
        x0, x1 = sorted((s * 9.4, s * 14.4))
        kit.box(x0, -43.3, 0.0, x1, -42.9, PLINTH, TRIM)
    kit.box(-14.85, -43.55, BASE_TOP - 0.4, 14.85, -41.9, BASE_TOP + 0.3, TRIM)
    kit.box(-15.3, -44.4, ORDER_TOP, 15.3, -41.9, ORDER_TOP + 1.2, TRIM)
    kit.box(-15.5, -44.6, ORDER_TOP + 1.2, 15.5, -41.9, ENTABLATURE, TRIM)
    kit.box(-14.6, -43.3, ATTIC - 0.5, 14.6, -41.9, ATTIC, TRIM)
    for x in LOGGIA:
        kit.box(x - 2.2, -42.3, 7.0, x + 2.2, -41.7, 8.1, TRIM)
        for d in (-1.95, 1.95):
            kit.column(x + d, -42.3, 0.0, 3.6, 0.3, TRIM, segments=8)
    for s in (-1, 1):
        for x in PAIRS:
            kit.box(s * x - 0.65, COLUMN_Y - 0.65, BASE_TOP + 0.3, s * x + 0.65, -41.9, 7.3, TRIM)
            kit.column(s * x, COLUMN_Y, 7.3, ORDER_TOP - 7.3, COLUMN_R, TRIM)
        kit.box(s * CORNER_COLUMN - 0.65, COLUMN_Y - 0.65, BASE_TOP + 0.3, s * CORNER_COLUMN + 0.65, -42.9, 7.3, TRIM)
        kit.column(s * CORNER_COLUMN, COLUMN_Y, 7.3, ORDER_TOP - 7.3, COLUMN_R, TRIM)
        kit.statue(s * 11.9, -42.6, 7.5, 2.9, TRIM, squash=0.7, width=1.25)
        for x in (3.4, 10.1):
            for d in (-0.45, 0.45):
                kit.statue(s * x + d, -43.6, ENTABLATURE, 2.6, TRIM, squash=0.7, segments=8)
    with kit.side((14.4, -43.1), (-14.4, -43.1)) as length:
        for k in range(12):
            u = length * (k + 0.5) / 12
            if min(abs(u - length / 2 - x) for x in (-10.1, -3.4, 3.4, 10.1)) < 1.4:
                continue
            kit.surround(kit.trace(kit.Polygon(0.65, 12, x=u, y=19.0)), 0.25, 0.25, TRIM)
    wings_dress()
    pediment()
    for s in (-1, 1):
        pedestal(s)


def wings_dress():
    for s in (-1, 1):
        x0, x1 = sorted((s * 14.4, s * 19.8))
        outer = [(s * 19.8, -29.1), (s * 19.8, -37.2), (s * 14.4, -37.2)]
        if s < 0:
            outer = outer[::-1]
        for z0, z1, out in ((0.0, PLINTH, 0.2), (BASE_TOP - 0.4, BASE_TOP + 0.3, 0.4), (EAVES - 0.9, EAVES, 0.7), (WING_ATTIC - 0.45, WING_ATTIC, 0.4)):
            kit.strip(outer, -0.1, out, z0, z1, TRIM)
        kit.box(x0 + 0.05, -37.15, WING_ATTIC - 0.05, x1 - 0.05, -29.15, WING_ATTIC + 0.05, ROOF)
        for x in (18.15, 19.3):
            kit.box(s * x - 0.6, -38.4, BASE_TOP + 0.3, s * x + 0.6, -37.0, 7.3, TRIM)
            kit.column(s * x, -37.8, 7.3, EAVES - 0.9 - 7.3, COLUMN_R, TRIM)
        for y in (-35.4, -30.9):
            kit.box(s * 20.4 - 0.6, y - 0.6, BASE_TOP + 0.3, s * 20.4 + 0.6, y + 0.6, 7.3, TRIM)
            kit.column(s * 20.4, y, 7.3, EAVES - 0.9 - 7.3, COLUMN_R, TRIM)
        for y in (-36.6, -29.7):
            obelisk(s * 19.2, y)


def obelisk(x, y):
    z = WING_ATTIC
    kit.box(x - 0.6, y - 0.6, z, x + 0.6, y + 0.6, z + 1.2, WALL)
    kit.box(x - 0.7, y - 0.7, z + 1.2, x + 0.7, y + 0.7, z + 1.45, TRIM)
    kit.prism(rect(x - 0.42, y - 0.42, x + 0.42, y + 0.42), z + 1.45, z + 4.6, TRIM)
    kit.needle(x, y, z + 4.6, z + 5.6, 0.59, TRIM, sides=4)


def pediment():
    with kit.frame(turn=180.0):
        kit.pediment(-PEDIMENT_HALF, PEDIMENT_HALF, 40.4, -PEDIMENT_Y, ATTIC, PEDIMENT_RISE, WALL, ROOF, WALL, depth=0.6, frame=0.9)
    for x, z, r in ((-7.0, 22.3, 0.6), (-4.6, 22.5, 0.7), (-2.1, 23.0, 0.85), (0.0, 23.4, 0.95), (2.1, 23.0, 0.85), (4.6, 22.5, 0.7), (7.0, 22.3, 0.6)):
        kit.blob(r, r * 1.3, WALL, x, -41.7, z, segments=8, steps=4)
    with kit.side((PEDIMENT_HALF, -42.6), (-PEDIMENT_HALF, -42.6)) as length:
        kit.relief(0.0, length, ATTIC, ATTIC + 0.4, 0.3, TRIM)
    kit.box(-0.95, -42.6, ATTIC + PEDIMENT_RISE - 1.2, 0.95, -40.8, ATTIC + PEDIMENT_RISE + 0.45, WALL)
    kit.box(-1.1, -42.75, ATTIC + PEDIMENT_RISE + 0.45, 1.1, -40.65, ATTIC + PEDIMENT_RISE + 0.75, TRIM)
    glory(0.0, -41.7, ATTIC + PEDIMENT_RISE + 0.75)


def pedestal(s):
    x0, x1 = sorted((s * PED_X0, s * PED_X1))
    kit.box(x0, PED_Y0, ATTIC, x1, PED_Y1, PED_TOP - 0.5, WALL)
    kit.box(x0 - 0.2, PED_Y0 - 0.2, ATTIC, x1 + 0.2, PED_Y1 + 0.2, ATTIC + 0.5, TRIM)
    kit.box(x0 - 0.25, PED_Y0 - 0.25, PED_TOP - 0.5, x1 + 0.25, PED_Y1 + 0.25, PED_TOP, TRIM)
    with kit.side((x1, PED_Y0), (x0, PED_Y0)) as length:
        kit.surround(kit.trace(kit.Polygon(0.7, 12, x=length / 2, y=23.0)), 0.25, 0.2, TRIM)
    group((x0 + x1) / 2, (PED_Y0 + PED_Y1) / 2, PED_TOP, s)


WING = [(0.1, 2.3), (0.7, 2.6), (1.3, 3.1), (1.8, 3.8), (2.15, 4.6), (2.35, 5.5), (2.3, 6.0), (1.95, 5.7), (1.9, 5.25), (1.55, 5.1), (1.5, 4.7), (1.1, 4.5), (1.0, 4.1), (0.6, 3.85), (0.1, 3.4)]


def wings(spread, lift=0.0):
    for mirror in (False, True):
        with kit.frame(0.0, 0.3, lift, turn=spread if mirror else -spread, mirror=mirror):
            kit.prism(WING, -0.22, 0.22, FIG, axis="y")


def figure(height):
    kit.statue(0.0, 0.0, 0.0, height, FIG, squash=0.72, width=1.2, segments=10)


# A winged bronze standing on (x, y, z) facing -y, about 4.2 m to the head; with palm, the right arm raises a gilt palm.
def winged(x, y, z, palm=False, spread=22.0):
    with kit.frame(x, y, z):
        figure(4.2)
        wings(spread)
        if palm:
            kit.tube([(0.42, -0.05, 3.35), (0.62, -0.2, 4.1), (0.58, -0.25, 4.9)], [0.2, 0.17, 0.14], FIG, segments=6, cap=True)
            kit.blade([(0.58, -0.3, 4.8), (0.55, -0.35, 5.5), (0.85, -0.4, 6.2), (1.45, -0.4, 6.6), (2.0, -0.35, 6.5)], [0.08, 0.38, 0.45, 0.35, 0.05], GOLD, fold=0.25, rib=0.12)
            kit.tube([(-0.42, -0.05, 3.35), (-0.7, -0.35, 2.75), (-0.75, -0.6, 2.2)], [0.2, 0.17, 0.15], FIG, segments=6, cap=True)
        else:
            kit.tube([(0.42, -0.05, 3.35), (0.75, -0.55, 3.6), (0.95, -0.95, 4.2)], [0.2, 0.17, 0.15], FIG, segments=6, cap=True)
            kit.tube([(-0.42, -0.05, 3.35), (-0.7, -0.4, 2.8), (-0.55, -0.75, 2.4)], [0.2, 0.17, 0.15], FIG, segments=6, cap=True)


# A corner group on its pedestal top: the winged figure and a smaller seated companion on the outer side.
def group(x, y, z, s):
    kit.box(x - 1.35, y - 1.35, z, x + 1.35, y + 1.35, z + 0.4, FIG)
    winged(x - s * 0.2, y + 0.1, z + 0.4)
    with kit.frame(x + s * 0.95, y - 0.55, z + 0.4):
        kit.blob(0.6, 0.6, FIG, 0.0, 0.0, 0.6, segments=8, steps=4)
        kit.lathe([(0.42, 0.9), (0.4, 1.6), (0.3, 2.0), (0.0, 2.1)], FIG, segments=8, squash=0.8)
        kit.blob(0.26, 0.3, FIG, 0.0, -0.05, 2.35, segments=8, steps=4)


def glory(x, y, z):
    winged(x, y, z, palm=True, spread=18.0)


def body():
    kit.prism(BODY, 0.0, EAVES, WALL, cap=ROOF)
    kit.box(*RISALIT[:2], EAVES - 1.0, *RISALIT[2:], RISALIT_TOP, WALL)


def body_cuts():
    for a, b in outside(BODY):
        if abs(a[1] - b[1]) < 1e-6 and min(a[1], b[1]) > 42.0:
            continue
        cut_face(a, b, rows_for(a, b), body_gaps())
    with kit.side((-6.45, 42.1), (6.45, 42.1)) as length:
        kit.hole(kit.opening(2.6, 0.0, 3.4, 4.7, u=length / 2), 1.0, WALL, GLASS)
        kit.hole(kit.opening(7.0, 7.8, 13.9, 17.4, u=length / 2), 1.2, WALL, GLASS)


def body_dress():
    gaps = body_gaps()
    for a, b in outside(BODY):
        if a[1] > 42.0 and b[1] > 42.0:
            continue
        rows = rows_for(a, b)
        dress_face(a, b, gaps, EAVES - 0.9)
        if rows is PORCH_ROWS:
            with kit.side(a, b):
                for _, _, us in bay_centres(math.dist(a, b), covered(a, b, gaps), PITCH, 3.0):
                    for u in us:
                        kit.column(u, -0.9, 0.0, 4.6, 0.32, TRIM, segments=8)
    pts = [a for a, _ in outside(BODY)]
    start = pts.index((-21.55, -29.4))
    line = pts[start:] + pts[:start]
    for z0, z1, out in ((0.0, PLINTH, 0.2), (BASE_TOP - 0.4, BASE_TOP + 0.3, 0.4), (EAVES - 0.9, EAVES, 0.7)):
        kit.strip(line, -0.1, out, z0, z1, TRIM)
    kit.strip(line, -0.5, 0.1, EAVES, PARAPET, TRIM)
    kit.gable(-19.6, 19.6, -29.1, STAGE[1] + 0.2, EAVES, 5.0, WALL, ROOF)
    kit.hip(-14.4, 14.4, -40.4, -29.1, ATTIC, 2.2, ROOF)
    risalit_dress()
    for s in (-1, 1):
        chimney(s * 15.4, 39.4)


def risalit_dress():
    x0, y0, x1, y1 = RISALIT
    kit.pediment(x0 - 0.3, x1 + 0.3, y0, y1 + 0.3, RISALIT_TOP, RISALIT_RISE, WALL, ROOF, WALL, depth=0.5, frame=0.8)
    kit.box(x0 - 0.3, y1 - 0.2, RISALIT_TOP - 0.9, x1 + 0.3, y1 + 0.5, RISALIT_TOP, TRIM)
    kit.box(x0 - 0.15, y1 - 0.2, 0.0, x1 + 0.15, y1 + 0.25, PLINTH, TRIM)
    with kit.side((x0, y1), (x1, y1)) as length:
        for u in (0.6, length - 0.6):
            kit.relief(u - 0.6, u + 0.6, BASE_TOP, RISALIT_TOP - 0.9, 0.35, WALL)
        kit.surround(kit.opening(7.0, 7.8, 13.9, 17.4, u=length / 2), 0.45, 0.3, TRIM)
    with kit.side((x0, y1 - 0.2), (x1, y1 - 0.2)) as length:
        window = kit.trace(kit.Polygon(0.7, 16, x=length / 2, y=RISALIT_TOP + 1.6))
        kit.prism(window, -0.1, 0.05, GLASS, axis="y")
        kit.surround(window, 0.25, 0.2, TRIM)
    kit.lathe([(0.0, RISALIT_TOP + RISALIT_RISE - 0.1), (0.5, RISALIT_TOP + RISALIT_RISE + 0.3), (0.45, RISALIT_TOP + RISALIT_RISE + 1.1), (0.0, RISALIT_TOP + RISALIT_RISE + 1.5)], TRIM, 0.0, y1 - 0.3, segments=10)


def chimney(x, y):
    kit.box(x - 1.2, y - 1.2, EAVES, x + 1.2, y + 1.2, 22.4, WALL)
    kit.box(x - 1.4, y - 1.4, 22.4, x + 1.4, y + 1.4, 22.9, TRIM)
    kit.box(x - 1.0, y - 1.0, 22.9, x + 1.0, y + 1.0, 23.9, WALL)
    kit.lathe([(0.9, 23.9), (0.8, 24.4), (0.35, 24.9), (0.45, 25.4), (0.0, 25.9)], TRIM, x, y, segments=8)


def stage():
    kit.box(*STAGE[:2], EAVES - 0.5, *STAGE[2:], STAGE_TOP, WALL)


def stage_cuts():
    for a, b in outside(rect(*STAGE)):
        if a[1] > STAGE[1] or b[1] > STAGE[1]:
            cut_face(a, b, STAGE_ROWS, [], pitch=4.2, least=3.0)


def stage_dress():
    plan = rect(*STAGE)
    kit.strip(ring_of(plan), -0.1, 0.25, 22.9, 23.2, TRIM)
    kit.strip(ring_of(plan), -0.1, 0.6, STAGE_TOP - 0.7, STAGE_TOP, TRIM)
    x0, y0, x1, y1 = STAGE
    for s in (-1, 1):
        with kit.frame(turn=90.0 * s):
            kit.pediment(-27.0 if s > 0 else 7.0, -7.0 if s > 0 else 27.0, 12.0, 14.85, STAGE_TOP, 3.4, WALL, ROOF, WALL, depth=0.4, frame=0.7)
        with kit.side((s * 14.45, DOME_Y + 3.0 * s), (s * 14.45, DOME_Y - 3.0 * s)) as length:
            window = kit.trace(kit.Polygon(0.55, 16, x=length / 2, y=STAGE_TOP + 1.5))
            kit.prism(window, -0.1, 0.05, GLASS, axis="y")
            kit.surround(window, 0.25, 0.2, TRIM)
        muses(s * 13.6, DOME_Y, STAGE_TOP + 3.4, s)


# Podhorski's bronze pair seated on a side pediment's apex, facing outward along x.
def muses(x, y, z, s):
    with kit.frame(x, y, z - 0.6, turn=90.0 * s):
        kit.box(-1.6, -0.9, 0.0, 1.6, 0.9, 0.6, FIG)
        for d in (-0.85, 0.85):
            kit.blob(0.7, 0.6, FIG, d, 0.1, 1.2, segments=8, steps=4)
            kit.lathe([(0.48, 1.4), (0.42, 2.2), (0.3, 2.6), (0.0, 2.7)], FIG, d, 0.0, segments=8, squash=0.8)
            kit.blob(0.28, 0.32, FIG, d, 0.05, 2.95, segments=8, steps=4)
        kit.prism([(-0.3, 1.6), (0.3, 1.6), (0.55, 3.3), (-0.55, 3.3)], 0.25, 0.55, FIG, axis="y")


def rounded(a, b, r, k, steps=4):
    pts = []
    for cx, cy, start in ((a - r, b - r, 0.0), (-(a - r), b - r, 90.0), (-(a - r), -(b - r), 180.0), (a - r, -(b - r), 270.0)):
        for i in range(steps + 1):
            t = math.radians(start + 90.0 * i / steps)
            pts.append((k * (cx + r * math.cos(t)), DOME_Y + k * (cy + r * math.sin(t))))
    return pts


def dome_ring(t):
    k = math.cos(t) ** DOME_POWER
    return k, DOME_BASE + DOME_RISE * math.sin(t)


def dome():
    kit.prism(rounded(DOME_A + 0.6, DOME_B + 0.6, DOME_R + 0.6, 1.0), STAGE_TOP, DOME_BASE, TRIM)
    rings = []
    top = 0.0
    for i in range(14):
        t = math.radians(85.0 * i / 13)
        k, z = dome_ring(t)
        rings.append((z, rounded(DOME_A, DOME_B, DOME_R, k)))
        top = z
    kit.loft(rings, DOME, cap=DOME)
    lantern(top)
    for s in (-1, 1):
        for d in (-6.0, 0.0, 6.0):
            dormer(s * DOME_A, DOME_Y + d, 90.0 * s)
            dormer(d, DOME_Y + s * DOME_B, 90.0 - 90.0 * s)
    for sx in (-1, 1):
        for sy in (-1, 1):
            turret(sx * (STAGE[2] - 1.3), DOME_Y + sy * (STAGE[3] - DOME_Y - 1.3))


def dormer(x, y, turn):
    with kit.frame(x, y, turn=turn):
        z0, z1 = DOME_BASE + 0.4, DOME_BASE + 3.1
        kit.box(-1.0, -1.8, z0, 1.0, 0.35, z1, WALL)
        kit.box(-1.15, -1.8, z1, 1.15, 0.5, z1 + 0.3, TRIM)
        kit.gable(-1.15, 1.15, -1.8, 0.5, z1 + 0.3, 0.9, WALL, ROOF)
        with kit.side((-1.0, 0.35), (1.0, 0.35)) as length:
            window = kit.trace(kit.Polygon(0.55, 12, x=length / 2, y=z0 + 1.4))
            kit.prism(window, -0.1, 0.05, GLASS, axis="y")
            kit.surround(window, 0.22, 0.15, TRIM)


def turret(x, y):
    h = 1.15
    z0, z1 = STAGE_TOP, STAGE_TOP + 3.6
    kit.box(x - h, y - h, z0, x + h, y + h, z1, WALL)
    for a, b in (((x - h, y - h), (x + h, y - h)), ((x + h, y - h), (x + h, y + h)), ((x + h, y + h), (x - h, y + h)), ((x - h, y + h), (x - h, y - h))):
        with kit.side(b, a) as length:
            kit.prism(outline("arch", 0.9, z0 + 0.9, z1 - 0.6, length / 2), -0.1, 0.06, GLASS, axis="y")
    kit.box(x - h - 0.25, y - h - 0.25, z1, x + h + 0.25, y + h + 0.25, z1 + 0.35, TRIM)
    kit.lathe([(1.25, z1 + 0.35), (1.15, z1 + 0.9), (0.75, z1 + 1.5), (0.25, z1 + 1.85), (0.0, z1 + 1.95)], DOME, x, y, segments=16)
    kit.cylinder(0.12, z1 + 1.8, z1 + 3.0, TRIM, x, y, segments=6)


def lantern(z):
    kit.cylinder(LANTERN_R + 0.4, z - 0.2, z + 0.5, TRIM, 0.0, DOME_Y, segments=24)
    with kit.frame(0.0, DOME_Y):
        kit.openings(kit.Arc(LANTERN_R), 8, z + 0.5, z + 3.4, 0.9, z + 0.9, z + 2.9, WALL, GLASS, depth=0.3, back=0.6, arch=True)
    kit.cylinder(LANTERN_R + 0.3, z + 3.4, z + 3.8, TRIM, 0.0, DOME_Y, segments=24)
    kit.lathe([(LANTERN_R + 0.2, z + 3.8), (LANTERN_R, z + 4.4), (1.6, z + 5.1), (0.8, z + 5.6), (0.35, z + 5.8), (0.0, z + 5.85)], DOME, 0.0, DOME_Y, segments=24)
    kit.lathe([(0.0, z + 5.75), (0.35, z + 5.95), (0.38, z + 6.25), (0.2, z + 6.5), (0.0, z + 6.55)], TRIM, 0.0, DOME_Y, segments=10)
    kit.cylinder(0.1, z + 6.5, z + 7.8, TRIM, 0.0, DOME_Y, segments=6)


kit.carve(front_body, front_cuts)
front_dress()
kit.carve(body, body_cuts)
body_dress()
kit.carve(stage, stage_cuts)
stage_dress()
dome()

kit.finish("lviv_opera")
