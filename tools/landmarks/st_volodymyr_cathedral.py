import math

from mathutils import Vector

import kit

WALL, TRIM, SHADE, ROOF, BLUE, GOLD, GLASS = "stucco_yellow", "marble", "marble_shade", "steel", "seat_blue_deep", "gold", "glass"

HX, YS, YN = 13.8, -21.3, 21.0
NX = 6.5
TY0, TY1 = -0.4, 12.8
PLINTH, BAND0, BAND1, EAVES = 1.0, 10.6, 11.5, 18.0
VAULT_RISE, AISLE_RISE = 6.0, 2.2
BANDS = [(YS, -13.9), (-13.9, -6.6), (-6.6, TY0), (TY1, YN)]

LOW, HIGH = (1.3, 4.0, 8.8), (1.3, 12.6, 16.6)
PAIR = 0.95

PORCH_HALF, PORCH_DEPTH, PORCH_TOP, PORCH_RISE = 3.75, 7.0, 10.0, 2.4
PORCH_Y, PIER_OFF = 6.6, 5.6
PORTAL = (3.2, 0.0, 5.2, 6.8)

APSE_R, SIDE_APSE_R, SIDE_APSE_X = 6.5, 3.0, 9.55
SIDE_APSE_TOP = 16.8

CENTRE = (0.0, 6.2)
CORNERS = [(sx * 8.4, y) for sx in (-1, 1) for y in (-2.7, 15.5)]
TOWERS = [(sx * 8.75, -15.85) for sx in (-1, 1)]
TOWER_HALF = 3.75

HELMET = [(1.0, 0.0), (1.025, 0.1), (1.02, 0.22), (0.98, 0.36), (0.9, 0.5), (0.77, 0.64), (0.6, 0.76), (0.42, 0.86), (0.26, 0.93), (0.13, 0.98), (0.0, 1.0)]

SOUTH = ((HX, YS), (-HX, YS))
NORTH = ((-HX, YN), (HX, YN))
WEST = ((-HX, YS), (-HX, YN))
EAST = ((HX, YN), (HX, YS))


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def body_plan():
    return rect(-HX, YS, HX, YN)


def half_ellipse(mid, half, z, rise, steps=10):
    return [(mid + half * math.cos(math.pi * i / steps), z + rise * math.sin(math.pi * i / steps)) for i in range(steps + 1)]


def apse_plan(x, y, r, steps=12):
    return [(x + r * math.cos(math.pi * i / steps), y + r * math.sin(math.pi * i / steps) if 0 < i < steps else y - 0.3) for i in range(steps + 1)]


def porches():
    south = rect(-PORCH_HALF, YS - PORCH_DEPTH, PORCH_HALF, YS + 0.3)
    west = rect(-HX - PORCH_DEPTH, PORCH_Y - PORCH_HALF, -HX + 0.3, PORCH_Y + PORCH_HALF)
    east = rect(HX - 0.3, PORCH_Y - PORCH_HALF, HX + PORCH_DEPTH, PORCH_Y + PORCH_HALF)
    return south, west, east


def body():
    kit.prism(body_plan(), 0.0, EAVES, WALL, cap=ROOF)
    kit.prism(apse_plan(0.0, YN, APSE_R), 0.0, EAVES, WALL)
    for sx in (-1, 1):
        kit.prism(apse_plan(sx * SIDE_APSE_X, YN, SIDE_APSE_R, 8), 0.0, SIDE_APSE_TOP, WALL)
    for plan in porches():
        kit.prism(plan, 0.0, PORCH_TOP, WALL)
    kit.vault(-NX, NX, YS, YN, EAVES, VAULT_RISE, ROOF, along="y", end=WALL)
    kit.vault(-HX, HX, TY0, TY1, EAVES, VAULT_RISE, ROOF, along="x", end=WALL)


def arched(width, sill, head, u):
    return kit.opening(width, sill, head - width / 2, head, u=u, steps=4)


def pair(u, tier, surround=False):
    width, sill, head = tier
    if surround:
        kit.surround(kit.opening(2 * PAIR + width + 0.5, sill - 0.3, head - 0.2, head + 0.45, u=u, steps=4), 0.3, 0.15, TRIM)
        return
    for d in (-PAIR, PAIR):
        kit.hole(arched(width, sill, head, u + d), 0.7, SHADE, GLASS)


def triple(u):
    for c, width, head in ((u - 1.95, 1.3, 16.4), (u, 1.7, 17.4), (u + 1.95, 1.3, 16.4)):
        kit.hole(arched(width, 12.8, head, c), 0.8, SHADE, GLASS)


def face_bays():
    south = [(HX - 10.15, "pair"), (HX, "triple"), (HX + 10.15, "pair")]
    side = [(y - YS, "triple" if y == PORCH_Y else "pair") for y in (-17.6, -10.25, -2.85, PORCH_Y, 16.6)]
    return [(SOUTH, south), (WEST, side), (EAST, [(YN - YS - u, kind) for u, kind in side])]


def cuts():
    for (a, b), bays in face_bays():
        with kit.side(a, b):
            for u, kind in bays:
                if kind == "pair":
                    pair(u, LOW)
                    pair(u, HIGH)
                else:
                    triple(u)
    for plan in porches():
        with kit.side(*front_edge(plan)) as length:
            kit.hole(kit.opening(*PORTAL, u=length / 2, steps=6), 1.2, SHADE, GLASS)
    for t, tier in ((-60, LOW), (-30, LOW), (0, LOW), (30, LOW), (60, LOW), (-36, HIGH), (0, HIGH), (36, HIGH)):
        with apse_frame(0.0, APSE_R, t):
            kit.hole(arched(tier[0], tier[1], tier[2], 0.0), 0.8, SHADE, GLASS, proud=1.2)
    for sx in (-1, 1):
        for tier in (LOW, (1.1, 11.0, 14.8)):
            with apse_frame(sx * SIDE_APSE_X, SIDE_APSE_R, sx * 30):
                kit.hole(arched(1.1, tier[1], tier[2], 0.0), 0.6, SHADE, GLASS, proud=1.0)


def apse_frame(x, r, bearing):
    t = math.radians(bearing)
    return kit.frame(x + r * math.sin(t), YN + r * math.cos(t), turn=bearing)


# The outward front edge (a, b) of a porch rectangle, walked with the outside on the left.
def front_edge(plan):
    (x0, y0), (x1, _), (_, y1) = plan[0], plan[1], plan[2]
    if abs(x0 + x1) < 1.0:
        return (x1, y0), (x0, y0)
    if x0 < 0:
        return (x0, y0), (x0, y1)
    return (x1, y1), (x1, y0)


def band(points, z0, z1, out, colour):
    kit.prism(kit.offset(points, out), z0, z1, colour)


def archivolt(u, half, z, rise, width, proud=0.3, colour=TRIM):
    outer = half_ellipse(u, half + width, z, rise + width)
    inner = half_ellipse(u, half, z, rise)
    kit.prism(outer + inner[::-1], -0.1, proud, colour, axis="y")


def dress():
    plan = body_plan()
    band(plan, 0.0, PLINTH, 0.25, SHADE)
    band(plan, BAND0, BAND1, 0.4, TRIM)
    band(plan, EAVES - 0.7, EAVES, 0.45, TRIM)
    band(apse_plan(0.0, YN, APSE_R), 0.0, PLINTH, 0.25, SHADE)
    band(apse_plan(0.0, YN, APSE_R), BAND0, BAND1, 0.4, TRIM)
    band(apse_plan(0.0, YN, APSE_R), EAVES - 0.7, EAVES, 0.45, TRIM)
    kit.hood(-APSE_R - 0.45, APSE_R + 0.45, YN, EAVES, VAULT_RISE, APSE_R + 0.45, ROOF)
    for sx in (-1, 1):
        x = sx * SIDE_APSE_X
        side = apse_plan(x, YN, SIDE_APSE_R, 8)
        band(side, 0.0, PLINTH, 0.25, SHADE)
        band(side, BAND0, BAND1, 0.35, TRIM)
        band(side, SIDE_APSE_TOP - 0.5, SIDE_APSE_TOP, 0.4, TRIM)
        kit.hood(x - SIDE_APSE_R - 0.4, x + SIDE_APSE_R + 0.4, YN, SIDE_APSE_TOP, 2.2, SIDE_APSE_R + 0.4, ROOF)
    for y0, y1 in BANDS:
        kit.vault(-HX, HX, y0, y1, EAVES, AISLE_RISE, ROOF, along="x", end=WALL)
    for sx in (-1, 1):
        x0, x1 = sorted((sx * NX, sx * HX))
        kit.vault(x0, x1, YS, BANDS[0][1], EAVES, AISLE_RISE, ROOF, along="y", end=WALL)
        kit.vault(x0, x1, BANDS[-1][0], YN, EAVES, AISLE_RISE, ROOF, along="y", end=WALL)
    for (a, b), bays in face_bays():
        with kit.side(a, b) as length:
            for u, kind in bays:
                if kind == "pair":
                    pair(u, LOW, surround=True)
                    pair(u, HIGH, surround=True)
                else:
                    kit.surround(kit.opening(7.0, 12.3, 17.6, 21.1, u=u, steps=8), 0.45, 0.22, TRIM)
            gables(a, length)
    with kit.side(*NORTH) as length:
        gables(NORTH[0], length)
    for plan in porches():
        porch(plan)
    for x, y, bearing, kind in piers():
        pier(x, y, bearing, kind)


# The facade's arched gables: the high vault's in the middle, the aisles' low ones either side.
def gables(a, length):
    mid, aisle = length / 2, (HX - NX) / 2
    if a in (SOUTH[0], NORTH[0]):
        archivolt(mid, NX, EAVES, VAULT_RISE, 0.7, 0.35)
        for c in (aisle, length - aisle):
            archivolt(c, aisle, EAVES, AISLE_RISE, 0.5)
        return
    toward = (lambda y: y - YS) if a == WEST[0] else (lambda y: YN - y)
    archivolt(toward((TY0 + TY1) / 2), (TY1 - TY0) / 2, EAVES, VAULT_RISE, 0.7, 0.35)
    for y0, y1 in BANDS:
        archivolt(toward((y0 + y1) / 2), (y1 - y0) / 2, EAVES, AISLE_RISE, 0.5)


def porch(plan):
    (x0, y0), (x1, _), (_, y1) = plan[0], plan[1], plan[2]
    along = "y" if abs(x0 + x1) < 1.0 else "x"
    band(plan, 0.0, PLINTH, 0.25, SHADE)
    band(plan, PORCH_TOP - 0.6, PORCH_TOP, 0.35, TRIM)
    if along == "y":
        kit.vault(x0 - 0.35, x1 + 0.35, y0, y1, PORCH_TOP, PORCH_RISE, ROOF, along="y", end=WALL)
    else:
        kit.vault(x0, x1, y0 - 0.35, y1 + 0.35, PORCH_TOP, PORCH_RISE, ROOF, along="x", end=WALL)
    with kit.side(*front_edge(plan)) as length:
        u = length / 2
        kit.surround(kit.opening(PORTAL[0], 0.55, PORTAL[2], PORTAL[3], u=u, steps=6), 0.55, 0.3, TRIM)
        archivolt(u, PORCH_HALF + 0.35, PORCH_TOP, PORCH_RISE, 0.45, 0.35)
        kit.relief(u - 0.9, u + 0.9, PORTAL[3] + 0.9, PORCH_TOP - 0.9, 0.2, TRIM)


# Buttress piers: (x, y) on the wall, the outward bearing, and the kind ("corner", "side", "porch").
def piers():
    out = []
    for sx in (-1, 1):
        for sy, y in ((-1, YS), (1, YN)):
            out.append((sx * HX, y, math.degrees(math.atan2(sx, sy)), "corner"))
        for y in (-13.9, -6.6):
            out.append((sx * HX, y, 90.0 * sx, "side"))
        for y in (PORCH_Y - PIER_OFF, PORCH_Y + PIER_OFF):
            out.append((sx * HX, y, 90.0 * sx, "porch"))
        out.append((sx * 6.05, YS, 180.0, "porch"))
    return out


def pier(x, y, bearing, kind):
    reach0, reach1, width = {"corner": (3.4, 2.4, 1.7), "side": (3.2, 1.9, 1.8), "porch": (5.6, 1.9, 1.9)}[kind]
    back = 1.2 if kind == "corner" else 0.3
    w = width / 2
    with kit.frame(x, y, turn=bearing):
        kit.box(-w, -back, 0.0, w, reach0, 6.6, WALL)
        kit.box(-w - 0.15, -back, 6.6, w + 0.15, reach0 + 0.15, 7.0, TRIM)
        kit.box(-w, -back, 0.0, w, reach0 + 0.12, PLINTH, SHADE)
        if reach0 - reach1 > 2.0:
            kit.prism([(-back, 7.0), (reach0 - 1.3, 7.0), (reach1, 9.6), (-back, 9.6)], -w, w, WALL, axis="x")
        small_dome(0.0, reach0 - 0.65, 7.0, 0.6)
        kit.box(-w, -back, 7.0, w, reach1, 15.0, WALL)
        kit.box(-w - 0.15, -back, BAND0, w + 0.15, reach1 + 0.15, BAND1, TRIM)
        kit.box(-w - 0.15, -back, 15.0, w + 0.15, reach1 + 0.15, 15.5, TRIM)
        small_dome(0.0, reach1 / 2 + 0.1, 15.5, 0.78)


def small_dome(x, y, z, r):
    kit.cylinder(r * 0.85, z, z + 0.45, TRIM, x, y, segments=10)
    kit.lathe([(r, z + 0.45), (r * 0.98, z + 0.75), (r * 0.75, z + 1.15), (r * 0.35, z + 1.45), (0.0, z + 1.55)], ROOF, x, y, segments=12)


def helmet(x, y, z, r, rise, colour, segments=40):
    profile = [(r * p, z + rise * q) for p, q in HELMET]
    kit.lathe(profile, colour, x, y, segments=segments)
    return profile


# A neck, a ball and a three-barred cross standing on (x, y, z), sized for a dome of radius r.
def finial(x, y, z, r):
    neck = max(0.9, 0.36 * r)
    kit.lathe([(0.2 * r, z - 0.2), (0.13 * r, z + 0.3 * neck), (0.09 * r + 0.03, z + 0.6 * neck), (0.13 * r + 0.03, z + 0.85 * neck), (0.1 * r + 0.03, z + neck), (0.0, z + neck)], GOLD, x, y, segments=12)
    ball = max(0.3, 0.1 * r)
    top = z + neck
    kit.lathe([(0.0, top)] + [(ball * math.sin(math.pi * i / 8), top + ball - ball * math.cos(math.pi * i / 8)) for i in range(1, 8)] + [(0.0, top + 2 * ball)], GOLD, x, y, segments=12)
    cross(x, y, top + 2 * ball - 0.05, max(2.2, 0.58 * r))


def cross(x, y, z, height):
    w = max(0.16, 0.055 * height)
    kit.box(x - w, y - w, z, x + w, y + w, z + height, GOLD)
    for zc, half in ((0.72, 0.3), (0.9, 0.15)):
        kit.box(x - half * height, y - w, z + zc * height - w, x + half * height, y + w, z + zc * height + w, GOLD)
    with kit.frame(x, y, z + 0.3 * height):
        h = 0.2 * height
        kit.prism([(-h, -0.45 * h), (h, 0.45 * h), (h, 0.45 * h + 2 * w), (-h, -0.45 * h + 2 * w)], -w, w, GOLD, axis="y")


# Gilt stars on a revolved profile: rows of (profile index, count, phase).
def stars(x, y, profile, rows, size=0.3, lift=0.12):
    for i, count, phase in rows:
        r, z = profile[i]
        a, b = profile[i - 1], profile[i + 1]
        tr, tz = b[0] - a[0], b[1] - a[1]
        n = math.hypot(tr, tz)
        nr, nz = tz / n, -tr / n
        for k in range(count):
            t = 2 * math.pi * (k + phase) / count
            radial = Vector((math.sin(t), math.cos(t), 0.0))
            around = Vector((math.cos(t), -math.sin(t), 0.0))
            normal = radial * nr + Vector((0.0, 0.0, nz))
            up = Vector((0.0, 0.0, nr)) - radial * nz
            c = Vector((x, y, z)) + radial * r - normal * 0.04
            tip = c + normal * (lift + 0.04)
            corners = [c + up * size, c + around * size, c - up * size, c - around * size]
            for p, q in zip(corners, corners[1:] + corners[:1]):
                kit.face([p, q, tip], normal + (p + q - 2 * c).normalized(), GOLD)


# A drum of `sides` flat faces at (x, y) from z0 to z1, its arched windows, the scalloped arches round its top.
def drum(x, y, z0, z1, apothem, sides, window, colour=TRIM):
    half = 180.0 / sides
    poly = kit.Polygon(apothem / math.cos(math.radians(half)), sides, start=half, x=x, y=y)
    width, sill, head = window
    kit.openings(poly, sides, z0, z1, width, sill, head, colour, GLASS, depth=0.5, back=0.7, arch=True)
    face = apothem * math.tan(math.radians(half))
    for k in range(sides):
        t = 360.0 * k / sides
        with kit.frame(x + apothem * math.sin(math.radians(t)), y + apothem * math.cos(math.radians(t)), turn=t):
            kit.box(-face - 0.05, -0.6, z0, -face + 0.3, 0.18, z1, colour)
            kit.box(face - 0.3, -0.6, z0, face + 0.05, 0.18, z1, colour)
            arc = half_ellipse(0.0, face * 0.92, z1 - 0.1, face * 0.8, 10)
            kit.prism(arc, -1.0, 0.4, colour, axis="y")


def central():
    x, y = CENTRE
    kit.box(x - 6.45, y - 6.45, EAVES, x + 6.45, y + 6.45, 26.0, WALL)
    kit.box(x - 6.75, y - 6.75, 25.4, x + 6.75, y + 6.75, 26.3, TRIM)
    kit.cylinder(6.6, 26.3, 27.0, WALL, x, y, segments=48)
    drum(x, y, 27.0, 36.8, 6.15, 12, (1.4, 28.2, 35.2))
    kit.cylinder(6.2, 36.6, 37.0, TRIM, x, y, segments=48)
    profile = helmet(x, y, 37.0, 5.95, 5.4, GOLD, segments=56)
    kit.ribs(profile[:-3], 12, 0.22, 0.08, GOLD, x, y, start=15.0)
    finial(x, y, 37.0 + 5.3, 5.95)


def corner_dome(x, y):
    kit.box(x - 3.9, y - 3.9, EAVES, x + 3.9, y + 3.9, 23.0, WALL)
    kit.box(x - 4.15, y - 4.15, 22.5, x + 4.15, y + 4.15, 23.0, TRIM)
    drum(x, y, 23.0, 29.6, 3.45, 8, (1.0, 24.3, 28.6))
    kit.cylinder(3.75, 29.5, 29.9, BLUE, x, y, segments=32)
    profile = helmet(x, y, 29.9, 3.65, 3.4, BLUE)
    stars(x, y, profile, [(2, 14, 0.0), (4, 11, 0.5), (6, 7, 0.0)])
    finial(x, y, 29.9 + 3.35, 3.65)


def carve_tower(x, y):
    def tower_body():
        h = TOWER_HALF
        kit.box(x - h, y - h, EAVES - 0.5, x + h, y + h, 26.4, WALL)

    def tower_cuts():
        for turn in (0.0, 90.0):
            with kit.frame(x, y, turn=turn):
                for d in (-1.0, 1.0):
                    kit.prism(kit.opening(1.5, 21.8, 24.4, 25.15, u=d, steps=6), -TOWER_HALF - 0.6, TOWER_HALF + 0.6, SHADE, axis="y")

    kit.carve(tower_body, tower_cuts)


def tower(x, y):
    h = TOWER_HALF
    kit.box(x - h - 0.25, y - h - 0.25, 21.0, x + h + 0.25, y + h + 0.25, 21.6, TRIM)
    kit.box(x - h - 0.3, y - h - 0.3, 26.0, x + h + 0.3, y + h + 0.3, 26.6, TRIM)
    for k in range(4):
        with kit.frame(x, y, turn=90.0 * k):
            for u in (-h + 0.35, h - 0.35):
                kit.box(u - 0.4, h - 0.1, 21.6, u + 0.4, h + 0.15, 26.0, WALL)
            for d in (-1.0, 1.0):
                with kit.frame(y=h):
                    kit.surround(kit.opening(1.5, 21.8, 24.4, 25.15, u=d, steps=6), 0.2, 0.12, TRIM)
            kit.prism(half_ellipse(0.0, h + 0.1, 26.6, 1.8, 12), h - 1.0, h + 0.1, WALL, axis="y")
            with kit.frame(y=h):
                archivolt(0.0, h + 0.1, 26.6, 1.8, 0.3, 0.25)
    kit.cylinder(3.7, 26.6, 27.2, BLUE, x, y, segments=32)
    profile = helmet(x, y, 27.2, 3.6, 3.35, BLUE)
    stars(x, y, profile, [(2, 14, 0.0), (4, 11, 0.5), (6, 7, 0.0)])
    finial(x, y, 27.2 + 3.3, 3.6)


kit.carve(body, cuts)
dress()
for tx, ty in TOWERS:
    carve_tower(tx, ty)
    tower(tx, ty)
central()
for cx, cy in CORNERS:
    corner_dome(cx, cy)

kit.finish("st_volodymyr_cathedral")
