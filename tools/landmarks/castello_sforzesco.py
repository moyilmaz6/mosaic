import math

import kit

BRICK, RECESS, ROOF, STONE, PLASTER, VOID, CUPOLA = (
    "brick_red", "brick_red_shade", "terracotta", "concrete", "ochre", "void", "anthracite",
)

SCARP = 4.5
LEDGE = 0.3
PROUD = 0.9
SKIN = 0.15
OVER = 1.1
PITCH = 0.47

CURTAIN = 19.0
PALACE = 20.5
INNER_LOW, INNER_HIGH = 11.0, 15.0
CORNER_TOWER = 28.0

FX, FY = 7.0, 81.75
F_X0, F_X1, F_Y0, F_Y1 = -4.7, 18.7, 73.3, 91.0
F_CORBEL, F_EAVE = 23.6, 34.0
F2, F2_TOP = 5.2, 44.8
F2_RAIL, F2_MERLON = F2_TOP + 1.6, F2_TOP + 2.6
F3, F3_TOP = 3.8, 57.8
LOGGIA_R, LOGGIA_BASE, LOGGIA_TOP = 2.9, 58.4, 62.4

COURT_ROWS = [(0.0, 7.5, 1.8, 1.6, 5.6), (7.5, 13.5, 1.8, 8.6, 12.2), (13.5, PALACE, 1.6, 15.0, 18.4)]
INNER_ROWS = [(0.0, 5.6, 1.8, 1.0, 4.6), (5.6, INNER_LOW, 1.4, 6.8, 9.6)]
PORTICO = (0.0, 7.5, 3.8, 0.0, 6.6)


# A straight face from a to b, walked so the outside is on its left: inside frame(), u runs along it, v out, z up.
class Side:
    def __init__(self, a, b):
        self.a = a
        dx, dy = b[0] - a[0], b[1] - a[1]
        self.length = math.hypot(dx, dy)
        self.turn = math.degrees(math.atan2(dx, dy)) - 90.0

    def frame(self):
        return kit.frame(self.a[0], self.a[1], turn=self.turn)


def square(x0, x1, y0, y1):
    corners = [(x0, y1), (x1, y1), (x1, y0), (x0, y0)]
    return [Side(a, b) for a, b in zip(corners, corners[1:] + corners[:1])]


def row(side, z0, z1, width, sill, head, colour, shade, pitch, v=SKIN, depth=0.6, arch=True, segments=4):
    count = max(1, round(side.length / pitch))
    with side.frame():
        line = kit.Line((0.0, v), (side.length, v))
        kit.openings(line, count, z0, z1, width, sill, head, colour, shade, depth=depth, back=max(0.3, v + 0.3 - depth), arch=arch, segments=segments)


def spans(length, gaps):
    edges, u = [], 0.0
    for g0, g1 in sorted(gaps):
        edges.append((u, g0))
        u = g1
    edges.append((u, length))
    return [(a, b) for a, b in edges if b - a > 0.05]


# Corbels under a band, their tops and backs hidden in it and in the wall.
def corbels(u0, u1, z0, z1, reach, pitch, width=0.8):
    count = max(1, round((u1 - u0) / pitch))
    step = (u1 - u0) / count
    for k in range(count):
        a, b = u0 + (k + 0.5) * step - width / 2, u0 + (k + 0.5) * step + width / 2
        kit.face([(a, reach, z0), (b, reach, z0), (b, reach, z1), (a, reach, z1)], (0, 1, 0), RECESS)
        kit.face([(a, 0.0, z0), (b, 0.0, z0), (b, reach, z0), (a, reach, z0)], (0, 0, -1), RECESS)
        kit.face([(a, 0.0, z0), (a, reach, z0), (a, reach, z1), (a, 0.0, z1)], (-1, 0, 0), RECESS)
        kit.face([(b, 0.0, z0), (b, reach, z0), (b, reach, z1), (b, 0.0, z1)], (1, 0, 0), RECESS)


# A band u0..u1 standing `proud` off the face from z0 to the eave: a parapet, merlons between dark gaps, a lintel under the roof.
def gallery(u0, u1, z0, eave, proud, pitch, gap=1.3, sill=0.8, lintel=1.0, depth=0.5):
    zs, zh, back = z0 + sill, eave - lintel, proud - depth
    count = max(1, round((u1 - u0) / pitch))
    step = (u1 - u0) / count
    kit.face([(u0, 0.0, z0), (u1, 0.0, z0), (u1, proud, z0), (u0, proud, z0)], (0, 0, -1), BRICK)
    kit.face([(u0, proud, z0), (u1, proud, z0), (u1, proud, zs), (u0, proud, zs)], (0, 1, 0), BRICK)
    kit.face([(u0, back, zs), (u1, back, zs), (u1, proud, zs), (u0, proud, zs)], (0, 0, 1), BRICK)
    kit.face([(u0, back, zs), (u1, back, zs), (u1, back, zh), (u0, back, zh)], (0, 1, 0), VOID)
    kit.face([(u0, back, zh), (u1, back, zh), (u1, proud, zh), (u0, proud, zh)], (0, 0, -1), BRICK)
    kit.face([(u0, proud, zh), (u1, proud, zh), (u1, proud, eave), (u0, proud, eave)], (0, 1, 0), BRICK)
    kit.face([(u0, 0.0, eave), (u1, 0.0, eave), (u1, proud, eave), (u0, proud, eave)], (0, 0, 1), BRICK)
    end = [(0.0, z0), (proud, z0), (proud, zs), (back, zs), (back, zh), (proud, zh), (proud, eave), (0.0, eave)]
    for u, toward in ((u0, -1), (u1, 1)):
        kit.face([(u, v, z) for v, z in end], (toward, 0, 0), BRICK)
    edges = [u0] + [e for k in range(count) for e in (u0 + (k + 0.5) * step - gap / 2, u0 + (k + 0.5) * step + gap / 2)] + [u1]
    for a, b in zip(edges[::2], edges[1::2]):
        kit.face([(a, proud, zs), (b, proud, zs), (b, proud, zh), (a, proud, zh)], (0, 1, 0), BRICK)
        for u, toward in ((a, -1), (b, 1)):
            if u0 < u < u1:
                kit.face([(u, back, zs), (u, proud, zs), (u, proud, zh), (u, back, zh)], (toward, 0, 0), BRICK)


# The fortress dress of a brick face: a stone scarp, corbels, and the roofed gallery of merlon gaps up to the eave.
def dress(side, eave, base=True, windows=0.0, gates=()):
    gaps = [(u - w / 2 - 0.3, u + w / 2 + 0.3) for u, w, _ in gates]
    z0 = eave - 4.0
    with side.frame():
        if base:
            for u0, u1 in spans(side.length, gaps):
                kit.box(u0, -0.5, 0.0, u1, LEDGE, SCARP, STONE)
        gallery(0.0, side.length, z0, eave, PROUD, 3.1)
        corbels(0.0, side.length, z0 - 1.5, z0, PROUD - 0.1, 2.4, 0.9)
        for u, width, head in gates:
            line = kit.Line((u - width / 2 - 0.3, LEDGE + 0.05), (u + width / 2 + 0.3, LEDGE + 0.05))
            kit.openings(line, 1, 0.0, head + 1.2, width, 0.0, head, BRICK, VOID, depth=2.0, back=0.4, arch=True, segments=8)
    if windows:
        row(side, 6.5, 13.5, 2.2, 8.0, 12.6, BRICK, VOID, windows)


def court(side, rows, pitch=5.5, portico=False):
    for i, (z0, z1, width, sill, head) in enumerate(rows):
        if portico and i == 0:
            row(side, *PORTICO, PLASTER, VOID, 4.6, depth=3.0)
        else:
            row(side, z0, z1, width, sill, head, PLASTER, RECESS, pitch)


# A rectangle of walls to z1, its faces coloured south, east, north, west.
def block(x0, x1, y0, y1, z1, faces):
    kit.prism([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], 0.0, z1, faces[0], edges=list(faces))


def hipped(x0, x1, y0, y1, eave, over=OVER):
    rise = PITCH * (min(x1 - x0, y1 - y0) / 2 + over)
    kit.hip(x0 - over, x1 + over, y0 - over, y1 + over, eave, rise, ROOF)


# A one-sided roof over x0..x1 rising from z_low at y0 to z_high at y1, on walls of `wall`.
def lean(x0, x1, y0, y1, z_low, z_high, wall):
    kit.prism([(y0, 0.0), (y1, 0.0), (y1, z_high), (y0, z_low)], x0, x1, wall, axis="x", edges=[wall, wall, ROOF, wall])


# A crown round a square body: corbels from `corbel`, a band `over` proud with gaps, up to the eave.
def crown(x0, x1, y0, y1, corbel, eave, over, pitch=2.8, sill=0.8, lintel=1.0):
    z0 = corbel + 1.8
    for side in square(x0, x1, y0, y1):
        with side.frame():
            gallery(-over, side.length + over, z0, eave, over, pitch, sill=sill, lintel=lintel)
            corbels(0.0, side.length, corbel, z0, over - 0.1, 1.6, 0.7)


def front():
    block(-79.8, 93.4, 83.0, 90.5, CURTAIN, (BRICK,) * 4)
    hipped(-79.8, 93.4, 83.0, 90.5, CURTAIN, OVER + 0.2)
    for a, b in (((-74.4, 90.5), (F_X0, 90.5)), ((F_X1, 90.5), (90.7, 90.5))):
        dress(Side(a, b), CURTAIN)
    for a, b in (((93.4, 83.0), (F_X1, 83.0)), ((F_X0, 83.0), (-79.8, 83.0))):
        dress(Side(a, b), CURTAIN, base=False)

    lean(-79.8, F_X0, 74.2, 83.0, INNER_LOW, INNER_HIGH, PLASTER)
    lean(-79.8, -66.5, 70.9, 83.0, INNER_LOW - 0.4, INNER_HIGH, PLASTER)
    lean(F_X1, 93.4, 74.0, 83.0, INNER_LOW, INNER_HIGH, PLASTER)
    for a, b in (((F_X0, 74.2), (-66.5, 74.2)), ((-66.5, 70.9), (-79.8, 70.9)), ((84.3, 74.0), (F_X1, 74.0))):
        court(Side(a, b), INNER_ROWS, pitch=5.0)


def sides():
    block(-86.2, -79.8, -26.0, 80.9, CURTAIN, (BRICK,) * 4)
    hipped(-86.2, -79.8, -26.0, 80.9, CURTAIN, OVER + 0.2)
    dress(Side((-86.2, -26.0), (-86.2, 80.0)), CURTAIN, gates=[(65.0, 4.4, 8.0)])
    dress(Side((-79.8, 70.9), (-79.8, -26.0)), CURTAIN, base=False)

    block(93.4, 101.0, -23.6, 83.0, CURTAIN, (BRICK,) * 4)
    hipped(93.4, 101.0, -23.6, 83.0, CURTAIN, OVER + 0.2)
    dress(Side((101.0, 80.0), (101.0, -23.6)), CURTAIN, gates=[(81.5, 4.4, 8.0)])
    dress(Side((93.4, -23.6), (93.4, 83.0)), CURTAIN, base=False)

    kit.prism([(84.3, 0.0), (93.4, 0.0), (93.4, INNER_HIGH), (84.3, INNER_LOW)], -4.0, 74.0, PLASTER, axis="y", edges=[PLASTER, PLASTER, ROOF, PLASTER])
    court(Side((84.3, -4.0), (84.3, 74.0)), INNER_ROWS, pitch=5.0)
    court(Side((93.4, -4.0), (84.3, -4.0)), INNER_ROWS, pitch=5.0)


def torrione(x, y, r, rc=12.4):
    kit.lathe(
        [(r, 0.0, STONE), (r, 24.2, STONE), (r + 0.5, 24.2, STONE), (r + 0.5, 25.0, STONE), (r, 25.0, BRICK), (r, 32.6, BRICK), (0.0, 32.6, BRICK)],
        STONE, x, y, segments=64,
    )
    count = round(2 * math.pi * r / 1.9)
    for k in range(count):
        a = 2 * math.pi * (k + 0.5) / count
        with kit.frame(x + r * math.cos(a), y + r * math.sin(a), turn=90.0 - math.degrees(a)):
            kit.box(-0.4, -0.3, 25.0, 0.4, rc - r - 0.1, 27.0, RECESS)
    kit.openings(kit.Arc(rc, x=x, y=y), round(2 * math.pi * rc / 3.3), 27.0, 32.6, 1.3, 28.6, 31.4, BRICK, VOID, depth=0.6, back=rc - r - 0.3)
    kit.lathe([(rc + 0.6, 32.4, ROOF), (0.0, 36.6, ROOF)], ROOF, x, y, segments=64)
    kit.lathe([(1.3, 35.8, BRICK), (1.3, 38.0, BRICK), (1.8, 38.0, ROOF), (0.0, 40.6, ROOF)], BRICK, x, y, segments=16)


def filarete():
    kit.box(F_X0, F_Y0, 0.0, F_X1, F_Y1, F_EAVE, BRICK)
    crown(F_X0, F_X1, F_Y0, F_Y1, F_CORBEL, F_EAVE, 1.1, sill=3.6, lintel=1.4)
    kit.hip(F_X0 - 1.9, F_X1 + 1.9, F_Y0 - 1.9, F_Y1 + 1.9, F_EAVE, 3.0, ROOF)
    middle = (F_X1 - F_X0) / 2
    for side in (Side((F_X0, F_Y1), (F_X1, F_Y1)), Side((F_X1, F_Y0), (F_X0, F_Y0))):
        with side.frame():
            line = kit.Line((middle - 3.6, 0.2), (middle + 3.6, 0.2))
            kit.openings(line, 1, 0.0, 11.5, 5.0, 0.0, 9.6, BRICK, VOID, depth=2.6, back=0.4, arch=True, segments=10)
    with Side((F_X0, F_Y1), (F_X1, F_Y1)).frame():
        kit.box(middle - 1.8, 0.0, 18.2, middle + 1.8, 0.35, 22.6, STONE)
        for s in (-1, 1):
            kit.box(middle + s * 4.4 - 1.3, 0.0, 19.0, middle + s * 4.4 + 1.3, 0.3, 21.8, STONE)
    with Side((F_X1, F_Y0), (F_X0, F_Y0)).frame():
        kit.box(middle - 3.4, 0.0, 12.2, middle + 3.4, 0.3, 20.6, STONE)
        line = kit.Line((middle - 2.6, 0.35), (middle + 2.6, 0.35))
        kit.openings(line, 1, 12.8, 20.0, 3.4, 13.6, 19.2, STONE, VOID, depth=0.8, back=0.3, arch=True, segments=8)

    x0, x1, y0, y1 = FX - F2, FX + F2, FY - F2, FY + F2
    kit.box(x0, y0, F_EAVE, x1, y1, F2_TOP, BRICK)
    kit.box(x0 - 0.6, y0 - 0.6, F2_RAIL, x1 + 0.6, y1 + 0.6, F2_MERLON, BRICK)
    for side in square(x0, x1, y0, y1):
        with side.frame():
            corbels(0.0, side.length, F2_TOP, F2_RAIL, 0.5, 1.4, 0.6)
            n = 4
            step = (side.length + 1.2) / n
            for k in range(n):
                u = -0.6 + (k + 0.5) * step
                notch = [(u - 0.6, F2_MERLON), (u + 0.6, F2_MERLON), (u + 0.6, F2_MERLON + 2.0), (u, F2_MERLON + 1.4), (u - 0.6, F2_MERLON + 2.0)]
                kit.prism(notch, 0.0, 0.6, BRICK, axis="y")
    for cx, cy in ((x0, y0), (x1, y0), (x1, y1), (x0, y1)):
        kit.box(cx - 0.9, cy - 0.9, F2_RAIL, cx + 0.9, cy + 0.9, F2_MERLON + 2.6, BRICK)
    clock = [(FX + 1.8 * math.cos(math.radians(a)), 40.4 + 1.8 * math.sin(math.radians(a))) for a in range(0, 360, 15)]
    kit.prism(clock, y1, y1 + 0.3, STONE, axis="y")
    kit.box(FX - 1.3, y0 - 0.3, 38.8, FX + 1.3, y0, 42.2, STONE)

    x0, x1, y0, y1 = FX - F3, FX + F3, FY - F3, FY + F3
    kit.box(x0, y0, F2_TOP, x1, y1, F3_TOP, BRICK)
    for side in square(x0, x1, y0, y1):
        u = side.length / 2
        with side.frame():
            line = kit.Line((u - 2.0, SKIN), (u + 2.0, SKIN))
            kit.openings(line, 1, F2_MERLON + 1.0, F3_TOP - 0.6, 2.8, F2_MERLON + 2.0, F3_TOP - 1.4, BRICK, VOID, depth=1.0, back=0.3, arch=True, segments=8)
    kit.box(x0 - 0.4, y0 - 0.4, F3_TOP, x1 + 0.4, y1 + 0.4, LOGGIA_BASE, STONE)

    octagon = [(FX + LOGGIA_R * math.cos(math.radians(22.5 + 45 * k)), FY + LOGGIA_R * math.sin(math.radians(22.5 + 45 * k))) for k in range(8)]
    for k in range(8):
        side = Side(octagon[(k + 1) % 8], octagon[k])
        with side.frame():
            line = kit.Line((0.0, 0.0), (side.length, 0.0))
            kit.openings(line, 1, LOGGIA_BASE, LOGGIA_TOP, 1.3, LOGGIA_BASE + 0.8, LOGGIA_TOP - 0.6, BRICK, VOID, depth=0.8, back=0.2, arch=True, segments=6)
    kit.cylinder(LOGGIA_R - 1.1, LOGGIA_BASE, LOGGIA_TOP, BRICK, FX, FY, segments=8, smooth=False)
    kit.lathe([(LOGGIA_R + 0.35, LOGGIA_TOP, STONE), (LOGGIA_R + 0.35, LOGGIA_TOP + 0.5, STONE), (0.0, LOGGIA_TOP + 0.5, STONE)], STONE, FX, FY, segments=8, smooth=False)
    kit.dome(2.7, LOGGIA_TOP + 0.5, 2.6, CUPOLA, FX, FY, segments=32, steps=8)
    spike = [(0.45, LOGGIA_TOP + 3.0, CUPOLA), (0.45, LOGGIA_TOP + 3.6, CUPOLA), (0.2, LOGGIA_TOP + 3.6, CUPOLA), (0.0, LOGGIA_TOP + 6.2, CUPOLA)]
    kit.lathe(spike, CUPOLA, FX, FY, segments=8)


def corner_tower(x0, x1, y0, y1, outer):
    kit.box(x0, y0, 0.0, x1, y1, CORNER_TOWER, BRICK)
    crown(x0, x1, y0, y1, CORNER_TOWER - 6.0, CORNER_TOWER, 0.8, pitch=3.0)
    hipped(x0, x1, y0, y1, CORNER_TOWER, 1.5)
    for k, side in enumerate(square(x0, x1, y0, y1)):
        with side.frame():
            kit.box(0.0, -0.5, 0.0, side.length, LEDGE, 6.5, STONE)
        if k in outer:
            row(side, 7.0, 18.5, 3.0, 9.0, 17.0, BRICK, VOID, side.length / 2, v=LEDGE + SKIN)


def wing(x0, x1, y0, y1, faces, eave=PALACE):
    block(x0, x1, y0, y1, eave, faces)
    hipped(x0, x1, y0, y1, eave)


def palaces():
    wing(-85.8, 3.6, -42.8, -26.0, (PLASTER, BRICK, BRICK, BRICK))
    wing(3.6, 15.7, -36.6, -26.0, (PLASTER, PLASTER, BRICK, BRICK))
    wing(15.7, 25.0, -30.4, -26.0, (PLASTER, BRICK, BRICK, BRICK))
    wing(-86.4, -58.7, -76.5, -26.5, (BRICK, PLASTER, BRICK, BRICK))
    wing(-67.0, -14.2, -96.6, -68.6, (BRICK, BRICK, PLASTER, BRICK))
    wing(-14.4, 1.4, -80.6, -68.6, (BRICK, PLASTER, PLASTER, BRICK))
    wing(-8.7, 2.7, -91.7, -80.6, (BRICK,) * 4)
    block(-14.0, 28.5, -96.7, -91.7, 17.0, (BRICK,) * 4)
    hipped(-14.0, 28.5, -96.7, -91.7, 17.0, 0.6)
    block(1.5, 27.1, -80.5, -78.2, 13.5, (BRICK, BRICK, PLASTER, BRICK))

    wing(35.1, 100.0, -36.7, -23.5, (PLASTER, BRICK, BRICK, BRICK))
    wing(27.1, 40.4, -82.3, -29.6, (BRICK, PLASTER, BRICK, PLASTER))
    wing(75.3, 100.5, -96.0, -24.0, (BRICK, BRICK, BRICK, PLASTER))
    wing(28.5, 100.0, -96.6, -71.8, (BRICK, BRICK, PLASTER, BRICK))

    corner_tower(-90.0, -66.2, -99.8, -76.2, (2, 3))
    corner_tower(79.7, 103.8, -100.2, -76.0, (1, 2))

    kit.box(24.8, -29.7, 0.0, 35.2, -21.7, 37.6, BRICK)
    crown(24.8, 35.2, -29.7, -21.7, 29.0, 37.6, 1.2, pitch=2.6, sill=2.6, lintel=1.2)
    hipped(24.8, 35.2, -29.7, -21.7, 37.6, 1.8)

    wing(1.2, 15.0, -26.0, -15.2, (BRICK,) * 4, eave=15.0)

    for a, b, eave, windows in (
        ((-86.3, -76.2), (-86.3, -26.0), PALACE, 9.0),
        ((100.5, -23.6), (100.5, -76.0), PALACE, 9.0),
        ((79.7, -96.6), (28.5, -96.6), PALACE, 9.0),
        ((-14.0, -96.7), (-66.2, -96.6), PALACE, 9.0),
        ((-79.8, -26.0), (1.2, -26.0), PALACE, 9.0),
        ((36.6, -23.5), (93.4, -23.5), PALACE, 9.0),
        ((1.2, -26.0), (1.2, -15.2), 15.0, 0.0),
        ((1.2, -15.2), (15.0, -15.2), 15.0, 0.0),
        ((15.0, -15.2), (15.0, -26.0), 15.0, 0.0),
    ):
        dress(Side(a, b), eave, windows=windows)
    dress(Side((28.5, -96.7), (-14.0, -96.7)), 17.0, gates=[(21.5, 4.0, 7.5)])

    for a, b, portico in (
        ((3.6, -42.8), (-58.7, -42.8), False),
        ((-58.7, -42.8), (-58.7, -68.6), True),
        ((-58.7, -68.6), (1.4, -68.6), False),
        ((1.4, -68.6), (1.4, -78.2), False),
        ((15.7, -36.6), (3.6, -36.6), False),
        ((15.7, -30.4), (15.7, -36.6), False),
        ((27.1, -78.2), (27.1, -31.1), False),
        ((75.3, -36.7), (40.4, -36.7), False),
        ((75.3, -71.8), (75.3, -36.7), True),
        ((40.4, -71.8), (75.3, -71.8), True),
        ((40.4, -36.7), (40.4, -71.8), False),
    ):
        court(Side(a, b), COURT_ROWS, portico=portico)
    court(Side((1.5, -78.2), (27.1, -78.2)), COURT_ROWS[:2])


def ponticella():
    block(-110.3, -86.4, -84.0, -73.0, 9.5, (BRICK,) * 4)
    hipped(-110.3, -86.4, -84.0, -73.0, 9.5, 0.6)
    north = Side((-110.3, -73.0), (-86.4, -73.0))
    for side in (north, Side((-86.4, -84.0), (-110.3, -84.0))):
        row(side, 0.0, 5.5, 4.6, 0.0, 5.0, BRICK, VOID, side.length / 3, depth=1.6)
    row(north, 5.5, 9.5, 1.6, 6.0, 9.0, STONE, VOID, 2.6, v=0.3, depth=1.2, arch=False)


def rivellino():
    outline = [(103.3, -9.6), (118.8, -9.0), (119.2, -5.5), (139.4, 0.4), (134.6, 15.9), (123.7, 16.0), (122.5, 7.2), (119.1, 6.1), (103.4, 5.0)]
    kit.prism(outline, 0.0, 13.0, BRICK)
    kit.prism(kit.offset(outline, 0.3), 0.0, SCARP, STONE)


front()
sides()
filarete()
torrione(-84.8, 90.0, 10.35)
torrione(100.6, 89.8, 9.85)
palaces()
ponticella()
rivellino()

kit.finish("castello_sforzesco")
