import math
from contextlib import contextmanager

import kit

STONE, SHADE, VOID, DIAL, DOME, GOLD = "limestone", "limestone_shade", "void", "marble", "anthracite", "gilt"
SPOLIA = "travertine"

# The bastion (+y toward 66, +x toward 156): OSM way 431455145 less its cut -x/+y corner, clockwise.
X0, X1, Y0, Y1 = -3.10, 3.80, -4.97, 5.04
CUT = 2.8
PLAN = [(X0, Y0), (X0, Y1 - CUT), (X0 + CUT, Y1), (X1, Y1), (X1, Y0)]
TOP, COPING, LIP = 12.4, 12.7, 0.12
BAND, BAND_PROUD = (8.0, 8.4), 0.08

STUB_X, STUB_NEAR, STUB_FAR, STUB_TOP, COURSE = 2.4, 0.8, 1.3, 7.2, 0.6

CX, CY, HALF = 0.35, 0.03, 2.65
STRING = (14.0, 14.25, 0.1)
MID = (17.0, 17.4, 0.2)
CORNICE = (19.05, 19.35, 0.25)
CLOCK_Z, RING_R, DIAL_R = 15.7, 0.95, 0.74
BASE_TOP, DOME_R, DOME_RISE = 19.6, 2.12, 2.0


# Inside: u along face k (k quarter turns clockwise from the +y face) from its centre, y out of it, z up.
@contextmanager
def face(k, half=HALF):
    with kit.frame(CX, CY, turn=90.0 * k), kit.side((-half, half), (half, half)), kit.frame(x=half):
        yield


def edges():
    return [(PLAN[i], PLAN[(i + 1) % len(PLAN)]) for i in range(len(PLAN))]


def square(half, x=CX, y=CY):
    return [(x - half, y - half), (x + half, y - half), (x + half, y + half), (x - half, y + half)]


def bastion():
    def body():
        kit.prism(PLAN, 0.0, TOP, STONE)
        kit.prism(square(HALF), TOP - 0.1, CORNICE[0], STONE)

    def cuts():
        cut, south = edges()[1], edges()[4]
        with kit.side(*cut) as length:
            kit.hole(kit.opening(0.7, 8.8, 10.3, 10.3, u=length / 2), 0.6, SHADE, VOID)
        with kit.side(*south):
            kit.hole(kit.opening(0.8, 8.0, 9.8, 9.8, u=1.5), 0.6, SHADE, VOID)
        for k in range(4):
            with face(k):
                for u, width, sill, crown in ((-1.3, 0.7, 17.85, 18.65), (0.0, 0.9, 17.6, 18.75), (1.3, 0.7, 17.85, 18.65)):
                    kit.hole(kit.opening(width, sill, crown - width / 2, crown, u=u), 0.6, SHADE, VOID)
        with face(2):
            kit.hole(kit.opening(0.6, 12.9, 13.4, 13.7), 0.5, SHADE, VOID)

    kit.carve(body, cuts)
    kit.prism(kit.offset(PLAN, LIP), TOP, COPING, STONE)
    kit.prism(kit.offset(PLAN, BAND_PROUD), BAND[0], BAND[1], SPOLIA)


def stub():
    teeth = []
    for i in range(round(STUB_TOP / COURSE)):
        reach = STUB_FAR if i % 2 == 0 else STUB_NEAR
        teeth += [(Y0 - reach, i * COURSE), (Y0 - reach, (i + 1) * COURSE)]
    kit.prism([(Y0 + 0.1, 0.0)] + teeth + [(Y0 + 0.1, STUB_TOP)], X0, X0 + STUB_X, STONE, axis="x")


def bands():
    for z0, z1, proud in (STRING, MID, CORNICE):
        kit.prism(square(HALF + proud), z0, z1, STONE)


def hand(angle, length, width):
    a = math.radians(angle)
    along, across = (math.sin(a), math.cos(a)), (math.cos(a), -math.sin(a))
    w = width / 2
    points = [
        (-0.12 * along[0] - w * across[0], CLOCK_Z - 0.12 * along[1] - w * across[1]),
        (-0.12 * along[0] + w * across[0], CLOCK_Z - 0.12 * along[1] + w * across[1]),
        (length * along[0] + w * across[0], CLOCK_Z + length * along[1] + w * across[1]),
        (length * along[0] - w * across[0], CLOCK_Z + length * along[1] - w * across[1]),
    ]
    kit.prism(points, 0.1, 0.22, VOID, axis="y")


def clocks():
    for k in range(4):
        with face(k):
            kit.prism(kit.trace(kit.Polygon(RING_R, 32, y=CLOCK_Z)), -0.05, 0.08, STONE, axis="y")
            kit.prism(kit.trace(kit.Polygon(DIAL_R, 32, y=CLOCK_Z)), -0.05, 0.12, DIAL, axis="y")
            hand(-60.0, 0.42, 0.13)
            hand(60.0, 0.62, 0.1)


def crown():
    kit.cylinder(DOME_R + 0.1, CORNICE[1], BASE_TOP, STONE, CX, CY, segments=48)
    kit.dome(DOME_R, BASE_TOP, DOME_RISE, DOME, CX, CY, segments=48, steps=12)
    top = BASE_TOP + DOME_RISE
    kit.lathe([(0.3, top - 0.05), (0.3, top + 0.12), (0.15, top + 0.22), (0.15, top + 0.4)], GOLD, CX, CY, segments=12)
    kit.blob(0.24, 0.22, GOLD, CX, CY, top + 0.58, segments=12, steps=4)
    kit.cylinder(0.12, top + 0.75, top + 0.95, GOLD, CX, CY, segments=8)
    kit.blob(0.18, 0.16, GOLD, CX, CY, top + 1.08, segments=12, steps=4)
    kit.cylinder(0.08, top + 1.2, top + 1.35, GOLD, CX, CY, segments=8)
    outer = [(0.36 * math.sin(math.radians(a)), top + 1.72 + 0.36 * math.cos(math.radians(a))) for a in range(40, 321, 20)]
    inner = [(0.3 * math.sin(math.radians(a)), top + 1.86 + 0.3 * math.cos(math.radians(a))) for a in range(320, 39, -20)]
    with kit.frame(CX, CY):
        kit.prism(outer + inner, -0.07, 0.07, GOLD, axis="y")


bastion()
stub()
bands()
clocks()
crown()

kit.finish("antalya_clock_tower")
