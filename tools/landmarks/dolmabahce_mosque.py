import math

import kit

STONE, SHADE, VOID, LEAD, GILT, CONE = "marble", "marble_shade", "void", "lead", "gilt", "anthracite"

CY, HALF = 9.3, 11.65
WALL_TOP, LINK_Y = 15.6, -5.15
ARCH_R, TYMPANUM_R = 8.05, 7.35
FAN = ((8.0, 58.0), (64.0, 116.0), (122.0, 172.0))
FAN_R = (1.3, 5.2)

TURRET, TURRET_AT = 1.8, HALF - 1.8
TURRET_TOP, TURRET_CORNICE = 20.4, 20.9

DRUM_R, DRUM_TOP, DOME_RISE = 9.4, 25.3, 6.4

PAV_X, PAV_Y0 = 27.25, -13.45
WING_X0, WING_X1, WING_Y0 = 8.15, 19.15, -20.95
PAV_TOP, BAND, CORNICE, ROOF_RISE = 10.9, (5.7, 6.0), 11.5, 1.3

MINARET_X, MINARET_Y = 16.8, -18.3
PEDESTAL, PEDESTAL_TOP = 1.7, 13.8
SHAFT = [(1.45, 14.3), (1.45, 14.6), (1.3, 14.9), (1.17, 15.2), (1.0, 29.3), (1.1, 30.0), (1.3, 30.7), (1.55, 31.05), (1.85, 31.2), (1.85, 31.6)]
UPPER = [(0.78, 31.6), (0.78, 36.6), (1.0, 36.7), (1.0, 37.1), (0.92, 37.1, CONE), (0.72, 39.5, CONE), (0.46, 42.0, CONE), (0.18, 44.5, CONE), (0.0, 45.4)]
RAIL = (1.5, 31.6, 32.6)

HALL_FACES = (
    ((-HALF, CY + HALF), (HALF, CY + HALF)),
    ((HALF, CY + HALF), (HALF, CY - HALF)),
    ((HALF, CY - HALF), (-HALF, CY - HALF)),
    ((-HALF, CY - HALF), (-HALF, CY + HALF)),
)

PLAN = [
    (-PAV_X, LINK_Y), (PAV_X, LINK_Y), (PAV_X, PAV_Y0), (WING_X1, PAV_Y0), (WING_X1, WING_Y0), (WING_X0, WING_Y0),
    (WING_X0, PAV_Y0), (-WING_X0, PAV_Y0), (-WING_X0, WING_Y0), (-WING_X1, WING_Y0), (-WING_X1, PAV_Y0), (-PAV_X, PAV_Y0),
]


def windows(a, b, us, width, sill, spring, crown, depth=0.5, back=VOID):
    with kit.side(a, b) as length:
        for u in us(length) if callable(us) else us:
            kit.hole(kit.opening(width, sill, spring, crown, u=u), depth, SHADE, back)


def even(count):
    return lambda length: [length * (i + 0.5) / count for i in range(count)]


def sector(u, z, r0, r1, a0, a1, steps=6):
    arc = [math.radians(a0 + (a1 - a0) * i / steps) for i in range(steps + 1)]
    return [(u + r1 * math.cos(t), z + r1 * math.sin(t)) for t in arc] + [(u + r0 * math.cos(t), z + r0 * math.sin(t)) for t in reversed(arc)]


def half_disc(u, z, r, steps=16):
    return [(u + r * math.cos(math.pi * i / steps), z + r * math.sin(math.pi * i / steps)) for i in range(steps + 1)]


def hall():
    kit.box(-HALF, CY - HALF, 0.0, HALF, CY + HALF, WALL_TOP, STONE)
    kit.box(-HALF, LINK_Y - 0.1, 0.0, HALF, CY - HALF + 0.1, CORNICE + 0.1, STONE)
    for a, b in HALL_FACES:
        with kit.side(a, b) as length:
            kit.prism(half_disc(length / 2, WALL_TOP, ARCH_R), -1.4, 0.0, STONE, axis="y")


def hall_cuts():
    for k, (a, b) in enumerate(HALL_FACES):
        with kit.side(a, b) as length:
            mid = length / 2
            kit.hole(kit.opening(2 * TYMPANUM_R, WALL_TOP, WALL_TOP, WALL_TOP + TYMPANUM_R, u=mid, steps=8), 0.35, SHADE, SHADE)
            for a0, a1 in FAN:
                kit.hole(sector(mid, WALL_TOP, *FAN_R, a0, a1), 0.8, SHADE, VOID)
        if k == 2:
            continue
        windows(a, b, [HALF - 4.75, HALF + 4.75], 2.3, 1.3, 6.0, 7.15, 0.7)
        windows(a, b, [HALF], 2.6, 0.0, 6.2, 7.5, *((0.5, SHADE) if k == 0 else (1.0, VOID)))
        windows(a, b, [HALF - 4.75, HALF + 4.75], 2.0, 11.0, 14.0, 14.0)
        windows(a, b, [HALF], 2.4, 11.0, 13.6, 14.8)


def hall_top():
    kit.box(-HALF - 0.35, CY - HALF - 0.35, WALL_TOP - 0.6, HALF + 0.35, CY + HALF + 0.35, WALL_TOP, STONE)
    for a, b in HALL_FACES:
        with kit.side(a, b) as length:
            kit.surround(kit.opening(2 * TYMPANUM_R, WALL_TOP, WALL_TOP, WALL_TOP + TYMPANUM_R, u=length / 2, steps=8), ARCH_R - TYMPANUM_R, 0.25, STONE)
    kit.domed(0.0, CY, WALL_TOP, DRUM_R, DOME_RISE, DRUM_TOP - WALL_TOP, STONE, LEAD, (0.8, 23.3, 24.8), finial=3.2, segments=64, sides=32)


def turrets():
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = sx * TURRET_AT, CY + sy * TURRET_AT
            square = kit.Loop([(x - TURRET, y - TURRET), (x + TURRET, y - TURRET), (x + TURRET, y + TURRET), (x - TURRET, y + TURRET)])
            kit.openings(square, 4, WALL_TOP, TURRET_TOP, 1.1, 16.6, 19.2, STONE, VOID, depth=0.3, back=1.2, arch=True)
            c = TURRET + 0.35
            kit.box(x - c, y - c, TURRET_TOP, x + c, y + c, TURRET_CORNICE, STONE)
            for px in (-1, 1):
                for py in (-1, 1):
                    kit.needle(x + px * (TURRET - 0.1), y + py * (TURRET - 0.1), TURRET_CORNICE, TURRET_CORNICE + 1.4, 0.35, STONE, sides=4)
            kit.domed(x, y, TURRET_CORNICE, 1.3, 0.9, 1.7, STONE, STONE, finial=1.2, segments=16)


def pavilion():
    kit.box(-PAV_X, PAV_Y0, 0.0, PAV_X, LINK_Y, PAV_TOP, STONE)
    for s in (-1, 1):
        kit.box(min(s * WING_X0, s * WING_X1), WING_Y0, 0.0, max(s * WING_X0, s * WING_X1), PAV_Y0 + 0.1, PAV_TOP, STONE)


def pavilion_cuts():
    lower, upper = (1.4, 1.4, 4.4, 4.4), (1.4, 6.6, 9.6, 9.6)
    plain = {1: 3, 2: 2, 3: 2, 4: 3, 5: 2, 7: 2, 8: 3, 9: 2, 10: 2, 11: 3}
    for i, a in enumerate(PLAN):
        b = PLAN[(i + 1) % len(PLAN)]
        if i == 0:
            spots = [PAV_X - HALF - 0.8 - (PAV_X - HALF - 1.6) * (k + 0.5) / 4 for k in range(4)]
            us = spots + [2 * PAV_X - u for u in spots]
        elif i == 6:
            court = even(5)(2 * WING_X0)
            windows(a, b, court, 2.0, 1.0, 4.0, 5.0)
            windows(a, b, court, 2.0, 6.4, 8.8, 9.8)
            windows(a, b, [WING_X0], 2.6, 0.0, 4.3, 5.6, 0.9)
            continue
        else:
            us = even(plain[i])
        windows(a, b, us, *lower)
        windows(a, b, us, *upper)


def pavilion_top():
    plan = kit.Loop(PLAN)
    kit.wall(plan, BAND[0], BAND[1], 0.35, STONE, offset=0.15)
    kit.wall(plan, PAV_TOP, CORNICE, 0.8, STONE, offset=0.4)
    kit.hip(-PAV_X, PAV_X, PAV_Y0, LINK_Y, CORNICE, ROOF_RISE, LEAD)
    for s in (-1, 1):
        x0, x1 = sorted((s * WING_X0, s * WING_X1))
        kit.hip(x0, x1, WING_Y0, PAV_Y0, CORNICE, ROOF_RISE, LEAD)


# A column minaret on (x, y): square pedestal, column shaft, capital carrying the one balcony, slimmer upper shaft, needle cone.
def column_minaret(x, y):
    kit.box(x - PEDESTAL, y - PEDESTAL, 0.0, x + PEDESTAL, y + PEDESTAL, PEDESTAL_TOP, STONE)
    kit.box(x - PEDESTAL - 0.25, y - PEDESTAL - 0.25, PEDESTAL_TOP, x + PEDESTAL + 0.25, y + PEDESTAL + 0.25, SHAFT[0][1], STONE)
    kit.lathe(SHAFT + UPPER, STONE, x, y, segments=20)
    kit.ring(RAIL[0], SHAFT[-1][0], RAIL[1], RAIL[2], STONE, x, y, segments=24)
    kit.alem(x, y, UPPER[-1][1] - 0.3, 2.4)


kit.carve(hall, hall_cuts)
hall_top()
turrets()
kit.carve(pavilion, pavilion_cuts)
pavilion_top()
for s in (-1, 1):
    column_minaret(s * MINARET_X, MINARET_Y)

kit.finish("dolmabahce_mosque")
