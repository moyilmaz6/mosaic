import math

import kit

WALL, TRIM, SHADE, GLASS, ROOF, DOME, RIB = "honey", "marble", "honey_shade", "glass", "granite", "lead", "lead_shade"
FIGURE = RIB

# Odesa-Holovna (Leonid Chuprin, 1952) in the frame of turn 7: +y north onto Pryvokzalna Square, the track ends at -y,
# the long wing along the west platform runs south.
AX = -0.9
CENTRAL = (-29.0, 27.2, 25.6, 58.4)
CORNICE, ATTIC, CROWN = 21.9, 25.0, 26.8
EAST = (27.2, 55.6, 27.6, 55.8)
WEST = [(-55.5, -57.8), (-55.5, -45.0), (-53.0, -45.0), (-53.0, 30.6), (-53.8, 30.6), (-53.8, 55.2), (-29.0, 55.2), (-29.0, 25.4), (-35.4, 25.4), (-35.0, -57.8)]
LOW, PARAPET = 12.8, 14.3

PORTICO_Y, COLUMN_R, LANDING = 59.8, 0.8, 1.0
SINGLES, PAIRS = [-4.8, 4.8], [(-16.6, -14.4), (14.4, 16.6)]
ARCHES = [-9.6, 0.0, 9.6]
SIDE_BAYS = [-22.9, 22.9]

DOME_AT = (-0.7, 42.0)
DRUM_R, DRUM_TOP, DOME_R, DOME_RISE, LANTERN_R = 9.8, 30.0, 9.9, 6.4, 1.9

PITCH = 4.0
GROUND = (1.0, 4.6, 2.0, True)
UPPER = (7.2, 10.4, 1.8, False)
ARCADE = (0.0, 5.4, 3.0, True)
PLATFORM = (-35.4, 25.4)
SOUTH_ARCHES = [-21.0, -9.6, 0.0, 9.6, 21.0]
SOUTH_OCULI = [-25.6, -15.3, 15.3, 25.6]
SOUTH_PILASTERS = [-27.6, -23.3, -17.9, -12.7, -4.8, 4.8, 12.7, 17.9, 23.3, 27.6]


def rect(x0, x1, y0, y1):
    return [(x0, y1), (x1, y1), (x1, y0), (x0, y0)]


def edges(points):
    return list(zip(points, points[1:] + points[:1]))


def bays(length, pitch=PITCH, margin=1.5):
    n = max(1, round((length - 2 * margin) / pitch))
    step = (length - 2 * margin) / n
    return [margin + step * (k + 0.5) for k in range(n)]


def shape(row, u):
    sill, head, width, arched = row
    return kit.opening(width, sill, head - width / 2 if arched else head, head, u=u)


def window(u, row, depth=0.5):
    kit.hole(shape(row, u), depth, SHADE, GLASS)


def low_faces():
    out = []
    for a, b in edges(WEST):
        if a[0] == b[0] == -29.0:
            continue
        out.append((a, b))
    x0, x1, y0, y1 = EAST
    out += [((x0, y1), (x1, y1)), ((x1, y1), (x1, y0)), ((x1, y0), (x0, y0))]
    return out


def body():
    kit.prism(WEST, 0.0, LOW, WALL)
    x0, x1, y0, y1 = EAST
    kit.box(x0, y0, 0.0, x1, y1, LOW, WALL)
    x0, x1, y0, y1 = CENTRAL
    kit.box(x0, y0, 0.0, x1, y1, CORNICE, WALL)


def cuts():
    for a, b in low_faces():
        with kit.side(a, b) as length:
            if length < 4.0:
                continue
            for u in bays(length):
                if a == PLATFORM:
                    kit.hole(shape(ARCADE, u), 2.4, SHADE, SHADE)
                else:
                    window(u, GROUND)
                window(u, UPPER)
    x0, x1, y0, y1 = CENTRAL
    with kit.side((x0, y1), (x1, y1)):
        mid = AX - x0
        for d in ARCHES:
            kit.hole(kit.opening(7.8, LANDING, 11.8, 15.7, u=mid + d), 2.4, SHADE, GLASS)
        for d in SIDE_BAYS:
            kit.hole(kit.opening(4.2, 6.2, 12.9, 15.0, u=mid + d), 0.6, SHADE, GLASS)
            kit.hole(kit.opening(2.6, LANDING, 4.6, 4.6, u=mid + d), 0.6, SHADE, GLASS)
            kit.hole(kit.trace(kit.Polygon(1.1, 16, x=mid + d, y=18.4)), 0.5, SHADE, GLASS)
    with kit.side((x1, y0), (x0, y0)):
        mid = x1 - AX
        for d in SOUTH_ARCHES:
            kit.hole(kit.opening(5.0, 7.0, 13.5, 16.0, u=mid + d), 0.7, SHADE, GLASS)
            kit.hole(kit.opening(3.0, 0.0, 4.4, 4.4, u=mid + d), 0.7, SHADE, GLASS)
        for d in SOUTH_OCULI:
            kit.hole(kit.opening(2.0, 6.0, 11.0, 11.0, u=mid + d), 0.5, SHADE, GLASS)
            kit.hole(kit.trace(kit.Polygon(1.0, 16, x=mid + d, y=14.2)), 0.5, SHADE, GLASS)
            kit.hole(kit.opening(2.2, 0.0, 4.0, 4.0, u=mid + d), 0.5, SHADE, GLASS)


def trims():
    for points in (WEST, rect(*EAST)):
        kit.prism(kit.offset(points, 0.2), 0.0, 0.8, TRIM)
        kit.prism(kit.offset(points, 0.15), 6.0, 6.4, TRIM)
        kit.prism(kit.offset(points, 0.55), LOW - 0.7, LOW, TRIM)
        loop = kit.Loop(kit.offset(points, 0.25))
        kit.openings(loop, max(4, round(loop.length / 2.2)), LOW, PARAPET, 1.4, LOW + 0.35, PARAPET - 0.35, TRIM, SHADE, depth=0.25, back=0.25)
    x0, x1, y0, y1 = CENTRAL
    with kit.side((x1, y0), (x0, y0)):
        for d in SOUTH_PILASTERS:
            u = min(x1 - x0 - 0.7, max(0.7, x1 - AX + d))
            kit.relief(u - 0.7, u + 0.7, LANDING, 17.6, 0.35, WALL)
    with kit.side((x0, y1), (x1, y1)):
        for u in (0.7, x1 - x0 - 0.7, AX - x0 - 18.4, AX - x0 + 18.4):
            kit.relief(u - 0.7, u + 0.7, LANDING, 17.6, 0.35, WALL)
    c = rect(*CENTRAL)
    kit.prism(kit.offset(c, 0.2), 0.0, LANDING, TRIM)
    kit.prism(kit.offset(c, 0.3), 17.6, 20.8, TRIM)
    kit.prism(kit.offset(c, 0.8), 20.8, CORNICE, TRIM)
    kit.prism(kit.offset(c, -0.4), CORNICE, ATTIC - 0.4, WALL, cap=ROOF)
    kit.prism(kit.offset(c, -0.2), ATTIC - 0.4, ATTIC, TRIM, cap=ROOF)


def portico():
    x0, x1, y0, y1 = CENTRAL
    for k in range(5):
        kit.box(AX - 21.0, y1, 0.2 * k, AX + 21.0, y1 + 4.6 - 0.9 * k, 0.2 * (k + 1), TRIM)
    height = 17.6 - LANDING
    for d in SINGLES:
        kit.column(AX + d, PORTICO_Y, LANDING, height, COLUMN_R, TRIM)
    for a, b in PAIRS:
        for d in (a, b):
            kit.column(AX + d, PORTICO_Y, LANDING, height, COLUMN_R, TRIM)
    for lo, hi in [(d, d) for d in SINGLES] + PAIRS:
        kit.box(AX + lo - 1.3, y1, 17.6, AX + hi + 1.3, PORTICO_Y + 1.2, 20.8, TRIM)
        kit.box(AX + lo - 1.7, y1, 20.8, AX + hi + 1.7, PORTICO_Y + 1.6, CORNICE, TRIM)
    kit.box(AX - 17.9, y1 - 3.0, CORNICE, AX + 17.9, y1 + 0.3, CROWN, WALL, top=ROOF)
    kit.box(AX - 18.1, y1 - 3.2, CROWN - 0.4, AX + 18.1, y1 + 0.5, CROWN, TRIM)
    for a, b in PAIRS:
        kit.box(AX + a - 1.5, y1 - 2.4, CROWN, AX + b + 1.5, y1 + 0.3, CROWN + 1.4, TRIM)


# Inside each portico arch: the transom with its balustrade between the doors below and the glazed lunette above.
def transoms():
    x0, x1, y0, y1 = CENTRAL
    for d in ARCHES:
        x = AX + d
        kit.box(x - 3.9, y1 - 2.45, 5.6, x + 3.9, y1 - 1.6, 6.3, TRIM)
        kit.box(x - 3.9, y1 - 2.45, 6.3, x + 3.9, y1 - 1.9, 7.3, SHADE)
        for k in (-1, 1):
            kit.box(x + k * 1.35 - 0.25, y1 - 2.45, LANDING, x + k * 1.35 + 0.25, y1 - 2.0, 11.8, TRIM)


# The group over the entrance: the woman raising the wreath, a sailor, a worker, a child with a bugle; two figures on the inner ressauts.
def sculpture():
    x0, x1, y0, y1 = CENTRAL
    yc = y1 - 1.6
    kit.box(AX - 3.8, yc - 1.9, CROWN, AX + 3.8, yc + 1.9, CROWN + 1.6, TRIM)
    z = CROWN + 1.6
    kit.statue(AX, yc, z, 6.2, FIGURE, squash=0.75, width=1.5)
    kit.bar((AX - 0.35, yc, z + 5.0), (AX - 0.7, yc + 0.1, z + 7.6), 0.24, FIGURE)
    kit.ring(0.35, 0.75, z + 7.6, z + 8.0, FIGURE, AX - 0.7, yc + 0.1, segments=10)
    for dx, h in ((-2.5, 4.9), (2.5, 4.9), (-1.3, 3.2)):
        kit.statue(AX + dx, yc + (0.4 if h < 4 else 0.0), z, h, FIGURE, squash=0.75, width=1.25)
    kit.bar((AX - 2.9, yc, z + 3.3), (AX - 3.3, yc + 0.3, z + 0.3), 0.22, FIGURE)
    kit.bar((AX + 2.9, yc, z + 3.3), (AX + 3.2, yc + 0.3, z + 0.4), 0.22, FIGURE)
    for d in SINGLES:
        kit.statue(AX + d, PORTICO_Y + 0.2, CORNICE, 3.9, FIGURE, squash=0.8)
    for a, b in PAIRS:
        trophy(AX + (a + b) / 2, y1 - 1.0, CROWN + 1.4)


# Arms and banners heaped on a pedestal: a cuirass on a drum, shields to either side, spears and furled flags fanning out.
def trophy(x, y, z):
    kit.box(x - 1.6, y - 0.8, z, x + 1.6, y + 0.8, z + 0.9, FIGURE)
    kit.cylinder(0.75, z + 0.9, z + 2.6, FIGURE, x, y, segments=8, top=0.55)
    kit.blob(0.5, 0.5, FIGURE, x, y, z + 3.0, segments=8, steps=3)
    for s in (-1, 1):
        kit.cylinder(0.9, z + 0.9, z + 1.2, FIGURE, x + s * 1.3, y + 0.2, segments=10, top=0.3)
        for k, lean in enumerate((0.6, 1.4, 2.2)):
            kit.bar((x + s * 0.3, y, z + 0.9), (x + s * (0.6 + lean), y - 0.2, z + 3.6 - 0.4 * k), 0.16, FIGURE, sides=4)
        kit.needle(x + s * 1.1, y - 0.1, z + 2.6, z + 4.4, 0.35, FIGURE, sides=4)


def dome_profile():
    radius = (DOME_R**2 + DOME_RISE**2) / (2 * DOME_RISE)
    centre = DRUM_TOP + 0.6 + DOME_RISE - radius
    start, end = math.asin(DOME_R / radius), math.asin(LANTERN_R / radius)
    return [(radius * math.sin(t), centre + radius * math.cos(t)) for t in (start + (end - start) * i / 12 for i in range(13))]


def dome():
    x, y = DOME_AT
    kit.openings(kit.Arc(DRUM_R, x=x, y=y), 16, ATTIC - 0.5, DRUM_TOP, 1.7, ATTIC + 0.6, DRUM_TOP - 1.0, WALL, GLASS, depth=0.4, back=0.3, arch=True)
    kit.colonnade(kit.Arc(DRUM_R + 0.1, x=x, y=y), 16, ATTIC - 0.5, DRUM_TOP - ATTIC + 0.5, 0.32, TRIM, base=False, capital=False, square=True)
    kit.ring(DRUM_R - 0.8, DRUM_R + 0.6, DRUM_TOP, DRUM_TOP + 0.6, TRIM, x, y)
    profile = dome_profile()
    top = profile[-1][1]
    kit.lathe(profile + [(0.0, top)], DOME, x, y, segments=48)
    kit.ribs(profile[:-1], 24, 0.3, 0.18, RIB, x, y)
    kit.ring(1.6, 2.4, top, top + 0.4, DOME, x, y, segments=24)
    kit.openings(kit.Arc(LANTERN_R, x=x, y=y), 10, top + 0.4, top + 2.0, 0.5, top + 0.7, top + 1.7, DOME, GLASS, depth=0.3, back=1.0, arch=True, segments=4)
    kit.ring(1.6, 2.3, top + 2.0, top + 2.4, DOME, x, y, segments=24)
    kit.cap(1.9, top + 2.4, 1.0, DOME, x, y, segments=24, steps=4)
    kit.needle(x, y, top + 3.2, top + 11.0, 0.4, DOME)


def roofs():
    kit.hip(-52.6, -35.8, -44.6, 30.0, LOW, 3.2, ROOF)
    kit.prism(kit.offset(WEST, -0.3), LOW, LOW + 0.2, ROOF)
    x0, x1, y0, y1 = EAST
    kit.box(x0 + 0.3, y0 + 0.3, LOW, x1 - 0.3, y1 - 0.3, LOW + 0.2, ROOF)


kit.carve(body, cuts)
trims()
portico()
transoms()
sculpture()
dome()
roofs()

kit.finish("odesa_station")
