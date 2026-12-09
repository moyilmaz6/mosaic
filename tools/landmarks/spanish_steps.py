import math

from mathutils import Vector

import kit

C = (0.2, 24.8)
STEP_DEG = 2.0
WALL_R = 29.5
TOP = 6.5
U_Z = 3.3
TOP_STEPS = 20
RAIL = 1.0
RAIL_W = 0.6

PORCH = 5.6
LOWER = PORCH + 10.5
UPPER = LOWER + 0.8
CORNICE = UPPER + 5.2
BELFRY = CORNICE + 0.7
BELFRY_TOP = BELFRY + 8.8
TOWER_U, TOWER_V, TOWER_HALF = 8.1, -4.3, 3.7


def polar(r, t):
    return (C[0] + r * math.sin(math.radians(t)), C[1] + r * math.cos(math.radians(t)))


def sweep(t0, t1):
    n = max(1, math.ceil(abs(t1 - t0) / STEP_DEG))
    return [t0 + (t1 - t0) * i / n for i in range(n + 1)]


def lookup(table, key):
    if key <= table[0][0]:
        return table[0][1]
    for (k0, v0), (k1, v1) in zip(table, table[1:]):
        if key <= k1:
            return v0 + (v1 - v0) * (key - k0) / (k1 - k0)
    return table[-1][1]


def between(table, lo, hi):
    return [k for k, _ in table if lo + 1e-6 < k < hi - 1e-6]


# A plan region about C from radius r0 out to r1 in (r0 > r1), its sides bearings given by (r, bearing) tables.
def region(r0, r1, left, right):
    pts = [polar(r0, t) for t in sweep(lookup(left, r0), lookup(right, r0))]
    pts += [polar(r, lookup(right, r)) for r in reversed(between(right, r1, r0))]
    pts += [polar(r1, t) for t in sweep(lookup(right, r1), lookup(left, r1))]
    pts += [polar(r, lookup(left, r)) for r in between(left, r1, r0)]
    return pts


def radial_flight(r0, r1, left, right, z0, z1, n):
    d, rise = (r0 - r1) / n, (z1 - z0) / n
    for k in range(n):
        kit.prism(region(r0 - k * d, r0 - (k + 1) * d, left, right), 0.0, z0 + (k + 1) * rise, "travertine")


# Steps climbing along the wall from bearing t0 to t1, between the wall and an outer edge (bearing, r) table.
def wall_flight(t0, t1, outer, z0, z1, n):
    rise = (z1 - z0) / n
    for k in range(n):
        ta, tb = t0 + (t1 - t0) * k / n, t0 + (t1 - t0) * (k + 1) / n
        inner = [polar(WALL_R, t) for t in sweep(ta, tb)]
        outside = [polar(lookup(outer, t), t) for t in sweep(tb, ta)]
        kit.prism(inner + outside, 0.0, z0 + (k + 1) * rise, "travertine")


# A solid rail along (x, y, top) points, `width` across, from `base` up to each point's top.
def rail(points, colour="marble", width=RAIL_W, base=0.0):
    pts = [Vector((x, y)) for x, y, _ in points]
    tops = [z for _, _, z in points]
    dirs = [(b - a).normalized() for a, b in zip(pts, pts[1:])]
    normals = [Vector((-d.y, d.x)) for d in dirs]
    left, right = [], []
    for i, p in enumerate(pts):
        a, b = normals[max(0, i - 1)], normals[min(len(normals) - 1, i)]
        m = (a + b).normalized()
        s = m * (width / 2 / max(0.3, m.dot(b)))
        left.append(p + s)
        right.append(p - s)

    def at(p, z):
        return (p.x, p.y, z)

    with kit.welded():
        for i in range(len(dirs)):
            j = i + 1
            n3 = Vector((normals[i].x, normals[i].y, 0.0))
            kit.face([at(left[i], base), at(left[j], base), at(left[j], tops[j]), at(left[i], tops[i])], n3, colour)
            kit.face([at(right[i], base), at(right[j], base), at(right[j], tops[j]), at(right[i], tops[i])], -n3, colour)
            kit.face([at(left[i], tops[i]), at(left[j], tops[j]), at(right[j], tops[j]), at(right[i], tops[i])], (0, 0, 1), colour)
            if base > 0.0:
                kit.face([at(left[i], base), at(left[j], base), at(right[j], base), at(right[i], base)], (0, 0, -1), colour)
        for k, toward in ((0, -dirs[0]), (-1, dirs[-1])):
            kit.face([at(left[k], base), at(right[k], base), at(right[k], tops[k]), at(left[k], tops[k])], (toward.x, toward.y, 0.0), colour)


LEVELS = []


def flight_levels(r0, r1, z0, z1, n):
    d, rise = (r0 - r1) / n, (z1 - z0) / n
    for k in range(n):
        LEVELS.append((r0 - (k + 0.5) * d, z0 + (k + 1) * rise))


def landing_level(r0, r1, z):
    LEVELS.extend([(r0 - 0.3, z), (r1 + 0.3, z)])


def level(r):
    return lookup(sorted(LEVELS), r)


def radial_rail(r0, r1, table):
    rs = sorted({r0, r1, *[r for r, _ in LEVELS + table if r1 < r < r0]}, reverse=True)
    rail([(*polar(r, lookup(table, r)), level(r) + RAIL) for r in rs], "travertine")


A = ([(90.0, -16.3), (100.0, -16.3)], [(90.0, 0.0), (100.0, 0.0)])
B_LEFT = [(72.4, -19.4), (75.4, -17.6), (94.3, -16.6)]
B_RIGHT = [(72.4, 0.3), (75.4, -2.7), (79.6, -3.7), (84.7, -3.7), (87.6, -3.5), (93.0, -3.0), (94.3, -3.0)]
D_LEFT = [(60.0, -27.1), (61.0, -26.7), (65.9, -24.8), (69.8, -22.2), (72.4, -19.4)]
D_RIGHT = [(60.0, 9.9), (65.7, 5.3), (69.8, 2.6), (72.4, 0.3)]
M_LEFT = [(46.5, -24.0), (47.6, -26.2), (49.9, -28.2), (52.2, -28.7), (54.6, -28.7), (54.9, -30.9), (60.0, -29.6)]
M_RIGHT = [(46.5, 10.9), (47.8, 12.6), (49.8, 12.7), (51.7, 11.8), (52.2, 14.4), (60.0, 11.6)]
F_LEFT = [(36.0, -20.9), (46.5, -22.9)]
F_RIGHT = [(36.0, 7.0), (37.1, 6.5), (40.4, 7.0), (43.2, 7.3), (46.5, 8.0)]
U_LEFT, U_RIGHT = [(0.0, -14.5), (99.0, -14.5)], [(0.0, 3.2), (99.0, 3.2)]
OUTER_LEFT = [(-55.0, 34.0), (-50.0, 34.6), (-41.8, 35.1), (-34.6, 35.6), (-20.9, 36.0), (-14.5, 36.0)]
OUTER_RIGHT = [(3.2, 36.0), (7.0, 35.6), (12.5, 34.7), (23.6, 34.3), (33.9, 33.9), (42.0, 34.0)]
LEFT_END, RIGHT_END = -55.0, 42.0

STAIR = [
    ("flight", 98.0, 94.3, *A, 0.0, 0.45, 3),
    ("flight", 94.3, 85.5, B_LEFT, B_RIGHT, 0.45, 1.2, 5),
    ("landing", 85.5, 84.0, B_LEFT, B_RIGHT, 1.2),
    ("flight", 84.0, 75.4, B_LEFT, B_RIGHT, 1.2, 1.95, 5),
    ("landing", 75.4, 72.4, B_LEFT, B_RIGHT, 1.95),
    ("flight", 72.4, 60.0, D_LEFT, D_RIGHT, 1.95, 2.7, 5),
    ("landing", 60.0, 46.5, M_LEFT, M_RIGHT, 2.7),
    ("flight", 46.5, 36.0, F_LEFT, F_RIGHT, 2.7, U_Z, 4),
    ("landing", 36.0, WALL_R, U_LEFT, U_RIGHT, U_Z),
]
for kind, r0, r1, left, right, *rest in STAIR:
    if kind == "flight":
        radial_flight(r0, r1, left, right, *rest)
        flight_levels(r0, r1, *rest)
    else:
        kit.prism(region(r0, r1, left, right), 0.0, rest[0], "travertine")
        landing_level(r0, r1, rest[0])

wall_flight(-14.5, LEFT_END, OUTER_LEFT, U_Z, TOP, TOP_STEPS)
wall_flight(3.2, RIGHT_END, OUTER_RIGHT, U_Z, TOP, TOP_STEPS)


def inset(table, by):
    return [(r, t + by * 180.0 / math.pi / r) for r, t in table]


h = RAIL_W / 2 - 0.05
for r0, r1, left, right in (
    (94.3, 72.4, B_LEFT, B_RIGHT),
    (72.4, 60.0, D_LEFT, D_RIGHT),
    (60.0, 46.5, M_LEFT, M_RIGHT),
    (46.5, 36.0, F_LEFT, F_RIGHT),
):
    radial_rail(r0, r1, inset(left, h))
    radial_rail(r0, r1, inset(right, -h))
for t in (-12.0, -7.5):
    radial_rail(94.3, 72.4, [(0.0, t), (99.0, t)])
radial_rail(72.4, 60.0, [(60.0, -20.5), (72.4, -12.0)])
radial_rail(72.4, 60.0, [(60.0, 1.5), (72.4, -7.5)])


def top_rail(t0, t1, start, outer):
    n = TOP_STEPS
    rise, span = (TOP - U_Z) / n, (t1 - t0) / n

    def z(t):
        return U_Z + rise * min(n, int((t - t0) / span) + 1)

    ts = [start] + [t0 + span * (k + 0.5) for k in range(n) if (t0 + span * (k + 0.5) - start) * span > 0] + [t1]
    rail([(*polar(lookup(outer, t) - h, t), z(t) + RAIL) for t in ts])


top_rail(-14.5, LEFT_END, -20.9, OUTER_LEFT)
top_rail(3.2, RIGHT_END, 7.0, OUTER_RIGHT)

for t0, t1 in ((LEFT_END, -20.4), (9.1, RIGHT_END)):
    kit.wall(kit.Arc(WALL_R, start=t0, end=t1, x=C[0], y=C[1]), 0.0, TOP, 0.3, "travertine")
for t0, t1, shade, width, sill in (
    (-20.4, -14.5, "terracotta", 2.3, 4.3),
    (-14.5, -8.6, "terracotta", 2.3, 3.8),
    (-8.6, -2.7, "marble_shade", 1.8, 3.8),
    (-2.7, 3.2, "terracotta", 2.3, 3.8),
    (3.2, 9.1, "terracotta", 2.3, 4.3),
):
    kit.openings(
        kit.Arc(WALL_R, start=t0, end=t1, x=C[0], y=C[1]), 1, U_Z, TOP, width, sill, TOP - 0.7, "travertine", shade, depth=0.3, back=0.3
    )
kit.wall(kit.Arc(WALL_R, start=LEFT_END, end=RIGHT_END, x=C[0], y=C[1]), TOP, TOP + RAIL, RAIL_W, "travertine")

BACK = [(23.5, 45.5), (22.0, 43.2), (2.1, 42.3), (-7.9, 41.3), (-15.2, 39.6), (-27.2, 41.0)]
BACK_STEPS, BACK_RUN = 20, 0.75


# The terrace steps down to the road behind it over BACK_RUN of its depth, front at TOP, back at the ground.
def back_steps():
    front = [polar(34.0, LEFT_END)] + [polar(WALL_R - 0.3, t) for t in sweep(LEFT_END, RIGHT_END)] + [polar(34.0, RIGHT_END), BACK[0]]
    back = [polar(34.0, LEFT_END)] + BACK[::-1]
    coarse = [polar(WALL_R - 0.3, t) for t in sweep(LEFT_END, RIGHT_END)][::3]
    xs = sorted({round(x, 3) for x, _ in front[:2] + coarse + front[-3:] + back})
    rows = [(x, lookup(back, x), lookup(front, x) - lookup(back, x)) for x in xs]
    cuts = [BACK_RUN * k / BACK_STEPS for k in range(BACK_STEPS)] + [1.0]
    for k, (f0, f1) in enumerate(zip(cuts, cuts[1:])):
        band = [(x, y + d * f1) for x, y, d in rows] + [(x, y + d * f0) for x, y, d in reversed(rows)]
        band = [p for i, p in enumerate(band) if math.dist(p, band[i - 1]) > 1e-3]
        kit.prism(band, 0.0, TOP * (k + 1) / BACK_STEPS, "travertine")


back_steps()

with kit.frame(-0.6, 44.9, 0.0, turn=-2.4):
    kit.box(-2.0, -2.0, 0.0, 2.0, 2.0, 0.5, "travertine")
    kit.box(-1.8, -1.8, 0.5, 1.8, 1.8, 1.0, "travertine")
    kit.box(-1.6, -1.6, 1.0, 1.6, 1.6, 5.8, "travertine")
    kit.box(-1.8, -1.8, 5.8, 1.8, 1.8, 6.4, "travertine")
    kit.box(-1.3, -1.3, 6.4, 1.3, 1.3, 7.6, "travertine")
    kit.box(-1.0, -1.0, 7.6, 1.0, 1.0, 8.0, "travertine")
    with kit.frame(turn=45):
        kit.lathe([(0.8 * math.sqrt(2), 8.0), (0.56 * math.sqrt(2), 21.9), (0.0, 23.1)], "terracotta", segments=4, smooth=False)


def disc(u, z, r, colour, proud=0.15):
    ring = [(u + r * math.cos(math.pi * k / 4 + math.pi / 8), z + r * math.sin(math.pi * k / 4 + math.pi / 8)) for k in range(8)]
    kit.prism(ring, -0.1, proud, colour, axis="y")


with kit.frame(2.9, 29.9, turn=-2.4):
    kit.box(-12.1, -8.8, 0.0, 12.1, -1.4, BELFRY, "marble")
    kit.box(-12.1, -1.4, 0.0, 12.1, 0.0, PORCH, "marble")
    for u0, u1, width, sill, head, shade in ((-12.1, -4.4, 1.8, 7.0, 10.4, "void"), (-4.4, 4.4, 3.4, PORCH, 11.8, "void"), (4.4, 12.1, 1.8, 7.0, 10.4, "void")):
        kit.openings(kit.Line((u0, 0.0), (u1, 0.0)), 1, PORCH, LOWER, width, sill, head, "marble", shade, depth=1.0, back=0.4)
    for u0, u1, arch in ((-12.1, -4.4, False), (-4.4, 4.4, True), (4.4, 12.1, False)):
        if arch:
            kit.openings(kit.Line((u0, 0.0), (u1, 0.0)), 1, UPPER, CORNICE, 6.0, UPPER + 0.4, UPPER + 3.7, "marble", "void", depth=0.8, back=0.6, arch=True, segments=8)
        else:
            kit.box(u0, -1.4, UPPER, u1, 0.0, CORNICE, "marble")
    for z0, z1 in ((LOWER, UPPER), (CORNICE, BELFRY)):
        kit.box(-12.5, -1.4, z0, 12.5, 0.5, z1, "marble")
    for u in (-11.6, -4.4, 4.4, 11.6):
        kit.box(u - 0.5, 0.0, PORCH, u + 0.5, 0.4, LOWER, "marble")
        kit.box(u - 0.5, 0.0, UPPER, u + 0.5, 0.4, CORNICE, "marble")
    for s in (-1, 1):
        disc(s * 8.25, 12.9, 0.9, "marble_shade")
        disc(s * 8.25, UPPER + 2.6, 1.2, "marble_shade")
    kit.box(-2.7, 0.0, PORCH, -1.9, 0.6, 12.4, "marble")
    kit.box(1.9, 0.0, PORCH, 2.7, 0.6, 12.4, "marble")
    kit.box(-3.0, 0.0, 12.4, 3.0, 0.7, 12.9, "marble")
    kit.pediment(-3.0, 3.0, 0.0, 0.7, 12.9, 1.3, "marble", "marble", "marble_shade", depth=0.3, frame=0.3)
    kit.box(-4.4, -0.9, BELFRY, 4.4, -0.3, BELFRY + 1.0, "marble")

    for s in (-1, 1):
        with kit.frame(s * TOWER_U, TOWER_V):
            a = TOWER_HALF
            for turn in (0, 90, 180, 270):
                with kit.frame(turn=turn):
                    kit.openings(kit.Line((-a + 1.6, a), (a - 1.6, a)), 1, BELFRY, BELFRY_TOP, 2.6, BELFRY + 1.8, BELFRY + 7.2, "marble", "void", depth=1.0, back=0.6, arch=True)
                    kit.box(a - 1.6, a - 1.6, BELFRY, a, a, BELFRY_TOP, "marble")
                    kit.box(a - 0.9, a - 0.9, BELFRY, a + 0.3, a + 0.3, BELFRY_TOP, "marble")
            kit.box(-a + 1.6, -a + 1.6, BELFRY, a - 1.6, a - 1.6, BELFRY_TOP, "marble")
            kit.box(-a - 0.45, -a - 0.45, BELFRY_TOP, a + 0.45, a + 0.45, BELFRY_TOP + 0.7, "marble")
            z = BELFRY_TOP + 0.7
            kit.gable(-a, a, -a, a, z, 1.7, "marble", "lead", front="marble")
            with kit.frame(turn=90):
                kit.gable(-a, a, -a, a, z, 1.7, "marble", "lead", front="marble")
            kit.cylinder(2.5, z, z + 2.2, "marble", segments=24)
            kit.dome(2.6, z + 2.2, 2.5, "lead", segments=24, steps=6)
            kit.cylinder(0.6, z + 4.5, z + 5.6, "marble", segments=8)
            kit.lathe([(0.75, z + 5.6), (0.0, z + 6.8)], "lead", segments=8)

    kit.box(-10.9, -48.7, 0.0, 9.9, -8.8, 15.0, "travertine")
    kit.gable(-10.9, 9.9, -48.7, -8.8, 15.0, 5.0, "travertine", "terracotta")
    kit.box(-7.3, -55.9, 0.0, 9.9, -48.7, 13.5, "travertine")
    kit.gable(-7.3, 9.9, -55.9, -48.7, 13.5, 4.0, "travertine", "terracotta")
    kit.box(-7.3, -60.1, 0.0, 6.6, -55.9, 12.0, "travertine", top="terracotta")
    kit.box(-19.6, -42.9, 0.0, -10.9, -33.9, 12.0, "travertine", top="terracotta")

    steps = 14
    for s in (-1, 1):
        with kit.frame(mirror=s < 0):
            run = (17.0 - 1.85) / steps
            for k in range(steps):
                u1 = 17.0 - k * run
                kit.box(u1 - run, 0.0, 0.0, u1, 3.4, PORCH * (k + 1) / steps, "travertine")
            pts = [(17.0, 3.7, RAIL)] + [(17.0 - (k + 0.5) * run, 3.7, PORCH * (k + 1) / steps + RAIL) for k in range(steps)]
            rail(pts + [(0.0, 3.7, PORCH + RAIL)])
    kit.box(-1.85, 0.0, 0.0, 1.85, 3.4, PORCH, "travertine")

kit.finish("spanish_steps")
