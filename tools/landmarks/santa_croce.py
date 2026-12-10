import math

import kit

MARBLE, SHADE, GREEN, WALL, ROOF, VOID, STAR = "marble", "marble_shade", "verde_dark", "brick", "tile", "void", "seat_blue"

AXIS = -4.3

FRONT, SCREEN = 60.4, 2.0
BACK = FRONT - SCREEN
WING, SIDE_TOP, SIDE_APEX = 20.2, 19.5, 24.5
SIDE_U, SIDE_HALF = 14.9, 3.3
GABLE_HALF, TOP, APEX = 10.0, 30.0, 38.5
INNER, CORNER, APOTHEM = 10.25, 19.6, 1.35
INNER_TOP, INNER_TIP, CORNER_TOP, CORNER_TIP = 31.0, 36.5, 23.0, 26.5
TURRET_Y = FRONT - 0.4
ROSE_Z, ROSE_R, ROSE_FRAME = 25.2, 2.8, 3.7
PANELS = [
    (5.0, 8.4, 20.4, 24.4), (5.0, 8.4, 25.2, 29.0), (5.7, 8.5, 10.4, 14.2), (5.7, 8.5, 14.8, 18.4), (5.7, 8.5, 1.4, 8.6),
    (12.6, 14.7, 14.2, 18.4), (15.1, 17.4, 14.2, 18.4),
]
STAR_Z, STAR_R = 33.6, 1.9

NAVE, NAVE_EAVES, RIDGE = 11.5, 26.0, 33.8
AISLE, AISLE_EAVES, AISLE_APEX = 20.2, 13.0, 21.4
EAST, CROSS = -46.2, -31.9
BAYS = 7
TRANSEPT, T_EAVES, T_RIDGE = 30.5, 23.0, 31.0
CHAPEL_BACK, CHAPEL_LOW, CHAPEL_HIGH = -52.9, 14.5, 17.5
SOUTH_CHAPELS, NORTH_CHAPELS = (-29.9, -6.9), (6.9, 28.4)
APSE_Y, APSE_R, APSE_EAVES, APSE_TOP = -53.2, 7.0, 24.0, 29.0
BLOCK = (28.4, 39.5, -52.7, -41.4, 14.0)

TOWER_X, TOWER_Y = -24.55, -55.75
SHAFT, SHAFT_TOP = 3.1, 40.0
BELFRY, BELFRY_TOP = 2.85, 56.0
CROWN, CROWN_TOP, CROWN_APEX = 2.6, 62.0, 64.6
DRUM_TOP, SPIRE, FINIAL = 65.5, 77.2, 78.45


def bay_edges():
    step = (BACK - CROSS) / BAYS
    return [CROSS + step * k for k in range(BAYS + 1)]


def bay_centres():
    edges = bay_edges()
    return [(a + b) / 2 for a, b in zip(edges, edges[1:])]


def octagon(x, y, apothem):
    return kit.trace(kit.Polygon(apothem / math.cos(math.pi / 8), 8, start=22.5, x=x, y=y))


def apse_points():
    return [(APSE_R * math.cos(math.radians(180 + 36 * k)), APSE_Y + APSE_R * math.sin(math.radians(180 + 36 * k))) for k in range(6)]


# A pointed (or round) opening in the wall face through (x, y) that looks toward bearing `facing`.
def window(x, y, facing, width, sill, spring, crown, depth=0.8, reveal=WALL, back=VOID):
    with kit.frame(x, y, turn=facing):
        kit.hole(kit.opening(width, sill, spring, crown), depth, reveal, back)


def round_window(x, y, facing, z, r, depth=0.8, reveal=WALL, back=VOID):
    with kit.frame(x, y, turn=facing):
        kit.hole(kit.trace(kit.Polygon(r, 16, y=z)), depth, reveal, back)


def front_outline():
    half = [
        (WING, 0.0), (WING, SIDE_TOP), (SIDE_U + SIDE_HALF, SIDE_TOP), (SIDE_U, SIDE_APEX),
        (SIDE_U - SIDE_HALF, SIDE_TOP), (SIDE_U - SIDE_HALF, TOP), (GABLE_HALF, TOP),
    ]
    return [(-x, z) for x, z in half] + [(0.0, APEX)] + [(x, z) for x, z in half[::-1]]


def front():
    kit.prism(front_outline(), BACK, FRONT, MARBLE, axis="y")
    for x, top in ((INNER, INNER_TOP), (CORNER, CORNER_TOP)):
        for s in (-1, 1):
            kit.prism(octagon(s * x, TURRET_Y, APOTHEM), 0.0, top, MARBLE)


def front_cuts():
    with kit.frame(0.0, FRONT):
        kit.hole(kit.opening(6.0, -0.5, 10.8, 14.4), 1.2, SHADE, SHADE)
        kit.hole(kit.opening(3.4, -0.5, 7.4, 7.4), 1.8, SHADE, VOID)
        for s in (-1, 1):
            kit.hole(kit.opening(4.2, -0.5, 8.0, 10.4, u=s * SIDE_U), 1.0, SHADE, SHADE)
            kit.hole(kit.opening(2.6, -0.5, 5.5, 5.5, u=s * SIDE_U), 1.6, SHADE, VOID)
        kit.hole(kit.trace(kit.Polygon(ROSE_FRAME, 32, y=ROSE_Z)), 0.4, SHADE, SHADE)
        kit.hole(kit.trace(kit.Polygon(ROSE_R, 32, y=ROSE_Z)), 1.0, SHADE, VOID)
    with kit.frame(0.0, TURRET_Y + APOTHEM):
        for s in (-1, 1):
            for x, rows in ((INNER, ((2.0, 8.0), (10.6, 18.0), (20.4, 28.6))), (CORNER, ((2.0, 8.0), (10.6, 18.0)))):
                for low, high in rows:
                    kit.hole(kit.opening(0.6, low, high - 0.3, high, u=s * x), 0.3, SHADE, SHADE)


# A white band in front of the wall from z0 to z1 across the front, broken where gaps (x0, x1) open.
def band(z0, z1, proud, colour, gaps=(), half=WING):
    cuts = sorted([(-half, -half)] + list(gaps) + [(half, half)])
    for (_, a), (b, _) in zip(cuts, cuts[1:]):
        if b - a > 0.05:
            kit.box(a, FRONT - 0.05, z0, b, FRONT + proud, z1, colour)
    for x in (INNER, CORNER):
        top = INNER_TOP if x == INNER else CORNER_TOP
        if z1 <= top:
            for s in (-1, 1):
                kit.prism(octagon(s * x, TURRET_Y, APOTHEM + proud), z0, z1, colour)


def rake(a, b, z, width, proud, y0, colour):
    (x0, z0), (x1, z1) = a, b
    kit.prism([(x0, z0 + z), (x1, z1 + z), (x1, z1 + z - width), (x0, z0 + z - width)], y0, FRONT + proud, colour, axis="y")


def hexagram(x, z, r):
    return [(x + (r if k % 2 == 0 else r / math.sqrt(3)) * math.cos(math.radians(90 + 30 * k)),
             z + (r if k % 2 == 0 else r / math.sqrt(3)) * math.sin(math.radians(90 + 30 * k))) for k in range(12)]


# A portal's gable framing its arch: a triangle to `apex` with the arch cut out, `proud` in front of the wall.
def wimperg(u, half, spring, width, crown, apex, proud):
    arch = kit.opening(width, spring, spring, crown, u=u)[2:][::-1]
    outline = [(u - half, spring)] + arch + [(u + half, spring), (u, apex)]
    kit.prism(outline, FRONT - 0.05, FRONT + proud, MARBLE, axis="y")
    rake((u - half - 0.2, spring - 0.1), (u, apex + 0.3), 0.0, 0.5, proud + 0.15, FRONT + 0.2, GREEN)
    rake((u, apex + 0.3), (u + half + 0.2, spring - 0.1), 0.0, 0.5, proud + 0.15, FRONT + 0.2, GREEN)
    for s in (-1, 1):
        x = u + s * (half + 0.35)
        kit.box(x - 0.35, FRONT - 0.05, 0.0, x + 0.35, FRONT + proud, spring, MARBLE)
        kit.pinnacle(x, FRONT + proud / 2, spring, spring + 1.6, apex + 0.6, 0.7, MARBLE, spikes=False)


def panel(x0, x1, z0, z1):
    with kit.frame(0.0, FRONT):
        kit.surround(kit.opening(x1 - x0, z0, z1, z1, u=(x0 + x1) / 2), 0.3, 0.12, GREEN)


def front_trim():
    portals = [(-3.6, 3.6), (-SIDE_U - 2.6, -SIDE_U + 2.6), (SIDE_U - 2.6, SIDE_U + 2.6)]
    band(0.0, 0.7, 0.12, GREEN, portals)
    band(9.0, 9.4, 0.12, GREEN, [(-5.4, 5.4), (-SIDE_U - 3.9, -SIDE_U + 3.9), (SIDE_U - 3.9, SIDE_U + 3.9)])
    band(9.4, 9.9, 0.45, MARBLE, [(-5.4, 5.4), (-SIDE_U - 3.9, -SIDE_U + 3.9), (SIDE_U - 3.9, SIDE_U + 3.9)])
    band(18.6, 19.0, 0.12, GREEN, [(-5.4, 5.4)])
    band(19.0, 19.6, 0.45, MARBLE)
    band(29.2, 29.6, 0.12, GREEN, half=GABLE_HALF)
    band(29.6, 30.2, 0.45, MARBLE, half=GABLE_HALF)
    for s in (-1, 1):
        rake((0.0, APEX), (s * (GABLE_HALF + 0.4), TOP - 0.35), 0.45, 0.9, 0.45, BACK - 0.3, MARBLE)
        rake((0.0, APEX), (s * GABLE_HALF, TOP), -0.45, 0.6, 0.15, FRONT - 0.05, GREEN)
        for u in (s * (SIDE_U - SIDE_HALF), s * (SIDE_U + SIDE_HALF)):
            rake((s * SIDE_U, SIDE_APEX), (u + (u - s * SIDE_U) * 0.12, SIDE_TOP - 0.3), 0.4, 0.8, 0.4, BACK - 0.3, MARBLE)
            rake((s * SIDE_U, SIDE_APEX), (u, SIDE_TOP), -0.4, 0.5, 0.15, FRONT - 0.05, GREEN)
        kit.box(s * SIDE_U - 0.18, FRONT - 0.05, 20.3, s * SIDE_U + 0.18, FRONT + 0.15, 23.0, GREEN)
        kit.box(s * SIDE_U - 0.8, FRONT - 0.05, 21.9, s * SIDE_U + 0.8, FRONT + 0.15, 22.25, GREEN)
        for x0, x1, z0, z1 in PANELS:
            panel(min(s * x0, s * x1), max(s * x0, s * x1), z0, z1)
        wimperg(s * SIDE_U, 2.55, 8.0, 4.2, 10.4, 13.0, 0.7)
    wimperg(0.0, 4.6, 10.8, 6.0, 14.4, 18.6, 0.9)
    with kit.frame(0.0, FRONT):
        kit.surround(kit.trace(kit.Polygon(ROSE_FRAME, 32, y=ROSE_Z)), 0.35, 0.15, GREEN)
        kit.surround(kit.trace(kit.Polygon(STAR_R + 0.5, 32, y=STAR_Z)), 0.35, 0.15, GREEN)
    kit.prism(hexagram(0.0, STAR_Z, STAR_R), FRONT - 0.05, FRONT + 0.2, STAR, axis="y")
    for x, top, tip in ((INNER, INNER_TOP, INNER_TIP), (CORNER, CORNER_TOP, CORNER_TIP)):
        for s in (-1, 1):
            cx = s * x
            kit.prism(octagon(cx, TURRET_Y, APOTHEM + 0.25), top - 0.5, top, MARBLE)
            kit.needle(cx, TURRET_Y, top, tip, APOTHEM * 0.95, MARBLE, sides=8)
            r = APOTHEM * 0.75
            for dx, dy in ((r, r), (-r, r), (r, -r), (-r, -r)):
                kit.needle(cx + dx, TURRET_Y + dy, top, top + 1.8, 0.3, MARBLE, sides=4)
    y = FRONT - 1.0
    kit.box(-0.6, y - 0.6, APEX - 0.6, 0.6, y + 0.6, APEX + 0.5, MARBLE)
    kit.box(-0.22, y - 0.22, APEX + 0.5, 0.22, y + 0.22, 42.5, MARBLE)
    kit.box(-1.0, y - 0.22, 40.6, 1.0, y + 0.22, 41.05, MARBLE)
    for k in range(3):
        kit.box(-WING - 1.2, BACK, 0.0, WING + 1.2, FRONT + 0.6 * (3 - k) + 0.2, 0.15 * (k + 1), MARBLE)


def church():
    kit.prism([(-NAVE, 0.0), (NAVE, 0.0), (NAVE, NAVE_EAVES), (0.0, RIDGE), (-NAVE, NAVE_EAVES)], EAST, BACK + 0.2, WALL, axis="y",
              edges=[WALL, WALL, ROOF, ROOF, WALL])
    edges = bay_edges()
    for y0, y1 in zip(edges, edges[1:]):
        section = [(y0, 0.0), (y1, 0.0), (y1, AISLE_EAVES), ((y0 + y1) / 2, AISLE_APEX), (y0, AISLE_EAVES)]
        for a, b in ((NAVE - 0.1, AISLE), (-AISLE, -NAVE + 0.1)):
            kit.prism(section, a, b, WALL, axis="x", edges=[WALL, WALL, ROOF, ROOF, WALL])
    rise = (CROSS - EAST) / 2
    section = [(EAST, 0.0), (CROSS, 0.0), (CROSS, T_EAVES), (EAST + rise, T_RIDGE), (EAST, T_EAVES)]
    kit.prism(section, -TRANSEPT, TRANSEPT, WALL, axis="x", edges=[WALL, WALL, ROOF, ROOF, WALL])
    for x0, x1 in (SOUTH_CHAPELS, NORTH_CHAPELS):
        lean = [(CHAPEL_BACK, 0.0), (EAST + 0.1, 0.0), (EAST + 0.1, CHAPEL_HIGH), (CHAPEL_BACK, CHAPEL_LOW)]
        kit.prism(lean, x0, x1, WALL, axis="x", edges=[WALL, WALL, ROOF, WALL])
    x0, x1, y0, y1, top = BLOCK
    kit.box(x0 - 0.1, y0, 0.0, x1, y1, top - 2.5, WALL)
    kit.prism(apse_points() + [(APSE_R, EAST + 0.1), (-APSE_R, EAST + 0.1)], 0.0, APSE_EAVES, WALL)


def church_cuts():
    for y in bay_centres():
        for s in (-1, 1):
            facing = 90.0 if s > 0 else 270.0
            window(s * AISLE, y, facing, 1.9, 6.5, 16.6, 18.6)
            window(s * NAVE, y, facing, 1.8, 22.2, 24.2, 25.4)
    for s in (-1, 1):
        facing = 90.0 if s > 0 else 270.0
        mid = (EAST + CROSS) / 2
        window(s * TRANSEPT, mid, facing, 3.0, 5.0, 17.0, 19.5)
        round_window(s * TRANSEPT, mid, facing, 25.6, 1.3)
        window(s * (AISLE + TRANSEPT) / 2, CROSS, 0.0, 2.0, 5.0, 15.0, 17.0)
    for x0, x1 in (SOUTH_CHAPELS, NORTH_CHAPELS):
        step = (x1 - x0) / 5
        for k in range(5):
            window(x0 + step * (k + 0.5), CHAPEL_BACK, 180.0, 1.4, 4.0, 11.0, 12.6)
    round_window(0.0, EAST, 180.0, 30.6, 0.9)
    points = apse_points()
    for a, b in zip(points, points[1:]):
        mx, my = (a[0] + b[0]) / 2, (a[1] + b[1]) / 2
        window(mx, my, math.degrees(math.atan2(mx, my - APSE_Y)), 1.5, 5.0, 19.5, 21.5)


def church_trim():
    for y in bay_edges()[1:-1]:
        for s in (-1, 1):
            kit.box(min(s * AISLE, s * (AISLE + 0.6)), y - 0.5, 0.0, max(s * AISLE, s * (AISLE + 0.6)), y + 0.5, AISLE_EAVES + 0.3, WALL)
    for s in (-1, 1):
        kit.box(min(s * NAVE, s * (NAVE + 0.5)), EAST, NAVE_EAVES - 0.5, max(s * NAVE, s * (NAVE + 0.5)), BACK, NAVE_EAVES, WALL)
    x0, x1, y0, y1, top = BLOCK
    kit.hip(x0 - 0.1, x1 + 0.3, y0 - 0.3, y1, top - 2.5, 2.5, ROOF)
    points = apse_points()
    apex = (0.0, APSE_Y, APSE_TOP)
    out = [(x * 1.04, APSE_Y + (y - APSE_Y) * 1.04) for x, y in points]
    for a, b in zip(out, out[1:]):
        kit.face([(*a, APSE_EAVES), (*b, APSE_EAVES), apex], ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 - APSE_Y, 1.0), ROOF)
    kit.face([(*p, APSE_EAVES) for p in out], (0, 0, -1), ROOF)
    kit.prism([(-APSE_R * 1.04, APSE_EAVES), (APSE_R * 1.04, APSE_EAVES), (0.0, APSE_TOP)], APSE_Y, EAST + 0.1, ROOF, axis="y")


def tower():
    x, y = TOWER_X, TOWER_Y
    kit.box(x - SHAFT, y - SHAFT, 0.0, x + SHAFT, y + SHAFT, SHAFT_TOP, WALL)
    kit.box(x - BELFRY, y - BELFRY, SHAFT_TOP, x + BELFRY, y + BELFRY, BELFRY_TOP, WALL)
    kit.box(x - CROWN, y - CROWN, BELFRY_TOP, x + CROWN, y + CROWN, CROWN_TOP, WALL)


def tower_cuts():
    x, y = TOWER_X, TOWER_Y
    for turn, (dx, dy) in ((0.0, (0, 1)), (90.0, (1, 0)), (180.0, (0, -1)), (270.0, (-1, 0))):
        with kit.frame(x + dx * BELFRY, y + dy * BELFRY, turn=turn):
            kit.hole(kit.opening(1.6, 44.0, 51.8, 52.6), 0.9, WALL, VOID)
            kit.hole(kit.trace(kit.Polygon(0.6, 12, y=54.4)), 0.5, WALL, VOID)
        with kit.frame(x + dx * CROWN, y + dy * CROWN, turn=turn):
            kit.hole(kit.opening(1.3, 57.6, 60.8, 61.45), 0.8, WALL, VOID)


def tower_trim():
    x, y = TOWER_X, TOWER_Y
    for z, half in ((SHAFT_TOP - 0.2, SHAFT + 0.35), (BELFRY_TOP - 0.2, BELFRY + 0.4), (CROWN_TOP - 0.1, CROWN + 0.25)):
        kit.box(x - half, y - half, z, x + half, y + half, z + 0.7, WALL)
    for z in (12.0, 26.0):
        kit.box(x - SHAFT - 0.15, y - SHAFT - 0.15, z, x + SHAFT + 0.15, y + SHAFT + 0.15, z + 0.3, WALL)
    h = CROWN + 0.25
    kit.gable(x - h, x + h, y - h, y + h, CROWN_TOP + 0.6, CROWN_APEX - CROWN_TOP, WALL, WALL)
    with kit.frame(x, y, turn=90.0):
        kit.gable(-h, h, -h, h, CROWN_TOP + 0.6, CROWN_APEX - CROWN_TOP, WALL, WALL)
    for sx in (-1, 1):
        for sy in (-1, 1):
            kit.pinnacle(x + sx * (h - 0.4), y + sy * (h - 0.4), CROWN_TOP + 0.6, CROWN_TOP + 1.8, CROWN_APEX + 2.0, 0.8, WALL, spikes=False)
    kit.prism(octagon(x, y, 2.0), CROWN_TOP + 0.6, DRUM_TOP, WALL)
    kit.prism(octagon(x, y, 2.3), DRUM_TOP - 0.1, DRUM_TOP + 0.5, WALL)
    kit.needle(x, y, DRUM_TOP + 0.5, SPIRE, 2.25, WALL, sides=8)
    kit.box(x - 0.15, y - 0.15, SPIRE - 0.5, x + 0.15, y + 0.15, FINIAL, WALL)
    kit.box(x - 0.6, y - 0.15, FINIAL - 0.75, x + 0.6, y + 0.15, FINIAL - 0.45, WALL)


with kit.frame(x=AXIS):
    kit.carve(front, front_cuts)
    front_trim()
    kit.carve(church, church_cuts)
    church_trim()
    kit.carve(tower, tower_cuts)
    tower_trim()

kit.finish("santa_croce")
