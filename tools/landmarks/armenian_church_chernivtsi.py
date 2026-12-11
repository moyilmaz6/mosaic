import math

import kit

BRICK, DARK, STONE, ROOF, GLASS, GOLD = "brick_vermilion", "brick_vermilion_shade", "concrete", "lead", "glass", "gold"

HALF, FRONT, BACK = 8.5, -16.6, 8.2
PLINTH, STRING, FRIEZE, CORNICE, EAVES = 0.8, 5.5, 11.0, 11.7, 12.1

APSE_R = 4.6
APSES = [(8.1, 0.0, 90.0), (-8.1, 0.0, -90.0), (0.0, BACK, 0.0)]
ARM, RIDGE = 5.05, 16.4

PORCH = [(-4.6, FRONT), (-2.2, -20.3), (2.2, -20.3), (4.6, FRONT)]
PORCH_APEX = (0.0, -15.0, 16.6)

TOWER_X0, TOWER_X1, TOWER_Y1 = 2.8, HALF, -11.0
TOWER_X, TOWER_Y = (TOWER_X0 + TOWER_X1) / 2, (FRONT + TOWER_Y1) / 2
OCT_A, OCT_TOP, OCT_STRING = 2.35, 20.5, 14.8
SPIRE_TOP, TOWER_CROSS = 27.2, 29.2

CROSSING, CROSSING_TOP = 4.9, 15.8
DRUM_R, DRUM_FOOT, ARCADE_TOP, DRUM_TOP = 3.5, 17.9, 21.4, 23.3
CONE = [(DRUM_R + 0.45, DRUM_TOP), (DRUM_R + 0.33, DRUM_TOP + 0.3), (2.0, 26.75), (0.1, 30.0)]
DOME_CROSS = 32.3

TURRETS = [(sx * 6.7, sy) for sx in (-1, 1) for sy in (-6.8, 6.5)]
TURRET_HALF, TURRET_TOP = 0.8, 16.0


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


BODY = rect(-HALF, FRONT, HALF, BACK)


def octagon(x, y, apothem):
    return kit.trace(kit.Polygon(apothem / math.cos(math.pi / 8), 8, start=22.5, x=x, y=y))


def arched(width, sill, head):
    return kit.opening(width, sill, head - width / 2, head, steps=4)


def on_apse(cx, cy, turn, offset, r=APSE_R):
    a = math.radians(turn + offset)
    return cx + r * math.sin(a), cy + r * math.cos(a), turn + offset


# The wall faces with windows: (x, y, outward bearing, lower (width, sill, head) or None, upper (width, sill, head) or None).
def bays():
    for cx, cy, turn in APSES:
        for off in (-55.0, 0.0, 55.0):
            yield *on_apse(cx, cy, turn, off), (1.1, 1.8, 4.5), (2.0, 6.5, 10.5)
    for sx in (-1, 1):
        side = 90.0 * sx
        yield sx * HALF, TOWER_Y, side, (1.1, 2.0, 4.6), (1.6, 6.6, 10.5)
        yield sx * HALF, -7.8, side, (1.2, 1.8, 4.8), (2.2, 6.4, 10.6)
        yield sx * HALF, 6.4, side, (0.9, 2.2, 4.4), (1.0, 6.8, 10.2)
        yield sx * 6.5, BACK, 0.0, (0.9, 2.2, 4.4), (1.0, 6.8, 10.2)
        yield sx * 6.55, FRONT, 180.0, (1.1, 2.0, 4.6), (1.8, 6.6, 10.6)
        yield sx * 3.4, -18.45, sx * 123.0, (0.9, 2.0, 4.4), (1.0, 6.8, 10.4)
    yield 0.0, -20.3, 180.0, None, (2.4, 6.4, 10.8)


def body():
    kit.box(*BODY[0], 0.0, *BODY[2], EAVES, BRICK)
    for cx, cy, _ in APSES:
        kit.cylinder(APSE_R, 0.0, EAVES, BRICK, cx, cy, segments=48)
    kit.prism(PORCH, 0.0, EAVES, BRICK)
    for sx in (-1, 1):
        kit.prism(octagon(sx * TOWER_X, TOWER_Y, OCT_A), EAVES - 0.2, OCT_TOP, BRICK)
    kit.box(-CROSSING, -CROSSING, EAVES - 0.5, CROSSING, CROSSING, CROSSING_TOP, BRICK)


def cuts():
    for x, y, turn, lower, upper in bays():
        with kit.frame(x, y, turn=turn):
            for w, sill, head in filter(None, (lower, upper)):
                kit.hole(arched(w, sill, head), 0.7, DARK, GLASS, proud=1.2)
    with kit.frame(0.0, -20.3, turn=180.0):
        kit.hole(arched(2.4, 0.0, 4.9), 1.2, DARK, GLASS)
    for sx in (-1, 1):
        for k in range(8):
            t = 45.0 * k
            a = math.radians(t)
            with kit.frame(sx * TOWER_X + OCT_A * math.sin(a), TOWER_Y + OCT_A * math.cos(a), turn=t):
                kit.hole(arched(0.95, 15.5, 19.2), 0.6, DARK, GLASS, proud=0.8)
                if k % 2 == 0:
                    kit.hole(arched(0.6, 12.9, 14.3), 0.5, DARK, GLASS, proud=0.8)


def window_dress():
    for x, y, turn, lower, upper in bays():
        with kit.frame(x, y, turn=turn):
            if upper:
                w, sill, head = upper
                kit.box(-w / 2 - 0.2, -0.1, sill - 0.3, w / 2 + 0.2, 0.22, sill, STONE)
                if w >= 1.6:
                    kit.box(-0.13, -0.7, sill, 0.13, -0.1, head - w / 2, STONE)
                    kit.prism(kit.trace(kit.Polygon(0.38 * w / 2, 12, x=0.0, y=head - 0.55 * w / 2)), -0.7, -0.1, STONE, axis="y")
            for opening in filter(None, (lower, upper)):
                kit.surround(arched(*opening), 0.28, 0.12, DARK)
    with kit.frame(0.0, -20.3, turn=180.0):
        archivolt(1.2, 3.7, 0.45, 0.3, STONE)


# Inside a side frame: jambs from the ground and a round arch over an opening `half` wide springing at `spring`, `band` wide and `proud` out.
def archivolt(half, spring, band, proud, colour):
    outer = [((half + band) * math.cos(math.pi * i / 12), spring + (half + band) * math.sin(math.pi * i / 12)) for i in range(13)]
    inner = [(half * math.cos(math.pi * i / 12), spring + half * math.sin(math.pi * i / 12)) for i in range(13)]
    kit.prism(outer + inner[::-1], -0.05, proud, colour, axis="y")
    for s in (-1, 1):
        a, b = sorted((s * half, s * (half + band)))
        kit.box(a, -0.05, 0.0, b, proud, spring, colour)


def bands(plan, z0, z1, out, colour):
    kit.prism(kit.offset(plan, out), z0, z1, colour)


def courses():
    for plan in (BODY, PORCH):
        bands(plan, 0.0, PLINTH, 0.15, STONE)
        bands(plan, STRING, STRING + 0.35, 0.15, STONE)
        bands(plan, FRIEZE, CORNICE, 0.12, DARK)
        bands(plan, CORNICE, EAVES, 0.35, STONE)
    for cx, cy, _ in APSES:
        kit.ring(APSE_R - 0.5, APSE_R + 0.15, 0.0, PLINTH, STONE, cx, cy)
        kit.ring(APSE_R - 0.5, APSE_R + 0.15, STRING, STRING + 0.35, STONE, cx, cy)
        kit.ring(APSE_R - 0.5, APSE_R + 0.12, FRIEZE, CORNICE, DARK, cx, cy)
        kit.ring(APSE_R - 0.5, APSE_R + 0.35, CORNICE, EAVES, STONE, cx, cy)


def pyramid(points, z, apex, colour):
    ring = [(x, y, z) for x, y in points]
    for a, b in zip(ring, ring[1:] + ring[:1]):
        kit.face([a, b, apex], ((a[0] + b[0]) / 2 - apex[0], (a[1] + b[1]) / 2 - apex[1], 0.4), colour)
    kit.face(ring, (0, 0, -1), colour)


def roofs():
    kit.loft([(EAVES, kit.offset(rect(-HALF, TOWER_Y1, HALF, BACK), 0.3)), (15.0, rect(-5.0, -5.0, 5.0, 5.0))], ROOF, cap=ROOF, smooth=False)
    gable = [(-ARM, EAVES), (ARM, EAVES), (0.0, RIDGE)]
    kit.prism(gable, -8.1, 8.1, ROOF, axis="x")
    kit.prism(gable, TOWER_Y1, BACK, ROOF, axis="y", base=BRICK)
    for cx, cy, _ in APSES:
        kit.lathe([(ARM, EAVES), (0.0, RIDGE)], ROOF, cx, cy, segments=48)
    outline = kit.offset([(-TOWER_X0, TOWER_Y1), (-TOWER_X0, FRONT)] + PORCH + [(TOWER_X0, FRONT), (TOWER_X0, TOWER_Y1)], 0.3)
    pyramid(outline, EAVES, PORCH_APEX, ROOF)
    cross(*PORCH_APEX[:2], PORCH_APEX[2] - 0.2, 1.4, 0.16)


def crossing():
    kit.prism(kit.offset(rect(-CROSSING, -CROSSING, CROSSING, CROSSING), 0.3), CROSSING_TOP - 0.4, CROSSING_TOP, STONE)
    n = 32
    circle, square = [], []
    for k in range(n):
        t = 2 * math.pi * k / n
        c, s = math.cos(t), math.sin(t)
        circle.append((DRUM_R * c, DRUM_R * s))
        m = (CROSSING + 0.3) / max(abs(c), abs(s))
        square.append((m * c, m * s))
    kit.loft([(CROSSING_TOP, square), (DRUM_FOOT, circle)], ROOF, cap=ROOF, smooth=False)


def drum():
    kit.ring(DRUM_R - 1.2, DRUM_R + 0.3, DRUM_FOOT - 0.1, DRUM_FOOT + 0.3, STONE)
    kit.openings(kit.Arc(DRUM_R), 16, DRUM_FOOT + 0.3, ARCADE_TOP, 0.95, DRUM_FOOT + 0.6, ARCADE_TOP - 0.45, BRICK, GLASS, depth=0.5, back=0.6, arch=True)
    kit.colonnade(kit.Arc(DRUM_R), 16, DRUM_FOOT + 0.3, ARCADE_TOP - DRUM_FOOT - 0.75, 0.2, STONE, offset=0.12, segments=8)
    kit.ring(DRUM_R - 1.2, DRUM_R + 0.25, ARCADE_TOP - 0.45, ARCADE_TOP - 0.15, STONE)
    kit.ring(DRUM_R - 1.2, DRUM_R, ARCADE_TOP - 0.15, DRUM_TOP, BRICK)
    kit.ring(DRUM_R - 0.2, DRUM_R + 0.14, ARCADE_TOP + 0.2, DRUM_TOP - 0.45, DARK)
    kit.ring(DRUM_R - 0.2, DRUM_R + 0.45, DRUM_TOP - 0.45, DRUM_TOP, STONE)
    kit.lathe(CONE, ROOF, segments=48)
    kit.ribs([p[:2] for p in CONE[1:-1]] + [(0.3, 29.6)], 16, 0.16, 0.1, ROOF, start=11.25)
    finial(0.0, 0.0, CONE[-1][1] - 0.15, DOME_CROSS, 0.32)


# A Latin cross h tall from z, its bars t thick, its arm across x.
def cross(x, y, z, h, t):
    kit.box(x - t / 2, y - t / 2, z, x + t / 2, y + t / 2, z + h, GOLD)
    kit.box(x - 0.32 * h, y - t / 2, z + 0.62 * h - t / 2, x + 0.32 * h, y + t / 2, z + 0.62 * h + t / 2, GOLD)


# A gilt ball of radius r on (x, y, z) under a cross, the whole reaching top.
def finial(x, y, z, top, r):
    kit.lathe([(0.0, z)] + [(r * math.sin(math.pi * i / 8), z + r - r * math.cos(math.pi * i / 8)) for i in range(1, 8)] + [(0.0, z + 2 * r)], GOLD, x, y, segments=12)
    base = z + 2 * r - 0.05
    cross(x, y, base, top - base, max(0.22, 0.1 * (top - base)))


def towers():
    for sx in (-1, 1):
        x = sx * TOWER_X
        kit.prism(octagon(x, TOWER_Y, OCT_A + 0.15), OCT_STRING, OCT_STRING + 0.3, STONE)
        kit.prism(octagon(x, TOWER_Y, OCT_A + 0.1), OCT_TOP - 1.0, OCT_TOP - 0.4, DARK)
        kit.prism(octagon(x, TOWER_Y, OCT_A + 0.32), OCT_TOP - 0.4, OCT_TOP, STONE)
        for dx in (-1, 1):
            for dy in (-1, 1):
                kit.needle(x + dx * 2.0, TOWER_Y + dy * 1.95, EAVES, EAVES + 2.4, 1.25, ROOF, sides=4)
        kit.needle(x, TOWER_Y, OCT_TOP, SPIRE_TOP, (OCT_A + 0.3) / math.cos(math.pi / 8), ROOF, sides=8)
        kit.prism(octagon(x, TOWER_Y, OCT_A + 0.3), OCT_TOP - 0.05, OCT_TOP + 0.01, ROOF)
        finial(x, TOWER_Y, SPIRE_TOP - 0.3, TOWER_CROSS, 0.25)


def turrets():
    for x, y in TURRETS:
        kit.box(x - TURRET_HALF, y - TURRET_HALF, EAVES - 0.5, x + TURRET_HALF, y + TURRET_HALF, TURRET_TOP, BRICK)
        kit.box(x - TURRET_HALF - 0.15, y - TURRET_HALF - 0.15, TURRET_TOP - 0.3, x + TURRET_HALF + 0.15, y + TURRET_HALF + 0.15, TURRET_TOP, STONE)
        kit.needle(x, y, TURRET_TOP, TURRET_TOP + 1.7, (TURRET_HALF + 0.15) * math.sqrt(2), ROOF, sides=4)


kit.carve(body, cuts)
window_dress()
courses()
roofs()
crossing()
drum()
towers()
turrets()

kit.finish("armenian_church_chernivtsi")
