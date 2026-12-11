import math

import kit

WALL, SHADE, GLASS, ROOF, STEEL = "honey", "honey_shade", "glass", "granite", "steel"

# (height, plan) from the outline's building parts; x across the building (-x the front on Freedom Square), y along it.
PARTS = [
    (65.0, [(-18.7, -8.3), (24.6, -8.7), (24.1, 6.1), (-19.0, 6.9)]),
    (43.0, [(-11.4, -8.4), (-11.0, -29.2), (12.2, -33.0), (14.0, -8.6)]),
    (43.0, [(-11.0, 6.8), (-10.4, 27.7), (12.8, 31.0), (14.5, 6.3)]),
    (47.0, [(-23.3, 39.6), (-13.8, 41.7), (-13.1, 38.7), (6.1, 42.9), (5.7, 44.7), (17.3, 47.2), (19.9, 32.0), (-22.1, 26.0)]),
    (39.0, [(-25.5, 53.0), (-18.7, 56.0), (-22.0, 63.9), (-29.0, 60.7)]),
    (34.0, [(-23.2, 54.0), (-19.4, 40.5), (-23.3, 39.6), (-22.6, 31.4), (-29.3, 29.8), (-32.1, 43.1), (-35.9, 55.3), (-28.2, 59.1), (-25.5, 53.0)]),
    (39.0, [(-28.2, 59.1), (-48.0, 50.0), (-57.9, 70.5), (-47.1, 79.0), (-49.8, 82.9), (-43.7, 87.0), (-39.9, 80.8), (-36.1, 77.1), (-27.9, 61.2), (-29.0, 60.7)]),
    (30.0, [(-36.1, 77.1), (-5.5, 102.2), (-12.2, 111.0), (-42.9, 85.8), (-39.9, 80.8)]),
    (39.0, [(-13.2, 112.2), (-8.4, 116.0), (-5.4, 112.0), (4.3, 121.6), (16.5, 100.9), (27.0, 79.6), (17.5, 75.4), (16.0, 78.8), (9.0, 75.4), (-5.5, 102.2)]),
    (43.0, [(8.8, 66.5), (14.5, 69.1), (11.0, 76.4), (5.6, 73.7)]),
    (39.0, [(11.0, 76.4), (16.0, 78.8), (23.7, 57.2), (28.1, 40.7), (18.7, 38.6), (17.3, 47.2), (14.0, 46.5), (12.1, 55.9), (8.8, 66.5), (14.5, 69.1)]),
    (47.0, [(19.0, -50.2), (22.1, -35.7), (12.2, -33.0), (-19.5, -27.2), (-21.2, -40.5), (-10.4, -43.6), (-9.9, -40.5), (-2.6, -42.5), (-2.5, -41.8), (5.5, -43.2), (5.4, -44.1), (9.6, -44.8), (9.2, -48.2)]),
    (39.0, [(20.3, -43.9), (27.8, -45.6), (22.4, -66.6), (19.4, -75.1), (15.5, -81.3), (10.2, -78.9), (12.1, -74.2), (8.9, -72.9), (16.3, -49.7), (19.0, -50.2)]),
    (43.0, [(8.9, -82.3), (2.5, -79.7), (5.8, -71.6), (12.1, -74.2)]),
    (39.0, [(-24.3, -67.0), (-29.7, -64.2), (-26.5, -56.9), (-20.6, -59.3)]),
    (34.0, [(-17.8, -41.5), (-22.4, -58.5), (-26.5, -56.9), (-29.7, -64.2), (-37.5, -59.7), (-33.2, -44.8), (-30.6, -31.8), (-20.2, -33.0), (-21.2, -40.5)]),
    (39.0, [(-28.2, -64.9), (-33.4, -75.5), (-40.5, -86.6), (-58.9, -72.7), (-53.1, -63.1), (-48.1, -50.6), (-36.0, -55.4), (-37.5, -59.7)]),
    (34.0, [(17.2, -78.6), (27.1, -82.3), (15.5, -104.1), (3.9, -121.3), (-11.2, -109.7), (-6.0, -103.7), (-3.6, -104.9), (10.2, -78.9), (15.5, -81.3)]),
    (39.0, [(-6.0, -103.7), (3.9, -121.3), (-11.2, -109.7)]),
    (8.7, [(-33.3, -92.4), (-27.0, -87.1), (-13.9, -97.7), (-18.7, -103.6)]),
    (20.0, [(13.9, -10.3), (54.6, -9.8), (54.4, 7.8), (14.3, 8.4), (14.5, 6.3), (24.1, 6.1), (24.6, -8.7), (14.0, -8.6)]),
    (17.0, [(13.6, -14.4), (57.3, -14.3), (56.7, 11.5), (14.2, 10.9), (14.3, 8.4), (54.4, 7.8), (54.6, -9.8), (13.9, -10.3)]),
]

# Gate passages through the low range at the west-north-west end: (from, to, plan).
GATES = [
    (6.0, 7.7, [(-33.3, -92.4), (-30.5, -90.0), (-38.4, -83.6), (-40.5, -86.6)]),
    (6.0, 7.7, [(-11.2, -109.7), (-8.8, -107.0), (-16.4, -100.7), (-18.7, -103.6)]),
]

PITCH, STRIP, DEPTH = 3.6, 0.46, 0.6
FIRST, STOREY, CROWN = 1.2, 3.6, 2.6
SPANDREL = (1.3, 0.25)
CORNICE = (1.0, 0.45)

TOWER, FRONT_X = 0, -18.85
ATTICS = (3, 11)
ATTIC = (5.6, 5.2, 4.6, 0.6)
SLITS, SLIT_PITCH, SLIT_HALF = 3, 1.8, 0.55
TOWER_STRIPS = (12.6, 57.2)
TOWER_CROWN = (58.6, 60.9)
TOWER_CORNICE = (62.2, 63.1, 0.7)
TOWER_TOP = 65.0
BALUSTRADE = (1.3, 0.25, 1.9, 0.5)
MAST = (-11.0, 0.0, 74.0)

PORTICO = (-28.6, -9.0, 9.0)
PORTICO_TOP = (9.4, 11.6)
COLUMN, PEDESTAL, STEP = 0.62, (0.95, 2.2), 0.6
COLUMNS = (4, 3)
DOORS = (3, 2.4, 4.6)


def area(points):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1])) / 2


def inside(p, poly):
    hit = False
    for (x0, y0), (x1, y1) in zip(poly, poly[1:] + poly[:1]):
        if (y0 > p[1]) != (y1 > p[1]) and p[0] < x0 + (p[1] - y0) * (x1 - x0) / (y1 - y0):
            hit = not hit
    return hit


# Faces of part i walked with the outside on the left of a to b (kit.side's frame).
def faces(i):
    plan = PARTS[i][1]
    pts = plan if area(plan) < 0 else plan[::-1]
    return list(zip(pts, pts[1:] + pts[:1]))


def cover(i, a, b, t, out=0.6):
    length = math.dist(a, b)
    nx, ny = -(b[1] - a[1]) / length, (b[0] - a[0]) / length
    p = (a[0] + t * (b[0] - a[0]) + nx * out, a[1] + t * (b[1] - a[1]) + ny * out)
    return max([h for j, (h, plan) in enumerate(PARTS) if j != i and inside(p, plan)] + [0.0])


def narrow(a, b):
    return math.dist(a, b) < 20.0


# Bays of every face: (part, a, b, u, half-width, z0, z1), the strip running from above whatever stands against it to below the crown; the tower's narrow ends carry three slits.
def bays():
    out = []
    for i, (h, _) in enumerate(PARTS):
        for a, b in faces(i):
            length = math.dist(a, b)
            if length < 2.5:
                continue
            if i == TOWER and narrow(a, b):
                for k in range(SLITS):
                    u = length / 2 + (k - (SLITS - 1) / 2) * SLIT_PITCH
                    z0 = max(TOWER_STRIPS[0], cover(i, a, b, u / length) + 1.0)
                    out.append((i, a, b, u, SLIT_HALF, z0, TOWER_STRIPS[1]))
                continue
            top = TOWER_STRIPS[1] if i == TOWER else h - ATTIC[0] if i in ATTICS else h - CROWN
            n = max(1, round(length / PITCH))
            for k in range(n):
                t = (k + 0.5) / n
                z0 = max(FIRST, cover(i, a, b, t) + 1.0)
                if top - z0 >= STOREY:
                    out.append((i, a, b, t * length, STRIP * length / n / 2, z0, top))
    return out


BAYS = bays()


def rect(u0, u1, z0, z1):
    return [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]


def eave(i):
    return PARTS[i][0] - (BALUSTRADE[0] if i in ATTICS else 0.0)


def body():
    for i, (h, plan) in enumerate(PARTS):
        kit.prism(plan, 0.0, TOWER_CORNICE[0] if i == TOWER else eave(i) - CORNICE[0], WALL)


def cuts():
    for _, a, b, u, half, z0, z1 in BAYS:
        with kit.side(a, b):
            kit.hole(rect(u - half, u + half, z0, z1), DEPTH, WALL, GLASS)
    for i in ATTICS:
        h = PARTS[i][0]
        for a, b in faces(i):
            with kit.side(a, b) as length:
                n = max(1, round(length / PITCH))
                for k in range(n):
                    if cover(i, a, b, (k + 0.5) / n) < h - 4.0:
                        u = length * (k + 0.5) / n
                        kit.hole(rect(u - 0.6, u + 0.6, h - 4.2, h - 2.9), 0.35, WALL, GLASS)
    for a, b in faces(TOWER):
        with kit.side(a, b) as length:
            n = 3 if narrow(a, b) else round(length / PITCH)
            for k in range(n):
                u = length * (k + 0.5) / n
                kit.hole(rect(u - 0.6, u + 0.6, *TOWER_CROWN), 0.4, WALL, GLASS)
            if narrow(a, b) and min(a[0], b[0]) < 0.0:
                count, width, head = DOORS
                for k in range(count):
                    u = length / 2 + (k - (count - 1) / 2) * 4.2
                    kit.hole(rect(u - width / 2, u + width / 2, STEP, head), 0.5, WALL, GLASS)


def spandrels():
    tall, proud = SPANDREL
    for _, a, b, u, half, z0, z1 in BAYS:
        with kit.side(a, b):
            z = z0 + STOREY - tall
            while z + tall < z1 - 1.0:
                y = -DEPTH + proud
                kit.face([(u - half, y, z), (u + half, y, z), (u + half, y, z + tall), (u - half, y, z + tall)], (0, 1, 0), SHADE)
                kit.face([(u - half, -DEPTH, z + tall), (u + half, -DEPTH, z + tall), (u + half, y, z + tall), (u - half, y, z + tall)], (0, 0, 1), SHADE)
                z += STOREY


def cornices():
    tall, out = CORNICE
    for i, (h, plan) in enumerate(PARTS):
        if i != TOWER:
            kit.prism(kit.offset(plan, out), eave(i) - tall, eave(i), WALL, cap=ROOF)
        if i in ATTICS:
            _, z0, z1, band = ATTIC
            kit.prism(kit.offset(plan, band), h - z0, h - z1, WALL)
            balustrade(kit.offset(plan, out - 0.1), h)


def balustrade(plan, top):
    tall, rail, pitch, post = BALUSTRADE
    path = kit.Loop(plan)
    kit.merlons(path, pitch, top - tall, tall - rail, post, post, WALL)
    kit.wall(path, top - rail, top, post, WALL)


def tower():
    z0, z1, out = TOWER_CORNICE
    plan = PARTS[TOWER][1]
    kit.prism(kit.offset(plan, out), z0, z1, WALL)
    kit.prism(plan, z1, TOWER_TOP - BALUSTRADE[0], WALL, cap=ROOF)
    balustrade(plan, TOWER_TOP)
    x, y, top = MAST
    kit.cylinder(1.2, TOWER_TOP, TOWER_TOP + 1.5, STEEL, x=x, y=y, segments=8)
    kit.cylinder(0.35, TOWER_TOP + 1.5, top, STEEL, x=x, y=y, segments=8, top=0.2)
    for z, half in ((top - 4.5, 1.8), (top - 2.2, 1.2)):
        kit.box(x - 0.15, y - half, z, x + 0.15, y + half, z + 0.3, STEEL)


def portico():
    x0, y0, y1 = PORTICO
    z0, z1 = PORTICO_TOP
    for k, (inset, rise) in enumerate(((0.0, 0.2), (0.6, 0.4), (1.2, STEP))):
        kit.box(x0 - 1.4 + inset, y0 - 1.0 + inset, 0.0 if k == 0 else rise - 0.2, FRONT_X, y1 + 1.0 - inset, rise, WALL)
    kit.box(x0, y0, z0, FRONT_X, y1, z1, WALL, top=ROOF)
    kit.box(x0 + 0.5, y0 + 0.5, z0 - 0.5, FRONT_X, y1 - 0.5, z0, SHADE)
    across, deep = COLUMNS
    half, top = PEDESTAL
    xa, ya, yb = x0 + 1.2, y0 + 1.2, y1 - 1.2
    front = [(xa, ya + (yb - ya) * k / (across - 1)) for k in range(across)]
    sides = [(xa + (FRONT_X - 2.4 - xa) * k / (deep - 1), y) for k in range(1, deep) for y in (ya, yb)]
    for x, y in front + sides:
        kit.box(x - half, y - half, STEP, x + half, y + half, top, WALL)
        kit.cylinder(COLUMN, top, z0 - 0.5, WALL, x=x, y=y, segments=12)
        kit.box(x - half, y - half, z0 - 0.8, x + half, y + half, z0 - 0.5, WALL)


def gates():
    for z0, z1, plan in GATES:
        kit.prism(plan, z0, z1, WALL, cap=ROOF, base=SHADE)


kit.carve(body, cuts)
gates()
spandrels()
cornices()
tower()
portico()

kit.finish("karazin_university")
