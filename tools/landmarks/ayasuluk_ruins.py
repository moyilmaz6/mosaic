import math

import kit

STONE, STONE_SHADE = "travertine", "travertine_shade"
MARBLE = "marble"
BRICK = "brick_ochre"
FLOOR = "travertine_shade"
VOID = "void"
SLAB = 0.2

HAMAM_PLAN = [(-185.94, 25.05), (-165.58, 29.40), (-158.86, -2.04), (-179.11, -6.39)]
HAMAM_AT = (-172.37, 11.50, -12.06)
HAMAM_HALF = (10.41, 16.08)
HAMAM_WALL = 4.6
HAMAM_HOT = (-9.6, 8.0)
HAMAM_NORTH_ROOMS = (-4.9, 4.35)
HAMAM_CORNERS = ((-6.0, 4.3), (6.2, 4.5), (-6.3, -6.4), (5.8, -7.0))
HAMAM_CENTRE = (0.6, -1.3)
HAMAM_COLUMNS = ((-3.3, 22.6), (3.3, 22.6))

PIERS = [
    ([(150.03, 17.87), (148.98, 15.63), (146.74, 16.69), (147.80, 18.92)], 1.8),
    ([(154.86, 15.04), (153.81, 12.68), (151.68, 13.86), (152.62, 16.10)], 2.4),
    ([(159.57, 12.68), (158.51, 10.33), (156.40, 11.51), (157.34, 13.75)], 1.6),
    ([(163.81, 9.97), (162.75, 7.74), (160.63, 8.92), (161.58, 11.03)], 2.2),
    ([(168.76, 7.15), (167.69, 4.80), (165.46, 5.98), (166.52, 8.20)], 2.6),
    ([(173.81, 4.44), (172.76, 2.20), (170.52, 3.26), (171.58, 5.50)], 1.9),
    ([(179.23, 1.61), (178.17, -0.73), (175.94, 0.45), (177.00, 2.67)], 5.0),
    ([(186.88, -1.56), (185.82, -3.92), (183.71, -2.74), (184.64, -0.50)], 6.4),
    ([(191.47, -4.03), (190.41, -6.39), (188.18, -5.21), (189.24, -2.97)], 6.4),
    ([(196.78, -6.62), (195.71, -8.97), (193.60, -7.80), (194.54, -5.57)], 10.2),
]
PIER_COURSES = (1.15, 0.35)
ARCH_SPRING, ARCH_TOP = 6.4, 9.0


def floor(plan):
    kit.prism(plan, 0.0, SLAB, FLOOR)


def broken_dome(x, y, z, r, rise, thick, keep, segments=16, steps=8):
    a0, a1 = keep
    with kit.welded():
        for i in range(segments):
            t0 = math.radians(a0 + (a1 - a0) * i / segments)
            t1 = math.radians(a0 + (a1 - a0) * (i + 1) / segments)
            for j in range(steps):
                p0, p1 = math.pi / 2 * j / steps, math.pi / 2 * (j + 1) / steps
                for rr, hh, colour, sign in ((r, rise, BRICK, 1), (r - thick, rise - thick, VOID, -1)):
                    quad = [(x + rr * math.cos(p) * math.cos(t), y + rr * math.cos(p) * math.sin(t), z + hh * math.sin(p))
                            for p, t in ((p0, t0), (p0, t1), (p1, t1), (p1, t0))]
                    mid = (math.cos((p0 + p1) / 2) * math.cos((t0 + t1) / 2), math.cos((p0 + p1) / 2) * math.sin((t0 + t1) / 2), math.sin((p0 + p1) / 2))
                    kit.face(quad, tuple(sign * c for c in mid), colour, smooth=True)
    for a in (a0, a1):
        t = math.radians(a)
        n = (-math.sin(t), math.cos(t), 0.0) if a == a0 else (math.sin(t), -math.cos(t), 0.0)
        for j in range(steps):
            p0, p1 = math.pi / 2 * j / steps, math.pi / 2 * (j + 1) / steps
            edge = [(x + rr * math.cos(p) * math.cos(t), y + rr * math.cos(p) * math.sin(t), z + hh * math.sin(p))
                    for rr, hh, p in ((r, rise, p0), (r, rise, p1), (r - thick, rise - thick, p1), (r - thick, rise - thick, p0))]
            kit.face(edge, n, BRICK)


def ragged(x0, x1, y0, y1, heights, colour=STONE):
    n = len(heights)
    for i, h in enumerate(heights):
        if abs(x1 - x0) >= abs(y1 - y0):
            a, b = x0 + (x1 - x0) * i / n, x0 + (x1 - x0) * (i + 1) / n
            kit.box(min(a, b), y0, SLAB, max(a, b), y1, h, colour, top=STONE_SHADE)
        else:
            a, b = y0 + (y1 - y0) * i / n, y0 + (y1 - y0) * (i + 1) / n
            kit.box(x0, min(a, b), SLAB, x1, max(a, b), h, colour, top=STONE_SHADE)


def hamam():
    floor(HAMAM_PLAN)
    hx, hy = HAMAM_HALF
    south, north = HAMAM_HOT
    w = 1.1
    with kit.frame(*HAMAM_AT[:2], turn=HAMAM_AT[2]):
        kit.box(-hx, south, SLAB, hx, north, HAMAM_WALL, STONE, top=STONE_SHADE)
        cx, cy = HAMAM_CENTRE
        kit.prism(kit.trace(kit.Polygon(4.3, 8, start=22.5, x=cx, y=cy)), HAMAM_WALL, 6.4, STONE, cap=STONE_SHADE)
        kit.cylinder(3.75, 6.4, 6.8, BRICK, cx, cy, segments=32)
        kit.dome(3.75, 6.8, 2.8, BRICK, cx, cy, segments=32, steps=8)
        for x, y in HAMAM_CORNERS:
            kit.box(x - 2.7, y - 2.7, HAMAM_WALL, x + 2.7, y + 2.7, 5.1, STONE, top=STONE_SHADE)
            kit.cylinder(2.35, 5.1, 5.4, BRICK, x, y, segments=24)
            kit.dome(2.35, 5.4, 1.9, BRICK, x, y, segments=24, steps=6)

        west, east = HAMAM_NORTH_ROOMS
        top = hy - 0.6
        kit.box(-hx, north, SLAB, hx, north + 0.3, 1.0, STONE, top=STONE_SHADE)
        ragged(-hx, -hx + w, north, top, (3.4, 2.8, 3.1))
        ragged(hx - w, hx, north, top, (3.0, 3.6, 2.6))
        ragged(-hx, west, top - w, top, (2.6, 3.3))
        ragged(east, hx, top - w, top, (3.2, 2.4))
        ragged(west - w / 2, west + w / 2, north, top, (2.4, 3.0))
        ragged(east - w / 2, east + w / 2, north, top, (3.0, HAMAM_WALL))
        kit.box(west + w / 2, top - w, SLAB, east - w / 2, top, HAMAM_WALL, STONE, top=STONE_SHADE)
        mx, my, r = (west + east) / 2, (north + top) / 2, 3.4
        kit.box(mx - r, my + r - 2.0, HAMAM_WALL - 0.4, mx + r, top, HAMAM_WALL, STONE, top=STONE_SHADE)
        broken_dome(mx, my, HAMAM_WALL, r, 3.0, 0.5, (15.0, 165.0))

        kit.box(-hx, -hy + 0.8, SLAB, hx, south, 3.3, STONE, top=STONE_SHADE)
        kit.prism([(-hy + 0.8, 3.3), (south, 3.3), (south - 1.2, 4.3), (-hy + 2.0, 4.3)], -hx + 0.6, hx - 0.6, STONE_SHADE, axis="x")
        kit.box(-3.8, -hy, SLAB, 3.8, -hy + 0.8, 3.6, STONE, top=STONE_SHADE)
        kit.box(-1.0, -hy - 0.02, SLAB, 1.0, -hy + 0.6, 2.6, VOID)

        for x, y in HAMAM_COLUMNS:
            kit.column(x, y, 0.0, 5.4, 0.5, MARBLE)


def centre(points):
    return sum(p[0] for p in points) / len(points), sum(p[1] for p in points) / len(points)


def pier(outline, h):
    floor(outline)
    kit.prism(outline, SLAB, h, STONE, cap=STONE_SHADE)
    stone, brick = PIER_COURSES
    band = kit.offset(outline, 0.06)
    z = SLAB + stone
    while z + brick < h - 0.3:
        kit.prism(band, z, z + brick, BRICK)
        z += stone + brick


def voussoirs(a, b, steps, upto, top, broken=False):
    (ax, ay), (bx, by) = centre(a), centre(b)
    length = math.hypot(bx - ax, by - ay)
    y0, y1 = 1.2, length - 1.2
    r = (y1 - y0) / 2
    arc = [(y0 + r - r * math.cos(math.pi * i / steps), ARCH_SPRING + r * math.sin(math.pi * i / steps)) for i in range(upto + 1)]
    with kit.frame(ax, ay, turn=math.degrees(math.atan2(bx - ax, by - ay))):
        if not broken:
            kit.box(-1.15, -1.2, ARCH_SPRING, 1.15, y0, top, STONE, top=STONE_SHADE)
            kit.box(-1.15, y1, ARCH_SPRING, 1.15, length - 1.2 + 2.4, top, STONE, top=STONE_SHADE)
        for i, ((u0, z0), (u1, z1)) in enumerate(zip(arc, arc[1:])):
            t0 = t1 = top
            if broken:
                t0, t1 = z0 + 1.0 + 0.3 * (upto - i), z1 + 1.0 + 0.3 * (upto - i - 1)
            kit.prism([(u0, z0), (u1, z1), (u1, t1), (u0, t0)], -1.15, 1.15, BRICK, axis="x", cap=STONE_SHADE)


def aqueduct():
    for outline, h in PIERS:
        pier(outline, h)
    (a, _), (b, _), (c, h) = PIERS[7], PIERS[8], PIERS[9]
    voussoirs(a, b, 8, 8, ARCH_TOP)
    voussoirs(c, b, 8, 3, h, broken=True)
    x, y = centre(c)
    kit.cylinder(0.85, h, h + 0.55, VOID, x, y, segments=10, top=1.05, smooth=False)


hamam()
aqueduct()

kit.finish("ayasuluk_ruins", cell=1.0)
