import math
from contextlib import contextmanager

import kit

STONE, SHADE, VOID, MARBLE, LEAD = "travertine", "travertine_shade", "void", "marble", "lead"

T = math.tan(math.radians(22.5))

# The cross platform's three steps (OSM ways 401790576/7/9): per quadrant, about the main face at +y and the arm at 45.
STEPS = [(0.0, 0.25, 4.87, 10.0, 6.95, 21.0), (0.25, 0.5, 4.47, 12.0, 6.52, 23.0), (0.5, 0.75, 4.10, 14.0, 6.12, 24.5)]

FLOOR = 0.75
F0 = 3.1
KIOSK_HALF, KIOSK_OUT, KIOSK_MID = 1.45, 4.95, 3.95
PODIUM = 1.5
GROUND_TOP, GROUND_CORNICE, CRESTING = 5.0, 5.3, 0.4

DOOR = (1.2, 3.75)
FRONT_ARCH, SIDE_ARCH, ARCH_CROWN = 2.05, 1.25, 4.45

LOGGIA_FLAT, LOGGIA_TOP, LOGGIA_CORNICE = 2.95, 8.05, 8.35
LOGGIA_ARCH, LOGGIA_U, LOGGIA_SILL, LOGGIA_CROWN = 0.52, 0.72, 5.75, 7.75

SHAFT_FLAT, SHAFT_TOP = 1.43, 16.4
WINDOW = (0.42, 12.25, 13.25)
MEDALLION = (15.2, 16.1)
FIELD = (8.9, 16.25)
CELL_W, CELL_H, BAR = 0.42, 0.56, 0.06

CORBELS = [(1.56, 16.4, 16.67), (1.68, 16.67, 16.94), (1.8, 16.94, 17.2)]
CLOCK_FLAT, CLOCK_TOP, DIAL_Z, DIAL_R = 1.8, 20.0, 18.65, 0.475
CLOCK_CORNICE = [(1.92, 19.95, 20.15), (2.06, 20.15, 20.35)]

BELL_FLAT, BELL_TOP, BELL_ARCH, BELL_SILL, BELL_CROWN = 1.15, 22.55, 0.6, 20.8, 22.15
TOP_CORNICE = (1.3, 22.55, 22.8)

DOME = [(0.62, 22.78), (0.66, 22.95), (0.63, 23.1), (0.5, 23.26), (0.28, 23.37), (0.0, 23.42)]
ALEM = [(0.09, 23.38), (0.09, 23.5), (0.17, 23.58), (0.2, 23.7), (0.17, 23.82), (0.07, 23.9), (0.07, 24.0), (0.14, 24.08), (0.15, 24.17), (0.12, 24.26), (0.05, 24.32), (0.05, 24.6)]
CRESCENT_Z = 24.8

KIOSK_DOME = [(0.8, 5.3), (0.8, 5.42), (0.79, 5.55), (0.74, 5.72), (0.63, 5.88), (0.47, 6.02), (0.26, 6.14), (0.0, 6.2)]


def turned(p, angle):
    a = math.radians(angle)
    return (p[0] * math.cos(a) + p[1] * math.sin(a), -p[0] * math.sin(a) + p[1] * math.cos(a))


def polar(bearing, r):
    a = math.radians(bearing)
    return (r * math.sin(a), r * math.cos(a))


def octagon(flat):
    return kit.trace(kit.Polygon(flat / math.cos(math.radians(22.5)), 8, start=22.5))


def arm(along, across):
    return turned((across, along), 45.0)


def ground_plan(grow=0.0):
    side = F0 / math.cos(math.radians(45.0)) - KIOSK_HALF
    quarter = [arm(side, -KIOSK_HALF), arm(KIOSK_OUT, -KIOSK_HALF), arm(KIOSK_OUT, KIOSK_HALF), arm(side, KIOSK_HALF)]
    plan = [turned(p, 90.0 * q) for q in range(4) for p in quarter]
    return kit.offset(plan, grow) if grow else plan


def step_plan(near, near_b, far, far_b):
    quarter = [polar(near_b, near), polar(far_b, far), polar(90.0 - far_b, far), polar(90.0 - near_b, near)]
    return [turned(p, 90.0 * q) for q in range(4) for p in quarter]


# A horseshoe arch's outline in (u, z): jambs `width` apart from sill to spring, then a circle wider than the jambs up to crown.
def horseshoe(width, sill, crown, u=0.0, swell=0.3, steps=10):
    half = width / 2
    d = swell * half
    r = math.hypot(half, d)
    centre = crown - r
    start = -math.atan2(d, half)
    arc = [(u + r * math.cos(start + (math.pi - 2 * start) * i / steps), centre + r * math.sin(start + (math.pi - 2 * start) * i / steps)) for i in range(steps + 1)]
    return [(u - half, sill), (u + half, sill)] + arc


def rect(u0, u1, z0, z1):
    return [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]


# Inside: u along octagon face k (k eighth turns clockwise from the +y face) from its centre, y out of it, z up.
@contextmanager
def face(k, flat):
    h = flat * T
    with kit.frame(turn=45.0 * k), kit.side((-h, flat), (h, flat)), kit.frame(x=h):
        yield


def cresting(plan, z, height, width, pitch):
    kit.merlons(kit.Loop(plan), pitch, z, height, width, 0.16, STONE, offset=0.04)


def platform():
    for z0, z1, near, near_b, far, far_b in STEPS:
        kit.prism(step_plan(near, near_b, far, far_b), z0, z1, MARBLE)


def ground_body():
    kit.prism(ground_plan(), FLOOR - 0.05, GROUND_TOP, STONE)


def ground_cuts():
    width, crown = DOOR
    for k in (0, 2, 4, 6):
        with face(k, F0):
            kit.hole(horseshoe(width, FLOOR, crown), 0.45, SHADE, VOID)
    for k in (1, 3, 5, 7):
        with kit.frame(turn=45.0 * k):
            front = horseshoe(FRONT_ARCH, PODIUM, ARCH_CROWN, swell=0.35)
            kit.prism(front, F0 - 0.3, KIOSK_OUT + 0.5, SHADE, axis="y", base=SHADE)
            side = horseshoe(SIDE_ARCH, PODIUM, ARCH_CROWN, u=KIOSK_MID, swell=0.35)
            kit.prism(side, -KIOSK_HALF - 0.5, KIOSK_HALF + 0.5, SHADE, axis="x")


def doors():
    width, crown = DOOR
    for k in (0, 2, 4, 6):
        with face(k, F0):
            kit.surround(horseshoe(width, FLOOR, crown), 0.12, 0.1, STONE)
            kit.surround(rect(-0.84, 0.84, FLOOR, crown + 0.32), 0.08, 0.06, STONE)


def kiosks():
    for k in (1, 3, 5, 7):
        with kit.frame(turn=45.0 * k):
            kit.box(-0.75, KIOSK_OUT - 0.05, FLOOR, 0.75, KIOSK_OUT + 0.45, FLOOR + 0.5, MARBLE)
            kit.cylinder(0.14, PODIUM, 2.08, MARBLE, 0.0, KIOSK_MID, segments=10)
            kit.lathe([(0.15, 2.05), (0.5, 2.28), (0.55, 2.4), (0.0, 2.4)], MARBLE, 0.0, KIOSK_MID, segments=16)
            kit.lathe(KIOSK_DOME, STONE, 0.0, KIOSK_MID, segments=32)
            kit.ribs(KIOSK_DOME[2:-1], 12, 0.08, 0.04, STONE, 0.0, KIOSK_MID)
            kit.cylinder(0.06, 6.17, 6.36, LEAD, 0.0, KIOSK_MID, segments=8)
            kit.blob(0.11, 0.1, LEAD, 0.0, KIOSK_MID, 6.44, segments=10, steps=4)
            kit.needle(0.0, KIOSK_MID, 6.5, 6.78, 0.05, LEAD, sides=6)


def ground():
    kit.carve(ground_body, ground_cuts)
    doors()
    kiosks()
    kit.prism(ground_plan(0.15), GROUND_TOP, GROUND_CORNICE, STONE)
    cresting(ground_plan(0.08), GROUND_CORNICE, CRESTING, 0.26, 0.42)


def loggia_body():
    kit.prism(octagon(LOGGIA_FLAT), GROUND_TOP, LOGGIA_TOP, STONE)


def loggia_cuts():
    for k in range(8):
        with face(k, LOGGIA_FLAT):
            for u in (-LOGGIA_U, 0.0, LOGGIA_U):
                kit.hole(horseshoe(LOGGIA_ARCH, LOGGIA_SILL, LOGGIA_CROWN, u=u, swell=0.35), 0.75, SHADE, VOID)


def loggia():
    kit.carve(loggia_body, loggia_cuts)
    kit.prism(octagon(LOGGIA_FLAT + 0.17), LOGGIA_TOP, LOGGIA_CORNICE, STONE)
    cresting(octagon(LOGGIA_FLAT + 0.1), LOGGIA_CORNICE, CRESTING, 0.24, 0.4)


def area(points):
    return abs(sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))) / 2


def lattice(z0, z1, half):
    u0, u1 = -half, half
    du, dz = CELL_W / 2 - BAR, CELL_H / 2 - BAR * CELL_H / CELL_W
    rows = round((z1 - z0) / (CELL_H / 2)) + 1
    bounds = (((u0 + BAR, 1.0), (u0 + BAR, 0.0)), ((u1 - BAR, 0.0), (u1 - BAR, 1.0)), ((0.0, z0 + BAR), (1.0, z0 + BAR)), ((1.0, z1 - BAR), (0.0, z1 - BAR)))
    for j in range(rows):
        z = z0 + j * CELL_H / 2
        shift = 0.0 if j % 2 else CELL_W / 2
        for i in range(-3, 4):
            u = shift + i * CELL_W
            cell = [(u, z - dz), (u + du, z), (u, z + dz), (u - du, z)]
            for a, b in bounds:
                cell = kit.clip(cell, a, b)
            if cell and area(cell) > 0.012:
                kit.hole(cell, 0.07, SHADE, SHADE)


def shaft_body():
    kit.prism(octagon(SHAFT_FLAT), LOGGIA_TOP - 0.05, SHAFT_TOP + 0.05, STONE)


def shaft_cuts():
    half = SHAFT_FLAT * T - 0.12
    width, sill, crown = WINDOW
    for k in range(8):
        with face(k, SHAFT_FLAT):
            if k % 2:
                lattice(FIELD[0], FIELD[1], half)
                continue
            lattice(FIELD[0], 11.75, half)
            lattice(13.55, 15.0, half)
            kit.hole(horseshoe(width, sill, crown, swell=0.35), 0.35, SHADE, VOID)
            kit.hole(rect(-0.45, 0.45, *MEDALLION), 0.05, SHADE, SHADE)


def shaft_fittings():
    width, sill, crown = WINDOW
    for k in (0, 2, 4, 6):
        with face(k, SHAFT_FLAT):
            kit.box(-0.42, -0.05, sill - 0.3, 0.42, 0.38, sill - 0.14, STONE)
            kit.box(-0.42, 0.28, sill - 0.14, 0.42, 0.38, sill + 0.2, STONE)
            for s in (-1, 1):
                kit.box(s * 0.42 - 0.06, 0.0, sill - 0.14, s * 0.42 + 0.06, 0.38, sill + 0.2, STONE)
            kit.surround(horseshoe(width, sill, crown, swell=0.35), 0.08, 0.06, STONE)
            z = sum(MEDALLION) / 2
            kit.prism(kit.trace(kit.Polygon(0.26, 24, y=z)), -0.06, 0.04, STONE, axis="y")


def upper_body():
    for flat, z0, z1 in CORBELS:
        kit.prism(octagon(flat), z0, z1 + 0.01, STONE)
    kit.prism(octagon(CLOCK_FLAT), CORBELS[-1][2], CLOCK_TOP, STONE)


def upper_cuts():
    for flat, z0, z1 in CORBELS:
        count = 3 if flat < 1.6 else 4
        pitch = 2 * flat * T / count
        for k in range(8):
            with face(k, flat):
                for i in range(count):
                    u = (i - (count - 1) / 2) * pitch
                    kit.hole(kit.opening(pitch - 0.08, z0 - 0.02, z0 + 0.12, z1 - 0.04, u=u), 0.1, SHADE, SHADE)
    for k in range(8):
        with face(k, CLOCK_FLAT):
            if k % 2:
                kit.hole(rect(-0.45, 0.45, 17.45, 19.75), 0.06, SHADE, SHADE)
            else:
                kit.hole(rect(-0.62, 0.62, DIAL_Z - 0.62, DIAL_Z + 0.62), 0.05, SHADE, SHADE)
                kit.hole(rect(-0.45, 0.45, 19.38, 19.78), 0.05, SHADE, SHADE)


def hand(angle, length, width):
    a = math.radians(angle)
    along, across = (math.sin(a), math.cos(a)), (math.cos(a), -math.sin(a))
    w = width / 2
    points = [
        (-0.08 * along[0] - w * across[0], DIAL_Z - 0.08 * along[1] - w * across[1]),
        (-0.08 * along[0] + w * across[0], DIAL_Z - 0.08 * along[1] + w * across[1]),
        (length * along[0] + w * across[0], DIAL_Z + length * along[1] + w * across[1]),
        (length * along[0] - w * across[0], DIAL_Z + length * along[1] - w * across[1]),
    ]
    kit.prism(points, 0.08, 0.13, VOID, axis="y")


def clocks():
    for k in (0, 2, 4, 6):
        with face(k, CLOCK_FLAT):
            kit.prism(kit.trace(kit.Polygon(DIAL_R + 0.08, 32, y=DIAL_Z)), -0.06, 0.05, STONE, axis="y")
            kit.prism(kit.trace(kit.Polygon(DIAL_R, 32, y=DIAL_Z)), -0.06, 0.08, MARBLE, axis="y")
            hand(-60.0, 0.24, 0.07)
            hand(80.0, 0.36, 0.05)


def bell_body():
    kit.prism(octagon(BELL_FLAT), CLOCK_CORNICE[-1][2] - 0.05, BELL_TOP, STONE)


def bell_cuts():
    for k in range(8):
        with face(k, BELL_FLAT):
            kit.hole(horseshoe(BELL_ARCH, BELL_SILL, BELL_CROWN, swell=0.35), 0.6, SHADE, VOID)


def crown():
    for flat, z0, z1 in CLOCK_CORNICE:
        kit.prism(octagon(flat), z0, z1, STONE)
    cresting(octagon(2.0), CLOCK_CORNICE[-1][2], CRESTING, 0.22, 0.36)
    kit.carve(bell_body, bell_cuts)
    flat, z0, z1 = TOP_CORNICE
    kit.prism(octagon(flat), z0, z1, STONE)
    cresting(octagon(flat - 0.05), z1, 0.3, 0.18, 0.3)
    kit.lathe(DOME, LEAD, segments=32)
    kit.lathe(ALEM, LEAD, segments=12)
    outer = [(0.2 * math.sin(math.radians(a)), CRESCENT_Z + 0.2 * math.cos(math.radians(a))) for a in range(40, 321, 20)]
    inner = [(0.16 * math.sin(math.radians(a)), CRESCENT_Z + 0.08 + 0.16 * math.cos(math.radians(a))) for a in range(320, 39, -20)]
    kit.prism(outer + inner, -0.05, 0.05, LEAD, axis="y")


platform()
ground()
loggia()
kit.carve(shaft_body, shaft_cuts)
shaft_fittings()
kit.carve(upper_body, upper_cuts)
clocks()
crown()

kit.finish("izmir_clock_tower", cell=2.0)
