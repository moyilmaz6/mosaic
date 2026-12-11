import math

import kit

BLUE, BLUE_SHADE, WHITE, GOLD, ROOF, DARK, GLASS = "azure", "azure_shade", "marble", "gold", "lead_shade", "anthracite", "glass"

AXIS = -0.12
CORE, OUT = 10.35, 20.7
WEST, EAST = -13.15, 15.3
ARM0, ARM1 = -4.1, 6.25
CHAPEL_X, CHAPEL_Y, CHAPEL_R = 15.525, 11.2, 5.175
PYLON0, PYLON1, FRONT = 3.65, 10.35, -19.1
APSE_R, SIDE_X, SIDE_R = 5.8, 7.15, 3.1
LOW, HIGH, RIDGE, NAVE = 12.5, 14.0, 17.8, 5.2
PLINTH = 0.7

FINS = [-12.0, -7.47, -2.91, 4.98]
FIN, FIN_END, PIER_END, FIN_TOP, FIN_FOOT = 1.2, 25.8, 27.5, 12.0, 9.4
CORNER_X0, CORNER_END, CORNER_PIER = 18.3, -18.4, -20.3
BLOCKS = [(-4.45, -1.8), (3.85, 6.5)]

LOWER = (1.3, 3.2, 5.6, 6.25)
UPPER = (1.3, 9.6, 11.0, 11.65)
APSE_WINDOW = (1.4, 4.0, 6.8, 7.5)
TRIPLE = (0.9, 6.6, 8.8, 9.25)

SMALL_DOMES = [(6.8, -9.5, HIGH), (6.75, 11.5, HIGH), (15.25, 1.0, 14.3)]
SMALL_DRUM, SMALL_TOP = 2.9, 18.0
SMALL_PEAR = [(3.0, 0.0), (3.15, 0.45), (3.18, 0.9), (3.0, 1.35), (2.6, 1.85), (1.95, 2.3), (1.2, 2.7), (0.7, 2.95), (0.5, 3.1),
              (0.78, 3.12), (0.78, 3.34), (0.45, 3.4), (0.55, 3.62), (0.95, 3.9), (1.12, 4.3), (1.05, 4.7), (0.75, 5.1),
              (0.4, 5.45), (0.18, 5.75), (0.0, 5.95)]
MAIN, MAIN_DRUM, MAIN_TOP = (0.0, 1.0), 4.6, 22.2
MAIN_PEAR = [(3.4, 23.0), (3.7, 23.6), (3.78, 24.3), (3.65, 25.0), (3.3, 25.7), (2.7, 26.4), (2.0, 27.0), (1.45, 27.5), (1.3, 27.8),
             (1.55, 27.82), (1.55, 28.1), (1.3, 28.12), (1.3, 30.3), (1.75, 30.35), (1.75, 30.7), (0.85, 30.8), (0.9, 31.1),
             (1.45, 31.5), (1.65, 32.0), (1.55, 32.6), (1.15, 33.2), (0.6, 33.75), (0.3, 34.1), (0.0, 34.4)]


def both(build):
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            build()


def arc(cx, cy, r, b0, b1, steps):
    return [(cx + r * math.sin(math.radians(b)), cy + r * math.cos(math.radians(b))) for b in (b0 + (b1 - b0) * i / steps for i in range(steps + 1))]


def half_disc(cx, cy, r, back=0.4, steps=16):
    return [(cx - r, cy - back)] + arc(cx, cy, r, -90.0, 90.0, steps) + [(cx + r, cy - back)]


def chapel_plan():
    return [(CORE - 0.2, ARM1 - 0.2), (OUT, ARM1 - 0.2)] + arc(CHAPEL_X, CHAPEL_Y, CHAPEL_R, 90.0, -90.0, 14)


def tangent(cx, cy, r, bearing, half=1.3):
    d = math.degrees(half / r)
    return arc(cx, cy, r, bearing - d, bearing + d, 1)


def roundel(u, z, r):
    return kit.trace(kit.Polygon(r, 16, x=u, y=z))


# Faces (a, b) with windows (u along the face or None for its middle, (width, sill, spring, crown)); planar first, then curved.
def windows():
    yield (PYLON1, FRONT), (PYLON0, FRONT), [(None, LOWER), (None, UPPER)]
    yield (PYLON1, WEST), (PYLON1, FRONT), [(None, LOWER), (None, UPPER)]
    yield (PYLON0, FRONT), (PYLON0, WEST), [(None, (1.1, 3.2, 5.4, 5.95)), (None, (1.1, 9.6, 10.9, 11.45))]
    yield (CORNER_X0, WEST), (PYLON1, WEST), [(None, (1.4, 3.2, 5.8, 6.5)), (None, (1.4, 8.4, 10.4, 11.1))]
    flank = [(8.7, APSE_WINDOW), (1.035, (1.5, 3.2, 6.0, 6.75)), (1.035, (1.3, 8.6, 10.6, 11.25)), (-5.19, (1.0, 5.0, 7.4, 7.9)), (-9.735, (1.0, 5.0, 7.4, 7.9))]
    yield (OUT, CHAPEL_Y), (OUT, WEST), [(CHAPEL_Y - y, w) for y, w in flank]
    for bearing in (-30.0, 15.0, 60.0):
        yield *tangent(CHAPEL_X, CHAPEL_Y, CHAPEL_R, bearing), [(None, APSE_WINDOW)]
    yield *tangent(SIDE_X, EAST, SIDE_R, 35.0, 1.0), [(None, (1.0, 4.2, 6.6, 7.1))]


PLANAR = 5


def axis_windows():
    door = (2.0, 0.0, 3.4, 4.4)
    bay = [(PYLON0, door), (PYLON0 - 1.75, TRIPLE), (PYLON0, TRIPLE), (PYLON0 + 1.75, TRIPLE), (PYLON0, (1.1, 10.6, 12.6, 13.15))]
    yield (PYLON0, WEST), (-PYLON0, WEST), bay
    for bearing in (-40.0, 0.0, 40.0):
        yield *tangent(0.0, EAST, APSE_R, bearing), [(None, APSE_WINDOW)]


OCULI = [((CORE, ARM1), (CORE, ARM0), 16.2, 0.65)]
EAST_OCULUS = ((-NAVE, EAST), (NAVE, EAST), 15.9, 0.7)


def gables():
    kit.gable(-NAVE, NAVE, WEST, EAST, HIGH, RIDGE - HIGH, BLUE, ROOF)
    with kit.frame(turn=90.0):
        kit.gable(-ARM1, -ARM0, -CORE, CORE, HIGH, RIDGE - HIGH, BLUE, ROOF)


def body():
    kit.box(-CORE, WEST, 0.0, CORE, EAST, HIGH, BLUE, top=ROOF)
    gables()
    kit.prism(half_disc(0.0, EAST, APSE_R), 0.0, LOW, BLUE, cap=ROOF)

    def side():
        kit.box(CORE - 0.2, WEST, 0.0, OUT, ARM1, LOW, BLUE, top=ROOF)
        kit.prism(chapel_plan(), 0.0, LOW, BLUE, cap=ROOF)
        kit.box(PYLON0, FRONT, 0.0, PYLON1, WEST + 0.2, LOW, BLUE, top=ROOF)
        kit.prism(half_disc(SIDE_X, EAST, SIDE_R), 0.0, LOW, BLUE, cap=ROOF)
        fin = [(OUT - 0.2, 0.0), (FIN_END, 0.0), (FIN_END, FIN_FOOT), (OUT - 0.2, FIN_TOP)]
        for yc in FINS:
            kit.prism(fin, yc - FIN, yc + FIN, BLUE, axis="y", edges=[BLUE, BLUE, ROOF, BLUE])
            kit.box(FIN_END - 0.1, yc - FIN, 0.0, PIER_END, yc + FIN, FIN_FOOT, BLUE)
        corner = [(WEST + 0.2, 0.0), (CORNER_END, 0.0), (CORNER_END, FIN_FOOT), (WEST + 0.2, FIN_TOP)]
        kit.prism(corner, CORNER_X0, OUT, BLUE, axis="x", edges=[BLUE, BLUE, ROOF, BLUE])
        kit.box(CORNER_X0, CORNER_PIER, 0.0, OUT, CORNER_END + 0.1, FIN_FOOT, BLUE)

    both(side)


def cut_windows(faces):
    for a, b, items in faces:
        with kit.side(a, b) as length:
            for u, w in items:
                kit.hole(kit.opening(*w, u=length / 2 if u is None else u), 1.0 if w[1] <= 0 else 0.7, BLUE_SHADE, GLASS)


def cuts():
    def side():
        cut_windows(windows())
        for yc in FINS:
            with kit.side((OUT, yc + FIN), (FIN_END, yc + FIN)):
                kit.hole(kit.opening(3.9, 0.0, 4.6, 6.55, u=2.6), 2 * FIN + 1.0, BLUE_SHADE, BLUE_SHADE)
        with kit.side((OUT, WEST), (OUT, CORNER_END)) as length:
            kit.hole(kit.opening(3.9, 0.0, 4.6, 6.55, u=length / 2), 2 * FIN + 1.0, BLUE_SHADE, BLUE_SHADE)
        for a, b, z, r in OCULI:
            with kit.side(a, b) as length:
                kit.hole(roundel(length / 2, z, r), 0.6, BLUE_SHADE, GLASS)

    both(side)
    cut_windows(axis_windows())
    a, b, z, r = EAST_OCULUS
    with kit.side(a, b) as length:
        kit.hole(roundel(length / 2, z, r), 0.6, BLUE_SHADE, GLASS)


def dress_windows(faces, planar):
    for k, (a, b, items) in enumerate(faces):
        proud = 0.14 if k < planar else 0.4
        with kit.side(a, b) as length:
            for u, w in items:
                u = length / 2 if u is None else u
                if w[1] > 0:
                    kit.surround(kit.opening(*w, u=u), 0.24, proud, WHITE)
                    kit.relief(u - 0.45, u + 0.45, w[3] + 0.3, w[3] + 0.75, proud + 0.06, GOLD, bottom=True)


def frames():
    def side():
        dress_windows(windows(), PLANAR)
        for a, b, z, r in OCULI:
            with kit.side(a, b) as length:
                kit.surround(roundel(length / 2, z, r), 0.3, 0.2, WHITE)

    both(side)
    dress_windows(axis_windows(), 1)
    a, b, z, r = EAST_OCULUS
    with kit.side(a, b) as length:
        kit.surround(roundel(length / 2, z, r), 0.3, 0.2, WHITE)


def column(x, y, z0, z1, r=0.36):
    kit.box(x - 0.48, y - 0.48, 0.0, x + 0.48, y + 0.48, z0, ROOF)
    kit.cylinder(r, z0, z1, WHITE, x, y, segments=12, top=0.9 * r)
    kit.lathe([(0.9 * r, z1), (1.45 * r, z1 + 0.4), (1.6 * r, z1 + 0.6), (0.0, z1 + 0.6)], GOLD, x, y, segments=12)


# An Orthodox cross h tall from z, its bars t thick, its arms across x.
def cross(x, y, z, h, t):
    kit.box(x - t / 2, y - t / 2, z, x + t / 2, y + t / 2, z + h, GOLD)
    kit.box(x - 0.26 * h, y - t / 2, z + 0.66 * h - t / 2, x + 0.26 * h, y + t / 2, z + 0.66 * h + t / 2, GOLD)
    kit.box(x - 0.14 * h, y - t / 2, z + 0.86 * h - t / 2, x + 0.14 * h, y + t / 2, z + 0.86 * h + t / 2, GOLD)
    kit.bar((x - 0.17 * h, y, z + 0.36 * h), (x + 0.17 * h, y, z + 0.26 * h), t / 2, GOLD)


def finial(x, y, z, h):
    kit.lathe([(0.3 * h, z), (0.32 * h, z + 0.15 * h), (0.12 * h, z + 0.3 * h), (0.26 * h, z + 0.55 * h), (0.0, z + h)], GOLD, x, y, segments=8)


def pylon():
    xm = (PYLON0 + PYLON1) / 2
    kit.box(PYLON0, FRONT - 0.15, 0.0, PYLON1 + 0.15, WEST, PLINTH, ROOF)
    for x in (PYLON0 + 0.5, PYLON0 + 1.35, PYLON1 - 1.35, PYLON1 - 0.5):
        column(x, FRONT - 0.42, PLINTH, 7.9)
    for y in (FRONT + 0.5, FRONT + 1.35):
        column(PYLON1 + 0.42, y, PLINTH, 7.9)
    kit.box(PYLON0, FRONT - 0.95, 8.5, PYLON1 + 0.95, FRONT + 2.1, 9.3, WHITE)
    for x0 in (PYLON0, PYLON1 - 0.9):
        kit.box(x0, FRONT - 0.25, 9.3, x0 + 0.9, FRONT + 0.1, LOW - 0.6, WHITE)
    for y0 in (FRONT, WEST - 0.9):
        kit.box(PYLON1 - 0.1, y0, 9.3, PYLON1 + 0.25, y0 + 0.9, LOW - 0.6, WHITE)
    kit.box(PYLON0, FRONT - 0.45, LOW - 0.6, PYLON1 + 0.45, WEST, LOW - 0.02, WHITE)
    kit.vault(PYLON0, PYLON1, FRONT, WEST, LOW, 2.8, DARK, along="x", end=BLUE)
    kit.box(xm - 2.9, FRONT - 0.1, LOW, xm + 2.9, FRONT + 1.2, 15.9, WHITE)
    kit.box(xm - 3.1, FRONT - 0.3, 15.9, xm + 3.1, FRONT + 1.3, 16.25, WHITE)
    crown = [(1.6, 16.25), (1.6, 17.6), (1.2, 18.2), (0.6, 18.55), (0.0, 18.65)]
    kit.prism([(xm + x, z) for x, z in crown] + [(xm - x, z) for x, z in reversed(crown[:-1])], FRONT, FRONT + 1.0, WHITE, axis="y")
    with kit.side((PYLON1, FRONT - 0.1), (PYLON0, FRONT - 0.1)) as length:
        kit.relief(length / 2 - 1.6, length / 2 + 1.6, 12.9, 15.6, 0.06, BLUE)
        kit.relief(length / 2 - 0.6, length / 2 + 0.6, 13.1, 15.3, 0.14, GOLD)
    with kit.side((PYLON1, FRONT), (PYLON0, FRONT)) as length:
        kit.relief(length / 2 - 0.55, length / 2 + 0.55, 16.5, 17.8, 0.12, GOLD)
    for x in (xm - 2.6, xm + 2.6):
        finial(x, FRONT + 0.4, 16.25, 1.2)
    cross(xm, FRONT + 0.5, 18.5, 1.9, 0.3)


def pier(face, yc):
    kit.box(face - 1.9, yc - FIN - 0.1, 0.0, face + 0.12, yc + FIN + 0.1, PLINTH, ROOF)
    for dy in (-0.7, 0.7):
        column(face + 0.3, yc + dy, PLINTH, 7.9, 0.32)
    kit.box(face - 2.0, yc - FIN - 0.15, 8.5, face + 0.75, yc + FIN + 0.15, FIN_FOOT + 0.3, WHITE)
    kit.box(face - 1.6, yc - 0.85, FIN_FOOT + 0.3, face - 0.1, yc + 0.85, 10.9, DARK)
    kit.box(face - 1.75, yc - 1.0, 10.9, face + 0.05, yc + 1.0, 11.2, WHITE)
    kit.needle(face - 0.9, yc, 11.2, 13.2, 1.15, GOLD, sides=4)


def lower_dress():
    kit.box(CORE, WEST - 0.12, 0.0, OUT + 0.12, ARM1, PLINTH, ROOF)
    for plan in (chapel_plan(), half_disc(SIDE_X, EAST, SIDE_R)):
        kit.prism(kit.offset(plan, 0.12), 0.0, PLINTH, ROOF)
        kit.prism(kit.offset(plan, 0.3), LOW - 0.6, LOW - 0.02, WHITE)
    kit.box(CORE, WEST - 0.3, LOW - 0.6, OUT + 0.3, ARM1, LOW - 0.02, WHITE)
    for y0, y1 in BLOCKS:
        kit.box(18.2, y0, PLINTH, OUT + 0.3, y1, LOW - 0.6, WHITE)
    kit.lean_to(CORE, OUT, WEST, ARM0, LOW, 1.4, BLUE, ROOF, "+x")
    kit.vault(CORE - 0.3, 15.9, -3.7, 5.8, LOW, 2.5, DARK, along="x", end=BLUE)
    kit.dome(4.65, LOW, 2.7, DARK, x=15.25, y=1.0, segments=32, steps=8)
    kit.loft([(LOW, chapel_plan()), (14.6, kit.offset(chapel_plan(), -2.6))], ROOF, cap=ROOF, smooth=False)
    kit.hood(SIDE_X - SIDE_R, SIDE_X + SIDE_R, EAST, LOW, 1.8, SIDE_R, DARK, steps=10, rings=5)
    for yc in FINS:
        pier(PIER_END, yc)
    with kit.frame(x=(CORNER_X0 + OUT) / 2, y=CORNER_PIER, turn=90.0):
        pier(0.0, 0.0)
    pylon()


def drum(x, y, z0, z1, apothem, window):
    r = apothem / math.cos(math.radians(22.5))
    width, sill, head = window
    kit.openings(kit.Polygon(r, 8, start=22.5, x=x, y=y), 8, z0, z1, width, sill, head, BLUE, GLASS, depth=0.35, back=0.6, arch=True)
    for k in range(8):
        b = 22.5 + 45.0 * k
        with kit.frame(x + r * math.sin(math.radians(b)), y + r * math.cos(math.radians(b)), turn=b):
            kit.box(-0.32, -0.4, z0, 0.32, 0.18, z1, WHITE)
    kit.prism(kit.trace(kit.Polygon(r + 0.4, 8, start=22.5, x=x, y=y)), z1, z1 + 0.4, WHITE)


def small_cupola(x, y, z0):
    drum(x, y, z0, SMALL_TOP, SMALL_DRUM, (0.85, z0 + 0.8, SMALL_TOP - 0.45))
    base = SMALL_TOP + 0.4
    kit.lathe([(r, base + z) for r, z in SMALL_PEAR], GOLD, x, y, segments=32)
    cross(x, y, base + 5.85, 3.0, 0.38)


def main_cupola():
    x, y = MAIN
    drum(x, y, HIGH, MAIN_TOP, MAIN_DRUM, (1.2, 18.4, 21.6))
    kit.prism(kit.trace(kit.Polygon(3.75, 16, x=x, y=y)), MAIN_TOP + 0.4, 23.0, WHITE)
    kit.lathe(MAIN_PEAR, GOLD, x, y, segments=40)
    cross(x, y, 34.3, 4.7, 0.5)


def frontispiece():
    half = [(5.2, HIGH), (5.2, 14.6), (4.2, 14.6), (4.2, 15.6), (3.6, 15.9), (3.2, 16.7), (2.4, 17.1), (2.0, 18.0), (1.2, 18.4), (1.2, 19.2)]
    kit.prism(half + [(-x, z) for x, z in reversed(half)], WEST - 0.8, WEST + 0.1, WHITE, axis="y")
    with kit.side((NAVE, WEST - 0.8), (-NAVE, WEST - 0.8)) as length:
        for u in (length / 2 - 2.6, length / 2 + 2.6):
            kit.relief(u - 0.7, u + 0.7, 14.8, 16.4, 0.08, BLUE)
        kit.relief(length / 2 - 1.5, length / 2 + 1.5, 14.8, 17.6, 0.06, BLUE)
        kit.relief(length / 2 - 0.85, length / 2 + 0.85, 15.0, 17.3, 0.16, GOLD)
    for x in (-4.2, 4.2):
        cross(x, WEST - 0.35, 15.6, 1.4, 0.28)
    kit.statue(0.0, WEST - 0.35, 19.2, 2.4, GOLD, width=1.3)
    kit.bar((0.35, WEST - 0.35, 20.4), (0.9, WEST - 0.35, 22.0), 0.12, GOLD)


def porch():
    kit.box(-2.1, WEST - 1.9, 0.0, 2.1, WEST, 0.3, ROOF)
    for x in (-1.55, 1.55):
        column(x, WEST - 1.5, 0.3, 3.7, 0.3)
    kit.box(-2.15, WEST - 1.95, 4.2, 2.15, WEST, 4.75, WHITE)
    with kit.frame(turn=180.0):
        kit.gable(-2.25, 2.25, -WEST, -WEST + 2.05, 4.75, 1.2, WHITE, ROOF)
    cross(0.0, WEST - 1.9, 5.95, 1.3, 0.25)


def east_end():
    plan = half_disc(0.0, EAST, APSE_R)
    kit.prism(kit.offset(plan, 0.12), 0.0, PLINTH, ROOF)
    kit.prism(kit.offset(plan, 0.3), LOW - 0.6, LOW - 0.02, WHITE)
    kit.hood(-APSE_R, APSE_R, EAST, LOW, 2.4, APSE_R, DARK, steps=12, rings=6)
    kit.box(-CORE - 0.3, WEST - 0.3, HIGH - 0.5, CORE + 0.3, EAST + 0.3, HIGH - 0.02, WHITE)


with kit.frame(x=AXIS):
    kit.carve(body, cuts)
    frames()
    both(lower_dress)
    east_end()
    frontispiece()
    porch()
    main_cupola()
    for x, y, z in SMALL_DOMES:
        small_cupola(x, y, z)
        small_cupola(-x, y, z)

kit.finish("st_michaels")
