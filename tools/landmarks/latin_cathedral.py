import math

import kit

WALL, SHADE, CHAPEL, GLASS, ROOF, HELMET, GOLD = "honey", "honey_shade", "ochre", "glass", "anthracite", "copper_dark", "gold"

AX = 0.45
HN, HS, HW, HE = -11.4, 12.3, -18.0, 3.6
HALL_EAVES, HALL_RIDGE = 21.0, 37.5
CN, CS, CHOIR_END, APSE_Y, APSE_HALF = -5.6, 6.5, 28.8, 32.2, 3.35
CHOIR_EAVES = 20.0
CHOIR_RIDGE = CHOIR_EAVES + (CS - CN) / 2 * (HALL_RIDGE - HALL_EAVES) / ((HS - HN) / 2)
APSE = [(CS, CHOIR_END), (AX + APSE_HALF, APSE_Y), (AX - APSE_HALF, APSE_Y), (CN, CHOIR_END)]

FRONT, BACK = -29.8, -17.6
TN, TS = -11.7, -1.7
TX, TY = (TN + TS) / 2, (FRONT + BACK) / 2
TIERS = (9.0, 18.0, 27.0, 36.5)
SHAFT, TOP = 47.3, 47.9
BAY_S, STUMP_S, STUMP_FRONT, FRONT_TOP = 7.0, 16.4, -29.9, 22.0

ANNEX_EAVES, ANNEX_HIGH = 11.0, 14.5
NA, SA = -17.5, 18.5
BULGE = [(SA - 0.1, 9.4), (20.66, 11.3), (20.66, 15.4), (SA - 0.1, 17.1)]
PORCH = [(-2.05, -29.8), (7.03, -29.96), (5.46, -33.94), (-0.26, -33.94), (-1.56, -30.4)]

DOME_N = (-16.15, -0.85)
APSE_N = [(-20.9, 3.8), (-23.54, 2.79), (-24.98, -1.3), (-23.59, -4.72), (-20.9, -5.53)]
OVAL = (23.1, -1.75, 4.4, 4.85)

HELMET_PROFILE = [(4.4, 0.0), (4.3, 0.5), (3.6, 1.4), (2.9, 2.6), (2.55, 3.8), (2.45, 4.6), (2.45, 7.6), (2.85, 7.8), (2.85, 8.3), (0.0, 8.3)]
CAP = [(2.1, 11.6), (2.1, 12.0), (1.9, 12.0), (1.75, 12.6), (1.2, 13.4), (0.6, 14.0), (0.45, 14.4), (0.45, 15.3), (0.62, 15.3), (0.62, 15.5), (0.3, 15.9), (0.0, 16.2)]
URN = [(0.3, 0.0), (0.5, 0.3), (0.55, 0.7), (0.3, 1.1), (0.18, 1.3), (0.28, 1.5), (0.0, 1.9)]
ONION = [(1.15, 0.0), (1.1, 0.4), (0.7, 1.0), (0.3, 1.5), (0.0, 1.8)]


def pointed(width, sill, crown, u):
    return kit.opening(width, sill, crown - 0.75 * width, crown, u=u)


def arched(width, sill, crown, u):
    return kit.opening(width, sill, crown - width / 2, crown, u=u)


def square(width, sill, head, u):
    return kit.opening(width, sill, head, head, u=u)


# Holes on the wall face from a to b (outside on the left), each outline made by shape(u) at distance u from a.
def holes(a, b, us, shape, depth=0.8, reveal=SHADE, back=GLASS):
    with kit.side(a, b):
        for u in us:
            kit.hole(shape(u), depth, reveal, back)


def hall_choir():
    kit.box(HN, HW, 0.0, HS, HE, HALL_EAVES, WALL)
    kit.box(HN - 0.35, HW, HALL_EAVES - 0.6, HS + 0.35, HE, HALL_EAVES, WALL)
    kit.box(CN, HE - 0.5, 0.0, CS, CHOIR_END, CHOIR_EAVES, WALL)
    kit.prism([(CS, CHOIR_END - 0.5)] + APSE + [(CN, CHOIR_END - 0.5)], 0.0, CHOIR_EAVES, WALL)


def west_front():
    kit.box(TN, FRONT, 0.0, TS, BACK, SHAFT, WALL)
    for z in TIERS:
        kit.box(TN - 0.3, FRONT - 0.3, z, TS + 0.3, BACK + 0.3, z + 0.5, WALL)
    kit.box(TS - 0.1, FRONT, 0.0, BAY_S, HW + 0.3, FRONT_TOP, WALL, top=ROOF)
    kit.box(BAY_S, STUMP_FRONT, 0.0, STUMP_S, HW + 0.3, FRONT_TOP, WALL)
    for z in TIERS[:2]:
        kit.box(BAY_S, STUMP_FRONT - 0.3, z, STUMP_S + 0.3, HW, z + 0.5, WALL)
    kit.prism(PORCH, 0.0, 7.0, WALL, cap=ROOF)


def annexes():
    kit.box(NA, HE, 0.0, CN + 0.1, 27.3, ANNEX_EAVES, CHAPEL)
    kit.box(-11.9, 27.2, 0.0, CN + 0.1, 30.7, ANNEX_EAVES, CHAPEL)
    kit.box(-19.2, 12.4, 0.0, NA + 0.1, 15.85, 9.0, CHAPEL, top=ROOF)
    kit.box(CS - 0.1, 3.4, 0.0, SA, 25.2, ANNEX_EAVES, CHAPEL)
    kit.prism(BULGE, 0.0, 9.0, CHAPEL, cap=ROOF)
    kit.box(-20.4, -19.7, 0.0, HN + 0.1, -11.2, 9.5, CHAPEL)
    kit.box(-17.9, -11.2, 0.0, HN + 0.1, -5.6, 9.5, CHAPEL)
    kit.box(-17.7, -26.9, 0.0, TN + 0.1, -19.7, 5.0, CHAPEL)
    kit.box(-20.9, -5.6, 0.0, HN + 0.1, 3.9, 12.0, WALL)
    kit.box(HS - 0.1, -12.4, 0.0, 20.8, -6.3, 9.0, CHAPEL)
    kit.box(HS - 0.1, -6.3, 0.0, 18.8, 3.5, 9.0, CHAPEL)
    kit.box(HS - 0.1, -18.0, 0.0, 21.9, -12.2, 11.0, CHAPEL)
    kit.box(STUMP_S - 0.1, -27.2, 0.0, 21.9, -17.9, 11.0, CHAPEL)
    kit.box(20.6, -20.3, 0.0, 24.1, -12.3, 5.0, CHAPEL)


def body():
    hall_choir()
    west_front()
    annexes()


def tower_cuts():
    w, n, s, e = ((TS, FRONT), (TN, FRONT)), ((TN, FRONT), (TN, BACK)), ((TS, BACK), (TS, FRONT)), ((TN, BACK), (TS, BACK))
    width, depth = TS - TN, BACK - FRONT
    for face, length in ((w, width), (n, depth)):
        holes(*face, [length / 2], lambda u: arched(1.3, 12.0, 15.4, u), back=SHADE)
        holes(*face, [length / 2], lambda u: pointed(1.5, 20.0, 25.2, u))
    for face, length in ((w, width), (n, depth), (s, depth)):
        holes(*face, [length / 2], lambda u: arched(1.7, 29.5, 34.2, u), depth=1.0)
    for face, length in ((w, width), (n, depth), (s, depth), (e, width)):
        holes(*face, [length / 3, 2 * length / 3], lambda u: arched(1.6, 39.5, 45.0, u), depth=1.2)
    holes((TN, -26.9), (-17.7, -26.9), [3.0], lambda u: arched(1.8, 0.0, 3.6, u), back=SHADE)


def hall_cuts():
    bays = [-14.4, -7.2, 0.0]
    holes((HN, HW), (HN, HE), [y - HW for y in bays], lambda u: pointed(2.8, 12.5, 20.4, u), depth=1.0)
    holes((HS, HE), (HS, HW), [HE - y for y in bays], lambda u: pointed(2.8, 12.5, 20.4, u), depth=1.0)
    choir = [7.2, 14.4, 21.6]
    holes((CN, HE), (CN, CHOIR_END), [y - HE for y in choir], lambda u: pointed(2.2, ANNEX_HIGH + 0.6, 19.6, u))
    holes((CS, CHOIR_END), (CS, HE), [CHOIR_END - y for y in choir], lambda u: pointed(2.2, ANNEX_HIGH + 0.6, 19.6, u))
    holes((CS, CHOIR_END), (CS, 25.2), [1.8], lambda u: pointed(1.6, 4.5, 19.0, u))
    corners = [APSE[3], APSE[2], APSE[1], APSE[0]]
    for a, b in zip(corners, corners[1:]):
        holes(a, b, [math.dist(a, b) / 2], lambda u: pointed(2.3, 4.5, 19.6, u), depth=1.0)
    holes((BAY_S, FRONT), (TS, FRONT), [(BAY_S - TS) / 2], lambda u: pointed(3.2, 9.8, 19.8, u), depth=1.2)
    holes((STUMP_S, STUMP_FRONT), (BAY_S, STUMP_FRONT), [(STUMP_S - BAY_S) / 2], lambda u: pointed(2.0, 10.6, 16.9, u))
    with kit.side(PORCH[2], PORCH[3]) as length:
        kit.hole(arched(2.4, 0.0, 4.6, length / 2), 1.2, SHADE, SHADE)


def annex_cuts():
    def rows(a, b, us, top=ANNEX_EAVES):
        holes(a, b, us, lambda u: square(1.4, 1.8, 4.4, u), depth=0.5)
        holes(a, b, us, lambda u: square(1.4, top - 4.4, top - 1.6, u), depth=0.5)

    rows((NA, HE), (NA, 27.3), [y - HE for y in (6.6, 9.8, 19.6, 23.8)])
    rows((-11.9, 30.7), (CN, 30.7), [2.0, 4.3])
    rows((NA, 27.3), (-11.9, 27.3), [2.8])
    rows((SA, 9.4), (SA, 3.4), [3.0])
    rows((SA, 25.2), (SA, 17.1), [2.0, 5.6])
    rows((CS, 25.2), (SA, 25.2), [3.0, 6.5, 10.0])
    rows((-20.4, -19.7), (-20.4, -11.2), [2.8, 5.7], top=9.5)
    rows((-17.9, -11.2), (-17.9, -5.6), [2.8], top=9.5)
    rows((20.8, -6.3), (20.8, -12.4), [3.0], top=9.0)
    rows((21.9, -17.9), (21.9, -27.2), [3.0, 6.3], top=11.0)
    rows((21.9, -27.2), (STUMP_S, -27.2), [2.75], top=11.0)
    holes((HN, -5.6), (-20.9, -5.6), [8.0], lambda u: arched(1.6, 3.5, 8.5, u))


def cuts():
    tower_cuts()
    hall_cuts()
    annex_cuts()


def hall_roof():
    ridge_x, run = (HN + HS) / 2, (HS - HN) / 2
    a, b, c, d = (HN, HW, HALL_EAVES), (HS, HW, HALL_EAVES), (HS, HE, HALL_EAVES), (HN, HE, HALL_EAVES)
    r0, r1 = (ridge_x, HW, HALL_RIDGE), (ridge_x, HE - run, HALL_RIDGE)
    kit.face([b, c, r1, r0], (1, 0, 1), ROOF)
    kit.face([d, a, r0, r1], (-1, 0, 1), ROOF)
    kit.face([c, d, r1], (0, 1, 1), ROOF)
    kit.face([a, b, r0], (0, -1, 0), WALL)
    kit.pinnacle(ridge_x, HE - run, HALL_RIDGE - 0.4, HALL_RIDGE + 1.2, HALL_RIDGE + 5.0, 1.2, WALL, figure=1.8)
    kit.statue(ridge_x, HW + 0.4, HALL_RIDGE - 0.6, 2.4, WALL)


def choir_roof():
    y0, end = -2.5, CHOIR_END - 1.0
    ridge = (AX, end, CHOIR_RIDGE)
    kit.face([(CS, y0, CHOIR_EAVES), (CS, end, CHOIR_EAVES), ridge, (AX, y0, CHOIR_RIDGE)], (1, 0, 1), ROOF)
    kit.face([(CN, end, CHOIR_EAVES), (CN, y0, CHOIR_EAVES), (AX, y0, CHOIR_RIDGE), ridge], (-1, 0, 1), ROOF)
    rim = [(CS, end)] + APSE + [(CN, end)]
    for p, q in zip(rim, rim[1:]):
        mid = ((p[0] + q[0]) / 2 - AX, (p[1] + q[1]) / 2 - end)
        kit.face([(*p, CHOIR_EAVES), (*q, CHOIR_EAVES), ridge], (mid[0], mid[1], 2.0), ROOF)
    cross(AX, end, CHOIR_RIDGE - 0.2, 2.2, 1.2)


def lesser_roofs():
    kit.lean_to(NA, CN, HE, 27.3, ANNEX_EAVES, ANNEX_HIGH - ANNEX_EAVES, CHAPEL, ROOF, "-x")
    kit.lean_to(-11.9, CN, 27.3, 30.7, ANNEX_EAVES, 2.0, CHAPEL, ROOF, "+y")
    kit.lean_to(CS, SA, 3.4, 25.2, ANNEX_EAVES, ANNEX_HIGH - ANNEX_EAVES, CHAPEL, ROOF, "+x")
    kit.lean_to(-20.4, HN, -19.7, -11.2, 9.5, 2.0, CHAPEL, ROOF, "-x")
    kit.lean_to(-17.9, HN, -11.2, -5.6, 9.5, 2.0, CHAPEL, ROOF, "-x")
    kit.lean_to(-17.7, TN, -26.9, -19.7, 5.0, 1.2, CHAPEL, ROOF, "-x")
    kit.lean_to(HS, 20.8, -12.4, -6.3, 9.0, 2.0, CHAPEL, ROOF, "+x")
    kit.lean_to(HS, 18.8, -6.3, 3.5, 9.0, 2.0, CHAPEL, ROOF, "+x")
    kit.hip(HS, 21.9, -18.0, -12.2, 11.0, 2.4, ROOF)
    kit.hip(STUMP_S, 21.9, -27.2, -17.9, 11.0, 2.4, ROOF)
    kit.lean_to(20.6, 24.1, -20.3, -12.3, 5.0, 1.2, CHAPEL, ROOF, "+x")
    kit.hip(BAY_S, STUMP_S, STUMP_FRONT, HW + 0.3, FRONT_TOP, 3.5, ROOF)
    kit.wall(kit.Loop(PORCH), 7.0, 8.0, 0.35, WALL)
    kit.box(-20.9 - 0.3, -5.6 - 0.3, 12.0, HN, 3.9 + 0.3, 12.5, WALL)
    kit.prism(APSE_N, 0.0, 9.0, CHAPEL, cap=ROOF)


def buttress(x, y, turn, top, proud, statue=False):
    with kit.frame(x, y, turn=turn):
        steps = [(0.0, 0.4, 1.0), (0.4, 0.65, 0.82), (0.65, 0.85, 0.64), (0.85, 1.0, 0.48)]
        for f0, f1, k in steps:
            kit.box(-0.8, -0.4, f0 * top, 0.8, k * proud, f1 * top, WALL)
        kit.lean_to(-0.8, 0.8, -0.4, 0.48 * proud, top, 1.4, WALL, WALL, "+y")
        if statue:
            kit.statue(0.0, 0.3 * proud, top + 0.4, 2.2, WALL)


def buttresses():
    for y in (-10.8, -3.6):
        buttress(HN, y, 270.0, HALL_EAVES - 2.2, 2.6, statue=True)
        buttress(HS, y, 90.0, HALL_EAVES - 2.2, 2.6, statue=True)
    for y in (10.8, 18.0):
        buttress(CN, y, 270.0, CHOIR_EAVES - 2.0, 2.2)
        buttress(CS, y, 90.0, CHOIR_EAVES - 2.0, 2.2)
    for (x, y), turn in zip(APSE, (70.8, 25.7, -25.7, -70.8)):
        buttress(x, y, turn, CHOIR_EAVES - 2.0, 2.4)


def dormers():
    run, rise = (HS - HN) / 2, HALL_RIDGE - HALL_EAVES
    for z, ys in ((25.0, (-14.0, -8.0, -2.0)), (31.0, (-11.0, -5.0))):
        inset = (z - HALL_EAVES) / rise * run
        for y in ys:
            gable = [(y - 0.8, z), (y + 0.8, z), (y + 0.8, z + 1.4), (y, z + 2.3), (y - 0.8, z + 1.4)]
            colours = [WALL, WALL, ROOF, ROOF, WALL]
            for front, inward in ((HN + inset - 0.25, 1), (HS - inset + 0.25, -1)):
                kit.prism(gable, front, front + 3.0 * inward, WALL, axis="x", base=WALL, edges=colours)
                g0, g1 = sorted((front - 0.08 * inward, front + 0.02 * inward))
                kit.box(g0, y - 0.35, z + 0.3, g1, y + 0.35, z + 1.2, GLASS)


# A gilt cross `height` tall from z on (x, y), its arm across x.
def cross(x, y, z, height, bar):
    t = 0.14 * bar + 0.05
    kit.box(x - t, y - t, z, x + t, y + t, z + height, GOLD)
    kit.box(x - bar / 2, y - t, z + 0.64 * height, x + bar / 2, y + t, z + 0.64 * height + 2 * t, GOLD)


def lantern(x, y, z, squash=1.0):
    kit.lathe([(0.95, z - 0.3), (0.95, z + 1.7), (1.15, z + 1.7), (1.15, z + 1.95)], WALL, x, y, segments=16, squash=squash)
    kit.lathe([(r, z + 1.95 + h) for r, h in ONION], ROOF, x, y, segments=16, squash=squash)
    cross(x, y, z + 3.6, 1.6, 0.9)


def domes():
    x, y = DOME_N
    kit.cylinder(4.25, 12.5, 13.6, WALL, x, y, segments=40)
    kit.cylinder(4.55, 13.6, 14.0, WALL, x, y, segments=40)
    kit.dome(4.35, 14.0, 4.8, ROOF, x, y, segments=40, steps=10)
    lantern(x, y, 18.8)
    ox, oy, a, b = OVAL
    oval = kit.Ellipse(a, b, x=ox, y=oy)
    kit.openings(oval, 8, 0.0, 11.0, 1.4, 4.8, 9.0, WALL, GLASS, depth=0.5, back=0.8, arch=True)
    kit.sweep(oval, [(-1.3, 11.0), (0.4, 11.0), (0.4, 11.5), (-1.3, 11.5)], WALL, closed=True)
    profile = [(a * math.cos(t), 11.5 + 4.6 * math.sin(t)) for t in (math.pi / 2 * k / 10 for k in range(11))]
    kit.lathe(profile, ROOF, ox, oy, segments=40, squash=b / a)
    lantern(ox, oy, 15.8, squash=b / a)


def tower_top():
    for z0, z1, w in ((0.0, TIERS[1], 1.3), (TIERS[1], TIERS[3], 1.0)):
        for cx in (TN, TS):
            for cy in (FRONT, BACK):
                if (cx, cy) != (TS, BACK):
                    kit.box(cx - w, cy - w, z0, cx + w, cy + w, z1, WALL)
    for cx in (BAY_S, STUMP_S):
        kit.box(cx - 1.1, STUMP_FRONT - 1.1, 0.0, cx + 1.1, STUMP_FRONT + 1.1, TIERS[1], WALL)
    kit.box(TN - 0.45, FRONT - 0.45, SHAFT, TS + 0.45, BACK + 0.45, TOP, WALL, top=ROOF)
    for y0 in (FRONT - 0.3, BACK - 0.3):
        kit.prism(kit.segmental(TN + 0.4, TS - 0.4, TOP, 1.5), y0, y0 + 0.6, WALL, axis="y")
    for x0 in (TN - 0.3, TS - 0.3):
        kit.prism(kit.segmental(FRONT + 0.4, BACK - 0.4, TOP, 1.5), x0, x0 + 0.6, WALL, axis="x")
    for cx in (TN + 0.1, TS - 0.1):
        for cy in (FRONT + 0.1, BACK - 0.1):
            kit.box(cx - 0.45, cy - 0.45, TOP, cx + 0.45, cy + 0.45, TOP + 0.7, WALL)
            kit.lathe([(r * 1.1, TOP + 0.7 + h * 1.1) for r, h in URN], HELMET, cx, cy, segments=12)
    with kit.frame(TX, TY, turn=22.5):
        kit.lathe([(r, TOP + h) for r, h in HELMET_PROFILE], HELMET, segments=8, smooth=False)
        kit.openings(kit.Polygon(1.8, 8, start=0.0), 8, TOP + 8.3, TOP + 11.6, 0.75, TOP + 8.7, TOP + 11.0, HELMET, GLASS, depth=0.3, back=0.6, arch=True)
        kit.lathe([(r, TOP + h) for r, h in CAP], HELMET, segments=16)
    apothem = 2.45 * math.cos(math.pi / 8)
    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        cx, cy = TX + dx * apothem, TY + dy * apothem
        dial = [(0.8 * math.cos(2 * math.pi * k / 12), TOP + 6.1 + 0.8 * math.sin(2 * math.pi * k / 12)) for k in range(12)]
        if dx:
            kit.prism([(cy + p, z) for p, z in dial], cx - 0.1 * dx, cx + 0.12 * dx, GOLD, axis="x")
        else:
            kit.prism([(cx + p, z) for p, z in dial], cy - 0.1 * dy, cy + 0.12 * dy, GOLD, axis="y")
    cross(TX, TY, TOP + 16.0, 2.1, 1.2)


kit.carve(body, cuts)
hall_roof()
choir_roof()
lesser_roofs()
buttresses()
dormers()
domes()
tower_top()

kit.finish("latin_cathedral")
