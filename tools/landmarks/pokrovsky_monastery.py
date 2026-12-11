import math

import kit

BLUE, BLUE_SHADE, WHITE, GOLD, GREEN, YELLOW, DARK = "sky", "sky_shade", "marble", "gold", "verde_dark", "stucco_yellow", "anthracite"
CREAM = WHITE

AXIS = 5.8
BASE = [(-4.5, -6.6), (4.5, -6.6), (4.5, -1.1), (6.5, 1.9), (6.5, 7.6), (4.6, 10.4), (4.6, 15.5), (1.9, 18.3),
        (-1.9, 18.3), (-4.6, 15.5), (-4.6, 10.4), (-6.5, 7.6), (-6.5, 1.9), (-4.5, -1.1)]
ARCADE, GALLERY, EAVES, PENT = 8.0, 10.4, 10.8, 11.9

# Each tier: (z0, z1, apothem, window (width, sill, head)), then its bania: (rise, colour, next apothem).
CENTRE = (4.8, [(11.4, 20.0, 4.65, (1.3, 13.6, 18.4), (2.2, GREEN)),
                (22.2, 27.8, 3.7, (1.1, 23.4, 26.8), (2.0, GREEN)),
                (29.8, 33.6, 2.75, (0.85, 30.5, 32.9), (3.0, GOLD))], "lantern")
SIDES = [(y, [(11.4, 18.0, 3.05, (0.95, 12.8, 16.9), (2.0, GREEN)),
              (20.0, 24.6, 2.55, (0.8, 20.8, 23.9), (2.6, GOLD))], "neck") for y in (-3.6, 13.6)]

WEST = [(-7.4, -6.6), (7.4, -6.6), (8.6, -8.0), (8.6, -18.2), (6.7, -20.0), (-5.9, -20.0), (-7.6, -18.5), (-7.6, -8.2)]
WEST_TOP, WEST_RIDGE = 9.6, 12.6
BELFRY = [(-4.5, -14.9), (4.5, -14.9), (4.5, -21.6), (2.0, -24.2), (-1.9, -24.2), (-4.5, -21.6)]
BELFRY_Y, BELFRY_TOP, TENT_TOP = -19.6, 15.5, 22.0

PEAR = [(0.55, 0.0), (0.75, 0.25), (0.98, 0.6), (1.05, 0.95), (0.95, 1.3), (0.7, 1.65), (0.42, 1.95), (0.22, 2.25), (0.12, 2.5),
        (0.0, 2.6)]


def outside(points):
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))
    pts = list(points) if area < 0 else list(points)[::-1]
    return list(zip(pts, pts[1:] + pts[:1]))


def circum(apothem):
    return apothem / math.cos(math.radians(22.5))


def octagon(apothem, y, x=0.0):
    return kit.Polygon(circum(apothem), 8, start=22.5, x=x, y=y)


# An eight-sided revolved profile of (apothem, z) points with its flats square to the axes.
def octo(profile, colour, y, x=0.0):
    with kit.frame(x, y, turn=22.5):
        kit.lathe([(circum(a), z) for a, z in profile], colour, segments=8, smooth=False)


# An Orthodox cross h tall from z, its bars t thick, its arms across x.
def cross(x, y, z, h, t):
    kit.box(x - t / 2, y - t / 2, z, x + t / 2, y + t / 2, z + h, GOLD)
    kit.box(x - 0.26 * h, y - t / 2, z + 0.66 * h - t / 2, x + 0.26 * h, y + t / 2, z + 0.66 * h + t / 2, GOLD)
    kit.box(x - 0.14 * h, y - t / 2, z + 0.86 * h - t / 2, x + 0.14 * h, y + t / 2, z + 0.86 * h + t / 2, GOLD)
    kit.bar((x - 0.17 * h, y, z + 0.36 * h), (x + 0.17 * h, y, z + 0.26 * h), t / 2, GOLD)


def pear(x, y, z, scale, colour=GOLD, segments=24):
    kit.lathe([(r * scale, z + h * scale) for r, h in PEAR], colour, x, y, segments=segments)
    return z + PEAR[-1][1] * scale


def bania(y, z, apothem, rise, top, colour):
    o = apothem + 0.35
    shape = [(0.0, 1.0), (0.14, 1.05), (0.32, 1.0), (0.5, 0.84), (0.66, 0.6), (0.8, 0.34), (0.92, 0.12), (1.0, 0.0)]
    octo([(apothem - 0.2, z), (o, z)] + [(top + (o - top) * f, z + 0.15 + rise * t) for t, f in shape], colour, y)


def gold_bania(y, z, apothem, rise, top):
    o = apothem + 0.3
    shape = [(0.0, 1.0), (0.12, 1.08), (0.3, 1.1), (0.5, 0.98), (0.68, 0.74), (0.82, 0.48), (0.93, 0.22), (1.0, 0.0)]
    octo([(apothem - 0.2, z), (o, z)] + [(top + (o - top) * f, z + 0.15 + rise * t) for t, f in shape], GOLD, y)


def tier(y, z0, z1, apothem, window):
    width, sill, head = window
    kit.openings(octagon(apothem, y), 8, z0, z1, width, sill, head, BLUE, DARK, depth=0.4, back=0.6, arch=True)
    r = circum(apothem)
    for k in range(8):
        b = 22.5 + 45.0 * k
        with kit.frame(r * math.sin(math.radians(b)), y + r * math.cos(math.radians(b)), turn=b):
            kit.box(-0.3, -0.45, z0, 0.3, 0.15, z1, WHITE)
    octo([(apothem - 0.6, z1 - 0.55), (apothem + 0.2, z1 - 0.55), (apothem + 0.3, z1 - 0.2), (apothem + 0.3, z1), (apothem - 0.6, z1)], WHITE, y)
    octo([(apothem - 0.6, z0), (apothem + 0.12, z0), (apothem + 0.12, z0 + 0.4), (apothem - 0.6, z0 + 0.4)], WHITE, y)
    for k in range(8):
        b = 45.0 * k
        with kit.frame(apothem * math.sin(math.radians(b)), y + apothem * math.cos(math.radians(b)), turn=b):
            kit.box(-width / 2 - 0.25, -0.1, head + 0.15, width / 2 + 0.25, 0.3, head + 0.45, WHITE)


def tower(y, tiers, top):
    for i, (z0, z1, apothem, window, (rise, colour)) in enumerate(tiers):
        tier(y, z0, z1, apothem, window)
        if i + 1 < len(tiers):
            bania(y, z1, apothem, rise, tiers[i + 1][2], colour)
            continue
        if top == "lantern":
            lantern = 1.15
            gold_bania(y, z1, apothem, rise, lantern)
            z = z1 + rise + 0.15
            kit.openings(octagon(lantern, y), 8, z, z + 2.0, 0.5, z + 0.3, z + 1.7, GOLD, DARK, depth=0.15, back=0.4)
            octo([(lantern - 0.3, z + 2.0), (lantern + 0.25, z + 2.0), (lantern + 0.25, z + 2.3), (0.0, z + 2.3)], GOLD, y)
            tip = pear(0.0, y, z + 2.3, 1.15)
            cross(0.0, y, tip - 0.1, 3.9, 0.36)
        else:
            gold_bania(y, z1, apothem, rise, 0.6)
            z = z1 + rise + 0.15
            kit.cylinder(0.45, z - 0.1, z + 0.6, GOLD, 0.0, y, segments=12)
            tip = pear(0.0, y, z + 0.6, 1.0)
            cross(0.0, y, tip - 0.1, 3.0, 0.3)


def base_body():
    kit.prism(BASE, 0.0, GALLERY, BLUE)


def base_cuts():
    for a, b in outside(BASE):
        with kit.side(a, b) as length:
            n = max(1, round(length / 2.9))
            for k in range(n):
                u = length * (k + 0.5) / n
                w = min(2.3, 0.62 * length / n)
                kit.hole(kit.opening(w, 0.0, 6.6 - w / 2, 6.6, u=u), 0.5, BLUE_SHADE, BLUE_SHADE)
            m = max(1, round(length / 1.3))
            for k in range(m):
                u = length * (k + 0.5) / m
                kit.hole(kit.opening(0.6, 8.75, 9.75, 10.05, u=u), 0.45, DARK, DARK)


def base_dress():
    kit.prism(kit.offset(BASE, 0.15), 0.0, 0.5, WHITE)
    kit.prism(kit.offset(BASE, 0.25), ARCADE, ARCADE + 0.45, WHITE)
    kit.prism(kit.offset(BASE, 0.3), GALLERY, EAVES, WHITE)
    for x, y in BASE:
        kit.cylinder(0.32, 0.5, ARCADE, WHITE, x, y, segments=8)
    for a, b in outside(BASE):
        with kit.side(a, b) as length:
            n = max(1, round(length / 2.9))
            for k in range(n):
                u = length * (k + 0.5) / n
                w = min(2.3, 0.62 * length / n)
                kit.surround(kit.opening(w, 0.0, 6.6 - w / 2, 6.6, u=u), 0.22, 0.12, WHITE)
    kit.loft([(EAVES, kit.offset(BASE, 0.6)), (PENT, kit.offset(BASE, -1.4))], DARK, cap=DARK, smooth=False)


def west_block():
    kit.prism(WEST, 0.0, WEST_TOP, BLUE)
    kit.prism(kit.offset(WEST, 0.15), 0.0, 0.5, WHITE)
    kit.prism(kit.offset(WEST, 0.25), WEST_TOP - 0.5, WEST_TOP, WHITE)
    kit.loft([(WEST_TOP, kit.offset(WEST, 0.4)), (WEST_RIDGE, kit.offset(WEST, -5.0))], DARK, cap=DARK, smooth=False)


def west_windows():
    for a, b in outside(WEST):
        if min(a[1], b[1]) > -7.0:
            continue
        with kit.side(a, b) as length:
            n = round(length / 3.2)
            for k in range(n):
                u = length * (k + 0.5) / n
                for sill, head in ((1.3, 3.9), (5.4, 8.2)):
                    kit.hole(kit.opening(1.1, sill, head - 0.55, head, u=u), 0.4, BLUE_SHADE, DARK)


def belfry():
    kit.carve(lambda: kit.prism(BELFRY, 0.0, BELFRY_TOP, BLUE), belfry_cuts)
    kit.prism(kit.offset(BELFRY, 0.2), BELFRY_TOP - 0.6, BELFRY_TOP, WHITE)
    for k in range(4):
        with kit.frame(0.0, BELFRY_Y, turn=90.0 * k):
            kit.prism([(-1.9, BELFRY_TOP), (1.9, BELFRY_TOP), (0.0, BELFRY_TOP + 2.2)], 3.6, 4.7, WHITE, axis="y", edges=[WHITE, GREEN, GREEN])
    octo([(4.2, BELFRY_TOP), (4.2, BELFRY_TOP + 0.3), (2.6, BELFRY_TOP + 2.6), (0.95, TENT_TOP)], GREEN, BELFRY_Y)
    kit.openings(octagon(0.9, BELFRY_Y), 8, TENT_TOP, TENT_TOP + 1.4, 0.35, TENT_TOP + 0.25, TENT_TOP + 1.1, WHITE, DARK, depth=0.12, back=0.3)
    octo([(0.75, TENT_TOP + 1.4), (1.05, TENT_TOP + 1.4), (1.05, TENT_TOP + 1.6), (0.0, TENT_TOP + 1.6)], GOLD, BELFRY_Y)
    tip = pear(0.0, BELFRY_Y, TENT_TOP + 1.6, 0.95)
    cross(0.0, BELFRY_Y, tip - 0.1, 2.8, 0.28)


def belfry_cuts():
    for a, b in outside(BELFRY):
        with kit.side(a, b) as length:
            if length < 3.0:
                continue
            kit.hole(kit.opening(1.3, 12.6, 14.0, 14.65, u=length / 2), 0.5, BLUE_SHADE, DARK)


def cathedral():
    kit.carve(base_body, base_cuts)
    base_dress()
    kit.carve(west_block, west_windows)
    belfry()
    y, tiers, top = CENTRE
    tower(y, tiers, top)
    for y, tiers, top in SIDES:
        tower(y, tiers, top)


OZ_X = 30.3
NAVE, AISLE, OZ_WEST, OZ_EAST, OZ_END, PORCH_W, PORCH_Y = 5.35, 11.7, -19.6, 9.4, 15.8, 3.4, -22.8
AISLE_TOP, AISLE_RIDGE, NAVE_TOP, NAVE_RISE, APSE_TOP, APSE_RISE, SIDE_TOP, PORCH_TOP = 9.0, 11.0, 13.0, 5.0, 12.0, 4.5, 8.0, 6.0
GABLE = [(-NAVE, NAVE_TOP), (-3.6, NAVE_TOP + 1.8), (-3.6, NAVE_TOP + 2.8), (-1.6, NAVE_TOP + 4.6), (0.0, NAVE_TOP + 5.2)]
# Onion turrets (x, y, shaft top, onion scale): the west front's, the nave's east corners, the aisles' and the east end's.
TURRETS = [(sx * 4.3, -19.1, 16.8, 1.15) for sx in (-1, 1)] + [(sx * 4.3, 8.6, 16.4, 1.0) for sx in (-1, 1)] + \
          [(sx * 10.9, -18.9, 10.0, 0.78) for sx in (-1, 1)] + [(sx * 10.9, 8.6, 10.0, 0.78) for sx in (-1, 1)] + \
          [(sx * 11.0, 14.2, 8.4, 0.7) for sx in (-1, 1)]


def onion_turret(x, y, top, scale, base=0.0, colour=None):
    colour = colour or CREAM
    w = 0.85 * scale
    kit.box(x - w, y - w, base, x + w, y + w, top, colour)
    kit.box(x - w - 0.12, y - w - 0.12, top - 0.35, x + w + 0.12, y + w + 0.12, top, WHITE)
    octo([(0.62 * scale, top), (0.62 * scale, top + 1.4 * scale), (0.75 * scale, top + 1.4 * scale), (0.75 * scale, top + 1.6 * scale), (0.0, top + 1.6 * scale)], WHITE, y, x)
    tip = pear(x, y, top + 1.6 * scale, 1.35 * scale, segments=16)
    cross(x, y, tip - 0.1, 2.4 * scale, 0.24 * scale)


def oz_body():
    kit.box(-AISLE, OZ_WEST, 0.0, AISLE, OZ_EAST, AISLE_TOP, CREAM)
    kit.box(-NAVE, OZ_WEST, 0.0, NAVE, OZ_EAST, NAVE_TOP, CREAM)
    kit.box(-NAVE, OZ_EAST - 0.2, 0.0, NAVE, OZ_END, APSE_TOP, CREAM)
    for sx in (-1, 1):
        kit.box(min(sx * NAVE, sx * AISLE), OZ_EAST - 0.2, 0.0, max(sx * NAVE, sx * AISLE), OZ_END - 0.8, SIDE_TOP, CREAM)
    kit.box(-PORCH_W, PORCH_Y, 0.0, PORCH_W, OZ_WEST + 0.2, PORCH_TOP, CREAM)


def oz_cuts():
    for sx in (-1, 1):
        with kit.frame(mirror=sx < 0):
            with kit.side((AISLE, OZ_EAST), (AISLE, OZ_WEST)) as length:
                for k in range(7):
                    kit.hole(kit.opening(1.4, 2.4, 6.2, 6.9, u=length * (k + 0.5) / 7), 0.5, WHITE, DARK)
            with kit.side((NAVE, OZ_EAST), (NAVE, OZ_WEST)) as length:
                for k in range(7):
                    kit.hole(kit.opening(0.9, 10.9, 12.0, 12.45, u=length * (k + 0.5) / 7), 0.4, WHITE, DARK)
            with kit.side((-NAVE, OZ_WEST), (-AISLE, OZ_WEST)) as length:
                kit.hole(kit.opening(1.4, 2.4, 6.2, 6.9, u=length / 2), 0.5, WHITE, DARK)
    with kit.side((NAVE, OZ_WEST), (-NAVE, OZ_WEST)) as length:
        kit.hole(kit.opening(2.0, 7.6, 11.6, 12.6, u=length / 2), 0.6, WHITE, DARK)
    with kit.side((PORCH_W, PORCH_Y), (-PORCH_W, PORCH_Y)) as length:
        kit.hole(kit.opening(2.2, 0.0, 3.4, 4.5, u=length / 2), 0.8, WHITE, DARK)
    with kit.side((-NAVE, OZ_END), (NAVE, OZ_END)) as length:
        for u in (length / 2 - 2.4, length / 2, length / 2 + 2.4):
            kit.hole(kit.opening(1.2, 3.0, 7.4, 8.0, u=u), 0.5, WHITE, DARK)


def oz_dress():
    for z0, z1, out in ((0.0, 0.6, 0.15), (AISLE_TOP - 0.5, AISLE_TOP, 0.3)):
        kit.prism(kit.offset([(-AISLE, OZ_WEST), (AISLE, OZ_WEST), (AISLE, OZ_EAST), (-AISLE, OZ_EAST)], out), z0, z1, WHITE)
    kit.prism(kit.offset([(-NAVE, OZ_WEST), (NAVE, OZ_WEST), (NAVE, OZ_EAST), (-NAVE, OZ_EAST)], 0.3), NAVE_TOP - 0.5, NAVE_TOP, WHITE)
    for sx in (-1, 1):
        x0, x1 = sorted((sx * NAVE, sx * AISLE))
        kit.gable(x0 - 0.3, x1 + 0.3, OZ_WEST - 0.3, OZ_EAST, AISLE_TOP, AISLE_RIDGE - AISLE_TOP, CREAM, DARK)
        kit.lean_to(x0 - 0.2, x1 + 0.2, OZ_EAST, OZ_END - 0.5, SIDE_TOP, 1.6, CREAM, DARK, "-x" if sx > 0 else "+x")
    kit.hip(-NAVE - 0.35, NAVE + 0.35, OZ_WEST + 0.6, OZ_EAST + 0.3, NAVE_TOP, NAVE_RISE, DARK)
    kit.gable(-NAVE - 0.3, NAVE + 0.3, OZ_EAST, OZ_END + 0.3, APSE_TOP, APSE_RISE, CREAM, DARK)
    kit.gable(-PORCH_W - 0.3, PORCH_W + 0.3, OZ_WEST, PORCH_Y - 0.3, PORCH_TOP, 1.8, CREAM, DARK)
    outline = GABLE + [(-x, z) for x, z in reversed(GABLE[:-1])]
    kit.prism(outline, OZ_WEST - 0.6, OZ_WEST + 0.4, CREAM, axis="y")
    kit.prism([(x, z + 0.35) for x, z in outline], OZ_WEST - 0.75, OZ_WEST - 0.35, WHITE, axis="y")
    with kit.side((NAVE, OZ_WEST - 0.6), (-NAVE, OZ_WEST - 0.6)) as length:
        kit.surround(kit.opening(2.0, 7.6, 11.6, 12.6, u=length / 2), 0.35, 0.2, WHITE)
        for u in (0.9, length - 0.9):
            kit.relief(u - 0.5, u + 0.5, 0.0, NAVE_TOP, 0.25, WHITE)
    with kit.side((PORCH_W, PORCH_Y), (-PORCH_W, PORCH_Y)) as length:
        kit.surround(kit.opening(2.2, 0.0, 3.4, 4.5, u=length / 2), 0.4, 0.25, WHITE)
    for sx in (-1, 1):
        with kit.frame(mirror=sx < 0):
            with kit.side((AISLE, OZ_EAST), (AISLE, OZ_WEST)) as length:
                for k in range(7):
                    kit.surround(kit.opening(1.4, 2.4, 6.2, 6.9, u=length * (k + 0.5) / 7), 0.25, 0.15, WHITE)
                for k in range(8):
                    u = length * k / 7
                    kit.relief(u - 0.35, u + 0.35, 0.0, AISLE_TOP - 0.5, 0.2, WHITE)
    kit.cylinder(1.3, NAVE_TOP + 4.5, NAVE_TOP + 5.6, WHITE, 0.0, OZ_WEST - 0.1, segments=16)
    onion_turret(0.0, OZ_WEST - 0.1, NAVE_TOP + 5.6, 1.3, base=NAVE_TOP + 5.2, colour=WHITE)
    kit.cylinder(0.9, APSE_TOP + APSE_RISE - 0.6, APSE_TOP + APSE_RISE, WHITE, 0.0, OZ_END - 0.9, segments=12)
    onion_turret(0.0, OZ_END - 0.9, APSE_TOP + APSE_RISE, 0.85, base=APSE_TOP + APSE_RISE - 0.6, colour=WHITE)
    for x, y, top, scale in TURRETS:
        onion_turret(x, y, top, scale)


def ozerianska():
    kit.carve(oz_body, oz_cuts)
    oz_dress()


HOUSE_X, HOUSE_Y, HOUSE_TURN = -30.0, -4.0, 5.3
WING0, WING1, WING_V, CORE_V, PORTICO_V = 8.7, 20.4, 12.5, 9.4, 12.1
HOUSE_TOP, WING_RISE, CORE_RISE, PLINTH, STRING = 12.0, 4.8, 3.5, 1.2, 6.2
COLUMNS = [-7.25, -4.25, -1.4, 1.5, 4.45, 7.25]
TERRACE = 5.8


def house_body():
    for sx in (-1, 1):
        x0, x1 = sorted((sx * WING0, sx * WING1))
        kit.box(x0, -WING_V, 0.0, x1, WING_V, HOUSE_TOP, YELLOW)
    kit.box(-WING0 - 0.2, -CORE_V, 0.0, WING0 + 0.2, CORE_V, HOUSE_TOP, YELLOW)


# Window bays (u along the face) on each face of the house, the outside on the left of a to b.
def house_faces():
    for sx in (-1, 1):
        with kit.frame(mirror=sx < 0):
            yield (WING1, WING_V), (WING1, -WING_V), 7
            yield (WING0, WING_V), (WING1, WING_V), 3
            yield (WING1, -WING_V), (WING0, -WING_V), 3
    yield (-WING0, CORE_V), (WING0, CORE_V), 5
    yield (WING0, -CORE_V), (-WING0, -CORE_V), 5


def house_windows(length, n):
    for k in range(n):
        u = length * (k + 0.5) / n
        yield kit.opening(1.3, 2.0, 4.5, 4.5, u=u)
        yield kit.opening(1.3, 7.0, 9.8, 9.8, u=u)


def house_cuts():
    for a, b, n in house_faces():
        with kit.side(a, b) as length:
            for w in house_windows(length, n):
                kit.hole(w, 0.4, WHITE, DARK)


def house_dress():
    for a, b, n in house_faces():
        with kit.side(a, b) as length:
            for w in house_windows(length, n):
                kit.surround(w, 0.22, 0.12, WHITE)
            for k in range(n):
                u = length * (k + 0.5) / n
                kit.relief(u - 0.95, u + 0.95, 9.95, 10.35, 0.25, WHITE, bottom=True)
    for sx in (-1, 1):
        x0, x1 = sorted((sx * WING0, sx * WING1))
        plan = [(x0, -WING_V), (x1, -WING_V), (x1, WING_V), (x0, WING_V)]
        for z0, z1, out in ((0.0, PLINTH, 0.12), (STRING, STRING + 0.3, 0.15), (HOUSE_TOP - 0.6, HOUSE_TOP, 0.35)):
            kit.prism(kit.offset(plan, out), z0, z1, WHITE)
        kit.gable(x0 - 0.4, x1 + 0.4, -WING_V - 0.4, WING_V + 0.4, HOUSE_TOP, WING_RISE, YELLOW, DARK)
        for v, turn in ((WING_V, 0.0), (-WING_V, 180.0)):
            with kit.frame((x0 + x1) / 2, v, turn=turn):
                half = (x1 - x0) / 2 + 0.4
                kit.prism([(-half, HOUSE_TOP), (half, HOUSE_TOP), (0.0, HOUSE_TOP + WING_RISE)], 0.0, 0.3, WHITE, axis="y")
                kit.prism([(-half + 0.9, HOUSE_TOP + 0.4), (half - 0.9, HOUSE_TOP + 0.4), (0.0, HOUSE_TOP + WING_RISE - 0.45)], 0.25, 0.4, YELLOW, axis="y")
                kit.prism([(1.2 * math.cos(math.pi * i / 10), HOUSE_TOP + 0.9 + 1.2 * math.sin(math.pi * i / 10)) for i in range(11)], 0.35, 0.5, DARK, axis="y")
    plan = [(-WING0, -CORE_V), (WING0, -CORE_V), (WING0, CORE_V), (-WING0, CORE_V)]
    for z0, z1, out in ((0.0, PLINTH, 0.12), (STRING, STRING + 0.3, 0.15), (HOUSE_TOP - 0.6, HOUSE_TOP, 0.35)):
        kit.prism(kit.offset(plan, out), z0, z1, WHITE)
    kit.hip(-WING0, WING0, -CORE_V - 0.3, CORE_V + 0.3, HOUSE_TOP, CORE_RISE, DARK)
    for s in (-1, 1):
        v0, v1 = sorted((s * CORE_V, s * PORTICO_V))
        kit.box(-WING0, v0, 0.0, WING0, v1, 0.4, WHITE)
        for u in COLUMNS:
            kit.column(u, s * 10.75, 0.4, TERRACE - 0.4, 0.5, WHITE, segments=10)
        kit.box(-WING0, v0, TERRACE, WING0, v1, TERRACE + 0.5, WHITE)
        line = [(-WING0, s * PORTICO_V), (WING0, s * PORTICO_V)]
        kit.strip(line if s > 0 else line[::-1], 0.0, 0.3, TERRACE + 0.5, TERRACE + 1.4, WHITE)


def bishops_house():
    with kit.frame(HOUSE_X, HOUSE_Y, turn=HOUSE_TURN):
        kit.carve(house_body, house_cuts)
        house_dress()


with kit.frame(AXIS):
    cathedral()
with kit.frame(OZ_X):
    ozerianska()
bishops_house()

kit.finish("pokrovsky_monastery")
