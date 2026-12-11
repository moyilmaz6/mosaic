import math

import kit

WALL, TRIM, SHADE, GLASS, DOME, ROOF, GOLD = "stucco_pale", "marble", "marble_shade", "glass", "bronze_dark", "anthracite", "gold"

NAVE, SIDE, RISALIT, TRANSEPT, PORCH = 8.2, 17.6, 19.6, 20.5, 24.4
WEST, TOWER_FRONT, TOWER_BACK, EAST, FRONT = -46.6, -43.0, -30.1, 42.4, 46.2
T0, T1 = 13.6, 29.7
R0, R1 = -12.15, 1.45
CY = (T0 + T1) / 2
RY = (R0 + R1) / 2

PLINTH, ARCHITRAVE, CORNICE, EAVES, RISE = 0.9, 10.6, 12.6, 13.4, 3.4
WINDOW = (2.0, 2.6, 8.4, 8.4)
DOOR = (2.8, 0.0, 6.6, 6.6)
COLUMN_R, COLUMNS = 0.75, (-5.4, -1.75, 1.75, 5.4)

TY = (TOWER_FRONT + TOWER_BACK) / 2
BASE_TOP = 17.4
TIER1 = (5.6, BASE_TOP, 27.8, 29.2, 1.9, (2.8, 19.2, 24.6, 26.0), 0.42)
TIER2 = (4.9, 29.2, 39.4, 41.2, 1.6, (2.4, 31.4, 36.0, 37.2), 0.36)
CLOCK_HALF, CLOCK_TOP, CLOCK_CORNICE, CLOCK_Z = 4.5, 45.4, 46.2, 43.9
SKIRT = [(5.15, 46.2), (5.1, 46.6), (4.85, 47.4), (4.45, 48.3), (4.05, 49.3), (3.8, 50.2), (3.7, 51.0), (3.85, 51.0), (3.85, 51.5), (3.6, 51.5), (1.4, 70.2), (1.6, 70.2), (1.6, 70.8), (0.0, 70.8)]

SMALL = (10.2, RY)
TURRETS = [(12.9, 10.4), (12.9, 32.9)]

FOOT = [
    (-SIDE, EAST), (SIDE, EAST), (SIDE, T1), (TRANSEPT, T1), (TRANSEPT, T0), (SIDE, T0), (SIDE, R1), (RISALIT, R1),
    (RISALIT, R0), (SIDE, R0), (SIDE, TOWER_BACK), (NAVE, TOWER_BACK), (NAVE, TOWER_FRONT), (-NAVE, TOWER_FRONT),
    (-NAVE, TOWER_BACK), (-SIDE, TOWER_BACK), (-SIDE, R0), (-RISALIT, R0), (-RISALIT, R1), (-SIDE, R1), (-SIDE, T0),
    (-TRANSEPT, T0), (-TRANSEPT, T1), (-SIDE, T1),
]


def both(build):
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            build()


# The south half's wall faces (a, b) walked with the outside on the left, and their openings (u, kind).
def faces():
    yield (NAVE, EAST), (SIDE, EAST), [(4.7, "window")]
    yield (SIDE, EAST), (SIDE, T1), [(3.6, "window"), (9.1, "window")]
    yield (TRANSEPT, T1), (TRANSEPT, T0), [(4.5, "window"), (8.05, "door"), (11.6, "window")]
    yield (SIDE, T0), (SIDE, R1), [(3.4, "window"), (8.75, "window")]
    yield (RISALIT, R1), (RISALIT, R0), [(2.5, "window"), (6.8, "door"), (11.1, "window")]
    yield (SIDE, R0), (SIDE, TOWER_BACK), [(3.0, "window"), (9.0, "window"), (15.0, "window")]
    yield (SIDE, TOWER_BACK), (NAVE, TOWER_BACK), [(4.7, "window")]
    yield (NAVE, TOWER_BACK), (NAVE, TOWER_FRONT), [(6.45, "window")]


AXIS_FACES = [((-NAVE, EAST), (NAVE, EAST)), ((NAVE, TOWER_FRONT), (-NAVE, TOWER_FRONT))]


def outline(kind, u):
    return kit.opening(*(WINDOW if kind == "window" else DOOR), u=u)


# The outline a surround `band` wide is drawn round, its sill lifted so the band stays above the ground.
def framed(kind, u, band):
    width, sill, spring, crown = WINDOW if kind == "window" else DOOR
    return kit.opening(width, max(sill, band), spring, crown, u=u)


def tier_face(k, half):
    return kit.frame(y=TY, turn=90.0 * k), kit.side((-half, half), (half, half))


def body():
    kit.prism(FOOT, 0.0, EAVES, WALL, cap=ROOF)
    kit.box(-NAVE, TOWER_FRONT, 0.0, NAVE, TOWER_BACK, BASE_TOP, WALL)
    for half, z0, z1, *_ in (TIER1, TIER2):
        kit.box(-half, TY - half, z0 - 0.05, half, TY + half, z1, WALL)


def cuts():
    def half():
        for a, b, bays in faces():
            with kit.side(a, b):
                for u, kind in bays:
                    kit.hole(outline(kind, u), 0.8 if kind == "door" else 0.6, SHADE, GLASS)

    both(half)
    for a, b in AXIS_FACES:
        with kit.side(a, b) as length:
            kit.hole(outline("door", length / 2), 0.8, SHADE, GLASS)
    for half, z0, z1, _, _, arch, _ in (TIER1, TIER2):
        for k in range(4):
            frame, side = tier_face(k, half)
            with frame, side:
                kit.hole(kit.opening(*arch, u=half, steps=6), 1.4, SHADE, GLASS)


# Pilasters at both ends of a face and between its openings.
def pilasters(length, bays):
    us = [u for u, _ in bays]
    mids = [(p + q) / 2 for p, q in zip(us, us[1:])]
    for u in [0.55, length - 0.55] + mids:
        kit.relief(u - 0.55, u + 0.55, PLINTH, ARCHITRAVE, 0.3, TRIM)


def dress():
    def half():
        for a, b, bays in faces():
            with kit.side(a, b) as length:
                for u, kind in bays:
                    kit.surround(framed(kind, u, 0.3), 0.3, 0.15, TRIM)
                    head = (WINDOW if kind == "window" else DOOR)[2]
                    kit.relief(u - 1.5, u + 1.5, head + 0.3, head + 0.75, 0.3, TRIM, bottom=True)
                if all(kind == "window" for _, kind in bays):
                    pilasters(length, bays)

    both(half)
    kit.prism(kit.offset(FOOT, 0.2), 0.0, PLINTH, SHADE)
    kit.prism(kit.offset(FOOT, 0.15), ARCHITRAVE, CORNICE, TRIM)
    kit.prism(kit.offset(FOOT, 0.55), CORNICE, EAVES + 0.05, TRIM, cap=ROOF)
    for a, b in AXIS_FACES:
        with kit.side(a, b) as length:
            kit.surround(framed("door", length / 2, 0.4), 0.4, 0.2, TRIM)


def balustrades():
    def half():
        for a, b in (((SIDE - 0.3, EAST - 0.3), (SIDE - 0.3, T1 + 0.3)), ((SIDE - 0.3, T0 - 0.3), (SIDE - 0.3, R1 + 0.3)),
                     ((SIDE - 0.3, R0 - 0.3), (SIDE - 0.3, TOWER_BACK + 0.3))):
            line = kit.Line(a, b)
            kit.openings(line, max(1, round(line.length / 0.8)), EAVES, EAVES + 1.1, 0.4, EAVES + 0.25, EAVES + 0.85, TRIM, SHADE, depth=0.12, back=0.25)

    both(half)


def column(x, y, z0, z1, r):
    kit.column(x, y, z0, z1 - z0, r, TRIM, segments=12)


# A portico at the front y1 of the strip |x| < half from y0: the platform, four columns, the entablature.
def portico(half, y0, y1):
    kit.box(-half, y0 - 0.2, 0.0, half, y1 + 0.3, PLINTH, SHADE)
    for x in COLUMNS:
        column(x, y1 - 1.25, PLINTH, ARCHITRAVE, COLUMN_R)
    kit.box(-half, y0, ARCHITRAVE, half, y1, CORNICE, TRIM)
    kit.box(-half - 0.4, y0, CORNICE, half + 0.4, y1 + 0.4, EAVES, TRIM)


def gables():
    kit.gable(-NAVE, NAVE, TOWER_BACK, CY, EAVES, RISE + 0.15, WALL, ROOF)
    portico(NAVE, EAST, FRONT)
    kit.pediment(-NAVE - 0.4, NAVE + 0.4, CY, FRONT + 0.4, EAVES, RISE + 0.15, TRIM, ROOF, SHADE, depth=0.8, frame=0.7)
    with kit.frame(turn=180.0):
        portico(NAVE, -TOWER_FRONT, -WEST)
        kit.pediment(-NAVE - 0.4, NAVE + 0.4, -TOWER_FRONT - 0.6, -WEST + 0.4, EAVES, RISE + 0.15, TRIM, ROOF, SHADE, depth=0.8, frame=0.7)

    def half():
        with kit.frame(y=CY, turn=90.0):
            portico((T1 - T0) / 2, TRANSEPT, PORCH)
            kit.pediment(-(T1 - T0) / 2 - 0.4, (T1 - T0) / 2 + 0.4, 0.0, PORCH + 0.4, EAVES, RISE + 0.15, TRIM, ROOF, SHADE, depth=0.8, frame=0.7)
        with kit.frame(y=RY, turn=90.0):
            w = (R1 - R0) / 2
            kit.pediment(-w - 0.3, w + 0.3, SMALL[0] + 1.0, RISALIT + 0.3, EAVES, 2.6, TRIM, ROOF, SHADE, depth=0.6, frame=0.6)
            for x in (-6.3, -2.3, 2.3, 6.3):
                column(x, RISALIT + 0.35, PLINTH, ARCHITRAVE, 0.55)

    both(half)


def tiers():
    for half, z0, z1, top, rise, arch, r in (TIER1, TIER2):
        for k in range(4):
            frame, side = tier_face(k, half)
            with frame, side:
                kit.surround(kit.opening(*arch, u=half, steps=6), 0.35, 0.15, TRIM)
                kit.relief(0.0, 0.8, z0, z1, 0.25, TRIM)
                kit.relief(2 * half - 0.8, 2 * half, z0, z1, 0.25, TRIM)
                for u in (half - arch[0] / 2 - 0.95, half + arch[0] / 2 + 0.95):
                    column(u, r + 0.1, z0, z1, r)
            with kit.frame(y=TY, turn=90.0 * k):
                kit.pediment(-half - 0.35, half + 0.35, 0.0, half + 0.35, top, rise, TRIM, ROOF, SHADE, depth=0.5, frame=0.4)
        kit.box(-half - 0.2, TY - half - 0.2, z1, half + 0.2, TY + half + 0.2, z1 + 0.8, TRIM)
        kit.box(-half - 0.45, TY - half - 0.45, z1 + 0.8, half + 0.45, TY + half + 0.45, top, TRIM, top=ROOF)


def tower():
    kit.box(-NAVE - 0.4, TOWER_FRONT - 0.4, BASE_TOP - 0.7, NAVE + 0.4, TOWER_BACK, BASE_TOP, TRIM, top=ROOF)
    for sx in (-1, 1):
        for y, sy in ((TOWER_FRONT, 1), (TOWER_BACK, -1)):
            x0, x1 = sorted((sx * (NAVE - 1.2), sx * (NAVE + 0.25)))
            y0, y1 = sorted((y - 0.25 * sy, y + 1.2 * sy))
            kit.box(x0, y0, EAVES, x1, y1, BASE_TOP - 0.7, TRIM)
    tiers()
    h = CLOCK_HALF
    kit.box(-h, TY - h, TIER2[3] - 0.05, h, TY + h, CLOCK_TOP, WALL)
    kit.box(-h - 0.5, TY - h - 0.5, CLOCK_TOP, h + 0.5, TY + h + 0.5, CLOCK_CORNICE, TRIM, top=ROOF)
    for k in range(4):
        frame, side = tier_face(k, h)
        with frame, side:
            kit.relief(0.0, 0.7, TIER2[3], CLOCK_TOP, 0.2, TRIM)
            kit.relief(2 * h - 0.7, 2 * h, TIER2[3], CLOCK_TOP, 0.2, TRIM)
            disc = kit.trace(kit.Polygon(1.05, 20, x=h, y=CLOCK_Z))
            kit.prism(disc, -0.05, 0.15, TRIM, axis="y")
            kit.surround(disc, 0.25, 0.25, DOME)
            kit.box(h - 0.07, 0.15, CLOCK_Z, h + 0.07, 0.25, CLOCK_Z + 0.8, DOME)
            kit.box(h - 0.07, 0.15, CLOCK_Z - 0.07, h + 0.55, 0.25, CLOCK_Z + 0.07, DOME)
    with kit.frame(y=TY, turn=22.5):
        kit.lathe(SKIRT, DOME, segments=8, smooth=False)
    finial(0.0, TY, 70.8, 1.3, 0.6, 3.8, 0.55)


# A gilt bell of radius r, a ball, and an Orthodox cross `height` tall standing on (x, y, z).
def finial(x, y, z, r, ball, height, t):
    kit.lathe([(r, z - 0.1), (0.96 * r, z + 0.35 * r), (0.7 * r, z + 0.7 * r), (0.3 * r, z + 0.95 * r), (0.2 * r, z + 1.1 * r), (0.0, z + 1.15 * r)], GOLD, x, y, segments=16)
    centre = z + 1.1 * r + ball * 0.9
    kit.blob(ball, ball, GOLD, x=x, y=y, z=centre, segments=12, steps=6)
    cross(x, y, centre + ball * 0.9, height, t)


def cross(x, y, z, h, t):
    kit.box(x - t / 2, y - t / 2, z, x + t / 2, y + t / 2, z + h, GOLD)
    kit.box(x - 0.26 * h, y - t / 2, z + 0.66 * h - t / 2, x + 0.26 * h, y + t / 2, z + 0.66 * h + t / 2, GOLD)
    kit.box(x - 0.14 * h, y - t / 2, z + 0.86 * h - t / 2, x + 0.14 * h, y + t / 2, z + 0.86 * h + t / 2, GOLD)
    kit.bar((x - 0.17 * h, y, z + 0.36 * h), (x + 0.17 * h, y, z + 0.26 * h), t / 2, GOLD)


# A tall dome: a lip at z, then a half ellipse of radius r rising `rise`; returns the ellipse's points.
def dome(x, y, z, r, rise, ribs, steps=16):
    shell = [(r * math.cos(math.pi / 2 * i / steps), z + 0.35 + rise * math.sin(math.pi / 2 * i / steps)) for i in range(steps + 1)]
    kit.lathe([(r + 0.3, z), (r + 0.3, z + 0.3)] + shell, DOME, x, y, segments=48)
    kit.ribs(shell[:-2], ribs, 0.28, 0.1, DOME, x, y)
    return shell[-1][1]


# A round drum at (x, y) from z0 to z1: `count` arched windows between as many columns, its entablature and cornice.
def drum(x, y, z0, z1, r, count, window, col_r):
    width, sill, head = window
    kit.openings(kit.Arc(r, x=x, y=y), count, z0, z1, width, sill, head, WALL, GLASS, depth=0.5, back=0.8, arch=True)
    kit.colonnade(kit.Arc(r, x=x, y=y), count, z0, z1 - z0, col_r, TRIM, offset=col_r + 0.1, segments=10)
    kit.cylinder(r + 0.75, z1, z1 + 0.8, TRIM, x, y, segments=48)
    kit.cylinder(r + 1.05, z1 + 0.8, z1 + 1.5, TRIM, x, y, segments=48)


def main_dome():
    x, y = 0.0, CY
    kit.cylinder(6.9, EAVES, 18.3, WALL, x, y, segments=48)
    kit.cylinder(7.15, 18.3, 18.9, TRIM, x, y, segments=48)
    drum(x, y, 18.9, 25.0, 6.1, 16, (1.35, 20.0, 23.9), 0.36)
    top = dome(x, y, 26.5, 6.2, 8.35, 16)
    finial(x, y, top, 1.45, 0.55, 2.7, 0.45)


def small_dome():
    x, y = SMALL
    kit.box(x - 4.4, y - 4.4, EAVES, x + 4.4, y + 4.4, 15.1, WALL)
    kit.box(x - 4.7, y - 4.7, 15.1, x + 4.7, y + 4.7, 15.6, TRIM, top=ROOF)
    drum(x, y, 15.6, 20.3, 4.0, 8, (1.0, 16.5, 19.4), 0.3)
    top = dome(x, y, 21.8, 4.35, 5.3, 12)
    finial(x, y, top, 0.9, 0.35, 2.2, 0.36)


def turrets():
    for x, y in TURRETS:
        poly = kit.trace(kit.Polygon(0.95, 8, start=22.5, x=x, y=y))
        kit.prism(poly, EAVES, 15.3, TRIM)
        kit.prism(kit.offset(poly, 0.15), 15.3, 15.6, TRIM)
        kit.needle(x, y, 15.6, 17.6, 1.1, DOME, sides=8)


kit.carve(body, cuts)
dress()
balustrades()
gables()
tower()
main_dome()
both(small_dome)
both(turrets)

kit.finish("transfiguration_cathedral")
