import math
from contextlib import contextmanager

import kit

WALL, WALL_SHADE, TRIM, ROOF, GILT, VOID = "azure", "azure_shade", "marble", "verde_dark", "gilt", "void"

AXIS = (-0.2, -0.7)

GATE_X, BAY_X, GATE_Y, END_Y = 6.3, 5.9, 5.8, 9.15
PORTAL_Y, PORTAL_OUT = 3.5, 0.15
PILASTER_OUT = 0.2
CORNER_W, INNER_Y = 1.1, (4.4, 5.8)
GATE_W, GATE_SPRING = 3.4, 3.7
BAY_WINDOWS = [(1.7, 3.3), (5.2, 6.6)]
ICONS = [(-1.85, 1.0, 8.4, 9.6), (0.0, 1.25, 8.2, 9.7), (1.85, 1.0, 8.4, 9.6)]
T1_FRIEZE, T1_CORNICE, T1_TOP = 10.4, 11.6, 12.3
T1_ROOF = 13.8

T2_HALF, T2_TOP = 5.65, 25.6
T2_FRIEZE, T2_CORNICE = 24.0, 24.9
T2_INNER = (1.35, 2.15)
BELL_W, BELL_SILL, BELL_SPRING = 1.9, 16.6, 20.95
STRING = (16.25, 16.55)
SIDE_U, SIDE_W, SIDE_SILL, SIDE_HEAD = 3.3, 0.9, 20.6, 22.1
PEDIMENT = (1.6, 22.3, 23.8)
T2_ROOF = 26.3

T3_HALF, T3_FRIEZE, T3_CORNICE, T3_TOP = 4.8, 30.6, 31.4, 32.1
CLOCK_Z, CLOCK_R = 29.0, 1.25
PANEL_U, PANEL_Z = (2.25, 3.0), (26.4, 30.0)

DOME = [(4.1, 32.05), (4.2, 32.5), (4.28, 33.2), (4.3, 33.9), (4.18, 34.6), (3.9, 35.15), (3.55, 35.6), (3.05, 36.0), (2.5, 36.35), (2.05, 36.6), (1.85, 36.75)]
LANTERN = [(1.7, 36.75), (1.7, 38.6)]
FLARE = [(1.65, 38.55), (2.1, 38.85), (2.1, 39.1), (1.8, 39.2)]
CUPOLA = [(1.8, 39.2), (1.75, 39.7), (1.7, 40.2), (1.5, 40.75), (1.1, 41.3), (0.7, 41.75), (0.55, 41.95), (0.9, 42.05), (0.95, 42.25), (0.6, 42.4)]
BULB = [(0.6, 42.4), (0.85, 42.7), (0.97, 43.2), (0.95, 43.6), (0.8, 44.05), (0.5, 44.45), (0.25, 44.75), (0.18, 44.85)]
SPIRE_TOP, CROSS_BAR, CROSS_TOP, CROSS_SPAN, CROSS_THICK = 45.6, 47.0, 48.28, 2.1, 0.45


def rect(u0, u1, z0, z1):
    return [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]


def square(h):
    return [(-h, -h), (h, -h), (h, h), (-h, h)]


# Inside: u along face k (k quarter turns clockwise from the +y face) from its centre, y out of it, z up.
@contextmanager
def face(k, half):
    with kit.frame(turn=90.0 * k), kit.side((-half, half), (half, half)), kit.frame(x=half):
        yield


# Inside: u along the gate front (s = 1 toward the square, -1 into the court) from its centre, y out of it at x = s * out.
@contextmanager
def front(s, out):
    with kit.frame(turn=90.0 if s > 0 else 270.0), kit.side((-END_Y, out), (END_Y, out)), kit.frame(x=END_Y):
        yield


def tier1_body():
    kit.box(-BAY_X, -END_Y, 0.0, BAY_X, END_Y, T1_FRIEZE + 0.1, WALL)
    kit.box(-GATE_X, -GATE_Y, 0.0, GATE_X, GATE_Y, T1_FRIEZE + 0.1, WALL)
    kit.box(-GATE_X - PORTAL_OUT, -PORTAL_Y, 0.0, GATE_X + PORTAL_OUT, PORTAL_Y, T1_FRIEZE + 0.1, TRIM)


def tier1_cuts():
    kit.prism(kit.opening(GATE_W, -1.0, GATE_SPRING, GATE_SPRING + GATE_W / 2), -GATE_X - 2.0, GATE_X + 2.0, VOID, axis="x")
    for s in (1, -1):
        with front(s, GATE_X + PORTAL_OUT):
            for u, width, sill, spring in ICONS:
                kit.hole(kit.opening(width, sill, spring, spring + width / 2, u=u), 0.35, TRIM, GILT)
        with front(s, BAY_X):
            for u in (-7.0, 7.0):
                for sill, head in BAY_WINDOWS:
                    kit.hole(kit.opening(0.95, sill, head, head, u=u), 0.45, TRIM, VOID)


def tier1():
    kit.carve(tier1_body, tier1_cuts)
    for s in (1, -1):
        with front(s, GATE_X + PORTAL_OUT):
            for u, width, sill, spring in ICONS:
                kit.surround(kit.opening(width, sill, spring, spring + width / 2, u=u), 0.18, 0.1, TRIM)
        with front(s, BAY_X):
            for u in (-7.0, 7.0):
                for sill, head in BAY_WINDOWS:
                    kit.surround(kit.opening(0.95, sill, head, head, u=u), 0.2, 0.1, TRIM)
    for sx in (1, -1):
        for sy in (1, -1):
            kit.box(
                min(sx * (BAY_X - CORNER_W), sx * (BAY_X + PILASTER_OUT)),
                min(sy * (END_Y - CORNER_W), sy * END_Y),
                0.0,
                max(sx * (BAY_X - CORNER_W), sx * (BAY_X + PILASTER_OUT)),
                max(sy * (END_Y - CORNER_W), sy * END_Y),
                T1_FRIEZE,
                TRIM,
            )
            y0, y1 = INNER_Y
            kit.box(
                min(sx * (GATE_X - 0.3), sx * (GATE_X + PILASTER_OUT)),
                min(sy * y0, sy * y1),
                0.0,
                max(sx * (GATE_X - 0.3), sx * (GATE_X + PILASTER_OUT)),
                max(sy * y0, sy * y1),
                T1_FRIEZE,
                TRIM,
            )
    plan = [
        (-BAY_X, -END_Y), (BAY_X, -END_Y), (BAY_X, -GATE_Y), (GATE_X, -GATE_Y), (GATE_X, GATE_Y), (BAY_X, GATE_Y),
        (BAY_X, END_Y), (-BAY_X, END_Y), (-BAY_X, GATE_Y), (-GATE_X, GATE_Y), (-GATE_X, -GATE_Y), (-BAY_X, -GATE_Y),
    ]
    kit.prism(clamp(kit.offset(plan, PILASTER_OUT)), T1_FRIEZE, T1_CORNICE, TRIM)
    kit.prism(clamp(kit.offset(plan, 0.5)), T1_CORNICE, T1_TOP, TRIM, cap=ROOF)
    base = square_ring(BAY_X + 0.25, END_Y, T1_TOP)
    top = square_ring(T2_HALF, T2_HALF, T1_ROOF)
    kit.loft([base, top], ROOF, smooth=False)


def clamp(points):
    return [(x, max(-END_Y, min(END_Y, y))) for x, y in points]


def square_ring(hx, hy, z):
    return (z, [(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)])


def tier2_body():
    kit.box(-T2_HALF, -T2_HALF, T1_TOP - 0.5, T2_HALF, T2_HALF, T2_FRIEZE + 0.1, WALL)


def tier2_cuts():
    for k in range(4):
        with face(k, T2_HALF):
            kit.hole(kit.opening(BELL_W, BELL_SILL, BELL_SPRING, BELL_SPRING + BELL_W / 2), 1.2, WALL_SHADE, VOID)
            for u in (-SIDE_U, SIDE_U):
                kit.hole(kit.opening(SIDE_W, SIDE_SILL, SIDE_HEAD, SIDE_HEAD, u=u), 0.4, TRIM, VOID)


def cross_relief(u, z, out):
    kit.relief(u - 0.18, u + 0.18, z, z + 1.6, out, TRIM)
    kit.relief(u - 0.55, u + 0.55, z + 0.85, z + 1.2, out, TRIM)


def tier2():
    kit.carve(tier2_body, tier2_cuts)
    for k in range(4):
        with face(k, T2_HALF):
            kit.surround(kit.opening(BELL_W, BELL_SILL, BELL_SPRING, BELL_SPRING + BELL_W / 2), 0.3, 0.12, TRIM)
            kit.box(-BELL_W / 2, -0.6, BELL_SILL, BELL_W / 2, -0.3, BELL_SILL + 1.0, TRIM)
            for u in (-SIDE_U, SIDE_U):
                kit.surround(kit.opening(SIDE_W, SIDE_SILL, SIDE_HEAD, SIDE_HEAD, u=u), 0.2, 0.1, TRIM)
                cross_relief(u, 17.2, 0.1)
            for u0, u1 in ((-T2_HALF, -T2_INNER[1]), (-T2_INNER[0], T2_INNER[0]), (T2_INNER[1], T2_HALF)):
                kit.relief(u0, u1, *STRING, 0.08, TRIM, bottom=True)
            for s in (1, -1):
                u0, u1 = T2_INNER
                kit.relief(min(s * u0, s * u1), max(s * u0, s * u1), T1_ROOF - 0.3, T2_FRIEZE, 0.18, TRIM)
            half, z0, z1 = PEDIMENT
            kit.prism([(-half, z0), (half, z0), (0.0, z1)], -0.05, 0.25, TRIM, axis="y")
    for sx in (1, -1):
        for sy in (1, -1):
            a, b = T2_HALF - CORNER_W, T2_HALF + 0.18
            kit.box(min(sx * a, sx * b), min(sy * a, sy * b), T1_ROOF - 0.3, max(sx * a, sx * b), max(sy * a, sy * b), T2_FRIEZE, TRIM)
    kit.prism(square(T2_HALF + 0.18), T2_FRIEZE, T2_CORNICE, TRIM)
    kit.prism(square(T2_HALF + 0.5), T2_CORNICE, T2_TOP, TRIM, cap=ROOF)
    kit.loft([square_ring(T2_HALF + 0.3, T2_HALF + 0.3, T2_TOP), square_ring(T3_HALF, T3_HALF, T2_ROOF)], ROOF, smooth=False)


def star(r, z, points=12, inner=0.62):
    out = []
    for i in range(2 * points):
        rr = r if i % 2 == 0 else r * inner
        t = math.pi * i / points
        out.append((rr * math.sin(t), z + rr * math.cos(t)))
    return out


def tier3():
    kit.box(-T3_HALF, -T3_HALF, T2_TOP - 0.5, T3_HALF, T3_HALF, T3_FRIEZE + 0.1, WALL)
    for k in range(4):
        with face(k, T3_HALF):
            kit.prism(star(CLOCK_R, CLOCK_Z), -0.05, 0.12, TRIM, axis="y")
            kit.prism([(0.3 * math.sin(2 * math.pi * i / 10), CLOCK_Z + 0.3 * math.cos(2 * math.pi * i / 10)) for i in range(10)], 0.1, 0.2, VOID, axis="y")
            kit.surround([(0.8 * math.sin(2 * math.pi * i / 24), CLOCK_Z + 0.8 * math.cos(2 * math.pi * i / 24)) for i in range(24)], 0.22, 0.17, VOID, back=0.1)
            kit.relief(-0.9, 0.9, 26.6, 27.2, 0.1, TRIM, bottom=True)
            for s in (1, -1):
                u0, u1 = PANEL_U
                kit.surround(rect(min(s * u0, s * u1), max(s * u0, s * u1), *PANEL_Z), 0.15, 0.1, TRIM)
    for sx in (1, -1):
        for sy in (1, -1):
            a, b = T3_HALF - 1.0, T3_HALF + 0.15
            kit.box(min(sx * a, sx * b), min(sy * a, sy * b), T2_ROOF - 0.3, max(sx * a, sx * b), max(sy * a, sy * b), T3_FRIEZE, TRIM)
    kit.prism(square(T3_HALF + 0.15), T3_FRIEZE, T3_CORNICE, TRIM)
    kit.prism(square(T3_HALF + 0.45), T3_CORNICE, T3_TOP, TRIM, cap=GILT)


def crown():
    with kit.frame(turn=22.5):
        kit.lathe(DOME, GILT, segments=8)
        kit.ribs(DOME[1:-1], 8, 0.22, 0.12, GILT, start=0.0)
        kit.lathe(LANTERN, TRIM, segments=8, smooth=False)
        r, z0 = LANTERN[0]
        z1 = LANTERN[1][1]
        for k in range(8):
            t = 2 * math.pi * k / 8
            kit.bar((r * math.cos(t), r * math.sin(t), z0), (r * math.cos(t), r * math.sin(t), z1), 0.14, GILT, sides=4, capped=False)
        kit.lathe([(r + 0.15, z0 - 0.05), (r + 0.15, z0 + 0.3)], GILT, segments=8)
        kit.lathe(FLARE, GILT, segments=8)
        kit.lathe(CUPOLA, GILT, segments=8)
    kit.lathe(BULB, GILT, segments=16)
    kit.cylinder(0.2, BULB[-1][1] - 0.1, SPIRE_TOP, GILT, segments=8, top=0.16)
    t = CROSS_THICK / 2
    kit.box(-t, -t, SPIRE_TOP - 0.1, t, t, CROSS_TOP, GILT)
    kit.box(-t, -CROSS_SPAN / 2, CROSS_BAR - t, t, CROSS_SPAN / 2, CROSS_BAR + t, GILT)


with kit.frame(*AXIS):
    tier1()
    tier2()
    tier3()
    crown()

kit.finish("st_michaels_bell_tower")
