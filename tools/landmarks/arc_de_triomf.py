import math

import kit

BRICK, BRICK_SHADE = "brick_vermilion", "brick_vermilion_shade"
STONE, STONE_SHADE = "travertine", "travertine_shade"
GLAZE = "lead_shade"

CORE_X, CORE_Y = 12.25, 4.6
SHAFT = 1.6
SHAFT_X = (8.75, 12.25)
OPEN, SPRING, CROWN = 5.0, 11.6, 16.6
WREATH = 6.9

PLINTH = 1.0
BASE_BAND = (4.3, 5.6)
IMPOST = (10.4, 11.4)
STRING = (20.5, 20.9)
FRIEZE = (20.9, 23.7)
FRIEZE_X, END_FRIEZE_Y = 7.1, 2.95
CORNICE = [(23.7, 24.4, 0.25), (24.4, 25.2, 0.45), (25.2, 25.9, 0.65)]
TOP = 25.9

TURRET = [(24.4, 24.9, 0.15, BRICK), (24.9, 25.25, 0.35, BRICK), (25.25, 25.6, 0.42, STONE), (25.6, 25.9, 0.35, BRICK), (25.9, 26.1, 0.5, BRICK)]
DOME_R, DOME_Z, DOME_RISE = 1.55, 26.1, 1.45
NECK = (0.36, 27.95)
CUP = (1.0, 29.1)
SPIKES = (9, 29.8, 0.22)

BANDS = [(BASE_BAND, 0.12, BRICK), (IMPOST, 0.14, STONE)]
ROUNDEL = 0.42
FACES = (0.0, 180.0)
ENDS = (90.0, 270.0)


def rect(x0, z0, x1, z1):
    return [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]


def octagon(r, x, y):
    return kit.trace(kit.Polygon(r / math.cos(math.pi / 8), 8, start=22.5, x=x, y=y))


def shafts():
    return [(sx * x, sy * CORE_Y) for x in SHAFT_X for sx in (1, -1) for sy in (1, -1)]


# Elevation outline (across, z) extruded from y0 to y1 on both long faces (FACES) or both ends (ENDS).
def mirrored(points, y0, y1, colour, turns=FACES, base=None):
    for t in turns:
        with kit.frame(turn=t):
            kit.prism(points, y0, y1, colour, axis="y", base=base)


def body():
    kit.box(-CORE_X, -CORE_Y, 0.0, CORE_X, CORE_Y, TOP, BRICK)
    kit.box(-CORE_X - 0.15, -CORE_Y - 0.15, 0.0, CORE_X + 0.15, CORE_Y + 0.15, PLINTH, BRICK)
    for (z0, z1), proud, colour in BANDS:
        kit.box(-CORE_X - proud, -CORE_Y - proud, z0, CORE_X + proud, CORE_Y + proud, z1, colour)
    kit.box(-CORE_X, -CORE_Y - 0.25, STRING[0], CORE_X, CORE_Y + 0.25, STRING[1], STONE)
    kit.box(-FRIEZE_X, -CORE_Y - 0.2, FRIEZE[0], FRIEZE_X, CORE_Y + 0.2, FRIEZE[1], STONE)
    kit.box(-CORE_X - 0.2, -END_FRIEZE_Y, FRIEZE[0], CORE_X + 0.2, END_FRIEZE_Y, FRIEZE[1], STONE)
    for z0, z1, proud in CORNICE:
        kit.box(-CORE_X - proud, -CORE_Y - proud, z0, CORE_X + proud, CORE_Y + proud, z1, BRICK)
    for x, y in shafts():
        kit.prism(octagon(SHAFT, x, y), 0.0, TURRET[0][0], BRICK)
        kit.prism(octagon(SHAFT + 0.15, x, y), 0.0, PLINTH, BRICK)
        for (z0, z1), proud, colour in BANDS:
            kit.prism(octagon(SHAFT + proud, x, y), z0, z1, colour)
        for z0, z1, proud, colour in TURRET:
            kit.prism(octagon(SHAFT + proud, x, y), z0, z1, colour)


def disc(u, z, r, sides=12):
    return [(u + r * math.cos(2 * math.pi * k / sides), z + r * math.sin(2 * math.pi * k / sides)) for k in range(sides)]


# Stone roundels on the base band: one on every shaft flat that stands clear of the core, and along the faces between.
def roundels():
    z = sum(BASE_BAND) / 2
    r = SHAFT + BANDS[0][1]
    for x, y in shafts():
        for k in range(8):
            a = math.radians(45.0 * k)
            cx, cy = x + r * math.sin(a), y + r * math.cos(a)
            if abs(cx) > CORE_X + 0.1 or abs(cy) > CORE_Y + 0.1:
                with kit.frame(x, y, turn=45.0 * k):
                    kit.prism(disc(0.0, z, ROUNDEL), r - 0.05, r + 0.12, STONE, axis="y")
    for sx in (1, -1):
        mirrored(disc(sx * 6.1, z, ROUNDEL), CORE_Y + 0.07, CORE_Y + 0.24, STONE)
    for u in (-1.8, 0.0, 1.8):
        mirrored(disc(u, z, ROUNDEL), CORE_X + 0.07, CORE_X + 0.24, STONE, ENDS)


def cuts():
    kit.prism(kit.opening(2 * OPEN, -1.0, SPRING, CROWN, steps=12), -CORE_Y - 3.0, CORE_Y + 3.0, BRICK_SHADE, axis="y")
    face, end = CORE_Y + 0.2, CORE_X + 0.2
    mirrored(rect(-FRIEZE_X + 0.3, FRIEZE[0] + 0.3, FRIEZE_X - 0.3, FRIEZE[1] - 0.3), face - 0.4, face + 0.6, STONE_SHADE)
    mirrored(rect(-END_FRIEZE_Y + 0.3, FRIEZE[0] + 0.3, END_FRIEZE_Y - 0.3, FRIEZE[1] - 0.3), end - 0.4, end + 0.6, STONE_SHADE, ENDS)
    for z0, z1 in ((BASE_BAND[1] + 0.3, IMPOST[0] - 0.3), (IMPOST[1] + 0.4, STRING[0] - 0.4)):
        mirrored(rect(-2.6, z0, 2.6, z1), CORE_X - 0.3, CORE_X + 0.6, BRICK_SHADE, ENDS)
    for sx in (1, -1):
        with kit.side((sx * OPEN, -sx * 4.0), (sx * OPEN, sx * 4.0)) as length:
            for u in (length / 2 - 2.7, length / 2, length / 2 + 2.7):
                kit.hole(kit.opening(1.6, 1.2, 6.2, 7.0, u=u), 0.45, BRICK_SHADE, BRICK_SHADE)


def archivolt():
    angles = [math.pi * i / 16 for i in range(17)]
    outer = [(WREATH * math.cos(a), SPRING + WREATH * math.sin(a)) for a in angles]
    inner = [(0.97 * OPEN * math.cos(a), SPRING + 0.97 * OPEN * math.sin(a)) for a in reversed(angles)]
    ring = [(WREATH, IMPOST[1])] + outer + [(-WREATH, IMPOST[1]), (-0.97 * OPEN, IMPOST[1])] + inner + [(0.97 * OPEN, IMPOST[1])]
    mirrored(ring, CORE_Y - 1.0, CORE_Y + 0.35, STONE)
    mirrored(rect(-0.6, CROWN - 0.3, 0.6, CROWN + WREATH - OPEN + 0.9), CORE_Y - 0.2, CORE_Y + 0.6, STONE)
    for sx in (1, -1):
        diamond = [(sx * 5.6, 17.4), (sx * 6.6, 18.6), (sx * 5.6, 19.8), (sx * 4.6, 18.6)]
        mirrored(diamond, CORE_Y - 0.1, CORE_Y + 0.15, STONE)


def crest():
    shield = [(-1.6, FRIEZE[1]), (1.6, FRIEZE[1]), (1.6, 26.3), (1.15, 27.2), (0.55, 27.8), (-0.55, 27.8), (-1.15, 27.2), (-1.6, 26.3)]
    mirrored(shield, CORE_Y - 0.5, CORE_Y + 0.75, STONE)


# Figures in relief along a frieze `half` wide from its recessed back, the middle one tallest.
def reliefs(count, half, back, turns):
    step = 2 * (half - 0.8) / (count - 1)
    for t in turns:
        with kit.frame(turn=t):
            for k in range(count):
                tall = 2.15 if k == count // 2 else 1.95 - 0.15 * (k % 2)
                kit.statue(-half + 0.8 + k * step, back + 0.1, FRIEZE[0] + 0.3, tall, STONE, squash=0.4, width=1.75, segments=8)


def angel(r):
    kit.box(-0.45, r - 0.1, 21.1, 0.45, r + 0.55, 21.5, STONE)
    kit.statue(0.0, r + 0.3, 21.5, 2.3, STONE, squash=0.6, width=1.1, segments=8)
    wings = [(-0.25, 22.4), (0.25, 22.4), (1.15, 23.1), (1.05, 24.3), (0.3, 23.5), (-0.3, 23.5), (-1.05, 24.3), (-1.15, 23.1)]
    kit.prism(wings, r - 0.1, r + 0.15, STONE, axis="y")


def turret(x, y):
    profile = [(DOME_R * math.cos(math.pi / 2 * i / 10), DOME_Z + DOME_RISE * math.sin(math.pi / 2 * i / 10)) for i in range(9)]
    kit.lathe(profile, GLAZE, x, y, segments=32)
    kit.ribs(profile, 8, 0.32, 0.1, BRICK, x, y, start=22.5)
    neck_r, neck_z = NECK
    cup_r, cup_z = CUP
    kit.lathe([(neck_r, profile[-1][1] - 0.2), (neck_r, neck_z), (cup_r, cup_z), (cup_r - 0.15, cup_z), (0.0, cup_z - 0.5)], BRICK, x, y, segments=16)
    count, tip, r = SPIKES
    for k in range(count):
        a = 2 * math.pi * k / count
        kit.needle(x + (cup_r - 0.08) * math.cos(a), y + (cup_r - 0.08) * math.sin(a), cup_z - 0.05, tip, r, BRICK, sides=4)


kit.carve(body, cuts)
archivolt()
roundels()
crest()
reliefs(11, FRIEZE_X - 0.3, CORE_Y - 0.2, FACES)
reliefs(3, END_FRIEZE_Y - 0.3, CORE_X - 0.2, ENDS)
for x, y in shafts():
    sx, sy = math.copysign(1, x), math.copysign(1, y)
    with kit.frame(x, y, turn=0.0 if sy > 0 else 180.0):
        angel(SHAFT)
    if abs(x) == SHAFT_X[1]:
        with kit.frame(x, y, turn=90.0 if sx > 0 else 270.0):
            angel(SHAFT)
    turret(x, y)

kit.finish("arc_de_triomf", cell=1.0)
