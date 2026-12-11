import math

import kit

BRICK, SHADE, TIMBER, ROOF, GOLD, DARK, GRASS = "brick_vermilion", "brick_vermilion_shade", "limestone_shade", "lead", "gold", "bronze_dark", "birch"

TX, HW = 0.35, 5.2
X0, X1 = TX - HW, TX + HW
YS, YF, YN = -13.05, -8.6, 12.65
FRONT_TOP, TOWER_TOP = 8.0, 13.0
PARAPET, MERLON = 1.0, 1.2

CY0, CY1 = -4.55, 5.4
CYM = (CY0 + CY1) / 2
MID_X, MID_Y = 1.75, 1.7
XB = (X0, TX - MID_X, TX + MID_X, X1)
YB = (CY0, CYM - MID_Y, CYM + MID_Y, CY1)
SPRING_SIDE, SPRING_MID = 18.3, 19.3

DRUM_R, DRUM_BASE, DRUM_TOP = 1.95, SPRING_MID, 25.0
DOME_BASE = DRUM_TOP + 0.4
HELMET = [(1.0, 0.0), (1.05, 0.18), (1.02, 0.38), (0.88, 0.6), (0.66, 0.78), (0.42, 0.9), (0.2, 0.97), (0.06, 1.0), (0.0, 1.02)]
DOME_R, DOME_RISE = 2.05, 2.0

W, GX = 11.9, 14.7
SLOPE_Y, SLOPE_TOP = CY0, 10.0
WING_TOP, PLATFORM_Y = 13.0, 5.3
STEPS = ((5.3, 6.6, 10.0), (6.6, 10.2, 8.0), (10.2, YN, 6.0))
GALLERY = (-5.9, -1.3, 12.2, 15.0)
JETTY = (8.45, -7.0, 10.0, 15.0)


def arched(width, sill, head, u):
    return kit.opening(width, sill, head - width / 2, head, u=u, steps=8)


def tower():
    kit.box(X0, YS, 0.0, X1, YF, FRONT_TOP, BRICK, top=ROOF)
    kit.box(X0, YF, 0.0, X1, YN, TOWER_TOP, BRICK, top=ROOF)


def window_row(us, sill=10.6, head=12.2, width=0.8):
    for u in us:
        kit.hole(arched(width, sill, head, u), 0.6, SHADE, DARK)


def tower_cuts():
    with kit.side((X1, YS), (X0, YS)) as length:
        kit.hole(arched(4.4, 0.0, 5.7, length / 2), 1.6, SHADE, DARK)
    with kit.side((X1, YF), (X0, YF)) as length:
        window_row([length / 2 + 1.7 * k for k in (-2, -1, 0, 1, 2)])
    with kit.side((X0, YN), (X1, YN)) as length:
        kit.hole(arched(5.4, 0.0, 7.4, length / 2), 2.0, SHADE, DARK)
        window_row([length / 2 + 1.7 * k for k in (-2, -1, 0, 1, 2)])
    with kit.side((X1, YN), (X1, YS)):
        window_row([YN - y for y in (11.2, 9.4, 7.6, -7.8)])
        window_row([YN - y for y in (-9.9, -11.6)], sill=5.4, head=7.0, width=0.7)
    with kit.side((X0, YS), (X0, YN)):
        window_row([y - YS for y in (11.2, 9.4, 7.6, -7.8)])
        window_row([y - YS for y in (-9.9, -11.6)], sill=5.4, head=7.0, width=0.7)


def roundel(u, z, r, proud, colour, sides=24):
    kit.prism([(u + r * math.sin(2 * math.pi * k / sides), z + r * math.cos(2 * math.pi * k / sides)) for k in range(sides)], -0.05, proud, colour, axis="y")


# Inside a side frame: a round arch's frame `band` wide round an opening `width` wide with its crown at head, standing on the ground, `proud` out.
def archivolt(u, width, head, band, proud, colour):
    r, spring = width / 2, head - width / 2
    outer = [(u - (r + band) * math.cos(math.pi * i / 16), spring + (r + band) * math.sin(math.pi * i / 16)) for i in range(17)]
    inner = [(u - r * math.cos(math.pi * i / 16), spring + r * math.sin(math.pi * i / 16)) for i in range(17)]
    kit.prism([(u - r - band, 0.0)] + outer + [(u + r + band, 0.0), (u + r, 0.0)] + inner[::-1] + [(u - r, 0.0)], -0.05, proud, colour, axis="y")


def tower_dress():
    with kit.side((X1, YS), (X0, YS)) as length:
        archivolt(length / 2, 4.4, 5.7, 0.75, 0.35, BRICK)
    with kit.side((X0, YN), (X1, YN)) as length:
        archivolt(length / 2, 5.4, 7.4, 0.9, 0.4, BRICK)
        roundel(length / 2, 9.3, 0.95, 0.25, BRICK)
        roundel(length / 2, 9.3, 0.7, 0.35, GOLD)
    north = [(X0, CY1 + 0.5), (X0, YN), (X1, YN), (X1, CY1 + 0.5)]
    south = [(X1, CY0 - 0.5), (X1, YF), (X0, YF), (X0, CY0 - 0.5)]
    front = [(X1, YF), (X1, YS), (X0, YS), (X0, YF)]
    for line, z in ((north, TOWER_TOP), (south, TOWER_TOP), (front, FRONT_TOP)):
        kit.strip(line, -0.6, 0.0, z, z + PARAPET, BRICK, cap=BRICK)
        for a, b in zip(line, line[1:]):
            kit.merlons(kit.Line(a, b), 1.6, z + PARAPET, MERLON, 0.95, 0.6, BRICK)
        for x, y in line[1:-1]:
            cx = x - 1.1 if x == X1 else x
            cy = y - 1.1 if y == YN else y
            kit.box(cx, cy, z + PARAPET, cx + 1.1, cy + 1.1, z + PARAPET + MERLON, BRICK)


def church():
    kit.box(X0, CY0, TOWER_TOP, X1, CY1, SPRING_SIDE, BRICK)
    kit.box(XB[1], CY0, SPRING_SIDE, XB[2], CY1, SPRING_MID, BRICK)
    kit.box(X0, YB[1], SPRING_SIDE, X1, YB[2], SPRING_MID, BRICK)
    for i in (0, 2):
        kit.vault(XB[i], XB[i + 1], CY0, CY1, SPRING_SIDE, (XB[i + 1] - XB[i]) / 2, ROOF, along="y", end=BRICK)
        kit.vault(X0, X1, YB[i], YB[i + 1], SPRING_SIDE, (YB[i + 1] - YB[i]) / 2, ROOF, along="x", end=BRICK)
    kit.vault(XB[1], XB[2], CY0, CY1, SPRING_MID, MID_X, ROOF, along="y", end=BRICK)
    kit.vault(X0, X1, YB[1], YB[2], SPRING_MID, MID_Y, ROOF, along="x", end=BRICK)


# The church's four faces as (a, b, bay edges along the face from a), walked with the outside on the left.
def church_faces():
    xs = [x - X0 for x in XB]
    ys = [y - CY0 for y in YB]
    return [
        ((X1, CY0), (X0, CY0), [X1 - x for x in reversed(XB)]),
        ((X0, CY1), (X1, CY1), xs),
        ((X0, CY0), (X0, CY1), ys),
        ((X1, CY1), (X1, CY0), [CY1 - y for y in reversed(YB)]),
    ]


def church_cuts():
    for a, b, bays in church_faces():
        with kit.side(a, b):
            mids = [(bays[k] + bays[k + 1]) / 2 for k in range(3)]
            kit.hole(arched(0.9, 14.4, 17.3, mids[1]), 0.6, SHADE, DARK)
            for u in (mids[0], mids[2]):
                kit.hole(arched(0.6, 15.2, 17.0, u), 0.5, SHADE, DARK)
                kit.hole(arched(0.55, 18.5, 19.45, u), 0.45, SHADE, DARK)
            kit.hole(arched(0.7, 19.5, 20.6, mids[1]), 0.45, SHADE, DARK)


def church_dress():
    for a, b, bays in church_faces():
        with kit.side(a, b):
            for u in bays:
                kit.box(u - 0.32, -0.05, TOWER_TOP, u + 0.32, 0.22, SPRING_SIDE - 0.1, BRICK)
            for k in range(3):
                u0, u1 = bays[k], bays[k + 1]
                spring = SPRING_MID if k == 1 else SPRING_SIDE
                r = (u1 - u0) / 2
                arc_out = [((u0 + u1) / 2 - (r + 0.05) * math.cos(math.pi * i / 16), spring + (r + 0.05) * math.sin(math.pi * i / 16)) for i in range(17)]
                arc_in = [((u0 + u1) / 2 - (r - 0.3) * math.cos(math.pi * i / 16), spring + (r - 0.3) * math.sin(math.pi * i / 16)) for i in range(17)]
                kit.prism(arc_out + arc_in[::-1], -0.05, 0.25, BRICK, axis="y")
            kit.box(0.0, -0.05, SPRING_SIDE - 0.4, bays[3], 0.18, SPRING_SIDE - 0.1, BRICK)


def cross(x, y, z, height):
    w = 0.12
    kit.box(x - w, y - w, z, x + w, y + w, z + height, GOLD)
    arm = 0.34 * height
    kit.box(x - arm, y - w, z + 0.62 * height, x + arm, y + w, z + 0.62 * height + 2 * w, GOLD)
    kit.box(x - 0.55 * arm, y - w, z + 0.84 * height, x + 0.55 * arm, y + w, z + 0.84 * height + 2 * w, GOLD)
    with kit.frame(x, y, z + 0.28 * height):
        kit.prism([(-0.45 * arm, -0.22 * arm), (0.45 * arm, 0.22 * arm), (0.45 * arm, 0.22 * arm + 2 * w), (-0.45 * arm, -0.22 * arm + 2 * w)], -w, w, GOLD, axis="y")


def drum():
    kit.cylinder(DRUM_R + 0.15, DRUM_BASE, 21.7, BRICK, TX, CYM, segments=32)
    kit.openings(kit.Arc(DRUM_R, x=TX, y=CYM), 8, 21.7, 24.4, 0.6, 22.1, 24.0, BRICK, SHADE, depth=0.35, back=0.5, arch=True)
    kit.lathe([(DRUM_R + 0.05, 24.4), (DRUM_R + 0.25, 24.75), (DRUM_R + 0.25, DRUM_TOP), (DOME_R + 0.1, DRUM_TOP), (DOME_R + 0.1, DOME_BASE)], BRICK, TX, CYM, segments=32)
    for k in range(8):
        t = 2 * math.pi * k / 8
        with kit.frame(TX + DRUM_R * math.sin(t), CYM + DRUM_R * math.cos(t), turn=math.degrees(t)):
            kit.box(-0.22, -0.4, 21.7, 0.22, 0.15, 24.4, BRICK)


def dome():
    kit.lathe([(p[0] * DOME_R, DOME_BASE + p[1] * DOME_RISE) for p in HELMET], GOLD, TX, CYM, segments=40)
    top = DOME_BASE + DOME_RISE * HELMET[-1][1]
    kit.lathe([(0.0, top - 0.05)] + [(0.22 * math.sin(math.pi * i / 6), top + 0.17 - 0.22 * math.cos(math.pi * i / 6)) for i in range(1, 6)] + [(0.0, top + 0.39)], GOLD, TX, CYM, segments=10)
    cross(TX, CYM, top + 0.35, 2.1)


def slope_z(y):
    return SLOPE_TOP * (y - YS) / (SLOPE_Y - YS)


def railing(points, z, height=1.0, pitch=1.5):
    kit.strip(points, -0.09, 0.09, z + height - 0.14, z + height, DARK)
    for a, b in zip(points, points[1:]):
        length = math.dist(a, b)
        count = max(1, round(length / pitch))
        for k in range(count + 1):
            t = k / count
            x, y = a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t
            kit.box(x - 0.08, y - 0.08, z, x + 0.08, y + 0.08, z + height - 0.14, DARK)


def gallery():
    gy0, gy1, gz0, gz1 = GALLERY
    kit.box(HW, gy0, gz0, GX, gy1, gz1, TIMBER)


def gallery_cuts():
    gy0, gy1 = GALLERY[:2]
    loophole = lambda u: [(u - 0.35, 13.3), (u + 0.35, 13.3), (u + 0.35, 14.1), (u - 0.35, 14.1)]
    with kit.side((GX, gy1), (GX, gy0)) as length:
        for u in (0.9, length / 2, length - 0.9):
            kit.hole(loophole(u), 0.4, TIMBER, DARK)
    with kit.side((GX, gy0), (HW, gy0)):
        for u in (1.2, 3.6, 6.0, 8.4):
            kit.hole(loophole(u), 0.4, TIMBER, DARK)


# One timber wing of the rampart, built east of the tower in a frame on its axis; the other is its mirror.
def wing():
    kit.prism([(YS, 0.0), (SLOPE_Y, 0.0), (SLOPE_Y, SLOPE_TOP)], HW, W, TIMBER, axis="x", edges=[TIMBER, TIMBER, GRASS])
    kit.bar((W - 0.2, YS, 0.15), (W - 0.2, SLOPE_Y, SLOPE_TOP + 0.2), 0.32, TIMBER)
    kit.bar((HW + 0.2, YS, 0.15), (HW + 0.2, SLOPE_Y, SLOPE_TOP + 0.2), 0.25, TIMBER)
    for y in (-11.6, -9.6, -7.6, -5.6):
        kit.box(W - 0.05, y - 0.3, 0.0, W + 0.3, y + 0.3, slope_z(y), TIMBER)
    kit.box(HW, SLOPE_Y, 0.0, W, PLATFORM_Y, WING_TOP, TIMBER)
    for y0, y1, z in STEPS:
        kit.box(HW, y0, 0.0, W, y1, z, TIMBER)
    tops = [(SLOPE_Y, PLATFORM_Y, WING_TOP)] + list(STEPS)
    for y0, y1, z in tops:
        count = max(1, round((y1 - y0) / 1.65))
        for k in range(count + 1):
            y = y0 + (y1 - y0) * k / count
            y = min(max(y, y0 + 0.3), y1 - 0.3)
            kit.box(W - 0.05, y - 0.3, 0.0, W + 0.32, y + 0.3, z - 0.05, TIMBER)
    for y0, y1, z in STEPS:
        with kit.side((HW, y1), (W, y1)) as length:
            for u in (length * 0.3, length * 0.7):
                kit.box(u - 0.3, -0.05, 0.0, u + 0.3, 0.25, z - 0.05, TIMBER)
    jx, jy, jz0, jz1 = JETTY
    kit.box(HW, jy, jz0, jx, SLOPE_Y + 0.05, jz1, TIMBER)
    kit.box(HW, jy - 0.3, jz1, jx + 0.3, SLOPE_Y, jz1 + 0.25, TIMBER)
    kit.lean_to(HW, jx + 0.3, jy - 0.3, GALLERY[0], jz1 + 0.25, 0.5, TIMBER, TIMBER, "-y")
    gy0, gy1, gz0, gz1 = GALLERY
    kit.box(W - 0.05, gy0 + 0.3, 10.6, W + 1.3, gy1 - 0.3, gz0, TIMBER)
    kit.carve(gallery, gallery_cuts)
    kit.box(HW, gy0 - 0.2, gz1, GX + 0.2, gy1 + 0.2, gz1 + 0.25, TIMBER)
    kit.prism([(gy0 - 0.2, gz1 + 0.25), (gy1 + 0.2, gz1 + 0.25), ((gy0 + gy1) / 2, gz1 + 1.6)], HW, GX + 0.2, TIMBER, axis="x")
    railing([(HW, PLATFORM_Y - 0.1), (W - 0.1, PLATFORM_Y - 0.1), (W - 0.1, gy1)], WING_TOP)
    for y0, y1, z in STEPS:
        railing([(HW, y1 - 0.1), (W - 0.1, y1 - 0.1), (W - 0.1, y0)], z)


kit.carve(tower, tower_cuts)
tower_dress()
kit.carve(church, church_cuts)
church_dress()
drum()
dome()
with kit.frame(TX):
    wing()
with kit.frame(TX, mirror=True):
    wing()

kit.finish("golden_gate")
