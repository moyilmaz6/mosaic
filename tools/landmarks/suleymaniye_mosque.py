import kit

STONE, SHADE, VOID, LEAD, GILT, CONE = "marble", "marble_shade", "void", "lead", "gilt", "anthracite"

AXIS = (-0.2, 0.0)

HX, HY0, HY1 = 29.5, -3.0, 54.6
OUT_X, BUTTRESS_Y = 32.5, 57.4
WALL_TOP, RAIL = 20.5, 21.4

CY, SPAN, SQ = 27.0, 13.25, 15.5
NAVE_TOP, SQUARE_TOP, BLOCK_TOP = 26.5, 37.0, 39.5
DRUM_R, DRUM_TOP = 14.7, 44.3
SHELL_R, SHELL_BASE, CROWN = 14.4, 44.9, 54.5
HD_SPRING, HD_CROWN = 31.5, 41.0
ARCH_SPRING, ARCH_CROWN = 23.65, 36.4

PIERS = (CY - SQ, CY + SQ)
AISLE_X = (SQ + HX) / 2
AISLE_DOMES = ((3.8, 4.6, 3.2), (17.6, 3.2, 2.4), (CY, 5.6, 3.6), (36.4, 3.2, 2.4), (49.6, 4.6, 3.2))
GALLERY_Y, GALLERY_TOP, EAVE = (8.0, 46.0), 12.6, 6.4
ENTRY_Y = ((HY0 + 3.2, 8.0), (46.0, HY1 - 3.2))

COURT_X, COURT_Y0, COURT_TOP = 32.3, -55.5, 12.0
OPEN_X, OPEN_Y0, OPEN_Y1 = 21.8, -44.1, -14.2
PORCH_TOP = 15.0
FRONT_BAYS, SIDE_BAYS = 7, 5
SIDE_PORTAL = (OPEN_Y0 + OPEN_Y1) / 2

MINARETS_X, HALL_MINARET_Y, COURT_MINARET_Y = 34.6, -4.8, -51.0
TALL = dict(foot=(2.4, 16.0), shaft=(2.0, 1.75), balconies=((39.0, 2.9), (48.5, 2.85), (58.0, 2.8)), cone=(63.8, 74.0), finial=2.3)
SHORT = dict(foot=(2.4, 13.0), shaft=(1.95, 1.75), balconies=((36.5, 2.85), (44.5, 2.8)), cone=(48.5, 54.3), finial=2.0)

SULEYMAN, HURREM = (-2.3, 85.0), (-20.7, 106.6)
OCTAGON_START = 21.5


# Pointed arches cut into the wall face from a to b (outside on the left): `count` equal bays, or bays at `us`, each `depth` deep.
def arches(a, b, count, width, sill, spring, crown, depth, back=SHADE, us=None, skip=()):
    with kit.side(a, b) as length:
        for k, u in enumerate(us or [length * (i + 0.5) / count for i in range(count)]):
            if k not in skip:
                kit.hole(kit.opening(width, sill, spring, crown, u=u), depth, SHADE, back)


def mirrored():
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            yield


def hall():
    kit.box(-HX, HY0, 0.0, HX, HY1, WALL_TOP, STONE, top=LEAD)
    for x0, x1 in ((-HX, -HX + 4.0), (HX - 4.0, HX), (-SQ - 1.8, -SQ + 1.8), (SQ - 1.8, SQ + 1.8), (-7.5, -5.0), (5.0, 7.5)):
        kit.box(x0, HY1 - 0.1, 0.0, x1, BUTTRESS_Y, 12.5, STONE, top=STONE)
        kit.box(x0, HY1 - 0.1, 12.4, x1, (HY1 + BUTTRESS_Y) / 2, WALL_TOP - 0.8, STONE, top=STONE)
    for _ in mirrored():
        for y0, y1 in ((HY0, HY0 + 3.2), (HY1 - 3.2, HY1)):
            kit.box(HX - 0.1, y0, 0.0, OUT_X, y1, WALL_TOP + 0.6, STONE, top=STONE)
        for y in PIERS:
            kit.box(HX - 0.1, y - 2.3, 0.0, OUT_X + 0.6, y + 2.3, WALL_TOP + 3.0, STONE, top=STONE)
        kit.box(HX - 0.1, GALLERY_Y[0], 0.0, OUT_X, GALLERY_Y[1], GALLERY_TOP, STONE, top=STONE)
        for y0, y1 in ENTRY_Y:
            kit.box(HX - 0.1, y0, 0.0, OUT_X - 0.4, y1, 10.5, STONE, top=LEAD)


def hall_cuts():
    qibla = [-23.2, -19.6, -10.6, 0.0, 10.6, 19.6, 23.2]
    for row in ((1.6, 3.0, 6.2, 6.2, 0.8, VOID), (1.6, 8.4, 11.2, 12.4, 0.8, VOID), (1.4, 13.8, 16.2, 17.2, 0.8, VOID)):
        arches((-HX, BUTTRESS_Y), (HX, BUTTRESS_Y), 0, *row[:4], row[4] + BUTTRESS_Y - HY1, row[5], us=[x + HX for x in qibla])
    front = [HX - x for x in (-24.0, -20.0, -9.0, -4.5, 4.5, 9.0, 20.0, 24.0)]
    arches((HX, HY0), (-HX, HY0), 0, 1.5, 15.8, 18.0, 18.9, 0.8, VOID, us=front)
    for _ in mirrored():
        bays = [(GALLERY_Y[0] + 0.5) + (GALLERY_Y[1] - GALLERY_Y[0] - 1.0) * (i + 0.5) / 9 for i in range(9)]
        gallery = [HY1 - y for y in bays if all(abs(y - p) > 3.0 for p in PIERS)]
        arches((OUT_X, HY1), (OUT_X, HY0), 0, 3.0, 0.0, 4.3, 5.6, 2.6, us=gallery)
        arches((OUT_X, HY1), (OUT_X, HY0), 0, 2.2, 7.3, 9.6, 10.7, 2.2, us=gallery)
        upper = [HY1 - y for y in (18.0, CY, 36.0)]
        arches((HX, HY1), (HX, HY0), 0, 3.6, 14.6, 17.8, 19.6, 0.5, SHADE, us=upper)
        arches((HX, HY1), (HX, HY0), 0, 1.4, 15.2, 17.0, 17.9, 1.3, VOID, us=upper)
        for y0, y1 in ENTRY_Y:
            mid = HY1 - (y0 + y1) / 2
            arches((OUT_X - 0.4, HY1), (OUT_X - 0.4, HY0), 0, y1 - y0 - 1.6, 0.0, 6.2, 8.6, 1.6, us=[mid])
            arches((OUT_X - 0.4, HY1), (OUT_X - 0.4, HY0), 0, 1.8, 0.0, 3.4, 4.3, 3.6, VOID, us=[mid])
            arches((HX, HY1), (HX, HY0), 0, y1 - y0 - 0.8, 11.2, 15.0, 18.8, 0.7, SHADE, us=[mid])
            arches((HX, HY1), (HX, HY0), 0, 1.3, 12.4, 15.0, 16.0, 1.4, VOID, us=[mid - 1.8, mid + 1.8])


def chamfered(half, cut):
    h, c = half, half - cut
    return [(x, CY + y) for x, y in ((h, -c), (h, c), (c, h), (-c, h), (-h, c), (-h, -c), (-c, -h), (c, -h))]


def nave():
    kit.box(-SQ, HY0 + 2.0, WALL_TOP - 0.1, SQ, HY1 - 1.0, NAVE_TOP, STONE, top=LEAD)
    kit.box(-SQ, CY - SQ, WALL_TOP - 0.1, SQ, CY + SQ, SQUARE_TOP, STONE, top=LEAD)
    for i, (z0, z1) in enumerate(((SQUARE_TOP, 38.3), (38.3, BLOCK_TOP))):
        kit.prism(chamfered(SQ - 1.0 * i, 3.5 + 2.5 * i), z0 - 0.05, z1, STONE, cap=LEAD)
    for _ in mirrored():
        for y in PIERS:
            kit.box(SQ - 0.1, y - 2.6, WALL_TOP - 0.1, SQ + 5.0, y + 2.6, 32.5, STONE, top=STONE)
            kit.box(SQ + 4.9, y - 2.3, WALL_TOP - 0.1, HX - 0.4, y + 2.3, 27.0, STONE, top=STONE)


def nave_cuts():
    rows = ((7, 2.0, 21.4, 23.6, 24.5, 11.5), (5, 2.0, 26.0, 28.6, 29.5, 9.5), (3, 1.6, 30.6, 32.6, 33.4, 5.0))
    for _ in mirrored():
        with kit.side((SQ, CY + SQ), (SQ, CY - SQ)) as length:
            kit.hole(kit.opening(2 * SPAN - 1.0, WALL_TOP + 0.3, ARCH_SPRING, ARCH_CROWN, u=length / 2, steps=12), 0.7, STONE, STONE)
            for count, width, sill, spring, crown, reach in rows:
                for i in range(count):
                    u = length / 2 - reach + 2 * reach * (i + 0.5) / count
                    kit.hole(kit.opening(width, sill, spring, crown, u=u), 1.6, SHADE, VOID)


def dome():
    for turn in (0.0, 180.0):
        kit.half_dome(0.0, CY, turn, SPAN, SPAN, NAVE_TOP, HD_SPRING, HD_CROWN, STONE, LEAD, windows=(9, 1.5, 27.6, 30.6))
    kit.openings(kit.Arc(DRUM_R, y=CY), 32, BLOCK_TOP, DRUM_TOP, 1.4, 40.6, 43.4, STONE, VOID, depth=0.6, back=0.9, arch=True)
    for k in range(32):
        with kit.frame(0.0, CY, turn=k * 360.0 / 32):
            kit.box(-0.45, DRUM_R - 0.2, BLOCK_TOP, 0.45, DRUM_R + 0.9, DRUM_TOP - 0.3, STONE, top=STONE)
    kit.ring(DRUM_R - 1.5, DRUM_R + 0.4, DRUM_TOP, SHELL_BASE, STONE, y=CY, segments=64)
    kit.dome(SHELL_R, SHELL_BASE, CROWN - SHELL_BASE, LEAD, y=CY, segments=64, steps=12)
    kit.alem(0.0, CY, CROWN - 0.15, 4.4, GILT)
    for sx in (-1, 1):
        for y in PIERS:
            kit.domed(sx * SQ, y, SQUARE_TOP, 2.7, 2.3, 5.4, STONE, LEAD, (0.8, 38.6, 41.4), finial=2.0, segments=24)
            kit.domed(sx * (SQ + 2.5), y, 32.5, 1.7, 1.5, 2.6, STONE, LEAD, segments=16)
            kit.domed(sx * ((HX + OUT_X) / 2 + 0.3), y, WALL_TOP + 3.0, 1.4, 1.3, 1.6, STONE, LEAD, segments=16)
        for y in (CY - 2 * SPAN + 0.5, CY + 2 * SPAN - 0.5):
            kit.domed(sx * (SQ - 1.2), y, NAVE_TOP, 1.7, 1.5, 2.6, STONE, LEAD, finial=1.6, segments=16)
        for y in (HY0 + 1.6, HY1 - 1.6):
            kit.domed(sx * (HX + OUT_X) / 2, y, WALL_TOP + 0.6, 1.4, 1.3, 1.4, STONE, LEAD, segments=16)


def roofs():
    rail = kit.Loop([(-HX, HY0), (HX, HY0), (HX, HY1), (-HX, HY1)])
    kit.wall(rail, WALL_TOP, RAIL, 0.35, STONE)
    for _ in mirrored():
        for y, r, drum in AISLE_DOMES:
            kit.domed(AISLE_X, y, WALL_TOP, r, 0.75 * r, drum, STONE, LEAD, (0.9, WALL_TOP + 0.6, WALL_TOP + drum - 0.6) if r > 4.0 else None, segments=24)
        kit.lean_to(HX - 0.1, OUT_X + 1.6, GALLERY_Y[0], GALLERY_Y[1], GALLERY_TOP, 1.4, STONE, LEAD, "+x")
        kit.lean_to(OUT_X - 0.1, OUT_X + 1.8, GALLERY_Y[0], GALLERY_Y[1], EAVE, 0.7, STONE, LEAD, "+x")
        for y0, y1 in ENTRY_Y:
            kit.domed((HX + OUT_X) / 2 - 0.2, (y0 + y1) / 2, 10.5, 1.2, 1.1, 0.6, STONE, LEAD, segments=24)


def court():
    kit.box(-COURT_X, COURT_Y0, 0.0, COURT_X, OPEN_Y0, COURT_TOP, STONE, top=LEAD)
    for _ in mirrored():
        kit.box(OPEN_X, OPEN_Y0 - 0.1, 0.0, COURT_X, HY0 + 0.1, COURT_TOP, STONE, top=LEAD)
        kit.box(COURT_X - 0.1, SIDE_PORTAL - 4.0, 0.0, COURT_X + 0.8, SIDE_PORTAL + 4.0, 14.0, STONE, top=STONE)
    kit.box(-OPEN_X - 0.1, OPEN_Y1, 0.0, OPEN_X + 0.1, HY0 + 0.1, PORCH_TOP, STONE, top=LEAD)
    kit.box(-6.0, COURT_Y0 - 1.5, 0.0, 6.0, COURT_Y0 + 2.0, 17.5, STONE, top=LEAD)


def portal(a, b, width, spring, crown):
    with kit.side(a, b) as length:
        kit.hole(kit.opening(width, 0.0, spring, crown, u=length / 2), 2.4, SHADE, SHADE)
        kit.hole(kit.opening(2.4, 0.0, 5.0, 6.4, u=length / 2), 3.6, SHADE, VOID)


def court_cuts():
    front = [2 * OPEN_X * (i + 0.5) / FRONT_BAYS for i in range(FRONT_BAYS)]
    arches((-OPEN_X, OPEN_Y0), (OPEN_X, OPEN_Y0), 0, 4.5, 0.0, 6.4, 8.9, 3.2, us=front, skip=(2, 3, 4))
    arches((-OPEN_X, OPEN_Y0), (OPEN_X, OPEN_Y0), 0, 4.8, 0.0, 7.4, 10.2, 3.2, us=front, skip=(0, 1, 5, 6))
    arches((OPEN_X, OPEN_Y1), (-OPEN_X, OPEN_Y1), FRONT_BAYS, 5.0, 0.0, 9.2, 12.6, 4.5)
    lower, upper = (1.5, 3.0, 5.4, 5.4, 0.6, VOID), (1.5, 7.0, 9.0, 9.8, 0.6, VOID)
    for window in (lower, upper):
        arches((COURT_X, COURT_Y0), (-COURT_X, COURT_Y0), 9, *window, skip=(3, 4, 5))
    portal((6.0, COURT_Y0 - 1.5), (-6.0, COURT_Y0 - 1.5), 6.2, 10.0, 14.0)
    side = [8.0, 14.0, 19.5, 33.0, 39.0, 45.0]
    for _ in mirrored():
        arches((OPEN_X, OPEN_Y0), (OPEN_X, OPEN_Y1), SIDE_BAYS, 4.5, 0.0, 6.4, 8.9, 3.2)
        for window in (lower, upper):
            arches((COURT_X, HY0), (COURT_X, COURT_Y0), 0, *window, us=side)
        portal((COURT_X + 0.8, SIDE_PORTAL + 4.0), (COURT_X + 0.8, SIDE_PORTAL - 4.0), 5.0, 8.0, 11.0)


def court_domes():
    ring_x, back_y, porch_y = (OPEN_X + COURT_X) / 2, (OPEN_Y0 + COURT_Y0) / 2, (OPEN_Y1 + HY0) / 2
    front = [-OPEN_X + 2 * OPEN_X * (i + 0.5) / FRONT_BAYS for i in range(FRONT_BAYS)]
    side = [OPEN_Y0 + (OPEN_Y1 - OPEN_Y0) * (j + 0.5) / SIDE_BAYS for j in range(SIDE_BAYS)]
    for x in front:
        kit.domed(x, back_y, COURT_TOP, 2.8, 2.5, 0.0, STONE, LEAD, segments=16)
        kit.domed(x, porch_y, PORCH_TOP, 2.9 if abs(x) > 1.0 else 3.4, 2.3, 0.8, STONE, LEAD, segments=16)
    for s in (-1, 1):
        for y in [back_y, porch_y] + side:
            kit.domed(s * ring_x, y, COURT_TOP, 3.2 if y in (back_y, porch_y) else 2.8, 2.6, 0.0, STONE, LEAD, segments=16)
    rail = kit.Loop([(-COURT_X, COURT_Y0), (COURT_X, COURT_Y0), (COURT_X, HY0), (-COURT_X, HY0)])
    kit.wall(rail, COURT_TOP, COURT_TOP + 0.9, 0.35, STONE)
    fountain = (OPEN_Y0 + OPEN_Y1) / 2
    kit.box(-3.2, fountain - 2.4, 0.0, 3.2, fountain + 2.4, 3.4, STONE)
    kit.hip(-3.6, 3.6, fountain - 2.8, fountain + 2.8, 3.4, 1.6, LEAD)


def minarets():
    for s in (-1, 1):
        for y, measure in ((HALL_MINARET_Y, TALL), (COURT_MINARET_Y, SHORT)):
            kit.minaret(s * MINARETS_X, y, STONE, CONE, measure["foot"], measure["shaft"], measure["balconies"], measure["cone"], finial=measure["finial"])


def octagon(apothem, x, y):
    return kit.Polygon(apothem / 0.92388, 8, start=OCTAGON_START, x=x, y=y)


def suleyman_tomb():
    x, y = SULEYMAN
    kit.openings(octagon(7.4, x, y), 8, 0.0, 7.2, 1.6, 1.4, 4.4, STONE, VOID, depth=0.5, back=0.8)
    kit.openings(octagon(7.4, x, y), 24, 7.2, 14.6, 1.0, 9.0, 12.4, STONE, VOID, depth=0.5, back=0.8, arch=True)
    kit.prism(kit.trace(octagon(7.75, x, y)), 14.6, 15.4, STONE)
    kit.dome(7.2, 15.4, 5.6, LEAD, x, y, segments=48, steps=10)
    kit.alem(x, y, 20.85, 2.4, GILT)
    kit.colonnade(octagon(9.3, x, y), 24, 0.0, 4.6, 0.32, STONE, segments=6)
    kit.wall(octagon(9.6, x, y), 4.5, 5.4, 0.8, STONE)
    inner, eave = (kit.trace(octagon(a, x, y)) for a in (7.35, 10.1))
    kit.loft([(5.4, inner, STONE), (5.4, eave, LEAD), (7.0, inner)], STONE)


def hurrem_tomb():
    x, y = HURREM
    kit.openings(octagon(5.8, x, y), 8, 0.0, 5.0, 1.3, 1.2, 3.8, STONE, VOID, depth=0.5, back=0.8)
    kit.openings(octagon(5.8, x, y), 8, 5.0, 9.6, 1.1, 6.0, 8.4, STONE, VOID, depth=0.5, back=0.8, arch=True)
    kit.prism(kit.trace(octagon(6.1, x, y)), 9.6, 10.3, STONE)
    kit.domed(x, y, 10.3, 5.2, 3.9, 1.2, STONE, LEAD, finial=1.8, segments=40)


with kit.frame(*AXIS):
    kit.carve(hall, hall_cuts)
    kit.carve(nave, nave_cuts)
    dome()
    roofs()
    kit.carve(court, court_cuts)
    court_domes()
    minarets()
suleyman_tomb()
hurrem_tomb()

kit.finish("suleymaniye_mosque")
