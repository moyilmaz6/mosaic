import math

import kit

BASE = 25.0
CY = 75.5
R_PODIUM = 107.2
R_COLUMNS = 110.0
R_WALL = 115.0
BACK = -45.0
END = 34.2
STYLOBATE = 35.0
COLUMN_TOP = 49.5
FRIEZE_TOP = 53.5
CORNICE_TOP = 54.6
ATTIC_TOP = 60.0
COLUMN_R = 1.0

PROP_X0, PROP_X1 = END, 57.2
PROP_Y0, PROP_Y1 = -46.6, -23.0
PROP_ATTIC = 63.5
PORCH_X0, PORCH_X1, PORCH_Y = 36.3, 54.7, -15.0

RECESS = 1.2
PARAPET = 1.2

HORSE = [
    (-1.45, 0.0),
    (-0.65, 0.0),
    (-0.6, 1.7),
    (1.25, 1.7),
    (1.3, 0.0),
    (2.1, 0.0),
    (2.15, 2.2),
    (2.7, 3.3),
    (3.4, 3.6),
    (3.5, 4.2),
    (2.9, 4.75),
    (2.2, 4.4),
    (1.5, 3.3),
    (-1.3, 3.2),
    (-1.75, 2.7),
    (-1.5, 1.6),
]


def arc(r, x0, x1, n=24):
    a0, a1 = math.asin(x0 / r), math.asin(x1 / r)
    return [(r * math.sin(a0 + (a1 - a0) * i / n), CY - r * math.cos(a0 + (a1 - a0) * i / n)) for i in range(n + 1)]


def crescent(r, z0, z1, colour, back=BACK):
    kit.prism(arc(r, END, -END) + [(-END, back), (END, back)], z0, z1, colour, smooth=True)


def bow(r):
    half = math.degrees(math.asin(END / r))
    return kit.Arc(r, 180 - half, 180 + half, 0.0, CY, inward=True)


def steps(x0, x1, y_high, y_low, z_high, z_low, count, colour, base=0.0):
    rise = (z_high - z_low) / (count - 1)
    run = (y_low - y_high) / count
    points = [(y_high, base), (y_high, z_high)]
    for k in range(count):
        y, z = y_high + (k + 1) * run, z_high - k * rise
        points.append((y, z))
        if k < count - 1:
            points.append((y, z - rise))
    points.append((y_low, base))
    kit.prism(points, x0, x1, colour, axis="x")


def horse(x, y, z, scale, width, colour):
    kit.prism([(y + p * scale, z + q * scale) for p, q in HORSE], x - width / 2, x + width / 2, colour, axis="x")


def inset(points, depths):
    n = len(points)
    lines = []
    for i in range(n):
        (ax, ay), (bx, by) = points[i], points[(i + 1) % n]
        length = math.hypot(bx - ax, by - ay)
        nx, ny = -(by - ay) / length, (bx - ax) / length
        d = depths.get(i, 0.0)
        lines.append(((ax - nx * d, ay - ny * d), ((bx - ax) / length, (by - ay) / length)))
    out = []
    for i in range(n):
        (p, u), (q, v) = lines[i - 1], lines[i]
        cross = u[0] * v[1] - u[1] * v[0]
        if abs(cross) < 1e-6:
            out.append(q)
            continue
        t = ((q[0] - p[0]) * v[1] - (q[1] - p[1]) * v[0]) / cross
        out.append((p[0] + u[0] * t, p[1] + u[1] * t))
    return out


# A block on a clockwise outline whose listed edges carry rows of recessed panels: {edge: count}, rows of (z0, z1, sill, head).
def panelled(points, z0, z1, edges, rows, width, colour="marble", shade="marble_shade", depth=0.8):
    kit.prism(inset(points, {i: RECESS for i in edges}), z0, z1, colour)
    for i, count in edges.items():
        line = kit.Line(points[i], points[(i + 1) % len(points)])
        for r0, r1, sill, head in rows:
            kit.openings(line, count, r0, r1, width, sill, head, colour, shade, depth=depth, back=RECESS - depth)


def parapet(points, z, closed=False):
    pairs = zip(points, points[1:] + points[:1] if closed else points[1:])
    for a, b in pairs:
        kit.wall(kit.Line(a, b), z, z + PARAPET, 0.8, "marble")


# Clockwise, so every edge faces outward on its left; the rear edges sit 0.3 m inside the neighbours' walls.
MAIN = [
    (-33.5, 3.9),
    (33.5, 3.9),
    (33.5, 9.0),
    (57.0, 9.0),
    (57.0, 3.8),
    (63.6, 3.8),
    (63.6, -22.8),
    (75.9, -22.9),
    (76.2, -46.1),
    (73.7, -46.2),
    (73.8, -73.9),
    (63.8, -73.8),
    (63.8, -75.9),
    (37.4, -74.8),
    (38.9, -54.1),
    (15.9, -54.1),
    (-2.1, -53.6),
    (-41.7, -51.9),
    (-42.3, -58.1),
    (-48.0, -56.8),
    (-48.2, -63.4),
    (-68.9, -59.6),
    (-69.2, -19.3),
    (-63.6, -19.2),
    (-63.6, 3.8),
    (-57.0, 3.8),
    (-57.0, 9.0),
    (-33.5, 9.0),
]
panelled(
    MAIN,
    0.0,
    BASE,
    {4: 2, 5: 6, 7: 5, 9: 6, 10: 2, 20: 4, 21: 8, 23: 5, 24: 2},
    [(0.0, 11.0, 4.5, 9.0), (11.0, BASE, 14.0, 19.5)],
    2.0,
)
parapet(MAIN, BASE, closed=True)

crescent(R_PODIUM, BASE, STYLOBATE, "marble")
parapet(arc(R_PODIUM, -END, END, 12), STYLOBATE)
crescent(R_WALL, STYLOBATE, COLUMN_TOP, "marble_shade", back=BACK + RECESS)
half = math.degrees(math.asin(31.6 / R_COLUMNS))
colonnade_path = kit.Arc(R_COLUMNS, 180 - half, 180 + half, 0.0, CY, inward=True)
kit.colonnade(colonnade_path, 16, STYLOBATE, COLUMN_TOP - STYLOBATE, COLUMN_R, "marble", segments=12)
crescent(R_COLUMNS - 1.4, COLUMN_TOP, FRIEZE_TOP, "marble", back=BACK + RECESS)
crescent(R_COLUMNS - 2.2, FRIEZE_TOP, CORNICE_TOP, "marble", back=BACK + RECESS)
crescent(R_COLUMNS - 1.2 + RECESS, CORNICE_TOP, ATTIC_TOP, "marble", back=BACK + RECESS)
kit.openings(bow(R_COLUMNS - 1.2), 16, CORNICE_TOP, ATTIC_TOP, 2.6, 55.6, 59.0, "marble", "marble_shade", depth=0.8, back=0.4)
kit.openings(kit.Line((END, BACK), (-END, BACK)), 16, STYLOBATE, ATTIC_TOP, 1.6, 42.0, 46.0, "marble", "marble_shade", depth=0.8, back=0.4)

for mirror in (False, True):
    with kit.frame(mirror=mirror):
        kit.box(PROP_X0, PROP_Y0, BASE, PROP_X1, PROP_Y1, STYLOBATE, "marble")
        kit.prism(
            [(PROP_X0, PROP_Y0 + 2.5), (PROP_X1 - 2.5, PROP_Y0 + 2.5), (PROP_X1 - 2.5, PROP_Y1), (PROP_X0, PROP_Y1)],
            STYLOBATE,
            COLUMN_TOP,
            "marble_shade",
            edges=["marble_shade", "marble_shade", "void", "marble_shade"],
        )
        kit.box(PROP_X1 - 6.0, PROP_Y0, STYLOBATE, PROP_X1, PROP_Y0 + 6.0, COLUMN_TOP, "marble")
        kit.box(PROP_X1 - 3.0, PROP_Y1 - 3.0, STYLOBATE, PROP_X1, PROP_Y1, COLUMN_TOP, "marble")
        kit.box(PROP_X0, PROP_Y0, STYLOBATE, PROP_X0 + 4.0, PROP_Y0 + 2.5, COLUMN_TOP, "marble")
        side = (PROP_Y0 + 6.0, PROP_Y1 - 3.0)
        for k in range(4):
            y = side[0] + (side[1] - side[0]) * (k + 0.5) / 4
            kit.column(PROP_X1 - 1.25, y, STYLOBATE, COLUMN_TOP - STYLOBATE, 0.95, "marble", segments=12)
        rear = (PROP_X0 + 4.0, PROP_X1 - 6.0)
        for k in range(4):
            x = rear[0] + (rear[1] - rear[0]) * (k + 0.5) / 4
            kit.column(x, PROP_Y0 + 1.25, STYLOBATE, COLUMN_TOP - STYLOBATE, 0.95, "marble", segments=12)
        kit.box(PROP_X0 - 0.4, PROP_Y0 - 0.4, COLUMN_TOP, PROP_X1 + 0.4, PROP_Y1 + 0.4, FRIEZE_TOP, "marble")
        kit.box(PROP_X0 - 1.0, PROP_Y0 - 1.0, FRIEZE_TOP, PROP_X1 + 1.0, PROP_Y1 + 1.0, CORNICE_TOP, "marble")
        footprint = [(PROP_X0, PROP_Y1), (PROP_X1, PROP_Y1), (PROP_X1, PROP_Y0), (PROP_X0, PROP_Y0)]
        panelled(footprint, CORNICE_TOP, PROP_ATTIC, {1: 3, 2: 3}, [(CORNICE_TOP, PROP_ATTIC, 56.2, 62.0)], 3.6, depth=0.7)
        kit.box(PROP_X0 - 0.6, PROP_Y0 - 0.6, PROP_ATTIC, PROP_X1 + 0.6, PROP_Y1 + 0.6, PROP_ATTIC + 1.0, "marble")
        kit.stepped(footprint, PROP_ATTIC + 1.0, [(2.0, 1.5), (1.8, 2.5), (1.7, 2.2)], "marble")

        cx, cy = (PROP_X0 + PROP_X1) / 2, (PROP_Y0 + PROP_Y1) / 2
        for dx in (-2.1, -0.7, 0.7, 2.1):
            horse(cx + dx, cy + 0.6, 70.0, 1.15, 1.0, "bronze")
        kit.box(cx - 1.6, cy - 4.0, 70.0, cx + 1.6, cy - 1.6, 73.0, "bronze")
        kit.box(cx - 0.6, cy - 3.5, 73.0, cx + 0.6, cy - 2.4, 78.0, "bronze")
        kit.box(cx - 0.5, cy - 3.4, 78.0, cx + 0.5, cy - 2.5, 79.0, "bronze")
        for s in (-1, 1):
            kit.prism(
                [(cx + s * 0.4, 75.8), (cx + s * 2.8, 79.0), (cx + s * 2.1, 80.2), (cx + s * 0.3, 77.6)],
                cy - 4.0,
                cy - 3.0,
                "bronze",
                axis="y",
            )

        kit.box(PORCH_X0, PROP_Y1, BASE, PORCH_X1, PORCH_Y, STYLOBATE, "marble")
        kit.box(PORCH_X0, PORCH_Y, BASE, PORCH_X1, -6.6, 30.0, "marble")
        steps(PORCH_X0 + 2.0, PORCH_X1 - 2.0, PORCH_Y, PORCH_Y + 5.0, STYLOBATE - 1.0, 31.0, 4, "marble", base=30.0)
        kit.box(PORCH_X0, PROP_Y1, STYLOBATE, PORCH_X0 + 2.0, PORCH_Y, COLUMN_TOP, "marble")
        kit.box(PORCH_X1 - 2.0, PROP_Y1, STYLOBATE, PORCH_X1, PORCH_Y, COLUMN_TOP, "marble")
        mid = (PORCH_X0 + PORCH_X1) / 2
        for x in (mid - 3.2, mid + 3.2):
            for y in (PORCH_Y - 1.3, PORCH_Y - 5.6):
                kit.column(x, y, STYLOBATE, COLUMN_TOP - STYLOBATE, 0.95, "marble", segments=12)
        kit.box(PORCH_X0, PROP_Y1, COLUMN_TOP, PORCH_X1, PORCH_Y, FRIEZE_TOP, "marble")
        kit.box(PORCH_X0 - 0.5, PROP_Y1, FRIEZE_TOP, PORCH_X1 + 0.5, PORCH_Y + 0.5, CORNICE_TOP, "marble")
        kit.pediment(PORCH_X0 - 0.5, PORCH_X1 + 0.5, PROP_Y1, PORCH_Y + 0.5, CORNICE_TOP, 4.4, "marble", "marble", "marble_shade")
        parapet([(PORCH_X0, -6.6), (PORCH_X1, -6.6)], 30.0)

        for x, y in ((38.3, -7.6), (53.0, -7.6)):
            kit.box(x - 1.2, y - 1.2, 30.0, x + 1.2, y + 1.2, 35.0, "marble")
            kit.column(x, y, 35.0, 9.5, 0.6, "marble", segments=10)
            kit.box(x - 0.7, y - 0.6, 44.5, x + 0.7, y + 0.6, 47.5, "gilt")

        kit.box(33.5, 9.0 - 0.3, 0.0, 57.2, 18.5, 16.0, "marble")
        parapet([(33.5, 18.5), (57.2, 18.5), (57.2, 8.7)], 16.0)
        steps(33.5, 57.2, 18.5, 28.5, 14.0, 9.0, 6, "marble")
        kit.box(37.2, 28.5, 0.0, 57.2, 46.7, 8.0, "marble")
        parapet([(37.2, 46.7), (57.2, 46.7), (57.2, 28.5)], 8.0)
        steps(17.2, 33.5, 3.9 - 0.3, 20.2, 18.0, 7.0, 12, "marble")
        for x, group in ((38.4, "bronze"), (54.0, "marble")):
            kit.box(x - 1.3, 44.1, 8.0, x + 1.3, 46.7, 12.0, "marble")
            kit.box(x - 1.6, 44.4, 12.0, x + 1.6, 46.4, 15.0, group)
            kit.box(x - 0.9, 44.8, 15.0, x + 0.9, 46.0, 18.0, group)

terrace_half = [
    (0.0, 55.2),
    (19.1, 55.2),
    (22.3, 54.9),
    (25.0, 54.2),
    (27.8, 52.9),
    (30.4, 50.8),
    (32.4, 48.6),
    (33.8, 46.7),
    (37.2, 46.7),
    (37.2, 20.2),
    (17.2, 20.2),
]
altar_r = (17.2**2 + 6.2**2) / (2 * 6.2)
altar_front = [
    (altar_r * math.sin(a), 29.6 - altar_r + altar_r * math.cos(a))
    for a in (math.asin(17.2 / altar_r) * (1 - i / 8) for i in range(9))
]
terrace = terrace_half + altar_front
terrace += [(-x, y) for x, y in reversed(terrace[1:-1])]
kit.prism(terrace, 0.0, 6.0, "marble")
for mirror in (False, True):
    with kit.frame(mirror=mirror):
        parapet(terrace_half[1:9], 6.0)
        parapet([(x, y) for x, y in reversed(altar_front)], 20.0)
steps(-19.1, 19.1, 55.2, 85.7, 5.0, 1.0, 5, "marble")

niche = 2.6
altar_half = [(17.2, 3.6)] + altar_front
altar = altar_half + [(-x, y) for x, y in reversed(altar_half[:-1])]
kit.prism(altar, 0.0, 8.0, "marble")
kit.prism(altar, 17.0, 20.0, "marble")
notch = [p for p in altar_half if p[0] > niche]
notch += [(niche, 29.6 - altar_r + math.sqrt(altar_r**2 - niche**2)), (niche, 27.6), (0.0, 27.6)]
notched = notch + [(-x, y) for x, y in reversed(notch[:-1])]
colours = ["marble"] * len(notched)
for i, (a, b) in enumerate(zip(notched, notched[1:] + notched[:1])):
    if abs(a[1] - 27.6) < 1e-6 and abs(b[1] - 27.6) < 1e-6:
        colours[i] = "gilt"
    elif abs(abs(a[0]) - niche) < 1e-6 and abs(abs(b[0]) - niche) < 1e-6:
        colours[i] = "marble_shade"
kit.prism(notched, 8.0, 17.0, "marble", edges=colours)

kit.box(-4.0, 7.0, 20.0, 4.0, 22.0, 25.0, "marble")
kit.box(-3.0, 8.0, 25.0, 3.0, 21.0, 31.0, "marble")
kit.box(-3.4, 7.6, 31.0, 3.4, 21.4, 32.2, "marble")
kit.box(-2.0, 9.0, 32.2, 2.0, 20.0, 33.5, "marble")
horse(0.0, 14.0, 33.5, 1.75, 2.4, "bronze")
kit.box(-0.9, 14.2, 39.0, 0.9, 16.0, 42.0, "bronze")
kit.box(-0.55, 14.6, 42.0, 0.55, 15.7, 43.2, "bronze")

kit.finish("vittoriano")
