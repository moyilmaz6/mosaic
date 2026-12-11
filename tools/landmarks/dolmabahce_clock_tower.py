import math
from contextlib import contextmanager

import kit

STONE, SHADE, VOID, DIAL, IRON = "travertine", "travertine_shade", "void", "trencadis", "anthracite"

# Faces k quarter turns clockwise from +y: 0 the Bosphorus, 1 the mosque, 2 the land, 3 the palace's Treasury Gate.
DOOR = 2
TUGHRA = (0, 2)

PLATFORM, PLATFORM_TOP, STEPS = 5.5, 0.9, 6
STAIR_HALF, STAIR_RUN = 1.6, 1.2
FOUNTAIN = 4.95

G_CORE, G_PLINTH, G_NOTCH, G_FOOT = 3.75, 4.25, 2.3, 2.3
G_COLUMNS, G_V, G_R, G_TOP = (2.7, 3.3), 4.0, 0.25, 6.2
G_ENTABLATURE, G_CORNICE = (4.35, 6.95), (4.5, 7.3)
G_ARCH = (2.4, 5.1, 6.3)
G_WINDOW = (1.4, 2.2, 4.75)
BAROMETER = (5.7, 0.38)

S_CORE, S_BAND, S_FOOT = 3.2, 3.75, 8.7
S_COLUMNS, S_V, S_R, S_TOP = (2.2, 2.8), 3.45, 0.22, 12.15
S_ENTABLATURE, S_CORNICE = (3.7, 12.9), (3.85, 13.25)
S_WINDOW = (1.4, 9.1, 11.05)
MEDALLION = (2.15, 3.2, 3.8, 4.25, 8.6)
S_PEDIMENT = (1.5, 0.95)
URNS = (2.15, 3.05, 3.05, 3.8, 0.9)

T_CORE, T_TOP = 2.85, 18.2
T_WINDOW = (1.15, 14.7, 16.9)
T_PILASTER, T_PANEL = 2.5, 1.65
CORBELS = [(2.98, 18.45), (3.12, 18.65)]
BALCONY, BALCONY_FLOOR, BALCONY_TOP = 3.3, (18.65, 19.1), 20.05

C_CORE, C_TOP = 2.75, 23.6
CLOCK_Z, RING_R, DIAL_R = 22.1, 0.95, 0.8
OCULUS = (20.5, 0.6, 0.28)
C_PILASTER, C_PANEL = 2.42, 1.75
C_CORNICE = [(2.9, 23.85), (3.05, 24.1)]
C_PEDIMENT = (1.4, 0.8)
POST = (2.65, 0.28, 0.6)

ATTIC = (1.85, 24.6)
CUSHION = [(1.85, 24.6), (1.98, 24.85), (1.95, 25.2), (1.75, 25.5), (1.45, 25.7), (1.25, 25.8), (0.0, 25.8)]
LANTERN = (1.2, 25.8, 26.5)
CAP = [(1.35, 26.5), (1.35, 26.65), (1.2, 26.85), (0.9, 27.05), (0.5, 27.2), (0.22, 27.28), (0.0, 27.3)]
MAST_TOP = 28.8


# Inside: u along face k from its centre, y out of it, z up.
@contextmanager
def face(k, half):
    with kit.frame(turn=90.0 * k), kit.side((-half, half), (half, half)), kit.frame(x=half):
        yield


def square(h):
    return [(-h, -h), (h, -h), (h, h), (-h, h)]


def chamfered(h, c):
    return [(-h + c, -h), (h - c, -h), (h, -h + c), (h, h - c), (h - c, h), (-h + c, h), (-h, h - c), (-h, -h + c)]


def rect(u0, u1, z0, z1):
    return [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]


def disc(r, z, sides=32):
    return kit.trace(kit.Polygon(r, sides, y=z))


def turned(points, k):
    a = math.radians(90.0 * k)
    return [(u * math.cos(a) + v * math.sin(a), -u * math.sin(a) + v * math.cos(a)) for u, v in points]


# A square of half-width outer, each side's middle (|u| < notch) set back to inner.
def notched(outer, inner, notch):
    side = [(-outer, outer), (-notch, outer), (-notch, inner), (notch, inner), (notch, outer)]
    return [p for k in range(4) for p in turned(side, k)]


def finial(x, y, z, height):
    s = height
    kit.lathe([(0.2 * s, z), (0.2 * s, z + 0.12 * s), (0.08 * s, z + 0.2 * s), (0.22 * s, z + 0.45 * s), (0.24 * s, z + 0.6 * s), (0.12 * s, z + 0.82 * s), (0.0, z + s)], STONE, x, y, segments=10)


# On each face, a pair of blocks u0..u1 either side of the middle, v0..v1 out from the centre, from z to top, each with a finial.
def blocks(u0, u1, v0, v1, z, top, height, medallion=False):
    for k in range(4):
        with kit.frame(turn=90.0 * k):
            for s in (-1, 1):
                a, b = sorted((s * u0, s * u1))
                kit.box(a, v0, z, b, v1, top, STONE)
                if medallion:
                    with kit.frame(x=s * (u0 + u1) / 2, y=v1):
                        kit.prism(disc(0.32, (z + top) / 2, 20), -0.05, 0.08, SHADE, axis="y")
                finial(s * (u0 + u1) / 2, (v0 + v1) / 2, top, height)


def columns(us, v, z, height, r):
    for k in range(4):
        with kit.frame(turn=90.0 * k):
            for s in (-1, 1):
                for u in us:
                    kit.column(s * u, v, z, height, r, STONE, segments=10)


def platform():
    kit.prism(notched(PLATFORM, PLATFORM - STAIR_RUN, STAIR_HALF), 0.0, PLATFORM_TOP, STONE)
    rise, tread = PLATFORM_TOP / STEPS, STAIR_RUN / STEPS
    for k in range(4):
        with kit.frame(turn=90.0 * k):
            for i in range(STEPS):
                kit.box(-STAIR_HALF, PLATFORM - STAIR_RUN, i * rise, STAIR_HALF, PLATFORM - i * tread, (i + 1) * rise, STONE)
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = sx * FOUNTAIN, sy * FOUNTAIN
            kit.lathe([(0.5, PLATFORM_TOP), (0.5, 1.3), (0.4, 1.3), (0.4, 1.15), (0.0, 1.15)], STONE, x, y, segments=24)
            kit.lathe([(0.13, 1.15), (0.13, 1.85), (0.34, 2.0), (0.36, 2.12), (0.0, 2.12)], STONE, x, y, segments=16)
            kit.lathe([(0.07, 2.12), (0.07, 2.3), (0.13, 2.4), (0.0, 2.55)], STONE, x, y, segments=10)


def ground_body():
    kit.prism(square(G_CORE), PLATFORM_TOP - 0.05, G_ENTABLATURE[1] - 0.4, STONE)


def ground_cuts():
    width, spring, crown = G_ARCH
    for k in range(4):
        with face(k, G_CORE):
            door = k == DOOR
            kit.hole(kit.opening(width, PLATFORM_TOP if door else PLATFORM_TOP + 0.3, spring, crown), 0.45, SHADE, VOID if door else SHADE)
            if not door:
                w, z0, z1 = G_WINDOW
                kit.hole(rect(-w / 2, w / 2, z0, z1), 0.9, SHADE, VOID)


def ground():
    kit.carve(ground_body, ground_cuts)
    kit.prism(notched(G_PLINTH, G_CORE - 0.05, G_NOTCH), PLATFORM_TOP, G_FOOT, STONE)
    kit.prism(notched(G_PLINTH + 0.06, G_CORE - 0.05, G_NOTCH - 0.06), G_FOOT, G_FOOT + 0.15, STONE)
    columns(G_COLUMNS, G_V, G_FOOT + 0.15, G_TOP - G_FOOT - 0.15, G_R)
    width, spring, crown = G_ARCH
    z, r = BAROMETER
    for k in range(4):
        with face(k, G_CORE):
            kit.surround(kit.opening(width, PLATFORM_TOP, spring, crown), 0.24, 0.12, STONE)
            kit.prism(disc(r + 0.08, z), -0.45, -0.36, STONE, axis="y")
            kit.prism(disc(r, z), -0.45, -0.32, DIAL, axis="y")
    half, top = G_ENTABLATURE
    kit.prism(square(half), G_TOP, top, STONE)
    half, top = G_CORNICE
    kit.prism(square(half), G_ENTABLATURE[1], top, STONE)


def second_body():
    kit.prism(square(S_BAND), G_CORNICE[1] - 0.05, S_FOOT, STONE)
    kit.prism(square(S_CORE), S_FOOT - 0.05, S_TOP, STONE)


def second_cuts():
    width, sill, spring = S_WINDOW
    for k in range(4):
        with face(k, S_CORE):
            kit.hole(kit.opening(width, sill, spring, spring + width / 2), 0.5, SHADE, VOID)


def pediment(k, half, z, span, rise, reach, tughra):
    with face(k, half):
        kit.prism(kit.segmental(-span, span, z, rise), -0.05, reach, STONE, axis="y")
        mid = z + 0.45 * rise
        if tughra:
            kit.prism(disc(0.36, mid, 24), reach - 0.02, reach + 0.1, SHADE, axis="y")
        else:
            kit.relief(-0.4, 0.4, mid - 0.24, mid + 0.24, reach + 0.06, SHADE)


def second():
    kit.carve(second_body, second_cuts)
    u0, u1, v0, v1, top = MEDALLION
    blocks(u0, u1, v0, v1, G_CORNICE[1], top, 0.8, medallion=True)
    columns(S_COLUMNS, S_V, S_FOOT, S_TOP - S_FOOT, S_R)
    width, sill, spring = S_WINDOW
    for k in range(4):
        with face(k, S_BAND):
            kit.relief(-0.95, 0.95, G_CORNICE[1], G_CORNICE[1] + 0.8, 0.35, STONE)
        with face(k, S_CORE):
            kit.surround(kit.opening(width, sill, spring, spring + width / 2), 0.16, 0.1, STONE)
    half, top = S_ENTABLATURE
    kit.prism(square(half), S_TOP, top, STONE)
    half, top = S_CORNICE
    kit.prism(square(half), S_ENTABLATURE[1], top, STONE)
    span, rise = S_PEDIMENT
    for k in range(4):
        pediment(k, T_CORE, S_CORNICE[1], span, rise, S_CORNICE[0] - T_CORE - 0.1, k in TUGHRA)
    u0, u1, v0, v1, height = URNS
    blocks(u0, u1, v0, v1, S_CORNICE[1], S_CORNICE[1] + height, 0.75)


def third_body():
    kit.prism(square(T_CORE), S_CORNICE[1] - 0.05, T_TOP, STONE)


def third_cuts():
    w, z0, z1 = T_WINDOW
    for k in range(4):
        with face(k, T_CORE):
            kit.hole(rect(-w / 2, w / 2, z0, z1), 0.35, SHADE, VOID)
            for s in (-1, 1):
                kit.hole(rect(s * T_PANEL - 0.24, s * T_PANEL + 0.24, S_CORNICE[1] + URNS[4] + 0.1, T_TOP - 0.3), 0.06, SHADE, SHADE)


def third():
    kit.carve(third_body, third_cuts)
    w, z0, z1 = T_WINDOW
    for k in range(4):
        with face(k, T_CORE):
            kit.surround(rect(-w / 2, w / 2, z0, z1), 0.15, 0.1, STONE)
            kit.relief(-w / 2 - 0.3, w / 2 + 0.3, z1 + 0.15, z1 + 0.38, 0.22, STONE, bottom=True)
            kit.relief(-0.38, 0.38, z1 + 0.38, z1 + 0.85, 0.12, STONE)
            for s in (-1, 1):
                kit.relief(s * T_PILASTER - 0.24, s * T_PILASTER + 0.24, S_CORNICE[1], T_TOP, 0.1, STONE)
    z = T_TOP
    for half, top in CORBELS:
        kit.prism(square(half), z - 0.01, top, STONE)
        z = top
    for k in range(4):
        with face(k, CORBELS[0][0]):
            for i in range(-4, 5):
                kit.relief(i * 0.6 - 0.13, i * 0.6 + 0.13, T_TOP + 0.05, CORBELS[-1][1], 0.2, STONE, bottom=True)


def balcony():
    kit.prism(kit.trace(kit.Superellipse(BALCONY, BALCONY, 5.0), 0.0, 0.5), *BALCONY_FLOOR, STONE)
    rail = kit.Superellipse(BALCONY - 0.05, BALCONY - 0.05, 5.0)
    floor = BALCONY_FLOOR[1]
    kit.openings(rail, 32, floor, BALCONY_TOP - 0.12, 0.42, floor + 0.22, BALCONY_TOP - 0.3, STONE, SHADE, depth=0.08, back=0.12)
    kit.sweep(rail, [(-0.24, BALCONY_TOP - 0.13), (0.04, BALCONY_TOP - 0.13), (0.04, BALCONY_TOP), (-0.24, BALCONY_TOP)], STONE, closed=True, step=0.5)


def clock_body():
    kit.prism(square(C_CORE), BALCONY_FLOOR[1] - 0.05, C_TOP, STONE)


def clock_cuts():
    z, a, b = OCULUS
    for k in range(4):
        with face(k, C_CORE):
            kit.hole([(a * math.cos(math.radians(t)), z + b * math.sin(math.radians(t))) for t in range(0, 360, 20)], 0.3, SHADE, VOID)
            for s in (-1, 1):
                kit.hole(rect(s * C_PANEL - 0.2, s * C_PANEL + 0.2, BALCONY_TOP + 0.1, C_TOP - 0.45), 0.06, SHADE, SHADE)


def hand(angle, length, width):
    a = math.radians(angle)
    along, across = (math.sin(a), math.cos(a)), (math.cos(a), -math.sin(a))
    w = width / 2
    points = [
        (-0.1 * along[0] - w * across[0], CLOCK_Z - 0.1 * along[1] - w * across[1]),
        (-0.1 * along[0] + w * across[0], CLOCK_Z - 0.1 * along[1] + w * across[1]),
        (length * along[0] + w * across[0], CLOCK_Z + length * along[1] + w * across[1]),
        (length * along[0] - w * across[0], CLOCK_Z + length * along[1] - w * across[1]),
    ]
    kit.prism(points, 0.13, 0.2, IRON, axis="y")


def clock():
    kit.carve(clock_body, clock_cuts)
    for k in range(4):
        with face(k, C_CORE):
            kit.prism(disc(RING_R, CLOCK_Z, 40), -0.05, 0.1, STONE, axis="y")
            kit.prism(disc(DIAL_R, CLOCK_Z, 40), -0.05, 0.14, DIAL, axis="y")
            hand(-50.0, 0.42, 0.12)
            hand(170.0, 0.64, 0.09)
            kit.relief(-0.45, 0.45, CLOCK_Z + RING_R + 0.05, CLOCK_Z + RING_R + 0.42, 0.12, STONE)
            for s in (-1, 1):
                kit.relief(s * C_PILASTER - 0.22, s * C_PILASTER + 0.22, BALCONY_FLOOR[1], C_TOP, 0.1, STONE)
    z = C_TOP
    for half, top in C_CORNICE:
        kit.prism(square(half), z - 0.01, top, STONE)
        z = top


def crown():
    edge, top = C_CORNICE[-1]
    span, rise = C_PEDIMENT
    for k in range(4):
        pediment(k, ATTIC[0], top, span, rise, edge - ATTIC[0] - 0.08, True)
    at, half, height = POST
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = sx * at, sy * at
            kit.box(x - half, y - half, top, x + half, y + half, top + 0.55, STONE)
            finial(x, y, top + 0.55, height)
    kit.prism(chamfered(ATTIC[0], 0.5), top - 0.01, ATTIC[1], STONE)
    kit.lathe(CUSHION, STONE, segments=48)
    r, z0, z1 = LANTERN
    lantern = kit.Polygon(r / math.cos(math.radians(22.5)), 8, start=22.5)
    kit.openings(lantern, 8, z0, z1, 0.4, z0 + 0.15, z1 - 0.15, STONE, SHADE, depth=0.1, back=0.5, arch=True)
    kit.lathe(CAP, STONE, segments=48)
    kit.blob(0.2, 0.18, IRON, 0.0, 0.0, CAP[-1][1] + 0.14, segments=10, steps=4)
    kit.cylinder(0.08, CAP[-1][1] + 0.25, MAST_TOP, IRON, segments=6)


platform()
ground()
second()
third()
balcony()
clock()
crown()

kit.finish("dolmabahce_clock_tower", cell=2.0)
