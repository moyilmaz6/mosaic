import math

import kit

STONE, SHADE, BRONZE = "marble", "marble_shade", "bronze"

HALF_W, HALF_D = 11.5, 5.2
BASE = 0.5
PEDESTAL = 3.4
CAPITAL = 14.5
ABACUS = 15.85
ARCHITRAVE = 16.2
FRIEZE = (17.1, 18.3)
CORNICE = 19.4
ATTIC_CORNICE = 23.1
ATTIC_TOP = 23.7
PLINTH = 24.4
CROWN = 25.0

CENTRE_W, CENTRE_H = 6.6, 14.1
SIDE_X, SIDE_W, SIDE_H = 7.9, 3.3, 8.1
COLUMNS = (4.85, 10.55)
COLUMN_Y = HALF_D + 1.1
END_X, END_Y = HALF_W + 0.75, 4.2
COLUMN_R = 0.72
BREAK = 0.95

FORWARD = (COLUMNS[0] - BREAK, COLUMNS[1] + BREAK, COLUMN_Y + BREAK)
END_FORWARD = (END_X + BREAK, END_Y + BREAK)
INSCRIPTION = (3.6, 20.0, 22.7)
GODS_X, GODS_Y = 7.7, HALF_D + 0.95
RIDERS = (9.6, 3.7)


def rect(x0, z0, x1, z1):
    return [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]


def arch_outline(x, w, z0, top, segments=16):
    spring = top - w / 2
    head = [(x + w / 2 * math.cos(math.pi * i / segments), spring + w / 2 * math.sin(math.pi * i / segments)) for i in range(segments + 1)]
    return [(x - w / 2, z0), (x + w / 2, z0)] + head


def block(x0, y0, z0, x1, y1, z1, colour=STONE, top=None):
    kit.box(min(x0, x1), min(y0, y1), z0, max(x0, x1), max(y0, y1), z1, colour, top=top)


def mirrored(x, y):
    return [(sx * x, sy * y, sx, sy) for sx in (1, -1) for sy in (1, -1)]


# A recess `depth` into a wall at `face` (both signs), of an elevation outline (across, z); long faces look along y, ends along x.
def sunk(points, face, depth, back=SHADE, end=False):
    for s in (1, -1):
        with kit.frame(turn=90 if end else 0):
            kit.prism(points, s * (face - depth), s * (face + 0.6), SHADE, axis="y", base=back)


def pedestal(x, y, sx, sy, end):
    if end:
        wall = sx * (HALF_W - 0.1)
        block(wall, y - 0.95, 0.0, x + sx * 0.9, y + 0.95, 0.45)
        block(wall, y - 0.85, 0.45, x + sx * 0.8, y + 0.85, 3.0)
        block(wall, y - 0.95, 3.0, x + sx * 0.9, y + 0.95, PEDESTAL)
    else:
        wall = sy * (HALF_D - 0.1)
        block(x - 0.95, wall, 0.0, x + 0.95, y + sy * 0.9, 0.45)
        block(x - 0.85, wall, 0.45, x + 0.85, y + sy * 0.8, 3.0)
        block(x - 0.95, wall, 3.0, x + 0.95, y + sy * 0.9, PEDESTAL)


def body():
    block(-HALF_W - 0.25, -HALF_D - 0.25, 0.0, HALF_W + 0.25, HALF_D + 0.25, BASE)
    block(-HALF_W, -HALF_D, 0.0, HALF_W, HALF_D, CORNICE)
    block(-HALF_W - 0.5, -HALF_D - 0.5, FRIEZE[1], HALF_W + 0.5, HALF_D + 0.5, CORNICE)
    x0, x1, y1 = FORWARD
    for sx in (1, -1):
        for sy in (1, -1):
            block(sx * x0, sy * (HALF_D - 0.1), ARCHITRAVE, sx * x1, sy * y1, FRIEZE[1] + 0.05)
            block(sx * (x0 - 0.4), sy * (HALF_D - 0.1), FRIEZE[1], sx * (x1 + 0.4), sy * (y1 + 0.4), CORNICE)
        ex, ey = END_FORWARD
        block(sx * (HALF_W - 0.1), -ey, ARCHITRAVE, sx * ex, ey, FRIEZE[1] + 0.05)
        block(sx * (HALF_W - 0.1), -ey - 0.4, FRIEZE[1], sx * (ex + 0.4), ey + 0.4, CORNICE)
    block(-HALF_W, -HALF_D, CORNICE - 0.1, HALF_W, HALF_D, ATTIC_CORNICE + 0.1)
    for x, y, sx, sy in mirrored(COLUMNS[1], HALF_D):
        block(x - 1.0, sy * (HALF_D - 0.1), CORNICE - 0.1, x + 1.0, y + sy * 0.5, ATTIC_CORNICE + 0.1)
    block(-HALF_W - 0.45, -HALF_D - 0.75, ATTIC_CORNICE, HALF_W + 0.45, HALF_D + 0.75, ATTIC_TOP)
    block(-HALF_W + 0.5, -HALF_D + 0.5, ATTIC_TOP - 0.1, HALF_W - 0.5, HALF_D - 0.5, PLINTH)
    for c in COLUMNS:
        for x, y, sx, sy in mirrored(c, COLUMN_Y):
            pedestal(x, y, sx, sy, end=False)
    for x, y, sx, sy in mirrored(END_X, END_Y):
        pedestal(x, y, sx, sy, end=True)


def cuts():
    for x, w, h in ((0.0, CENTRE_W, CENTRE_H), (-SIDE_X, SIDE_W, SIDE_H), (SIDE_X, SIDE_W, SIDE_H)):
        kit.prism(arch_outline(x, w, -1.0, h), -HALF_D - 3.0, HALF_D + 3.0, SHADE, axis="y")
    x0, x1, y1 = FORWARD
    for s in (1, -1):
        sunk(rect(s * (SIDE_X - 1.8), 10.8, s * (SIDE_X + 1.8), 13.6), HALF_D, 0.35)
        sunk(rect(s * (SIDE_X - 1.6), 9.2, s * (SIDE_X + 1.6), 10.3), HALF_D, 0.2)
        sunk(rect(s * (x0 + 0.3), FRIEZE[0], s * (x1 - 0.3), FRIEZE[1] - 0.05), y1, 0.2)
        for c in COLUMNS:
            sunk(rect(s * c - 0.55, 0.8, s * c + 0.55, 2.7), COLUMN_Y + 0.8, 0.15)
        sunk(rect(s * END_Y - 0.55, 0.8, s * END_Y + 0.55, 2.7), END_X + 0.8, 0.15, end=True)
    sunk(rect(-x0 + 0.3, FRIEZE[0], x0 - 0.3, FRIEZE[1] - 0.05), HALF_D, 0.2)
    w, z0, z1 = INSCRIPTION
    sunk(rect(-w, z0, w, z1), HALF_D, 0.4)
    ey = END_FORWARD[1]
    sunk(rect(-ey + 0.3, FRIEZE[0], ey - 0.3, FRIEZE[1] - 0.05), END_FORWARD[0], 0.2, end=True)
    sunk(rect(-1.9, 10.6, 1.9, 14.0), HALF_W, 0.35, end=True)
    sunk(rect(-2.8, 9.3, 2.8, 10.2), HALF_W, 0.2, end=True)


def archivolts(band=0.6, proud=0.3, segments=16):
    for x, w, h in ((0.0, CENTRE_W, CENTRE_H), (-SIDE_X, SIDE_W, SIDE_H), (SIDE_X, SIDE_W, SIDE_H)):
        spring, r = h - w / 2, w / 2
        angles = [math.pi * i / segments for i in range(segments + 1)]
        ring = [(x + (r + band) * math.cos(a), spring + (r + band) * math.sin(a)) for a in angles]
        ring += [(x + r * math.cos(a), spring + r * math.sin(a)) for a in reversed(angles)]
        for s in (1, -1):
            kit.prism(ring, s * (HALF_D - 0.05), s * (HALF_D + proud), STONE, axis="y")
    for s in (1, -1):
        block(-0.45, s * (HALF_D - 0.05), CENTRE_H - 0.5, 0.45, s * (HALF_D + 0.5), CENTRE_H + 0.8)


def column(x, y):
    kit.box(x - 0.82, y - 0.82, PEDESTAL, x + 0.82, y + 0.82, PEDESTAL + 0.2, STONE)
    kit.lathe([(0.82, PEDESTAL + 0.2), (0.74, PEDESTAL + 0.45)], STONE, x, y, segments=16)
    kit.cylinder(COLUMN_R, PEDESTAL + 0.45, CAPITAL, STONE, x, y, segments=16, top=0.86 * COLUMN_R)
    kit.lathe([(0.86 * COLUMN_R, CAPITAL), (0.74, CAPITAL + 0.7), (0.95, ABACUS)], STONE, x, y, segments=16)
    kit.box(x - BREAK, y - BREAK, ABACUS, x + BREAK, y + BREAK, ARCHITRAVE + 0.05, STONE)


def limb(points, radii, colour=BRONZE, segments=6, cap=False):
    kit.tube(points, radii, colour, segments=segments, cap=cap)


# A horse on its hind hooves at z = 0, facing +y, `scale` x life size, reared `rear` degrees; `lift` raises the right foreleg, "both" both.
def horse(scale, lift=False, rear=0.0):
    a = math.radians(rear)

    def at(x, y, z):
        y0 = -0.65
        return (scale * x, scale * (y0 + (y - y0) * math.cos(a) - z * math.sin(a)), scale * ((y - y0) * math.sin(a) + z * math.cos(a)))

    def part(points, radii, segments=6, cap=False):
        limb([at(*p) for p in points], [scale * r for r in radii], segments=segments, cap=cap)

    part(
        [(0, -0.98, 1.28), (0, -0.85, 1.3), (0, -0.55, 1.33), (0, 0.0, 1.26), (0, 0.5, 1.33), (0, 0.8, 1.43), (0, 0.93, 1.5)],
        [0.0, 0.27, 0.38, 0.39, 0.37, 0.27, 0.0],
        segments=10,
    )
    part([(0, 0.55, 1.3), (0, 0.72, 1.48), (0, 0.9, 1.85), (0, 1.0, 2.1), (0, 1.04, 2.23)], [0.0, 0.28, 0.2, 0.16, 0.0], segments=8)
    part([(0, 0.96, 2.24), (0, 1.04, 2.17), (0, 1.24, 1.96), (0, 1.41, 1.78), (0, 1.47, 1.72)], [0.0, 0.16, 0.13, 0.09, 0.0], segments=8)
    part([(0, 0.99, 2.12), (0, 0.98, 2.38)], [0.08, 0.0], segments=4)
    for sx in (1, -1):
        if lift == "both" or (lift and sx == 1):
            part([(sx * 0.17, 0.6, 1.25), (sx * 0.17, 0.64, 1.05), (sx * 0.17, 0.98, 0.82), (sx * 0.17, 0.88, 0.46)], [0.0, 0.13, 0.09, 0.08], cap=True)
        else:
            part([(sx * 0.17, 0.6, 1.25), (sx * 0.17, 0.63, 1.05), (sx * 0.17, 0.66, 0.55), (sx * 0.17, 0.63, 0.0)], [0.0, 0.13, 0.09, 0.08], cap=True)
        part([(sx * 0.17, -0.6, 1.3), (sx * 0.17, -0.55, 1.02), (sx * 0.17, -0.73, 0.58), (sx * 0.17, -0.63, 0.0)], [0.0, 0.17, 0.1, 0.08], cap=True)
    part([(0, -0.86, 1.36), (0, -1.0, 1.3), (0, -1.1, 1.0), (0, -1.07, 0.62)], [0.0, 0.11, 0.09, 0.0])
    return at(0.0, -0.1, 1.55)


# A figure from the hips up seated astride at (0, y, z), facing +y, holding a wreath high in its right hand.
def rider(y, z):
    profile = [(0.36, 0.0), (0.3, 0.38), (0.35, 0.82), (0.3, 1.04), (0.13, 1.14), (0.18, 1.3), (0.16, 1.48), (0.0, 1.58)]
    kit.lathe([(r, z + h) for r, h in profile], BRONZE, 0.0, y, segments=10, squash=0.75)
    for sx in (1, -1):
        limb([(sx * 0.15, y, z + 0.25), (sx * 0.32, y + 0.15, z + 0.05), (sx * 0.48, y + 0.3, z - 0.38), (sx * 0.45, y + 0.15, z - 0.98)], [0.0, 0.15, 0.12, 0.0])
    limb([(0.22, y, z + 0.92), (0.44, y + 0.15, z + 1.5), (0.46, y + 0.2, z + 2.1)], [0.0, 0.09, 0.0])
    kit.lathe([(0.0, z + 1.98), (0.26, z + 2.06), (0.0, z + 2.14)], BRONZE, 0.46, y + 0.2, segments=8)


TEAM = [(0.6, 0.0, 10.0), (1.75, 9.0, 0.0), (2.85, 20.0, 18.0)]


def sestiga():
    block(-3.5, -1.0, PLINTH, 3.5, 3.9, CROWN)
    for x, splay, rear in TEAM:
        for sx in (1, -1):
            with kit.frame(sx * x, 2.3, CROWN, turn=sx * splay, mirror=sx < 0):
                horse(1.5, lift=rear > 0, rear=rear)
    with kit.frame(0.0, -0.15, CROWN):
        limb([(0.0, 0.55, 1.0), (0.0, 1.0, 1.0), (0.0, 2.6, 1.4), (0.0, 3.4, 1.6)], [0.0, 0.09, 0.08, 0.0])
        for sx in (1, -1):
            kit.prism(
                [(0.85 * math.cos(2 * math.pi * k / 16), 0.85 + 0.85 * math.sin(2 * math.pi * k / 16)) for k in range(16)],
                sx * 0.85,
                sx * 1.0,
                BRONZE,
                axis="x",
            )
        kit.prism([(-0.65, 0.6), (0.6, 0.6), (0.78, 1.8), (0.38, 1.85), (0.1, 1.25), (-0.65, 1.25)], -0.8, 0.8, BRONZE, axis="x")
        kit.statue(0.0, -0.05, 0.6, 3.6, BRONZE, squash=0.75, width=1.1, segments=12)
        limb([(0.32, -0.05, 3.4), (0.64, 0.15, 4.5), (0.74, 0.3, 5.6)], [0.0, 0.13, 0.0])
        kit.lathe([(0.0, 5.4), (0.34, 5.66), (0.0, 5.96)], BRONZE, 0.74, 0.3, segments=8)


def riders():
    x, y = RIDERS
    for sx in (1, -1):
        for sy in (1, -1):
            block(sx * (x - 1.3), sy * (y - 0.75), PLINTH, sx * (x + 1.3), sy * (y + 0.75), CROWN)
            with kit.frame(sx * (x - 0.3), sy * y, CROWN, turn=90.0 * sx):
                _, back_y, back_z = horse(1.4, lift="both", rear=22.0)
                rider(back_y, back_z)


# A river god reclining on a plinth before the attic, its head toward the centre, its legs out along +x.
def river_god():
    block(-1.9, -0.6, 0.0, 1.9, 0.75, 0.45)
    with kit.frame(z=0.45):
        limb([(1.95, 0.15, 0.2), (1.75, 0.15, 0.24), (0.9, 0.1, 0.33), (0.15, 0.0, 0.42)], [0.0, 0.2, 0.28, 0.4], STONE, segments=8)
        limb([(0.35, 0.0, 0.4), (0.15, 0.0, 0.45), (-0.5, -0.12, 0.9), (-0.85, -0.18, 1.35), (-0.92, -0.18, 1.5)], [0.0, 0.42, 0.42, 0.3, 0.0], STONE, segments=8)
        kit.blob(0.2, 0.24, STONE, -0.97, -0.15, 1.72, segments=8)
        limb([(-0.75, -0.05, 1.25), (-1.2, 0.05, 0.75), (-1.3, 0.1, 0.45)], [0.0, 0.12, 0.0], STONE)
        kit.lathe([(0.2, 0.0), (0.38, 0.25), (0.32, 0.6), (0.18, 0.72), (0.0, 0.72)], STONE, -1.45, 0.05, segments=10)


kit.carve(body, cuts)
archivolts()
for c in COLUMNS:
    for x, y, _, _ in mirrored(c, COLUMN_Y):
        column(x, y)
for x, y, _, _ in mirrored(END_X, END_Y):
    column(x, y)
for x, y, sx, sy in mirrored(GODS_X, GODS_Y):
    with kit.frame(x, y, CORNICE, turn=0.0 if sy > 0 else 180.0, mirror=sx * sy < 0):
        river_god()
sestiga()
riders()

kit.finish("arco_della_pace", cell=1.0)
