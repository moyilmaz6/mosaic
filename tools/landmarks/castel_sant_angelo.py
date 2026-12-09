import math

import kit

DRUM_R = 32.7
PLINTH_R = 35.0
ROUGH = 17.0
CORBELS = 23.0
CROWN = 24.6
CROWN_R = DRUM_R + 0.9
RIM = 30.0
TERRACE = 29.0
INNER_R = 30.6

WEST, EAST, SOUTH, NORTH = -44.6, 42.6, -44.5, 44.6
WALL = 15.0
WALL_T = 4.0
IN_W, IN_E, IN_S, IN_N = WEST + WALL_T, EAST - WALL_T, SOUTH + WALL_T, NORTH - WALL_T

TOWER = 41.5


def arc(r, a0, a1, step=3.0):
    n = max(2, math.ceil(math.radians(abs(a1 - a0)) * r / step))
    return [
        (r * math.cos(math.radians(a0 + (a1 - a0) * i / n)), r * math.sin(math.radians(a0 + (a1 - a0) * i / n)))
        for i in range(n + 1)
    ]


def sector(r0, r1, a0, a1, z0, z1, colour, cap=None):
    kit.prism(arc(r1, a0, a1) + arc(r0, a1, a0), z0, z1, colour, cap=cap, smooth=True)


def around(r, count, x=0.0, y=0.0):
    for k in range(count):
        a = 360.0 * (k + 0.5) / count
        yield kit.frame(x + r * math.cos(math.radians(a)), y + r * math.sin(math.radians(a)), turn=90.0 - a)


def merlons(r, z, count, colour, x=0.0, y=0.0, height=1.8, width=1.5, depth=1.0):
    for f in around(r, count, x, y):
        with f:
            kit.box(-width / 2, -depth, z, width / 2, 0.0, z + height, colour)


def corbels(r, z0, z1, count, colour, x=0.0, y=0.0, reach=0.9):
    for f in around(r, count, x, y):
        with f:
            kit.box(-0.5, -0.5, z0, 0.5, reach, z1, colour)


def wall_merlons(a, b, z, colour, spacing=3.3, height=1.8, width=1.5, depth=1.0):
    dx, dy = b[0] - a[0], b[1] - a[1]
    count = max(1, round(math.hypot(dx, dy) / spacing))
    with kit.frame(a[0], a[1], turn=math.degrees(math.atan2(dx, dy))):
        step = math.hypot(dx, dy) / count
        for k in range(count):
            y = (k + 0.5) * step
            kit.box(-depth / 2, y - width / 2, z, depth / 2, y + width / 2, z + height, colour)


def tower(x, y, r, top, segments=40):
    parapet = top - 2.6
    kit.lathe(
        [
            (r + 1.6, 0.0, "brick_shade"),
            (r, 6.0, "brick"),
            (r, parapet - 1.6, "brick"),
            (r + 0.9, parapet - 1.6, "brick"),
            (r + 0.9, top, "brick"),
            (r - 0.6, top, "brick"),
            (r - 0.6, top - 1.0, "brick"),
            (0.0, top - 1.0, "brick"),
        ],
        "brick",
        x,
        y,
        segments=segments,
    )
    corbels(r, parapet - 3.0, parapet - 1.6, max(8, round(2 * math.pi * r / 2.4)), "brick", x, y)
    merlons(r + 0.9, top, max(6, round(2 * math.pi * r / 3.4)), "brick", x, y)


# A wing standing on the rim between compass bearings b0 and b1, windowed above the parapet.
def wing(r0, b0, b1, top, count):
    r = INNER_R - 0.2
    kit.openings(kit.Arc(r, b0, b1), count, TERRACE, top, 1.4, RIM + 0.8, top - 1.4, "travertine", "travertine_shade", depth=0.6, back=1.4)
    sector(r0, r - 1.9, 90.0 - b1, 90.0 - b0, TERRACE, top - 0.2, "travertine", cap="terracotta")


def window_rows(path, count, rows, colour, shade, width=1.3):
    for z0, z1, sill, head in rows:
        kit.openings(path, count, z0, z1, width, sill, head, colour, shade, depth=0.7, back=1.5)


kit.openings(kit.Line((IN_E, SOUTH), (IN_W, SOUTH)), 1, 0.0, 11.0, 5.0, 0.0, 8.5, "brick", "void", depth=2.0, back=WALL_T - 2.0, arch=True)
kit.box(IN_W, SOUTH, 11.0, IN_E, IN_S, WALL, "brick")
kit.box(IN_W, IN_N, 0.0, IN_E, NORTH, WALL, "brick")
kit.box(WEST, SOUTH, 0.0, IN_W, NORTH, WALL, "brick")
kit.box(IN_E, SOUTH, 0.0, EAST, NORTH, WALL, "brick")
wall_merlons((-33.0, SOUTH + 0.5), (30.5, SOUTH + 0.5), WALL, "brick")
wall_merlons((-30.0, NORTH - 0.5), (28.5, NORTH - 0.5), WALL, "brick")
wall_merlons((WEST + 0.5, -30.0), (WEST + 0.5, 30.0), WALL, "brick")
wall_merlons((EAST - 0.5, -33.0), (EAST - 0.5, 30.0), WALL, "brick")

tower(-47.2, 46.8, 15.6, 17.0)
tower(45.3, 46.5, 16.4, 17.0)
tower(-45.3, -43.1, 12.4, 17.0)
tower(41.7, -44.6, 11.0, 11.0)
tower(43.2, -44.3, 5.2, 20.5, segments=24)

kit.prism(
    [(IN_W, 19.5), (-37.4, 19.5), (-32.1, 30.4), (-29.3, 33.6), (-16.7, 39.3), (-17.0, IN_N), (IN_W, IN_N)],
    0.0,
    18.0,
    "travertine",
    cap="terracotta",
)
kit.box(13.2, 34.0, 0.0, IN_E, IN_N, 19.0, "travertine", top="terracotta")
kit.box(22.9, IN_S, 0.0, IN_E, -34.5, 18.0, "travertine", top="terracotta")
kit.prism([(IN_E, -22.0), (35.2, -20.6), (26.3, -30.4), (22.0, -34.0), (9.7, -36.5), (9.7, IN_S), (IN_E, IN_S)], 0.0, 10.0, "brick", cap="terracotta")
kit.prism([(IN_W, -12.0), (-38.3, -12.0), (-32.2, -26.6), (-26.8, -31.1), (-15.7, -38.3), (-12.3, IN_S), (IN_W, IN_S)], 0.0, 10.0, "brick", cap="terracotta")
kit.box(IN_W, IN_S, 0.0, -34.7, -34.7, 18.0, "travertine", top="terracotta")
kit.box(-6.0, IN_S, 0.0, 6.0, -35.5, 7.0, "travertine")
with kit.frame(turn=90):
    kit.gable(35.5, IN_S * -1, -6.0, 6.0, 7.0, 2.6, "travertine", "terracotta")

kit.lathe(
    [
        (PLINTH_R, 0.0, "brick_shade"),
        (PLINTH_R, 5.0, "brick_shade"),
        (DRUM_R, 5.0, "brick_shade"),
        (DRUM_R, ROUGH, "travertine"),
        (DRUM_R + 0.5, ROUGH, "travertine"),
        (DRUM_R + 0.5, ROUGH + 0.9, "travertine"),
        (DRUM_R, ROUGH + 0.9, "brick"),
        (DRUM_R, 20.6, "travertine"),
        (DRUM_R + 0.5, 20.6, "travertine"),
        (DRUM_R + 0.5, 21.5, "travertine"),
        (DRUM_R, 21.5, "brick"),
        (DRUM_R, CROWN, "brick"),
        (INNER_R + 0.2, CROWN, "brick"),
        (INNER_R + 0.2, TERRACE, "travertine_shade"),
        (0.0, TERRACE, "brick"),
    ],
    "brick",
    segments=96,
)
corbels(DRUM_R, CORBELS, CROWN, 90, "brick", reach=CROWN_R - DRUM_R)
kit.openings(
    kit.Arc(CROWN_R),
    40,
    CROWN,
    RIM,
    1.6,
    26.0,
    28.4,
    "brick",
    "brick_shade",
    depth=0.8,
    back=CROWN_R - INNER_R - 0.8,
)

wing(21.0, 32.0, 148.0, 32.5, 18)
wing(17.0, 212.0, 328.0, 34.5, 16)

SOUTH_FACE, NORTH_FACE, RIVER_TOP = -31.4, 32.0, 39.6
south = kit.Line((9.0, SOUTH_FACE), (-9.0, SOUTH_FACE))
kit.openings(south, 1, TERRACE, 34.0, 11.0, 30.0, 33.4, "brick", "void", depth=1.8, back=0.4)
window_rows(south, 5, [(34.0, 36.8, 34.7, 36.3), (36.8, RIVER_TOP, 37.5, 39.1)], "brick", "brick_shade")
kit.box(-9.0, SOUTH_FACE + 2.2, TERRACE, 9.0, -8.0, RIVER_TOP, "brick")
kit.box(-9.4, SOUTH_FACE - 0.4, RIVER_TOP, 9.4, -8.0, RIVER_TOP + 0.6, "travertine")

north = kit.Line((-9.0, NORTH_FACE), (9.0, NORTH_FACE))
kit.openings(north, 5, TERRACE, 33.6, 2.4, 30.0, 33.0, "travertine", "void", depth=1.6, back=0.6, arch=True)
window_rows(north, 5, [(33.6, 37.0, 34.6, 36.4)], "travertine", "travertine_shade")
kit.box(-9.0, 21.0, TERRACE, 9.0, NORTH_FACE - 2.2, 37.0, "travertine", top="terracotta")

kit.box(-8.2, -8.0, TERRACE, 8.6, 21.0, TOWER, "travertine")
kit.box(-8.2, 8.8, TOWER, 8.6, 20.7, TOWER + 1.0, "travertine", top="terracotta")
for a, b in (((-8.2, -8.0), (8.6, -8.0)), ((8.6, -8.0), (8.6, 8.8)), ((-8.2, 8.8), (-8.2, -8.0))):
    wall_merlons(a, b, TOWER, "travertine", spacing=2.8, height=1.2)

kit.box(-1.6, -3.6, TOWER, 1.6, -0.4, TOWER + 2.6, "travertine")
kit.cylinder(0.9, TOWER + 2.6, TOWER + 7.0, "bronze", 0.0, -2.0, segments=10, top=0.5)
kit.cylinder(0.55, TOWER + 7.0, TOWER + 7.8, "bronze", 0.0, -2.0, segments=8, top=0.4)
with kit.frame(0.0, -1.4):
    kit.prism([(-0.4, TOWER + 5.4), (-1.9, TOWER + 8.2), (-1.0, TOWER + 8.6), (-0.2, TOWER + 6.8)], -0.4, 0.4, "bronze", axis="y")
    kit.prism([(0.4, TOWER + 5.4), (0.2, TOWER + 6.8), (1.0, TOWER + 8.6), (1.9, TOWER + 8.2)], -0.4, 0.4, "bronze", axis="y")

kit.finish("castel_sant_angelo")
