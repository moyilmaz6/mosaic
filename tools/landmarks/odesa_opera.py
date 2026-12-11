import math

import kit

WALL, BASE, SHADE, GLASS, TRIM, ROOF, RIB, DEEP = "honey", "honey_shade", "honey_shade", "glass", "marble", "lead", "lead_shade", "void"

R, BAND = 30.0, 2.0
END_Y = -1.6
END_X = math.sqrt(R * R - END_Y * END_Y)
PORTICO_X, PORTICO_FRONT, PIER_FRONT = 6.1, -36.2, -37.3
SHOULDER_Y = -math.sqrt(R * R - PORTICO_X * PORTICO_X)
EAST = (math.degrees(math.atan2(END_X, END_Y)), 180.0 - math.degrees(math.asin(PORTICO_X / R)))
BAYS = 7

WING_X, WING_Y = 32.9, 17.2
PORCH_X, PORCH_Y0, PORCH_Y1, PORCH_TOP = 37.9, -1.6, 16.8, 6.0
REAR_X, REAR_Y = 25.4, 49.6
ANNEX = (25.4, 37.8, 46.7, 49.4)
SCENERY = (-9.2, 38.6, 9.2, REAR_Y)

GROUND, BELT, UPPER, EAVES, PARAPET = 8.6, 9.2, 15.6, 17.0, 18.0

DOME_Y, DOME_R = -0.9, 15.6
DRUM_R, DRUM_LOW, DRUM_TOP, DOME_BASE, DOME_RISE = 16.0, 18.6, 21.0, 21.6, 7.0
LANTERN_R, LANTERN_LOW, LANTERN_TOP = 3.6, 28.2, 30.6

STAGE = (-16.7, 16.0, 16.7, 38.6)
STAGE_EAVES, STAGE_RISE = 32.0, 4.0
TURRET = (-3.4, 23.5, 3.4, 31.1)


def arc_point(r, bearing, y=0.0):
    t = math.radians(bearing)
    return (r * math.sin(t), y + r * math.cos(t))


def east_arc():
    return kit.Arc(R, start=EAST[0], end=EAST[1])


def outline():
    front = [arc_point(R, b) for b in [360.0 - EAST[0] - (360.0 - 2 * EAST[0]) * i / 60 for i in range(61)]]
    return [(WING_X, END_Y), (WING_X, WING_Y), (REAR_X, WING_Y), (REAR_X, REAR_Y), (-REAR_X, REAR_Y), (-REAR_X, WING_Y), (-WING_X, WING_Y), (-WING_X, END_Y)] + front


def storeys(path, bays, ground=True, upper=(2.6, 9.7, 14.8)):
    if ground:
        kit.openings(path, bays, 0.0, 4.4, 1.6, 0.0, 3.4, BASE, GLASS, depth=0.6, back=BAND - 0.6)
        kit.openings(path, bays, 4.4, GROUND, 1.4, 5.2, 7.4, BASE, GLASS, depth=0.5, back=BAND - 0.5)
    else:
        kit.wall(path, 0.0, GROUND, BAND, BASE)
    kit.wall(path, GROUND, BELT, BAND + 0.25, TRIM, offset=0.25)
    if upper:
        width, sill, head = upper
        kit.openings(path, bays, BELT, UPPER, width, sill, head, WALL, GLASS, depth=1.0, back=BAND - 1.0, arch=True)
    else:
        kit.wall(path, BELT, UPPER, BAND, WALL)


def crown(path):
    kit.wall(path, 0.0, 0.8, BAND + 0.2, TRIM, offset=0.2)
    kit.wall(path, UPPER, EAVES, BAND + 0.45, TRIM, offset=0.45)
    kit.wall(path, EAVES, PARAPET, 0.45, TRIM, offset=0.1)


def crown_line(points):
    kit.strip(points, -0.1, 0.2, 0.0, 0.8, TRIM)
    kit.strip(points, -0.1, 0.45, UPPER, EAVES, TRIM)
    kit.strip(points, -0.35, 0.1, EAVES, PARAPET, TRIM)


def figure(x, y, z, height, width=1.0):
    kit.statue(x, y, z, height, TRIM, width=width, segments=8)


def pair(x, y, z, height, turn=0.0):
    with kit.frame(x, y, z, turn=turn):
        kit.box(-0.9, -0.6, 0.0, 0.9, 0.6, 0.5, TRIM)
        figure(-0.45, 0.0, 0.5, height, width=1.2)
        kit.lathe([(0.55, 0.5), (0.62, 0.9), (0.5, 1.3), (0.3, 1.55), (0.36, 1.9), (0.0, 2.15)], TRIM, 0.5, -0.1, segments=8)
        kit.bar((-0.3, 0.0, 0.5 + height * 0.78), (0.35, -0.2, 0.5 + height * 1.05), 0.12, TRIM, sides=5)


def horseshoe_columns(path):
    bay = path.length / BAYS
    for k in range(1, BAYS):
        for d in (-0.75, 0.75):
            x, y = path.point(k * bay + d, 0.45)
            _, n = path.at(k * bay + d)
            with kit.frame(x, y, turn=math.degrees(math.atan2(n.x, n.y))):
                kit.column(0.0, 0.0, BELT, UPPER - BELT, 0.3, TRIM, segments=8)
        x, y = path.point(k * bay, 0.0)
        _, n = path.at(k * bay)
        with kit.frame(x, y, turn=math.degrees(math.atan2(n.x, n.y))):
            kit.box(-0.5, -0.4, PARAPET - 0.2, 0.5, 0.6, PARAPET + 0.4, TRIM)
            figure(0.0, 0.1, PARAPET + 0.4, 2.1)


def half():
    arc = east_arc()
    storeys(arc, BAYS)
    crown(arc)
    horseshoe_columns(arc)

    step = kit.Line((WING_X, END_Y), (END_X, END_Y))
    storeys(step, 1, upper=None)
    wing = kit.Line((WING_X, WING_Y), (WING_X, END_Y))
    storeys(wing, 3, ground=False, upper=(2.2, 9.7, 14.6))
    back_step = kit.Line((REAR_X, WING_Y), (WING_X, WING_Y))
    storeys(back_step, 1, upper=(2.2, 9.7, 14.6))
    rear = kit.Line((REAR_X, REAR_Y), (REAR_X, WING_Y))
    storeys(rear, 6, upper=(1.8, 10.0, 14.4))
    crown_line([(0.0, REAR_Y), (REAR_X, REAR_Y), (REAR_X, WING_Y), (WING_X, WING_Y), (WING_X, END_Y), (END_X, END_Y)])
    for x, y in ((WING_X, END_Y), (WING_X, WING_Y)):
        kit.box(x - 0.6, y - 0.6, PARAPET - 0.2, x + 0.4, y + 0.4, PARAPET + 0.4, TRIM)
        figure(x - 0.1, y - 0.1, PARAPET + 0.4, 2.1)

    porch()
    ground_group(5.6, -39.4)
    attic_group(5.4)


def porch():
    outer = kit.Line((PORCH_X, PORCH_Y1), (PORCH_X, PORCH_Y0))
    kit.openings(outer, 4, 0.0, PORCH_TOP, 3.0, 0.0, 5.0, WALL, SHADE, depth=1.2, back=3.8, arch=True)
    for a, b in (((PORCH_X, PORCH_Y0), (WING_X, PORCH_Y0)), ((WING_X, PORCH_Y1), (PORCH_X, PORCH_Y1))):
        kit.openings(kit.Line(a, b), 1, 0.0, PORCH_TOP, 3.0, 0.0, 5.0, WALL, SHADE, depth=1.2, back=1.8, arch=True)
    kit.box(WING_X - 0.1, PORCH_Y0 - 0.3, PORCH_TOP, PORCH_X + 0.3, PORCH_Y1 + 0.3, PORCH_TOP + 0.5, TRIM)
    kit.strip([(WING_X, PORCH_Y1 + 0.3), (PORCH_X + 0.3, PORCH_Y1 + 0.3), (PORCH_X + 0.3, PORCH_Y0 - 0.3), (WING_X, PORCH_Y0 - 0.3)], -0.4, 0.0, PORCH_TOP + 0.5, PORCH_TOP + 1.4, TRIM)


def ground_group(x, y):
    kit.box(x - 1.3, y - 1.4, 0.0, x + 1.3, y + 1.4, 0.4, TRIM)
    kit.box(x - 1.1, y - 1.2, 0.4, x + 1.1, y + 1.2, 2.4, WALL)
    kit.box(x - 1.3, y - 1.4, 2.4, x + 1.3, y + 1.4, 2.8, TRIM)
    figure(x - 0.35, y + 0.2, 2.8, 3.4, width=1.3)
    kit.blob(0.75, 0.6, TRIM, x + 0.55, y - 0.3, 3.5, segments=8, steps=4)
    kit.blob(0.32, 0.32, TRIM, x + 0.75, y - 0.5, 4.4, segments=8, steps=3)
    kit.bar((x - 0.2, y + 0.1, 5.3), (x + 0.5, y - 0.4, 6.6), 0.13, TRIM, sides=5)


def attic_group(x):
    pair(x, -36.4, 18.0, 2.2, turn=180.0)


LOGGIA_BACK, PORTICO_BACK = -29.6, -28.6


def portico_body():
    kit.box(-PORTICO_X, PORTICO_FRONT, 0.0, PORTICO_X, PORTICO_BACK, 16.6, WALL)


def portico_cuts():
    with kit.side((PORTICO_X, PORTICO_FRONT), (-PORTICO_X, PORTICO_FRONT)) as length:
        through = LOGGIA_BACK - PORTICO_FRONT
        kit.hole(kit.opening(4.4, 0.0, 5.2, 7.4, u=length / 2), through, DEEP, DEEP)
        kit.hole(kit.opening(6.4, 9.6, 12.8, 16.0, u=length / 2), through, DEEP, DEEP)
    with kit.side((PORTICO_X, PORTICO_BACK), (PORTICO_X, PORTICO_FRONT)) as length:
        u = 3.4
        kit.hole(kit.opening(2.6, 0.0, 5.3, 6.6, u=u), 2 * PORTICO_X, SHADE, SHADE)
        kit.hole(kit.opening(2.6, 9.6, 13.9, 15.2, u=u), 2 * PORTICO_X, SHADE, SHADE)


def portico():
    kit.carve(portico_body, portico_cuts)
    kit.box(-1.4, LOGGIA_BACK - 0.12, 10.2, 1.4, LOGGIA_BACK + 0.05, 14.8, GLASS)
    kit.box(-1.3, LOGGIA_BACK - 0.12, 0.0, 1.3, LOGGIA_BACK + 0.05, 3.8, GLASS)
    kit.box(-3.4, PORTICO_FRONT - 0.35, GROUND, 3.4, PORTICO_FRONT + 0.4, 9.8, TRIM)
    for s in (1, -1):
        kit.box(s * 3.6, PIER_FRONT, 0.0, s * 7.0, -33.6, GROUND, BASE)
        kit.box(s * 3.5, PIER_FRONT - 0.2, GROUND, s * 7.3, -33.4, BELT + 0.4, TRIM)
        for x, y in ((4.3, -36.85), (5.65, -36.85), (6.7, -35.75), (6.7, -34.35)):
            kit.column(s * x, y, BELT + 0.4, 16.6 - BELT - 0.4, 0.42, TRIM, segments=10)
        kit.box(s * PORTICO_X, -30.8, GROUND, s * (PORTICO_X + 0.35), PORTICO_BACK, 16.6, TRIM)
    kit.strip([(PORTICO_X, PORTICO_BACK), (PORTICO_X, PORTICO_FRONT), (-PORTICO_X, PORTICO_FRONT), (-PORTICO_X, PORTICO_BACK)], -0.1, 0.3, GROUND, BELT, TRIM)
    kit.box(-7.6, -37.9, 16.6, 7.6, SHOULDER_Y, 18.0, TRIM)
    kit.box(-6.0, -36.4, 18.0, 6.0, SHOULDER_Y, 23.2, WALL)
    kit.box(-3.8, -36.6, 19.0, 3.8, -36.3, 22.4, TRIM)
    kit.box(-3.3, -36.7, 19.5, 3.3, -36.5, 21.9, WALL)
    kit.box(-6.5, -36.9, 23.2, 6.5, SHOULDER_Y + 0.3, 23.8, TRIM)
    kit.box(-2.6, -35.2, 23.8, 2.6, -30.0, 25.4, TRIM)
    with kit.frame(0.0, -32.6, 25.4):
        melpomene(1.3)


def panther(x, y, k):
    kit.tube([(x, y + 1.0 * k, 0.75 * k), (x, y + 0.9 * k, 0.85 * k), (x, y, 1.05 * k), (x, y - 0.8 * k, 1.35 * k), (x, y - 0.95 * k, 1.4 * k)], [0.0, 0.3 * k, 0.36 * k, 0.32 * k, 0.0], TRIM, segments=6)
    kit.blob(0.3 * k, 0.27 * k, TRIM, x, y - 1.15 * k, 1.6 * k, segments=8, steps=3)
    for dy, top in ((0.75, 0.85), (-0.65, 1.2)):
        for dx in (-0.18, 0.18):
            kit.bar((x + dx * k, y + dy * k, 0.0), (x + dx * k, y + (dy - (0.25 if dy < 0 else 0.0)) * k, top * k), 0.11 * k, TRIM, sides=4)


def melpomene(k):
    kit.box(-1.1 * k, 0.2 * k, 0.6 * k, 1.1 * k, 2.2 * k, 1.7 * k, TRIM)
    for s in (1, -1):
        wheel = kit.trace(kit.Polygon(0.85 * k, 12, x=1.4 * k, y=0.85 * k))
        kit.prism(wheel, s * 1.1 * k, s * 1.4 * k, TRIM, axis="x")
    figure(0.0, 1.3 * k, 0.8 * k, 3.8 * k, width=1.25)
    kit.bar((0.35 * k, 1.3 * k, 3.6 * k), (0.75 * k, 0.8 * k, 5.2 * k), 0.17 * k, TRIM, sides=5)
    kit.blob(0.25 * k, 0.3 * k, TRIM, 0.78 * k, 0.75 * k, 5.4 * k, segments=6, steps=3)
    for x in (-1.6, -0.55, 0.55, 1.6):
        panther(x * k, -1.2 * k, k)


def core():
    kit.prism(kit.offset(outline(), -(BAND - 0.1)), 0.0, EAVES, WALL, cap=ROOF)


def roofs():
    kit.lathe([(28.4, EAVES), (DRUM_R, 19.0)], ROOF, 0.0, DOME_Y, segments=64)
    x0, y0, x1, y1 = SCENERY
    kit.box(x0, y0, EAVES, x1, y1 - 0.3, 18.6, WALL)
    kit.lean_to(x0, x1, y0, y1 - 0.3, 18.6, 1.0, WALL, ROOF, "+y")


def dome():
    drum = kit.Arc(DRUM_R, y=DOME_Y)
    kit.lathe([(DRUM_R - 0.6, DRUM_LOW), (DRUM_R - 0.6, DRUM_TOP)], WALL, 0.0, DOME_Y, segments=64)
    kit.openings(drum, 24, DRUM_LOW, DRUM_TOP, 1.1, 19.3, 20.6, WALL, GLASS, depth=0.3, back=0.3, arch=True, segments=4)
    kit.lathe([(DRUM_R + 0.3, DRUM_TOP), (DRUM_R + 0.5, DRUM_TOP + 0.3), (DRUM_R + 0.5, DOME_BASE), (DOME_R, DOME_BASE)], TRIM, 0.0, DOME_Y, segments=64)
    profile = dome_profile()
    kit.lathe(profile[:-1] + [(0.0, profile[-1][1])], ROOF, 0.0, DOME_Y, segments=64)
    kit.ribs(profile, 24, 0.45, 0.28, RIB, y=DOME_Y, start=7.5)
    lantern()


def dome_profile(steps=12):
    top = math.acos((LANTERN_R / DOME_R) ** (1 / 0.6))
    return [(DOME_R * math.cos(top * i / steps) ** 0.6, DOME_BASE + DOME_RISE * math.sin(top * i / steps)) for i in range(steps + 1)]


def lantern():
    ring = kit.Arc(LANTERN_R, y=DOME_Y)
    kit.lathe([(LANTERN_R - 0.3, LANTERN_LOW - 0.6), (LANTERN_R - 0.3, LANTERN_TOP)], WALL, 0.0, DOME_Y, segments=24)
    kit.openings(ring, 8, LANTERN_LOW, LANTERN_TOP, 0.9, LANTERN_LOW + 0.4, LANTERN_TOP - 0.4, WALL, GLASS, depth=0.2, back=0.1, arch=True, segments=4)
    z = LANTERN_TOP
    kit.lathe([(LANTERN_R + 0.35, z), (LANTERN_R + 0.35, z + 0.4), (LANTERN_R, z + 0.4), (3.4, z + 0.7), (2.9, z + 1.2), (2.0, z + 1.6), (0.9, z + 1.85), (0.5, z + 1.9), (0.5, z + 2.2), (0.75, z + 2.5), (0.6, z + 2.8), (0.2, z + 3.0), (0.12, z + 3.6), (0.0, z + 3.8)], ROOF, 0.0, DOME_Y, segments=24)
    kit.ribs([(3.5, z + 0.5), (3.4, z + 0.7), (2.9, z + 1.2), (2.0, z + 1.6), (1.0, z + 1.85)], 12, 0.22, 0.12, RIB, y=DOME_Y)


def stage():
    x0, y0, x1, y1 = STAGE
    kit.box(x0 + 1.4, y0 + 1.4, EAVES - 0.5, x1 - 1.4, y1 - 1.4, STAGE_EAVES, WALL)
    faces = [((x1, y1), (x1, y0), 4), ((x0, y0), (x0, y1), 4), ((x0, y1), (x1, y1), 5), ((x1, y0), (x0, y0), 5)]
    for a, b, n in faces:
        line = kit.Line(a, b)
        kit.openings(line, n, EAVES - 0.5, 24.6, 1.5, 19.4, 23.6, WALL, GLASS, depth=0.6, back=0.9, arch=True)
        kit.openings(line, n, 24.6, STAGE_EAVES - 1.0, 1.7, 25.8, 30.0, WALL, GLASS, depth=0.6, back=0.9, arch=True)
        kit.wall(line, STAGE_EAVES - 1.0, STAGE_EAVES, 1.8, TRIM, offset=0.3)
    ring = [(x0, y1), (x1, y1), (x1, y0), (x0, y0), (x0, y1)]
    kit.strip(ring, -0.1, 0.25, 24.4, 24.8, TRIM)
    kit.hip(x0 + 0.4, x1 - 0.4, y0 + 0.4, y1 - 0.4, STAGE_EAVES, STAGE_RISE, ROOF)
    for a, b in (((x1, y1), (x1, y0)), ((x0, y0), (x0, y1)), ((x0, y1), (x1, y1))):
        gable(a, b)
    for x in (x0 + 0.5, x1 - 0.5):
        for y in (y0 + 0.5, y1 - 0.5):
            kit.box(x - 0.9, y - 0.9, STAGE_EAVES - 3.0, x + 0.9, y + 0.9, 35.6, WALL)
            kit.box(x - 1.1, y - 1.1, 35.6, x + 1.1, y + 1.1, 36.3, TRIM)
    turret()


def gable(a, b):
    with kit.side(a, b) as length:
        outer = kit.segmental(length / 2 - 7.0, length / 2 + 7.0, STAGE_EAVES, 3.6)
        inner = kit.segmental(length / 2 - 6.2, length / 2 + 6.2, STAGE_EAVES, 3.0)
        kit.prism(outer, -0.9, 0.0, WALL, axis="y")
        kit.prism(outer + inner[::-1], -0.9, 0.3, TRIM, axis="y")
        window = kit.trace(kit.Polygon(1.0, 16, x=length / 2, y=STAGE_EAVES + 1.5))
        kit.prism(window, -0.1, 0.06, GLASS, axis="y")
        kit.surround(window, 0.35, 0.22, TRIM)


def turret():
    x0, y0, x1, y1 = TURRET
    top = 39.9
    kit.box(x0, y0, 34.5, x1, y1, top, WALL)
    for a, b in (((x0, y1), (x1, y1)), ((x1, y1), (x1, y0)), ((x1, y0), (x0, y0)), ((x0, y0), (x0, y1))):
        with kit.side(a, b) as length:
            for k in range(3):
                u = length * (k + 0.5) / 3
                kit.prism(kit.opening(1.0, 36.8, 38.6, 39.1, u=u), -0.1, 0.06, GLASS, axis="y")
    kit.box(x0 - 0.3, y0 - 0.3, top - 0.4, x1 + 0.3, y1 + 0.3, top, TRIM)
    kit.hip(x0 - 0.2, x1 + 0.2, y0 - 0.2, y1 + 0.2, top, 0.8, ROOF)


def north():
    line = kit.Line((-REAR_X, REAR_Y), (REAR_X, REAR_Y))
    storeys(line, 9, upper=(1.8, 10.0, 14.4))


def annex():
    x0, y0, x1, y1 = ANNEX
    kit.box(x0 - 0.5, y0, 0.0, x1, y1, 4.4, WALL)
    for a, b, n in (((x1, y1), (x1, y0), 2), ((x1, y0), (x0, y0), 3)):
        kit.openings(kit.Line(a, b), n, 0.0, 4.4, 1.6, 1.0, 3.4, WALL, GLASS, depth=0.4, back=0.6)
    kit.box(x0 - 0.5, y0 - 0.2, 4.4, x1 + 0.2, y1, 5.0, TRIM, top=ROOF)


core()
roofs()
half()
with kit.frame(mirror=True):
    half()
portico()
north()
annex()
dome()
stage()

kit.finish("odesa_opera")
