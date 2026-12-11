import math

import kit

RED, CREAM, ROOF, GOLD, GLASS, SHADE, SLATE = "brick_vermilion", "marble", "copper_dark", "gold", "glass", "marble_shade", "anthracite"

PLINTH, RED_BAND, CREAM_BAND = 1.2, 1.2, 0.9

HALF, ARM, CROSS = 15.6, 6.8, 17.9
WEST, EAST, CROSS_W, CROSS_E = -17.6, 25.2, -6.6, 14.4
C = (0.0, 3.9)
EAVES, ARM_TOP, ARM_RISE = 18.0, 20.0, 4.2

APSE_Y, APSE_R, APSE_TOP, APSE_RISE = 26.2, 8.8, 12.0, 4.6
SIDE_APSE_X, SIDE_APSE_Y, SIDE_APSE_R, SIDE_APSE_TOP = 10.0, 26.4, 2.2, 9.0

BASE_HALF, BASE_TOP = 9.85, 24.0
DRUM_R, DRUM_TOP, RING_R, RING_TOP = 9.4, 37.4, 8.7, 39.6
DOME = [(9.75, 39.5, SLATE), (9.7, 40.1), (9.3, 41.6), (8.75, 43.2), (7.85, 44.9), (6.5, 46.4), (4.75, 47.6), (2.8, 48.5), (0.0, 48.9)]
LANTERN_R, LANTERN_TOP = 2.2, 50.6

CORNERS = [(sx * 9.5, C[1] + sy * 14.6) for sx in (-1, 1) for sy in (-1, 1)]
CORNER_DRUM, CORNER_BASE, CORNER_TOP = 3.4, 20.0, 25.6
CORNER_DOME = [(3.95, 0.0, SLATE), (3.95, 0.3), (3.8, 0.9), (3.55, 1.6), (3.05, 2.35), (2.3, 3.0), (1.35, 3.45), (0.0, 3.7)]

TOWER_Y = -29.5
TIERS = [(0.0, 21.4, 6.9, 6.35), (21.4, 35.4, 5.6, 5.1), (35.4, 45.0, 4.3, 3.85)]
BELFRY_R, BELFRY_TOP = 3.4, 55.5
HELMET = [(3.8, 55.9), (3.95, 56.4), (3.8, 57.3), (3.5, 58.5), (3.0, 59.7), (2.4, 60.8), (1.85, 61.8), (1.5, 62.6), (1.45, 63.0)]
LANTERN = (1.25, 63.0, 68.0)
NEEDLE = [(1.95, 68.0), (1.95, 68.24), (1.45, 68.29), (1.65, 68.67), (1.6, 69.15), (1.2, 69.62), (0.75, 70.01), (0.7, 71.25), (0.95, 71.35), (0.5, 71.54), (0.1, 74.5)]
WING_X0, WING_X1, WING_Y0, WING_Y1, WING_TOP = 6.9, 16.0, -36.0, -17.6, 10.0
LINK_TOP = 19.0


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


# The wall colour above height z: a cream plinth, then red and cream courses from it.
def course(z):
    if z < PLINTH - 1e-6:
        return CREAM
    return RED if (z - PLINTH + 1e-6) % (RED_BAND + CREAM_BAND) < RED_BAND else CREAM


def levels(z0, z1):
    period = RED_BAND + CREAM_BAND
    cuts = {z0, PLINTH}
    k = 0
    while PLINTH + k * period < z1:
        cuts.update((PLINTH + k * period, PLINTH + k * period + RED_BAND))
        k += 1
    return sorted(z for z in cuts if z0 - 1e-6 <= z < z1 - 1e-3)


def striped(plan, z0, z1, cap=None, base=None, smooth=False):
    rings = [(z, plan, course(z)) for z in levels(z0, z1)] + [(z1, plan)]
    kit.loft(rings, RED, cap=cap, base=base, smooth=smooth)


def striped_drum(r, z0, z1, x, y, segments=48):
    kit.lathe([(r, z, course(z)) for z in levels(z0, z1)] + [(r, z1, CREAM)], RED, x, y, segments=segments)


def half_ellipse(mid, half, z, rise, steps=12):
    return [(mid + half * math.cos(math.pi * i / steps), z + rise * math.sin(math.pi * i / steps)) for i in range(steps + 1)]


def apse_plan(x, y, r, back, steps=16):
    a = math.asin(min(1.0, max(-1.0, (back - y) / r)))
    pts = []
    for i in range(steps + 1):
        t = -a + (math.pi + 2 * a) * i / steps
        pts.append((x + r * math.cos(t), y + r * math.sin(t)))
    return [(x + r * math.cos(-a), back)] + pts[1:-1] + [(x - r * math.cos(-a), back)]


def body():
    striped(rect(-HALF, WEST, HALF, EAST), 0.0, EAVES, cap=ROOF, base=RED)
    striped(rect(-CROSS, CROSS_W, CROSS, CROSS_E), 0.0, ARM_TOP + ARM_RISE, cap=ROOF, base=RED)
    striped(rect(-ARM, WEST, ARM, EAST), 0.0, ARM_TOP + ARM_RISE, cap=ROOF, base=RED)
    striped(apse_plan(0.0, APSE_Y, APSE_R, EAST - 0.4), 0.0, APSE_TOP, cap=ROOF, base=RED)
    for sx in (-1, 1):
        striped(apse_plan(sx * SIDE_APSE_X, SIDE_APSE_Y, SIDE_APSE_R, EAST - 0.4, 8), 0.0, SIDE_APSE_TOP, cap=ROOF, base=RED)
    striped(rect(-BASE_HALF, C[1] - BASE_HALF, BASE_HALF, C[1] + BASE_HALF), EAVES - 1.0, BASE_TOP, cap=ROOF, base=RED)


def outside_arch(half, z, rise, steps=12):
    arc = half_ellipse(0.0, half, z, rise, steps)
    top, side = z + rise + 2.0, half + 20.0
    return [(-side, z), (-side, top), (side, top), (side, z)] + arc


def arched(width, sill, head, u=0.0):
    return kit.opening(width, sill, head - width / 2, head, u=u, steps=4)


def window(x, y, turn, width, sill, head, depth=0.8, proud=0.8):
    with kit.frame(x, y, turn=turn):
        kit.hole(arched(width, sill, head), depth, SHADE, GLASS, proud=proud)


# The middle (x, y) of each arm's end face and its outward bearing.
def arm_ends():
    yield 0.0, EAST, 0.0
    yield 0.0, WEST, 180.0
    yield CROSS, C[1], 90.0
    yield -CROSS, C[1], -90.0


def cuts():
    for turn in (0.0, 90.0):
        with kit.frame(C[0], C[1], turn=turn):
            for a, b in ((-40.0, -ARM), (ARM, 40.0)):
                kit.prism(outside_arch(ARM, ARM_TOP, ARM_RISE), a, b, ROOF, axis="y")
    for x, y, turn in arm_ends():
        with kit.frame(x, y, turn=turn):
            for u, w, head in ((-3.2, 1.6, 9.0), (0.0, 2.0, 10.0), (3.2, 1.6, 9.0)):
                kit.hole(arched(w, 3.6, head, u), 0.9, SHADE, GLASS)
            for u in (-3.2, 0.0, 3.2):
                kit.hole(arched(1.6, 12.0, 16.8, u), 0.8, SHADE, GLASS)
            kit.hole(kit.trace(kit.Polygon(1.3, 16, x=0.0, y=ARM_TOP + 1.0)), 0.7, SHADE, GLASS)
    for sx in (-1, 1):
        for y in (WEST + 5.4, EAST - 5.4):
            window(sx * HALF, y, sx * 90.0, 1.8, 4.0, 9.6)
            window(sx * HALF, y, sx * 90.0, 1.6, 12.0, 16.2)
        window(sx * 11.2, EAST, 0.0, 1.8, 4.0, 9.6)
        window(sx * 11.2, EAST, 0.0, 1.6, 12.0, 16.2)
    for t in (-50.0, 0.0, 50.0):
        a = math.radians(t)
        window(APSE_R * math.sin(a), APSE_Y + APSE_R * math.cos(a), t, 1.6, 4.0, 9.4, proud=1.2)


def drum_body():
    striped_drum(DRUM_R, BASE_TOP, DRUM_TOP, *C)


def drum_cuts():
    for k in range(16):
        t = 360.0 * (k + 0.5) / 16
        a = math.radians(t)
        with kit.frame(C[0] + DRUM_R * math.sin(a), C[1] + DRUM_R * math.cos(a), turn=t):
            kit.hole(arched(1.5, 27.2, 34.6), 0.8, SHADE, GLASS, proud=1.0)


def cornice(r, z, depth, colour=CREAM, x=C[0], y=C[1]):
    kit.lathe([(r - 0.3, z - depth), (r + 0.35, z - 0.15), (r + 0.35, z), (r - 0.3, z)], colour, x, y, segments=48)


# An Orthodox cross h tall from z, its bars t thick, its arms across x.
def cross(x, y, z, h, t):
    kit.box(x - t / 2, y - t / 2, z, x + t / 2, y + t / 2, z + h, GOLD)
    kit.box(x - 0.26 * h, y - t / 2, z + 0.66 * h - t / 2, x + 0.26 * h, y + t / 2, z + 0.66 * h + t / 2, GOLD)
    kit.box(x - 0.14 * h, y - t / 2, z + 0.86 * h - t / 2, x + 0.14 * h, y + t / 2, z + 0.86 * h + t / 2, GOLD)
    kit.bar((x - 0.17 * h, y, z + 0.36 * h), (x + 0.17 * h, y, z + 0.26 * h), t / 2, GOLD)


# A gilt neck and ball under a cross, standing on (x, y, z): the whole finial reaches top.
def finial(x, y, z, top, r):
    neck = 0.22 * (top - z)
    kit.lathe([(r, z - 0.1), (0.75 * r, z + 0.4 * neck), (0.45 * r, z + neck), (0.0, z + neck)], GOLD, x, y, segments=12)
    ball = 0.55 * r
    b0 = z + neck
    kit.lathe([(0.0, b0)] + [(ball * math.sin(math.pi * i / 8), b0 + ball - ball * math.cos(math.pi * i / 8)) for i in range(1, 8)] + [(0.0, b0 + 2 * ball)], GOLD, x, y, segments=12)
    c0 = b0 + 2 * ball - 0.05
    cross(x, y, c0, top - c0, max(0.3, 0.075 * (top - c0)))


def central():
    kit.carve(drum_body, drum_cuts)
    cornice(DRUM_R, DRUM_TOP + 0.2, 0.8)
    kit.openings(kit.Arc(RING_R, x=C[0], y=C[1]), 32, DRUM_TOP + 0.2, RING_TOP, 1.0, DRUM_TOP + 0.5, RING_TOP - 0.35, CREAM, SLATE, depth=0.6, back=0.8, arch=True, segments=4)
    kit.prism(kit.offset(rect(-BASE_HALF, C[1] - BASE_HALF, BASE_HALF, C[1] + BASE_HALF), 0.35), BASE_TOP - 0.5, BASE_TOP, CREAM)
    kit.lathe(DOME, ROOF, *C, segments=56)
    kit.ribs([p[:2] for p in DOME[1:-2]], 16, 0.3, 0.12, ROOF, *C, start=11.25)
    kit.cylinder(LANTERN_R, DOME[-1][1] - 0.6, LANTERN_TOP, CREAM, *C, segments=24)
    kit.lathe([(LANTERN_R + 0.2, LANTERN_TOP), (LANTERN_R, LANTERN_TOP + 0.5), (1.5, LANTERN_TOP + 1.3), (0.0, LANTERN_TOP + 1.7)], ROOF, *C, segments=24)
    finial(C[0], C[1], LANTERN_TOP + 1.6, 59.0, 0.5)


def corner_body(x, y):
    def build():
        kit.box(x - 3.9, y - 3.9, EAVES - 0.5, x + 3.9, y + 3.9, CORNER_BASE, CREAM)
        striped_drum(CORNER_DRUM, CORNER_BASE, CORNER_TOP, x, y, segments=32)

    def holes():
        for k in range(8):
            t = 45.0 * (k + 0.5)
            a = math.radians(t)
            with kit.frame(x + CORNER_DRUM * math.sin(a), y + CORNER_DRUM * math.cos(a), turn=t):
                kit.hole(arched(0.9, 21.2, 24.4), 0.5, SHADE, GLASS, proud=0.6)

    build.__name__ = holes.__name__ = f"corner_{x:+.0f}_{y:+.0f}"
    holes.__name__ += "_cuts"
    kit.carve(build, holes)


def corner(x, y):
    corner_body(x, y)
    cornice(CORNER_DRUM, CORNER_TOP + 0.1, 0.5, x=x, y=y)
    base = CORNER_TOP + 0.1
    profile = [(p[0], base + p[1]) + tuple(p[2:]) for p in CORNER_DOME]
    kit.lathe(profile, ROOF, x, y, segments=40)
    finial(x, y, profile[-1][1] - 0.1, 35.5, 0.35)


def roofs():
    with kit.frame(C[0], C[1]):
        kit.vault(-ARM - 0.35, ARM + 0.35, WEST - C[1] + 0.4, EAST - C[1] - 0.4, ARM_TOP, ARM_RISE + 0.3, ROOF, along="y", end=ROOF)
        kit.vault(-CROSS + 0.4, CROSS - 0.4, -ARM - 0.35, ARM + 0.35, ARM_TOP, ARM_RISE + 0.3, ROOF, along="x", end=ROOF)
    kit.hood(-APSE_R - 0.3, APSE_R + 0.3, EAST + 1.0, APSE_TOP, APSE_RISE, APSE_R + 0.3, ROOF)
    for sx in (-1, 1):
        x = sx * SIDE_APSE_X
        kit.hood(x - SIDE_APSE_R - 0.2, x + SIDE_APSE_R + 0.2, SIDE_APSE_Y, SIDE_APSE_TOP, 1.6, SIDE_APSE_R + 0.2, ROOF)


def archivolt(u, half, z, rise, width, proud=0.3, colour=CREAM):
    outer = half_ellipse(u, half + width, z, rise + width)
    inner = half_ellipse(u, half, z, rise)
    kit.prism(outer + inner[::-1], -0.1, proud, colour, axis="y")


def archivolts():
    for x, y, turn in arm_ends():
        with kit.frame(x, y, turn=turn):
            archivolt(0.0, ARM, ARM_TOP, ARM_RISE, 0.6, 0.35)
            kit.box(-ARM - 0.6, -0.3, ARM_TOP - 0.6, ARM + 0.6, 0.35, ARM_TOP, CREAM)
    kit.prism(kit.offset(rect(-HALF, WEST, HALF, EAST), 0.3), EAVES - 0.6, EAVES, CREAM)


def tower_body():
    for z0, z1, hx, hy in TIERS:
        striped(rect(-hx, TOWER_Y - hy, hx, TOWER_Y + hy), z0, z1, cap=CREAM, base=RED)
    striped(rect(-WING_X1, WING_Y0, WING_X1, WING_Y1), 0.0, WING_TOP, cap=ROOF, base=RED)
    striped(rect(-WING_X0, TOWER_Y + TIERS[0][3] - 0.4, WING_X0, WEST + 0.4), 0.0, LINK_TOP, cap=ROOF, base=RED)
    octagon = kit.trace(kit.Polygon(BELFRY_R / math.cos(math.pi / 8), 8, start=0.0, y=TOWER_Y))
    striped(octagon, TIERS[-1][1], BELFRY_TOP, cap=CREAM, base=RED)


# The four faces of a tier: a frame on each face's middle, its outward axis +y.
def faces(hx, hy):
    for k in range(4):
        with kit.frame(0.0, TOWER_Y, turn=90.0 * k):
            with kit.frame(y=hy if k % 2 == 0 else hx):
                yield k


def tower_cuts():
    with kit.frame(0.0, TOWER_Y - TIERS[0][3], turn=180.0):
        kit.hole(arched(4.4, 0.0, 9.6), 1.8, SHADE, GLASS)
    for k in faces(*TIERS[0][2:]):
        for u in (-3.0, 3.0):
            kit.hole(arched(1.5, 12.8, 18.2, u), 0.8, SHADE, GLASS)
    for k in faces(*TIERS[1][2:]):
        kit.hole(arched(4.0, 24.0, 33.6), 1.6, SHADE, GLASS)
    for k in faces(*TIERS[2][2:]):
        for u in (-1.0, 1.0):
            kit.hole(arched(1.3, 37.2, 43.2, u), 0.8, SHADE, GLASS)
    for k in range(8):
        t = 45.0 * k + 22.5
        a = math.radians(t)
        with kit.frame(BELFRY_R * math.sin(a), TOWER_Y + BELFRY_R * math.cos(a), turn=t):
            kit.hole(arched(1.3, 47.6, 53.6), 0.7, SHADE, GLASS)


def spire():
    y = TOWER_Y
    kit.prism(kit.trace(kit.Polygon(BELFRY_R / math.cos(math.pi / 8) + 0.35, 8, start=0.0, y=y)), BELFRY_TOP - 0.4, BELFRY_TOP + 0.4, CREAM)
    kit.lathe(HELMET, SLATE, 0.0, y, segments=8, smooth=False)
    r, z0, z1 = LANTERN
    kit.openings(kit.Polygon(r / math.cos(math.pi / 8), 8, start=0.0, y=y), 8, z0, z1, 0.5, z0 + 0.6, z1 - 0.6, SLATE, GLASS, depth=0.2, back=0.6, arch=True)
    kit.lathe(NEEDLE, SLATE, 0.0, y, segments=8, smooth=False)
    finial(0.0, y, NEEDLE[-1][1] - 0.3, 80.0, 0.4)


def turret(x, y, z0, z1, r):
    striped_drum(r, z0, z1, x, y, segments=12)
    kit.lathe([(r + 0.15, z1), (r + 0.15, z1 + 0.3), (r * 0.9, z1 + 0.8), (r * 0.5, z1 + 1.3), (0.0, z1 + 1.6 * r + 0.3)], SLATE, x, y, segments=12)


def tower_dress():
    for z0, z1, hx, hy in TIERS:
        kit.prism(kit.offset(rect(-hx, TOWER_Y - hy, hx, TOWER_Y + hy), 0.3), z1 - 0.5, z1, CREAM)
    for k in faces(*TIERS[1][2:]):
        kit.surround(arched(4.0, 24.0, 33.6), 0.5, 0.3, CREAM)
    for k in faces(*TIERS[2][2:]):
        kit.surround(kit.opening(4.0, 36.8, 42.4, 44.3, steps=6), 0.3, 0.2, CREAM)
    with kit.frame(0.0, TOWER_Y - TIERS[0][3], turn=180.0):
        archivolt(0.0, 2.2, 7.4, 2.2, 0.7, 0.4)
        for u in (-2.9, 2.9):
            kit.box(u - 0.35, -0.05, 0.0, u + 0.35, 0.4, 7.4, CREAM)
    for k in faces(*TIERS[0][2:]):
        half = (TIERS[0][2] if k % 2 else TIERS[0][3]) - 1.4
        kit.prism(half_ellipse(0.0, half, TIERS[0][1] - 0.5, 2.8), -1.0, 0.2, RED, axis="y")
        archivolt(0.0, half, TIERS[0][1] - 0.5, 2.8, 0.5, 0.35)
        roundel = kit.trace(kit.Polygon(1.0, 12, x=0.0, y=TIERS[0][1] + 0.6))
        kit.prism(roundel, -0.2, 0.25, GLASS, axis="y")
        kit.surround(roundel, 0.3, 0.35, CREAM)
    for (z0, z1, hx, hy), r, top in ((TIERS[1], 0.95, 36.8), (TIERS[2], 0.75, 46.2)):
        for sx in (-1, 1):
            for sy in (-1, 1):
                turret(sx * hx, TOWER_Y + sy * hy, z0, top, r)
    for sx in (-1, 1):
        x = sx * (WING_X0 + WING_X1) / 2
        kit.cylinder(2.6, WING_TOP, WING_TOP + 2.4, CREAM, x, TOWER_Y, segments=24)
        prof = [(p[0] * 0.75, WING_TOP + 2.4 + p[1] * 0.75) + tuple(p[2:]) for p in CORNER_DOME]
        kit.lathe(prof, ROOF, x, TOWER_Y, segments=32)
        finial(x, TOWER_Y, prof[-1][1] - 0.1, 20.0, 0.3)


kit.carve(body, cuts)
roofs()
archivolts()
central()
for x, y in CORNERS:
    corner(x, y)
kit.carve(tower_body, tower_cuts)
tower_dress()
spire()

kit.finish("annunciation_cathedral")
