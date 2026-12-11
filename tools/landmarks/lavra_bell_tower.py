import math
from contextlib import contextmanager

import kit

WALL, WHITE, GILT, VOID, FRIEZE, LEDGE = "stucco_yellow", "marble", "gold", "void", "turquoise", "emerald"

TAN = math.tan(math.pi / 8)

PLINTH, PLINTH_A = 0.9, 14.45
T1_A, T1_TOP, T1_FRIEZE, T1_LEDGE, T1_CORNICE = 14.0, 11.6, 12.7, 14.5, 14.9
DOOR = (1.9, 0.0, 4.4, 5.35)
HOOD_Z, OCULUS_Z = 7.2, 9.6

T2_WALL, T2_COL, T2_R = 11.6, 12.9, 0.85
T2_FOOT, T2_CAP = 15.0, 27.4
T2_ENTABLATURE = (27.4, 28.4, 30.4, 32.3)
T2_CORNICE, T2_GROUPS = 15.0, (0.95, 2.9)
WINDOW = (1.9, 18.4, 21.75, 22.7)
T2_BALUSTRADE = (14.4, 34.7)

T3_PODIUM, T3_WALL, T3_COL, T3_R = 11.2, 8.9, 10.4, 0.72
T3_FOOT, T3_CAP = 35.8, 45.6
T3_ENTABLATURE = (45.6, 46.4, 48.0, 50.0)
T3_CORNICE = 12.1
T3_ARCH = (4.0, T3_FOOT, 42.3, 44.3)
T3_BALUSTRADE = (11.5, 52.4)

T4_PODIUM, T4_WALL, T4_COL, T4_R = 8.8, 6.6, 8.0, 0.68
T4_FOOT, T4_CAP = 55.0, 67.2
T4_ENTABLATURE = (67.2, 68.0, 70.0, 72.8)
T4_CORNICE = 9.6
T4_ARCH = (2.5, T4_FOOT, 63.95, 65.2)
ATTIC_A, ATTIC_TOP = 7.8, 75.0

DOME = [(6.5, ATTIC_TOP), (6.62, 76.2), (6.5, 77.4), (6.15, 78.6), (5.6, 79.8), (4.85, 81.0), (3.95, 82.0), (3.0, 82.9), (2.25, 83.6), (1.8, 84.2), (1.6, 84.8)]
LANTERN_A, LANTERN_TOP, LANTERN_CORNICE = 1.55, 86.9, 87.6
LANTERN_WINDOW = (0.7, 85.2, 86.15, 86.5)
CUPOLA = [(1.3, LANTERN_CORNICE), (1.6, 88.1), (1.65, 88.8), (1.4, 89.8), (0.9, 90.6), (0.45, 91.1), (0.25, 91.4)]
BALL_Z, CROSS_FOOT, CROSS_TOP = 91.8, 92.15, 96.5


def octagon(a):
    return kit.Polygon(a / math.cos(math.pi / 8), 8)


def ring(a):
    return kit.trace(octagon(a))


def solid(a, z0, z1, colour, cap=None):
    kit.prism(ring(a), z0, z1, colour, cap=cap)


# Inside: u along face k (its centre at bearing 22.5 + 45k, apothem a) from the face's middle, y out of it, z up.
@contextmanager
def face(k, a):
    half = a * TAN
    with kit.frame(turn=22.5 + 45.0 * k), kit.side((-half, a), (half, a)), kit.frame(x=half):
        yield


def on_face(k, u, a):
    phi = math.radians(22.5 + 45.0 * k)
    return (a * math.sin(phi) + u * math.cos(phi), a * math.cos(phi) - u * math.sin(phi))


# The plan of the corner between faces k and k + 1: from a_in out to a, reaching d along each face.
def corner(k, a, a_in, d):
    return [
        on_face(k, a * TAN - d, a_in),
        on_face(k, a * TAN - d, a),
        on_face(k, a * TAN, a),
        on_face(k + 1, -a * TAN + d, a),
        on_face(k + 1, -a * TAN + d, a_in),
        on_face(k, a_in * TAN, a_in),
    ]


def band(a0, a1, z0, z1, colour, cap=None):
    kit.loft([(z0, ring(a0)), (z1, ring(a1))], colour, cap=cap, smooth=False)


def arch(width, sill, spring, crown, u=0.0):
    return kit.opening(width, sill, spring, crown, u=u)


def oculus():
    return kit.trace(kit.Ellipse(0.9, 0.65, x=0.0, y=OCULUS_Z), step=0.3)


# Eight curved facets meeting in crisp corners: (apothem, z) points walked up the outside, each facet welded on its own.
def facets(profile, colour, sides=8):
    k = 1.0 / math.cos(math.pi / sides)
    for j in range(sides):
        t0, t1 = 2 * math.pi * j / sides, 2 * math.pi * (j + 1) / sides
        mid = (t0 + t1) / 2
        with kit.welded():
            for (a0, z0), (a1, z1) in zip(profile, profile[1:]):
                quad = [
                    (k * a0 * math.cos(t0), k * a0 * math.sin(t0), z0),
                    (k * a0 * math.cos(t1), k * a0 * math.sin(t1), z0),
                    (k * a1 * math.cos(t1), k * a1 * math.sin(t1), z1),
                    (k * a1 * math.cos(t0), k * a1 * math.sin(t0), z1),
                ]
                if a1 < 1e-6:
                    quad = quad[:3]
                kit.face(quad, (math.cos(mid) * (z1 - z0), math.sin(mid) * (z1 - z0), a0 - a1), colour, smooth=True)


def body():
    solid(PLINTH_A, 0.0, PLINTH, WHITE)
    solid(T1_A, PLINTH - 0.05, T1_TOP, WALL)
    solid(T2_WALL, T1_LEDGE - 0.05, T2_CAP, WALL)
    solid(T3_WALL, T2_ENTABLATURE[3] - 0.05, T3_CAP, WALL)
    solid(T4_WALL, T3_ENTABLATURE[3] - 0.05, T4_CAP, WALL)
    solid(LANTERN_A, DOME[-1][1] - 0.05, LANTERN_TOP, GILT)


def cuts():
    for k in range(8):
        with face(k, T1_A):
            kit.hole(arch(*DOOR), 1.2, WHITE, VOID)
            kit.hole(oculus(), 0.8, WHITE, VOID)
        with face(k, T2_WALL):
            kit.hole(arch(*WINDOW), 0.8, WHITE, VOID)
            kit.hole(arch(0.9, 25.3, 26.2, 26.2), 0.5, WHITE, VOID)
        with face(k, T3_WALL):
            kit.hole(arch(*T3_ARCH), 1.8, WHITE, VOID)
        with face(k, T4_WALL):
            kit.hole(arch(*T4_ARCH), 1.6, WHITE, VOID)
        with face(k, LANTERN_A):
            kit.hole(arch(*LANTERN_WINDOW), 0.35, GILT, VOID)


def column(u, z0, z1, r, capital=WHITE):
    kit.box(u - 1.3 * r, -1.3 * r, z0, u + 1.3 * r, 1.3 * r, z0 + 0.35, WHITE)
    kit.lathe([(1.2 * r, z0 + 0.35), (1.25 * r, z0 + 0.6), (1.05 * r, z0 + 0.95), (r, z0 + 1.1)], VOID, u, 0.0, segments=12)
    kit.cylinder(r, z0 + 1.1, z1 - 1.6 * r, WHITE, u, 0.0, segments=12, top=0.88 * r)
    kit.lathe([(0.88 * r, z1 - 1.6 * r), (1.15 * r, z1 - 0.7 * r), (1.35 * r, z1 - 0.45 * r)], capital, u, 0.0, segments=12)
    kit.box(u - 1.45 * r, -1.45 * r, z1 - 0.45 * r, u + 1.45 * r, 1.45 * r, z1, WHITE)


def entablature(levels, wall, out, cornice, reach, top):
    z0, za, zf, zc = levels
    band(wall + 0.35, wall + 0.35, z0, za, WHITE)
    band(wall + 0.3, wall + 0.3, za, zf, FRIEZE)
    band(wall + 0.35, cornice - 0.5, zf, zc - 0.4, WHITE)
    band(cornice - 0.5, cornice - 0.5, zc - 0.4, zc, WHITE, cap=top)
    for k in range(8):
        kit.prism(corner(k, out, wall, reach), z0, za, WHITE)
        kit.prism(corner(k, out - 0.05, wall, reach - 0.05), za, zf, FRIEZE)
        kit.prism(corner(k, cornice, wall, reach + 0.6), zf + 0.4, zc, WHITE, cap=top)
        kit.prism(corner(k, out + 0.3, wall, reach + 0.2), zf, zf + 0.4, WHITE)


def balustrade(a, z0, z1):
    kit.openings(octagon(a), 24, z0, z1, 0.7 * a * TAN * 2 / 3, z0 + 0.35, z1 - 0.3, WHITE, VOID, depth=0.12, back=0.28)


def tier1():
    for k in range(8):
        kit.prism(corner(k, T1_A + 0.12, T1_A - 0.2, 1.3), PLINTH, T1_TOP, WHITE)
        with face(k, T1_A):
            kit.surround(arch(DOOR[0], 0.35, *DOOR[2:]), 0.35, 0.15, WHITE)
            kit.prism(kit.segmental(-1.7, 1.7, HOOD_Z, 0.55), -0.05, 0.4, WHITE, axis="y")
            kit.relief(-1.45, 1.45, HOOD_Z - 0.35, HOOD_Z, 0.3, WHITE, bottom=True)
            kit.surround(oculus(), 0.3, 0.15, WHITE)
    band(T1_A + 0.05, T1_A + 0.05, T1_TOP, T1_FRIEZE, FRIEZE)
    band(T1_A + 0.1, T1_CORNICE, T1_FRIEZE, T1_LEDGE - 0.35, WHITE)
    band(T1_CORNICE, T1_CORNICE, T1_LEDGE - 0.35, T1_LEDGE, WHITE, cap=LEDGE)


def tier2():
    solid(T2_COL + 1.0, T1_LEDGE, T2_FOOT, WHITE, cap=LEDGE)
    for k in range(8):
        with face(k, T2_WALL):
            kit.surround(arch(*WINDOW), 0.4, 0.15, WHITE)
            kit.relief(-1.3, 1.3, 16.6, 17.8, 0.15, WHITE)
            kit.surround(arch(0.9, 25.3, 26.2, 26.2), 0.25, 0.12, WHITE)
        with face(k, T2_COL):
            half = T2_COL * TAN
            for d in T2_GROUPS:
                for u in (-(half - d), half - d):
                    column(u, T2_FOOT, T2_CAP, T2_R)
    entablature(T2_ENTABLATURE, T2_WALL, T2_COL + T2_R + 0.15, T2_CORNICE, T2_GROUPS[1] + 1.0, LEDGE)
    balustrade(T2_BALUSTRADE[0], T2_ENTABLATURE[3], T2_BALUSTRADE[1])


def tier3():
    solid(T3_PODIUM, T2_ENTABLATURE[3] - 0.05, T3_FOOT, WHITE)
    for k in range(8):
        with face(k, T3_WALL):
            kit.surround(arch(*T3_ARCH), 0.35, 0.15, WHITE)
            for s in (-1, 1):
                kit.relief(s * 2.35 - 0.25, s * 2.35 + 0.25, T3_FOOT, T3_ARCH[2], 0.35, WHITE)
        with face(k, T3_COL):
            half = T3_COL * TAN
            for u in (-(half - 0.95), half - 0.95):
                column(u, T3_FOOT, T3_CAP, T3_R)
    entablature(T3_ENTABLATURE, T3_WALL, T3_COL + T3_R + 0.15, T3_CORNICE, 1.85, LEDGE)
    balustrade(T3_BALUSTRADE[0], T3_ENTABLATURE[3], T3_BALUSTRADE[1])


def tier4():
    solid(T4_PODIUM, T3_ENTABLATURE[3] - 0.05, T4_FOOT, WHITE)
    for k in range(8):
        with face(k, T4_WALL):
            kit.surround(arch(*T4_ARCH), 0.3, 0.15, WHITE)
        with face(k, T4_COL):
            half = T4_COL * TAN
            for u in (-(half - 0.85), half - 0.85):
                column(u, T4_FOOT, T4_CAP, T4_R, capital=GILT)
    entablature(T4_ENTABLATURE, T4_WALL, T4_COL + T4_R + 0.15, T4_CORNICE, 1.7, WHITE)
    solid(ATTIC_A, T4_ENTABLATURE[3] - 0.05, ATTIC_TOP, WHITE)
    for k in range(8):
        with face(k, ATTIC_A):
            for u0, u1 in ((-2.6, -1.1), (-0.6, 0.6), (1.1, 2.6)):
                kit.relief(u0, u1, 73.3, 74.5, 0.06, WALL)


def crown():
    facets(DOME + [(0.0, DOME[-1][1])], GILT)
    kit.ribs([(a / math.cos(math.pi / 8), z) for a, z in DOME], 8, 0.3, 0.12, GILT)
    band(LANTERN_A, LANTERN_A + 0.6, LANTERN_TOP, LANTERN_CORNICE - 0.2, GILT)
    band(LANTERN_A + 0.6, LANTERN_A + 0.6, LANTERN_CORNICE - 0.2, LANTERN_CORNICE, GILT, cap=GILT)
    facets(CUPOLA + [(0.0, CUPOLA[-1][1])], GILT)
    kit.cylinder(0.22, CUPOLA[-1][1] - 0.1, BALL_Z, GILT, segments=8)
    kit.blob(0.42, 0.42, GILT, z=BALL_Z, segments=12, steps=6)
    kit.box(-0.22, -0.22, CROSS_FOOT, 0.22, 0.22, CROSS_TOP, GILT)
    kit.box(-1.0, -0.22, 95.0, 1.0, 0.22, 95.45, GILT)
    kit.box(-0.6, -0.22, 95.95, 0.6, 0.22, 96.25, GILT)


kit.carve(body, cuts)
tier1()
tier2()
tier3()
tier4()
crown()

kit.finish("lavra_bell_tower")
