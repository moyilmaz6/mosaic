import math

import kit

MARBLE, SHADE, GREEN, STONE, ROOF, GLASS, PINK = "marble", "marble_shade", "verde_dark", "brick", "tile", "glass", "rose"

AXIS = 4.05
HALF = 16.5
EAST, WEST = AXIS - HALF, AXIS + HALF
FRONT = 52.1
SCREEN = 1.6
BACK = FRONT - SCREEN

AISLE_EAVES = 16.0
NAVE = 7.5
NAVE_FOOT = 19.5
NAVE_EAVES = 23.0
RIDGE = 28.5
CROSSING = -14.4
BAYS = (15.0, 14.3, 13.6, 12.9, 12.2)

LOWER = 10.7
ENTABLATURE = 12.7
ATTIC = 16.4
UPPER = 7.5
UPPER_TOP = 24.4
CORNICE = 26.4
APEX = 30.6

T_EAST, T_WEST = -28.0, 24.3
T_NORTH, T_SOUTH = -35.7, CROSSING
T_EAVES, T_RIDGE = 23.0, 28.0

CHOIR_E, CHOIR_W, CHOIR_N = -4.4, 12.2, -51.2
CHOIR_EAVES, CHOIR_APEX = 23.0, 27.5

TOWER = (27.45, -28.1)
TOWER_HALF = 3.3
SHAFT_TOP = 53.0
SPIRE_TOP = 68.0


def faces(x0, y0, x1, y1):
    return [((x0, y1), (x1, y1)), ((x1, y1), (x1, y0)), ((x1, y0), (x0, y0)), ((x0, y0), (x0, y1))]


def circle(r, u, z, sides=24):
    return kit.trace(kit.Polygon(r, sides, x=u, y=z))


def arc(u, z, r, a0, a1, steps):
    return [(u + r * math.cos(a0 + (a1 - a0) * i / steps), z + r * math.sin(a0 + (a1 - a0) * i / steps)) for i in range(steps + 1)]


# In a side frame: the voussoirs over an opening (as kit.opening, round or pointed), `band` wide, standing from y0 to y1.
def voussoirs(width, spring, crown, u, band, y0, y1, colour, steps=5):
    b, h = width / 2, crown - spring
    c = (b * b - h * h) / (2 * b)
    lift = math.sqrt((b - c + band) ** 2 - c * c)
    inner = kit.opening(width, spring - 1.0, spring, crown, u, steps)[2:]
    outer = kit.opening(width + 2 * band, spring - 1.0, spring, spring + lift, u, steps)[2:]
    kit.prism(outer + inner[::-1], y0, y1, colour, axis="y")


def inlay(u, z, size, proud, inner=0.62):
    kit.box(u - size / 2, -0.05, z - size / 2, u + size / 2, proud, z + size / 2, GREEN)
    s = size * inner / 2
    kit.box(u - s, -0.05, z - s, u + s, proud + 0.04, z + s, MARBLE)


def bay_lines():
    scale = (BACK - CROSSING) / sum(BAYS)
    edges = [BACK]
    for bay in BAYS:
        edges.append(edges[-1] - bay * scale)
    return edges


def nave_section():
    points = [(-HALF, 0.0), (HALF, 0.0), (HALF, AISLE_EAVES), (NAVE, NAVE_FOOT), (NAVE, NAVE_EAVES), (0.0, RIDGE), (-NAVE, NAVE_EAVES), (-NAVE, NAVE_FOOT), (-HALF, AISLE_EAVES)]
    return [(AXIS + u, z) for u, z in points], [STONE, STONE, ROOF, STONE, ROOF, ROOF, STONE, ROOF, STONE]


def body():
    points, edges = nave_section()
    kit.prism(points, CROSSING, BACK + 0.1, STONE, axis="y", edges=edges)
    mid = (T_NORTH + T_SOUTH) / 2
    kit.prism([(T_NORTH, 0.0), (T_SOUTH, 0.0), (T_SOUTH, T_EAVES), (mid, T_RIDGE), (T_NORTH, T_EAVES)], T_EAST, T_WEST, STONE, axis="x", edges=[STONE, STONE, ROOF, ROOF, STONE])
    kit.box(CHOIR_E, CHOIR_N, 0.0, CHOIR_W, T_NORTH + 0.1, CHOIR_EAVES, STONE)
    rise = CHOIR_APEX - CHOIR_EAVES
    reach = T_NORTH + (CHOIR_APEX - T_EAVES) * (mid - T_NORTH) / (T_RIDGE - T_EAVES)
    kit.gable(CHOIR_E, CHOIR_W, CHOIR_N, reach, CHOIR_EAVES, rise, STONE, ROOF)


def body_cuts():
    edges = bay_lines()
    centres = [(a + b) / 2 for a, b in zip(edges, edges[1:])]
    for y in centres:
        for a, b in (((EAST, y - 1.0), (EAST, y + 1.0)), ((WEST, y + 1.0), (WEST, y - 1.0))):
            with kit.side(a, b) as length:
                kit.hole(kit.opening(2.3, 6.5, 12.2, 14.3, u=length / 2), 0.8, STONE, GLASS)
        for a, b in (((AXIS - NAVE, y - 1.0), (AXIS - NAVE, y + 1.0)), ((AXIS + NAVE, y + 1.0), (AXIS + NAVE, y - 1.0))):
            with kit.side(a, b) as length:
                kit.hole(circle(0.95, length / 2, (NAVE_FOOT + NAVE_EAVES) / 2, 16), 0.7, STONE, GLASS)
    with kit.side((T_EAST, T_SOUTH), (EAST, T_SOUTH)) as length:
        kit.hole(kit.opening(2.4, 8.0, 16.5, 19.2, u=length / 2), 0.8, STONE, GLASS)
    with kit.side((T_EAST, T_NORTH), (T_EAST, T_SOUTH)) as length:
        kit.hole(circle(2.1, length / 2, 17.8), 0.9, STONE, GLASS)
        kit.hole(kit.opening(2.0, 4.5, 11.5, 13.8, u=length / 2), 0.8, STONE, GLASS)
    with kit.side((CHOIR_W, CHOIR_N), (CHOIR_E, CHOIR_N)) as length:
        m = length / 2
        for du, spring, crown in ((-2.4, 15.0, 17.0), (0.0, 16.2, 18.4), (2.4, 15.0, 17.0)):
            kit.hole(kit.opening(1.7, 3.0, spring, crown, u=m + du), 0.9, STONE, GLASS)
        for du, z in ((-1.9, 19.0), (1.9, 19.0), (0.0, 20.6)):
            kit.hole(circle(0.6, m + du, z, 16), 0.7, STONE, GLASS)


def flank_trim():
    edges = bay_lines()
    for x, s in ((EAST, -1), (WEST, 1)):
        for y in edges[1:-1]:
            kit.box(min(x, x + s * 1.1), y - 0.6, 0.0, max(x, x + s * 1.1), y + 0.6, AISLE_EAVES - 1.6, STONE)
        kit.box(min(x, x + s * 0.45), CROSSING, AISLE_EAVES - 0.7, max(x, x + s * 0.45), BACK, AISLE_EAVES, STONE)
    for x, s in ((AXIS - NAVE, -1), (AXIS + NAVE, 1)):
        kit.box(min(x, x + s * 0.35), CROSSING, NAVE_EAVES - 0.6, max(x, x + s * 0.35), BACK, NAVE_EAVES, STONE)
    kit.box(T_EAST - 0.4, T_NORTH - 0.4, T_EAVES - 0.6, T_WEST, T_SOUTH + 0.4, T_EAVES, STONE)
    kit.box(CHOIR_E - 0.4, CHOIR_N - 0.4, CHOIR_EAVES - 0.6, CHOIR_W + 0.4, T_NORTH, CHOIR_EAVES, STONE)
    for x, y in ((CHOIR_E, CHOIR_N), (CHOIR_W, CHOIR_N)):
        kit.pinnacle(x, y, 0.0, CHOIR_APEX - 1.0, CHOIR_APEX + 2.6, 2.2, STONE, spikes=False)
    for y in (T_NORTH, T_SOUTH):
        kit.pinnacle(T_EAST, y, 0.0, T_EAVES + 2.6, T_RIDGE + 1.6, 2.2, STONE, spikes=False)


def chapels():
    kit.prism([(-46.6, 0.0), (T_NORTH + 0.1, 0.0), (T_NORTH + 0.1, 17.6), (-46.6, 14.6)], -18.3, CHOIR_E, STONE, axis="x", edges=[STONE, STONE, ROOF, STONE])
    kit.prism([(-39.4, 0.0), (T_NORTH + 0.1, 0.0), (T_NORTH + 0.1, 16.2), (-39.4, 14.6)], CHOIR_W, 25.9, STONE, axis="x", edges=[STONE, STONE, ROOF, STONE])
    for x in (-18.3, -11.35, CHOIR_E):
        kit.box(x - 0.6, -47.2, 0.0, x + 0.6, -45.6, 15.0, STONE)
        kit.needle(x, -46.4, 15.0, 17.6, 1.1, ROOF, sides=4)
    with kit.side((CHOIR_E, -46.6), (-18.3, -46.6)) as length:
        for u in (length / 4, 3 * length / 4):
            kit.prism(kit.opening(2.2, 6.0, 9.5, 11.6, u=u), -0.6, 0.06, GLASS, axis="y")
    kit.box(WEST - 0.1, -24.8, 0.0, 31.0, -7.4, 19.0, STONE)
    kit.hip(WEST - 0.4, 31.3, -25.0, -7.1, 19.0, 3.2, ROOF)


def facade():
    with kit.frame(AXIS, FRONT):
        kit.box(-HALF, -SCREEN, 0.0, HALF, 0.0, ATTIC, MARBLE)
        kit.box(-HALF, 0.0, 0.0, HALF, 0.3, 0.9, MARBLE)
        kit.box(-UPPER, -SCREEN, ATTIC, UPPER, 0.0, CORNICE, MARBLE)


def facade_cuts():
    with kit.frame(AXIS, FRONT):
        for s in (-1, 1):
            for u in (5.3, 10.45, 12.85):
                kit.hole(kit.opening(1.9, 1.3, 3.5, 4.45, u=s * u), 0.6, SHADE, SHADE)
                kit.hole(kit.opening(1.9, 5.4, 8.85, 9.8, u=s * u), 0.2, SHADE, SHADE)
            kit.hole(kit.opening(2.0, 0.0, 4.3, 4.3, u=s * 7.8), 0.9, SHADE, GREEN)
            kit.hole(kit.opening(2.2, 4.9, 6.0, 7.3, u=s * 7.8), 0.25, SHADE, SHADE)
            kit.hole(kit.opening(1.9, 7.9, 8.85, 9.8, u=s * 7.8), 0.2, SHADE, SHADE)
        kit.hole(kit.opening(4.6, 0.0, 7.5, 9.8), 0.8, MARBLE, SHADE)
        kit.hole(kit.opening(3.4, 0.0, 6.0, 6.0), 1.4, SHADE, GREEN)
        kit.hole(circle(2.3, 0.0, 18.9, 32), 1.0, SHADE, GLASS)


def lower_order():
    with kit.frame(AXIS, FRONT):
        for s in (-1, 1):
            x0, x1 = sorted((s * 15.2, s * (HALF + 0.1)))
            kit.box(x0, -0.05, 0.0, x1, 0.4, ATTIC, MARBLE)
            for k in range(16):
                z = 0.9 + k * 0.97
                kit.box(x0 - 0.02, -0.05, z, x1 + 0.02, 0.43, z + 0.45, GREEN)
            for u in (s * 14.55, s * 3.55):
                kit.box(u - 0.75, -0.05, 0.0, u + 0.75, 1.0, 1.6, MARBLE)
                kit.cylinder(0.48, 1.6, LOWER - 0.75, GREEN, u, 0.45, segments=12)
                kit.lathe([(0.48, LOWER - 0.75), (0.72, LOWER - 0.15), (0.72, LOWER)], MARBLE, u, 0.45, segments=12)
                kit.box(u - 0.85, -0.05, LOWER, u + 0.85, 1.2, ENTABLATURE, MARBLE)
            for u in (5.3, 10.45, 12.85):
                voussoirs(1.9, 3.5, 4.45, s * u, 0.25, -0.05, 0.12, GREEN)
                voussoirs(1.9, 8.85, 9.8, s * u, 0.25, -0.05, 0.12, GREEN)
            voussoirs(2.2, 6.0, 7.3, s * 7.8, 0.3, -0.05, 0.14, GREEN)
            voussoirs(1.9, 8.85, 9.8, s * 7.8, 0.25, -0.05, 0.12, GREEN)
            for u in (6.55, 9.15, 11.65):
                kit.box(s * u - 0.16, -0.05, 5.3, s * u + 0.16, 0.1, 8.85, GREEN)
            for u0, u1 in ((4.1, 6.4), (9.2, 15.2)):
                a, b = sorted((s * u0, s * u1))
                kit.box(a, -0.05, 4.95, b, 0.15, 5.25, GREEN)
            for u in (-1.12, 1.12):
                kit.box(s * 7.8 + u - 0.12, -0.05, 0.0, s * 7.8 + u + 0.12, 0.08, 4.3, GREEN)
            a, b = sorted((s * 2.35, s * 2.95))
            kit.box(a, -0.05, 0.0, b, 0.35, 7.5, PINK)
        voussoirs(4.6, 7.5, 9.8, 0.0, 0.65, -0.05, 0.35, PINK, steps=8)
        kit.box(-HALF - 0.1, -0.05, LOWER, HALF + 0.1, 0.45, 11.5, MARBLE)
        kit.box(-HALF - 0.1, -0.05, 11.5, HALF + 0.1, 0.35, 12.2, MARBLE)
        kit.box(-HALF + 1.2, -0.05, 11.7, HALF - 1.2, 0.38, 11.95, GREEN)
        kit.box(-HALF - 0.3, -0.05, 12.2, HALF + 0.3, 0.75, ENTABLATURE, MARBLE)


def attic():
    with kit.frame(AXIS, FRONT):
        for k in range(15):
            inlay(-13.2 + k * 1.886, 14.5, 1.3, 0.08)
        kit.box(-HALF - 0.2, -0.05, ATTIC - 0.45, HALF + 0.2, 0.55, ATTIC, MARBLE)


def upper_order():
    with kit.frame(AXIS, FRONT):
        kit.box(-UPPER - 0.1, -0.05, ATTIC, UPPER + 0.1, 0.3, ATTIC + 0.5, MARBLE)
        for u in (-7.0, -3.25, 3.25, 7.0):
            kit.box(u - 0.45, -0.05, ATTIC + 0.5, u + 0.45, 0.22, UPPER_TOP, GREEN)
            kit.box(u - 0.2, -0.05, ATTIC + 0.5, u + 0.2, 0.28, UPPER_TOP, MARBLE)
        for s in (-1, 1):
            for u in (4.45, 5.85):
                for z in (18.3, 20.6, 22.9):
                    inlay(s * u, z, 1.05, 0.06)
        for u in (-2.2, 0.0, 2.2):
            inlay(u, 22.95, 1.0, 0.06)
        kit.surround(circle(2.3, 0.0, 18.9, 32), 0.55, 0.3, MARBLE)
        kit.surround(circle(2.85, 0.0, 18.9, 32), 0.18, 0.2, GREEN)
        kit.box(-UPPER - 0.2, -0.05, UPPER_TOP, UPPER + 0.2, 0.35, 25.5, MARBLE)
        kit.box(-5.8, -0.05, 24.75, 5.8, 0.38, 25.15, GREEN)
        kit.box(-UPPER - 0.6, -0.05, 25.5, UPPER + 0.6, 0.7, CORNICE, MARBLE)
        kit.pediment(-UPPER - 0.6, UPPER + 0.6, -SCREEN, 0.7, CORNICE, APEX - CORNICE, MARBLE, MARBLE, SHADE, depth=0.5, frame=0.7)
        kit.surround(circle(0.95, 0.0, 28.0, 20), 0.3, 0.32, GREEN, back=0.15)


def scroll(s):
    steps = 10
    cove = [(7.5 + 6.5 * i / steps, 18.2 + 5.1 * (1 - i / steps) ** 2) for i in range(steps + 1)]
    curl = arc(14.0, 17.3, 0.9, math.pi / 2, 0.0, 5)
    outline = [(UPPER - 0.1, ATTIC), (14.9, ATTIC)] + curl[::-1] + cove[::-1][1:]
    outline = [(s * u, z) for u, z in outline]
    kit.prism(outline, -SCREEN, 0.25, GREEN, axis="y")
    kit.prism(kit.offset(outline, -0.35), -0.05, 0.31, MARBLE, axis="y")
    kit.surround(circle(1.05, s * 9.6, 18.4, 24), 0.28, 0.36, GREEN)
    kit.prism(circle(0.4, s * 9.6, 18.4, 12), -0.05, 0.36, GREEN, axis="y")
    kit.surround(circle(0.42, s * 14.0, 17.3, 12), 0.2, 0.36, GREEN)


def scrolls():
    with kit.frame(AXIS, FRONT):
        for s in (-1, 1):
            scroll(s)


def tower():
    x, y = TOWER
    h = TOWER_HALF
    kit.box(x - h, y - h, 0.0, x + h, y + h, SHAFT_TOP, STONE)


def tower_cuts():
    x, y = TOWER
    h = TOWER_HALF
    stages = (
        ((0.0,), 1.1, 26.5, 29.0, 30.3),
        ((-0.8, 0.8), 0.95, 33.5, 36.0, 37.2),
        ((-1.6, 0.0, 1.6), 0.95, 40.0, 42.8, 44.0),
        ((-1.6, 0.0, 1.6), 1.05, 46.2, 49.6, 50.9),
    )
    for a, b in faces(x - h, y - h, x + h, y + h):
        with kit.side(a, b) as length:
            for us, width, sill, spring, crown in stages:
                for u in us:
                    kit.hole(kit.opening(width, sill, spring, crown, u=length / 2 + u), 0.9, STONE, GLASS)


def tower_trim():
    x, y = TOWER
    h = TOWER_HALF
    for z in (24.0, 31.5, 38.5, 45.2):
        kit.box(x - h - 0.3, y - h - 0.3, z, x + h + 0.3, y + h + 0.3, z + 0.55, STONE)
    kit.box(x - h - 0.45, y - h - 0.45, SHAFT_TOP - 0.9, x + h + 0.45, y + h + 0.45, SHAFT_TOP, STONE)
    kit.needle(x, y, SHAFT_TOP, SPIRE_TOP, (h + 0.1) * math.sqrt(2), ROOF, sides=4)
    for a, b in faces(x - h, y - h, x + h, y + h):
        with kit.side(a, b) as length:
            kit.prism([(length / 2 - 1.3, SHAFT_TOP), (length / 2 + 1.3, SHAFT_TOP), (length / 2, SHAFT_TOP + 3.4)], -2.6, 0.1, STONE, axis="y", edges=[STONE, ROOF, ROOF])


kit.carve(body, body_cuts)
flank_trim()
chapels()
kit.carve(facade, facade_cuts)
lower_order()
attic()
upper_order()
scrolls()
kit.carve(tower, tower_cuts)
tower_trim()

kit.finish("santa_maria_novella")
