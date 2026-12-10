from contextlib import contextmanager

import kit

BRICK, BRICK_SHADE, STONE, SHADE, COPPER, GILT, VOID = (
    "brick_red", "brick_red_shade", "marble", "marble_shade", "copper", "gilt", "void",
)

CENTRE = (-0.33, 0.51)

PLINTH, PLINTH_HALF = 0.8, 6.4
HALF = 6.0
SHAFT_TOP, FRIEZE_TOP = 50.0, 52.0
FLUTES, FLUTE_W, FLUTE_D = (-4.0, -1.335, 1.335, 4.0), 2.0, 0.25
FLUTE_SPRING, FLUTE_CROWN = 50.8, 51.8
WINDOWS = [12.4 + 5.04 * k for k in range(8)]
WINDOW_U = 4.0

PODIUM, PODIUM_HALF = 54.1, 6.15
BELFRY, BELFRY_HALF, BELFRY_TOP = 55.4, 6.25, 63.8
BELLS, BELL_W, BELL_PIER = 56.3, 1.75, 0.4
BELL_SPRING = 59.6
GREAT_TOP = 65.0
RAIL_HALF, RAIL_TOP = 6.4, 66.7
ATTIC_HALF, ATTIC_TOP = 5.9, 72.3
FRIEZE2_TOP, CORNICE_TOP = 74.0, 74.8
SPIRE, SPIRE_HALF, SPIRE_TOP, SPIRE_TIP_HALF = 75.2, 5.1, 92.3, 0.9
HIP, HIP_TIP, HIP_PROUD = 0.95, 0.35, 0.15
ANGEL = 94.5

LOG_BACK, LOG_FRONT, LOG_HALF = -6.0, -11.55, 7.55
TERRACE = -16.15
STEPS, GATE = -17.2, 1.3
LOG_TOP, ROOF_TOP, ROOF_OUT = 8.0, 8.3, 0.3
ARCHES = (-4.4, 0.0, 4.4)
PAIRS = (-6.6, -2.2, 2.2, 6.6)


def square(h):
    return [(-h, -h), (h, -h), (h, h), (-h, h)]


def rect(u0, u1, z0, z1):
    return [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]


def slab(rows, cap=STONE):
    kit.loft([(z, square(h)) for z, h in rows], STONE, cap=cap, smooth=False)


# Inside: u along face k (k quarter turns clockwise from the +y face) from its centre, toward the viewer's left; y out of it, z up.
@contextmanager
def face(k, half=HALF):
    with kit.frame(turn=90.0 * k), kit.side((-half, half), (half, half)), kit.frame(x=half):
        yield


def balustrade(a, b, z0, z1, panel):
    with kit.side(a, b) as length:
        depth, base, rail = 0.4, 0.22, 0.18
        kit.box(0.0, -depth, z0, length, 0.0, z0 + base, STONE)
        kit.box(0.0, -depth, z1 - rail, length, 0.0, z1, STONE)
        n = max(1, round(length / panel))
        posts = [length * i / n for i in range(n + 1)]
        for u in posts:
            kit.box(max(0.0, u - 0.22), -depth, z0 + base, min(length, u + 0.22), 0.0, z1 - rail, STONE)
        for p, q in zip(posts, posts[1:]):
            count = max(1, round((q - p - 0.44) / 0.38))
            for i in range(count):
                u = p + 0.22 + (q - p - 0.44) * (i + 0.5) / count
                kit.box(u - 0.085, -depth / 2 - 0.1, z0 + base, u + 0.085, -depth / 2 + 0.1, z1 - rail, STONE)


def window(u, z):
    return kit.opening(0.6, z - 0.7, z + 0.4, z + 0.7, u=u)


def door():
    return kit.opening(1.3, PLINTH, 3.0, 3.65, u=-1.335)


def bell(i):
    u = -4.1 + BELL_W / 2 + i * (BELL_W + BELL_PIER)
    return kit.opening(BELL_W, BELLS, BELL_SPRING, BELL_SPRING + BELL_W / 2, u=u)


def tower_body():
    kit.prism(square(HALF), PLINTH, SHAFT_TOP, BRICK)
    kit.prism(square(HALF), SHAFT_TOP, FRIEZE_TOP, STONE)
    kit.prism(square(6.1), FRIEZE_TOP, 52.3, STONE)
    kit.prism(square(PODIUM_HALF), 52.3, PODIUM, STONE)
    kit.prism(square(BELFRY_HALF), BELFRY - 0.1, BELFRY_TOP, STONE)


def tower_cuts():
    for k in range(4):
        with face(k):
            foot = LOG_TOP if k == 3 else PLINTH - 0.5
            for u in FLUTES:
                kit.hole(rect(u - FLUTE_W / 2, u + FLUTE_W / 2, foot, SHAFT_TOP + 0.05), FLUTE_D, BRICK_SHADE, BRICK)
                kit.hole(kit.opening(FLUTE_W, SHAFT_TOP - 0.05, FLUTE_SPRING, FLUTE_CROWN, u=u), FLUTE_D, STONE, SHADE)
            for z in WINDOWS:
                kit.hole(window(WINDOW_U, z), FLUTE_D + 0.5, STONE, VOID)
            if k == 2:
                kit.hole(door(), FLUTE_D + 0.6, STONE, VOID)
        with face(k, BELFRY_HALF):
            for i in range(4):
                kit.hole(bell(i), 1.2, SHADE, VOID)


def shaft_trim():
    for k in range(4):
        with face(k), kit.frame(y=-FLUTE_D):
            for z in WINDOWS:
                kit.surround(window(WINDOW_U, z), 0.2, 0.12, STONE)
            if k == 2:
                kit.surround(door(), 0.25, 0.15, STONE)
    kit.box(-PLINTH_HALF, -PLINTH_HALF, 0.0, PLINTH_HALF, PLINTH_HALF, PLINTH, STONE)
    kit.box(0.33, -7.0, 0.0, 2.03, -PLINTH_HALF, 0.4, STONE, top=SHADE)
    kit.box(0.33, -6.7, 0.4, 2.03, -PLINTH_HALF, PLINTH, STONE, top=SHADE)


def belfry():
    slab([(PODIUM, PODIUM_HALF), (54.6, 6.6), (55.0, 6.93), (BELFRY, 6.93)])
    kit.prism(square(6.4), 61.6, 61.9, STONE)
    for k in range(4):
        with face(k, BELFRY_HALF):
            for s in (-1, 1):
                kit.box(s * 5.175 - 0.55, -0.1, BELLS, s * 5.175 + 0.55, 0.12, 61.6, STONE)
    slab([(BELFRY_TOP, BELFRY_HALF), (64.3, 6.8), (64.6, 7.25), (GREAT_TOP, 7.25)])
    corners = [(-RAIL_HALF, RAIL_HALF), (RAIL_HALF, RAIL_HALF), (RAIL_HALF, -RAIL_HALF), (-RAIL_HALF, -RAIL_HALF)]
    for a, b in zip(corners, corners[1:] + corners[:1]):
        balustrade(a, b, GREAT_TOP, RAIL_TOP, 3.2)


def justice():
    kit.box(-0.9, 0.0, 67.2, 0.9, 0.5, 68.4, STONE)
    kit.statue(0.0, 0.3, 67.4, 2.9, STONE, squash=0.6, width=1.3)
    for s in (-1, 1):
        kit.box(s * 1.05, 0.0, 67.3, s * 2.2, 0.55, 68.2, STONE)
        kit.box(s * 1.05, 0.0, 68.2, s * 1.6, 0.65, 68.9, STONE)


def lion():
    kit.box(-1.6, 0.0, 68.4, 1.4, 0.5, 69.5, STONE)
    kit.box(1.3, 0.0, 69.0, 2.2, 0.6, 70.2, STONE)
    for u in (-1.4, 0.9):
        kit.box(u, 0.0, 67.6, u + 0.45, 0.4, 68.4, STONE)
    kit.prism([(-1.3, 69.5), (0.9, 69.5), (-0.2, 71.3), (-1.7, 71.0)], 0.0, 0.35, STONE, axis="y")
    kit.box(1.7, 0.0, 67.7, 2.4, 0.45, 68.8, STONE)


def attic():
    kit.prism(square(ATTIC_HALF), GREAT_TOP, ATTIC_TOP, BRICK)
    for k in range(4):
        with face(k, ATTIC_HALF):
            for s in (-1, 1):
                kit.box(s * ATTIC_HALF - 0.55 * s, -0.3, GREAT_TOP, s * (ATTIC_HALF + 0.08), 0.08, ATTIC_TOP, STONE)
            kit.surround(rect(-4.8, 4.8, 67.0, 71.9), 0.22, 0.08, STONE)
            if k % 2:
                justice()
            else:
                lion()
    kit.prism(square(6.0), ATTIC_TOP, FRIEZE2_TOP, STONE)
    slab([(FRIEZE2_TOP, 6.0), (74.4, 6.25), (CORNICE_TOP, 6.25), (CORNICE_TOP, 5.25), (SPIRE, 5.25)])


def hips(half, band, proud):
    points = []
    for x, y in square(half):
        sx, sy = (1 if x > 0 else -1), (1 if y > 0 else -1)
        before, after = (x, y - sy * band), (x - sx * band, y)
        if sx * sy < 0:
            before, after = after, before
        points += [before, (x + sx * proud, y + sy * proud), after]
    return points


def spire():
    rings = [(SPIRE, hips(SPIRE_HALF, HIP, HIP_PROUD)), (SPIRE_TOP, hips(SPIRE_TIP_HALF, HIP_TIP, 0.05))]
    kit.loft(rings, COPPER, edges=[STONE, STONE, COPPER] * 4, cap=STONE, smooth=False)
    kit.prism(square(0.9), SPIRE_TOP, 93.4, STONE)
    kit.prism(square(1.0), 93.4, 93.7, STONE)
    kit.prism(square(0.55), 93.7, ANGEL, STONE)


def angel():
    kit.cylinder(0.5, ANGEL, ANGEL + 0.15, GILT, segments=12)
    kit.statue(0.0, 0.0, ANGEL + 0.15, 3.2, GILT, squash=0.7, segments=10)
    for s in (-1, 1):
        kit.prism([(s * 0.15, 95.6), (s * 0.2, 97.4), (s * 1.15, 98.1), (s * 0.95, 96.7)], -0.45, -0.2, GILT, axis="x")
    kit.bar((0.25, 0.35, 97.2), (0.3, 0.55, 98.6), 0.12, GILT, sides=6)


@contextmanager
def front():
    with kit.side((LOG_FRONT, -LOG_HALF), (LOG_FRONT, LOG_HALF)), kit.frame(x=LOG_HALF):
        yield


def loggetta_body():
    kit.box(LOG_FRONT, -LOG_HALF, PLINTH, LOG_BACK + 0.1, LOG_HALF, LOG_TOP, STONE)


def loggetta_cuts():
    with front():
        for a in ARCHES:
            kit.hole(kit.opening(2.4, PLINTH, 4.0, 5.2, u=a), 0.7, SHADE, VOID)
            kit.hole(rect(a - 1.5, a + 1.5, 6.5, 7.75), 0.15, SHADE, SHADE)
        for g in PAIRS:
            kit.hole(kit.opening(0.9, 2.1, 4.2, 4.65, u=g), 0.45, SHADE, SHADE)
            kit.hole(rect(g - 0.5, g + 0.5, 6.5, 7.75), 0.15, SHADE, SHADE)
    for a, b in (((LOG_FRONT, LOG_HALF), (LOG_BACK, LOG_HALF)), ((LOG_BACK, -LOG_HALF), (LOG_FRONT, -LOG_HALF))):
        with kit.side(a, b) as length:
            kit.hole(kit.opening(1.8, 2.0, 3.9, 4.8, u=length / 2), 0.5, SHADE, VOID)


def loggetta():
    with front():
        kit.box(-LOG_HALF, 0.0, 5.4, LOG_HALF, 0.2, 6.2, STONE)
        for g in PAIRS:
            kit.box(g - 1.05, 0.0, PLINTH, g + 1.05, 0.75, 2.0, STONE)
            kit.box(g - 1.1, 0.0, 5.4, g + 1.1, 0.8, 6.2, STONE)
            for d in (-0.7, 0.7):
                kit.column(g + d, 0.45, 2.0, 3.4, 0.24, STONE)
            kit.statue(g, -0.22, 2.15, 1.9, VOID, squash=0.6)
    edge = LOG_HALF + ROOF_OUT
    kit.box(LOG_FRONT - ROOF_OUT, -edge, LOG_TOP, LOG_BACK, edge, ROOF_TOP, STONE, top=SHADE)
    kit.box(TERRACE, -LOG_HALF, 0.0, LOG_BACK, LOG_HALF, PLINTH, STONE, top=SHADE)
    kit.box(STEPS, -GATE, 0.0, TERRACE, GATE, 0.4, STONE, top=SHADE)
    kit.box(-16.7, -GATE, 0.4, TERRACE, GATE, PLINTH, STONE, top=SHADE)
    rail = LOG_FRONT - ROOF_OUT + 0.1
    side = edge - 0.1
    for a, b in (((rail, -side), (rail, side)), ((rail, side), (LOG_BACK, side)), ((LOG_BACK, -side), (rail, -side))):
        balustrade(a, b, ROOF_TOP, ROOF_TOP + 1.0, 2.5)
    for a, b in (
        ((TERRACE, -LOG_HALF), (TERRACE, -GATE)),
        ((TERRACE, GATE), (TERRACE, LOG_HALF)),
        ((TERRACE, LOG_HALF), (LOG_FRONT, LOG_HALF)),
        ((LOG_FRONT, -LOG_HALF), (TERRACE, -LOG_HALF)),
    ):
        balustrade(a, b, PLINTH, 1.9, 2.3)


def body():
    tower_body()
    loggetta_body()


def cuts():
    tower_cuts()
    loggetta_cuts()


with kit.frame(*CENTRE):
    kit.carve(body, cuts)
    shaft_trim()
    belfry()
    attic()
    spire()
    angel()
    loggetta()

kit.finish("campanile_san_marco")
