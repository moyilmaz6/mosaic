import kit

STONE, SHADE, VOID, LEAD, GILT, BRICK, CONE = "marble", "marble_shade", "void", "lead", "gilt", "brick_red", "anthracite"

AXIS = (1.0, 0.0)
PLAT, LEDGE = 2.8, 0.5

HALL_X, HALL_Y0, HALL_Y1 = 20.5, -0.5, 39.0
CY = (HALL_Y0 + HALL_Y1) / 2
HALL_TOP, ROOF, RAIL = 16.5, 17.1, 17.8

HALF, DEPTH = 8.75, 8.75
BLOCK, BLOCK_TOP = 9.3, 25.6
STEPS = (23.0, 24.3, BLOCK_TOP)
HD_SPRING = 20.6
DRUM_R, DRUM_TOP = 9.9, 28.4
SHELL_R, SHELL_BASE, CROWN = 9.6, 28.9, 36.0

TURRET_AT, TURRET_R, TURRET_TOP = 10.0, 2.0, 28.0
CORNER_AT, CORNER_R = 14.2, 3.4

GALLERY_X, GALLERY_TOP, EAVE = 27.0, 12.2, 1.6
PORCH, PORCH_OUT = 5.6, 0.8

COURT_X, COURT_Y0, COURT_TOP = 19.5, -38.7, 10.0
BAY_X, BAY_Y = 2 * COURT_X / 7, (HALL_Y0 - COURT_Y0) / 7
OPEN_X, OPEN_Y0, OPEN_Y1 = COURT_X - BAY_X, COURT_Y0 + BAY_Y, HALL_Y0 - BAY_Y
SIDE_GATE, GATE_HALF = -9.3, 2.6

MINARET_X, MINARET_Y = 22.4, HALL_Y0 - 3.0
FOOT, FOOT_TOP = 2.6, 13.0
SHAFT_R, SHAFT_TOP_R = 1.75, 1.5
BALCONIES = ((28.0, 2.75), (34.5, 2.6), (40.5, 2.5))
CONE_BASE, CONE_TIP, MINARET_TOP = 47.0, 54.5, 57.0

PAVILION = [(-14.4, 39.1), (-16.0, 52.5), (-26.9, 53.8), (-46.3, 56.8), (-49.8, 42.9), (-27.3, 38.7)]
PAV_STONE, PAV_EAVE, PAV_RIDGE = 9.2, 14.2, 16.4


# Pointed arches cut into the wall face from a to b (outside on the left): `count` equal bays, or bays at `us`, each `depth` deep.
def arches(a, b, count, width, sill, spring, crown, depth, back=SHADE, us=None, skip=()):
    with kit.side(a, b) as length:
        for k, u in enumerate(us or [length * (i + 0.5) / count for i in range(count)]):
            if k not in skip:
                kit.hole(kit.opening(width, sill, spring, crown, u=u), depth, SHADE, back)


def bays(length, count, clear, gap=1.6):
    return [u for u in (length * (i + 0.5) / count for i in range(count)) if all(abs(u - c) > gap for c in clear)]


# A flight from the platform's edge at `edge` down to the ground `run` away toward `toward` (+1 or -1), spanning w0..w1 across; along "y" or "x".
def stair(edge, toward, run, w0, w1, along="y"):
    n = round(PLAT / 0.18)
    profile = [(edge, 0.0), (edge + toward * run, 0.0)]
    for k in range(n):
        d, z = run * (n - k) / n, PLAT * (k + 1) / n
        profile += [(edge + toward * d, z), (edge + toward * (d - run / n), z)]
    kit.prism(profile, w0, w1, STONE, axis="x" if along == "y" else "y")


def platform():
    kit.box(-COURT_X - LEDGE, COURT_Y0 - LEDGE, 0.0, COURT_X + LEDGE, HALL_Y0 + 0.1, PLAT, STONE, top=STONE)
    kit.box(-GALLERY_X - LEDGE, HALL_Y0, 0.0, GALLERY_X + LEDGE, HALL_Y1 + LEDGE, PLAT, STONE, top=STONE)
    stair(COURT_Y0 - LEDGE, -1, 5.4, -7.0, 7.0)
    for s in (-1, 1):
        stair(s * (COURT_X + LEDGE), s, 4.4, SIDE_GATE - GATE_HALF, SIDE_GATE + GATE_HALF, along="x")
        stair(s * (GALLERY_X + PORCH_OUT), s, 4.6, CY - PORCH - 0.5, CY + PORCH + 0.5, along="x")


def hall():
    kit.box(-HALL_X, HALL_Y0, 0.0, HALL_X, HALL_Y1, HALL_TOP, STONE)


def hall_cuts():
    lower = (1.5, 4.4, 6.9, 6.9, 0.6, VOID)
    middle = (1.5, 8.4, 10.6, 11.4, 0.6, VOID)
    upper = (1.3, 13.0, 14.6, 15.3, 0.6, VOID)
    piers = [HALL_X - TURRET_AT, HALL_X + TURRET_AT]
    ends = bays(2 * HALL_X, 9, piers)
    for window in (lower, middle, upper):
        arches((-HALL_X, HALL_Y1), (HALL_X, HALL_Y1), 0, *window, us=ends)
    arches((HALL_X, HALL_Y0), (-HALL_X, HALL_Y0), 0, *upper, us=ends)
    side = bays(HALL_Y1 - HALL_Y0, 9, [HALL_Y1 - CY - TURRET_AT, HALL_Y1 - CY + TURRET_AT])
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            arches((HALL_X, HALL_Y1), (HALL_X, HALL_Y0), 0, *upper, us=side)


def hall_top():
    kit.box(-HALL_X - 0.4, HALL_Y0 - 0.4, HALL_TOP, HALL_X + 0.4, HALL_Y1 + 0.4, ROOF, STONE, top=STONE)
    rail = kit.Loop([(-HALL_X - 0.2, HALL_Y0 - 0.2), (HALL_X + 0.2, HALL_Y0 - 0.2), (HALL_X + 0.2, HALL_Y1 + 0.2), (-HALL_X - 0.2, HALL_Y1 + 0.2)])
    kit.wall(rail, ROOF, RAIL, 0.3, STONE)


def chamfered(half, cut):
    h, c = half, half - cut
    return [(x, CY + y) for x, y in ((h, -c), (h, c), (c, h), (-c, h), (-h, c), (-h, -c), (-c, -h), (c, -h))]


def central_dome():
    kit.box(-BLOCK, CY - BLOCK, ROOF, BLOCK, CY + BLOCK, STEPS[0], STONE, top=STONE)
    for i, (z0, z1) in enumerate(zip(STEPS, STEPS[1:])):
        kit.prism(chamfered(BLOCK, 1.4 * (i + 1)), z0, z1, STONE, cap=STONE)
    for turn in (0.0, 90.0, 180.0, 270.0):
        kit.half_dome(0.0, CY, turn, HALF, DEPTH, ROOF, HD_SPRING, BLOCK_TOP, STONE, LEAD, windows=(9, 1.1, 17.9, 20.0))
    kit.openings(kit.Arc(DRUM_R, y=CY), 24, BLOCK_TOP, DRUM_TOP, 1.2, 26.0, 28.0, STONE, VOID, depth=0.5, back=0.8, arch=True)
    kit.ring(DRUM_R - 1.5, DRUM_R + 0.3, DRUM_TOP, SHELL_BASE, STONE, y=CY, segments=64)
    kit.dome(SHELL_R, SHELL_BASE, CROWN - SHELL_BASE, LEAD, y=CY, segments=64, steps=12)
    kit.alem(0.0, CY, CROWN - 0.15, 4.5, GILT)
    for sx in (-1, 1):
        for sy in (-1, 1):
            kit.domed(sx * TURRET_AT, CY + sy * TURRET_AT, ROOF, TURRET_R, 1.5, TURRET_TOP - ROOF, STONE, LEAD, (0.9, 25.2, 27.4), finial=2.0, segments=24)
            kit.domed(sx * CORNER_AT, CY + sy * CORNER_AT, ROOF, CORNER_R, 2.6, 2.6, STONE, LEAD, (1.1, 17.6, 19.3), finial=1.6)
            kit.domed(sx * (HALL_X - 0.6), (HALL_Y0 + 0.6, HALL_Y1 - 0.6)[(sy + 1) // 2], ROOF, 1.5, 1.3, 1.0, STONE, LEAD, finial=1.2, segments=16)
    for x, y in ((TURRET_AT, HALL_Y0), (TURRET_AT, HALL_Y1), (HALL_X, CY - TURRET_AT), (HALL_X, CY + TURRET_AT)):
        for s in (-1, 1):
            kit.domed(s * x, y, ROOF, 1.2, 1.1, 2.6, STONE, LEAD, finial=1.3, segments=16)


def galleries():
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            kit.box(HALL_X - 0.1, HALL_Y0, 0.0, GALLERY_X, HALL_Y1, GALLERY_TOP, STONE, top=STONE)
            kit.box(GALLERY_X - 0.1, CY - PORCH, 0.0, GALLERY_X + PORCH_OUT, CY + PORCH, GALLERY_TOP, STONE, top=STONE)


def gallery_cuts():
    wing = HALL_Y1 - CY - PORCH
    ground = [wing * (i + 0.5) / 4 for i in range(4)]
    ground += [u + wing + 2 * PORCH for u in ground]
    upper = [wing * (i + 0.5) / 6 for i in range(6)]
    upper += [u + wing + 2 * PORCH for u in upper]
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            arches((GALLERY_X, HALL_Y1), (GALLERY_X, HALL_Y0), 0, 3.4, PLAT, 6.2, 7.9, 3.6, us=ground)
            arches((GALLERY_X, HALL_Y1), (GALLERY_X, HALL_Y0), 0, 2.0, 8.9, 10.4, 11.3, 2.0, us=upper)
            arches((GALLERY_X + PORCH_OUT, CY + PORCH), (GALLERY_X + PORCH_OUT, CY - PORCH), 3, 3.0, PLAT, 7.4, 9.4, 4.4)
            arches((GALLERY_X + PORCH_OUT, CY + PORCH), (GALLERY_X + PORCH_OUT, CY - PORCH), 0, 1.8, PLAT, 5.6, 6.6, 6.2, VOID, us=[PORCH])


def gallery_tops():
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            kit.lean_to(HALL_X, GALLERY_X + PORCH_OUT + EAVE, HALL_Y0 - 0.3, HALL_Y1 + 0.3, GALLERY_TOP, 2.0, STONE, LEAD, "+x")


def court():
    kit.box(-COURT_X, COURT_Y0, 0.0, COURT_X, OPEN_Y0, COURT_TOP, STONE, top=STONE)
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            kit.box(OPEN_X, OPEN_Y0 - 0.1, 0.0, COURT_X, HALL_Y0, COURT_TOP, STONE, top=STONE)
            kit.box(COURT_X - 0.1, SIDE_GATE - GATE_HALF, 0.0, COURT_X + 0.7, SIDE_GATE + GATE_HALF, 12.6, STONE, top=STONE)
    kit.box(-OPEN_X - 0.1, OPEN_Y1, 0.0, OPEN_X + 0.1, HALL_Y0, COURT_TOP, STONE, top=STONE)
    kit.box(-4.6, COURT_Y0 - 0.9, 0.0, 4.6, COURT_Y0 + 0.1, 13.6, STONE, top=STONE)


def portal(a, b, width, spring, crown):
    with kit.side(a, b) as length:
        kit.hole(kit.opening(width, PLAT, spring, crown, u=length / 2), 1.4, SHADE, SHADE)
        kit.hole(kit.opening(2.2, PLAT, 6.4, 7.5, u=length / 2), 2.6, SHADE, VOID)


def court_cuts():
    bay = (4.2, PLAT, 7.2, 9.1, 4.3)
    arches((-OPEN_X, OPEN_Y0), (OPEN_X, OPEN_Y0), 5, *bay)
    arches((OPEN_X, OPEN_Y1), (-OPEN_X, OPEN_Y1), 5, *bay)
    lower, upper = (1.4, 4.2, 6.2, 6.2, 0.6, VOID), (1.3, 7.2, 8.4, 9.1, 0.6, VOID)
    for window in (lower, upper):
        arches((COURT_X, COURT_Y0), (-COURT_X, COURT_Y0), 7, *window, skip=(3,))
    portal((4.6, COURT_Y0 - 0.9), (-4.6, COURT_Y0 - 0.9), 5.0, 9.0, 12.0)
    length = HALL_Y0 - COURT_Y0
    side = bays(length, 8, [HALL_Y0 - SIDE_GATE], gap=GATE_HALF + 0.6)
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            arches((OPEN_X, OPEN_Y0), (OPEN_X, OPEN_Y1), 5, *bay)
            for window in (lower, upper):
                arches((COURT_X, HALL_Y0), (COURT_X, COURT_Y0), 0, *window, us=side)
            portal((COURT_X + 0.7, SIDE_GATE + GATE_HALF), (COURT_X + 0.7, SIDE_GATE - GATE_HALF), 3.4, 8.0, 10.6)


def court_domes():
    front = [-COURT_X + BAY_X * (i + 0.5) for i in range(7)]
    side = [COURT_Y0 + BAY_Y * (j + 0.5) for j in range(1, 6)]
    spots = [(x, COURT_Y0 + BAY_Y / 2) for x in front] + [(x, HALL_Y0 - BAY_Y / 2) for x in front]
    spots += [(s * (COURT_X - BAY_X / 2), y) for s in (-1, 1) for y in side]
    for x, y in spots:
        kit.domed(x, y, COURT_TOP, 2.2, 1.9, 0.5, STONE, LEAD, segments=24)
    kit.wall(kit.Loop([(-COURT_X, COURT_Y0), (COURT_X, COURT_Y0), (COURT_X, HALL_Y0), (-COURT_X, HALL_Y0)]), COURT_TOP, COURT_TOP + 0.6, 0.3, STONE)
    kit.domed(0.0, (OPEN_Y0 + OPEN_Y1) / 2, PLAT, 2.5, 2.1, 4.0, STONE, LEAD, (1.3, PLAT + 0.8, PLAT + 3.4), finial=1.4, segments=32)


def pavilion():
    kit.prism(PAVILION, 0.0, PAV_STONE, STONE)
    kit.prism(PAVILION, PAV_STONE - 0.1, PAV_EAVE, BRICK)
    for z in (PAV_STONE, 12.5):
        kit.wall(kit.Loop(PAVILION), z, z + 0.45, 0.4, STONE, offset=0.08)


def pavilion_cuts():
    front, side, back = (PAVILION[5], PAVILION[4]), (PAVILION[4], PAVILION[3]), (PAVILION[3], PAVILION[1])
    with kit.side(*front) as length:
        kit.hole(kit.opening(5.6, 0.0, 4.6, 7.4, u=length - 7.0), 20.0, SHADE, SHADE)
        for u in (3.0, 6.0, 9.5):
            kit.hole(kit.opening(1.2, 4.0, 6.0, 6.0, u=u), 0.5, SHADE, VOID)
    for a, b in (front, side, back):
        with kit.side(a, b) as length:
            n = max(2, round(length / 3.2))
            for i in range(n):
                u = length * (i + 0.5) / n
                kit.hole(kit.opening(1.1, 10.0, 11.4, 11.9, u=u), 0.4, SHADE, VOID)
                kit.hole(kit.opening(1.1, 13.2, 13.9, 13.9, u=u), 0.4, SHADE, VOID)


def pavilion_roof():
    eave, ridge = kit.offset(PAVILION, 1.4)[::-1], kit.offset(PAVILION, -4.2)[::-1]
    kit.prism(eave, PAV_EAVE - 0.3, PAV_EAVE, LEAD)
    kit.loft([(PAV_EAVE, eave), (PAV_RIDGE, ridge)], LEAD, cap=LEAD, smooth=False)
    kit.box(-40.5, 47.0, PAV_RIDGE - 1.0, -39.3, 48.2, PAV_RIDGE + 2.6, STONE, top=STONE)


with kit.frame(*AXIS):
    platform()
    kit.carve(hall, hall_cuts)
    hall_top()
    central_dome()
    kit.carve(galleries, gallery_cuts)
    gallery_tops()
    kit.carve(court, court_cuts)
    court_domes()
    for x in (-MINARET_X, MINARET_X):
        kit.minaret(x, MINARET_Y, STONE, CONE, (FOOT, FOOT_TOP), (SHAFT_R, SHAFT_TOP_R), BALCONIES, (CONE_BASE, CONE_TIP), finial=MINARET_TOP - CONE_TIP + 0.3, foot_sides=4)

kit.carve(pavilion, pavilion_cuts)
pavilion_roof()

kit.finish("new_mosque")
