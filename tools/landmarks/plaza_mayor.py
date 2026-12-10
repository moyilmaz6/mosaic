import math

import kit

STONE, PAINT, FIGURE, SLATE, DARK, GLASS, GILT = "concrete", "ochre", "tile", "lead", "void", "glass", "gilt"

# The look's turn is 180; the front truly faces bearing 176.5, so the geometry turns -3.5 inside.
TRUE_TURN = -3.5

# The Casa de la Panadería's outline in the true frame (+y south into the square, +x west), from OpenStreetMap way 254145873.
OUTLINE = [
    (-21.88, 11.36), (-21.83, 5.12), (-20.24, 5.06), (-20.20, 1.18), (-20.84, 1.15), (-20.88, -1.31), (-20.52, -1.31),
    (-20.48, -4.85), (-21.17, -4.82), (-21.22, -12.06), (-20.75, -12.34), (-9.55, -12.30), (-9.59, -4.87), (8.70, -4.85),
    (8.77, -11.80), (17.54, -11.70), (17.48, -1.60), (16.95, -1.63), (16.92, 4.95), (21.68, 5.01), (21.69, 11.23),
    (15.69, 11.29), (15.70, 10.92), (-15.97, 10.87), (-15.97, 11.36),
]

X0, X1 = -21.89, 21.69
F, FT = 10.9, 11.3
WALK, BACK = 6.1, 9.9
END = 5.2
BAY = (X1 - X0 - 2 * END) / 9
TOWER = END + 0.35
ARC, EAVE, TOP = 6.5, 18.6, 22.2
FLOORS = [(6.75, 9.1, 1.7), (11.2, 13.5, 1.6), (15.1, 17.2, 1.5)]
SLABS = [(6.5, 6.75, 0.85), (11.0, 11.2, 0.7), (14.9, 15.1, 0.65)]
FIGURE_PIERS = (1, 2, 3, 6, 7, 8)


def bay(i):
    if i == 0:
        return X0 + END / 2
    if i == 10:
        return X1 - END / 2
    return X0 + END + BAY * (i - 0.5)


XC = bay(5)
XE, XW = X0 + END, X1 - END


def face(x):
    return FT if x < XE or x > XW else F


def clip(points, y):
    out = []
    for p, q in zip(points, points[1:] + points[:1]):
        if p[1] <= y:
            out.append(p)
        if (p[1] - y) * (q[1] - y) < 0:
            t = (y - p[1]) / (q[1] - p[1])
            out.append((p[0] + t * (q[0] - p[0]), y))
    return out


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


def figure(x, y, z0, z1, width):
    kit.prism(kit.opening(width, z0, z1 - width / 2, z1, u=x), y - 0.02, y + 0.04, FIGURE, axis="y")


def disc(x, y0, y1, z, r, colour, sides=16):
    kit.prism([(x + r * math.cos(2 * math.pi * k / sides), z + r * math.sin(2 * math.pi * k / sides)) for k in range(sides)], y0, y1, colour, axis="y")


SLAB_PLAN = [(X0, BACK), (X1, BACK), (X1, FT), (XW, FT), (XW, F), (XE, F), (XE, FT), (X0, FT)]


COURT = [((8.70, -4.85), (-9.59, -4.87)), ((-9.59, -4.87), (-9.55, -12.30)), ((8.77, -11.80), (8.70, -4.85))]


def upper():
    kit.prism(clip(OUTLINE, BACK), ARC, EAVE, PAINT, base=DARK, cap=SLATE)


def court_windows():
    for a, b in COURT:
        with kit.side(a, b) as length:
            n = round(length / 3.2)
            for k in range(n):
                for sill in (7.2, 11.4, 15.2):
                    kit.hole(kit.opening(1.1, sill, sill + 1.9, sill + 1.9, u=length * (k + 0.5) / n), 0.4, PAINT, GLASS)


def body():
    kit.prism(clip(OUTLINE, WALK), 0.0, ARC, PAINT)
    kit.carve(upper, court_windows)
    kit.box(X0, WALK, 0.0, X0 + 0.6, BACK, ARC, STONE)
    kit.box(X1 - 0.6, WALK, 0.0, X1, BACK, ARC, STONE)
    kit.box(X0 + 0.6, WALK - 0.1, 0.0, X1 - 0.6, WALK + 0.05, ARC, DARK)


def arcade():
    kit.prism(SLAB_PLAN, 0.0, ARC, STONE)


def arches():
    for i in range(11):
        kit.prism(kit.opening(2.8, -0.5, 3.4, 4.8, u=bay(i), steps=6), BACK - 0.3, FT + 0.5, STONE, axis="y")


def arcade_trim():
    piers = [X0 + 0.3] + [(bay(i) + bay(i + 1)) / 2 for i in range(10)] + [X1 - 0.3]
    for x in piers:
        front_box(x - 0.3, x + 0.3, 0.0, 5.2, 0.12, STONE)
    for i in range(11):
        front_box(bay(i) - 0.25, bay(i) + 0.25, 4.75, 5.25, 0.14, STONE)
    front_box(X0, X1, 5.2, 5.4, 0.18, STONE)
    for x in piers[1:-1]:
        for dx in (-0.45, 0.45):
            front_box(x + dx - 0.17, x + dx + 0.17, 5.7, 6.1, 0.15, STONE)


def facade():
    kit.prism(SLAB_PLAN, ARC, EAVE, PAINT, cap=STONE)


def windows():
    for f, (sill, head, width) in enumerate(FLOORS):
        for i in range(11):
            if f and i == 5:
                continue
            with kit.frame(y=face(bay(i))):
                kit.hole(kit.opening(width, sill, head, head, u=bay(i)), 0.5, STONE, GLASS)
    with kit.frame(y=F):
        kit.hole(kit.opening(2.4, 11.2, 13.7, 14.9, u=XC, steps=6), 0.35, STONE, FIGURE)


def window_trim():
    for f, (sill, head, width) in enumerate(FLOORS):
        for i in range(11):
            if f and i == 5:
                continue
            x, y = bay(i), face(bay(i))
            with kit.frame(y=y):
                kit.surround(kit.opening(width, sill, head, head, u=x), 0.22, 0.12, STONE)
            w = width / 2
            for s in (-1, 1):
                kit.box(min(x + s * w, x + s * (w - 0.42)), y - 0.5, sill, max(x + s * w, x + s * (w - 0.42)), y - 0.42, head, STONE)
            kit.box(x - w - 0.35, y - 0.05, head + 0.22, x + w + 0.35, y + 0.3, head + 0.45, STONE)
            if f == 0:
                kit.prism([(x - w - 0.3, head + 0.45), (x + w + 0.3, head + 0.45), (x, head + 0.95)], y - 0.05, y + 0.22, STONE, axis="y")


def balconies():
    for f, (z0, z1, out) in enumerate(SLABS):
        runs = [(X0, X1)] if f == 0 else [(X0, XC - 1.9), (XC + 1.9, X1)]
        for a, b in runs:
            kit.box(a, F - 0.05, z0, b, F + out, z1, STONE)
            railing(a + 0.1, b - 0.1, F + out - 0.08, z1)
    kit.box(X0, F - 0.05, 17.9, X1, FT + 0.1, 18.2, STONE)
    kit.box(X0, F - 0.05, 18.2, X1, FT + 0.45, EAVE, STONE)
    railing(X0 + TOWER, X1 - TOWER, F + 0.55, EAVE)


def paintwork():
    for sill, head, _ in FLOORS:
        for i in FIGURE_PIERS:
            figure((bay(i) + bay(i + 1)) / 2, F, sill + 0.15, head + 0.1, 1.0)
        for x in (bay(0), bay(10)):
            for dx in (-1.6, 1.6):
                figure(x + dx, FT, sill + 0.3, head - 0.1, 0.6)
    for x in (X0 + 0.3, X1 - 0.3):
        front_box(x - 0.3, x + 0.3, ARC, 17.9, 0.12, STONE)
    for x in (XE, XW):
        kit.box(x - 0.35, F - 0.05, ARC, x + 0.35, FT + 0.12, 17.9, STONE)


def arms():
    for dx in (-1.75, 1.75):
        kit.box(XC + dx - 0.25, F - 0.05, 6.75, XC + dx + 0.25, F + 0.25, 17.9, STONE)
    with kit.frame(y=F):
        kit.surround(kit.opening(2.4, 11.2, 13.7, 14.9, u=XC, steps=6), 0.3, 0.2, STONE)
    shield = [(-0.8, 13.6), (-0.8, 12.3), (-0.55, 11.8), (0.0, 11.45), (0.55, 11.8), (0.8, 12.3), (0.8, 13.6)]
    kit.prism([(XC + u, z) for u, z in shield], F - 0.3, F + 0.3, STONE, axis="y")
    kit.prism([(XC - 0.7, 13.6), (XC + 0.7, 13.6), (XC + 0.55, 14.2), (XC, 14.0), (XC - 0.55, 14.2)], F - 0.3, F + 0.32, STONE, axis="y")
    outer = kit.segmental(XC - 1.7, XC + 1.7, 16.2, 1.0)
    inner = kit.segmental(XC - 1.3, XC + 1.3, 16.2, 0.7)
    kit.prism(outer + inner[::-1], F - 0.05, F + 0.3, STONE, axis="y")
    kit.box(XC - 1.8, F - 0.05, 15.95, XC + 1.8, F + 0.3, 16.2, STONE)
    kit.box(XC - 0.5, F - 0.05, 15.1, XC + 0.5, F + 0.25, 16.0, STONE)


def roofs():
    kit.prism([(2.4, EAVE), (F - 0.15, EAVE), ((2.4 + F - 0.15) / 2, EAVE + 3.9)], -20.2, 16.92, SLATE, axis="x", cap=PAINT, base=PAINT)
    kit.hip(-20.2, -9.59, -12.3, 2.4, EAVE, 2.6, SLATE)
    kit.hip(8.75, 16.92, -11.75, 2.4, EAVE, 2.6, SLATE)
    kit.hip(-9.59, 8.75, -4.86, 2.4, EAVE, 2.0, SLATE)
    for i in (1, 2, 3, 4, 6, 7, 8, 9):
        x = bay(i)
        kit.box(x - 0.65, 8.3, EAVE, x + 0.65, 10.3, 20.4, SLATE)
        kit.gable(x - 0.8, x + 0.8, 8.2, 10.45, 20.4, 0.6, SLATE, SLATE, front=SLATE)
        kit.box(x - 0.52, 10.25, 19.05, x + 0.52, 10.35, 20.25, STONE)
        kit.box(x - 0.4, 10.25, 19.15, x + 0.4, 10.4, 20.15, GLASS)


def crown():
    y = F - 0.55
    kit.cylinder(0.5, EAVE, 20.9, GILT, XC, y, segments=16)
    kit.ring(0.45, 0.62, 19.9, 20.05, GILT, XC, y, segments=16)
    kit.lathe([(0.7, 20.9), (0.95, 21.3), (1.0, 21.6), (0.6, 21.75), (0.35, 22.0), (0.2, 22.15), (0.0, 22.2)], GILT, XC, y, segments=16)
    kit.blob(0.16, 0.16, GILT, XC, y, 22.32, segments=8, steps=4)
    kit.bar((XC, y, 22.4), (XC, y, 22.9), 0.06, GILT, sides=6)
    kit.bar((XC - 0.2, y, 22.72), (XC + 0.2, y, 22.72), 0.05, GILT, sides=6)


def tower_bounds(s):
    return ((X0, X0 + TOWER, 5.1) if s < 0 else (X1 - TOWER, X1, 5.05))


def tower_walls():
    for s in (-1, 1):
        x0, x1, y0 = tower_bounds(s)
        kit.box(x0, y0, EAVE, x1, FT, TOP, PAINT)


def tower_windows():
    for s in (-1, 1):
        x0, x1, y0 = tower_bounds(s)
        with kit.frame(y=FT):
            kit.hole(kit.opening(1.4, 19.3, 21.5, 21.5, u=(x0 + x1) / 2), 0.45, STONE, GLASS)
        sides = [((x0, y0), (x0, FT)) if s < 0 else ((x1, FT), (x1, y0)), ((x1, y0), (x0, y0))]
        for a, b in sides:
            with kit.side(a, b) as length:
                kit.hole(kit.opening(1.2, 19.3, 21.3, 21.3, u=length / 2), 0.4, STONE, GLASS)


def tower_tops():
    for s in (-1, 1):
        x0, x1, y0 = tower_bounds(s)
        xt, yt = (x0 + x1) / 2, (y0 + FT) / 2
        with kit.frame(y=FT):
            kit.surround(kit.opening(1.4, 19.3, 21.5, 21.5, u=xt), 0.22, 0.12, STONE)
        for dx in (-0.7, 0.7):
            kit.box(xt + dx - 0.16, FT - 0.45, 19.3, xt + dx + 0.16, FT - 0.39, 21.5, STONE)
        kit.box(xt - 1.05, FT - 0.05, 21.72, xt + 1.05, FT + 0.3, 21.95, STONE)
        kit.box(xt - 1.1, FT - 0.05, 19.1, xt + 1.1, FT + 0.5, 19.3, STONE)
        railing(xt - 1.0, xt + 1.0, FT + 0.42, 19.3, 0.9)
        for dx in (-1.6, 1.6):
            figure(xt + dx, FT, 19.4, 21.6, 0.6)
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


with kit.frame(turn=TRUE_TURN):
    body()
    kit.carve(arcade, arches)
    arcade_trim()
    kit.carve(facade, windows)
    window_trim()
    balconies()
    paintwork()
    arms()
    roofs()
    crown()
    kit.carve(tower_walls, tower_windows)
    tower_tops()

kit.finish("plaza_mayor")
