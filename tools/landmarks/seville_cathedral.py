import math

import kit

STONE, SHADE, GLASS, VOID, ROOF, TILE, CUPOLA = "ochre", "ochre_shade", "glass", "void", "concrete", "tile", "lead_pale"

XC, YC = -15.3, -5.4
NAVE, MID, AISLE = 9.0, 19.5, 30.0
N_OUT, S_OUT, S_DEEP, S_DEEP_END = 23.3, -53.6, -61.1, 23.5
FRONT, FRONT_IN = 63.9, 61.5
T_W, T_E, T_N, T_S = 3.4, -14.2, 26.1, -56.6
CROSS_W, CROSS_E, END, EAST = 2.7, -13.5, -46.9, -55.2
WEST_LINES = [CROSS_W + k * (FRONT_IN - CROSS_W) / 5 for k in range(6)]
EAST_LINES = [CROSS_E - k * (CROSS_E - END) / 3 for k in range(4)]
BAYS = list(zip(WEST_LINES, WEST_LINES[1:])) + list(zip(EAST_LINES[1:], EAST_LINES))

CHAPEL_TOP, AISLE_TOP, NAVE_TOP, CROSS_TOP = 17.0, 25.4, 36.0, 44.5
CROSS_HALF = 7.3

GIRALDA_X, GIRALDA_Y = 18.05, -48.15

CR_X0, CR_X1, CR_Y0, CR_Y1, CR_TOP = -23.6, -5.5, -63.4, -46.9, 30.0
CR_X, CR_Y = (CR_X0 + CR_X1) / 2, (CR_Y0 + CR_Y1) / 2

PATIO_X0, PATIO_X1, PATIO_Y0, PATIO_Y1 = 23.3, 68.6, -31.6, 46.2
RANGE_TOP, RANGE_OUT = 13.5, 80.2
SAGRARIO = (22.9, 46.2, 80.3, 67.2)
SAGRARIO_TOP = 24.0
DOME_SAGRARIO = (63.2, 57.2)
PERDON = (68.8, 4.1, 80.2, 12.9)

RANGE_SW = 10.5
SACRISTY = (-64.25, -37.45)
CHAPTER = (-62.3, -60.4)


def side_x(s, d):
    return XC + s * d


def wall_box(x0, y0, z0, x1, y1, z1, colour=STONE, top=None):
    kit.box(min(x0, x1), min(y0, y1), z0, max(x0, x1), max(y0, y1), z1, colour, top=top)


def hole(x, y, turn, w, sill, spring, crown, depth=1.0, back=GLASS, reveal=SHADE):
    with kit.frame(x, y, turn=turn):
        kit.hole(kit.opening(w, sill, spring, crown, steps=3), depth, reveal, back)


def rose(x, y, turn, z, r, depth=0.8):
    with kit.frame(x, y, turn=turn):
        kit.hole(kit.trace(kit.Polygon(r + 0.6, 16, y=z)), 0.4, SHADE, SHADE)
        kit.hole(kit.trace(kit.Polygon(r, 16, y=z)), depth, SHADE, GLASS)


def slab(a, b, z0, z1, thick, colour=STONE):
    (ax, ay), (bx, by) = a, b
    length = math.hypot(bx - ax, by - ay)
    px, py = -(by - ay) / length * thick / 2, (bx - ax) / length * thick / 2
    kit.prism([(ax - px, ay - py), (bx - px, by - py), (bx + px, by + py), (ax + px, ay + py)], z0, z1, colour)


# An openwork balustrade on the wall top from a to b at z: a base course, posts `pitch` apart and a rail.
def parapet(a, b, z, pitch=1.9, height=1.4, thick=0.45):
    (ax, ay), (bx, by) = a, b
    length = math.hypot(bx - ax, by - ay)
    if length < 0.5:
        return
    ux, uy = (bx - ax) / length, (by - ay) / length
    slab(a, b, z, z + 0.35, thick)
    slab(a, b, z + height - 0.25, z + height, thick)
    count = max(1, round(length / pitch))
    for k in range(count + 1):
        u = min(max(k * length / count, 0.25), length - 0.25)
        c = (ax + ux * u, ay + uy * u)
        slab((c[0] - ux * 0.25, c[1] - uy * 0.25), (c[0] + ux * 0.25, c[1] + uy * 0.25), z + 0.35, z + height - 0.25, thick)


def loop_parapet(points, z, **kw):
    for a, b in zip(points, points[1:] + points[:1]):
        parapet(a, b, z, **kw)


# A low spherical saucer over the vault of a bay x0..x1, y0..y1, from z, `rise` high.
def saucer(x0, x1, y0, y1, z, rise, inset=0.5, colour=ROOF):
    a, b = (x1 - x0) / 2 - inset, (y1 - y0) / 2 - inset
    r = (a * a + rise * rise) / (2 * rise)
    top = math.asin(a / r)
    profile = [(r * math.sin(top * (1 - i / 3)), z + rise - r + r * math.cos(top * (1 - i / 3))) for i in range(4)]
    kit.lathe(profile, colour, (x0 + x1) / 2, (y0 + y1) / 2, segments=12, squash=b / a)


def flyer(d0, z0, d1, z1, depth=1.3, thick=0.8):
    kit.prism([(d0, z0 - depth), (d1, z1 - depth), (d1, z1), (d0, z0)], -thick / 2, thick / 2, STONE, axis="x")


def pinnacle(x, y, z0, z1, tip, width, spikes=True):
    kit.pinnacle(x, y, z0, z1, tip, width, STONE, spikes=spikes)


def halfround(cx, cy, a, b, toward=-1, steps=8):
    return [(cx + a * math.cos(math.pi * k / steps), cy + toward * b * math.sin(math.pi * k / steps)) for k in range(steps + 1)]


def church():
    wall_box(side_x(-1, NAVE), END, 0.0, side_x(1, NAVE), FRONT, NAVE_TOP, top=ROOF)
    wall_box(T_S, T_E, 0.0, T_N, T_W, NAVE_TOP, top=ROOF)
    wall_box(XC - CROSS_HALF, YC - CROSS_HALF, NAVE_TOP - 1.0, XC + CROSS_HALF, YC + CROSS_HALF, CROSS_TOP, top=ROOF)
    wall_box(side_x(-1, AISLE), END, 0.0, side_x(1, AISLE), FRONT, AISLE_TOP, top=ROOF)
    wall_box(side_x(1, AISLE) - 0.1, GIRALDA_Y, 0.0, N_OUT, FRONT_IN, CHAPEL_TOP, top=ROOF)
    wall_box(S_OUT, EAST, 0.0, side_x(-1, AISLE) + 0.1, FRONT_IN, CHAPEL_TOP, top=ROOF)
    wall_box(S_DEEP, T_W - 0.5, 0.0, S_OUT + 0.1, S_DEEP_END, CHAPEL_TOP, top=ROOF)
    wall_box(S_OUT, EAST, 0.0, CR_X0 + 0.1, END + 0.1, CHAPEL_TOP, top=ROOF)
    wall_box(CR_X1 - 0.1, EAST, 0.0, GIRALDA_X, END + 0.1, CHAPEL_TOP, top=ROOF)


def west_front():
    wall_box(-38.5, FRONT - 0.5, 0.0, 7.6, 67.4, 24.4, top=ROOF)
    for x0, x1 in ((-25.4, -21.7), (-9.0, -5.3)):
        wall_box(x0, 66.0, 0.0, x1, 70.0, 29.0)
    kit.prism([(-21.7, 24.4), (-9.0, 24.4), (XC, 30.5)], 66.6, 67.4, STONE, axis="y")
    wall_box(-53.8, FRONT_IN - 0.5, 0.0, -41.3, 66.3, 20.0, top=ROOF)
    wall_box(10.5, FRONT_IN - 0.5, 0.0, 22.9, 66.6, 20.0, top=ROOF)


def capilla_real():
    wall_box(CR_X0, CR_Y0, 0.0, CR_X1, CR_Y1 + 0.2, CR_TOP, top=ROOF)
    kit.prism(halfround(CR_X, CR_Y0 + 0.2, 7.9, 7.4), 0.0, 24.0, STONE, cap=ROOF)
    kit.prism([(CR_X1 - 0.1, -55.0), (5.4, -55.0), (5.4, -59.8), (4.4, -62.5), (2.3, -64.0), (CR_X1 - 0.1, -64.1)], 0.0, 18.0, STONE, cap=ROOF)
    kit.prism([(-33.9, -55.4), (CR_X0 + 0.1, -55.4), (CR_X0 + 0.1, -64.4), (-31.2, -64.0), (-32.8, -63.0), (-33.6, -60.8)], 0.0, 18.0, STONE, cap=ROOF)
    kit.prism(kit.trace(kit.Polygon(3.4, 16, x=CR_X, y=CR_Y)), 34.5, 39.6, STONE)


def south():
    kit.prism([(S_OUT + 0.1, -15.4), (-80.7, -15.1), (-80.2, -62.8), (-75.0, -67.1), (-42.9, -67.2), (-43.1, EAST + 0.1), (S_OUT + 0.1, EAST + 0.1)], 0.0, 12.0, STONE, cap=ROOF)
    kit.prism([(-53.5, -26.1), (-73.3, -26.2), (-73.3, -29.1), (-75.3, -29.1), (-75.2, -45.8), (-73.2, -45.9), (-73.2, -48.8), (-53.5, -48.5)], 0.0, 20.0, STONE, cap=ROOF)
    wall_box(T_S - 0.1, -12.0, 0.0, -59.0, 0.0, 16.0, top=ROOF)
    wall_box(-81.0, 3.2, 0.0, S_DEEP + 0.1, 23.45, RANGE_SW, top=ROOF)
    wall_box(-81.0, 23.4, 0.0, -66.0, 35.8, RANGE_SW, top=ROOF)
    kit.prism([(-81.0, 35.75), (S_OUT + 0.1, 35.75), (S_OUT + 0.1, 50.9), (-76.7, 50.9), (-81.0, 46.4)], 0.0, RANGE_SW, STONE, cap=ROOF)
    wall_box(-60.4, 50.85, 0.0, S_OUT + 0.1, 63.6, RANGE_SW, top=ROOF)


def patio():
    x0, y0, x1, y1 = SAGRARIO
    wall_box(x0, y0, 0.0, x1, y1, SAGRARIO_TOP, top=ROOF)
    wall_box(PATIO_X1, -47.7, 0.0, RANGE_OUT, PATIO_Y1 + 0.1, RANGE_TOP)
    wall_box(PATIO_X0 + 0.1, GIRALDA_Y, 0.0, PATIO_X1 + 0.1, PATIO_Y0, RANGE_TOP)
    x0, y0, x1, y1 = PERDON
    wall_box(x0, y0, 0.0, x1, y1, 21.0, top=ROOF)
    wall_box(T_N - 0.2, -10.9, 0.0, 27.3, 0.6, 27.0, top=ROOF)
    wall_box(PATIO_X0 - 0.1, -16.2, 0.0, 26.5, T_E + 0.1, 20.0, top=ROOF)
    wall_box(PATIO_X0 - 0.1, T_W - 0.1, 0.0, 26.5, 5.4, 20.0, top=ROOF)
    for y in (-13.1, 2.75):
        kit.prism(kit.trace(kit.Polygon(2.3, 8, start=22.5, x=27.1, y=y)), 0.0, 30.0, STONE, cap=ROOF)


def masses():
    church()
    west_front()
    capilla_real()
    south()
    patio()


def church_cuts():
    for y0, y1 in BAYS:
        y = (y0 + y1) / 2
        for s in (1, -1):
            turn = 90.0 * s
            hole(side_x(s, NAVE), y, turn, 5.0, 27.0, 31.5, 34.6)
            hole(side_x(s, AISLE), y, turn, 4.4, 18.3, 21.6, 24.0, depth=0.9)
        if PATIO_Y0 < y - 2.5 and y + 2.0 < PATIO_Y1:
            hole(N_OUT, y, 90.0, 3.6, 5.5, 11.5, 14.2)
        elif y < PATIO_Y0:
            hole(N_OUT, y, 90.0, 2.8, 14.6, 16.2, 16.8, depth=0.7)
        out = S_DEEP if T_W < y < S_DEEP_END else S_OUT
        hole(out, y, 270.0, 2.8, 12.6, 15.0, 16.4, depth=0.7)
    for s in (1, -1):
        for d in (14.25, 24.75):
            x = side_x(s, d)
            hole(x, T_W, 0.0, 4.4, 27.0, 31.5, 34.6)
            hole(x, T_E, 180.0, 4.4, 27.0, 31.5, 34.6)
            if not CR_X0 - 2.0 < x < CR_X1 + 2.0:
                hole(x, END, 180.0, 4.4, 18.3, 21.6, 24.0, depth=0.9)
        for u in (-3.6, 3.6):
            hole(XC + s * CROSS_HALF, YC + u, 90.0 * s, 3.4, 38.0, 41.4, 43.4, depth=0.8)
            hole(XC + u, YC + s * CROSS_HALF, 90.0 - 90.0 * s, 3.4, 38.0, 41.4, 43.4, depth=0.8)
    rose(T_N, YC, 90.0, 31.3, 3.2)
    rose(T_S, YC, 270.0, 29.5, 4.2)
    hole(-59.0, -6.0, 270.0, 5.6, 0.0, 9.0, 13.0, depth=2.0, back=VOID)
    hole(27.3, -5.15, 90.0, 5.6, 0.0, 12.0, 17.5, depth=2.2, back=VOID)


def front_cuts():
    hole(XC, 67.4, 0.0, 8.0, 0.0, 11.0, 17.5, depth=0.8, back=SHADE)
    hole(XC, 67.4, 0.0, 6.0, 0.0, 9.5, 14.5, depth=2.8, back=VOID)
    hole(XC, FRONT, 0.0, 7.0, 25.4, 30.5, 34.6, depth=1.0)
    for x in (-29.9, -0.6):
        hole(x, 67.4, 0.0, 6.4, 0.0, 9.0, 14.5, depth=0.8, back=SHADE)
        hole(x, 67.4, 0.0, 4.4, 0.0, 7.5, 11.5, depth=2.4, back=VOID)
        hole(x, 67.4, 0.0, 3.4, 15.5, 19.5, 22.0, depth=0.8)
    for x in (-47.5, 16.7):
        hole(x, 66.4, 0.0, 3.0, 6.0, 12.0, 14.5, depth=0.8)


def capilla_cuts():
    for x, turn in ((CR_X0, 270.0), (CR_X1, 90.0)):
        for y in (-51.0, -59.0):
            hole(x, y, turn, 3.0, 19.5, 24.5, 27.0, depth=0.8)
    for k in (1, 3, 4, 6):
        t = math.pi * (k + 0.5) / 8
        bearing = math.degrees(math.atan2(math.cos(t) / 7.9, -math.sin(t) / 7.4))
        x, y = CR_X + 7.9 * math.cos(t) * 0.98, CR_Y0 + 0.2 - 7.4 * math.sin(t) * 0.98
        hole(x, y, bearing, 2.2, 8.0, 15.0, 17.0, depth=0.8)
    for k in range(8):
        b = 11.25 + 45.0 * k
        r = 3.4 * math.cos(math.pi / 16)
        hole(CR_X + r * math.sin(math.radians(b)), CR_Y + r * math.cos(math.radians(b)), b, 1.2, 35.6, 37.8, 38.4, depth=0.6, back=VOID)


def south_cuts():
    for y in range(-60, -17, 5):
        hole(-80.5, y + 0.5, 270.0, 1.6, 5.0, 8.5, 8.5, depth=0.6)
    for y in range(6, 49, 5):
        hole(-81.0, y, 270.0, 1.6, 4.0, 7.6, 7.6, depth=0.6)
    for x in (-79.0, -74.0, -69.0, -64.0):
        hole(x, 50.9, 0.0, 1.6, 4.0, 7.6, 7.6, depth=0.6)
    for x, y, turn in ((-75.3, -37.45, 270.0), (-64.25, -26.15, 0.0), (-64.25, -48.7, 180.0)):
        hole(x, y, turn, 3.0, 13.0, 17.0, 18.5, depth=0.8)


def patio_cuts():
    x0, y0, x1, y1 = SAGRARIO
    for k in range(8):
        x = 26.5 + 5.4 * k
        hole(x, y0, 180.0, 1.8, 4.0, 8.5, 8.5, depth=0.8)
        hole(x, y0, 180.0, 1.8, 13.5, 18.0, 18.0, depth=0.8)
    for k in range(10):
        x = 26.5 + 5.5 * k
        hole(x, y1, 0.0, 1.8, 4.0, 8.5, 8.5, depth=0.8)
        hole(x, y1, 0.0, 1.8, 13.5, 18.0, 18.0, depth=0.8)
    hole(x1, 56.7, 90.0, 4.0, 0.0, 7.0, 9.0, depth=1.6, back=VOID)
    for u in range(20):
        y = -45.4 + 4.65 * u
        if PERDON[1] - 2.0 < y < PERDON[3] + 2.0:
            continue
        hole(PATIO_X1, y, 270.0, 3.4, 0.0, 4.5, 6.2, depth=1.8, back=VOID)
        hole(PATIO_X1, y, 270.0, 1.6, 8.0, 10.6, 11.4, depth=0.6)
        hole(RANGE_OUT, y, 90.0, 1.4, 7.0, 9.6, 10.3, depth=0.6)
    for u in range(10):
        x = 26.0 + 4.5 * u
        hole(x, PATIO_Y0, 0.0, 3.2, 0.0, 4.5, 6.1, depth=1.8, back=VOID)
        hole(x, PATIO_Y0, 0.0, 1.6, 8.0, 10.6, 11.4, depth=0.6)
    x0, y0, x1, y1 = PERDON
    for x, turn in ((x1, 90.0), (x0, 270.0)):
        hole(x, (y0 + y1) / 2, turn, 6.6, 0.0, 11.0, 15.0, depth=0.8, back=SHADE)
        hole(x, (y0 + y1) / 2, turn, 4.8, 0.0, 8.5, 11.6, depth=2.5, back=VOID)


def cuts():
    church_cuts()
    front_cuts()
    capilla_cuts()
    south_cuts()
    patio_cuts()


def vaults():
    for y0, y1 in BAYS:
        saucer(side_x(-1, NAVE) + 0.4, side_x(1, NAVE) - 0.4, y0, y1, NAVE_TOP, 1.9)
        for s in (1, -1):
            for a, b in ((NAVE, MID), (MID, AISLE)):
                saucer(*sorted((side_x(s, a), side_x(s, b))), y0, y1, AISLE_TOP, 1.5)
        saucer(side_x(1, AISLE), N_OUT, y0, y1, CHAPEL_TOP, 1.0)
        saucer(S_DEEP if T_W < (y0 + y1) / 2 < S_DEEP_END else S_OUT, side_x(-1, AISLE), y0, y1, CHAPEL_TOP, 1.0)
    for s in (1, -1):
        for a, b in ((NAVE, MID), (MID, AISLE)):
            saucer(*sorted((side_x(s, a), side_x(s, b))), T_E, T_W, NAVE_TOP, 1.6)
    saucer(side_x(1, AISLE), T_N, T_E, T_W, NAVE_TOP, 1.6)
    saucer(T_S, side_x(-1, AISLE), T_E, T_W, NAVE_TOP, 1.6)
    saucer(XC - CROSS_HALF, XC + CROSS_HALF, YC - CROSS_HALF, YC + CROSS_HALF, CROSS_TOP, 1.6)
    for x0, x1 in ((S_OUT, -45.3), (-45.3, -33.9), (-33.9, CR_X0), (CR_X1, 5.4), (5.4, GIRALDA_X)):
        saucer(x0, x1, EAST, END, CHAPEL_TOP, 1.0)


def balustrades():
    for s in (1, -1):
        x = side_x(s, NAVE - 0.25)
        parapet((x, END), (x, T_E), NAVE_TOP)
        parapet((x, T_W), (x, FRONT), NAVE_TOP)
        x = side_x(s, AISLE - 0.25)
        parapet((x, END), (x, T_E), AISLE_TOP)
        parapet((x, T_W), (x, FRONT), AISLE_TOP)
        x0, x1 = side_x(s, AISLE), side_x(s, NAVE)
        parapet((x0, END + 0.25), (x1, END + 0.25), AISLE_TOP)
        parapet((x0, FRONT - 0.25), (x1, FRONT - 0.25), AISLE_TOP)
        for y in (T_W - 0.25, T_E + 0.25):
            parapet((side_x(s, NAVE), y), (T_N - 0.25 if s > 0 else T_S + 0.25, y), NAVE_TOP)
    for x in (T_N - 0.25, T_S + 0.25):
        parapet((x, T_E), (x, T_W), NAVE_TOP)
    parapet((side_x(-1, NAVE), FRONT - 0.25), (side_x(1, NAVE), FRONT - 0.25), NAVE_TOP)
    parapet((side_x(-1, NAVE), END + 0.25), (side_x(1, NAVE), END + 0.25), NAVE_TOP)
    h = CROSS_HALF - 0.25
    loop_parapet([(XC - h, YC - h), (XC + h, YC - h), (XC + h, YC + h), (XC - h, YC + h)], CROSS_TOP)
    x = N_OUT - 0.25
    parapet((x, GIRALDA_Y), (x, T_E), CHAPEL_TOP)
    parapet((x, T_W), (x, PATIO_Y1), CHAPEL_TOP)
    x = S_OUT + 0.25
    parapet((x, EAST), (x, T_E), CHAPEL_TOP)
    parapet((x, S_DEEP_END), (x, FRONT_IN - 0.5), CHAPEL_TOP)
    parapet((S_DEEP + 0.25, T_W), (S_DEEP + 0.25, S_DEEP_END), CHAPEL_TOP)
    parapet((S_DEEP, S_DEEP_END - 0.25), (S_OUT, S_DEEP_END - 0.25), CHAPEL_TOP)
    parapet((S_OUT, EAST + 0.25), (-33.9, EAST + 0.25), CHAPEL_TOP)
    parapet((5.4, EAST + 0.25), (GIRALDA_X - 0.1, EAST + 0.25), CHAPEL_TOP)
    loop_parapet([(CR_X0 + 0.25, CR_Y0 + 0.25), (CR_X1 - 0.25, CR_Y0 + 0.25), (CR_X1 - 0.25, CR_Y1), (CR_X0 + 0.25, CR_Y1)], CR_TOP)
    x0, y0, x1, y1 = SAGRARIO
    loop_parapet([(x0 + 0.25, y0 + 0.25), (x1 - 0.25, y0 + 0.25), (x1 - 0.25, y1 - 0.25), (x0 + 0.25, y1 - 0.25)], SAGRARIO_TOP, pitch=2.4)
    parapet((-38.5, 67.15), (7.6, 67.15), 24.4, pitch=2.4)


def buttresses():
    lines = WEST_LINES[1:-1] + EAST_LINES[1:]
    for y in lines:
        for s in (1, -1):
            x0, x1 = sorted((side_x(s, AISLE - 0.8), side_x(s, AISLE + 2.6)))
            kit.box(x0, y - 1.0, CHAPEL_TOP, x1, y + 1.0, 29.5, STONE)
            pinnacle(side_x(s, AISLE + 0.9), y, 29.5, 31.8, 38.0, 2.0)
            x0, x1 = sorted((side_x(s, MID - 1.0), side_x(s, MID + 1.0)))
            kit.box(x0, y - 0.9, AISLE_TOP, x1, y + 0.9, 31.0, STONE)
            pinnacle(side_x(s, MID), y, 31.0, 33.0, 39.0, 1.8)
            with kit.frame(XC, y, turn=90.0 * s):
                flyer(AISLE - 0.8, 28.6, MID + 1.0, 30.2)
                flyer(MID - 1.0, 30.6, NAVE, 34.4)
            pinnacle(side_x(s, NAVE - 0.7), y, NAVE_TOP, 38.6, 43.5, 1.5)
            out = N_OUT if s > 0 else (S_DEEP if T_W < y < S_DEEP_END else S_OUT)
            if s < 0 or y < PATIO_Y1:
                pinnacle(out - s * 0.7, y, CHAPEL_TOP, 19.3, 23.5, 1.4)
    for s in (1, -1):
        pinnacle(side_x(s, NAVE - 0.9), FRONT - 0.9, NAVE_TOP, 40.5, 47.5, 2.3)
        for d in (MID, AISLE):
            pinnacle(side_x(s, d), FRONT - 0.8, AISLE_TOP, 29.0, 35.0, 1.9)
            for y in (T_W - 0.6, T_E + 0.6):
                pinnacle(side_x(s, d), y, NAVE_TOP, 38.4, 43.0, 1.5)
        end = T_N - 0.9 if s > 0 else T_S + 0.9
        for y in (T_W - 0.9, T_E + 0.9):
            pinnacle(end, y, NAVE_TOP, 40.0, 46.5, 2.1)
        for y in (CROSS_W, CROSS_E):
            pinnacle(XC + s * (CROSS_HALF + 0.6), y, NAVE_TOP, 46.5, 53.5, 3.0)
        pinnacle(XC + s * CROSS_HALF, YC, CROSS_TOP, 46.2, 50.0, 1.4)
        pinnacle(XC, YC + s * CROSS_HALF, CROSS_TOP, 46.2, 50.0, 1.4)
    for x in (-23.55, -7.15):
        pinnacle(x, 68.0, 29.0, 31.5, 38.5, 2.6)
    for x in (-52.8, -42.3, 11.5, 21.9):
        pinnacle(x, 65.3, 20.0, 22.0, 27.0, 1.6)
    pinnacle(XC, 67.0, 30.0, 31.0, 34.0, 1.2, spikes=False)
    for x, y in ((-2.5, -62.8), (-26.2, -63.1)):
        kit.box(x - 1.4, y - 1.4, 18.0, x + 1.4, y + 1.4, 33.5, STONE)
        pinnacle(x, y, 33.5, 35.0, 40.5, 2.2)
    for x in (CR_X0 + 0.6, CR_X1 - 0.6):
        for y in (CR_Y0 + 0.6, CR_Y1 + 0.6):
            pinnacle(x, y, CR_TOP, 32.5, 36.5, 1.4)
    for y in (-13.1, 2.75):
        kit.needle(27.1, y, 30.0, 36.5, 2.2, STONE)
    for y in (-11.4, 1.1):
        pinnacle(27.0, y, 27.0, 28.5, 32.0, 1.2)
    for y in (-11.6, -0.4):
        pinnacle(-58.4, y, 16.0, 18.0, 22.5, 1.4)


def capilla_dome():
    kit.lathe([(8.0, CR_TOP), (8.0, 30.6), (7.7, 30.6), (7.7, 31.2), (7.4, 31.2), (7.4, 31.8), (7.2, 31.8)], ROOF, CR_X, CR_Y, segments=40, smooth=False)
    kit.cap(7.2, 31.8, 4.2, ROOF, CR_X, CR_Y, segments=40, steps=6)
    kit.ring(3.4, 3.8, 39.4, 39.9, STONE, CR_X, CR_Y, segments=16)
    kit.dome(3.5, 39.9, 2.1, CUPOLA, CR_X, CR_Y, segments=24, steps=6)
    kit.lathe([(0.45, 41.9), (0.45, 42.6), (0.0, 43.8)], STONE, CR_X, CR_Y, segments=8)
    kit.lathe([(7.4, 24.0), (6.6, 25.2), (4.0, 26.2), (0.0, 26.6)], ROOF, CR_X, CR_Y0 + 0.2, segments=24, squash=7.0 / 7.4, smooth=True)


def other_domes():
    x, y = SACRISTY
    kit.cylinder(7.9, 20.0, 21.2, STONE, x, y, segments=32)
    kit.dome(7.6, 21.2, 7.4, ROOF, x, y, segments=32, steps=7)
    kit.cylinder(1.9, 28.0, 31.0, STONE, x, y, segments=10)
    kit.cap(2.1, 31.0, 1.0, ROOF, x, y, segments=10, steps=3)
    kit.needle(x, y, 31.9, 33.6, 0.5, STONE)
    x, y = CHAPTER
    kit.lathe([(6.4, 12.0), (6.4, 12.9), (5.6, 14.6), (3.6, 15.8), (0.0, 16.2)], ROOF, x, y, segments=24, squash=4.2 / 6.4)
    kit.cylinder(1.5, 15.6, 17.6, STONE, x, y, segments=10)
    kit.cap(1.7, 17.6, 0.8, ROOF, x, y, segments=10, steps=3)
    x, y = DOME_SAGRARIO
    kit.cylinder(8.0, SAGRARIO_TOP, 26.4, STONE, x, y, segments=32)
    profile = [(7.7 * math.cos(math.pi / 2 * i / 7), 26.4 + 5.6 * math.sin(math.pi / 2 * i / 7)) for i in range(8)]
    kit.dome(7.7, 26.4, 5.6, ROOF, x, y, segments=32, steps=7)
    kit.ribs(profile[:-2], 8, 0.6, 0.35, STONE, x, y, start=22.5)
    kit.cylinder(2.4, 31.4, 35.4, STONE, x, y, segments=12)
    kit.cap(2.7, 35.4, 1.3, ROOF, x, y, segments=12, steps=3)
    kit.needle(x, y, 36.6, 40.5, 0.6, STONE)


def patio_roofs():
    kit.gable(PATIO_X1, RANGE_OUT, -47.7, PERDON[1], RANGE_TOP, 2.6, STONE, TILE)
    kit.gable(PATIO_X1, RANGE_OUT, PERDON[3], PATIO_Y1, RANGE_TOP, 2.6, STONE, TILE)
    for y0, y1 in ((GIRALDA_Y, -39.9), (-39.9, PATIO_Y0)):
        ym = (y0 + y1) / 2
        kit.prism([(y0, RANGE_TOP), (y1, RANGE_TOP), (ym, RANGE_TOP + 2.3)], PATIO_X0 + 0.1, PATIO_X1, STONE, axis="x", edges=[STONE, TILE, TILE])
    kit.merlons(kit.Line((RANGE_OUT, PATIO_Y1), (RANGE_OUT, PERDON[3])), 2.3, RANGE_TOP, 1.5, 1.1, 0.6, STONE)
    kit.merlons(kit.Line((RANGE_OUT, PERDON[1]), (RANGE_OUT, -47.7)), 2.3, RANGE_TOP, 1.5, 1.1, 0.6, STONE)
    x0, y0, x1, y1 = PERDON
    kit.merlons(kit.Loop([(x0, y0), (x1, y0), (x1, y1), (x0, y1)]), 1.9, 21.0, 1.6, 1.0, 0.6, STONE)


kit.carve(masses, cuts)
vaults()
balustrades()
buttresses()
capilla_dome()
other_domes()
patio_roofs()

kit.finish("seville_cathedral")
