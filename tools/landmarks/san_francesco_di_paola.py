import math

import kit

CENTRE = (2.6, -28.0)
TILT = -1.93

FOCUS = 89.0
A, B = 64.0, 54.5
FRONT, WALL, BACK = -1.0, 9.9, 11.9
PAVILION = 7.5
COLUMNS = 19
FLOOR = 1.0
CAPITAL = 10.0
ENTABLATURE = 12.4
ROOF = 15.0
ATTIC = 15.2

WING_WEST, WING_EAST, WING_Y0, WING_Y1, WING_TOP = -40.0, 33.5, 10.0, 31.5, 17.5
PORTICO_X, PORTICO_Y0, PORTICO_Y1 = 17.0, 28.0, 39.5
PODIUM, ORDER = 1.2, 14.0
FRIEZE = 16.8


def reach(x):
    return 180.0 - math.degrees(math.asin(x / A))


LINE = kit.Ellipse(A, B, start=90.0, end=reach(PORTICO_X), y=FOCUS)


def bearing(u):
    x, y = LINE.point(u)
    return math.degrees(math.atan2(x / A, (y - FOCUS) / B))


def along(x):
    lo, hi = 0.0, LINE.length
    for _ in range(60):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if LINE.point(mid)[0] > x else (lo, mid)
    return (lo + hi) / 2


def band(v0, v1, z0, z1, colour, u0, cap=None):
    u1 = LINE.length
    n = math.ceil((u1 - u0) / 2.0)
    us = [u0 + (u1 - u0) * i / n for i in range(n + 1)]
    outline = [LINE.point(u, v0) for u in us] + [LINE.point(u, v1) for u in reversed(us)]
    kit.prism(outline, z0, z1, colour, cap=cap)


def facing(u, v=0.0):
    x, y = LINE.point(u, v)
    _, n = LINE.at(u)
    return kit.frame(x, y, turn=math.degrees(math.atan2(n.x, n.y)))


def pavilion():
    half, deep = PAVILION / 2, (BACK - FRONT) / 2
    walk = (FRONT + WALL) / 2 - (FRONT + BACK) / 2

    def body():
        kit.box(-half, -deep, 0.0, half, deep, ATTIC + 0.4, "travertine", top="concrete")

    def cuts():
        kit.prism(kit.opening(5.0, FLOOR + 0.05, 7.0, 9.5, u=walk), -half - 1.0, half + 1.0, "travertine_shade", axis="x")
        kit.prism(kit.opening(4.6, FLOOR + 0.05, 6.8, 9.1), -deep - 1.0, walk, "travertine_shade", axis="y")

    with facing(half, (FRONT + BACK) / 2):
        kit.carve(body, cuts)
        for x in (-3.05, 3.05):
            kit.column(x, -deep, FLOOR, CAPITAL - FLOOR, 0.62, "concrete", segments=10)
            kit.statue(x, -deep + 0.9, ATTIC + 0.4, 2.8, "travertine")
        for y in (walk - 3.4, walk + 3.4):
            kit.column(-half, y, FLOOR, CAPITAL - FLOOR, 0.62, "concrete", segments=10)


def arm():
    pavilion()
    band(-2.8, -2.2, 0.0, 0.33, "travertine", 0.3)
    band(-2.2, -1.6, 0.0, 0.67, "travertine", 0.3)
    band(-1.6, BACK, 0.0, FLOOR, "travertine", 0.3)
    start = PAVILION - 0.3
    band(FRONT, BACK, CAPITAL, ENTABLATURE, "travertine", start)
    band(FRONT - 0.4, FRONT + 0.1, ENTABLATURE - 0.5, ENTABLATURE, "travertine", start)
    band(FRONT + 0.7, BACK, ENTABLATURE, ROOF, "travertine", start, cap="concrete")
    t0, t1 = bearing(start), reach(PORTICO_X)
    attic = kit.Ellipse(A + FRONT, B + FRONT, start=t0, end=t1, y=FOCUS, inward=True)
    kit.openings(attic, 36, ENTABLATURE, ATTIC, 1.0, 13.3, 14.4, "travertine", "void", depth=0.4, back=0.6)
    back = kit.Ellipse(A + WALL, B + WALL, start=t0, end=t1, y=FOCUS, inward=True)
    kit.openings(back, 17, FLOOR, 5.6, 2.0, FLOOR, 4.6, "travertine", "void", depth=0.6, back=1.4)
    kit.openings(back, 17, 5.6, CAPITAL, 1.6, 6.4, 8.6, "travertine", "void", depth=0.6, back=1.4)
    first, last = PAVILION + 2.0, along(19.5)
    for k in range(COLUMNS):
        with facing(first + (last - first) * k / (COLUMNS - 1)):
            kit.column(0.0, 0.0, FLOOR, CAPITAL - FLOOR, 0.62, "concrete", segments=10)


REAR = [(-76.6, 89.0), (-76.5, 58.8), (-69.0, 47.3), (-60.6, 37.3), (-51.8, 30.4), (-40.8, 23.9), (-39.6, 23.9)]


def rear():
    edge = [LINE.point(u, BACK - 0.2) for u in range(int(LINE.length), -1, -2)]
    outline = REAR + [(-x, y) for x, y in edge if x > -REAR[-1][0]]
    kit.prism(outline, 0.0, 13.5, "travertine", cap="concrete")


def dome(r, z, rise, steps=10, top=0.0):
    radius = (r * r + rise * rise) / (2 * rise)
    centre = z + rise - radius
    a0, a1 = math.asin(r / radius), math.asin(top / radius)
    angles = [a0 + (a1 - a0) * i / steps for i in range(steps + 1)]
    return [(radius * math.sin(a), centre + radius * math.cos(a)) for a in angles]


def church():
    kit.lathe([(26.5, 0.0, "marble"), (26.5, 20.8, "marble"), (27.0, 20.8, "marble"), (27.0, 21.5, "concrete")], "marble", segments=72)
    kit.lathe(
        [
            (21.5, 21.5, "marble"),
            (21.5, 33.4, "marble"),
            (22.3, 33.4, "marble"),
            (22.3, 34.4, "marble"),
            (21.0, 34.4, "marble"),
            (21.0, 36.4, "lead"),
            (20.2, 36.4, "lead"),
            (20.2, 37.0, "lead"),
        ],
        "marble",
        segments=72,
    )
    shell = dome(20.2, 37.0, 11.0, steps=12, top=3.0)
    kit.lathe(shell, "lead", segments=72)
    kit.ribs(shell, 32, 0.8, 0.3, "lead")
    kit.cylinder(3.0, shell[-1][1], 50.2, "marble", segments=24)
    kit.lathe(dome(3.4, 50.2, 1.0, steps=4), "lead", segments=24)
    kit.box(-0.25, -0.25, 51.0, 0.25, 0.25, 54.6, "lead")
    kit.box(-1.1, -0.25, 53.2, 1.1, 0.25, 53.8, "lead")

    kit.box(WING_WEST, WING_Y0, 0.0, WING_EAST, WING_Y1, WING_TOP - 1.1, "marble")
    kit.box(WING_WEST - 0.4, WING_Y0 - 0.4, WING_TOP - 1.1, WING_EAST + 0.4, WING_Y1 + 0.4, WING_TOP, "marble", top="concrete")
    for x in (-23.0, 23.0):
        kit.lathe([(7.2, WING_TOP - 0.1), (7.2, 23.4), (7.6, 23.4), (7.6, 24.0), (7.0, 24.0, "lead")], "marble", x, 22.5, segments=48)
        kit.lathe(dome(7.0, 24.0, 3.0, steps=6), "lead", x, 22.5, segments=48)
        kit.cylinder(0.9, 26.7, 27.9, "marble", x, 22.5, segments=12)
        kit.lathe(dome(1.1, 27.9, 0.6, steps=3), "lead", x, 22.5, segments=12)
        kit.needle(x, 22.5, 28.4, 29.8, 0.3, "lead", sides=4)

    kit.lathe([(8.5, 0.0, "marble"), (8.5, 15.0, "concrete")], "marble", 0.0, -25.5, segments=32)

    kit.box(-PORTICO_X, PORTICO_Y0, 0.0, PORTICO_X, PORTICO_Y1, PODIUM, "marble")
    kit.box(-PORTICO_X, PORTICO_Y1, 0.0, PORTICO_X, PORTICO_Y1 + 0.8, 0.8, "marble")
    kit.box(-PORTICO_X, PORTICO_Y1 + 0.8, 0.0, PORTICO_X, PORTICO_Y1 + 1.6, 0.4, "marble")
    for x in (-11.25, -6.75, -2.25, 2.25, 6.75, 11.25):
        kit.column(x, PORTICO_Y1 - 1.1, PODIUM, ORDER - PODIUM, 0.85, "marble", segments=12)
    for x in (-6.75, 6.75):
        kit.column(x, 34.5, PODIUM, ORDER - PODIUM, 0.85, "marble", segments=12)
    for s in (-1, 1):
        kit.box(s * 14.9, 37.0, PODIUM, s * 16.9, PORTICO_Y1 - 0.1, ORDER, "marble")
    kit.openings(kit.Line((-PORTICO_X, 32.0), (PORTICO_X, 32.0)), 3, PODIUM, ORDER, 3.6, PODIUM, 9.5, "marble", "void", depth=0.8, back=0.5)
    kit.box(-PORTICO_X, PORTICO_Y0, ORDER, PORTICO_X, PORTICO_Y1, FRIEZE, "marble")
    kit.pediment(-PORTICO_X - 0.4, PORTICO_X + 0.4, PORTICO_Y0, PORTICO_Y1 + 0.4, FRIEZE, 7.0, "marble", "concrete", "travertine_shade")
    kit.statue(0.0, PORTICO_Y1 - 0.4, FRIEZE + 6.6, 3.6, "marble")
    for s in (-1, 1):
        kit.statue(s * 16.2, PORTICO_Y1 - 0.4, FRIEZE, 3.0, "marble")


with kit.frame(*CENTRE, turn=TILT):
    church()
    rear()
    arm()
    with kit.frame(mirror=True):
        arm()

kit.finish("san_francesco_di_paola")
