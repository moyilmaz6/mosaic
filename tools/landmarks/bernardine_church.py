import math

import kit

WALL, SHADE, ROOF, VOID, GLASS, GOLD, COPPER = "honey", "honey_shade", "anthracite", "void", "glass", "gold", "emerald"

XA, XN, YW, YE = 12.75, 6.35, -16.6, 16.6
CN, CS, YC, YA = -3.85, 7.35, 39.4, 43.6
CM = (CN + CS) / 2
LOWER, AISLE, CLERESTORY, EAVE, RIDGE = 11.2, 11.0, 15.0, 22.4, 32.4
CHOIR_EAVE, CHOIR_RIDGE = 21.8, 31.0
TX0, TX1, TY0, TY1, CHAMFER = -12.55, -3.85, 14.3, 22.6, 2.5
SHAFT, CLOCK, BELL, LANTERN = 34.0, 37.6, 41.9, 45.4
BAYS = 5
CHOIR_BAYS = [21.0, 26.0, 31.0, 36.0]
APSE = [(CS, YC), (CM + 2.1, YA), (CM - 2.1, YA), (CN, YC)]


def ogee(a, b, z0, z1, steps=6):
    return [(b + (a - b) * (0.5 + 0.5 * math.cos(math.pi * i / steps)), z0 + (z1 - z0) * i / steps) for i in range(steps + 1)]


# The west gable's outline (u, z) from the nave's cornice: a near-full first tier, two narrower tiers with scrolled flanks, a pediment.
def gable_outline():
    right = [(XN, 0.0), (XN - 0.25, 2.9)]
    right += [(4.4, 2.9)] + ogee(4.4, 3.7, 2.9, 5.3, 5)[1:] + [(3.7, 7.0)]
    right += [(3.3, 7.0)] + ogee(3.3, 1.9, 7.0, 9.2, 5)[1:] + [(1.9, 10.9)]
    right += [(2.25, 10.9), (2.25, 11.2), (0.0, 12.3)]
    return [(-u, z) for u, z in right] + right[::-1][1:]


def chamfered(x0, x1, y0, y1, c):
    return [(x0 + c, y0), (x1 - c, y0), (x1, y0 + c), (x1, y1 - c), (x1 - c, y1), (x0 + c, y1), (x0, y1 - c), (x0, y0 + c)]


def front():
    return kit.frame(0.0, YW, turn=180.0)


def bays(y0, y1, count):
    step = (y1 - y0) / count
    return [y0 + step * (k + 0.5) for k in range(count)]


def masses():
    kit.box(-XA, YW, 0.0, XA, YE, AISLE, WALL)
    kit.box(-XA, YW, AISLE, XA, YW + 0.9, LOWER, WALL)
    kit.box(-XN, YW, 0.0, XN, YE, EAVE, WALL)
    kit.prism([(CN, YE - 0.5), (CS, YE - 0.5)] + APSE, 0.0, CHOIR_EAVE, WALL)
    kit.prism(chamfered(TX0, TX1, TY0, TY1, CHAMFER), 0.0, SHAFT, WALL)
    with front(), kit.frame(z=EAVE):
        kit.prism(gable_outline(), -1.2, 0.0, WALL, axis="y")


def window(x, y, turn, w, sill, spring, crown, depth=0.8, back=GLASS, reveal=SHADE):
    with kit.frame(x, y, turn=turn):
        kit.hole(kit.opening(w, sill, spring, crown, steps=4), depth, reveal, back)


def roundel(x, y, turn, r, z, depth=0.7, back=GLASS):
    with kit.frame(x, y, turn=turn):
        kit.hole(kit.trace(kit.Polygon(r, 20, y=z)), depth, SHADE, back)


def disc(u, z, r, depth, back, sides=20):
    kit.hole(kit.trace(kit.Polygon(r, sides, x=u, y=z)), depth, SHADE, back)


def facing(a, b):
    return math.degrees(math.atan2(b[0] - a[0], b[1] - a[1])) - 90.0


def cuts():
    for s in (1, -1):
        for k, y in enumerate(bays(YW, YE, BAYS)):
            if k % 2:
                roundel(s * XA, y, 90.0 * s, 1.2, 6.2)
            else:
                window(s * XA, y, 90.0 * s, 2.0, 3.6, 8.0, 9.0)
            roundel(s * XN, y, 90.0 * s, 1.3, 18.3, depth=0.6)
    for y in CHOIR_BAYS:
        window(CS, y, 90.0, 2.0, 7.0, 16.0, 17.0)
    for y in CHOIR_BAYS[1:]:
        window(CN, y, -90.0, 2.0, 12.0, 16.0, 17.0)
    for a, b in zip(APSE, APSE[1:]):
        window((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, facing(a, b), 1.8, 7.0, 16.0, 16.9)
    with front():
        kit.hole(kit.opening(2.6, 0.0, 4.5, 5.8), 1.4, SHADE, VOID)
        disc(0.0, 8.4, 0.75, 0.6, GLASS)
        for u in (-9.55, 9.55):
            kit.hole(kit.opening(1.9, 3.2, 7.4, 8.35, u=u), 0.7, SHADE, GLASS)
        for u in (-3.0, 0.0, 3.0):
            kit.hole(kit.opening(1.5, 12.3, 14.7, 15.45, u=u), 0.6, SHADE, SHADE)
        disc(0.0, 17.9, 1.55, 0.8, GLASS, sides=28)
        with kit.frame(z=EAVE):
            kit.hole(kit.opening(1.6, 0.9, 4.0, 4.8), 0.5, SHADE, SHADE)
            for u in (-1.8, 1.8):
                disc(u, 4.4, 0.36, 0.4, VOID, sides=12)
    for a, b in tower_faces():
        with kit.side(a, b) as length:
            kit.hole(kit.opening(1.3, 25.0, 28.8, 29.45, u=length / 2), 0.6, SHADE, VOID)


def tower_faces(inset=0.0):
    plan = chamfered(TX0 + inset, TX1 - inset, TY0 + inset, TY1 - inset, CHAMFER)
    loop = plan[::-1]
    return list(zip(loop, loop[1:] + loop[:1]))


def pilaster(u, z0, z1, w=0.7, out=0.4):
    kit.relief(u - w / 2, u + w / 2, z0, z1, out, WALL)


def band(u0, u1, z0, z1, out, colour=WALL):
    kit.relief(u0, u1, z0, z1, out, colour, bottom=True)


def statue(u, v, z, h):
    kit.statue(u, v, z, h, WALL, squash=0.8, segments=8)


def volute(s):
    a, b = XA - 0.5 - XN, 5.4
    curve = [(XN + a * math.cos(math.pi / 2 * i / 8), LOWER + 0.6 + b * math.sin(math.pi / 2 * i / 8)) for i in range(9)]
    outline = [(XN, LOWER), (XA - 0.3, LOWER), (XA - 0.3, LOWER + 0.6)] + curve + [(XN, LOWER + 0.6 + b)]
    kit.prism([(s * u, z) for u, z in outline], -0.9, 0.0, WALL, axis="y")
    medallion = kit.trace(kit.Polygon(0.9, 16, x=s * 9.1, y=LOWER + 2.4))
    kit.prism(medallion, 0.0, 0.25, WALL, axis="y")
    kit.surround(medallion, 0.3, 0.35, SHADE)
    kit.box(s * (XA - 1.75), -0.25, LOWER, s * (XA - 0.45), 0.6, LOWER + 0.8, WALL)
    statue(s * (XA - 1.1), 0.15, LOWER + 0.8, 2.3)


def facade():
    with front():
        kit.box(-XA - 0.25, -0.2, 0.0, XA + 0.25, 0.4, 0.9, WALL)
        for s in (1, -1):
            for u in (12.2, 11.0, 7.0, 5.8):
                pilaster(s * u, 0.9, 9.9)
            for u in (5.9, 4.95):
                pilaster(s * u, LOWER + 0.6, EAVE - 1.6, w=0.65, out=0.35)
            volute(s)
            kit.surround(kit.opening(1.9, 3.2, 7.4, 8.35, u=s * 9.55), 0.35, 0.25, WALL)
        band(-XA - 0.2, XA + 0.2, 9.9, 10.7, 0.5)
        band(-XA - 0.45, XA + 0.45, 10.7, LOWER, 0.85)
        band(-XN - 0.1, XN + 0.1, LOWER, LOWER + 0.6, 0.45)
        kit.surround(kit.opening(2.6, 0.45, 4.5, 5.8), 0.45, 0.3, WALL)
        for s in (1, -1):
            pilaster(s * 2.05, 0.4, 6.4, w=0.55, out=0.55)
        band(-2.6, 2.6, 6.4, 6.9, 0.7)
        kit.prism(kit.segmental(-2.6, 2.6, 6.9, 0.8, steps=8), -0.05, 0.7, WALL, axis="y")
        kit.surround(kit.trace(kit.Polygon(0.75, 20, y=8.4)), 0.3, 0.25, WALL)
        for u in (-3.0, 0.0, 3.0):
            kit.surround(kit.opening(1.5, 12.3, 14.7, 15.45, u=u), 0.25, 0.2, WALL)
            statue(u, -0.3, 12.35, 2.2)
        kit.surround(kit.trace(kit.Polygon(1.55, 28, y=17.9)), 0.45, 0.3, WALL)
        band(-XN - 0.25, XN + 0.25, EAVE - 1.6, EAVE - 0.5, 0.45)
        band(-XN - 0.6, XN + 0.6, EAVE - 0.5, EAVE, 0.9)
        with kit.frame(z=EAVE):
            gable_dress()


def gable_dress():
    band(-XN + 0.1, XN - 0.1, 2.9, 3.3, 0.45)
    band(-3.95, 3.95, 7.0, 7.4, 0.4)
    band(-2.25, 2.25, 10.6, 10.9, 0.35)
    kit.surround(kit.opening(1.6, 0.9, 4.0, 4.8), 0.3, 0.25, WALL)
    statue(0.0, -0.25, 0.95, 2.4)
    for s in (1, -1):
        medallion = kit.trace(kit.Polygon(0.8, 16, x=s * 2.75, y=1.8))
        kit.prism(medallion, 0.0, 0.2, WALL, axis="y")
        kit.surround(medallion, 0.25, 0.3, SHADE)
        for u, z0, h in ((5.6, 3.3, 2.2), (3.25, 7.4, 1.9)):
            kit.box(s * u - 0.45, -0.45, z0, s * u + 0.45, 0.35, z0 + 0.7, WALL)
            statue(s * u, -0.05, z0 + 0.7, h)
        pilaster(s * 1.55, 7.4, 10.6, w=0.5, out=0.3)
        kit.needle(s * 2.0, -0.25, 11.2, 12.4, 0.3, WALL, sides=4)
    medallion = kit.trace(kit.Polygon(0.95, 20, y=5.9))
    kit.prism(medallion, 0.0, 0.2, WALL, axis="y")
    kit.surround(medallion, 0.3, 0.3, SHADE)
    for s in (1, -1):
        kit.surround(kit.trace(kit.Polygon(0.36, 12, x=s * 1.8, y=4.4)), 0.18, 0.2, WALL)
    kit.surround(kit.trace(kit.Polygon(0.55, 14, y=8.9)), 0.2, 0.25, WALL)
    kit.box(-0.5, -0.9, 12.0, 0.5, 0.1, 12.9, WALL)
    kit.lathe([(0.0, 12.9), (0.3, 12.95), (0.46, 13.3), (0.3, 13.65), (0.12, 13.75), (0.0, 13.8)], COPPER, 0.0, -0.4, segments=12)
    cross(0.0, -0.4, 13.75, 2.2, 0.22)


def cross(x, y, z, h, t, colour=ROOF):
    kit.box(x - t / 2, y - t / 2, z, x + t / 2, y + t / 2, z + h, colour)
    kit.box(x - 0.32 * h, y - t / 2, z + 0.62 * h, x + 0.32 * h, y + t / 2, z + 0.62 * h + t, colour)


def sides():
    for s in (1, -1):
        aisle = ((s * XA, YE), (s * XA, YW)) if s > 0 else ((s * XA, YW), (s * XA, YE))
        with kit.side(*aisle) as length:
            for k in range(BAYS + 1):
                u = min(max(k * length / BAYS, 0.6), length - 0.6)
                pilaster(u - 0.55, 0.9, AISLE - 0.9, w=0.8, out=0.35)
                pilaster(u + 0.55, 0.9, AISLE - 0.9, w=0.8, out=0.35)
            band(0.0, length, AISLE - 0.9, AISLE, 0.5)
            for k, y in enumerate(bays(YW, YE, BAYS)):
                u = abs(y - aisle[0][1])
                if k % 2:
                    kit.surround(kit.trace(kit.Polygon(1.2, 20, x=u, y=6.2)), 0.35, 0.25, WALL)
                else:
                    kit.surround(kit.opening(2.0, 3.6, 8.0, 9.0, u=u), 0.3, 0.2, WALL)
        nave = ((s * XN, YE), (s * XN, YW + 0.9)) if s > 0 else ((s * XN, YW + 0.9), (s * XN, YE))
        with kit.side(*nave) as length:
            band(0.0, length, EAVE - 1.6, EAVE - 0.5, 0.45)
            band(0.0, length, EAVE - 0.5, EAVE, 0.85)
            for k in range(14):
                u = (k + 0.5) * length / 14
                kit.relief(u - 0.25, u + 0.25, EAVE - 1.3, EAVE - 0.8, 0.5, VOID)
            for y in bays(YW, YE, BAYS):
                kit.surround(kit.trace(kit.Polygon(1.3, 20, x=abs(y - nave[0][1]), y=18.3)), 0.35, 0.25, WALL)
        for y in bays(YW, YE, BAYS)[:-1]:
            y += (YE - YW) / BAYS / 2
            with kit.frame(s * XN, y, turn=90.0 * s):
                kit.prism([(0.0, CLERESTORY - 0.6), (2.2, AISLE + 1.9), (2.2, 16.0), (0.0, 20.2)], -0.45, 0.45, WALL, axis="x")
                kit.box(-0.5, 1.7, AISLE + 1.4, 0.5, 2.7, 16.4, WALL)
                statue(0.0, 2.2, 16.4, 2.2)
    for k, y in enumerate(CHOIR_BAYS[:-1]):
        buttress(CS, (y + CHOIR_BAYS[k + 1]) / 2, 90.0)
    buttress(CS, YE + 1.2, 90.0)
    for x, y in APSE:
        buttress(x, y, math.degrees(math.atan2(x - CM, y - YC + 1.0)))
    with kit.side((CS, YE), (CS, YC)) as length:
        band(0.0, length, CHOIR_EAVE - 0.9, CHOIR_EAVE, 0.45)


def buttress(x, y, turn, top=15.0):
    with kit.frame(x, y, turn=turn):
        kit.box(-0.6, -0.2, 0.0, 0.6, 1.5, top - 1.8, WALL)
        kit.prism([(-0.2, top - 1.8), (1.5, top - 1.8), (-0.2, top)], -0.6, 0.6, WALL, axis="x")


def roofs():
    kit.gable(-XN - 0.35, XN + 0.35, YW + 0.6, YE + 0.35, EAVE, RIDGE - EAVE, WALL, ROOF)
    for s in (1, -1):
        kit.lean_to(*sorted((s * XN, s * (XA + 0.35))), YW + 0.9, YE + 0.2, AISLE, CLERESTORY - AISLE, WALL, ROOF, "+x" if s > 0 else "-x")
    z0, rise = CHOIR_EAVE, CHOIR_RIDGE - CHOIR_EAVE
    kit.gable(CN - 0.35, CS + 0.35, YE, YC, z0, rise, WALL, ROOF)
    apex, ridge = (CM, YC + 0.6, CHOIR_RIDGE), (CM, YC, CHOIR_RIDGE)
    eave = [(CS + 0.35, YC, z0), (CM + 2.25, YA + 0.35, z0), (CM - 2.25, YA + 0.35, z0), (CN - 0.35, YC, z0)]
    for a, b in zip(eave, eave[1:]):
        kit.face([a, b, apex], ((a[0] + b[0]) / 2 - CM, (a[1] + b[1]) / 2 - YC, 1.0), ROOF)
    kit.face([eave[0], ridge, apex], (1.0, 0.0, 0.5), ROOF)
    kit.face([eave[3], apex, ridge], (-1.0, 0.0, 0.5), ROOF)
    kit.face(eave, (0, 0, -1), ROOF)


def tower():
    tx, ty = (TX0 + TX1) / 2, (TY0 + TY1) / 2
    loop = kit.Loop(chamfered(TX0, TX1, TY0, TY1, CHAMFER))
    kit.sweep(loop, [(-0.3, 0.0), (0.3, 0.0), (0.3, 1.2), (-0.3, 1.2)], WALL, closed=True, smooth=False)
    kit.sweep(loop, [(-0.3, EAVE - 0.7), (0.35, EAVE - 0.7), (0.35, EAVE), (-0.3, EAVE)], WALL, closed=True, smooth=False)
    kit.sweep(loop, [(-0.3, SHAFT - 1.0), (0.3, SHAFT - 1.0), (0.65, SHAFT - 0.35), (0.65, SHAFT), (-0.3, SHAFT)], WALL, closed=True, smooth=False)
    for a, b in tower_faces():
        with kit.side(a, b) as length:
            kit.surround(kit.opening(1.3, 25.0, 28.8, 29.45, u=length / 2), 0.25, 0.2, WALL)
            for u in (0.3, length - 0.3):
                kit.relief(u - 0.3, u + 0.3, EAVE, SHAFT - 1.0, 0.25, WALL)
    inset = 0.6
    upper = chamfered(TX0 + inset, TX1 - inset, TY0 + inset, TY1 - inset, CHAMFER - 0.25)
    kit.prism(upper, SHAFT, CLOCK, WALL)
    kit.sweep(kit.Loop(upper), [(-0.3, CLOCK - 0.5), (0.25, CLOCK - 0.5), (0.55, CLOCK - 0.15), (0.55, CLOCK), (-0.3, CLOCK)], WALL, closed=True, smooth=False)
    faces = list(zip(upper[::-1], upper[::-1][1:] + upper[::-1][:1]))
    for i, (a, b) in enumerate(faces):
        with kit.side(a, b) as length:
            mid = length / 2
            if i % 2 == 0:
                kit.prism(kit.trace(kit.Polygon(1.15, 24, x=mid, y=35.7)), -0.05, 0.15, GOLD, axis="y")
                kit.prism(kit.trace(kit.Polygon(0.95, 24, x=mid, y=35.7)), 0.1, 0.2, ROOF, axis="y")
                kit.box(mid - 0.07, 0.18, 35.65, mid + 0.07, 0.28, 36.45, GOLD)
                kit.box(mid - 0.07, 0.18, 35.15, mid + 0.07, 0.28, 35.75, GOLD)
            else:
                kit.relief(mid - 0.4, mid + 0.4, 35.0, 36.4, 0.05, VOID)
    kit.wall(kit.Loop(chamfered(TX0 + 0.1, TX1 - 0.1, TY0 + 0.1, TY1 - 0.1, CHAMFER)), SHAFT, SHAFT + 1.0, 0.2, ROOF)
    bell = [(4.1, CLOCK), (4.1, CLOCK + 0.35), (3.8, CLOCK + 0.7), (3.5, CLOCK + 1.6), (2.9, CLOCK + 2.6), (2.1, CLOCK + 3.4), (1.4, CLOCK + 4.0), (1.15, BELL)]
    kit.lathe(bell, COPPER, tx, ty, segments=32)
    kit.openings(kit.Polygon(1.15, 8, start=22.5, x=tx, y=ty), 8, BELL, LANTERN, 0.5, BELL + 0.5, LANTERN - 0.5, COPPER, VOID, depth=0.25, back=0.3, arch=True)
    kit.prism(kit.trace(kit.Polygon(1.45, 8, start=22.5, x=tx, y=ty)), LANTERN, LANTERN + 0.4, COPPER)
    top = LANTERN + 0.4
    bulb = [(1.25, top), (1.45, top + 0.5), (1.52, top + 1.1), (1.35, top + 1.9), (0.9, top + 2.6), (0.42, top + 3.1), (0.3, top + 3.4), (0.45, top + 3.75), (0.42, top + 4.05), (0.2, top + 4.3), (0.12, top + 5.8), (0.0, top + 6.4)]
    kit.lathe(bulb, COPPER, tx, ty, segments=24)
    kit.lathe([(0.0, top + 5.0), (0.22, top + 5.05), (0.34, top + 5.3), (0.22, top + 5.55), (0.0, top + 5.6)], GOLD, tx, ty, segments=12)
    cross(tx, ty, top + 6.2, 1.9, 0.2, GOLD)


# The free-standing belfry of 1734 on its own outline (OpenStreetMap way 151650827).
BELFRY = [(24.034542, 49.839112), (24.034597, 49.839194), (24.034478, 49.839227), (24.034423, 49.839144)]
B_PLINTH, B_STRING, B_CORNICE, B_EAVES, B_RISE = 0.8, 7.6, 15.4, 16.6, 4.0


def belfry():
    c = [kit.local("bernardine_church", lon, lat) for lon, lat in BELFRY]
    cx, cy = sum(p[0] for p in c) / 4, sum(p[1] for p in c) / 4
    a = (math.dist(c[0], c[1]) + math.dist(c[2], c[3])) / 4
    b = (math.dist(c[1], c[2]) + math.dist(c[3], c[0])) / 4
    turn = math.degrees(math.atan2(c[1][0] - c[0][0], c[1][1] - c[0][1]))
    with kit.frame(cx, cy, turn=turn):
        faces = [((b, -a), (b, a)), ((b, a), (-b, a)), ((-b, a), (-b, -a)), ((-b, -a), (b, -a))]

        def body():
            kit.box(-b, -a, 0.0, b, a, B_EAVES, WALL)

        def openings():
            for p, q in faces:
                with kit.side(p, q) as length:
                    kit.hole(kit.opening(1.9, 9.9, 12.95, 13.9, u=length / 2), 0.6, SHADE, VOID)
                    kit.hole(kit.opening(1.2, 3.2, 4.6, 5.2, u=length / 2), 0.4, SHADE, GLASS)

        kit.carve(body, openings)
        kit.box(-b - 0.25, -a - 0.25, 0.0, b + 0.25, a + 0.25, B_PLINTH, SHADE)
        kit.box(-b - 0.2, -a - 0.2, B_STRING - 0.3, b + 0.2, a + 0.2, B_STRING + 0.3, WALL)
        for sx in (-1, 1):
            for sy in (-1, 1):
                x, y = sx * b, sy * a
                kit.box(min(x, x - sx * 0.9), min(y, y - sy * 0.9), B_PLINTH, max(x, x + sx * 0.2), max(y, y + sy * 0.2), B_CORNICE, WALL)
        kit.box(-b - 0.3, -a - 0.3, B_CORNICE, b + 0.3, a + 0.3, B_CORNICE + 0.6, WALL)
        kit.box(-b - 0.6, -a - 0.6, B_CORNICE + 0.6, b + 0.6, a + 0.6, B_EAVES, WALL)
        kit.hip(-b - 0.6, b + 0.6, -a - 0.6, a + 0.6, B_EAVES, B_RISE, ROOF)
        top = B_EAVES + B_RISE - 0.25
        kit.blob(0.3, 0.3, ROOF, 0.0, 0.0, top + 0.3, segments=12, steps=5)
        cross(0.0, 0.0, top + 0.55, 1.6, 0.16)


def turret(x=-7.5, y=YW + 2.3, r=1.35, top=29.6):
    kit.cylinder(r, AISLE, top, WALL, x, y, segments=20)
    kit.ring(0.0, r + 0.3, top, top + 0.45, WALL, x, y, segments=20)
    kit.lathe([(r + 0.1, top + 0.45), (0.9 * r, top + 0.9), (0.4, top + 1.3), (0.0, top + 1.4)], ROOF, x, y, segments=20)


kit.carve(masses, cuts)
turret()
facade()
sides()
roofs()
tower()
belfry()

kit.finish("bernardine_church")
