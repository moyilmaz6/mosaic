import kit

BLUE, RECESS, WHITE, YELLOW, GOLD, GREEN, GLASS = "azure", "azure_shade", "marble", "ochre", "gold", "emerald", "glass"

NW, SW, SE, NE = (-8.35, -5.25), (8.32, -5.64), (7.38, 7.0), (-9.29, 6.67)
BODY = [NW, SW, SE, NE]
NIB = [(-8.11, -8.27), (-4.63, -8.01), (-4.85, -5.24), NW]
NIB_TOP = 7.2

AXIS, FRONT_N, FRONT_S = 0.4, -4.8, 5.6
DOME_X, DOME_Y = AXIS, 1.2
ARM = 2.8
SIDE_N, SIDE_S = -8.2, 7.4

STOREY, BAND, CORNICE, EAVES = 5.1, 9.4, 12.45, 12.95
HIP_TOP, HIP_IN = 14.1, 2.6
RIDGE_RISE = 1.9

GATE_W, GATE_SPRING = 2.8, 3.0
CORNER, PIER, MIDDLE = 0.5, 0.45, 1.65

CREST = [(0.6, 13.35), (1.0, 13.55), (1.4, 13.85), (1.8, 14.25), (2.2, 14.5), (2.6, 14.55), (2.9, 14.4)]
CREST_RISE = 1.6
CANOPY = [(2.6, 5.1), (2.5, 5.6), (2.25, 6.05), (1.85, 6.45), (1.35, 6.75), (0.85, 6.95), (0.45, 7.15), (0.15, 7.45), (0.0, 7.7)]

DRUM_R, DRUM_BASE, DRUM_TOP = 2.9, 14.1, 20.0
DOME = [(2.95, 20.4), (3.1, 20.9), (3.2, 21.5), (3.25, 22.1), (3.2, 22.7), (2.95, 23.25), (2.5, 23.7), (1.85, 24.1), (1.25, 24.35), (0.95, 24.5), (0.9, 24.6)]
LANTERN_R, LANTERN_TOP = 1.05, 26.4
CUPOLA = [(1.2, 26.7), (1.3, 27.1), (1.25, 27.5), (1.0, 27.9), (0.65, 28.25), (0.35, 28.55), (0.22, 28.8), (0.3, 29.0), (0.3, 29.2), (0.12, 29.4), (0.0, 29.45)]
CROSS_TOP = 32.4

FINIAL = [(0.14, 0.0), (0.14, 0.55), (0.38, 0.7), (0.42, 0.95), (0.38, 1.2), (0.14, 1.35), (0.0, 1.85)]


def on(a, b, x):
    t = (x - a[0]) / (b[0] - a[0])
    return (x, a[1] + t * (b[1] - a[1]))


# The two fronts over the gate as wall faces, the outside on the left of a to b.
FRONTS = [(on(NW, SW, FRONT_S), on(NW, SW, FRONT_N)), (on(NE, SE, FRONT_N), on(NE, SE, FRONT_S))]
NORTH = (NW, NE)
SOUTH = (SE, SW)


def arch(width, sill, crown, u):
    return kit.opening(width, sill, crown - width / 2, crown, u=u)


def bays(length):
    mid = length / 2
    side = (CORNER + mid - MIDDLE - PIER) / 2
    return mid, (side, length - side)


def crest(length):
    left = [(0.0, 13.3)] + CREST
    right = [(length - u, z) for u, z in left]
    arc = kit.segmental(length - CREST[-1][0], CREST[-1][0], CREST[-1][1], CREST_RISE, steps=14)[1:-1]
    return right + arc + left[::-1]


def canopy(mid):
    outer = [(mid - d, z) for d, z in CANOPY] + [(mid + d, z) for d, z in reversed(CANOPY[:-1])]
    inner = [(u, z - 0.3) for u, z in reversed(outer)]
    kit.prism(outer + inner, 0.2, 1.3, GOLD, axis="y")
    kit.lathe([(r, CANOPY[-1][1] - 0.1 + z) for r, z in FINIAL], GOLD, mid, 0.75, segments=8)


def turret(u, v):
    kit.box(u - 0.45, v - 0.9, EAVES - 0.05, u + 0.45, v, EAVES + 1.35, WHITE)
    kit.lathe([(0.58, EAVES + 1.35), (0.58, EAVES + 1.5), (0.42, EAVES + 1.85), (0.0, EAVES + 2.15)], GREEN, u, v - 0.45, segments=16)
    kit.lathe([(r, EAVES + 2.05 + z) for r, z in FINIAL], GOLD, u, v - 0.45, segments=8)


def front_body(length):
    mid, _ = bays(length)
    kit.box(0.0, -0.3, 0.0, length, 0.2, CORNICE, BLUE)
    top = crest(length)
    kit.prism([(0.0, EAVES - 0.05), (length, EAVES - 0.05)] + top, -0.9, 0.25, BLUE, axis="y", edges=[BLUE, BLUE] + [GOLD] * (len(top) - 1) + [BLUE])


def front_cuts(length):
    mid, sides = bays(length)
    for u in sides:
        kit.hole(arch(1.1, 1.4, 3.6, u), 0.3, RECESS, YELLOW)
        kit.hole(arch(1.0, 6.0, 8.2, u), 0.7, RECESS, GLASS)
        kit.hole(arch(1.0, 9.9, 12.0, u), 0.7, RECESS, GLASS)
    kit.hole(arch(1.1, 8.0, 9.9, mid), 0.7, RECESS, GLASS)
    kit.hole(arch(2.0, 10.3, 12.3, mid), 0.35, RECESS, YELLOW)


def front_trim(length):
    mid, sides = bays(length)
    for u0, u1 in ((0.0, CORNER), (mid - MIDDLE - PIER, mid - MIDDLE), (mid + MIDDLE, mid + MIDDLE + PIER), (length - CORNER, length)):
        kit.box(u0, -0.1, 0.0, u1, 0.45, CORNICE, WHITE)
    kit.box(0.0, -0.1, STOREY - 0.4, length, 0.6, STOREY, WHITE)
    for u0, u1 in ((0.0, mid - MIDDLE), (mid + MIDDLE, length)):
        kit.box(u0, -0.1, BAND - 0.3, u1, 0.4, BAND, WHITE)
    kit.box(-0.15, -0.3, CORNICE, length + 0.15, 0.65, EAVES, WHITE)
    g = GATE_W / 2
    for u0, u1 in ((mid - g - 0.4, mid - g), (mid + g, mid + g + 0.4)):
        kit.box(u0, -0.1, 0.0, u1, 0.45, GATE_SPRING, WHITE)
    ring = kit.segmental(mid + g + 0.4, mid - g - 0.4, GATE_SPRING, g + 0.4, steps=16)
    hollow = kit.segmental(mid - g, mid + g, GATE_SPRING, g, steps=16)
    kit.prism(ring + hollow, -0.1, 0.45, WHITE, axis="y")
    for u in sides:
        for sill, crown in ((6.0, 8.2), (9.9, 12.0)):
            kit.surround(arch(1.0, sill, crown, u), 0.22, 0.4, WHITE)
        kit.surround(arch(1.1, 1.4, 3.6, u), 0.2, 0.4, WHITE)
    kit.surround(arch(1.1, 8.0, 9.9, mid), 0.22, 0.4, WHITE)
    kit.surround(arch(2.0, 10.3, 12.3, mid), 0.4, 0.45, WHITE)
    canopy(mid)
    for u in (0.2, length - 0.2):
        turret(u, 0.25)
    kit.lathe([(r, CREST[-1][1] + CREST_RISE - 0.05 + z) for r, z in FINIAL], GOLD, mid, -0.3, segments=8)


def flank_mid(a, b):
    return (DOME_Y - a[1]) / (b[1] - a[1]) * kit.Line(a, b).length


def gable_outline(mid):
    arc = kit.segmental(mid + ARM + 0.3, mid - ARM - 0.3, EAVES - 0.05, ARM - 0.05, steps=14)[1:-1]
    return [(mid - ARM - 0.3, EAVES - 0.05), (mid + ARM + 0.3, EAVES - 0.05)] + arc


def flank_body(mid, length, field):
    if field != WHITE:
        kit.box(CORNER, -0.3, STOREY, length - CORNER, 0.15, CORNICE, field)
    outline = gable_outline(mid)
    kit.prism(outline, -0.9, 0.15, field, axis="y", edges=[field] + [WHITE] * (len(outline) - 1))


def flank_cuts(mid, length, lower):
    for u in ((mid - ARM - 0.3 + CORNER) / 2, mid, (mid + ARM + 0.3 + length - CORNER) / 2):
        wide = 1.3 if u == mid else 1.1
        kit.hole(arch(wide, 6.2, 10.0 if u == mid else 9.6, u), 0.7, WHITE, GLASS)
        if lower:
            kit.hole(arch(1.8, 5.5, 10.9 if u == mid else 10.5, u), 0.3, WHITE, WHITE)
            kit.hole(arch(1.0, 1.5, 3.6, u), 0.6, WHITE, GLASS)
    kit.hole(kit.trace(kit.Polygon(0.75, 16, x=mid, y=14.4)), 0.6, WHITE, GLASS)


def flank_trim(mid, length):
    for u0, u1 in ((0.0, 0.6), (mid - ARM - 0.3, mid - ARM + 0.2), (mid + ARM - 0.2, mid + ARM + 0.3), (length - 0.6, length)):
        kit.box(u0, -0.1, 0.0, u1, 0.5, CORNICE, WHITE)
    kit.box(0.0, -0.1, STOREY - 0.4, length, 0.5, STOREY, WHITE)
    kit.box(-0.15, -0.3, CORNICE, length + 0.15, 0.65, EAVES, WHITE)
    kit.surround(kit.trace(kit.Polygon(0.75, 16, x=mid, y=14.4)), 0.3, 0.4, WHITE)
    for u in (mid - ARM - 0.6, mid + ARM + 0.6):
        turret(u, 0.25)


def body():
    kit.prism(BODY, 0.0, EAVES, WHITE)
    for a, b in FRONTS:
        with kit.side(a, b) as length:
            front_body(length)
    for (a, b), field in ((NORTH, YELLOW), (SOUTH, WHITE)):
        with kit.side(a, b) as length:
            flank_body(flank_mid(a, b), length, field)


def cuts():
    kit.prism(kit.opening(GATE_W, -0.5, GATE_SPRING, GATE_SPRING + GATE_W / 2, u=AXIS), -10.0, 9.0, RECESS, axis="y")
    for a, b in FRONTS:
        with kit.side(a, b) as length:
            front_cuts(length)
    for (a, b), lower in ((NORTH, False), (SOUTH, True)):
        with kit.side(a, b) as length:
            flank_cuts(flank_mid(a, b), length, lower)


def roofs():
    kit.loft([(EAVES, kit.offset(BODY, 0.0)), (HIP_TOP, kit.offset(BODY, -HIP_IN))], GREEN, cap=GREEN, smooth=False)
    y0, y1 = on(NW, SW, AXIS)[1] + 0.5, on(NE, SE, AXIS)[1] - 0.75
    kit.gable(FRONT_N, FRONT_S, y0, y1, EAVES, RIDGE_RISE, WHITE, GREEN)
    kit.prism([(DOME_Y - ARM, EAVES), (DOME_Y + ARM, EAVES), (DOME_Y, EAVES + RIDGE_RISE)], SIDE_N, SIDE_S, WHITE, axis="x", edges=[WHITE, GREEN, GREEN])
    kit.prism(NIB, 0.0, NIB_TOP, WHITE, cap=GREEN)


def dress():
    for a, b in FRONTS:
        with kit.side(a, b) as length:
            front_trim(length)
    for a, b in (NORTH, SOUTH):
        with kit.side(a, b) as length:
            flank_trim(flank_mid(a, b), length)


def cupola():
    x, y = DOME_X, DOME_Y
    kit.openings(kit.Arc(DRUM_R, x=x, y=y), 8, DRUM_BASE, DRUM_TOP, 1.0, 16.4, 19.0, BLUE, GLASS, depth=0.4, back=0.6, arch=True)
    kit.ring(DRUM_R - 0.5, DRUM_R + 0.4, DRUM_TOP, DOME[0][1], WHITE, x, y, segments=48)
    kit.lathe(DOME, GOLD, x, y, segments=48)
    kit.openings(kit.Arc(LANTERN_R, x=x, y=y), 6, DOME[-1][1], LANTERN_TOP, 0.55, DOME[-1][1] + 0.4, LANTERN_TOP - 0.3, GOLD, GLASS, depth=0.25, back=0.35, arch=True)
    kit.ring(0.8, 1.4, LANTERN_TOP, CUPOLA[0][1], GOLD, x, y, segments=32)
    kit.lathe(CUPOLA, GOLD, x, y, segments=32)
    t = 0.16
    kit.box(x - t, y - t, CUPOLA[-1][1] - 0.1, x + t, y + t, CROSS_TOP, GOLD)
    kit.box(x - 0.85, y - t, CROSS_TOP - 1.25, x + 0.85, y + t, CROSS_TOP - 0.95, GOLD)
    kit.box(x - 0.45, y - t, CROSS_TOP - 0.65, x + 0.45, y + t, CROSS_TOP - 0.4, GOLD)
    foot = CROSS_TOP - 2.2
    kit.prism([(x - 0.55, foot - 0.2), (x + 0.55, foot + 0.2), (x + 0.55, foot + 0.48), (x - 0.55, foot + 0.08)], y - t, y + t, GOLD, axis="y")


kit.carve(body, cuts)
roofs()
dress()
cupola()

kit.finish("lavra_trinity_gate")
