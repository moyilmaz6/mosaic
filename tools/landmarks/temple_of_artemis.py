import math

import kit

MARBLE, MARBLE_SHADE = "marble", "marble_shade"
RUBBLE, RUBBLE_SHADE = "travertine", "travertine_shade"

# The frame: +y along 106 degrees, the temple's axis from OpenStreetMap way 244592660; the west front at -y.
SLAB = 0.2
PLATFORM = (-32.5, 32.5, -62.4, 63.2)

# The re-erected column, at OpenStreetMap node 9799626274: measured from photographs, 1.67 m across and 16.9 m to its broken top.
COLUMN = (-13.8, 55.7)
COURSES = [(0.5, 2.4, 2.2), (1.0, 2.15, 2.0), (1.5, 1.95, 1.8)]
PLINTH = (2.4, 1.4)
BLOCK = (2.9, 1.1)
PLAIN = [(3.75, 0.9), (4.6, 0.88)]
DRUMS = [
    (5.65, 0.86, True), (6.7, 0.84, True), (7.8, 0.85, True), (8.85, 0.82, False), (9.95, 0.84, True), (11.0, 0.86, True),
    (12.05, 0.83, True), (13.1, 0.85, False), (14.05, 0.82, True), (15.0, 0.84, True), (15.95, 0.81, True), (16.9, 0.83, True),
]
SHIFT = [(0.03, -0.02), (-0.04, 0.01), (0.02, 0.04), (-0.03, -0.03), (0.04, 0.0), (0.0, -0.04), (-0.02, 0.03), (0.03, 0.02), (-0.04, -0.01), (0.02, -0.03), (-0.01, 0.04), (0.03, 0.0)]
JOINT, FLUTES, FLUTE = 0.05, 24, 0.06

# The second stump of drums on a heap of foundation blocks, west-south-west of the column, placed from the photographs.
STUMP = (5.0, 26.0)

# Runs of the foundation's edge courses still showing (u0, u1) along each side, and the cella's.
EDGE_W = 1.8
WEST_RUNS = [(-30.0, -18.0), (-12.0, -2.0), (6.0, 20.0), (25.0, 30.5)]
EAST_RUNS = [(-28.0, -21.0), (-8.0, 4.0), (18.0, 28.0)]
NORTH_RUNS = [(-60.0, -41.0), (-25.0, -6.0), (20.0, 36.0)]
SOUTH_RUNS = [(-56.0, -31.0), (-2.0, 14.0), (40.0, 58.0)]
CELLA = (-12.5, 12.5, -26.0, 36.0)
CELLA_X_RUNS = {-12.5: [(-24.0, -4.0), (9.0, 30.0)], 12.5: [(-26.0, -8.0), (14.0, 34.0)]}
CELLA_Y_RUNS = {-26.0: [(-12.5, -3.0), (4.0, 12.5)]}

# Drums lying on their ends and loose blocks about the field.
DRUMS_LYING = [(-6.0, 50.0, 0.75), (-19.5, 47.0, 0.7), (-9.0, 41.0, 0.8), (12.0, 21.0, 0.72), (-2.0, 19.0, 0.7), (16.0, 44.0, 0.78), (-22.0, -12.0, 0.75), (8.0, -40.0, 0.7)]
LOOSE = [(-3.0, 58.0, 2.2, 1.4, 20.0), (9.0, 33.0, 1.8, 1.2, -15.0), (-17.0, 30.0, 2.0, 1.3, 35.0), (20.0, 5.0, 2.4, 1.5, 10.0), (-20.0, 10.0, 1.9, 1.2, -25.0), (0.0, -50.0, 2.1, 1.4, 5.0)]


def floor():
    x0, x1, y0, y1 = PLATFORM
    kit.box(x0, y0, 0.0, x1, y1, SLAB, RUBBLE, top=RUBBLE_SHADE)


# A row of squared blocks from a to b in plan, `width` wide, their heights varying about `height`.
def block_row(a, b, width, height, seed):
    (ax, ay), (bx, by) = a, b
    length = math.hypot(bx - ax, by - ay)
    count = max(1, round(length / 2.4))
    step = length / count
    with kit.frame(ax, ay, turn=math.degrees(math.atan2(bx - ax, by - ay))):
        for k in range(count):
            h = height * (0.75 + 0.5 * (((seed + k) * 7) % 5) / 4)
            kit.box(-width / 2, k * step + 0.08, SLAB, width / 2, (k + 1) * step - 0.08, SLAB + h, RUBBLE, top=RUBBLE_SHADE)


def foundations():
    x0, x1, y0, y1 = PLATFORM
    w = EDGE_W
    for i, (a, b) in enumerate(WEST_RUNS):
        block_row((a, y0 + w / 2), (b, y0 + w / 2), w, 1.0, i)
    for i, (a, b) in enumerate(EAST_RUNS):
        block_row((a, y1 - w / 2), (b, y1 - w / 2), w, 0.9, i + 3)
    for i, (a, b) in enumerate(NORTH_RUNS):
        block_row((x0 + w / 2, a), (x0 + w / 2, b), w, 0.8, i + 1)
    for i, (a, b) in enumerate(SOUTH_RUNS):
        block_row((x1 - w / 2, a), (x1 - w / 2, b), w, 0.9, i + 2)
    for x, runs in CELLA_X_RUNS.items():
        for i, (a, b) in enumerate(runs):
            block_row((x, a), (x, b), 1.6, 0.7, i + 4)
    for y, runs in CELLA_Y_RUNS.items():
        for i, (a, b) in enumerate(runs):
            block_row((a, y), (b, y), 1.6, 0.7, i)


def fluted(r, flutes=FLUTES, depth=FLUTE):
    n = 2 * flutes
    return [((r - depth * (k % 2)) * math.cos(2 * math.pi * k / n), (r - depth * (k % 2)) * math.sin(2 * math.pi * k / n)) for k in range(n)]


def drum(z0, z1, r, flutes=True, x=0.0, y=0.0):
    ring = fluted(r) if flutes else fluted(r, depth=0.0)
    ring = [(x + px, y + py) for px, py in ring]
    kit.loft([(z0, ring), (z1, ring)], MARBLE, cap=MARBLE, base=MARBLE_SHADE)


def joint(z, r):
    kit.cylinder(r - 0.07, z, z + JOINT, MARBLE_SHADE, segments=24, smooth=True)


def column():
    z = SLAB
    for k, (top, half_x, half_y) in enumerate(COURSES):
        kit.box(-half_x, -half_y, z, half_x, half_y, top, RUBBLE, top=RUBBLE_SHADE)
        jut = 0.25 + 0.1 * k
        side = -1 if k % 2 else 1
        kit.box(side * (half_x - 1.2), -half_y - jut, z, side * (half_x + jut), -half_y + 1.0, top - 0.05, RUBBLE, top=RUBBLE_SHADE)
        z = top
    top, half = PLINTH
    kit.box(-half, -half, z, half, half, top, MARBLE, top=MARBLE_SHADE)
    z = top
    top, half = BLOCK
    kit.box(-half, -half, z, half, half, top, MARBLE)
    z = top
    for top, r in PLAIN:
        drum(z, top - JOINT, r, flutes=False)
        joint(top - JOINT, r)
        z = top
    for (top, r, flutes), (dx, dy) in zip(DRUMS, SHIFT):
        last = top == DRUMS[-1][0]
        drum(z, top if last else top - JOINT, r, flutes, dx, dy)
        if not last:
            joint(top - JOINT, r)
        z = top


def stump():
    for x0, y0, x1, y1, z0, z1 in [
        (-2.2, -1.9, 0.1, 0.1, 0.0, 1.0), (0.1, -1.9, 2.3, 0.0, 0.0, 0.95), (-2.1, 0.1, 0.0, 1.9, 0.0, 1.05), (0.0, 0.0, 2.2, 2.0, 0.0, 1.0),
        (-1.9, -1.6, 0.2, 0.2, 1.0, 2.0), (0.2, -1.7, 2.0, 0.3, 0.95, 1.95), (-1.8, 0.2, 1.9, 1.7, 1.0, 2.0),
    ]:
        kit.box(x0, y0, SLAB + z0, x1, y1, SLAB + z1, RUBBLE, top=RUBBLE_SHADE)
    base = SLAB + 2.0
    kit.box(-1.0, -1.0, base, 1.0, 1.0, base + 0.9, MARBLE, top=MARBLE_SHADE)
    drum(base + 0.9, base + 1.6, 0.72)
    joint(base + 1.6, 0.72)
    drum(base + 1.65, base + 2.6, 0.68, x=0.05, y=-0.04)
    with kit.frame(0.1, 0.0, base + 2.6, turn=25.0):
        kit.prism([(-0.8, 0.0), (0.7, 0.0), (0.95, 0.55), (0.6, 0.9), (-0.55, 0.85), (-0.95, 0.4)], -0.5, 0.5, MARBLE, axis="y")


def scatter():
    for x, y, r in DRUMS_LYING:
        drum(SLAB, SLAB + 0.75, r, flutes=False, x=x, y=y)
    for x, y, w, d, turn in LOOSE:
        with kit.frame(x, y, turn=turn):
            kit.box(-w / 2, -d / 2, SLAB, w / 2, d / 2, SLAB + 1.0, MARBLE, top=MARBLE_SHADE)


floor()
foundations()
with kit.frame(*COLUMN):
    column()
with kit.frame(*STUMP):
    stump()
scatter()

kit.finish("temple_of_artemis", cell=2.0)
