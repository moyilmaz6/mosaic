import math

import kit

WALL, RECESS, STONE, ROOF, GLASS, LEAD, DARK = "brick_red", "brick_red_shade", "travertine", "terracotta", "glass", "lead", "lead_shade"

AXIS = -0.5

FRONT = 39.6
SCREEN = 1.4
HALF = 16.0
EAVES = 12.5
APEX = 23.0
NAVE = 5.5
CLERESTORY = 15.0
NAVE_EAVES = 18.2
RIDGE = 22.0
BAYS = 7

CUBE_Y = -14.6
CUBE = 13.25
CUBE_TOP = 24.0
NAVE_BACK = CUBE_Y + CUBE

APSE_R, APSE_X, APSE_TOP = 8.0, 9.0, 17.5
CHOIR, CHOIR_BACK, CHOIR_TOP = 8.0, -33.0, 23.0
END_R, END_TOP = 7.2, 18.0

SIDES = 16
LOWER_R, LOWER_TOP = 13.0, 29.0
DRUM_R, LEDGE, FRIEZE, LOGGIA, CORNICE = 11.6, 29.8, 31.8, 35.4, 36.1
CONE_R, CONE_TOP = 3.3, 39.6
LANTERN_BASE, LANTERN_R, LANTERN_TOP = 41.0, 1.9, 44.2

STRIPS = (16.0, 10.5, 5.0)
STRIP = 0.9
PROUD = 0.35


def gable_z(x):
    return EAVES + (HALF - abs(x)) * (APEX - EAVES) / HALF


def arched(width, sill, head, segments=8):
    w = width / 2
    spring = head - w
    return [(-w, sill), (w, sill)] + [(w * math.cos(math.pi * i / segments), spring + w * math.sin(math.pi * i / segments)) for i in range(segments + 1)]


def circle(r, z, segments=24):
    return [(r * math.cos(2 * math.pi * i / segments), z + r * math.sin(2 * math.pi * i / segments)) for i in range(segments)]


# In a frame whose wall face is y = 0 with the outside toward +y: an opening `depth` deep, its reveals `side`, its back `back`.
def hole(points, depth, side=RECESS, back=GLASS, u=0.0):
    kit.prism([(p + u, q) for p, q in points], -depth, 0.8, side, axis="y", base=back)


# A band in the wall plane between two (u, z) polylines walked the same way, from y0 to y1; its rims smooth, its ends capped unless closed.
def strip(inner, outer, y0, y1, colour, closed=False, rims=None):
    n = len(inner)
    with kit.welded():
        for i in range(n) if closed else range(n - 1):
            j = (i + 1) % n
            quad = [inner[i], outer[i], outer[j], inner[j]]
            kit.face([(p, y1, q) for p, q in quad], (0, 1, 0), colour)
            kit.face([(p, y0, q) for p, q in quad], (0, -1, 0), colour)
            for (a, b), (c, d), rim in (((outer[i], outer[j]), (inner[i], inner[j]), (rims or (colour, colour))[0]), ((inner[i], inner[j]), (outer[i], outer[j]), (rims or (colour, colour))[1])):
                away = ((a[0] + b[0] - c[0] - d[0]) / 2, 0.0, (a[1] + b[1] - c[1] - d[1]) / 2)
                kit.face([(a[0], y0, a[1]), (b[0], y0, b[1]), (b[0], y1, b[1]), (a[0], y1, a[1])], away, rim, smooth=True)
        if not closed:
            for k, m in ((0, 1), (n - 1, n - 2)):
                away = (inner[k][0] - inner[m][0], 0.0, inner[k][1] - inner[m][1])
                kit.face([(inner[k][0], y0, inner[k][1]), (outer[k][0], y0, outer[k][1]), (outer[k][0], y1, outer[k][1]), (inner[k][0], y1, inner[k][1])], away, colour)


def arc(u, z, r, a0, a1, segments):
    return [(u + r * math.cos(a0 + (a1 - a0) * i / segments), z + r * math.sin(a0 + (a1 - a0) * i / segments)) for i in range(segments + 1)]


# A flat stone ring in the wall plane round (u, z), `proud` in front of it.
def ring(u, z, r0, r1, proud, colour=STONE, segments=16):
    full = 2 * math.pi * (segments - 1) / segments
    strip(arc(u, z, r0, 0.0, full, segments - 1), arc(u, z, r1, 0.0, full, segments - 1), -0.05, proud, colour, closed=True)


# A stone band round an opening (arched, or square-headed with arch=False): jambs, sill and head, `band` wide, `proud` in front of the wall.
def surround(u, width, sill, head, band, proud, colour=STONE, segments=8, arch=True, back=-0.05):
    w = width / 2
    spring = head - w if arch else head
    for s in (-1, 1):
        kit.box(u + s * w - (band if s < 0 else 0.0), back, sill - band, u + s * w + (band if s > 0 else 0.0), proud, spring, colour)
    kit.box(u - w - band, back, sill - band, u + w + band, proud, sill, colour)
    if not arch:
        kit.box(u - w - band, back, head, u + w + band, proud, head + band, colour)
        kit.prism([(u - w - band - 0.15, head + band), (u + w + band + 0.15, head + band), (u, head + band + 0.55)], back, proud + 0.05, colour, axis="y")
        return
    strip(arc(u, spring, w, 0.0, math.pi, segments), arc(u, spring, w + band, 0.0, math.pi, segments), back, proud, colour)


def pinnacle(x, y, z, size=0.9, height=2.6):
    kit.box(x - size / 2, y - size / 2, z, x + size / 2, y + size / 2, z + 0.9, STONE)
    kit.lathe([(size * 0.45, z + 0.9), (size * 0.12, z + height - 0.3), (0.0, z + height)], STONE, x=x, y=y, segments=8)


SECTION = [(-HALF, 0.0), (HALF, 0.0), (HALF, EAVES), (NAVE, CLERESTORY), (NAVE, NAVE_EAVES), (0.0, RIDGE), (-NAVE, NAVE_EAVES), (-NAVE, CLERESTORY), (-HALF, EAVES)]
SECTION_EDGES = [WALL, WALL, ROOF, STONE, ROOF, ROOF, STONE, ROOF, WALL]
PAIR = 1.3
BUTTRESS = 1.0


def bay_centres():
    length = FRONT - SCREEN - NAVE_BACK
    return [NAVE_BACK + length * (k + 0.5) / BAYS for k in range(BAYS)]


def church():
    kit.prism(SECTION, NAVE_BACK, FRONT - SCREEN + 0.1, WALL, axis="y", edges=SECTION_EDGES)
    kit.prism([(-HALF, 0.0), (HALF, 0.0), (HALF, EAVES), (0.0, APEX), (-HALF, EAVES)], FRONT - SCREEN, FRONT, WALL, axis="y")


def church_cuts():
    with kit.frame(0.0, FRONT):
        hole([(-1.4, -0.5), (1.4, -0.5), (1.4, 5.2), (-1.4, 5.2)], 0.9, back=GLASS)
        hole(circle(2.05, 12.9), 0.35, back=RECESS)
        hole(circle(1.3, 12.9), 1.2)
        hole(circle(0.65, 19.3), 0.9)
        for s in (-1, 1):
            hole(arched(2.1, 3.3, 9.2), 0.9, u=s * 7.75)
            hole(circle(0.85, 15.4), 0.8, u=s * 7.75)
            hole(arched(1.7, 3.1, 8.2), 0.9, u=s * 13.25)
            hole(circle(0.7, 11.2), 0.8, u=s * 13.25)
    for y in bay_centres():
        with kit.frame(-HALF, y, turn=270.0):
            for s in (-1, 1):
                hole(arched(1.3, 3.0, 8.6), 0.9, u=s * PAIR)
            hole(circle(0.6, 10.1), 0.8)
        for s in (-1, 1):
            with kit.frame(s * NAVE, y, turn=90.0 * s):
                hole(circle(0.55, (CLERESTORY + NAVE_EAVES) / 2), 0.7)


def facade_trim():
    with kit.frame(0.0, FRONT):
        for x in STRIPS:
            for s in (-1, 1):
                u = s * (x - STRIP / 2)
                top = gable_z(abs(u) + STRIP / 2)
                kit.box(u - STRIP / 2, -0.05, 0.0, u + STRIP / 2, PROUD, top, WALL)
        for s in (-1, 1):
            kit.prism([(0.0, APEX + 0.4), (s * (HALF + 0.3), EAVES - 0.25), (s * (HALF + 0.3), EAVES - 1.0), (0.0, APEX - 0.4)], -SCREEN - 0.3, 0.45, STONE, axis="y")
        ring(0.0, 12.9, 2.05, 2.45, 0.2, segments=24)
        ring(0.0, 19.3, 0.65, 1.25, 0.2)
        for s in (-1, 1):
            surround(s * 7.75, 2.1, 3.3, 9.2, 0.3, 0.18)
            ring(s * 7.75, 15.4, 0.85, 1.15, 0.18)
            surround(s * 13.25, 1.7, 3.1, 8.2, 0.3, 0.18)
            ring(s * 13.25, 11.2, 0.7, 0.95, 0.18)
        porch()
    for x in STRIPS:
        for s in (-1, 1):
            u = s * (x - STRIP / 2)
            pinnacle(u, FRONT - 0.3, gable_z(abs(u)) + 0.2)
    pinnacle(0.0, FRONT - 0.5, APEX + 0.3, 1.1, 3.6)


def porch():
    w, deep = 2.8, 2.0
    for s in (-1, 1):
        kit.box(s * w - 0.55, 0.0, 0.0, s * w + 0.55, 0.5, 6.0, STONE)
        kit.column(s * (w - 0.1), deep - 0.4, 0.0, 6.0, 0.32, STONE, segments=10)
    kit.box(-w - 0.6, -0.05, 6.0, w + 0.6, deep, 6.9, STONE)
    r0, r1, spring, segments = 2.1, 2.8, 6.9, 12
    strip(arc(0.0, spring, r0, 0.0, math.pi, segments), arc(0.0, spring, r1, 0.0, math.pi, segments), -0.05, deep, STONE, rims=(DARK, STONE))
    kit.prism(arc(0.0, spring, r0, 0.0, math.pi, segments), -0.05, 0.4, RECESS, axis="y")


def flank_trim():
    centres = bay_centres()
    edges = [NAVE_BACK] + [(a + b) / 2 for a, b in zip(centres, centres[1:])] + [FRONT - SCREEN]
    for y in edges[1:-1]:
        kit.box(-HALF - 0.5, y - BUTTRESS / 2, 0.0, -HALF + 0.05, y + BUTTRESS / 2, EAVES - 0.6, WALL)
    kit.box(-HALF - 0.6, NAVE_BACK, EAVES - 0.6, -HALF + 0.05, FRONT - SCREEN, EAVES, STONE)
    for y in centres:
        with kit.frame(-HALF, y, turn=270.0):
            for s in (-1, 1):
                surround(s * PAIR, 1.3, 3.0, 8.6, 0.25, 0.16)
            ring(0.0, 10.1, 0.6, 1.15, 0.18)
        for s in (-1, 1):
            with kit.frame(s * NAVE, y, turn=90.0 * s):
                ring(0.0, (CLERESTORY + NAVE_EAVES) / 2, 0.55, 0.8, 0.14, WALL)


CUBE_FACES = [(0.0, CUBE_Y + CUBE, 0.0), (CUBE, CUBE_Y, 90.0), (0.0, CUBE_Y - CUBE, 180.0), (-CUBE, CUBE_Y, 270.0)]
PANELS = (-8.6, -2.9, 2.9, 8.6)
PANEL, PANEL_LOW, PANEL_HIGH = 3.6, 19.6, 22.8
PIER = 5.75
CORNER_U = 9.8
EAVE = 0.5
CHOIR_MID = (CUBE_Y - CUBE + CHOIR_BACK) / 2
CHOIR_PANELS = (-5.4, -1.8, 1.8, 5.4)
TURRET = (6.1, -26.4)


def panel(u, low, high, width, oculus):
    hole([(u - width / 2, low), (u + width / 2, low), (u + width / 2, high), (u - width / 2, high)], 0.3, side=STONE, back=STONE)
    hole(circle(oculus, (low + high) / 2, 16), 0.9, u=u)


def tribune():
    kit.box(-CUBE, CUBE_Y - CUBE, 0.0, CUBE, CUBE_Y + CUBE, CUBE_TOP - EAVE, WALL)
    kit.box(-CHOIR, CHOIR_BACK, 0.0, CHOIR, CUBE_Y - CUBE + 0.1, CHOIR_TOP - EAVE, WALL)


def tribune_cuts():
    for x, y, turn in CUBE_FACES:
        if turn == 180.0:
            continue
        with kit.frame(x, y, turn=turn):
            for u in PANELS:
                panel(u, PANEL_LOW, PANEL_HIGH, PANEL, 0.85)
            if turn == 0.0:
                continue
            for s in (-1, 1):
                hole([(-1.0, 3.0), (1.0, 3.0), (1.0, 11.0), (-1.0, 11.0)], 0.25, side=STONE, back=STONE, u=s * CORNER_U)
                hole(circle(0.8, 14.0, 16), 0.7, u=s * CORNER_U)
    with kit.frame(0.0, CUBE_Y - CUBE, turn=180.0):
        for s in (-1, 1):
            hole([(-1.0, 3.0), (1.0, 3.0), (1.0, 11.0), (-1.0, 11.0)], 0.25, side=STONE, back=STONE, u=s * CORNER_U * 1.08)
            panel(s * 10.3, PANEL_LOW, PANEL_HIGH, 2.4, 0.7)
    for s in (-1, 1):
        with kit.frame(s * CHOIR, CHOIR_MID, turn=90.0 * s):
            panel(0.0, 18.4, 21.8, 3.0, 0.8)
            hole([(-0.7, 4.0), (0.7, 4.0), (0.7, 11.0), (-0.7, 11.0)], 0.7)
    with kit.frame(0.0, CHOIR_BACK, turn=180.0):
        for u in CHOIR_PANELS:
            panel(u, 19.5, 21.9, 2.8, 0.65)


def eave(x0, y0, x1, y1, top):
    kit.box(x0 - 0.25, y0 - 0.25, top - EAVE - 0.6, x1 + 0.25, y1 + 0.25, top - EAVE, STONE)
    kit.box(x0 - 0.7, y0 - 0.7, top - EAVE, x1 + 0.7, y1 + 0.7, top, DARK)


def tribune_trim():
    for x, y, turn in CUBE_FACES:
        with kit.frame(x, y, turn=turn):
            for s in (-1, 1):
                kit.box(min(s * (CUBE - 1.6), s * (CUBE + 0.3)), -0.05, 0.0, max(s * (CUBE - 1.6), s * (CUBE + 0.3)), 0.3, CUBE_TOP - EAVE - 0.6, WALL)
                kit.box(s * PIER - 0.5, -0.05, 0.0, s * PIER + 0.5, 0.25, CUBE_TOP - EAVE - 0.6, WALL)
            kit.box(-CUBE, -0.05, PANEL_LOW - 0.6, CUBE, 0.2, PANEL_LOW - 0.3, STONE)
            if turn in (90.0, 270.0):
                for s in (-1, 1):
                    ring(s * CORNER_U, 14.0, 0.8, 1.1, 0.16)
    eave(-CUBE, CUBE_Y - CUBE, CUBE, CUBE_Y + CUBE, CUBE_TOP)
    with kit.frame(0.0, CUBE_Y - CUBE, turn=180.0):
        for s in (-1, 1):
            ring(s * CORNER_U * 1.08, 14.0, 0.8, 1.1, 0.16)
    for s in (-1, 1):
        with kit.frame(s * CHOIR, CHOIR_MID, turn=90.0 * s):
            surround(0.0, 1.4, 4.0, 11.0, 0.25, 0.16, arch=False)
        kit.box(min(s * (CHOIR - 1.2), s * (CHOIR + 0.3)), CHOIR_BACK - 0.3, 0.0, max(s * (CHOIR - 1.2), s * (CHOIR + 0.3)), CHOIR_BACK + 1.2, CHOIR_TOP - EAVE - 0.6, WALL)
    with kit.frame(0.0, CHOIR_BACK, turn=180.0):
        kit.box(-CHOIR, -0.05, 18.9, CHOIR, 0.2, 19.2, STONE)
    eave(-CHOIR, CHOIR_BACK, CHOIR, CUBE_Y - CUBE - 0.7, CHOIR_TOP)
    kit.hip(-CHOIR, CHOIR, CHOIR_BACK, CUBE_Y - CUBE, CHOIR_TOP, 1.0, ROOF)
    turret(*TURRET)


def turret(x, y):
    kit.box(x - 1.3, y - 1.3, CUBE_TOP - 1.0, x + 1.3, y + 1.3, 25.8, WALL)
    for sx in (-1, 1):
        for sy in (-1, 1):
            kit.box(x + sx * 1.3 - 0.3, y + sy * 1.3 - 0.3, CUBE_TOP, x + sx * 1.3 + 0.3, y + sy * 1.3 + 0.3, 25.8, STONE)
    kit.box(x - 1.6, y - 1.6, 25.8, x + 1.6, y + 1.6, 26.2, STONE)
    with kit.frame(x, y, turn=45.0):
        kit.lathe([(2.2, 26.2), (0.0, 27.4)], DARK, segments=4, smooth=False)
    kit.box(x - 0.08, y - 0.08, 27.3, x + 0.08, y + 0.08, 28.3, LEAD)
    kit.box(x - 0.35, y - 0.08, 27.9, x + 0.35, y + 0.08, 28.05, LEAD)


def bearing(n):
    return math.degrees(math.atan2(n.x, n.y))


def apse(cx, cy, r, start, end, top, bays, rise):
    path = kit.Arc(r, start, end, cx, cy)
    bay = path.length / bays
    base, low, band, high = 3.2, top * 0.58, top * 0.68, top * 0.94
    kit.cylinder(r - 0.95, 0.0, high, WALL, cx, cy, segments=48)
    kit.openings(path, bays, 0.0, low, 0.62 * bay, base, low - 0.7, WALL, RECESS, depth=0.35, back=0.65)
    kit.wall(path, low, band, 1.0, STONE)
    kit.wall(path, band, high, 1.0, STONE)
    kit.cylinder(r + 0.3, high, top, STONE, cx, cy, segments=48)
    kit.lathe([(r + 0.8, top), (r + 0.8, top + 0.3), (0.0, top + 0.3 + rise)], DARK, x=cx, y=cy, segments=48)
    for k in range(bays):
        p, n = path.at((k + 0.5) * bay)
        with kit.frame(p.x, p.y, turn=bearing(n)):
            ring(0.0, 1.6, 0.55, 0.95, 0.15, segments=12)
            zc = (band + high) / 2
            kit.prism(circle(0.5, zc, 12), -0.4, 0.06, GLASS, axis="y")
            ring(0.0, zc, 0.5, 0.78, 0.15, WALL, segments=12)
    for k in range(1, bays):
        p, n = path.at(k * bay)
        with kit.frame(p.x, p.y, turn=bearing(n)):
            kit.box(-0.4, -0.3, band, 0.4, 0.22, high, WALL)


def polygon(r):
    return [(r * math.cos(2 * math.pi * k / SIDES), r * math.sin(2 * math.pi * k / SIDES)) for k in range(SIDES)]


def sides(r):
    points = polygon(r)
    for k in range(SIDES):
        a, b = points[k], points[(k + 1) % SIDES]
        mid = 2 * math.pi * (k + 0.5) / SIDES
        yield kit.Line(b, a), ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2), 90.0 - math.degrees(mid), a, 90.0 - math.degrees(2 * math.pi * k / SIDES)


def skirt():
    lo, hi, z = CUBE + 0.7, 9.0, CUBE_TOP + 2.2
    base = [(-lo, -lo), (lo, -lo), (lo, lo), (-lo, lo)]
    top = [(-hi, -hi), (hi, -hi), (hi, hi), (-hi, hi)]
    for i in range(4):
        j = (i + 1) % 4
        mx, my = (base[i][0] + base[j][0]) / 2, (base[i][1] + base[j][1]) / 2
        kit.face([(*base[i], CUBE_TOP), (*base[j], CUBE_TOP), (*top[j], z), (*top[i], z)], (mx, my, 2.0), ROOF)
    kit.face([(*p, z) for p in top], (0, 0, 1), ROOF)
    kit.face([(*p, CUBE_TOP) for p in base], (0, 0, -1), ROOF)


def drum():
    with kit.frame(0.0, CUBE_Y):
        skirt()
        kit.prism(kit.offset(polygon(LOWER_R), -1.15), CUBE_TOP, LOWER_TOP, WALL)
        for line, (mx, my), turn, (vx, vy), vturn in sides(LOWER_R):
            kit.openings(line, 1, CUBE_TOP, LOWER_TOP, 1.3, 25.3, 27.6, STONE, GLASS, depth=0.5, back=0.7)
            with kit.frame(mx, my, turn=turn):
                surround(0.0, 1.3, 25.3, 27.6, 0.22, 0.15, arch=False)
            with kit.frame(vx, vy, turn=vturn):
                kit.box(-0.4, -0.4, CUBE_TOP, 0.4, 0.25, LOWER_TOP, STONE)
        kit.cylinder(LOWER_R + 0.35, LOWER_TOP - 0.45, LOWER_TOP, STONE, segments=SIDES, smooth=False)
        kit.lathe([(LOWER_R + 0.45, LOWER_TOP), (DRUM_R - 0.2, LEDGE)], DARK, segments=SIDES, smooth=False)
        kit.prism(kit.offset(polygon(DRUM_R), -1.4), LEDGE - 0.1, LOGGIA, WALL)
        for line, (mx, my), turn, (vx, vy), vturn in sides(DRUM_R):
            kit.wall(line, LEDGE, FRIEZE, 1.4, STONE)
            kit.openings(line, 2, FRIEZE, LOGGIA, 1.5, FRIEZE + 0.3, LOGGIA - 0.45, STONE, RECESS, depth=1.0, back=0.4, arch=True)
            with kit.frame(mx, my, turn=turn):
                kit.box(-1.4, -0.05, LEDGE + 0.45, 1.4, 0.1, FRIEZE - 0.45, WALL)
        kit.cylinder(DRUM_R + 0.4, LOGGIA, CORNICE - 0.35, STONE, segments=SIDES, smooth=False)
        kit.cylinder(DRUM_R + 0.9, CORNICE - 0.35, CORNICE, DARK, segments=SIDES, smooth=False)
        kit.lathe([(DRUM_R + 0.6, CORNICE), (CONE_R, CONE_TOP)], ROOF, segments=SIDES)
        lantern()


def lantern():
    kit.cylinder(CONE_R, CONE_TOP - 0.4, LANTERN_BASE - 0.4, STONE, segments=24)
    kit.cylinder(CONE_R + 0.25, LANTERN_BASE - 0.4, LANTERN_BASE, STONE, segments=24)
    kit.lathe([(CONE_R + 0.25, LANTERN_BASE), (LANTERN_R + 0.1, LANTERN_BASE + 0.45)], ROOF, segments=24)
    kit.cylinder(LANTERN_R - 0.7, LANTERN_BASE, LANTERN_TOP, STONE, segments=16)
    kit.openings(kit.Arc(LANTERN_R), 8, LANTERN_BASE + 0.3, LANTERN_TOP, 0.75, LANTERN_BASE + 0.6, LANTERN_TOP - 0.35, STONE, RECESS, depth=0.35, back=0.4, arch=True)
    kit.cylinder(LANTERN_R + 0.3, LANTERN_TOP, LANTERN_TOP + 0.35, STONE, segments=24)
    top = LANTERN_TOP + 0.35 + 1.2
    kit.dome(LANTERN_R + 0.15, LANTERN_TOP + 0.35, 1.2, LEAD, segments=24)
    kit.lathe([(0.32, top - 0.1), (0.12, 47.0), (0.0, 47.15)], LEAD, segments=8)
    kit.lathe([(0.0, 47.1), (0.3, 47.35), (0.0, 47.6)], LEAD, segments=8)
    kit.box(-0.09, -0.09, 47.55, 0.09, 0.09, 48.4, LEAD)
    kit.box(-0.4, -0.09, 47.95, 0.4, 0.09, 48.12, LEAD)


with kit.frame(x=AXIS):
    kit.carve(church, church_cuts)
    facade_trim()
    flank_trim()
    kit.carve(tribune, tribune_cuts)
    tribune_trim()
    for s, start in ((-1, 210.0), (1, 30.0)):
        apse(s * APSE_X, CUBE_Y, APSE_R, start, start + 120.0, APSE_TOP, 5, 1.6)
    apse(0.0, CHOIR_BACK, END_R, 90.0, 270.0, END_TOP, 5, 1.0)
    drum()

kit.finish("santa_maria_delle_grazie")
