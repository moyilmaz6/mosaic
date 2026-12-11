import math

import kit

WALL, TRIM, SHADE, GLASS, ROOF, GOLD = "stucco_pale", "marble", "marble_shade", "glass", "granite", "gold"

# Kharkiv-Pasazhyrskyi (1952), turn 260: the front faces -y (east) onto the square, tracks at +y, the clock tower at -x (south).
AX = 11.8
CENTRAL = (-29.6, 52.7, -10.8, 21.2)
CENTRAL_H = 18.6
HALL = (AX - 17.6, AX + 17.6)
VAULT = (AX - 15.8, AX + 15.8, -10.8, 21.2)
SPRING, RISE = CENTRAL_H, 8.8
SOUTH_OUTER = (-90.0, -48.6, -11.1, 14.1)
SOUTH_INNER = (-48.6, -29.6, -11.1, 14.1)
NORTH = (52.7, 89.6, -6.5, 16.2)
OUTER_H, WING_H = 11.2, 12.5

TOWERS = (AX - 33.6, AX + 33.6)
TOWER_HALF, TOWER_Y = 5.2, (-13.9, -3.8)
STAGE1, STAGE2, CLOCK, FRIEZE, CROWN, TOP = 25.6, 30.6, 31.2, 36.4, 37.4, 39.6

PORCH_HALF, PORCH_Y, PORCH_H = 6.3, (-19.0, -10.8), 8.2
PORTICO_Y, PORTICO_COLUMNS = (-18.7, -10.8), [-20.5, -17.2, -12.3, -7.4, -2.45, 2.45, 7.4, 12.3, 17.2, 20.5]
LANDING, ORDER, ATTIC_TOP = 1.2, 15.0, 18.4
LOGGIAS = [((-48.6, -29.6, -14.5, -11.1), [-47.6, -43.6, -39.6, -35.6, -31.6]), ((52.7, 71.2, -10.2, -6.5), [54.0, 58.0, 62.0, 66.0, 70.0])]

GROUND = (1.8, 1.3, 4.4, 4.4)
DOOR = (2.2, 0.4, 5.4, 5.4)
UPPER_OUTER = (2.0, 6.0, 8.6, 9.6)
UPPER = (2.2, 6.8, 9.6, 10.7)
TALL = (2.6, 7.0, 13.0, 14.3)
ATTIC = (1.8, 15.2, 16.9, 16.9)
TOWER_ROWS = [(1.1, 20.4, 23.6, 23.6), (1.2, 26.9, 29.0, 29.6)]
BELFRY = (1.6, 32.0, 34.6, 35.4)


def rect(x0, x1, y0, y1):
    return [(x0, y1), (x1, y1), (x1, y0), (x0, y0)]


def bays(length, pitch, margin=1.2):
    n = max(1, round((length - 2 * margin) / pitch))
    step = (length - 2 * margin) / n
    return [margin + step * (k + 0.5) for k in range(n)]


def shape(row, u):
    width, sill, spring, crown = row
    return kit.opening(width, sill, spring, crown, u=u, steps=3)


# Every windowed face: from a to b (outside on the left), its rows bottom to top, the bay pitch, and which rows are framed in white.
def faces():
    x0, x1, y0, y1 = SOUTH_OUTER
    rows = [GROUND, UPPER_OUTER]
    yield (x1, y0), (x0, y0), rows, 4.6, rows[1:]
    yield (x0, y1), (x1, y1), rows, 4.6, rows[1:]
    x0, x1, y0, y1 = SOUTH_INNER
    yield (x1, y0), (x0, y0), [DOOR, UPPER], 4.0, [UPPER]
    yield (x0, y1), (x1, y1), [GROUND, UPPER], 4.7, [UPPER]
    x0, x1, y0, y1 = NORTH
    yield (x1, y0), (x0, y0), [DOOR, UPPER], 4.6, [UPPER]
    yield (x1, y1), (x1, y0), [GROUND, UPPER], 4.6, [UPPER]
    yield (x0, y1), (x1, y1), [GROUND, UPPER], 4.6, [UPPER]
    x0, x1, y0, y1 = CENTRAL
    rows = [GROUND, TALL, ATTIC]
    yield (AX - 21.5, y0), (TOWERS[0] + TOWER_HALF, y0), rows, 4.8, [TALL]
    yield (TOWERS[1] - TOWER_HALF, y0), (AX + 21.5, y0), rows, 4.8, [TALL]
    yield (x0, y1), (HALL[0], y1), rows, 4.8, [TALL]
    yield (HALL[1], y1), (x1, y1), rows, 4.8, [TALL]


def tower_faces(tx):
    x0, x1, y0, y1 = tx - TOWER_HALF, tx + TOWER_HALF, *TOWER_Y
    return [((x1, y0), (x0, y0)), ((x0, y0), (x0, y1)), ((x0, y1), (x1, y1)), ((x1, y1), (x1, y0))]


def tower_bays(length):
    return (length / 2 - 2.9, length / 2, length / 2 + 2.9)


def porch_centre(tx):
    return tx - 1.2 if tx < AX else tx + 1.2


def body():
    x0, x1, y0, y1 = SOUTH_OUTER
    kit.box(x0, y0, 0.0, x1, y1, OUTER_H, WALL)
    for x0, x1, y0, y1 in (SOUTH_INNER, NORTH):
        kit.box(x0, y0, 0.0, x1, y1, WING_H, WALL)
    x0, x1, y0, y1 = CENTRAL
    kit.box(x0, y0, 0.0, x1, y1, CENTRAL_H, WALL)
    for tx in TOWERS:
        kit.box(tx - TOWER_HALF, TOWER_Y[0], 0.0, tx + TOWER_HALF, TOWER_Y[1], CENTRAL_H, WALL)
        kit.box(tx - TOWER_HALF, TOWER_Y[0], CENTRAL_H, tx + TOWER_HALF, TOWER_Y[1], CROWN, TRIM)
        px = porch_centre(tx)
        kit.box(px - PORCH_HALF, PORCH_Y[0], 0.0, px + PORCH_HALF, PORCH_Y[1], PORCH_H, WALL)


def cuts():
    for a, b, rows, pitch, _ in faces():
        with kit.side(a, b) as length:
            for u in bays(length, pitch):
                for row in rows:
                    kit.hole(shape(row, u), 0.5, SHADE, GLASS)
    y1 = CENTRAL[3]
    with kit.side((HALL[0], y1), (HALL[1], y1)) as length:
        for k in range(7):
            u = length * (k + 0.5) / 7
            kit.hole(shape((2.4, 0.3, 4.8, 4.8), u), 0.6, SHADE, GLASS)
            kit.hole(shape((2.4, 6.4, 11.6, 12.8), u), 0.6, SHADE, GLASS)
    y0 = PORTICO_Y[1]
    with kit.side((AX + 21.5, y0), (AX - 21.5, y0)):
        for d, e in zip(PORTICO_COLUMNS[1:-2], PORTICO_COLUMNS[2:-1]):
            gap = (d + e) / 2
            door = min(abs(gap), abs(abs(gap) - 9.85)) < 0.1
            kit.hole(shape((2.8, LANDING, 6.4, 6.4) if door else (2.4, 2.0, 6.0, 6.0), 21.5 - gap), 0.8, SHADE, GLASS)
            kit.hole(shape((2.8, 7.6, 13.2, 13.2), 21.5 - gap), 0.6, SHADE, GLASS)
    for tx in TOWERS:
        for k, (a, b) in enumerate(tower_faces(tx)):
            with kit.side(a, b) as length:
                for u in tower_bays(length):
                    for row in TOWER_ROWS:
                        kit.hole(shape(row, u), 0.4, SHADE, GLASS)
                if k:
                    kit.hole(shape(BELFRY, length / 2), 0.4, SHADE, GLASS)
                else:
                    kit.hole(shape((1.4, 11.6, 15.6, 15.6), length / 2), 0.4, SHADE, GLASS)
        px = porch_centre(tx)
        x0, x1 = px - PORCH_HALF, px + PORCH_HALF
        py0, py1 = PORCH_Y
        with kit.side((x1, py0), (x0, py0)):
            kit.hole(shape((4.8, 0.0, 5.0, 7.4), PORCH_HALF), 3.2, SHADE, GLASS)
        for a, b in (((x0, py0), (x0, TOWER_Y[0])), ((x1, TOWER_Y[0]), (x1, py0))):
            with kit.side(a, b) as length:
                kit.hole(shape((2.8, 0.0, 4.4, 5.8), length / 2), 1.6, SHADE, GLASS)


def bands(points, levels):
    for z0, z1, out, colour in levels:
        kit.prism(kit.offset(points, out), z0, z1, colour)


def pilasters(a, b, pitch, z0, z1, width=0.8, out=0.25):
    with kit.side(a, b) as length:
        us = bays(length, pitch)
        for u in [0.0] + [(p + q) / 2 for p, q in zip(us, us[1:])] + [length]:
            u = min(length - width / 2, max(width / 2, u))
            kit.relief(u - width / 2, u + width / 2, z0, z1, out, WALL)


def frames():
    for a, b, _, pitch, framed in faces():
        with kit.side(a, b) as length:
            for u in bays(length, pitch):
                for row in framed:
                    kit.surround(shape(row, u), 0.3, 0.15, TRIM)


def trims():
    x0, x1, y0, y1 = SOUTH_OUTER
    bands(rect(*SOUTH_OUTER), [(0.0, 0.9, 0.15, ROOF), (5.2, 5.6, 0.15, TRIM), (OUTER_H - 0.7, OUTER_H, 0.5, TRIM)])
    kit.hip(x0 + 0.2, x1, y0 + 0.2, y1 - 0.2, OUTER_H, 1.8, ROOF)
    for box in (SOUTH_INNER, NORTH):
        x0, x1, y0, y1 = box
        bands(rect(*box), [(0.0, 0.9, 0.15, ROOF), (5.9, 6.3, 0.15, TRIM), (WING_H - 0.8, WING_H, 0.55, TRIM)])
        kit.hip(x0, x1, y0 + 0.2, y1 - 0.2, WING_H, 2.5, ROOF)
    for k, (a, b, _, pitch, _) in enumerate(faces()):
        if k < 7:
            pilasters(a, b, pitch, 0.9, (OUTER_H if k < 2 else WING_H) - 0.8)
        elif k >= 9:
            pilasters(a, b, pitch, 1.0, CENTRAL_H - 1.0)
    x0, x1, y0, y1 = CENTRAL
    bands(rect(*CENTRAL), [(0.0, 1.0, 0.15, ROOF), (6.3, 6.7, 0.15, TRIM), (CENTRAL_H - 1.0, CENTRAL_H, 0.6, TRIM)])
    kit.hip(x0, HALL[0], y0, y1, CENTRAL_H, 2.2, ROOF)
    kit.hip(HALL[1], x1, y0, y1, CENTRAL_H, 2.2, ROOF)
    frames()


def column(x, y, z0, height, r):
    kit.box(x - 1.3 * r, y - 1.3 * r, z0, x + 1.3 * r, y + 1.3 * r, z0 + 0.6 * r, TRIM)
    kit.cylinder(r, z0 + 0.6 * r, z0 + height - 1.3 * r, WALL, x, y, segments=12, top=0.88 * r)
    kit.cylinder(0.9 * r, z0 + height - 1.3 * r, z0 + height - 0.45 * r, TRIM, x, y, segments=12, top=1.25 * r)
    kit.box(x - 1.4 * r, y - 1.4 * r, z0 + height - 0.45 * r, x + 1.4 * r, y + 1.4 * r, z0 + height, TRIM)


def portico():
    y0, y1 = PORTICO_Y
    for k in range(6):
        kit.box(AX - 22.4, y0 - 0.75 * (6 - k), 0.2 * k, AX + 22.4, y1, 0.2 * (k + 1), ROOF)
    for d in PORTICO_COLUMNS:
        column(AX + d, y0 + 0.9, LANDING, ORDER - LANDING, 0.78)
    kit.box(AX - 21.6, y0, ORDER, AX + 21.6, y1, ORDER + 1.6, WALL)
    kit.box(AX - 22.2, y0 - 0.6, ORDER + 1.6, AX + 22.2, y1, ORDER + 2.6, TRIM)
    kit.box(AX - 21.6, y0, ORDER + 2.6, AX + 21.6, y1, ATTIC_TOP, TRIM, top=ROOF)
    with kit.side((AX + 21.5, y1), (AX - 21.5, y1)):
        for d in PORTICO_COLUMNS:
            kit.relief(21.5 - d - 0.7, 21.5 - d + 0.7, LANDING, ORDER, 0.3, WALL)
    for s in (-1, 1):
        x = AX + s * 18.6
        kit.box(x - 1.8, -12.6, ATTIC_TOP, x + 1.8, -10.0, ATTIC_TOP + 1.6, TRIM)
        for dx in (-0.75, 0.75):
            kit.statue(x + dx, -11.3, ATTIC_TOP + 1.6, 3.6, TRIM, squash=0.8, width=1.2)


def half_ellipse(a0, a1, z, rise, steps=24):
    mid, half = (a0 + a1) / 2, (a1 - a0) / 2
    return [(mid + half * math.cos(math.pi * i / steps), z + rise * math.sin(math.pi * i / steps)) for i in range(steps + 1)]


def arched_band(a0, a1, z, rise, width):
    outer = half_ellipse(a0, a1, z, rise)
    inner = half_ellipse(a0 + width, a1 - width, z, rise - width)
    return [(outer[i], outer[i + 1], inner[i + 1], inner[i]) for i in range(len(outer) - 1)]


def proud(at, out, depth):
    return sorted((at, at + out * depth))


# The glazed end of the barrel at y, standing out toward `out` (-1 front, +1 back): archivolt, glass, mullions and three roundels.
def lunette(y, out):
    x0, x1 = VAULT[0], VAULT[1]
    for quad in arched_band(x0, x1, SPRING, RISE, 1.5):
        kit.prism(quad, *proud(y, out, 0.6), TRIM, axis="y")
    half, rise = (x1 - x0) / 2 - 1.5, RISE - 1.5
    kit.prism(half_ellipse(x0 + 1.5, x1 - 1.5, SPRING, rise), *proud(y, out, 0.12), GLASS, axis="y")
    my = proud(y, out, 0.3)
    for k in range(1, 10):
        u = -half + 2 * half * k / 10
        top = SPRING + rise * math.sqrt(max(0.0, 1 - (u / half) ** 2))
        kit.box(AX + u - 0.16, my[0], SPRING, AX + u + 0.16, my[1], top, TRIM)
    kit.box(x0 + 1.5, my[0], SPRING + 2.4, x1 - 1.5, my[1], SPRING + 2.7, TRIM)
    a, b = ((x1, y), (x0, y)) if out < 0 else ((x0, y), (x1, y))
    with kit.side(a, b) as length:
        for d in (-8.6, 0.0, 8.6):
            kit.surround(kit.trace(kit.Polygon(1.9, 20, x=length / 2 + d, y=SPRING + 4.6 - abs(d) * 0.15)), 0.35, 0.45, TRIM, back=0.0)


def side_gable(x, out):
    y0, y1 = VAULT[2] + 0.4, VAULT[3] - 0.4
    for quad in arched_band(y0, y1, SPRING, RISE, 0.9):
        kit.prism(quad, *proud(x, out, 0.45), TRIM, axis="x")
    mid = (y0 + y1) / 2
    for d in (-6.0, 6.0):
        outline = kit.opening(3.2, SPRING + 0.9, SPRING + 3.6, SPRING + 5.2, u=mid + d, steps=4)
        kit.prism(outline, *proud(x, out, 0.15), GLASS, axis="x")


def hall():
    x0, x1, y0, y1 = VAULT
    kit.vault(x0, x1, y0, y1, SPRING, RISE, ROOF, along="y", end=TRIM, steps=16)
    kit.vault(x0, x1, y0 + 0.4, y1 - 0.4, SPRING, RISE, ROOF, along="x", end=WALL, steps=16)
    lunette(y0, -1.0)
    lunette(y1, 1.0)
    side_gable(x0, -1.0)
    side_gable(x1, 1.0)
    with kit.side((HALL[0], y1), (HALL[1], y1)) as length:
        for k in range(8):
            u = min(length - 0.8, max(0.8, length * k / 7))
            kit.relief(u - 0.65, u + 0.65, 1.0, 14.0, 0.5, WALL)
        kit.relief(0.0, length, 14.0, 15.2, 0.6, TRIM, bottom=True)


def tower(tx, clock):
    x0, x1, y0, y1 = tx - TOWER_HALF, tx + TOWER_HALF, *TOWER_Y
    plan = rect(x0, x1, y0, y1)
    bands(plan, [(STAGE1, STAGE1 + 0.8, 0.35, TRIM), (STAGE2, CLOCK, 0.4, TRIM), (FRIEZE, CROWN, 0.55, TRIM)])
    for k, (a, b) in enumerate(tower_faces(tx)):
        with kit.side(a, b) as length:
            for u in (0.65, length - 0.65):
                kit.relief(u - 0.65, u + 0.65, CENTRAL_H, FRIEZE, 0.25, TRIM)
            for u in tower_bays(length):
                for row in TOWER_ROWS:
                    kit.surround(shape(row, u), 0.25, 0.15, TRIM)
            if k:
                kit.surround(shape(BELFRY, length / 2), 0.3, 0.15, TRIM)
    loop = kit.Loop(kit.offset(plan, 0.3))
    kit.openings(loop, 24, CROWN, CROWN + 1.2, 0.5, CROWN + 0.25, CROWN + 0.95, TRIM, SHADE, depth=0.25, back=0.25)
    ym = (y0 + y1) / 2
    kit.box(tx - 2.5, ym - 2.5, CROWN, tx + 2.5, ym + 2.5, TOP, TRIM)
    kit.box(tx - 2.8, ym - 2.8, TOP, tx + 2.8, ym + 2.8, TOP + 0.4, TRIM, top=ROOF)
    for cx in (x0 + 0.5, x1 - 0.5):
        for cy in (y0 + 0.5, y1 - 0.5):
            kit.box(cx - 0.6, cy - 0.6, CROWN, cx + 0.6, cy + 0.6, CROWN + 1.5, TRIM)
            kit.needle(cx, cy, CROWN + 1.5, CROWN + 7.2, 0.5, GOLD)
    zc = (CLOCK + FRIEZE) / 2

    def disc(r):
        return [(tx + r * math.cos(2 * math.pi * i / 32), zc + r * math.sin(2 * math.pi * i / 32)) for i in range(32)]

    if clock:
        kit.prism(disc(2.4), y0 - 0.2, y0, GOLD, axis="y")
        kit.prism(disc(2.1), y0 - 0.35, y0, TRIM, axis="y")
        kit.bar((tx, y0 - 0.45, zc), (tx - 0.2, y0 - 0.45, zc + 1.6), 0.12, GLASS)
        kit.bar((tx, y0 - 0.45, zc), (tx + 1.1, y0 - 0.45, zc - 0.5), 0.12, GLASS)
    else:
        kit.prism(disc(1.9), y0 - 0.35, y0, TRIM, axis="y")
        kit.prism(disc(1.1), y0 - 0.55, y0, TRIM, axis="y")


def porch(tx):
    px = porch_centre(tx)
    py0, py1 = PORCH_Y
    bands(rect(px - PORCH_HALF, px + PORCH_HALF, py0, py1), [(0.0, 0.9, 0.15, ROOF)])
    for d in (-5.6, -2.95, 2.95, 5.6):
        column(px + d, py0 - 0.55, 0.0, PORCH_H, 0.5)
    kit.box(px - 6.6, py0 - 1.1, PORCH_H, px + 6.6, py1, PORCH_H + 1.6, TRIM)
    with kit.frame(x=px, y=py0 - 1.1, turn=180):
        kit.pediment(-6.6, 6.6, -(TOWER_Y[0] - py0 + 1.1), 0.0, PORCH_H + 1.6, 3.4, TRIM, ROOF, WALL, depth=0.6, frame=0.6)


def loggias():
    for (x0, x1, y0, y1), xs in LOGGIAS:
        for x in xs:
            column(x, y0 + 0.9, 0.0, 8.0, 0.5)
        kit.box(x0, y0, 8.0, x1, y1, 9.0, WALL)
        kit.box(x0, y0 - 0.4, 9.0, x1, y1, 9.8, TRIM, top=ROOF)


kit.carve(body, cuts)
trims()
portico()
hall()
for tx, clock in zip(TOWERS, (True, False)):
    tower(tx, clock)
    porch(tx)
loggias()

kit.finish("kharkiv_station")
