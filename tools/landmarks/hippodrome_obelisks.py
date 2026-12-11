import math

import kit

GRANITE, MARBLE, SHADE, VERDIGRIS, IRON, MASONRY, PIT = "porphyry", "marble", "travertine_shade", "copper", "bronze", "brick", "piperno"

SERPENT = (0.0, 0.0)
THEODOSIUS = (0.37, 38.26)
WALLED = (0.51, -36.4)
FOUNTAIN = (0.46, 208.07)

THEODOSIUS_FENCE = [(-4.2, 32.95), (5.69, 33.15), (5.49, 42.75), (-4.4, 42.55)]
WALLED_FENCE = [(-6.36, -44.21), (7.73, -44.07), (7.58, -29.37), (-6.51, -29.51)]
SERPENT_FENCE = ((0.02, 0.08), 3.6)

FLOOR, KERB, RAIL, POST = 0.1, 0.5, 1.15, 1.3
POST_PITCH = 2.4

OCT = math.cos(math.radians(22.5))


def octagon(apothem, x=0.0, y=0.0):
    return kit.trace(kit.Polygon(apothem / OCT, 8, start=22.5, x=x, y=y))


def square(half, x=0.0, y=0.0):
    return [(x - half, y - half), (x + half, y - half), (x + half, y + half), (x - half, y + half)]


# A sunken court drawn on the flat ground: its floor, the kerb wall on the fence line, stone posts and the iron railing between them.
def enclosure(path, floor, posts):
    kit.prism(floor, 0.0, FLOOR, PIT)
    kit.wall(path, 0.0, KERB, 0.5, SHADE, offset=0.25)
    kit.wall(path, KERB, RAIL, 0.12, IRON, offset=0.06)
    for x, y in posts:
        kit.box(x - 0.24, y - 0.24, 0.0, x + 0.24, y + 0.24, POST, SHADE)


def fence(points):
    posts = []
    for a, b in zip(points, points[1:] + points[:1]):
        n = max(1, round(math.dist(a, b) / POST_PITCH))
        posts += [(a[0] + (b[0] - a[0]) * i / n, a[1] + (b[1] - a[1]) * i / n) for i in range(n)]
    enclosure(kit.Loop(points), points, posts)


def ring_fence(centre, r):
    path = kit.Polygon(r, 18, x=centre[0], y=centre[1])
    corners = kit.trace(path)
    enclosure(path, corners, corners[::2])


# Thutmose III's obelisk on Theodosius' pedestal: the stepped base, the relief block, the four bronze cubes, the granite shaft.
def theodosius():
    kit.prism(square(2.3), 0.0, 0.5, MARBLE)
    kit.prism(square(2.0), 0.5, 2.4, MARBLE)
    kit.prism(square(1.85), 2.4, 2.7, MARBLE)
    kit.prism(square(1.55), 2.95, 4.9, SHADE)
    kit.prism(square(1.65), 2.7, 2.95, MARBLE)
    kit.prism(square(1.65), 4.9, 5.2, MARBLE)
    for sx in (-1, 1):
        for sy in (-1, 1):
            x0, x1 = sorted((sx * 1.65, sx * 1.25))
            y0, y1 = sorted((sy * 1.65, sy * 1.25))
            kit.box(x0, y0, 2.95, x1, y1, 4.9, MARBLE)
    kit.prism(square(1.8), 5.2, 5.5, MARBLE)
    for sx in (-1, 1):
        for sy in (-1, 1):
            kit.box(sx * 1.0 - 0.27, sy * 1.0 - 0.27, 5.5, sx * 1.0 + 0.27, sy * 1.0 + 0.27, 6.0, IRON)
    kit.loft([(6.0, square(1.25)), (23.6, square(0.875))], GRANITE, smooth=False)
    kit.needle(0.0, 0.0, 23.6, 25.6, 0.875 * math.sqrt(2), GRANITE, sides=4)


# Constantine's rough-stone obelisk on its marble base, one string course near the top, a stubby point.
def walled():
    kit.prism(square(2.45), 0.0, 0.4, MARBLE)
    kit.prism(square(2.2), 0.4, 2.2, MARBLE)
    kit.prism(square(2.3), 2.2, 2.5, MARBLE)

    def half(z):
        return 1.8 + (1.2 - 1.8) * (z - 2.5) / (30.8 - 2.5)

    kit.loft([(2.5, square(half(2.5))), (25.6, square(half(25.6)))], MASONRY, smooth=False)
    kit.loft([(25.6, square(half(25.6) + 0.12)), (26.0, square(half(26.0) + 0.12))], MASONRY, cap=MASONRY, smooth=False)
    kit.loft([(26.0, square(half(26.0))), (30.8, square(half(30.8)))], MASONRY, smooth=False)
    kit.needle(0.0, 0.0, 30.8, 32.0, half(30.8) * math.sqrt(2), MASONRY, sides=4)


# The three bronze serpents twisted round each other on a stone block, broken off below the heads.
def serpent():
    base, top = 0.45, 5.45
    kit.box(-0.75, -0.75, 0.0, 0.75, 0.75, base, SHADE)
    kit.cylinder(0.24, base - 0.1, top - 0.15, VERDIGRIS, segments=10)
    turns = 29 / 3
    steps = round(turns * 10)
    for k in range(3):
        points, radii = [], []
        for i in range(steps + 1):
            f = i / steps
            a = 2 * math.pi * (turns * f + k / 3)
            spread = 0.21 + 0.05 * (1 - f) + 0.12 * max(0.0, (f - 0.95) / 0.05)
            points.append((spread * math.cos(a), spread * math.sin(a), base - 0.05 + (top - base) * f))
            radii.append(0.2 + 0.03 * (1 - f))
        kit.tube(points, radii, VERDIGRIS, segments=6, cap=True)


FACES = [k * 45.0 for k in range(8)]
DOOR = 180.0
PODIUM, BASIN = 2.5, 0.85
COLUMN_R, COLUMN_AT = 0.32, 3.62
CAPITAL, CROWN, CORNICE = 5.35, 7.4, 8.3
DOME = [(4.0, 8.3), (3.85, 8.55), (3.75, 9.25), (3.5, 9.7), (3.05, 10.1), (2.4, 10.45), (1.6, 10.7), (0.8, 10.84), (0.0, 10.88)]


def face_frame(bearing, apothem):
    t = math.radians(bearing)
    return kit.frame(apothem * math.sin(t), apothem * math.cos(t), turn=bearing)


def canopy_body():
    kit.prism(octagon(3.95), CAPITAL, CORNICE - 0.35, MARBLE)


def canopy_cuts():
    kit.prism(octagon(3.3), CAPITAL - 0.1, CROWN + 0.2, MARBLE)
    points = octagon(3.95)
    for a, b in zip(points, points[1:] + points[:1]):
        with kit.side(a, b) as length:
            width = length - 2 * COLUMN_R - 0.3
            kit.hole(kit.opening(width, CAPITAL - 0.2, CROWN - width / 2, CROWN, u=length / 2, steps=6), 1.2, MARBLE, MARBLE)


# The Kaiser's fountain: the octagonal marble basin-house with seven basins and a bronze door, eight dark porphyry columns, stilted arches and the verdigris dome.
def fountain():
    kit.prism(octagon(4.45), 0.0, 0.2, SHADE)
    kit.prism(octagon(4.0), 0.2, PODIUM - 0.3, MARBLE)
    kit.prism(octagon(4.15), PODIUM - 0.3, PODIUM, MARBLE)
    for bearing in FACES:
        with face_frame(bearing, 4.0):
            if bearing == DOOR:
                kit.box(-0.55, -0.05, 0.2, 0.55, 0.06, 1.95, IRON)
                continue
            half = [(0.8 * math.cos(math.pi * i / 8), -0.1 + 0.6 * math.sin(math.pi * i / 8)) for i in range(9)]
            kit.prism(half, 0.2, BASIN, MARBLE)
            kit.box(-0.28, -0.05, 1.25, 0.28, 0.1, 1.8, IRON)
    kit.lathe([(1.3, PODIUM), (1.35, 3.1), (1.1, 3.55), (0.75, 3.8), (0.4, 3.85), (0.4, 3.95), (0.0, 3.95)], SHADE, segments=24)
    for bearing in FACES:
        t = math.radians(bearing + 22.5)
        x, y = COLUMN_AT / OCT * math.sin(t), COLUMN_AT / OCT * math.cos(t)
        kit.cylinder(COLUMN_R + 0.1, PODIUM, PODIUM + 0.3, VERDIGRIS, x, y, segments=12)
        kit.cylinder(COLUMN_R, PODIUM + 0.3, CAPITAL - 0.45, IRON, x, y, segments=12)
        kit.cylinder(COLUMN_R, CAPITAL - 0.45, CAPITAL - 0.1, VERDIGRIS, x, y, segments=12, top=COLUMN_R + 0.14)
        kit.box(x - 0.48, y - 0.48, CAPITAL - 0.1, x + 0.48, y + 0.48, CAPITAL, VERDIGRIS)
    kit.carve(canopy_body, canopy_cuts)
    kit.prism(octagon(4.2), CORNICE - 0.35, CORNICE, MARBLE)
    with kit.frame(turn=22.5):
        kit.lathe([(r / OCT, z) for r, z in DOME], VERDIGRIS, segments=8, smooth=False)
        kit.lathe([(0.35, DOME[-1][1]), (0.35, 11.15), (0.3, 11.25), (0.32, 11.5), (0.12, 11.7), (0.1, 11.85), (0.0, 12.1)], VERDIGRIS, segments=8)


with kit.frame(*SERPENT):
    serpent()
ring_fence(*SERPENT_FENCE)
fence(THEODOSIUS_FENCE)
with kit.frame(*THEODOSIUS):
    theodosius()
fence(WALLED_FENCE)
with kit.frame(*WALLED):
    walled()
with kit.frame(*FOUNTAIN):
    fountain()

kit.finish("hippodrome_obelisks", cell=2.0)
