import math

import kit

WALL, WALL_SHADE, PLASTER, STONE, LEAD, VOID, GILT = "brick_red", "brick_red_shade", "salmon", "travertine", "lead", "void", "gilt"

NAOS = [(-14.6, -9.3), (13.7, -10.3), (12.9, 17.7), (-13.6, 18.3)]
NARTHEX = [(-12.4, -17.2), (11.6, -17.2), (11.6, -9.0), (-12.4, -9.0)]
WALL_TOP, CORNICE, EAVES = 12.0, 12.4, 0.3
GABLE = 2.6

CX, CY = -0.4, 4.1
OCTAGON, BUTTRESS, BUTTRESS_TOP = 9.6, 1.0, 16.8
ROOF_TOP, DRUM_TOP = 13.9, 18.4
DOME_R, DOME_RISE, ALEM = 9.1, 2.6, 2.6
LOBES = 16

APSE_C, APSE_R = (-0.45, 18.0), 5.9
BEMA_RISE = 1.8

PORTICO_X, PORTICO_Y = (-12.6, 9.3), (-21.8, -17.2)
PORTICO_BAYS, COLUMN_R = 5, 0.34
IMPOST, CROWN, PORTICO_TOP, ARCADE = 5.0, 7.7, 9.0, 0.9
CENTRE_TOP = 10.2

MINARET = (14.4, -17.8)
MINARET_FOOT, MINARET_FOOT_TOP = 1.45, 7.5
MINARET_SHAFT = (1.0, 0.88)
MINARET_BALCONY = (18.6, 1.65)
MINARET_CONE = (22.2, 27.2)


def octagon(apothem):
    return kit.Polygon(apothem / math.cos(math.pi / 8), 8, start=22.5, x=CX, y=CY)


def apse():
    return [(APSE_C[0] + APSE_R * math.cos(math.radians(a)), APSE_C[1] + APSE_R * math.sin(math.radians(a))) for a in (0.0, 60.0, 120.0, 180.0)]


# Where a ray from the dome's centre along `bearing` first leaves the plan polygon `points`.
def reach(points, bearing):
    d = (math.sin(math.radians(bearing)), math.cos(math.radians(bearing)))
    best = math.inf
    for a, b in zip(points, points[1:] + points[:1]):
        ex, ey = b[0] - a[0], b[1] - a[1]
        den = d[0] * ey - d[1] * ex
        if abs(den) < 1e-9:
            continue
        t = ((a[0] - CX) * ey - (a[1] - CY) * ex) / den
        s = ((a[0] - CX) * d[1] - (a[1] - CY) * d[0]) / den
        if t > 0 and -1e-6 <= s <= 1 + 1e-6:
            best = min(best, t)
    return (CX + best * d[0], CY + best * d[1])


# A low umbrella dome on (x, y) from z: `lobes` segments between ribs, the odd ones bowed out `bulge` of the radius, the even ones flat.
def melon(x, y, z, r, rise, colour, lobes=LOBES, bulge=0.045, rings=10, per=4):
    radius = (r * r + rise * rise) / (2 * rise)
    centre = z + rise - radius
    start = math.asin(r / radius)
    plan = []
    for k in range(lobes):
        a0, a1 = 2 * math.pi * k / lobes, 2 * math.pi * (k + 1) / lobes
        p0, p1 = (math.cos(a0), math.sin(a0)), (math.cos(a1), math.sin(a1))
        for j in range(per):
            f = j / per
            out = 1.0 + (bulge * math.sin(math.pi * f) if k % 2 else 0.0)
            plan.append(((p0[0] + (p1[0] - p0[0]) * f) * out, (p0[1] + (p1[1] - p0[1]) * f) * out))
    rows = []
    for i in range(rings + 1):
        t = start * (1 - i / rings)
        rr, zz = max(radius * math.sin(t), 0.2), centre + radius * math.cos(t)
        rows.append((zz, [(x + rr * px, y + rr * py) for px, py in plan]))
    kit.loft(rows, colour, cap=colour)


def shell():
    kit.prism(NAOS, 0.0, WALL_TOP, WALL)
    kit.prism(NARTHEX, 0.0, WALL_TOP, WALL)
    kit.prism(apse(), 0.0, WALL_TOP, WALL)


def windows(a, b, rows, us=None, count=0):
    with kit.side(a, b) as length:
        for u in us or [length * (i + 0.5) / count for i in range(count)]:
            for sill, width, head in rows:
                kit.hole(kit.opening(width, sill, head - width / 2, head, u=u), 0.6, WALL_SHADE, VOID)


def shell_cuts():
    side = ((1.0, 1.3, 3.4), (4.8, 1.5, 7.6))
    nw, sw, se, ne = NAOS
    windows(nw, ne, side, count=4)
    windows(se, sw, side, count=4)
    windows(ne, (APSE_C[0] - APSE_R, 18.1), side, count=1)
    windows((APSE_C[0] + APSE_R, 17.8), se, side, count=1)
    points = apse()
    for a, b in zip(points[::-1], points[-2::-1]):
        windows(a, b, ((1.0, 1.6, 3.8), (4.8, 1.8, 8.2)), count=1)
    north_w, south_w, south_e, north_e = NARTHEX
    windows(north_w, north_e, ((5.6, 1.4, 7.6),), count=1)
    windows(south_e, south_w, ((5.6, 1.4, 7.6),), count=1)
    with kit.side(north_w, north_e) as length:
        kit.hole(kit.opening(1.7, -0.5, 3.4, 3.4, u=length / 2), 0.5, STONE, VOID)
    windows(south_w, north_w, ((9.6, 1.4, 11.4),), us=[2.6, 7.6, 16.4, 21.4])


def cornices():
    for plan in (NAOS, NARTHEX, apse()):
        kit.prism(kit.offset(plan, EAVES), WALL_TOP, CORNICE, WALL, cap=LEAD)


def roofs():
    eave = kit.offset(NAOS, EAVES)
    low = [p for a, b in zip(eave, eave[1:] + eave[:1]) for p in (a, ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2))]
    core = kit.trace(octagon(OCTAGON - 0.15))
    high = [reach(core, math.degrees(math.atan2(x - CX, y - CY))) for x, y in low]
    kit.loft([(CORNICE, low), (ROOF_TOP, high)], LEAD, cap=LEAD)
    x0, x1 = APSE_C[0] - APSE_R * 0.86, APSE_C[0] + APSE_R * 0.86
    kit.vault(x0, x1, CY + OCTAGON - 0.5, APSE_C[1], CORNICE, BEMA_RISE, LEAD)
    kit.hood(x0, x1, APSE_C[1], CORNICE, BEMA_RISE, APSE_R * 0.84, LEAD)
    (x0, y0), (x1, y1) = NARTHEX[0], NARTHEX[2]
    eave0, eave1 = y0 - EAVES, y1 + EAVES
    kit.prism([(eave0, CORNICE), (eave1, CORNICE), ((y0 + y1) / 2, CORNICE + GABLE)], x0, x1, WALL, axis="x", edges=[WALL, LEAD, LEAD])


def drum_body():
    kit.prism(kit.trace(octagon(OCTAGON)), CORNICE, DRUM_TOP, PLASTER)


def drum_cuts():
    points = kit.trace(octagon(OCTAGON))
    for a, b in zip(points, points[1:] + points[:1]):
        with kit.side(a, b) as length:
            kit.hole(kit.opening(1.4, ROOF_TOP + 0.4, 16.9, 17.6, u=length / 2), 0.5, PLASTER, VOID)


def drum_trim():
    points = kit.trace(octagon(OCTAGON))
    for a, b in zip(points, points[1:] + points[:1]):
        with kit.side(a, b) as length:
            for u in (0.0, length):
                kit.box(u - 0.9, -0.05, CORNICE, u + 0.9, BUTTRESS, BUTTRESS_TOP, PLASTER, top=LEAD)
    kit.prism(kit.trace(octagon(OCTAGON + 0.35)), DRUM_TOP, DRUM_TOP + 0.4, PLASTER, cap=PLASTER)
    melon(CX, CY, DRUM_TOP + 0.4, DOME_R, DOME_RISE, LEAD)
    kit.alem(CX, CY, DRUM_TOP + 0.3 + DOME_RISE, ALEM)


def portico_body():
    x0, x1 = PORTICO_X
    y0, y1 = PORTICO_Y
    kit.box(x0, y0, 0.0, x1, y1 + 0.3, PORTICO_TOP, STONE)


def portico_cuts():
    x0, x1 = PORTICO_X
    y0, y1 = PORTICO_Y
    depth = y1 - y0 - 0.3
    with kit.side((x1, y0), (x0, y0)) as length:
        bay = length / PORTICO_BAYS
        kit.hole([(0.45, -0.5), (length - 0.45, -0.5), (length - 0.45, IMPOST), (0.45, IMPOST)], depth, STONE, STONE)
        for i in range(PORTICO_BAYS):
            kit.hole(kit.opening(bay - 0.75, IMPOST - 0.2, IMPOST, CROWN, u=bay * (i + 0.5)), ARCADE, STONE, VOID)
    for a, b in (((x0, y0), (x0, y1)), ((x1, y1), (x1, y0))):
        with kit.side(a, b) as length:
            kit.hole([(0.45, -0.5), (length - 0.3, -0.5), (length - 0.3, IMPOST), (0.45, IMPOST)], ARCADE + 0.2, STONE, STONE)
            kit.hole(kit.opening(length - 0.9, IMPOST - 0.2, IMPOST, CROWN, u=(length + 0.15) / 2), ARCADE, STONE, VOID)


def portico_top():
    x0, x1 = PORTICO_X
    y0, y1 = PORTICO_Y
    bay = (x1 - x0) / PORTICO_BAYS
    kit.box(x0 - 0.2, y0 - 0.2, PORTICO_TOP, x1 + 0.2, y1, PORTICO_TOP + 0.35, STONE, top=LEAD)
    for i in range(PORTICO_BAYS + 1):
        kit.column(x1 - bay * i, y0 + 0.45, 0.0, IMPOST, COLUMN_R, STONE, segments=10)
    ym = (y0 + y1) / 2
    for i in range(PORTICO_BAYS):
        x = x0 + bay * (i + 0.5)
        if i == PORTICO_BAYS // 2:
            kit.box(x - bay / 2 + 0.1, y0, PORTICO_TOP + 0.3, x + bay / 2 - 0.1, y1, CENTRE_TOP, STONE, top=LEAD)
            kit.domed(x, ym, CENTRE_TOP, 1.85, 1.5, 0.4, STONE, LEAD, finial=1.0, segments=24)
        else:
            kit.domed(x, ym, PORTICO_TOP + 0.3, 1.75, 1.35, 0.5, STONE, LEAD, finial=0.9, segments=24)


kit.carve(shell, shell_cuts)
cornices()
roofs()
kit.carve(drum_body, drum_cuts)
drum_trim()
kit.carve(portico_body, portico_cuts)
portico_top()
kit.minaret(*MINARET, STONE, LEAD, (MINARET_FOOT, MINARET_FOOT_TOP), MINARET_SHAFT, (MINARET_BALCONY,), MINARET_CONE, finial=1.0, sides=16)
foot = kit.Polygon((MINARET_FOOT + 0.05) / math.cos(math.pi / 8), 8, start=22.5, x=MINARET[0], y=MINARET[1])
kit.openings(foot, 8, 0.0, MINARET_FOOT_TOP, 0.75, 1.2, 5.6, STONE, STONE, depth=0.2, back=0.3, pointed=1.6)

kit.finish("little_hagia_sophia")
