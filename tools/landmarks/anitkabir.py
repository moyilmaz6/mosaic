import math

import kit

STONE, SHADE, DARK, ROOF, BRONZE, FLAG, WHITE = "honey", "honey_shade", "void", "lead", "bronze_dark", "girder_red", "travertine"

P = 0.10
RISER = 8.0 / 42
MID, LANDING, FLOOR = P + 22 * RISER, P + 33 * RISER, P + 42 * RISER
PIER_TOP = FLOOR + 17.3
TOP = PIER_TOP + 4.9

HX, HY = 25.65, 30.95
PIER, CORNER = 1.8, 2.67
FRONT = (3.30, 8.46, 13.56, 18.75)
SIDE_BAY = (2 * (HY - CORNER) - 12 * PIER) / 13
SIDE = [HY - CORNER - SIDE_BAY - PIER / 2 - k * (SIDE_BAY + PIER) for k in range(12)]
BLADE_FRONT, BLADE_SIDE = 4.1, 4.8
CELLA_X, CELLA_Y0, CELLA_Y1 = 17.8, -21.1, 23.9
PORCH_X, PORCH_BACK = 7.3, -16.3
RISERS = (6.5, 4.6, 2.9)
BASE = 9.5
CENTRE_STAIR = 9.5

FOOT, MID_FRONT, MID_BACK, LANDING_FRONT = -64.9, -54.6, -52.3, -45.2
SPLAY = 28.3
ARM, HEAD, HEAD_BACK = 17.15, -53.4, -44.1

EDGE, FACE, OUTER = 41.0, 42.5, 55.2
TOWER_IN, TOWER_OUT = 42.2, 55.5
FL = P + 0.54
OPEN, CORNICE = FL + 5.1, FL + 7.2
GALLERY = 5.0
DEPTH = OUTER - FACE
Y0 = -114.75
HEAD_TOWER = (-54.6, -42.6)
FAR_TOWER = (-188.7, -176.7)
FAR_FRONT, FAR_BACK = -177.0, -187.9
FLOOR_FAR = -175.5
EXIT = (-129.6, -99.9)
ROAD = (-127.95, -101.55)
FLAGPOLE = (45.5, -114.95)


def plaza_steps(length, back, top=FL):
    kit.prism(
        [(-1.5, 0.0), (-1.5, P + 0.18), (-1.0, P + 0.18), (-1.0, P + 0.36), (-0.5, P + 0.36), (-0.5, top), (back, top), (back, 0.0)],
        0.0,
        length,
        WHITE,
        axis="x",
    )


def piers(length, count, v0, v1, width=1.1):
    for k in range(1, count):
        u = length * k / count
        kit.box(u - width / 2, v0, FL, u + width / 2, v1, OPEN, STONE)


def eaves(length, v0, v1, rise):
    kit.prism([(0.0, v0), (length, v0), (length, v1), (0.0, v1)], OPEN, CORNICE - 0.35, STONE, base=SHADE)
    kit.box(0.0, v0 - 0.3, CORNICE - 0.35, length, v1 + 0.3, CORNICE, STONE)
    kit.hip(0.0, length, v0 - 0.3, v1 + 0.3, CORNICE, rise, ROOF)


# A portico range in its own frame: u along it from 0 to length, its colonnade front at v = 0, the plaza at v < 0.
def portico(length, count):
    plaza_steps(length, DEPTH)
    piers(length, count, 0.0, 1.1)
    kit.openings(kit.Line((length, GALLERY), (0.0, GALLERY)), count, FL, OPEN, 1.5, FL, FL + 3.3, SHADE, DARK, depth=0.3, back=0.3)
    kit.openings(kit.Line((0.0, DEPTH), (length, DEPTH)), count, FL, OPEN, 1.3, FL + 2.2, FL + 4.2, STONE, DARK, depth=0.3, back=0.3)
    kit.box(0.0, GALLERY + 0.6, FL, length, DEPTH - 0.6, OPEN, STONE)
    eaves(length, 0.0, DEPTH, 1.2)


def door(a, b):
    with kit.side(a, b) as length:
        outline = kit.opening(2.2, FL, FL + 4.0, FL + 4.0, u=length / 2)
        kit.prism(outline, 0.0, 0.08, BRONZE, axis="y")
        kit.surround(outline, 0.35, 0.2, WHITE)
        kit.prism(kit.opening(2.9, FL + 4.35, FL + 4.35, FL + 5.8, u=length / 2), 0.0, 0.2, WHITE, axis="y")


def spear(x, y, z):
    kit.lathe([(0.22, z), (0.22, z + 0.5), (0.5, z + 0.75), (0.42, z + 1.3), (0.0, z + 2.3)], BRONZE, x, y, segments=8, smooth=False)


def tower(x0, x1, y0, y1):
    kit.box(x0, y0, 0.0, x1, y1, CORNICE - 0.35, STONE)
    kit.box(x0 - 0.3, y0 - 0.3, CORNICE - 0.35, x1 + 0.3, y1 + 0.3, CORNICE, STONE)
    kit.box(x0 - 0.1, y0 - 0.1, CORNICE - 1.0, x1 + 0.1, y1 + 0.1, CORNICE - 0.35, WHITE)
    rise = 1.2
    kit.hip(x0 - 0.3, x1 + 0.3, y0 - 0.3, y1 + 0.3, CORNICE, rise, ROOF)
    spear((x0 + x1) / 2, (y0 + y1) / 2, CORNICE + rise - 0.1)


def bowl(x, y, z):
    kit.box(x - 0.22, y - 0.22, z, x + 0.22, y + 0.22, z + 0.8, BRONZE)
    kit.lathe([(0.2, z + 0.8), (0.55, z + 1.05), (0.75, z + 1.3), (0.0, z + 1.3)], BRONZE, x, y, segments=10, smooth=False)


def head():
    steps = [(HEAD - 1.5, 0.0), (HEAD - 1.5, P + 0.18), (HEAD - 1.0, P + 0.18), (HEAD - 1.0, P + 0.36), (HEAD - 0.5, P + 0.36), (HEAD - 0.5, FL), (HEAD, FL), (HEAD, 0.0)]
    kit.prism(steps, ARM, TOWER_IN, WHITE, axis="x")
    kit.box(ARM, HEAD, 0.0, TOWER_IN, HEAD_BACK, LANDING, STONE)
    with kit.side((TOWER_IN, HEAD), (ARM, HEAD)) as length:
        kit.relief(0.6, length - 0.6, FL + 0.5, LANDING - 0.8, 0.2, STONE)
    span = (TOWER_IN - ARM) / 5
    for k in range(5):
        bowl(ARM + span * (k + 0.5), HEAD + 0.6, LANDING)


def side(gap, outward_steps):
    tower(TOWER_IN, TOWER_OUT, *HEAD_TOWER)
    door((TOWER_OUT, HEAD_TOWER[0]), (TOWER_IN, HEAD_TOWER[0]))
    tower(TOWER_IN, TOWER_OUT, *FAR_TOWER)
    door((TOWER_IN, FAR_TOWER[1]), (TOWER_OUT, FAR_TOWER[1]))
    near_y, far_y = gap[1] + 12.0, gap[0] - 12.0
    tower(TOWER_IN, TOWER_OUT, gap[1], near_y)
    door((TOWER_IN, gap[1]), (TOWER_IN, near_y))
    tower(TOWER_IN, TOWER_OUT, far_y, gap[0])
    door((TOWER_IN, far_y), (TOWER_IN, gap[0]))
    with kit.frame(FACE, near_y, turn=90.0):
        plaza_steps(near_y - gap[1], TOWER_IN - FACE)
    with kit.frame(FACE, gap[0], turn=90.0):
        plaza_steps(gap[0] - far_y, TOWER_IN - FACE)
    with kit.frame(FACE, HEAD_TOWER[0], turn=90.0):
        portico(HEAD_TOWER[0] - near_y, 11)
    with kit.frame(FACE, far_y, turn=90.0):
        portico(far_y - FAR_TOWER[1], 11)
    with kit.frame(FACE, gap[1], turn=90.0):
        length = gap[1] - gap[0]
        plaza_steps(length, TOWER_OUT - FACE)
        if outward_steps:
            back = TOWER_OUT - FACE
            kit.prism(
                [(back, 0.0), (back, FL), (back + 0.5, FL), (back + 0.5, FL - 0.18), (back + 1.0, FL - 0.18), (back + 1.0, FL - 0.36), (back + 1.5, FL - 0.36), (back + 1.5, 0.0)],
                0.0,
                length,
                WHITE,
                axis="x",
            )
    head()


def flagpole():
    x, y = FLAGPOLE
    kit.box(x - 1.5, y - 2.15, FL, x + 1.5, y + 2.15, FL + 0.8, STONE)
    kit.box(x - 1.0, y - 1.3, FL + 0.8, x + 1.0, y + 1.3, FL + 1.4, STONE)
    base, top = FL + 1.4, FL + 1.4 + 29.53
    kit.cylinder(0.36, base, top, WHITE, x, y, segments=8, top=0.2)
    kit.lathe([(0.0, top), (0.3, top + 0.05), (0.42, top + 0.35), (0.3, top + 0.65), (0.0, top + 0.7)], BRONZE, x, y, segments=8)
    with kit.frame(x, y, turn=45.0):
        flag(0.3, 0.0, top - 0.5)


def arc(cx, r, a0, a1, steps):
    return [(cx + r * math.cos(math.radians(a0 + (a1 - a0) * k / steps)), r * math.sin(math.radians(a0 + (a1 - a0) * k / steps))) for k in range(steps + 1)]


# The Turkish flag to its legal proportions (hoist g), flying toward +x from (x0, y), its top edge at z.
def flag(x0, y, z):
    g = 4.7
    zc = z - g / 2
    kit.box(x0, y - 0.06, z - g, x0 + 1.5 * g, y + 0.06, z, FLAG)
    outer, inner = (0.5 * g, 0.25 * g), (0.5625 * g, 0.2 * g)
    tip = (outer[1] ** 2 - inner[1] ** 2 + inner[0] ** 2 - outer[0] ** 2) / (2 * (inner[0] - outer[0]))
    a_out = math.degrees(math.acos((tip - outer[0]) / outer[1]))
    a_in = math.degrees(math.acos((tip - inner[0]) / inner[1]))
    crescent = arc(outer[0], outer[1], a_out, 360 - a_out, 20) + arc(inner[0], inner[1], 360 - a_in, a_in, 16)[1:-1]
    star_x = 0.5625 * g + g / 3 + g / 8
    radii = [g / 8 if k % 2 == 0 else g / 8 * 0.382 for k in range(10)]
    star = [(star_x + r * math.cos(math.radians(180 + 36 * k)), r * math.sin(math.radians(180 + 36 * k))) for k, r in enumerate(radii)]
    for shape in (crescent, star):
        kit.prism([(x0 + u, zc + v) for u, v in shape], y - 0.09, y + 0.09, WHITE, axis="y")


def far_colonnade():
    length = 2 * TOWER_IN
    depth = FAR_FRONT - FAR_BACK
    with kit.frame(TOWER_IN, FAR_FRONT, turn=180.0):
        plaza_steps(length, depth)
        piers(length, 25, 0.0, 1.1)
        piers(length, 25, depth - 1.1, depth)
        eaves(length, 0.0, depth, 1.2)
        u, v = length / 2, 3.4
        kit.box(u - 1.4, v - 1.9, FL, u + 1.4, v + 1.9, FL + 0.35, STONE)
        kit.prism([(u - 1.0, v - 1.5), (u + 1.0, v - 1.5), (u + 1.0, v + 1.5), (u - 1.0, v + 1.5)], FL + 0.35, FL + 1.35, DARK)
        kit.prism([(u - 1.0, FL + 1.35), (u + 1.0, FL + 1.35), (u, FL + 2.0)], v - 1.5, v + 1.5, DARK, axis="y")


def plaza():
    kit.box(-EDGE, FLOOR_FAR, 0.0, EDGE, HEAD - 1.5, P, WHITE)
    cols, rows = 9, 15
    x0, x1, y0, y1 = -24.3, 24.3, -162.3, -81.5
    band, z = 0.5, P + 0.03
    w, h = (x1 - x0) / cols, (y1 - y0) / rows
    xs = [x0 + i * w for i in range(cols + 1)]
    for x in xs:
        kit.box(x - band / 2, y0 - band / 2, P, x + band / 2, y1 + band / 2, z, SHADE)
    for j in range(rows + 1):
        y = y0 + j * h
        for a, b in zip(xs, xs[1:]):
            kit.box(a + band / 2, y - band / 2, P, b - band / 2, y + band / 2, z, SHADE)
    r = 1.5
    for i in range(cols):
        for j in range(rows):
            cx, cy = x0 + (i + 0.5) * w, y0 + (j + 0.5) * h
            kit.prism([(cx, cy - r), (cx + r, cy), (cx, cy + r), (cx - r, cy)], P, z, SHADE)


def stair():
    run = (MID_FRONT - FOOT) / 22
    for k in range(22):
        w = SPLAY - (SPLAY - HX) * min(k, 10) / 10
        y = FOOT + k * run
        kit.box(-w, y, 0.0, w, y + run, P + (k + 1) * RISER, STONE)
    kit.box(-HX, MID_FRONT, 0.0, HX, MID_BACK, MID, STONE)
    kit.box(-3.6, -56.5, 0.0, 3.6, MID_FRONT, MID + 0.15, WHITE)
    for x0, x1, y0, y1 in ((-3.6, 3.6, -56.5, -56.1), (-3.6, -3.2, -56.5, MID_FRONT), (3.2, 3.6, -56.5, MID_FRONT)):
        kit.box(x0, y0, MID + 0.15, x1, y1, MID + 1.05, WHITE)
    run = (LANDING_FRONT - MID_BACK) / 11
    for k in range(11):
        y = MID_BACK + k * run
        kit.box(-ARM - 0.3, y, 0.0, ARM + 0.3, y + run, MID + (k + 1) * RISER, STONE)


def base():
    kit.box(-HX - BASE, LANDING_FRONT, 0.0, HX + BASE, HY + BASE, LANDING, STONE)
    notch = HY + 2.0
    for k, out in enumerate(RISERS):
        x, y = HX + out, HY + out
        z0 = LANDING + k * (FLOOR - LANDING) / 3
        points = [(-x, -y), (-CENTRE_STAIR, -y), (-CENTRE_STAIR, -notch), (CENTRE_STAIR, -notch), (CENTRE_STAIR, -y), (x, -y), (x, y), (-x, y)]
        kit.prism(points, z0, z0 + (FLOOR - LANDING) / 3, STONE)
    front = -HY - RISERS[0]
    run = (-notch - front) / 9
    for k in range(9):
        y = front + k * run
        kit.box(-CENTRE_STAIR, y, LANDING, CENTRE_STAIR, y + run, LANDING + (k + 1) * RISER, STONE)


def hall():
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = sx * HX, sy * HY
            kit.box(min(x, x - sx * CORNER), min(y, y - sy * CORNER), FLOOR, max(x, x - sx * CORNER), max(y, y - sy * CORNER), PIER_TOP, STONE)
        for x in FRONT:
            for y0, y1 in ((-HY, -HY + BLADE_FRONT), (HY - BLADE_FRONT, HY)):
                kit.box(sx * x - PIER / 2, y0, FLOOR, sx * x + PIER / 2, y1, PIER_TOP, STONE)
    for y in SIDE:
        for x0, x1 in ((-HX, -HX + BLADE_SIDE), (HX - BLADE_SIDE, HX)):
            kit.box(x0, y - PIER / 2, FLOOR, x1, y + PIER / 2, PIER_TOP, STONE)
    kit.box(-HX, -HY, FLOOR, HX, HY, FLOOR + 0.03, SHADE)
    c = CELLA_X
    cella = [(-c, CELLA_Y0), (-PORCH_X, CELLA_Y0), (-PORCH_X, PORCH_BACK), (PORCH_X, PORCH_BACK), (PORCH_X, CELLA_Y0), (c, CELLA_Y0), (c, CELLA_Y1), (-c, CELLA_Y1)]
    kit.prism(cella, FLOOR, PIER_TOP, DARK)
    for sx in (-1, 1):
        x0, x1 = sorted((sx * (FRONT[1] + PIER / 2), sx * CELLA_X))
        kit.box(x0, CELLA_Y0 - 0.1, FLOOR, x1, CELLA_Y0, PIER_TOP, SHADE)
    for x in (-FRONT[0], FRONT[0]):
        kit.box(x - PIER / 2, CELLA_Y0, FLOOR, x + PIER / 2, PORCH_BACK, PIER_TOP, SHADE)
    with kit.side((2.4, PORCH_BACK), (-2.4, PORCH_BACK)) as length:
        jamb = kit.opening(3.8, FLOOR, FLOOR + 9.6, FLOOR + 10.4, u=length / 2)
        kit.surround(jamb, 0.5, 0.25, WHITE, back=0.0)
    kit.prism([(-HX, -HY), (HX, -HY), (HX, HY), (-HX, HY)], PIER_TOP, TOP - 1.7, STONE, base=DARK)
    kit.box(-HX - 0.25, -HY - 0.25, TOP - 1.7, HX + 0.25, HY + 0.25, TOP - 0.45, STONE)
    kit.box(-HX - 0.45, -HY - 0.45, TOP - 0.45, HX + 0.45, HY + 0.45, TOP, STONE)
    kit.box(-HX + 0.9, -HY + 0.9, TOP, HX - 0.9, HY - 0.9, TOP + 0.15, ROOF)
    kit.box(-CELLA_X, CELLA_Y0, TOP + 0.15, CELLA_X, CELLA_Y1, TOP + 0.6, ROOF)


plaza()
stair()
base()
hall()
far_colonnade()
side(EXIT, True)
flagpole()
with kit.frame(mirror=True):
    side(ROAD, False)

kit.finish("anitkabir")
