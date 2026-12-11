import math

import kit

STONE, DARK, WALL, WALL_SHADE, COPPER, ROOF, FIGURE = "anthracite", "bronze_dark", "limestone", "limestone_shade", "emerald", "lead", "piperno"

HX, FRONT, BACK = 4.25, -5.0, 5.35
OUTLINE_FRONT = -5.37

PLINTH, COLUMN_TOP, LOWER_TOP = 1.1, 3.55, 4.3
UPPER_BASE, UPPER_COLUMNS, FRIEZE, CORNICE_TOP = 4.75, 6.55, 7.1, 7.85
EAVES, ROOF_RISE = 7.5, 1.8

COLUMNS = (0.95, 2.85, 3.85)
DOOR_W, DOOR_CROWN = 1.15, 2.7
WINDOWS = (1.48, 2.32)
WINDOW_W, WINDOW_SILL, WINDOW_CROWN = 0.62, 1.15, 2.95
NICHE, NICHE_W, NICHE_CROWN = 3.35, 0.66, 3.2

DRUM_Y, DRUM_H, DRUM_C = -2.05, 2.6, 0.9
DRUM_TOP, DRUM_CORNICE = 10.55, 10.85
DOME_H, DOME_RISE = 2.52, 1.85
DOME = [(1.0, 0.0), (0.99, 0.12), (0.955, 0.3), (0.89, 0.48), (0.79, 0.65), (0.66, 0.79), (0.52, 0.9), (0.42, 0.97), (0.36, 1.0)]
LANTERN_R, LANTERN_BASE, LANTERN_TOP = 0.95, DOME_RISE + DRUM_CORNICE - 0.05, 14.15
LANTERN_CORNICE = 14.4
CUPOLA = [(1.05, 0.0), (1.03, 0.2), (0.93, 0.45), (0.72, 0.65), (0.42, 0.8), (0.15, 0.87), (0.0, 0.88)]
OCULUS_Z, OCULUS_R = 8.85, 0.55


def chamfered(h, c, y=0.0):
    return [(h - c, y - h), (h, y - h + c), (h, y + h - c), (h - c, y + h), (-h + c, y + h), (-h, y + h - c), (-h, y - h + c), (-h + c, y - h)]


def arched(width, sill, crown, u):
    return kit.opening(width, sill, crown - width / 2, crown, u=u, steps=8)


def front_u(x):
    return HX - x


def body():
    plan = [(-HX, FRONT), (HX, FRONT), (HX, BACK), (-HX, BACK)]
    kit.prism(plan, 0.0, EAVES, WALL, edges=[STONE, WALL, WALL, WALL])


def body_cuts():
    with kit.side((HX, FRONT), (-HX, FRONT)):
        kit.hole(arched(DOOR_W, -0.1, DOOR_CROWN, front_u(0.0)), 0.7, STONE, DARK)
        for s in (1, -1):
            for x in WINDOWS:
                kit.hole(arched(WINDOW_W, WINDOW_SILL, WINDOW_CROWN, front_u(s * x)), 0.45, STONE, DARK)
            kit.hole(arched(NICHE_W, WINDOW_SILL, NICHE_CROWN, front_u(s * NICHE)), 0.3, STONE, STONE)
        kit.hole(arched(1.15, UPPER_BASE + 0.05, 6.35, front_u(0.0)), 0.35, STONE, STONE)
    with kit.side((-HX, FRONT), (-HX, BACK)):
        for y in (-2.9, 0.5):
            kit.hole(kit.trace(kit.Polygon(0.42, 16, x=y - FRONT, y=6.2)), 0.4, WALL_SHADE, DARK)
            kit.hole([(y - FRONT - 0.55, 2.7), (y - FRONT + 0.55, 2.7), (y - FRONT + 0.55, 4.7), (y - FRONT - 0.55, 4.7)], 0.08, WALL_SHADE, WALL_SHADE)
    with kit.side((-HX, BACK), (HX, BACK)):
        for x in (-1.0, 1.0):
            kit.hole([(x + HX - 0.6, 3.0), (x + HX + 0.6, 3.0), (x + HX + 0.6, 5.1), (x + HX - 0.6, 5.1)], 0.08, WALL_SHADE, WALL_SHADE)


def side_walls():
    with kit.side((-HX, FRONT), (-HX, BACK)) as length:
        for y in (FRONT + 0.3, -1.2, 2.3, BACK - 0.3):
            u = y - FRONT
            kit.relief(u - 0.28, u + 0.28, 0.0, 7.05, 0.14, WALL)
        kit.relief(0.0, length, 0.0, 0.55, 0.1, WALL)
    with kit.side((-HX, BACK), (HX, BACK)) as length:
        for x in (-4.0, -2.0, 0.0, 2.0, 3.95):
            u = x + HX
            kit.relief(u - 0.28, u + 0.28, 0.0, 7.05, 0.14, WALL)
        kit.relief(0.0, length, 0.0, 0.55, 0.1, WALL)
    line = [(-HX, FRONT), (-HX, BACK), (HX, BACK)]
    kit.strip(line, -0.05, 0.3, 7.05, 7.25, WALL, base=WALL, cap=WALL)
    kit.strip(line, -0.05, 0.42, 7.25, EAVES, STONE, base=STONE, cap=STONE)


def facade():
    def at_front(u0, u1, z0, z1, out, colour=STONE):
        with kit.side((HX, FRONT), (-HX, FRONT)):
            kit.relief(front_u(u1), front_u(u0), z0, z1, out, colour, bottom=True)

    at_front(-HX, HX, 0.0, 0.22, 0.42)
    for s in (1, -1):
        for x in COLUMNS:
            at_front(s * x - 0.3, s * x + 0.3, 0.0, PLINTH, 0.42)
            at_front(s * x - 0.17, s * x + 0.17, 0.35, 0.8, 0.5)
            kit.column(s * x, FRONT - 0.2, PLINTH, COLUMN_TOP - PLINTH, 0.18, STONE)
        for x in WINDOWS:
            kit.prism(kit.trace(kit.Polygon(0.24, 12, x=s * x, y=3.25)), FRONT, FRONT - 0.12, STONE, axis="y")
        kit.statue(s * NICHE, FRONT + 0.1, WINDOW_SILL + 0.05, 1.75, FIGURE, squash=0.7, width=0.9)
    for u0, u1 in kit.spans(-HX, HX, [(s * x - 0.3, s * x + 0.3) for x in COLUMNS for s in (1, -1)] + [(-DOOR_W / 2 - 0.1, DOOR_W / 2 + 0.1)]):
        at_front(u0, u1, 0.0, PLINTH, 0.2)
        if u1 - u0 > 0.6:
            at_front(u0 + 0.12, u1 - 0.12, 0.32, 0.86, 0.28)
    at_front(-HX, HX, COLUMN_TOP, LOWER_TOP - 0.18, 0.38)
    for s in (1, -1):
        for x in COLUMNS:
            at_front(s * x - 0.28, s * x + 0.28, COLUMN_TOP, LOWER_TOP - 0.18, 0.46)
    for k in range(15):
        x = -HX + 0.28 + k * (2 * HX - 0.56) / 14
        kit.prism(kit.trace(kit.Polygon(0.13, 8, x=x, y=3.84)), FRONT - 0.37, FRONT - 0.47, STONE, axis="y")
    at_front(-HX, HX, LOWER_TOP - 0.18, LOWER_TOP, 0.55)
    at_front(-HX, HX, LOWER_TOP, UPPER_BASE, 0.22)

    for s in (1, -1):
        kit.column(s * 0.8, FRONT - 0.18, UPPER_BASE, UPPER_COLUMNS - UPPER_BASE, 0.14, STONE)
        at_front(s * 2.25 - 0.75, s * 2.25 + 0.75, UPPER_BASE, 5.85, 0.3)
        with kit.side((HX, FRONT), (-HX, FRONT)):
            u = front_u(s * 2.25)
            kit.prism(kit.segmental(u - 0.75, u + 0.75, 5.85, 0.45), -0.05, 0.3, STONE, axis="y")
            for du in (-0.45, 0.0, 0.45):
                kit.statue(u + du, 0.2, 6.25, 0.75 if du else 0.85, FIGURE, squash=0.7)
            for du in (-0.38, 0.12, 0.45):
                kit.statue(u + du, 0.38, UPPER_BASE + 0.1, 0.95, FIGURE, squash=0.45)
            kit.relief(front_u(s * 3.25) - 0.22, front_u(s * 3.25) + 0.22, UPPER_BASE, 5.45, 0.3, STONE)
            kit.relief(front_u(s * 3.95) - 0.25, front_u(s * 3.95) + 0.25, UPPER_BASE, 5.2, 0.32, STONE)
        kit.needle(s * 3.25, FRONT - 0.15, 5.45, 6.75, 0.17, STONE, sides=4)
        kit.statue(s * 3.95, FRONT - 0.17, 5.2, 1.25, FIGURE, squash=0.7)
    at_front(-1.05, 1.05, UPPER_COLUMNS, 6.85, 0.36)
    with kit.side((HX, FRONT), (-HX, FRONT)):
        u = front_u(0.0)
        kit.prism([(u - 1.05, 6.85), (u + 1.05, 6.85), (u, 7.15)], -0.05, 0.36, STONE, axis="y")
        kit.box(u - 0.06, -0.36, UPPER_BASE + 0.3, u + 0.06, -0.22, 6.15, STONE)
        kit.box(u - 0.38, -0.36, 5.66, u + 0.38, -0.22, 5.78, STONE)
        for du, h in ((-0.33, 0.95), (0.0, 1.15), (0.33, 0.95)):
            kit.statue(u + du, -0.1, UPPER_BASE + 0.1, h, FIGURE, squash=0.6)
    at_front(-HX, HX, FRIEZE, 7.55, 0.38)
    at_front(-HX - 0.05, HX, 7.55, CORNICE_TOP, 0.6)


def roof():
    kit.hip(-HX - 0.3, HX, FRONT + 0.05, BACK + 0.3, EAVES, ROOF_RISE, ROOF)


def drum():
    kit.prism(chamfered(DRUM_H, DRUM_C, DRUM_Y), 7.2, DRUM_TOP, WALL)


def drum_dress():
    kit.prism(chamfered(DRUM_H + 0.12, DRUM_C + 0.05, DRUM_Y), DRUM_TOP - 0.3, DRUM_TOP, STONE)
    kit.loft(
        [
            (DRUM_TOP, chamfered(DRUM_H + 0.12, DRUM_C + 0.05, DRUM_Y)),
            (DRUM_TOP, chamfered(DRUM_H + 0.3, DRUM_C + 0.12, DRUM_Y)),
            (DRUM_CORNICE, chamfered(DRUM_H + 0.3, DRUM_C + 0.12, DRUM_Y)),
        ],
        STONE,
        cap=STONE,
        smooth=False,
    )
    with kit.side((-DRUM_H, DRUM_Y + DRUM_H - DRUM_C), (-DRUM_H, DRUM_Y - DRUM_H + DRUM_C)) as length:
        kit.relief(length / 2 - 0.8, length / 2 + 0.8, 8.9, 10.05, 0.12, STONE, bottom=True)


DRUM_FRONT = ((DRUM_H - DRUM_C, DRUM_Y - DRUM_H), (-DRUM_H + DRUM_C, DRUM_Y - DRUM_H))


def gable_cuts():
    with kit.side(*DRUM_FRONT) as length:
        kit.hole(kit.trace(kit.Polygon(OCULUS_R, 20, x=length / 2, y=OCULUS_Z)), 0.4, WALL_SHADE, DARK)


def gable_dress():
    with kit.side(*DRUM_FRONT) as length:
        u = length / 2
        kit.surround(kit.trace(kit.Polygon(OCULUS_R, 20, x=u, y=OCULUS_Z)), 0.22, 0.16, STONE)
        for du in (-0.95, 0.95):
            kit.statue(u + du, 0.18, OCULUS_Z - 0.75, 0.85, FIGURE, squash=0.6)
        kit.relief(u - 0.07, u + 0.07, OCULUS_Z + 0.5, OCULUS_Z + 1.65, 0.14, STONE)
        kit.relief(u - 0.42, u + 0.42, OCULUS_Z + 1.25, OCULUS_Z + 1.37, 0.14, STONE)
        kit.relief(u - 0.09, u + 0.09, OCULUS_Z + 0.75, OCULUS_Z + 1.2, 0.22, STONE)


# Faces between rings of equal point count, each side its own smooth strip so corners stay sharp.
def facets(rings, colour):
    n = len(rings[0][1])
    for j in range(n):
        k = (j + 1) % n
        with kit.welded():
            for (z0, p0), (z1, p1) in zip(rings, rings[1:]):
                quad = [(*p0[j], z0), (*p0[k], z0), (*p1[k], z1), (*p1[j], z1)]
                mx, my = (p0[j][0] + p0[k][0]) / 2, (p0[j][1] + p0[k][1]) / 2 - DRUM_Y
                d0, d1 = math.hypot(mx, my), math.hypot((p1[j][0] + p1[k][0]) / 2, (p1[j][1] + p1[k][1]) / 2 - DRUM_Y)
                kit.face(quad, (mx / d0 * (z1 - z0), my / d0 * (z1 - z0), d0 - d1), colour, smooth=True)


def dome():
    rings = [(DRUM_CORNICE + DOME_RISE * t, chamfered(DOME_H * s, DRUM_C * DOME_H / DRUM_H * s, DRUM_Y)) for s, t in DOME]
    facets(rings, COPPER)
    kit.prism(rings[-1][1], rings[-1][0] - 0.02, rings[-1][0], COPPER)
    for k, (cx, cy) in enumerate(chamfered(1.0, DRUM_C / DRUM_H)):
        pts = [(cx * DOME_H * s * 1.01, DRUM_Y + (cy) * DOME_H * s * 1.01, DRUM_CORNICE + DOME_RISE * t + 0.02) for s, t in DOME]
        for p, q in zip(pts, pts[1:]):
            kit.bar(p, q, 0.07, COPPER, sides=4)


def lantern():
    kit.cylinder(LANTERN_R + 0.08, LANTERN_BASE, LANTERN_BASE + 0.25, WALL, y=DRUM_Y, segments=16)
    kit.openings(kit.Arc(LANTERN_R, y=DRUM_Y), 8, LANTERN_BASE + 0.25, LANTERN_TOP, 0.5, LANTERN_BASE + 0.35, LANTERN_TOP - 0.2, WALL, DARK, depth=0.15, back=0.3, arch=True)
    for k in range(8):
        t = 2 * math.pi * (k + 0.5) / 8
        with kit.frame(LANTERN_R * math.sin(t), DRUM_Y + LANTERN_R * math.cos(t), turn=math.degrees(t)):
            kit.box(-0.1, -0.05, LANTERN_BASE + 0.25, 0.1, 0.1, LANTERN_TOP, WALL)
    kit.lathe([(LANTERN_R - 0.05, LANTERN_TOP), (LANTERN_R + 0.15, LANTERN_TOP), (LANTERN_R + 0.33, LANTERN_CORNICE - 0.08), (LANTERN_R + 0.33, LANTERN_CORNICE)], STONE, y=DRUM_Y, segments=16)
    kit.lathe([(r, LANTERN_CORNICE + z) for r, z in CUPOLA], COPPER, y=DRUM_Y, segments=16)


# A seated figure on (x, y, z) facing -y, `height` tall, its left elbow on its knee and its cheek on that hand.
def seated(x, y, z, height, colour):
    s = height / 1.0
    with kit.frame(x, y, z):
        kit.box(-0.26 * s, -0.12 * s, 0.0, 0.26 * s, 0.22 * s, 0.12 * s, colour)
        kit.box(-0.2 * s, -0.02 * s, 0.12 * s, 0.2 * s, 0.22 * s, 0.4 * s, colour)
        kit.box(-0.19 * s, -0.36 * s, 0.38 * s, 0.19 * s, 0.06 * s, 0.53 * s, colour)
        kit.box(-0.18 * s, -0.44 * s, 0.12 * s, 0.18 * s, -0.26 * s, 0.46 * s, colour)
        kit.box(-0.2 * s, -0.5 * s, 0.12 * s, 0.2 * s, -0.36 * s, 0.2 * s, colour)
        kit.bar((0.0, 0.08 * s, 0.48 * s), (0.02 * s, -0.04 * s, 0.86 * s), 0.17 * s, colour, sides=8)
        kit.lathe([(0.0, 0.84 * s)] + [(0.1 * s * math.sin(math.pi * i / 6), 0.95 * s - 0.11 * s * math.cos(math.pi * i / 6)) for i in range(1, 6)] + [(0.0, 1.06 * s)], colour, x=0.08 * s, y=-0.12 * s, segments=8)
        kit.bar((0.19 * s, 0.0, 0.8 * s), (0.15 * s, -0.3 * s, 0.55 * s), 0.055 * s, colour, sides=6)
        kit.bar((0.15 * s, -0.3 * s, 0.55 * s), (0.12 * s, -0.16 * s, 0.9 * s), 0.05 * s, colour, sides=6)
        kit.bar((-0.2 * s, 0.0, 0.8 * s), (-0.18 * s, -0.22 * s, 0.56 * s), 0.055 * s, colour, sides=6)
        kit.bar((-0.18 * s, -0.22 * s, 0.56 * s), (-0.12 * s, -0.4 * s, 0.56 * s), 0.05 * s, colour, sides=6)


def crown():
    top = LANTERN_CORNICE + CUPOLA[-1][1]
    kit.box(-0.3, DRUM_Y - 0.3, top - 0.1, 0.3, DRUM_Y + 0.3, top + 0.12, FIGURE)
    seated(0.0, DRUM_Y + 0.05, top + 0.12, 0.95, FIGURE)
    cx, cy, h = 0.22, DRUM_Y + 0.3, 1.45
    kit.box(cx - 0.05, cy - 0.05, top + 0.1, cx + 0.05, cy + 0.05, top + 0.12 + h, DARK)
    kit.box(cx - 0.32, cy - 0.05, top + 0.12 + 0.68 * h, cx + 0.32, cy + 0.05, top + 0.12 + 0.68 * h + 0.1, DARK)


def steps():
    kit.box(-0.95, OUTLINE_FRONT - 0.45, 0.0, 0.95, FRONT - 0.2, 0.15, FIGURE)


kit.carve(body, body_cuts)
side_walls()
facade()
roof()
kit.carve(drum, gable_cuts)
drum_dress()
gable_dress()
dome()
lantern()
crown()
steps()

kit.finish("boim_chapel")
