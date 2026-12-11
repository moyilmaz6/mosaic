import kit

STONE, SHADE, VOID, LEAD, GILT = "marble", "marble_shade", "void", "lead", "gilt"
FLAT = STONE

AXIS = (-0.4, 0.0)

HALL_X, HALL_Y0, HALL_Y1 = 26.5, -4.5, 44.0
HALL_TOP, ROOF, RAIL = 18.0, 18.7, 19.8

CY, HALF = 20.5, 12.75
BLOCK, BLOCK_TOP = 13.2, 33.5
STEPS = (29.0, 30.5, 32.0, BLOCK_TOP)
DRUM_R, DRUM_TOP = 13.9, 40.0
SHELL_R, SHELL_BASE, CROWN = 13.6, 40.6, 48.5
HD_SPRING = 26.5
HALF_DOMES = ((90.0, HALF), (270.0, HALF), (0.0, 10.25), (180.0, 11.75))

TURRET_AT, TURRET_R, TURRET_TOP = 13.2, 2.3, 35.0
CORNER_X, CORNER_YS, CORNER_R = 20.0, (1.7, 38.7), 4.9
WALL_TURRETS = ((12.75, HALL_Y0, 13.0), (12.75, HALL_Y1, 9.0), (HALL_X, 7.75, 12.5), (HALL_X, 33.25, 10.5))

GALLERY_X, PORTICO_TOP, CENTRE_Y, CENTRE_TOP = 31.0, 10.5, (6.0, 30.0), 12.5
GALLERY_END = 40.8
REAR_Y, REAR_X, REAR_TOP = 48.4, 28.0, 9.0

COURT_X, COURT_Y0, COURT_TOP = 31.0, -49.0, 11.0
OPEN_X, OPEN_Y0, OPEN_Y1 = 22.5, -40.4, -13.5
PORCH_TOP = 13.0
FRONT_BAYS, SIDE_BAYS, PORCH_BAYS = 7, 4, 5
SIDE_PORTAL = -26.75

MINARET_X, MINARET_YS = 31.25, (-7.9, 44.1)
FOOT, FOOT_TOP = 3.1, 18.2
SHAFT_R, SHAFT_TOP_R = 2.05, 1.85
BALCONIES = (41.0, 51.5, 62.0)
CONE_BASE, CONE_TIP, MINARET_TOP = 74.5, 85.3, 88.0


# Pointed arches cut into the wall face from a to b (outside on the left): `count` equal bays, or bays at `us`, each `depth` deep.
def arches(a, b, count, width, sill, spring, crown, depth, back=SHADE, us=None, skip=()):
    with kit.side(a, b) as length:
        for k, u in enumerate(us or [length * (i + 0.5) / count for i in range(count)]):
            if k not in skip:
                kit.hole(kit.opening(width, sill, spring, crown, u=u), depth, SHADE, back)


def hall():
    kit.box(-HALL_X, HALL_Y0, 0.0, HALL_X, HALL_Y1, HALL_TOP, STONE)


def bays(length, count, clear):
    return [u for u in (length * (i + 0.5) / count for i in range(count)) if all(abs(u - c) > 2.2 for c in clear)]


def hall_cuts():
    window = (1.5, 14.4, 16.4, 17.3, 0.7, VOID)
    side = bays(HALL_Y1 - HALL_Y0, 10, [HALL_Y1 - y for _, y, _ in WALL_TURRETS[2:]])
    ends = bays(2 * HALL_X, 11, [HALL_X - 12.75, HALL_X + 12.75])
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            arches((HALL_X, HALL_Y1), (HALL_X, HALL_Y0), 0, *window, us=side)
    arches((HALL_X, HALL_Y0), (-HALL_X, HALL_Y0), 0, *window, us=ends)
    arches((-HALL_X, HALL_Y1), (HALL_X, HALL_Y1), 0, *window, us=ends)
    arches((-HALL_X, HALL_Y1), (HALL_X, HALL_Y1), 0, 1.5, 10.2, 12.0, 12.9, 0.7, VOID, us=ends)


def hall_top():
    kit.box(-HALL_X - 0.4, HALL_Y0 - 0.4, HALL_TOP, HALL_X + 0.4, HALL_Y1 + 0.4, ROOF, STONE, top=FLAT)
    rail = kit.Loop([(-HALL_X - 0.25, HALL_Y0 - 0.25), (HALL_X + 0.25, HALL_Y0 - 0.25), (HALL_X + 0.25, HALL_Y1 + 0.25), (-HALL_X - 0.25, HALL_Y1 + 0.25)])
    kit.wall(rail, ROOF, RAIL, 0.3, STONE)


def chamfered(half, cut):
    h, c = half, half - cut
    return [(x, CY + y) for x, y in ((h, -c), (h, c), (c, h), (-c, h), (-h, c), (-h, -c), (-c, -h), (c, -h))]


def central_dome():
    kit.box(-BLOCK, CY - BLOCK, ROOF, BLOCK, CY + BLOCK, STEPS[0], STONE, top=FLAT)
    for i, (z0, z1) in enumerate(zip(STEPS, STEPS[1:])):
        kit.prism(chamfered(BLOCK, 2.0 * (i + 1)), z0, z1, STONE, cap=FLAT)
    for turn, depth in HALF_DOMES:
        kit.half_dome(0.0, CY, turn, HALF, depth, ROOF, HD_SPRING, BLOCK_TOP, STONE, LEAD, windows=(9, 1.5, 21.8, 25.4))
    kit.openings(kit.Arc(DRUM_R, y=CY), 24, BLOCK_TOP, DRUM_TOP, 1.6, 35.2, 39.0, STONE, VOID, depth=0.6, back=0.9, arch=True)
    kit.ring(DRUM_R - 1.5, DRUM_R + 0.35, DRUM_TOP, SHELL_BASE, STONE, y=CY, segments=64)
    kit.dome(SHELL_R, SHELL_BASE, CROWN - SHELL_BASE, LEAD, y=CY, segments=64, steps=12)
    kit.alem(0.0, CY, CROWN - 0.15, 4.4, GILT)
    for sx in (-1, 1):
        for sy in (-1, 1):
            kit.domed(sx * TURRET_AT, CY + sy * TURRET_AT, ROOF, TURRET_R, 2.0, TURRET_TOP - ROOF, STONE, LEAD, (0.9, 31.0, 33.8), finial=2.6, segments=24)
            kit.domed(sx * CORNER_X, CORNER_YS[(sy + 1) // 2], ROOF, CORNER_R, 4.2, 4.3, STONE, LEAD, (1.3, 19.9, 22.4), finial=2.2)
    for x, y, z in WALL_TURRETS:
        for s in (-1, 1):
            kit.domed(s * x, y, z, 1.3, 1.25, 22.0 - z, STONE, LEAD, finial=1.8, segments=16)


def galleries():
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            kit.box(HALL_X - 0.1, HALL_Y0, 0.0, GALLERY_X, GALLERY_END, PORTICO_TOP, STONE, top=FLAT)
            kit.box(HALL_X - 0.1, CENTRE_Y[0], PORTICO_TOP - 0.1, GALLERY_X, CENTRE_Y[1], CENTRE_TOP, STONE)
    kit.box(-REAR_X, HALL_Y1 - 0.1, 0.0, REAR_X, REAR_Y, REAR_TOP, STONE, top=FLAT)
    kit.box(-5.5, HALL_Y1 - 0.1, REAR_TOP - 0.1, 5.5, REAR_Y, 11.5, STONE, top=FLAT)


def gallery_cuts():
    portico = (2.5, 0.0, 6.2, 7.9, 3.0)
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            arches((GALLERY_X, CENTRE_Y[0]), (GALLERY_X, HALL_Y0), 3, *portico)
            arches((GALLERY_X, GALLERY_END), (GALLERY_X, CENTRE_Y[1]), 3, *portico)
            arches((GALLERY_X, CENTRE_Y[1]), (GALLERY_X, CENTRE_Y[0]), 7, 2.3, 0.0, 4.4, 5.9, 2.4)
            arches((GALLERY_X, CENTRE_Y[1]), (GALLERY_X, CENTRE_Y[0]), 7, 1.6, 7.4, 10.6, 10.6, 0.7, VOID)
    arches((-REAR_X, REAR_Y), (REAR_X, REAR_Y), 9, 1.6, 3.6, 6.2, 7.0, 0.7, VOID, skip=(4,))
    arches((-5.5, REAR_Y), (5.5, REAR_Y), 1, 3.2, 2.0, 7.6, 9.6, 1.2, VOID)


def gallery_tops():
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            kit.lean_to(HALL_X, GALLERY_X + 1.3, CENTRE_Y[0], CENTRE_Y[1], CENTRE_TOP, 1.5, STONE, LEAD, "+x")
            for y in ((HALL_Y0 + CENTRE_Y[0]) / 2, (CENTRE_Y[1] + GALLERY_END) / 2):
                kit.domed((HALL_X + GALLERY_X) / 2, y, PORTICO_TOP, 2.1, 1.8, 0.7, STONE, LEAD, segments=24)


def court():
    kit.box(-COURT_X, COURT_Y0, 0.0, COURT_X, OPEN_Y0, COURT_TOP, STONE, top=FLAT)
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            kit.box(OPEN_X, OPEN_Y0 - 0.1, 0.0, COURT_X, HALL_Y0, COURT_TOP, STONE, top=FLAT)
            kit.box(COURT_X - 0.1, SIDE_PORTAL - 4.5, 0.0, COURT_X + 0.8, SIDE_PORTAL + 4.5, 14.0, STONE, top=FLAT)
    kit.box(-OPEN_X - 0.1, OPEN_Y1, 0.0, OPEN_X + 0.1, HALL_Y0, PORCH_TOP, STONE, top=FLAT)
    kit.box(-5.0, COURT_Y0 - 0.8, 0.0, 5.0, COURT_Y0 + 0.1, 15.0, STONE, top=FLAT)


def portal(a, b, width, spring, crown):
    with kit.side(a, b) as length:
        kit.hole(kit.opening(width, 0.0, spring, crown, u=length / 2), 2.2, SHADE, SHADE)
        kit.hole(kit.opening(2.6, 0.0, 5.8, 7.2, u=length / 2), 3.4, SHADE, VOID)


def court_cuts():
    bay = (4.3, 0.0, 6.6, 9.3, 3.2)
    arches((-OPEN_X, OPEN_Y0), (OPEN_X, OPEN_Y0), FRONT_BAYS, *bay)
    arches((OPEN_X, OPEN_Y1), (-OPEN_X, OPEN_Y1), PORCH_BAYS, 6.4, 0.0, 8.4, 11.8, 4.5)
    lower, upper = (1.5, 3.4, 5.6, 5.6, 0.6, VOID), (1.5, 6.8, 8.7, 9.45, 0.6, VOID)
    for window in (lower, upper):
        arches((COURT_X, COURT_Y0), (-COURT_X, COURT_Y0), 9, *window, skip=(4,))
    portal((5.0, COURT_Y0 - 0.8), (-5.0, COURT_Y0 - 0.8), 5.6, 9.0, 12.4)
    side = [10.5, 15.5, 29.0, 34.0, 39.5]
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            arches((OPEN_X, OPEN_Y0), (OPEN_X, OPEN_Y1), SIDE_BAYS, *bay)
            for window in (lower, upper):
                arches((COURT_X, HALL_Y0), (COURT_X, COURT_Y0), 0, *window, us=side)
            portal((COURT_X + 0.8, SIDE_PORTAL + 4.5), (COURT_X + 0.8, SIDE_PORTAL - 4.5), 5.0, 8.2, 11.2)


def court_domes():
    ring_x, ring_y = (OPEN_X + COURT_X - 3.0) / 2, (OPEN_Y0 + COURT_Y0 + 3.0) / 2
    front = [-OPEN_X + 2 * OPEN_X * (i + 0.5) / FRONT_BAYS for i in range(FRONT_BAYS)]
    side = [OPEN_Y0 + (OPEN_Y1 - OPEN_Y0) * (j + 0.5) / SIDE_BAYS for j in range(SIDE_BAYS)] + [(OPEN_Y1 + HALL_Y0) / 2]
    spots = [(x, ring_y) for x in front] + [(s * ring_x, y) for s in (-1, 1) for y in [ring_y] + side]
    for x, y in spots:
        kit.domed(x, y, COURT_TOP, 2.6, 2.1, 0.7, STONE, LEAD, segments=24)
    for i in range(PORCH_BAYS):
        x = -OPEN_X + 2 * OPEN_X * (i + 0.5) / PORCH_BAYS
        kit.domed(x, (OPEN_Y1 + HALL_Y0) / 2, PORCH_TOP, 3.9, 3.0, 0.9, STONE, LEAD, finial=1.4)
    kit.wall(kit.Loop([(-COURT_X, COURT_Y0), (COURT_X, COURT_Y0), (COURT_X, HALL_Y0), (-COURT_X, HALL_Y0)]), COURT_TOP, COURT_TOP + 0.8, 0.35, STONE)
    kit.prism(kit.trace(kit.Polygon(3.6, 12, y=(OPEN_Y0 + OPEN_Y1) / 2)), 0.0, 3.6, STONE)
    kit.dome(3.3, 3.6, 2.2, LEAD, y=(OPEN_Y0 + OPEN_Y1) / 2, segments=24, steps=6)


with kit.frame(*AXIS):
    kit.carve(hall, hall_cuts)
    hall_top()
    central_dome()
    kit.carve(galleries, gallery_cuts)
    gallery_tops()
    kit.carve(court, court_cuts)
    court_domes()
    for x in (-MINARET_X, MINARET_X):
        for y in MINARET_YS:
            kit.minaret(x, y, STONE, LEAD, (FOOT, FOOT_TOP), (SHAFT_R, SHAFT_TOP_R), BALCONIES, (CONE_BASE, CONE_TIP), finial=MINARET_TOP - CONE_TIP + 0.3)

kit.finish("kocatepe_mosque")
