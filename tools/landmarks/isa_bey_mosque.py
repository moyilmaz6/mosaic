import math

import kit

MARBLE, MSHADE, STONE, SHADE, VOID, LEAD, BRICK = "marble", "marble_shade", "travertine", "travertine_shade", "void", "lead", "brick_red"

HE, HW, HN, HS = -25.35, 25.58, -10.3, 10.46
AISLE = (HN + HS) / 2
EAVES, RIDGE, OVER = 13.5, 17.0, 0.4
CLAD = 1.0

TX, THALF, TOWER_TOP = 0.6, 5.2, 17.9
DOMES = ((-4.7, 4.85), (4.7, 4.5))
DRUM, DOME_RISE = 1.3, 0.88

NW, NE = (25.05, -46.2), (-25.51, -45.0)
COURT_TOP, COURT_WALL = 11.5, 1.4
GATE_U = 24.4

PY0, PY1, PORTAL_TOP, PORTAL_OUT = -15.3, -10.3, 14.2, 0.9
LANDING_Z, LANDING_OUT, FLIGHT = 2.6, 2.4, 5.0

EY0, EY1, EAST_TOP = -15.8, -10.3, 12.6

MX, MY = 23.4, -15.4
BASE_HALF, BASE_TOP = 2.0, 14.6
OCT_TOP = 17.6
SHAFT_R, SHAFT_TOP = 1.35, 28.6
CORBEL_R, CORBEL_TOP, STUMP_TOP = 1.95, 29.9, 30.6

PIERS = (TX - 4.6, TX + 4.6)
PIER_TOP = 11.6

COLUMN_X, COLUMN_Y = (17.7, -17.1), -37.6
COLUMNS = (
    [(COLUMN_X[0], y, h) for y, h in ((-17.1, 5.6), (-23.8, 2.4), (-30.6, 5.6))]
    + [(x, COLUMN_Y, h) for x, h in ((17.7, 5.6), (10.7, 3.1), (3.8, 5.6), (-3.2, 1.6), (-10.2, 5.6), (-17.1, 5.6))]
    + [(COLUMN_X[1], y, h) for y, h in ((-30.6, 2.8), (-23.8, 5.6), (-17.1, 5.6))]
)

FOUNTAIN = (1.4, -25.5)


def rect(u0, u1, z0, z1):
    return [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]


def pointed(u, width, sill, spring):
    return kit.opening(width, sill, spring, spring + width * 0.75, u=u)


def gable_pair(x0, x1, colour):
    for y0, y1 in ((HN, AISLE), (AISLE, HS)):
        kit.prism([(y0, EAVES), (y1, EAVES), ((y0 + y1) / 2, RIDGE)], x0, x1, colour, axis="x", edges=[colour, LEAD, LEAD])


def hall():
    kit.box(HE, HN, 0.0, HW - CLAD, HS, EAVES, STONE)
    kit.box(HW - CLAD - 0.05, HN, 0.0, HW, HS, EAVES, MARBLE)
    gable_pair(HE, HW - CLAD, STONE)
    gable_pair(HW - CLAD - 0.05, HW, MARBLE)
    kit.box(TX - THALF, HN, 0.0, TX + THALF, HS, TOWER_TOP, STONE)


def wing_bays(count):
    wing = [(HE + 1.6, TX - THALF - 1.2), (TX + THALF + 1.2, HW - 1.6)]
    return [x0 + (x1 - x0) * (i + 0.5) / count for x0, x1 in wing for i in range(count)]


def hall_cuts():
    with kit.side((HE, HS), (HW, HS)):
        for x in wing_bays(4):
            kit.hole(pointed(x - HE, 1.5, 8.4, 10.2), 0.8, SHADE, VOID)
            kit.hole(rect(x - HE - 0.8, x - HE + 0.8, 2.4, 4.8), 0.8, SHADE, VOID)
        for s in (-1, 1):
            kit.hole(pointed(TX - HE + s * 2.4, 1.4, 9.4, 11.0), 0.8, SHADE, VOID)
    with kit.side((HW, HN), (HE, HN)):
        for x in wing_bays(4):
            kit.hole(pointed(HW - x, 1.5, 7.6, 9.4), 0.8, SHADE, VOID)
        for x in wing_bays(2):
            kit.hole(pointed(HW - x, 2.2, 0.0, 3.3), 0.9, SHADE, VOID)
        u = HW - TX
        for s in (-1, 0, 1):
            kit.hole(pointed(u + s * 2.6, 2.2, 0.0, 3.5), 1.2, SHADE, VOID)
        for s in (-1, 1):
            kit.hole(pointed(u + s * 1.9, 1.3, 7.2, 8.8), 0.8, SHADE, VOID)
        kit.hole(kit.trace(kit.Polygon(0.6, 12, x=u, y=8.6)), 0.7, SHADE, VOID)
        kit.hole(pointed(u, 1.3, 11.2, 12.8), 0.8, SHADE, VOID)
    with kit.side((HW, HS), (HW, HN)) as length:
        for u in (length * 0.27, length * 0.73):
            kit.hole(rect(u - 0.85, u + 0.85, 2.6, 5.0), 0.9, MSHADE, VOID)
            kit.hole(rect(u - 0.7, u + 0.7, 8.4, 10.6), 0.9, MSHADE, VOID)
            kit.hole(pointed(u, 1.0, 14.0, 14.7), 0.6, MSHADE, VOID)
    with kit.side((HE, HN), (HE, HS)) as length:
        for u in (length * 0.27, length * 0.73):
            kit.hole(pointed(u, 1.4, 8.4, 10.2), 0.8, SHADE, VOID)
            kit.hole(pointed(u, 0.9, 14.0, 14.6), 0.6, SHADE, VOID)


def hall_trim():
    with kit.side((HW, HS), (HW, HN)) as length:
        for u in (length * 0.27, length * 0.73):
            kit.surround(rect(u - 0.85, u + 0.85, 2.6, 5.0), 0.35, 0.15, MARBLE)
            kit.surround(rect(u - 0.7, u + 0.7, 8.4, 10.6), 0.3, 0.15, MARBLE)
            arch = kit.segmental(u - 1.5, u + 1.5, 5.45, 0.9, steps=6)
            for i, ((a0, z0), (a1, z1)) in enumerate(zip(arch, arch[1:])):
                kit.relief(min(a0, a1), max(a0, a1), min(z0, z1) - 0.1, max(z0, z1) + 0.5, 0.2, MSHADE if i % 2 else MARBLE)
            kit.relief(u - 0.95, u + 0.95, 10.75, 11.55, 0.35, MARBLE, bottom=True)
    for side in (HE, HW):
        for y0, y1 in ((HN, AISLE), (AISLE, HS)):
            kit.box(side - OVER if side == HE else side, y0 - OVER, EAVES - 0.35, side if side == HE else side + OVER, y1 + OVER, EAVES, STONE if side == HE else MARBLE)
    kit.box(TX - THALF - 0.3, HN - 0.3, TOWER_TOP, TX + THALF + 0.3, HS + 0.3, TOWER_TOP + 0.45, STONE)
    for y, r in DOMES:
        kit.domed(TX, y, TOWER_TOP + 0.45, r, r * DOME_RISE, DRUM, BRICK, LEAD, windows=(0.8, 0.2, 1.1))
        kit.alem(TX, y, TOWER_TOP + 0.45 + DRUM + 0.3 + r * DOME_RISE, 1.5, LEAD)
    for x in PIERS:
        kit.box(x - 0.6, HN - 1.3, 0.0, x + 0.6, HN + 0.1, PIER_TOP, STONE)
        kit.prism([(HN - 1.3, PIER_TOP), (HN + 0.1, PIER_TOP), (HN + 0.1, PIER_TOP + 1.3)], x - 0.6, x + 0.6, STONE, axis="x")


def court_line():
    return [(HW, HN), NW, NE, (HE, HN)]


def court():
    kit.strip(court_line(), -COURT_WALL, 0.0, 0.0, COURT_TOP, STONE)
    kit.strip(court_line()[:2], -0.6, 0.0, 0.0, COURT_TOP, MARBLE)
    kit.box(HE - 0.6, EY0, 0.0, HE + 1.6, EY1, EAST_TOP, STONE)


def court_cuts():
    with kit.side((HW, HN), NW):
        for u in (10.0, 20.3):
            kit.hole(rect(u - 0.8, u + 0.8, 2.4, 4.6), 0.8, MSHADE, VOID)
            kit.hole(pointed(u, 1.3, 6.4, 8.0), 0.8, MSHADE, VOID)
    with kit.side(NW, NE) as length:
        for k in range(6):
            u = length * (k + 0.5) / 6
            if abs(u - GATE_U) > 4.0:
                kit.hole(pointed(u, 1.3, 5.6, 7.2), 0.8, SHADE, VOID)
        kit.hole(pointed(GATE_U, 2.6, 0.0, 3.4), 4.0, SHADE, VOID)
    with kit.side((HE - 0.6, EY0), (HE - 0.6, EY1)) as length:
        kit.hole(pointed(length / 2, 2.6, 0.0, 3.6), 4.0, SHADE, VOID)
    with kit.side(NE, (HE, HN)):
        for u in (6.0, 14.0, 22.0):
            kit.hole(pointed(u, 1.3, 5.6, 7.2), 0.8, SHADE, VOID)


def portal():
    kit.box(HW - 0.2, PY0, 0.0, HW + PORTAL_OUT, PY1, PORTAL_TOP, MARBLE)


def portal_cuts():
    with kit.side((HW + PORTAL_OUT, PY1), (HW + PORTAL_OUT, PY0)) as length:
        u = length / 2
        kit.hole(rect(u - 2.3, u + 2.3, LANDING_Z, 12.4), 0.4, MSHADE, MSHADE)
        kit.hole(pointed(u, 3.4, LANDING_Z, 7.4), 1.8, MSHADE, MSHADE)
        kit.hole(rect(u - 0.9, u + 0.9, LANDING_Z, LANDING_Z + 3.2), 2.8, MSHADE, VOID)


def portal_trim():
    with kit.side((HW + PORTAL_OUT, PY1), (HW + PORTAL_OUT, PY0)) as length:
        u = length / 2
        for k in range(7):
            z = 8.0 + 0.6 * k
            kit.relief(u - 2.3, u + 2.3, z, z + 0.3, -0.15, MARBLE if k % 2 else MSHADE)


def stair():
    y0, y1 = PY0 + 1.0, PY1 - 1.0
    x0, x1 = HW + PORTAL_OUT, HW + PORTAL_OUT + LANDING_OUT
    kit.box(x0 - 0.1, y0, 0.0, x1, y1, LANDING_Z, STONE)
    steps = 10
    for k in range(steps):
        z = LANDING_Z * (k + 1) / (steps + 1)
        reach = FLIGHT * (steps - k) / steps
        kit.box(x0 - 0.1, y0 - reach, 0.0, x1, y0, z, STONE)
        kit.box(x0 - 0.1, y1, 0.0, x1, y1 + reach, z, STONE)


def minaret():
    kit.box(MX - BASE_HALF, MY - BASE_HALF, 0.0, MX + BASE_HALF, MY + BASE_HALF, BASE_TOP, MARBLE)
    eight = kit.Polygon(BASE_HALF / math.cos(math.pi / 8), 8, start=22.5, x=MX, y=MY)
    kit.prism(kit.trace(kit.Polygon(BASE_HALF / math.cos(math.pi / 8) + 0.15, 8, start=22.5, x=MX, y=MY)), BASE_TOP, BASE_TOP + 0.35, STONE)
    kit.openings(eight, 8, BASE_TOP + 0.35, OCT_TOP, 1.0, BASE_TOP + 0.8, OCT_TOP - 0.5, STONE, VOID, depth=0.3, back=0.4, arch=True)
    kit.prism(kit.trace(kit.Polygon(BASE_HALF / math.cos(math.pi / 8) + 0.15, 8, start=22.5, x=MX, y=MY)), OCT_TOP, OCT_TOP + 0.35, STONE)
    kit.lathe([(BASE_HALF - 0.2, OCT_TOP + 0.3), (SHAFT_R, OCT_TOP + 1.1)], BRICK, MX, MY, segments=24)
    kit.cylinder(SHAFT_R, OCT_TOP + 1.05, SHAFT_TOP, BRICK, MX, MY, segments=24)
    for z in (21.4, 25.0):
        kit.ring(SHAFT_R - 0.05, SHAFT_R + 0.1, z, z + 0.35, STONE, MX, MY, segments=24)
    corbel = [(SHAFT_R - 0.05, SHAFT_TOP - 0.05), (SHAFT_R + 0.15, SHAFT_TOP + 0.35), (SHAFT_R + 0.35, SHAFT_TOP + 0.45), (CORBEL_R - 0.2, SHAFT_TOP + 0.85), (CORBEL_R, CORBEL_TOP)]
    kit.lathe(corbel, STONE, MX, MY, segments=24, smooth=False)
    kit.ring(CORBEL_R - 0.4, CORBEL_R, CORBEL_TOP - 0.05, CORBEL_TOP + 0.3, STONE, MX, MY, segments=24)
    kit.cylinder(CORBEL_R - 0.4, CORBEL_TOP - 0.05, CORBEL_TOP + 0.1, SHADE, MX, MY, segments=24)
    for k in range(10):
        t = math.radians(36.0 * k + 9.0)
        px, py = MX + (CORBEL_R - 0.2) * math.cos(t), MY + (CORBEL_R - 0.2) * math.sin(t)
        top = STUMP_TOP - (0.45 if k % 3 == 1 else 0.0) - (0.25 if k % 4 == 2 else 0.0)
        kit.bar((px, py, CORBEL_TOP + 0.25), (px, py, top), 0.27, BRICK)


def columns():
    for x, y, h in COLUMNS:
        full = h > 5.0
        kit.column(x, y, 0.0, h, 0.5, MARBLE, segments=10, capital=full)


def fountain():
    kit.prism(kit.trace(kit.Polygon(1.7, 8, start=22.5, x=FOUNTAIN[0], y=FOUNTAIN[1])), 0.0, 1.0, MARBLE)


kit.carve(hall, hall_cuts)
hall_trim()
kit.carve(court, court_cuts)
kit.carve(portal, portal_cuts)
portal_trim()
stair()
minaret()
columns()
fountain()

kit.finish("isa_bey_mosque")
