import math

import kit

STONE, SHADE, VOID, ROOF, LEAD, WHITE, GILT = "limestone", "limestone_shade", "void", "brick_red", "lead", "travertine", "gilt"

HALF, Y0, Y1 = 15.22, -20.55, 21.25
NAVE = 6.5
AISLE_EAVES, AISLE_TOP, NAVE_EAVES, RIDGE = 7.0, 9.6, 13.0, 16.0
BAYS = 7
OVER, SLAB = 0.55, 0.3
PORTAL_BAY = 4

MX, MY = 7.55, -32.65
BASE, BASE_TOP = 1.65, 8.9
BAND_R = 1.55
COLLAR_FOOT, COLLAR_R = 10.7, 1.38
RING_FOOT, RING_TOP, RING_R = 11.5, 11.75, 1.47
SHAFT_R, SHAFT_TOP = 1.25, 16.0
BALCONY, BALCONY_R, PARAPET_TOP = 17.1, 1.75, 18.3
PETEK_R, PETEK_TOP, CORNICE_TOP = 0.95, 20.95, 21.25
CONE_R, CONE_TOP, ALEM_TOP = 1.1, 24.75, 26.0

SECTION = [(-HALF, 0.0), (HALF, 0.0), (HALF, AISLE_EAVES), (NAVE, AISLE_TOP), (NAVE, NAVE_EAVES), (0.0, RIDGE), (-NAVE, NAVE_EAVES), (-NAVE, AISLE_TOP), (-HALF, AISLE_EAVES)]
EDGES = [STONE, STONE, ROOF, STONE, ROOF, ROOF, STONE, ROOF, STONE]


def bay_y(k):
    return Y0 + (k + 0.5) * (Y1 - Y0) / BAYS


def hole(u, width, sill, spring, crown, depth, back=VOID):
    kit.hole(kit.opening(width, sill, spring, crown, u=u), depth, SHADE, back)


def arched(u, width, sill, crown, depth, back=VOID):
    hole(u, width, sill, crown - width / 2, crown, depth, back)


def bay_window(u):
    arched(u, 2.6, 0.6, 5.4, 0.35, SHADE)
    arched(u, 1.7, 1.3, 4.85, 1.0)


def triple(u, sill):
    arched(u, 1.4, sill, sill + 2.6, 0.9)
    for s in (-1, 1):
        arched(u + s * 1.9, 1.1, sill, sill + 2.0, 0.9)


def portal_block(y):
    kit.box(HALF - 0.1, y - 2.3, 0.0, HALF + 0.5, y + 2.3, 5.9, STONE)
    kit.prism([(y - 2.45, 5.9), (y + 2.45, 5.9), (y, 6.7)], HALF - 0.1, HALF + 0.6, STONE, axis="x")


def hall():
    kit.prism(SECTION, Y0, Y1, STONE, axis="y", edges=EDGES)
    portal_block(bay_y(PORTAL_BAY))


def hall_cuts():
    for k in range(BAYS):
        y = bay_y(k)
        with kit.side((HALF, Y1), (HALF, Y0)):
            if k != PORTAL_BAY:
                bay_window(Y1 - y)
        with kit.side((-HALF, Y0), (-HALF, Y1)):
            bay_window(y - Y0)
        for x, a, b in ((NAVE, Y1, Y0), (-NAVE, Y0, Y1)):
            with kit.side((x, a), (x, b)):
                arched(abs(a - y), 1.4, AISLE_TOP + 0.5, NAVE_EAVES - 0.65, 0.8)
    y = bay_y(PORTAL_BAY)
    with kit.side((HALF + 0.5, y + 2.3), (HALF + 0.5, y - 2.3)):
        arched(2.3, 3.0, 0.0, 5.2, 0.45, SHADE)
        arched(2.3, 2.0, 0.0, 4.3, 1.6)
    with kit.side((HALF, Y0), (-HALF, Y0)):
        triple(HALF, AISLE_TOP + 0.3)
        kit.hole(kit.trace(kit.Polygon(0.65, 12, x=HALF, y=14.45)), 0.7, SHADE, VOID)
        for s in (-1, 1):
            bay_window(HALF + s * (NAVE + HALF) / 2)
    with kit.side((-HALF, Y1), (HALF, Y1)):
        triple(HALF, AISLE_TOP + 0.3)
        kit.hole(kit.trace(kit.Polygon(0.65, 12, x=HALF, y=14.45)), 0.7, SHADE, VOID)
        for s in (-1, 1):
            bay_window(HALF + s * (NAVE + HALF) / 2)
            arched(HALF + s * 3.0, 1.5, 1.8, 4.95, 1.0)


# A tiled roof plane from the eave line (x, z) up to `top`, SLAB thick, overhanging `over` at the eave and `ends` past y0 and y1.
def slab(eave, top, over, ends):
    dx, dz = top[0] - eave[0], top[1] - eave[1]
    length = math.hypot(dx, dz)
    low = (eave[0] - dx / length * over, eave[1] - dz / length * over)
    kit.prism([low, top, (top[0], top[1] + SLAB), (low[0], low[1] + SLAB)], Y0 - ends, Y1 + ends, ROOF, axis="y")


def roofs():
    for s in (-1, 1):
        slab((s * NAVE, NAVE_EAVES), (0.0, RIDGE), OVER, 0.45)
        slab((s * HALF, AISLE_EAVES), (s * NAVE, AISLE_TOP), OVER, 0.35)
        kit.box(min(s * HALF, s * (HALF + 0.25)), Y0, AISLE_EAVES - 0.45, max(s * HALF, s * (HALF + 0.25)), Y1, AISLE_EAVES, STONE)
        kit.box(min(s * NAVE, s * (NAVE + 0.25)), Y0, NAVE_EAVES - 0.45, max(s * NAVE, s * (NAVE + 0.25)), Y1, NAVE_EAVES, STONE)


def square(h, n):
    out = []
    for i in range(n):
        t = math.radians(45.0 + 360.0 * i / n)
        c, s = math.cos(t), math.sin(t)
        f = h / max(abs(c), abs(s))
        out.append((MX + f * c, MY + f * s))
    return out


def polygon(r, n, start):
    return [(MX + r * math.cos(math.radians(start + 360.0 * i / n)), MY + r * math.sin(math.radians(start + 360.0 * i / n))) for i in range(n)]


def minaret():
    kit.box(MX - BASE, MY - BASE, 0.0, MX + BASE, MY + BASE, BASE_TOP, STONE)
    kit.loft([(BASE_TOP, square(BASE, 16), ROOF), (COLLAR_FOOT, polygon(BAND_R, 16, 45.0 + 11.25))], ROOF, cap=STONE, smooth=False)
    kit.cylinder(COLLAR_R, COLLAR_FOOT - 0.05, RING_FOOT, STONE, MX, MY, segments=24)
    kit.cylinder(RING_R, RING_FOOT, RING_TOP, STONE, MX, MY, segments=24)
    kit.cylinder(SHAFT_R, RING_TOP, SHAFT_TOP, STONE, MX, MY, segments=24)
    steps = [SHAFT_R, 1.42, 1.58, BALCONY_R]
    rise = (BALCONY - SHAFT_TOP) / len(steps)
    profile = []
    for i, r in enumerate(steps):
        profile += [(r, SHAFT_TOP + i * rise, STONE), (r, SHAFT_TOP + (i + 1) * rise - 0.06, SHADE)]
    profile[-1] = (BALCONY_R, BALCONY, STONE)
    kit.lathe(profile, STONE, MX, MY, segments=16, smooth=False)
    kit.ring(BALCONY_R - 0.2, BALCONY_R, BALCONY, PARAPET_TOP, WHITE, MX, MY, segments=24)
    kit.cylinder(PETEK_R, BALCONY, PETEK_TOP, STONE, MX, MY, segments=24)
    kit.cylinder(PETEK_R + 0.13, PETEK_TOP, CORNICE_TOP, STONE, MX, MY, segments=24)
    kit.lathe([(CONE_R, CORNICE_TOP), (0.0, CONE_TOP)], LEAD, MX, MY, segments=24)
    kit.cylinder(0.12, CONE_TOP - 0.2, ALEM_TOP - 0.2, GILT, MX, MY, segments=8)
    for z, r in ((CONE_TOP + 0.3, 0.26), (CONE_TOP + 0.75, 0.21), (ALEM_TOP - 0.18, 0.18)):
        kit.blob(r, r, GILT, MX, MY, z, segments=10, steps=4)


kit.carve(hall, hall_cuts)
roofs()
minaret()

kit.finish("kesik_minare")
