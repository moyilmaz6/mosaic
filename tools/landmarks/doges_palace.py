import math

import kit

STONE, SHADE, PINK, VOID, ROOF, BRICK = "marble", "marble_shade", "rose", "void", "lead_pale", "brick_orange"

SKEW = -1.7

SOUTH, WEST, NORTH = 71.1, 38.2, -6.1
GOTHIC_END, EAST_END = -30.2, -35.5
COURT_S, COURT_W, COURT_E, COURT_N = 44.7, 20.3, -14.8, -5.0
CARTA, ANDITO = 32.6, 20.0

PORTICO = 4.0
SLAB, LOGGIA_SLAB = 0.9, 0.7
CORNER = 1.3
G_SPRING, G_CROWN, G_SPRINGER = 2.9, 5.3, 1.2
FLOOR, BAL = 6.0, 7.1
L_SPRING, L_CROWN, L_SPRINGER = 9.0, 10.5, 0.55
ROUNDEL_Z, ROUNDEL_R = 11.6, 0.8
WALL0, WALL1 = 12.8, 25.3

WINDOWS = {
    "tall": (3.2, 15.4, 18.8, 20.5, 1),
    "wide": (4.3, 14.3, 17.9, 19.7, 2),
    "balcony": (3.2, 13.4, 18.6, 20.4, 1),
    "square": (1.2, 21.9, 23.1, 23.1, 0),
}
OCULUS_Z, OCULUS_R = 23.2, 0.7

WATER = [
    ("wide", 5.8), ("wide", 17.0), ("balcony", 35.5), ("tall", 27.1), ("tall", 43.3), ("tall", 52.9), ("tall", 61.9),
    ("square", 7.2), ("square", 14.8),
    ("oculus", 3.7), ("oculus", 11.5), ("oculus", 24.1), ("oculus", 31.3), ("oculus", 40.6), ("oculus", 47.3),
    ("oculus", 56.0), ("oculus", 64.4),
]
PIAZZETTA = [
    ("tall", 7.0), ("tall", 17.0), ("tall", 27.5), ("balcony", 38.6), ("tall", 49.7), ("tall", 60.2), ("tall", 70.2),
    ("oculus", 2.6), ("oculus", 12.0), ("oculus", 22.2), ("oculus", 32.6), ("oculus", 44.6), ("oculus", 55.0),
    ("oculus", 65.2), ("oculus", 74.6),
]

LOZENGE_W, LOZENGE_H, LOZENGE_FILL = 2.6, 2.4, 0.74

EAST_WING = [
    (GOTHIC_END, SOUTH), (EAST_END, SOUTH), (-35.4, 50.5), (-37.2, 50.5), (-37.5, 27.1), (-38.2, 7.1), (-39.9, -31.0),
    (-15.0, -31.0), (-15.0, COURT_N - 0.5), (COURT_E, COURT_S), (GOTHIC_END, COURT_S),
]
RIO = [(-39.9, -31.0), (-38.2, 7.1), (-37.5, 27.1), (-37.2, 50.5)]
ANNEX = [
    (-15.0, -31.0), (-15.1, -39.1), (-30.3, -39.1), (-30.4, -47.7), (-28.6, -47.6), (-28.6, -56.9), (-25.2, -56.7),
    (-25.2, -58.7), (-25.0, -65.4), (-38.5, -65.8), (-38.6, -71.6), (-41.5, -71.1), (-41.6, -65.9), (-40.8, -48.2),
    (-39.9, -31.0),
]
ANNEX_RIO = [(-41.6, -65.9), (-40.8, -48.2), (-39.9, -31.0)]
SENATORI = [(1.1, -30.0), (-15.0, -30.0), (-15.1, -23.7), (0.2, -23.7), (0.1, -24.5), (1.1, -24.5)]


def quatrefoil(u, z, r, n=16):
    out = []
    for i in range(n):
        t = 2 * math.pi * i / n
        s = r * (0.72 + 0.28 * math.cos(4 * t))
        out.append((u + s * math.cos(t), z + s * math.sin(t)))
    return out


def bays(length, count):
    bay = (length - 2 * CORNER) / count
    return bay, [CORNER + (k + 0.5) * bay for k in range(count)]


# Inside a side frame: the show fronts' two tiers, a portico and a loggia PORTICO deep behind pierced slabs.
def arcades(length, count, roundels):
    bay, centres = bays(length, count)
    half, halves = bays(length, 2 * count)

    def ground():
        kit.box(0.0, -SLAB, 0.0, length, 0.0, FLOOR, STONE)

    def ground_cuts():
        kit.hole([(centres[0], -1.0), (centres[-1], -1.0), (centres[-1], G_SPRING - 0.15), (centres[0], G_SPRING - 0.15)], 2.0, SHADE, SHADE)
        for uc in centres:
            kit.hole(kit.opening(bay - G_SPRINGER, -1.0, G_SPRING, G_CROWN, u=uc), 2.0, SHADE, SHADE)

    def loggia():
        kit.box(0.0, -LOGGIA_SLAB, FLOOR, length, 0.0, WALL0, STONE)

    def loggia_cuts():
        kit.hole([(halves[0], FLOOR - 0.5), (halves[-1], FLOOR - 0.5), (halves[-1], L_SPRING - 0.1), (halves[0], L_SPRING - 0.1)], 2.0, SHADE, SHADE)
        for uc in halves:
            kit.hole(kit.opening(half - L_SPRINGER, FLOOR - 0.5, L_SPRING, L_CROWN, u=uc), 2.0, SHADE, SHADE)
        if roundels:
            for k in range(1, 2 * count):
                kit.hole(quatrefoil(CORNER + k * half, ROUNDEL_Z, ROUNDEL_R), 2.0, SHADE, VOID)

    kit.carve(ground, ground_cuts)
    kit.carve(loggia, loggia_cuts)
    for k in range(1, count):
        kit.column(CORNER + k * bay, -SLAB / 2, 0.0, G_SPRING - 0.15, 0.45, STONE, base=False)
    for k in range(1, 2 * count):
        kit.column(CORNER + k * half, -0.35, FLOOR, L_SPRING - 0.1 - FLOOR, 0.24, STONE, segments=8, base=False)
    kit.box(CORNER, -0.3, FLOOR, length - CORNER, 0.0, BAL, STONE)
    kit.box(0.0, -PORTICO, FLOOR - 0.5, length, -SLAB, FLOOR, SHADE)
    kit.box(0.0, 0.0, FLOOR - 0.35, length, 0.25, FLOOR, STONE)
    kit.box(0.0, 0.0, WALL0 - 0.3, length, 0.25, WALL0 + 0.05, STONE)


def window_outline(kind, u):
    width, sill, spring, crown, _ = WINDOWS[kind]
    return kit.opening(width, sill, spring, crown, u=u)


def oculus(u, r=OCULUS_R):
    return kit.trace(kit.Polygon(r, 12, x=u, y=OCULUS_Z))


def front_cuts(plan):
    for kind, u in plan:
        if kind == "oculus":
            kit.hole(oculus(u), 0.6, STONE, VOID)
        else:
            kit.hole(window_outline(kind, u), 0.9, STONE, VOID)


def front_trim(plan):
    for kind, u in plan:
        if kind == "oculus":
            kit.surround(oculus(u), 0.3, 0.12, STONE)
            continue
        width, sill, spring, crown, mullions = WINDOWS[kind]
        kit.surround(window_outline(kind, u), 0.35 if kind != "square" else 0.2, 0.12, STONE)
        for m in range(mullions):
            x = u - width / 2 + width * (m + 1) / (mullions + 1)
            kit.box(x - 0.15, -0.9, sill, x + 0.15, -0.4, spring, STONE)
        if kind == "balcony":
            balcony(u)


def keep_out(plan):
    out = []
    for kind, u in plan:
        if kind == "oculus":
            r = OCULUS_R + 0.35
            out.append((u - r, u + r, OCULUS_Z - r, OCULUS_Z + r))
        elif kind == "balcony":
            out.append((u - 3.05, u + 3.05, WALL0 - 1.0, WALL1 + 1.0))
        else:
            width, sill, _, crown, _ = WINDOWS[kind]
            band = 0.4 if kind != "square" else 0.25
            out.append((u - width / 2 - band, u + width / 2 + band, sill - band, crown + band))
    return out


def clip(points, axis, value, below):
    out = []
    for p, q in zip(points, points[1:] + points[:1]):
        p_in, q_in = (p[axis] <= value) == below, (q[axis] <= value) == below
        if p_in:
            out.append(p)
        if p_in != q_in:
            t = (value - p[axis]) / (q[axis] - p[axis])
            out.append((p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])))
    return [p for i, p in enumerate(out) if math.dist(p, out[i - 1]) > 1e-3]


def subtract(points, rect):
    u0, u1, z0, z1 = rect
    if max(p[0] for p in points) <= u0 or min(p[0] for p in points) >= u1:
        return [points]
    if max(p[1] for p in points) <= z0 or min(p[1] for p in points) >= z1:
        return [points]
    middle = clip(clip(points, 0, u0, False), 0, u1, True)
    pieces = [clip(points, 0, u0, True), clip(points, 0, u1, False), clip(middle, 1, z0, True), clip(middle, 1, z1, False)]
    return [p for p in pieces if len(p) >= 3]


# Inside a side frame: white lozenges on the rose wall, their gaps the rose lattice, cut round the openings; open at the back, as kit.needle, since they stand in the wall.
def lozenges(length, plan):
    blocked = keep_out(plan)
    a, b = LOZENGE_W * LOZENGE_FILL / 2, LOZENGE_H * LOZENGE_FILL / 2
    bottom, top = WALL0 + 0.1, WALL1 - 0.4
    for j in range(int((top - bottom) / (LOZENGE_H / 2)) + 3):
        z = bottom + j * LOZENGE_H / 2
        u = LOZENGE_W / 2 if j % 2 else 0.0
        while u - a < length:
            pieces = [[(u - a, z), (u, z - b), (u + a, z), (u, z + b)]]
            for axis, value, below in ((0, 0.2, False), (0, length - 0.2, True), (1, bottom, False), (1, top, True)):
                pieces = [clip(p, axis, value, below) for p in pieces]
            for rect in blocked:
                pieces = [q for p in pieces if len(p) >= 3 for q in subtract(p, rect)]
            for piece in pieces:
                if len(piece) < 3 or abs(sum(p[0] * q[1] - q[0] * p[1] for p, q in zip(piece, piece[1:] + piece[:1]))) < 0.15:
                    continue
                cu = sum(p[0] for p in piece) / len(piece)
                cz = sum(p[1] for p in piece) / len(piece)
                ring = [(pu, -0.02, pz) for pu, pz in piece]
                with kit.welded():
                    for p, q in zip(ring, ring[1:] + ring[:1]):
                        kit.face([p, q, (cu, 0.06, cz)], (0.0, 1.0, 0.0), STONE, smooth=True)
            u += LOZENGE_W


def balcony(u):
    kit.box(u - 3.0, 0.0, WALL0 - 0.3, u + 3.0, 1.3, WALL0 + 0.5, STONE)
    kit.box(u - 3.0, 1.0, WALL0 + 0.5, u + 3.0, 1.3, WALL0 + 1.5, STONE)
    for s in (-1, 1):
        kit.box(u + s * 3.0 - 0.3, 0.0, WALL0 + 0.5, u + s * 3.0 + 0.3, 1.3, WALL0 + 1.5, STONE)
        x0, x1 = sorted((u + s * 2.2, u + s * 3.0))
        kit.box(x0, 0.0, WALL0, x1, 0.8, WALL1 + 1.5, STONE)
        kit.pinnacle(u + s * 2.6, 0.4, WALL1 + 1.5, WALL1 + 2.6, WALL1 + 5.6, 0.8, STONE, figure=1.2)
    kit.box(u - 2.2, 0.0, 21.2, u + 2.2, 0.5, WALL1, STONE)
    kit.box(u - 1.1, 0.5, 21.6, u + 1.1, 1.0, 21.9, STONE)
    kit.statue(u, 0.75, 21.9, 2.3, STONE)
    kit.prism([(u - 2.2, WALL1), (u + 2.2, WALL1), (u, WALL1 + 3.4)], -0.2, 0.6, STONE, axis="y")
    kit.box(u - 0.5, -0.2, WALL1 + 3.0, u + 0.5, 0.6, WALL1 + 3.6, STONE)
    kit.statue(u, 0.2, WALL1 + 3.6, 2.6, STONE)


MERLON = [(-0.5, 0.0), (0.5, 0.0), (0.5, 0.55), (0.25, 0.75), (0.38, 1.05), (0.0, 1.85), (-0.38, 1.05), (-0.25, 0.75), (-0.5, 0.55)]


# Inside a side frame: the crest of leaf merlons on the cornice, small spikes between.
def crest(length, spacing=2.4):
    count = int(length / spacing)
    start = (length - (count - 1) * spacing) / 2
    for k in range(count):
        u = start + k * spacing
        kit.prism([(u + p, WALL1 + 0.1 + q) for p, q in MERLON], -0.4, -0.05, STONE, axis="y")
        if k < count - 1:
            kit.needle(u + spacing / 2, -0.2, WALL1 + 0.1, WALL1 + 1.1, 0.13, STONE, sides=4)
    kit.box(0.0, -0.05, WALL1 - 0.35, length, 0.35, WALL1 + 0.1, STONE)


def show_front(a, b, count, plan):
    with kit.side(a, b) as length:
        arcades(length, count, roundels=True)
        lozenges(length, plan)
        front_trim(plan)
        crest(length)


# Inside a side frame: a courtyard face's carved arcades, `count` ground bays and twice as many loggia bays.
def court_cuts(length, count, round_arches):
    bay, centres = bays(length, count)
    half, halves = bays(length, 2 * count)
    for uc in centres:
        w = bay - G_SPRINGER
        crown = G_SPRING + w / 2 if round_arches else G_CROWN
        kit.hole(kit.opening(w, -1.0, G_SPRING, crown, u=uc), 1.8, SHADE, VOID)
    for uc in halves:
        w = half - L_SPRINGER
        crown = L_SPRING + w / 2 if round_arches else L_CROWN
        kit.hole(kit.opening(w, BAL, L_SPRING, crown, u=uc), 1.8, SHADE, VOID)


def window_rows(length, rows, count):
    step = (length - 2 * CORNER) / count
    for k in range(count):
        u = CORNER + (k + 0.5) * step
        for width, sill, spring, crown in rows:
            kit.hole(kit.opening(width, sill, spring, crown, u=u), 0.8, STONE, VOID)


def court_trim(length, gothic):
    kit.box(0.0, 0.0, WALL0 - 0.3, length, 0.2, WALL0, STONE)
    kit.box(0.0, -0.05, WALL1 - 0.35, length, 0.3, WALL1 + 0.1, STONE)
    kit.box(0.0, 0.0, FLOOR - 0.3, length, 0.2, FLOOR, STONE)
    if gothic:
        crest(length)


COURT_ROWS = [(1.8, 14.5, 18.0, 19.0), (1.1, 21.6, 22.8, 22.8)]
EAST_ROWS = [(1.6, 14.2, 17.4, 18.2), (1.6, 19.8, 22.6, 23.4)]
RIO_ROWS = [(1.4, z, z + 2.4, z + 2.4) for z in (2.5, 8.0, 14.0, 19.5)]

FACES = {
    "court_south": ((COURT_W, COURT_S), (COURT_E, COURT_S), 9),
    "court_west": ((COURT_W, COURT_N), (COURT_W, COURT_S), 13),
    "court_east": ((COURT_E, COURT_S), (-15.0, COURT_N - 0.5), 13),
}


def upper():
    outline = [(GOTHIC_END, COURT_S), (COURT_W, COURT_S), (COURT_W, NORTH), (WEST, NORTH), (WEST, SOUTH), (GOTHIC_END, SOUTH)]
    kit.prism(outline, WALL0, WALL1, PINK, cap=ROOF, edges=[BRICK, BRICK, PINK, PINK, PINK, BRICK])


def upper_cuts():
    with kit.side((GOTHIC_END, SOUTH), (WEST, SOUTH)):
        front_cuts(WATER)
    with kit.side((WEST, SOUTH), (WEST, NORTH)):
        front_cuts(PIAZZETTA)
    for key in ("court_south", "court_west"):
        a, b, count = FACES[key]
        with kit.side(a, b) as length:
            window_rows(length, COURT_ROWS, count)


def lower():
    outline = [
        (GOTHIC_END, COURT_S), (COURT_W, COURT_S), (COURT_W, NORTH), (WEST - PORTICO, NORTH), (WEST - PORTICO, SOUTH - PORTICO),
        (GOTHIC_END, SOUTH - PORTICO),
    ]
    kit.prism(outline, 0.0, WALL0, STONE, edges=[STONE, STONE, STONE, VOID, VOID, STONE])


def lower_cuts():
    for key in ("court_south", "court_west"):
        a, b, count = FACES[key]
        with kit.side(a, b) as length:
            court_cuts(length, count, round_arches=False)


def east():
    edges = [BRICK, BRICK, BRICK] + [STONE] * (len(EAST_WING) - 3)
    kit.prism(EAST_WING, 0.0, WALL1, STONE, cap=ROOF, edges=edges)


def east_cuts():
    a, b, count = FACES["court_east"]
    with kit.side(a, b) as length:
        court_cuts(length, count, round_arches=True)
        window_rows(length, EAST_ROWS, count)
    for p, q in zip(RIO, RIO[1:]):
        with kit.side(p, q) as length:
            window_rows(length, RIO_ROWS, max(1, round(length / 3.6)))
    with kit.side((-35.4, 50.5), (EAST_END, SOUTH)) as length:
        window_rows(length, RIO_ROWS[1:], 5)
    with kit.side((EAST_END, SOUTH), (GOTHIC_END, SOUTH)) as length:
        window_rows(length, RIO_ROWS[1:], 2)


def annex():
    kit.prism(ANNEX, 0.0, 24.0, STONE, cap=ROOF)
    kit.prism(SENATORI, 0.0, 14.0, STONE, cap=ROOF)


def annex_cuts():
    for p, q in zip(ANNEX_RIO, ANNEX_RIO[1:]):
        with kit.side(p, q) as length:
            window_rows(length, RIO_ROWS[:3] + [(1.4, 18.5, 20.9, 20.9)], max(1, round(length / 3.6)))


def arco():
    kit.box(0.0, -13.7, 0.0, 7.9, -3.9, 15.0, STONE)


def arco_cuts():
    with kit.side((0.0, -3.9), (7.9, -3.9)):
        kit.hole(kit.opening(4.0, -1.0, 6.5, 8.5, u=3.95), 1.5, SHADE, VOID)
    with kit.side((0.0, -13.7), (0.0, -3.9)):
        kit.hole(kit.opening(4.0, -1.0, 6.5, 8.5, u=4.9), 1.5, SHADE, VOID)


def porticato():
    kit.box(7.9, -13.7, 0.0, ANDITO, COURT_N, 12.0, STONE)


def porticato_cuts():
    with kit.side((7.9, COURT_N), (ANDITO, COURT_N)) as length:
        for k in range(3):
            u = length * (k + 0.5) / 3
            kit.hole(kit.opening(2.6, -1.0, G_SPRING, G_CROWN, u=u), 1.8, SHADE, VOID)
            kit.hole(kit.opening(1.6, 7.5, 9.6, 10.6, u=u), 0.8, STONE, VOID)


def andito():
    kit.box(ANDITO, -13.7, 0.0, CARTA, NORTH, 15.0, STONE)


def andito_cuts():
    with kit.side((CARTA, NORTH), (CARTA, -13.7)):
        kit.hole(kit.opening(3.4, -1.0, 6.8, 8.6, u=3.8), 1.2, SHADE, VOID)
        kit.hole(kit.opening(3.4, 9.6, 12.4, 14.0, u=3.8), 0.8, STONE, VOID)


def north_trim():
    for x, y in ((0.5, -4.4), (7.4, -4.4), (0.5, -13.2), (7.4, -13.2)):
        kit.pinnacle(x, y, 15.0, 16.4, 20.0, 1.0, STONE, figure=1.4)
    kit.box(2.4, -10.3, 15.0, 5.5, -7.3, 16.2, STONE)
    kit.statue(3.95, -8.8, 16.2, 3.0, STONE)
    kit.hip(7.9, ANDITO, -13.7, COURT_N, 12.0, 2.0, ROOF)
    kit.hip(ANDITO, CARTA - 0.8, -13.7, NORTH, 15.0, 2.2, ROOF)
    with kit.side((CARTA, NORTH), (CARTA, -13.7)):
        kit.surround(kit.opening(3.4, 9.6, 12.4, 14.0, u=3.8), 0.4, 0.15, STONE)
        for u in (0.45, 7.15):
            kit.box(u - 0.45, -0.1, 0.0, u + 0.45, 0.6, 16.0, STONE)
            kit.pinnacle(u, 0.25, 16.0, 17.0, 20.5, 0.8, STONE, figure=1.3)
        kit.prism([(0.9, 15.0), (6.7, 15.0), (3.8, 19.0)], -0.3, 0.5, STONE, axis="y")
        kit.statue(3.8, 0.1, 19.0, 2.4, STONE)


def stairs():
    run = 9.4 / 12
    for k in range(12):
        kit.box(-12.3, -12.3, 0.0, -2.9 - k * run, -7.9, 0.5 * (k + 1), STONE)
    kit.box(-15.0, -16.2, 0.0, -12.3, COURT_N - 0.5, FLOOR, STONE, top=SHADE)
    for y in (-11.9, -8.3):
        kit.box(-12.75, y - 0.45, FLOOR, -11.85, y + 0.45, FLOOR + 1.2, STONE)
        kit.statue(-12.3, y, FLOOR + 1.2, 3.8, STONE)


def roofs():
    kit.hip(EAST_END + 0.6, WEST - 0.6, COURT_S + 0.6, SOUTH - 0.6, WALL1, 4.7, ROOF)
    kit.hip(COURT_W + 0.6, WEST - 0.6, NORTH + 0.6, 58.0, WALL1, 2.7, ROOF)
    kit.hip(-37.0, COURT_E - 0.6, -30.4, COURT_S, WALL1, 3.7, ROOF)
    kit.hip(-40.4, -15.5, -38.9, -31.3, 24.0, 2.5, ROOF)
    kit.hip(-40.4, -28.9, -65.5, -39.3, 24.0, 3.0, ROOF)
    for x, y in ((WEST, SOUTH), (GOTHIC_END, SOUTH), (WEST, NORTH)):
        kit.pinnacle(x - 0.5 if x > 0 else x + 0.5, y - 0.5 if y > 0 else y + 0.5, WALL1, WALL1 + 1.6, WALL1 + 4.6, 1.1, STONE)


def brick_end():
    kit.box(EAST_END - 0.1, 50.5, 0.0, EAST_END + 0.2, SOUTH, 6.5, STONE)
    kit.box(EAST_END - 0.1, SOUTH - 0.2, 0.0, GOTHIC_END, SOUTH + 0.1, 6.5, STONE)


with kit.frame(turn=SKEW):
    kit.carve(upper, upper_cuts)
    kit.carve(lower, lower_cuts)
    kit.carve(east, east_cuts)
    kit.carve(annex, annex_cuts)
    kit.carve(arco, arco_cuts)
    kit.carve(porticato, porticato_cuts)
    kit.carve(andito, andito_cuts)
    show_front((GOTHIC_END, SOUTH), (WEST, SOUTH), 17, WATER)
    show_front((WEST, SOUTH), (WEST, NORTH), 18, PIAZZETTA)
    for key in ("court_south", "court_west", "court_east"):
        a, b, count = FACES[key]
        with kit.side(a, b) as length:
            court_trim(length, gothic=key != "court_east")
    kit.box(WEST - PORTICO, NORTH, 0.0, WEST - SLAB, NORTH + 0.5, WALL0, STONE)
    north_trim()
    stairs()
    roofs()
    brick_end()

kit.finish("doges_palace")
