import math

import kit

AQUA, SHADE, WHITE, GREEN, GOLD, VOID, PAVE = "aqua_deep", "aqua_deep_shade", "marble", "emerald", "gold", "void", "terracotta"

T = 10.6
PODIUM = [(0.7, 23.5), (18.6, 11.7), (17.0, -12.0), (16.1, -25.1), (-19.2, -23.9), (-17.9, 14.1)]
LIT = {2: 3, 3: 9}
UPPER_ONLY = {2}

ARM, SIDE, WEST, EAST = 7.4, 11.9, -17.7, 13.3
SIDE_Y0, SIDE_Y1 = -7.8, 7.1
APSE_R, APSE_D = 4.9, 4.0
TURRETS = [(sx * 10.0, y) for sx in (1, -1) for y in (9.85, -10.35)]

PLINTH, COLUMN_TOP, ENTABLATURE, EAVES = 0.9, 10.5, 11.6, 12.1
ROOF_RISE, PEDIMENT_RISE = 3.3, 3.9

DRUM_R, DRUM_BAND, DRUM_TOP = 6.5, 15.6, 24.8
DOME = [(6.75, 25.9), (6.85, 26.6), (6.8, 27.5), (6.55, 28.6), (6.1, 29.8), (5.4, 31.1), (4.5, 32.3), (3.4, 33.4), (2.3, 34.3), (1.55, 35.0), (1.4, 35.3)]
LANTERN = [(1.45, 35.7), (1.9, 36.2), (2.45, 37.0), (2.55, 37.7), (2.25, 38.5), (1.6, 39.3), (1.15, 39.8)]
LANTERN_TOP = [(1.4, 40.3), (1.6, 41.0), (1.45, 41.7), (1.0, 42.6), (0.5, 43.6), (0.2, 44.4), (0.0, 44.75)]

CUPOLA = [(2.05, 25.4), (1.95, 25.9), (1.6, 26.6), (1.05, 27.3), (0.75, 27.9), (0.95, 28.4), (1.35, 29.1), (1.45, 29.8), (1.3, 30.6), (0.95, 31.5), (0.55, 32.6), (0.2, 33.6), (0.0, 33.9)]

STAIR_TOP, STAIR_TURN, STAIR_RUN, STAIR_HALF, PARAPET = (17.0, -12.0), 113.8, 30.0, 3.0, 0.7
FLIGHTS = [(30, 0.5, 0.19), (27, 11.5 / 27, None)]
LANDING = 3.5
STAIR_GAP = 4.2


def apse():
    return [(APSE_R * math.sin(math.radians(a)), EAST + APSE_D * math.cos(math.radians(a))) for a in range(90, -91, -10)]


def cross():
    east = [(ARM, EAST), (APSE_R, EAST)] + apse()[1:-1] + [(-APSE_R, EAST), (-ARM, EAST)]
    return [(-ARM, WEST), (ARM, WEST), (ARM, SIDE_Y0), (SIDE, SIDE_Y0), (SIDE, SIDE_Y1), (ARM, SIDE_Y1)] + east + [(-ARM, SIDE_Y1), (-SIDE, SIDE_Y1), (-SIDE, SIDE_Y0), (-ARM, SIDE_Y0)]


FRONTS = [((ARM, WEST), (-ARM, WEST)), ((SIDE, SIDE_Y1), (SIDE, SIDE_Y0)), ((-SIDE, SIDE_Y0), (-SIDE, SIDE_Y1))]
FLANKS = [((-ARM, WEST), (-ARM, SIDE_Y0)), ((ARM, SIDE_Y0), (ARM, WEST)), ((-ARM, SIDE_Y1), (-ARM, EAST)), ((ARM, EAST), (ARM, SIDE_Y1))]


def faces():
    return list(zip(PODIUM, PODIUM[1:] + PODIUM[:1]))


def oval(u, z, a, b, steps=20):
    return [(u + a * math.sin(2 * math.pi * k / steps), z + b * math.cos(2 * math.pi * k / steps)) for k in range(steps)]


def windows(i, length):
    count = LIT.get(i, 0)
    bay = length / max(1, count)
    for k in range(count):
        u = (k + 0.5) * bay
        if i not in UPPER_ONLY:
            yield kit.opening(1.5, 1.4, 4.1, 4.1, u=u)
        yield kit.opening(1.5, 5.9, 8.6, 8.6, u=u)


def front_door(length):
    return kit.opening(2.2, T + PLINTH, T + 5.6, T + 6.7, u=length / 2)


def front_oval(length):
    return oval(length / 2, T + 8.6, 0.85, 1.1)


def flank_window(length):
    return kit.opening(1.8, T + 2.4, T + 6.6, T + 7.5, u=length / 2)


def body():
    kit.prism(PODIUM, 0.0, T, AQUA, cap=PAVE)
    kit.prism(cross(), T, T + ENTABLATURE, AQUA)


def cuts():
    for i, (a, b) in enumerate(faces()):
        with kit.side(a, b) as length:
            for w in windows(i, length):
                kit.hole(w, 0.6, SHADE, VOID)
    for a, b in FRONTS:
        with kit.side(a, b) as length:
            kit.hole(front_door(length), 0.9, SHADE, VOID)
            kit.hole(front_oval(length), 0.6, SHADE, VOID)
    for a, b in FLANKS:
        with kit.side(a, b) as length:
            kit.hole(flank_window(length), 0.8, SHADE, VOID)
    with kit.frame(0.0, EAST + APSE_D):
        kit.hole(kit.opening(1.8, T + 2.4, T + 6.6, T + 7.5), 1.2, SHADE, VOID, proud=1.0)


def podium_dress():
    path = kit.Loop(PODIUM)
    kit.wall(path, 0.0, 0.7, 0.6, WHITE, offset=0.2)
    kit.wall(path, 9.7, T, 0.75, WHITE, offset=0.35)
    for i, (a, b) in enumerate(faces()):
        with kit.side(a, b) as length:
            gaps = {1: [(length - STAIR_GAP, length + 1.0)], 2: [(-1.0, STAIR_GAP)]}.get(i, [])
            for u0, u1 in kit.spans(0.0, length, gaps):
                kit.box(u0, -0.4, T, u1, 0.1, T + 0.3, WHITE)
                kit.box(u0, -0.25, T + 0.3, u1, -0.05, T + 1.1, VOID)
            posts = max(1, round(length / 5.5))
            for k in range(posts):
                u = k * length / posts + (0.4 if k == 0 else 0.0)
                if not any(g0 - 0.5 < u < g1 + 0.5 for g0, g1 in gaps):
                    post(u, -0.3)
            for g0, g1 in gaps:
                for u in (g0, g1):
                    if 0.0 < u < length:
                        post(u, -0.3)
            for u0, u1 in ((0.0, 1.3), (length - 1.3, length)):
                kit.relief(u0, u1, 0.7, 9.7, 0.3, WHITE)
            count = LIT.get(i, 0)
            if count:
                bay = length / count
                for w in windows(i, length):
                    kit.surround(w, 0.3, 0.15, WHITE)
                for k in range(3, count, 3):
                    kit.relief(k * bay - 0.45, k * bay + 0.45, 0.7, 9.7, 0.22, WHITE)
            else:
                kit.relief(1.3, length - 1.3, 5.0, 5.4, 0.15, WHITE, bottom=True)


def post(u, v, z=T, height=1.3):
    kit.box(u - 0.4, v - 0.4, z, u + 0.4, v + 0.4, z + height, WHITE)
    kit.box(u - 0.5, v - 0.5, z + height, u + 0.5, v + 0.5, z + height + 0.2, VOID)
    kit.lathe([(0.15, z + height + 0.2), (0.32, z + height + 0.45), (0.3, z + height + 0.7), (0.08, z + height + 0.95), (0.0, z + height + 1.0)], VOID, u, v, segments=8)


def column(x, y, z0, z1, r, colour=WHITE):
    top = z1 - 0.9
    kit.column(x, y, z0, top - z0, r, colour, capital=False)
    kit.lathe([(0.87 * r, top), (1.4 * r, top + 0.75)], GOLD, x, y, segments=10)
    kit.box(x - 1.45 * r, y - 1.45 * r, top + 0.75, x + 1.45 * r, y + 1.45 * r, z1, colour)


def front_columns(us, r=0.5):
    for u in us:
        column(u, 0.45, T + PLINTH, T + COLUMN_TOP, r)


def church_dress():
    outline = cross()
    kit.prism(kit.offset(outline, 1.2), T, T + PLINTH, WHITE)
    kit.prism(kit.offset(outline, 1.05), T + COLUMN_TOP, T + ENTABLATURE, WHITE)
    kit.prism(kit.offset(outline, 1.35), T + ENTABLATURE, T + EAVES, WHITE)
    for a, b in FRONTS:
        with kit.side(a, b) as length:
            mid = length / 2
            front_columns([mid - 6.4, mid - 4.1, mid + 4.1, mid + 6.4])
            kit.surround(front_door(length), 0.4, 0.2, WHITE)
            kit.surround(front_oval(length), 0.45, 0.3, GOLD)
            pediment(length)
    for a, b in FLANKS:
        with kit.side(a, b) as length:
            kit.surround(flank_window(length), 0.35, 0.2, WHITE)
    for s in (False, True):
        with kit.frame(mirror=s):
            column(ARM + 0.45, EAST - 1.0, T + PLINTH, T + COLUMN_TOP, 0.5)
            column(6.65, EAST + 0.45, T + PLINTH, T + COLUMN_TOP, 0.5)
            for a in (20.0, 43.0):
                t = math.radians(a)
                x, y = (APSE_R + 0.45) * math.sin(t), EAST + (APSE_D + 0.45) * math.cos(t)
                column(x, y, T + PLINTH, T + COLUMN_TOP, 0.5)
            column(ARM + 0.45, WEST + 1.0, T + PLINTH, T + COLUMN_TOP, 0.5)
            column(ARM + 0.45, WEST + 3.5, T + PLINTH, T + COLUMN_TOP, 0.5)
    with kit.frame(0.0, EAST + APSE_D):
        kit.surround(kit.opening(1.8, T + 2.4, T + 6.6, T + 7.5), 0.35, 0.25, WHITE)
    with kit.side((-ARM, EAST), (ARM, EAST)) as length:
        pediment(length)
    roofs()


def pediment(length):
    z = T + EAVES
    outer = kit.segmental(-0.4, length + 0.4, z, PEDIMENT_RISE + 0.5)
    inner = kit.segmental(0.6, length - 0.6, z + 0.45, PEDIMENT_RISE - 0.2)
    kit.prism(outer, -0.6, 0.7, WHITE, axis="y")
    kit.prism(inner, -0.6, 0.8, AQUA, axis="y")
    kit.blob(0.85, 1.0, GOLD, length / 2, 0.75, z + PEDIMENT_RISE + 0.9, segments=10, steps=4)


def roofs():
    z = T + EAVES
    kit.gable(-ARM - 0.3, ARM + 0.3, WEST + 0.4, 0.0, z, ROOF_RISE, GREEN, GREEN)
    kit.gable(-ARM - 0.3, ARM + 0.3, 0.0, EAST - 0.4, z, ROOF_RISE, GREEN, GREEN)
    for turn in (90.0, 270.0):
        with kit.frame(turn=turn):
            u0, u1 = (-SIDE_Y1, -SIDE_Y0) if turn == 90.0 else (SIDE_Y0, SIDE_Y1)
            kit.gable(u0 - 0.3, u1 + 0.3, 0.0, SIDE - 0.4, z, ROOF_RISE, GREEN, GREEN)
    kit.hood(-APSE_R - 0.4, APSE_R + 0.4, EAST, z, 2.6, APSE_D + 0.5, GREEN)


def turret(x, y):
    outward = math.atan2(y, x)
    kit.cylinder(2.75, T, T + PLINTH, WHITE, x, y, segments=24)
    kit.cylinder(1.75, T, T + COLUMN_TOP, AQUA, x, y, segments=20)
    for spread in (0.0, math.pi / 2, -math.pi / 2):
        for d in (-0.3, 0.3):
            t = outward + spread + d
            column(x + 2.1 * math.cos(t), y + 2.1 * math.sin(t), T + PLINTH, T + COLUMN_TOP, 0.5)
    kit.cylinder(2.8, T + COLUMN_TOP, T + ENTABLATURE, WHITE, x, y, segments=24)
    kit.lathe([(2.8, T + ENTABLATURE), (3.1, T + EAVES), (0.0, T + EAVES)], WHITE, x, y, segments=24)
    kit.lathe([(2.3, T + EAVES), (2.3, T + 12.6), (1.9, T + 12.9), (1.9, T + 16.0), (2.3, T + 16.3), (2.3, T + 16.8), (0.0, T + 16.8)], WHITE, x, y, segments=24)
    for k in range(4):
        with kit.frame(x, y, turn=45.0 + 90.0 * k):
            kit.prism([(1.8, T + 12.6), (2.9, T + 12.6), (2.9, T + 13.4), (1.8, T + 16.0)], -0.35, 0.35, WHITE, axis="x")
    path = kit.Arc(1.6, start=-45.0, end=315.0, x=x, y=y)
    kit.openings(path, 4, T + 16.8, T + 24.6, 0.8, T + 18.0, T + 22.6, AQUA, VOID, depth=0.35, back=0.5, arch=True)
    for k in range(4):
        for d in (-17.0, 17.0):
            t = math.radians(45.0 + 90.0 * k + d)
            column(x + 1.75 * math.sin(t), y + 1.75 * math.cos(t), T + 16.8, T + 24.6, 0.22)
    kit.lathe([(1.5, T + 24.5), (2.15, T + 24.9), (2.2, T + 25.4), (0.0, T + 25.4)], WHITE, x, y, segments=24)
    profile = [(r, T + z) for r, z in CUPOLA]
    kit.lathe(profile, GREEN, x, y, segments=24)
    kit.ribs(profile[:-2], 8, 0.24, 0.08, GOLD, x, y, start=22.5)
    kit.ring(0.7, 0.85, T + 27.75, T + 28.1, GOLD, x, y, segments=16)
    finial(x, y, T + 33.85, 0.42, 3.4)


def finial(x, y, z, orb, cross):
    kit.cylinder(0.1, z - 0.1, z + 0.15, GOLD, x, y, segments=8)
    kit.lathe([(0.0, z + 0.1)] + [(orb * math.sin(math.pi * i / 8), z + 0.1 + orb - orb * math.cos(math.pi * i / 8)) for i in range(1, 8)] + [(0.0, z + 0.1 + 2 * orb)], GOLD, x, y, segments=12)
    base = z + 0.1 + 2 * orb
    w = 0.12 + 0.03 * cross
    kit.box(x - w, y - w, base, x + w, y + w, base + cross, GOLD)
    for zc, half in ((base + 0.68 * cross, 0.28 * cross), (base + 0.88 * cross, 0.15 * cross)):
        kit.box(x - half, y - w, zc - w, x + half, y + w, zc + w, GOLD)


def drum():
    kit.cylinder(DRUM_R, T + EAVES, T + DRUM_BAND, AQUA, segments=48)
    kit.ring(DRUM_R - 0.2, DRUM_R + 0.4, T + 15.0, T + DRUM_BAND, WHITE, segments=48)
    path = kit.Arc(DRUM_R, start=-22.5, end=337.5)
    kit.openings(path, 8, T + DRUM_BAND, T + DRUM_TOP, 1.8, T + 17.6, T + 23.0, AQUA, VOID, depth=0.5, back=0.8, arch=True)
    for k in range(8):
        for d in (-7.5, 7.5):
            t = math.radians(22.5 + 45.0 * k + d)
            column(6.95 * math.sin(t), 6.95 * math.cos(t), T + DRUM_BAND, T + 24.6, 0.36)
    kit.lathe([(DRUM_R - 0.1, T + 24.6), (7.25, T + 24.9), (7.4, T + 25.5), (6.75, T + 25.9)], WHITE, segments=48)
    profile = [(r, T + z) for r, z in DOME]
    kit.lathe(profile, GREEN, segments=48)
    kit.ribs(profile[:-1], 8, 0.4, 0.14, GOLD, start=22.5)
    for k in range(4):
        with kit.frame(turn=90.0 * k):
            dormer()
    kit.ring(1.3, 1.6, T + 35.2, T + 35.7, GOLD, segments=24)
    kit.lathe([(r, T + z) for r, z in LANTERN], GREEN, segments=32)
    kit.ring(1.05, 1.3, T + 39.75, T + 40.3, GOLD, segments=24)
    top = [(r, T + z) for r, z in LANTERN_TOP]
    kit.lathe(top, GREEN, segments=32)
    kit.ribs([(r, T + z) for r, z in LANTERN] + top[:-2], 8, 0.22, 0.07, GOLD)
    finial(0.0, 0.0, T + 44.7, 0.55, 4.6)


def dormer():
    z0, z1 = T + 25.9, T + 29.2
    kit.box(-1.35, 5.4, z0, 1.35, 7.6, z1, WHITE)
    kit.prism(kit.segmental(-1.6, 1.6, z1, 0.8), 5.4, 7.9, GREEN, axis="y")
    with kit.frame(y=7.6):
        kit.prism(oval(0.0, T + 27.5, 0.8, 1.05), -0.1, 0.12, VOID, axis="y")
        kit.surround(oval(0.0, T + 27.5, 0.8, 1.05), 0.35, 0.3, GOLD)


def stair():
    with kit.frame(*STAIR_TOP, turn=STAIR_TURN):
        profile, y, z = [(-1.0, 0.0), (-1.0, T), (0.0, T)], 0.0, T
        rails = [(-1.0, T + 1.1), (0.0, T + 1.1)]
        for n, going, rise in FLIGHTS:
            rise = rise or z / n
            for _ in range(n):
                z -= rise
                profile += [(y, z), (y + going, z)]
                y += going
            rails.append((y, z + 1.1 + rise))
            if y < STAIR_RUN - 1.0:
                profile.append((y + LANDING, z))
                y += LANDING
                rails.append((y, z + 1.1))
        profile[-1] = (STAIR_RUN, 0.0)
        profile = [(p, max(q, 0.0)) for p, q in profile]
        kit.prism([(p, q) for p, q in profile if not (p == STAIR_RUN and q > 0.0)], -STAIR_HALF, STAIR_HALF, VOID, axis="x")
        rails[-1] = (STAIR_RUN, 1.1)
        side = rails + [(STAIR_RUN, 0.0), (-1.0, 0.0)]
        for s in (-1, 1):
            kit.prism(side, s * STAIR_HALF, s * (STAIR_HALF + PARAPET), WHITE, axis="x")
            for py, pz in rails[1:]:
                post(s * (STAIR_HALF + PARAPET / 2), min(py, STAIR_RUN - 0.5), pz - 0.1, 1.2)


def annex():
    with kit.frame(*STAIR_TOP, turn=STAIR_TURN):
        x0, x1, y0, y1, top = STAIR_HALF + PARAPET, 10.0, -2.0, 9.0, 4.6
        kit.box(x0, y0, 0.0, x1, y1, top, AQUA)
        kit.box(x0 - 0.2, y0 - 0.2, 0.0, x1 + 0.2, y1 + 0.2, 0.5, WHITE)
        kit.box(x0 - 0.25, y0 - 0.25, top - 0.5, x1 + 0.25, y1 + 0.25, top, WHITE)
        kit.hip(x0 - 0.25, x1 + 0.25, y0 - 0.25, y1 + 0.25, top, 1.0, GREEN)
        with kit.side((x0, y1), (x1, y1)) as length:
            for u in (length * 0.28, length * 0.72):
                kit.box(u - 0.75, -0.05, 1.2, u + 0.75, 0.12, 3.4, VOID)
                kit.surround(kit.opening(1.5, 1.2, 3.4, 3.4, u=u), 0.25, 0.2, WHITE)


kit.carve(body, cuts)
podium_dress()
church_dress()
for x, y in TURRETS:
    turret(x, y)
drum()
stair()
annex()

kit.finish("st_andrews_church")
