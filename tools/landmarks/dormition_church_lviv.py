import math

import kit

STONE, PALE, RED, GREEN, GOLD, ROOF, DARK = "stone_dark", "travertine", "brick_vermilion", "emerald", "gold", "anthracite", "glass"

NORTH, SOUTH, WEST = -1.5, 14.2, -22.0
AXIS = (NORTH + SOUTH) / 2
APSE_Y, APSE_R = 6.05, 7.85
PLINTH, FRIEZE, EAVES = 0.9, 12.4, 14.0
ROOF_RISE = 3.0

ANNEX = (-11.0, NORTH, WEST, -14.4)
ANNEX_EAVES = 10.0

TX, TY = -7.8, 8.9
T1, T2, T3, T4 = (6.4, 0.0, 14.7), (6.2, 14.7, 31.6), (5.65, 31.6, 42.2), (4.2, 42.2, 48.5)
HELMET = [(3.7, 48.5), (3.8, 49.2), (3.7, 50.0), (3.35, 50.9), (2.75, 51.7), (2.1, 52.3), (1.6, 52.9), (1.35, 53.6), (1.3, 54.3)]
LANTERN = (1.3, 54.3, 57.0)
ONION = [(1.15, 57.4), (1.5, 57.9), (1.62, 58.5), (1.45, 59.2), (0.95, 59.9), (0.5, 60.5), (0.3, 61.0)]
SPIRE = (61.0, 65.8)
CROSS_TOP = 68.3

CHAPEL = (-14.2, NORTH, -4.0, 2.5)
CHAPEL_EAVES, CHAPEL_TOP = 8.3, 9.3
CHAPEL_DRUMS = [(-11.25, 1.45), (-7.85, 1.7), (-4.45, 1.45)]
CHAPEL_Y = -0.75

BAYS = (-18.85, -13.55, -8.0, -2.4)
PILASTERS = (WEST + 0.55, -16.2, -10.8, -5.2, 0.4)
APSE_WINDOWS = (-60.0, -30.0, 0.0, 30.0, 60.0)
APSE_PILASTERS = (-75.0, -45.0, -15.0, 15.0, 45.0, 75.0)
GALLERY = (-4.4, NORTH, -14.4, -4.0)
GALLERY_EAVES = 4.6

DOMES = [(AXIS, -17.9, 2.9), (AXIS, -7.8, 4.2)]


def spread(lo, hi, count):
    return [lo + (hi - lo) * (k + 0.5) / count for k in range(count)]


def arched(width, sill, crown, u):
    return kit.opening(width, sill, crown - width / 2, crown, u=u)


# A gilt cross `height` tall from z on (x, y), its arms across the church's axis.
def cross(x, y, z, height, bar):
    t = 0.12 * bar + 0.06
    kit.box(x - t, y - t, z, x + t, y + t, z + height, GOLD)
    kit.box(x - bar / 2, y - t, z + 0.66 * height, x + bar / 2, y + t, z + 0.66 * height + 2 * t, GOLD)


# Faces of the square of half-width a round (x, y), each as (a, b) with the outside on the left.
def faces(a, x=TX, y=TY):
    c = [(x - a, y + a), (x + a, y + a), (x + a, y - a), (x - a, y - a)]
    return [(c[k], c[(k + 1) % 4]) for k in range(4)]


def square(a, z0, z1, colour, cap=None, x=TX, y=TY):
    kit.box(x - a, y - a, z0, x + a, y + a, z1, colour, top=cap)


# A dome of `profile` (r, z) points on (x, y) with a glazed lantern, a ribbed cupola, a gilt ball and cross.
def lantern_dome(x, y, profile, lantern_r, lantern_h, cross_h, ribs=0):
    kit.lathe(profile + [(0.0, profile[-1][1])], GREEN, x, y, segments=40)
    if ribs:
        kit.ribs(profile[1:-1], ribs, 0.22, 0.1, GREEN, x, y)
    z = profile[-1][1] - 0.15
    windows = max(6, round(lantern_r * 5))
    kit.openings(kit.Arc(lantern_r, x=x, y=y), windows, z, z + lantern_h, 0.55 * 2 * math.pi * lantern_r / windows, z + 0.35, z + lantern_h - 0.3, STONE, DARK, depth=0.25, back=lantern_r * 0.5, arch=True)
    kit.lathe([(lantern_r + 0.25, z + lantern_h), (lantern_r + 0.25, z + lantern_h + 0.25), (0.0, z + lantern_h + 0.25)], STONE, x, y, segments=24)
    z += lantern_h + 0.25
    rise = 0.8 * lantern_r
    kit.lathe([(lantern_r + 0.1, z), (lantern_r * 0.95, z + 0.35 * rise), (lantern_r * 0.7, z + 0.75 * rise), (lantern_r * 0.3, z + rise), (0.0, z + rise)], GREEN, x, y, segments=24)
    z += rise
    kit.lathe([(0.25, z - 0.1), (0.14, z + 0.6), (0.0, z + 0.6)], GREEN, x, y, segments=8)
    kit.blob(0.24, 0.24, GOLD, x, y, z + 0.8, segments=10, steps=5)
    cross(x, y, z + 0.95, cross_h, 0.55 * cross_h)


def church_body():
    kit.box(NORTH, WEST, 0.0, SOUTH, APSE_Y, EAVES, STONE)
    kit.cylinder(APSE_R, 0.0, EAVES, STONE, AXIS, APSE_Y, segments=40)
    x0, x1, y0, y1 = ANNEX
    kit.box(x0, y0, 0.0, x1 + 0.1, y1, ANNEX_EAVES, STONE)


def apse_side(angle):
    t = math.radians(angle)
    cx, cy = AXIS + APSE_R * math.sin(t), APSE_Y + APSE_R * math.cos(t)
    tx, ty = math.cos(t), -math.sin(t)
    return kit.side((cx - tx, cy - ty), (cx + tx, cy + ty))


def church_cuts():
    with kit.side((SOUTH, APSE_Y), (SOUTH, WEST)):
        for y in BAYS:
            u = APSE_Y - y
            kit.hole(arched(3.2, 1.6, 11.4, u), 0.3, STONE, STONE)
            kit.hole(arched(1.9, 5.2, 10.7, u), 0.9, STONE, DARK)
            kit.hole(arched(1.3, 1.6, 3.9, u), 0.6, STONE, DARK)
    with kit.side((NORTH, WEST), (NORTH, APSE_Y)):
        for y in (-11.6, -7.6):
            kit.hole(arched(1.9, 5.2, 10.7, y - WEST), 0.9, STONE, DARK)
    for angle in APSE_WINDOWS:
        with apse_side(angle) as length:
            kit.hole(arched(2.6, 1.6, 11.4, length / 2), 0.3, STONE, STONE)
            kit.hole(arched(1.7, 5.2, 10.7, length / 2), 0.9, STONE, DARK)
    x0, x1, y0, y1 = ANNEX
    with kit.side((x1, y1), (x0, y1)) as length:
        for u in spread(0.0, length, 3):
            for z in (2.0, 5.6):
                kit.hole(kit.opening(1.1, z, z + 1.7, z + 1.7, u=u), 0.5, STONE, DARK)
    with kit.side((x0, y1), (x0, y0)) as length:
        for u in spread(0.0, length, 2):
            for z in (2.0, 5.6):
                kit.hole(kit.opening(1.1, z, z + 1.7, z + 1.7, u=u), 0.5, STONE, DARK)


def triglyphs(length):
    for u in [0.8 + 1.6 * k for k in range(int((length - 0.8) / 1.6))]:
        kit.relief(u - 0.25, u + 0.25, FRIEZE + 0.1, EAVES - 0.6, 0.22, STONE)


# The arcaded gallery along the church's north wall in the court, between the annex and the chapel.
def gallery():
    x0, x1, y0, y1 = GALLERY
    kit.openings(kit.Line((x0, y0), (x0, y1)), 3, 0.0, GALLERY_EAVES, 2.4, 0.0, 3.7, STONE, PALE, depth=x1 - x0 - 0.5, back=0.5, arch=True)
    kit.lean_to(x0 - 0.3, x1, y0, y1, GALLERY_EAVES, 1.0, STONE, GREEN, "-x")


def church_dress():
    kit.box(NORTH - 0.2, WEST, 0.0, SOUTH + 0.2, APSE_Y, PLINTH, STONE)
    kit.cylinder(APSE_R + 0.2, 0.0, PLINTH, STONE, AXIS, APSE_Y, segments=40)
    kit.box(NORTH - 0.15, WEST, FRIEZE, SOUTH + 0.15, APSE_Y, EAVES - 0.5, STONE)
    kit.box(NORTH - 0.55, WEST, EAVES - 0.5, SOUTH + 0.55, APSE_Y, EAVES, STONE)
    kit.cylinder(APSE_R + 0.15, FRIEZE, EAVES - 0.5, STONE, AXIS, APSE_Y, segments=40)
    kit.cylinder(APSE_R + 0.55, EAVES - 0.5, EAVES, STONE, AXIS, APSE_Y, segments=40)
    with kit.side((SOUTH, APSE_Y), (SOUTH, WEST)) as length:
        for u in [APSE_Y - y for y in PILASTERS]:
            kit.relief(u - 0.5, u + 0.5, PLINTH, FRIEZE, 0.35, STONE)
        triglyphs(length)
    with kit.side((NORTH, WEST), (NORTH, APSE_Y)) as length:
        triglyphs(length)
    for angle in APSE_PILASTERS:
        with apse_side(angle) as length:
            kit.relief(length / 2 - 0.5, length / 2 + 0.5, PLINTH, FRIEZE, 0.35, STONE)
            kit.relief(length / 2 - 0.25, length / 2 + 0.25, FRIEZE + 0.1, EAVES - 0.6, 0.22, STONE)
    gallery()
    kit.hip(NORTH - 0.55, SOUTH + 0.55, WEST, APSE_Y, EAVES, ROOF_RISE, ROOF)
    x0, x1, y0, y1 = ANNEX
    kit.hip(x0 - 0.3, x1, y0, y1 + 0.3, ANNEX_EAVES, 2.4, ROOF)


def domes():
    base = EAVES
    kit.cylinder(APSE_R - 0.4, base, base + 1.0, STONE, AXIS, APSE_Y, segments=40)
    r, z0, rise = APSE_R - 0.7, base + 1.0, 6.4
    profile = [(r + 0.25, z0 - 0.05), (r, z0 + 0.25)]
    for i in range(1, 9):
        t = math.radians(90.0 * i / 10)
        profile.append((r * math.cos(t), z0 + 0.25 + rise * math.sin(t)))
    lantern_dome(AXIS, APSE_Y, profile, 1.75, 2.9, 1.8, ribs=16)
    for x, y, r in DOMES:
        drum_top = base + ROOF_RISE + 0.6
        kit.cylinder(r + 0.1, base + 1.0, drum_top, STONE, x, y, segments=32)
        kit.cylinder(r + 0.35, drum_top, drum_top + 0.35, STONE, x, y, segments=32)
        z0, rise = drum_top + 0.35, 0.95 * r
        profile = [(r + 0.15, z0), (r, z0 + 0.2)]
        for i in range(1, 9):
            t = math.radians(90.0 * i / 10)
            profile.append((r * math.cos(t), z0 + 0.2 + rise * math.sin(t)))
        lantern_dome(x, y, profile, 0.28 * r, 0.55 * r, 1.5, ribs=12)


def tower_body():
    for a, z0, z1 in (T1, T2, T3, T4):
        square(a, z0, z1, STONE if z0 == 0.0 else PALE)


def tower_cuts():
    for k, (a, b) in enumerate(faces(T1[0])):
        if k == 1:
            continue
        with kit.side(a, b) as length:
            for u in (0.27 * length, 0.73 * length):
                kit.hole(arched(1.9, 9.8 if k == 2 else 1.6, 12.0, u), 0.35, STONE, RED)
                if k != 2:
                    kit.hole(kit.opening(0.6, 8.6, 9.7, 9.7, u=u), 0.9, RED, DARK)
    for a, b in faces(T2[0]):
        with kit.side(a, b) as length:
            for u in (0.29 * length, 0.71 * length):
                kit.hole(arched(2.5, 16.6, 28.9, u), 0.35, PALE, RED)
                for z in (19.6, 24.4):
                    kit.hole(kit.opening(0.75, z, z + 1.2, z + 1.2, u=u), 0.9, RED, DARK)
    for a, b in faces(T3[0]):
        with kit.side(a, b) as length:
            for u in (0.29 * length, 0.71 * length):
                kit.hole(arched(2.6, 32.7, 40.0, u), 0.35, PALE, RED)
                kit.hole(arched(1.3, 34.6, 38.9, u), 0.9, RED, DARK)
    for a, b in faces(T4[0]):
        with kit.side(a, b) as length:
            for u in (0.3 * length, 0.7 * length):
                kit.hole(arched(1.5, 43.7, 46.6, u), 0.8, PALE, DARK)


def tier_dress(a, z0, z1, colour, cornice, centre=True):
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = TX + sx * a, TY + sy * a
            kit.box(min(x, x - sx * 1.0), min(y, y - sy * 1.0), z0, max(x, x + sx * 0.25), max(y, y + sy * 0.25), z1 - cornice, colour)
    if centre:
        for p, q in faces(a):
            with kit.side(p, q) as length:
                kit.relief(length / 2 - 0.45, length / 2 + 0.45, z0, z1 - cornice, 0.25, colour)
    square(a + 0.3, z1 - cornice, z1 - 0.45 * cornice, colour)
    square(a + 0.7, z1 - 0.45 * cornice, z1, colour)


def tower_dress():
    square(T1[0] + 0.25, 0.0, PLINTH + 0.3, STONE)
    tier_dress(T1[0], PLINTH, T1[2], STONE, 1.1)
    tier_dress(T2[0], T2[1], T2[2], PALE, 1.6)
    tier_dress(T3[0], T3[1], T3[2], PALE, 1.2)
    kit.openings(kit.Loop([p for p, _ in faces(T3[0] + 0.45)]), 28, T3[2], T3[2] + 1.1, 0.35, T3[2] + 0.25, T3[2] + 0.85, PALE, DARK, depth=0.08, back=0.22)
    tier_dress(T4[0], T4[1], T4[2], PALE, 0.9, centre=False)
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = TX + sx * (T4[0] + 0.1), TY + sy * (T4[0] + 0.1)
            kit.box(x - 0.55, y - 0.55, T4[2], x + 0.55, y + 0.55, T4[2] + 1.3, GREEN)
            kit.needle(x, y, T4[2] + 1.3, T4[2] + 6.3, 0.5, GREEN, sides=8)
            kit.blob(0.2, 0.2, GOLD, x, y, T4[2] + 6.4, segments=8, steps=4)


def helmet():
    kit.lathe(HELMET, GREEN, TX, TY, segments=40)
    kit.ribs(HELMET[1:-1], 8, 0.3, 0.12, GREEN, TX, TY, start=22.5)
    r, z0, z1 = LANTERN
    kit.openings(kit.Polygon(r / math.cos(math.pi / 8), 8, start=22.5, x=TX, y=TY), 8, z0, z1, 0.6, z0 + 0.4, z1 - 0.3, GREEN, DARK, depth=0.2, back=0.6, arch=True)
    kit.lathe([(r + 0.3, z1), (r + 0.3, z1 + 0.4), (0.0, z1 + 0.4)], GREEN, TX, TY, segments=24)
    kit.lathe(ONION + [(0.0, ONION[-1][1])], GREEN, TX, TY, segments=24)
    z0, z1 = SPIRE
    kit.cylinder(0.3, z0 - 0.1, z0 + 0.9, GREEN, TX, TY, segments=10)
    kit.blob(0.5, 0.5, GREEN, TX, TY, z0 + 1.3, segments=12, steps=6)
    kit.needle(TX, TY, z0 + 1.7, z1, 0.32, GREEN, sides=8)
    kit.blob(0.25, 0.25, GOLD, TX, TY, z1, segments=10, steps=5)
    cross(TX, TY, z1 + 0.15, CROSS_TOP - z1 - 0.15, 1.3)


def chapel_body():
    x0, x1, y0, y1 = CHAPEL
    kit.box(x0, y0, 0.0, x1, y1, CHAPEL_EAVES, STONE)


def chapel_cuts():
    x0, x1, y0, y1 = CHAPEL
    with kit.side((x1, y0), (x0, y0)) as length:
        mid = length / 2
        kit.hole(arched(1.7, 0.0, 3.9, mid), 0.7, STONE, DARK)
        for u in (mid - 4.2, mid + 4.2):
            kit.hole(arched(1.9, 1.4, 5.9, u), 0.6, STONE, DARK)
    with kit.side((x0, y0), (x0, y1)) as length:
        kit.hole(arched(1.4, 2.0, 5.6, length / 2), 0.5, STONE, DARK)


def chapel_dress():
    x0, x1, y0, y1 = CHAPEL
    kit.box(x0 - 0.2, y0 - 0.2, 0.0, x1, y1, PLINTH, STONE)
    with kit.side((x1, y0), (x0, y0)) as length:
        mid = length / 2
        for u in (0.45, mid - 2.15, mid + 2.15, length - 0.45):
            kit.relief(u - 0.45, u + 0.45, PLINTH, CHAPEL_EAVES - 0.9, 0.3, STONE)
        kit.surround(arched(1.7, 0.45, 3.9, mid), 0.45, 0.25, STONE)
        kit.relief(mid - 1.4, mid + 1.4, 4.6, 6.6, 0.2, STONE)
        kit.relief(mid - 1.1, mid + 1.1, 4.85, 6.35, 0.25, PALE)
    kit.box(x0 - 0.15, y0 - 0.15, CHAPEL_EAVES - 0.9, x1, y1, CHAPEL_EAVES, STONE)
    kit.box(x0 - 0.5, y0 - 0.5, CHAPEL_EAVES, x1, y1, CHAPEL_EAVES + 0.4, STONE, top=GREEN)
    kit.box(x0, y0, CHAPEL_EAVES + 0.4, x1, y1, CHAPEL_TOP, GREEN)
    for x, r in CHAPEL_DRUMS:
        drum = kit.Polygon(r / math.cos(math.pi / 8), 8, start=22.5, x=x, y=CHAPEL_Y)
        kit.openings(drum, 8, CHAPEL_TOP - 0.1, CHAPEL_TOP + 2.0, 0.55 * r, CHAPEL_TOP + 0.35, CHAPEL_TOP + 1.65, STONE, DARK, depth=0.15, back=0.6 * r, arch=True)
        kit.prism(kit.trace(kit.Polygon((r + 0.25) / math.cos(math.pi / 8), 8, start=22.5, x=x, y=CHAPEL_Y)), CHAPEL_TOP + 2.0, CHAPEL_TOP + 2.25, STONE)
        z0, R = CHAPEL_TOP + 2.25, r + 0.25
        profile = [(R, z0), (R * 0.98, z0 + 0.35 * R), (R * 0.85, z0 + 0.7 * R), (R * 0.55, z0 + 1.0 * R), (R * 0.3, z0 + 1.12 * R)]
        lantern_dome(x, CHAPEL_Y, profile, 0.42 * r, 0.75 * r, 1.0)


kit.carve(church_body, church_cuts)
church_dress()
domes()
kit.carve(tower_body, tower_cuts)
tower_dress()
helmet()
kit.carve(chapel_body, chapel_cuts)
chapel_dress()

kit.finish("dormition_church_lviv")
