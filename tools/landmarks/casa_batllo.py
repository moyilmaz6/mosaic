import math
from contextlib import contextmanager

from mathutils import Matrix

import kit

MOSAIC, STONE, GLASS, SCALE, SCALE_TOP, TILE, BEAD = (
    "lead_pale", "travertine", "glass", "seat_blue", "seat_violet", "tile", "copper",
)

# The true frame: +y along bearing 45, toward Passeig de Gràcia; the look's turn is 225.
TRUE_TURN = 180.0

# The plot in the true frame, from OpenStreetMap's outline (relation 9427554) and its parts.
FRONT_A, FRONT_B = (-7.36, 26.40), (7.29, 25.90)
REAR_A, REAR_B = (7.36, -8.75), (-7.39, -8.54)
EAST = [(7.31, 14.63), (7.31, 13.91), (5.05, 14.00), (5.16, 7.24), (7.34, 7.08), (7.35, 2.80), (7.36, 1.11),
        (5.32, 1.10), (5.32, -0.60), (7.36, -0.76)]
WEST = [(-7.34, -2.46), (-7.31, -0.46), (-5.97, -0.46), (-5.96, 1.32), (-7.30, 1.20), (-7.30, 1.95), (-7.26, 7.22),
        (-6.08, 7.22), (-6.16, 14.19), (-7.33, 14.35)]
BACK = [(7.35, -10.64), (7.33, -15.40), (7.30, -22.69), (5.50, -22.84), (5.06, -22.92), (4.80, -23.03), (4.30, -23.53),
        (4.17, -23.84), (4.08, -24.21), (3.94, -26.33), (-4.23, -26.27), (-4.23, -25.67), (-4.31, -25.06), (-4.34, -24.46),
        (-4.57, -23.59), (-4.76, -23.22), (-5.03, -22.89), (-5.45, -22.54), (-5.78, -22.31), (-6.28, -22.05),
        (-7.56, -21.89), (-7.53, -19.21), (-7.48, -16.08)]
WELLS = [
    [(0.00, -0.40), (2.38, 2.40), (2.33, 6.77), (-2.72, 6.71), (-2.72, 2.52)],
    [(2.27, 10.74), (2.14, 14.94), (0.06, 17.38), (-0.91, 17.45), (-3.09, 15.14), (-3.05, 10.79)],
]
PATIOS = [
    [(7.34, 7.08), (5.16, 7.24), (5.05, 14.00), (7.31, 13.91)],
    [(-7.26, 7.22), (-6.08, 7.22), (-6.16, 14.19), (-7.33, 14.35)],
]
SIDE_GAPS = [(-0.9, 1.4), (7.0, 14.4)]

GROUND, PODIUM, TERRACE, FILL = 4.9, 5.0, 24.4, 22.0
SLAB, STONE_PROUD = 1.2, 0.2
STRIP, RIDGE_BACK, LIP = 6.0, 3.0, 0.3

# Along the front, u in metres from the corner by Carrer d'Aragó (north-west) to Casa Amatller (south-east).
EAVE = [(0.0, 28.0), (2.0, 27.6), (6.0, 27.3), (8.6, 27.0), (10.4, 25.6), (12.2, 23.6), (14.66, 22.8)]
RIDGE = [(0.0, 29.6), (1.5, 31.0), (3.5, 31.8), (5.0, 32.1), (7.0, 31.6), (8.6, 30.4), (9.6, 29.4), (10.6, 27.9),
         (12.2, 26.4), (14.66, 25.0)]
STONE_TOP = [(0.0, 15.0), (3.3, 15.4), (3.9, 13.0), (4.4, 10.9), (7.3, 10.4), (10.6, 10.9), (11.4, 13.0), (11.8, 15.4),
             (14.66, 15.0)]
TAIL = 10.0
TOWER = (9.4, -0.55)

ARCHES = [(13.49, 2.0), (11.0, 2.4), (8.06, 2.2), (5.72, 2.0), (2.79, 2.8)]
TRIBUNE = (4.0, 11.5, 4.9, 1.1)
COLUMNS = [12.24, 9.42, 5.36, 2.02]
WIDTHS = [1.1, 1.3, 1.3, 1.2]
ROWS = {
    "r2": (11.5, 13.7, (1, 2)),
    "r3": (15.6, 17.4, (0, 1, 2, 3)),
    "r4": (19.6, 21.4, (0, 1, 2, 3)),
    "r5": (23.0, 24.8, (1, 2, 3)),
}
MASKS = [(9.42, 15.5), (5.36, 15.5), (12.24, 19.5), (9.42, 19.5), (5.36, 19.5), (2.02, 19.5), (12.24, 22.0),
         (2.02, 22.9), (7.0, 25.3)]
RAILS = [(9.42, 11.5), (5.36, 11.5), (12.24, 15.5), (2.02, 15.5)]
SIDE_OVALS = [(1.95, 2.1), (12.9, 1.8)]

REAR_FLOORS = [(5.6, 8.6), (9.9, 12.5), (13.6, 16.2), (17.3, 19.9), (21.0, 23.5)]


def length(a, b):
    return math.dist(a, b)


L = length(FRONT_A, FRONT_B)
T = ((FRONT_B[0] - FRONT_A[0]) / L, (FRONT_B[1] - FRONT_A[1]) / L)


def shear(u, v):
    return (FRONT_A[0] + u * T[0], FRONT_A[1] + u * T[1] + v)


# Inside, x runs along the front from its north-west corner, y out of it along the party walls (not square to the front), z up.
@contextmanager
def front():
    m = Matrix(((T[0], 0.0, 0.0, FRONT_A[0]), (T[1], 1.0, 0.0, FRONT_A[1]), (0.0, 0.0, 1.0, 0.0), (0.0, 0.0, 0.0, 1.0)))
    kit._stack.append(kit._stack[-1] @ m)
    try:
        yield
    finally:
        kit._stack.pop()


def spline(points):
    def at(u):
        u = min(max(u, points[0][0]), points[-1][0])
        i = max(0, min(len(points) - 2, next(k for k in range(len(points) - 1) if u <= points[k + 1][0])))
        p0, p1, p2, p3 = (points[max(0, min(len(points) - 1, i + d))] for d in (-1, 0, 1, 2))
        t = (u - p1[0]) / (p2[0] - p1[0])
        m1 = (p2[1] - p0[1]) / (p2[0] - p0[0]) * (p2[0] - p1[0])
        m2 = (p3[1] - p1[1]) / (p3[0] - p1[0]) * (p2[0] - p1[0])
        t2, t3 = t * t, t * t * t
        return (2 * t3 - 3 * t2 + 1) * p1[1] + (t3 - 2 * t2 + t) * m1 + (-2 * t3 + 3 * t2) * p2[1] + (t3 - t2) * m2

    return at


eave, ridge, stone_top = spline(EAVE), spline(RIDGE), spline(STONE_TOP)


def samples(step):
    n = math.ceil(L / step)
    return [L * i / n for i in range(n + 1)]


def keyhole(outer, hole):
    i, j = min(((i, j) for i in range(len(outer)) for j in range(len(hole))), key=lambda ij: math.dist(outer[ij[0]], hole[ij[1]]))
    return outer[i:] + outer[:i] + [outer[i]] + hole[j:] + hole[:j] + [hole[j]]


def ccw(points):
    return points if kit._area(points) > 0 else points[::-1]


def face_strip(rows, colour, toward, smooth=False):
    for lo, hi in zip(rows, rows[1:]):
        for j in range(len(lo) - 1):
            quad = [lo[j], lo[j + 1], hi[j + 1], hi[j]]
            unique = [p for n, p in enumerate(quad) if all(math.dist(p, q) > 1e-6 for q in quad[:n])]
            if len(unique) >= 3:
                kit.face(unique, toward, colour, smooth)


# The plain body behind the front: the main block to the terrace, the courtyard wing, the patios' floors, the skylights.
def body():
    a = shear(0.0, -STRIP)
    b = shear(L, -STRIP)
    inward = (REAR_B[1] - REAR_A[1], REAR_A[0] - REAR_B[0])
    n = math.hypot(*inward)
    ra = (REAR_A[0] + inward[0] / n * SLAB, REAR_A[1] + inward[1] / n * SLAB)
    rb = (REAR_B[0] + inward[0] / n * SLAB, REAR_B[1] + inward[1] / n * SLAB)
    outer = ccw([a, b, *EAST, ra, rb, *WEST])
    for well in WELLS:
        outer = keyhole(outer, ccw(well)[::-1])
    kit.prism(outer, 0.0, TERRACE, STONE, cap=TILE)
    kit.prism([REAR_A, *BACK, REAR_B], 0.0, PODIUM, STONE)
    for patio in PATIOS:
        kit.prism(patio, 0.0, GROUND, STONE)
    for well in WELLS:
        ring = ccw(well)
        kit.loft([(TERRACE, ring), (TERRACE + 0.8, [tuple(p) for p in kit.offset(ring, -0.7)])], MOSAIC, cap=MOSAIC, smooth=False)
    parapets(a, b, ra, rb)


def parapets(a, b, ra, rb):
    for x0, x1, y0, y1 in ((REAR_B[0], REAR_B[0] + 0.3, rb[1], a[1]), (REAR_A[0] - 0.3, REAR_A[0], ra[1], b[1])):
        for lo, hi in kit.spans(y0, y1, SIDE_GAPS):
            kit.box(x0, lo, TERRACE, x1, hi, TERRACE + 1.0, STONE)


def rear_facade():
    def wall():
        with kit.side(REAR_A, REAR_B) as length:
            kit.box(0.0, -SLAB, 0.0, length, 0.0, TERRACE, STONE)

    def cuts():
        with kit.side(REAR_A, REAR_B) as length:
            for k, (sill, head) in enumerate(REAR_FLOORS):
                count = 4 if k == 0 else 3
                bay = (length - 1.2) / count
                for i in range(count):
                    u = 0.6 + bay * (i + 0.5)
                    kit.hole(kit.opening(bay - 2.0, sill, head, head, u=u), 0.6, STONE, GLASS)

    kit.carve(wall, cuts)
    with kit.side(REAR_A, REAR_B) as length:
        for sill, _ in REAR_FLOORS[1:]:
            kit.box(0.4, 0.0, sill - 0.3, length - 0.4, 1.0, sill, MOSAIC)
            kit.box(0.4, 0.9, sill + 0.9, length - 0.4, 1.0, sill + 1.05, GLASS)
            for k in range(9):
                u = 0.45 + (length - 0.9) * k / 8
                kit.box(u - 0.06, 0.9, sill, u + 0.06, 1.0, sill + 0.9, GLASS)
        crest = [(0.0, TERRACE - 0.3), (length, TERRACE - 0.3)]
        crest += [(length - length * i / 24, TERRACE + 1.1 + 0.35 * math.cos(math.pi * i / 3)) for i in range(25)]
        kit.prism(crest, -0.45, 0.15, MOSAIC, axis="y")


def outline(top, bottom):
    us = samples(0.25)
    if bottom is None:
        return [(0.0, 0.0), (L, 0.0)] + [(u, top(u)) for u in reversed(us)]
    return [(u, bottom(u)) for u in us] + [(u, top(u)) for u in reversed(us)]


def facade_body():
    kit.prism(outline(stone_top, None), -SLAB, STONE_PROUD, STONE, axis="y")
    kit.prism(outline(eave, stone_top), -SLAB, 0.0, MOSAIC, axis="y")
    u0, u1, z0, out = TRIBUNE
    top = [(u1 - (u1 - u0) * i / 12, 10.6 + 0.3 * math.cos(math.pi * i / 3)) for i in range(13)]
    kit.prism([(u0, z0), (u1, z0)] + top, STONE_PROUD - 0.05, out, STONE, axis="y")


def oval(u, z, a, b):
    return kit.trace(kit.Ellipse(a, b, x=u, y=z), step=0.4)


def facade_cuts():
    for u, w in ARCHES:
        kit.hole(kit.opening(w, -0.5, 2.6, 2.6 + 0.6 * w, u=u), 0.9, STONE, GLASS)
    u0, u1, _, out = TRIBUNE
    pier, count = 0.45, 4
    w = (u1 - u0 - (count + 1) * pier) / count
    with kit.frame(y=out):
        for i in range(count):
            u = u0 + pier + w / 2 + i * (w + pier)
            kit.hole(kit.opening(w, 5.5, 8.6, 9.7, u=u), 0.6, STONE, GLASS)
    for u, w in SIDE_OVALS:
        kit.hole(oval(u, 7.6, w / 2, 2.1), 0.7, STONE, GLASS)
        kit.hole(oval(u, 12.9, w / 2 - 0.1, 1.8), 0.7, STONE, GLASS)
    for sill, head, cols in ROWS.values():
        for c in cols:
            kit.hole(kit.opening(WIDTHS[c], sill, head, head, u=COLUMNS[c]), 0.5, STONE, GLASS)


def facade_trim():
    for sill, head, cols in ROWS.values():
        for c in cols:
            kit.surround(kit.opening(WIDTHS[c], sill, head, head, u=COLUMNS[c]), 0.18, 0.1, STONE)
    u0, u1, _, out = TRIBUNE
    pier, count = 0.45, 4
    w = (u1 - u0 - (count + 1) * pier) / count
    for i in range(count + 1):
        u = u0 + pier / 2 + i * (w + pier)
        kit.blob(0.32, 0.45, STONE, u, out + 0.05, 7.4, segments=8, steps=4)
    for u, w in SIDE_OVALS:
        for z0, z1 in ((5.5, 9.7), (11.1, 14.7)):
            kit.bar((u, -0.15, z0), (u, -0.15, z1), 0.17, STONE, sides=6, capped=False)
            kit.blob(0.28, 0.4, STONE, u, -0.15, (z0 + z1) / 2, segments=8, steps=4)
    for u, z in MASKS:
        mask(u, z)
    for u, z in RAILS:
        kit.box(u - 0.85, 0.0, z - 0.2, u + 0.85, 0.65, z, STONE)
        kit.box(u - 0.85, 0.55, z, u + 0.85, 0.65, z + 0.9, STONE)


# A mask balcony on the front at u, its floor at z: a bowl under it, a rim round it with two eyes.
def mask(u, z, a=0.85, b=0.7, c=0.75):
    steps, rings = 10, 4
    with kit.welded():
        for i in range(steps):
            for j in range(rings):
                quad = []
                for di, dj in ((0, 0), (1, 0), (1, 1), (0, 1)):
                    t = math.pi * (i + di) / steps
                    f = math.pi / 2 * (j + dj) / rings
                    quad.append((u + a * math.cos(t) * math.cos(f), b * math.sin(t) * math.cos(f), z - c * math.sin(f)))
                unique = [p for n, p in enumerate(quad) if all(math.dist(p, q) > 1e-6 for q in quad[:n])]
                mid = [sum(p[k] for p in unique) / len(unique) for k in range(3)]
                kit.face(unique, (mid[0] - u, mid[1], mid[2] - z), STONE, smooth=True)
    rim = kit.Ellipse(a, b, start=-90.0, end=90.0, x=u, y=0.0)
    kit.face([(u + a * math.cos(math.pi * i / steps), b * math.sin(math.pi * i / steps), z) for i in range(steps + 1)], (0, 0, 1), STONE)
    kit.sweep(rim, [(0.0, z), (0.0, z + 0.95), (-0.12, z + 0.95), (-0.12, z)], STONE, closed=True, step=0.3)
    for s in (-1, 1):
        t = math.radians(90 - 38 * s)
        kit.blob(0.2, 0.14, GLASS, u + a * math.cos(t), b * math.sin(t), z + 0.55, segments=8, steps=4)


def front_slope(u, s):
    e, r = eave(u) - 0.05, ridge(u)
    q = math.pi / 2 * s
    return (LIP - (LIP + RIDGE_BACK) * (1 - math.cos(q)), e + (r - e) * math.sin(q))


def front_normal(u, s):
    e, r = eave(u) - 0.05, ridge(u)
    q = math.pi / 2 * s
    dv, dz = -(LIP + RIDGE_BACK) * math.sin(q), (r - e) * math.cos(q)
    n = math.hypot(dv, dz)
    return dz / n, -dv / n


def rear_slope(u, s):
    r = ridge(u)
    q = math.pi / 2 * s
    return (-RIDGE_BACK - (STRIP - RIDGE_BACK) * math.sin(q), r - (r - TERRACE) * (1 - math.cos(q)))


def scale_colour(u, s):
    if u > TAIL:
        return TILE
    return SCALE_TOP if s > 0.62 else SCALE


# The dragon's back: diamond scales on the front slope, each a low pyramid, then the ridge's beads and the smooth back.
def dragon():
    cols, rows, bump = 16, 8, 0.16

    def point(i, j):
        u, s = min(max(i, 0.0), cols) * L / cols, min(max(j, 0.0), rows) / rows
        v, z = front_slope(u, s)
        return u, v, z

    def raised(i, j):
        u, v, z = point(i, j)
        if not (0.0 < i < cols and 0.0 < j < rows):
            return u, v, z
        nv, nz = front_normal(u, j / rows)
        return u, v + bump * nv, z + bump * nz

    for row in range(2 * rows + 1):
        j = row / 2
        shift = 0.5 if row % 2 else 0.0
        for k in range(cols + 1):
            i = k + shift
            corners = [point(i - 0.5, j), point(i, j - 0.5), point(i + 0.5, j), point(i, j + 0.5)]
            centre = raised(i, j)
            s = min(max(j, 0.0), rows) / rows
            colour = scale_colour(centre[0], s)
            nv, nz = front_normal(centre[0], s)
            for p, q in zip(corners, corners[1:] + corners[:1]):
                if kit._normal([p, q, centre]).length < 1e-5:
                    continue
                kit.face([p, q, centre], (0.0, nv, nz), colour)

    us = samples(0.5)
    back_rows = 8
    grid = []
    for k in range(back_rows + 1):
        s = k / back_rows
        grid.append([(u, *rear_slope(u, s)) for u in us])
    with kit.welded():
        for k, (lo, hi) in enumerate(zip(grid, grid[1:])):
            colour = STONE if k >= back_rows - 2 else TILE
            face_strip([lo, hi], colour, (0.0, -1.0, 1.0), smooth=True)
    for lo, hi in zip(us, us[1:]):
        quad = [(lo, 0.0, eave(lo) - 0.05), (hi, 0.0, eave(hi) - 0.05), (hi, LIP, eave(hi) - 0.05), (lo, LIP, eave(lo) - 0.05)]
        kit.face(quad, (0, 0, -1), MOSAIC)

    for u, colour in ((0.0, SCALE), (L, TILE)):
        section = [(-SLAB, FILL), (-SLAB, eave(u) - 0.05)]
        section += [front_slope(u, j / rows) for j in range(rows + 1)]
        section += [rear_slope(u, k / back_rows) for k in range(1, back_rows + 1)]
        section += [(-STRIP, FILL)]
        kit.face([(u, v, z) for v, z in section], (-1 if u == 0.0 else 1, 0, 0), colour)

    for i in range(20):
        u = 0.3 + (L - 0.6) * i / 19
        v, z = front_slope(u, 1.0)
        kit.blob(0.36, 0.3, BEAD, u, v, z + 0.18, segments=10, steps=4)
    for i in range(21):
        u = 0.35 + (L - 0.7) * i / 20
        e = eave(u) - 0.05
        kit.prism([(u - 0.35, e), (u + 0.35, e), (u, e - 0.75)], LIP - 0.12, LIP, BEAD, axis="y")


def tower():
    u, v = TOWER
    kit.lathe([(0.25, 23.6), (1.15, 24.8), (1.15, 28.4), (1.3, 28.4), (1.3, 28.6)], MOSAIC, u, v, segments=24)
    bulb = [(1.3, 28.6), (1.55, 28.75), (1.6, 29.0), (1.45, 29.35), (1.1, 29.75), (0.65, 30.2), (0.35, 30.65), (0.22, 31.1), (0.2, 31.9), (0.0, 31.9)]
    kit.lathe(bulb, STONE, u, v, segments=24)
    for k in range(8):
        t = 2 * math.pi * (k + 0.5) / 8
        kit.blob(0.34, 0.28, STONE, u + 1.4 * math.cos(t), v + 1.4 * math.sin(t), 28.85, segments=8, steps=4)
    hub = 32.35
    kit.bar((u, v, 31.7), (u, v, 33.0), 0.25, STONE, sides=8)
    for du, dv in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        kit.bar((u, v, hub), (u + 0.65 * du, v + 0.65 * dv, hub), 0.24, STONE, sides=8, capped=False)
        kit.blob(0.33, 0.3, STONE, u + 0.78 * du, v + 0.78 * dv, hub, segments=10, steps=4)
    kit.blob(0.33, 0.33, STONE, u, v, 33.1, segments=10, steps=4)


def chimneys():
    for i, u in enumerate((4.6, 5.5, 6.4, 7.3)):
        h = 2.6 + 0.3 * (i % 2)
        kit.cylinder(0.42, TERRACE, TERRACE + h, TILE, u, -STRIP - 1.1, segments=10, top=0.34)
        kit.blob(0.5, 0.45, STONE, u, -STRIP - 1.1, TERRACE + h + 0.2, segments=10, steps=4)


with kit.frame(turn=TRUE_TURN):
    body()
    rear_facade()
    with front():
        kit.box(0.0, -STRIP, 0.0, L, -SLAB, FILL, STONE)
        kit.carve(facade_body, facade_cuts)
        facade_trim()
        dragon()
        tower()
        chimneys()

kit.finish("casa_batllo")
