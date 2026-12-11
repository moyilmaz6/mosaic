import math

import kit

WALL, RECESS, STONE, LEAD, GLASS, GILT, MARBLE = "brick_red", "brick_red_shade", "travertine", "lead", "glass", "gilt", "marble"

HALF = 16.75
WEST, EAST = -7.8, 48.6
NARTHEX, WEST_BAY, EAST_BAY, BEMA = (WEST, 0.9), (0.9, 19.7), (19.7, 38.4), (38.4, EAST)
BODY = 12.6
SPRING, CROWN = 12.6, 19.0
PIER, PIER_OUT = 3.0, 1.2
PIERS_AT = ((WEST_BAY[0], 15.0), (EAST_BAY[0], 16.4), (EAST_BAY[1], 15.0))

DOME_Y, BASE_HALF, BASE_TOP = 29.05, 9.6, 20.5
DRUM_R, WINDOWS, HEAD, BAND_TOP, CORNICE = 8.5, 20, 24.4, 26.6, 27.0
PIER_TOP = 23.2
DOME_RISE, FINIAL = 3.6, 3.0

WEST_Y, WEST_A, WEST_B = 10.3, 7.4, 8.6
WEST_FOOT, WEST_TOP, WEST_RISE = 18.4, 20.8, 1.2

APSE_HALF = 6.5
APSE = [(-APSE_HALF, EAST), (-APSE_HALF / 2, EAST + APSE_HALF * 0.866), (APSE_HALF / 2, EAST + APSE_HALF * 0.866), (APSE_HALF, EAST)]
APSE_TOP = 13.0
CHAMBER_TOP = 10.5
BEMA_EAVES, BEMA_RISE = 14.0, 3.0

ATRIUM_EAVES, ATRIUM_RIDGE, ATRIUM_TOP, ARCADE_DEPTH = 7.0, 9.0, 7.6, 1.5
ATRIUM_NW, ATRIUM_SW = (-17.0, -51.8), (16.6, -47.9)
COURT = (-4.8, 4.8, -36.5, -15.4)

ANNEX = (-27.5, -17.0, -10.0, 16.2)
ANNEX_TOP = 6.8
PORCH = (-31.8, -26.0, -0.5, 8.6)
PORCH_TOP, PORCH_DOME = 8.2, 1.6


def arched(width, sill, head, u=0.0):
    return kit.opening(width, sill, head - width / 2, head, u=u)


def tympanum(y0, y1):
    arc = kit.segmental(y1, y0, SPRING, CROWN - SPRING, steps=16)
    points = [(y0, 0.0), (y1, 0.0)] + arc
    edges = [WALL, WALL] + [LEAD] * (len(arc) - 1) + [WALL]
    kit.prism(points, -HALF, HALF, WALL, axis="x", edges=edges)


def church():
    kit.box(-HALF, WEST, 0.0, HALF, BEMA[0], BODY, WALL, top=LEAD)
    kit.box(-6.3, BEMA[0] - 0.1, 0.0, 6.3, EAST, BEMA_EAVES, WALL)
    kit.lean_to(-6.3, 6.3, BEMA[0] - 0.1, EAST, BEMA_EAVES, BEMA_RISE, WALL, LEAD, "+y")
    for s, toward in ((-1, "-x"), (1, "+x")):
        x0, x1 = sorted((s * 6.2, s * HALF))
        kit.box(x0, BEMA[0] - 0.1, 0.0, x1, EAST, CHAMBER_TOP, WALL)
        kit.lean_to(x0, x1, BEMA[0] - 0.1, EAST, CHAMBER_TOP, BODY - CHAMBER_TOP, WALL, LEAD, toward)
    for y0, y1 in (WEST_BAY, EAST_BAY):
        tympanum(y0, y1)
    kit.box(-BASE_HALF, DOME_Y - BASE_HALF, BODY - 0.1, BASE_HALF, DOME_Y + BASE_HALF, BASE_TOP, WALL, top=LEAD)
    kit.prism(APSE, 0.0, APSE_TOP, WALL, cap=LEAD)


# The window rows of a bay `width` long from u0 on a flank: ground, gallery, and the tympanum's row rising under its arch.
def bay_windows(u0, width, arch):
    for k in range(4):
        kit.hole(arched(1.6, 1.4, 4.8, u0 + width * (k + 0.5) / 4), 0.8, RECESS, GLASS)
    for k in range(5):
        kit.hole(arched(1.8, 6.4, 10.2, u0 + width * (k + 0.5) / 5), 0.8, RECESS, GLASS)
    if arch:
        for k in range(5):
            f = (k + 0.5) / 5
            lift = 2.0 * math.sin(math.pi * f)
            kit.hole(arched(1.7, 12.0 + lift, 14.6 + lift, u0 + width * f), 0.8, RECESS, GLASS)


def flank(x, sign):
    a, b = ((x, EAST), (x, WEST)) if sign > 0 else ((x, WEST), (x, EAST))
    with kit.side(a, b):
        for (y0, y1), arch in ((NARTHEX, False), (WEST_BAY, True), (EAST_BAY, True), (BEMA, False)):
            u0 = EAST - y1 if sign > 0 else y0 - WEST
            bay_windows(u0, y1 - y0, arch)


def church_cuts():
    flank(-HALF, -1)
    flank(HALF, 1)
    for a, b in (((APSE_HALF, EAST), (HALF, EAST)), ((-HALF, EAST), (-APSE_HALF, EAST))):
        with kit.side(a, b) as length:
            for u in (0.3 * length, 0.7 * length):
                kit.hole(arched(1.8, 5.6, 9.4, u), 0.8, RECESS, GLASS)
            kit.hole([(length / 2 - 0.8, 1.2), (length / 2 + 0.8, 1.2), (length / 2 + 0.8, 3.2), (length / 2 - 0.8, 3.2)], 0.6, RECESS, GLASS)
    for a, b, width in ((APSE[0], APSE[1], 2.0), (APSE[1], APSE[2], 2.6), (APSE[2], APSE[3], 2.0)):
        with kit.side(a, b) as length:
            kit.hole(arched(width + 1.4, 1.6, 11.0, length / 2), 0.35, RECESS, WALL)
            kit.hole(arched(width, 3.0, 10.2, length / 2), 0.9, RECESS, GLASS)


def piers():
    for y, top in PIERS_AT:
        for s in (-1, 1):
            x0, x1 = sorted((s * (HALF - 0.1), s * (HALF + PIER_OUT)))
            kit.box(x0, y - PIER / 2, 0.0, x1, y + PIER / 2, top, WALL, top=LEAD)


def cornices():
    for s in (-1, 1):
        x0, x1 = sorted((s * (HALF + 0.35), s * (HALF - 0.3)))
        kit.box(x0, NARTHEX[0], BODY - 0.6, x1, NARTHEX[1], BODY - 0.1, STONE)
        kit.box(x0, BEMA[0], CHAMBER_TOP - 0.6, x1, BEMA[1], CHAMBER_TOP - 0.1, STONE)
        for y0, y1 in (WEST_BAY, EAST_BAY):
            arc = kit.segmental(y1, y0, SPRING - 0.5, CROWN - SPRING, steps=16)
            outer = [(y, z + 0.5) for y, z in kit.segmental(y1 + 0.3, y0 - 0.3, SPRING - 0.5, CROWN - SPRING, steps=16)]
            kit.prism(outer + arc[::-1], x0, x1, STONE, axis="x")
    kit.prism(kit.offset(APSE + [(0.0, EAST - 2.0)], 0.35), APSE_TOP - 0.6, APSE_TOP - 0.1, STONE)


PLINTH = 0.9


def plinth():
    outline = [(-HALF, WEST), (-HALF, EAST)] + APSE + [(HALF, EAST), (HALF, WEST)]
    kit.strip(outline, -0.1, 0.12, 0.0, PLINTH, STONE)


def drum():
    path = kit.Arc(DRUM_R, y=DOME_Y)
    kit.openings(path, WINDOWS, BASE_TOP, BAND_TOP, 1.5, BASE_TOP + 0.6, HEAD, STONE, GLASS, depth=0.5, back=0.8, arch=True)
    bay = 360.0 / WINDOWS
    for k in range(WINDOWS):
        t = math.radians(k * bay)
        with kit.frame(DRUM_R * math.sin(t), DOME_Y + DRUM_R * math.cos(t), turn=k * bay):
            kit.prism([(-0.6, BASE_TOP), (0.9, BASE_TOP), (0.9, PIER_TOP - 0.5), (-0.6, PIER_TOP)], -0.55, 0.55, WALL, axis="x")
    kit.ring(DRUM_R - 1.0, DRUM_R + 0.5, BAND_TOP, CORNICE, STONE, y=DOME_Y, segments=64)
    kit.cap(DRUM_R + 0.25, CORNICE, DOME_RISE, LEAD, y=DOME_Y, segments=64, steps=12)
    kit.alem(0.0, DOME_Y, CORNICE + DOME_RISE - 0.1, FINIAL)


def west_dome():
    ring = kit.Ellipse(WEST_A, WEST_B, y=WEST_Y)
    kit.box(-WEST_A - 0.3, WEST_Y - WEST_B - 0.3, BODY - 0.1, WEST_A + 0.3, WEST_Y + WEST_B + 0.3, WEST_FOOT, WALL, top=LEAD)
    kit.openings(ring, 16, WEST_FOOT, WEST_TOP, 1.1, WEST_FOOT + 0.5, WEST_TOP - 0.5, WALL, RECESS, depth=0.4, back=0.6, arch=True)
    squash = (WEST_B + 0.35) / (WEST_A + 0.35)
    kit.lathe([(WEST_A + 0.35, WEST_TOP), (WEST_A + 0.35, WEST_TOP + 0.3), (0.0, WEST_TOP + 0.3 + WEST_RISE)], LEAD, y=WEST_Y, segments=40, squash=squash)


def atrium_outline():
    return [ATRIUM_NW, ATRIUM_SW, (ATRIUM_SW[0], WEST + 0.1), (ATRIUM_NW[0], WEST + 0.1)]


def court_outline():
    x0, x1, y0, y1 = COURT
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def atrium():
    kit.prism(atrium_outline(), 0.0, ATRIUM_EAVES, WALL)


def atrium_cuts():
    x0, x1, y0, y1 = COURT
    m = ARCADE_DEPTH + 0.1
    kit.box(x0 - m, y0 - m, -1.0, x1 + m, y1 + m, ATRIUM_EAVES + 1.0, WALL)
    nw, sw = ATRIUM_NW, ATRIUM_SW
    with kit.side(sw, nw) as length:
        kit.hole(arched(3.2, 0.0, 5.6, length / 2), 1.2, RECESS, GLASS)
        for u in (0.2 * length, 0.35 * length, 0.65 * length, 0.8 * length):
            kit.hole(arched(1.3, 2.6, 5.0, u), 0.6, RECESS, GLASS)
    with kit.side((sw[0], WEST), sw) as length:
        for k in range(6):
            kit.hole(arched(1.3, 2.6, 5.0, length * (k + 0.5) / 6), 0.6, RECESS, GLASS)


# The atrium's ranges under pitched lead roofs, the court's tall arcades.
def atrium_trim():
    outer, court = atrium_outline(), court_outline()
    ridge = [((a + c) / 2, (b + d) / 2) for (a, b), (c, d) in zip(outer, court)]
    kit.loft([(ATRIUM_EAVES, outer), (ATRIUM_RIDGE, ridge), (ATRIUM_TOP, court)], LEAD)
    x0, x1, y0, y1 = COURT
    for a, b, count in (((x0, y1), (x0, y0), 5), ((x0, y0), (x1, y0), 3), ((x1, y0), (x1, y1), 5), ((x1, y1), (x0, y1), 3)):
        kit.openings(kit.Line(a, b), count, 0.0, ATRIUM_TOP, 2.6, 0.0, 6.0, WALL, RECESS, depth=1.1, back=ARCADE_DEPTH - 1.1, arch=True)
    kit.strip(atrium_outline() + atrium_outline()[:1], -0.1, 0.35, ATRIUM_EAVES - 0.5, ATRIUM_EAVES, STONE)


def annex():
    x0, x1, y0, y1 = ANNEX
    kit.box(x0, y0, 0.0, x1 + 0.1, y1, ANNEX_TOP, WALL, top=LEAD)


def annex_cuts():
    x0, x1, y0, y1 = ANNEX
    with kit.side((x0, y0), (x0, y1)) as length:
        kit.hole(arched(2.6, 0.0, 4.4, 0.85 * length), 0.6, STONE, GLASS)


def porch():
    x0, x1, y0, y1 = PORCH
    kit.box(x0, y0, 0.0, x1, y1, PORCH_TOP, MARBLE, top=LEAD)


def porch_cuts():
    x0, x1, y0, y1 = PORCH
    with kit.side((x0, y0), (x0, y1)) as length:
        kit.hole(arched(5.0, 0.0, 6.6, length / 2), 3.2, MARBLE, GLASS)
    for a, b in (((x1, y0), (x0, y0)), ((x0, y1), (x1, y1))):
        with kit.side(a, b) as length:
            kit.hole(arched(3.0, 0.0, 5.6, 2.4), 2.4, MARBLE, MARBLE)


# The marble porch's cornice and its low lead dome.
def porch_trim():
    x0, x1, y0, y1 = PORCH
    kit.strip([(x1, y0), (x0, y0), (x0, y1), (x1, y1)], -0.1, 0.35, PORCH_TOP - 0.6, PORCH_TOP, MARBLE)
    cx, cy, r = (x0 + x1) / 2, (y0 + y1) / 2, min(x1 - x0, y1 - y0) / 2 - 0.4
    kit.cylinder(r, PORCH_TOP, PORCH_TOP + 0.5, MARBLE, cx, cy, segments=24)
    kit.cap(r, PORCH_TOP + 0.5, PORCH_DOME, LEAD, cx, cy, segments=32, steps=6)


kit.carve(church, church_cuts)
cornices()
plinth()
piers()
drum()
west_dome()
kit.carve(atrium, atrium_cuts)
atrium_trim()
kit.carve(annex, annex_cuts)
kit.carve(porch, porch_cuts)
porch_trim()

kit.finish("hagia_irene")
