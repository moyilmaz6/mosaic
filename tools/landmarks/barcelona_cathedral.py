import math

import kit

STONE, SHADE, VOID, GLASS, ROOF, TILE, IRON = "brick", "brick_shade", "void", "glass", "travertine_shade", "tile", "anthracite"

AX = 20.45
FRONT, PORCH = 45.9, 47.1
NAVE, AISLE, OUTER = 6.85, 13.15, 20.0
TURRET_IN, TURRET_OUT, TURRET_BACK, TURRET_FRONT = 10.1, 17.8, 39.3, 46.3
TURRET_Y = (TURRET_BACK + TURRET_FRONT) / 2
CIMBORI_Y, CIMBORI_R = 31.85, 7.9
BAYS = [TURRET_BACK, CIMBORI_Y, 24.4, 15.53, 6.67, -2.2]
PIERS = BAYS[1:-1]
TRANSEPT, PRESBYTERY, APSE_Y = -13.8, -22.6, -28.0
AMBULATORY, RING = 13.85, 19.8
PORTAL_X, PORTAL_Y0, PORTAL_Y1 = 42.0, -5.4, 15.3

RING_TOP, CHAPEL_TOP, AISLE_TOP, FACADE_TOP = 15.0, 17.0, 24.0, 25.0
EAVES, RIDGE = 27.5, 30.5
CIMBORI_TOP, SPIRE_BASE, SPIRE_TIP = 47.0, 48.2, 69.0
TURRET_TOP, TURRET_TIP = 35.0, 48.5

TOWERS = [(2.7, -8.0), (37.4, -8.3)]
TOWER_R, TOWER_TOP, PARAPET = 5.6, 51.5, 53.0

GARDEN_X0, GARDEN_X1, GARDEN_Y0, GARDEN_Y1 = -30.0, -9.5, -4.7, 23.9
WALK = 4.0
CLOISTER_X, CLOISTER_S = -43.0, -16.4
LUCIA_EDGE = -0.3
GALLERY_TOP = 10.5
CORNER_Y, CORNER_TOP = 30.2, 21.0


def octagon(r, x, y):
    return kit.trace(kit.Polygon(r, 8, start=22.5, x=x, y=y))


def half(r):
    return [(AX + r * math.sin(b), APSE_Y + r * math.cos(b)) for b in (math.radians(90 + 180 * k / 7) for k in range(8))]


def apse_plan(r, top):
    return [(AX + r, top)] + half(r) + [(AX - r, top)]


def facets(r, sides, start, count=None):
    apothem = r * math.cos(math.pi / sides)
    for k in range(count or sides):
        b = start + 360.0 * k / sides
        t = math.radians(b)
        yield apothem * math.sin(t), apothem * math.cos(t), b


def hole(x, y, turn, w, sill, spring, crown, depth=1.0, back=GLASS, reveal=SHADE):
    with kit.frame(x, y, turn=turn):
        kit.hole(kit.opening(w, sill, spring, crown, steps=3), depth, reveal, back)


def lean(x0, x1, y0, y1, z, rise, toward):
    if toward in ("+x", "-x"):
        hi, lo = (x0, x1) if toward == "+x" else (x1, x0)
        kit.prism([(hi, z), (lo, z), (hi, z + rise)], y0, y1, STONE, axis="y", edges=[STONE, TILE, STONE])
    else:
        hi, lo = (y0, y1) if toward == "+y" else (y1, y0)
        kit.prism([(hi, z), (lo, z), (hi, z + rise)], x0, x1, STONE, axis="x", edges=[STONE, TILE, STONE])


def ring_band(r, x, y, z, height, inside, outside, colour=STONE):
    kit.sweep(kit.Polygon(r, 8, start=22.5, x=x, y=y), [(-inside, z), (outside, z), (outside, z + height), (-inside, z + height)], colour, closed=True, smooth=False)


def flyer(y0, z0, y1, z1, depth=1.2, thick=0.7):
    kit.prism([(y0, z0 - depth), (y1, z1 - depth), (y1, z1), (y0, z0)], -thick / 2, thick / 2, STONE, axis="x")


def cross(x, y, z, height, colour=IRON):
    t = 0.25
    kit.box(x - t, y - t, z, x + t, y + t, z + height, colour)
    kit.box(x - 0.3 * height, y - t, z + 0.6 * height, x + 0.3 * height, y + t, z + 0.6 * height + 2 * t, colour)


def church():
    kit.box(AX - OUTER, TURRET_BACK, 0.0, AX + OUTER, FRONT, FACADE_TOP, STONE, top=ROOF)
    kit.box(AX - NAVE, FRONT - 0.5, 0.0, AX + NAVE, PORCH, 16.0, STONE, top=ROOF)
    kit.prism([(AX - NAVE, 16.0), (AX + NAVE, 16.0), (AX, 28.0)], FRONT - 0.5, PORCH, STONE, axis="y")
    for s in (1, -1):
        x0, x1 = sorted((AX + s * TURRET_IN, AX + s * TURRET_OUT))
        kit.box(x0, TURRET_BACK, 0.0, x1, TURRET_FRONT, TURRET_TOP, STONE, top=ROOF)
        x0, x1 = sorted((AX + s * (TURRET_OUT - 0.1), AX + s * (OUTER + 0.3)))
        kit.box(x0, FRONT - 0.5, 0.0, x1, 46.9, 28.0, STONE)
        x0, x1 = sorted((AX + s * 7.2, AX + s * 9.7))
        kit.box(x0, FRONT - 0.5, 0.0, x1, 47.3, 31.0, STONE)
        x0, x1 = sorted((AX + s * NAVE, AX + s * AISLE))
        kit.box(x0, PRESBYTERY, 0.0, x1, TURRET_BACK, AISLE_TOP, STONE, top=ROOF)
    kit.box(AX - OUTER, -2.2, 0.0, AX - AISLE, TURRET_BACK, CHAPEL_TOP, STONE, top=ROOF)
    kit.box(AX + AISLE, PORTAL_Y1, 0.0, AX + OUTER, TURRET_BACK, CHAPEL_TOP, STONE, top=ROOF)
    kit.box(AX + AISLE, PORTAL_Y0, 0.0, PORTAL_X, PORTAL_Y1, RING_TOP, STONE, top=ROOF)
    kit.box(-0.8, TRANSEPT, 0.0, 36.0, -2.2, AISLE_TOP, STONE, top=ROOF)
    kit.box(-0.8, PRESBYTERY, 0.0, 2.0, TRANSEPT, RING_TOP, STONE, top=ROOF)
    kit.prism(apse_plan(RING, TRANSEPT), 0.0, RING_TOP, STONE, cap=ROOF)
    kit.prism(apse_plan(AMBULATORY, TRANSEPT), 0.0, AISLE_TOP, STONE, cap=ROOF)
    kit.box(AX - NAVE, APSE_Y, 0.0, AX + NAVE, TURRET_BACK, EAVES, STONE)
    kit.prism(half(NAVE), 0.0, EAVES, STONE)
    kit.prism(octagon(CIMBORI_R, AX, CIMBORI_Y), 0.0, CIMBORI_TOP, STONE, cap=ROOF)
    for x, y in TOWERS:
        kit.prism(octagon(TOWER_R, x, y), 0.0, TOWER_TOP, STONE, cap=ROOF)
        for z in (37.6, 44.6):
            kit.prism(octagon(TOWER_R + 0.4, x, y), z, z + 0.8, STONE)


def cloister():
    kit.box(GARDEN_X0 - WALK, LUCIA_EDGE, 0.0, GARDEN_X0, GARDEN_Y1, GALLERY_TOP, STONE)
    kit.box(GARDEN_X1, GARDEN_Y0, 0.0, GARDEN_X1 + WALK, GARDEN_Y1, GALLERY_TOP, STONE)
    kit.box(-29.7, GARDEN_Y0 - WALK, 0.0, GARDEN_X1 + WALK, GARDEN_Y0, GALLERY_TOP, STONE)
    kit.box(GARDEN_X0 - WALK, GARDEN_Y1, 0.0, GARDEN_X1 + WALK, GARDEN_Y1 + WALK, GALLERY_TOP, STONE)
    kit.box(-16.0, GARDEN_Y0, 0.0, GARDEN_X1, 2.0, GALLERY_TOP, STONE)
    kit.box(CLOISTER_X, -1.0, 0.0, GARDEN_X0 - WALK, FRONT, 10.0, STONE)
    kit.box(-29.9, CLOISTER_S, 0.0, -0.8, GARDEN_Y0 - WALK, 20.0, STONE)
    kit.box(GARDEN_X1 + WALK, GARDEN_Y0 - WALK, 0.0, AX - OUTER, GARDEN_Y1 + WALK, 15.0, STONE)
    kit.box(GARDEN_X0 - WALK, GARDEN_Y1 + WALK, 0.0, AX - OUTER, CORNER_Y, 15.0, STONE, top=ROOF)
    kit.box(GARDEN_X0 - WALK, CORNER_Y, 0.0, AX - OUTER, FRONT, CORNER_TOP, STONE)


def masses():
    church()
    cloister()


def church_cuts():
    with kit.frame(AX, PORCH, turn=0.0):
        kit.hole(kit.opening(9.4, 0.0, 9.0, 15.6, steps=4), 0.8, SHADE, SHADE)
        kit.hole(kit.opening(7.0, 0.0, 8.6, 14.6, steps=4), 2.6, SHADE, VOID)
        kit.hole(kit.trace(kit.Polygon(2.3, 16, y=20.8)), 0.5, SHADE, SHADE)
    for s in (1, -1):
        side = 90.0 * s
        u = AX + s * (TURRET_IN + TURRET_OUT) / 2
        hole(u, TURRET_FRONT, 0.0, 2.6, 5.0, 11.0, 13.6)
        hole(u, TURRET_FRONT, 0.0, 3.6, 15.5, 21.0, 24.0)
        for x, y, turn in ((u, TURRET_FRONT, 0.0), (u, TURRET_BACK, 180.0), (AX + s * TURRET_OUT, TURRET_Y, side), (AX + s * TURRET_IN, TURRET_Y, -side)):
            hole(x, y, turn, 2.3, 27.0, 31.2, 33.2, back=VOID)
        for a, b in zip(BAYS, BAYS[1:]):
            y = (a + b) / 2
            hole(AX + s * AISLE, y, side, 2.6, 18.0, 21.3, 23.2)
            if y < CIMBORI_Y - CIMBORI_R:
                hole(AX + s * NAVE, y, side, 2.0, 24.4, 26.0, 27.1, depth=0.7)
        for y in ((TRANSEPT - 2.2) / 2, (PRESBYTERY + TRANSEPT) / 2):
            hole(AX + s * NAVE, y, side, 2.0, 24.4, 26.0, 27.1, depth=0.7)
        hole(AX + s * RING, -25.0, side, 3.0, 4.5, 10.0, 12.6)
    for a, b in zip(BAYS[:4], BAYS[1:4]):
        hole(AX + OUTER, (a + b) / 2, 90.0, 2.8, 5.0, 11.0, 13.6)
    hole(PORTAL_X, 5.0, 90.0, 4.2, 0.0, 6.5, 9.3, depth=1.6, back=VOID)
    for r, w, sill, spring, crown in ((RING, 3.0, 4.5, 10.0, 12.6), (AMBULATORY, 3.0, 16.2, 21.0, 23.3), (NAVE, 1.5, 24.4, 26.0, 27.1)):
        for x, y, b in facets(r, 14, 90.0 + 180.0 / 14, 7):
            hole(AX + x, APSE_Y + y, b, w, sill, spring, crown, depth=0.8)
    for x, y, b in facets(CIMBORI_R, 8, 0.0):
        hole(AX + x, CIMBORI_Y + y, b, 3.2, 31.0, 41.5, 44.5)
    for tx, ty in TOWERS:
        for x, y, b in facets(TOWER_R, 8, 0.0):
            hole(tx + x, ty + y, b, 1.9, 39.2, 42.4, 44.0, depth=1.2, back=VOID)
            hole(tx + x, ty + y, b, 2.3, 45.8, 49.2, 50.9, depth=1.2, back=VOID)


def cloister_cuts():
    arch = (3.0, 0.8, 5.0, 7.0)
    rows = [
        ((GARDEN_X0, LUCIA_EDGE), (GARDEN_X0, GARDEN_Y1), 90.0, 6),
        ((GARDEN_X1, 2.0), (GARDEN_X1, GARDEN_Y1), 270.0, 5),
        ((-29.7, GARDEN_Y0), (-16.0, GARDEN_Y0), 0.0, 3),
        ((GARDEN_X0, GARDEN_Y1), (GARDEN_X1, GARDEN_Y1), 180.0, 5),
    ]
    for (x0, y0), (x1, y1), turn, count in rows:
        for k in range(count):
            f = (k + 0.5) / count
            hole(x0 + (x1 - x0) * f, y0 + (y1 - y0) * f, turn, *arch, depth=2.8, back=VOID)
    for y in (8.0, 16.0, 24.0, 32.0, 40.0):
        hole(CLOISTER_X, y, 270.0, 1.6, 3.5, 6.5, 7.6, depth=0.6)
    for x in (-26.0, -20.0, -14.0, -8.0):
        hole(x, CLOISTER_S, 180.0, 1.8, 9.0, 13.0, 14.5, depth=0.6)
    for x in (-38.0,):
        hole(x, FRONT, 0.0, 1.6, 3.5, 6.5, 7.6, depth=0.6)
    for x in (-29.0, -22.0, -15.0, -8.0, -2.5):
        hole(x, FRONT, 0.0, 1.8, 12.0, 17.0, 18.8, depth=0.6)
    for y in (34.0, 38.5, 43.0):
        hole(GARDEN_X0 - WALK, y, 270.0, 1.8, 12.0, 17.0, 18.8, depth=0.6)
    for x in (-29.0, -22.0, -15.0, -8.0):
        hole(x, CORNER_Y, 180.0, 1.6, 16.0, 18.4, 19.4, depth=0.6)


def cuts():
    church_cuts()
    cloister_cuts()


def roofs():
    kit.gable(AX - NAVE, AX + NAVE, APSE_Y, CIMBORI_Y, EAVES, RIDGE - EAVES, STONE, ROOF)
    eave = [(x, y, EAVES) for x, y in half(NAVE)]
    apex = (AX, APSE_Y, RIDGE)
    for a, b in zip(eave, eave[1:]):
        kit.face([a, b, apex], ((a[0] + b[0]) / 2 - AX, (a[1] + b[1]) / 2 - APSE_Y, 3.0), ROOF)
    lean(GARDEN_X0 - WALK, GARDEN_X0, LUCIA_EDGE, GARDEN_Y1, GALLERY_TOP, 1.8, "+x")
    lean(GARDEN_X1, GARDEN_X1 + WALK, GARDEN_Y0, GARDEN_Y1, GALLERY_TOP, 1.8, "-x")
    lean(-29.7, GARDEN_X1 + WALK, GARDEN_Y0 - WALK, GARDEN_Y0, GALLERY_TOP, 1.8, "+y")
    lean(GARDEN_X0 - WALK, GARDEN_X1 + WALK, GARDEN_Y1, GARDEN_Y1 + WALK, GALLERY_TOP, 1.8, "-y")
    kit.hip(-16.0, GARDEN_X1, GARDEN_Y0, 2.0, GALLERY_TOP, 1.8, TILE)
    kit.hip(CLOISTER_X, GARDEN_X0 - WALK, -1.0, FRONT, 10.0, 2.4, TILE)
    kit.hip(-29.9, -0.8, CLOISTER_S, GARDEN_Y0 - WALK, 20.0, 2.4, TILE)
    kit.hip(GARDEN_X1 + WALK, AX - OUTER, GARDEN_Y0 - WALK, GARDEN_Y1 + WALK, 15.0, 2.0, TILE)
    kit.hip(GARDEN_X0 - WALK, AX - OUTER, CORNER_Y, FRONT, CORNER_TOP, 2.4, TILE)


def pinnacle(x, y, z0, z1, tip, width, spikes=True):
    kit.pinnacle(x, y, z0, z1, tip, width, STONE, spikes=spikes)


def buttresses():
    for s in (1, -1):
        for y in PIERS:
            x0, x1 = sorted((AX + s * 12.4, AX + s * 14.9))
            kit.box(x0, y - 1.0, CHAPEL_TOP, x1, y + 1.0, 26.5, STONE)
            pinnacle(AX + s * 13.65, y, 26.5, 28.5, 33.5, 1.6)
            with kit.frame(AX, y, turn=90.0 * s):
                flyer(12.4, 25.8, NAVE, 27.4)
            if s < 0 or y > PORTAL_Y1:
                x0, x1 = sorted((AX + s * AISLE, AX + s * (OUTER + 0.3)))
                kit.box(x0, y - 0.9, 0.0, x1, y + 0.9, CHAPEL_TOP + 1.5, STONE)
                pinnacle(AX + s * (OUTER - 0.5), y, CHAPEL_TOP + 1.5, CHAPEL_TOP + 3.0, CHAPEL_TOP + 6.5, 1.2)
        pinnacle(AX + s * (OUTER - 0.95), 46.4, 28.0, 31.0, 36.5, 1.8)
        pinnacle(AX + s * 8.45, 46.6, 31.0, 35.0, 41.5, 1.9)
    for k in range(8):
        with kit.frame(AX, APSE_Y, turn=90.0 + 180.0 * k / 7):
            kit.box(-1.0, AMBULATORY - 0.6, 0.0, 1.0, RING + 0.5, RING_TOP + 2.0, STONE)
            kit.box(-0.9, AMBULATORY - 0.6, RING_TOP, 0.9, AMBULATORY + 2.2, 26.0, STONE)
            pinnacle(0.0, AMBULATORY + 0.8, 26.0, 28.0, 33.0, 1.6)
            pinnacle(0.0, RING - 0.3, RING_TOP + 2.0, RING_TOP + 3.5, RING_TOP + 7.0, 1.2)
            flyer(AMBULATORY - 0.6, 25.6, NAVE, 27.3)


def crockets(x, y, z0, z1, r, sides, count, size=1.1):
    for k in range(sides):
        a = 2 * math.pi * (k + 0.5) / sides
        for i in range(1, count + 1):
            f = i / (count + 1.5)
            rr = r * (1 - f) + 0.35
            z = z0 + (z1 - z0) * f
            kit.needle(x + rr * math.cos(a), y + rr * math.sin(a), z, z + size, 0.3, STONE, sides=4)


# An openwork spire on (x, y): eight crocketed ribs from radius r at z0 to the tip at z1, rings at `rings`, a dark core between.
def openwork(x, y, z0, z1, r, rings):
    kit.prism(octagon(r + 0.4, x, y), z0 - 1.0, z0 + 0.4, STONE)
    kit.needle(x, y, z0 + 0.4, z1 - 3.0, 0.55 * r, VOID)
    for cx, cy in octagon(r, x, y):
        kit.bar((cx, cy, z0), (x, y, z1), 0.5, STONE, sides=4, capped=False)
        for i in range(1, 8):
            f = i / 8.5
            out = 0.5 * (1 - f) + 0.3
            dx, dy = (cx - x) / r, (cy - y) / r
            px, py, pz = cx + (x - cx) * f + dx * out, cy + (y - cy) * f + dy * out, z0 + (z1 - z0) * f
            kit.needle(px, py, pz - 0.2, pz + 1.0, 0.32, STONE, sides=4)
    for z in rings:
        ring_band(r * (z1 - z) / (z1 - z0), x, y, z, 0.6, 0.3, 0.3)
    kit.lathe([(0.0, z1 - 0.6), (0.9, z1 + 0.1), (0.6, z1 + 0.9), (0.0, z1 + 1.1)], STONE, x, y, segments=8)
    cross(x, y, z1 + 1.0, 2.4)


def cimbori():
    ring_band(CIMBORI_R, AX, CIMBORI_Y, CIMBORI_TOP, 1.4, 0.7, 0.25)
    for cx, cy in octagon(CIMBORI_R + 0.1, AX, CIMBORI_Y):
        pinnacle(cx, cy, 42.0, 49.5, 55.0, 1.3)
    openwork(AX, CIMBORI_Y, SPIRE_BASE, SPIRE_TIP, 4.6, (52.0, 55.8, 59.6, 63.2, 66.2))


def turrets():
    for s in (1, -1):
        tx = AX + s * (TURRET_IN + TURRET_OUT) / 2
        h = (TURRET_OUT - TURRET_IN) / 2
        kit.box(tx - h - 0.3, TURRET_BACK - 0.3, TURRET_TOP - 0.7, tx + h + 0.3, TURRET_FRONT + 0.3, TURRET_TOP, STONE, top=ROOF)
        for dx in (-1, 1):
            for dy in (-1, 1):
                pinnacle(tx + dx * (h - 0.6), TURRET_Y + dy * (h - 0.6), TURRET_TOP, 38.5, 42.5, 1.4)
        kit.prism(octagon(3.3, tx, TURRET_Y), TURRET_TOP, TURRET_TOP + 1.0, STONE)
        kit.needle(tx, TURRET_Y, TURRET_TOP + 1.0, TURRET_TIP, 2.3, STONE)
        crockets(tx, TURRET_Y, TURRET_TOP + 1.0, TURRET_TIP, 2.1, 8, 3)
        cross(tx, TURRET_Y, TURRET_TIP - 0.4, 1.8)
    kit.box(AX - TURRET_IN, FRONT - 0.6, FACADE_TOP, AX + TURRET_IN, FRONT, FACADE_TOP + 1.2, STONE)


def bell_tower(x, y, cage):
    ring_band(TOWER_R, x, y, TOWER_TOP, PARAPET - TOWER_TOP, 0.6, 0.15)
    for cx, cy in octagon(TOWER_R + 0.2, x, y):
        pinnacle(cx, cy, 38.4, TOWER_TOP, PARAPET + 1.8, 0.9, spikes=False)
    if not cage:
        return
    top = TOWER_TOP + 6.5
    for k in range(6):
        b = math.radians(60 * k)
        arc = [(x + 4.3 * math.cos(t) * math.sin(b), y + 4.3 * math.cos(t) * math.cos(b), TOWER_TOP + 6.5 * math.sin(t)) for t in (math.pi / 2 * i / 6 for i in range(7))]
        kit.tube(arc, [0.25] * len(arc), IRON, segments=4)
    kit.lathe([(0.0, top - 3.8), (1.3, top - 3.8), (1.1, top - 2.8), (0.7, top - 1.6), (0.0, top - 1.4)], IRON, x, y, segments=10)
    kit.bar((x, y, top - 1.5), (x, y, top + 4.0), 0.2, IRON)
    kit.box(x - 1.2, y - 0.15, top + 2.8, x + 1.2, y + 0.15, top + 3.3, IRON)


kit.carve(masses, cuts)
roofs()
buttresses()
cimbori()
turrets()
bell_tower(*TOWERS[0], cage=False)
bell_tower(*TOWERS[1], cage=True)

kit.finish("barcelona_cathedral")
