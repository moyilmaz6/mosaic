import math

import kit

H = 9.0

STONE, RISER, WALL_STONE, RECESS = "travertine", "travertine_shade", "granite", "travertine_shade"
BRONZE, RED, PALE, PLAQUE = "copper_dark", "brick_red_shade", "concrete", "copper_dark"

TOP_W, FOOT_W = 12.5, 21.7
FIRST, PITCH, FLIGHT, FLIGHTS = 6.7, 13.54, 6.8, 10
LENGTH = FIRST + (FLIGHTS - 1) * PITCH + FLIGHT
TOP, FOOT = -LENGTH / 2, LENGTH / 2
STEPS = max(5, min(8, round(H / FLIGHTS / 0.16)))
WALL, PARAPET, COPING, LIP = 1.5, 1.0, 0.25, 0.1
END_BLOCK, END_TOP = 2.4, 1.6
ARCH_W, ARCH_DEPTH, ARCH_CLEAR, ARCH_LEAST = 4.6, 0.45, 1.1, 1.0

DUKE_Y = TOP - 11.1
BACK = DUKE_Y - 5.0
TAPER = math.atan((FOOT_W - TOP_W) / 2 / LENGTH)
BASE = [(7.6, 0.18), (6.6, 0.18), (5.6, 0.18), (4.6, 0.18)]
STYLOBATE, STYLOBATE_TOP, STYLOBATE_H = 3.6, 3.0, 1.2
BLOCK, BLOCK_H = 2.3, 0.8
DIE, DIE_H = 1.8, 2.2
CORNICE = [(2.0, 0.15), (2.25, 0.25)]
SLAB, SLAB_H = 1.3, 0.15


def half(y):
    return (TOP_W + (FOOT_W - TOP_W) * (y - TOP) / LENGTH) / 2


def start(k):
    return TOP + FIRST + k * PITCH


def level(i):
    return H * (FLIGHTS * STEPS - i) / (FLIGHTS * STEPS)


def landing(k):
    return level((k + 1) * STEPS)


# The walking surface's line along y, from the back to the foot: level landings, flights as straight slopes.
def profile():
    points = [(BACK, H), (start(0), H)]
    for k in range(FLIGHTS):
        points.append((start(k) + FLIGHT, landing(k)))
        if k < FLIGHTS - 1:
            points.append((start(k + 1), landing(k)))
    return points


def tread(y0, y1, z):
    kit.face([(-half(y0), y0, z), (half(y0), y0, z), (half(y1), y1, z), (-half(y1), y1, z)], (0, 0, 1), STONE)


def riser(y, z0, z1):
    kit.face([(-half(y), y, z0), (half(y), y, z0), (half(y), y, z1), (-half(y), y, z1)], (0, 1, 0), RISER)


# Each flight's risers run from its head to its foot, the last one at the landing below.
def stair():
    tread(BACK + WALL, start(0), H)
    step = FLIGHT / (STEPS - 1)
    for k in range(FLIGHTS):
        for j in range(STEPS):
            y, i = start(k) + j * step, k * STEPS + j
            riser(y, level(i + 1), level(i))
            if j < STEPS - 1:
                tread(y, y + step, level(i + 1))
        if k < FLIGHTS - 1:
            tread(start(k) + FLIGHT, start(k + 1), landing(k))


def outer(s, y):
    return (s * (half(y) + WALL), y)


def ends(s):
    return (outer(s, FOOT), outer(s, BACK)) if s > 0 else (outer(s, BACK), outer(s, FOOT))


def along(s, y):
    return (FOOT - y if s > 0 else y - BACK) / math.cos(TAPER)


def flank(s):
    rim = sorted([(along(s, y), z + PARAPET) for y, z in profile()] + [(along(s, FOOT), PARAPET)], reverse=True)
    with kit.side(*ends(s)):
        kit.prism([(0.0, 0.0), (rim[0][0], 0.0)] + rim, -WALL, 0.0, WALL_STONE, axis="y")
        lip = rim + [(u, z - COPING) for u, z in rim[::-1]]
        kit.prism(lip, -WALL - LIP, LIP, STONE, axis="y")


def arches():
    middles = [(BACK + WALL + start(0)) / 2, *[(start(k) + FLIGHT + start(k + 1)) / 2 for k in range(FLIGHTS - 1)]]
    heights = [H, *[landing(k) for k in range(FLIGHTS - 1)]]
    for s in (1, -1):
        with kit.side(*ends(s)):
            for y, z in zip(middles, heights):
                crown = z - ARCH_CLEAR
                spring = crown - ARCH_W / 2
                if spring >= ARCH_LEAST:
                    kit.hole(kit.opening(ARCH_W, -0.5, spring, crown, u=along(s, y)), ARCH_DEPTH, RECESS, RECESS)


def flanks():
    for s in (1, -1):
        flank(s)


def back():
    x = half(BACK) + WALL
    kit.box(-x, BACK, 0.0, x, BACK + WALL, H + PARAPET, WALL_STONE)
    kit.box(-x - LIP, BACK - LIP, H + PARAPET - COPING, x + LIP, BACK + WALL + LIP, H + PARAPET, STONE)
    kit.box(-x - LIP, BACK - LIP, H - 0.35, x + LIP, BACK + WALL, H - 0.1, STONE)


def foot():
    for s in (1, -1):
        x0, x1 = sorted((s * (half(FOOT) - 0.2), s * (half(FOOT) + WALL + 0.2)))
        kit.box(x0, FOOT - END_BLOCK, 0.0, x1, FOOT, END_TOP, WALL_STONE, top=STONE)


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
        square(size, z, z + rise, WALL_STONE)
        z += rise
    kit.loft([(z, plan(STYLOBATE)), (z + STYLOBATE_H, plan(STYLOBATE_TOP))], PALE, cap=PALE, smooth=False)
    z += STYLOBATE_H
    square(BLOCK, z, z + BLOCK_H, RED)
    z += BLOCK_H
    square(DIE, z, z + DIE_H, RED)
    for turn in (0.0, 90.0, 180.0, 270.0):
        with kit.frame(turn=turn):
            kit.box(-0.55, DIE / 2 - 0.02, z + 0.4, 0.55, DIE / 2 + 0.05, z + DIE_H - 0.35, PLAQUE)
    z += DIE_H
    for size, rise in CORNICE:
        square(size, z, z + rise, RED)
        z += rise
    square(SLAB, z, z + SLAB_H, BRONZE)
    with kit.frame(z=z + SLAB_H):
        duke()


kit.carve(flanks, arches)
stair()
back()
foot()
with kit.frame(y=DUKE_Y, z=H):
    monument()

kit.finish("potemkin_stairs")
