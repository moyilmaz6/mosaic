import math

from mathutils import Vector

import kit

STEEL, TRIDENT, GRANITE, GLASS, PAVING, LAWN = "steel", "lead", "lead_shade", "glass", "granite", "birch"

TERRACE, UPPER = 7.5, 13.0
RIM, SLOPE_FOOT, DISC = 46.0, 44.0, 33.0
DRUM_TOP, CONE_TOP, LEDGE, HEM = 26.5, 38.2, 38.6, 38.6
DRUM_R, CONE_FOOT, CONE_HEAD = 15.0, 10.8, 5.8
PIERS = [18.0 + 36.0 * k for k in range(10)]

BLOCK_X, BLOCK_FRONT, ENTRANCE, ENTRANCE_DEPTH, ENTRANCE_HEAD = (-15.8, 14.7), 71.4, (-10.5, 9.5), 2.6, 4.0
LEFT_STAIR, RIGHT_STAIR, STAIR_FOOT, STAIR_HEAD = (-22.4, -15.8), (14.7, 20.3), 71.4, 51.4
BACK_STAIR = ((-20.9, -62.2), (-16.25, -43.95), 3.6)
FRONT_STAIR = (-5.3, 4.4, 44.5, 33.0)

# The outer grass slope's foot (the data's outline, south and east) from the right stair's foot round to the back stair's.
SLOPE = [
    (20.3, 71.4), (36.0, 71.4), (37.0, 64.1), (37.8, 58.3), (40.7, 52.0), (43.5, 46.0), (49.0, 36.7), (52.7, 28.8),
    (55.6, 17.2), (56.2, 3.8), (55.9, -8.7), (51.4, -22.9), (45.5, -33.1), (36.9, -43.8), (26.5, -52.3), (13.3, -59.3),
    (-1.0, -63.2), (-10.7, -64.0), (-19.0, -62.5),
]
# The flat terrace's outer wall (the back museum, west and north-west) from the back stair round to the left stair.
WEST = [
    (-17.8, -43.6), (-22.3, -59.3), (-28.1, -56.9), (-34.5, -53.2), (-41.0, -48.4), (-47.7, -42.2), (-53.5, -34.8),
    (-59.3, -24.1), (-61.8, -15.6), (-63.4, -1.4), (-65.9, 2.9), (-64.1, 13.5), (-61.3, 24.2), (-53.9, 34.7),
    (-52.2, 41.8), (-50.9, 47.2), (-27.7, 47.2), (-24.9, 48.4), (-22.5, 51.4), (-15.8, 51.4),
]


def bearing_point(b, r):
    return (r * math.sin(math.radians(b)), r * math.cos(math.radians(b)))


def slope_edges(step=4.0):
    feet, heads = [], []
    first_head = [(20.3, STAIR_HEAD), bearing_point(math.degrees(math.atan2(*SLOPE[1])), RIM)]
    for i, (a, b) in enumerate(zip(SLOPE, SLOPE[1:])):
        n = max(1, math.ceil(math.dist(a, b) / step))
        for k in range(n):
            t = k / n
            p = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
            feet.append(p)
            if i == 0:
                h0, h1 = first_head
                heads.append((h0[0] + (h1[0] - h0[0]) * t, h0[1] + (h1[1] - h0[1]) * t))
            else:
                heads.append(bearing_point(math.degrees(math.atan2(*p)), RIM))
    feet.append(SLOPE[-1])
    heads.append((-14.7, -44.3))
    return feet, heads


def terrace():
    feet, heads = slope_edges()
    x0, x1 = BLOCK_X
    e0, e1 = ENTRANCE
    front = [(x0, BLOCK_FRONT), (e0, BLOCK_FRONT), (e0, BLOCK_FRONT - ENTRANCE_DEPTH), (e1, BLOCK_FRONT - ENTRANCE_DEPTH), (e1, BLOCK_FRONT), (x1, BLOCK_FRONT), (x1, STAIR_HEAD)]
    plan = front + heads + WEST
    edges = [GRANITE] * len(plan)
    edges[2] = GLASS
    kit.prism(plan, 0.0, TERRACE, GRANITE, cap=PAVING, edges=edges)
    kit.box(e0, BLOCK_FRONT - ENTRANCE_DEPTH, ENTRANCE_HEAD, e1, BLOCK_FRONT, TERRACE, GRANITE)
    with kit.welded():
        for (a, b), (c, d) in zip(zip(feet, feet[1:]), zip(heads, heads[1:])):
            quad = [(*a, 0.0), (*b, 0.0), (*d, TERRACE), (*c, TERRACE)]
            mid = Vector(((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, 0.0))
            kit.face(quad, mid.normalized() + Vector((0.0, 0.0, 1.5)), LAWN, smooth=True)


# A stair rising `rise` over `run` along +y from the frame's origin, `width` wide, its cheeks in granite.
def stair(width, run, rise, steps):
    tread, riser = run / steps, rise / steps
    profile = [(0.0, 0.0)]
    for k in range(steps):
        profile += [(k * tread, (k + 1) * riser), ((k + 1) * tread, (k + 1) * riser)]
    profile.append((run, 0.0))
    kit.prism(profile, -width / 2, width / 2, PAVING, axis="x", cap=GRANITE, base=GRANITE)


def stairs():
    for x0, x1 in (LEFT_STAIR, RIGHT_STAIR):
        with kit.frame((x0 + x1) / 2, STAIR_FOOT, turn=180.0):
            stair(x1 - x0, STAIR_FOOT - STAIR_HEAD, TERRACE, 15)
    (fx, fy), (hx, hy), width = BACK_STAIR
    with kit.frame(fx, fy, turn=math.degrees(math.atan2(hx - fx, hy - fy))):
        stair(width, math.hypot(hx - fx, hy - fy), TERRACE, 15)
    x0, x1, y0, y1 = FRONT_STAIR
    with kit.frame((x0 + x1) / 2, y0, TERRACE - 0.3, turn=180.0):
        stair(x1 - x0, y0 - y1, UPPER - TERRACE + 0.3, 11)


def mound():
    kit.lathe([(SLOPE_FOOT, TERRACE - 0.1, LAWN), (DISC, UPPER, PAVING), (25.0, UPPER, PAVING), (19.0, UPPER, PAVING), (0.0, UPPER)], LAWN, segments=72)


def hall():
    path = kit.Polygon(DRUM_R, 10, start=PIERS[0])
    depth, back = 1.2, 1.0
    kit.openings(path, 10, UPPER, DRUM_TOP, 4.8, UPPER, 21.0, GRANITE, GLASS, depth=depth, back=back)
    core = (DRUM_R * math.cos(math.radians(18.0)) - depth - back) / math.cos(math.radians(18.0))
    kit.prism(kit.trace(kit.Polygon(core, 10, start=PIERS[0])), UPPER, DRUM_TOP, GRANITE)
    kit.prism(kit.trace(kit.Polygon(DRUM_R - 0.2, 10, start=PIERS[0])), DRUM_TOP - 0.01, DRUM_TOP + 0.4, GRANITE)
    for b in PIERS:
        with kit.frame(turn=b):
            foot = [(-2.9, 12.8), (2.9, 12.8), (2.1, 18.4), (-2.1, 18.4)]
            head = [(-2.4, 12.8), (2.4, 12.8), (1.3, 15.0), (-1.3, 15.0)]
            kit.loft([(UPPER, foot), (DRUM_TOP + 1.2, head)], GRANITE, cap=GRANITE, smooth=False)
    kit.lathe([(CONE_FOOT, DRUM_TOP + 0.4), (CONE_HEAD, CONE_TOP), (CONE_HEAD + 0.8, CONE_TOP), (CONE_HEAD + 0.8, LEDGE), (0.0, LEDGE)], GRANITE, segments=72)


def ellipsoid(x, y, z, rx, ry, rz, colour, segments=24, steps=10):
    profile = [(rx * math.sin(math.pi * i / steps), z - rz * math.cos(math.pi * i / steps)) for i in range(steps + 1)]
    kit.lathe(profile, colour, x, y, segments=segments, squash=ry / rx)


# The robe's sections (z, half-width, half-depth, forward shift, fold depth) from the hem to the neck; +y is her front.
BODY = [
    (HEM, 4.6, 3.75, 0.0, 0.5),
    (40.0, 4.6, 3.75, 0.0, 0.5),
    (46.0, 4.62, 3.77, 0.05, 0.48),
    (52.0, 4.6, 3.75, 0.1, 0.45),
    (57.0, 4.5, 3.6, 0.15, 0.4),
    (61.0, 4.25, 3.35, 0.15, 0.3),
    (63.4, 3.95, 3.05, 0.15, 0.18),
    (64.6, 3.8, 2.95, 0.15, 0.08),
    (64.65, 3.98, 3.12, 0.15, 0.0),
    (65.95, 3.98, 3.12, 0.15, 0.0),
    (66.0, 3.8, 2.95, 0.2, 0.0),
    (67.6, 3.95, 3.0, 0.3, 0.16),
    (69.6, 4.15, 3.1, 0.4, 0.16),
    (71.4, 4.35, 3.0, 0.4, 0.12),
    (73.0, 4.5, 2.85, 0.35, 0.0),
    (74.3, 4.5, 2.55, 0.15, 0.0),
    (75.2, 3.6, 2.1, 0.0, 0.0),
    (75.8, 2.1, 1.6, -0.05, 0.0),
    (76.2, 1.3, 1.3, 0.0, 0.0),
    (77.8, 1.15, 1.2, 0.15, 0.0),
]
BELT = (64.65, 65.95)
SIDES = 192


# The radial offset of `count` folds at angle t (0 at her front, toward +x): rounded ridges, sharp valleys, uneven.
def fold(t, depth, count):
    phase = t + 0.07 * math.sin(3 * t + 0.5) + 0.05 * math.sin(7 * t + 1.3)
    x = count * phase / 2
    ridge = abs(math.cos(x))
    k = math.floor(x / math.pi + 0.5)
    return depth * (1.25 * ridge * (0.7 + 0.3 * math.sin(2.3 * k + 0.4)) - 0.8)


def section(z, a, b, shift, depth, n=SIDES):
    points = []
    for j in range(n):
        t = 2 * math.pi * j / n
        x, y = a * math.sin(t), b * math.cos(t)
        if z > BELT[1]:
            off = fold(t, depth, 36) * max(0.0, math.cos(t)) ** 2
        else:
            off = fold(t, depth, 20)
        k = 1.0 + off / math.hypot(x, y)
        points.append((x * k, shift + y * k))
    return points


def body():
    kit.loft([(z, section(z, a, b, s, p)) for z, a, b, s, p in BODY], STEEL)
    front = BODY[8][3] + BODY[8][2]
    kit.box(-0.7, front - 0.15, BELT[0] - 0.15, 0.7, front + 0.25, BELT[1] + 0.15, STEEL)


def ellipsoid(x, y, z, rx, ry, rz, colour, segments=24, steps=10):
    profile = [(rx * math.sin(math.pi * i / steps), z - rz * math.cos(math.pi * i / steps)) for i in range(steps + 1)]
    kit.lathe(profile, colour, x, y, segments=segments, squash=ry / rx)


# The cloak's rings (z at the back, z at the front edges, half-width, back, front, edge angle): a sheet open in front.
CAPE = [
    (52.5, 57.5, 6.6, -5.25, 3.0, 66.0),
    (56.0, 60.0, 6.7, -5.3, 3.0, 63.0),
    (60.5, 63.5, 6.75, -5.3, 3.0, 59.0),
    (65.0, 67.0, 6.8, -5.2, 3.0, 54.0),
    (69.0, 70.3, 6.8, -4.85, 2.9, 48.0),
    (72.0, 72.6, 6.7, -4.3, 2.8, 42.0),
    (74.0, 74.2, 6.3, -3.6, 2.2, 38.0),
    (75.2, 75.2, 5.2, -3.0, 1.9, 42.0),
    (75.9, 75.9, 3.4, -2.3, 1.6, 52.0),
    (76.4, 76.4, 1.7, -1.5, 1.4, 52.0),
]
CAPE_SAMPLES, CAPE_FOLDS, CAPE_THICK, SQUARE = 97, 14, 0.45, 0.8


def cape_ring(zb, zf, a, back, front, edge, inset, hem):
    edge = math.radians(edge)
    depth = 0.8 * min(1.0, max(0.0, (73.0 - zb) / 16.0)) ** 0.8
    ring = []
    for j in range(CAPE_SAMPLES):
        t = edge + (2 * math.pi - 2 * edge) * j / (CAPE_SAMPLES - 1)
        s, c = math.sin(t), math.cos(t)
        x = (a - inset) * math.copysign(abs(s) ** SQUARE, s)
        y = (front - inset if c > 0 else back + inset) * abs(c) ** SQUARE
        off = fold(t + 0.3, depth, CAPE_FOLDS)
        r = math.hypot(x, y)
        x, y = x * (1 + off / r), y * (1 + off / r)
        z = zb + (zf - zb) * (abs(math.pi - t) / (math.pi - edge)) ** 2
        if hem:
            z -= 0.8 * (off / depth + 0.8) / 1.25
        ring.append(Vector((x, y, z)))
    return ring


def cape():
    outer = [cape_ring(*c, 0.0, i == 0) for i, c in enumerate(CAPE)]
    inner = [cape_ring(*c, CAPE_THICK, i == 0) for i, c in enumerate(CAPE)]
    sheet(outer, 1.0)
    sheet(inner, -1.0)
    with kit.welded():
        for side in (0, -1):
            for lo, hi, li, hj in zip(outer, outer[1:], inner, inner[1:]):
                along = lo[side] - lo[1 if side == 0 else -2]
                kit.face([tuple(lo[side]), tuple(hi[side]), tuple(hj[side]), tuple(li[side])], along, STEEL)
        for j in range(CAPE_SAMPLES - 1):
            kit.face([tuple(outer[0][j]), tuple(outer[0][j + 1]), tuple(inner[0][j + 1]), tuple(inner[0][j])], (0.0, 0.0, -1.0), STEEL)


def sheet(rings, out):
    with kit.welded():
        for lo, hi in zip(rings, rings[1:]):
            for j in range(len(lo) - 1):
                quad = [lo[j], lo[j + 1], hi[j + 1], hi[j]]
                centre = sum(quad, Vector()) / 4
                kit.face([tuple(p) for p in quad], Vector((centre.x, centre.y, 0.0)) * out, STEEL, smooth=True)


def head():
    ellipsoid(0.0, 0.4, 78.9, 1.65, 2.0, 2.45, STEEL)
    ellipsoid(0.0, -0.5, 79.85, 1.85, 2.05, 1.5, STEEL)
    for x in (-1.5, 1.5):
        ellipsoid(x, -0.6, 79.3, 0.5, 1.2, 0.95, STEEL, segments=12, steps=6)
    ellipsoid(0.0, -2.25, 78.3, 1.3, 1.1, 1.2, STEEL, segments=16, steps=8)
    ellipsoid(0.0, 2.3, 78.9, 0.32, 0.4, 0.7, STEEL, segments=10, steps=5)


def arm(shoulder, elbow, wrist):
    s, e, w = Vector(shoulder), Vector(elbow), Vector(wrist)
    ellipsoid(s.x, s.y, s.z - 0.2, 2.0, 1.9, 2.0, STEEL, segments=16, steps=8)
    kit.tube([s, s.lerp(e, 0.3), s.lerp(e, 0.55), s.lerp(e, 0.62), e, e.lerp(w, 0.4), w], [1.85, 1.85, 1.75, 1.5, 1.25, 1.25, 0.9], STEEL, segments=16, cap=True)


SWORD_X, SWORD_Y = 10.5, 0.6
SHIELD_CENTRE = Vector((-9.6, -2.0, 83.0))
SHIELD_TURN, SHIELD_TILT, SHIELD_BOW = 15.0, 10.0, 0.9


def sword_arm():
    arm((4.6, 0.0, 75.2), (8.2, 0.2, 80.3), (9.85, 0.5, 85.0))
    ellipsoid(SWORD_X - 0.1, SWORD_Y, 87.0, 1.15, 1.2, 1.6, STEEL, segments=16, steps=8)
    ellipsoid(SWORD_X, SWORD_Y, 85.1, 0.65, 0.65, 0.55, STEEL, segments=12, steps=6)
    kit.box(SWORD_X - 1.65, SWORD_Y - 0.35, 88.8, SWORD_X + 1.65, SWORD_Y + 0.35, 89.45, STEEL)
    blade = []
    for z, w, t in ((89.45, 0.85, 0.3), (99.6, 0.75, 0.27), (101.2, 0.45, 0.2), (102.0, 0.0, 0.0)):
        blade.append((z, [(SWORD_X + w, SWORD_Y), (SWORD_X, SWORD_Y + t), (SWORD_X - w, SWORD_Y), (SWORD_X, SWORD_Y - t)]))
    kit.loft(blade, STEEL, smooth=False)


def shield_axes():
    turn = math.radians(SHIELD_TURN)
    n = Vector((-math.sin(turn), math.cos(turn), math.tan(math.radians(SHIELD_TILT)))).normalized()
    u = Vector((math.cos(turn), math.sin(turn), 0.0))
    v = n.cross(u).normalized()
    if v.z < 0:
        v = -v
    u = v.cross(n).normalized()
    return u, v, n


# A point (u, v) on the shield's face, w out along its normal; the face bows forward.
def on_shield(u, v, w):
    U, V, N = shield_axes()
    return tuple(SHIELD_CENTRE + U * u + V * v + N * (w + SHIELD_BOW * (0.5 - (u / 4.0) ** 2)))


# A prism of an outline (u, v) on the shield's face, from w0 to w1 along its normal.
def plate(outline, w0, w1, colour):
    u, v, n = shield_axes()
    kit.face([on_shield(*p, w1) for p in outline], n, colour)
    kit.face([on_shield(*p, w0) for p in outline], -n, colour)
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(outline, outline[1:] + outline[:1]))
    for a, b in zip(outline, outline[1:] + outline[:1]):
        out = (b[1] - a[1], a[0] - b[0]) if area > 0 else (a[1] - b[1], b[0] - a[0])
        kit.face([on_shield(*a, w0), on_shield(*b, w0), on_shield(*b, w1), on_shield(*a, w1)], u * out[0] + v * out[1], colour)


# A raised stroke from a to b on the face, cut in pieces so it follows the bow.
def stroke(a, b, width, w0, w1, colour):
    a, b = Vector(a), Vector(b)
    pieces = max(1, math.ceil((b - a).length / 0.7))
    d = (b - a).normalized()
    s = Vector((-d.y, d.x)) * width / 2
    e = d * width / 2
    for k in range(pieces):
        p, q = a.lerp(b, k / pieces) - e, a.lerp(b, (k + 1) / pieces) + e
        plate([tuple(p - s), tuple(q - s), tuple(q + s), tuple(p + s)], w0, w1, colour)


SHIELD_SIDE = [(0.0, -5.75), (1.0, -5.45), (2.2, -4.7), (3.2, -3.5), (3.8, -2.1), (4.0, -0.6), (4.0, 1.0), (4.0, 2.6), (4.0, 4.0), (4.0, 5.15)]
SHIELD_TOP = [(4.0 * (2 * j / 8 - 1), 5.7 - 0.55 * (2 * j / 8 - 1) ** 2) for j in range(9)]


def shield_body():
    rows = [[(hw * (2 * j / 8 - 1), v) for j in range(9)] for hw, v in SHIELD_SIDE] + [SHIELD_TOP]
    u, v, n = shield_axes()
    with kit.welded():
        for lo, hi in zip(rows, rows[1:]):
            for j in range(8):
                quad = [lo[j], lo[j + 1], hi[j + 1], hi[j]]
                kit.face([on_shield(*p, 0.45) for p in quad], n, STEEL, smooth=True)
                kit.face([on_shield(*p, -0.45) for p in quad], -n, STEEL, smooth=True)
    rim = [row[0] for row in rows] + SHIELD_TOP[1:] + [row[-1] for row in rows[::-1]][1:]
    rim = [p for i, p in enumerate(rim) if i == 0 or math.dist(p, rim[i - 1]) > 1e-6]
    if math.dist(rim[0], rim[-1]) < 1e-6:
        rim = rim[:-1]
    rim = rim[::-1]
    inset = []
    for i, p in enumerate(rim):
        a, b = Vector(rim[i - 1]), Vector(rim[(i + 1) % len(rim)])
        d0, d1 = (Vector(p) - a).normalized(), (b - Vector(p)).normalized()
        n0, n1 = Vector((d0.y, -d0.x)), Vector((d1.y, -d1.x))
        m = (n0 + n1).normalized()
        inset.append(tuple(Vector(p) - m * min(1.2, 0.5 / max(0.3, m.dot(n0)))))
    for i in range(len(rim)):
        a, b, qa, qb = rim[i], rim[(i + 1) % len(rim)], inset[i], inset[(i + 1) % len(rim)]
        out = u * (b[1] - a[1]) + v * (a[0] - b[0])
        kit.face([on_shield(*a, -0.45), on_shield(*b, -0.45), on_shield(*b, 0.75), on_shield(*a, 0.75)], out, STEEL)
        kit.face([on_shield(*a, 0.75), on_shield(*b, 0.75), on_shield(*qb, 0.75), on_shield(*qa, 0.75)], n, STEEL)
        kit.face([on_shield(*qa, 0.4), on_shield(*qb, 0.4), on_shield(*qb, 0.75), on_shield(*qa, 0.75)], -out, STEEL)


def tryzub(w0, w1):
    lines = [
        [(0.0, -3.15), (0.0, 2.6)],
        [(-2.05, 2.35), (-2.05, -1.55), (-1.4, -2.65), (0.0, -3.15), (1.4, -2.65), (2.05, -1.55), (2.05, 2.35)],
        [(-1.2, 1.45), (-1.2, -0.85), (0.0, -2.15), (1.2, -0.85), (1.2, 1.45)],
        [(0.0, -3.15), (0.0, -3.75)],
        [(-0.65, -3.55), (0.65, -3.55)],
    ]
    for line in lines:
        for a, b in zip(line, line[1:]):
            stroke(a, b, 0.55, w0, w1, TRIDENT)
    for x, tip in ((0.0, 3.75), (-2.05, 3.2), (2.05, 3.2)):
        plate([(x - 0.5, tip - 1.05), (x, tip - 1.35), (x + 0.5, tip - 1.05), (x, tip)], w0, w1, TRIDENT)


def shield_arm():
    arm((-4.6, -0.2, 75.2), (-7.2, -0.9, 78.7), (-8.7, -2.1, 81.7))
    _, v, n = shield_axes()
    hand = SHIELD_CENTRE - n * 0.75 - v * 0.6
    ellipsoid(hand.x, hand.y, hand.z, 1.15, 1.15, 1.35, STEEL, segments=16, steps=8)
    shield_body()
    tryzub(0.3, 0.72)


terrace()
stairs()
mound()
hall()
body()
cape()
head()
sword_arm()
shield_arm()

kit.finish("motherland_monument")
