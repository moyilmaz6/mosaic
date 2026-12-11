import math

import kit

STONE, SHADE, DARK, SLATE, LEAD, RED, BLUE = (
    "ochre",
    "ochre_shade",
    "void",
    "anthracite",
    "lead",
    "girder_red",
    "seat_blue_deep",
)

# Haydarpaşa station (Ritter and Cuno, 1909) in the frame of turn 233: +y the sea front (south-west), +x north-west,
# the two wings run back toward the tracks at -y; the roof as rebuilt after the 2010 fire.
U = [(-34.9, 38.1), (36.0, 37.0), (36.0, -7.2), (19.4, -7.0), (19.8, 17.8), (-18.0, 18.3), (-18.8, -41.9), (-36.5, -41.4)]
FRONT, NW_SIDE, NW_END, NW_INNER, COURT, SE_INNER, SE_END, SE_SIDE = range(8)
WALL, TOP, INSET, EAVE = 24.2, 31.6, 5.1, 0.45

TURRETS = [(-30.1, 36.2), (30.4, 36.0)]
R_LOW, BALCONY, R_UP, UP_TOP = 6.0, 21.6, 4.45, 29.0
CAP = [(4.3, 29.4), (3.55, 30.5), (2.85, 31.7), (2.3, 32.9), (1.85, 34.1), (1.5, 35.3), (1.3, 36.3), (0.0, 36.3)]

SIDE_ROWS = [(1.8, 5.4, 1.7, True), (6.8, 8.4, 1.5, False), (10.6, 14.4, 1.8, True), (16.2, 19.0, 1.6, False), (20.8, 22.8, 1.5, False)]
FRONT_ROWS = [(10.7, 14.3, 1.8, True), (16.6, 19.0, 1.6, False), (21.1, 23.0, 1.5, False)]
TURRET_ROWS = SIDE_ROWS[:4]
FRONT_COLUMNS = [2.5, 7.2, 11.6, 14.0, 16.4, 22.0]
BIG_ARCHES, SMALL_ARCHES = [-14.8, 0.0, 14.8], [-21.0, -7.4, 7.4, 21.0]
SIDE_GABLES = [-13.7, 13.7]
FRONT_DORMERS = [-6.8, 6.8]
PILASTERS = [4.85, 9.4, 19.2]
PITCH = 3.6

PAVILIONS = [(SE_SIDE, 61.0, 68.2, 0.6, "pediment"), (SE_SIDE, 11.6, 21.2, 0.5, "flemish"), (NW_SIDE, 10.2, 17.4, 0.6, "pediment")]
CHIMNEYS = [(-23.5, 31.0, 35.5), (-27.6, -20.0, 33.6), (-27.6, -35.0, 33.6), (27.7, 4.0, 33.6), (2.0, 22.5, 33.6)]
EMBLEM = (-27.6, -2.0)


def edge(i):
    return U[i], U[(i + 1) % len(U)]


def along(a, b, p):
    return ((p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1])) / math.dist(a, b)


def clear(i):
    a, b = edge(i)
    length = math.dist(a, b)
    lo, hi = 0.6, length - 0.6
    for c in TURRETS:
        t = along(a, b, c)
        off = abs((c[0] - a[0]) * (b[1] - a[1]) - (c[1] - a[1]) * (b[0] - a[0])) / length
        if off < R_LOW and -R_LOW < t < length + R_LOW:
            h = math.sqrt(R_LOW * R_LOW - off * off) + 0.4
            if t < length / 2:
                lo = max(lo, t + h)
            else:
                hi = min(hi, t - h)
    return lo, hi


def bays(u0, u1, pitch=PITCH):
    n = max(1, round((u1 - u0) / pitch))
    step = (u1 - u0) / n
    return [u0 + step * (k + 0.5) for k in range(n)]


def inside(p):
    hit = False
    for (x0, y0), (x1, y1) in zip(U, U[1:] + U[:1]):
        if (y0 > p[1]) != (y1 > p[1]) and p[0] < x0 + (p[1] - y0) * (x1 - x0) / (y1 - y0):
            hit = not hit
    return hit


# The bearings (clockwise from +y) where a turret's round stands clear of the block, as one run from start to end.
def exposed(c):
    out = [b for b in range(360) if not inside((c[0] + (R_LOW + 0.2) * math.sin(math.radians(b)), c[1] + (R_LOW + 0.2) * math.cos(math.radians(b))))]
    start = next(b for b in out if (b - 1) % 360 not in out)
    return start, start + len(out) - 1


def spread(start, end, n, margin):
    return [start + margin + (end - start - 2 * margin) * (k + 0.5) / n for k in range(n)]


def axis():
    mid = ((TURRETS[0][0] + TURRETS[1][0]) / 2, (TURRETS[0][1] + TURRETS[1][1]) / 2)
    return along(*edge(FRONT), mid)


def shape(row, u=0.0):
    sill, head, width, arched = row
    return kit.opening(width, sill, head - width / 2 if arched else head, head, u=u)


def window(u, row, depth=0.5):
    kit.hole(shape(row, u), depth, SHADE, DARK)


def radial(c, bearing, r, row, depth=0.5):
    with kit.frame(x=c[0], y=c[1], turn=bearing):
        kit.prism(shape(row), r - depth, r + 1.0, SHADE, axis="y", base=DARK)


def body():
    kit.prism(U, 0.0, WALL, STONE)
    for x, y in TURRETS:
        kit.cylinder(R_LOW, 0.0, BALCONY, STONE, x, y, segments=48)
        kit.cylinder(R_UP, BALCONY, UP_TOP, STONE, x, y, segments=40)
    for i, u0, u1, proud, _ in PAVILIONS:
        with kit.side(*edge(i)):
            kit.box(u0, -0.05, 0.0, u1, proud, WALL, STONE)


def cuts():
    for i in range(len(U)):
        if i == FRONT:
            continue
        lo, hi = clear(i)
        with kit.side(*edge(i)):
            for u in bays(lo, hi):
                for row in SIDE_ROWS:
                    window(u, row)
    with kit.side(*edge(FRONT)):
        mid = axis()
        for d in BIG_ARCHES:
            kit.hole(kit.opening(7.0, -0.5, 4.3, 7.8, u=mid + d), 1.2, SHADE, DARK)
        for d in SMALL_ARCHES:
            window(mid + d, (1.6, 6.8, 2.2, True), 0.6)
        for d in FRONT_COLUMNS:
            for s in (-1, 1):
                for row in FRONT_ROWS:
                    window(mid + s * d, row)
    for c in TURRETS:
        start, end = exposed(c)
        for b in spread(start, end, 6, 8.0):
            for row in TURRET_ROWS:
                radial(c, b, R_LOW, row)
        for b in spread(start - 30.0, end + 30.0, 7, 10.0):
            radial(c, b, R_UP, (23.0, 26.6, 1.3, True), 0.4)


def ring_band(z0, z1, out, colour=STONE):
    for x, y in TURRETS:
        kit.ring(R_LOW - 0.4, R_LOW + out, z0, z1, colour, x, y, segments=48)


def trims():
    for z0, z1, out in ((0.0, 1.3, 0.25), (9.6, 10.1, 0.25), (15.45, 15.75, 0.15), (19.65, 19.95, 0.15)):
        kit.prism(kit.offset(U, out), z0, z1, STONE)
        ring_band(z0, z1, out)
    kit.prism(kit.offset(U, 0.6), WALL - 0.8, WALL, STONE)
    for i, u0, u1, proud, _ in PAVILIONS:
        with kit.side(*edge(i)):
            kit.box(u0 - 0.3, -0.05, WALL - 0.8, u1 + 0.3, proud + 0.5, WALL, STONE)
            kit.box(u0 - 0.15, -0.05, 0.0, u1 + 0.15, proud + 0.25, 1.3, STONE)
    with kit.side(*edge(FRONT)):
        mid = axis()
        for d in PILASTERS:
            for s in (-1, 1):
                kit.relief(mid + s * d - 0.4, mid + s * d + 0.4, 10.1, WALL - 0.8, 0.25, STONE)
    for x, y in TURRETS:
        kit.ring(R_UP - 0.3, R_LOW + 0.6, BALCONY - 0.4, BALCONY + 0.2, STONE, x, y, segments=48)
        kit.ring(R_LOW + 0.3, R_LOW + 0.6, BALCONY + 0.2, BALCONY + 1.2, STONE, x, y, segments=48)
        kit.ring(R_UP - 0.3, R_UP + 0.45, UP_TOP - 0.4, UP_TOP + 0.4, STONE, x, y, segments=40)


def roof():
    kit.loft([(WALL, kit.offset(U, EAVE)), (TOP, kit.offset(U, -INSET))], SLATE, cap=SLATE, smooth=False)


def turret_tops():
    for x, y in TURRETS:
        kit.lathe(CAP, SLATE, x, y, segments=40)
        for k in range(8):
            a = math.radians(22.5 + 45.0 * k)
            kit.needle(x + (R_UP + 0.2) * math.sin(a), y + (R_UP + 0.2) * math.cos(a), UP_TOP + 0.4, UP_TOP + 1.9, 0.28, STONE, sides=4)
        kit.cylinder(1.55, 36.2, 36.5, LEAD, x, y, segments=24)
        kit.domed(x, y, 36.5, 1.25, 1.7, 2.1, LEAD, LEAD, windows=(0.55, 36.9, 38.2), segments=24)
        kit.needle(x, y, 40.5, 43.6, 0.3, LEAD, sides=6)


CLOCK_GABLE = [(-3.75, 23.6), (3.75, 23.6), (3.75, 28.2), (2.7, 28.9), (2.7, 30.4), (1.6, 31.0), (1.6, 31.8), (0.0, 32.6), (-1.6, 31.8), (-1.6, 31.0), (-2.7, 30.4), (-2.7, 28.9), (-3.75, 28.2)]
SMALL_GABLE = [(-1.8, 23.6), (1.8, 23.6), (1.8, 28.0), (1.2, 28.6), (1.2, 29.6), (0.0, 30.6), (-1.2, 29.6), (-1.2, 28.6), (-1.8, 28.0)]
PEDIMENT = [(-1.0, 23.6), (1.0, 23.6), (1.0, 25.0), (0.0, 29.4), (-1.0, 25.0)]


def shifted(points, u, scale=1.0):
    return [(u + p * scale, z) for p, z in points]


def gable(points, u, front, back=-4.0):
    edges = [STONE] * len(points)
    if len(points) == 5:
        edges = [STONE, STONE, SLATE, SLATE, STONE]
    kit.prism(points, back, front, STONE, axis="y", edges=edges)
    top = max(z for _, z in points)
    kit.box(u - 0.25, front - 0.5, top - 0.2, u + 0.25, front, top + 0.7, STONE)


def dormer(u, top):
    kit.box(u - 0.85, -2.8, 23.8, u + 0.85, 0.05, top, SLATE)
    kit.box(u - 0.85, 0.0, 23.8, u + 0.85, 0.25, top, STONE)


def dormer_sites():
    sites = []
    for i in range(len(U)):
        if i == FRONT:
            continue
        lo, hi = clear(i)
        gaps = [(u0 - 1.5, u1 + 1.5) for j, u0, u1, _, _ in PAVILIONS if j == i]
        for u in bays(lo + 1.0, hi - 1.0):
            if all(not (g0 < u < g1) for g0, g1 in gaps):
                sites.append((i, u))
    return sites


def upper():
    def body():
        with kit.side(*edge(FRONT)):
            mid = axis()
            gable(shifted(CLOCK_GABLE, mid), mid, 0.3)
            for d in SIDE_GABLES:
                gable(shifted(SMALL_GABLE, mid + d), mid + d, 0.2)
            for d in FRONT_DORMERS:
                dormer(mid + d, 26.9)
        for i, u0, u1, proud, kind in PAVILIONS:
            with kit.side(*edge(i)):
                u = (u0 + u1) / 2
                if kind == "pediment":
                    gable(shifted(PEDIMENT, u, (u1 - u0) / 2), u, proud)
                else:
                    gable(shifted(SMALL_GABLE, u), u, proud)
        for i, u in dormer_sites():
            with kit.side(*edge(i)):
                dormer(u, 26.7)

    def cuts():
        with kit.side(*edge(FRONT)):
            mid = axis()
            with kit.frame(y=0.3):
                for s in (-1, 1):
                    window(mid + s * 2.5, (25.6, 28.0, 1.0, True), 0.4)
                window(mid, (29.4, 30.8, 0.8, True), 0.4)
            with kit.frame(y=0.2):
                for d in SIDE_GABLES:
                    window(mid + d, (25.0, 27.6, 1.1, True), 0.4)
            with kit.frame(y=0.25):
                for d in FRONT_DORMERS:
                    window(mid + d, (24.9, 26.2, 0.9, True), 0.4)
        for i, u0, u1, proud, kind in PAVILIONS:
            with kit.side(*edge(i)), kit.frame(y=proud):
                u = (u0 + u1) / 2
                window(u, (25.2, 27.4, 1.0, True), 0.4)
        for i, u in dormer_sites():
            with kit.side(*edge(i)), kit.frame(y=0.25):
                window(u, (24.8, 26.0, 0.9, True), 0.4)

    kit.carve(body, cuts)
    for i, u in dormer_sites():
        with kit.side(*edge(i)):
            kit.hip(u - 1.0, u + 1.0, -2.8, 0.45, 26.7, 0.9, SLATE)
    with kit.side(*edge(FRONT)):
        mid = axis()
        for d in FRONT_DORMERS:
            kit.hip(mid + d - 1.05, mid + d + 1.05, -2.8, 0.45, 26.9, 0.9, SLATE)


def clock():
    with kit.side(*edge(FRONT)):
        mid = axis()
        kit.prism(kit.trace(kit.Polygon(1.5, 24, x=mid, y=27.0)), 0.2, 0.42, STONE, axis="y")
        kit.prism(kit.trace(kit.Polygon(1.22, 24, x=mid, y=27.0)), 0.2, 0.5, LEAD, axis="y")
        for angle, length, width in ((-50.0, 0.7, 0.16), (80.0, 1.0, 0.12)):
            a = math.radians(angle)
            dx, dz = math.sin(a), math.cos(a)
            w = width / 2
            hand = [(mid - w * dz, 27.0 + w * dx), (mid + w * dz, 27.0 - w * dx), (mid + length * dx + w * dz, 27.0 + length * dz - w * dx), (mid + length * dx - w * dz, 27.0 + length * dz + w * dx)]
            kit.prism(hand, 0.45, 0.56, DARK, axis="y")


def chimneys():
    for x, y, z in CHIMNEYS:
        kit.box(x - 0.7, y - 0.5, TOP - 2.0, x + 0.7, y + 0.5, z, STONE)
        kit.box(x - 0.85, y - 0.65, z - 0.4, x + 0.85, y + 0.65, z, STONE)


# The TCDD emblem on its frame above the south-east wing, facing south-east (-x).
def emblem():
    x, y = EMBLEM
    zc, r0, r1, gap = TOP + 3.4, 1.8, 2.4, 40.0
    with kit.side((x, y - 1.0), (x, y + 1.0)):
        c = 1.0
        for s in (-1, 1):
            kit.box(c + s * 1.3 - 0.15, -0.15, TOP - 0.3, c + s * 1.3 + 0.15, 0.15, zc - r0 + 0.3, SLATE)
        kit.box(c - 1.6, -0.15, TOP + 0.6, c + 1.6, 0.15, TOP + 0.9, SLATE)
        angles = [gap + (360.0 - 2 * gap) * k / 24 for k in range(25)]
        outer = [(c + r1 * math.sin(math.radians(a)), zc + r1 * math.cos(math.radians(a))) for a in angles]
        inner = [(c + r0 * math.sin(math.radians(a)), zc + r0 * math.cos(math.radians(a))) for a in reversed(angles)]
        kit.prism(outer + inner, -0.2, 0.2, RED, axis="y")
        star = []
        for k in range(10):
            r = 0.85 if k % 2 == 0 else 0.36
            a = math.radians(36.0 * k)
            star.append((c + r * math.sin(a), zc + r1 + 0.95 + r * math.cos(a)))
        kit.prism(star, -0.2, 0.2, RED, axis="y")
        kit.box(c - 0.25, -0.25, zc - 1.6, c + 0.25, 0.25, zc + 1.2, BLUE)
        kit.box(c - 0.7, -0.25, zc + 0.9, c + 0.7, 0.25, zc + 1.25, BLUE)
        for s in (-1, 1):
            for k, (dz, reach) in enumerate(((0.95, 4.6), (0.4, 4.0), (-0.15, 3.3))):
                z = zc + dz
                lift = 0.35 - 0.1 * k
                wing = [(c + s * 0.45, z - 0.16), (c + s * reach, z - 0.16 + lift), (c + s * reach, z + 0.16 + lift), (c + s * 0.45, z + 0.16)]
                kit.prism(wing, -0.18, 0.18, BLUE, axis="y")


kit.carve(body, cuts)
trims()
roof()
turret_tops()
upper()
clock()
chimneys()
emblem()

kit.finish("haydarpasa_station")
