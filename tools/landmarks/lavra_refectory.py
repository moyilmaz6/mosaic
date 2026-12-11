import math

from mathutils import Vector

import kit

WALL, SHADE, GREEN, GOLD, ROOF, GLASS = "marble", "marble_shade", "emerald", "gold", "lead_shade", "glass"

CX = -0.2
X0, X1, Y0, Y1 = CX - 11.3, CX + 11.3, 0.0, 26.0
ARM, ARM_Y0, ARM_Y1 = 13.5, 6.0, 17.0
DOME_Y = 11.5
CORNICE, MID, PLINTH = 14.0, 7.1, 0.7

APSE_R, APSE_TOP = 3.7, 9.5

HALL = (-9.6, 11.0, -30.7, 0.0)
EAVES, HALL_RISE = 12.3, 2.6
HALL_BAYS = 7

KITCHEN = [(10.6, -6.36), (10.6, -28.4), (14.88, -28.5), (15.18, -32.27), (39.94, -31.77), (38.07, -5.64)]
KITCHEN_EAVES, KITCHEN_RISE = 10.5, 3.2

DRUM_BASE, SKIRT, WINDOW_TOP = 15.2, 15.8, 18.8
DRUM_R, WINDOWS = 10.4, 24
DOME_R, DOME_RISE = 10.2, 7.6
CROWN = WINDOW_TOP + DOME_RISE
LANTERN_R, LANTERN_TOP = 1.6, CROWN + 2.3

CORNER_DX, CORNER_DY = 9.6, 9.8
GABLE_HALF, GABLE_SPRING = 3.75, 16.2

PEAR = [(0.943, 0.0), (0.991, 0.145), (1.0, 0.29), (0.943, 0.435), (0.818, 0.597), (0.613, 0.742), (0.377, 0.871), (0.22, 0.952), (0.157, 1.0), (0.0, 1.0)]


def outside(points):
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))
    pts = list(points) if area < 0 else list(points)[::-1]
    return list(zip(pts, pts[1:] + pts[:1]))


def ring_of(points):
    pts = [a for a, _ in outside(points)]
    return pts + pts[:1]


def arched(width, sill, head, u):
    return kit.opening(width, sill, head - width / 2, head, u=u)


def church_plan():
    return [
        (X0, Y0), (X0, ARM_Y0), (CX - ARM, ARM_Y0), (CX - ARM, ARM_Y1), (X0, ARM_Y1), (X0, Y1),
        (X1, Y1), (X1, ARM_Y1), (CX + ARM, ARM_Y1), (CX + ARM, ARM_Y0), (X1, ARM_Y0), (X1, Y0),
    ]


def apse_plan():
    return [(CX + APSE_R * math.cos(math.pi * k / 8), Y1 - 0.5 + APSE_R * math.sin(math.pi * k / 8) + (0.5 if 0 < k < 8 else 0.0)) for k in range(9)]


def hall_plan():
    x0, x1, y0, y1 = HALL
    return [(x0, y0), (x1, y0), (x1, y1 + 0.3), (x0, y1 + 0.3)]


# A kokoshnik gable on a wall face: a block GABLE_HALF each side of u, round-headed, `thick` deep behind the face.
def gable_outline(u):
    arc = [(u - GABLE_HALF * math.cos(math.pi * i / 12), GABLE_SPRING + GABLE_HALF * math.sin(math.pi * i / 12)) for i in range(13)]
    return [(u - GABLE_HALF, CORNICE - 0.6), (u + GABLE_HALF, CORNICE - 0.6)] + arc[::-1]


def gable_faces():
    return [
        ((CX - ARM, ARM_Y0), (CX - ARM, ARM_Y1)),
        ((CX + ARM, ARM_Y1), (CX + ARM, ARM_Y0)),
        ((X0, Y1), (X1, Y1)),
        ((X1, Y0), (X0, Y0)),
    ]


def church():
    kit.prism(church_plan(), 0.0, CORNICE, WALL, cap=GREEN)
    kit.prism(apse_plan(), 0.0, APSE_TOP, WALL)
    for a, b in gable_faces():
        with kit.side(a, b) as length:
            kit.prism(gable_outline(length / 2), -1.0, 0.2, WALL, axis="y")


# Window rows of a wall face: lower (u, width, head) and upper (u, width) openings.
def windows(lower, upper, sill=1.2, upper_sill=8.8, upper_head=12.2, depth=0.8):
    for u, width, head in lower:
        kit.hole(arched(width, 0.0 if width >= 3.0 else sill, head, u), depth, SHADE, GLASS)
    for u, width in upper:
        kit.hole(arched(width, upper_sill, upper_head, u), depth, SHADE, GLASS)


def church_cuts():
    arm = ARM_Y1 - ARM_Y0
    for a, b in ((X0, Y0), (X0, Y1)), ((X1, Y1), (X1, Y0)):
        with kit.side(a, b):
            u0, u1, u2 = (y if a[1] == Y0 else Y1 - y for y in (3.0, 19.4, 23.4))
            windows([(u0, 1.6, 5.8), (u1, 2.2, 6.2), (u2, 2.2, 6.2)], [(u0, 1.1), (u1, 1.1), (u2, 1.1)])
    for a, b in gable_faces()[:2]:
        with kit.side(a, b):
            m = arm / 2
            windows([(m, 3.2, 7.0), (m - 3.4, 1.8, 6.2), (m + 3.4, 1.8, 6.2)], [(m - 1.6, 1.1), (m, 1.1), (m + 1.6, 1.1), (m - 3.9, 1.0), (m + 3.9, 1.0)], upper_head=12.4)
    with kit.side((X0, Y1), (X1, Y1)) as length:
        windows([(length / 2 - 7.3, 2.0, 6.2), (length / 2 + 7.3, 2.0, 6.2)], [(length / 2 - 7.3, 1.1), (length / 2 + 7.3, 1.1), (length / 2 - 5.0, 1.0), (length / 2 + 5.0, 1.0)])
    for a, b in gable_faces():
        with kit.side(a, b) as length:
            kit.hole(arched(2.2, CORNICE + 0.6, GABLE_SPRING + 2.0, length / 2), 0.6, SHADE, GLASS, proud=1.5)
    apse = apse_plan()
    for k in (2, 4, 6):
        with kit.side(apse[k], apse[k - 2]):
            length = math.dist(apse[k], apse[k - 2])
            kit.hole(arched(1.2, 2.6, 6.4, length / 2), 0.6, SHADE, GLASS)


def church_dress():
    kit.strip(ring_of(church_plan()), -0.1, 0.15, 0.0, PLINTH, ROOF)
    kit.strip(ring_of(church_plan()), -0.1, 0.3, MID - 0.35, MID, WALL)
    kit.strip(ring_of(church_plan()), -0.1, 0.5, CORNICE - 0.6, CORNICE, WALL)
    apse = [p for p in apse_plan()][::-1]
    kit.strip(apse, -0.1, 0.35, APSE_TOP - 0.5, APSE_TOP, WALL)
    kit.lathe([(APSE_R + 0.3, APSE_TOP), (APSE_R * 0.75, APSE_TOP + 1.3), (APSE_R * 0.35, APSE_TOP + 2.0), (0.0, APSE_TOP + 2.2)], GREEN, CX, Y1, segments=24, squash=1.0)
    for a, b in outside(church_plan()):
        length = math.dist(a, b)
        with kit.side(a, b):
            for u in (0.0, length):
                kit.box(u - 0.5, -0.05, PLINTH, u + 0.5, 0.25, CORNICE - 0.6, WALL)
    for a, b in gable_faces():
        with kit.side(a, b) as length:
            u = length / 2
            arc_out = [(u - (GABLE_HALF + 0.45) * math.cos(math.pi * i / 12), GABLE_SPRING + (GABLE_HALF + 0.45) * math.sin(math.pi * i / 12)) for i in range(13)]
            arc_in = [(u - (GABLE_HALF - 0.1) * math.cos(math.pi * i / 12), GABLE_SPRING + (GABLE_HALF - 0.1) * math.sin(math.pi * i / 12)) for i in range(13)]
            kit.prism(arc_out + arc_in[::-1], -1.2, 0.45, GREEN, axis="y")
            kit.surround(arched(2.2, CORNICE + 0.6, GABLE_SPRING + 2.0, u), 0.3, 0.2, WALL)


def hall():
    kit.prism(hall_plan(), 0.0, EAVES, WALL)


def hall_cuts():
    x0, x1, y0, y1 = HALL
    bay = (y1 - y0) / HALL_BAYS
    with kit.side((x0, y0), (x0, y1)):
        for k in range(HALL_BAYS):
            u = (k + 0.5) * bay
            kit.hole(arched(2.4, 1.0, 6.6, u), 0.8, SHADE, GLASS)
            for d in (-0.7, 0.7):
                kit.hole(arched(0.85, 8.2, 10.8, u + d), 0.6, SHADE, GLASS)
    with kit.side((x1, y0), (x0, y0)) as length:
        for k, u in enumerate((length * 0.2, length * 0.5, length * 0.8)):
            kit.hole(arched(2.4, 0.0 if k == 1 else 1.0, 6.6 if k != 1 else 5.6, u), 0.8, SHADE, GLASS)
            for d in (-0.7, 0.7):
                kit.hole(arched(0.85, 8.2, 10.8, u + d), 0.6, SHADE, GLASS)


def hall_dress():
    x0, x1, y0, y1 = HALL
    line = [(x1, y0 + 0.01), (x0, y0), (x0, y1 + 0.3)]
    kit.strip(line, -0.1, 0.15, 0.0, PLINTH, ROOF)
    kit.strip(line, -0.1, 0.3, MID - 0.35, MID, WALL)
    kit.strip([(x1, y1 + 0.3), (x1, y0), (x0, y0), (x0, y1 + 0.3)], -0.1, 0.45, EAVES - 0.5, EAVES, WALL)
    bay = (y1 - y0) / HALL_BAYS
    with kit.side((x0, y0), (x0, y1)):
        for k in range(HALL_BAYS + 1):
            u = k * bay
            kit.box(u - 0.4, -0.05, PLINTH, u + 0.4, 0.25, EAVES - 0.5, WALL)
        for k in range(HALL_BAYS):
            kit.surround(arched(2.4, 1.0, 6.6, (k + 0.5) * bay), 0.35, 0.25, WALL)
    with kit.side((x1, y0), (x0, y0)) as length:
        for u in (0.0, length / 3, 2 * length / 3, length):
            kit.box(u - 0.4, -0.05, PLINTH, u + 0.4, 0.25, EAVES - 0.5, WALL)
    xm, z, top, h = (x0 + x1) / 2, EAVES, EAVES + HALL_RISE, (x1 - x0) / 2
    a, b, c, d = (x0 - 0.3, y0 - 0.3, z), (x1 + 0.3, y0 - 0.3, z), (x1 + 0.3, y1 + 0.3, z), (x0 - 0.3, y1 + 0.3, z)
    r0, r1 = (xm, y0 + h, top), (xm, y1 + 0.3, top)
    kit.face([a, b, r0], (0, -1, 1), ROOF)
    kit.face([d, a, r0, r1], (-1, 0, 1), ROOF)
    kit.face([b, c, r1, r0], (1, 0, 1), ROOF)
    kit.face([c, d, r1], (0, 1, 0), ROOF)
    kit.face([a, d, c, b], (0, 0, -1), ROOF)


TURRET = (0.7, HALL[2])


def turret():
    x, y = TURRET
    kit.box(x - 1.6, y - 0.3, EAVES - 1.0, x + 1.6, y + 2.6, EAVES + 4.4, WALL)


def turret_cuts():
    x, y = TURRET
    for a, b in (((x + 1.6, y - 0.3), (x - 1.6, y - 0.3)), ((x - 1.6, y - 0.3), (x - 1.6, y + 2.6)), ((x + 1.6, y + 2.6), (x + 1.6, y - 0.3))):
        with kit.side(a, b) as length:
            kit.hole(arched(1.3, EAVES + 0.6, EAVES + 3.4, length / 2), 0.5, SHADE, GLASS)


def turret_dress():
    x, y = TURRET
    yc = y + 1.15
    kit.box(x - 1.85, y - 0.55, EAVES + 4.4, x + 1.85, y + 2.85, EAVES + 4.8, WALL)
    kit.hip(x - 1.85, x + 1.85, y - 0.55, y + 2.85, EAVES + 4.8, 0.8, GREEN)
    kit.cylinder(0.55, EAVES + 5.3, EAVES + 6.2, GREEN, x, yc, segments=12)
    cupola(x, yc, EAVES + 6.2, 2.2, 0.8, 1.5)


def kitchen():
    kit.prism(KITCHEN, 0.0, KITCHEN_EAVES, WALL)


def kitchen_cuts():
    for a, b in outside(KITCHEN):
        length = math.dist(a, b)
        if length < 8.0 or (abs(a[0] - 10.6) < 0.01 and abs(b[0] - 10.6) < 0.01):
            continue
        count = int(length / 4.2)
        with kit.side(a, b):
            for k in range(count):
                u = length * (k + 0.5) / count
                for sill, head in ((1.4, 3.9), (5.9, 8.4)):
                    kit.hole([(u - 0.65, sill), (u + 0.65, sill), (u + 0.65, head), (u - 0.65, head)], 0.6, SHADE, GLASS)


def kitchen_dress():
    edges = [e for e in outside(KITCHEN) if not (abs(e[0][0] - 10.6) < 0.01 and abs(e[1][0] - 10.6) < 0.01)]
    start = next(i for i, e in enumerate(outside(KITCHEN)) if abs(e[1][0] - 10.6) < 0.01 and abs(e[0][0] - 10.6) < 0.01)
    loop = outside(KITCHEN)
    line = [loop[(start + 1 + i) % len(loop)][0] for i in range(len(loop))]
    kit.strip(line, -0.1, 0.4, KITCHEN_EAVES - 0.5, KITCHEN_EAVES, WALL)
    kit.strip(line, -0.1, 0.25, 4.8, 5.1, WALL)
    for a, b in edges:
        with kit.side(a, b) as length:
            for u in (0.0, length):
                kit.box(u - 0.4, -0.05, 0.0, u + 0.4, 0.2, KITCHEN_EAVES - 0.5, WALL)
    cx = sum(p[0] for p in KITCHEN) / len(KITCHEN)
    cy = sum(p[1] for p in KITCHEN) / len(KITCHEN)
    eaves = kit.offset(KITCHEN, 0.35)[::-1]
    top = [(cx + 0.42 * (x - cx), cy + 0.42 * (y - cy)) for x, y in eaves]
    kit.loft([(KITCHEN_EAVES, eaves), (KITCHEN_EAVES + KITCHEN_RISE, top)], ROOF, cap=ROOF, smooth=False, base=ROOF)


def cross(x, y, z, height, colour=GOLD):
    w = max(0.16, 0.07 * height)
    kit.box(x - w, y - w, z, x + w, y + w, z + height, colour)
    arm = 0.32 * height
    kit.box(x - arm, y - w, z + 0.62 * height, x + arm, y + w, z + 0.62 * height + 2 * w, colour)
    kit.box(x - 0.55 * arm, y - w, z + 0.82 * height, x + 0.55 * arm, y + w, z + 0.82 * height + 2 * w, colour)
    with kit.frame(x, y, z + 0.3 * height):
        kit.prism([(-0.5 * arm, -0.25 * arm), (0.5 * arm, 0.25 * arm), (0.5 * arm, 0.25 * arm + 2 * w), (-0.5 * arm, -0.25 * arm + 2 * w)], -w, w, colour, axis="y")


# A pear cupola on (x, y) from z: `height` tall, `r` at its widest, a ball and a cross `top` tall.
def cupola(x, y, z, height, r, top):
    k = r / max(p[0] for p in PEAR)
    kit.lathe([(p[0] * k, z + p[1] * height) for p in PEAR], GOLD, x, y, segments=24)
    kit.lathe([(0.0, z + height - 0.05)] + [(0.22 * math.sin(math.pi * i / 6), z + height + 0.22 - 0.22 * math.cos(math.pi * i / 6)) for i in range(1, 6)] + [(0.0, z + height + 0.44)], GOLD, x, y, segments=10)
    cross(x, y, z + height + 0.4, top)


def drum():
    kit.cylinder(DRUM_R + 0.3, CORNICE, DRUM_BASE, WALL, CX, DOME_Y, segments=64)
    kit.lathe([(DRUM_R + 0.9, DRUM_BASE), (DRUM_R + 0.1, SKIRT)], GREEN, CX, DOME_Y, segments=64)
    kit.openings(kit.Arc(DRUM_R, x=CX, y=DOME_Y), WINDOWS, SKIRT, WINDOW_TOP, 1.3, SKIRT + 0.4, WINDOW_TOP - 0.6, WALL, GLASS, depth=0.5, back=0.6, arch=True)
    half = math.pi * DRUM_R / WINDOWS
    for k in range(WINDOWS):
        t = 360.0 * (k + 0.5) / WINDOWS
        with kit.frame(CX + DRUM_R * math.sin(math.radians(t)), DOME_Y + DRUM_R * math.cos(math.radians(t)), turn=t):
            arc = [(half * math.cos(math.pi * i / 8), WINDOW_TOP + half * math.sin(math.pi * i / 8)) for i in range(9)]
            kit.prism([(-half, WINDOW_TOP - 0.3), (half, WINDOW_TOP - 0.3)] + arc, -1.0, 0.05, WALL, axis="y")
            outer = [(0.2 + half) * math.cos(math.pi * i / 8) for i in range(9)]
            band = [(o, WINDOW_TOP + (half + 0.2) * math.sin(math.pi * i / 8)) for i, o in enumerate(outer)]
            kit.prism(band + arc[::-1], -1.1, 0.3, GREEN, axis="y")


DOME_STEPS = 16


def dome_profile():
    return [(DOME_R * math.cos(math.pi / 2 * i / DOME_STEPS), WINDOW_TOP + DOME_RISE * math.sin(math.pi / 2 * i / DOME_STEPS)) for i in range(DOME_STEPS + 1)]


# Gilt rays down the dome from its crown: `count` wedges a fixed share of the circle wide, long and short in turn, `lift` proud.
def rays(profile, count, share, long, short, lift=0.12):
    for k in range(count):
        t0 = 2 * math.pi * k / count
        reach = long if k % 2 == 0 else short
        rows = []
        for i, (r, z) in enumerate(profile):
            if i < reach:
                continue
            a, b = profile[max(0, i - 1)], profile[min(len(profile) - 1, i + 1)]
            tangent = Vector((b[0] - a[0], b[1] - a[1])).normalized()
            n = Vector((tangent.y, -tangent.x))
            half = math.pi * share / count
            row = []
            for h, s in ((-0.25, -half), (lift, -half), (lift, half), (-0.25, half)):
                t = t0 + s
                radial = Vector((math.sin(t), math.cos(t), 0.0))
                p = Vector((CX, DOME_Y, z)) + radial * (r + h * n.x) + Vector((0.0, 0.0, h * n.y))
                row.append(p)
            rows.append((row, Vector((math.sin(t0), math.cos(t0), 0.0)) * n.x + Vector((0.0, 0.0, n.y))))
        mid = Vector((math.sin(t0), math.cos(t0), 0.0))
        side = Vector((math.cos(t0), -math.sin(t0), 0.0))
        for (lo, out), (hi, _) in zip(rows, rows[1:]):
            if (hi[1] - hi[2]).length < 0.02:
                kit.face([lo[1], lo[2], hi[1]], out, GOLD)
                continue
            kit.face([lo[0], lo[1], hi[1], hi[0]], -side, GOLD)
            kit.face([lo[1], lo[2], hi[2], hi[1]], out, GOLD)
            kit.face([lo[2], lo[3], hi[3], hi[2]], side, GOLD)
        first = rows[0][0]
        kit.face(first, mid * 0.5 + Vector((0, 0, -1)), GOLD)


def dome():
    profile = dome_profile()
    painted = [(r, z, GOLD if i >= DOME_STEPS - 3 else GREEN) for i, (r, z) in enumerate(profile)]
    kit.lathe(painted, GREEN, CX, DOME_Y, segments=72)
    rays(profile, 36, 0.42, 5, 9)


def lantern():
    kit.cylinder(LANTERN_R + 0.25, CROWN - 0.6, CROWN + 0.3, WALL, CX, DOME_Y, segments=24)
    kit.openings(kit.Arc(LANTERN_R, x=CX, y=DOME_Y), 8, CROWN + 0.3, LANTERN_TOP, 0.65, CROWN + 0.6, LANTERN_TOP - 0.4, WALL, GLASS, depth=0.3, back=0.4, arch=True)
    kit.cylinder(LANTERN_R + 0.3, LANTERN_TOP, LANTERN_TOP + 0.35, WALL, CX, DOME_Y, segments=24)
    cupola(CX, DOME_Y, LANTERN_TOP + 0.35, 3.9, 1.6, 2.6)


def corner_cupolas():
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = CX + sx * CORNER_DX, DOME_Y + sy * CORNER_DY
            kit.box(x - 1.7, y - 1.7, CORNICE - 0.5, x + 1.7, y + 1.7, CORNICE + 2.0, WALL)
            kit.box(x - 1.95, y - 1.95, CORNICE + 2.0, x + 1.95, y + 1.95, CORNICE + 2.35, WALL)
            kit.hip(x - 1.95, x + 1.95, y - 1.95, y + 1.95, CORNICE + 2.35, 0.7, GREEN)
            base = CORNICE + 2.75
            kit.openings(kit.Arc(1.05, x=x, y=y), 6, base, base + 2.4, 0.45, base + 0.4, base + 2.0, WALL, GLASS, depth=0.25, back=0.4, arch=True)
            kit.cylinder(1.25, base + 2.4, base + 2.65, WALL, x, y, segments=16)
            cupola(x, y, base + 2.65, 3.3, 1.15, 2.2)


kit.carve(church, church_cuts)
church_dress()
kit.carve(hall, hall_cuts)
hall_dress()
kit.carve(turret, turret_cuts)
turret_dress()
kit.carve(kitchen, kitchen_cuts)
kitchen_dress()
drum()
dome()
lantern()
corner_cupolas()

kit.finish("lavra_refectory")
