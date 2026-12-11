import kit

STONE, SHADE, VOID, LEAD, CONE = "marble", "marble_shade", "void", "lead", "anthracite"
SHOP = "granite"

OUTLINE = [
    (22.7, -19.8), (22.6, -11.6), (21.2, -11.6), (21.1, -2.6), (22.6, -2.6), (22.5, 5.9), (14.7, 5.8),
    (14.6, 19.6), (-13.1, 19.5), (-13.0, 5.8), (-20.7, 6.0), (-19.6, -10.9), (-23.7, -11.0), (-23.7, -20.0),
]
STREET_FACES = ((0, 1), (4, 5), (6, 7), (7, 8), (13, 0))
WEST_RAIL = [(-13.0, 5.8), (-20.7, 6.0), (-19.6, -10.9), (-23.7, -11.0), (-23.7, -19.0)]
EAST_RAIL = [(22.7, -19.0), (22.6, -11.6), (21.2, -11.6), (21.1, -2.6), (22.6, -2.6), (22.5, 5.9), (14.7, 5.8)]

T = 6.5
HALL_X0, HALL_X1, HALL_Y0, HALL_Y1, HALL_TOP = -13.1, 14.6, -2.5, 19.6, T + 10.5
AX, CY = (HALL_X0 + HALL_X1) / 2, 8.55
APOTHEM, CORNER = 8.6, 3.56
TURRET = 9.7
BASE_TOP = HALL_TOP + 4.5
DRUM_R, DRUM, DOME_RISE = 8.3, 4.0, 7.0
GALLERY, GALLERY_YS = (APOTHEM + HALL_X1 - AX) / 2, (2.5, 8.55, 14.6)

PORCH_Y0, PORCH_TOP = -8.5, T + 6.5
OUTER_X0, OUTER_X1, OUTER_Y0, EAVES, RIDGE = -15.8, 17.6, -14.6, T + 4.2, T + 6.4
ARCADE_Y, ARCADE_TOP, ARCADE_BAYS = -20.0, T + 4.6, 9

MINARET = (17.0, -4.7)
FOOT, FOOT_TOP = 1.75, T + 8.5
SHAFT_R, SHAFT_TOP_R = 1.2, 1.05
BALCONY, BALCONY_R = T + 27.5, 1.95
CONE_BASE, CONE_TIP = T + 33.1, T + 42.3


# Arches cut `depth` into the wall face from a to b (outside on the left), `count` equal bays.
def arches(a, b, count, width, sill, spring, crown, depth, reveal=SHADE, back=SHADE):
    with kit.side(a, b) as length:
        for u in [length * (i + 0.5) / count for i in range(count)]:
            kit.hole(kit.opening(width, sill, spring, crown, u=u), depth, reveal, back)


def corner_half_dome(turn):
    with kit.frame(AX, CY, turn=turn):
        kit.half_dome(0.0, APOTHEM - CORNER, 0.0, CORNER, CORNER, HALL_TOP, HALL_TOP + 0.9, BASE_TOP - 0.6, STONE, LEAD)


def podium():
    kit.prism(OUTLINE, 0.0, T, SHOP, cap=STONE)


def podium_cuts():
    for i, j in STREET_FACES:
        a, b = OUTLINE[j], OUTLINE[i]
        length = ((a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2) ** 0.5
        arches(a, b, max(1, round(length / 4.3)), 2.9, 0.0, 2.6, 4.05, 0.9, SHADE, VOID)


def hall():
    kit.box(HALL_X0, HALL_Y0, T, HALL_X1, HALL_Y1, HALL_TOP, STONE, top=LEAD)
    kit.box(HALL_X0, PORCH_Y0, T, HALL_X1, HALL_Y0 + 0.1, PORCH_TOP, STONE, top=LEAD)
    kit.box(-23.7, ARCADE_Y, T, 22.7, ARCADE_Y + 1.1, ARCADE_TOP, STONE, top=LEAD)


def hall_cuts():
    for width, sill, spring, crown in ((2.2, T + 1.4, T + 4.2, T + 5.4), (1.5, T + 7.0, T + 8.9, T + 9.8)):
        window = (width, sill, spring, crown, 0.7, SHADE, VOID)
        arches((HALL_X1, HALL_Y1), (HALL_X1, HALL_Y0), 4, *window)
        arches((HALL_X0, HALL_Y0), (HALL_X0, HALL_Y1), 4, *window)
        arches((HALL_X0, HALL_Y1), (HALL_X1, HALL_Y1), 3, *window)
    arches((HALL_X1, PORCH_Y0), (HALL_X0, PORCH_Y0), 5, 4.1, T, T + 3.9, T + 5.6, 5.4)
    arches((HALL_X1, HALL_Y0), (HALL_X1, PORCH_Y0), 1, 3.6, T, T + 3.9, T + 5.4, 4.6)
    arches((HALL_X0, PORCH_Y0), (HALL_X0, HALL_Y0), 1, 3.6, T, T + 3.9, T + 5.4, 4.6)
    arches((22.7, ARCADE_Y), (-23.7, ARCADE_Y), ARCADE_BAYS, 3.4, T + 0.9, T + 2.6, T + 3.9, 1.3)


def dome():
    base = [(AX + x, CY + y) for x, y in kit.trace(kit.Polygon(APOTHEM / 0.9238795, 8, start=22.5))]
    kit.prism(base, HALL_TOP, BASE_TOP, STONE, cap=LEAD)
    for turn in (45.0, 135.0, 225.0, 315.0):
        corner_half_dome(turn)
        with kit.frame(AX, CY, turn=turn):
            kit.domed(0.0, TURRET, HALL_TOP + 2.0, 0.85, 0.9, BASE_TOP + 1.6 - HALL_TOP - 2.0, STONE, LEAD, finial=1.0, segments=16)
    kit.domed(AX, CY, BASE_TOP, DRUM_R, DOME_RISE, DRUM, STONE, LEAD, windows=(1.35, BASE_TOP + 0.6, BASE_TOP + 3.3), finial=3.2, segments=48, sides=16)
    for s in (-1, 1):
        for y in GALLERY_YS:
            kit.domed(AX + s * GALLERY, y, HALL_TOP, 2.1, 1.5, 0.5, STONE, LEAD, segments=24)


def porch():
    bay = (HALL_X1 - HALL_X0) / 5
    for i in range(5):
        kit.domed(HALL_X0 + bay * (i + 0.5), (PORCH_Y0 + HALL_Y0) / 2, PORCH_TOP, 2.35, 1.8, 0.5, STONE, LEAD, finial=1.2, segments=24)
    for i in range(8):
        x = OUTER_X0 + 0.6 + (OUTER_X1 - OUTER_X0 - 1.2) * i / 7
        kit.column(x, OUTER_Y0 + 0.6, T, EAVES - T, 0.42, STONE)
    hip = 2.2
    kit.box(OUTER_X0, OUTER_Y0, EAVES - 0.35, OUTER_X1, PORCH_Y0 + 0.05, EAVES, STONE)
    eaves = [(OUTER_X0, OUTER_Y0), (OUTER_X1, OUTER_Y0), (OUTER_X1, PORCH_Y0), (OUTER_X0, PORCH_Y0)]
    ridge = [(OUTER_X0 + hip, PORCH_Y0 - 0.05), (OUTER_X1 - hip, PORCH_Y0 - 0.05), (OUTER_X1 - hip, PORCH_Y0), (OUTER_X0 + hip, PORCH_Y0)]
    kit.loft([(EAVES, eaves), (RIDGE, ridge)], LEAD, cap=LEAD, base=STONE, smooth=False)


def terrace():
    for rail in (WEST_RAIL, EAST_RAIL):
        kit.strip(rail, 0.0, 0.5, T, T + 1.1, STONE)


kit.carve(podium, podium_cuts)
kit.carve(hall, hall_cuts)
dome()
porch()
terrace()
kit.minaret(*MINARET, STONE, CONE, (FOOT, FOOT_TOP), (SHAFT_R, SHAFT_TOP_R), [(BALCONY, BALCONY_R)], (CONE_BASE, CONE_TIP), finial=2.6)

kit.finish("rustem_pasha")
