import math

import kit

STONE, SHADE, VOID, GLASS, TRIM, BALUSTERS, ROOF = (
    "ochre", "ochre_shade", "void", "glass", "travertine", "travertine_shade", "tile",
)

FRONT, PAVILION_FRONT, REAR = -20.6, -21.5, 5.1
SOUTH, NORTH = -82.9, 90.0
BAY = (NORTH - SOUTH) / 23
CENTRE_S, CENTRE_N = SOUTH + 5 * BAY, NORTH - 5 * BAY

FLOOR2, FLOOR3 = 13.6, 25.3
EAVES, WING_TOP, PAVILION_TOP, RONDO_TOP = 34.8, 24.8, 28.4, 12.0
COURT_TOP, TERRACE_TOP = 33.5, 9.5
COURT_FLOORS = (12.5, 23.0)
COURT = (4.2, 54.0, -15.4, 20.0)
REAR_ROWS = ((2.4, 5.2), (9.0, 11.8), (16.8, 20.2), (24.4, 28.0))


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


CENTRE = [(FRONT, CENTRE_S), (FRONT, CENTRE_N), (0.7, CENTRE_N), (0.7, 42.8), (4.2, 42.8), (4.2, -41.2),
          (-3.5, -41.2), (-3.5, CENTRE_S)]
WING_N = rect(FRONT, CENTRE_N, REAR, NORTH)
WING_S = [(FRONT, SOUTH), (REAR, SOUTH), (REAR, -50.7), (-3.5, -50.7), (-3.5, CENTRE_S), (FRONT, CENTRE_S)]
PAVILION_N = rect(PAVILION_FRONT, NORTH, REAR, 103.4)
PAVILION_S = rect(PAVILION_FRONT, -99.2, REAR, SOUTH)
RONDO_N = rect(-68.3, 89.2, PAVILION_FRONT, 105.7)
RONDO_S = rect(-69.3, -99.6, PAVILION_FRONT, -82.0)
BUMP = rect(-60.3, -104.9, -53.9, -99.6)
COURT_N = [(4.2, 20.0), (55.6, 20.0), (55.6, 42.8), (38.0, 42.8), (38.0, 58.4), (REAR, 58.4), (REAR, 52.6),
           (11.7, 52.6), (11.7, 42.8), (4.2, 42.8)]
COURT_S = [(4.2, -15.4), (55.2, -15.4), (55.2, -36.9), (37.2, -36.9), (35.1, -49.5), (23.8, -49.2), (21.8, -99.2),
           (REAR, -99.2), (REAR, -50.7), (12.0, -50.7), (12.0, -41.2), (4.2, -41.2)]
TERRACE = rect(54.0, -15.4, 69.6, 20.0)

MASSES = [
    (CENTRE, EAVES, ROOF), (WING_N, WING_TOP, ROOF), (WING_S, WING_TOP, ROOF),
    (PAVILION_N, PAVILION_TOP, ROOF), (PAVILION_S, PAVILION_TOP, ROOF),
    (RONDO_N, RONDO_TOP, TRIM), (RONDO_S, RONDO_TOP, TRIM), (BUMP, 9.0, TRIM),
    (COURT_N, COURT_TOP, ROOF), (COURT_S, COURT_TOP, ROOF), (TERRACE, TERRACE_TOP, TRIM),
]


def centres(length, count, u0=0.0):
    return [u0 + length * (k + 0.5) / count for k in range(count)]


# An opening as (u, width, sill, spring, crown, depth, back, ring): a round head when crown is spring + width / 2.
def arched(u, width, sill, crown, depth, back, ring=0.0):
    return (u, width, sill, crown - width / 2, crown, depth, back, ring)


def square(u, width, sill, head, depth=0.5, back=GLASS):
    return (u, width, sill, head, head, depth, back, 0.0)


def piano_nobile(u):
    return arched(u, 3.6, FLOOR2 + 0.25, 21.2, 1.0, GLASS, 1.3)


def top_floor(u):
    return arched(u, 3.6, FLOOR3 + 0.25, 32.6, 1.0, GLASS, 1.3)


def attic(u):
    return square(u, 2.0, 25.8, 27.6, 0.6)


def front(length):
    ops = []
    for k, u in enumerate(centres(length, 23)):
        if k == 11:
            ops.append(arched(u, 4.6, 0.0, 9.6, 3.0, VOID, 1.4))
        elif k % 2:
            ops.append(arched(u, 3.8, 1.6, 8.8, 0.9, GLASS, 1.3))
        else:
            ops.append(square(u, 1.9, 8.0, 10.4, 0.6))
        ops.append(piano_nobile(u))
        if 5 <= k <= 17:
            ops.append(top_floor(u))
    return ops


def pavilion_front(length):
    return [op for u in centres(length, 2) for op in (piano_nobile(u), attic(u))]


def pavilion_side(length):
    return [op for u in centres(length, 3) for op in (square(u, 1.9, 8.0, 10.4, 0.6), piano_nobile(u), attic(u))]


def arcade(length, count):
    return [arched(u, 4.4, 0.0, 8.6, 4.5, VOID, 1.0) for u in centres(length, count)]


def street_side(length, count, skip=()):
    return [arched(u, 2.2, 3.0, 8.0, 0.7, GLASS) for u in centres(length, count) if not any(a < u < b for a, b in skip)]


def court_face(length, count, ground_depth, ground_back):
    ops = []
    for u in centres(length, count):
        ops.append(arched(u, 4.0, 0.0, 8.4, ground_depth, ground_back))
        ops.append(arched(u, 2.8, 13.2, 19.8, 0.9, GLASS))
        ops.append(arched(u, 2.4, 24.0, 29.6, 0.8, GLASS))
    return ops


def plaster(length, count, rows=REAR_ROWS):
    return [square(u, 1.6, sill, head) for u in centres(length, count) for sill, head in rows]


def side_windows(length, count):
    return [square(u, 1.6, 28.0, 31.0) for u in centres(length, count)]


# Each wall face with its openings: (a, b, openings along a to b), the outside on the left.
FACES = [
    ((FRONT, SOUTH), (FRONT, NORTH), front),
    ((PAVILION_FRONT, NORTH), (PAVILION_FRONT, 103.4), pavilion_front),
    ((PAVILION_FRONT, -99.2), (PAVILION_FRONT, SOUTH), pavilion_front),
    ((PAVILION_FRONT, 103.4), (REAR, 103.4), pavilion_side),
    ((REAR, -99.2), (PAVILION_FRONT, -99.2), pavilion_side),
    ((-22.0, 89.2), (-68.3, 89.2), lambda n: arcade(n, 6)),
    ((-68.3, 89.2), (-68.3, 105.7), lambda n: arcade(n, 2)),
    ((-68.3, 105.7), (PAVILION_FRONT, 105.7), lambda n: street_side(n, 6)),
    ((-69.3, -82.0), (-22.0, -82.0), lambda n: arcade(n, 6)),
    ((-69.3, -99.6), (-69.3, -82.0), lambda n: arcade(n, 2)),
    ((PAVILION_FRONT, -99.6), (-69.3, -99.6), lambda n: street_side(n, 6, [(29.6, 41.8)])),
    ((FRONT, CENTRE_N), (0.7, CENTRE_N), lambda n: side_windows(n, 2)),
    ((-3.5, CENTRE_S), (FRONT, CENTRE_S), lambda n: side_windows(n, 2)),
    ((4.2, 20.0), (4.2, -15.4), lambda n: court_face(n, 5, 3.0, VOID)),
    ((54.0, 20.0), (4.2, 20.0), lambda n: court_face(n, 7, 1.0, GLASS)),
    ((4.2, -15.4), (54.0, -15.4), lambda n: court_face(n, 7, 1.0, GLASS)),
    ((REAR, 103.4), (REAR, NORTH), lambda n: plaster(n, 2, REAR_ROWS[:3])),
    ((REAR, NORTH), (REAR, 58.4), lambda n: plaster(n, 4, REAR_ROWS[:3])),
    ((REAR, 58.4), (38.0, 58.4), lambda n: plaster(n, 5)),
    ((38.0, 58.4), (38.0, 42.8), lambda n: plaster(n, 2)),
    ((38.0, 42.8), (55.6, 42.8), lambda n: plaster(n, 3)),
    ((55.6, 42.8), (55.6, 20.0), lambda n: plaster(n, 4)),
    ((55.2, -15.4), (55.2, -36.9), lambda n: plaster(n, 4)),
    ((55.2, -36.9), (37.2, -36.9), lambda n: plaster(n, 3)),
    ((37.2, -36.9), (35.1, -49.5), lambda n: plaster(n, 2)),
    ((35.1, -49.5), (23.8, -49.2), lambda n: plaster(n, 2)),
    ((23.8, -49.2), (21.8, -99.2), lambda n: plaster(n, 8)),
    ((21.8, -99.2), (REAR, -99.2), lambda n: plaster(n, 3)),
]


def body():
    for plan, top, cap in MASSES:
        kit.prism(plan, 0.0, top, STONE, cap=cap)


def cuts():
    for a, b, openings in FACES:
        with kit.side(a, b) as length:
            for u, width, sill, spring, crown, depth, back, _ in openings(length):
                kit.hole(kit.opening(width, sill, spring, crown, u=u), depth, SHADE, back)
    with kit.side((54.0, -15.4), (54.0, 20.0)) as length:
        kit.hole(kit.opening(5.0, 0.0, 4.5, 7.0, u=length / 2), 3.0, SHADE, VOID)
        for s in (-1, 1):
            kit.hole(kit.opening(3.2, 0.0, 4.4, 6.0, u=length / 2 + 11.0 * s), 1.0, SHADE, VOID)


# Inside a side frame: the voussoirs over a round head, a half ring `band` wide standing `proud` out of the wall.
def voussoirs(u, width, spring, band, proud=0.5, steps=8):
    r0, r1 = width / 2, width / 2 + band
    outer = [(u + r1 * math.cos(math.pi * i / steps), spring + r1 * math.sin(math.pi * i / steps)) for i in range(steps + 1)]
    inner = [(u + r0 * math.cos(math.pi * i / steps), spring + r0 * math.sin(math.pi * i / steps)) for i in range(steps, -1, -1)]
    kit.prism(outer + inner, -0.05, proud, STONE, axis="y")


def rings():
    for a, b, openings in FACES:
        with kit.side(a, b) as length:
            for u, width, _, spring, _, _, _, band in openings(length):
                if band:
                    voussoirs(u, width, spring, band)


# Inside a side frame: a balustrade on z along the whole face, its front `out` from the face.
def rail(length, z, out):
    kit.box(0.0, out - 0.45, z, length, out, z + 0.22, TRIM)
    kit.box(0.0, out - 0.36, z + 0.22, length, out - 0.1, z + 0.88, BALUSTERS)
    kit.box(0.0, out - 0.48, z + 0.88, length, out + 0.03, z + 1.1, TRIM)


def balcony(a, b, z, out=1.0):
    with kit.side(a, b) as length:
        kit.box(0.0, -0.05, z - 0.5, length, out, z + 0.25, TRIM)
        rail(length, z + 0.25, out)


def parapet(a, b, z, out):
    with kit.side(a, b) as length:
        rail(length, z, out)


def cornice(plan, z0, z1, out, colour=TRIM, cap=ROOF):
    kit.prism(kit.offset(plan, out), z0, z1, colour, cap=cap)


def crowns():
    balcony((FRONT, SOUTH), (FRONT, NORTH), FLOOR2)
    balcony((FRONT, SOUTH), (FRONT, NORTH), FLOOR3)
    for wing in (WING_N, WING_S):
        cornice(wing, WING_TOP, FLOOR3 + 0.25, 0.6)
    cornice(CENTRE, EAVES, EAVES + 0.8, 1.3)
    top = EAVES + 0.8
    parapet((FRONT, CENTRE_S), (FRONT, CENTRE_N), top, 1.3)
    parapet((FRONT, CENTRE_N), (0.7, CENTRE_N), top, 1.3)
    parapet((-3.5, CENTRE_S), (FRONT, CENTRE_S), top, 1.3)
    for plan, a, b in (
        (PAVILION_N, (PAVILION_FRONT, NORTH), (PAVILION_FRONT, 103.4)),
        (PAVILION_S, (PAVILION_FRONT, -99.2), (PAVILION_FRONT, SOUTH)),
    ):
        cornice(plan, PAVILION_TOP, PAVILION_TOP + 0.8, 0.8)
        parapet(a, b, PAVILION_TOP + 0.8, 0.8)
    parapet((PAVILION_FRONT, 103.4), (REAR, 103.4), PAVILION_TOP + 0.8, 0.8)
    parapet((REAR, -99.2), (PAVILION_FRONT, -99.2), PAVILION_TOP + 0.8, 0.8)
    for plan in (RONDO_N, RONDO_S):
        cornice(plan, RONDO_TOP, RONDO_TOP + 0.7, 0.6, cap=TRIM)
    for a, b in (((-22.0, 89.2), (-68.3, 89.2)), ((-68.3, 89.2), (-68.3, 105.7)), ((-68.3, 105.7), (PAVILION_FRONT, 105.7)),
                 ((-69.3, -82.0), (-22.0, -82.0)), ((-69.3, -99.6), (-69.3, -82.0)), ((PAVILION_FRONT, -99.6), (-69.3, -99.6))):
        parapet(a, b, RONDO_TOP + 0.7, 0.6)
    for plan in (COURT_N, COURT_S):
        cornice(plan, COURT_TOP, COURT_TOP + 0.7, 0.8, colour=STONE)
    cornice(TERRACE, TERRACE_TOP, TERRACE_TOP + 0.5, 0.5, colour=STONE, cap=TRIM)
    parapet((54.0, -15.4), (54.0, 20.0), TERRACE_TOP + 0.5, 0.5)


def court_trim():
    for (a, b), count in (
        (((4.2, 20.0), (4.2, -15.4)), 5), (((54.0, 20.0), (4.2, 20.0)), 7), (((4.2, -15.4), (54.0, -15.4)), 7),
        (((55.6, 42.8), (55.6, 20.0)), 4), (((55.2, -15.4), (55.2, -36.9)), 4),
    ):
        with kit.side(a, b) as length:
            for z in COURT_FLOORS:
                kit.box(0.0, -0.05, z - 0.3, length, 0.5, z + 0.3, STONE)
            for k in range(count + 1):
                u = length * k / count
                kit.box(max(0.0, u - 0.7), -0.05, 0.0, min(length, u + 0.7), 0.45, COURT_TOP, STONE)


def roofs():
    pitch = 0.27
    for x0, x1, y0, y1, z in (
        (FRONT + 1.6, 0.3, CENTRE_S + 1.6, CENTRE_N - 1.6, EAVES + 0.8),
        (FRONT + 1.3, REAR - 0.4, CENTRE_N, NORTH, FLOOR3 + 0.25),
        (FRONT + 1.3, REAR - 0.4, SOUTH, -51.1, FLOOR3 + 0.25),
        (PAVILION_FRONT + 1.4, REAR - 0.4, NORTH + 0.6, 102.6, PAVILION_TOP + 0.8),
        (PAVILION_FRONT + 1.4, REAR - 0.4, -98.4, SOUTH - 0.6, PAVILION_TOP + 0.8),
        (4.2, 55.6, 20.0, 42.8, COURT_TOP + 0.7),
        (11.7, 38.0, 42.8, 58.4, COURT_TOP + 0.7),
        (REAR, 11.7, 52.6, 58.4, COURT_TOP + 0.7),
        (4.2, 55.2, -36.9, -15.4, COURT_TOP + 0.7),
        (12.0, 35.0, -50.7, -36.9, COURT_TOP + 0.7),
        (REAR, 21.8, -99.2, -50.7, COURT_TOP + 0.7),
    ):
        kit.hip(x0, x1, y0, y1, z, pitch * min(x1 - x0, y1 - y0) / 2, ROOF)


def fountain():
    x, y, z = 62.0, 2.3, TERRACE_TOP + 0.5
    kit.cylinder(5.0, z, z + 0.9, TRIM, x, y, segments=24, smooth=False)
    kit.lathe([(0.9, z + 0.9), (0.6, z + 3.2), (2.4, z + 3.6), (2.4, z + 4.0), (0.5, z + 4.0), (0.35, z + 6.2), (0.0, z + 6.6)], TRIM, x, y, segments=16)


kit.carve(body, cuts)
rings()
crowns()
court_trim()
roofs()
fountain()

kit.finish("palazzo_pitti")
