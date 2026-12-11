import math

import kit

WALL, SHADE, GLASS, ROOF, GOLD, MASONRY, PLINTH = "marble", "marble_shade", "glass", "emerald", "gold", "brick_red", "anthracite"

CX, CY = -0.5, 3.8
WEST, GALLERY_IN, CORE_W, CORE_E, EAST = -20.3, -16.7, -10.5, 16.0, 17.0
NORTH, SOUTH, NORTH_IN, SOUTH_IN = -29.6, 28.6, -25.9, 24.9
WING_N, WING_S = -9.0, 8.0

GALLERY_EAVES, GALLERY_TOP = 6.6, 7.6
WING_EAVES, WING_RISE = 9.4, 1.1
NARTHEX_EAVES, NARTHEX_RISE = 5.6, 0.7
CORE_HALF, CORE_EAVES, CORE_RISE = 12.4, 13.0, 1.0
ARM_HALF, ARM_EAVES, ARM_RISE = 4.0, 14.2, 2.4
CROSSING = 4.3

DRUM_R, DRUM_Z0, DRUM_Z1, DOME_H, DOME_R = 4.0, 16.6, 22.6, 5.8, 3.3
BIG = [(CX + s * dx, y) for s in (-1, 1) for dx, y in ((21.6, 0.0), (16.3, -12.6), (15.6, 10.2))]
BIG_R, BIG_Z0, BIG_Z1, BIG_H = 2.8, 11.0, 16.6, 5.0
MEDIUM = [(CX + sx * 7.0, CY + sy * 7.0) for sx in (-1, 1) for sy in (-1, 1)]
MEDIUM_R, MEDIUM_Z0, MEDIUM_Z1, MEDIUM_H = 2.0, 13.8, 18.8, 2.7

APSES = [(CX, 4.4, 10.6, 12.2, 2), (CX - 8.4, 2.8, 9.2, 10.6, 2), (CX + 8.4, 2.8, 9.2, 10.6, 2), (CX - 13.6, 2.2, 7.4, 8.6, 1), (CX + 13.6, 2.2, 7.4, 8.6, 1)]
CHAPELS = [(CX - 19.8, 1.9), (CX + 20.6, 1.9)]

BUTTRESSES = [(NORTH, -1.8, y) for y in (-19.3, -6.9, 1.6, 10.9, 15.7)] + [(SOUTH, 3.0, y) for y in (-19.0, -6.9, 6.3)]
WEST_BUTTRESSES = (-27.7, -21.0, 11.3, 18.0)
PIERS = [(-30.3, -26.8, 17.0, 19.7), (-24.9, -22.3, 16.4, 20.1), (25.1, 30.6, 15.6, 21.6)]

PEAR = [(1.0, 0.0), (1.08, 0.06), (1.13, 0.16), (1.12, 0.26), (1.03, 0.38), (0.86, 0.5), (0.64, 0.62), (0.44, 0.73), (0.3, 0.83), (0.22, 0.92), (0.2, 1.0)]
ONION = [(0.55, 0.0), (0.95, 0.18), (1.05, 0.34), (0.9, 0.52), (0.55, 0.7), (0.25, 0.85), (0.12, 0.95), (0.08, 1.0)]
SPIRE = [(0.45, 0.0), (0.9, 0.2), (1.0, 0.33), (0.8, 0.52), (0.42, 0.74), (0.12, 0.93), (0.05, 1.0)]


def arched(width, sill, crown, u):
    return kit.opening(width, sill, crown - width / 2, crown, u=u)


def pear(x, y, z, r, h, colour):
    kit.lathe([(r * a, z + h * b) for a, b in PEAR] + [(0.0, z + h)], colour, x, y, segments=40)


# A gilt cross `height` tall from z on (x, y), its arms across x.
def cross(x, y, z, height, bar):
    t = 0.18 * bar
    kit.box(x - t, y - t, z, x + t, y + t, z + height, GOLD)
    kit.box(x - bar / 2, y - t, z + 0.62 * height, x + bar / 2, y + t, z + 0.62 * height + 2 * t, GOLD)


# A gilt lantern r wide on z, an onion over it and the cross: the finial every green cupola carries.
def finial(x, y, z, r, lantern, onion, cross_h):
    kit.lathe([(r, z - 0.1), (r, z + lantern), (1.2 * r, z + lantern), (1.2 * r, z + lantern + 0.2), (0.0, z + lantern + 0.2)], GOLD, x, y, segments=20)
    z += lantern + 0.2
    kit.lathe([(r * a, z + onion * b) for a, b in ONION] + [(0.0, z + onion)], GOLD, x, y, segments=24)
    cross(x, y, z + onion - 0.05, cross_h, 0.55 * cross_h)


def cornice(x, y, z, r, sides=None):
    if sides:
        path = kit.Polygon((r + 0.35) / math.cos(math.pi / sides), sides, start=180.0 / sides, x=x, y=y)
        kit.prism(kit.trace(path), z, z + 0.45, WALL)
    else:
        kit.cylinder(r + 0.35, z, z + 0.45, WALL, x, y, segments=40)


def central():
    kit.box(CX - CROSSING, CY - CROSSING, CORE_EAVES, CX + CROSSING, CY + CROSSING, DRUM_Z0, WALL, top=ROOF)
    kit.openings(kit.Arc(DRUM_R, x=CX, y=CY), 12, DRUM_Z0, DRUM_Z1, 1.1, DRUM_Z0 + 1.2, DRUM_Z1 - 0.9, WALL, GLASS, depth=0.5, back=0.8, arch=True)
    cornice(CX, CY, DRUM_Z1, DRUM_R)
    top = DRUM_Z1 + 0.45
    kit.lathe([(DRUM_R + 0.35, top), (DOME_R + 0.2, top + 0.5), (0.0, top + 0.5)], WALL, CX, CY, segments=40)
    pear(CX, CY, top + 0.45, DOME_R, DOME_H, GOLD)
    finial(CX, CY, top + 0.45 + DOME_H, 1.2, 1.5, 1.4, 2.4)


def big(x, y):
    sides = 8
    corner = BIG_R / math.cos(math.pi / sides)
    pedestal = kit.Polygon(corner + 0.6, sides, start=180.0 / sides, x=x, y=y)
    kit.prism(kit.trace(pedestal), WING_EAVES - 0.6, BIG_Z0, WALL, cap=ROOF)
    drum = kit.Polygon(corner, sides, start=180.0 / sides, x=x, y=y)
    kit.openings(drum, sides, BIG_Z0, BIG_Z1, 0.9, BIG_Z0 + 1.1, BIG_Z1 - 0.7, WALL, GLASS, depth=0.4, back=0.6, arch=True)
    cornice(x, y, BIG_Z1, BIG_R, sides)
    top = BIG_Z1 + 0.45
    pear(x, y, top, BIG_R + 0.1, BIG_H, ROOF)
    finial(x, y, top + BIG_H, 0.95, 1.3, 1.4, 2.5)


def medium(x, y):
    kit.prism(kit.trace(kit.Polygon(MEDIUM_R + 0.7, 8, start=22.5, x=x, y=y)), CORE_EAVES - 0.5, MEDIUM_Z0, WALL, cap=ROOF)
    kit.openings(kit.Arc(MEDIUM_R, x=x, y=y), 8, MEDIUM_Z0, MEDIUM_Z1, 0.7, MEDIUM_Z0 + 1.0, MEDIUM_Z1 - 0.6, WALL, GLASS, depth=0.35, back=0.5, arch=True)
    cornice(x, y, MEDIUM_Z1, MEDIUM_R)
    top = MEDIUM_Z1 + 0.45
    pear(x, y, top, MEDIUM_R + 0.1, MEDIUM_H, ROOF)
    z = top + MEDIUM_H
    kit.cylinder(0.32, z - 0.1, z + 0.5, GOLD, x, y, segments=10)
    kit.lathe([(0.75 * a, z + 0.5 + 1.9 * b) for a, b in SPIRE] + [(0.0, z + 2.4)], GOLD, x, y, segments=16)
    cross(x, y, z + 2.3, 1.6, 0.9)


def hip(x0, x1, y0, y1, z, rise):
    kit.hip(x0, x1, y0, y1, z, rise, ROOF)


def body():
    for x0, x1 in ((NORTH, NORTH_IN), (SOUTH_IN, SOUTH)):
        kit.box(x0, WEST, 0.0, x1, EAST, GALLERY_EAVES, WALL)
    for x0, x1 in ((NORTH_IN, WING_N), (WING_S, SOUTH_IN)):
        kit.box(x0, WEST, 0.0, x1, GALLERY_IN, GALLERY_EAVES, WALL)
        kit.box(x0, GALLERY_IN, 0.0, x1, EAST, WING_EAVES, WALL)
    kit.box(WING_N - 0.1, WEST, 0.0, WING_S + 0.1, CORE_W, NARTHEX_EAVES, WALL)
    kit.box(CX - CORE_HALF, CORE_W, 0.0, CX + CORE_HALF, CORE_E, CORE_EAVES, WALL)
    kit.box(CX - ARM_HALF, CORE_W, 0.0, CX + ARM_HALF, CORE_E, ARM_EAVES, WALL)
    kit.box(CX - CORE_HALF, CY - ARM_HALF, 0.0, CX + CORE_HALF, CY + ARM_HALF, ARM_EAVES, WALL)
    west_gable()
    kit.prism([(CY - ARM_HALF, ARM_EAVES), (CY + ARM_HALF, ARM_EAVES), (CY, ARM_EAVES + ARM_RISE)], CX - CORE_HALF, CX + CORE_HALF, WALL, axis="x", edges=[WALL, ROOF, ROOF])
    for x, s in ((NORTH_IN, 1), (SOUTH_IN, -1)):
        kit.prism([(-3.6, WING_EAVES), (3.6, WING_EAVES), (0.0, WING_EAVES + 2.2)], x, x + s * 3.5, WALL, axis="x", edges=[WALL, ROOF, ROOF])
    for x in (CX - 16.3, CX + 16.3):
        kit.gable(x - 3.2, x + 3.2, GALLERY_IN, GALLERY_IN + 3.5, WING_EAVES, 2.0, WALL, ROOF)


def west_gable():
    x0, x1 = CX - 4.3, CX + 4.3
    arc = kit.segmental(x1, x0, 14.0, 2.4, steps=14)
    points = [(x0, NARTHEX_EAVES - 0.2), (x1, NARTHEX_EAVES - 0.2)] + arc
    kit.prism(points, CORE_W - 0.9, CORE_W + 0.1, WALL, axis="y", edges=[WALL, WALL] + [ROOF] * (len(arc) - 1) + [WALL])


# Arched windows on the wall face from a to b, centred at plan coordinates `at` along it.
def windows(a, b, at, width, sill, crown, depth=0.7):
    axis = 0 if abs(b[0] - a[0]) > abs(b[1] - a[1]) else 1
    with kit.side(a, b):
        for c in at:
            kit.hole(arched(width, sill, crown, abs(c - a[axis])), depth, SHADE, GLASS)


def spread(lo, hi, count):
    return [lo + (hi - lo) * (k + 0.5) / count for k in range(count)]


def cuts():
    windows((NORTH, WEST), (NORTH, EAST), (-15.4, -10.8, -2.65, 6.25, 13.3), 1.4, 1.8, 4.9)
    windows((SOUTH, EAST), (SOUTH, WEST), (-15.3, -10.6, -2.9, 2.3, 9.9, 13.2), 1.4, 1.8, 4.9)
    windows((WING_N, WEST), (NORTH, WEST), (-24.4, -17.5, -12.5), 1.4, 1.8, 4.9)
    windows((SOUTH, WEST), (WING_S, WEST), (14.6, 22.0, 26.4), 1.4, 1.8, 4.9)
    windows((NORTH_IN, GALLERY_IN), (NORTH_IN, EAST), spread(GALLERY_IN, EAST, 8), 1.0, 7.8, 9.1, 0.5)
    windows((SOUTH_IN, EAST), (SOUTH_IN, GALLERY_IN), spread(GALLERY_IN, EAST, 8), 1.0, 7.8, 9.1, 0.5)
    windows((WING_N, GALLERY_IN), (NORTH_IN, GALLERY_IN), spread(NORTH_IN, WING_N, 3), 1.0, 7.8, 9.1, 0.5)
    windows((SOUTH_IN, GALLERY_IN), (WING_S, GALLERY_IN), spread(WING_S, SOUTH_IN, 3), 1.0, 7.8, 9.1, 0.5)
    windows((WING_S, WEST), (WING_N, WEST), spread(WING_N, WING_S, 5)[:2] + spread(WING_N, WING_S, 5)[3:], 1.5, 1.4, 4.2)
    with kit.side((WING_S, WEST), (WING_N, WEST)) as length:
        kit.hole(arched(2.6, 0.0, 4.4, length / 2), 1.2, SHADE, GLASS)
    with kit.side((CX + 4.3, CORE_W - 0.9), (CX - 4.3, CORE_W - 0.9)) as length:
        kit.hole(arched(2.6, 7.6, 12.0, length / 2), 0.8, SHADE, GLASS)
        kit.hole(arched(3.0, 12.8, 15.4, length / 2), 0.35, SHADE, SHADE)
    for x, sign in ((CX - CORE_HALF, -1), (CX + CORE_HALF, 1)):
        a, b = ((x, CY - ARM_HALF), (x, CY + ARM_HALF))[::-sign]
        with kit.side(a, b) as length:
            kit.hole(arched(1.6, 10.8, 13.6, length / 2), 0.6, SHADE, GLASS)
    windows((CX - CORE_HALF, CORE_W), (CX - CORE_HALF, CORE_E), (-7.6, -3.0, 10.9, 13.6), 1.2, 10.9, 12.6, 0.5)
    windows((CX + CORE_HALF, CORE_E), (CX + CORE_HALF, CORE_W), (-7.6, -3.0, 10.9, 13.6), 1.2, 10.9, 12.6, 0.5)
    windows((CX + CORE_HALF, CORE_W), (CX - CORE_HALF, CORE_W), (CX - 9.6, CX - 6.4, CX + 6.4, CX + 9.6), 1.2, 9.4, 11.8, 0.5)


def roofs():
    for x0, x1, toward in ((NORTH, NORTH_IN, "-x"), (SOUTH_IN, SOUTH, "+x")):
        kit.lean_to(x0, x1, WEST, EAST, GALLERY_EAVES, GALLERY_TOP - GALLERY_EAVES, WALL, ROOF, toward)
    for x0, x1 in ((NORTH_IN, WING_N), (WING_S, SOUTH_IN)):
        kit.lean_to(x0, x1, WEST, GALLERY_IN, GALLERY_EAVES, GALLERY_TOP - GALLERY_EAVES, WALL, ROOF, "-y")
        hip(x0, x1, GALLERY_IN, EAST, WING_EAVES, WING_RISE)
    hip(WING_N - 0.1, WING_S + 0.1, WEST, CORE_W, NARTHEX_EAVES, NARTHEX_RISE)
    hip(CX - CORE_HALF, CX + CORE_HALF, CORE_W, CORE_E, CORE_EAVES, CORE_RISE)
    kit.vault(CX - ARM_HALF, CX + ARM_HALF, CORE_W, CORE_E, ARM_EAVES, ARM_RISE, ROOF, end=WALL)
    for x0, x1 in ((NORTH, NORTH_IN), (SOUTH_IN, SOUTH)):
        kit.box(x0 - 0.12, WEST - 0.12, 0.0, x1 + 0.12, EAST + 0.12, 0.6, PLINTH)
    for x0, x1 in ((NORTH_IN, WING_N), (WING_S, SOUTH_IN)):
        kit.box(x0, WEST - 0.12, 0.0, x1, GALLERY_IN, 0.6, PLINTH)
    kit.box(WING_N, WEST - 0.12, 0.0, WING_S, CORE_W, 0.6, PLINTH)


def buttresses():
    for x, s, y in BUTTRESSES:
        x0, x1 = sorted((x - math.copysign(0.2, s), x + s))
        kit.box(x0, y - 1.2, 0.0, x1, y + 1.2, 5.2, WALL)
        kit.lean_to(x0, x1, y - 1.2, y + 1.2, 5.2, 1.0, WALL, ROOF, "-x" if s < 0 else "+x")
        kit.box(x0 - 0.1, y - 1.3, 0.0, x1 + 0.1, y + 1.3, 0.6, PLINTH)
    for x in WEST_BUTTRESSES:
        kit.box(x - 1.2, WEST - 1.9, 0.0, x + 1.2, WEST + 0.2, 5.2, WALL)
        kit.lean_to(x - 1.2, x + 1.2, WEST - 1.9, WEST + 0.2, 5.2, 1.0, WALL, ROOF, "-y")
        kit.box(x - 1.3, WEST - 2.0, 0.0, x + 1.3, WEST + 0.2, 0.6, PLINTH)
    for x0, x1, y0, y1 in PIERS:
        kit.box(x0, y0, 0.0, x1, y1, 6.0, WALL)
        hip(x0, x1, y0, y1, 6.0, 1.4)
        kit.box(x0 - 0.1, y0 - 0.1, 0.0, x1 + 0.1, y1 + 0.1, 0.6, PLINTH)


# A half-round apse on the east wall: masonry to `masonry` with `tiers` rows of windows, a white band to `top`, a green conch.
def apse(x, r, masonry, top, tiers):
    y = CORE_E + 0.6
    path = kit.Arc(r, start=-90.0, end=90.0, x=x, y=y)
    count = 5 if r > 4 else 3
    band = masonry / tiers
    for k in range(tiers):
        z0 = k * band
        kit.openings(path, count, z0, z0 + band, 1.0 if r < 4 else 1.3, z0 + 0.4 * band, z0 + 0.85 * band, MASONRY, GLASS, depth=0.4, back=0.6, arch=True)
    kit.wall(path, masonry, top, 1.0, WALL)
    kit.sweep(path, [(-1.0, top), (0.3, top), (0.3, top + 0.35), (-1.0, top + 0.35)], WALL, closed=True)
    half = [(x + (r + 0.3) * math.sin(math.radians(a)), y + (r + 0.3) * math.cos(math.radians(a))) for a in range(-90, 91, 15)]
    kit.loft([(top + 0.35, half + [(x, y - 0.5)]), (top + 0.35 + 0.45 * r, [(x, y)] * len(half) + [(x, y - 0.5)])], ROOF)
    kit.wall(kit.Arc(r + 0.12, start=-90.0, end=90.0, x=x, y=y), 0.0, 0.6, 1.0, PLINTH)


def chapel(x, r):
    y = EAST + 0.6
    kit.openings(kit.Arc(r, start=-90.0, end=90.0, x=x, y=y), 3, 0.0, 4.6, 0.8, 1.6, 3.8, WALL, GLASS, depth=0.3, back=0.5, arch=True)
    kit.cylinder(r + 0.2, 4.6, 4.9, WALL, x, y, segments=24)
    kit.dome(r + 0.1, 4.9, 1.5, ROOF, x, y, segments=24, steps=6)
    cross(x, y, 6.3, 1.2, 0.7)


kit.carve(body, cuts)
roofs()
buttresses()
for args in APSES:
    apse(*args)
for x, r in CHAPELS:
    chapel(x, r)
central()
for x, y in BIG:
    big(x, y)
for x, y in MEDIUM:
    medium(x, y)

kit.finish("st_sophia_kyiv")
