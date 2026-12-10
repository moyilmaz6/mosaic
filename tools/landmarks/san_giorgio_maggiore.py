import math

import kit

WHITE, WHITE_SHADE, BRICK, ROOF, CONE, TILE, VOID = "marble", "marble_shade", "brick_orange", "lead_pale", "copper", "tile", "void"

AXIS = -2.7

WING, FRONT, FACE_BACK = 17.45, 42.0, 40.2
LOW_BAND, LOW_TOP, HALF_APEX = 12.2, 13.5, 21.3
CENTRE, COLUMNS, COLUMN_Y, COLUMN_R = 9.6, (3.9, 8.0), 42.6, 0.75
PEDESTAL, COLUMN_TOP, ENTABLATURE, ENT_FRONT, APEX = 5.6, 20.4, 23.0, 43.6, 27.6
PILASTERS = (2.25, 10.4, 16.85)
NICHE_U, MONUMENT_U = 5.95, 13.5
STEPS = 44.0

NAVE, NAVE_BACK, BODY_FRONT, NAVE_EAVES = 8.3, -10.0, 40.4, 22.0
AISLE, AISLE_BACK, AISLE_WALL, AISLE_HIGH = 17.5, -9.0, 14.0, 18.0
CROSS_Y, TRANSEPT, T_FRONT, T_BACK = 8.55, 18.7, 16.8, 0.3
CHOIR, CHOIR_BACK, CHOIR_EAVES = 9.3, -37.3, 23.0
RISE = 4.0
APSE_R, CHOIR_APSE_R, APSE_TOP = 7.2, 7.3, 21.4
THERMAL = 3.0

DRUM_R, DRUM_TOP, DOME_BASE, DOME_R, DOME_RISE = 7.8, 28.6, 29.4, 7.5, 7.6
LANTERN_R, LANTERN_TOP = 1.9, 40.8

TURRETS = [(7.1, -21.4), (-7.1, -21.4)]

# Blocks beside the choir in our data (x0, y0, x1, y1, eaves, hip rise), model metres.
BLOCKS = [
    (-28.4, -22.3, -11.5, -6.8, 16.0, 2.0),
    (-28.7, -32.4, -15.1, -22.3, 14.0, 1.5),
    (6.1, -30.2, 28.5, -17.6, 16.0, 2.0),
    (6.1, -17.6, 14.5, -9.6, 13.0, 1.5),
    (5.7, -37.5, 15.3, -30.2, 6.0, 1.0),
]

TOWER, TOWER_TURN, SHAFT, SHAFT_TOP = (19.9, -33.6), -3.1, 4.7, 41.0
PODIUM, BELFRY, BELFRY_TOP, CORNICE, BALUSTRADE = 41.6, 44.2, 50.4, 52.0, 53.2
DRUM, DRUM_UP, CONE_BASE = 2.7, 56.6, 57.1
SPIRE = [(3.1, 57.1), (3.1, 57.4), (2.75, 57.9), (2.4, 59.2), (2.0, 61.0), (1.55, 63.2), (1.1, 65.5), (0.65, 67.8),
         (0.32, 69.4), (0.5, 69.8), (0.5, 70.3), (0.25, 70.7), (0.0, 71.2)]
ANGEL = 3.2


def half_ring(r, steps=16):
    return [(r * math.sin(math.radians(-90 + 180 * i / steps)), r * math.cos(math.radians(-90 + 180 * i / steps)))
            for i in range(steps + 1)]


def thermal(width=2 * THERMAL, sill=18.6):
    return kit.opening(width, sill, sill, sill + width / 2, steps=6)


def mullions(width=2 * THERMAL, sill=18.6, depth=0.6):
    r = width / 2
    for u in (-r / 3, r / 3):
        kit.box(u - 0.3, -depth, sill, u + 0.3, -0.1, sill + math.sqrt(r * r - u * u), WHITE)


def facade():
    kit.box(-WING, FACE_BACK, 0.0, WING, FRONT, LOW_TOP, WHITE)
    kit.box(-CENTRE, FACE_BACK, 0.0, CENTRE, FRONT, COLUMN_TOP, WHITE)


def facade_cuts():
    with kit.frame(0.0, FRONT):
        kit.hole(kit.opening(3.2, -0.5, 8.0, 8.0), 1.2, WHITE_SHADE, VOID)
        kit.hole(kit.opening(3.6, 8.6, 10.0, 11.8), 0.5, WHITE_SHADE, WHITE_SHADE)
        kit.hole(kit.opening(4.6, 14.4, 18.8, 18.8), 0.35, WHITE_SHADE, WHITE_SHADE)
        for s in (1, -1):
            kit.hole(kit.opening(1.6, 6.0, 9.4, 10.2, u=s * NICHE_U), 0.7, WHITE_SHADE, WHITE_SHADE)
            kit.hole(kit.opening(2.2, 14.6, 18.6, 18.6, u=s * NICHE_U), 0.3, WHITE_SHADE, WHITE_SHADE)
            kit.hole(kit.opening(3.0, 4.2, 10.2, 10.2, u=s * MONUMENT_U), 0.35, WHITE_SHADE, WHITE_SHADE)


def order():
    for u in PILASTERS:
        for s in (1, -1):
            x = s * u
            kit.box(x - 0.6, FRONT - 0.1, 0.0, x + 0.6, FRONT + 0.5, 0.9, WHITE)
            kit.box(x - 0.45, FRONT - 0.1, 0.9, x + 0.45, FRONT + 0.35, LOW_BAND - 0.6, WHITE)
            kit.box(x - 0.6, FRONT - 0.1, LOW_BAND - 0.6, x + 0.6, FRONT + 0.5, LOW_BAND, WHITE)
    kit.box(-WING - 0.2, FRONT - 0.1, LOW_BAND, WING + 0.2, FRONT + 0.5, LOW_TOP, WHITE)
    kit.pediment(-WING - 0.2, WING + 0.2, FACE_BACK, FRONT + 0.5, LOW_TOP, HALF_APEX - LOW_TOP, WHITE, WHITE, WHITE,
                 depth=0.4, frame=0.7)
    for u in COLUMNS:
        for s in (1, -1):
            x = s * u
            kit.box(x - 1.25, FRONT - 0.6, 0.0, x + 1.25, STEPS - 0.2, PEDESTAL - 0.4, WHITE)
            kit.box(x - 1.35, FRONT - 0.6, PEDESTAL - 0.4, x + 1.35, STEPS - 0.1, PEDESTAL, WHITE)
            kit.column(x, COLUMN_Y, PEDESTAL, COLUMN_TOP - PEDESTAL, COLUMN_R, WHITE, segments=12)
    kit.box(-CENTRE - 0.4, FACE_BACK, COLUMN_TOP, CENTRE + 0.4, ENT_FRONT, ENTABLATURE - 0.6, WHITE)
    kit.box(-CENTRE - 0.7, FACE_BACK, ENTABLATURE - 0.6, CENTRE + 0.7, ENT_FRONT + 0.4, ENTABLATURE, WHITE)
    kit.pediment(-CENTRE - 0.7, CENTRE + 0.7, FACE_BACK, ENT_FRONT + 0.4, ENTABLATURE, APEX - ENTABLATURE, WHITE, WHITE,
                 WHITE_SHADE, depth=0.7, frame=0.9)
    eye = [(0.95 * math.cos(2 * math.pi * k / 16), 24.9 + 0.95 * math.sin(2 * math.pi * k / 16)) for k in range(16)]
    kit.prism(eye, ENT_FRONT - 0.4, ENT_FRONT - 0.1, WHITE, axis="y")
    kit.prism([(0.7 * x, 24.9 + 0.7 * (z - 24.9)) for x, z in eye], ENT_FRONT - 0.4, ENT_FRONT, VOID, axis="y")
    for s in (1, -1):
        with kit.frame(mirror=s < 0):
            kit.pediment(MONUMENT_U - 1.9, MONUMENT_U + 1.9, FRONT - 0.2, FRONT + 0.45, 10.4, 1.1, WHITE, WHITE,
                         WHITE_SHADE, depth=0.25, frame=0.3)
            kit.box(MONUMENT_U - 1.9, FRONT - 0.2, 10.2, MONUMENT_U + 1.9, FRONT + 0.45, 10.4, WHITE)
    for k in range(3):
        kit.box(-CENTRE - 0.6, FRONT - 0.5, 0.0, CENTRE + 0.6, STEPS - 0.6 * k, 0.2 * (k + 1), WHITE)


def statues():
    kit.box(-0.8, ENT_FRONT - 1.2, APEX - 1.0, 0.8, ENT_FRONT, APEX + 0.8, WHITE)
    kit.statue(0.0, ENT_FRONT - 0.6, APEX + 0.8, 3.2, WHITE, width=1.3)
    for s in (1, -1):
        kit.box(s * CENTRE - 0.7, ENT_FRONT - 1.4, ENTABLATURE, s * CENTRE + 0.7, ENT_FRONT, ENTABLATURE + 1.3, WHITE)
        kit.statue(s * CENTRE, ENT_FRONT - 0.7, ENTABLATURE + 1.3, 3.0, WHITE, width=1.3)
        kit.box(s * (WING - 0.6) - 0.6, FRONT - 1.0, LOW_TOP, s * (WING - 0.6) + 0.6, FRONT + 0.2, LOW_TOP + 1.0, WHITE)
        kit.statue(s * (WING - 0.6), FRONT - 0.4, LOW_TOP + 1.0, 2.8, WHITE, width=1.3)
        kit.statue(s * NICHE_U, FRONT - 0.35, 6.0, 2.9, WHITE, width=1.1)


def aisles():
    for s in (1, -1):
        with kit.frame(mirror=s < 0):
            kit.prism([(NAVE, 0.0), (AISLE, 0.0), (AISLE, AISLE_WALL), (NAVE, AISLE_HIGH)], AISLE_BACK, BODY_FRONT, BRICK,
                      axis="y", edges=[BRICK, BRICK, ROOF, BRICK])
            kit.box(AISLE - 0.3, AISLE_BACK, AISLE_WALL - 0.6, AISLE + 0.3, BODY_FRONT, AISLE_WALL, WHITE)


def walls():
    kit.box(-NAVE, NAVE_BACK, 0.0, NAVE, BODY_FRONT, NAVE_EAVES - 0.6, BRICK)
    kit.box(-TRANSEPT, T_BACK, 0.0, TRANSEPT, T_FRONT, NAVE_EAVES - 0.6, BRICK)
    kit.box(-CHOIR, CHOIR_BACK, 0.0, CHOIR, NAVE_BACK, CHOIR_EAVES - 0.6, BRICK)


def wall_cuts():
    for s in (1, -1):
        for y in (20.7, 28.5, 36.3):
            with kit.frame(s * NAVE, y, turn=90.0 * s):
                kit.hole(thermal(), 0.6, BRICK, VOID)
        for y in (-16.5, -30.5):
            with kit.frame(s * CHOIR, y, turn=90.0 * s):
                kit.hole(thermal(sill=19.2), 0.6, BRICK, VOID)
        with kit.frame(s * 13.5, T_FRONT):
            kit.hole(thermal(), 0.6, BRICK, VOID)
        with kit.frame(s * 13.5, T_BACK, turn=180.0):
            kit.hole(thermal(), 0.6, BRICK, VOID)


def roofs():
    for s in (1, -1):
        for y in (20.7, 28.5, 36.3):
            with kit.frame(s * NAVE, y, turn=90.0 * s):
                mullions()
        for y in (-16.5, -30.5):
            with kit.frame(s * CHOIR, y, turn=90.0 * s):
                mullions(sill=19.2)
        with kit.frame(s * 13.5, T_FRONT):
            mullions()
        with kit.frame(s * 13.5, T_BACK, turn=180.0):
            mullions()
    kit.box(-NAVE - 0.3, NAVE_BACK, NAVE_EAVES - 0.6, NAVE + 0.3, BODY_FRONT, NAVE_EAVES, WHITE)
    kit.gable(-NAVE - 0.3, NAVE + 0.3, NAVE_BACK, BODY_FRONT, NAVE_EAVES, RISE, BRICK, ROOF)
    kit.box(-TRANSEPT - 0.3, T_BACK - 0.3, NAVE_EAVES - 0.6, TRANSEPT + 0.3, T_FRONT + 0.3, NAVE_EAVES, WHITE)
    with kit.frame(0.0, CROSS_Y, turn=90.0):
        half = (T_FRONT - T_BACK) / 2 + 0.3
        kit.gable(-half, half, -TRANSEPT - 0.3, TRANSEPT + 0.3, NAVE_EAVES, RISE, BRICK, ROOF)
    kit.box(-CHOIR - 0.3, CHOIR_BACK, CHOIR_EAVES - 0.6, CHOIR + 0.3, NAVE_BACK, CHOIR_EAVES, WHITE)
    kit.gable(-CHOIR - 0.3, CHOIR + 0.3, CHOIR_BACK, NAVE_BACK, CHOIR_EAVES, RISE, BRICK, ROOF)


def apse(x, y, turn, r, roof):
    with kit.frame(x, y, turn=turn):
        kit.prism(half_ring(r - 1.1), 0.0, APSE_TOP, BRICK)
        arc = kit.Arc(r, -90.0, 90.0)
        kit.openings(arc, 3, 0.0, APSE_TOP, 2.4, 8.4, 17.0, BRICK, VOID, depth=0.6, back=0.6, arch=True)
        for b in (-30.0, 30.0):
            with kit.frame(turn=b):
                kit.box(-0.6, r - 0.3, 0.0, 0.6, r + 0.35, APSE_TOP, WHITE)
        kit.wall(kit.Arc(r + 0.35, -90.0, 90.0), APSE_TOP, APSE_TOP + 0.6, 1.2, WHITE)
        n = len(half_ring(r + 0.35))
        kit.loft([(APSE_TOP + 0.6, half_ring(r + 0.35)), (roof, [(0.0, 0.0)] * n)], ROOF)


def dome():
    y = CROSS_Y
    kit.cylinder(DRUM_R - 1.3, NAVE_EAVES, DRUM_TOP, BRICK, y=y, segments=32)
    kit.openings(kit.Arc(DRUM_R, 0.0, 360.0, y=y), 8, NAVE_EAVES, DRUM_TOP, 1.6, 25.0, 29.0, BRICK, VOID, depth=0.6,
                 back=0.7)
    for k in range(8):
        with kit.frame(0.0, y, turn=22.5 + 45.0 * k):
            kit.box(-0.5, DRUM_R - 0.3, NAVE_EAVES, 0.5, DRUM_R + 0.3, DRUM_TOP, WHITE)
    kit.cylinder(DRUM_R + 0.4, DRUM_TOP, DOME_BASE, WHITE, y=y, segments=48)
    kit.dome(DOME_R, DOME_BASE, DOME_RISE, ROOF, y=y, segments=48, steps=12)
    crown = DOME_BASE + DOME_RISE
    kit.cylinder(LANTERN_R + 0.4, crown - 0.6, crown + 0.3, WHITE, y=y, segments=24)
    kit.cylinder(LANTERN_R - 0.7, crown + 0.3, LANTERN_TOP, WHITE, y=y, segments=16)
    kit.openings(kit.Arc(LANTERN_R, 0.0, 360.0, y=y), 6, crown + 0.3, LANTERN_TOP, 0.9, crown + 0.8, LANTERN_TOP - 0.5,
                 WHITE, VOID, depth=0.35, back=0.35, arch=True)
    kit.cylinder(LANTERN_R + 0.3, LANTERN_TOP, LANTERN_TOP + 0.4, WHITE, y=y, segments=24)
    top = LANTERN_TOP + 0.4
    kit.lathe([(LANTERN_R, top), (1.75, top + 0.7), (1.3, top + 1.4), (0.6, top + 1.8), (0.25, top + 2.0),
               (0.25, top + 2.4)], ROOF, y=y, segments=24)
    kit.lathe([(0.0, top + 2.3), (0.45, top + 2.5), (0.45, top + 2.9), (0.0, top + 3.1)], WHITE, y=y, segments=12)
    kit.statue(0.0, y, top + 3.1, 2.0, WHITE, width=1.2)


def turret(x, y):
    plan = kit.Polygon(1.7, 8, start=22.5, x=x, y=y)
    kit.prism(kit.trace(kit.Polygon(1.0, 8, start=22.5, x=x, y=y)), 21.0, 29.6, BRICK)
    kit.openings(plan, 8, 21.0, 29.6, 0.7, 25.4, 28.8, BRICK, VOID, depth=0.3, back=0.35, arch=True)
    kit.prism(kit.trace(kit.Polygon(2.0, 8, start=22.5, x=x, y=y)), 29.6, 30.1, WHITE)
    kit.lathe([(1.65, 30.1), (1.7, 30.8), (1.4, 31.6), (0.9, 32.2), (0.35, 32.5), (0.0, 32.6)], ROOF, x, y, segments=16)
    kit.needle(x, y, 32.5, 35.0, 0.25, ROOF, sides=6)


def blocks():
    for x0, y0, x1, y1, eaves, rise in BLOCKS:
        kit.box(x0, y0, 0.0, x1, y1, eaves - 0.5, BRICK)
        kit.box(x0 - 0.2, y0 - 0.2, eaves - 0.5, x1 + 0.2, y1 + 0.2, eaves, WHITE)
        kit.hip(x0 - 0.2, x1 + 0.2, y0 - 0.2, y1 + 0.2, eaves, rise, TILE)


def shaft():
    s = SHAFT - 0.3
    kit.box(-s, -s, 0.0, s, s, SHAFT_TOP, BRICK)
    for dx in (-1, 1):
        for dy in (-1, 1):
            kit.box(min(dx * (SHAFT - 1.3), dx * SHAFT), min(dy * (SHAFT - 1.3), dy * SHAFT), 0.0,
                    max(dx * (SHAFT - 1.3), dx * SHAFT), max(dy * (SHAFT - 1.3), dy * SHAFT), SHAFT_TOP, BRICK)


def shaft_cuts():
    for k in range(4):
        with kit.frame(turn=90.0 * k):
            for z in (9.0, 17.0, 25.0, 33.0):
                with kit.frame(0.0, SHAFT - 0.3):
                    kit.hole(kit.opening(0.8, z, z + 2.0, z + 2.4), 0.6, BRICK, VOID)


def campanile():
    kit.carve(shaft, shaft_cuts)
    kit.box(-SHAFT - 0.25, -SHAFT - 0.25, SHAFT_TOP - 0.4, SHAFT + 0.25, SHAFT + 0.25, PODIUM, WHITE)
    kit.box(-SHAFT + 0.1, -SHAFT + 0.1, PODIUM, SHAFT - 0.1, SHAFT - 0.1, BELFRY - 0.4, WHITE)
    kit.box(-SHAFT - 0.15, -SHAFT - 0.15, BELFRY - 0.4, SHAFT + 0.15, SHAFT + 0.15, BELFRY, WHITE)
    kit.box(-3.4, -3.4, BELFRY, 3.4, 3.4, BELFRY_TOP, VOID)
    b = SHAFT - 0.2
    for k in range(4):
        with kit.frame(turn=90.0 * k):
            kit.box(b - 1.3, b - 1.3, BELFRY, b, b, BELFRY_TOP, WHITE)
            kit.box(-0.6, b - 1.1, BELFRY, 0.6, b, BELFRY_TOP, WHITE)
            for u in (-1.9, 1.9):
                kit.column(u, b - 0.45, BELFRY, BELFRY_TOP - BELFRY - 0.2, 0.3, WHITE, segments=8)
    kit.box(-SHAFT, -SHAFT, BELFRY_TOP, SHAFT, SHAFT, CORNICE - 0.6, WHITE)
    kit.box(-SHAFT - 0.3, -SHAFT - 0.3, CORNICE - 0.6, SHAFT + 0.3, SHAFT + 0.3, CORNICE, WHITE)
    rail = SHAFT - 0.1
    square = kit.Loop([(-rail, -rail), (rail, -rail), (rail, rail), (-rail, rail)])
    kit.openings(square, 16, CORNICE, BALUSTRADE, 0.5, CORNICE + 0.25, BALUSTRADE - 0.3, WHITE, VOID, depth=0.2,
                 back=0.2)
    for dx in (-1, 1):
        for dy in (-1, 1):
            x, y = dx * (rail - 0.2), dy * (rail - 0.2)
            kit.box(x - 0.35, y - 0.35, CORNICE, x + 0.35, y + 0.35, BALUSTRADE + 0.1, WHITE)
            kit.lathe([(0.3, BALUSTRADE + 0.1), (0.45, BALUSTRADE + 0.5), (0.3, BALUSTRADE + 0.9), (0.1, BALUSTRADE + 1.1),
                       (0.0, BALUSTRADE + 1.3)], WHITE, x, y, segments=8)
    kit.cylinder(DRUM, CORNICE, DRUM_UP, BRICK, segments=24)
    for k in range(8):
        with kit.frame(turn=22.5 + 45.0 * k):
            kit.box(-0.3, DRUM - 0.2, CORNICE, 0.3, DRUM + 0.2, DRUM_UP, WHITE)
    kit.cylinder(DRUM + 0.3, DRUM_UP, CONE_BASE, WHITE, segments=24)
    kit.lathe(SPIRE, CONE, segments=24)
    top = SPIRE[-1][1]
    kit.statue(0.0, 0.0, top, ANGEL, CONE, width=1.2)
    kit.box(-1.1, -0.45, top + 1.4, 1.1, -0.15, top + 2.9, CONE)


with kit.frame(x=AXIS):
    kit.carve(facade, facade_cuts)
    order()
    statues()
    aisles()
    kit.carve(walls, wall_cuts)
    roofs()
    for s in (1, -1):
        apse(s * TRANSEPT, CROSS_Y, 90.0 * s, APSE_R, 25.5)
    apse(0.0, CHOIR_BACK, 180.0, CHOIR_APSE_R, 25.5)
    dome()
    for x, y in TURRETS:
        turret(x, y)
blocks()
with kit.frame(*TOWER, turn=TOWER_TURN):
    campanile()

kit.finish("san_giorgio_maggiore")
