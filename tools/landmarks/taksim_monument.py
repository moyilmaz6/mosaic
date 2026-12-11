import math

import kit

PINK, GREEN, FIGURE, WHITE, COBBLE, POOL = "porphyry", "verde", "bronze_dark", "marble", "marble_shade", "seat_blue"

PLATFORM, KERB, KERB_TOP, POOL_IN, POOL_OUT, POOL_SPREAD = 11.4, 12.1, 0.35, 3.8, 11.1, 48.0
GROUND = 0.12

PLINTH = (3.1, 2.75, 0.9)
PLINTH_TOP, ROLL_TOP = 1.3, 1.72
CORE = (2.25, 1.6)
END_BLOCK = (2.95, 1.3)
DRUM_Y = 1.45
LEDGE = 3.65

SLAB = (2.0, 1.2)
SLAB_TOP, TOP = 10.45, 11.0
NICHE_WIDTH, NICHE_CROWN, NICHE_DEPTH = 2.08, 9.5, 0.95
NICHE_SPRING = NICHE_CROWN - NICHE_WIDTH / 2
FIGURE_HEIGHT = 2.3
FLAG_TOP = 7.6


def rect(hx, hy):
    return [(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)]


def chamfered(hx, hy, c):
    return [(hx - c, -hy), (hx, -hy + c), (hx, hy - c), (hx - c, hy), (-hx + c, hy), (-hx, hy - c), (-hx, -hy + c), (-hx + c, -hy)]


def circle(u, z, r, steps=16):
    return [(u + r * math.cos(2 * math.pi * i / steps), z + r * math.sin(2 * math.pi * i / steps)) for i in range(steps)]


def sector(r0, r1, centre, spread, steps=12):
    outer = [(r1 * math.sin(math.radians(centre - spread + 2 * spread * i / steps)), r1 * math.cos(math.radians(centre - spread + 2 * spread * i / steps))) for i in range(steps + 1)]
    inner = [(r0 * math.sin(math.radians(centre + spread - 2 * spread * i / steps)), r0 * math.cos(math.radians(centre + spread - 2 * spread * i / steps))) for i in range(steps + 1)]
    return outer + inner


# The faces of the slab: (a, b) with the outside on the left, north, south, east, west.
NORTH = ((-SLAB[0], SLAB[1]), (SLAB[0], SLAB[1]))
SOUTH = ((SLAB[0], -SLAB[1]), (-SLAB[0], -SLAB[1]))
EAST = ((SLAB[0], SLAB[1]), (SLAB[0], -SLAB[1]))
WEST = ((-SLAB[0], -SLAB[1]), (-SLAB[0], SLAB[1]))


def ground():
    def body():
        kit.prism(kit.trace(kit.Arc(PLATFORM), step=1.5), 0.0, GROUND, COBBLE)

    def cuts():
        for centre in (0.0, 180.0):
            kit.prism(sector(POOL_IN, POOL_OUT, centre, POOL_SPREAD), 0.04, 0.6, POOL)

    kit.carve(body, cuts)
    kit.wall(kit.Arc(KERB), 0.0, KERB_TOP, KERB - PLATFORM, WHITE, step=1.5)


def pedestal():
    plinth = chamfered(*PLINTH)
    roll = kit.offset(plinth, 0.12)
    kit.loft([(GROUND, plinth), (PLINTH_TOP, plinth), (PLINTH_TOP + 0.12, roll), (ROLL_TOP - 0.12, roll), (ROLL_TOP, plinth)], PINK, cap=PINK, smooth=False)
    cornice = LEDGE - 0.2
    for points in (rect(*CORE), [(-END_BLOCK[0], -END_BLOCK[1]), (END_BLOCK[0], -END_BLOCK[1]), (END_BLOCK[0], END_BLOCK[1]), (-END_BLOCK[0], END_BLOCK[1])]):
        kit.loft([(ROLL_TOP, points), (cornice, points), (cornice, kit.offset(points, 0.1)), (LEDGE, kit.offset(points, 0.1))], PINK, cap=PINK, smooth=False)
    for sy in (1, -1):
        kit.lathe([(1.36, ROLL_TOP), (1.44, 2.3), (1.44, 2.9), (1.36, 3.3), (1.36, cornice), (1.48, cornice + 0.05), (1.48, LEDGE)], PINK, 0.0, sy * DRUM_Y, segments=32)
    for sx in (1, -1):
        kit.box(sx * END_BLOCK[0], -1.2, GROUND, sx * (END_BLOCK[0] + 1.0), 1.2, 1.0, WHITE, top=COBBLE)


def slab():
    def body():
        kit.prism(rect(*SLAB), LEDGE, SLAB_TOP, PINK, cap=PINK)

    def cuts():
        for a, b in (NORTH, SOUTH):
            with kit.side(a, b) as length:
                kit.hole(kit.opening(NICHE_WIDTH, LEDGE - 0.15, NICHE_SPRING, NICHE_CROWN, u=length / 2, steps=8), NICHE_DEPTH, PINK, PINK)
        with kit.side(*NORTH) as length:
            kit.hole(kit.opening(NICHE_WIDTH, LEDGE - 0.15, NICHE_SPRING, NICHE_SPRING, u=length / 2), 2 * SLAB[1] + 0.8, PINK, PINK)

    kit.carve(body, cuts)
    base = rect(*SLAB)
    kit.loft([(SLAB_TOP, base), (SLAB_TOP, kit.offset(base, 0.05)), (SLAB_TOP + 0.2, kit.offset(base, 0.05)), (SLAB_TOP + 0.32, kit.offset(base, 0.16)), (TOP, kit.offset(base, 0.16))], PINK, cap=PINK, smooth=False)
    kit.loft([(LEDGE, kit.offset(base, 0.08)), (LEDGE + 0.22, kit.offset(base, 0.08)), (LEDGE + 0.3, base)], PINK, smooth=False)

    for a, b in (NORTH, SOUTH):
        with kit.side(a, b) as length:
            mid = length / 2
            kit.surround(kit.opening(NICHE_WIDTH, LEDGE, NICHE_SPRING, NICHE_CROWN, u=mid, steps=8), 0.22, 0.07, PINK)
            outer = NICHE_WIDTH / 2 + 0.22
            curve = [(mid - outer * math.cos(math.pi * i / 12), NICHE_SPRING + outer * math.sin(math.pi * i / 12)) for i in range(13)]
            spandrel = [(0.15, 8.2), (mid - outer, 8.2)] + curve + [(mid + outer, 8.2), (length - 0.15, 8.2), (length - 0.15, SLAB_TOP - 0.1), (0.15, SLAB_TOP - 0.1)]
            kit.prism(spandrel, -0.05, 0.04, GREEN, axis="y")
            for u0 in (0.15, length - 0.58):
                kit.relief(u0, u0 + 0.43, LEDGE + 0.4, 8.05, 0.04, GREEN, bottom=True)
            for u in (mid - 1.17, mid + 1.17):
                kit.prism(circle(u, 9.92, 0.26), 0.0, 0.1, FIGURE, axis="y")

    for a, b in (EAST, WEST):
        with kit.side(a, b) as length:
            mid = length / 2
            kit.prism(kit.opening(1.15, LEDGE + 0.25, 6.95, 7.525, u=mid, steps=6), -0.05, 0.04, GREEN, axis="y")
            kit.prism([(mid, 8.9), (mid + 0.68, 9.58), (mid, 10.26), (mid - 0.68, 9.58)], -0.05, 0.05, WHITE, axis="y")
            kit.prism(circle(mid, 9.58, 0.32), 0.0, 0.11, FIGURE, axis="y")


# A figure `height` tall facing +y, standing at the origin: dress "coat", "suit" or "dress"; head "kalpak", "cap", "helmet", "scarf" or "bare"; arms "down", "folded" or "flag".
def figure(height, dress, head, arms):
    s = height / 1.8

    def p(x, y, z):
        return (s * x, s * y, s * z)

    def limb(points, radii, cap=True, segments=8):
        kit.tube([p(*q) for q in points], [s * r for r in radii], FIGURE, segments=segments, cap=cap)

    if dress != "dress":
        for sx in (1, -1):
            limb([(sx * 0.09, 0.0, 0.95), (sx * 0.09, 0.0, 0.48), (sx * 0.09, 0.01, 0.06)], [0.11, 0.09, 0.075], cap=False)
            limb([(sx * 0.09, -0.05, 0.045), (sx * 0.09, 0.15, 0.045)], [0.07, 0.06])
    profile = {
        "coat": [(0.21, 0.4), (0.22, 0.7), (0.19, 0.98), (0.18, 1.04), (0.2, 1.26), (0.215, 1.41), (0.1, 1.49), (0.07, 1.53), (0.068, 1.58)],
        "suit": [(0.18, 0.8), (0.19, 0.94), (0.175, 1.04), (0.2, 1.26), (0.215, 1.41), (0.1, 1.49), (0.07, 1.53), (0.068, 1.58)],
        "dress": [(0.22, 0.0), (0.22, 0.4), (0.19, 0.8), (0.16, 1.02), (0.185, 1.26), (0.19, 1.37), (0.08, 1.45), (0.065, 1.5), (0.064, 1.56)],
    }[dress]
    kit.lathe([(s * r, s * z) for r, z in profile], FIGURE, segments=12, squash=0.62)
    kit.blob(s * 0.098, s * 0.118, FIGURE, *p(0.0, 0.01, 1.655), segments=10, steps=5)
    if head == "bare":
        kit.blob(s * 0.104, s * 0.075, FIGURE, *p(0.0, -0.015, 1.705), segments=10, steps=4)
    if head == "kalpak":
        kit.lathe([(s * 0.105, s * 1.7), (s * 0.12, s * 1.86), (0.0, s * 1.87)], FIGURE, 0.0, s * 0.0, segments=12, smooth=False)
    elif head == "cap":
        kit.lathe([(s * 0.1, s * 1.71), (s * 0.13, s * 1.79), (0.0, s * 1.8)], FIGURE, segments=12)
        kit.box(*p(-0.075, 0.06, 1.71), *p(0.075, 0.15, 1.73), FIGURE)
    elif head == "helmet":
        kit.blob(s * 0.13, s * 0.09, FIGURE, *p(0.0, 0.0, 1.72), segments=12, steps=4)
    elif head == "scarf":
        kit.blob(s * 0.125, s * 0.15, FIGURE, *p(0.0, -0.02, 1.66), segments=12, steps=5)
    if arms == "folded":
        for sx in (1, -1):
            limb([(sx * 0.215, 0.0, 1.4), (sx * 0.24, 0.04, 1.2), (-sx * 0.1, 0.16, 1.2 + sx * 0.03)], [0.072, 0.065, 0.058])
    else:
        for sx in (1, -1):
            if arms == "flag" and sx == 1:
                limb([(0.215, 0.0, 1.4), (0.29, 0.1, 1.2), (0.25, 0.2, 1.3)], [0.072, 0.065, 0.058])
            else:
                limb([(sx * 0.215, 0.0, 1.4), (sx * 0.25, 0.02, 1.15), (sx * 0.235, 0.06, 0.9)], [0.072, 0.064, 0.056])
                kit.blob(s * 0.05, s * 0.06, FIGURE, *p(sx * 0.235, 0.07, 0.86), segments=8, steps=3)


# A flag on its pole at (x, y) from z to top, leaning `lean` along x by the top, its cloth hanging furled down one side (+x, or -x when side < 0).
def flag(x, y, z, top, side=1.0, drop=1.9, lean=0.0):
    kit.bar((x, y, z), (x + lean, y, top + 0.15), 0.055, FIGURE, sides=6)

    def at(h, out):
        return (x + lean * (h - z) / (top + 0.15 - z) + math.copysign(out, side), y, h)

    kit.tube([at(top, 0.08), at(top - 0.35, 0.16), at(top - 0.9, 0.16), at(top - 1.5, 0.11), at(top - drop, 0.05)], [0.13, 0.19, 0.17, 0.12, 0.0], FIGURE, segments=8)


# One face's group, facing +y: a front row on the drum, a row in the arch, a row raised behind on the plinth they share.
def group(cast):
    for x, y, z, dress, head, arms in cast:
        with kit.frame(x, y, z):
            figure(FIGURE_HEIGHT, dress, head, arms)


STEP, RAISED = LEDGE + 0.2, LEDGE + 0.45

WAR = [
    (0.0, 2.4, LEDGE, "coat", "kalpak", "down"),
    (-0.72, 2.2, LEDGE, "coat", "helmet", "down"),
    (0.68, 2.2, LEDGE, "coat", "cap", "down"),
    (-1.15, 1.7, LEDGE, "dress", "scarf", "down"),
    (1.15, 1.7, LEDGE, "coat", "helmet", "down"),
    (-0.55, 1.3, STEP, "coat", "cap", "down"),
    (0.0, 1.35, STEP, "coat", "helmet", "down"),
    (0.55, 1.3, STEP, "dress", "scarf", "down"),
    (-0.4, 0.62, RAISED, "coat", "helmet", "down"),
    (0.4, 0.62, RAISED, "coat", "cap", "down"),
]

REPUBLIC = [
    (0.0, 2.4, LEDGE, "coat", "bare", "down"),
    (-0.68, 2.2, LEDGE, "coat", "cap", "folded"),
    (0.72, 2.2, LEDGE, "coat", "bare", "down"),
    (-1.15, 1.7, LEDGE, "suit", "bare", "down"),
    (1.15, 1.7, LEDGE, "dress", "scarf", "down"),
    (-0.55, 1.3, STEP, "coat", "cap", "down"),
    (0.0, 1.35, STEP, "suit", "bare", "down"),
    (0.55, 1.3, STEP, "dress", "scarf", "down"),
    (-0.4, 0.62, RAISED, "coat", "cap", "down"),
    (0.4, 0.62, RAISED, "suit", "bare", "down"),
]


def flags():
    kit.box(-1.0, -1.45, LEDGE, 1.0, 1.45, STEP, FIGURE)
    kit.box(-0.95, -0.95, STEP, 0.95, 0.95, RAISED, FIGURE)
    for x, top, side, lean in ((-0.5, FLAG_TOP, -1.0, -0.3), (0.05, FLAG_TOP + 0.3, 1.0, 0.0), (0.5, FLAG_TOP - 0.1, 1.0, 0.3)):
        flag(x, 0.0, RAISED, top, side=side, lean=lean)


def sentries():
    for sx in (1, -1):
        with kit.frame(sx * 2.55, 0.0, LEDGE, turn=90.0 * sx):
            figure(FIGURE_HEIGHT, "coat", "helmet", "flag")
            flag(0.33, 0.28, 0.05, FLAG_TOP - LEDGE - 0.3, lean=0.15)


ground()
pedestal()
slab()
flags()
group(WAR)
with kit.frame(turn=180.0):
    group(REPUBLIC)
sentries()

kit.finish("taksim_monument", cell=1.0)
