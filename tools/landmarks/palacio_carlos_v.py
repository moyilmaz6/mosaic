import math

import kit

STONE, SHADE, MARBLE, VEIN, TILE, DARK, SLATE = "ochre", "ochre_shade", "marble", "marble_shade", "brick_red", "void", "lead"

H = 31.2
CHAPEL_W = 14.0
CHAMFER = CHAPEL_W * (1.0 - math.sqrt(0.5))

PLINTH, LOW_ENT, UP_BASE, UP_PED, UP_ENT, CORNICE, TOP = 0.8, 7.4, 8.3, 9.0, 14.9, 16.2, 17.2
ROOF_RISE, RIDGE_IN = 2.2, 5.3

R_STEP, R_COL, R_ENT, R_BACK = 15.0, 15.55, 15.15, 20.6
FLOOR, LOW_TOP, LOW_SLAB, PARAPET, UP_TOP, UP_SLAB, GALLERY_RIDGE = 0.35, 6.6, 8.2, 9.4, 13.4, 14.4, 16.0
BAYS, SEGMENTS = 32, 64
PROUD = 0.7

# (bay widths before the frontispiece, its width, bays after) along each face from its first corner.
LAYOUT = {
    "west": (6, 3.4, 21.6),
    "south": (8, 3.4, 8.0),
    "north": (18, 2 * H / 18, 0.0),
    "east": (18, 2 * H / 18, 0.0),
}


def outline(inset=0.0):
    h, c = H - inset, CHAMFER - inset * (2.0 - math.sqrt(2.0))
    return [(-h, -h), (h - c, -h), (h, -h + c), (h, h), (-h, h)]


# The faces (a, b, name, start): the outside on the left of a to b, `start` the distance of a along the full square's side.
def faces():
    p = outline()
    return [
        (p[4], p[3], "west", 0.0),
        (p[3], p[2], "north", 0.0),
        (p[2], p[1], "chapel", 0.0),
        (p[1], p[0], "east", CHAMFER),
        (p[0], p[4], "south", 0.0),
    ]


# The face's bays (u0, u1) whole on it, its pilaster lines, and the frontispiece span (or None), all in face u.
def grid(name, start, length):
    if name == "chapel":
        return [(0.0, length)], [], None
    n, bay, front = LAYOUT[name]
    if front:
        f0 = n * bay
        f1 = f0 + front
        edges = [bay * k for k in range(n + 1)] + [f1 + bay * k for k in range(n + 1)]
        span = (f0, f1)
    else:
        edges = [bay * k for k in range(n + 1)]
        span = None
    edges = [e - start for e in edges]
    bays = [(a, b) for a, b in zip(edges, edges[1:]) if a >= -1e-6 and b <= length + 1e-6 and b - a < 3.6]
    lines = [e for e in edges if -1e-6 <= e <= length + 1e-6]
    return bays, lines, span


def rect(u0, u1, z0, z1):
    return [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]


def round_(u, z, r, sides=12):
    return kit.trace(kit.Polygon(r, sides, x=u, y=z))


def courses():
    n = 6
    return [PLINTH + (LOW_ENT - PLINTH) * k / n for k in range(1, n)]


def body():
    kit.prism(outline(), 0.0, TOP, STONE)
    for a, b, name, start in faces():
        with kit.side(a, b) as length:
            _, _, span = grid(name, start, length)
            if span:
                kit.box(span[0], -0.5, 0.0, span[1], PROUD, CORNICE, VEIN)


def front_holes(name, f0, f1):
    m = (f0 + f1) / 2
    deep = dict(depth=2.2, reveal=MARBLE, back=DARK, proud=PROUD + 0.2)
    if name == "west":
        kit.hole(kit.opening(3.0, 0.0, 5.4, 5.4, u=m), **deep)
        kit.hole(kit.opening(2.6, 9.4, 12.6, 12.6, u=m), **deep)
        for s in (-1, 1):
            kit.hole(kit.opening(2.0, 0.0, 3.8, 3.8, u=m + s * 6.5), **deep)
            kit.hole(kit.opening(2.2, 9.4, 12.4, 12.4, u=m + s * 6.5), **deep)
    else:
        kit.hole(kit.opening(2.6, 0.0, 4.8, 4.8, u=m), **deep)
        kit.hole(kit.opening(2.6, 9.4, 12.4, 13.7, u=m), **deep)


def cuts():
    kit.lathe([(R_BACK, -1.0, SHADE), (R_BACK, GALLERY_RIDGE, STONE), (R_BACK, TOP + 1.0)], SHADE, segments=SEGMENTS, smooth=False)
    for k in range(BAYS):
        t = 360.0 * k / BAYS
        x, y = R_BACK * math.sin(math.radians(t)), R_BACK * math.cos(math.radians(t))
        with kit.frame(x, y, turn=t + 180.0):
            if k % 4 == 0:
                kit.hole(kit.opening(2.2, FLOOR - 0.1, 4.6, 5.7), 1.2, SHADE, DARK, proud=0.6)
            elif k % 2 == 0:
                kit.hole(rect(-0.8, 0.8, 2.4, 4.6), 0.6, SHADE, DARK, proud=0.6)
            if k % 2 == 0:
                kit.hole(rect(-0.75, 0.75, PARAPET + 0.6, UP_TOP - 0.8), 0.6, SHADE, DARK, proud=0.6)
    for a, b, name, start in faces():
        with kit.side(a, b) as length:
            bays, _, span = grid(name, start, length)
            for u0, u1 in bays:
                u = (u0 + u1) / 2
                kit.hole(rect(u - 0.7, u + 0.7, 2.3, 3.8), 0.8, SHADE, DARK)
                kit.hole(round_(u, 5.6, 0.55), 0.6, SHADE, DARK)
                kit.hole(rect(u - 0.8, u + 0.8, 9.4, 11.7), 0.8, SHADE, DARK)
                kit.hole(round_(u, 13.4, 0.6), 0.6, SHADE, DARK)
            gaps = [(span[0] - 0.2, span[1] + 0.2)] if span else []
            for z in courses():
                for s0, s1 in kit.spans(-1.0, length + 1.0, gaps):
                    kit.hole(rect(s0, s1, z - 0.1, z + 0.1), 0.12, SHADE, SHADE)
            if span:
                front_holes(name, *span)


# Inside a side frame: a block standing `out` from the wall face, without the back it would hide.
def relief(u0, u1, z0, z1, out, colour=STONE, bottom=False):
    kit.face([(u0, out, z0), (u1, out, z0), (u1, out, z1), (u0, out, z1)], (0, 1, 0), colour)
    kit.face([(u0, -0.05, z1), (u1, -0.05, z1), (u1, out, z1), (u0, out, z1)], (0, 0, 1), colour)
    kit.face([(u0, -0.05, z0), (u0, out, z0), (u0, out, z1), (u0, -0.05, z1)], (-1, 0, 0), colour)
    kit.face([(u1, -0.05, z0), (u1, out, z0), (u1, out, z1), (u1, -0.05, z1)], (1, 0, 0), colour)
    if bottom:
        kit.face([(u0, -0.05, z0), (u1, -0.05, z0), (u1, out, z0), (u0, out, z0)], (0, 0, -1), colour)


def pediment(u, z, half, rise, colour, segmental=False, out=0.35):
    if segmental:
        kit.prism(kit.segmental(u - half, u + half, z, rise, steps=6), -0.05, out, colour, axis="y")
    else:
        kit.prism([(u - half, z), (u + half, z), (u, z + rise)], -0.05, out, colour, axis="y")


def walls():
    for a, b, name, start in faces():
        with kit.side(a, b) as length:
            bays, lines, span = grid(name, start, length)
            for u in lines:
                inner = 0.6 < u < length - 0.6
                relief(max(0.0, u - 0.65), min(length, u + 0.65), PLINTH, LOW_ENT, 0.35)
                relief(max(0.0, u - 0.75), min(length, u + 0.75), UP_BASE, UP_PED, 0.45)
                relief(max(0.0, u - 0.5), min(length, u + 0.5), UP_PED, UP_ENT, 0.3)
                if inner:
                    kit.surround(round_(u, 2.6, 0.3, 8), 0.13, 0.55, DARK, back=0.3)
            for k, (u0, u1) in enumerate(bays):
                u = (u0 + u1) / 2
                kit.surround(rect(u - 0.8, u + 0.8, 9.4, 11.7), 0.2, 0.2, STONE)
                pediment(u, 11.9, 1.2, 0.6, STONE, segmental=(k + int(start > 0)) % 2 == 1)
                kit.surround(round_(u, 13.4, 0.6), 0.25, 0.25, STONE)
            if span:
                frontispiece(name, *span)
    plan = kit.Loop(outline())
    kit.wall(plan, 0.0, PLINTH, 0.6, STONE, offset=0.4)
    kit.wall(plan, LOW_ENT, UP_BASE, 0.6, STONE, offset=0.4)
    kit.wall(plan, UP_ENT, CORNICE, 0.6, STONE, offset=0.35)
    kit.wall(plan, CORNICE, TOP, 1.4, STONE, offset=1.0)


def pair(u, out, gap=1.15):
    for s in (-0.5, 0.5):
        x = u + s * gap
        kit.box(x - 0.6, -0.05, 0.0, x + 0.6, out + 0.75, 2.6, MARBLE)
        kit.cylinder(0.42, 2.6, LOW_ENT - 0.6, MARBLE, x=x, y=out + 0.2, segments=12, top=0.37)
        kit.box(x - 0.6, -0.05, LOW_ENT - 0.6, x + 0.6, out + 0.75, LOW_ENT, MARBLE)
        kit.box(x - 0.55, -0.05, UP_BASE, x + 0.55, out + 0.65, PARAPET, MARBLE)
        kit.cylinder(0.35, PARAPET, UP_ENT - 0.5, MARBLE, x=x, y=out + 0.2, segments=12, top=0.31)
        kit.box(x - 0.55, -0.05, UP_ENT - 0.5, x + 0.55, out + 0.65, UP_ENT, MARBLE)
    kit.box(u - gap / 2 - 0.8, -0.05, LOW_ENT, u + gap / 2 + 0.8, out + 0.9, UP_BASE, MARBLE)
    kit.box(u - gap / 2 - 0.8, -0.05, UP_ENT, u + gap / 2 + 0.8, out + 0.8, CORNICE, MARBLE)


def medallion(u, z, r):
    kit.surround(round_(u, z, r, 16), 0.25, PROUD + 0.25, MARBLE, back=PROUD - 0.05)
    kit.prism(round_(u, z, r, 16), PROUD - 0.05, PROUD + 0.12, VEIN, axis="y")


def frontispiece(name, f0, f1):
    m = (f0 + f1) / 2
    kit.box(f0 - 0.1, -0.05, LOW_ENT, f1 + 0.1, PROUD + 0.5, UP_BASE, MARBLE)
    kit.box(f0 - 0.1, -0.05, UP_ENT, f1 + 0.1, PROUD + 0.4, CORNICE, MARBLE)
    if name == "west":
        for u in (m - 9.4, m - 3.6, m + 3.6, m + 9.4):
            pair(u, PROUD)
        pediment(m, 5.6, 2.1, 1.0, MARBLE, out=PROUD + 0.4)
        pediment(m, 12.8, 1.8, 0.8, MARBLE, out=PROUD + 0.4)
        kit.box(m - 1.8, -0.05, UP_BASE, m + 1.8, PROUD + 0.9, 9.4, MARBLE)
        for s in (-1, 1):
            u = m + s * 6.5
            pediment(u, 4.0, 1.5, 0.7, MARBLE, out=PROUD + 0.4)
            medallion(u, 5.9, 0.95)
            pediment(u, 12.6, 1.6, 0.5, MARBLE, segmental=True, out=PROUD + 0.4)
            medallion(u, 14.0, 0.6)
            kit.box(u - 1.5, -0.05, UP_BASE, u + 1.5, PROUD + 0.8, 9.4, MARBLE)
    else:
        for u in (m - 2.75, m + 2.75):
            pair(u, PROUD, gap=1.05)
        pediment(m, 5.0, 1.9, 0.9, MARBLE, out=PROUD + 0.4)
        medallion(m, 6.75, 0.45)
        kit.box(m - 1.7, -0.05, UP_BASE, m + 1.7, PROUD + 0.8, 9.4, MARBLE)


def court():
    kit.ring(R_STEP, R_BACK + 0.1, 0.0, FLOOR, STONE, segments=SEGMENTS, smooth=False)
    for k in range(BAYS):
        t = 2 * math.pi * (k + 0.5) / BAYS
        with kit.frame(R_COL * math.sin(t), R_COL * math.cos(t), turn=math.degrees(t)):
            kit.column(0.0, 0.0, FLOOR, LOW_TOP - FLOOR, 0.41, VEIN, segments=10)
            kit.box(-0.55, -0.55, LOW_SLAB, 0.55, 0.55, PARAPET, STONE)
            kit.column(0.0, 0.0, PARAPET, UP_TOP - PARAPET, 0.33, VEIN, segments=10, base=False)
    kit.lathe([(R_ENT, LOW_TOP, SHADE), (R_BACK + 0.1, LOW_TOP, STONE), (R_BACK + 0.1, LOW_SLAB, STONE), (R_ENT - 0.25, LOW_SLAB, STONE), (R_ENT - 0.25, LOW_SLAB - 0.4, STONE), (R_ENT, LOW_SLAB - 0.4, STONE)], STONE, segments=SEGMENTS, closed=True, smooth=False)
    kit.ring(R_COL - 0.25, R_COL + 0.25, LOW_SLAB, PARAPET - 0.1, STONE, segments=SEGMENTS, smooth=False)
    kit.lathe([(R_ENT, UP_TOP, SHADE), (R_BACK + 0.1, UP_TOP, STONE), (R_BACK + 0.1, UP_SLAB, STONE), (R_ENT, UP_SLAB, STONE)], STONE, segments=SEGMENTS, closed=True, smooth=False)
    kit.lathe([(R_ENT - 0.9, UP_SLAB, SHADE), (R_BACK + 0.1, UP_SLAB, STONE), (R_BACK + 0.1, GALLERY_RIDGE, TILE), (R_ENT - 0.9, UP_SLAB + 0.3, STONE)], STONE, segments=SEGMENTS, closed=True, smooth=False)


# Where the ray from the centre at bearing t (radians) meets the plan polygon.
def ray(points, t):
    d = (math.sin(t), math.cos(t))
    best = None
    for (ax, ay), (bx, by) in zip(points, points[1:] + points[:1]):
        ex, ey = bx - ax, by - ay
        den = d[0] * ey - d[1] * ex
        if abs(den) < 1e-12:
            continue
        s = (ax * ey - ay * ex) / den
        w = (ax * d[1] - ay * d[0]) / den
        if s > 0 and -1e-9 <= w <= 1 + 1e-9 and (best is None or s < best):
            best = s
    return (best * d[0], best * d[1])


def roof():
    ridge = outline(RIDGE_IN)
    kit.loft([(TOP, outline(-0.9)), (TOP + ROOF_RISE, ridge)], TILE, smooth=False)
    angles = {round(2 * math.pi * k / SEGMENTS, 9) for k in range(SEGMENTS)}
    angles |= {round(math.atan2(x, y) % (2 * math.pi), 9) for x, y in ridge}
    angles = sorted(angles)
    inner = R_BACK - 0.3
    kit.loft(
        [
            (TOP + ROOF_RISE, [ray(ridge, t) for t in angles]),
            (TOP, [(inner * math.sin(t), inner * math.cos(t)) for t in angles]),
        ],
        TILE,
    )


def chapel():
    x = y = H - CHAPEL_W / 2
    y = -y
    r = CHAPEL_W / 2 / math.cos(math.pi / 8)
    kit.needle(x, y, TOP, TOP + 3.4, r + 0.6, TILE, sides=8)
    drum = kit.Polygon(2.2, 8, start=22.5, x=x, y=y)
    kit.prism(kit.trace(drum), TOP + 2.0, TOP + 3.0, STONE)
    kit.openings(drum, 8, TOP + 3.0, TOP + 4.4, 0.8, TOP + 3.2, TOP + 4.1, STONE, DARK, depth=0.2, back=0.1, arch=True, segments=4)
    kit.needle(x, y, TOP + 4.4, TOP + 8.4, 2.5, SLATE, sides=8)
    kit.bar((x, y, TOP + 8.0), (x, y, TOP + 9.8), 0.1, SLATE)
    kit.bar((x - 0.5, y, TOP + 9.2), (x + 0.5, y, TOP + 9.2), 0.1, SLATE)


kit.carve(body, cuts)
walls()
court()
roof()
chapel()

kit.finish("palacio_carlos_v")
