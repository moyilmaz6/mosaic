from contextlib import contextmanager

import kit

BRICK, BACK, STONE, SHADE, VOID, GILT = "ochre", "terracotta", "travertine", "travertine_shade", "void", "gilt"

AXIS = (-0.18, -0.58)
SKEW = -1.0

HALF = 6.8
PLINTH, PLINTH_HALF = 0.9, 6.95
SHAFT_TOP = 50.5

STRIP_U, STRIP_W = 3.55, 2.8
TIERS = [(23.0, 26.3, 34.6), (35.6, 38.9, 46.2)]
ARCADE_U, ARCADE_W = 0.72, 1.0
CELL_U, CELL_Z, BAR = 1.4, 2.0, 0.22
NET_DEPTH, CELL_DEPTH = 0.12, 0.45

PAIRED = (25.2, 30.8, 36.2, 41.6)
SINGLE = (19.6,)
SLITS = (8.6, 14.0)
CATHEDRAL_ROOF = 26.0
FRIEZE, FRIEZE_PITCH = (46.9, 48.9, 49.6), 1.1

LEDGE, BELL_FOOT, BELL_HALF = 50.9, 51.9, 6.6
BELL_TOP, CORNICE_TOP, PARAPET_TOP = 58.6, 59.1, 60.45
SIDE_BAYS, SIDE_W = (2.65, 4.6), 1.15
PIERS = (1.6, 3.62)
OCULUS_Z = 57.35

CLOCK_HALF, CLOCK_TOP, TERRACE = 3.75, 64.6, 65.3
STARS_HALF, STARS_TOP = 3.0, 74.4
ROUND_BASE, ROUND_R, ROUND_TOP = 76.0, 2.25, 80.2
PLUME_R, PLUME_TOP = 1.45, 84.8
DOME_Z, DOME_R = 85.2, 1.5
TINAJA_Z, TINAJA_R = 87.8, 0.72
FIGURE_FOOT, FIGURE, LABARUM_TOP = 88.5, 3.5, 94.69


def square(h):
    return [(-h, -h), (h, -h), (h, h), (-h, h)]


def rect(u0, u1, z0, z1):
    return [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]


def arch(u, width, sill, spring):
    return kit.opening(width, sill, spring, spring + width / 2, u=u)


# Inside: u along face k (k quarter turns clockwise from the +y face) from its centre, y out of it, z up.
@contextmanager
def face(k, half=HALF):
    with kit.frame(turn=90.0 * k), kit.side((-half, half), (half, half)), kit.frame(x=half):
        yield


# The convex polygon `points` (u, z) cut to the rectangle u0..u1, z0..z1.
def clip(points, u0, u1, z0, z1):
    for axis, bound, keep in ((0, u0, 1), (0, u1, -1), (1, z0, 1), (1, z1, -1)):
        out = []
        for a, b in zip(points, points[1:] + points[:1]):
            ina, inb = keep * (a[axis] - bound) >= 0, keep * (b[axis] - bound) >= 0
            if ina:
                out.append(a)
            if ina != inb:
                t = (bound - a[axis]) / (b[axis] - a[axis])
                out.append((a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])))
        points = out
        if len(points) < 3:
            return []
    return points


def area(points):
    return abs(sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))) / 2


def sebka(uc, z0, z1):
    u0, u1 = uc - STRIP_W / 2, uc + STRIP_W / 2
    kit.hole(rect(u0, u1, z0, z1), NET_DEPTH, BRICK, BRICK)
    du, dz = CELL_U / 2 - BAR, CELL_Z / 2 - BAR * CELL_Z / CELL_U
    rows = round((z1 - z0) / (CELL_Z / 2)) + 1
    for j in range(rows):
        z = z0 + j * CELL_Z / 2
        shift = 0.0 if j % 2 else CELL_U / 2
        for i in range(-3, 4):
            u = uc + shift + i * CELL_U
            cell = clip([(u, z - dz), (u + du, z), (u, z + dz), (u - du, z)], u0 + BAR, u1 - BAR, z0 + BAR, z1 - BAR)
            if cell and area(cell) > 0.08:
                kit.hole(cell, CELL_DEPTH, BACK, BACK)


def tier(uc, foot, net, top):
    for s in (-1, 1):
        kit.hole(arch(uc + s * ARCADE_U, ARCADE_W, foot, net - ARCADE_W / 2 - 0.15), 0.4, BACK, BACK)
    sebka(uc, net, top)


def window(sill, lights):
    kit.hole(kit.opening(2.3, sill, sill + 2.9, sill + 3.9), 0.2, BACK, BACK)
    for u in lights:
        width = 0.8 if len(lights) > 1 else 1.0
        kit.hole(arch(u, width, sill + 0.15, sill + 2.45 - width / 2), 1.0, BACK, VOID)


def shaft_cuts():
    for k in range(4):
        with face(k):
            for s in (-1, 1):
                for foot, net, top in TIERS:
                    tier(s * STRIP_U, foot, net, top)
            for sill in PAIRED:
                window(sill, (-0.5, 0.5))
            for sill in SINGLE:
                window(sill, (0.0,))
            for sill in SLITS:
                kit.hole(arch(0.0, 0.7, sill, sill + 1.6), 0.8, BACK, VOID)
            sill, spring, crown = FRIEZE
            for i in range(11):
                kit.hole(kit.opening(0.8, sill, spring, crown, u=(i - 5) * FRIEZE_PITCH), 0.3, BACK, BACK)


def bell_cuts():
    for k in range(4):
        with face(k, BELL_HALF):
            kit.hole(arch(0.0, 2.1, BELL_FOOT + 0.1, 55.95), 1.5, SHADE, VOID)
            for s in (-1, 1):
                for u in SIDE_BAYS:
                    kit.hole(arch(s * u, SIDE_W, BELL_FOOT + 0.1, 55.7), 1.3, SHADE, VOID)
                    kit.hole(kit.trace(kit.Polygon(0.42, 12, x=s * u, y=OCULUS_Z)), 0.6, SHADE, VOID)
        with face(k, STARS_HALF):
            kit.hole(arch(0.0, 1.9, 66.3, 70.0), 1.1, SHADE, VOID)


def body():
    kit.prism(square(HALF), PLINTH - 0.1, SHAFT_TOP, BRICK)
    kit.prism(square(BELL_HALF), BELL_FOOT - 0.1, BELL_TOP, BRICK)
    kit.prism(square(STARS_HALF), TERRACE - 0.05, 72.6, BRICK)


def cuts():
    shaft_cuts()
    bell_cuts()


def balcony(sill):
    kit.box(-1.05, -0.05, sill - 0.35, 1.05, 0.8, sill, STONE)
    kit.box(-1.05, 0.6, sill, 1.05, 0.8, sill + 0.9, STONE)
    for u in (-1.05, 0.85):
        kit.box(u, -0.05, sill, u + 0.2, 0.6, sill + 0.9, STONE)


def shaft():
    kit.box(-PLINTH_HALF, -PLINTH_HALF, 0.0, PLINTH_HALF, PLINTH_HALF, PLINTH, BRICK)
    for k in range(4):
        with face(k):
            for sill in PAIRED + SINGLE:
                if k != 3 or sill > CATHEDRAL_ROOF:
                    balcony(sill + 0.15)
    kit.prism(square(HALF + 0.1), 50.0, SHAFT_TOP, STONE)
    kit.prism(square(7.05), SHAFT_TOP, LEDGE, STONE, cap=SHADE)
    kit.wall(kit.Loop(square(7.0)), LEDGE, BELL_FOOT, 0.3, STONE)


def urn(x, y, z):
    kit.box(x - 0.3, y - 0.3, z, x + 0.3, y + 0.3, z + 0.7, STONE)
    kit.lathe([(0.0, z + 0.7), (0.3, z + 0.8), (0.38, z + 1.15), (0.2, z + 1.45), (0.12, z + 1.6), (0.0, z + 1.75)], STONE, x, y, segments=8)


def jar(x, y, z):
    kit.box(x - 0.6, y - 0.6, z, x + 0.6, y + 0.6, z + 1.5, STONE)
    kit.box(x - 0.45, y - 0.45, z + 1.5, x + 0.45, y + 0.45, z + 2.6, STONE)
    kit.lathe([(0.0, z + 2.6), (0.25, z + 2.65), (0.45, z + 3.1), (0.3, z + 3.6), (0.2, z + 3.7), (0.3, z + 3.85), (0.0, z + 3.9)], VOID, x, y, segments=10)
    kit.needle(x, y, z + 3.85, z + 6.2, 0.4, GILT, sides=6)
    kit.blob(0.28, 0.28, GILT, x, y, z + 5.2, segments=8, steps=4)


def bells():
    for k in range(4):
        with face(k, BELL_HALF):
            for s in (-1, 1):
                kit.box(s * (BELL_HALF - 1.0), -0.05, BELL_FOOT, s * (BELL_HALF + 0.12), 0.25, BELL_TOP, BRICK)
                for u in PIERS:
                    kit.box(s * u - 0.35, -0.05, BELL_FOOT, s * u + 0.35, 0.22, 56.4, BRICK)
                for u in SIDE_BAYS:
                    kit.surround(kit.trace(kit.Polygon(0.42, 12, x=s * u, y=OCULUS_Z)), 0.18, 0.12, STONE)
            kit.surround(arch(0.0, 2.1, BELL_FOOT + 0.1, 55.95), 0.3, 0.18, STONE)
            kit.box(-6.1, -0.05, 56.4, 6.1, 0.08, 56.6, STONE)
            kit.prism(kit.segmental(-1.5, 1.5, CORNICE_TOP, 1.0), 0.0, 0.42, STONE, axis="y")
    kit.prism(square(6.72), 58.0, BELL_TOP, STONE)
    kit.prism(square(7.0), BELL_TOP, CORNICE_TOP, STONE, cap=SHADE)
    kit.wall(kit.Loop(square(6.95)), CORNICE_TOP, PARAPET_TOP, 0.3, STONE)
    for sx in (-1, 1):
        for sy in (-1, 1):
            jar(sx * 6.3, sy * 6.3, CORNICE_TOP)
    for k in range(4):
        with kit.frame(turn=90.0 * k):
            for s in (-1, 1):
                for u in PIERS:
                    urn(s * u, 6.8, PARAPET_TOP)
            kit.box(-0.45, 6.35, CORNICE_TOP, 0.45, 7.0, 61.2, STONE)
            kit.needle(0.0, 6.67, 61.2, 62.6, 0.4, STONE, sides=6)


def clock():
    kit.prism(square(CLOCK_HALF), CORNICE_TOP, CLOCK_TOP, BRICK)
    for k in range(4):
        with face(k, CLOCK_HALF):
            for s in (-1, 1):
                kit.box(s * (CLOCK_HALF - 0.6), -0.05, CORNICE_TOP, s * (CLOCK_HALF + 0.1), 0.15, CLOCK_TOP, BRICK)
            kit.box(-1.6, -0.05, 60.9, 1.6, 0.06, 63.6, SHADE)
            kit.surround(rect(-1.6, 1.6, 60.9, 63.6), 0.2, 0.12, STONE)
    kit.prism(square(4.05), CLOCK_TOP, TERRACE, STONE, cap=SHADE)
    kit.wall(kit.Loop(square(4.0)), TERRACE, 66.3, 0.25, STONE)


def stars():
    for k in range(4):
        with face(k, STARS_HALF):
            for s in (-1, 1):
                kit.box(s * (STARS_HALF - 0.75), -0.05, TERRACE, s * (STARS_HALF + 0.12), 0.22, 72.6, BRICK)
            kit.surround(arch(0.0, 1.9, 66.3, 70.0), 0.25, 0.15, STONE)
    kit.prism(square(3.15), 72.6, 73.0, STONE)
    kit.prism(square(3.1), 73.0, 73.7, SHADE)
    kit.prism(square(3.45), 73.7, STARS_TOP, STONE, cap=SHADE)


def round_stage():
    kit.prism(square(3.05), STARS_TOP, ROUND_BASE, BRICK)
    for k in range(4):
        with face(k, 3.05):
            for u in (-1.6, 0.0, 1.6):
                kit.surround(kit.trace(kit.Polygon(0.35, 10, x=u, y=75.2)), 0.16, 0.1, STONE)
                kit.prism(kit.trace(kit.Polygon(0.35, 10, x=u, y=75.2)), -0.05, 0.04, VOID, axis="y")
    kit.prism(square(3.15), ROUND_BASE - 0.25, ROUND_BASE, STONE, cap=SHADE)
    for sx in (-1, 1):
        for sy in (-1, 1):
            kit.box(sx * 2.7 - 0.3, sy * 2.7 - 0.3, ROUND_BASE, sx * 2.7 + 0.3, sy * 2.7 + 0.3, 77.0, STONE)
            kit.statue(sx * 2.7, sy * 2.7, 77.0, 1.6, STONE, segments=6)
    drum = kit.Arc(ROUND_R)
    kit.openings(drum, 8, ROUND_BASE, ROUND_TOP, 0.75, ROUND_BASE + 0.5, 79.4, BRICK, VOID, depth=0.45, back=0.4, arch=True)
    kit.cylinder(ROUND_R - 0.8, ROUND_BASE, ROUND_TOP, BRICK, segments=16)
    kit.ribs([(ROUND_R, ROUND_BASE), (ROUND_R, ROUND_TOP)], 8, 0.3, 0.15, STONE, start=0.0)
    kit.lathe([(ROUND_R + 0.05, ROUND_TOP), (2.6, ROUND_TOP + 0.2), (2.6, 80.6), (1.9, 80.6)], STONE, segments=32)
    for i in range(8):
        x, y = kit.Arc(2.35).point(kit.Arc(2.35).length * (i + 0.5) / 8)
        kit.cylinder(0.18, 80.6, 80.9, STONE, x, y, segments=6)
        kit.blob(0.3, 0.3, STONE, x, y, 81.15, segments=8, steps=4)


def plume():
    drum = kit.Arc(PLUME_R)
    kit.openings(drum, 8, 80.6, PLUME_TOP, 0.55, 81.2, 83.9, BRICK, VOID, depth=0.35, back=0.3, arch=True)
    kit.cylinder(PLUME_R - 0.6, 80.6, PLUME_TOP, BRICK, segments=12)
    kit.ribs([(PLUME_R, 80.6), (PLUME_R, PLUME_TOP)], 8, 0.22, 0.12, STONE)
    kit.lathe([(PLUME_R + 0.05, PLUME_TOP), (1.75, PLUME_TOP + 0.15), (1.75, DOME_Z), (1.5, DOME_Z)], STONE, segments=32)
    kit.dome(DOME_R, DOME_Z, 1.45, BRICK, segments=32, steps=8)
    kit.ribs([(DOME_R, DOME_Z), (1.3, DOME_Z + 0.73), (0.75, DOME_Z + 1.26), (0.2, DOME_Z + 1.44)], 8, 0.18, 0.08, STONE)
    kit.cylinder(0.3, DOME_Z + 1.4, TINAJA_Z - TINAJA_R + 0.1, STONE, segments=8)


def giraldillo():
    kit.blob(TINAJA_R, TINAJA_R, GILT, z=TINAJA_Z, segments=16, steps=8)
    kit.cylinder(0.14, TINAJA_Z + TINAJA_R - 0.1, FIGURE_FOOT + 0.2, VOID, segments=6)
    kit.statue(0.0, 0.0, FIGURE_FOOT, FIGURE, VOID, squash=0.7, segments=10)
    kit.bar((-0.95, -0.12, 90.3), (-0.95, 0.12, 90.3), 1.0, VOID, sides=16)
    kit.bar((0.45, 0.0, 90.6), (0.6, 0.0, LABARUM_TOP), 0.11, VOID, sides=6)
    kit.box(0.55, -0.06, 93.6, 1.35, 0.06, 94.3, VOID)


with kit.frame(*AXIS, turn=SKEW):
    kit.carve(body, cuts)
    shaft()
    bells()
    clock()
    stars()
    round_stage()
    plume()
    giraldillo()

kit.finish("giralda")
