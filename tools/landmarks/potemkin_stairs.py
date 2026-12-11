import kit

STEP, LANDING, RISER, PARAPET = "travertine", "lead_shade", "lead_shade", "granite"
BRONZE, RED, PALE, PLAQUE = "copper_dark", "brick_red_shade", "concrete", "copper_dark"

P = 0.15
TOP_W, FOOT_W = 12.5, 21.7
FIRST, PITCH, FLIGHT, FLIGHTS = 6.7, 13.54, 6.8, 10
TREADS, LINE = 19, 0.12
LENGTH = FIRST + (FLIGHTS - 1) * PITCH + FLIGHT
TOP = -LENGTH / 2
WALL, WALL_TOP, COPING = 1.5, 1.0, 0.08
END_BLOCK, END_TOP = 2.4, 1.5

DUKE_Y = TOP - 11.1
BASE = [(7.6, 0.18), (6.6, 0.18), (5.6, 0.18), (4.6, 0.18)]
STYLOBATE, STYLOBATE_TOP, STYLOBATE_H = 3.6, 3.0, 1.2
BLOCK, BLOCK_H = 2.3, 0.8
DIE, DIE_H = 1.8, 2.2
CORNICE = [(2.0, 0.15), (2.25, 0.25)]
SLAB, SLAB_H = 1.3, 0.15


def half(y):
    return (TOP_W + (FOOT_W - TOP_W) * (y - TOP) / LENGTH) / 2


def band(y0, y1, z, colour):
    kit.prism([(-half(y0), y0), (half(y0), y0), (half(y1), y1), (-half(y1), y1)], 0.0, z, colour)


# The stair laid flat from its top at -y to the port at +y: a landing, then flights and landings in turn.
def stair():
    edges = [TOP, TOP + FIRST]
    for k in range(FLIGHTS):
        start = TOP + FIRST + k * PITCH
        edges += [start + FLIGHT] if k == FLIGHTS - 1 else [start + FLIGHT, start + PITCH]
    for i, (y0, y1) in enumerate(zip(edges, edges[1:])):
        if i % 2 == 0:
            band(y0, y1, P, LANDING)
            continue
        cuts = [y0 + (y1 - y0) * j / TREADS for j in range(TREADS + 1)]
        for j, (a, b) in enumerate(zip(cuts, cuts[1:])):
            if j == TREADS - 1:
                band(a, b, P, STEP)
            else:
                band(a, b - LINE, P, STEP)
                band(b - LINE, b, P, RISER)


def parapets():
    y0, y1 = TOP, -TOP
    for s in (1, -1):
        inner = [(s * half(y0), y0), (s * half(y1), y1)]
        outer = [(s * (half(y1) + WALL), y1), (s * (half(y0) + WALL), y0)]
        kit.prism(inner + outer, 0.0, WALL_TOP - COPING, PARAPET)
        lip = [(s * (half(y0) - COPING), y0), (s * (half(y1) - COPING), y1), (s * (half(y1) + WALL + COPING), y1), (s * (half(y0) + WALL + COPING), y0)]
        kit.prism(lip, WALL_TOP - COPING, WALL_TOP, PARAPET)
        for y, d in ((y0, 1.0), (y1, -1.0)):
            a, b = sorted((y, y + d * END_BLOCK))
            x0, x1 = sorted((s * (half(y) - 0.2), s * (half(y) + WALL + 0.2)))
            kit.box(x0, a, 0.0, x1, b, END_TOP, PARAPET)


def plan(h):
    return [(-h / 2, -h / 2), (h / 2, -h / 2), (h / 2, h / 2), (-h / 2, h / 2)]


def square(h, z0, z1, colour):
    kit.prism(plan(h), z0, z1, colour)


# The Duke in his toga facing +y, feet at z = 0: the right arm held out toward the port, the scroll in the left hand.
def duke():
    body = [(0.44, 0.0), (0.43, 0.25), (0.38, 0.9), (0.33, 1.5), (0.31, 1.8), (0.35, 2.2), (0.38, 2.5), (0.33, 2.65), (0.14, 2.76), (0.11, 2.84), (0.0, 2.86)]
    kit.lathe(body, BRONZE, segments=14, squash=0.62)
    kit.tube([(-0.3, 0.02, 2.55), (-0.42, 0.06, 1.9), (-0.44, 0.08, 1.2), (-0.36, 0.06, 0.5)], [0.15, 0.17, 0.16, 0.12], BRONZE, segments=8, cap=True)
    kit.tube([(0.05, 0.18, 2.45), (-0.2, 0.2, 2.0), (-0.38, 0.12, 1.6)], [0.09, 0.09, 0.08], BRONZE, segments=6, cap=True)
    kit.blob(0.13, 0.17, BRONZE, 0.0, 0.03, 2.99, segments=12, steps=6)
    kit.blob(0.14, 0.09, BRONZE, 0.0, -0.01, 3.1, segments=12, steps=4)
    kit.tube([(0.3, 0.0, 2.52), (0.62, 0.3, 2.56), (0.88, 0.68, 2.62)], [0.13, 0.11, 0.09], BRONZE, segments=8)
    kit.blob(0.1, 0.07, BRONZE, 0.94, 0.77, 2.63, segments=8, steps=4)
    kit.tube([(-0.32, 0.0, 2.45), (-0.36, 0.12, 1.95), (-0.2, 0.42, 1.82)], [0.12, 0.1, 0.09], BRONZE, segments=8)
    kit.bar((-0.36, 0.45, 1.8), (-0.04, 0.45, 1.86), 0.09, BRONZE, sides=8)


def monument():
    z = 0.0
    for size, rise in BASE:
        square(size, z, z + rise, PARAPET)
        z += rise
    kit.loft([(z, plan(STYLOBATE)), (z + STYLOBATE_H, plan(STYLOBATE_TOP))], PALE, cap=PALE, smooth=False)
    z += STYLOBATE_H
    square(BLOCK, z, z + BLOCK_H, RED)
    z += BLOCK_H
    square(DIE, z, z + DIE_H, RED)
    for turn in (0.0, 90.0, 180.0, 270.0):
        with kit.frame(turn=turn):
            colour = PLAQUE if turn == 0.0 else BRONZE
            kit.box(-0.55, DIE / 2 - 0.02, z + 0.4, 0.55, DIE / 2 + 0.05, z + DIE_H - 0.35, colour)
    z += DIE_H
    for size, rise in CORNICE:
        square(size, z, z + rise, RED)
        z += rise
    square(SLAB, z, z + SLAB_H, BRONZE)
    with kit.frame(z=z + SLAB_H):
        duke()


stair()
parapets()
with kit.frame(y=DUKE_Y):
    monument()

kit.finish("potemkin_stairs")
