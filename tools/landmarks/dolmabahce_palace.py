import math

import kit

STONE, SHADE = "travertine", "travertine_shade"
HALL_STONE, HALL_SHADE = "travertine", "travertine_shade"
ROOF, CRYSTAL, GLASS = "granite", "lead_pale", "glass"

PLINTH = 1.2
STRING = (8.5, 9.2)
CORNICE = (16.6, 17.6)
RANGE_TOP = CORNICE[1]
RAIL = 1.3
BAY = 4.7

HALL_PEDESTAL = 2.6
HALL_ENT = (15.0, 16.8)
HALL_CORNICE = (29.6, 31.4)
HALL_TOP = HALL_CORNICE[1]
HALL_APEX = 39.0
PLAIN_TOP = 29.6

HALL_X = (-58.3, -1.3)
HALL_FRONT = -3.0
HALL_AXIS = (HALL_X[0] + HALL_X[1]) / 2
HALL_BAYS = 7
HALL_PIER = 3.0


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def area(points):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1])) / 2


# Plan points walked clockwise, so each edge a to b has the outside on its left (kit.side's frame).
def clockwise(points):
    return list(points) if area(points) < 0 else list(points)[::-1]


SELAMLIK = [(14.9, -7.3), (14.9, 0.7), (24.2, 0.7), (24.2, -4.0), (47.1, -4.0), (47.1, 1.0), (76.2, 1.0), (76.2, -2.8),
            (98.7, -2.8), (98.7, 1.3), (108.1, 1.3), (108.1, -9.7), (111.8, -9.7), (111.8, -32.5), (107.9, -32.5),
            (107.9, -46.5), (98.7, -46.5), (98.7, -38.1), (78.5, -38.1), (78.5, -41.7), (70.8, -41.7),
            (70.8, -43.7), (54.0, -43.7), (54.0, -41.2), (47.9, -41.2), (47.9, -38.4), (26.2, -38.4),
            (26.2, -44.5), (14.9, -44.5), (14.9, -40.6)]
HAREM = [(-77.1, -7.2), (-80.0, -7.2), (-80.0, 1.5), (-90.5, 1.5), (-90.5, -3.1), (-112.0, -3.1), (-112.0, 1.3),
         (-142.6, 1.3), (-142.6, -3.1), (-164.8, -3.1), (-164.8, 1.2), (-173.4, 1.2), (-173.4, -9.9),
         (-178.1, -9.9), (-178.1, -20.6), (-173.8, -20.6), (-173.8, -31.3), (-169.5, -31.3), (-169.5, -41.3),
         (-174.2, -41.3), (-174.2, -52.2), (-178.2, -52.2), (-178.2, -63.7), (-174.9, -63.7), (-174.9, -95.3),
         (-178.3, -95.3), (-178.3, -106.7), (-175.6, -106.7), (-175.6, -130.3), (-178.4, -130.3),
         (-178.4, -138.4), (-162.7, -138.4), (-162.7, -134.8), (-152.0, -134.8), (-152.0, -138.7),
         (-137.3, -138.7), (-137.3, -130.4), (-140.4, -130.4), (-140.4, -117.6), (-136.9, -117.6),
         (-136.9, -109.5), (-139.6, -109.5), (-139.6, -91.5), (-136.3, -91.5), (-136.3, -84.2), (-139.2, -84.2),
         (-139.2, -75.6), (-136.0, -75.6), (-136.0, -68.0), (-138.4, -68.0), (-138.4, -49.1), (-135.4, -49.1),
         (-135.4, -42.5), (-122.0, -42.5), (-122.0, -45.9), (-105.5, -45.9), (-105.5, -39.6), (-96.5, -39.6),
         (-96.5, -46.3), (-77.1, -46.3)]
LINK = [(-77.1, -43.4), (-77.1, -7.2), (-66.4, -7.2), (-66.4, -3.1), (-58.3, -3.1), (-58.3, -15.2), (-63.6, -15.2),
        (-63.6, -43.4)]
HALL = [(HALL_X[0], HALL_FRONT), (HALL_X[1], HALL_FRONT), (HALL_X[1], -7.3), (HALL_X[1], -36.8), (HALL_X[1], -56.0),
        (HALL_X[0], -56.0), (HALL_X[0], -15.2)]
PLAIN = [(-1.3, -7.3), (14.9, -7.3), (14.9, -40.6), (7.2, -40.6), (7.2, -36.8), (-1.3, -36.8)]

# (name, plan, wall colour, recess colour, top)
BLOCKS = [
    ("selamlik", SELAMLIK, STONE, SHADE, RANGE_TOP),
    ("harem", HAREM, STONE, SHADE, RANGE_TOP),
    ("link", LINK, STONE, SHADE, RANGE_TOP),
    ("hall", HALL, HALL_STONE, HALL_SHADE, HALL_TOP),
    ("plain", PLAIN, HALL_STONE, HALL_SHADE, PLAIN_TOP),
]

# The two loggias under pediments on the water front: (centre x, front y), three bays between four columns.
LOGGIAS = [(61.65, 1.0), (-127.3, 1.3)]
LOGGIA_HALF = 7.0

STAIR = (-42.7, -15.6, 3.5)
STAIR_TOP = 2.6

# The quay's railing in front of the palace and its garden, and the three sea gates on it (x, half-width, height).
FENCE = ((-181.8, 29.7), (241.0, 26.3))
QUAY = 3.0
GATES = [(HALL_AXIS, 4.8, 9.6), (53.0, 3.6, 8.2), (-114.0, 3.6, 8.2)]
PIER = 10.3


def fence_y(x):
    (x0, y0), (x1, y1) = FENCE
    return y0 + (y1 - y0) * (x - x0) / (x1 - x0)


def edges(plan):
    pts = clockwise(plan)
    return list(zip(pts, pts[1:] + pts[:1]))


def facing(a, b):
    dx, dy = b[0] - a[0], b[1] - a[1]
    n = (-dy, dx)
    if abs(n[1]) > abs(n[0]):
        return "water" if n[1] > 0 else "land"
    return "side"


# The height up to which another block stands against the edge a to b (0.0 when the face is open).
def party(a, b, own):
    top = 0.0
    for name, plan, _, _, other_top in BLOCKS:
        if name == own:
            continue
        for c, d in edges(plan):
            if collinear(a, b, c, d) and overlap(a, b, c, d) > 0.5 * math.dist(a, b):
                top = max(top, other_top)
    return top


def collinear(a, b, c, d):
    ux, uy = b[0] - a[0], b[1] - a[1]
    length = math.hypot(ux, uy)
    return all(abs((p[0] - a[0]) * uy - (p[1] - a[1]) * ux) / length < 0.4 for p in (c, d))


def overlap(a, b, c, d):
    ux, uy = b[0] - a[0], b[1] - a[1]
    length = math.hypot(ux, uy)
    t = sorted(((p[0] - a[0]) * ux + (p[1] - a[1]) * uy) / length for p in (c, d))
    return max(0.0, min(length, t[1]) - max(0.0, t[0]))


def bays(length, pitch):
    n = max(1, round(length / pitch))
    return [length * (k + 0.5) / n for k in range(n)], [length * k / n for k in range(n + 1)]


def arched(u, width, sill, crown, steps=3):
    return kit.opening(width, sill, crown - width / 2, crown, u=u, steps=steps)


def square(u, width, sill, head):
    return kit.opening(width, sill, head, head, u=u)


def in_loggia(a, b, u):
    for x, y in LOGGIAS:
        if abs(a[1] - y) < 0.3 and abs(b[1] - y) < 0.3:
            ux = a[0] + (b[0] - a[0]) * u / math.dist(a, b)
            if abs(ux - x) < LOGGIA_HALF + 1.2:
                return True
    return False


# The windows of one face: (outline, depth, reveal, back).
def windows(name, a, b, shade):
    length = math.dist(a, b)
    side, hidden = facing(a, b), party(a, b, name)
    ops = []
    if name in ("selamlik", "harem", "link"):
        if hidden or length < 3.4:
            return ops
        centres, _ = bays(length, BAY)
        for u in centres:
            if in_loggia(a, b, u):
                continue
            if side == "water":
                ops += [(arched(u, 1.9, 2.4, 7.4), 0.7, shade, GLASS), (arched(u, 1.9, 10.2, 15.0), 0.7, shade, GLASS)]
            else:
                ops += [(square(u, 1.8, 2.6, 6.8), 0.6, shade, GLASS), (square(u, 1.8, 10.4, 14.4), 0.6, shade, GLASS)]
    elif name == "hall":
        if side == "water":
            for k in range(HALL_BAYS):
                u = HALL_PIER + (length - 2 * HALL_PIER) * (k + 0.5) / HALL_BAYS
                ops += [(arched(u, 3.4, 3.2, 11.6, steps=4), 1.0, shade, GLASS)]
                for s in (-1.05, 1.05):
                    ops += [(arched(u + s, 1.5, 19.2, 24.6), 0.8, shade, GLASS)]
        else:
            centres, _ = bays(length, 7.3)
            for u in centres:
                if hidden < 3.6:
                    ops += [(arched(u, 3.0, 3.6, 11.2), 0.8, shade, GLASS)]
                if hidden < 19.4:
                    for s in (-1.0, 1.0):
                        ops += [(arched(u + s, 1.4, 19.4, 24.4), 0.7, shade, GLASS)]
    elif name == "plain":
        centres, _ = bays(length, 5.4)
        for u in centres:
            if hidden < 3.0:
                ops += [(arched(u, 2.4, 3.0, 9.8), 0.8, shade, GLASS)]
            if hidden < 17.4:
                ops += [(arched(u, 2.6, 17.4, 25.2, steps=4), 0.8, shade, GLASS)]
    return ops


def body():
    for _, plan, colour, _, top in BLOCKS:
        kit.prism(plan, 0.0, top, colour)


def cuts():
    for name, plan, _, shade, _ in BLOCKS:
        for a, b in edges(plan):
            with kit.side(a, b) as length:
                for outline, depth, reveal, back in windows(name, a, b, shade):
                    kit.hole(outline, depth, reveal, back)
    for x, y in LOGGIAS:
        with kit.side((x - LOGGIA_HALF, y), (x + LOGGIA_HALF, y)):
            kit.hole(rect(0.0, PLINTH, 2 * LOGGIA_HALF, CORNICE[0] - 0.6), 3.2, SHADE, SHADE)


VASE = [(0.32, 0.0), (0.22, 0.25), (0.48, 0.7), (0.42, 1.15), (0.18, 1.35), (0.3, 1.55), (0.0, 1.75)]
FINIAL = [(0.3, 0.0), (0.42, 0.45), (0.2, 0.95), (0.0, 1.35)]


def vase(x, y, z, colour, scale=1.0, profile=VASE):
    kit.lathe([(r * scale, z + h * scale) for r, h in profile], colour, x, y, segments=6)


# Plan lines along the runs of a block's faces that `open` keeps, each walked with the outside on its left; a ring with no break starts and ends mid-face.
def runs(plan, open_):
    es = edges(plan)
    keep = [open_(a, b) for a, b in es]
    if all(keep):
        k = max(range(len(es)), key=lambda i: math.dist(*es[i]))
        a, b = es[k]
        mid = ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)
        return [[mid, b] + [e[1] for e in es[k + 1:] + es[:k]] + [mid]]
    start = keep.index(False)
    es, keep = es[start:] + es[:start], keep[start:] + keep[:start]
    lines, line = [], None
    for (a, b), ok in zip(es, keep):
        if ok:
            line = line or [a]
            line.append(b)
        elif line:
            lines.append(line)
            line = None
    return lines + ([line] if line else [])


def rail_line(line, z, out, colour, shade, height=RAIL):
    kit.strip(line, out - 0.55, out, z, z + 0.35, colour)
    kit.strip(line, out - 0.45, out - 0.15, z + 0.35, z + height - 0.3, shade)
    kit.strip(line, out - 0.6, out + 0.05, z + height - 0.3, z + height, colour)


def range_bands(name, plan, colour, shade):
    def open_(a, b):
        return party(a, b, name) < RANGE_TOP

    for line in runs(plan, open_):
        kit.strip(line, -0.05, 0.35, 0.0, PLINTH, shade)
        kit.strip(line, -0.05, 0.35, STRING[0], STRING[1], colour)
        kit.strip(line, -0.6, 0.75, CORNICE[0], CORNICE[1], colour)
    for line in runs(plan, lambda a, b: open_(a, b) and not pediment_gaps(a, b)):
        rail_line(line, RANGE_TOP, 0.1, colour, shade)


# Inside a side frame: a balustrade from z along the face, its front `out` from it.
def rail(length, z, out, colour, shade, height=RAIL, extend=0.0, gaps=()):
    for u0, u1 in kit.spans(-extend, length + extend, gaps):
        kit.box(u0, out - 0.55, z, u1, out, z + 0.35, colour)
        kit.box(u0, out - 0.45, z + 0.35, u1, out - 0.15, z + height - 0.3, shade)
        kit.box(u0, out - 0.6, z + height - 0.3, u1, out + 0.05, z + height, colour)


# The stretch along the face a to b, in its own u, that a loggia's pediment takes.
def pediment_gaps(a, b):
    gaps = []
    for x, y in LOGGIAS:
        if abs(a[1] - y) < 0.3 and abs(b[1] - y) < 0.3 and min(a[0], b[0]) < x < max(a[0], b[0]):
            u = abs(x - a[0])
            gaps.append((u - LOGGIA_HALF - 1.0, u + LOGGIA_HALF + 1.0))
    return gaps


def range_face(name, a, b, colour, shade):
    length = math.dist(a, b)
    side, hidden = facing(a, b), party(a, b, name)
    if hidden >= RANGE_TOP:
        return
    gaps = pediment_gaps(a, b)
    if gaps:
        rail(length, RANGE_TOP, 0.1, colour, shade, extend=0.55, gaps=gaps)
    if length < 3.4:
        return
    _, lines = bays(length, BAY)
    for k, u in enumerate(lines):
        u = min(max(u, 0.5), length - 0.5)
        kit.relief(u - 0.45, u + 0.45, PLINTH, CORNICE[0], 0.3, colour)
        if side == "water" and 0 < k < len(lines) - 1 and not any(g0 < u < g1 for g0, g1 in gaps):
            vase(u, -0.2, RANGE_TOP + RAIL, colour, profile=FINIAL)


def column_pair(u, out, z0, z1, r, colour):
    for s in (-1, 1):
        kit.column(u + s * 0.95, out, z0, z1 - z0, r, colour, segments=10)


def hall_front(length, colour, shade):
    kit.box(-0.3, -0.05, 0.0, length + 0.3, 0.6, HALL_PEDESTAL, shade)
    kit.box(-1.6, -0.6, HALL_ENT[0], length + 1.6, 2.0, HALL_ENT[1], colour)
    kit.box(-2.0, -0.6, HALL_CORNICE[0], length + 2.0, 2.0, HALL_CORNICE[1], colour)
    lines = [HALL_PIER + (length - 2 * HALL_PIER) * k / HALL_BAYS for k in range(HALL_BAYS + 1)]
    for u in (HALL_PIER / 2, length - HALL_PIER / 2):
        kit.relief(u - HALL_PIER / 2, u + HALL_PIER / 2, HALL_PEDESTAL, HALL_ENT[0], 0.6, colour)
        kit.relief(u - HALL_PIER / 2, u + HALL_PIER / 2, HALL_ENT[1], HALL_CORNICE[0], 0.6, colour)
    for u in lines[1:-1]:
        kit.box(u - 2.0, -0.05, 0.0, u + 2.0, 2.0, HALL_PEDESTAL, colour)
        column_pair(u, 1.1, HALL_PEDESTAL, HALL_ENT[0], 0.62, colour)
        kit.box(u - 1.9, -0.05, HALL_ENT[1], u + 1.9, 1.5, HALL_ENT[1] + 1.4, colour)
        column_pair(u, 0.9, HALL_ENT[1] + 1.4, HALL_CORNICE[0], 0.52, colour)
    for k in range(HALL_BAYS):
        u = (lines[k] + lines[k + 1]) / 2
        kit.prism([(u - 2.6, 25.4), (u + 2.6, 25.4), (u + 2.6, 25.8), (u, 27.4), (u - 2.6, 25.8)], -0.05, 0.6, colour,
                  axis="y")
        kit.relief(u - 2.4, u + 2.4, 18.4, 19.0, 0.5, colour, bottom=True)
    rail(length, HALL_TOP, 0.4, colour, shade, height=1.5, extend=1.0)
    for u in [0.0, length] + lines[1:-1]:
        u = min(max(u, 0.8), length - 0.8)
        kit.box(u - 0.8, -0.5, HALL_TOP, u + 0.8, 1.1, HALL_TOP + 2.0, colour)
        vase(u, 0.3, HALL_TOP + 2.0, colour, scale=1.4)


def hall_face(name, a, b, colour, shade, top):
    length = math.dist(a, b)
    hidden = party(a, b, name)
    if hidden >= top:
        return
    if hidden < 1.0:
        kit.box(-0.3, -0.05, 0.0, length + 0.3, 0.45, HALL_PEDESTAL, shade)
    if hidden < HALL_ENT[1]:
        kit.box(-1.2, -0.6, HALL_ENT[0], length + 1.2, 1.2, HALL_ENT[1], colour)
    kit.box(-1.8, -0.6, top - 1.8, length + 1.8, 1.8, top, colour)
    rail(length, top, 0.3, colour, shade, height=1.5, extend=0.9)
    _, lines = bays(length, 7.3 if name == "hall" else 5.4)
    for u in lines if hidden < top - 4.0 else []:
        u = min(max(u, 0.7), length - 0.7)
        kit.relief(u - 0.7, u + 0.7, max(hidden, HALL_PEDESTAL), top - 1.8, 0.45, colour)
    for u in (0.0, length):
        u = min(max(u, 0.8), length - 0.8)
        kit.box(u - 0.8, -0.5, top, u + 0.8, 1.1, top + 2.0, colour)
        vase(u, 0.3, top + 2.0, colour, scale=1.4)


def fronts():
    for name, plan, colour, shade, top in BLOCKS:
        for a, b in edges(plan):
            with kit.side(a, b) as length:
                if name == "hall" and facing(a, b) == "water":
                    hall_front(length, colour, shade)
                elif name in ("hall", "plain"):
                    hall_face(name, a, b, colour, shade, top)
                else:
                    range_face(name, a, b, colour, shade)
        if name not in ("hall", "plain"):
            range_bands(name, plan, colour, shade)


def loggias():
    for x, y in LOGGIAS:
        back = y - 3.2
        kit.box(x - LOGGIA_HALF, back, STRING[0], x + LOGGIA_HALF, y, STRING[1] + 0.3, STONE)
        for k in range(3):
            u = x - LOGGIA_HALF + LOGGIA_HALF * 2 * (k + 0.5) / 3
            kit.box(u - 1.1, back - 0.05, 2.4, u + 1.1, back + 0.05, 7.4, GLASS)
            kit.box(u - 1.1, back - 0.05, 10.4, u + 1.1, back + 0.05, 15.0, GLASS)
        for k in range(4):
            u = x - LOGGIA_HALF + 0.9 + (2 * LOGGIA_HALF - 1.8) * k / 3
            kit.column(u, y - 0.6, PLINTH, STRING[0] - PLINTH, 0.45, STONE)
            kit.column(u, y - 0.6, STRING[1] + 0.3, CORNICE[0] - STRING[1] - 0.3, 0.42, STONE)
        kit.pediment(x - LOGGIA_HALF - 1.0, x + LOGGIA_HALF + 1.0, y - 3.0, y + 0.6, RANGE_TOP, 3.6, STONE, ROOF, SHADE)


def stair():
    x0, x1, y1 = STAIR
    for k, z in enumerate((0.9, 1.8, STAIR_TOP)):
        kit.box(x0 + 1.2 * k, HALL_FRONT, z - 0.9 if k else 0.0, x1 - 1.2 * k, y1 - 2.0 * k, z, HALL_SHADE if k == 2 else HALL_STONE)
    kit.prism(kit.trace(kit.Ellipse(4.7, 7.4, start=-90.0, end=90.0, x=HALL_AXIS, y=3.4), step=1.5), 0.0, 0.6, HALL_STONE)
    kit.box(HALL_AXIS - 2.2, 0.0, 0.0, HALL_AXIS + 2.2, 4.6, STAIR_TOP + 1.2, HALL_STONE)
    vase(HALL_AXIS, 2.3, STAIR_TOP + 1.2, HALL_STONE, scale=1.2)


def hall_roof():
    x0, x1, y0, y1 = HALL_X[0] + 1.2, HALL_X[1] - 1.2, -56.0 + 1.2, HALL_FRONT - 1.2
    rings = []
    for z, inset in ((HALL_TOP, 0.0), (HALL_TOP + 3.4, 7.0), (HALL_TOP + 6.2, 15.0), (HALL_APEX, 21.0)):
        rings.append((z, rect(x0 + inset, y0 + inset, x1 - inset, y1 - inset)))
    kit.loft(rings, ROOF, cap=ROOF, smooth=False)
    cx, cy = HALL_AXIS, (y0 + y1) / 2
    kit.cylinder(0.25, HALL_APEX, HALL_APEX + 7.0, ROOF, cx, cy, segments=6)


def range_roofs():
    kit.hip(15.6, 107.3, -37.6, -3.4, RANGE_TOP, 3.2, ROOF)
    kit.hip(-172.7, -78.0, -41.0, -2.5, RANGE_TOP, 3.2, ROOF)
    kit.hip(-177.5, -137.6, -137.6, -42.0, RANGE_TOP, 3.2, ROOF)
    kit.hip(-76.4, -64.3, -42.7, -7.9, RANGE_TOP, 2.6, ROOF)
    kit.prism(kit.offset(PLAIN, -1.0), PLAIN_TOP, PLAIN_TOP + 0.5, ROOF)


def crystal_dome():
    x, y, r = 45.0, -21.0, 9.0
    kit.cylinder(r + 0.4, RANGE_TOP, RANGE_TOP + 2.2, STONE, x, y, segments=32)
    kit.dome(r, RANGE_TOP + 2.2, 5.6, CRYSTAL, x, y, segments=32, steps=8)
    kit.cylinder(1.0, RANGE_TOP + 7.6, RANGE_TOP + 9.0, STONE, x, y, segments=12)


def gate(x, half, height):
    y = fence_y(x)
    for s in (-1, 1):
        px = x + s * (half - 0.9)
        kit.box(px - 0.9, y - 1.0, 0.0, px + 0.9, y + 1.0, height - 1.6, STONE)
        for dx in (-0.45, 0.45):
            kit.column(px + dx, y + 1.25, 1.2, height - 3.4, 0.28, STONE, segments=8)
        kit.box(px - 1.1, y - 1.2, height - 1.6, px + 1.1, y + 1.6, height - 0.9, STONE)
        vase(px, y, height - 0.9, STONE, scale=0.9)
    inner = half - 1.8
    kit.box(x - inner, y - 0.6, height - 3.2, x + inner, y + 0.6, height - 1.6, STONE)
    crest = kit.segmental(x - inner, x + inner, height - 1.6, 1.8, steps=8)
    kit.prism(crest, y - 0.5, y + 0.5, STONE, axis="y")
    kit.box(x - inner, y - 0.15, 0.0, x + inner, y + 0.15, height - 3.2, SHADE)


def quay():
    (x0, y0), (x1, y1) = FENCE
    kit.prism([(x0, y0 - 0.8), (x1, y1 - 0.8), (x1, y1 + QUAY), (x0, y0 + QUAY)], 0.0, 0.3, STONE)
    gaps = [(gx - half, gx + half) for gx, half, _ in GATES]
    for a, b in kit.spans(x0, x1, gaps):
        kit.prism([(a, fence_y(a) - 0.35), (b, fence_y(b) - 0.35), (b, fence_y(b) + 0.35), (a, fence_y(a) + 0.35)],
                  0.0, 0.9, STONE)
        n = max(1, round((b - a) / PIER))
        for k in range(n + 1):
            u = a + (b - a) * k / n
            y = fence_y(u)
            kit.box(u - 0.6, y - 0.6, 0.0, u + 0.6, y + 0.6, 4.6, STONE)
            kit.box(u - 0.75, y - 0.75, 4.6, u + 0.75, y + 0.75, 5.0, STONE)
            kit.needle(u, y, 5.0, 6.6, 0.55, STONE, sides=4)
            if k == n:
                break
            v = a + (b - a) * (k + 1) / n
            for j in range(1, 3):
                t = u + (v - u) * j / 3
                kit.box(t - 0.13, fence_y(t) - 0.13, 0.9, t + 0.13, fence_y(t) + 0.13, 3.3, STONE)
            mid = (u + v) / 2
            ends = [(u + 0.6, 3.0), (mid, 3.8), (v - 0.6, 3.0)]
            for (p, zp), (q, zq) in zip(ends, ends[1:]):
                kit.bar((p, fence_y(p), zp), (q, fence_y(q), zq), 0.16, STONE, sides=4)
            kit.bar((u + 0.6, fence_y(u + 0.6), 1.7), (v - 0.6, fence_y(v - 0.6), 1.7), 0.14, STONE, sides=4)
    for gx, half, height in GATES:
        gate(gx, half, height)


kit.carve(body, cuts)
fronts()
loggias()
stair()
hall_roof()
range_roofs()
crystal_dome()
quay()

kit.finish("dolmabahce_palace")
