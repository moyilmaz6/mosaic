import math

import kit

WHITE, PINK, GLASS, ROOF, PANE, IRON = "marble", "rose_deep", "glass", "lead", "glass_light", "anthracite"

FRONT_Y, WEST_X, SOUTH_Y, EAST_X = 39.62, -31.93, -40.45, 30.55
INNER_X, INNER_Y = -19.9, 26.55
CHAMFER, PROUD = 4.2, 0.5
DERY = (2.45, 11.45)
PREO = (-26.9, -17.9)

PINK_TOP, EAVE, ROOF_RISE = 9.6, 19.8, 3.0
INNER_EAVE, INNER_RISE = 16.2, 2.2
SPRING, GLASS_RISE = 16.0, 4.3

STREET = [(WEST_X, SOUTH_Y), (INNER_X, SOUTH_Y), (INNER_X, INNER_Y), (EAST_X, INNER_Y), (EAST_X, FRONT_Y),
          (DERY[1], FRONT_Y), (DERY[1], FRONT_Y + PROUD), (DERY[0], FRONT_Y + PROUD), (DERY[0], FRONT_Y),
          (WEST_X + CHAMFER, FRONT_Y), (WEST_X, FRONT_Y - CHAMFER), (WEST_X, PREO[1]), (WEST_X - PROUD, PREO[1]),
          (WEST_X - PROUD, PREO[0]), (WEST_X, PREO[0])]
EAVES = [(WEST_X, SOUTH_Y), (INNER_X, SOUTH_Y), (INNER_X, INNER_Y), (EAST_X, INNER_Y), (EAST_X, FRONT_Y),
         (WEST_X + CHAMFER, FRONT_Y), (WEST_X, FRONT_Y - CHAMFER)]
RIDGE_X, RIDGE_Y = (WEST_X + INNER_X) / 2, (INNER_Y + FRONT_Y) / 2
RIDGE = [(RIDGE_X, SOUTH_Y + 6.0), (RIDGE_X, SOUTH_Y + 6.0), (RIDGE_X, RIDGE_Y), (EAST_X - 6.5, RIDGE_Y),
         (EAST_X - 6.5, RIDGE_Y), (RIDGE_X, RIDGE_Y), (RIDGE_X, RIDGE_Y)]

NORTH_ARM = (1.6, 12.3, -16.9, INNER_Y)
WEST_ARM = (INNER_X, 1.6, -27.85, -16.9)
CROSS = (1.6, 12.3, -27.85, -16.9)
COURT = (INNER_X, -8.1, -4.9, INNER_Y)

RANGES = [(-8.1, 1.6, -4.9, INNER_Y + 0.2), (INNER_X - 0.2, 1.6, -16.9, -4.9), (INNER_X - 0.2, 32.0, SOUTH_Y, -27.85),
          (12.3, 26.0, -27.85, INNER_Y + 0.2), (26.0, EAST_X, 20.1, INNER_Y + 0.2)]

SHOP = (2.8, 0.3, 4.4, 4.4)
STOREYS = {"f2": (1.5, 6.2, 8.8, 8.8), "f3": (1.5, 11.0, 13.8, 13.8), "f4": (1.5, 15.0, 16.9, 17.65)}
ARCH = (5.0, 0.0, 4.6, 7.1)
COURT_ROWS = [(1.4, 1.0, 3.6, 3.6), (1.4, 6.3, 8.7, 8.7), (1.4, 11.0, 13.4, 13.4), (1.4, 15.2, 17.4, 17.4)]

CORNICE = [(-0.4, 18.2), (0.2, 18.2), (0.2, 18.8), (0.45, 19.0), (0.9, 19.3), (0.9, EAVE), (-0.4, EAVE)]
BELT = [(-0.4, PINK_TOP), (0.35, PINK_TOP), (0.35, PINK_TOP + 0.45), (-0.4, PINK_TOP + 0.45)]
URN = [(0.8, 0.0), (0.8, 0.12), (0.45, 0.2), (0.4, 0.3), (1.0, 0.5), (1.1, 0.65), (0.6, 0.85), (0.7, 0.95), (0.0, 1.05)]
PARAPET = [(-0.35, EAVE), (0.0, EAVE), (0.0, EAVE + 0.8), (-0.35, EAVE + 0.8)]


def regular(u0, u1, count):
    return [u0 + (u1 - u0) * (k + 0.5) / count for k in range(count)]


# Street faces: (a, b, window axes u, the entrance axis u or None, balconied axes u); outside to the left of a to b.
def facades():
    dery = (DERY[1] - DERY[0]) / 2
    preo = (PREO[1] - PREO[0]) / 2
    return [
        ((WEST_X + CHAMFER, FRONT_Y), (DERY[0], FRONT_Y), regular(0.0, DERY[0] - WEST_X - CHAMFER, 8), None, ()),
        ((DERY[0], FRONT_Y + PROUD), (DERY[1], FRONT_Y + PROUD), [dery - 2.9, dery, dery + 2.9], dery, (dery,)),
        ((DERY[1], FRONT_Y), (EAST_X, FRONT_Y), regular(0.0, EAST_X - DERY[1], 5), None, ()),
        ((WEST_X, FRONT_Y - CHAMFER), (WEST_X + CHAMFER, FRONT_Y), [CHAMFER * math.sqrt(0.5)], None, ()),
        ((WEST_X, PREO[1]), (WEST_X, FRONT_Y - CHAMFER), regular(0.0, FRONT_Y - CHAMFER - PREO[1], 14), None, ()),
        ((WEST_X - PROUD, PREO[0]), (WEST_X - PROUD, PREO[1]), [preo - 2.9, preo, preo + 2.9], preo, (preo,)),
        ((WEST_X, SOUTH_Y), (WEST_X, PREO[0]), regular(0.0, PREO[0] - SOUTH_Y, 4), None, ()),
    ]


def court_faces():
    x0, x1, y0, y1 = COURT
    return [((x0, y1), (x0, y0), COURT_ROWS), ((-2.45, y1), (x0, y1), COURT_ROWS),
            ((x1, y0), (x1, y1 - 2.6), COURT_ROWS[:3]), ((x0, y0), (x1, y0), COURT_ROWS[:3])]


def window(u, width, sill, spring, crown):
    return kit.opening(width, sill, spring, crown, u=u, steps=3)


def street_cuts(z0, z1, depth):
    for a, b, axes, door, _ in facades():
        with kit.side(a, b):
            for u in axes:
                if door is not None and abs(u - door) < 0.1:
                    if z0 == 0.0:
                        kit.hole(window(u, *ARCH), 13.6, PINK, PINK)
                else:
                    if z0 == 0.0:
                        kit.hole(window(u, *SHOP), depth, PINK, GLASS)
                for name, row in STOREYS.items():
                    if z0 <= row[1] < z1 and not (name == "f2" and door is not None and abs(u - door) < 0.1):
                        kit.hole(window(u, *row), depth, PINK if z0 == 0.0 else WHITE, GLASS)
    for a, b, rows in court_faces()[:2]:
        with kit.side(a, b) as length:
            for u in regular(0.0, length, max(1, round(length / 3.4))):
                for row in rows:
                    if z0 <= row[1] < z1:
                        kit.hole(window(u, *row), 0.4, WHITE, GLASS)


def lower():
    kit.prism(STREET, 0.0, PINK_TOP, PINK)


def lower_cuts():
    street_cuts(0.0, PINK_TOP, 0.5)


def upper():
    kit.prism(STREET, PINK_TOP, EAVE, WHITE)


def upper_cuts():
    street_cuts(PINK_TOP, EAVE, 0.5)


def inner():
    for x0, x1, y0, y1 in RANGES:
        kit.box(x0, y0, 0.0, x1, y1, INNER_EAVE, WHITE)


def inner_cuts():
    for a, b, rows in court_faces()[2:]:
        with kit.side(a, b) as length:
            for u in regular(0.0, length, max(1, round(length / 3.4))):
                for row in rows:
                    kit.hole(window(u, *row), 0.4, WHITE, GLASS)


def mouldings():
    path = kit.Loop(STREET)
    for section in (CORNICE, BELT):
        kit.sweep(path, section, WHITE, smooth=False)
    kit.sweep(path, PARAPET, WHITE, closed=True, smooth=False)
    for a, b, axes, door, balconies in facades():
        with kit.side(a, b) as length:
            gaps = [(door - ARCH[0] / 2 - 0.5, door + ARCH[0] / 2 + 0.5)] if door is not None else []
            for u0, u1 in kit.spans(0.0, length, gaps):
                kit.relief(u0, u1, 4.8, 5.3, 0.3, WHITE, bottom=True)
            for k, u in enumerate(axes):
                if door is None or abs(u - door) > 0.1:
                    kit.surround(window(u, *STOREYS["f2"]), 0.3, 0.12, WHITE)
                    if k % 2 and len(axes) > 1:
                        balcony(u - 0.95, u + 0.95, 10.95, 0.7)
            for u0, u1 in zip(axes, axes[1:]):
                if door is None:
                    kit.lathe([(0.28 * r, EAVE + 0.8 + 1.3 * h) for r, h in URN], WHITE, x=(u0 + u1) / 2, y=-0.17, segments=8)
            for u in balconies:
                balcony(u - 1.6, u + 1.6, PINK_TOP + 0.45)
                balcony(u - 1.0, u + 1.0, 14.4)
            if door is not None:
                portal(door)


def balcony(u0, u1, z, out=1.0):
    kit.box(u0, -0.1, z - 0.3, u1, out, z, WHITE)
    kit.box(u0, out - 0.25, z, u1, out, z + 1.0, WHITE)
    kit.box(u0, -0.1, z + 0.9, u0 + 0.25, out, z + 1.0, WHITE)
    kit.box(u1 - 0.25, -0.1, z + 0.9, u1, out, z + 1.0, WHITE)


def portal(u):
    w, _, spring, crown = ARCH
    for s in (-1, 1):
        kit.box(u + s * w / 2, -0.05, 0.0, u + s * (w / 2 + 0.5), 0.35, spring, WHITE)
    outer = [(u + (w / 2 + 0.5) * math.cos(t * math.pi / 12), spring + (w / 2 + 0.5) * math.sin(t * math.pi / 12)) for t in range(13)]
    inside = [(u + w / 2 * math.cos(t * math.pi / 12), spring + w / 2 * math.sin(t * math.pi / 12)) for t in range(13)]
    kit.prism(outer + inside[::-1], -0.05, 0.35, WHITE, axis="y")
    kit.prism([(u - 1.4, crown - 0.3), (u + 1.4, crown - 0.3), (u + 1.1, crown + 1.4), (u, crown + 1.8),
               (u - 1.1, crown + 1.4)], -0.05, 0.6, WHITE, axis="y")
    for s in (-1, 1):
        kit.bar((u + s * 1.4, 0.45, crown + 0.2), (u + s * (w / 2 + 0.9), 0.45, spring + 0.4), 0.45, WHITE, sides=6)
        kit.blob(0.35, 0.4, WHITE, x=u + s * 1.6, y=0.45, z=crown + 0.75, segments=6, steps=3)


def roofs():
    kit.loft([(EAVE, EAVES), (EAVE + ROOF_RISE, RIDGE)], ROOF, smooth=False)
    for x0, x1, y0, y1 in RANGES:
        kit.hip(x0, x1, y0, y1, INNER_EAVE, INNER_RISE, ROOF)
    kit.pediment(DERY[0], DERY[1], FRONT_Y - 6.0, FRONT_Y + PROUD, EAVE, 2.6, WHITE, ROOF, WHITE)
    with kit.frame(turn=-90.0):
        kit.pediment(PREO[0], PREO[1], -WEST_X - 6.0, -WEST_X + PROUD, EAVE, 2.6, WHITE, ROOF, WHITE)


def corner():
    a, b = (WEST_X, FRONT_Y - CHAMFER), (WEST_X + CHAMFER, FRONT_Y)
    with kit.side(a, b) as length:
        m = length / 2
        top = EAVE + 3.6
        crown = [(0.7, EAVE), (length - 0.7, EAVE), (length - 0.7, top)] + kit.segmental(length - 0.7, 0.7, top, 1.8)[1:-1] + [(0.7, top)]
        kit.prism(crown, -1.5, 0.35, WHITE, axis="y")
        for u0, s in ((0.7, -1), (length - 0.7, 1)):
            fillet = [(u0, EAVE), (u0 + s * 0.65, EAVE)] + [(u0 + s * 0.65 * (1 - math.sin(t * math.pi / 12)), EAVE + 2.6 - 2.6 * math.cos(t * math.pi / 12)) for t in range(1, 7)]
            kit.prism(fillet, -1.2, 0.25, WHITE, axis="y")
        kit.prism([(m + 1.0 * math.cos(t * math.pi / 8), EAVE + 2.3 + 1.0 * math.sin(t * math.pi / 8)) for t in range(16)], 0.3, 0.45, GLASS, axis="y")
        kit.statue(m, -0.3, top + 1.8, 2.2, WHITE, segments=8)
        balcony(0.4, length - 0.4, PINK_TOP + 0.45)
        balcony(1.2, length - 1.2, 14.4)


def groups():
    x, y = (DERY[0] + DERY[1]) / 2, FRONT_Y - 2.0
    kit.box(x - 1.9, y - 1.4, EAVE, x + 1.9, y + 1.4, EAVE + 4.0, WHITE)
    kit.box(x - 2.1, y - 1.6, EAVE + 4.0, x + 2.1, y + 1.6, EAVE + 4.3, WHITE)
    z = EAVE + 4.3
    kit.box(x - 1.8, y - 0.6, z, x + 1.8, y + 0.6, z + 0.5, IRON)
    kit.bar((x - 0.9, y, z + 1.15), (x + 1.8, y, z + 1.15), 0.65, WHITE, sides=10)
    kit.box(x - 1.9, y - 0.75, z + 0.5, x - 0.8, y + 0.75, z + 2.3, WHITE)
    kit.cylinder(0.25, z + 1.6, z + 2.6, WHITE, x + 1.4, y, segments=8, top=0.35)
    kit.statue(x - 0.1, y, z + 1.7, 2.6, WHITE, segments=8)
    kit.bar((x + 0.1, y, z + 3.8), (x + 0.5, y, z + 5.3), 0.17, WHITE, sides=5)
    x2 = 21.5
    kit.box(x2 - 1.7, y - 1.2, EAVE, x2 + 1.7, y + 1.2, EAVE + 2.3, WHITE)
    z = EAVE + 2.3
    hull = [(x2 - 1.8, y), (x2 - 1.0, y - 0.7), (x2 + 1.3, y - 0.7), (x2 + 1.8, y), (x2 + 1.3, y + 0.7), (x2 - 1.0, y + 0.7)]
    narrow = [(px + (x2 - px) * 0.15, py + (y - py) * 0.4) for px, py in hull]
    kit.loft([(z, narrow), (z + 0.9, hull)], WHITE, cap=WHITE, smooth=False)
    kit.statue(x2, y, z + 0.9, 1.9, WHITE, segments=8, width=1.2)


def arcade(x0, x1, y0, y1, along):
    if along == "y":
        kit.gable(x0, x1, y0, y1, SPRING, GLASS_RISE, PANE, PANE)
        span, a0, a1 = (x0, x1), y0, y1
    else:
        with kit.frame(turn=90.0):
            kit.gable(-y1, -y0, x0, x1, SPRING, GLASS_RISE, PANE, PANE)
        span, a0, a1 = (y0, y1), x0, x1
    mid = (span[0] + span[1]) / 2

    def at(s, a, z):
        return (s, a, z) if along == "y" else (a, s, z)

    n = max(1, round((a1 - a0) / 2.7))
    for k in range(n + 1):
        a = a0 + (a1 - a0) * k / n
        for s in span:
            kit.bar(at(s, a, SPRING + 0.15), at(mid, a, SPRING + GLASS_RISE + 0.15), 0.2, IRON)
    kit.bar(at(mid, a0, SPRING + GLASS_RISE + 0.1), at(mid, a1, SPRING + GLASS_RISE + 0.1), 0.25, IRON)
    for s in span:
        kit.bar(at(s, a0, SPRING + 0.15), at(s, a1, SPRING + 0.15), 0.3, IRON)


def crossing():
    x0, x1, y0, y1 = CROSS
    kit.hip(x0, x1, y0, y1, SPRING, GLASS_RISE, PANE)
    h = (x1 - x0) / 2
    r0, r1 = ((x0 + x1) / 2, y0 + h, SPRING + GLASS_RISE + 0.1), ((x0 + x1) / 2, y1 - h, SPRING + GLASS_RISE + 0.1)
    for p, r in (((x0, y0), r0), ((x1, y0), r0), ((x0, y1), r1), ((x1, y1), r1)):
        kit.bar((*p, SPRING + 0.1), r, 0.25, IRON)


kit.carve(lower, lower_cuts)
kit.carve(upper, upper_cuts)
kit.carve(inner, inner_cuts)
mouldings()
corner()
roofs()
groups()
arcade(*NORTH_ARM, "y")
arcade(*WEST_ARM, "x")
crossing()

kit.finish("odesa_passage")
