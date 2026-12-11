import kit

STONE, SHADE, VOID, LEAD, GILT, CONE = "marble", "marble_shade", "void", "lead", "gilt", "anthracite"

HX, HY0, HY1 = 49.0, -3.4, 88.0
WALL_TOP, RAIL = 21.0, 22.0
PORCH_Y, PORCH_X, PORCH_TOP = 15.0, 51.5, 9.0

CY, SQ = 38.4, 17.0
SQUARE_TOP, STEPS = 46.0, (46.0, 48.4, 50.8, 53.0)
DRUM_R, DRUM_TOP = 18.0, 60.0
SHELL_R, SHELL_BASE, CROWN = 17.6, 60.4, 71.0
HD_BASE, HD_SPRING, HD_CROWN, HD_OUT = 40.0, 46.0, 52.5, 17.0
FACE, FACE_HALF = SQ + HD_OUT, 10.0

TURRET_AT, TURRET_R, TURRET_TOP = 18.6, 2.6, 54.6
CORNER_X, CORNER_DY, CORNER_HALF, CORNER_TOP = 34.0, 24.5, 6.5, 30.0

COURT_X, COURT_Y0, COURT_TOP = 51.0, -86.5, 15.5
OPEN_X, OPEN_Y0, OPEN_Y1 = 31.4, -65.0, -11.4
RIWAQ = 7.0
FRONT_BAYS, SIDE_BAYS = 9, 8
FOUNTAIN = (OPEN_Y0 + OPEN_Y1) / 2

TALL_X, TALL_YS = 44.3, (-3.0, 80.0)
SHORT_X, SHORT_Y = 42.7, -77.3
TALL = dict(foot=(4.2, 22.0), shaft=(2.5, 2.2), balconies=((38.6, 3.4), (56.8, 3.3), (74.2, 3.2)), cone=(96.0, 105.3), finial=2.1)
SHORT = dict(foot=(4.0, 16.5), shaft=(2.4, 2.2), balconies=((41.6, 3.3), (59.6, 3.2)), cone=(82.0, 88.2), finial=2.1)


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


def bays(length, count, clear, room=4.5):
    return [u for u in (length * (i + 0.5) / count for i in range(count)) if all(abs(u - c) > room for c in clear)]


def hall():
    kit.box(-HX, HY0, 0.0, HX, HY1, WALL_TOP, STONE, top=STONE)
    for _ in mirrored():
        kit.box(HX - 0.1, CY - PORCH_Y, 0.0, PORCH_X, CY + PORCH_Y, PORCH_TOP, STONE, top=STONE)


def hall_cuts():
    lower, upper = (1.8, 3.0, 6.2, 7.2, 0.8, VOID), (1.8, 10.5, 14.0, 15.2, 0.8, VOID)
    side_len = HY1 - HY0
    minarets = [HY1 - y for y in TALL_YS]
    porch = [HY1 - CY + d for d in (-12.0, -6.0, 0.0, 6.0, 12.0)]
    for _ in mirrored():
        arches((HX, HY1), (HX, HY0), 0, *lower, us=bays(side_len, 11, minarets + porch, 5.0))
        arches((HX, HY1), (HX, HY0), 0, *upper, us=bays(side_len, 11, minarets))
        arches((PORCH_X, CY + PORCH_Y), (PORCH_X, CY - PORCH_Y), 0, 4.2, 0.0, 5.4, 7.2, 2.0, us=[PORCH_Y + d for d in (-12.0, -6.0, 0.0, 6.0, 12.0)])
    ends = bays(2 * HX, 11, [HX - TALL_X, HX + TALL_X])
    arches((-HX, HY1), (HX, HY1), 0, *lower, us=ends)
    arches((-HX, HY1), (HX, HY1), 0, *upper, us=ends)
    arches((HX, HY0), (-HX, HY0), 0, 1.6, 16.6, 19.0, 19.9, 0.8, VOID, us=ends)


def hall_top():
    rail = kit.Loop([(-HX, HY0), (HX, HY0), (HX, HY1), (-HX, HY1)])
    kit.wall(rail, WALL_TOP, RAIL, 0.35, STONE)
    for _ in mirrored():
        kit.lean_to(HX - 0.1, PORCH_X + 0.6, CY - PORCH_Y - 0.3, CY + PORCH_Y + 0.3, PORCH_TOP, 1.2, STONE, LEAD, "+x")


def tympanum(turn):
    h, f = SQ, FACE_HALF
    plan = [(-h, h), (-h, h + 7.0), (-f, FACE), (f, FACE), (h, h + 7.0), (h, h)]
    with kit.frame(0.0, CY, turn=turn):
        kit.prism(plan, WALL_TOP - 0.1, HD_BASE, STONE, cap=STONE)


def core():
    kit.box(-SQ, CY - SQ, WALL_TOP - 0.1, SQ, CY + SQ, SQUARE_TOP, STONE, top=STONE)
    for turn in (0.0, 90.0, 180.0, 270.0):
        tympanum(turn)
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = sx * CORNER_X, CY + sy * CORNER_DY
            kit.box(x - CORNER_HALF, y - CORNER_HALF, WALL_TOP - 0.1, x + CORNER_HALF, y + CORNER_HALF, CORNER_TOP, STONE, top=STONE)


def core_cuts():
    for turn in (0.0, 90.0, 180.0, 270.0):
        with kit.frame(0.0, CY, turn=turn):
            with kit.side((FACE_HALF, FACE), (-FACE_HALF, FACE)) as length:
                kit.hole(kit.opening(13.0, 25.0, 33.0, 38.5, u=length / 2, steps=8), 1.2, SHADE, LEAD)
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = sx * CORNER_X, CY + sy * CORNER_DY
            for a, b in (((x + CORNER_HALF, y + CORNER_HALF), (x + CORNER_HALF, y - CORNER_HALF)), ((x - CORNER_HALF, y - CORNER_HALF), (x - CORNER_HALF, y + CORNER_HALF)), ((x + CORNER_HALF, y - CORNER_HALF), (x - CORNER_HALF, y - CORNER_HALF)), ((x - CORNER_HALF, y + CORNER_HALF), (x + CORNER_HALF, y + CORNER_HALF))):
                arches(a, b, 3, 1.4, 24.0, 26.8, 27.8, 0.6, VOID)


def chamfered(half, cut):
    h, c = half, half - cut
    return [(x, CY + y) for x, y in ((h, -c), (h, c), (c, h), (-c, h), (-h, c), (-h, -c), (-c, -h), (c, -h))]


def dome():
    for i, (z0, z1) in enumerate(zip(STEPS, STEPS[1:])):
        kit.prism(chamfered(SQ - 0.6 * i, 3.0 + 2.2 * i), z0 - 0.05, z1, STONE, cap=STONE)
    for turn in (0.0, 90.0, 180.0, 270.0):
        kit.half_dome(0.0, CY, turn, SQ, HD_OUT, HD_BASE, HD_SPRING, HD_CROWN, STONE, LEAD, windows=(11, 1.5, 41.4, 45.0))
    kit.openings(kit.Arc(DRUM_R, y=CY), 32, STEPS[-1], DRUM_TOP, 1.6, 54.4, 59.0, STONE, VOID, depth=0.6, back=0.9, arch=True)
    for k in range(32):
        with kit.frame(0.0, CY, turn=k * 360.0 / 32):
            kit.box(-0.5, DRUM_R - 0.2, STEPS[-1], 0.5, DRUM_R + 1.0, DRUM_TOP - 0.3, STONE, top=STONE)
    kit.ring(DRUM_R - 1.5, DRUM_R + 0.5, DRUM_TOP, SHELL_BASE, STONE, y=CY, segments=64)
    kit.dome(SHELL_R, SHELL_BASE, CROWN - SHELL_BASE, LEAD, y=CY, segments=64, steps=12)
    kit.alem(0.0, CY, CROWN - 0.15, 7.8, GILT)
    for sx in (-1, 1):
        for sy in (-1, 1):
            kit.domed(sx * TURRET_AT, CY + sy * TURRET_AT, WALL_TOP, TURRET_R, 2.4, TURRET_TOP - WALL_TOP, STONE, LEAD, segments=16)
            kit.domed(sx * CORNER_X, CY + sy * CORNER_DY, CORNER_TOP, 6.6, 5.6, 4.0, STONE, LEAD, (1.2, 30.6, 33.2), finial=2.2, segments=24)


def roof_domes():
    front, back = (HY0 + CY - FACE) / 2 + 0.2, (HY1 + CY + FACE) / 2
    for x in (0.0, 9.5, -9.5, 19.0, -19.0, 28.0, -28.0):
        kit.domed(x, front, WALL_TOP, 3.6 if x == 0.0 else 2.9, 2.4, 1.2, STONE, LEAD, segments=12)
        kit.domed(x, back, WALL_TOP, 3.6 if x == 0.0 else 3.2, 2.6, 1.2, STONE, LEAD, segments=12)
    for _ in mirrored():
        for dy in (-11.0, 0.0, 11.0):
            kit.domed(42.0, CY + dy, WALL_TOP, 3.2, 2.6, 1.2, STONE, LEAD, segments=12)


def court():
    kit.box(-COURT_X, COURT_Y0, 0.0, COURT_X, OPEN_Y0, COURT_TOP, STONE, top=STONE)
    for _ in mirrored():
        kit.box(OPEN_X, OPEN_Y0 - 0.1, 0.0, COURT_X, HY0 + 0.1, COURT_TOP, STONE, top=STONE)
    kit.box(-OPEN_X - 0.1, OPEN_Y1, 0.0, OPEN_X + 0.1, HY0 + 0.1, COURT_TOP, STONE, top=STONE)
    kit.box(-8.0, COURT_Y0 - 1.5, 0.0, 8.0, COURT_Y0 + 2.0, 20.5, STONE, top=STONE)
    kit.box(-5.0, COURT_Y0 - 1.2, 20.4, 5.0, COURT_Y0 + 1.0, 21.6, STONE, top=STONE)


def outer_face(a, b, count, skip=()):
    lower, upper = (1.6, 2.4, 5.0, 5.0, 0.6, VOID), (1.8, 6.6, 9.4, 10.3, 0.6, VOID)
    for window in (lower, upper):
        arches(a, b, count, *window, skip=skip)
    arches(a, b, count, 5.0, 10.9, 13.2, 14.6, 0.6, LEAD, skip=skip)


def court_cuts():
    riwaq = (0.0, 9.0, 12.4, RIWAQ)
    arches((-OPEN_X, OPEN_Y0), (OPEN_X, OPEN_Y0), FRONT_BAYS, 5.3, *riwaq)
    arches((OPEN_X, OPEN_Y1), (-OPEN_X, OPEN_Y1), FRONT_BAYS, 5.3, *riwaq)
    outer_face((COURT_X, COURT_Y0), (-COURT_X, COURT_Y0), 14, skip=(6, 7))
    with kit.side((8.0, COURT_Y0 - 1.5), (-8.0, COURT_Y0 - 1.5)) as length:
        kit.hole(kit.opening(8.0, 0.0, 10.0, 14.2, u=length / 2), 2.6, SHADE, SHADE)
        kit.hole(kit.opening(3.4, 0.0, 5.6, 7.2, u=length / 2), 4.2, SHADE, VOID)
    for _ in mirrored():
        arches((OPEN_X, OPEN_Y0), (OPEN_X, OPEN_Y1), SIDE_BAYS, 5.0, *riwaq)
        outer_face((COURT_X, HY0), (COURT_X, COURT_Y0), 11)


def court_domes():
    front_y, porch_y, side_x = OPEN_Y0 - RIWAQ / 2, OPEN_Y1 + (HY0 - OPEN_Y1) / 2, OPEN_X + RIWAQ / 2
    xs = [-OPEN_X + 2 * OPEN_X * (i + 0.5) / FRONT_BAYS for i in range(FRONT_BAYS)]
    ys = [OPEN_Y0 + (OPEN_Y1 - OPEN_Y0) * (j + 0.5) / SIDE_BAYS for j in range(SIDE_BAYS)]
    for x in xs:
        kit.domed(x, front_y, COURT_TOP, 2.9, 2.3, 0.8, STONE, LEAD, segments=12)
        kit.domed(x, porch_y, COURT_TOP, 3.1, 2.5, 0.8, STONE, LEAD, segments=12)
    for s in (-1, 1):
        for y in [front_y, porch_y] + ys:
            kit.domed(s * side_x, y, COURT_TOP, 2.9, 2.3, 0.8, STONE, LEAD, segments=12)
    rail = kit.Loop([(-COURT_X, COURT_Y0), (COURT_X, COURT_Y0), (COURT_X, HY0), (-COURT_X, HY0)])
    kit.wall(rail, COURT_TOP, COURT_TOP + 0.8, 0.35, STONE)


def fountain():
    kit.cylinder(3.2, 0.0, 1.0, STONE, y=FOUNTAIN, segments=16)
    kit.colonnade(kit.Arc(5.6, y=FOUNTAIN), 12, 0.0, 6.4, 0.42, STONE, segments=6)
    kit.lathe([(5.2, 6.3), (7.6, 6.3), (7.6, 6.8), (5.0, 7.6)], LEAD, y=FOUNTAIN, segments=24)
    kit.cylinder(4.9, 7.5, 8.6, STONE, y=FOUNTAIN, segments=24)
    kit.dome(4.8, 8.6, 3.4, LEAD, y=FOUNTAIN, segments=24, steps=8)
    kit.alem(0.0, FOUNTAIN, 11.9, 1.8, GILT)


def minarets():
    for s in (-1, 1):
        for x, y, m in [(TALL_X, y, TALL) for y in TALL_YS] + [(SHORT_X, SHORT_Y, SHORT)]:
            kit.minaret(s * x, y, STONE, CONE, m["foot"], m["shaft"], m["balconies"], m["cone"], finial=m["finial"])


kit.carve(hall, hall_cuts)
hall_top()
kit.carve(core, core_cuts)
dome()
roof_domes()
kit.carve(court, court_cuts)
court_domes()
fountain()
minarets()

kit.finish("camlica_mosque")
