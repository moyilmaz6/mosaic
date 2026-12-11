import math

import kit

STONE, SHADE, WHITE, DARK, ROOF, TILE, RED = "honey", "honey_shade", "marble", "void", "lead", "brick_vermilion", "girder_red"

# Alsancak Garı in the frame of turn 251: +y the front off Atatürk Caddesi, +x north-north-west, -y the platforms.
SHED = (-64.8, 65.4, -30.6, -3.4)
SHED_WALL, SHED_RISE = 8.0, 3.5
ARCADE = (-64.8, 26.8, -35.4, -30.6)
ARCADE_TOP = 6.2

FRONT = (-9.8, 16.0, 9.0, 22.5)
FRONT_TOP, PARAPET = 6.1, 7.1
SOUTH = (-15.8, -9.8, 9.0, 23.1)
SOUTH_TOP = 7.6
HALL = (-15.8, 16.0, -3.4, 9.0)
HALL_TOP = 7.4
LOW = (-27.2, -15.8, -3.4, 9.0)
LOW_TOP = 5.4
NORTH = (16.0, 34.8, -3.4, 25.0)
NORTH_TOP = 10.6
ANNEX = (34.8, 65.4, -3.4, 3.5)
ANNEX_TOP = 6.0
PAVILION = (-8.5, 7.5, 4.5, 17.1)
PAVILION_TOP = 16.0
AXIS = -0.5

TOWER = dict(x=-86.75, y=54.0, turn=-9.5)
HALF = 2.45
TOWER_TOP, CLOCK_Z = 12.0, 10.3


def faces(x0, x1, y0, y1):
    return {"-x": ((x0, y0), (x0, y1)), "+y": ((x0, y1), (x1, y1)), "+x": ((x1, y1), (x1, y0)), "-y": ((x1, y0), (x0, y0))}


def centres(u0, u1, count):
    return [u0 + (k + 0.5) * (u1 - u0) / count for k in range(count)]


def window(u, width, sill, head, depth=0.5):
    kit.hole(kit.opening(width, sill, head, head, u=u), depth, SHADE, DARK)


def arched(u, width, sill, spring, depth=0.6):
    outline = kit.opening(width, sill, spring, spring + width / 2, u=u)
    kit.hole(outline, depth, SHADE, DARK)
    return outline


def station():
    def body():
        x0, x1, y0, y1 = FRONT
        kit.box(x0, y0, 0.0, x1, y1, FRONT_TOP, STONE)
        x0, x1, y0, y1 = SOUTH
        kit.box(x0, y0, 0.0, x1, y1, SOUTH_TOP, STONE)
        x0, x1, y0, y1 = HALL
        kit.box(x0, y0, 0.0, x1, y1, HALL_TOP, STONE, top=ROOF)
        x0, x1, y0, y1 = LOW
        kit.box(x0, y0, 0.0, x1, y1, LOW_TOP, STONE, top=ROOF)
        x0, x1, y0, y1 = NORTH
        kit.box(x0, y0, 0.0, x1, y1, NORTH_TOP, STONE)
        x0, x1, y0, y1 = ANNEX
        kit.box(x0, y0, 0.0, x1, y1, ANNEX_TOP, STONE, top=ROOF)
        x0, x1, y0, y1 = PAVILION
        kit.box(x0, y0, 0.0, x1, y1, PAVILION_TOP, WHITE)

    def cuts():
        x0, x1, _, _ = FRONT
        with kit.side(*faces(*FRONT)["+y"]):
            for u in centres(0.0, x1 - x0, 7):
                arched(u, 2.0, sill(x0 + u), 3.7)
        with kit.side(*faces(*SOUTH)["+y"]):
            window(3.0, 1.4, 1.4, 4.6)
        with kit.side(*faces(*SOUTH)["-x"]):
            window(10.0, 1.6, -0.5, 3.0, 0.6)
        with kit.side(*faces(*LOW)["+y"]):
            for u in centres(0.0, LOW[1] - LOW[0], 3):
                window(u, 1.3, 1.2, 3.8)
        north = faces(*NORTH)
        for key, n in (("+y", 5), ("+x", 7)):
            with kit.side(*north[key]) as length:
                for u in centres(0.0, length, n):
                    arched(u, 1.6, 0.8, 3.2, 0.5)
                    window(u, 1.3, 6.0, 8.6)
        with kit.side(*north["-x"]) as length:
            for u in centres(12.4, length, 3):
                window(u, 1.3, 7.6, 9.4)
        with kit.side(*faces(*ANNEX)["+y"]) as length:
            for u in centres(0.0, length, 8):
                window(u, 1.4, 1.2, 3.8)
        pavilion = faces(*PAVILION)
        with kit.side(*pavilion["+y"]):
            u = AXIS - PAVILION[0]
            arched(u, 6.6, 9.9, 11.2, 0.7)
            for d in (-6.0, 6.0):
                window(u + d, 1.1, 10.8, 13.6)
        for key in ("+x", "-x"):
            with kit.side(*pavilion[key]) as length:
                for u in centres(0.0, length, 3):
                    window(u, 1.1, 10.8, 13.6)

    kit.carve(body, cuts)


def sill(x):
    x0, x1, _, _ = FRONT
    door = min((x0 + u for u in centres(0.0, x1 - x0, 7)), key=lambda c: abs(c - AXIS))
    return -0.5 if abs(x - door) < 1e-6 else 0.7


def station_trim():
    x0, x1, y0, y1 = FRONT
    with kit.side(*faces(*FRONT)["+y"]):
        for u in centres(0.0, x1 - x0, 7):
            kit.surround(kit.opening(2.0, max(sill(x0 + u), 0.35), 3.7, 4.7, u=u), 0.35, 0.12, STONE)
        kit.relief(0.0, x1 - x0, 0.0, 0.5, 0.1, STONE)
    kit.box(SOUTH[1], y0 - 0.1, FRONT_TOP - 0.45, x1, y1 + 0.3, FRONT_TOP, STONE)
    kit.box(SOUTH[1], y1 - 0.45, FRONT_TOP, x1, y1 + 0.05, PARAPET, STONE)
    kit.hip(SOUTH[1], x1, y0, y1 - 0.45, FRONT_TOP, 1.6, TILE)

    x0, x1, y0, y1 = SOUTH
    kit.box(x0 - 0.3, y0, SOUTH_TOP - 0.5, x1 + 0.1, y1 + 0.3, SOUTH_TOP, STONE)
    kit.box(x0 + 0.2, y0 + 0.2, SOUTH_TOP, x1 - 0.2, y1 - 0.2, SOUTH_TOP + 0.05, ROOF)
    with kit.side(*faces(*SOUTH)["+y"]) as length:
        kit.relief(1.9, 4.1, 4.8, 5.2, 0.25, STONE, bottom=True)
        for u0, u1 in ((0.0, 0.45), (length - 0.45, length)):
            kit.relief(u0, u1, 0.0, SOUTH_TOP - 0.5, 0.12, STONE)

    x0, x1, y0, y1 = NORTH
    kit.box(x0 - 0.3, y0, NORTH_TOP - 0.5, x1 + 0.3, y1 + 0.3, NORTH_TOP, STONE)
    kit.hip(x0, x1, y0, y1, NORTH_TOP, 1.8, TILE)
    north = faces(*NORTH)
    for key in ("+y", "+x", "-x"):
        with kit.side(*north[key]) as length:
            kit.relief(-0.15, length + 0.15, 5.0, 5.35, 0.15, STONE, bottom=True)
            kit.relief(0.0, length, 0.0, 0.6, 0.1, STONE)
            for u0, u1 in ((0.0, 0.5), (length - 0.5, length)):
                kit.relief(u0, u1, 0.6, NORTH_TOP - 0.5, 0.12, STONE)

    x0, x1, y0, y1 = PAVILION
    kit.box(x0 - 0.4, y0 - 0.4, PAVILION_TOP - 0.55, x1 + 0.4, y1 + 0.4, PAVILION_TOP, WHITE)
    kit.hip(x0 - 0.2, x1 + 0.2, y0 - 0.2, y1 + 0.2, PAVILION_TOP, 1.4, ROOF)
    with kit.side(*faces(*PAVILION)["+y"]) as length:
        u = AXIS - x0
        kit.surround(kit.opening(6.6, 9.9, 11.2, 14.5, u=u), 0.45, 0.15, WHITE)
        for c in (0.3, u - 4.25, u + 4.25, length - 0.3):
            kit.relief(c - 0.3, c + 0.3, FRONT_TOP + 1.0, PAVILION_TOP - 0.55, 0.2, WHITE)
        kit.relief(0.0, length, 9.3, 9.65, 0.15, WHITE, bottom=True)
    for key in ("+x", "-x"):
        with kit.side(*faces(*PAVILION)[key]) as length:
            for c in (0.3, length - 0.3):
                kit.relief(c - 0.3, c + 0.3, FRONT_TOP + 1.0, PAVILION_TOP - 0.55, 0.2, WHITE)


def emblem():
    y0, y1 = PAVILION[3] - 1.6, PAVILION[3] - 1.2
    zc, r0, r1 = PAVILION_TOP + 3.6, 1.55, 2.1
    gap = 38.0
    angles = [gap + (360.0 - 2 * gap) * k / 24 for k in range(25)]
    outer = [(AXIS + r1 * math.sin(math.radians(a)), zc + r1 * math.cos(math.radians(a))) for a in angles]
    inner = [(AXIS + r0 * math.sin(math.radians(a)), zc + r0 * math.cos(math.radians(a))) for a in reversed(angles)]
    kit.prism(outer + inner, y0, y1, RED, axis="y")
    star = []
    for k in range(10):
        r = 0.62 if k % 2 == 0 else 0.26
        a = math.radians(36.0 * k)
        star.append((AXIS + r * math.sin(a), zc + r1 + 0.35 + r * math.cos(a)))
    kit.prism(star, y0, y1, RED, axis="y")
    for s in (-1, 1):
        wing = [(AXIS + s * 0.4, zc - 0.25), (AXIS + s * 2.9, zc + 0.35), (AXIS + s * 3.2, zc + 0.75), (AXIS + s * 0.4, zc + 0.35)]
        kit.prism(wing, y0 + 0.05, y1 - 0.05, DARK, axis="y")
    kit.box(AXIS - 0.3, y0, PAVILION_TOP + 0.6, AXIS + 0.3, y1, zc - r1 + 0.1, DARK)


def shed():
    def body():
        x0, x1, y0, y1 = SHED
        kit.box(x0, y0, 0.0, x1, y1, SHED_WALL, STONE)
        x0, x1, y0, y1 = ARCADE
        kit.box(x0, y0, 0.0, x1, y1 + 0.2, ARCADE_TOP, STONE)

    def cuts():
        x0, x1, y0, y1 = SHED
        with kit.side(*faces(*SHED)["-x"]) as length:
            kit.hole(kit.opening(20.0, -0.5, 6.4, 6.4, u=length / 2), 5.0, SHADE, DARK)
        with kit.side(*faces(*SHED)["+x"]) as length:
            for u in centres(0.0, length, 5):
                arched(u, 2.4, 0.0 if abs(u - length / 2) < 1.0 else 1.0, 4.4)
        with kit.side(*faces(*ARCADE)["-y"]) as length:
            for u in centres(0.0, length, 20):
                arched(u, 3.2, -0.5, 3.4, 1.6)
        with kit.side(*faces(*ARCADE)["-x"]) as length:
            arched(length / 2, 3.2, -0.5, 3.4, 1.6)

    kit.carve(body, cuts)
    x0, x1, y0, y1 = SHED
    with kit.frame(turn=90.0):
        kit.gable(-y1 - 0.4, -y0 + 0.4, x0 - 0.4, x1 + 0.4, SHED_WALL, SHED_RISE, STONE, ROOF, front=STONE)
    ridge = (y0 + y1) / 2
    kit.box(x0 + 6.0, ridge - 1.8, SHED_WALL + SHED_RISE - 1.0, x1 - 6.0, ridge + 1.8, SHED_WALL + SHED_RISE + 1.0, DARK, top=ROOF)
    x0, x1, y0, y1 = ARCADE
    kit.lean_to(x0 - 0.2, x1 + 0.2, y0 - 0.5, y1, ARCADE_TOP, 1.2, STONE, ROOF, "-y")
    with kit.side(*faces(*ARCADE)["-y"]) as length:
        for u in centres(0.0, length, 20):
            kit.surround(kit.opening(3.2, 0.4, 3.4, 5.0, u=u), 0.4, 0.12, STONE)


def hand(angle, length, width):
    a = math.radians(angle)
    along, across = (math.sin(a), math.cos(a)), (math.cos(a), -math.sin(a))
    w = width / 2
    points = [
        (HALF - 0.12 * along[0] - w * across[0], CLOCK_Z - 0.12 * along[1] - w * across[1]),
        (HALF - 0.12 * along[0] + w * across[0], CLOCK_Z - 0.12 * along[1] + w * across[1]),
        (HALF + length * along[0] + w * across[0], CLOCK_Z + length * along[1] + w * across[1]),
        (HALF + length * along[0] - w * across[0], CLOCK_Z + length * along[1] - w * across[1]),
    ]
    kit.prism(points, 0.16, 0.26, DARK, axis="y")


def clock_tower():
    sides = faces(-HALF, HALF, -HALF, HALF)

    def body():
        kit.box(-HALF, -HALF, 0.0, HALF, HALF, TOWER_TOP, STONE)

    def cuts():
        with kit.side(*sides["+x"]):
            window(HALF, 1.2, -0.5, 2.7)
            arched(HALF, 1.0, 5.3, 6.9, 0.4)
        with kit.side(*sides["+y"]):
            window(HALF, 0.9, 5.4, 7.4, 0.4)
            arched(HALF, 0.8, 9.2, 10.8, 0.4)
        with kit.side(*sides["-y"]):
            arched(HALF, 0.8, 9.2, 10.8, 0.4)

    kit.carve(body, cuts)
    kit.box(-HALF - 0.1, -HALF - 0.1, 0.0, HALF + 0.1, HALF + 0.1, 0.6, STONE)
    kit.box(-HALF - 0.3, -HALF - 0.3, 8.1, HALF + 0.3, HALF + 0.3, 8.6, STONE)
    kit.box(-HALF - 0.35, -HALF - 0.35, TOWER_TOP, HALF + 0.35, HALF + 0.35, TOWER_TOP + 0.5, STONE)
    kit.hip(-HALF - 0.2, HALF + 0.2, -HALF - 0.2, HALF + 0.2, TOWER_TOP + 0.5, 1.0, ROOF)
    for key in ("+x", "+y", "-y", "-x"):
        with kit.side(*sides[key]) as length:
            for u0, u1 in ((0.0, 0.4), (length - 0.4, length)):
                kit.relief(u0, u1, 0.6, TOWER_TOP, 0.1, STONE)
    with kit.side(*sides["+x"]):
        kit.prism(kit.trace(kit.Polygon(0.9, 32, x=HALF, y=CLOCK_Z)), -0.05, 0.1, STONE, axis="y")
        kit.prism(kit.trace(kit.Polygon(0.72, 32, x=HALF, y=CLOCK_Z)), -0.05, 0.16, WHITE, axis="y")
        hand(-60.0, 0.42, 0.14)
        hand(60.0, 0.62, 0.11)
        kit.prism([(HALF - 1.4, TOWER_TOP + 0.45), (HALF + 1.4, TOWER_TOP + 0.45), (HALF, TOWER_TOP + 1.25)], -0.1, 0.35, STONE, axis="y")


station()
station_trim()
emblem()
shed()
with kit.frame(**TOWER):
    clock_tower()

kit.finish("alsancak_station")
