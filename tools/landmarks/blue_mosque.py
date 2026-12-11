import math

import kit

STONE, SHADE, VOID, LEAD, GILT, CONE = "marble", "marble_shade", "void", "lead", "gilt", "anthracite"
FLAT = STONE

AXIS = (0.3, 0.0)

OUT_X = 32.6
HALL_X, HALL_Y0, HALL_Y1 = 28.3, -1.8, 55.4
HALL_TOP, ROOF = 17.0, 17.6

CY, HALF = 25.6, 11.75
BLOCK, BLOCK_TOP = 13.0, 30.4
DRUM_R, DRUM_TOP = 13.2, 35.0
SHELL_R, SHELL_BASE, CROWN = 12.9, 35.5, 43.0
HD_SPRING = 25.6
EXEDRA, EXEDRA_SPRING, EXEDRA_CROWN = 4.2, 20.0, 22.4

PIER, PIER_R, PIER_TOP = 15.4, 3.2, 34.0
CORNER, CORNER_R = 21.8, 5.0

GALLERY_TOP, GALLERY_FLOOR = 11.0, 5.4

COURT_Y0, COURT_TOP = -57.0, 10.5
OPEN_X, OPEN_Y0, OPEN_Y1 = 23.4, -48.6, -10.3
FRONT_BAYS, SIDE_BAYS = 9, 8
PORTAL = 4.0

HALL_MINARETS = ((30.4, 0.4), (30.4, 54.5))
COURT_MINARET = (31.4, -56.4)
SHAFT = (1.45, 1.3)
BALCONIES = (24.5, 33.5, 42.5)


# Pointed arches cut into the wall face from a to b (outside on the left): `count` equal bays, or bays at `us`, each `depth` deep.
def arches(a, b, count, width, sill, spring, crown, depth, back=SHADE, us=None, skip=()):
    with kit.side(a, b) as length:
        for k, u in enumerate(us or [length * (i + 0.5) / count for i in range(count)]):
            if k not in skip:
                kit.hole(kit.opening(width, sill, spring, crown, u=u), depth, SHADE, back)


def hall():
    kit.box(-HALL_X, HALL_Y0, 0.0, HALL_X, HALL_Y1, HALL_TOP, STONE)


def hall_cuts():
    rows = ((13.2, 14.9, 15.8), (GALLERY_TOP + 0.6, 12.0, 12.6))
    for sill, spring, crown in rows:
        for mirror in (False, True):
            with kit.frame(mirror=mirror):
                arches((HALL_X, HALL_Y1), (HALL_X, HALL_Y0), 11, 1.5, sill, spring, crown, 0.7, VOID)
    for sill, spring, crown in rows + ((3.0, 6.4, 7.3), (8.2, 9.8, 10.6)):
        arches((-HALL_X, HALL_Y1), (HALL_X, HALL_Y1), 11, 1.5, sill, spring, crown, 0.7, VOID)
    arches((HALL_X, HALL_Y0), (-HALL_X, HALL_Y0), 11, 1.5, 13.2, 14.9, 15.8, 0.7, VOID, skip=(4, 5, 6))


def hall_top():
    kit.box(-HALL_X - 0.4, HALL_Y0 - 0.4, HALL_TOP, HALL_X + 0.4, HALL_Y1 + 0.4, ROOF, STONE, top=LEAD)


def chamfered(half, cut):
    h, c = half, half - cut
    return [(x, CY + y) for x, y in ((h, -c), (h, c), (c, h), (-c, h), (-h, c), (-h, -c), (-c, -h), (c, -h))]


def exedrae(turn):
    hx, hy = math.sin(math.radians(turn)) * HALF, math.cos(math.radians(turn)) * HALF
    for a in (-60.0, 0.0, 60.0):
        b = math.radians(turn + a)
        x, y = hx + math.sin(b) * (HALF - EXEDRA), CY + hy + math.cos(b) * (HALF - EXEDRA)
        kit.half_dome(x, y, turn + a, EXEDRA, EXEDRA, ROOF, EXEDRA_SPRING, EXEDRA_CROWN, STONE, LEAD, windows=(3, 1.0, 18.2, 19.6))


def central_dome():
    kit.box(-BLOCK, CY - BLOCK, ROOF, BLOCK, CY + BLOCK, BLOCK_TOP - 1.6, STONE, top=FLAT)
    kit.prism(chamfered(BLOCK, 3.0), BLOCK_TOP - 1.6, BLOCK_TOP, STONE, cap=FLAT)
    for turn in (0.0, 90.0, 180.0, 270.0):
        exedrae(turn)
        kit.half_dome(0.0, CY, turn, HALF, HALF, ROOF, HD_SPRING, BLOCK_TOP, STONE, LEAD, windows=(14, 1.0, 22.4, 24.6))
    kit.openings(kit.Arc(DRUM_R, y=CY), 28, BLOCK_TOP, DRUM_TOP, 1.25, 31.2, 34.0, STONE, VOID, depth=0.6, back=0.9, arch=True)
    kit.ring(DRUM_R - 1.5, DRUM_R + 0.35, DRUM_TOP, SHELL_BASE, STONE, y=CY, segments=64)
    kit.dome(SHELL_R, SHELL_BASE, CROWN - SHELL_BASE, LEAD, y=CY, segments=64, steps=12)
    kit.alem(0.0, CY, CROWN - 0.15, 5.5, GILT)
    for k in range(4):
        with kit.frame(0.0, CY, turn=45.0 + 90.0 * k):
            for i, z in enumerate((DRUM_TOP - 0.4, 33.6, 32.2, 30.8)):
                kit.box(-0.8, DRUM_R - 1.0 + 1.5 * i, BLOCK_TOP - 0.1, 0.8, DRUM_R + 0.5 + 1.5 * i, z, STONE, top=FLAT)
    for sx in (-1, 1):
        for sy in (-1, 1):
            kit.domed(sx * PIER, CY + sy * PIER, ROOF, PIER_R, 2.3, PIER_TOP - ROOF, STONE, LEAD, (1.0, 30.6, 33.2), finial=2.6, segments=24, sides=12)
            kit.domed(sx * CORNER, CY + sy * CORNER, ROOF, CORNER_R, 4.0, 2.4, STONE, LEAD, (1.0, 18.1, 19.7), finial=2.0, segments=24)


def galleries():
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            kit.box(HALL_X - 0.1, HALL_Y0, 0.0, OUT_X, HALL_Y1, GALLERY_TOP, STONE, top=FLAT)


def gallery_cuts():
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            arches((OUT_X, HALL_Y1 - 3.0), (OUT_X, HALL_Y0 + 3.0), 11, 3.2, 0.0, 3.4, 4.8, 2.8)
            arches((OUT_X, HALL_Y1 - 3.0), (OUT_X, HALL_Y0 + 3.0), 11, 3.2, GALLERY_FLOOR + 0.9, 8.6, 10.0, 2.8)


def gallery_tops():
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            kit.lean_to(HALL_X, OUT_X + 0.3, HALL_Y0, HALL_Y1, GALLERY_TOP, 1.4, STONE, LEAD, "+x")


def court():
    kit.box(-OUT_X, COURT_Y0, 0.0, OUT_X, OPEN_Y0, COURT_TOP, STONE, top=FLAT)
    kit.box(-OUT_X, OPEN_Y1, 0.0, OUT_X, HALL_Y0 + 0.1, COURT_TOP, STONE, top=FLAT)
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            kit.box(OPEN_X, OPEN_Y0 - 0.1, 0.0, OUT_X, OPEN_Y1 + 0.1, COURT_TOP, STONE, top=FLAT)
    kit.box(-PORTAL, COURT_Y0, 0.0, PORTAL, OPEN_Y0 + 0.1, 13.0, STONE, top=FLAT)
    kit.box(-3.6, OPEN_Y1 - 0.1, 0.0, 3.6, HALL_Y0 + 0.1, 14.0, STONE, top=FLAT)


def court_cuts():
    bay = (4.6, 0.0, 5.6, 8.0, 3.6)
    arches((-OPEN_X, OPEN_Y0), (OPEN_X, OPEN_Y0), FRONT_BAYS - 2, *bay)
    arches((OPEN_X, OPEN_Y1), (-OPEN_X, OPEN_Y1), FRONT_BAYS - 2, *bay, skip=(3,))
    with kit.side((3.6, OPEN_Y1 - 0.1), (-3.6, OPEN_Y1 - 0.1)) as length:
        kit.hole(kit.opening(5.0, 0.0, 8.4, 11.8, u=length / 2), 2.0, SHADE, SHADE)
        kit.hole(kit.opening(2.4, 0.0, 5.2, 6.6, u=length / 2), 3.6, SHADE, VOID)
    windows = ((1.5, 2.4, 4.4, 5.2, 0.6, VOID), (1.3, 6.6, 8.0, 8.7, 0.6, VOID))
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            arches((OPEN_X, OPEN_Y0), (OPEN_X, OPEN_Y1), SIDE_BAYS - 2, 4.4, 0.0, 5.6, 7.9, 3.6)
            arches((OUT_X, HALL_Y0), (OUT_X, COURT_Y0), SIDE_BAYS, 5.0, 0.0, 5.4, 7.8, 2.4)
    for window in windows:
        arches((OUT_X, COURT_Y0), (-OUT_X, COURT_Y0), FRONT_BAYS, *window, skip=(4,))
    with kit.side((PORTAL, COURT_Y0), (-PORTAL, COURT_Y0)) as length:
        kit.hole(kit.opening(5.6, 0.0, 8.6, 11.8, u=length / 2), 2.0, SHADE, SHADE)
        kit.hole(kit.opening(2.6, 0.0, 5.6, 7.0, u=length / 2), 3.4, SHADE, VOID)


def court_domes():
    ring_x = (OPEN_X + OUT_X) / 2
    ring_y0, ring_y1 = (OPEN_Y0 + COURT_Y0) / 2, (OPEN_Y1 + HALL_Y0) / 2
    xs = [-ring_x + 2 * ring_x * i / (FRONT_BAYS - 1) for i in range(FRONT_BAYS)]
    ys = [ring_y0 + (ring_y1 - ring_y0) * j / (SIDE_BAYS - 1) for j in range(1, SIDE_BAYS - 1)]
    spots = [(x, y) for x in xs for y in (ring_y0, ring_y1) if abs(x) > 1.0] + [(s * ring_x, y) for s in (-1, 1) for y in ys]
    for x, y in spots:
        kit.domed(x, y, COURT_TOP, 2.7, 2.4, 0.7, STONE, LEAD, segments=12)
    kit.domed(0.0, ring_y0, 13.0, 2.6, 2.2, 1.4, STONE, LEAD, finial=1.5, segments=24)
    kit.domed(0.0, ring_y1, 14.0, 3.3, 2.8, 1.0, STONE, LEAD, finial=1.8, segments=24)
    centre = (OPEN_Y0 + OPEN_Y1) / 2
    kit.box(-OPEN_X, OPEN_Y0, 0.0, OPEN_X, OPEN_Y1, 0.15, STONE)
    kit.prism(kit.trace(kit.Polygon(3.0, 6, start=30.0, y=centre)), 0.0, 4.4, STONE)
    kit.dome(2.8, 4.4, 2.2, LEAD, y=centre, segments=24, steps=6)


with kit.frame(*AXIS):
    kit.carve(hall, hall_cuts)
    hall_top()
    central_dome()
    kit.carve(galleries, gallery_cuts)
    gallery_tops()
    kit.carve(court, court_cuts)
    court_domes()
    for mx in (-1, 1):
        for x, y in HALL_MINARETS:
            kit.minaret(mx * x, y, STONE, CONE, (1.8, ROOF), SHAFT, [(z, 2.5) for z in BALCONIES], (50.0, 60.5), finial=3.8, foot_sides=4)
        x, y = COURT_MINARET
        kit.minaret(mx * x, y, STONE, CONE, (1.8, COURT_TOP + 1.5), SHAFT, [(z, 2.5) for z in BALCONIES[:2]], (41.5, 50.8), finial=3.4, foot_sides=4)

kit.finish("blue_mosque")
