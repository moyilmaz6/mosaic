import math

import kit

WALL, SHADE, TRIM, DARK, PALE, GLASS = "ochre", "ochre_shade", "marble", "anthracite", "lead", "glass"

X, Y0, YF = 14.8, -25.6, 22.8
RX, YR = 6.0, 25.3
SY0, SY1, SX = 7.5, 19.5, 15.1
BAND = 1.2

SOCLE, BELT, MEZZ, CORNICE, EAVES = 1.0, 4.5, 8.5, 10.4, 11.4
GROUND_WIN = (1.4, 1.7, 3.8)
FIRST_WIN = (1.5, 5.4, 7.8)
MEZZ_WIN = (1.2, 8.8, 10.0)

GX, GRISE = 7.4, 3.8
COLUMNS, COLUMN_Y = (4.2, 5.8), 26.0
PLATFORM, STEPS_Y = 1.0, 27.6

DOME_Y, DOME_BASE, DOME_R, DOME_Z, DOME_RISE = 16.6, 6.6, 6.3, 13.2, 4.3
LANTERN_R, SPIRE_TOP = 1.7, 22.7

STAGE = (-11.0, -24.6, 11.0, -8.0)
STAGE_TOP, STAGE_RISE = 13.6, 2.0


def band(path, bays, z0, z1, window, arch=False):
    if window and bays:
        width, sill, head = window
        kit.openings(path, bays, z0, z1, width, sill, head, WALL, GLASS, depth=0.6, back=BAND - 0.6, arch=arch, segments=4)
    else:
        kit.wall(path, z0, z1, BAND, WALL)


def storeys(path, bays, ground=GROUND_WIN, first=FIRST_WIN, mezz=MEZZ_WIN):
    kit.wall(path, 0.0, SOCLE, BAND + 0.15, PALE, offset=0.15)
    band(path, bays, SOCLE, BELT, ground)
    kit.wall(path, BELT, BELT + 0.4, BAND + 0.15, TRIM, offset=0.15)
    band(path, bays, BELT + 0.4, MEZZ, first)
    band(path, bays, MEZZ, CORNICE, mezz, arch=True)
    kit.wall(path, CORNICE, CORNICE + 0.4, BAND + 0.3, TRIM, offset=0.3)
    kit.wall(path, CORNICE + 0.4, EAVES, BAND + 0.65, TRIM, offset=0.65)


def frames(a, b, bays):
    with kit.side(a, b) as length:
        for k in range(bays):
            u = length * (k + 0.5) / bays
            kit.surround(kit.opening(FIRST_WIN[0], FIRST_WIN[1], FIRST_WIN[2], FIRST_WIN[2], u=u), 0.25, 0.15, TRIM)
            kit.relief(u - 1.05, u + 1.05, FIRST_WIN[2] + 0.25, FIRST_WIN[2] + 0.6, 0.3, TRIM, bottom=True)
            kit.relief(u - 0.95, u + 0.95, FIRST_WIN[1] - 0.45, FIRST_WIN[1] - 0.25, 0.25, TRIM, bottom=True)
            width, sill, head = MEZZ_WIN
            kit.surround(kit.opening(width, sill, head - width / 2, head, u=u), 0.2, 0.12, TRIM)


def core():
    body = [(-X, Y0), (X, Y0), (X, YF), (-X, YF)]
    kit.prism(kit.offset(body, -(BAND - 0.1)), 0.0, EAVES, WALL, cap=PALE)


def half():
    wing = ((RX, YF), (X, YF))
    storeys(kit.Line(*wing), 1, mezz=None)
    aedicule(*wing)
    storeys(kit.Line((RX, YR), (RX, YF)), 0)
    storeys(kit.Line((X, YF), (X, SY1)), 0)
    rear = ((X, SY0), (X, Y0))
    storeys(kit.Line(*rear), 8)
    frames(*rear, 8)
    kit.carve(side_body, side_cuts)
    side_dress()
    for x in COLUMNS:
        kit.box(x - 0.6, COLUMN_Y - 0.6, PLATFORM, x + 0.6, COLUMN_Y + 0.6, 2.6, TRIM)
        kit.column(x, COLUMN_Y, 2.6, 7.0, 0.42, TRIM, segments=10)
    kit.box(3.5, YR - 0.2, 9.6, 6.5, 26.7, CORNICE, TRIM)
    kit.box(3.3, YR - 0.2, CORNICE, 7.6, 27.0, EAVES, TRIM)
    lamp(6.9, 29.0)
    kit.box(DOME_BASE - 0.9, DOME_Y + DOME_BASE - 0.9, DOME_Z, DOME_BASE + 0.2, DOME_Y + DOME_BASE + 0.2, DOME_Z + 0.4, DARK)
    griffin(DOME_BASE - 0.35, DOME_Y + DOME_BASE - 0.35, DOME_Z + 0.4)
    dormer()
    kit.box(7.7, 2.2, EAVES, 9.3, 3.8, 14.6, WALL)
    kit.box(7.5, 2.0, 14.6, 9.5, 4.0, 15.0, TRIM)


def aedicule(a, b):
    with kit.side(a, b) as length:
        u = length / 2
        kit.surround(kit.opening(GROUND_WIN[0], GROUND_WIN[1], GROUND_WIN[2], GROUND_WIN[2], u=u), 0.25, 0.15, TRIM)
        kit.surround(kit.opening(1.5, 5.4, 7.8, 7.8, u=u), 0.35, 0.2, TRIM)
        kit.relief(u - 1.3, u + 1.3, 4.9, 5.4, 0.3, TRIM, bottom=True)
        kit.relief(u - 1.25, u + 1.25, 8.15, 8.5, 0.35, TRIM, bottom=True)
        kit.prism(kit.segmental(u - 1.5, u + 1.5, 8.5, 0.6), -0.05, 0.45, TRIM, axis="y")
        for d, r, z in ((-0.55, 0.42, 9.3), (0.55, 0.42, 9.3), (0.0, 0.5, 9.6)):
            kit.blob(r, r * 1.2, TRIM, u + d, 0.25, z, segments=8, steps=4)
        for d in (-2.6, 2.6):
            kit.relief(u + d - 0.5, u + d + 0.5, 8.0, 8.8, 0.15, TRIM)


def side_body():
    kit.box(X - BAND, SY0, 0.0, SX, SY1, EAVES, WALL)
    with kit.side((SX, SY1), (SX, SY0)):
        kit.prism(kit.segmental(1.4, 10.6, EAVES, 2.6), -1.0, 0.0, WALL, axis="y")


def side_cuts():
    with kit.side((SX, SY1), (SX, SY0)):
        kit.hole(kit.opening(1.8, 0.0, 3.0, 3.4, u=6.0), 0.7, WALL, GLASS)
        kit.hole(kit.opening(2.2, 5.6, 8.5, 9.6, u=6.0), 0.8, WALL, GLASS)
        for u in (2.0, 10.0):
            kit.hole(kit.opening(1.5, 0.0, 3.0, 3.0, u=u), 0.6, WALL, GLASS)
            kit.hole(kit.opening(1.4, 5.6, 7.8, 7.8, u=u), 0.6, WALL, GLASS)
            kit.hole(kit.trace(kit.Polygon(0.6, 16, x=u, y=9.4)), 0.5, SHADE, SHADE)


def side_dress():
    face = kit.Line((SX, SY1), (SX, SY0))
    kit.wall(face, 0.0, SOCLE, 0.4, PALE, offset=0.15)
    kit.wall(face, BELT, BELT + 0.4, 0.4, TRIM, offset=0.15)
    kit.wall(face, CORNICE, CORNICE + 0.4, 0.6, TRIM, offset=0.3)
    kit.wall(face, CORNICE + 0.4, EAVES, 0.9, TRIM, offset=0.65)
    with kit.side((SX, SY1), (SX, SY0)):
        kit.surround(kit.opening(2.2, 5.6, 8.5, 9.6, u=6.0), 0.4, 0.25, TRIM)
        kit.relief(4.6, 7.4, 4.9, 5.5, 0.3, TRIM, bottom=True)
        for u in (2.0, 10.0):
            kit.surround(kit.opening(1.4, 5.6, 7.8, 7.8, u=u), 0.3, 0.15, TRIM)
            kit.surround(kit.trace(kit.Polygon(0.6, 16, x=u, y=9.4)), 0.25, 0.2, TRIM)
            kit.blob(0.28, 0.36, TRIM, u, -0.25, 9.55, segments=8, steps=4)
            kit.box(u - 0.35, -0.5, 8.85, u + 0.35, 0.0, 9.15, TRIM)
            kit.relief(u - 0.45, u + 0.45, 9.9, 10.4, 0.3, TRIM)
        outer = kit.segmental(1.0, 11.0, EAVES, 2.9)
        inner = kit.segmental(1.6, 10.4, EAVES, 2.4)
        kit.prism(outer + inner[::-1], -0.3, 0.5, TRIM, axis="y")
        kit.box(0.8, -0.3, EAVES, 11.2, 0.75, EAVES + 0.35, TRIM)
        cartouche(6.0, 12.1, 0.7)


def cartouche(u, z, k):
    shield = [(u - 0.7 * k, z), (u + 0.7 * k, z), (u + 0.8 * k, z + 1.2 * k), (u + 0.4 * k, z + 1.6 * k), (u - 0.4 * k, z + 1.6 * k), (u - 0.8 * k, z + 1.2 * k)]
    kit.prism(shield, -0.05, 0.45, TRIM, axis="y")
    for s in (-1, 1):
        frond = [(u + s * 0.7 * k, z + 0.2 * k), (u + s * 2.0 * k, z + 0.5 * k), (u + s * 2.2 * k, z + 1.4 * k), (u + s * 0.8 * k, z + 1.3 * k)]
        kit.prism(frond, -0.05, 0.3, TRIM, axis="y")


def lamp(x, y):
    kit.box(x - 0.4, y - 0.4, 0.0, x + 0.4, y + 0.4, 1.4, TRIM)
    kit.cylinder(0.2, 1.4, 4.6, TRIM, x, y, segments=8)
    for dx in (-0.45, 0.0, 0.45):
        kit.blob(0.24, 0.24, TRIM, x + dx, y, 4.85 + (0.25 if dx == 0.0 else 0.0), segments=8, steps=3)


def griffin(x, y, z):
    kit.blob(0.45, 0.55, DARK, x, y, z + 0.5, segments=8, steps=4)
    kit.blob(0.25, 0.3, DARK, x, y + 0.3, z + 1.2, segments=8, steps=3)


def dormer():
    with kit.frame(DOME_R - 0.2, DOME_Y, turn=90.0):
        z0 = DOME_Z + 0.6
        kit.box(-0.9, -1.4, z0, 0.9, 0.5, z0 + 1.6, DARK)
        with kit.side((-0.9, 0.5), (0.9, 0.5)) as length:
            window = kit.trace(kit.Polygon(0.5, 12, x=length / 2, y=z0 + 0.8))
            kit.prism(window, -0.1, 0.05, GLASS, axis="y")
            kit.surround(window, 0.22, 0.15, TRIM)
        kit.lathe([(0.95, z0 + 1.6), (0.7, z0 + 2.0), (0.0, z0 + 2.2)], DARK, 0.0, -0.3, segments=12)


def risalit_body():
    kit.box(-RX, YF - BAND, 0.0, RX, YR, EAVES, WALL)
    kit.prism(kit.segmental(-GX + 0.4, GX - 0.4, EAVES, GRISE - 0.5), YR - 1.6, YR, WALL, axis="y")


def risalit_cuts():
    with kit.side((-RX, YR), (RX, YR)) as length:
        for d in (-2.4, 0.0, 2.4):
            u = length / 2 + d
            kit.hole(kit.opening(1.6, PLATFORM, 3.6, 4.0, u=u), 0.8, WALL, GLASS)
            kit.hole(kit.opening(1.6, 4.3, 5.0, 5.3, u=u), 0.5, WALL, GLASS)
        kit.hole(kit.opening(5.2, 7.6, 9.0, 11.6, u=length / 2), 1.0, WALL, GLASS)


def risalit_dress():
    with kit.side((-RX, YR), (RX, YR)) as length:
        kit.surround(kit.opening(5.2, 7.6, 9.0, 11.6, u=length / 2), 0.8, 0.35, TRIM)
        for d in (-2.4, 0.0, 2.4):
            kit.surround(kit.opening(1.6, PLATFORM, 3.6, 4.0, u=length / 2 + d), 0.2, 0.15, TRIM)
    for x in (-0.85, 0.85):
        kit.box(x - 0.12, YR - 0.95, 7.6, x + 0.12, YR - 0.75, 11.4, WALL)
    kit.box(-2.6, YR - 0.95, 9.0, 2.6, YR - 0.75, 9.2, WALL)
    kit.box(-2.9, YR - 0.05, 5.9, 2.9, YR + 0.3, 7.45, TRIM)
    for k in range(7):
        x = -2.4 + 0.8 * k
        kit.statue(x, YR + 0.45, 6.0, 1.3 if k % 3 else 1.45, TRIM, squash=0.6, width=1.2, segments=6)
    kit.box(-3.9, YR, 5.3, 3.9, YR + 3.0, 5.55, DARK)
    kit.box(-3.9, YR + 2.85, 5.0, 3.9, YR + 3.0, 5.55, DARK)
    kit.box(-RX - 0.1, YR - 0.2, 0.0, RX + 0.1, YR + 0.15, SOCLE, PALE)
    gable()
    group(0.0, YR - 0.7, EAVES + GRISE)


def gable():
    outer = kit.segmental(-GX, GX, EAVES, GRISE)
    inner = kit.segmental(-GX + 0.75, GX - 0.75, EAVES, GRISE - 0.6)
    kit.prism(outer + inner[::-1], YR - 1.6, YR + 0.55, TRIM, axis="y")
    for s in (-1, 1):
        x0, x1 = sorted((s * 3.5, s * GX))
        kit.box(x0, YR - 0.2, EAVES, x1, YR + 0.5, EAVES + 0.35, TRIM)
    with kit.side((-GX, YR), (GX, YR)) as length:
        cartouche(length / 2, 12.85, 0.95)
    for k, x in enumerate((-2.7, -1.6, 1.6, 2.7)):
        kit.blob(0.32, 0.3, TRIM, x, YR + 0.2, 12.75 - 0.15 * (k in (0, 3)), segments=6, steps=3)


def group(x, y, z):
    kit.box(x - 1.4, y - 0.8, z - 0.3, x + 1.4, y + 0.8, z + 0.4, TRIM)
    kit.statue(x, y, z + 0.4, 3.4, TRIM, squash=0.7, width=1.35, segments=10)
    kit.bar((x + 0.4, y, z + 3.2), (x + 0.6, y - 0.1, z + 4.5), 0.15, TRIM, sides=6)
    for s in (-1, 1):
        kit.blob(0.5, 0.45, TRIM, x + s * 0.95, y + 0.1, z + 0.85, segments=8, steps=4)
        kit.lathe([(0.36, z + 1.1), (0.32, z + 1.7), (0.22, z + 2.0), (0.0, z + 2.05)], TRIM, x + s * 0.95, y + 0.1, segments=8, squash=0.8)
        kit.blob(0.2, 0.24, TRIM, x + s * 0.95, y + 0.1, z + 2.25, segments=8, steps=3)


def podium():
    kit.box(-7.6, YR, 0.0, 7.6, STEPS_Y, PLATFORM, PALE)
    for k in range(4):
        kit.box(-7.6, STEPS_Y - 0.1, 0.0, 7.6, STEPS_Y + 0.55 * (4 - k), 0.25 * (k + 1), PALE)


def dome():
    y = DOME_Y
    kit.box(-DOME_BASE, y - DOME_BASE, EAVES, DOME_BASE, y + DOME_BASE, DOME_Z - 0.45, WALL)
    kit.box(-DOME_BASE - 0.25, y - DOME_BASE - 0.25, DOME_Z - 0.45, DOME_BASE + 0.25, y + DOME_BASE + 0.25, DOME_Z, TRIM, top=DARK)
    steps = 14
    top = math.acos(LANTERN_R / DOME_R)
    profile = [(DOME_R * math.cos(top * i / steps), DOME_Z + DOME_RISE * math.sin(top * i / steps)) for i in range(steps + 1)]
    kit.lathe([(DOME_BASE, DOME_Z)] + profile + [(0.0, profile[-1][1])], DARK, 0.0, y, segments=48)
    z = profile[-1][1]
    oct = kit.trace(kit.Polygon(LANTERN_R + 0.1, 8, start=22.5, y=y))
    kit.prism(oct, z - 0.2, z + 0.7, DARK)
    kit.prism(kit.trace(kit.Polygon(LANTERN_R + 0.45, 8, start=22.5, y=y)), z + 0.7, z + 1.0, DARK)
    kit.lathe([(1.2, z + 1.0), (0.5, z + 1.4), (0.3, z + 1.8), (0.45, z + 2.1), (0.15, z + 2.5), (0.1, SPIRE_TOP - 0.9), (0.0, SPIRE_TOP - 0.85)], DARK, 0.0, y, segments=10)
    kit.ring(0.22, 0.42, SPIRE_TOP - 0.75, SPIRE_TOP - 0.55, DARK, 0.0, y, segments=10)
    kit.cylinder(0.08, SPIRE_TOP - 0.9, SPIRE_TOP, DARK, 0.0, y, segments=6)


def roofs():
    kit.hip(-X + 0.4, X - 0.4, SY0 + 0.1, YF - 0.3, EAVES, 1.3, DARK)
    kit.hip(-X + 0.4, X - 0.4, Y0 + 0.4, SY0 + 0.1, EAVES, 1.5, PALE)
    x0, y0, x1, y1 = STAGE
    kit.box(x0, y0, EAVES - 0.2, x1, y1, STAGE_TOP, WALL)
    kit.strip([(x0, y1), (x1, y1), (x1, y0), (x0, y0), (x0, y1)], -0.1, 0.35, STAGE_TOP - 0.45, STAGE_TOP, TRIM)
    kit.hip(x0 - 0.2, x1 + 0.2, y0 - 0.2, y1 + 0.2, STAGE_TOP, STAGE_RISE, PALE)
    for s in (-1, 1):
        a, b = ((x1, y1), (x1, y0)) if s > 0 else ((x0, y0), (x0, y1))
        with kit.side(a, b) as length:
            u = length / 2
            rise = 2.6
            kit.prism([(u - 3.4, STAGE_TOP), (u + 3.4, STAGE_TOP), (u, STAGE_TOP + rise)], -1.2, 0.25, WALL, axis="y")
            for s2 in (-1, 1):
                kit.prism([(u + s2 * 3.7, STAGE_TOP - 0.05), (u + s2 * 3.2, STAGE_TOP - 0.05), (u, STAGE_TOP + rise - 0.25), (u, STAGE_TOP + rise + 0.35)], 0.0, 0.5, TRIM, axis="y")
            lunette = [(u + 1.0 * math.cos(math.pi * i / 8), STAGE_TOP + 0.15 + 1.0 * math.sin(math.pi * i / 8)) for i in range(9)]
            kit.prism(lunette, 0.2, 0.32, GLASS, axis="y")
            kit.surround(lunette, 0.2, 0.42, TRIM, back=0.2)


core()
half()
with kit.frame(mirror=True):
    half()
storeys(kit.Line((X, Y0), (-X, Y0)), 7)
frames((X, Y0), (-X, Y0), 7)
kit.carve(risalit_body, risalit_cuts)
risalit_dress()
podium()
dome()
roofs()

kit.finish("chernivtsi_theatre")
