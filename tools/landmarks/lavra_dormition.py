import itertools
import math

import kit

WALL, SHADE, GOLD, ROOF, VOID, BRICK, ICON = "marble", "marble_shade", "gold", "anthracite", "void", "brick_ochre", "azure"

XW, YW, YE = 22.55, -23.5, 17.6
RX, RY = 3.4, -19.6
GROUND, BELT, UPPER, EAVE, TOP = 7.6, 8.4, 15.5, 16.6, 19.2
PLAN = [(-XW, YW), (-RX, YW), (-RX, RY), (RX, RY), (RX, YW), (XW, YW), (XW, YE), (-XW, YE)]

NORTH, SOUTH = ((-XW, YW), (-XW, YE)), ((XW, YE), (XW, YW))
WING_N, WING_S = ((-RX, YW), (-XW, YW)), ((XW, YW), (RX, YW))
RECESS = ((RX, RY), (-RX, RY))
EAST = ((-XW, YE), (XW, YE))

APSES = [(-18.7, 3.85, 4.0, 4, 16.2), (-10.6, 4.1, 4.2, 4, 16.2), (0.0, 6.2, 6.1, 6, 17.2), (10.6, 4.1, 4.2, 4, 16.2), (18.7, 3.85, 4.0, 4, 16.2)]
BRICK_TOP = 6.2

CENTRAL = (0.0, 4.6, 4.4, 22.8, 30.5, 0.62)
CUPOLAS = [
    CENTRAL,
    (0.0, -13.6, 3.4, 18.0, 23.1, 0.55),
    (0.0, 14.2, 3.0, 19.0, 22.6, 0.55),
    (-17.7, -11.9, 2.95, 18.3, 22.6, 0.55),
    (17.7, -11.9, 2.95, 18.3, 22.6, 0.55),
    (-14.85, 10.5, 2.95, 18.3, 22.6, 0.55),
    (14.85, 10.5, 2.95, 18.3, 22.6, 0.55),
]

PEAR = [(1.02, 0.0), (1.12, 0.12), (1.2, 0.3), (1.23, 0.5), (1.2, 0.7), (1.1, 0.9), (0.92, 1.1), (0.7, 1.3), (0.5, 1.5), (0.36, 1.68), (0.28, 1.84), (0.24, 2.0)]
BULB = [(0.3, 0.0), (0.4, 0.1), (0.43, 0.22), (0.38, 0.36), (0.26, 0.5), (0.15, 0.62), (0.09, 0.74), (0.07, 0.85), (0.05, 0.95), (0.05, 1.1), (0.0, 1.12)]

WINDOW, SILL, HEAD = 1.6, 2.6, 5.6
UPPER_SILL, UPPER_HEAD = 9.8, 13.2
DOOR, DOOR_HEAD = 2.0, 4.8


def lerp(a, b, f):
    return (a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f)


def arc(cx, cz, r, a0, a1, steps):
    return [(cx + r * math.cos(math.radians(a0 + (a1 - a0) * i / steps)), cz + r * math.sin(math.radians(a0 + (a1 - a0) * i / steps))) for i in range(steps + 1)]


# A baroque gable's outline (u, z) from its base: outer scrolls s high to shoulders, an inner block w2 wide to h1, inner scrolls in to w3, and a segmental top from h3 to top.
def baroque(w, s, w2, h1, w3, h3, top):
    left = arc(-w + s, 0.0, s, 180.0, 90.0, 5) + [(-w2, s)] + arc(-w3, h1, w2 - w3, 180.0, 90.0, 5) + [(-w3, h3)]
    crown = kit.segmental(-w3, w3, h3, top - h3, steps=8)
    return left + crown[1:-1] + [(-u, z) for u, z in reversed(left)]


def chapel_gable():
    left = arc(-5.4, 0.0, 1.4, 180.0, 90.0, 5) + [(-5.4, 2.3)] + kit.segmental(-5.4, -3.4, 2.3, 0.9, 6)[1:-1] + [(-3.4, 2.3), (-1.2, 2.3)]
    return left + kit.segmental(-1.2, 1.2, 2.3, 1.2, 8)[1:-1] + [(-u, z) for u, z in reversed(left)]


GABLES = {
    "west": (baroque(7.25, 1.9, 4.6, 4.0, 3.0, 6.4, 7.9), [(0.0, 1.0, 5.4, 2.6), (-3.6, 0.6, 3.0, 1.3), (3.6, 0.6, 3.0, 1.3)], [(0.0, 7.9), (-5.35, 1.9), (5.35, 1.9)]),
    "transept": (baroque(7.2, 1.6, 4.4, 3.2, 2.9, 5.3, 6.5), [(0.0, 1.4, 4.6, 1.5), (-4.4, 0.4, 2.4, 1.1), (4.4, 0.4, 2.4, 1.1)], [(0.0, 6.5), (-5.6, 1.6), (5.6, 1.6)]),
    "chapel": (chapel_gable(), [(-3.0, 0.4, 2.0, 1.1), (0.0, 0.4, 2.2, 1.3), (3.0, 0.4, 2.0, 1.1)], [(0.0, 3.5), (-4.4, 3.2), (4.4, 3.2)]),
    "east": (baroque(5.75, 1.5, 3.6, 2.6, 2.3, 4.3, 5.3), [(0.0, 0.9, 4.0, 2.0)], [(0.0, 5.3)]),
    "apse": (baroque(4.8, 1.3, 2.9, 1.9, 1.8, 3.3, 4.0), [(0.0, 0.5, 2.8, 1.5)], [(0.0, 4.0)]),
}

PLACES = [
    (WING_N, 9.575, "west"),
    (WING_S, 9.575, "west"),
    (NORTH, 25.5, "transept"),
    (NORTH, 9.1, "chapel"),
    (SOUTH, 15.6, "transept"),
    (SOUTH, 32.0, "chapel"),
    (EAST, XW, "east"),
    (EAST, XW - 14.7, "apse"),
    (EAST, XW + 14.7, "apse"),
]

FACADES = [
    (NORTH, "wwbbwwdww", "wwwwwwwww", False),
    (SOUTH, "wwdwwwwww", "wwwwwwwww", False),
    (WING_N, "dwd", "www", True),
    (WING_S, "dwd", "www", True),
]


def icon(u, z0, z1, width):
    outline = kit.opening(width, z0, z1 - width / 2, z1, u=u)
    kit.prism(outline, -0.05, 0.1, ICON, axis="y")
    kit.surround(outline, 0.18, 0.16, GOLD)


def sun(u, z):
    kit.box(u - 0.12, -0.32, z, u + 0.12, -0.08, z + 0.7, GOLD)
    kit.prism(kit.trace(kit.Polygon(0.45, 12, x=u, y=z + 1.12)), -0.28, -0.12, GOLD, axis="y")


def band(a, b, z0, z1, kinds):
    length = math.dist(a, b)
    bay = length / len(kinds)
    i = 0
    for kind, run in itertools.groupby(kinds):
        n = len(list(run))
        line = kit.Line(lerp(a, b, i * bay / length), lerp(a, b, (i + n) * bay / length))
        i += n
        if kind == "w" and z0 < GROUND:
            kit.openings(line, n, z0, z1, WINDOW, SILL, HEAD, WALL, VOID, depth=0.6, back=0.6)
        elif kind == "w":
            kit.openings(line, n, z0, z1, WINDOW, UPPER_SILL, UPPER_HEAD, WALL, VOID, depth=0.6, back=0.6)
        elif kind == "a":
            kit.openings(line, n, z0, z1, 1.0, z0 + 1.0, z0 + 3.2, WALL, VOID, depth=0.6, back=0.6, arch=True)
        elif kind == "d":
            kit.openings(line, n, z0, z1, DOOR, z0, DOOR_HEAD, WALL, GOLD, depth=0.6, back=0.6)
        elif kind == "p":
            kit.openings(line, n, z0, z1, 1.8, z0, 5.0, WALL, GOLD, depth=0.6, back=0.6, arch=True)
        elif kind == "b":
            kit.openings(line, 3, z0, z1, 1.5, 1.0, 4.8, BRICK, VOID, depth=0.5, back=0.7, arch=True)
        else:
            kit.wall(line, z0, z1, 1.2, WALL)


def pilasters(length, count, z0=0.7, z1=UPPER):
    for k in range(count + 1):
        u = min(max(length * k / count, 0.45), length - 0.45)
        kit.box(u - 0.45, -0.05, z0, u + 0.45, 0.3, z1, WALL)


def facade(a, b, ground, upper, gilded):
    band(a, b, 0.0, GROUND, ground)
    band(a, b, BELT, UPPER, upper)
    with kit.side(a, b) as length:
        bay = length / len(ground)
        pilasters(length, len(ground))
        for i, kind in enumerate(ground):
            u = (i + 0.5) * bay
            if kind == "w":
                kit.surround(kit.opening(WINDOW, SILL, HEAD, HEAD, u=u), 0.28, 0.14, WALL)
                if gilded:
                    kit.prism(kit.segmental(u - 0.9, u + 0.9, HEAD + 0.4, 0.55, steps=6), -0.05, 0.24, GOLD, axis="y")
            elif kind == "d":
                for x0, x1 in ((u - DOOR / 2 - 0.35, u - DOOR / 2), (u + DOOR / 2, u + DOOR / 2 + 0.35)):
                    kit.box(x0, -0.05, 0.7, x1, 0.2, DOOR_HEAD + 0.35, WALL)
                kit.box(u - DOOR / 2 - 0.35, -0.05, DOOR_HEAD, u + DOOR / 2 + 0.35, 0.2, DOOR_HEAD + 0.35, WALL)
                kit.prism(kit.segmental(u - 1.3, u + 1.3, DOOR_HEAD + 0.5, 0.7, steps=6), -0.05, 0.3, GOLD if gilded else WALL, axis="y")
        for i, kind in enumerate(upper):
            u = (i + 0.5) * bay
            kit.surround(kit.opening(WINDOW, UPPER_SILL, UPPER_HEAD, UPPER_HEAD, u=u), 0.28, 0.14, WALL)
            base = UPPER_HEAD + 0.35
            if i % 2:
                head = [(u - 1.2, base), (u + 1.2, base), (u, base + 0.75)]
            else:
                head = kit.segmental(u - 1.2, u + 1.2, base, 0.6, steps=6)
            kit.prism(head, -0.05, 0.32, WALL, axis="y")
            if gilded:
                kit.prism(kit.segmental(u - 0.6, u + 0.6, base + 0.05, 0.4, steps=4), 0.3, 0.42, GOLD, axis="y")


def recess():
    band(RECESS[0], RECESS[1], 0.0, GROUND, "wpw")
    band(RECESS[0], RECESS[1], BELT, 12.4, "aaa")
    band(RECESS[0], RECESS[1], 12.4, UPPER, "-")
    for a, b in (((-RX, RY), (-RX, YW)), ((RX, YW), (RX, RY))):
        band(a, b, 0.0, GROUND, "-")
        band(a, b, BELT, UPPER, "-")
    with kit.side(*RECESS) as length:
        mid = length / 2
        pilasters(length, 1)
        for s in (-1, 1):
            kit.box(mid + s * 1.15 - 0.3, -0.05, 0.0, mid + s * 1.15 + 0.3, 0.55, 7.2, WALL)
        kit.box(mid - 1.6, -0.05, 5.0, mid + 1.6, 0.4, 7.2, WALL)
        with kit.frame(y=0.4):
            icon(mid, 5.3, 7.0, 1.3)
        ogee = [(mid + 2.6 * math.cos(math.pi * i / 12), 7.3 + 1.5 * (0.5 - 0.5 * math.cos(math.pi * (1 - abs(1 - 2 * i / 12))))) for i in range(13)]
        kit.prism(ogee[:6] + [(mid, 9.3)] + ogee[7:] + [(mid - 2.6, 7.0), (mid + 2.6, 7.0)], -0.05, 1.3, GOLD, axis="y")
        for k in range(3):
            u = (k + 0.5) * length / 3
            kit.surround(kit.opening(1.0, BELT + 1.0, BELT + 2.7, BELT + 3.2, u=u), 0.22, 0.12, WALL)
        disc = kit.trace(kit.Polygon(0.85, 20, x=mid, y=13.9))
        kit.prism(disc, -0.3, 0.02, VOID, axis="y")
        kit.surround(disc, 0.3, 0.14, WALL)
    curve = [(RX + 0.2 - (RX + 0.2) * i / 8, 16.5 + 1.9 * (0.5 - 0.5 * math.cos(math.pi * i / 8))) for i in range(9)]
    kit.prism([(-RX - 0.2, 15.9), (RX + 0.2, 15.9)] + curve + [(-u, z) for u, z in reversed(curve[:-1])], RY - 1.4, -16.9, GOLD, axis="y")


def apse(xc, a, d, n, top):
    points = [(xc + a * math.cos(math.pi - math.pi * k / n), YE + d * math.sin(math.pi - math.pi * k / n)) for k in range(n + 1)]
    for p, q in itertools.pairwise(points):
        line = kit.Line(p, q)
        kit.openings(line, 1, 0.0, BRICK_TOP, 1.0, 1.8, 4.6, BRICK, VOID, depth=0.5, back=0.7, arch=True)
        kit.wall(line, BRICK_TOP, top, 1.2, WALL)
        with kit.side(p, q) as length:
            for u in (0.25, length - 0.25):
                kit.box(u - 0.25, -0.05, BRICK_TOP, u + 0.25, 0.25, top - 0.5, WALL)
            width = 1.1 if n > 4 else 0.9
            icon(length / 2, 7.3, 10.6, width)
            icon(length / 2, 11.5, 14.8 if top < 17.0 else 15.6, width)
    loop = kit.Loop(points)
    kit.sweep(loop, [(-0.3, BRICK_TOP), (0.15, BRICK_TOP), (0.15, BRICK_TOP + 0.4), (-0.3, BRICK_TOP + 0.4)], WALL, closed=True)
    kit.sweep(loop, [(-0.4, top - 0.7), (0.15, top - 0.7), (0.5, top - 0.3), (0.5, top), (-0.4, top)], WALL, closed=True)
    rise = 2.4 if n > 4 else 1.8
    rings = [(top + rise * h, [(xc + f * (x - xc), YE + f * (y - YE)) for x, y in points]) for f, h in ((1.07, 0.0), (0.72, 0.38), (0.38, 0.76), (0.0, 1.0))]
    kit.loft(rings, GOLD, base=GOLD)


def cross(x, y, z, h, t):
    kit.box(x - t / 2, y - t / 2, z, x + t / 2, y + t / 2, z + h, GOLD)
    for at, half in ((0.6, 0.36), (0.82, 0.2)):
        kit.box(x - half * h, y - t / 2, z + at * h - t / 2, x + half * h, y + t / 2, z + at * h + t / 2, GOLD)
    kit.bar((x - 0.22 * h, y, z + 0.26 * h), (x + 0.22 * h, y, z + 0.36 * h), t / 2, GOLD)


def octagon(apothem, x, y):
    return kit.Polygon(apothem / math.cos(math.pi / 8), 8, start=22.5, x=x, y=y)


def cupola(x, y, r, z0, z1, lantern):
    kit.openings(octagon(r, x, y), 8, z0, z1, 0.42 * r, z0 + 0.25 * (z1 - z0), z1 - 0.7, WALL, VOID, depth=0.4, back=0.5, arch=True)
    corner = r / math.cos(math.pi / 8)
    for k in range(8):
        b = math.radians(22.5 + 45.0 * k)
        with kit.frame(x + corner * math.sin(b), y + corner * math.cos(b), turn=math.degrees(b)):
            kit.box(-0.3, -0.35, z0, 0.3, 0.2, z1, WALL)
    kit.prism(kit.trace(octagon(r + 0.35, x, y)), z1, z1 + 0.4, WALL)
    base = z1 + 0.4
    neck = base + PEAR[-1][1] * r
    foot = neck + 0.06 * r
    crown = foot + lantern * r
    bulb = crown + 0.08 * r
    kit.lathe([(p * r, base + h * r) for p, h in PEAR], GOLD, x, y, segments=48 if r > 4.0 else 40)
    kit.ribs([(p * r, base + h * r) for p, h in PEAR[:-1]], 8, 0.09 * r, 0.06 * r, "gold_shade", x, y, start=22.5)
    kit.prism(kit.trace(octagon(0.36 * r, x, y)), neck - 0.1, foot, GOLD)
    kit.openings(octagon(0.31 * r, x, y), 8, foot, crown, 0.15 * r, foot + 0.1 * r, crown - 0.07 * r, GOLD, VOID, depth=0.15, back=0.15, arch=True)
    kit.prism(kit.trace(octagon(0.38 * r, x, y)), crown, bulb, GOLD)
    kit.lathe([(p * r, bulb + h * r) for p, h in BULB], GOLD, x, y, segments=24)
    cross(x, y, bulb + 1.05 * r, 0.6 * r, max(0.36, 0.1 * r))


def pedestal(x, y, r, z1):
    kit.prism(kit.trace(octagon(r + 0.45, x, y)), 15.8, z1 - 0.35, WALL)
    kit.prism(kit.trace(octagon(r + 0.75, x, y)), z1 - 0.35, z1, WALL)


def roofs():
    kit.prism(PLAN, 16.2, EAVE, ROOF)
    ring = [(-XW, RY), (XW, RY), (XW, YE), (-XW, YE)]
    kit.loft([(EAVE, ring), (TOP, kit.offset(ring, -7.4))], ROOF, cap=ROOF, smooth=False)
    for s in (-1, 1):
        x0, x1 = sorted((s * (XW + RX) / 2 - 7.6 * s, s * (XW + RX) / 2 + 7.6 * s))
        kit.gable(x0, x1, YW + 0.2, -9.0, EAVE, 4.0, WALL, ROOF)
    with kit.frame(turn=90.0):
        kit.gable(-8.8, 4.8, -XW + 0.25, -9.0, EAVE, 4.0, WALL, ROOF)
        kit.gable(-8.8, 4.8, 9.0, XW - 0.25, EAVE, 4.0, WALL, ROOF)
        kit.gable(-CENTRAL[1] - 8.0, -CENTRAL[1] + 8.0, -11.0, 11.0, TOP - 0.4, 3.4, WALL, ROOF)
    kit.gable(-8.0, 8.0, -9.5, 10.8, TOP - 0.4, 3.4, WALL, ROOF)


def gables():
    for (a, b), u, kind in PLACES:
        outline, icons, suns = GABLES[kind]
        with kit.side(a, b), kit.frame(x=u, z=EAVE):
            kit.prism(outline, -0.8, 0.0, WALL, axis="y")
            for du, z0, z1, width in icons:
                icon(du, z0, z1, width)
            for du, z in suns:
                sun(du, z)
            if kind == "transept":
                for du in (-2.5, 2.5):
                    lobes = [(du + (0.55 + 0.3 * abs(math.cos(2 * t))) * math.cos(t), 2.9 + (0.55 + 0.3 * abs(math.cos(2 * t))) * math.sin(t)) for t in (2 * math.pi * i / 24 for i in range(24))]
                    kit.prism(lobes, -0.4, 0.02, VOID, axis="y")
                    kit.surround(lobes, 0.2, 0.14, WALL)


section = [(-0.3, 0.0), (0.15, 0.0), (0.15, 0.7), (-0.3, 0.7)]
loop = kit.Loop(PLAN)
kit.sweep(loop, section, ROOF, closed=True)
kit.sweep(loop, [(-0.3, GROUND), (0.3, GROUND), (0.3, BELT), (-0.3, BELT)], WALL, closed=True)
kit.sweep(loop, [(-0.4, UPPER), (0.15, UPPER), (0.15, UPPER + 0.35), (0.45, UPPER + 0.6), (0.7, UPPER + 0.8), (0.7, EAVE), (-0.4, EAVE)], WALL, closed=True)
for (a, b), ground, upper, gilded in FACADES:
    facade(a, b, ground, upper, gilded)
kit.wall(kit.Line(*EAST), 0.0, UPPER, 1.2, WALL)
recess()
for spec in APSES:
    apse(*spec)
roofs()
gables()
cx, cy = CENTRAL[:2]
kit.prism(kit.trace(octagon(5.2, cx, cy)), 19.5, CENTRAL[3] - 0.4, WALL)
kit.prism(kit.trace(octagon(5.5, cx, cy)), CENTRAL[3] - 0.4, CENTRAL[3], WALL)
for x, y, r, z0, z1, lantern in CUPOLAS[3:]:
    pedestal(x, y, r, z0)
for spec in CUPOLAS:
    cupola(*spec)

kit.finish("lavra_dormition")
