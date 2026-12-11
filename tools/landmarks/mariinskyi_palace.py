import math

import kit

AQUA, SHADE, CREAM, WHITE, ROOF, VOID, DARK = "aqua_deep", "aqua_deep_shade", "honey", "marble", "granite", "void", "bronze_dark"

YC = -3.2
SKIN = 0.15
GROUND = 3.6
FRIEZE, CORNICE, TOP = 8.7, 9.3, 9.7
RAIL = 1.1
ATTIC, CORNER_ATTIC = 12.6, 13.5
WING_TOP, LINK_TOP, PLINTH = 6.2, 4.6, 1.0
TERRACE = 3.8
BAY, WING_BAY = 3.16, 3.6

COURT_X, CENTRE_X, CORNER_X, GARDEN_X, END_X = -15.0, -12.4, -5.3, -33.8, -40.0
SALON_X, ARCADE_X = -42.5, -45.7
SALON_Y = (-14.1, 7.7)
CENTRE_Y = (-9.6, 3.2)
CORNERS = [(-35.2, -25.4), (19.0, 28.8)]
COURT = [(-15.0, -41.0), (62.0, -41.0), (62.0, 38.0), (-15.0, 38.0)]


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def area(points):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1])) / 2


# Plan points walked clockwise, so each edge a to b has the outside on its left (kit.side's frame).
def clockwise(points):
    return list(points) if area(points) < 0 else list(points)[::-1]


MAIN = [(COURT_X, -25.4), (CORNER_X, -25.4), (CORNER_X, -35.2), (-8.0, -35.2), (-13.5, -35.2), (-28.9, -35.2),
        (-38.3, -35.2), (END_X, -35.2), (END_X, -27.0), (GARDEN_X, -27.0), (GARDEN_X, SALON_Y[0]),
        (GARDEN_X, SALON_Y[1]), (GARDEN_X, 20.6), (END_X, 20.6), (END_X, 28.8), (-32.0, 28.8), (-17.0, 28.8),
        (-10.2, 28.8), (CORNER_X, 28.8), (CORNER_X, 19.0), (COURT_X, 19.0), (COURT_X, CENTRE_Y[1]),
        (CENTRE_X, CENTRE_Y[1]), (CENTRE_X, CENTRE_Y[0]), (COURT_X, CENTRE_Y[0])]
SALON = rect(SALON_X, SALON_Y[0], GARDEN_X, SALON_Y[1])
ARCADE = rect(ARCADE_X, SALON_Y[0], SALON_X, SALON_Y[1])
CENTRE = rect(SALON_X, CENTRE_Y[0], CENTRE_X, CENTRE_Y[1])
CORNER_ATTICS = [rect(-14.6, y0 + 0.6, -5.7, y1 - 0.6) for y0, y1 in CORNERS]
ANNEX = rect(-38.3, -62.3, -28.9, -35.2)
WEST = [(-42.0, 28.8), (-32.0, 28.8), (-32.0, 45.0), (-32.0, 55.2), (-42.0, 55.2)]
NORTH = [(-32.0, 45.0), (-10.1, 45.0), (2.3, 45.0), (7.6, 45.0), (7.6, 56.6), (-32.0, 56.6)]
SW_LINK = [(-13.5, -35.2), (-8.0, -35.2), (-7.5, -38.3), (-5.6, -40.6), (-3.0, -41.4), (0.2, -41.4), (0.2, -46.2),
           (-5.1, -46.2), (-9.9, -43.7), (-13.4, -38.4)]
NE_LINK = [(-10.2, 28.8), (-10.2, 34.5), (-8.3, 37.9), (-5.0, 39.7), (2.3, 40.1), (2.3, 45.0), (-10.1, 45.0),
           (-10.1, 41.7), (-13.0, 39.9), (-15.3, 36.6), (-17.0, 32.8), (-17.0, 28.8)]
SW_WING = [(0.2, -51.6), (36.2, -51.6), (41.8, -51.6), (41.8, -41.4), (0.2, -41.4)]
SW_PAVILION = [(36.2, -80.2), (44.9, -80.2), (44.9, -50.7), (41.8, -50.7), (41.8, -51.6), (36.2, -51.6)]
NE_WING = rect(2.3, 38.3, 42.4, 49.4)
NE_BACK = rect(7.6, 45.0, 31.0, 51.8)
NE_PAVILION = rect(30.6, 49.4, 45.0, 79.4)

# (name, plan, z0, top, kind)
BLOCKS = [
    ("main", MAIN, 0.0, TOP, "two"),
    ("salon", SALON, 0.0, TOP, "salon"),
    ("arcade", ARCADE, 0.0, TERRACE, "arcade"),
    ("annex", ANNEX, 0.0, TOP, "two"),
    ("west", WEST, 0.0, TOP, "two"),
    ("north", NORTH, 0.0, TOP, "two"),
    ("sw_link", SW_LINK, 0.0, LINK_TOP, "link"),
    ("ne_link", NE_LINK, 0.0, LINK_TOP, "link"),
    ("sw_wing", SW_WING, 0.0, WING_TOP, "wing"),
    ("sw_pavilion", SW_PAVILION, 0.0, WING_TOP, "wing"),
    ("ne_wing", NE_WING, 0.0, WING_TOP, "wing"),
    ("ne_back", NE_BACK, 0.0, WING_TOP, "wing"),
    ("ne_pavilion", NE_PAVILION, 0.0, WING_TOP, "wing"),
    ("centre", CENTRE, TOP, ATTIC, "attic"),
    ("sw_attic", CORNER_ATTICS[0], TOP, CORNER_ATTIC, "corner"),
    ("ne_attic", CORNER_ATTICS[1], TOP, CORNER_ATTIC, "corner"),
]

STAIRS = [((-41.3, SALON_Y[0]), -1.0), ((-41.3, SALON_Y[1]), 1.0)]
STAIR_R, STAIR_STEPS = 4.4, 12

FENCE = ((59.9, -82.3), (56.6, 50.2))
GATE_HALF = 3.6
PIER_PITCH = 13.0

CHIMNEYS = [(-19.0, y) for y in (-28.0, -17.5, -13.0, 6.6, 11.1, 21.6)]

VASE = [(0.3, 0.0), (0.2, 0.22), (0.42, 0.6), (0.38, 0.95), (0.16, 1.12), (0.26, 1.28), (0.0, 1.45)]


def inside(p, plan):
    x, y = p
    hit = False
    for (x0, y0), (x1, y1) in zip(plan, plan[1:] + plan[:1]):
        if (y0 > y) != (y1 > y) and x < x0 + (y - y0) * (x1 - x0) / (y1 - y0):
            hit = not hit
    return hit


def outward(a, b, d=0.6):
    (ax, ay), (bx, by) = a, b
    length = math.dist(a, b)
    return (ax + bx) / 2 - (by - ay) / length * d, (ay + by) / 2 + (bx - ax) / length * d


# The height up to which other ground blocks stand against the face a to b, sampled just outside its middle.
def cover(a, b, own):
    p = outward(a, b)
    return max([top for name, plan, z0, top, _ in BLOCKS if name != own and z0 == 0.0 and inside(p, plan)] + [0.0])


def edges(plan):
    pts = clockwise(plan)
    return list(zip(pts, pts[1:] + pts[:1]))


def facing(a, b):
    n = (-(b[1] - a[1]), b[0] - a[0])
    if abs(n[0]) >= abs(n[1]):
        return "court" if n[0] > 0 else "garden"
    return "side"


def near(a, b, x0, y0, y1):
    return abs(a[0] - x0) < 0.2 and abs(b[0] - x0) < 0.2 and abs(min(a[1], b[1]) - y0) < 0.2 and abs(max(a[1], b[1]) - y1) < 0.2


def seg(width, sill, spring, rise, u):
    b = width / 2
    return [(u - b, sill), (u + b, sill)] + kit.segmental(u + b, u - b, spring, rise, steps=4)


def arched(width, sill, crown, u, steps=4):
    return kit.opening(width, sill, crown - width / 2, crown, u=u, steps=steps)


def oval(u, z, a, b, steps=16):
    return [(u + a * math.sin(2 * math.pi * k / steps), z + b * math.cos(2 * math.pi * k / steps)) for k in range(steps)]


def bays(length, pitch):
    n = max(1, round(length / pitch))
    return [length * (k + 0.5) / n for k in range(n)], [length * k / n for k in range(n + 1)]


def upper(u):
    return seg(1.4, 4.4, 7.1, 0.35, u)


def ground(u):
    return seg(1.2, 0.9, 2.4, 0.25, u)


# The openings of one face: (outline, depth, reveal, back, dress) where dress names the trim it takes.
def windows(name, kind, a, b):
    length = math.dist(a, b)
    hidden = cover(a, b, name)
    side = facing(a, b)
    ops = []
    if kind in ("two", "salon"):
        if hidden >= TOP or length < 2.4:
            return ops
        if kind == "two" and any(near(a, b, CORNER_X, y0, y1) for y0, y1 in CORNERS):
            ops.append((arched(2.2, 4.7, 8.4, length / 2), 0.6, SHADE, VOID, "grand"))
            ops.append((arched(1.5, 0.0, 2.9, length / 2), 0.6, CREAM, VOID, None))
            return ops
        if kind == "two" and near(a, b, CENTRE_X, *CENTRE_Y):
            mid = length / 2
            ops.append((arched(2.4, 4.7, 8.6, mid), 0.6, SHADE, VOID, "grand"))
            ops.append((arched(1.7, 0.0, 3.1, mid), 0.7, CREAM, VOID, None))
            for u in (mid - 3.5, mid + 3.5):
                ops.append((upper(u), 0.5, SHADE, VOID, "upper"))
                ops.append((ground(u), 0.5, CREAM, VOID, None))
            return ops
        if kind == "salon" and side == "garden":
            for u in bays(length, 4.36)[0]:
                ops.append((arched(2.0, 4.6, 8.3, u), 0.6, SHADE, VOID, "grand"))
            return ops
        centres, _ = bays(length, BAY)
        trimmed = name in ("main", "salon") and (side != "side" or length < 15.0)
        for u in centres:
            if hidden < 4.0:
                ops.append((upper(u), 0.5, SHADE, VOID, "upper" if trimmed else "plain"))
            if hidden < 0.5 and kind == "two":
                ops.append((ground(u), 0.5, CREAM, VOID, None))
    elif kind == "arcade" and side == "garden":
        for u in bays(length, 4.36)[0][1:-1]:
            ops.append((arched(2.8, 0.0, 3.3, u), 2.2, CREAM, VOID, None))
    elif kind == "wing" and hidden < 1.0 and length > 2.8:
        dress = "wing" if side == "court" or inside(outward(a, b), COURT) else None
        for u in bays(length, WING_BAY)[0]:
            ops.append((arched(1.6, 1.3, 5.0, u, steps=2), 0.5, SHADE, VOID, dress))
    elif kind == "link" and hidden < 1.0 and length > 2.9:
        ops.append((arched(1.3, 0.9, 3.4, length / 2), 0.5, CREAM, VOID, None))
    elif kind == "attic" and side != "side":
        for u in (2.3, length - 2.3):
            ops.append((oval(u, 11.1, 0.55, 0.75), 0.4, SHADE, VOID, "oval"))
    elif kind == "corner" and side != "garden":
        ops.append((oval(length / 2, 11.3, 0.7, 0.95), 0.4, SHADE, VOID, "oval"))
    return ops


def body():
    for name, plan, z0, top, kind in BLOCKS:
        wall = CREAM if kind in ("link", "arcade") else AQUA
        kit.prism(plan, z0, top, wall, cap=CREAM if kind == "arcade" else ROOF)
        if kind in ("two", "salon"):
            kit.prism(kit.offset(plan, SKIN), 0.0, GROUND, CREAM, cap=CREAM)
        elif kind == "wing":
            kit.prism(kit.offset(plan, SKIN), 0.0, PLINTH, CREAM, cap=CREAM)


def cuts():
    for name, plan, _, _, kind in BLOCKS:
        for a, b in edges(plan):
            with kit.side(a, b):
                for outline, depth, reveal, back, _ in windows(name, kind, a, b):
                    kit.hole(outline, depth, reveal, back)


# Plan lines along the runs of a block's faces that `open_` keeps, each walked with the outside on its left.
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


def under_attic(a, b):
    (ax, ay), (bx, by) = a, b
    length = math.dist(a, b)
    p = ((ax + bx) / 2 + (by - ay) / length * 1.0, (ay + by) / 2 - (bx - ax) / length * 1.0)
    return any(inside(p, kit.offset(plan, 1.0)) for _, plan, _, _, kind in BLOCKS if kind in ("attic", "corner"))


def rail_line(line, z, out=0.1, height=RAIL):
    kit.strip(line, out - 0.5, out, z, z + 0.3, WHITE)
    kit.strip(line, out - 0.42, out - 0.18, z + 0.3, z + height - 0.25, WHITE)
    kit.strip(line, out - 0.55, out + 0.05, z + height - 0.25, z + height, WHITE)


# Inside a side frame: a balustrade from z along the face, its front `out` from it.
def rail(u0, u1, z, out, height=RAIL):
    kit.box(u0, out - 0.5, z, u1, out, z + 0.3, WHITE)
    kit.box(u0, out - 0.42, z + 0.3, u1, out - 0.18, z + height - 0.25, WHITE)
    kit.box(u0, out - 0.55, z + height - 0.25, u1, out + 0.05, z + height, WHITE)


def vase(x, y, z, scale=1.0, colour=WHITE):
    kit.lathe([(r * scale, z + h * scale) for r, h in VASE], colour, x, y, segments=6)


def pedestal(u, out, z, vase_scale=0.0, width=0.7, height=0.5):
    kit.box(u - width / 2, out - width / 2, z, u + width / 2, out + width / 2, z + RAIL + height - 0.5, WHITE)
    if vase_scale:
        vase(u, out, z + RAIL + height - 0.5, vase_scale)


def column(u, out, z0, z1, r=0.36):
    top = z1 - 0.8
    kit.box(u - 1.3 * r, out - 1.3 * r, z0, u + 1.3 * r, out + 1.3 * r, z0 + 0.6, CREAM)
    kit.cylinder(r, z0 + 0.6, top, CREAM, u, out, segments=10, top=0.88 * r)
    kit.lathe([(0.86 * r, top), (1.45 * r, top + 0.6)], DARK, u, out, segments=10)
    kit.box(u - 1.5 * r, out - 1.5 * r, top + 0.6, u + 1.5 * r, out + 1.5 * r, z1, CREAM)


def pair(u, out, z0, z1, gap=0.9, r=0.36):
    for s in (-0.5, 0.5):
        column(u + s * gap, out, z0, z1, r)


def balcony(u0, u1, z, depth):
    kit.box(u0, -0.05, z - 0.3, u1, depth, z, CREAM)
    rail(u0, u1, z, depth)
    kit.box(u0, 0.0, z + 0.3, u0 + 0.24, depth, z + RAIL - 0.25, WHITE)
    kit.box(u1 - 0.24, 0.0, z + 0.3, u1, depth, z + RAIL - 0.25, WHITE)
    kit.box(u0, 0.0, z, u0 + 0.5, depth, z + 0.3, WHITE)
    kit.box(u1 - 0.5, 0.0, z, u1, depth, z + 0.3, WHITE)
    kit.box(u0 - 0.05, -0.05, z + RAIL - 0.25, u0 + 0.55, depth + 0.05, z + RAIL, WHITE)
    kit.box(u1 - 0.55, -0.05, z + RAIL - 0.25, u1 + 0.05, depth + 0.05, z + RAIL, WHITE)


# Inside a side frame: kit.surround's band round an outline, without the back face the wall hides.
def trim(outline, band, proud, colour, back=-0.05):
    inner = [p for i, p in enumerate(outline) if math.dist(p, outline[i - 1]) > 1e-6]
    inner = inner if area(inner) > 0 else inner[::-1]
    outer = kit.offset(inner, band)
    with kit.welded():
        for i in range(len(inner)):
            j = (i + 1) % len(inner)
            kit.face([(p, proud, q) for p, q in (inner[i], outer[i], outer[j], inner[j])], (0, 1, 0), colour)
            away = ((outer[i][0] + outer[j][0] - inner[i][0] - inner[j][0]) / 2, 0.0, (outer[i][1] + outer[j][1] - inner[i][1] - inner[j][1]) / 2)
            for (pa, pb), sign in (((outer[i], outer[j]), 1.0), ((inner[i], inner[j]), -1.0)):
                rim = [(pa[0], back, pa[1]), (pb[0], back, pb[1]), (pb[0], proud, pb[1]), (pa[0], proud, pa[1])]
                kit.face(rim, tuple(sign * c for c in away), colour)


def trims(name, kind, a, b):
    length = math.dist(a, b)
    for outline, _, _, _, dress in windows(name, kind, a, b):
        if dress in ("upper", "grand", "wing"):
            trim(outline, 0.22, 0.16, CREAM)
        if dress in ("upper", "grand"):
            u = sum(p[0] for p in outline) / len(outline)
            head = max(p[1] for p in outline)
            kit.relief(u - 0.45, u + 0.45, head + 0.3, head + 0.95, 0.24, WHITE, bottom=True)
        if dress == "oval":
            trim(outline, 0.3, 0.2, WHITE)
    hidden = cover(a, b, name)
    if kind in ("two", "salon") and hidden < TOP and length > 1.0:
        for u0, u1 in ((0.0, min(0.9, length / 2)), (max(length - 0.9, length / 2), length)):
            kit.relief(u0, u1, max(hidden, 0.0), FRIEZE, 0.3, CREAM)


def bands():
    for name, plan, z0, top, kind in BLOCKS:
        def open_at(z):
            return lambda a, b: cover(a, b, name) < z

        if kind in ("two", "salon"):
            for line in runs(plan, open_at(GROUND + 0.2)):
                kit.strip(line, -0.05, SKIN + 0.2, GROUND - 0.25, GROUND + 0.2, CREAM)
            for line in runs(plan, open_at(TOP)):
                kit.strip(line, -0.05, 0.2, FRIEZE - 0.15, FRIEZE + 0.15, CREAM)
                kit.strip(line, -0.05, 0.6, CORNICE, TOP, CREAM)
            for line in runs(plan, lambda a, b: cover(a, b, name) < TOP and not under_attic(a, b)):
                rail_line(line, TOP)
        elif kind == "wing":
            for line in runs(plan, open_at(WING_TOP)):
                kit.strip(line, -0.05, 0.5, WING_TOP - 0.4, WING_TOP, CREAM)
                rail_line(line, WING_TOP)
        elif kind == "link":
            for line in runs(plan, open_at(LINK_TOP)):
                kit.strip(line, -0.05, 0.25, GROUND - 0.25, GROUND + 0.15, CREAM)
                kit.strip(line, -0.05, 0.5, LINK_TOP - 0.4, LINK_TOP, CREAM)
                rail_line(line, LINK_TOP)
        elif kind == "arcade":
            for line in runs(plan, open_at(TERRACE)):
                kit.strip(line, -0.05, 0.4, TERRACE - 0.35, TERRACE, CREAM)
                rail_line(line, TERRACE)
        elif kind in ("attic", "corner"):
            for line in runs(plan, lambda a, b: True):
                kit.strip(line, -0.05, 0.25, top - 0.9, top - 0.4, CREAM)
                kit.strip(line, -0.05, 0.55, top - 0.4, top, CREAM)


def fronts():
    for name, plan, _, _, kind in BLOCKS:
        for a, b in edges(plan):
            with kit.side(a, b) as length:
                trims(name, kind, a, b)
                if kind in ("two", "salon") and cover(a, b, name) < TOP and not under_attic(a, b):
                    show = name in ("main", "salon") and facing(a, b) != "side"
                    for u in bays(length, BAY)[1][1:-1]:
                        pedestal(u, 0.0, TOP, 0.55 if show else 0.0)


def corner_risalits():
    for y0, y1 in CORNERS:
        a, b = ((CORNER_X, y1), (CORNER_X, y0))
        with kit.side(a, b) as length:
            balcony(0.3, length - 0.3, GROUND + 0.3, 1.3)
            for u in (1.2, length - 1.2):
                pair(u, 0.6, GROUND + 0.3, FRIEZE)
            kit.box(-0.2, -0.05, FRIEZE, length + 0.2, 0.9, TOP, CREAM)
        x0, ya, x1, yb = -14.6, y0 + 0.6, -5.7, y1 - 0.6
        with kit.side((x1, yb), (x1, ya)) as length:
            kit.prism(kit.segmental(1.2, length - 1.2, CORNER_ATTIC - 0.4, 1.0), -0.3, 0.6, CREAM, axis="y")
            for u in (0.4, length - 0.4):
                kit.relief(u - 0.4, u + 0.4, TOP, CORNER_ATTIC - 0.9, 0.3, CREAM)
        attic_rail(rect(x0, ya, x1, yb), CORNER_ATTIC, 0.7)


def attic_rail(plan, z, scale, gaps=()):
    for a, b in edges(plan):
        with kit.side(a, b) as length:
            mine = [g for side_, g in gaps if near(a, b, *side_)]
            for u0, u1 in kit.spans(-0.3, length + 0.3, mine):
                rail(u0, u1, z, 0.15)
            pedestal(0.0, 0.0, z, scale, width=0.9, height=0.6)
            if not mine:
                pedestal(length / 2, 0.0, z, scale, width=0.9, height=0.6)


def centre_attic():
    court, garden = ((CENTRE_X, CENTRE_Y[1]), (CENTRE_X, CENTRE_Y[0])), ((SALON_X, CENTRE_Y[0]), (SALON_X, CENTRE_Y[1]))
    with kit.side(*court) as length:
        mid = length / 2
        balcony(mid - 2.3, mid + 2.3, GROUND + 0.3, 1.4)
        for u in (0.95, mid - 1.65, mid + 1.65, length - 0.95):
            pair(u, 0.55, GROUND + 0.3, FRIEZE)
        kit.box(-0.3, -0.05, FRIEZE, length + 0.3, 1.0, TOP, CREAM)
        kit.prism(kit.segmental(mid - 2.9, mid + 2.9, TOP - 0.3, 3.1), -0.3, 0.9, CREAM, axis="y")
        kit.prism(kit.segmental(mid - 2.2, mid + 2.2, TOP, 2.4), -0.3, 1.0, AQUA, axis="y")
        kit.prism([(mid - 3.1, ATTIC), (mid + 3.1, ATTIC), (mid, ATTIC + 1.8)], -0.4, 0.6, CREAM, axis="y")
        kit.prism([(mid - 2.3, ATTIC + 0.3), (mid + 2.3, ATTIC + 0.3), (mid, ATTIC + 1.35)], -0.4, 0.7, AQUA, axis="y")
        kit.surround(oval(mid, ATTIC + 0.75, 0.3, 0.3, 12), 0.15, 0.85, WHITE)
        sculpture(mid)
    with kit.side(*garden) as length:
        mid = length / 2
        kit.prism(kit.segmental(mid - 3.0, mid + 3.0, TOP + 0.2, 2.0), -0.3, 0.5, CREAM, axis="y")
        kit.prism(kit.segmental(mid - 2.4, mid + 2.4, TOP + 0.2, 1.5), -0.3, 0.6, AQUA, axis="y")
        kit.blob(0.8, 0.9, WHITE, mid, 0.7, TOP + 1.2, segments=10, steps=4)
        for u in (mid - 1.4, mid + 1.4):
            kit.blob(0.45, 0.55, WHITE, u, 0.6, TOP + 0.8, segments=8, steps=3)
    attic_rail(CENTRE, ATTIC, 0.75, gaps=[((CENTRE_X, *CENTRE_Y), (3.2, 9.6))])


def sculpture(mid):
    kit.blob(1.0, 1.15, WHITE, mid, 1.0, TOP + 1.6, segments=10, steps=4)
    for s in (-1, 1):
        with kit.frame(mid + s * 1.7, 1.0, TOP + 0.9):
            kit.blob(1.1, 0.55, WHITE, 0.0, 0.0, 0.5, segments=8, steps=3)
            kit.blob(0.38, 0.45, WHITE, s * 0.7, 0.0, 1.25, segments=8, steps=3)
    kit.statue(mid, 1.0, TOP + 2.6, 1.6, WHITE, width=1.2)


def salon_front():
    a, b = (SALON_X, SALON_Y[0]), (SALON_X, SALON_Y[1])
    with kit.side(a, b) as length:
        for k in range(6):
            pair(length * k / 5, 0.5, TERRACE, FRIEZE, gap=0.85, r=0.34)
        kit.box(-0.2, -0.05, FRIEZE, length + 0.2, 0.85, TOP, CREAM)


def stairs():
    for (cx, cy), s in STAIRS:
        for k in range(STAIR_STEPS):
            t0, t1 = math.pi * k / STAIR_STEPS, math.pi * (k + 1) / STAIR_STEPS
            arc = [(cx - STAIR_R * math.cos(t), cy + s * STAIR_R * math.sin(t)) for t in (t0, (t0 + t1) / 2, t1)]
            h = TERRACE * (STAIR_STEPS - k) / STAIR_STEPS
            kit.prism([(cx, cy)] + arc, 0.0, h, CREAM)
            outer = arc + [(cx - (STAIR_R - 0.45) * math.cos(t), cy + s * (STAIR_R - 0.45) * math.sin(t)) for t in (t1, (t0 + t1) / 2, t0)]
            kit.prism(outer, h, h + RAIL, WHITE)
        lion(cx - STAIR_R - 1.1, cy - s * 2.2, s)


def lion(x, y, s):
    kit.box(x - 1.3, y - 0.8, 0.0, x + 1.3, y + 0.8, 1.5, CREAM)
    with kit.frame(x, y, 1.5):
        kit.blob(0.6, 0.5, WHITE, 0.2, 0.0, 0.5, segments=8, steps=3)
        kit.blob(0.5, 0.5, WHITE, 0.75, 0.0, 0.55, segments=8, steps=3)
        kit.blob(0.42, 0.45, WHITE, -0.55, 0.0, 1.0, segments=8, steps=3)


def roofs():
    kit.hip(GARDEN_X, COURT_X, -35.2, 28.8, TOP, 1.8, ROOF)
    for y0, y1 in ((-35.2, -27.0), (20.6, 28.8)):
        kit.hip(END_X, GARDEN_X, y0, y1, TOP, 1.4, ROOF)
    kit.hip(SALON_X, GARDEN_X, *SALON_Y, TOP, 1.6, ROOF)
    kit.hip(SALON_X, CENTRE_X, *CENTRE_Y, ATTIC, 1.1, ROOF)
    for x0, y0, x1, y1 in ((-14.6, -34.6, -5.7, -26.0), (-14.6, 19.6, -5.7, 28.2)):
        kit.hip(x0, x1, y0, y1, CORNER_ATTIC, 1.3, ROOF)
    kit.hip(-38.3, -28.9, -62.3, -35.2, TOP, 1.6, ROOF)
    kit.hip(-42.0, -32.0, 28.8, 55.2, TOP, 1.6, ROOF)
    kit.hip(-32.0, 7.6, 45.0, 56.6, TOP, 1.6, ROOF)
    kit.hip(0.2, 41.8, -51.6, -41.4, WING_TOP, 1.6, ROOF)
    kit.hip(36.2, 44.9, -80.2, -50.7, WING_TOP, 1.6, ROOF)
    kit.hip(2.3, 42.4, 38.3, 51.8, WING_TOP, 1.8, ROOF)
    kit.hip(30.6, 45.0, 49.4, 79.4, WING_TOP, 1.8, ROOF)
    for x, y in CHIMNEYS:
        kit.box(x - 0.5, y - 0.7, TOP, x + 0.5, y + 0.7, 12.4, CREAM)
        kit.box(x - 0.6, y - 0.8, 12.4, x + 0.6, y + 0.8, 12.7, WHITE)


def fence():
    (x0, y0), (x1, y1) = FENCE
    with kit.side((x0, y0), (x1, y1)) as length:
        gate = (y0 - YC) * length / (y0 - y1)
        gaps = [(gate - GATE_HALF, gate + GATE_HALF)]
        piers = [0.0, length]
        for side_, end in ((-1, 0.0), (1, length)):
            u = gate + side_ * GATE_HALF
            while (u - end) * side_ < -PIER_PITCH * 0.6:
                piers.append(u)
                u += side_ * PIER_PITCH
        for u0, u1 in kit.spans(0.0, length, gaps):
            kit.box(u0, -0.35, 0.0, u1, 0.35, 0.6, CREAM)
            kit.box(u0, -0.06, 2.25, u1, 0.06, 2.4, DARK)
            n = round((u1 - u0) / 0.55)
            for k in range(1, n):
                u = u0 + (u1 - u0) * k / n
                kit.bar((u, 0.0, 0.6), (u, 0.0, 2.25), 0.09, DARK, capped=False)
        for u in piers:
            big = abs(abs(u - gate) - GATE_HALF) < 0.1
            w = 0.95 if big else 0.7
            kit.box(u - w, -w, 0.0, u + w, w, 4.2 if big else 3.2, CREAM)
            top = 4.2 if big else 3.2
            kit.box(u - w - 0.15, -w - 0.15, top, u + w + 0.15, w + 0.15, top + 0.35, CREAM)
            vase(u, 0.0, top + 0.35, 1.0 if big else 0.75)
        for k in range(9):
            u = gate - GATE_HALF + 0.95 + (2 * GATE_HALF - 1.9) * (k + 0.5) / 9
            kit.box(u - 0.09, -0.07, 0.0, u + 0.09, 0.07, 3.0, DARK)
        crest = kit.segmental(gate - GATE_HALF + 0.95, gate + GATE_HALF - 0.95, 3.0, 0.9, steps=8)
        kit.prism(crest + [(gate + GATE_HALF - 0.95, 2.85), (gate - GATE_HALF + 0.95, 2.85)], -0.08, 0.08, DARK, axis="y")


kit.carve(body, cuts)
bands()
fronts()
corner_risalits()
centre_attic()
salon_front()
stairs()
roofs()
fence()

kit.finish("mariinskyi_palace")
