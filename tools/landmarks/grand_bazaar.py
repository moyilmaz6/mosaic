import math

import kit

WALL, WALL_SHADE, VOID, ROOF, STONE, TILE = "marble", "marble_shade", "void", "lead", "travertine", "brick_red"

# The roofed outline in the look's frame: OpenStreetMap way 303807317 less the hans and shops our data has inside it.
PLAN = [
    (61.6, -148.7), (56.9, -149.1), (55.6, -153.0), (38.4, -154.3), (34.8, -154.0), (34.8, -149.4), (34.7, -138.0),
    (34.6, -128.4), (34.5, -122.4), (24.8, -103.4), (4.7, -90.6), (-4.8, -98.3), (-9.3, -111.9), (-30.7, -121.4),
    (-63.8, -121.0), (-69.2, -125.6), (-76.5, -120.9), (-73.6, -85.0), (-66.8, -85.0), (-66.6, -70.5), (-68.8, -65.0),
    (-65.2, -49.4), (-64.5, -48.4), (-116.0, -36.6), (-121.0, -37.6), (-188.9, -29.1), (-186.0, -14.0),
    (-88.8, -36.3), (-82.4, 17.4), (-82.0, 21.6), (-124.0, 21.6), (-124.6, 25.8), (-101.6, 28.7), (-81.6, 25.9),
    (-77.3, 60.0), (-77.5, 65.4), (-44.6, 65.4), (-44.6, 71.9), (-37.8, 71.9), (-37.8, 109.2), (19.1, 112.6),
    (23.5, 111.5), (25.2, 133.1), (56.0, 131.8), (92.0, 134.6), (91.6, 117.0), (88.2, 104.5), (77.2, 71.3),
    (83.0, 26.6), (83.0, 12.2), (80.3, 12.2), (80.3, 9.6), (74.8, 9.6), (74.8, -2.9), (75.3, -2.9), (75.3, -13.6),
    (78.4, -13.6), (78.4, -31.0), (74.7, -31.0), (74.7, -60.6), (73.6, -61.0), (73.6, -72.5), (73.5, -82.3),
    (69.6, -128.7), (69.9, -136.5), (65.9, -144.0),
]

# Covered streets (OpenStreetMap's building passages) clipped inside the plan: (main street, centreline).
STREETS = [
    (True, [(61.5, -143.2), (61.4, -140.1), (62.4, -123.9), (63.7, -103.5), (64.1, -96.6), (65.9, -79.0), (64.9, -59.7), (64.7, -42.0), (64.8, 64.7)]),
    (True, [(29.7, -66.2), (29.5, -55.4), (29.4, -42.3), (29.2, -28.9), (29.0, -13.5), (27.9, 62.8)]),
    (True, [(-30.9, -51.8), (-30.9, -41.6), (-30.9, -30.3), (-30.9, -10.6), (-31.0, 25.0), (-31.0, 63.5)]),
    (True, [(-30.9, -10.6), (-1.4, -13.4), (64.3, -11.7)]),
    (True, [(-5.7, -59.1), (-5.3, -62.6), (-5.3, -65.4), (-1.3, -73.8), (2.2, -79.3), (5.6, -84.5), (10.7, -87.5), (16.2, -90.9), (23.5, -94.8), (26.7, -98.0), (33.2, -105.6), (33.8, -107.2), (37.2, -115.6), (38.6, -125.4)]),
    (True, [(64.8, 64.7), (67.0, 71.4), (69.7, 80.4), (77.5, 106.3), (85.1, 130.4)]),
    (True, [(-183.6, -22.3), (-160.9, -26.8), (-132.7, -32.5)]),
    (True, [(-80.8, -12.2), (-69.2, -13.1), (-63.3, -13.6), (-49.7, -10.8), (-30.9, -10.6)]),
    (True, [(-33.1, -117.4), (-33.2, -116.4), (-35.8, -110.3), (-42.7, -102.6), (-47.5, -99.8), (-54.1, -96.0), (-57.6, -91.6), (-62.8, -81.5), (-63.1, -80.0)]),
    (True, [(29.7, -66.2), (44.1, -71.4), (54.0, -74.8), (56.1, -75.6), (65.9, -79.0)]),
    (True, [(-39.0, 63.6), (-1.6, 63.2)]),
    (True, [(-5.7, -59.1), (6.8, -60.4), (15.8, -62.7), (21.9, -64.3), (29.7, -66.2)]),
    (True, [(-62.2, -45.6), (-49.7, -48.0), (-30.9, -51.8)]),
    (True, [(-1.6, 63.2), (27.9, 62.8)]),
    (True, [(-30.9, -51.8), (-5.7, -59.1)]),
    (True, [(27.3, 85.7), (27.6, 76.8), (27.9, 62.8)]),
    (True, [(45.3, 63.7), (64.8, 64.7)]),
    (True, [(27.9, 62.8), (45.3, 63.7)]),
    (False, [(-49.7, -48.0), (-49.7, -28.4), (-49.7, -10.8), (-49.6, 24.9), (-49.6, 62.3)]),
    (False, [(-63.7, -45.3), (-63.3, -13.6), (-63.2, -1.4), (-63.0, 12.6), (-62.8, 26.0), (-62.4, 62.4)]),
    (False, [(-83.5, -41.1), (-80.8, -12.2), (-79.7, -0.5), (-78.4, 13.5), (-77.7, 21.6), (-77.3, 26.5), (-74.7, 59.4)]),
    (False, [(-30.9, -41.6), (-4.0, -42.3), (64.7, -42.0)]),
    (False, [(-49.7, -28.4), (-30.9, -30.3), (44.7, -28.9)]),
    (False, [(64.9, -59.7), (44.3, -58.1), (29.5, -55.4), (8.2, -54.9), (-5.1, -53.6)]),
    (False, [(-64.0, -72.5), (-36.7, -74.7), (-28.8, -82.7), (-21.5, -90.7), (-11.2, -102.7)]),
    (False, [(44.1, -71.4), (44.3, -58.1), (44.5, -41.7), (44.7, -28.9), (44.9, -13.1)]),
    (False, [(18.6, 86.0), (47.7, 84.4), (69.7, 80.4)]),
    (False, [(50.3, -122.6), (52.1, -95.5), (53.0, -86.0), (54.0, -74.8)]),
    (False, [(-77.3, 26.5), (-31.0, 25.0)]),
    (False, [(-5.7, -59.1), (-5.1, -53.6), (-4.0, -42.3), (-3.0, -30.6), (-1.4, -13.4)]),
    (False, [(-1.6, 63.2), (-1.7, 76.1), (-1.8, 86.5), (-1.9, 95.1), (-2.0, 108.0), (-2.0, 108.6)]),
    (False, [(23.5, -94.8), (29.4, -91.6), (36.2, -93.2), (52.1, -95.5), (64.1, -96.6)]),
    (False, [(44.9, -13.1), (45.5, 26.1)]),
    (False, [(45.5, 26.1), (45.6, 37.1), (45.3, 63.7)]),
    (False, [(28.4, 24.8), (45.5, 26.1), (63.8, 27.5)]),
    (False, [(-34.8, 75.5), (-1.7, 76.1)]),
    (False, [(-1.8, 86.5), (-34.7, 85.6)]),
    (False, [(-34.8, 94.6), (-1.9, 95.1)]),
    (False, [(36.2, -93.2), (50.3, -122.6)]),
    (False, [(-73.2, -43.5), (-69.2, -13.1)]),
    (False, [(-54.1, -96.0), (-68.8, -118.3), (-70.2, -121.7)]),
    (False, [(-1.7, 76.1), (27.6, 76.8)]),
    (False, [(23.5, -94.8), (27.2, -79.4), (29.7, -66.2)]),
    (False, [(45.3, 63.7), (47.7, 84.4), (48.7, 92.6)]),
    (False, [(50.3, -122.6), (49.1, -150.6)]),
    (False, [(-54.1, -96.0), (-39.7, -82.0), (-36.7, -74.7)]),
    (False, [(14.7, 24.1), (14.9, 50.7), (13.9, 50.7)]),
    (False, [(16.2, -90.9), (19.5, -76.8), (21.9, -64.3)]),
    (False, [(27.2, -79.4), (53.0, -86.0)]),
    (False, [(-21.5, -90.7), (-18.4, -87.2), (-1.3, -73.8)]),
    (False, [(38.6, -125.4), (38.7, -140.1), (38.5, -151.3)]),
    (False, [(10.7, -87.5), (15.8, -62.7)]),
    (False, [(-25.6, -116.2), (-17.1, -109.1), (-11.5, -103.0), (-8.1, -99.4)]),
    (False, [(38.6, -125.4), (42.4, -124.5), (50.3, -122.6), (62.4, -123.9)]),
    (False, [(-68.8, -118.3), (-44.8, -118.6)]),
    (False, [(-62.4, -118.4), (-53.2, -108.8), (-47.5, -99.8)]),
    (False, [(-36.7, -74.7), (-34.9, -70.4), (-30.9, -51.8)]),
    (False, [(20.1, 109.1), (19.2, 95.1), (18.6, 86.0)]),
    (False, [(-23.8, -75.7), (-12.5, -65.7), (-5.3, -62.6)]),
    (False, [(20.1, 109.1), (-2.0, 108.0)]),
    (False, [(-1.9, 95.1), (19.2, 95.1)]),
    (False, [(-1.8, 86.5), (18.6, 86.0)]),
    (False, [(14.6, 2.8), (14.7, 23.1)]),
    (False, [(2.2, -79.3), (6.8, -60.4)]),
    (False, [(-79.7, -0.5), (-63.2, -1.4)]),
    (False, [(-1.4, -13.4), (-0.7, 2.9)]),
    (False, [(-78.4, 13.5), (-63.0, 12.6)]),
    (False, [(28.4, 24.8), (14.7, 24.6)]),
    (False, [(-31.0, 25.0), (-17.8, 24.9)]),
    (False, [(-1.3, 50.8), (-1.6, 63.2)]),
    (False, [(-2.0, 108.0), (-13.8, 108.0)]),
    (False, [(-1.6, -92.3), (5.6, -84.5)]),
    (False, [(-74.7, 59.4), (-71.5, 60.7), (-64.9, 62.7)]),
]

# Street roofs: half width, where the shop roofs meet the street wall, clerestory windows; the pitch is exaggerated to read at tilt.
MAIN = (3.2, 6.6, True)
LANE = (2.2, 6.2, False)
FLOOR, GUTTER, MAX_SHOP, PITCH = 4.0, 1.5, 9.0, 38.0

# The share of a shop roof, from the street out, under the street's tile; the rest down to the gutter is lead.
TILED = 0.5

INNER = [(-17.5, 2.9), (14.8, 2.9), (14.8, 50.8), (-17.5, 50.8)]
SANDAL = (47.8, 110.5, 10.1, 42.1, 34.2)
HALL, DRUM, DOME = 10.0, 1.2, 3.4

GATES = [(85.7, 132.9, -4.4), (60.0, -149.0, 180.0)]


def sandal_plan():
    cx, cy, turn, length, width = SANDAL
    t = math.radians(turn)
    return [(cx + u * math.cos(t) + v * math.sin(t), cy - u * math.sin(t) + v * math.cos(t)) for u, v in ((-length / 2, -width / 2), (length / 2, -width / 2), (length / 2, width / 2), (-length / 2, width / 2))]


WALLS = [PLAN, INNER, sandal_plan()]


def hit(p, d, a, b):
    ex, ey = b[0] - a[0], b[1] - a[1]
    den = d[0] * ey - d[1] * ex
    if abs(den) < 1e-9:
        return None
    t = ((a[0] - p[0]) * ey - (a[1] - p[1]) * ex) / den
    u = ((a[0] - p[0]) * d[1] - (a[1] - p[1]) * d[0]) / den
    return t if t > 0.01 and 0.0 <= u <= 1.0 else None


# How far from a street's centreline at p its shop roofs reach along d: to a wall, or to the gutter halfway to the next street.
def room(p, d, hw, own):
    best = hw + MAX_SHOP
    for poly in WALLS:
        for a, b in zip(poly, poly[1:] + poly[:1]):
            if (t := hit(p, d, a, b)) is not None:
                best = min(best, t - (0.3 if poly is PLAN else 0.05))
    for k, (main, points) in enumerate(STREETS):
        if k == own:
            continue
        other = (MAIN if main else LANE)[0]
        for a, b in zip(points, points[1:]):
            if (t := hit(p, d, a, b)) is not None:
                best = min(best, (hw + t - other - GUTTER) / 2)
    return best


def shops(a, b, length, hw, top, own):
    ux, uy = (b[0] - a[0]) / length, (b[1] - a[1]) / length
    for side in (1.0, -1.0):
        d = (uy * side, -ux * side)
        reach = sorted(room((a[0] + ux * s, a[1] + uy * s), d, hw, own) for s in [length * k / 8 for k in range(1, 8)])[1]
        width = reach - hw
        if width < 1.0:
            continue
        x0, x1 = side * (hw - 0.1), side * reach
        xm, zm = x0 + (x1 - x0) * TILED, top - (top - FLOOR) * TILED
        section = [(x0, FLOOR - 0.4), (x1, FLOOR - 0.4), (x1, FLOOR), (xm, zm), (x0, top)]
        kit.prism(section, 0.0, length, WALL, axis="y", edges=[WALL, WALL, ROOF, TILE, WALL])


def street(points, spec, own):
    hw, top, windows = spec
    eaves = top + (1.9 if windows else 1.2)
    over = hw + 0.45
    ridge = eaves + over * math.tan(math.radians(PITCH))
    band = [(hw, top + 0.3), (hw - 0.5, top + 0.3), (hw - 0.5, top + 1.5), (hw, top + 1.5)] if windows else []
    right = [(hw, FLOOR - 0.4), *band, (hw, eaves - 0.3), (over, eaves - 0.3), (over, eaves)]
    section = [(-x, z) for x, z in reversed(right)] + right + [(0.0, ridge)]
    side = [WALL, *([WALL_SHADE, VOID, WALL_SHADE, WALL] if windows else []), WALL, ROOF]
    edges = [*reversed(side), WALL, *side, TILE, TILE]
    for a, b in zip(points, points[1:]):
        length = math.dist(a, b)
        turn = math.degrees(math.atan2(b[0] - a[0], b[1] - a[1]))
        with kit.frame(a[0], a[1], turn=turn):
            kit.prism(section, -hw * 0.6, length + hw * 0.6, WALL, axis="y", cap=WALL, base=WALL, edges=edges)
            shops(a, b, length, hw, top, own)


def domes(x0, x1, y0, y1, nx, ny):
    bx, by = (x1 - x0) / nx, (y1 - y0) / ny
    r = min(bx, by) / 2 - 0.6
    for i in range(nx):
        for j in range(ny):
            x, y = x0 + bx * (i + 0.5), y0 + by * (j + 0.5)
            kit.cylinder(r + 0.3, HALL + 0.4, HALL + DRUM, WALL, x, y, segments=16, smooth=False)
            kit.dome(r, HALL + DRUM, DOME, ROOF, x, y, segments=24, steps=6)
            kit.cylinder(0.25, HALL + DRUM + DOME - 0.1, HALL + DRUM + DOME + 0.7, ROOF, x, y, segments=6)


def bedesten(x0, x1, y0, y1, nx, ny, arch):
    band, inset = HALL - 2.4, 1.0
    kit.box(x0, y0, 0.0, x1, y1, band, WALL)
    kit.box(x0 + inset, y0 + inset, band, x1 - inset, y1 - inset, HALL, WALL)
    corners = [(x0, y0), (x0, y1), (x1, y1), (x1, y0)]
    for (ax, ay), (bx, by) in zip(corners, corners[1:] + corners[:1]):
        count = round(math.dist((ax, ay), (bx, by)) / 4.0)
        kit.openings(kit.Line((ax, ay), (bx, by)), count, band, HALL, 1.4, band + 0.5, HALL - 0.5, WALL, VOID, depth=0.5, back=0.5, arch=arch)
        kit.box(min(ax, ax + (inset if ax == x0 else -inset)), min(ay, ay + (inset if ay == y0 else -inset)), band, max(ax, ax + (inset if ax == x0 else -inset)), max(ay, ay + (inset if ay == y0 else -inset)), HALL, WALL)
    kit.box(x0 - 0.3, y0 - 0.3, HALL, x1 + 0.3, y1 + 0.3, HALL + 0.4, WALL, top=ROOF)
    domes(x0, x1, y0, y1, nx, ny)


# A gate front 7.5 m wide facing +y: the pointed arch framing the round-headed door, the cornice and the parapet.
def gate(x, y, turn):
    with kit.frame(x, y, turn=turn):
        def body():
            kit.box(-3.75, -4.0, 0.0, 3.75, 0.0, 9.0, STONE)

        def cuts():
            with kit.side((-3.75, 0.0), (3.75, 0.0)) as length:
                kit.hole(kit.opening(4.3, 0.0, 5.8, 8.1, u=length / 2), 0.45, STONE, WALL_SHADE)
                kit.hole(kit.opening(3.2, 0.0, 2.7, 4.3, u=length / 2), 2.5, STONE, VOID)

        kit.carve(body, cuts)
        kit.box(-4.05, -4.3, 9.0, 4.05, 0.35, 9.5, STONE)
        kit.box(-3.75, -4.0, 9.5, 3.75, 0.1, 10.3, STONE)
        for u in (-3.45, 3.45):
            kit.needle(u, -0.2, 10.3, 11.2, 0.3, STONE, sides=6)


kit.prism(PLAN, 0.0, FLOOR, WALL, cap=ROOF)
for k, (main, points) in enumerate(STREETS):
    street(points, MAIN if main else LANE, k)
bedesten(INNER[0][0], INNER[1][0], INNER[0][1], INNER[2][1], 3, 5, False)
cx, cy, turn, length, width = SANDAL
with kit.frame(cx, cy, turn=turn):
    bedesten(-length / 2, length / 2, -width / 2, width / 2, 5, 4, True)
for spec in GATES:
    gate(*spec)

kit.finish("grand_bazaar")
