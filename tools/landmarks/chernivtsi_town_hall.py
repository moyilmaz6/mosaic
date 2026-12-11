import math
from contextlib import contextmanager

import kit

WALL, SHADE, TRIM, ROOF, DARK, GOLD, BLUE = "azure_pale", "azure", "marble", "sky", "glass", "gold", "seat_blue_deep"

SKEW = 4.9 / 48.1
FY, RP, RX0, RX1 = 19.6, 0.9, -6.7, 11.9
EX, SY, SX, SY2 = 22.6, -18.0, -5.4, -27.95


def wx(y):
    return -23.3 + (y + 27.95) * SKEW


OUTER = [
    (wx(FY), FY), (RX0, FY), (RX0, FY + RP), (RX1, FY + RP), (RX1, FY),
    (EX, FY), (EX, SY), (SX, SY), (SX, SY2), (wx(SY2), SY2),
]
MAIN = [(wx(SY), SY), (EX, SY), (EX, FY), (wx(FY), FY)]
COURT = [(-9.0, -9.3), (12.6, -9.3), (12.6, 4.9), (-9.0, 4.9)]

# Fronts walked with the outside on the left: (from, to, bays, margin at start, margin at end, kind).
FRONTS = [
    (OUTER[0], OUTER[1], 3, 1.1, 1.0, "wing"),
    (OUTER[2], OUTER[3], 5, 0.55, 0.55, "risalit"),
    (OUTER[4], OUTER[5], 3, 1.0, 1.0, "wing"),
    (OUTER[5], OUTER[6], 10, 1.2, 1.2, "wing"),
    (OUTER[9], OUTER[0], 13, 1.2, 1.2, "wing"),
]
GROUND = (1.4, 1.5, 3.7, 4.4)
FLOORS = [(1.5, 6.6, 9.4), (1.45, 10.9, 13.0)]
COURT_FLOORS = [(1.3, 1.5, 4.2), (1.3, 6.6, 9.2), (1.3, 10.9, 12.9)]
ARCADE = (2.5, 0.9, 3.9, 5.15)
ARCHED = (1.7, 6.6, 9.0, 9.85)
PLINTH, STRING = 0.7, (5.3, 5.9)
PILASTER = (0.85, 5.9, 13.5)
FRIEZE, CORNICE = (13.5, 14.6), [(14.6, 15.0, 0.35), (15.0, 15.5, 0.8)]
EAVE, RIDGE, COURT_EAVE = 15.5, 19.4, 15.3
ATTIC, ARMS = (15.5, 17.6, 1.3), (3.6, 17.6, 19.3)
BALCONY = (5.4, 5.9, 6.35, 1.3, 7.35)
CLOCK_FRONT = (12.0, 0.95)
LETTERS = (0.6, 0.32, 1.2)
VENTS = [(-15.0, -7.6), (12.4, 18.0)]

TX, TY = 2.55, 7.3
LOW_HALF, LOW_TOP, BAND = 3.3, 29.5, (19.8, 20.8)
LOW_ARCH, LOW_SQUARE = (1.6, 22.9, 24.6, 25.4), (1.0, 27.15, 28.15, 2.3)
CORBEL, GALLERY, GALLERY_HALF = (29.5, 30.0), 30.4, 4.0
RAIL_HALF, RAIL_TOP = 3.85, 31.5
UP_HALF, UP_TOP = 3.15, 37.6
DOOR = (1.5, GALLERY, 33.5, 34.25)
CLOCK_Z, CLOCK_R = 35.4, 0.85
TOP_CORNICE, PEDIMENT_RISE = (37.6, 38.0, 3.45), 0.7
DECK, CROWN_HALF, CROWN_TOP = 38.3, 2.4, 39.4
CAP = [(1.9, DECK), (1.85, DECK + 0.35), (1.6, DECK + 0.8), (1.15, DECK + 1.15), (0.5, DECK + 1.4)]
LANTERN = (0.5, 39.7, 40.6)
BALL_Z, BALL_R, POLE_TOP = 42.5, 0.55, 46.3
FLAG = (1.9, 0.6, 46.1)


def bays(length, n, m0, m1):
    pitch = (length - m0 - m1) / n
    return [m0 + pitch * (k + 0.5) for k in range(n)], pitch


def window(u, w, sill, head):
    return kit.opening(w, sill, head, head, u=u)


def arch(u, w, sill, spring, crown):
    return kit.opening(w, sill, spring, crown, u=u)


def circle(r, z, n=24, u=0.0):
    return [(u + r * math.sin(2 * math.pi * i / n), z + r * math.cos(2 * math.pi * i / n)) for i in range(n)]


def square(h, x=TX, y=TY):
    return [(x - h, y - h), (x + h, y - h), (x + h, y + h), (x - h, y + h)]


# Inside: u along tower face k (k quarter turns clockwise from the +y face) from its centre, y out of it, z up.
@contextmanager
def tface(k, half):
    with kit.frame(TX, TY, turn=90.0 * k), kit.side((-half, half), (half, half)), kit.frame(x=half):
        yield


def block_body():
    kit.prism(OUTER, 0.0, STRING[0], SHADE)
    kit.prism(OUTER, STRING[0], EAVE, WALL)


def block_cuts():
    kit.prism(COURT, -1.0, EAVE + 5.0, WALL)
    for a, b, n, m0, m1, kind in FRONTS:
        with kit.side(a, b) as length:
            us, _ = bays(length, n, m0, m1)
            for k, u in enumerate(us):
                if kind == "risalit":
                    kit.hole(arch(u, *ARCADE), 1.8, SHADE, DARK)
                    kit.hole(arch(u, *ARCHED), 0.35, SHADE, DARK)
                    if k != 2:
                        kit.hole(window(u, *FLOORS[1]), 0.35, SHADE, DARK)
                    continue
                kit.hole(arch(u, *GROUND), 0.45, SHADE, DARK)
                for w, sill, head in FLOORS:
                    kit.hole(window(u, w, sill, head), 0.35, SHADE, DARK)
    for a, b in zip(COURT, COURT[1:] + COURT[:1]):
        with kit.side(a, b) as length:
            n = max(1, int((length - 1.6) / 3.4))
            us, _ = bays(length, n, 0.8, 0.8)
            for u in us:
                x = a[0] + (b[0] - a[0]) * u / length
                if a[1] == b[1] == COURT[2][1] and abs(x - TX) < LOW_HALF + 1.3:
                    continue
                for w, sill, head in COURT_FLOORS:
                    kit.hole(window(u, w, sill, head), 0.3, SHADE, DARK)


def wing_dress(us):
    for u in us:
        w, sill, head = FLOORS[0]
        kit.surround(window(u, w, sill, head), 0.2, 0.12, TRIM)
        kit.relief(u - 1.05, u + 1.05, head + 0.2, head + 0.45, 0.32, TRIM, bottom=True)
        kit.relief(u - 0.95, u + 0.95, sill - 0.55, sill, 0.14, TRIM, bottom=True)
        w, sill, head = FLOORS[1]
        kit.surround(window(u, w, sill, head), 0.18, 0.1, TRIM)
        kit.relief(u - 0.95, u + 0.95, head + 0.18, head + 0.38, 0.25, TRIM, bottom=True)


def risalit_dress(us, pitch):
    for k, u in enumerate(us):
        kit.surround(arch(u, *ARCHED), 0.22, 0.12, TRIM)
        if k != 2:
            kit.surround(window(u, *FLOORS[1]), 0.18, 0.1, TRIM)
            kit.relief(u - 0.95, u + 0.95, ARCHED[1] - 0.7, ARCHED[1], 0.14, TRIM, bottom=True)
    width, z0, z1 = PILASTER
    for j in range(6):
        u = us[0] - pitch / 2 + pitch * j
        kit.relief(u - width / 2, u + width / 2, z0, z1 - 0.35, 0.3, TRIM)
        kit.relief(u - width / 2 - 0.12, u + width / 2 + 0.12, z1 - 0.35, z1, 0.42, TRIM, bottom=True)
    u = us[2]
    z, r = CLOCK_FRONT
    kit.prism(circle(r, z, 24, u), -0.05, 0.14, TRIM, axis="y")
    kit.surround(circle(r, z, 24, u), 0.14, 0.18, DARK)
    kit.box(u - 0.06, 0.14, z - 0.05, u + 0.06, 0.22, z + 0.65, DARK)
    kit.box(u - 0.05, 0.14, z - 0.06, u + 0.45, 0.22, z + 0.06, DARK)
    z0, z1, z2, out, top = BALCONY
    kit.relief(u - 2.6, u + 2.6, z1, z2, out, TRIM, bottom=True)
    for j in range(5):
        c = u - 2.0 + j
        kit.box(c - 0.18, -0.05, z0, c + 0.18, out - 0.15, z1, TRIM)
    rail = kit.Line((u - 2.5, out - 0.05), (u + 2.5, out - 0.05))
    kit.openings(rail, round(rail.length / 0.5), z2, top, 0.28, z2 + 0.15, top - 0.18, TRIM, DARK, depth=0.1, back=0.15)
    for c in (u - 2.5, u + 2.5):
        kit.box(c - 0.08, 0.0, z2, c + 0.08, out - 0.05, top, TRIM)


def fronts():
    for a, b, n, m0, m1, kind in FRONTS:
        with kit.side(a, b) as length:
            us, pitch = bays(length, n, m0, m1)
            if kind == "risalit":
                risalit_dress(us, pitch)
                gaps = [(u - ARCADE[0] / 2 - 0.1, u + ARCADE[0] / 2 + 0.1) for u in us]
                for s0, s1 in kit.spans(-0.15, length + 0.15, gaps):
                    kit.relief(s0, s1, 0.0, PLINTH, 0.12, SHADE)
            else:
                wing_dress(us)
                kit.relief(-0.15, length + 0.15, 0.0, PLINTH, 0.12, SHADE)
    outline = kit.Loop(OUTER)
    kit.wall(outline, *STRING, 0.6, TRIM, offset=0.25)
    kit.wall(outline, *FRIEZE, 0.6, TRIM, offset=0.1)
    for z0, z1, out in CORNICE:
        kit.wall(outline, z0, z1, out + 0.55, TRIM, offset=out)
    court = kit.Loop(COURT)
    kit.wall(court, 14.7, 15.2, 0.6, TRIM, offset=0.1)


def stair():
    y0 = FY + RP
    x0, x1 = RX0 + 0.9, RX1 - 0.9
    kit.box(x0, y0 - 0.1, 0.0, x1, y0 + 1.1, 0.9, TRIM)
    for i in range(3):
        kit.box(x0 + 1.2, y0 + 1.1, 0.0, x1 - 1.2, y0 + 1.1 + 0.4 * (3 - i), 0.225 * (i + 1), TRIM)
    for x in (x0, x1 - 1.2):
        kit.box(x, y0 + 1.1, 0.0, x + 1.2, y0 + 2.4, 1.2, TRIM)


def attic():
    z0, z1, depth = ATTIC
    y1 = FY + RP + 0.05
    kit.box(RX0 + 0.1, y1 - depth, z0 - 0.3, RX1 - 0.1, y1, z1, WALL)
    kit.box(RX0 - 0.05, y1 - depth - 0.1, z1, RX1 + 0.05, y1 + 0.25, z1 + 0.3, TRIM)
    width, a0, a1 = ARMS
    xm = (RX0 + RX1) / 2
    kit.prism([(xm - width / 2, a0), (xm + width / 2, a0), (xm + width / 2 - 0.5, a1 - 0.6), (xm + 0.6, a1), (xm - 0.6, a1), (xm - width / 2 + 0.5, a1 - 0.6)], y1 - 0.9, y1 - 0.1, TRIM, axis="y")
    kit.prism([(xm - 0.55, a0 + 0.2), (xm + 0.55, a0 + 0.2), (xm + 0.55, a1 - 0.35), (xm, a1 - 0.1), (xm - 0.55, a1 - 0.35)], y1 - 0.15, y1 + 0.05, BLUE, axis="y")
    for s in (-1, 1):
        kit.blob(0.55, 0.6, GOLD, x=xm + s * 1.15, y=y1 - 0.4, z=a0 + 0.65, segments=8, steps=4)


def roof():
    d = CORNICE[-1][2]
    ym_front = (COURT[2][1] + FY) / 2
    ym_south = (COURT[0][1] + SY) / 2
    xm_east = (COURT[1][0] + EX) / 2
    ridge = [
        ((COURT[0][0] + wx(ym_south)) / 2, ym_south),
        (xm_east, ym_south),
        (xm_east, ym_front),
        ((COURT[3][0] + wx(ym_front)) / 2, ym_front),
    ]
    court = kit.offset(COURT, -0.5)
    inner = kit.offset(COURT, 0.3)
    rings = [
        (EAVE, kit.offset(MAIN, d)),
        (RIDGE, ridge),
        (COURT_EAVE, court),
        (COURT_EAVE - 0.3, court),
        (COURT_EAVE - 0.3, inner),
    ]
    kit.loft(rings, ROOF, smooth=False)
    kit.hip(wx(SY2) - d, SX, SY2, SY + 0.6, EAVE, RIDGE - EAVE - 0.6, ROOF)
    for x0, x1 in VENTS:
        kit.box(x0, ym_front - 0.6, RIDGE - 1.6, x1, ym_front + 0.6, RIDGE + 0.9, TRIM)
        for x in (x0 + 0.8, (x0 + x1) / 2, x1 - 0.8):
            kit.box(x - 0.35, ym_front - 0.35, RIDGE + 0.9, x + 0.35, ym_front + 0.35, RIDGE + 1.6, TRIM)


def letters():
    width, gap, height = LETTERS
    y = FY - 0.3
    for x0, x1 in ((wx(FY) + 1.0, RX0 - 0.8), (RX1 + 0.8, EX - 1.0)):
        n = int((x1 - x0 + gap) / (width + gap))
        for i in range(n):
            x = x0 + i * (width + gap)
            kit.box(x, y - 0.12, EAVE - 0.2, x + width, y + 0.12, EAVE + height, TRIM)


def tower_body():
    kit.prism(square(LOW_HALF), 0.0, LOW_TOP, WALL)
    kit.prism(square(UP_HALF), LOW_TOP, UP_TOP, WALL)


def tower_cuts():
    for k in range(4):
        with tface(k, LOW_HALF):
            kit.hole(arch(0.0, *LOW_ARCH), 0.5, SHADE, DARK)
            w, sill, head, _ = LOW_SQUARE
            kit.hole(window(0.0, w, sill, head), 0.35, SHADE, DARK)
        with tface(k, UP_HALF):
            kit.hole(arch(0.0, *DOOR), 0.4, SHADE, DARK)


def railing(half, z0, z1, pitch=0.42):
    loop = kit.Loop(square(half))
    kit.wall(loop, z1 - 0.12, z1, 0.1, DARK)
    kit.wall(loop, z0, z0 + 0.1, 0.1, DARK)
    for k in range(4):
        with tface(k, half):
            n = round(2 * half / pitch)
            for j in range(n):
                u = -half + 2 * half * j / n
                kit.box(u - 0.05, -0.1, z0 + 0.1, u + 0.05, 0.0, z1 - 0.12, DARK)


def brackets(half, z0, z1, out, count, width):
    for k in range(4):
        with tface(k, half):
            for j in range(count):
                u = -half + 0.5 + (2 * half - 1.0) * j / (count - 1)
                kit.box(u - width / 2, -0.05, z0, u + width / 2, out, z1, TRIM)


def tower():
    kit.carve(tower_body, tower_cuts)
    kit.prism(square(LOW_HALF + 0.15), *BAND, TRIM)
    for k in range(4):
        with tface(k, LOW_HALF):
            for s in (-1, 1):
                kit.relief(min(s * LOW_HALF, s * (LOW_HALF - 1.5)), max(s * LOW_HALF, s * (LOW_HALF - 1.5)), BAND[1], CORBEL[0], 0.12, WALL)
            kit.surround(arch(0.0, *LOW_ARCH), 0.2, 0.14, TRIM)
            kit.relief(-0.95, 0.95, LOW_ARCH[1] - 0.6, LOW_ARCH[1], 0.16, TRIM, bottom=True)
            w, sill, head, frame = LOW_SQUARE
            kit.surround(window(0.0, w, sill, head), (frame - w) / 2, 0.14, TRIM)
            kit.relief(-0.75, 0.75, BAND[1], BAND[1] + 0.3, 0.2, TRIM)
    kit.prism(square(LOW_HALF + 0.2), *CORBEL, TRIM)
    brackets(LOW_HALF + 0.2, CORBEL[1], GALLERY - 0.05, 0.55, 7, 0.32)
    kit.prism(square(GALLERY_HALF), GALLERY - 0.4, GALLERY, TRIM)
    railing(RAIL_HALF, GALLERY, RAIL_TOP)
    for k in range(4):
        with tface(k, UP_HALF):
            for s in (-1, 1):
                kit.relief(min(s * UP_HALF, s * (UP_HALF - 0.9)), max(s * UP_HALF, s * (UP_HALF - 0.9)), GALLERY, UP_TOP, 0.15, TRIM)
            kit.surround(arch(0.0, *DOOR), 0.18, 0.1, TRIM)
            kit.prism(circle(CLOCK_R, CLOCK_Z, 32), -0.05, 0.12, DARK, axis="y")
            kit.surround(circle(CLOCK_R, CLOCK_Z, 32), 0.14, 0.16, TRIM)
            kit.box(-0.06, 0.12, CLOCK_Z - 0.05, 0.06, 0.18, CLOCK_Z + 0.6, GOLD)
            kit.box(-0.05, 0.12, CLOCK_Z - 0.06, 0.42, 0.18, CLOCK_Z + 0.06, GOLD)
    z0, z1, half = TOP_CORNICE
    kit.prism(square(UP_HALF + 0.1), UP_TOP, z0 + 0.1, TRIM)
    kit.prism(square(half), z0, z1, TRIM)
    for k in range(4):
        with tface(k, half):
            kit.prism([(-half, z1), (half, z1), (0.0, z1 + PEDIMENT_RISE)], -0.6, 0.0, TRIM, axis="y")
            kit.prism([(-half + 0.6, z1 + 0.1), (half - 0.6, z1 + 0.1), (0.0, z1 + PEDIMENT_RISE - 0.15)], -0.05, 0.08, WALL, axis="y")
    kit.prism(square(half - 0.5), z1, DECK, TRIM)
    railing(CROWN_HALF, DECK, CROWN_TOP)
    kit.lathe(CAP, DARK, x=TX, y=TY, segments=32)
    kit.cylinder(LANTERN[0], CAP[-1][1] - 0.05, LANTERN[2], DARK, x=TX, y=TY, segments=12)
    kit.cylinder(LANTERN[0] + 0.12, LANTERN[2], LANTERN[2] + 0.15, DARK, x=TX, y=TY, segments=12)
    kit.cylinder(0.22, LANTERN[2] + 0.15, BALL_Z - BALL_R + 0.1, DARK, x=TX, y=TY, segments=8, top=0.12)
    kit.blob(BALL_R, BALL_R, GOLD, x=TX, y=TY, z=BALL_Z, segments=16, steps=8)
    kit.cylinder(0.08, BALL_Z, POLE_TOP, DARK, x=TX, y=TY, segments=6, top=0.05)
    length, band, top = FLAG
    kit.box(TX - 0.08 - length, TY - 0.05, top - band, TX - 0.08, TY + 0.05, top, BLUE)
    kit.box(TX - 0.08 - length, TY - 0.05, top - 2 * band, TX - 0.08, TY + 0.05, top - band, GOLD)


kit.carve(block_body, block_cuts)
fronts()
stair()
attic()
roof()
letters()
tower()

kit.finish("chernivtsi_town_hall")
