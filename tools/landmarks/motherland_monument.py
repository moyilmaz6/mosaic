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


# The robe's sections (z, half-width, half-depth, forward shift, pleat depth) from the hem to the neck.
BODY = [
    (HEM, 4.75, 3.8, 0.0, 0.2),
    (40.2, 4.85, 3.9, 0.05, 0.22),
    (45.0, 4.6, 3.7, 0.1, 0.22),
    (52.0, 4.35, 3.45, 0.15, 0.2),
    (58.0, 4.15, 3.25, 0.2, 0.16),
    (63.0, 4.0, 3.0, 0.2, 0.1),
    (65.2, 3.75, 2.6, 0.15, 0.0),
    (65.4, 3.9, 2.72, 0.15, 0.0),
    (66.2, 3.9, 2.72, 0.15, 0.0),
    (66.4, 3.8, 2.65, 0.15, 0.0),
    (69.0, 4.05, 2.9, 0.3, 0.0),
    (71.5, 4.25, 3.05, 0.4, 0.0),
    (73.5, 4.4, 2.75, 0.2, 0.0),
    (74.8, 4.0, 2.3, 0.0, 0.0),
    (75.6, 2.4, 1.7, -0.1, 0.0),
    (76.1, 1.25, 1.3, 0.0, 0.0),
    (77.8, 1.1, 1.2, 0.15, 0.0),
]
SIDES = 48
PLEATS = 14


def section(a, b, shift, pleat, n=SIDES):
    points = []
    for j in range(n):
        t = 2 * math.pi * j / n
        r = 1.0 + pleat / a * math.cos(PLEATS * t)
        points.append((a * r * math.sin(t), shift + b * r * math.cos(t)))
    return points


def body():
    kit.loft([(z, section(a, b, s, p)) for z, a, b, s, p in BODY], STEEL)


def body_at(z):
    for (z0, *lo), (z1, *hi) in zip(BODY, BODY[1:]):
        if z0 <= z <= z1:
            t = (z - z0) / (z1 - z0)
            return [u + (v - u) * t for u, v in zip(lo, hi)]
    raise ValueError(z)


# The cape's sections (z at the back, z at the front edges, half-width, half-depth, backward shift): open in front, where it tucks into the robe.
CAPE = [
    (50.5, 55.5, 6.2, 4.1, -0.45),
    (56.0, 59.0, 6.0, 3.95, -0.4),
    (62.0, 64.0, 5.8, 3.75, -0.35),
    (67.0, 68.5, 5.65, 3.55, -0.3),
    (71.0, 71.8, 5.6, 3.45, -0.25),
    (73.8, 73.8, 5.6, 3.2, -0.2),
    (75.4, 75.4, 5.3, 2.8, -0.15),
    (76.4, 76.4, 4.0, 2.2, -0.1),
    (77.0, 77.0, 1.8, 1.5, 0.0),
]
FOLDS, FOLD = 12, 0.08


def cape_ring(zb, zf, a, b, shift, n=SIDES, tuck=True):
    ring = []
    for j in range(n):
        t = 2 * math.pi * j / n
        front = max(0.0, math.cos(t))
        z = zb + (zf - zb) * front ** 2
        open_ = 1.0 if tuck and math.cos(t) > 0.68 else 0.0
        ba, bb, bs, _ = body_at(min(max(z, HEM), 77.8))
        fold = 1.0 + FOLD * max(0.0, 0.6 - math.cos(t)) * math.cos(FOLDS * t) * (76.0 - zb) / 25.0
        x = (a * fold + (0.82 * ba - a * fold) * open_) * math.sin(t)
        y = shift + (b * fold + (0.82 * bb + bs - shift - b * fold) * open_) * math.cos(t)
        ring.append(Vector((x, y, z)))
    return ring


def skin(rings, colour, toward=None):
    with kit.welded():
        for lo, hi in zip(rings, rings[1:]):
            n = len(lo)
            for j in range(n):
                k = (j + 1) % n
                quad = [lo[j], lo[k], hi[k], hi[j]]
                centre = sum(quad, Vector()) / 4
                out = toward if toward is not None else Vector((centre.x, centre.y, 0.0))
                kit.face([tuple(p) for p in quad], out, colour, smooth=True)


def cape():
    rings = [cape_ring(*c, tuck=c[0] < 73.0) for c in CAPE]
    inner = [Vector((0.8 * p.x, 0.8 * p.y, p.z)) for p in rings[0]]
    skin([inner, rings[0]], STEEL, toward=Vector((0.0, 0.0, -1.0)))
    skin(rings, STEEL)


def head():
    ellipsoid(0.0, 0.35, 79.0, 1.75, 2.1, 2.5, STEEL)
    ellipsoid(0.0, -0.45, 79.7, 1.9, 2.05, 2.15, STEEL)
    ellipsoid(0.0, -2.1, 78.7, 1.15, 1.0, 1.2, STEEL, segments=16, steps=8)
    ellipsoid(0.0, 2.3, 78.9, 0.32, 0.4, 0.7, STEEL, segments=10, steps=5)


def arm(points, radii):
    kit.tube(points, radii, STEEL, segments=16, cap=True)


SWORD_X, SWORD_Y = 10.0, 0.85
SHIELD_CENTRE = Vector((-8.4, 1.5, 84.0))
SHIELD_TURN, SHIELD_TILT = 20.0, 10.0


def sword_arm():
    ellipsoid(5.0, -0.1, 75.0, 2.1, 1.95, 2.1, STEEL, segments=16, steps=8)
    arm([(5.0, 0.0, 75.0), (6.9, 0.3, 77.6), (8.3, 0.55, 80.2), (9.25, 0.75, 83.1), (9.8, 0.82, 85.6)], [1.75, 1.55, 1.35, 1.25, 1.05])
    ellipsoid(SWORD_X - 0.05, SWORD_Y, 87.3, 1.2, 1.25, 1.65, STEEL, segments=16, steps=8)
    ellipsoid(SWORD_X, SWORD_Y, 85.4, 0.7, 0.7, 0.6, STEEL, segments=12, steps=6)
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


# A prism of an outline (u, v) on the shield's face, from w0 to w1 along its normal.
def plate(outline, w0, w1, colour):
    u, v, n = shield_axes()

    def at(p, w):
        return tuple(SHIELD_CENTRE + u * p[0] + v * p[1] + n * w)

    kit.face([at(p, w1) for p in outline], n, colour)
    kit.face([at(p, w0) for p in outline], -n, colour)
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(outline, outline[1:] + outline[:1]))
    for a, b in zip(outline, outline[1:] + outline[:1]):
        out = (b[1] - a[1], a[0] - b[0]) if area > 0 else (a[1] - b[1], b[0] - a[0])
        kit.face([at(a, w0), at(b, w0), at(b, w1), at(a, w1)], u * out[0] + v * out[1], colour)


def stroke(a, b, width, w0, w1, colour):
    d = Vector((b[0] - a[0], b[1] - a[1]))
    d.normalize()
    s = Vector((-d.y, d.x)) * width / 2
    e = d * width / 2
    a, b = Vector(a) - e, Vector(b) + e
    plate([tuple(a - s), tuple(b - s), tuple(b + s), tuple(a + s)], w0, w1, colour)


SHIELD = [(-4.0, 5.15), (-2.0, 5.55), (0.0, 5.7), (2.0, 5.55), (4.0, 5.15), (4.0, -0.6), (3.8, -2.1), (3.2, -3.5), (2.2, -4.7), (1.0, -5.45), (0.0, -5.75), (-1.0, -5.45), (-2.2, -4.7), (-3.2, -3.5), (-3.8, -2.1), (-4.0, -0.6)]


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
    ellipsoid(-5.0, -0.1, 75.0, 2.1, 1.95, 2.1, STEEL, segments=16, steps=8)
    arm([(-5.0, 0.0, 75.0), (-6.8, 0.3, 77.0), (-8.4, 0.55, 79.0), (-8.4, 0.85, 81.7), (-8.25, 1.0, 83.0)], [1.75, 1.55, 1.35, 1.2, 1.05])
    _, v, n = shield_axes()
    hand = SHIELD_CENTRE - n * 0.9 - v * 0.6
    ellipsoid(hand.x, hand.y, hand.z, 1.15, 1.15, 1.35, STEEL, segments=16, steps=8)
    plate(SHIELD, -0.45, 0.45, STEEL)
    ring = SHIELD + SHIELD[:1]
    for a, b in zip(ring, ring[1:]):
        stroke(a, b, 0.5, 0.4, 0.75, STEEL)
    tryzub(0.4, 0.72)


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
