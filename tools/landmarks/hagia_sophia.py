import math

import kit

WALL, RED, STONE, VOID, LEAD, MARBLE, GILT = "rose", "brick_vermilion", "terracotta", "void", "lead", "marble", "gilt"

CX = 0.4
BODY = (-37.4, 37.6, -38.7, 39.0)
EAVES, GALLERY, DECK = 21.0, 25.5, 26.0
NAVE, STRIP_Y0, STRIP_Y1 = 22.6, -38.4, 38.7
CORE_Y, CORE_TOP = 19.9, 41.0
ARCH_HALF, ARCH_SPRING, ARCH_RISE, TYMPANUM = 11.5, 29.0, 9.5, 2.5
RING_R, RING_TOP = 16.5, 46.0
DOME_R, CROWN = 17.1, 56.2
HALF_Y, HALF_R, HALF_BAND, HALF_SPRING, HALF_CROWN = 17.0, 14.5, 31.0, 34.0, 40.5
EXEDRA_X, EXEDRA_Y, EXEDRA_R, EXEDRA_CROWN = 14.1, 25.8, 6.25, 30.8
TOWER_Y, TOWER_X, TOWER_TOP = (11.5, 18.5), 37.0, 35.5
TURRET_X, TURRET_Y = 10.3, -35.05
LUNETTE_HALF, LUNETTE_SPAN, LUNETTE_RISE = 8.6, 11.0, 4.5
BASE_TOP, FOOT_TOP, SEREFE, CONE = 22.0, 33.0, 53.0, (61.5, 70.5)

APSE = [(-6.5, 39.0), (-6.5, 40.6), (-2.5, 44.5), (3.2, 44.5), (7.2, 40.4), (7.2, 39.0)]
BAPTISTERY = [(62.5, -31.9), (59.0, -35.2), (49.7, -34.8), (46.6, -31.8), (46.5, -22.5), (49.7, -19.4), (59.5, -19.3), (62.6, -22.7)]
OUTLINE = [(-37.5, 32.4), (-37.4, 20.4), (-54.5, 20.8), (-56.9, 1.7), (-46.7, 1.2), (-47.0, -3.7), (-37.4, -4.0),
    (-37.3, -7.7), (-48.9, -7.0), (-49.7, -21.8), (-37.3, -21.8), (-37.4, -28.1), (-53.8, -28.2), (-53.9, -43.1),
    (-54.0, -50.1), (-42.7, -50.4), (-42.6, -57.3), (-35.2, -57.2), (-35.1, -64.4), (-40.7, -64.5), (-40.7, -70.6),
    (-25.3, -70.5), (-25.4, -57.2), (-13.0, -57.1), (-12.9, -61.3), (-10.6, -61.3), (-10.5, -57.1), (-5.7, -57.1),
    (-5.7, -61.1), (-3.3, -61.1), (-3.4, -57.1), (-0.8, -57.1), (1.5, -57.1), (1.5, -61.2), (3.9, -61.2), (4.2, -57.0),
    (8.3, -57.0), (8.2, -61.4), (11.3, -61.3), (11.3, -57.0), (22.1, -56.9), (21.7, -71.2), (31.0, -71.2), (31.2, -68.6),
    (44.0, -68.8), (44.1, -58.2), (55.2, -58.3), (55.3, -49.7), (55.4, -47.3), (53.0, -47.2), (53.3, -40.5), (74.5, -41.2),
    (74.9, -34.6), (62.8, -34.2), (62.8, -17.3), (55.3, -17.1), (55.4, -8.3), (49.7, -8.3), (37.0, -8.5), (36.9, -6.0),
    (48.9, -5.8), (48.7, 2.5), (37.1, 2.2), (37.8, 9.5), (48.2, 9.7), (48.0, 19.5), (37.8, 19.5), (37.9, 26.4), (47.8, 26.5),
    (48.0, 31.0), (61.4, 30.4), (61.9, 45.8), (39.4, 46.9), (39.5, 50.5), (-14.8, 52.3), (-14.3, 62.4), (-26.0, 63.1),
    (-35.7, 63.7), (-35.7, 59.5), (-35.8, 55.9), (-43.1, 56.6), (-43.0, 49.0), (-41.5, 49.0), (-41.6, 32.2)]
EAST_BUTTRESSES = [(8.0, 12.0), (15.5, 19.5), (23.0, 29.4)]
WEST_BUTTRESSES = [(8.2, 11.5), (1.5, 4.1), (-5.8, -3.3), (-12.9, -10.6), (-27.7, -25.3), (22.4, 25.2)]
NARTHEX, EXONARTHEX = (-37.1, 37.0, -49.7), (-35.2, 29.8, -57.2)
GALLERY_WINDOWS = [19.7, 14.2, 6.15, -0.9, -8.2, -16.0, -22.2, -32.4]
EXONARTHEX_DOORS = [27.5, 17.0, 6.15, -0.9, -8.2, -19.1, -31.0]
BUTTRESSES = [(36.8, 50.7, -19.3, -11.0), (37.8, 48.2, 9.5, 19.5), (-49.7, -37.3, -21.8, -7.0), (-55.1, -37.4, 10.4, 20.8)]
BUTTRESS_FOOT, BUTTRESS_TOP = 18.0, 22.5
ANNEXES = [
    (36.9, 48.9, -6.0, 2.5, 18.0, STONE),
    (-47.0, -37.4, -4.0, 10.5, 16.0, STONE),
    (36.7, 48.1, 26.4, 38.9, 15.0, MARBLE),
    (-49.3, -37.4, -40.5, -33.6, 18.0, STONE),
    (-21.9, -6.9, 38.5, 51.1, 22.0, MARBLE),
    (-35.8, -14.3, 54.3, 63.7, 10.0, STONE),
]


def aisles():
    x0, x1, y0, y1 = BODY
    kit.box(x0, y0, 0.0, x1, y1, EAVES, STONE)


def aisle_windows():
    x0, x1, y0, y1 = BODY
    for a, b, us in (
        ((x1, y1), (x1, y0), [y1 - y for y in (-35.0, -30.5, -26.0, -21.5, -8.5, 6.0, 23.0)]),
        ((x0, y0), (x0, y1), [y - y0 for y in (-30.0, -25.5, -5.5, 24.5, 29.0, 33.5)]),
        ((x0, y1), (x1, y1), [x - x0 for x in (-34.0, -29.5, -25.0, 11.0, 16.0, 21.0, 26.0)]),
    ):
        with kit.side(a, b):
            for u in us:
                kit.hole(kit.opening(2.2, 4.0, 7.5, 8.6, u), 0.8, VOID, VOID)
                kit.hole(kit.opening(2.6, 12.0, 16.5, 17.8, u), 0.8, VOID, VOID)


def body():
    x0, x1, y0, y1 = BODY
    kit.lean_to(CX + NAVE, x1 + 0.4, y0, y1, EAVES, GALLERY - EAVES, STONE, LEAD, "+x")
    kit.lean_to(x0 - 0.4, CX - NAVE, y0, y1, EAVES, GALLERY - EAVES, STONE, LEAD, "-x")
    kit.box(CX - NAVE, STRIP_Y0, EAVES, CX + NAVE, -CORE_Y, DECK, WALL, top=LEAD)
    kit.box(CX - NAVE, CORE_Y, EAVES, CX + NAVE, STRIP_Y1, DECK, WALL, top=LEAD)


def core_block():
    kit.box(-NAVE, -CORE_Y, EAVES, NAVE, CORE_Y, CORE_TOP, WALL, top=LEAD)


def tympana():
    for a, b in (((NAVE, CORE_Y), (NAVE, -CORE_Y)), ((-NAVE, -CORE_Y), (-NAVE, CORE_Y))):
        with kit.side(a, b):
            u0, u1 = CORE_Y - ARCH_HALF, CORE_Y + ARCH_HALF
            kit.hole([(u0, DECK)] + kit.segmental(u0, u1, ARCH_SPRING, ARCH_RISE) + [(u1, DECK)], TYMPANUM, WALL, RED)
            for k in range(-2, 3):
                kit.hole(kit.opening(1.5, 31.5, 34.25, 35.0, CORE_Y + 3.4 * k), TYMPANUM + 0.6, VOID, VOID)
            for k in range(-3, 4):
                kit.hole(kit.opening(1.2, 26.8, 28.6, 29.2, CORE_Y + 2.9 * k), TYMPANUM + 0.6, VOID, VOID)


def each_tower():
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            for sign in (-1, 1):
                yield sorted((sign * TOWER_Y[0], sign * TOWER_Y[1]))


def tower_blocks():
    for y0, y1 in each_tower():
        kit.box(NAVE - 0.1, y0, EAVES, TOWER_X, y1, TOWER_TOP, WALL, top=LEAD)


def tower_arches():
    for y0, y1 in each_tower():
        arch = [(29.25 + 3.75 * math.cos(math.pi * i / 8), 30.0 + 3.75 * math.sin(math.pi * i / 8)) for i in range(9)]
        kit.prism([(25.5, 24.0), (33.0, 24.0)] + arch, y0 - 0.5, y1 + 0.5, WALL, axis="y")


def steles():
    for y0, y1 in each_tower():
        yc = (y0 + y1) / 2
        top = [(yc + 2.1 * math.cos(math.pi * i / 10), TOWER_TOP + 2.4 + 2.1 * math.sin(math.pi * i / 10)) for i in range(11)]
        kit.prism([(yc - 2.1, TOWER_TOP - 0.1), (yc + 2.1, TOWER_TOP - 0.1)] + top, TOWER_X - 1.0, TOWER_X, WALL, axis="x")


def pier(inner, outer, z0, z1, drop, width, colour=WALL):
    kit.prism([(inner, z0), (outer, z0), (outer, z1 - drop), (inner, z1)], -width / 2, width / 2, colour, axis="x", edges=[colour, colour, LEAD, colour])


def dome():
    kit.openings(kit.Arc(RING_R), 40, CORE_TOP, RING_TOP, 1.3, CORE_TOP + 0.7, RING_TOP - 0.7, LEAD, VOID, depth=0.5, back=0.9, arch=True)
    for k in range(40):
        with kit.frame(turn=9.0 * k):
            pier(RING_R - 0.4, RING_R + 2.0, CORE_TOP, RING_TOP + 0.2, 1.6, 1.2, LEAD)
    z0, rise = RING_TOP - 0.2, CROWN - RING_TOP + 0.2
    kit.cap(DOME_R, z0, rise, LEAD, segments=80, steps=12)
    radius = (DOME_R**2 + rise**2) / (2 * rise)
    centre = z0 + rise - radius
    kit.ribs([(r, centre + math.sqrt(radius**2 - r**2)) for r in (16.9, 15.0, 13.0, 11.0, 9.0, 7.0, 5.0, 3.0, 1.6)], 40, 0.35, 0.15, LEAD)
    kit.alem(0.0, 0.0, CROWN - 0.2, 5.0, GILT)


def semidome(x, y, turn, r, z0, band, spring, crown, colour, windows, piers):
    kit.half_dome(x, y, turn, r, r, band, spring, crown, colour, LEAD, windows=windows)
    with kit.frame(x, y, turn=turn):
        path = kit.Ellipse(r, r, start=-90.0, end=90.0, y=r)
        if band > z0:
            kit.wall(path, z0, band, 1.4, colour)
        if piers:
            for k in range(1, windows[0]):
                p, n = path.at(k * path.length / windows[0])
                with kit.frame(p.x, p.y, turn=math.degrees(math.atan2(n.x, n.y))):
                    pier(-1.4, 1.5, band, spring + 0.2, 1.2, 1.1)


def half_domes():
    for sign, turn in ((1, 0.0), (-1, 180.0)):
        semidome(0.0, sign * (HALF_Y - HALF_R), turn, HALF_R, DECK - 0.5, HALF_BAND, HALF_SPRING, HALF_CROWN, WALL, (5, 1.7, HALF_BAND + 0.4, HALF_SPRING - 0.4), True)
        for sx in (-1, 1):
            cx, cy = sx * EXEDRA_X, sign * EXEDRA_Y
            d = math.hypot(cx, cy - sign * HALF_Y)
            ux, uy = cx / d, (cy - sign * HALF_Y) / d
            r = EXEDRA_R
            semidome(cx - r * ux, cy - r * uy, math.degrees(math.atan2(ux, uy)), r, DECK - 0.5, DECK, DECK + 1.8, EXEDRA_CROWN, WALL, (3, 1.2, DECK + 0.3, DECK + 1.5), False)


def west_wall():
    kit.box(-LUNETTE_HALF, TURRET_Y - 0.6, DECK - 0.5, LUNETTE_HALF, TURRET_Y + 0.6, HALF_BAND, WALL)


def west_lunette():
    with kit.side((LUNETTE_HALF, TURRET_Y - 0.6), (-LUNETTE_HALF, TURRET_Y - 0.6)):
        kit.hole(kit.opening(LUNETTE_SPAN, DECK, DECK, DECK + LUNETTE_RISE, LUNETTE_HALF), 0.8, VOID, VOID)


def turrets():
    for sx in (-1, 1):
        x = sx * TURRET_X
        kit.cylinder(1.7, DECK - 0.5, 31.0, WALL, x, TURRET_Y, segments=16)
        kit.cylinder(1.95, 31.0, 31.4, WALL, x, TURRET_Y, segments=16)
        kit.dome(1.8, 31.4, 2.4, LEAD, x, TURRET_Y, segments=16, steps=5)


def apse():
    kit.prism(APSE, 0.0, 24.5, RED, cap=LEAD)
    kit.half_dome(0.35, 31.25, 0.0, 6.4, 6.6, 24.3, 26.0, 30.5, RED, LEAD, windows=(5, 1.1, 24.6, 25.8))


def apse_windows():
    for a, b in zip(APSE[1:-2], APSE[2:-1]):
        with kit.side(a, b) as length:
            for sill, spring in ((3.0, 8.0), (11.5, 17.0)):
                kit.hole(kit.opening(2.6, sill, spring, spring + 1.3, length / 2), 0.8, VOID, VOID)


def narthex():
    x0, x1, y0 = NARTHEX
    kit.box(x0, y0, 0.0, x1, BODY[2] + 0.05, EAVES, STONE)


def narthex_windows():
    x0, x1, y0 = NARTHEX
    with kit.side((x1, y0), (x0, y0)):
        for x in GALLERY_WINDOWS:
            kit.hole(kit.opening(2.8, 11.5, 16.4, 17.8, x1 - x), 0.8, VOID, VOID)


def exonarthex():
    x0, x1, y0 = EXONARTHEX
    kit.box(x0, y0, 0.0, x1, NARTHEX[2] + 0.05, 8.0, STONE)


def exonarthex_doors():
    x0, x1, y0 = EXONARTHEX
    with kit.side((x1, y0), (x0, y0)):
        for x in EXONARTHEX_DOORS:
            kit.hole(kit.opening(2.2, 0.5, 4.4, 5.5, x1 - x), 0.8, VOID, VOID)


def west_front():
    kit.carve(narthex, narthex_windows)
    kit.lean_to(NARTHEX[0], NARTHEX[1], -50.0, BODY[2], EAVES, 4.0, STONE, LEAD, "-y")
    kit.carve(exonarthex, exonarthex_doors)
    kit.lean_to(EXONARTHEX[0], EXONARTHEX[1], -57.5, NARTHEX[2], 8.0, 1.2, STONE, LEAD, "-y")
    for a, b in WEST_BUTTRESSES:
        kit.prism([(-49.6, 0.0), (-61.5, 0.0), (-61.5, 6.0), (-57.2, 10.5), (-49.6, 13.0)], a, b, STONE, axis="x")


def east_buttresses():
    for a, b in EAST_BUTTRESSES:
        kit.prism([(BODY[3], 0.0), (50.0, 0.0), (50.0, 15.0), (BODY[3], 22.0)], a, b, MARBLE, axis="x")


def annexes():
    for x0, x1, y0, y1 in BUTTRESSES:
        kit.box(x0, y0, 0.0, x1, y1, BUTTRESS_FOOT, STONE)
        kit.lean_to(x0, x1, y0, y1, BUTTRESS_FOOT, BUTTRESS_TOP - BUTTRESS_FOOT, STONE, LEAD, "+x" if x0 > 0 else "-x")
    for x0, x1, y0, y1, h, colour in ANNEXES:
        kit.box(x0, y0, 0.0, x1, y1, h, colour, top=LEAD)
    kit.prism(BAPTISTERY, 0.0, 10.5, STONE, cap=LEAD)
    kit.domed(54.5, -27.3, 10.5, 6.0, 5.0, 1.8, STONE, LEAD, windows=(1.0, 10.8, 12.0), finial=1.6)


def ring8(x, y, reach):
    points = []
    for k in range(8):
        b = math.radians(22.5 + 45 * k)
        s = reach(abs(math.sin(b)), abs(math.cos(b)))
        points.append((x + s * math.sin(b), y + s * math.cos(b)))
    return points


def balcony(x, y, r, zb, rb, colour):
    kit.lathe([(r - 0.05, zb - 2.5), (r + 0.15, zb - 1.9), (r + 0.5, zb - 1.3), (rb - 0.35, zb - 0.75), (rb, zb - 0.35), (rb, zb)], colour, x, y, segments=24)
    kit.ring(rb - 0.35, rb, zb, zb + 1.2, colour, x, y, segments=24)


def minarets():
    for x, y, r0, r1, rb in ((33.5, -53.05, 2.3, 2.05, 3.65), (-39.05, -53.4, 2.3, 2.05, 3.65), (-39.25, 52.8, 1.9, 1.7, 2.95)):
        kit.box(x - 3.7, y - 3.7, 0.0, x + 3.7, y + 3.7, BASE_TOP, MARBLE)
        square = ring8(x, y, lambda s, c: 3.7 / max(s, c))
        octagon = ring8(x, y, lambda s, c: 2.6 / math.cos(math.radians(22.5)))
        kit.loft([(BASE_TOP, square), (FOOT_TOP, octagon)], MARBLE, smooth=False)
        kit.minaret(x, y, MARBLE, LEAD, (2.5, FOOT_TOP), (r0, r1), [(SEREFE, rb)], CONE, finial=2.0)
    x, y, r0, r1 = 33.45, 43.7, 1.85, 1.6
    kit.box(29.6, 39.9, 0.0, 37.1, 47.5, 21.0, MARBLE)
    kit.minaret(x, y, RED, LEAD, (2.45, 21.5), (r0, r1), [], CONE, finial=2.0)
    petek = CONE[0] - 0.5
    balcony(x, y, r0 - (r0 - r1) * (SEREFE - 22.1) / (petek - 22.1), SEREFE, 3.0, MARBLE)
    kit.lathe([(r1 + 0.5, petek - 0.65), (r1 + 0.5, CONE[0] + 0.05)], MARBLE, x, y, segments=24)


kit.prism(OUTLINE, 0.0, 0.2, MARBLE)
kit.carve(aisles, aisle_windows)
body()
with kit.frame(x=CX):
    kit.carve(core_block, tympana)
    kit.carve(tower_blocks, tower_arches)
    steles()
    dome()
    half_domes()
    kit.carve(west_wall, west_lunette)
    turrets()
kit.carve(apse, apse_windows)
west_front()
east_buttresses()
annexes()
minarets()

kit.finish("hagia_sophia")
