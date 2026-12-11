import kit

STONE, SHADE, BRICK, VOID, LEAD, GILT = "travertine", "travertine_shade", "brick_red", "void", "lead", "gilt"

# The outline from OpenStreetMap way 24234971 in the frame turned 124.4: arm A along y, arm B along x, the corner at (+x, -y).
OUT = [
    (29.3, 77.3), (59.5, 77.3), (59.5, -6.9), (60.5, -55.6), (61.9, -55.6), (61.9, -72.3), (1.8, -72.3), (1.8, -77.0),
    (-55.6, -77.0), (-55.6, -63.3), (-60.0, -63.3), (-60.0, -44.2), (34.3, -44.2), (34.3, 67.1), (29.3, 67.1),
]

ROW, CLER, CORNICE, RISE = 7.0, 12.4, 0.35, 2.2
GROUND, UPPER, BAND, COURSE = 7.0, 12.4, 0.4, 1.35
BAY = 4.7

# Plan boxes (x0, x1, y0, y1). The streets run between the shop rows; the gates are those in OpenStreetMap.
STREET_A = (40.0, 49.0, -51.0, 67.1)
STREET_B = (-49.0, 40.0, -60.0, -51.0)
FISH = (-60.0, -49.0, -63.3, -44.2)
HASEKI = (29.3, 59.5, 67.1, 77.3)
CORNER = (40.0, 61.9, -72.3, -51.0)
CROSS = (33.7, 60.1, -10.6, -1.8)
# Where the pavilions stand the rows' body is cut away, out past the outline on their outer sides.
CLEARS = ((-61.0, -49.0, -64.3, -43.2), (28.3, 60.5, 67.1, 78.3), (40.0, 62.9, -73.3, -51.0), (32.7, 61.1, -10.6, -1.8))
ROWS_A = ((34.3, 40.0), (49.0, 54.25), (54.25, 59.5))
ROWS_B = ((-77.0, -68.5), (-68.5, -60.0))


def sides(box):
    x0, x1, y0, y1 = box
    corners = [(x0, y1), (x1, y1), (x1, y0), (x0, y0)]
    return list(zip(corners, corners[1:] + corners[:1]))


def rect(box, grow=0.0):
    x0, x1, y0, y1 = box
    return [(x0 - grow, y0 - grow), (x1 + grow, y0 - grow), (x1 + grow, y1 + grow), (x0 - grow, y1 + grow)]


def inside(p, box, margin=0.0):
    x0, x1, y0, y1 = box
    return x0 - margin <= p[0] <= x1 + margin and y0 - margin <= p[1] <= y1 + margin


def length(a, b):
    return ((b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2) ** 0.5


def along(a, b, u):
    t = u / length(a, b)
    return a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])


def bays(a, b, pitch, clear=(), margin=0.5):
    count = max(1, round(length(a, b) / pitch))
    us = [length(a, b) * (k + 0.5) / count for k in range(count)]
    return [u for u in us if not any(inside(along(a, b, u), box, margin) for box in clear)]


# A solid on plan points from z0 to z1 in courses of brick parted by stone bands, closed below so a boolean can cut it.
def banded(points, z0, z1):
    rings, z = [], z0
    while z1 - z > 0.6:
        rings += [(z, points, STONE), (z + BAND, points, BRICK)]
        z += BAND + COURSE
    rings.append((z1, points))
    kit.loft(rings, BRICK, cap=BRICK, smooth=False, base=STONE)


# A lead dome of radius r on a low octagonal drum from z, with a gilt finial.
def domed(x, y, z, r, rise, drum, finial=0.0, segments=16):
    kit.prism(kit.trace(kit.Polygon(r * 1.08, 8, start=22.5, x=x, y=y)), z, z + drum, LEAD)
    kit.dome(r, z + drum, rise, LEAD, x, y, segments=segments, steps=5)
    if finial:
        top = z + drum + rise
        kit.lathe([(0.16, top - 0.1), (0.2, top + 0.3 * finial), (0.08, top + 0.55 * finial), (0.0, top + finial)], GILT, x, y, segments=6)


def chimney(x, y, z, height=1.6):
    kit.box(x - 0.4, y - 0.4, z, x + 0.4, y + 0.4, z + height, STONE)
    kit.box(x - 0.55, y - 0.55, z + height, x + 0.55, y + 0.55, z + height + 0.25, LEAD)


def body():
    kit.prism(OUT, 0.0, ROW, STONE, cap=LEAD)


def body_cuts():
    clear = (FISH, HASEKI, CORNER, CROSS)
    for a, b in zip(OUT, OUT[1:] + OUT[:1]):
        if length(a, b) < 3.0:
            continue
        with kit.side(a, b):
            for u in bays(a, b, BAY, clear, 1.0):
                kit.hole(kit.opening(2.9, 0.0, 3.1, 4.55, u=u), 0.7, SHADE, VOID)
                kit.hole(kit.opening(1.0, 5.3, 6.3, 6.3, u=u), 0.35, SHADE, VOID)
    for x0, x1, y0, y1 in CLEARS:
        kit.box(x0, y0, -1.0, x1, y1, ROW + 1.0, SHADE)


def streets():
    for box in (STREET_A, STREET_B):
        banded(rect(box), ROW - 0.05, CLER)


def street_cuts():
    for box in (STREET_A, STREET_B):
        for a, b in sides(box):
            if length(a, b) < 20.0:
                continue
            with kit.side(a, b):
                for u in bays(a, b, BAY, (CORNER, HASEKI, FISH, CROSS), 1.5):
                    kit.hole(kit.opening(1.0, 10.2, 11.5, 11.5, u=u), 0.4, SHADE, VOID)


def street_roofs():
    for box in (STREET_A, STREET_B):
        kit.prism(rect(box, CORNICE), CLER, CLER + 0.3, STONE)
        x0, x1, y0, y1 = box
        kit.hip(x0 - CORNICE, x1 + CORNICE, y0 - CORNICE, y1 + CORNICE, CLER + 0.3, RISE, LEAD)


def row_roofs():
    y0, y1 = STREET_A[2], STREET_A[3]
    count = round((y1 - y0) / BAY)
    for k in range(count):
        y = y0 + (y1 - y0) * (k + 0.5) / count
        if inside((47.0, y), CROSS, 1.2):
            continue
        for x0, x1 in ROWS_A:
            domed((x0 + x1) / 2, y, ROW, 2.05, 1.75, 0.55, finial=0.8)
        if k % 3 == 1:
            chimney(39.4, y + BAY / 2, ROW)
            chimney(49.6, y + BAY / 2, ROW)
    x0, x1 = FISH[1], STREET_B[1]
    count = round((x1 - x0) / BAY)
    for k in range(count):
        x = x0 + (x1 - x0) * (k + 0.5) / count
        for r0, r1 in ROWS_B:
            if x < OUT[6][0] or r0 > -72.3:
                domed(x, (r0 + r1) / 2, ROW, 2.05, 1.75, 0.55, finial=0.8)
        if k % 3 == 1:
            chimney(x + BAY / 2, -60.6, ROW)
    kit.lean_to(x0, ROWS_A[0][0], -51.0, -44.2, ROW, 1.5, STONE, LEAD, "+y")


def pavilion(box, ground=GROUND):
    kit.prism(rect(box), 0.0, ground + 0.2, STONE)
    banded(rect(box), ground, UPPER)


def windows(a, b, count, sill=8.3, spring=9.6, crown=10.4, width=1.25):
    with kit.side(a, b) as span:
        for k in range(count):
            kit.hole(kit.opening(width, sill, spring, crown, u=span * (k + 0.5) / count), 0.45, SHADE, VOID)


def arches(a, b, us, width, spring, crown, depth=1.3):
    with kit.side(a, b):
        for u in us:
            kit.hole(kit.opening(width, 0.0, spring, crown, u=u), depth, SHADE, VOID)


def fish():
    pavilion(FISH)


def fish_cuts():
    north, _, south, front = sides(FISH)
    span = length(*front)
    arches(*front, [span * (k + 0.5) / 3 for k in range(3)], 4.8, 3.2, 5.6)
    windows(*front, 6)
    windows(*north, 3)
    windows(*south, 3)


def fish_top():
    x0, x1, y0, y1 = FISH
    kit.prism(rect(FISH, 0.5), UPPER, UPPER + 0.55, STONE, cap=LEAD)
    kit.box(x0 - 0.5, y0 - 0.5, 6.9, x1, y1 + 0.5, 7.35, STONE)
    for k in range(3):
        y = y0 + (y1 - y0) * (k + 0.5) / 3
        domed(x0 + 3.9, y, UPPER + 0.55, 2.55, 2.3, 1.1, finial=1.2, segments=24)
    chimney(x1 - 1.5, y0 + 1.5, UPPER + 0.55)


def haseki():
    x0, x1, y0, y1 = HASEKI
    kit.prism(rect(HASEKI), 0.0, 7.1, STONE)
    banded(rect((x0 - 0.7, x1, y0, y1 + 0.7)), 6.9, UPPER)
    kit.box(x0 - 0.7, y0, 6.5, x1, y1 + 0.7, 7.0, STONE)


def haseki_cuts():
    x0, x1, y0, y1 = HASEKI
    end, inner = ((x0, y1), (x1, y1)), ((x0, y0), (x0, y1))
    mid = 44.2 - x0
    arches(*end, [mid], 4.4, 3.0, 5.4, 1.6)
    arches(*end, [mid - 9.0, mid + 9.0, mid - 4.8, mid + 4.8], 3.0, 2.6, 4.1, 0.8)
    windows((x0 - 0.7, y1 + 0.7), (x1, y1 + 0.7), 7, 8.2, 9.6, 10.4, 1.3)
    windows((x0 - 0.7, y0), (x0 - 0.7, y1 + 0.7), 2, 8.2, 9.6, 10.4, 1.3)
    arches(*inner, [5.6], 3.0, 2.6, 4.1, 0.8)


def haseki_top():
    x0, x1, y0, y1 = HASEKI
    kit.prism(rect((x0 - 0.7, x1, y0, y1 + 0.7), 0.4), UPPER, UPPER + 0.4, STONE)
    kit.hip(x0 - 1.1, x1 + 0.4, y0 - 0.4, y1 + 1.1, UPPER + 0.4, 3.0, LEAD)
    for x in (x0 + 8.0, x1 - 8.0):
        chimney(x, (y0 + y1) / 2 + 0.4, UPPER + 2.6, 2.0)
    for k in range(12):
        x = x0 + 0.5 + (x1 - x0 - 1.0) * (k + 0.5) / 12
        kit.box(x - 0.25, y1, 6.0, x + 0.25, y1 + 0.7, 6.9, STONE)


def corner():
    pavilion(CORNER)


def corner_cuts():
    x0, x1, y0, y1 = CORNER
    outer_b, outer_a = ((x1, y0), (x0, y0)), ((x1, y1), (x1, y0))
    arches(*outer_b, [x1 - 44.5], 3.4, 3.6, 5.6, 2.0)
    arches(*outer_a, [y1 + 55.6], 3.0, 3.0, 4.6, 2.0)
    windows(*outer_b, 5)
    windows(*outer_a, 5)


def corner_top():
    x0, x1, y0, y1 = CORNER
    kit.prism(rect(CORNER, 0.4), UPPER, UPPER + 0.4, STONE)
    kit.hip(x0 - 0.4, x1 + 0.4, y0 - 0.4, y1 + 0.4, UPPER + 0.4, 2.4, LEAD)


def cross():
    kit.prism(rect(CROSS), 0.0, ROW + 1.4, STONE, cap=LEAD)


def cross_cuts():
    x0, x1, y0, y1 = CROSS
    for a, b in (((x0, y0), (x0, y1)), ((x1, y1), (x1, y0))):
        with kit.side(a, b) as span:
            kit.hole(kit.opening(3.8, 0.0, 4.6, 6.6, u=span / 2), 1.6, SHADE, VOID)


kit.carve(body, body_cuts)
kit.carve(streets, street_cuts)
street_roofs()
row_roofs()
kit.carve(fish, fish_cuts)
fish_top()
kit.carve(haseki, haseki_cuts)
haseki_top()
kit.carve(corner, corner_cuts)
corner_top()
kit.carve(cross, cross_cuts)

kit.finish("spice_bazaar")
