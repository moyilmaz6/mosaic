import itertools
import math

import kit

BASE = 10.5
FRONT = 44.3
AXIS = -0.2
NORTH_WALL, SOUTH_WALL = 24.6, -24.4
SCREEN = 1.5
UPPER = 41.3
UPPER_BACK = 33.0
NORTH_FACE, SOUTH_FACE = 22.8, -23.0
NORTH_END, SOUTH_END = 31.0, -32.6
FILL = 15.0
EAVES, VAULT_RISE = 20.5, 3.5
DOME_EAVES, DOME_ROOF = 23.0, 3.5
ARM_X = (-9.7, 7.3)
ARM_Y = (-10.2, 6.8)

OUTLINE = [
    (SOUTH_WALL, FRONT), (NORTH_WALL, FRONT), (NORTH_WALL, 11.0), (NORTH_END, 11.0), (NORTH_END, -17.4),
    (24.0, -17.4), (24.0, -14.6), (14.1, -14.6), (14.0, -36.6), (11.6, -37.2), (11.6, -41.7), (9.6, -41.7),
    (9.6, -45.0), (0.4, -44.8), (0.1, -33.6), (-3.2, -33.6), (-7.8, -31.2), (-16.9, -30.9), (-16.6, -15.2),
    (-32.8, -15.6), (SOUTH_END, 23.0), (SOUTH_WALL, 22.9),
]

PORTALS = [(-18.6, 6.0, 5.6), (-10.75, 6.0, 5.6), (0.0, 9.0, 5.4), (10.75, 6.0, 5.6), (18.6, 6.0, 5.6)]

DOMES = [
    (-1.2, -1.7, 7.0, 31.0, 12.5),
    (-1.2, 17.1, 6.9, 29.5, 10.6),
    (-2.0, -19.6, 7.1, 29.5, 10.8),
    (18.8, -1.7, 6.2, 29.5, 9.6),
    (-21.4, -1.8, 6.0, 29.5, 9.4),
]
BASES = [(-1.2, -1.7, 8.5), (-1.2, 17.1, 8.5), (-2.0, -19.6, 8.5), (18.8, -1.7, 7.5), (-21.4, -1.8, 7.5)]
SHELL = [
    (1.0, 0.0), (1.025, 0.07), (1.04, 0.16), (1.035, 0.26), (1.0, 0.38), (0.94, 0.49), (0.85, 0.6), (0.73, 0.7),
    (0.58, 0.79), (0.43, 0.87), (0.3, 0.93), (0.22, 0.97), (0.2, 1.0),
]
ONION = [(1.5, 0.0), (1.85, 0.45), (1.9, 0.95), (1.6, 1.65), (1.05, 2.3), (0.55, 2.8), (0.25, 3.15), (0.15, 3.35)]


class Bay:
    def __init__(self, u, width, sill, spring, apex, back, depth, statue, roof):
        self.u, self.width, self.sill, self.spring, self.apex = u, width, sill, spring, apex
        self.back, self.depth, self.statue, self.roof = back, depth, statue, roof
        self.crown = spring + width / 2
        self.reach = width / 2 + 0.6

    def outline(self):
        return kit.opening(self.width, self.sill, self.spring, self.crown, u=self.u, steps=6)


def side_bay(u, roof):
    return Bay(u, 5.6, BASE + 0.9, 13.8, 19.4, "gilt", 1.0, 2.0, roof)


def flank_bay(u, roof):
    return Bay(u, 5.0, BASE + 0.9, 13.6, 18.6, "gilt", 1.0, 1.8, roof)


def end_bay(u):
    return Bay(u, 9.0, BASE + 1.0, 15.5, 23.6, "marble_shade", 0.8, 2.2, 6.0)


# A wall face (a, b) carrying a screen of ogee-crowned bays, tabernacles (u, width) and a crest at `valley`.
class Front:
    def __init__(self, a, b, valley, bays, tabernacles):
        self.a, self.b, self.valley, self.bays, self.tabernacles = a, b, valley, bays, tabernacles
        self.length = math.dist(a, b)


FRONTS = [
    Front(
        (SOUTH_WALL, UPPER),
        (NORTH_WALL, UPPER),
        17.2,
        [side_bay(24.2 + d, UPPER - SCREEN - UPPER_BACK) for d in (-18.6, -10.75, 10.75, 18.6)]
        + [Bay(24.2, 9.0, BASE + 0.9, 14.0, 22.0, "void", 1.4, 2.6, UPPER - SCREEN - UPPER_BACK)],
        [(1.1, 2.2), (24.2 - 14.7, 1.5), (24.2 - 6.2, 1.8), (24.2 + 6.2, 1.8), (24.2 + 14.7, 1.5), (47.9, 2.2)],
    ),
    Front(
        (NORTH_FACE, UPPER - SCREEN),
        (NORTH_FACE, 11.0),
        16.9,
        [flank_bay(UPPER - SCREEN - y, 10.0) for y in (30.4, 22.8, 15.1)],
        [(UPPER - SCREEN - y, 1.5) for y in (34.4, 26.6, 18.95, 11.7)],
    ),
    Front(
        (SOUTH_FACE, 23.0),
        (SOUTH_FACE, UPPER - SCREEN),
        16.9,
        [flank_bay(5.45, 8.0), flank_bay(12.9, 8.0)],
        [(1.0, 1.6), (9.2, 1.5), (16.2, 1.5)],
    ),
    Front((NORTH_END, ARM_Y[1]), (NORTH_END, ARM_Y[0]), 19.0, [end_bay(8.5)], [(1.0, 2.0), (16.0, 2.0)]),
    Front((SOUTH_END, ARM_Y[0]), (SOUTH_END, ARM_Y[1]), 19.0, [end_bay(8.5)], [(1.0, 2.0), (16.0, 2.0)]),
]


def bezier(p0, p1, p2, p3, s):
    t = 1.0 - s
    return tuple(t**3 * a + 3 * t * t * s * b + 3 * t * s * s * c + s**3 * d for a, b, c, d in zip(p0, p1, p2, p3))


# The ogee over a bay in (u, z): the arch's extrados to 45 degrees, then a reversed curve to the apex.
def ogee(bay):
    a, uc = bay.reach, bay.u
    left = [(uc - a * math.cos(math.radians(t)), bay.spring + a * math.sin(math.radians(t))) for t in (0, 15, 30, 45)]
    jx, jz = left[-1]
    lift = bay.apex - jz
    k = 0.45 * lift * math.sqrt(0.5)
    ends = ((jx, jz), (jx + k, jz + k), (uc, bay.apex - 0.55 * lift), (uc, bay.apex))
    left += [bezier(*ends, s / 6) for s in range(1, 7)]
    return left + [(2 * uc - u, z) for u, z in reversed(left[:-1])]


def above(points, valley):
    out = []
    for p, q in itertools.pairwise(points):
        if (p[1] - valley) * (q[1] - valley) < 0:
            f = (valley - p[1]) / (q[1] - p[1])
            out.append((p[0] + f * (q[0] - p[0]), valley))
        if q[1] > valley:
            out.append(q)
    return out


def crest(front):
    points = [(0.0, BASE), (0.0, front.valley)]
    for bay in sorted(front.bays, key=lambda b: b.u):
        points += above(ogee(bay), front.valley)
    return points + [(front.length, front.valley), (front.length, BASE)]


def base():
    kit.prism(OUTLINE, 0.0, BASE, "marble", cap="lead")


def portal(u, width, spring, depth, door, door_height, lunette="gilt"):
    kit.hole(kit.opening(width, 0.0, spring, spring + width / 2, u=u, steps=6), depth, "marble_shade", "marble_shade")
    inner = width - 1.0
    kit.hole(kit.opening(inner, spring - 0.4, spring, spring + inner / 2, u=u, steps=6), depth + 0.4, "marble_shade", lunette)
    kit.hole(kit.opening(door, 0.0, door_height, door_height, u=u), depth + 0.8, "marble_shade", "void")


def base_cuts():
    with kit.side((SOUTH_WALL, FRONT), (NORTH_WALL, FRONT)):
        for d, width, spring in PORTALS:
            centre = d == 0.0
            portal(AXIS + d - SOUTH_WALL, width, spring, 3.0, 3.6 if centre else 2.6, 5.0 if centre else 4.6)
    with kit.side((NORTH_WALL, FRONT), (NORTH_WALL, 11.0)):
        for y in (37.4, 30.1, 22.8, 15.5):
            portal(FRONT - y, 4.6, 4.6, 1.6, 2.2, 3.6, "marble_shade")
    with kit.side((SOUTH_WALL, 22.9), (SOUTH_WALL, FRONT)):
        for y in (28.6, 37.4):
            portal(y - 22.9, 6.0, 5.4, 1.8, 2.4, 4.2)


def lower_front():
    with kit.side((SOUTH_WALL, FRONT), (NORTH_WALL, FRONT)):
        for d, width, spring in PORTALS:
            u = AXIS + d - SOUTH_WALL
            kit.surround(kit.opening(width, 0.55, spring, spring + width / 2, u=u, steps=6), 0.55, 0.35, "marble")
            for s in (-1, 1):
                kit.column(u + s * (width / 2 + 0.55), 0.5, 0.0, spring - 0.2, 0.42, "marble", segments=8)
        kit.box(0.0, -0.2, BASE - 0.8, NORTH_WALL - SOUTH_WALL, 0.55, BASE, "marble")
    with kit.side((NORTH_WALL, FRONT), (NORTH_WALL, 11.0)) as length:
        kit.box(0.0, -0.2, BASE - 0.8, length, 0.5, BASE, "marble")
    with kit.side((SOUTH_WALL, 22.9), (SOUTH_WALL, FRONT)) as length:
        kit.box(0.0, -0.2, BASE - 0.8, length, 0.5, BASE, "marble")
    for a, b, count in (
        ((SOUTH_WALL, FRONT), (NORTH_WALL, FRONT), 40),
        ((NORTH_WALL, FRONT), (NORTH_WALL, 11.0), 28),
        ((SOUTH_WALL, 22.9), (SOUTH_WALL, FRONT), 18),
    ):
        kit.openings(kit.Line(a, b), count, BASE, BASE + 1.1, 0.7, BASE + 0.2, BASE + 0.85, "marble", "marble_shade", depth=0.2, back=0.25)


def horses():
    for x in (AXIS - 3.4, AXIS - 1.2, AXIS + 1.2, AXIS + 3.4):
        kit.box(x - 0.5, 41.6, BASE, x + 0.5, 43.6, BASE + 0.7, "marble")
        kit.box(x - 0.3, 41.9, BASE + 0.7, x + 0.3, 43.3, BASE + 1.5, "gilt")
        kit.box(x - 0.42, 41.7, BASE + 1.4, x + 0.42, 43.4, BASE + 2.3, "gilt")
        kit.prism([(43.0, BASE + 2.0), (43.6, BASE + 2.0), (44.0, BASE + 3.0), (43.5, BASE + 3.2)], x - 0.25, x + 0.25, "gilt", axis="x")


def screens():
    for front in FRONTS:
        with kit.side(front.a, front.b):
            kit.prism(crest(front), -SCREEN, 0.0, "marble", axis="y")
    kit.box(-21.5, UPPER_BACK, BASE, 21.3, UPPER - SCREEN, FILL, "brick_orange", top="lead")


def screen_cuts():
    for front in FRONTS:
        with kit.side(front.a, front.b):
            for bay in front.bays:
                kit.hole(bay.outline(), bay.depth, "marble_shade", bay.back)
                if bay.back == "marble_shade":
                    kit.hole(kit.trace(kit.Polygon(1.7, 16, x=bay.u, y=bay.spring + 1.2)), bay.depth + 0.4, "marble_shade", "void")


def needles(points, step, y):
    run = 0.0
    for p, q in itertools.pairwise(points):
        run += math.dist(p, q)
        if run >= step:
            run = 0.0
            kit.needle(q[0], y, q[1] - 0.3, q[1] + 1.2, 0.45, "marble", sides=4)


def tabernacle(u, y, z0, width):
    h, post = width / 2, 0.3 * width
    top = z0 + 1.9 * width
    for su in (-1, 1):
        for sy in (-1, 1):
            cu, cy = u + su * (h - post / 2), y + sy * (h - post / 2)
            kit.box(cu - post / 2, cy - post / 2, z0, cu + post / 2, cy + post / 2, top, "marble")
    kit.box(u - h + 0.25, y - h + 0.25, z0, u + h - 0.25, y + h - 0.25, top, "marble_shade")
    kit.box(u - h - 0.1, y - h - 0.1, top, u + h + 0.1, y + h + 0.1, top + 0.35 * width, "marble")
    spire = top + 0.35 * width
    kit.needle(u, y, spire, spire + 1.7 * width, 0.62 * width, "marble")
    for su in (-1, 1):
        for sy in (-1, 1):
            kit.needle(u + su * 0.8 * h, y + sy * 0.8 * h, spire, spire + 0.45 * width, 0.15 * width, "marble", sides=4)


def ornaments():
    for front in FRONTS:
        with kit.side(front.a, front.b):
            for bay in front.bays:
                kit.surround(bay.outline(), 0.6, 0.3, "marble")
                curve = ogee(bay)
                half = len(curve) // 2
                needles(above(curve[: half + 1], front.valley)[:-1], 1.1, -0.4)
                needles(above(curve[half:], front.valley)[1:], 1.1, -0.4)
                kit.box(bay.u - 0.5, -SCREEN + 0.2, bay.apex - 0.6, bay.u + 0.5, -0.2, bay.apex + 0.3, "marble")
                kit.statue(bay.u, -SCREEN / 2, bay.apex + 0.3, bay.statue, "marble", segments=8)
                kit.vault(bay.u - bay.reach + 0.25, bay.u + bay.reach - 0.25, -SCREEN - bay.roof, -SCREEN, bay.spring, bay.reach - 0.25, "lead", end="brick_orange")
                if bay.back == "void":
                    kit.box(bay.u - 1.4, -0.05, bay.crown + 0.9, bay.u + 1.4, 0.2, bay.crown + 2.3, "gilt")
            for u, width in front.tabernacles:
                tabernacle(u, -SCREEN / 2, front.valley, width)


def pyramid(x, y, h, z, rise, colour):
    corners = [(x - h, y - h, z), (x + h, y - h, z), (x + h, y + h, z), (x - h, y + h, z)]
    for a, b in zip(corners, corners[1:] + corners[:1]):
        kit.face([a, b, (x, y, z + rise)], ((a[0] + b[0]) / 2 - x, (a[1] + b[1]) / 2 - y, h), colour)
    kit.face(corners, (0, 0, -1), colour)


def masses():
    kit.box(7.3, ARM_Y[1], BASE, NORTH_FACE - SCREEN, UPPER_BACK, FILL, "brick_orange", top="lead")
    kit.box(SOUTH_FACE + SCREEN, 22.9, BASE, ARM_X[0], UPPER_BACK, FILL, "brick_orange", top="lead")
    kit.box(SOUTH_END + SCREEN, ARM_Y[1], BASE, ARM_X[0], 22.9, 16.0, "brick_orange")
    kit.hip(SOUTH_END + SCREEN, ARM_X[0], ARM_Y[1], 22.9, 16.0, 2.5, "lead")
    kit.box(ARM_X[0], -28.5, BASE, ARM_X[1], UPPER_BACK, EAVES, "brick_orange")
    kit.vault(ARM_X[0], ARM_X[1], -28.5, UPPER_BACK, EAVES, VAULT_RISE, "lead", end="brick_orange")
    kit.box(SOUTH_END + SCREEN, ARM_Y[0], BASE, NORTH_END - SCREEN, ARM_Y[1], EAVES, "brick_orange")
    kit.vault(SOUTH_END + SCREEN, NORTH_END - SCREEN, ARM_Y[0], ARM_Y[1], EAVES, VAULT_RISE, "lead", along="x", end="brick_orange")
    for x, y, h in BASES:
        kit.box(x - h, y - h, BASE, x + h, y + h, DOME_EAVES, "brick_orange")
        pyramid(x, y, h, DOME_EAVES, DOME_ROOF, "lead")


def dome(x, y, r, drum, height):
    k = 1.08 * r / 6.9
    rd = r + 0.15
    kit.cylinder(rd, DOME_EAVES, drum - 2.4, "brick_orange", x, y, segments=48)
    kit.openings(kit.Arc(rd, x=x, y=y), 16, drum - 2.4, drum, 0.9, drum - 2.1, drum - 0.4, "brick_orange", "void", depth=0.4, back=0.9, arch=True)
    kit.ring(rd - 1.6, r + 0.5, drum, drum + 0.45, "lead", x, y, segments=48)
    z = drum + 0.45
    shell = [(r * f, z + height * g) for f, g in SHELL]
    kit.lathe(shell, "lead", x, y, segments=48)
    kit.ribs(shell[::2] + [shell[-1]], 24, 0.3, 0.14, "lead_shade", x, y)
    top = z + height
    kit.openings(kit.Arc(1.4 * k, x=x, y=y), 8, top - 0.2, top + 1.5 * k, 0.55 * k, top + 0.15, top + 1.2 * k, "lead", "void", depth=0.25, back=0.45, arch=True)
    kit.cylinder(1.6 * k, top + 1.5 * k, top + 1.75 * k, "lead", x, y, segments=24)
    base = top + 1.75 * k
    kit.lathe([(k * p, base + k * q) for p, q in ONION], "lead", x, y, segments=24)
    ball = base + 3.3 * k
    kit.lathe([(0.0, ball), (0.4 * k, ball + 0.1 * k), (0.5 * k, ball + 0.4 * k), (0.4 * k, ball + 0.7 * k), (0.0, ball + 0.8 * k)], "gilt", x, y, segments=12)
    cross = ball + 0.75 * k
    t = 0.22
    kit.box(x - t, y - t, cross, x + t, y + t, cross + 3.2 * k, "gilt")
    kit.box(x - 1.0 * k, y - t, cross + 2.0 * k, x + 1.0 * k, y + t, cross + 2.45 * k, "gilt")
    for ox, oz in ((-1.05 * k, 2.22 * k), (1.05 * k, 2.22 * k), (0.0, 3.3 * k)):
        kit.lathe([(0.0, cross + oz - 0.3), (0.3, cross + oz - 0.15), (0.3, cross + oz + 0.15), (0.0, cross + oz + 0.3)], "gilt", x + ox, y, segments=8)


kit.carve(base, base_cuts)
lower_front()
horses()
kit.carve(screens, screen_cuts)
ornaments()
masses()
for d in DOMES:
    dome(*d)

kit.finish("st_marks_basilica")
