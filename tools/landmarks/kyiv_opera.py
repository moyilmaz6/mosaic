import math

import kit

WALL, SHADE, GLASS, TRIM, ROOF, DOME, GOLD = "honey", "honey_shade", "glass", "granite", "lead", "copper_dark", "gold"

PLINTH, EAVES, FRONT_EAVES, STAGE_EAVES = 0.9, 16.5, 19.5, 31.5
DEPTH, PITCH = 0.7, 4.6

REAR = [
    (-27.1, -47.7), (27.1, -47.7), (27.1, -24.05), (29.85, -24.05), (29.85, -15.9), (27.1, -15.9), (27.1, 5.9),
    (29.85, 5.9), (29.85, 14.1), (-29.85, 14.1), (-29.85, 5.9), (-27.1, 5.9), (-27.1, -15.9), (-29.85, -15.9),
    (-29.85, -24.05), (-27.1, -24.05),
]
PAVILIONS = ((5.9, 14.1), (-24.05, -15.9))
PAVILION_X, PAVILION_EAVES, PAVILION_RISE = 29.85, 18.0, 2.6
WING = (-21.0, 14.1, 21.0, 34.0)
BAY = [(21.0, 26.3), (24.4, 26.3), (26.1, 28.0), (26.1, 31.9), (24.3, 33.5), (21.0, 33.5)]
BAY_EAVES, BAY_RISE = 12.5, 3.0
FRONT = (-21.0, 34.0, 21.0, 41.2)
STAGE = (-15.5, -36.0, 15.5, 8.0)

CURVE_R, CURVE_Y, CORNER_X = 22.8, 23.2, 14.06
CURVE_HALF = math.degrees(math.asin(CORNER_X / CURVE_R))
PORTAL_HALF, PORTAL_FRONT, PORTAL_TOP = 4.6, 47.4, 20.6
PORTAL_ANGLE = math.degrees(math.asin(4.4 / CURVE_R))
BAND = 2.2

DOME_Y, DOME_RX, DOME_RY = 23.0, 15.5, 13.5
DRUM_TOP, DOME_BASE, DOME_CROWN = 21.5, 22.2, 31.0
ARCH_Y, ARCH_HALF, ARCH_TOP = 34.7, 12.5, 29.6

R_ROWS = [("arch", 1.6, 1.5, 5.2), ("arch", 1.9, 7.2, 12.4), ("flat", 1.5, 13.3, 15.3)]
PAVILION_ROWS = [("arch", 2.4, 0.0, 5.4), ("arch", 2.6, 7.2, 13.8)]
FRONT_ROWS = [("arch", 2.2, PLINTH, 5.2), ("flat", 1.9, 8.6, 13.4), ("round", 1.05, 15.4)]
BAY_ROWS = [("arch", 1.1, 1.6, 4.4), ("arch", 1.3, 6.8, 10.6)]
STAGE_ROWS = [("pair", 1.4, 19.6, 24.0), ("pair", 1.4, 26.0, 29.8)]


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def mirrored(points):
    return [(-x, y) for x, y in points][::-1]


def outside(points):
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))
    pts = list(points) if area < 0 else list(points)[::-1]
    return list(zip(pts, pts[1:] + pts[:1]))


def ring_of(points):
    pts = [a for a, _ in outside(points)]
    return pts + pts[:1]


def bbox(points):
    xs, ys = [p[0] for p in points], [p[1] for p in points]
    return (min(xs), min(ys), max(xs), max(ys))


def arc_point(r, bearing):
    t = math.radians(bearing)
    return (r * math.sin(t), CURVE_Y + r * math.cos(t))


# The stretches (u0, u1) of the face a to b lying inside any of the rectangles: where another block covers it.
def covered(a, b, rects, pad=0.05):
    length = math.dist(a, b)
    out = []
    for x0, y0, x1, y1 in rects:
        t0, t1 = 0.0, 1.0
        for p, q in ((a[0] - b[0], a[0] - x0 + pad), (b[0] - a[0], x1 + pad - a[0]), (a[1] - b[1], a[1] - y0 + pad), (b[1] - a[1], y1 + pad - a[1])):
            if abs(p) < 1e-9:
                if q < 0:
                    t0, t1 = 1.0, 0.0
            elif p < 0:
                t0 = max(t0, q / p)
            else:
                t1 = min(t1, q / p)
        if t1 > t0:
            out.append((t0 * length, t1 * length))
    return out


def bay_centres(length, gaps, pitch, least):
    for u0, u1 in kit.spans(0.0, length, gaps):
        if u1 - u0 < least:
            continue
        n = max(1, round((u1 - u0) / pitch))
        yield u0, u1, [u0 + (u1 - u0) * (k + 0.5) / n for k in range(n)]


def outline(kind, size, low, high, u):
    if kind == "arch":
        return kit.opening(size, low, high - size / 2, high, u=u)
    if kind == "flat":
        return kit.opening(size, low, high, high, u=u)
    return kit.trace(kit.Polygon(size, 16, x=u, y=low))


def shapes(row, u):
    kind, size, low = row[:3]
    high = row[3] if len(row) > 3 else 0.0
    if kind == "pair":
        return [outline("arch", size, low, high, u + d) for d in (-0.95, 0.95)]
    return [outline(kind, size, low, high, u)]


# Window rows cut into the face a to b, bays about `pitch` wide on the stretches no other block covers.
def cut_face(a, b, rows, rects, pitch=PITCH, least=3.5, depth=DEPTH):
    length = math.dist(a, b)
    with kit.side(a, b):
        for _, _, us in bay_centres(length, covered(a, b, rects), pitch, least):
            for u in us:
                for row in rows:
                    for shape in shapes(row, u):
                        kit.hole(shape, depth, SHADE, GLASS)


# Pilasters at the bay edges and stone sills under the middle row of the face a to b.
def dress_face(a, b, rows, rects, top, pitch=PITCH, least=3.5):
    length = math.dist(a, b)
    with kit.side(a, b):
        for u0, u1, us in bay_centres(length, covered(a, b, rects), pitch, least):
            n = len(us)
            for k in range(n + 1):
                u = u0 + (u1 - u0) * k / n
                kit.relief(u - 0.4, u + 0.4, PLINTH, top, 0.25, WALL)
            if len(rows) > 1 and rows[1][0] in ("arch", "flat", "pair"):
                half = rows[1][1] / 2 + (1.1 if rows[1][0] == "pair" else 0.3)
                for u in us:
                    kit.relief(u - half, u + half, rows[1][2] - 0.35, rows[1][2], 0.22, TRIM, bottom=True)


def bands(points, levels):
    for z0, z1, out in levels:
        kit.strip(ring_of(points), -0.1, out, z0, z1, TRIM)


def rear_rows(a, b):
    return PAVILION_ROWS if abs(a[0]) > PAVILION_X - 0.01 and abs(b[0]) > PAVILION_X - 0.01 else R_ROWS


def bay_plans():
    return [BAY, mirrored(BAY)]


def rear():
    kit.prism(REAR, 0.0, EAVES, WALL)


def rear_cuts():
    for a, b in outside(REAR):
        cut_face(a, b, rear_rows(a, b), [WING], pitch=9.0 if rear_rows(a, b) is PAVILION_ROWS else PITCH, least=3.0)


def rear_dress():
    bands(REAR, [(0.0, PLINTH, 0.18), (6.3, 6.7, 0.2), (EAVES - 0.7, EAVES, 0.5)])
    for a, b in outside(REAR):
        if rear_rows(a, b) is R_ROWS:
            dress_face(a, b, R_ROWS, [WING], EAVES - 0.7, least=3.0)
    kit.hip(-27.4, 27.4, -48.0, 14.4, EAVES, 3.0, ROOF)
    for y0, y1 in PAVILIONS:
        for s in (-1, 1):
            x0, x1 = sorted((s * 26.8, s * PAVILION_X))
            kit.prism(rect(x0, y0, x1, y1), EAVES - 0.7, PAVILION_EAVES, WALL, cap=ROOF)
            kit.strip([(s * 26.8, y0), (s * PAVILION_X, y0), (s * PAVILION_X, y1), (s * 26.8, y1)][:: -s], -0.1, 0.45, PAVILION_EAVES - 0.6, PAVILION_EAVES, TRIM)
            a, b = ((PAVILION_X, y1), (PAVILION_X, y0)) if s > 0 else ((-PAVILION_X, y0), (-PAVILION_X, y1))
            with kit.side(a, b) as length:
                outer = kit.segmental(-0.2, length + 0.2, PAVILION_EAVES, PAVILION_RISE)
                inner = kit.segmental(0.4, length - 0.4, PAVILION_EAVES, PAVILION_RISE - 0.55)
                kit.prism(outer, -2.9, 0.0, WALL, axis="y")
                kit.prism(outer + inner[::-1], -0.2, 0.35, TRIM, axis="y")
                window = kit.trace(kit.Polygon(0.8, 16, x=length / 2, y=PAVILION_EAVES + 1.1))
                kit.prism(window, -0.1, 0.06, GLASS, axis="y")
                kit.surround(window, 0.3, 0.2, TRIM)


def wing():
    kit.prism(rect(*WING), 0.0, EAVES, WALL)
    for plan in bay_plans():
        kit.prism(plan, 0.0, BAY_EAVES, WALL)


def wing_cuts():
    for a, b in outside(rect(*WING)):
        cut_face(a, b, R_ROWS, [bbox(REAR), FRONT] + [bbox(p) for p in bay_plans()])
    for plan in bay_plans():
        for a, b in outside(plan):
            if abs(a[0]) > 21.5 or abs(b[0]) > 21.5:
                cut_face(a, b, BAY_ROWS, [], least=2.0, depth=0.5)


def wing_dress():
    others = [bbox(REAR), FRONT] + [bbox(p) for p in bay_plans()]
    for s in (-1, 1):
        line = [(s * 21.0, 14.1), (s * 21.0, 34.0)][:: -s]
        kit.strip(line, -0.1, 0.18, 0.0, PLINTH, TRIM)
        kit.strip(line, -0.1, 0.2, 6.3, 6.7, TRIM)
        kit.strip(line, -0.1, 0.5, EAVES - 0.7, EAVES, TRIM)
    for a, b in outside(rect(*WING)):
        dress_face(a, b, R_ROWS, others, EAVES - 0.7)
    kit.hip(-21.3, 21.3, 13.8, 34.3, EAVES, 2.4, ROOF)
    for plan in bay_plans():
        line = [a for a, _ in outside(plan)]
        start = next(i for i, p in enumerate(line) if abs(p[0]) < 21.01 and abs(line[i - 1][0]) < 21.01)
        line = line[start:] + line[:start]
        kit.strip(line, -0.1, 0.18, 0.0, PLINTH, TRIM)
        kit.strip(line, -0.1, 0.4, BAY_EAVES - 0.6, BAY_EAVES, TRIM)
        sx = 1.0 if plan[1][0] > 0 else -1.0
        cx, cy = sx * 21.0, 29.9
        grown = kit.offset(plan, 0.35)
        rings = []
        for i in range(7):
            t = math.pi / 2 * i / 6
            k = math.cos(t)
            rings.append((BAY_EAVES + BAY_RISE * math.sin(t), [(cx + (x - cx) * k, cy + (y - cy) * k) for x, y in grown]))
        kit.loft(rings, ROOF, base=ROOF)
        kit.cylinder(0.25, BAY_EAVES + BAY_RISE - 0.1, BAY_EAVES + BAY_RISE + 0.6, ROOF, cx + sx * 1.6, cy, segments=8)
        kit.lathe([(0.0, BAY_EAVES + BAY_RISE + 0.5), (0.4, BAY_EAVES + BAY_RISE + 0.8), (0.0, BAY_EAVES + BAY_RISE + 1.2)], GOLD, cx + sx * 1.6, cy, segments=8)


def front_plan():
    inner = [arc_point(CURVE_R - BAND, CURVE_HALF - 2 * CURVE_HALF * i / 24) for i in range(25)]
    return [(-21.0, 34.0), (21.0, 34.0), (21.0, 41.2), (CORNER_X, 41.2)] + inner + [(-CORNER_X, 41.2), (-21.0, 41.2)]


def front():
    kit.prism(front_plan(), 0.0, FRONT_EAVES, WALL, cap=ROOF)


def front_cuts():
    for a, b in outside(front_plan()):
        cut_face(a, b, FRONT_ROWS, [WING], pitch=9.0, least=5.0)


def curves():
    return [
        kit.Arc(CURVE_R, start=-CURVE_HALF, end=-PORTAL_ANGLE, y=CURVE_Y),
        kit.Arc(CURVE_R, start=PORTAL_ANGLE, end=CURVE_HALF, y=CURVE_Y),
    ]


def front_dress():
    for arc in curves():
        kit.openings(arc, 3, 0.0, 7.4, 2.0, PLINTH, 5.2, WALL, GLASS, depth=1.0, back=BAND - 1.0, arch=True)
        kit.openings(arc, 3, 7.4, 17.0, 2.5, 8.4, 15.6, WALL, GLASS, depth=1.6, back=BAND - 1.6, arch=True)
        kit.wall(arc, 17.0, FRONT_EAVES, BAND, WALL)
        kit.wall(arc, 0.0, PLINTH, 0.5, TRIM, offset=0.2)
        kit.wall(arc, 6.9, 7.4, 0.6, TRIM, offset=0.3)
        kit.wall(arc, 16.5, 17.2, 0.9, TRIM, offset=0.55)
        kit.wall(arc, FRONT_EAVES - 0.6, FRONT_EAVES, 1.0, TRIM, offset=0.6)
        kit.colonnade(arc, 4, 7.4, 9.1, 0.38, TRIM, offset=0.5)
    for pts in ([(-21.0, 34.0), (-21.0, 41.2), (-CORNER_X, 41.2)], [(CORNER_X, 41.2), (21.0, 41.2), (21.0, 34.0)]):
        kit.strip(pts, -0.1, 0.18, 0.0, PLINTH, TRIM)
        kit.strip(pts, -0.1, 0.25, 6.9, 7.4, TRIM)
        kit.strip(pts, -0.1, 0.55, 16.5, 17.2, TRIM)
        kit.strip(pts, -0.1, 0.6, FRONT_EAVES - 0.6, FRONT_EAVES, TRIM)
    for s in (-1, 1):
        for a, b in (((s * CORNER_X, 41.2), (s * 21.0, 41.2)), ((s * 21.0, 41.2), (s * 21.0, 34.0))):
            a, b = (a, b) if s > 0 else (b, a)
            with kit.side(a, b) as length:
                for u in (0.0, length):
                    kit.relief(u - 0.55, u + 0.55, PLINTH, 16.5, 0.3, TRIM)
                kit.surround(outline("round", 1.05, 15.4, 0.0, length / 2), 0.3, 0.2, TRIM)
                kit.surround(outline("flat", 1.9, 8.6, 13.4, length / 2), 0.3, 0.2, TRIM)
        x0, x1 = sorted((s * 14.3, s * 21.0))
        kit.box(x0, 34.6, FRONT_EAVES, x1, 41.2, FRONT_EAVES + 1.7, WALL)
        kit.box(x0 - 0.2, 34.4, FRONT_EAVES + 1.7, x1 + 0.2, 41.4, FRONT_EAVES + 2.1, TRIM)
        for x in (x0 + 0.5, x1 - 0.5):
            urn(x, 40.8, FRONT_EAVES + 2.1)
        aedicule(s * 14.2, 39.6)


def steps():
    reach = math.degrees(math.acos((43.6 - CURVE_Y) / 25.4))
    arc = [arc_point(25.4, reach - 2 * reach * i / 24) for i in range(25)]
    kit.stepped([(-21.3, 40.5), (21.3, 40.5), (21.3, 43.6)] + arc + [(-21.3, 43.6)], 0.0, [(0.3, 0.0), (0.3, 0.8), (0.3, 0.8)], TRIM)


def urn(x, y, z):
    kit.lathe([(0.35, z), (0.2, z + 0.25), (0.45, z + 0.6), (0.45, z + 0.9), (0.15, z + 1.15), (0.22, z + 1.3), (0.0, z + 1.55)], TRIM, x, y, segments=10)


def finial(x, y, z, height):
    kit.lathe([(0.0, z), (0.3, z + 0.1), (0.36, z + 0.35), (0.22, z + 0.6), (0.0, z + 0.7)], GOLD, x, y, segments=10)
    kit.needle(x, y, z + 0.6, z + height, 0.14, GOLD, sides=6)


def aedicule(x, y):
    z = FRONT_EAVES
    kit.box(x - 1.15, y - 1.15, z, x + 1.15, y + 1.15, z + 3.0, WALL)
    for a, b in (((x - 1.15, y + 1.15), (x + 1.15, y + 1.15)), ((x + 1.15, y + 1.15), (x + 1.15, y - 1.15)), ((x + 1.15, y - 1.15), (x - 1.15, y - 1.15)), ((x - 1.15, y - 1.15), (x - 1.15, y + 1.15))):
        with kit.side(a, b) as length:
            kit.prism(outline("arch", 1.0, z + 0.6, z + 2.6, length / 2), -0.1, 0.05, GLASS, axis="y")
    kit.box(x - 1.4, y - 1.4, z + 3.0, x + 1.4, y + 1.4, z + 3.4, TRIM)
    kit.lathe([(1.25, z + 3.4), (1.2, z + 3.9), (0.95, z + 4.5), (0.5, z + 4.9), (0.0, z + 5.05)], DOME, x, y, segments=20)
    finial(x, y, z + 5.0, 1.6)


def portal():
    kit.box(-PORTAL_HALF, 40.0, 0.0, PORTAL_HALF, PORTAL_FRONT, PORTAL_TOP, WALL, top=ROOF)


def portal_cuts():
    with kit.side((-PORTAL_HALF, PORTAL_FRONT), (PORTAL_HALF, PORTAL_FRONT)):
        kit.hole(kit.opening(6.0, 7.6, 14.6, 17.6, u=PORTAL_HALF), 2.2, SHADE, GLASS)
        kit.hole(kit.opening(3.0, PLINTH, 5.4, 5.4, u=PORTAL_HALF), 1.0, SHADE, GLASS)


def portal_dress():
    for x in (-3.95, 3.95):
        kit.column(x, PORTAL_FRONT + 0.45, 7.4, 10.0, 0.42, TRIM)
    kit.box(-PORTAL_HALF - 0.3, PORTAL_FRONT - 0.5, 17.4, PORTAL_HALF + 0.3, PORTAL_FRONT + 1.1, 18.3, TRIM)
    kit.box(-PORTAL_HALF - 0.2, PORTAL_FRONT - 0.5, 0.0, PORTAL_HALF + 0.2, PORTAL_FRONT + 0.2, PLINTH, TRIM)
    kit.box(-PORTAL_HALF - 0.2, PORTAL_FRONT - 0.5, 6.9, PORTAL_HALF + 0.2, PORTAL_FRONT + 0.3, 7.4, TRIM)
    kit.box(-2.4, PORTAL_FRONT, 5.7, 2.4, PORTAL_FRONT + 1.8, 6.0, ROOF)
    with kit.side((-PORTAL_HALF, PORTAL_FRONT), (PORTAL_HALF, PORTAL_FRONT)) as length:
        outer = kit.segmental(-1.2, length + 1.2, PORTAL_TOP - 0.3, 3.4)
        inner = kit.segmental(-0.2, length + 0.2, PORTAL_TOP - 0.3, 2.6)
        kit.prism(outer, -1.6, 0.0, WALL, axis="y")
        kit.prism(outer + inner[::-1], -1.6, 0.35, TRIM, axis="y")
        kit.relief(length / 2 - 1.3, length / 2 + 1.3, PORTAL_TOP - 0.1, PORTAL_TOP + 1.7, 0.25, TRIM)
        kit.surround(kit.opening(6.0, 7.6, 14.6, 17.6, u=length / 2), 0.4, 0.25, TRIM)


def dome_profile(steps=14):
    return [(DOME_RX * math.cos(math.pi / 2 * i / steps) ** 0.8, DOME_BASE + (DOME_CROWN - DOME_BASE) * math.sin(math.pi / 2 * i / steps)) for i in range(steps + 1)]


def dome():
    squash = DOME_RY / DOME_RX
    core = DOME_RX - 0.9
    kit.lathe([(core, EAVES - 0.5), (core, DRUM_TOP)], WALL, 0.0, DOME_Y, segments=64, squash=(DOME_RY - 0.9) / core)
    kit.openings(kit.Ellipse(DOME_RX, DOME_RY, y=DOME_Y), 24, EAVES, DRUM_TOP, 1.4, 18.0, 20.7, WALL, GLASS, depth=0.4, back=0.5, arch=True)
    kit.lathe([(DOME_RX + 0.5, DRUM_TOP), (DOME_RX + 0.5, DOME_BASE)], TRIM, 0.0, DOME_Y, segments=64, squash=(DOME_RY + 0.5) / (DOME_RX + 0.5))
    profile = dome_profile()
    profile[-1] = (0.0, profile[-1][1])
    kit.lathe(profile, DOME, 0.0, DOME_Y, segments=64, squash=squash)
    ribs(dome_profile(), 16, 0.35, 0.22, squash)


# Ribs over the squashed dome: `count` bands `width` wide standing `height` proud along the profile's meridians.
def ribs(profile, count, width, height, squash):
    for k in range(count):
        t = 2 * math.pi * (k + 0.5) / count
        c, s = math.cos(t), math.sin(t)
        rows = []
        for i, (r, z) in enumerate(profile[:-2]):
            a, b = profile[max(0, i - 1)], profile[i + 1]
            tr, tz = b[0] - a[0], b[1] - a[1]
            n = math.hypot(tr, tz)
            nr, nz = tz / n, -tr / n
            centre = (r * c, DOME_Y + squash * r * s, z)
            out = (nr * c, nr * s * squash, nz)
            side = (-s, squash * c, 0.0)
            ln = math.hypot(side[0], side[1])
            side = (side[0] / ln, side[1] / ln, 0.0)
            rows.append([tuple(centre[j] + out[j] * h + side[j] * w for j in range(3)) for h, w in ((-0.1, -width / 2), (height, -width / 2), (height, width / 2), (-0.1, width / 2))])
        for lo, hi in zip(rows, rows[1:]):
            mid = [(lo[1][j] + lo[2][j]) / 2 - (lo[0][j] + lo[3][j]) / 2 for j in range(3)]
            sv = [lo[2][j] - lo[1][j] for j in range(3)]
            kit.face([lo[0], lo[1], hi[1], hi[0]], [-v for v in sv], TRIM)
            kit.face([lo[1], lo[2], hi[2], hi[1]], mid, TRIM)
            kit.face([lo[2], lo[3], hi[3], hi[2]], sv, TRIM)
        top = rows[-1]
        kit.face(top, [top[1][j] - rows[-2][1][j] for j in range(3)], TRIM)


def front_arch():
    a, b = (-ARCH_HALF, ARCH_Y), (ARCH_HALF, ARCH_Y)
    with kit.side(a, b) as length:
        outer = kit.segmental(0.0, length, FRONT_EAVES, ARCH_TOP - FRONT_EAVES)
        inner = kit.segmental(1.3, length - 1.3, FRONT_EAVES, ARCH_TOP - FRONT_EAVES - 1.2)
        kit.prism(inner, -1.4, 0.0, WALL, axis="y")
        kit.prism(outer + inner[::-1], -1.4, 0.35, TRIM, axis="y")
        window = kit.trace(kit.Polygon(1.9, 20, x=length / 2, y=24.0))
        kit.prism(window, -0.1, 0.08, GLASS, axis="y")
        kit.surround(window, 0.45, 0.3, TRIM)
        for d in (-6.0, 6.0):
            kit.prism(outline("arch", 1.2, FRONT_EAVES + 0.8, FRONT_EAVES + 3.4, length / 2 + d), -0.1, 0.06, GLASS, axis="y")
    griffins(ARCH_Y - 0.6, ARCH_TOP + 1.3)


def griffins(y, z):
    kit.box(-2.3, y - 1.2, z - 2.1, 2.3, y + 1.2, z, ROOF)
    kit.box(-2.5, y - 1.4, z - 0.3, 2.5, y + 1.4, z, TRIM)
    for s in (-1, 1):
        x = s * 1.4
        kit.blob(0.85, 0.7, DOME, x, y, z + 0.75, segments=10, steps=4)
        kit.blob(0.5, 0.6, DOME, x - s * 0.35, y + 0.35, z + 1.75, segments=8, steps=3)
        kit.blob(0.32, 0.3, DOME, x - s * 0.6, y + 0.5, z + 2.45, segments=8, steps=3)
        kit.prism([(x, z + 1.0), (x + s * 1.3, z + 1.9), (x + s * 0.9, z + 3.6), (x + s * 0.1, z + 2.6)][:: s], y - 0.5, y - 0.2, DOME, axis="y")
    for s in (-1, 1):
        kit.bar((s * 0.45, y, z), (s * 0.75, y, z + 2.9), 0.17, GOLD, sides=6)
    kit.bar((-0.85, y, z + 2.75), (0.85, y, z + 2.75), 0.14, GOLD, sides=6)
    kit.box(-0.6, y - 0.25, z, 0.6, y + 0.25, z + 0.45, GOLD)


def stage():
    kit.prism(rect(*STAGE), EAVES - 1.0, STAGE_EAVES, WALL)


def stage_corners():
    x0, y0, x1, y1 = STAGE
    return [(x - 2.2, y - 2.2, x + 2.2, y + 2.2) for x in (x0, x1) for y in (y0, y1)]


def stage_cuts():
    for a, b in outside(rect(*STAGE)):
        cut_face(a, b, STAGE_ROWS, stage_corners(), pitch=7.2, least=4.0)


def stage_dress():
    plan = rect(*STAGE)
    kit.strip(ring_of(plan), -0.1, 0.25, 25.0, 25.4, TRIM)
    kit.strip(ring_of(plan), -0.1, 0.6, STAGE_EAVES - 0.8, STAGE_EAVES, TRIM)
    x0, y0, x1, y1 = STAGE
    corners = stage_corners()
    for a, b in outside(plan):
        length = math.dist(a, b)
        with kit.side(a, b):
            for u0, u1, us in bay_centres(length, covered(a, b, corners), 7.2, 4.0):
                n = len(us)
                for k in range(n + 1):
                    u = u0 + (u1 - u0) * k / n
                    kit.relief(u - 0.45, u + 0.45, EAVES, STAGE_EAVES - 0.8, 0.25, WALL)
    kit.hip(x0 - 0.6, x1 + 0.6, y0 - 0.6, y1 + 0.6, STAGE_EAVES, 3.2, ROOF)
    for x, y, top in ((x0, y0, 38.0), (x1, y0, 38.0), (x0, y1, 35.6), (x1, y1, 35.6)):
        turret(x, y, top)


def turret(x, y, top):
    h = 1.8
    kit.box(x - h, y - h, STAGE_EAVES - 4.0, x + h, y + h, top, WALL)
    kit.box(x - h - 0.25, y - h - 0.25, STAGE_EAVES - 0.8, x + h + 0.25, y + h + 0.25, STAGE_EAVES, TRIM)
    kit.box(x - h - 0.3, y - h - 0.3, top - 0.5, x + h + 0.3, y + h + 0.3, top, TRIM)
    for a, b in (((x - h, y + h), (x + h, y + h)), ((x + h, y + h), (x + h, y - h)), ((x + h, y - h), (x - h, y - h)), ((x - h, y - h), (x - h, y + h))):
        with kit.side(a, b) as length:
            for d in (-0.6, 0.6):
                kit.prism(outline("arch", 0.8, STAGE_EAVES + 1.0, top - 1.2, length / 2 + d), -0.1, 0.06, GLASS, axis="y")
    lantern = kit.trace(kit.Polygon(1.45, 8, start=22.5, x=x, y=y))
    kit.prism(lantern, top, top + 2.2, WALL)
    for p, q in zip(lantern, lantern[1:] + lantern[:1]):
        with kit.side(p, q) as length:
            kit.prism(outline("arch", 0.6, top + 0.4, top + 1.9, length / 2), -0.1, 0.06, GLASS, axis="y")
    kit.prism(kit.trace(kit.Polygon(1.75, 8, start=22.5, x=x, y=y)), top + 2.2, top + 2.5, TRIM)
    z = top + 2.5
    kit.lathe([(1.7, z), (1.55, z + 0.5), (1.05, z + 1.1), (0.45, z + 1.7), (0.3, z + 2.1), (0.0, z + 2.3)], ROOF, x, y, segments=16)
    finial(x, y, z + 2.2, 1.8)


kit.carve(rear, rear_cuts)
rear_dress()
kit.carve(wing, wing_cuts)
wing_dress()
kit.carve(front, front_cuts)
front_dress()
kit.carve(portal, portal_cuts)
portal_dress()
steps()
kit.carve(stage, stage_cuts)
stage_dress()
dome()
front_arch()

kit.finish("kyiv_opera")
