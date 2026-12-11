import math

import kit

STONE, SHADE, BRICK, ROOF, GLASS, VOID, PALE = "lead", "lead_shade", "brick_vermilion", "brick_vermilion_shade", "glass", "void", "glass_pale"

PORCH, FACE, BACK = -24.0, -22.0, -13.3
TOWER_IN, TOWER_OUT = 3.9, 12.6
TOWER_X, TOWER_Y, TOWER_HALF = 8.25, (FACE + BACK) / 2, 4.35
NAVE, AISLE, CROSS_W, CROSS_E, TRANSEPT, APSE = 4.6, 8.5, 5.0, 17.0, 19.2, 5.6
CROSS_Y = (CROSS_W + CROSS_E) / 2
APSE_PLAN = [(APSE, CROSS_E), (APSE, 20.7), (2.3, 24.0), (-2.3, 24.0), (-APSE, 20.7), (-APSE, CROSS_E)]
BAYS = [BACK, -7.2, -1.1, CROSS_W]

STAGE, BELFRY, GALLERY, LANTERN, SPIRE, CROSS = 17.0, 32.0, 32.6, 39.0, 57.5, 60.0
AISLE_TOP, EAVES, RIDGE, APSE_TOP = 12.5, 20.5, 28.0, 18.5
CENTRE_TOP, GABLE = 23.5, 28.5


def window(x, y, turn, w, sill, spring, crown, depth=0.8, back=GLASS, reveal=STONE):
    with kit.frame(x, y, turn=turn):
        kit.hole(kit.opening(w, sill, spring, crown, steps=3), depth, reveal, back)


def gable(x0, x1, z, apex, y0, y1, colour):
    kit.prism([(x0, z), (x1, z), ((x0 + x1) / 2, apex)], y0, y1, colour, axis="y")


def towers():
    for s in (1, -1):
        x0, x1 = s * TOWER_IN, s * TOWER_OUT
        kit.box(min(x0, x1), FACE, 0.0, max(x0, x1), BACK, STAGE, STONE)
        kit.box(min(x0, x1) + 0.4, FACE + 0.4, STAGE, max(x0, x1) - 0.4, BACK - 0.4, BELFRY, BRICK)
        kit.box(s * 6.0, PORCH, 0.0, s * 10.6, FACE + 0.1, 8.5, STONE)
        kit.prism([(s * 6.0, 8.5), (s * 10.6, 8.5), (s * 8.3, 12.0)], PORCH, PORCH + 0.9, STONE, axis="y")
    kit.box(-TOWER_IN, FACE, 0.0, TOWER_IN, BACK, CENTRE_TOP, STONE)
    gable(-TOWER_IN, TOWER_IN, CENTRE_TOP, GABLE, FACE, FACE + 1.5, STONE)
    kit.box(-3.4, PORCH, 0.0, 3.4, FACE + 0.1, 13.0, STONE)
    gable(-3.4, 3.4, 13.0, 18.0, PORCH, PORCH + 0.9, STONE)


def body():
    kit.box(-NAVE, BACK, 0.0, NAVE, CROSS_W + 0.5, EAVES, BRICK)
    kit.box(-AISLE, BACK, 0.0, AISLE, CROSS_W + 0.5, AISLE_TOP, BRICK)
    kit.box(-TRANSEPT, CROSS_W, 0.0, TRANSEPT, CROSS_E, EAVES, BRICK)
    kit.prism(APSE_PLAN, 0.0, APSE_TOP, BRICK)
    for s in (1, -1):
        kit.prism([(CROSS_W, EAVES), (CROSS_E, EAVES), (CROSS_Y, RIDGE)], s * TRANSEPT, s * (TRANSEPT - 0.8), BRICK, axis="x")


def masses():
    towers()
    body()


def cuts():
    for s in (1, -1):
        side = 90.0 * s
        for a, b in zip(BAYS, BAYS[1:]):
            y = (a + b) / 2
            window(s * AISLE, y, side, 2.0, 3.5, 9.0, 10.8)
            window(s * NAVE, y, side, 2.6, 14.0, 17.6, 19.6, depth=0.6)
        window(s * TRANSEPT, CROSS_Y, side, 6.0, 6.5, 15.0, 19.0)
        for x in (12.2, 16.4):
            window(s * x, CROSS_W, 180.0, 2.2, 4.0, 14.0, 16.0)
            window(s * x, CROSS_E, 0.0, 2.2, 4.0, 14.0, 16.0)
        window(s * 7.4, CROSS_E, 0.0, 2.0, 4.0, 14.0, 16.0)
        (ax, ay), (bx, by) = APSE_PLAN[1], APSE_PLAN[2]
        window(s * (ax + bx) / 2, (ay + by) / 2, s * 45.0, 1.8, 4.0, 13.0, 14.8)
        window(s * TOWER_OUT, TOWER_Y, side, 1.4, 5.0, 11.0, 12.3)
        window(s * TOWER_X, FACE, 180.0, 2.2, 11.5, 14.5, 16.2)
        for face_x, face_y, turn, sill in (
            (s * TOWER_X, FACE + 0.4, 180.0, 19.5),
            (s * TOWER_X, BACK - 0.4, 0.0, 19.5),
            (s * (TOWER_OUT - 0.4), TOWER_Y, side, 19.5),
            (s * (TOWER_IN + 0.4), TOWER_Y, -side, CENTRE_TOP + 1.0),
        ):
            for u in (-1.3, 1.3):
                with kit.frame(face_x, face_y, turn=turn):
                    kit.hole(kit.opening(1.3, sill, 28.5, 30.6, u=u, steps=3), 0.8, STONE, VOID)
        window(s * 8.3, PORCH, 180.0, 2.0, 0.0, 4.5, 6.0, depth=1.2, back=VOID)
        for x in (1.1, 2.4):
            window(s * x, FACE, 180.0, 0.8, 20.5, 22.4, 23.0, depth=0.4, back=BRICK)
    window(0.0, APSE_PLAN[2][1], 0.0, 1.8, 4.0, 13.0, 14.8)
    window(0.0, PORCH, 180.0, 3.2, 0.0, 6.5, 9.0, depth=1.5, back=VOID)
    window(0.0, FACE, 180.0, 1.0, 20.5, 22.6, 23.2, depth=0.4, back=BRICK)
    with kit.frame(0.0, FACE, turn=180.0):
        kit.hole(kit.trace(kit.Polygon(3.2, 24, x=0.0, y=16.5)), 0.9, STONE, GLASS)


def rose():
    with kit.frame(0.0, FACE, turn=180.0):
        kit.surround(kit.trace(kit.Polygon(3.2, 24, x=0.0, y=16.5)), 0.5, 0.3, STONE)
    kit.prism(kit.trace(kit.Polygon(0.9, 12, x=0.0, y=16.5)), FACE + 0.3, FACE + 0.9, STONE, axis="y")
    for k in range(12):
        a = 2 * math.pi * k / 12
        p = (0.8 * math.sin(a), FACE + 0.6, 16.5 + 0.8 * math.cos(a))
        q = (3.1 * math.sin(a), FACE + 0.6, 16.5 + 3.1 * math.cos(a))
        kit.bar(p, q, 0.2, STONE, sides=4, capped=False)


def roofs():
    kit.prism([(-NAVE - 0.3, EAVES), (NAVE + 0.3, EAVES), (0.0, RIDGE)], FACE + 1.0, CROSS_Y, ROOF, axis="y")
    kit.prism([(CROSS_W - 0.3, EAVES), (CROSS_E + 0.3, EAVES), (CROSS_Y, RIDGE)], -TRANSEPT + 0.8, TRANSEPT - 0.8, ROOF, axis="x")
    eave = [(x, y, APSE_TOP) for x, y in [(APSE + 0.3, CROSS_Y), (APSE + 0.3, 20.8), (2.4, 24.3), (-2.4, 24.3), (-APSE - 0.3, 20.8), (-APSE - 0.3, CROSS_Y)]]
    r0, r1 = (0.0, CROSS_Y, RIDGE), (0.0, 20.8, RIDGE)
    kit.face([eave[0], eave[1], r1, r0], (1, 0, 0.6), ROOF)
    kit.face([eave[4], eave[5], r0, r1], (-1, 0, 0.6), ROOF)
    for a, b in zip(eave[1:4], eave[2:5]):
        kit.face([a, b, r1], ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 - 20.8, 1.0), ROOF)
    kit.face([eave[5], eave[0], r0], (0, -1, 0), ROOF)
    kit.face(eave, (0, 0, -1), ROOF)
    kit.box(-AISLE - 0.2, BACK, AISLE_TOP, AISLE + 0.2, CROSS_W, AISLE_TOP + 0.3, SHADE)
    for s in (1, -1):
        kit.box(s * (AISLE - 0.4), BACK, AISLE_TOP, s * (AISLE + 0.2), CROSS_W, AISLE_TOP + 1.2, STONE)


# Diamonds of `colour` on the roof slope from eave a..b up to ridge d..c, `cols` across in `rows`, alternate rows offset, standing `proud`.
def diamonds(a, b, c, d, cols, rows, colour, proud=0.08):
    def at(u, v):
        return [a[n] + (b[n] - a[n]) * u + (d[n] - a[n]) * v for n in range(3)]

    e = [b[n] - a[n] for n in range(3)]
    f = [d[n] - a[n] for n in range(3)]
    n = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]]
    size = math.sqrt(sum(k * k for k in n)) * (1 if n[2] > 0 else -1)
    n = [k / size * proud for k in n]
    du, dv = 0.36 / cols, 0.36 / rows
    for j in range(rows):
        for i in range(cols - j % 2):
            u, v = (i + 0.5 + 0.5 * (j % 2)) / cols, (j + 0.5) / rows
            base = [at(u - du, v), at(u, v - dv), at(u + du, v), at(u, v + dv)]
            top = [[p[k] + n[k] for k in range(3)] for p in base]
            kit.face(top, n, colour)
            for m in range(4):
                q = (m + 1) % 4
                mid = [(base[m][k] + base[q][k]) / 2 - (at(u, v)[k]) for k in range(3)]
                kit.face([base[m], base[q], top[q], top[m]], mid, colour)


# A gabled dormer on the slope facing `turn`, its front at (x, y) on the roof at height z.
def dormer(x, y, z, turn):
    with kit.frame(x, y, turn=turn):
        kit.box(-0.7, -1.4, z - 0.6, 0.7, 0.0, z + 1.1, ROOF)
        kit.prism([(-0.85, z + 1.1), (0.85, z + 1.1), (0.0, z + 2.0)], -1.6, 0.1, ROOF, axis="y")
        kit.box(-0.4, -0.1, z - 0.1, 0.4, 0.03, z + 0.9, VOID)


def patterns():
    lo, hi = EAVES, RIDGE
    for s in (1, -1):
        w = s * (NAVE + 0.3)
        diamonds((w, FACE + 1.5, lo), (w, CROSS_W - 0.6, lo), (0.0, CROSS_W - 0.6, hi), (0.0, FACE + 1.5, hi), 9, 4, VOID)
        for y0, y1 in ((CROSS_W - 0.3, CROSS_Y), (CROSS_E + 0.3, CROSS_Y)):
            x0, x1 = s * (NAVE + 0.6), s * (TRANSEPT - 0.9)
            diamonds((x0, y0, lo), (x1, y0, lo), (x1, y1, hi), (x0, y1, hi), 6, 4, VOID)
        for y in (-15.5, -9.0, -2.5):
            dormer(s * 3.4, y, 22.4, 90.0 * s)
        for x in (11.0, 15.5):
            dormer(s * x, CROSS_W + 1.4, 22.2, 180.0)
            dormer(s * x, CROSS_E - 1.4, 22.2, 0.0)


def buttress(x, y, w, d, z0, z1, tip):
    kit.box(x - w / 2, y - d / 2, z0, x + w / 2, y + d / 2, z1, STONE)
    kit.needle(x, y, z1, tip, 0.5 * min(w, d), STONE, sides=4)


def buttresses():
    for s in (1, -1):
        for y in BAYS[1:-1]:
            buttress(s * (AISLE + 0.5), y, 1.0, 1.4, 0.0, AISLE_TOP + 1.6, AISLE_TOP + 4.0)
            buttress(s * (NAVE + 0.5), y, 1.0, 1.2, AISLE_TOP, EAVES + 1.0, EAVES + 3.4)
        for y in (CROSS_W, CROSS_E):
            kit.box(s * (TRANSEPT - 1.0), y - 0.7, 0.0, s * (TRANSEPT + 0.7), y + 0.7, EAVES - 1.5, STONE)
            kit.pinnacle(s * (TRANSEPT - 0.1), y, EAVES - 1.5, EAVES + 1.2, EAVES + 5.5, 1.4, STONE)
        kit.box(s * (AISLE - 0.6), CROSS_W - 1.4, 0.0, s * (AISLE + 0.6), CROSS_W, AISLE_TOP + 1.6, STONE)
        for (ax, ay), turn in ((APSE_PLAN[1], 67.5), (APSE_PLAN[2], 22.5)):
            with kit.frame(s * ax, ay, turn=s * turn):
                kit.box(-0.5, -0.3, 0.0, 0.5, 1.0, APSE_TOP - 1.0, STONE)
        kit.box(s * (TRANSEPT - 0.4), CROSS_W, EAVES, s * TRANSEPT, CROSS_E, EAVES + 0.4, STONE)
        for y in (CROSS_W - 0.2, CROSS_E + 0.2):
            kit.prism([(y, EAVES), (CROSS_Y, RIDGE), (CROSS_Y, RIDGE + 0.6), (y, EAVES + 0.6)], s * (TRANSEPT + 0.15), s * (TRANSEPT - 0.5), STONE, axis="x")
        kit.needle(s * (TRANSEPT - 0.2), CROSS_Y, RIDGE + 0.5, RIDGE + 3.0, 0.5, STONE, sides=4)


def tower_dress(s):
    cx, cy = s * TOWER_X, TOWER_Y
    for dx in (-1, 1):
        for dy in (-1, 1):
            px, py = cx + dx * (TOWER_HALF - 0.6), cy + dy * (TOWER_HALF - 0.6)
            kit.box(px - 0.9, py - 0.9, 0.0, px + 0.9, py + 0.9, BELFRY, STONE)
            kit.pinnacle(px, py, GALLERY, 36.5, 42.5, 1.6, STONE)
    for dy in (-1, 1):
        kit.box(cx - 0.3, cy + dy * (TOWER_HALF - 0.4) - 0.2, STAGE, cx + 0.3, cy + dy * (TOWER_HALF - 0.4) + 0.2, BELFRY, STONE)
    kit.box(cx + s * (TOWER_HALF - 0.4) - 0.2, cy - 0.3, STAGE, cx + s * (TOWER_HALF - 0.4) + 0.2, cy + 0.3, BELFRY, STONE)
    h = TOWER_HALF + 0.3
    kit.box(cx - h, cy - h, STAGE - 0.4, cx + h, cy + h, STAGE + 0.5, STONE)
    kit.box(cx - h - 0.1, cy - h - 0.1, BELFRY - 0.5, cx + h + 0.1, cy + h + 0.1, GALLERY, STONE)
    rim = kit.Loop([(cx - h, cy - h), (cx + h, cy - h), (cx + h, cy + h), (cx - h, cy + h)])
    kit.wall(rim, GALLERY, GALLERY + 1.1, 0.4, STONE)
    lantern = kit.Polygon(3.3, 8, start=22.5, x=cx, y=cy)
    kit.openings(lantern, 8, GALLERY, LANTERN, 1.0, GALLERY + 1.4, LANTERN - 1.2, STONE, VOID, depth=0.6, back=0.6, pointed=1.6)
    for (ax, ay), (bx, by) in zip(kit.trace(lantern), kit.trace(lantern)[1:] + kit.trace(lantern)[:1]):
        with kit.side((ax, ay), (bx, by)) as length:
            kit.prism([(0.1, LANTERN - 0.4), (length - 0.1, LANTERN - 0.4), (length / 2, LANTERN + 2.6)], -0.3, 0.25, STONE, axis="y")
        kit.needle(ax, ay, LANTERN - 0.4, LANTERN + 2.4, 0.35, STONE, sides=4)
    spire(cx, cy)


# An octagonal spire on (x, y) from LANTERN to SPIRE: flat faces pierced in rows of dark slots, crocketed edges, the cross.
def spire(x, y, r0=3.0, rows=7):
    corners = [math.pi / 8 + k * math.pi / 4 for k in range(8)]
    zs = [LANTERN + (SPIRE - LANTERN) * i / rows for i in range(rows + 1)]

    def at(z, k):
        r = r0 * (SPIRE - z) / (SPIRE - LANTERN)
        return (x + r * math.cos(corners[k % 8]), y + r * math.sin(corners[k % 8]), z)

    for i in range(rows):
        for k in range(8):
            a, b, c, d = at(zs[i], k), at(zs[i], k + 1), at(zs[i + 1], k + 1), at(zs[i + 1], k)
            mid = [(a[n] + b[n] + c[n] + d[n]) / 4 for n in range(3)]
            out = (mid[0] - x, mid[1] - y, 0.0)
            if i >= rows - 2:
                kit.face([a, b, c, d] if i < rows - 1 else [a, b, d], out, PALE)
                continue
            cell(a, b, c, d, out)
    kit.face([at(zs[0], k) for k in range(8)], (0, 0, -1), STONE)
    for k in range(8):
        for i in range(1, 2 * rows - 2):
            z = LANTERN + (SPIRE - LANTERN) * i / (2 * rows)
            px, py, _ = at(z, k)
            ox, oy = math.cos(corners[k]), math.sin(corners[k])
            kit.bar((px - 0.1 * ox, py - 0.1 * oy, z), (px + 0.6 * ox, py + 0.6 * oy, z + 0.6), 0.2, PALE, sides=4, capped=True)
    kit.box(x - 0.25, y - 0.25, SPIRE - 0.5, x + 0.25, y + 0.25, CROSS, SHADE)
    kit.box(x - 0.9, y - 0.22, CROSS - 1.3, x + 0.9, y + 0.22, CROSS - 0.85, SHADE)
    kit.lathe([(0.0, SPIRE - 0.6), (0.55, SPIRE - 0.3), (0.5, SPIRE + 0.2), (0.0, SPIRE + 0.45)], PALE, x, y, segments=8)


# One spire face a b c d (corners round from the bottom left) with a pointed slot sunk into it.
def cell(a, b, c, d, out, width=0.5, height=0.72, depth=0.35):
    def at(u, v):
        lo = [a[n] + (b[n] - a[n]) * u for n in range(3)]
        hi = [d[n] + (c[n] - d[n]) * u for n in range(3)]
        return tuple(lo[n] + (hi[n] - lo[n]) * v for n in range(3))

    u0, u1, v0, v1 = (1 - width) / 2, (1 + width) / 2, (1 - height) / 2, (1 + height) / 2
    inner = [at(u0, v0), at(u1, v0), at(u1, v1), at(0.5, v1 + 0.12), at(u0, v1)]
    kit.face([a, b, inner[1], inner[0]], out, PALE)
    kit.face([b, c, inner[2], inner[1]], out, PALE)
    kit.face([c, d, inner[4], inner[3], inner[2]], out, PALE)
    kit.face([d, a, inner[0], inner[4]], out, PALE)
    n = math.hypot(out[0], out[1])
    back = [(p[0] - out[0] / n * depth, p[1] - out[1] / n * depth, p[2]) for p in inner]
    centre = [sum(p[k] for p in inner) / 5 for k in range(3)]
    for m in range(5):
        j = (m + 1) % 5
        toward = [centre[k] - (inner[m][k] + inner[j][k]) / 2 for k in range(3)]
        kit.face([inner[m], inner[j], back[j], back[m]], toward, SHADE)
    kit.face(back, out, VOID)


def fleche():
    x, y = 0.0, CROSS_Y
    lantern = kit.Polygon(1.4, 8, start=22.5, x=x, y=y)
    kit.openings(lantern, 8, RIDGE - 0.5, RIDGE + 3.5, 0.6, RIDGE + 0.4, RIDGE + 3.0, STONE, VOID, depth=0.3, back=0.4, pointed=1.6)
    kit.prism(kit.trace(kit.Polygon(1.6, 8, start=22.5, x=x, y=y)), RIDGE + 3.5, RIDGE + 3.9, STONE)
    for gx, gy in kit.trace(kit.Polygon(1.5, 8, start=22.5, x=x, y=y)):
        kit.needle(gx, gy, RIDGE + 3.9, RIDGE + 5.4, 0.25, STONE, sides=4)
    kit.needle(x, y, RIDGE + 3.9, 37.0, 1.35, STONE, sides=8)
    kit.box(x - 0.2, y - 0.2, 36.6, x + 0.2, y + 0.2, 38.4, SHADE)
    kit.box(x - 0.2, y - 0.7, 37.5, x + 0.2, y + 0.7, 37.9, SHADE)


def front():
    for s in (1, -1):
        kit.pinnacle(s * 3.8, PORCH + 0.6, 0.0, STAGE - 2.5, STAGE + 1.5, 1.2, STONE)
        kit.pinnacle(s * 11.8, PORCH + 0.6, 0.0, 15.0, 19.0, 1.2, STONE)
        kit.pinnacle(s * TOWER_IN, FACE + 0.6, CENTRE_TOP - 1.0, CENTRE_TOP + 2.5, GABLE + 2.0, 1.1, STONE)
        for x in (6.0, 10.6):
            kit.needle(s * x, PORCH + 0.45, 8.5, 12.8, 0.45, STONE, sides=4)
        for k in range(1, 4):
            t = k / 4
            kit.needle(s * 3.4 * (1 - t), PORCH + 0.45, 13.0 + 5.0 * t - 0.3, 13.0 + 5.0 * t + 1.0, 0.3, STONE, sides=4)
    kit.needle(0.0, PORCH + 0.45, 17.6, 20.0, 0.45, STONE, sides=4)
    kit.statue(0.0, FACE + 0.7, GABLE - 0.2, 2.8, STONE, segments=8)
    for s in (1, -1):
        kit.bar((0.0, FACE + 0.7, GABLE + 1.9), (s * 1.3, FACE + 0.7, GABLE + 3.2), 0.25, STONE, sides=4)


kit.carve(masses, cuts)
rose()
roofs()
patterns()
buttresses()
for side_sign in (1, -1):
    tower_dress(side_sign)
fleche()
front()

kit.finish("st_nicholas_kyiv")
