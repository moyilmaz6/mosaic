import math

from mathutils import Vector

import kit

ROOF, STRUCTURE, GLASS, STONE, DARK, OLD = "travertine", "concrete", "glass", "marble", "anthracite", "travertine"
BLACK, WHITE = DARK, STONE
SEATS = "seats"

# The grandstand ring in the look's frame (OpenStreetMap ways 440558676 and 440558677): its outer wall and the stands' front.
OUTER = [
    (-2.7, -107.0), (17.0, -106.1), (33.3, -102.4), (47.9, -95.1), (59.7, -85.4), (68.8, -73.3), (74.4, -61.1),
    (77.5, -46.9), (79.1, -28.0), (80.5, -2.0), (80.4, 24.0), (79.6, 42.9), (77.2, 57.3), (72.1, 69.8), (63.5, 82.3),
    (52.2, 92.5), (37.9, 100.4), (21.8, 104.8), (2.0, 106.7), (-17.7, 105.7), (-34.0, 101.9), (-48.6, 94.7),
    (-60.4, 85.0), (-69.6, 72.9), (-75.2, 60.6), (-78.2, 46.4), (-79.8, 27.5), (-81.1, 1.6), (-80.9, -24.4),
    (-80.2, -43.3), (-77.8, -57.7), (-72.7, -70.2), (-64.1, -82.7), (-52.7, -92.9), (-38.5, -100.8), (-22.4, -105.2),
]
INNER = [
    (-1.7, -65.1), (11.3, -64.4), (19.1, -62.6), (25.0, -59.7), (29.3, -56.2), (32.7, -51.7), (34.5, -47.8),
    (36.0, -40.7), (37.3, -25.1), (38.6, -0.9), (38.5, 23.1), (37.9, 38.6), (36.7, 45.8), (35.0, 49.8), (31.8, 54.4),
    (27.7, 58.1), (22.0, 61.3), (14.2, 63.4), (1.1, 64.7), (-11.9, 64.0), (-19.8, 62.2), (-25.7, 59.3), (-30.0, 55.8),
    (-33.4, 51.3), (-35.2, 47.3), (-36.7, 40.3), (-38.0, 24.8), (-39.2, 0.6), (-39.1, -23.5), (-38.5, -39.0),
    (-37.3, -46.1), (-35.6, -50.2), (-32.4, -54.8), (-28.3, -58.5), (-22.6, -61.7), (-14.8, -63.8),
]
# The Eski Açık stand of 1947 beyond the +y end (OpenStreetMap way 489743779): an annulus round its centre, its radii and its bearings.
OLD_C, OLD_R, OLD_A = (-2.0, 82.6), (55.7, 68.2), (-46.3, 47.6)
TOWER, TOWER_TOP, TOWER_SPAN = 12.0, 16.0, 11.0
OLD_SECTION = [
    (-1.2, 0.0, GLASS),
    (-1.2, 3.4, OLD),
    (0.0, 3.4, OLD),
    (0.0, 5.2, OLD),
    (-0.8, 5.2, OLD),
    (-0.8, 4.6, OLD),
    (-4.5, 4.6, OLD),
    (-4.5, 5.3, OLD),
    (-7.5, 5.3, OLD),
    (-7.5, 6.0, OLD),
    (-10.5, 6.0, OLD),
    (-10.5, 6.7, OLD),
    (-12.5, 6.7, OLD),
    (-12.5, 0.0),
]
RAYS = 288
MOSAIC = 3
PILLOWS = 48

# Heights at the middle of a long side; the ring dips at the corners and toward the Bosphorus (+y).
PIER_TOP, BEAM, EDGE_LOW, EDGE_TOP, ROOF_TOP, ROOF_IN = 14.0, 15.4, 21.6, 23.4, 27.8, 28.8
CORNER_DIP, EAST_DIP, WEST_DIP = 0.14, 0.24, 0.06
BULGE = 1.4
RECESS, UPPER_BACK = 2.0, 3.2
PIERS, PIER_W = 96, 4.0
POSTS, POST_R = 48, 0.45
OPEN_F = 0.3

# The stands from the upper tier's back down to the pitch: (fraction of the way from the front to the outer wall, offset, z, lifts with the ring, colour).
STANDS = [
    (0.86, 0.0, 22.6, True, DARK),
    (0.86, 0.0, 22.0, True, SEATS),
    (0.66, 0.0, 18.6, True, SEATS + "_"),
    (0.47, 0.0, 15.2, False, STRUCTURE),
    (0.47, 0.0, 14.6, False, STRUCTURE),
    (0.44, 0.0, 14.6, False, GLASS),
    (0.44, 0.0, 12.0, False, STRUCTURE),
    (0.42, 0.0, 12.0, False, STRUCTURE),
    (0.42, 0.0, 11.4, False, WHITE),
    (0.02, 0.0, 1.4, False, STRUCTURE),
    (0.0, 0.0, 1.4, False, STRUCTURE),
    (0.0, 0.0, 0.0, False, None),
]


def directions():
    return [(math.sin(2 * math.pi * j / RAYS), math.cos(2 * math.pi * j / RAYS)) for j in range(RAYS)]


# Distance from the origin to a polygon along (dx, dy).
def hit(polygon, dx, dy):
    best = math.inf
    for (ax, ay), (bx, by) in zip(polygon, polygon[1:] + polygon[:1]):
        ex, ey = bx - ax, by - ay
        det = -dx * ey + dy * ex
        if abs(det) < 1e-12:
            continue
        t = (-ax * ey + ay * ex) / det
        s = (dx * ay - dy * ax) / det
        if t > 0 and 0 <= s <= 1:
            best = min(best, t)
    return best


def smoothed(r):
    return [0.25 * r[j - 1] + 0.5 * r[j] + 0.25 * r[(j + 1) % RAYS] for j in range(RAYS)]


DIRS = directions()
R_OUT = smoothed([hit(OUTER, dx, dy) for dx, dy in DIRS])
R_IN = smoothed([hit(INNER, dx, dy) for dx, dy in DIRS])


# How high the ring stands along ray j, 1 at the middle of a long side.
def lift(j):
    dx, dy = DIRS[j]
    return 1.0 - CORNER_DIP * (2 * dx * dy) ** 2 - EAST_DIP * max(0.0, dy) ** 4 - WEST_DIP * max(0.0, -dy) ** 4


def scaled(z, j):
    return BEAM + (z - BEAM) * lift(j) if z > BEAM else z


def bulge(j, f):
    phase = (j * PILLOWS / RAYS) % 1.0
    reach = math.sin(math.pi * min(1.0, max(0.0, (1.0 - f) / (1.0 - OPEN_F))))
    return BULGE * math.sin(math.pi * phase) ** 2 * reach ** 0.5


def roof_z(j, f):
    rise = (ROOF_TOP - EDGE_TOP) * min(1.0, (1.0 - f) / 0.35) + (ROOF_IN - ROOF_TOP) * max(0.0, (0.65 - f) / (0.65 - OPEN_F))
    return scaled(EDGE_TOP + rise, j) + bulge(j, f)


def point(j, f, d, z):
    dx, dy = DIRS[j]
    r = R_IN[j] + (R_OUT[j] - R_IN[j]) * f + d
    return Vector((dx * r, dy * r, z))


# The ring's section, walked from the outer wall's foot up over the roof and down the stands: (f, d, z of ray j, colour).
def section():
    roof = [(f, 0.0, (lambda f: lambda j: roof_z(j, f))(f), ROOF) for f in (0.94, 0.86, 0.77, 0.67, 0.56, 0.45, 0.36)]
    rows = [
        (1.0, -RECESS, lambda j: 0.0, GLASS),
        (1.0, -RECESS, lambda j: scaled(PIER_TOP, j), STONE),
        (1.0, 0.0, lambda j: scaled(PIER_TOP, j), STONE),
        (1.0, 0.0, lambda j: scaled(BEAM, j), STONE),
        (1.0, -UPPER_BACK, lambda j: scaled(BEAM, j), DARK),
        (1.0, -UPPER_BACK, lambda j: scaled(EDGE_LOW, j), DARK),
        (1.0, 0.0, lambda j: scaled(EDGE_LOW, j), DARK),
        (1.0, 0.0, lambda j: scaled(EDGE_TOP, j), ROOF),
        *roof,
        (OPEN_F, 0.0, lambda j: scaled(ROOF_IN, j), STONE),
        (OPEN_F, 0.0, lambda j: scaled(ROOF_IN - 1.6, j), ROOF),
        (0.86, 0.0, lambda j: scaled(ROOF_IN - 5.2, j), DARK),
    ]
    rows += [(f, d, (lambda z, up: lambda j: scaled(z, j) if up else z)(z, up), c) for f, d, z, up, c in STANDS]
    return rows


# The upper tier's black and white mosaic as a coarse checker of blocks between the aisles.
def seat(colour, j):
    if not colour.startswith(SEATS):
        return colour
    return BLACK if (j // MOSAIC + colour.count("_")) % 2 else WHITE


# Faces between consecutive section points round every ray; colour i paints the band from point i.
def body():
    rows = section()
    grid = [[point(j, f, d, z(j)) for j in range(RAYS)] for f, d, z, _ in rows]
    with kit.welded():
        for i in range(len(rows) - 1):
            lo, hi = grid[i], grid[i + 1]
            for j in range(RAYS):
                colour = seat(rows[i][3], j)
                k = (j + 1) % RAYS
                a, b = (lo[j] + lo[k]) / 2, (hi[j] + hi[k]) / 2
                dx, dy = (DIRS[j][0] + DIRS[k][0]) / 2, (DIRS[j][1] + DIRS[k][1]) / 2
                dr, dz = (b - a).x * dx + (b - a).y * dy, b.z - a.z
                kit.face([lo[j], lo[k], hi[k], hi[j]], (dx * dz, dy * dz, -dr), colour, smooth=True)


# The stone piers of the colonnade, standing in the recess of the outer wall.
def piers():
    outline = kit.Loop(OUTER)
    for k in range(PIERS):
        u = (k + 0.5) * outline.length / PIERS
        p, n = outline.at(u)
        j = round(math.degrees(math.atan2(p.x, p.y)) % 360.0 / 360.0 * RAYS) % RAYS
        top = scaled(PIER_TOP, j)
        with kit.frame(p.x, p.y, turn=math.degrees(math.atan2(n.x, n.y))):
            kit.box(-PIER_W / 2, -RECESS - 0.2, 0.0, PIER_W / 2, 0.0, top, STONE)


# The slim steel columns of the open upper concourse, carrying the roof's edge.
def posts():
    outline = kit.Loop(OUTER)
    for k in range(POSTS):
        u = (k + 0.5) * outline.length / POSTS
        x, y = outline.point(u, -1.0)
        j = round(math.degrees(math.atan2(x, y)) % 360.0 / 360.0 * RAYS) % RAYS
        kit.cylinder(POST_R, BEAM - 0.1, scaled(EDGE_LOW, j) + 0.1, ROOF, x, y, segments=8)


# The old stand: a low curved terrace over its glazed ground storey, closed at each end by a stone tower.
def eski_acik():
    cx, cy = OLD_C
    r0, r1 = OLD_R
    a0, a1 = OLD_A
    kit.sweep(kit.Arc(r1, a0 + TOWER_SPAN - 1.0, a1 - TOWER_SPAN + 1.0, cx, cy), OLD_SECTION, OLD)
    for a in (a0 + TOWER_SPAN / 2, a1 - TOWER_SPAN / 2):
        b = math.radians(a)
        r = (r0 + r1) / 2
        with kit.frame(cx + r * math.sin(b), cy + r * math.cos(b), turn=a):
            kit.box(-TOWER / 2, -(r1 - r0) / 2, 0.0, TOWER / 2, (r1 - r0) / 2, TOWER_TOP, OLD)
            kit.box(-TOWER / 2 - 0.3, -(r1 - r0) / 2 - 0.3, TOWER_TOP, TOWER / 2 + 0.3, (r1 - r0) / 2 + 0.3, TOWER_TOP + 0.6, OLD)


body()
eski_acik()
piers()
posts()
kit.finish("besiktas_stadium")
