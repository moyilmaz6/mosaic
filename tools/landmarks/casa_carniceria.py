import math

import kit

STONE, RENDER, TILE, SLATE, DARK, GLASS, GILT = "concrete", "brick_vermilion", "tile", "anthracite", "void", "glass", "gilt"

# The Casa de la Carnicería in the look's frame (+y north into the square, +x east), from OpenStreetMap relation 3406930.
REAR = [
    (-9.97, 12.35), (-9.82, 10.97), (-6.55, 11.41), (-6.2, 9.48), (-5.33, 5.24), (-5.15, 3.97), (-4.52, -0.26),
    (-4.14, -3.52), (-2.82, -15.25), (-2.49, -21.03), (13.13, -20.35), (23.53, -20.33), (23.21, -6.4), (22.77, -5.29),
    (21.97, -4.58), (21.51, -4.62), (21.78, 6.56), (21.95, 7.55), (21.95, 12.65),
]
WEST = [(-22.92, 14.39), (-22.46, 11.15), (-22.18, 11.16), (-21.31, 11.63), (-19.72, 11.76), (-19.72, 14.45)]
COURT = [(0.25, -0.76), (1.45, -12.18), (15.77, -11.72), (15.6, -0.74)]
WELL = [(-0.51, 4.15), (2.8, 4.17), (2.84, 7.48), (-0.48, 7.54)]

X0, X1 = -19.72, 21.97
F, FT = 20.2, 20.68
WALK, BACK, REAR_Y = 15.4, 19.2, 12.3
XE, XW = -14.19, 16.42
B0 = (X0 + XE) / 2
STEP = ((XW + X1) / 2 - B0) / 10
ARC, EAVE, TOP = 6.5, 18.6, 23.2
LOW = 15.0
FLOORS = [(6.75, 9.1, 1.7), (11.2, 13.5, 1.6), (15.1, 17.2, 1.5)]
SLABS = [(6.5, 6.75, 0.85), (11.0, 11.2, 0.7)]
PITCH = math.tan(math.radians(25.0))


def bay(i):
    return B0 + STEP * i


def face(x):
    return FT if x < XE or x > XW else F


# A box standing `out` proud of the front from x0 to x1, split where the towers step forward.
def front_box(x0, x1, z0, z1, out, colour):
    for a, b in ((x0, min(x1, XE)), (max(x0, XE), min(x1, XW)), (max(x0, XW), x1)):
        if b - a > 0.01:
            y = face((a + b) / 2)
            kit.box(a, y - 0.05, z0, b, y + out, z1, colour)


def railing(x0, x1, y, z, height=1.0, pitch=0.6):
    kit.box(x0, y - 0.05, z + height - 0.08, x1, y + 0.05, z + height, GLASS)
    kit.box(x0, y - 0.03, z + 0.1, x1, y + 0.03, z + 0.17, GLASS)
    n = max(1, round((x1 - x0) / pitch))
    for k in range(n + 1):
        x = x0 + (x1 - x0) * k / n
        kit.box(x - 0.03, y - 0.03, z, x + 0.03, y + 0.03, z + height - 0.08, GLASS)


def disc(x, y0, y1, z, r, colour, sides=16):
    kit.prism([(x + r * math.cos(2 * math.pi * k / sides), z + r * math.sin(2 * math.pi * k / sides)) for k in range(sides)], y0, y1, colour, axis="y")


SLAB_PLAN = [(X0, BACK), (X1, BACK), (X1, FT), (XW, FT), (XW, F), (XE, F), (XE, FT), (X0, FT)]


def front_body():
    kit.box(X0, REAR_Y, 0.0, X1, WALK, ARC, RENDER)
    kit.box(X0, REAR_Y, ARC, X1, BACK, EAVE, RENDER, top=SLATE)
    kit.box(X0, WALK, 0.0, X0 + 0.6, BACK, ARC, STONE)
    kit.box(X1 - 0.6, WALK, 0.0, X1, BACK, ARC, STONE)
    kit.box(X0 + 0.6, WALK - 0.1, 0.0, X1 - 0.6, WALK + 0.05, ARC, DARK)


def arcade():
    kit.prism(SLAB_PLAN, 0.0, ARC, STONE)


def arches():
    for i in range(11):
        kit.prism(kit.opening(2.6, -0.5, 3.2, 4.5, u=bay(i), steps=6), BACK - 0.3, FT + 0.5, STONE, axis="y")


def arcade_trim():
    piers = [X0 + 0.3] + [(bay(i) + bay(i + 1)) / 2 for i in range(10)] + [X1 - 0.3]
    for x in piers:
        front_box(x - 0.3, x + 0.3, 0.0, 5.2, 0.12, STONE)
    for i in range(11):
        front_box(bay(i) - 0.25, bay(i) + 0.25, 4.4, 4.9, 0.14, STONE)
    front_box(X0, X1, 5.2, 5.4, 0.18, STONE)
    for x in piers[1:-1]:
        for dx in (-0.45, 0.45):
            front_box(x + dx - 0.17, x + dx + 0.17, 5.7, 6.1, 0.15, STONE)


def facade():
    kit.prism(SLAB_PLAN, ARC, EAVE, RENDER, cap=STONE)


def windows():
    for sill, head, width in FLOORS:
        for i in range(11):
            with kit.frame(y=face(bay(i))):
                kit.hole(kit.opening(width, sill, head, head, u=bay(i)), 0.5, STONE, GLASS)


def window_trim():
    for sill, head, width in FLOORS:
        for i in range(11):
            x, y = bay(i), face(bay(i))
            with kit.frame(y=y):
                kit.surround(kit.opening(width, sill, head, head, u=x), 0.22, 0.12, STONE)
            w = width / 2
            for s in (-1, 1):
                kit.box(min(x + s * w, x + s * (w - 0.42)), y - 0.5, sill, max(x + s * w, x + s * (w - 0.42)), y - 0.42, head, STONE)
            kit.box(x - w - 0.35, y - 0.05, head + 0.22, x + w + 0.35, y + 0.3, head + 0.42, STONE)


def balconies():
    for z0, z1, out in SLABS:
        kit.box(X0, F - 0.05, z0, X1, F + out, z1, STONE)
        railing(X0 + 0.1, X1 - 0.1, F + out - 0.08, z1)
    sill, _, width = FLOORS[2]
    for i in range(11):
        x, y = bay(i), face(bay(i))
        kit.box(x - width / 2 - 0.35, y - 0.05, sill - 0.3, x + width / 2 + 0.35, y + 0.6, sill - 0.1, STONE)
        railing(x - width / 2 - 0.25, x + width / 2 + 0.25, y + 0.52, sill - 0.1)
    kit.box(X0, F - 0.05, 17.9, X1, FT + 0.1, 18.2, STONE)
    kit.box(X0, F - 0.05, 18.2, X1, FT + 0.45, EAVE, STONE)
    railing(XE + 0.4, XW - 0.4, F + 0.55, EAVE)


def strips():
    for x in (X0 + 0.3, X1 - 0.3):
        front_box(x - 0.3, x + 0.3, ARC, 17.9, 0.12, STONE)
    for x in (XE, XW):
        kit.box(x - 0.35, F - 0.05, ARC, x + 0.35, FT + 0.12, 17.9, STONE)


def roofs():
    mid = (REAR_Y + F - 0.15) / 2
    kit.prism([(REAR_Y, EAVE), (F - 0.15, EAVE), (mid, EAVE + 3.6)], X0, X1, RENDER, axis="x", edges=[RENDER, SLATE, TILE])
    for i in range(1, 10):
        x = bay(i)
        kit.box(x - 0.65, F - 2.6, EAVE, x + 0.65, F - 0.6, 20.4, SLATE)
        kit.gable(x - 0.8, x + 0.8, F - 2.7, F - 0.45, 20.4, 0.6, SLATE, SLATE, front=SLATE)
        kit.box(x - 0.52, F - 0.65, 19.05, x + 0.52, F - 0.55, 20.25, STONE)
        kit.box(x - 0.4, F - 0.65, 19.15, x + 0.4, F - 0.5, 20.15, GLASS)


def hip(x0, x1, y0, y1):
    kit.hip(x0, x1, y0, y1, LOW, min(x1 - x0, y1 - y0) / 2 * PITCH, TILE)


def rear():
    kit.prism(REAR, 0.0, LOW, RENDER, cap=TILE)
    kit.prism(WEST, 0.0, LOW, RENDER, cap=TILE)
    hip(-5.0, 21.95, -0.75, REAR_Y)
    hip(15.7, 23.3, -20.4, -0.75)
    hip(-2.6, 23.4, -20.8, -12.0)
    hip(-3.6, 0.3, -20.8, -0.75)
    hip(-22.6, -19.72, 11.4, 14.4)


def courts():
    kit.prism(COURT, -1.0, LOW + 6.0, RENDER)
    kit.prism(WELL, -1.0, LOW + 6.0, DARK)
    for a, b in zip(COURT, COURT[1:] + COURT[:1]):
        with kit.side(a, b) as length:
            n = round(length / 3.2)
            for k in range(n):
                for sill in (4.4, 8.0, 11.6):
                    kit.hole(kit.opening(1.1, sill, sill + 1.9, sill + 1.9, u=length * (k + 0.5) / n), 0.4, RENDER, GLASS)


def tower_bounds(s):
    return (X0, XE) if s < 0 else (XW, X1)


def tower_walls():
    for s in (-1, 1):
        x0, x1 = tower_bounds(s)
        kit.box(x0, 14.45, EAVE, x1, FT, TOP, RENDER)


def tower_windows():
    for s in (-1, 1):
        x0, x1 = tower_bounds(s)
        with kit.frame(y=FT):
            kit.hole(kit.opening(1.4, EAVE + 0.7, TOP - 0.9, TOP - 0.9, u=(x0 + x1) / 2), 0.45, STONE, GLASS)
        sides = [((x0, 14.45), (x0, FT)) if s < 0 else ((x1, FT), (x1, 14.45)), ((x1, 14.45), (x0, 14.45))]
        for a, b in sides:
            with kit.side(a, b) as length:
                kit.hole(kit.opening(1.2, EAVE + 0.7, TOP - 1.1, TOP - 1.1, u=length / 2), 0.4, STONE, GLASS)


def tower_tops():
    y0 = 14.45
    for s in (-1, 1):
        x0, x1 = tower_bounds(s)
        xt, yt = (x0 + x1) / 2, (y0 + FT) / 2
        with kit.frame(y=FT):
            kit.surround(kit.opening(1.4, EAVE + 0.7, TOP - 0.9, TOP - 0.9, u=xt), 0.22, 0.12, STONE)
        kit.box(xt - 1.05, FT - 0.05, TOP - 0.68, xt + 1.05, FT + 0.3, TOP - 0.45, STONE)
        kit.box(xt - 1.1, FT - 0.05, EAVE + 0.5, xt + 1.1, FT + 0.5, EAVE + 0.7, STONE)
        railing(xt - 1.0, xt + 1.0, FT + 0.42, EAVE + 0.7, 0.9)
        for x in (x0, x1 - 0.6):
            kit.box(x, FT - 0.05, EAVE, x + 0.6, FT + 0.12, TOP, STONE)
        for x in (x0 - 0.12, x1 - 0.05):
            for y in (y0, FT - 0.6):
                kit.box(x, y, EAVE, x + 0.17, y + 0.6, TOP, STONE)
        kit.box(x0 - 0.35, y0 - 0.35, TOP, x1 + 0.35, FT + 0.45, TOP + 0.5, STONE)
        kit.hip(x0 - 0.35, x1 + 0.35, y0 - 0.35, FT + 0.45, TOP + 0.5, 1.9, SLATE)
        z = TOP + 0.5
        kit.box(xt - 0.75, FT - 1.5, z, xt + 0.75, FT + 0.05, z + 1.2, SLATE)
        kit.gable(xt - 0.85, xt + 0.85, FT - 1.5, FT + 0.1, z + 1.2, 0.55, SLATE, SLATE, front=SLATE)
        disc(xt, FT + 0.03, FT + 0.12, z + 0.6, 0.52, STONE)
        with kit.frame(x=xt, y=yt, turn=22.5):
            spire = [(1.75, z + 0.6), (1.3, z + 2.0), (1.15, z + 2.3), (1.15, z + 3.9), (1.4, z + 4.05), (1.4, z + 4.3),
                     (1.15, z + 4.35), (0.9, z + 4.8), (0.55, z + 6.4), (0.22, z + 8.1), (0.0, z + 8.9)]
            kit.lathe(spire, SLATE, segments=8, smooth=False)
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            cx, cy = xt + dx * 1.1, yt + dy * 1.1
            hx, hy = (0.04, 0.28) if dx else (0.28, 0.04)
            kit.box(cx - hx, cy - hy, z + 2.6, cx + hx, cy + hy, z + 3.6, GLASS)
        tip = z + 8.9
        kit.blob(0.35, 0.35, GILT, xt, yt, tip + 0.3, segments=12, steps=6)
        kit.bar((xt, yt, tip + 0.6), (xt, yt, tip + 2.6), 0.1, GLASS, sides=6)
        kit.bar((xt - 0.5, yt, tip + 2.0), (xt + 0.5, yt, tip + 2.0), 0.08, GLASS, sides=6)
        kit.box(xt, yt - 0.04, tip + 1.15, xt + 0.9, yt + 0.04, tip + 1.5, GLASS)


kit.carve(rear, courts)
front_body()
kit.carve(arcade, arches)
arcade_trim()
kit.carve(facade, windows)
window_trim()
balconies()
strips()
roofs()
kit.carve(tower_walls, tower_windows)
tower_tops()

kit.finish("casa_carniceria")
