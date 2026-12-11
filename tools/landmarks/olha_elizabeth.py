import math

import kit

WALL, STONE, ROOF, COPPER, SLATE, GLASS, VOID = "brick_vermilion_shade", "marble", "emerald", "copper", "anthracite", "glass", "void"

FRONT, FACE, BACK = -35.0, -31.5, -24.2
TOWER_IN, TOWER_OUT = 5.2, 12.7
TOWER_X, TOWER_Y, TOWER_HALF = (TOWER_IN + TOWER_OUT) / 2, (FACE + BACK) / 2, (TOWER_OUT - TOWER_IN) / 2
AISLE, TRANSEPT, CROSS_W, CROSS_E = 12.7, 15.8, 2.0, 15.0
CROSS_Y = (CROSS_W + CROSS_E) / 2
CHOIR, SIDE, SIDE_E, APSE_Y, APSE_R, RING_R = 6.4, 12.6, 27.2, 27.1, 6.4, 8.3
BAYS = [BACK, -18.1, -12.2, -6.3, CROSS_W]
BIG_X0, BIG_Y0, BIG_X1, BIG_Y1 = -15.1, -6.9, -5.2, 3.7
BIG_X, BIG_Y = (BIG_X0 + BIG_X1) / 2, (BIG_Y0 + BIG_Y1) / 2

EAVES, RIDGE, CHOIR_RIDGE = 22.0, 34.0, 33.0
FRONT_TOP, GABLE = 29.0, 36.0
LOW, LOW_TOP, APSE_TOP = 10.0, 14.5, 31.0
SHAFT, GALLERY, LANTERN, SPIRE, CROSS = 32.0, 33.0, 40.0, 58.5, 61.0
B_SHAFT, B_GALLERY, B_LANTERN, B_SPIRE, B_CROSS = 45.0, 46.0, 58.0, 85.5, 88.0

STEP = 36.0


def window(x, y, turn, w, sill, spring, crown, depth=0.8, back=GLASS, reveal=STONE):
    with kit.frame(x, y, turn=turn):
        kit.hole(kit.opening(w, sill, spring, crown, steps=3), depth, reveal, back)


def frame_band(x, y, turn, w, sill, spring, crown, band=0.4, proud=0.2):
    with kit.frame(x, y, turn=turn):
        kit.surround(kit.opening(w, sill, spring, crown, steps=3), band, proud, STONE)


def polar(r, degrees, y=APSE_Y):
    a = math.radians(degrees)
    return (r * math.cos(a), y + r * math.sin(a))


def half_ring(r):
    return [polar(r, STEP * k) for k in range(6)]


def faces(r):
    apothem = r * math.cos(math.radians(STEP / 2))
    for k in range(5):
        phi = STEP * k + STEP / 2
        x, y = polar(apothem, phi)
        yield x, y, 90.0 - phi


def masses():
    for s in (1, -1):
        x0, x1 = sorted((s * TOWER_IN, s * TOWER_OUT))
        kit.box(x0, FACE, 0.0, x1, BACK, SHAFT, WALL)
        a, b = sorted((s * 11.9, s * 13.9))
        kit.box(a, -32.4, 0.0, b, -30.5, SHAFT - 6.0, STONE)
        a, b = sorted((s * 12.3, s * 13.5))
        kit.box(a, -32.0, SHAFT - 6.0, b, -30.9, SHAFT, STONE)
        a, b = sorted((s * 4.8, s * 7.0))
        kit.box(a, -35.9, 0.0, b, FACE, 20.0, STONE)
        a, b = sorted((s * 4.9, s * 6.3))
        kit.box(a, -35.5, 20.0, b, FACE, FRONT_TOP - 1.0, STONE)
    kit.box(-TOWER_IN, FRONT, 0.0, TOWER_IN, BACK + 0.5, FRONT_TOP, WALL)
    kit.prism([(-TOWER_IN, FRONT_TOP), (TOWER_IN, FRONT_TOP), (0.0, GABLE)], FRONT, FRONT + 1.2, WALL, axis="y")
    kit.box(-4.6, FRONT - 0.3, 0.0, 4.6, FRONT + 0.5, 10.8, STONE)
    kit.box(-AISLE, BACK, 0.0, AISLE, CROSS_E, EAVES, WALL)
    kit.box(-TRANSEPT, CROSS_W, 0.0, TRANSEPT, CROSS_E, EAVES, WALL)
    for s in (1, -1):
        kit.prism([(CROSS_W, EAVES), (CROSS_E, EAVES), (CROSS_Y, RIDGE)], s * TRANSEPT, s * (TRANSEPT - 1.2), WALL, axis="x")
    kit.box(-CHOIR, CROSS_E - 0.5, 0.0, CHOIR, APSE_Y, EAVES, WALL)
    kit.prism(half_ring(APSE_R), 0.0, EAVES, WALL)
    for s in (1, -1):
        a, b = sorted((s * (CHOIR - 0.2), s * SIDE))
        kit.box(a, CROSS_E - 0.2, 0.0, b, SIDE_E, LOW, WALL)
    kit.prism(half_ring(RING_R), 0.0, LOW, WALL)
    kit.box(BIG_X0, BIG_Y0, 0.0, BIG_X1, BIG_Y1, B_SHAFT, WALL)
    kit.box(AISLE - 0.2, -2.1, 0.0, 15.9, 2.1, 5.5, WALL)


def cuts():
    for s in (1, -1):
        side = 90.0 * s
        for a, b in zip(BAYS, BAYS[1:]):
            y = (a + b) / 2
            if s < 0 and b == CROSS_W:
                continue
            if b == CROSS_W:
                window(s * AISLE, y, side, 2.6, 8.0, 15.5, 18.0)
            else:
                window(s * AISLE, y, side, 3.2, 4.5, 15.5, 18.5)
        window(s * TOWER_OUT, TOWER_Y, side, 2.4, 4.0, 15.0, 17.4)
        window(s * TOWER_X, FACE, 180.0, 2.6, 4.0, 15.0, 17.6)
        for face_x, face_y, turn in ((s * TOWER_X, FACE, 180.0), (s * TOWER_OUT, TOWER_Y, side)):
            for u in (-1.0, 1.0):
                with kit.frame(face_x, face_y, turn=turn):
                    kit.hole(kit.opening(1.3, 21.5, 27.2, 28.9, u=u, steps=3), 0.8, STONE, VOID)
        with kit.frame(s * TRANSEPT, CROSS_Y, turn=side):
            kit.hole(kit.opening(7.4, 4.0, 13.5, 19.6, steps=4), 0.9, STONE, GLASS)
        window(s * CHOIR, 17.2, side, 1.8, 15.5, 19.2, 20.6)
        window(s * CHOIR, 21.0, side, 1.8, 15.5, 19.2, 20.6)
        window(s * 9.6, SIDE_E, 0.0, 2.2, 3.0, 7.0, 8.4)
    for x, y, turn in faces(APSE_R):
        window(x, y, turn, 1.8, 14.8, 19.0, 20.6)
    for x, y, turn in faces(RING_R):
        window(x, y, turn, 2.0, 2.8, 7.0, 8.6)
    window(0.0, FRONT - 0.3, 180.0, 4.4, 0.0, 7.0, 10.0, depth=1.8, back=VOID)
    for u in (-3.2, -1.6, 0.0, 1.6, 3.2):
        window(u, FRONT, 180.0, 0.9, 11.4, 13.0, 13.8, depth=0.5)
    with kit.frame(0.0, FRONT, turn=180.0):
        kit.hole(kit.trace(kit.Polygon(4.0, 24, x=0.0, y=19.2)), 0.9, STONE, GLASS)
        kit.hole(kit.opening(1.6, 30.0, 32.4, 33.6, steps=3), 0.7, STONE, VOID)
    window(BIG_X0, BIG_Y, -90.0, 2.4, 5.0, 15.0, 17.4)
    for x, y, turn in ((BIG_X0, BIG_Y, -90.0), (BIG_X, BIG_Y0, 180.0), (BIG_X, BIG_Y1, 0.0), (BIG_X1, BIG_Y, 90.0)):
        for u in (-1.2, 1.2):
            with kit.frame(x, y, turn=turn):
                kit.hole(kit.opening(1.5, 30.5, 36.0, 37.8, u=u, steps=3), 0.8, STONE, VOID)


def frames():
    for s in (1, -1):
        side = 90.0 * s
        for a, b in zip(BAYS, BAYS[1:]):
            y = (a + b) / 2
            if s < 0 and b == CROSS_W:
                continue
            if b == CROSS_W:
                frame_band(s * AISLE, y, side, 2.6, 8.0, 15.5, 18.0)
            else:
                frame_band(s * AISLE, y, side, 3.2, 4.5, 15.5, 18.5, band=0.5)
        frame_band(s * TOWER_OUT, TOWER_Y, side, 2.4, 4.0, 15.0, 17.4)
        frame_band(s * TOWER_X, FACE, 180.0, 2.6, 4.0, 15.0, 17.6)
        for face_x, face_y, turn in ((s * TOWER_X, FACE, 180.0), (s * TOWER_OUT, TOWER_Y, side)):
            frame_band(face_x, face_y, turn, 3.3, 21.0, 27.2, 29.6, band=0.35)
        with kit.frame(s * TRANSEPT, CROSS_Y, turn=side):
            kit.surround(kit.opening(7.4, 4.0, 13.5, 19.6, steps=4), 0.6, 0.3, STONE)
        rose(s * (TRANSEPT - 0.3), CROSS_Y, side, 14.6, 2.6, 8)
        with kit.frame(s * (TRANSEPT - 0.3), CROSS_Y, turn=side):
            for u in (-1.3, 1.3):
                kit.box(u - 0.2, 0.0, 4.0, u + 0.2, 0.35, 12.0, STONE)
    for x, y, turn in faces(APSE_R):
        frame_band(x, y, turn, 1.8, 14.8, 19.0, 20.6, band=0.3)
    for x, y, turn in faces(RING_R):
        frame_band(x, y, turn, 2.0, 2.8, 7.0, 8.6, band=0.3)
    with kit.frame(0.0, FRONT - 0.3, turn=180.0):
        archivolt(kit.opening(4.4, 0.0, 7.0, 10.0, steps=4), 1.1, 0.5)
    with kit.frame(0.0, FRONT, turn=180.0):
        kit.surround(kit.opening(9.2, 10.8, 20.5, 27.4, steps=4), 0.6, 0.35, STONE)
    rose(0.0, FRONT, 180.0, 19.2, 4.0, 12)
    frame_band(BIG_X0, BIG_Y, -90.0, 2.4, 5.0, 15.0, 17.4)


# Inside a side frame: a band `band` wide and `proud` out round the jambs and head of an outline standing on its sill, open at its foot.
def archivolt(outline, band, proud):
    outer = [tuple(p) for p in kit.offset(outline, band)]
    (x0, z0), (x1, _) = outline[0], outline[1]
    outer[0], outer[1] = (x0 - band, z0), (x1 + band, z0)
    n = len(outline)
    for i in range(1, n):
        j = (i + 1) % n
        kit.face([(p, proud, q) for p, q in (outline[i], outer[i], outer[j], outline[j])], (0, 1, 0), STONE)
        for (a, b), (c, d) in (((outer[i], outer[j]), (outline[i], outline[j])), ((outline[i], outline[j]), (outer[i], outer[j]))):
            away = ((a[0] + b[0] - c[0] - d[0]) / 2, 0.0, (a[1] + b[1] - c[1] - d[1]) / 2)
            kit.face([(a[0], -0.05, a[1]), (b[0], -0.05, b[1]), (b[0], proud, b[1]), (a[0], proud, a[1])], away, STONE)


# A rose on the wall at (x, y) facing `turn`: its ring, hub and `spokes` radiating bars, centred z, radius r.
def rose(x, y, turn, z, r, spokes):
    with kit.frame(x, y, turn=turn):
        kit.surround(kit.trace(kit.Polygon(r, 24, x=0.0, y=z)), 0.55, 0.3, STONE)
        kit.prism(kit.trace(kit.Polygon(0.25 * r, 12, x=0.0, y=z)), -0.4, 0.15, STONE, axis="y")
        for k in range(spokes):
            a = 2 * math.pi * k / spokes
            p = (0.22 * r * math.sin(a), -0.15, z + 0.22 * r * math.cos(a))
            q = (0.97 * r * math.sin(a), -0.15, z + 0.97 * r * math.cos(a))
            kit.bar(p, q, 0.06 * r, STONE, sides=4, capped=False)


def roofs():
    kit.prism([(-AISLE - 0.4, EAVES - 0.3), (AISLE + 0.4, EAVES - 0.3), (0.0, RIDGE)], BACK, CROSS_E, ROOF, axis="y")
    low = EAVES + 12.0 * (1 - TOWER_IN / AISLE)
    kit.prism([(-TOWER_IN, low), (TOWER_IN, low), (0.0, RIDGE)], FRONT + 1.2, BACK, ROOF, axis="y")
    kit.prism([(CROSS_W - 0.3, EAVES - 0.3), (CROSS_E + 0.3, EAVES - 0.3), (CROSS_Y, RIDGE)], -TRANSEPT + 1.2, TRANSEPT - 1.2, ROOF, axis="x")
    kit.prism([(-CHOIR - 0.3, EAVES - 0.3), (CHOIR + 0.3, EAVES - 0.3), (0.0, CHOIR_RIDGE)], CROSS_E, APSE_Y, ROOF, axis="y")
    apex = (0.0, APSE_Y, CHOIR_RIDGE)
    eave = [(x, y, EAVES - 0.3) for x, y in half_ring(APSE_R + 0.3)]
    for a, b in zip(eave, eave[1:]):
        kit.face([a, b, apex], ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 - APSE_Y, 1.0), ROOF)
    kit.face(eave, (0, 0, -1), ROOF)
    for s in (1, -1):
        a, b = sorted((s * (CHOIR - 0.2), s * (SIDE + 0.3)))
        kit.lean_to(a, b, CROSS_E, SIDE_E + 0.3, LOW, LOW_TOP - LOW, WALL, ROOF, "+x" if s > 0 else "-x")
    outer = half_ring(RING_R + 0.3)
    inner = half_ring(APSE_R - 0.1)
    for (oa, ob), (ia, ib) in zip(zip(outer, outer[1:]), zip(inner, inner[1:])):
        quad = [(*oa, LOW), (*ob, LOW), (*ib, LOW_TOP), (*ia, LOW_TOP)]
        mid = ((oa[0] + ob[0]) / 2, (oa[1] + ob[1]) / 2 - APSE_Y, 1.5)
        kit.face(quad, mid, ROOF)
        kit.face([(*oa, LOW), (*ob, LOW), (*ib, LOW), (*ia, LOW)], (0, 0, -1), ROOF)
    for k in (0, 5):
        (ox, oy), (ix, iy) = outer[k], inner[k]
        kit.face([(ox, oy, LOW), (ix, iy, LOW_TOP), (ix, iy, LOW)], (0, -1 if k == 0 else 1, 0), ROOF)
    kit.hip(AISLE - 0.4, 16.2, -2.4, 2.4, 5.5, 2.2, ROOF)


def gablet(x, y, z, turn, w=4.2, rise=3.4, deep=4.0):
    with kit.frame(x, y, turn=turn):
        kit.prism([(-w / 2, z), (w / 2, z), (0.0, z + rise)], -deep, 0.3, ROOF, axis="y")
        kit.prism([(-w / 2 - 0.25, z - 0.1), (w / 2 + 0.25, z - 0.1), (0.0, z + rise + 0.35), (0.0, z + rise - 0.1)], 0.05, 0.4, STONE, axis="y")


def eaves():
    for s in (1, -1):
        side = 90.0 * s
        a, b = sorted((s * AISLE, s * (AISLE + 0.3)))
        kit.box(a, BACK, EAVES - 1.4, b, CROSS_W, EAVES - 0.2, STONE)
        a, b = sorted((s * CHOIR, s * (CHOIR + 0.3)))
        kit.box(a, CROSS_E, EAVES - 1.2, b, APSE_Y, EAVES - 0.2, STONE)
        for a, b in zip(BAYS, BAYS[1:]):
            if s < 0 and b == CROSS_W:
                continue
            gablet(s * (AISLE + 0.1), (a + b) / 2, EAVES - 0.3, side)
        a, b = sorted((s * TRANSEPT, s * (TRANSEPT + 0.3)))
        kit.prism([(CROSS_W - 0.6, EAVES - 0.4), (CROSS_Y, RIDGE + 0.4), (CROSS_Y, RIDGE - 0.5), (CROSS_W + 0.2, EAVES - 0.4)], s * (TRANSEPT + 0.25), s * (TRANSEPT - 1.4), STONE, axis="x")
        kit.prism([(CROSS_E + 0.6, EAVES - 0.4), (CROSS_Y, RIDGE + 0.4), (CROSS_Y, RIDGE - 0.5), (CROSS_E - 0.2, EAVES - 0.4)], s * (TRANSEPT + 0.25), s * (TRANSEPT - 1.4), STONE, axis="x")
        kit.box(a, CROSS_W, EAVES - 1.4, b, CROSS_E, EAVES - 0.4, STONE)
        kit.prism([(s * 5.6, FRONT_TOP - 0.2), (0.0, GABLE + 0.6), (0.0, GABLE - 0.3), (s * 4.8, FRONT_TOP - 0.2)], FRONT - 0.2, FRONT + 1.4, STONE, axis="y")
    kit.pinnacle(0.0, FRONT + 0.6, GABLE - 0.6, GABLE + 0.6, GABLE + 3.2, 0.9, STONE, spikes=False)
    kit.statue(0.0, FRONT + 0.1, 30.0, 2.9, STONE, segments=8)
    for s in (1, -1):
        kit.pinnacle(s * TRANSEPT, CROSS_Y, RIDGE - 0.4, RIDGE + 0.6, RIDGE + 3.2, 0.9, STONE, spikes=False)
    for x, y, turn in faces(APSE_R + 0.15):
        with kit.frame(x, y, turn=turn):
            kit.box(-1.7, -0.2, EAVES - 1.2, 1.7, 0.15, EAVES - 0.2, STONE)
    for x, y, turn in faces(RING_R):
        gablet(x, y, LOW - 0.1, turn, w=3.0, rise=2.4, deep=2.2)


def buttress(x, y, wx, wy, z1, tip):
    kit.box(x - wx / 2, y - wy / 2, 0.0, x + wx / 2, y + wy / 2, z1, STONE)
    kit.pinnacle(x, y, z1, z1 + 2.2, tip, min(wx, wy) * 0.85, STONE)


def buttresses():
    for s in (1, -1):
        for y in BAYS[1:4]:
            if s < 0 and y == BAYS[3]:
                continue
            buttress(s * (AISLE + 0.6), y, 1.4, 1.3, EAVES - 2.5, EAVES + 4.5)
        for y in (2.75, 14.45):
            buttress(s * (TRANSEPT + 0.4), y, 1.2, 1.5, EAVES - 1.5, EAVES + 5.0)
        buttress(s * 15.2, 15.6, 1.2, 1.0, LOW + 2.0, LOW + 6.0)
        kit.pinnacle(s * 5.6, -34.0, FRONT_TOP - 1.0, FRONT_TOP + 1.2, FRONT_TOP + 5.0, 1.3, STONE, figure=2.4)
    buttress(15.85, -2.1, 1.2, 1.2, 5.5, 9.0)
    buttress(15.85, 2.1, 1.2, 1.2, 5.5, 9.0)
    buttress(-15.3, -7.1, 1.4, 1.4, B_SHAFT - 6.0, B_SHAFT - 1.0)
    for k in range(1, 5):
        theta = STEP * k
        with kit.frame(0.0, APSE_Y, turn=90.0 - theta):
            kit.box(-0.5, RING_R - 0.3, 0.0, 0.5, RING_R + 0.9, LOW + 2.0, STONE)
            kit.needle(0.0, RING_R + 0.3, LOW + 2.0, LOW + 5.0, 0.5, STONE, sides=4)
            kit.prism([(RING_R - 0.2, LOW + 1.0), (APSE_R, 17.5), (APSE_R, 19.0), (RING_R - 0.2, LOW + 2.4)], -0.35, 0.35, STONE, axis="x")
            kit.box(-0.45, APSE_R - 0.2, LOW_TOP - 0.5, 0.45, APSE_R + 0.6, EAVES + 0.5, STONE)
            kit.needle(0.0, APSE_R + 0.2, EAVES + 0.5, EAVES + 3.5, 0.45, STONE, sides=4)


def turrets():
    for s in (1, -1):
        x, y = s * SIDE, 20.7
        ring = kit.Polygon(2.8, 8, start=22.5, x=x, y=y)
        kit.prism(kit.trace(ring), 0.0, LOW, WALL)
        kit.prism(kit.trace(kit.Polygon(3.0, 8, start=22.5, x=x, y=y)), LOW - 0.6, LOW, STONE)
        kit.needle(x, y, LOW, LOW + 6.0, 3.1, ROOF, sides=8)
        kit.needle(x, y, LOW + 5.6, LOW + 7.2, 0.15, SLATE, sides=4)
        x, y = s * 6.25, 24.7
        kit.prism(kit.trace(kit.Polygon(1.9, 8, start=22.5, x=x, y=y)), 0.0, 34.0, WALL)
        kit.prism(kit.trace(kit.Polygon(2.1, 8, start=22.5, x=x, y=y)), 33.4, 34.2, STONE)
        kit.needle(x, y, 34.2, 39.5, 2.0, COPPER, sides=8)
        kit.needle(x, y, 39.3, 40.5, 0.12, SLATE, sides=4)


def quoins(x0, y0, x1, y1, z0, z1, inner=()):
    for cx, sx in ((x0, -1), (x1, 1)):
        for cy, sy in ((y0, -1), (y1, 1)):
            if (cx, cy) in inner:
                continue
            xa, xb = sorted((cx - sx * 0.9, cx + sx * 0.3))
            ya, yb = sorted((cy - sy * 0.9, cy + sy * 0.3))
            kit.box(xa, ya, z0, xb, yb, z1, STONE)


# A square tower's crown at (cx, cy): gallery, octagonal belfry, corner turrets, gablets and the spire.
def crown(cx, cy, half, shaft, gallery, lantern, spire_top, cross, r, turret, spire_colour, band=0.0):
    h = half + 0.3
    kit.box(cx - h, cy - h, shaft - 0.6, cx + h, cy + h, gallery, STONE)
    rim = kit.Loop([(cx - h, cy - h), (cx + h, cy - h), (cx + h, cy + h), (cx - h, cy + h)])
    kit.wall(rim, gallery, gallery + 1.2, 0.35, STONE)
    octagon = kit.Polygon(r, 8, start=22.5, x=cx, y=cy)
    kit.openings(octagon, 8, gallery, lantern, 0.32 * r, gallery + 1.6, lantern - 1.6, WALL, VOID, depth=0.6, back=0.6, pointed=1.6)
    corners = kit.trace(octagon)
    for (ax, ay), (bx, by) in zip(corners, corners[1:] + corners[:1]):
        with kit.side((ax, ay), (bx, by)) as length:
            kit.prism([(0.1, lantern - 0.6), (length - 0.1, lantern - 0.6), (length / 2, lantern + 0.45 * length)], -0.3, 0.3, STONE, axis="y")
        kit.needle(ax, ay, lantern - 0.6, lantern + 0.3 * r, 0.3, STONE, sides=4)
    for dx in (-1, 1):
        for dy in (-1, 1):
            px, py = cx + dx * (half - 0.3), cy + dy * (half - 0.3)
            kit.prism(kit.trace(kit.Polygon(turret, 8, start=22.5, x=px, y=py)), gallery, lantern + 0.5, WALL)
            kit.prism(kit.trace(kit.Polygon(turret + 0.15, 8, start=22.5, x=px, y=py)), lantern + 0.5, lantern + 0.9, STONE)
            kit.needle(px, py, lantern + 0.9, lantern + 0.9 + 4.5 * turret, turret + 0.1, COPPER, sides=8)
    spire(cx, cy, lantern, spire_top, r - 0.2, spire_colour, band)
    kit.box(cx - 0.22, cy - 0.22, spire_top - 0.4, cx + 0.22, cy + 0.22, cross, SLATE)
    kit.box(cx - 0.9, cy - 0.2, cross - 1.4, cx + 0.9, cy + 0.2, cross - 0.95, SLATE)
    kit.box(cx - 0.2, cy - 0.9, cross - 1.4, cx + 0.2, cy + 0.9, cross - 0.95, SLATE)


# An octagonal spire on (x, y) from z0 to z1, base radius r0, its top `band` metres in copper, crockets up its edges and four lucarnes at its foot.
def spire(x, y, z0, z1, r0, colour, band=0.0):
    corners = [math.pi / 8 + k * math.pi / 4 for k in range(8)]
    levels = [z0, z1 - band, z1] if band else [z0, z1]

    def at(z, k):
        r = r0 * (z1 - z) / (z1 - z0)
        return (x + r * math.cos(corners[k % 8]), y + r * math.sin(corners[k % 8]), z)

    for i in range(len(levels) - 1):
        tone = colour if i == 0 else COPPER
        for k in range(8):
            a, b, c, d = at(levels[i], k), at(levels[i], k + 1), at(levels[i + 1], k + 1), at(levels[i + 1], k)
            out = ((a[0] + b[0]) / 2 - x, (a[1] + b[1]) / 2 - y, 0.2)
            kit.face([a, b, c, d] if levels[i + 1] < z1 else [a, b, c], out, tone)
    kit.face([at(z0, k) for k in range(8)], (0, 0, -1), colour)
    count = max(4, int((z1 - z0) / 2.6))
    for k in range(8):
        for i in range(1, count):
            z = z0 + (z1 - z0) * i / (count + 1)
            px, py, _ = at(z, k)
            ox, oy = math.cos(corners[k]), math.sin(corners[k])
            tone = colour if z < z1 - band else COPPER
            kit.bar((px - 0.1 * ox, py - 0.1 * oy, z), (px + 0.55 * ox, py + 0.55 * oy, z + 0.55), 0.18, tone, sides=4)
    for k in range(0, 8, 2):
        phi = corners[k] + math.pi / 8
        apothem = r0 * math.cos(math.pi / 8) * 0.82
        with kit.frame(x + apothem * math.cos(phi), y + apothem * math.sin(phi), turn=90.0 - math.degrees(phi)):
            kit.box(-0.6, -1.6, z0 + 0.8, 0.6, 0.4, z0 + 3.2, colour)
            kit.prism([(-0.8, z0 + 3.2), (0.8, z0 + 3.2), (0.0, z0 + 4.6)], -1.8, 0.5, colour, axis="y")
            kit.box(-0.3, 0.35, z0 + 1.2, 0.3, 0.45, z0 + 2.9, VOID)


def towers():
    for s in (1, -1):
        cx = s * TOWER_X
        x0, x1 = sorted((s * TOWER_IN, s * TOWER_OUT))
        quoins(x0, FACE, x1, BACK, 0.0, SHAFT - 0.6, inner=((s * TOWER_IN, BACK),))
        crown(cx, TOWER_Y, TOWER_HALF, SHAFT, GALLERY, LANTERN, SPIRE, CROSS, 3.4, 0.55, COPPER)
    quoins(BIG_X0, BIG_Y0, BIG_X1, BIG_Y1, 20.0, B_SHAFT - 0.6)
    crown(BIG_X, BIG_Y, (BIG_X1 - BIG_X0) / 2, B_SHAFT, B_GALLERY, B_LANTERN, B_SPIRE, B_CROSS, 4.7, 0.8, SLATE, band=5.0)
    for x, y, turn in ((BIG_X0, BIG_Y, -90.0), (BIG_X, BIG_Y0, 180.0), (BIG_X, BIG_Y1, 0.0), (BIG_X1, BIG_Y, 90.0)):
        with kit.frame(x, y, turn=turn):
            kit.surround(kit.opening(4.6, 30.0, 36.0, 38.6, steps=3), 0.4, 0.2, STONE)
            kit.prism(kit.trace(kit.Polygon(1.7, 16, x=0.0, y=41.6)), -0.1, 0.35, STONE, axis="y")
            kit.prism(kit.trace(kit.Polygon(2.0, 16, x=0.0, y=41.6)), -0.1, 0.2, SLATE, axis="y")
            kit.bar((0.0, 0.4, 41.6), (0.0, 0.4, 42.9), 0.08, SLATE)
            kit.bar((0.0, 0.4, 41.6), (0.9, 0.4, 41.6), 0.08, SLATE)


kit.carve(masses, cuts)
frames()
roofs()
eaves()
buttresses()
turrets()
towers()

kit.finish("olha_elizabeth")
