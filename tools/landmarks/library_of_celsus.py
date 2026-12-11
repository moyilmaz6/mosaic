import math

import kit

MARBLE, MARBLE_SHADE = "marble", "marble_shade"
RUBBLE, RUBBLE_SHADE = "travertine", "travertine_shade"
BRICK = "brick_ochre"
VOID = "void"

XC = 0.45
HALF = 10.525
NORTH, SOUTH = -10.71, 11.61
BACK = -8.13
WALL, WALL_BACK = 7.0, 6.1
COL_Y = 8.95
PODIUM = 2.0
STEPS, STEP_FRONT = 9, 12.4
STAIR_TOP = 9.65

PAIRS = [(-9.605, -7.285), (-4.105, -1.785), (1.785, 4.105), (7.285, 9.605)]
COLUMNS = [c for pair in PAIRS for c in pair]

PEDESTAL = 2.85
LOWER_R, LOWER_TOP = 0.38, 9.0
ARCHITRAVE, FRIEZE, CORNICE = 9.55, 10.1, 10.6
UPPER_BASE = 11.1
UPPER_R, UPPER_TOP = 0.3, 16.05
UPPER_ARCHITRAVE, UPPER_FRIEZE, UPPER_CORNICE = 16.5, 16.9, 17.3

DOORS = [(-5.695, 1.5, 5.4, 5.9, 8.45), (0.0, 1.85, 6.2, 6.8, 8.45), (5.695, 1.5, 5.4, 5.9, 8.45)]
UPPER_WINDOWS = [(-5.695, 1.4, 11.15, 13.0), (0.0, 1.45, 11.15, 13.45), (5.695, 1.4, 11.15, 13.0)]
AEDICULES = [(1, 2, "segmental"), (3, 4, "triangular"), (5, 6, "segmental")]

HALL_U, HALL_FRONT, HALL_BACK = 8.36, 6.09, -4.83
INNER, CORRIDOR, OUTER = 0.9, 1.0, 0.9
BACK_INNER = 1.3
APSE_R = 2.19
SHELF = 3.0
STONE_TOP, BRICK_TOP, PIER_TOP = 5.6, 9.2, 9.8
OUTER_STONE = 7.4
SIDE_NICHES = (-2.5, 0.63, 3.76)
BACK_NICHES = (-6.4, -3.6, 3.6, 6.4)

GATE_BACK, GATE_FRONT, GATE_OUT = -13.2, -10.6, -9.3
GATE_W, GATE_E = 12.7, 25.4
BAYS = [(12.7, 16.9, 14.8, 3.0, 3.9), (16.9, 21.2, 19.05, 3.2, 3.4), (21.2, 25.4, 23.3, 3.0, 3.9)]
GATE_ENTABLATURE, GATE_CORNICE, ATTIC, ATTIC_TOP = 6.5, 7.6, 7.9, 10.2


def mid(pair):
    return (pair[0] + pair[1]) / 2


def column(x, y, z0, z1, r, segments=16):
    kit.lathe([(1.35 * r, z0), (1.35 * r, z0 + 0.12), (1.1 * r, z0 + 0.22), (1.0 * r, z0 + 0.3)], MARBLE, x, y, segments)
    kit.cylinder(r, z0 + 0.3, z1 - 2.0 * r - 0.12, MARBLE, x, y, segments, top=0.86 * r)
    kit.lathe([(0.86 * r, z1 - 2.0 * r - 0.12), (1.05 * r, z1 - 1.2 * r), (1.45 * r, z1 - 0.12)], MARBLE, x, y, segments)
    kit.box(x - 1.45 * r, y - 1.45 * r, z1 - 0.12, x + 1.45 * r, y + 1.45 * r, z1, MARBLE)


# A segmental pediment over x0..x1 from z, `rise` high, its tympanum `depth` back in shade, framed `band` wide.
def segmental(x0, x1, y0, y1, z, rise, depth=0.35, band=0.4):
    arc = kit.segmental(x0, x1, z, rise, steps=12)
    kit.prism([(x0, z)] + arc[1:-1] + [(x1, z)], y0, y1 - depth, MARBLE, axis="y", cap=MARBLE_SHADE)
    inner = kit.segmental(x0 + band, x1 - band, z + band * 0.6, rise - band * 0.9, steps=12)
    ring = arc + inner[::-1]
    kit.prism(ring, y1 - depth, y1, MARBLE, axis="y")
    kit.box(x0, y1 - depth, z, x1, y1, z + band * 0.6, MARBLE)


def base():
    kit.box(NORTH, BACK, 0.0, SOUTH, WALL, PODIUM, RUBBLE, top=RUBBLE_SHADE)
    with kit.frame(XC, 0.0):
        kit.box(-HALF, WALL - 0.05, 0.0, HALF, STAIR_TOP, PODIUM, MARBLE)
        rise, tread = PODIUM / STEPS, (STEP_FRONT - STAIR_TOP) / STEPS
        profile = [(WALL, 0.0), (STEP_FRONT, 0.0)]
        for k in range(STEPS):
            y = STEP_FRONT - k * tread
            profile += [(y, (k + 1) * rise), (y - tread, (k + 1) * rise)]
        profile[-1] = (WALL, PODIUM)
        kit.prism(profile, -9.3, 9.3, MARBLE, axis="x")
        for s in (-1, 1):
            lo, hi = sorted((s * 9.3, s * HALF))
            kit.box(lo, STAIR_TOP - 1.3, 0.0, hi, STEP_FRONT - 0.2, PODIUM + 1.0, MARBLE)
            kit.box(lo - 0.1, STAIR_TOP - 1.4, PODIUM + 1.0, hi + 0.1, STEP_FRONT - 0.1, PODIUM + 1.25, MARBLE)


def front_body():
    kit.box(-HALF, WALL_BACK, PODIUM, HALF, WALL, UPPER_CORNICE, MARBLE)


def front_cuts():
    with kit.side((-HALF, WALL), (HALF, WALL)) as length:
        for x, w, door, sill, head in DOORS:
            u = length / 2 + x
            kit.hole(kit.opening(w, PODIUM - 0.5, door, door, u=u), 1.2, MARBLE_SHADE, VOID, proud=0.3)
            kit.hole(kit.opening(w, sill, head, head, u=u), 1.2, MARBLE_SHADE, VOID, proud=0.3)
        for x, w, sill, head in UPPER_WINDOWS:
            kit.hole(kit.opening(w, sill, head, head, u=length / 2 + x), 1.2, MARBLE_SHADE, VOID, proud=0.3)
        for pair in PAIRS:
            u = length / 2 + mid(pair)
            kit.hole(kit.opening(1.15, PEDESTAL, 5.7, 5.7, u=u), 0.55, MARBLE_SHADE, MARBLE_SHADE, proud=0.3)
            kit.hole(kit.opening(1.2, 6.2, 8.5, 8.5, u=u), 0.2, MARBLE_SHADE, MARBLE_SHADE, proud=0.3)
            kit.hole(kit.opening(1.2, UPPER_BASE + 0.9, 14.6, 14.6, u=u), 0.35, MARBLE_SHADE, MARBLE_SHADE, proud=0.3)


def front_trim():
    with kit.side((-HALF, WALL), (HALF, WALL)) as length:
        for x, w, door, sill, head in DOORS:
            u = length / 2 + x
            kit.surround(kit.opening(w, PODIUM, door, door, u=u), 0.3, 0.2, MARBLE)
            kit.relief(u - w / 2 - 0.45, u + w / 2 + 0.45, door, door + 0.3, 0.35, MARBLE, bottom=True)
        for x, w, sill, head in UPPER_WINDOWS:
            u = length / 2 + x
            kit.surround(kit.opening(w, sill, head, head, u=u), 0.25, 0.15, MARBLE)
        for pair in PAIRS:
            u = length / 2 + mid(pair)
            kit.surround(kit.opening(1.15, PEDESTAL, 5.7, 5.7, u=u), 0.2, 0.12, MARBLE)
        kit.relief(0.0, length, CORNICE - 0.5, CORNICE, 0.5, MARBLE, bottom=True)
        kit.relief(0.0, length, UPPER_FRIEZE, UPPER_CORNICE, 0.55, MARBLE, bottom=True)
        kit.relief(0.0, length, ARCHITRAVE - 0.55, ARCHITRAVE, 0.2, MARBLE, bottom=True)
        kit.relief(0.0, length, UPPER_TOP, UPPER_ARCHITRAVE, 0.2, MARBLE, bottom=True)
    for pair in PAIRS:
        kit.statue(mid(pair), WALL - 0.3, PEDESTAL + 0.05, 2.3, MARBLE, width=1.1, squash=0.8)


def lower_order():
    for pair in PAIRS:
        x0, x1 = pair[0] - 0.62, pair[1] + 0.62
        kit.box(x0, COL_Y - 0.65, PODIUM, x1, COL_Y + 0.65, PODIUM + 0.15, MARBLE)
        kit.box(x0 + 0.08, COL_Y - 0.57, PODIUM + 0.15, x1 - 0.08, COL_Y + 0.57, PEDESTAL - 0.15, MARBLE)
        kit.box(x0, COL_Y - 0.65, PEDESTAL - 0.15, x1, COL_Y + 0.65, PEDESTAL, MARBLE)
        for x in pair:
            column(x, COL_Y, PEDESTAL, LOWER_TOP, LOWER_R)
        kit.box(x0 + 0.05, WALL - 0.05, LOWER_TOP, x1 - 0.05, COL_Y + 0.55, ARCHITRAVE, MARBLE)
        kit.box(x0 + 0.05, WALL - 0.05, ARCHITRAVE, x1 - 0.05, COL_Y + 0.5, FRIEZE, MARBLE_SHADE)
        kit.box(x0 - 0.2, WALL - 0.05, FRIEZE, x1 + 0.2, COL_Y + 0.85, CORNICE, MARBLE)
        kit.box(x0 - 0.05, WALL - 0.05, CORNICE, x1 + 0.05, COL_Y + 0.6, UPPER_BASE - 0.2, MARBLE)


def end_piers():
    for s in (-1, 1):
        lo, hi = sorted((s * (HALF - 0.5), s * HALF))
        kit.box(lo, WALL - 0.05, PEDESTAL - 0.15, hi, COL_Y + 0.45, LOWER_TOP, MARBLE)
        kit.box(lo, WALL - 0.05, CORNICE, hi, COL_Y + 0.3, UPPER_TOP, MARBLE)


def upper_order():
    y = COL_Y - 0.15
    for x in COLUMNS:
        kit.box(x - 0.48, WALL - 0.05, UPPER_BASE - 0.2, x + 0.48, y + 0.48, UPPER_BASE, MARBLE)
        column(x, y, UPPER_BASE, UPPER_TOP, UPPER_R)
    groups = [(0, 0)] + [(a, b) for a, b, _ in AEDICULES] + [(7, 7)]
    for a, b in groups:
        x0, x1 = COLUMNS[a] - 0.5, COLUMNS[b] + 0.5
        kit.box(x0, WALL - 0.05, UPPER_TOP, x1, y + 0.45, UPPER_ARCHITRAVE, MARBLE)
        kit.box(x0, WALL - 0.05, UPPER_ARCHITRAVE, x1, y + 0.4, UPPER_FRIEZE, MARBLE_SHADE)
        kit.box(x0 - 0.2, WALL - 0.05, UPPER_FRIEZE, x1 + 0.2, y + 0.75, UPPER_CORNICE, MARBLE)
    for a, b, kind in AEDICULES:
        x0, x1 = COLUMNS[a] - 0.7, COLUMNS[b] + 0.7
        if kind == "triangular":
            kit.pediment(x0, x1, WALL - 0.05, y + 0.75, UPPER_CORNICE, 1.15, MARBLE, MARBLE, MARBLE_SHADE, depth=0.35, frame=0.4)
        else:
            segmental(x0, x1, WALL - 0.05, y + 0.75, UPPER_CORNICE, 1.0)
    for pair in PAIRS:
        x = mid(pair)
        kit.box(x - 0.45, WALL - 0.05, UPPER_BASE - 0.2, x + 0.45, WALL + 0.75, UPPER_BASE + 0.9, MARBLE)
        kit.statue(x, WALL + 0.35, UPPER_BASE + 0.9, 1.9, MARBLE, width=1.0, squash=0.8)


# A ruined wall over x0..x1, y0..y1: stone up to `stone`, then brick in equal lengths along its long side, each to its own top.
def ruin(x0, y0, x1, y1, tops=(BRICK_TOP,), stone=STONE_TOP):
    kit.box(x0, y0, PODIUM, x1, y1, stone, RUBBLE)
    along = x1 - x0 > y1 - y0
    a0, a1 = (x0, x1) if along else (y0, y1)
    cuts = [a0 + (a1 - a0) * k / len(tops) for k in range(len(tops) + 1)]
    for (p, q), top in zip(zip(cuts, cuts[1:]), tops):
        if along:
            kit.box(p, y0, stone, q, y1, top, BRICK)
        else:
            kit.box(x0, p, stone, x1, q, top, BRICK)


def hall_body():
    u0, u1, u2, u3 = HALL_U, HALL_U + INNER, HALL_U + INNER + CORRIDOR, HALL_U + INNER + CORRIDOR + OUTER
    back = HALL_BACK - BACK_INNER
    for s in (-1, 1):
        lo, hi = sorted((s * u0, s * u1))
        ruin(lo, back, hi, HALL_FRONT + 0.05, (9.4, 8.9, 9.2, 8.6, 9.0, 9.6))
        lo, hi = sorted((s * u2, s * u3))
        ruin(lo, BACK, hi, WALL, (8.8, 9.3, 8.2, 8.7, 9.1, 9.6) if s > 0 else (9.0, 8.4, 9.2, 8.8, 9.4, 9.8), OUTER_STONE)
    ruin(-u1 + 0.05, back, u1 - 0.05, HALL_BACK, (9.0, 9.6, 8.8, 9.6, 9.1))
    ruin(-u2 - 0.05, BACK, u2 + 0.05, back - CORRIDOR, (8.4, 9.0, 8.6, 9.4, 8.6, 9.0, 8.2), OUTER_STONE)
    ruin(-APSE_R - 0.7, back - CORRIDOR + 0.05, APSE_R + 0.7, back + 0.05, (PIER_TOP + 0.6,))


def shelf():
    kit.box(-HALL_U - 0.05, HALL_BACK - 0.05, PODIUM, HALL_U + 0.05, HALL_BACK + 1.0, SHELF, MARBLE)
    for s in (-1, 1):
        lo, hi = sorted((s * (HALL_U + 0.05), s * (HALL_U - 1.0)))
        kit.box(lo, HALL_BACK + 1.0 - 0.05, PODIUM, hi, HALL_FRONT, SHELF, MARBLE)


def piers():
    for s in (-1, 1):
        for y in (-4.0, -0.95, 2.2, 5.3):
            lo, hi = sorted((s * (HALL_U + 0.05), s * (HALL_U - 0.45)))
            kit.box(lo, y - 0.45, STONE_TOP, hi, y + 0.45, PIER_TOP, BRICK)
    for x in (-8.0, -5.0, 5.0, 8.0):
        kit.box(x - 0.45, HALL_BACK - 0.05, STONE_TOP, x + 0.45, HALL_BACK + 0.45, PIER_TOP, BRICK)


def niche(u):
    kit.hole(kit.opening(1.05, SHELF, STONE_TOP, STONE_TOP, u=u), 0.5, RUBBLE_SHADE, VOID, proud=0.3)


def hall_cuts():
    kit.cylinder(APSE_R, SHELF, PIER_TOP + 1.0, RUBBLE_SHADE, 0.0, HALL_BACK, segments=24)
    with kit.side((HALL_U, HALL_BACK), (HALL_U, HALL_FRONT)):
        for y in SIDE_NICHES:
            niche(y - HALL_BACK)
    with kit.side((-HALL_U, HALL_FRONT), (-HALL_U, HALL_BACK)):
        for y in SIDE_NICHES:
            niche(HALL_FRONT - y)
    with kit.side((-HALL_U, HALL_BACK), (HALL_U, HALL_BACK)):
        for x in BACK_NICHES:
            niche(x + HALL_U)


def hall():
    kit.carve(hall_body, hall_cuts)
    shelf()
    piers()


def arch_ring(y, r, band, spring, segments=12):
    angles = [math.pi * i / segments for i in range(segments + 1)]
    outer = [(y + (r + band) * math.cos(a), spring + (r + band) * math.sin(a)) for a in angles]
    return outer + [(y + r * math.cos(a), spring + r * math.sin(a)) for a in reversed(angles)]


def gate_body():
    for y0, y1, _, _, _ in BAYS:
        front = GATE_FRONT if y0 == BAYS[1][0] else GATE_OUT
        kit.box(GATE_BACK, y0, 0.0, front, y1, GATE_CORNICE, MARBLE)
    kit.box(GATE_BACK, GATE_W, GATE_CORNICE - 0.05, GATE_FRONT, GATE_E, ATTIC_TOP, MARBLE)


def gate_cuts():
    for _, _, y, w, spring in BAYS:
        kit.prism(kit.opening(w, -1.0, spring, spring + w / 2, u=y, steps=6), GATE_BACK - 1.0, GATE_OUT + 1.0, MARBLE_SHADE, axis="x")
    for _, _, y, w, _ in BAYS:
        kit.box(GATE_FRONT - 0.25, y - 1.6, ATTIC + 0.4, GATE_FRONT + 0.5, y + 1.6, ATTIC_TOP - 0.6, MARBLE_SHADE)
        kit.box(GATE_BACK - 0.5, y - 1.6, ATTIC + 0.4, GATE_BACK + 0.25, y + 1.6, ATTIC_TOP - 0.6, MARBLE_SHADE)


def gate_trim():
    for y0, y1, y, w, spring in BAYS:
        outer = y0 != BAYS[1][0]
        front = GATE_OUT if outer else GATE_FRONT
        top = GATE_CORNICE if outer else GATE_CORNICE - 0.3
        for face, sign in ((front, 1), (GATE_BACK, -1)):
            lo, hi = sorted((face - sign * 0.05, face + sign * 0.2))
            kit.prism(arch_ring(y, w / 2, 0.4, spring, segments=8), lo, hi, MARBLE, axis="x")
            for py in (y0 + 0.2, y1 - 0.2):
                kit.box(lo, py - 0.35, 0.0, hi, py + 0.35, GATE_ENTABLATURE, MARBLE)
            lo, hi = sorted((face - sign * 0.05, face + sign * 0.45))
            kit.box(lo, y0 - 0.1, GATE_ENTABLATURE, hi, y1 + 0.1, top - 0.35, MARBLE)
            lo, hi = sorted((face - sign * 0.05, face + sign * 0.7))
            kit.box(lo, y0 - 0.25, top - 0.35, hi, y1 + 0.25, top, MARBLE)
    kit.box(GATE_BACK - 0.35, GATE_W - 0.2, ATTIC_TOP - 0.35, GATE_FRONT + 0.35, GATE_E + 0.2, ATTIC_TOP, MARBLE)
    kit.box(GATE_BACK, BAYS[2][0], ATTIC_TOP, GATE_FRONT, GATE_E, ATTIC_TOP + 0.7, MARBLE)


def gate():
    kit.carve(gate_body, gate_cuts)
    gate_trim()


base()
with kit.frame(XC, 0.0):
    kit.carve(front_body, front_cuts)
    front_trim()
    lower_order()
    end_piers()
    upper_order()
    hall()
gate()

kit.finish("library_of_celsus", cell=1.0)
