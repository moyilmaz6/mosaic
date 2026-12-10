import math

import kit

STONE, SHADE, BRONZE, VOID = "travertine", "travertine_shade", "bronze", "void"

AXIS = 121.5
FACING = 15.0
POINTING = 20.0

PLATFORM_R, PLATFORM = 12.0, 1.0
STAIR_HALF, STEP = 3.0, 0.7
LION_X, LION_Y = 4.4, 14.4

DRUM_R, DRUM = 8.5, 5.0
CORE, CORE_TOP, CORNICE, TERRACE = 4.0, 13.9, 14.6, 15.3
BUTTRESS_HALF, BUTTRESS_OUT, BUTTRESS_TOP = 1.4, 6.0, 12.6

SHAFT = (17.6, 40.8)
SHAFT_R = (1.45, 1.3)
CAPITAL = 44.2
CROWN = (44.2, 47.6, 49.3)
GLOBE_R, GLOBE_Z = 2.0, 50.3
SOCLE = 52.7
STATUE = 7.1


def octagon(flat, start=22.5):
    return kit.trace(kit.Polygon(flat / math.cos(math.radians(22.5)), 8, start=start))


def disc(r, sides=16, x=0.0, z=0.0):
    return [(x + r * math.cos(2 * math.pi * k / sides), z + r * math.sin(2 * math.pi * k / sides)) for k in range(sides)]


def platform():
    kit.cylinder(PLATFORM_R, 0.0, PLATFORM, STONE, segments=72)
    for k in range(4):
        with kit.frame(turn=90.0 * k):
            for i in range(3):
                z0 = i * PLATFORM / 3
                kit.box(-STAIR_HALF, PLATFORM_R - 1.0, z0, STAIR_HALF, PLATFORM_R + (3 - i) * STEP, z0 + PLATFORM / 3, STONE)
            for sx in (1, -1):
                kit.box(sx * (LION_X - 1.1), LION_Y - 2.2, 0.0, sx * (LION_X + 1.1), LION_Y + 2.0, 1.2, STONE)
                with kit.frame(sx * LION_X, LION_Y, 1.2):
                    lion()


# A standing lion facing +y, about 3.6 m long, its feet at z = 0.
def lion():
    kit.box(-0.75, -1.7, 0.0, 0.75, 1.9, 0.25, BRONZE)
    kit.tube([(0.0, -1.55, 1.35), (0.0, -1.3, 1.4), (0.0, -0.3, 1.4), (0.0, 0.7, 1.55), (0.0, 1.1, 1.75), (0.0, 1.3, 1.8)], [0.0, 0.48, 0.5, 0.62, 0.55, 0.0], BRONZE, segments=8)
    kit.blob(0.62, 0.72, BRONZE, 0.0, 1.05, 2.05, segments=10, steps=5)
    kit.blob(0.36, 0.34, BRONZE, 0.0, 1.55, 2.25, segments=8)
    kit.box(-0.2, 1.7, 1.95, 0.2, 2.05, 2.3, BRONZE)
    for sx in (1, -1):
        kit.bar((sx * 0.32, 0.85, 1.4), (sx * 0.32, 1.0, 0.2), 0.2, BRONZE, sides=6)
        kit.bar((sx * 0.32, -1.15, 1.35), (sx * 0.32, -1.3, 0.2), 0.22, BRONZE, sides=6)
    kit.tube([(0.0, -1.5, 1.4), (0.0, -1.95, 1.0), (0.0, -2.0, 0.45)], [0.12, 0.1, 0.08], BRONZE, segments=5, cap=True)


def drum():
    kit.lathe([(DRUM_R + 0.35, PLATFORM), (DRUM_R + 0.35, 1.5), (DRUM_R, 1.5), (DRUM_R, 4.3), (DRUM_R + 0.4, 4.4), (DRUM_R + 0.4, DRUM), (0.0, DRUM)], STONE, segments=96)
    for k in range(8):
        with kit.frame(turn=45.0 * k + 22.5):
            kit.box(-1.5, DRUM_R - 0.25, 2.0, 1.5, DRUM_R + 0.12, 4.0, BRONZE)
            kit.box(-1.7, DRUM_R - 0.25, 1.75, 1.7, DRUM_R + 0.06, 4.15, SHADE)
        with kit.frame(turn=45.0 * k):
            kit.prism([(-0.6, 3.6), (0.6, 3.6), (0.6, 2.6), (0.0, 2.1), (-0.6, 2.6)], DRUM_R - 0.2, DRUM_R + 0.25, STONE, axis="y")
            kit.prism([(-0.65, 3.6), (0.65, 3.6), (0.5, 4.15), (0.0, 3.95), (-0.5, 4.15)], DRUM_R - 0.2, DRUM_R + 0.3, STONE, axis="y")


def core():
    kit.prism(octagon(CORE), DRUM, CORE_TOP, STONE)


def niches():
    for k in range(4):
        with kit.frame(turn=90.0 * k + 45.0):
            kit.prism(kit.opening(2.4, 6.4, 11.6, 12.8), CORE - 0.45, CORE + 1.0, SHADE, axis="y", base=SHADE)


def body():
    kit.carve(core, niches)
    kit.prism(octagon(CORE + 0.45), DRUM, DRUM + 0.6, STONE)
    kit.prism(octagon(CORE + 0.5), CORE_TOP, CORNICE, STONE)
    kit.prism(octagon(3.3), CORNICE, TERRACE, STONE)
    for k in range(4):
        with kit.frame(turn=90.0 * k):
            buttress(k)
        with kit.frame(turn=90.0 * k + 45.0):
            kit.box(-1.3, CORE - 0.2, DRUM, 1.3, CORE + 1.7, DRUM + 0.6, STONE)
            kit.statue(0.3 if k % 2 else 0.0, CORE + 0.9, DRUM + 0.6, 3.4, STONE, squash=0.7, width=1.1)
            if k % 2:
                kit.lathe([(0.45, 0.0), (0.5, 0.7), (0.3, 1.25), (0.22, 1.4), (0.0, 1.6)], STONE, -0.75, CORE + 1.15, segments=8, squash=0.8)


def buttress(k):
    w = BUTTRESS_HALF
    kit.prism([(CORE - 0.5, DRUM), (BUTTRESS_OUT, DRUM), (BUTTRESS_OUT, 11.3), (BUTTRESS_OUT - 0.4, BUTTRESS_TOP), (CORE - 0.5, BUTTRESS_TOP)], -w, w, STONE, axis="x")
    kit.prism([(BUTTRESS_OUT - 0.1, 10.4), (BUTTRESS_OUT + 0.2, 10.4), (BUTTRESS_OUT + 0.2, 11.0), (BUTTRESS_OUT - 0.1, 11.3)], -w - 0.15, w + 0.15, STONE, axis="x")
    for sx in (1, -1):
        kit.prism(disc(0.7, x=BUTTRESS_OUT - 1.1, z=9.6), sx * w, sx * (w + 0.18), BRONZE, axis="x")
        kit.prism([(BUTTRESS_OUT - 1.5, 6.4), (BUTTRESS_OUT - 0.7, 6.4), (BUTTRESS_OUT - 0.85, 8.7), (BUTTRESS_OUT - 1.35, 8.7)], sx * w, sx * (w + 0.12), BRONZE, axis="x")
    kit.box(-1.55, BUTTRESS_OUT - 0.2, DRUM, 1.55, BUTTRESS_OUT + 1.7, 6.6, STONE)
    kit.box(-1.7, BUTTRESS_OUT - 0.2, 6.6, 1.7, BUTTRESS_OUT + 1.85, 6.95, STONE)
    with kit.frame(0.0, BUTTRESS_OUT + 0.75, 6.95):
        seated()
    for sx in (1, -1):
        kit.blob(0.45, 0.55, BRONZE, sx * 0.85, 4.4, BUTTRESS_TOP + 0.5, segments=8)
        kit.tube([(sx * 0.85, 4.6, BUTTRESS_TOP + 0.8), (sx * 0.95, 5.0, BUTTRESS_TOP + 1.6)], [0.25, 0.0], BRONZE, segments=6)
    kit.lathe([(0.85, BUTTRESS_TOP), (0.85, BUTTRESS_TOP + 0.25), (0.6, BUTTRESS_TOP + 0.75), (0.0, BUTTRESS_TOP + 0.9)], BRONZE, 0.0, 5.0, segments=16)
    with kit.frame(0.0, 5.0, BUTTRESS_TOP + 0.9):
        victory()


# A seated figure facing +y on z = 0, about 3.4 m high: lap and drapery forward, a shield at its side.
def seated():
    kit.prism([(-0.7, 0.0), (0.95, 0.0), (0.95, 1.2), (0.35, 1.45), (-0.7, 1.45)], -0.85, 0.85, STONE, axis="x")
    kit.lathe([(0.62, 1.3), (0.58, 2.35), (0.42, 2.7), (0.18, 2.8), (0.25, 3.0), (0.2, 3.3), (0.0, 3.45)], STONE, 0.0, -0.3, segments=10, squash=0.7)
    kit.prism(disc(0.5, x=0.25, z=1.5), -1.0, -0.82, STONE, axis="x")
    kit.tube([(0.5, -0.3, 2.45), (0.75, 0.0, 3.0), (0.8, 0.1, 3.9)], [0.0, 0.13, 0.08], STONE, segments=6, cap=True)


# A winged figure facing +y on z = 0, about 3.4 m high, one arm raised with a wreath.
def victory():
    kit.statue(0.0, 0.0, 0.0, 3.4, BRONZE, squash=0.65, width=0.9, segments=10)
    for sx in (1, -1):
        kit.prism([(sx * 0.2, 2.1), (sx * 0.5, 3.0), (sx * 1.3, 4.0), (sx * 1.45, 3.4), (sx * 1.0, 2.2)], -0.45, -0.25, BRONZE, axis="y")
    kit.tube([(0.35, 0.0, 2.6), (0.65, 0.2, 3.4), (0.7, 0.3, 4.1)], [0.0, 0.11, 0.06], BRONZE, segments=6, cap=True)
    kit.lathe([(0.0, 4.0), (0.3, 4.2), (0.0, 4.4)], BRONZE, 0.7, 0.3, segments=8)


def column():
    lo, hi = SHAFT
    r0, r1 = SHAFT_R

    def shaft(z):
        return r0 + (r1 - r0) * (z - lo) / (hi - lo)

    profile = [
        (2.45, TERRACE), (2.45, 15.9), (2.25, 16.1), (2.3, 16.6), (1.95, 16.9), (1.75, 17.0), (1.8, 17.4), (r0 + 0.1, lo - 0.1), (r0, lo),
        (shaft(23.4), 23.4), (shaft(23.4) + 0.25, 23.5), (shaft(24.1) + 0.25, 24.1), (shaft(24.2) + 0.12, 24.2), (shaft(28.7) + 0.12, 28.7), (shaft(28.8), 28.8),
        (shaft(37.2), 37.2), (shaft(37.3) + 0.15, 37.3), (shaft(39.0) + 0.15, 39.0), (shaft(39.1), 39.1),
        (r1, hi), (r1 + 0.15, hi + 0.1), (r1 + 0.15, hi + 0.35), (1.45, 41.2), (1.65, 42.4), (2.05, 43.6), (0.0, 43.6),
    ]
    kit.lathe(profile, BRONZE, segments=32)
    for k in range(8):
        with kit.frame(turn=45.0 * k + 22.5):
            kit.prism([(1.3, 41.1), (1.95, 41.6), (2.05, 42.6), (1.55, 42.3)], -0.35, 0.35, BRONZE, axis="x")
    abacus = [(2.75, 1.9), (1.9, 2.75), (-1.9, 2.75), (-2.75, 1.9), (-2.75, -1.9), (-1.9, -2.75), (1.9, -2.75), (2.75, -1.9)]
    kit.prism(abacus, 43.6, CAPITAL, BRONZE)
    for k in range(4):
        with kit.frame(turn=90.0 * k + 45.0):
            kit.prism(disc(0.55, z=43.0), 2.7, 3.35, BRONZE, axis="y")


def crown():
    z0, z1, z2 = CROWN
    kit.cylinder(1.4, z0, z1, BRONZE, segments=24)
    kit.ring(1.4, 2.1, z0, z0 + 0.4, BRONZE, segments=32)
    kit.openings(kit.Arc(1.95), 8, z0 + 0.4, z1 - 0.4, 0.7, 45.2, 46.7, BRONZE, VOID, depth=0.3, back=0.25, arch=True)
    kit.ring(1.4, 2.15, z1 - 0.4, z1, BRONZE, segments=32)
    for k in range(16):
        b = math.radians(22.5 * k)
        tip = z2 if k % 2 == 0 else z2 - 0.7
        kit.needle(2.1 * math.sin(b), 2.1 * math.cos(b), z1, tip, 0.34, BRONZE, sides=4)
    kit.blob(GLOBE_R, GLOBE_R, BRONZE, 0.0, 0.0, GLOBE_Z, segments=32, steps=12)
    kit.ring(GLOBE_R - 0.05, GLOBE_R + 0.12, GLOBE_Z - 0.2, GLOBE_Z + 0.2, BRONZE, segments=32)
    kit.cylinder(0.85, GLOBE_Z + GLOBE_R - 0.4, SOCLE, BRONZE, segments=16)


# Columbus on the socle facing +y: the right arm raised forward and pointing `POINTING` degrees to his right.
def columbus():
    s = STATUE / kit.FIGURE[-1][1]
    kit.statue(0.0, 0.0, SOCLE, STATUE, BRONZE, squash=0.72, width=1.0, segments=12)
    kit.blob(0.85, 2.0, BRONZE, 0.0, -0.45, SOCLE + 2.6, segments=10)
    shoulder = (0.5 * s, 0.1, SOCLE + 2.55 * s)
    p = math.radians(POINTING)
    reach, rise = 3.0, math.radians(35.0)
    tip = (shoulder[0] + reach * math.cos(rise) * math.sin(p), shoulder[1] + reach * math.cos(rise) * math.cos(p), shoulder[2] + reach * math.sin(rise))
    elbow = tuple((a + b) / 2 for a, b in zip(shoulder, tip))
    kit.tube([shoulder, elbow, tip], [0.4, 0.33, 0.24], BRONZE, segments=8, cap=True)
    kit.tube([(-0.5 * s, 0.0, SOCLE + 2.55 * s), (-0.75 * s, 0.1, SOCLE + 1.7 * s), (-0.7 * s, 0.35, SOCLE + 1.25 * s)], [0.38, 0.32, 0.25], BRONZE, segments=8, cap=True)
    kit.bar((-0.7 * s, 0.45, SOCLE + 0.85 * s), (-0.7 * s, 0.45, SOCLE + 1.75 * s), 0.22, BRONZE, sides=8)


with kit.frame(turn=AXIS):
    platform()
    drum()
    body()
    column()
    crown()
    with kit.frame(turn=FACING):
        columbus()

kit.finish("columbus_monument", cell=2.0)
