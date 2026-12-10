import math

import kit

STONE, SHADE, VOID = "travertine", "travertine_shade", "void"
PANE, IRON, RIDGE = "glass_light", "anthracite", "lead"

# The crossing in the look's frame (turn 54); inside, +y runs down the San Carlo arm (bearing 182.95), +x down Toledo's.
CROSSING = (8.85, 10.32)
TURN = 182.95 - 54.0

# The height of the block the cross sits on: 25.0 is the Galleria's own, 15.0 the map's corner blocks round it.
BLOCK = 15.0
NEIGHBOURS = 15.0
CORNICE, TOP = 25.0, 26.0
SPRING, HALF = BLOCK, 8.4
RISE = HALF
CROWN = SPRING + RISE
RANGE = 12.4
APOTHEM, SQUARE = 18.8, 9.2
NECK = APOTHEM + SQUARE + (RANGE - HALF) * math.sqrt(2) - RANGE
ARC = 16
BAY = 3.7
PROUD, RIB = 0.35, 0.8
CLERESTORY, EAVES, LIFT, SLAB = 1.2, 1.5, 0.6, 0.25
END_WALL, END_PROUD = 1.2, 0.9

# Arms as (turn in the crossing's frame, length to the portal, portal depth); the San Carlo arm's portal is the exedra's.
ARMS = [(0.0, 47.8, 0.0), (90.0, 84.3, 5.6), (180.0, 61.2, 6.2), (270.0, 56.5, 2.8)]

DRUM_TOP = BLOCK + 9.6
DOME_BASE = BLOCK + 10.2
DOME_R, STILT, DOME_RISE, EYE = 18.6, 2.2, 16.4, 4.2
LANTERN_R, LANTERN_TALL = 2.6, 1.6
HAT = [(3.0, 0.0), (3.0, 0.25), (2.2, 0.7), (1.0, 1.0), (0.0, 1.1)]
SPIRE = BLOCK + 32.0

EXEDRA = (-4.0, 91.0)
FRONT_R, PORTICO_R, BACK_R = 36.0, 40.5, 43.0
SLAB_R = FRONT_R + 3.0
PORTICO_TOP = 8.5
WING = (22.0, 62.0)
PAVILION_END, PAVILION_DEPTH = 90.0, 9.0
WING_BACK = [(35.8, 63.1), (32.4, 55.4), (34.7, 49.9), (32.7, 47.1), (25.5, 41.3), (12.4, 40.4), (10.6, 48.9)]
MAIN = ((-9.5, 55.42), (9.5, 57.63), 8.8)

WINDOWS = [(1.8, 17.4, 19.9, 20.8), (1.4, 22.2, 23.8, 23.8)]


def turned(theta, x, y):
    t = math.radians(theta)
    return (x * math.cos(t) + y * math.sin(t), -x * math.sin(t) + y * math.cos(t))


# The cross of arms and ranges walked clockwise, each side as (a, b, windowed).
def outline():
    sides = []
    corners = []
    for theta, length, _ in ARMS:
        corners.append([turned(theta, x, y) for x, y in ((-RANGE, NECK), (-RANGE, length), (RANGE, length), (RANGE, NECK))])
    for i, quad in enumerate(corners):
        nxt = corners[(i + 1) % len(corners)][0]
        sides += [(quad[0], quad[1], True), (quad[1], quad[2], False), (quad[2], quad[3], True), (quad[3], nxt, True)]
    return sides


def drum_plan():
    q = [(APOTHEM, -SQUARE), (APOTHEM, SQUARE), (SQUARE, APOTHEM), (-SQUARE, APOTHEM)]
    return q + [(-x, -y) for x, y in q]


def arc(a, b, z=SPRING, steps=ARC):
    return [(a * math.cos(math.pi * i / steps), z + b * math.sin(math.pi * i / steps)) for i in range(steps + 1)]


def rib(y, width=RIB, proud=PROUD, colour=IRON):
    ring = arc(HALF + proud, RISE + proud) + arc(HALF - 0.3, RISE - 0.3)[::-1]
    kit.prism(ring, y - width / 2, y + width / 2, colour, axis="y", smooth=True)


def mass():
    kit.prism([a for a, _, _ in outline()], 0.0, BLOCK, STONE, cap=SHADE)


def range_windows():
    lift = BLOCK - CORNICE
    for a, b, windowed in outline():
        if not windowed:
            continue
        with kit.side(a, b) as length:
            n = max(1, round(length / BAY))
            for k in range(n):
                for width, sill, spring, crown in WINDOWS:
                    kit.hole(kit.opening(width, sill + lift, spring + lift, crown + lift, u=length * (k + 0.5) / n), 0.6, SHADE, VOID)


def cross():
    if BLOCK > NEIGHBOURS:
        kit.carve(mass, range_windows)
    else:
        mass()
    plan = kit.Loop([a for a, _, _ in outline()])
    kit.wall(plan, BLOCK - 0.8, BLOCK, 1.0, STONE, offset=0.6)
    kit.wall(plan, BLOCK, BLOCK + 0.9, 0.45, STONE)


def arm(length):
    n = max(1, round((length - APOTHEM) / BAY))
    ys = [APOTHEM + (length - APOTHEM) * i / n for i in range(n + 1)]
    edges = [APOTHEM - 0.5] + ys[1:]
    for y0, y1 in zip(edges, edges[1:]):
        kit.prism(arc(HALF, RISE), y0, y1, PANE, axis="y", smooth=True)
    for y in ys[1:-1]:
        rib(y)
    rib(APOTHEM + 0.6, width=1.2, proud=0.6, colour=STONE)
    kit.prism(arc(HALF + END_PROUD, RISE + END_PROUD), length, length + END_WALL, STONE, axis="y")
    kit.box(-CLERESTORY, APOTHEM, CROWN - 0.6, CLERESTORY, length, CROWN + LIFT, PANE, top=RIDGE)
    kit.box(-EAVES, APOTHEM, CROWN + LIFT, EAVES, length, CROWN + LIFT + SLAB, RIDGE)


def drum():
    kit.prism(drum_plan(), BLOCK, DRUM_TOP, STONE, cap=STONE)


def lunettes():
    plan = drum_plan()
    for i in range(1, len(plan), 2):
        with kit.side(plan[(i + 1) % len(plan)], plan[i]) as length:
            kit.hole(kit.opening(9.0, BLOCK + 2.6, BLOCK + 4.0, BLOCK + 8.5, u=length / 2), 0.8, SHADE, VOID)


def dome():
    kit.carve(drum, lunettes)
    kit.wall(kit.Loop(drum_plan()), DRUM_TOP - 0.6, DRUM_TOP, 0.8, STONE, offset=0.5)
    kit.ring(DOME_R - 0.6, DOME_R + 0.4, DRUM_TOP, DOME_BASE, STONE)
    top = math.acos(EYE / DOME_R)
    profile = [(DOME_R, DOME_BASE)]
    profile += [(DOME_R * math.cos(top * i / 12), DOME_BASE + STILT + DOME_RISE * math.sin(top * i / 12)) for i in range(13)]
    kit.lathe([(r, z, PANE) for r, z in profile[:-1]] + [(*profile[-1], IRON)], PANE, segments=48)
    kit.ribs(profile, 16, RIB, PROUD, IRON)
    for t in (0.5, 0.8):
        r, z = DOME_R * math.cos(top * t), DOME_BASE + STILT + DOME_RISE * math.sin(top * t)
        kit.ring(r - 0.35, r + 0.25, z - 0.25, z + 0.25, IRON)
    crown = profile[-1][1]
    kit.openings(kit.Arc(LANTERN_R), 12, crown, crown + LANTERN_TALL, 0.9, crown + 0.2, crown + LANTERN_TALL - 0.25, IRON, PANE, depth=0.4, back=0.5)
    hat = [(r, crown + LANTERN_TALL + h) for r, h in HAT]
    kit.lathe(hat, IRON, segments=24)
    kit.needle(0.0, 0.0, hat[-1][1] - 0.1, SPIRE, 0.35, IRON, sides=6)


# A portal on the face a to b (outside on the left), `depth` deep: the great arch, paired columns with figures, and as asked a loggia, flank windows and a sculpted attic.
def portal(a, b, depth, arch, spring, loggia=False, flank=0.0, attic=None):
    crown = spring + arch / 2
    with kit.side(a, b) as length:
        mid = length / 2

        def body():
            kit.box(0.0, -depth, 0.0, length, 0.0, TOP, STONE)
            if attic:
                kit.box(mid - attic[0] / 2, -3.5, TOP - 1.0, mid + attic[0] / 2, 0.0, CORNICE + attic[1], STONE)

        def cuts():
            kit.hole(kit.opening(arch, 0.0, spring, crown, u=mid), min(2.4, depth - 0.3), SHADE, VOID)
            if loggia:
                kit.hole(kit.opening(arch - 1.0, crown + 1.4, CORNICE - 1.2, CORNICE - 1.2, u=mid), 1.6, SHADE, VOID)
            if flank:
                for u in (mid - flank, mid + flank):
                    kit.hole(kit.opening(2.0, 11.6, 14.0, 15.0, u=u), 0.6, SHADE, VOID)
                    for width, sill, s, c in WINDOWS:
                        kit.hole(kit.opening(width, sill, s, c, u=u), 0.6, SHADE, VOID)
            if attic:
                kit.hole(kit.opening(attic[0] - 2.6, CORNICE + 1.1, CORNICE + attic[1] - 1.2, 0.0, u=mid), 0.4, SHADE, SHADE)

        kit.carve(body, cuts)
        kit.box(-0.3, 0.0, 24.2, length + 0.3, 0.7, CORNICE, STONE)
        for side in (-1, 1):
            for off in (arch / 2 + 0.9, arch / 2 + 2.3):
                u = mid + side * off
                kit.column(u, 0.8, 0.0, spring, 0.5, STONE)
                kit.statue(u, 0.8, spring, 2.6, STONE)
        if loggia:
            for k in range(6):
                u = mid - (arch - 2.2) / 2 + (arch - 2.2) * k / 5
                kit.column(u, -1.0, crown + 1.4, CORNICE - 1.2 - crown - 1.4, 0.3, STONE)
        if attic:
            z = CORNICE + attic[1]
            kit.statue(mid, -1.75, z, 4.0, STONE, width=1.4)
            for side in (-1, 1):
                kit.statue(mid + side * 2.6, -1.75, z, 3.0, STONE, width=1.2)


def exedra_point(r, phi):
    t = math.radians(phi)
    return (EXEDRA[0] + r * math.sin(t), EXEDRA[1] - r * math.cos(t))


def exedra_path(r, phi0=WING[0], phi1=WING[1]):
    return kit.Arc(r, start=180.0 - phi1, end=180.0 - phi0, x=EXEDRA[0], y=EXEDRA[1], inward=True)


def wing_plan(r):
    front = [exedra_point(r, WING[0] + (WING[1] - WING[0]) * i / 10) for i in range(11)]
    a = exedra_point(FRONT_R, WING[1])
    b = exedra_point(FRONT_R, PAVILION_END)
    away = (b[1] - a[1], a[0] - b[0])
    s = PAVILION_DEPTH / math.hypot(*away)
    return front + [(a[0] + away[0] * s, a[1] + away[1] * s)] + WING_BACK


def exedra():
    kit.prism(wing_plan(BACK_R), 0.0, PORTICO_TOP, STONE)
    kit.prism(wing_plan(SLAB_R), PORTICO_TOP, CORNICE, STONE, cap=SHADE)
    count = 7
    kit.openings(exedra_path(PORTICO_R), count, 0.0, PORTICO_TOP, 2.6, 0.0, 6.4, STONE, VOID, depth=0.6, back=BACK_R - PORTICO_R - 0.6, arch=True)
    front = exedra_path(FRONT_R)
    rows = [(PORTICO_TOP, 16.3, 2.4, 10.4, 15.4, True), (16.3, 21.6, 1.9, 17.3, 20.9, True), (21.6, CORNICE, 1.4, 22.2, 23.8, False)]
    for z0, z1, width, sill, head, arched in rows:
        kit.openings(front, count, z0, z1, width, sill, head, STONE, VOID, depth=0.8, back=SLAB_R - FRONT_R - 0.8, arch=arched)
    kit.wall(front, 7.8, 9.2, 0.9, STONE, offset=0.5)
    kit.colonnade(exedra_path(FRONT_R, WING[0] + 1.5, WING[1] - 1.5), 9, 0.0, 7.8, 0.45, STONE, offset=0.05)
    kit.wall(front, 24.2, CORNICE, 1.0, STONE, offset=0.6)
    kit.wall(front, CORNICE, TOP, 0.5, STONE, offset=0.1)
    for phi in (30.0, 42.0, 54.0):
        x, y = exedra_point(FRONT_R - 0.15, phi)
        kit.statue(x, y, TOP, 2.4, STONE)
    portal(exedra_point(FRONT_R, WING[1]), exedra_point(FRONT_R, PAVILION_END), PAVILION_DEPTH, 7.6, 11.0, loggia=True, attic=(11.0, 4.5))


with kit.frame(*CROSSING, turn=TURN):
    cross()
    for theta, length, depth in ARMS:
        with kit.frame(turn=theta):
            arm(length)
            if depth:
                portal((-RANGE, length + depth), (RANGE, length + depth), depth, 8.5, 11.0, flank=9.5)
    dome()
    exedra()
    a, b, depth = MAIN
    portal(a, b, depth, 10.0, 13.0, loggia=True, attic=(14.0, 5.0))

kit.finish("galleria_umberto")
