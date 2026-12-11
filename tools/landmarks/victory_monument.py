import math

from mathutils import Vector

import kit

STONE, MARBLE, SHADE, BRONZE = "travertine_shade", "travertine", "travertine_shade", "bronze_dark"

SKIRT, TERRACE = 0.3, 0.8
TERRACE_X, TERRACE_Y = 5.0, (-6.8, 5.8)
PARAPET = 0.55

BASE_TOP = 2.6
PLINTH_TOP = 3.0
SHAFT_TOP = 7.2
FRIEZE_TOP = 7.55
CAP_FLARE = 7.8
TOP = 8.0

SOLDIER_X, SOLDIER_Y, SOLDIER_PLINTH = 3.3, 3.95, 0.78
WOMAN_Y = -5.0


def chamfered(hx, hy, c):
    return [(hx - c, -hy), (hx, -hy + c), (hx, hy - c), (hx - c, hy), (-hx + c, hy), (-hx, hy - c), (-hx, -hy + c), (-hx + c, -hy)]


def lerp(a, b, t):
    return a + (b - a) * t


# An oval tube through points, `widths` across x and `heights` square to the path in its upright plane; a zero end closes to a point.
def hull(points, widths, heights, colour, segments=14):
    pts = [Vector(p) for p in points]
    n = len(pts)
    side = Vector((1.0, 0.0, 0.0))
    rings = []
    for i, (p, w, h) in enumerate(zip(pts, widths, heights)):
        t = (pts[min(i + 1, n - 1)] - pts[max(i - 1, 0)]).normalized()
        up = side.cross(t)
        rings.append([tuple(p + side * w * math.cos(a) + up * h * math.sin(a)) for a in (2 * math.pi * j / segments for j in range(segments))])
    with kit.welded():
        for i in range(n - 1):
            mid = (pts[i] + pts[i + 1]) / 2
            for j in range(segments):
                k = (j + 1) % segments
                quad = [rings[i][j], rings[i][k], rings[i + 1][k], rings[i + 1][j]]
                centre = sum((Vector(q) for q in quad), Vector()) / 4
                kit.face(quad, centre - mid, colour, smooth=True)


def terrace():
    x, (y0, y1) = TERRACE_X, TERRACE_Y
    kit.box(-x - 0.6, y0 - 0.6, 0.0, x + 0.6, y1 + 0.6, SKIRT, STONE)
    kit.box(-x, y0, SKIRT, x, y1, TERRACE, STONE)
    for sx in (1, -1):
        kit.box(sx * (x - 0.35), y0, TERRACE, sx * x, y1, TERRACE + PARAPET, STONE)


def pedestal():
    kit.loft([(TERRACE, chamfered(2.5, 3.6, 0.6)), (BASE_TOP, chamfered(1.95, 3.0, 0.45))], MARBLE, cap=MARBLE, smooth=False)
    kit.prism(chamfered(1.6, 2.88, 0.4), BASE_TOP, PLINTH_TOP, MARBLE)
    shaft_lo, shaft_hi = (1.4, 2.675), (1.24, 2.375)
    kit.loft([(PLINTH_TOP, chamfered(*shaft_lo, 0.3)), (SHAFT_TOP, chamfered(*shaft_hi, 0.27))], MARBLE, smooth=False)
    frieze, cornice = chamfered(1.3, 2.44, 0.28), chamfered(1.42, 2.56, 0.32)
    kit.loft(
        [(SHAFT_TOP, chamfered(*shaft_hi, 0.27)), (SHAFT_TOP, frieze), (FRIEZE_TOP, frieze), (CAP_FLARE, cornice), (TOP, cornice)],
        MARBLE,
        cap=MARBLE,
        smooth=False,
    )

    def face_at(z, lo, hi):
        return lerp(lo, hi, (z - PLINTH_TOP) / (SHAFT_TOP - PLINTH_TOP))

    for s in (1, -1):
        for z0, z1 in ((3.65, 4.8), (5.35, 6.85)):
            slab(lambda u, z: (s * face_at(z, shaft_lo[0], shaft_hi[0]), s * u, z), (s, 0.0, 0.0), -1.1, 1.1, z0, z1)
        slab(lambda u, z: (-s * u, s * face_at(z, shaft_lo[1], shaft_hi[1]), z), (0.0, s, 0.0), -0.65, 0.65, 5.3, 6.8)
        slab(lambda u, z: (-s * u, s * face_at(z, shaft_lo[1], shaft_hi[1]), z), (0.0, s, 0.0), -0.75, 0.75, 4.2, 4.95)


# A relief panel 0.06 proud of a sloping shaft face: wall(u, z) gives the face's point, out its outward direction.
def slab(wall, out, u0, u1, z0, z1, proud=0.06):
    o = Vector(out) * proud
    back = [Vector(wall(u, z)) for u, z in ((u0, z0), (u1, z0), (u1, z1), (u0, z1))]
    front = [p + o for p in back]
    kit.face(front, out, SHADE)
    up = Vector((0.0, 0.0, 1.0))
    along = (back[1] - back[0]).normalized()
    for i, toward in ((2, up), (0, -up)):
        j = (i + 1) % 4
        kit.face([back[i], back[j], front[j], front[i]], toward, SHADE)
    kit.face([back[1], back[2], front[2], front[1]], along, SHADE)
    kit.face([back[3], back[0], front[0], front[3]], -along, SHADE)


def horse():
    hull(
        [(0.0, -1.64, 1.97), (0.0, -1.56, 1.97), (0.0, -1.38, 1.95), (0.0, -1.05, 1.9), (0.0, -0.5, 1.83), (0.0, 0.1, 1.82), (0.0, 0.6, 1.9), (0.0, 1.05, 2.0), (0.0, 1.38, 2.0), (0.0, 1.55, 1.98), (0.0, 1.62, 1.98)],
        [0.0, 0.26, 0.4, 0.5, 0.53, 0.54, 0.5, 0.44, 0.36, 0.22, 0.0],
        [0.0, 0.32, 0.48, 0.58, 0.55, 0.52, 0.58, 0.55, 0.42, 0.22, 0.0],
        BRONZE,
        segments=16,
    )
    hull(
        [(0.0, 0.5, 2.2), (0.0, 0.95, 2.62), (0.0, 1.35, 2.98), (0.0, 1.7, 3.2), (0.0, 1.95, 3.28)],
        [0.38, 0.33, 0.27, 0.21, 0.17],
        [0.55, 0.5, 0.4, 0.3, 0.22],
        BRONZE,
    )
    hull(
        [(0.0, 2.06, 3.38), (0.0, 2.05, 3.31), (0.0, 2.0, 2.99), (0.0, 2.03, 2.66), (0.0, 2.06, 2.45), (0.0, 2.08, 2.38)],
        [0.0, 0.15, 0.17, 0.14, 0.12, 0.0],
        [0.0, 0.17, 0.25, 0.2, 0.14, 0.0],
        BRONZE,
        segments=12,
    )
    for sx in (1, -1):
        kit.needle(sx * 0.09, 2.04, 3.3, 3.52, 0.06, BRONZE, sides=4)
    for x, dy_front, dy_hind in ((-0.24, 0.0, 0.0), (0.24, 0.16, -0.58)):
        kit.tube(
            [(x, 0.97 + dy_front, 1.6), (x, 0.93 + dy_front, 1.05), (x, 0.89 + dy_front, 0.7), (x, 0.89 + dy_front, 0.25), (x, 0.93 + dy_front, 0.0)],
            [0.2, 0.16, 0.12, 0.1, 0.12],
            BRONZE,
            segments=8,
        )
        kit.tube(
            [(x, -0.9 + dy_hind, 1.6), (x, -1.1 + dy_hind, 1.0), (x, -1.2 + dy_hind, 0.72), (x, -1.06 + dy_hind, 0.22), (x, -1.02 + dy_hind, 0.0)],
            [0.28, 0.18, 0.12, 0.1, 0.12],
            BRONZE,
            segments=8,
        )
    kit.tube([(0.0, -1.45, 2.38), (0.0, -1.8, 2.45), (0.0, -2.1, 2.2), (0.0, -2.2, 1.6), (0.0, -2.08, 1.0)], [0.1, 0.15, 0.17, 0.15, 0.06], BRONZE, segments=8, cap=True)


# Atatürk upright in the saddle facing +y: greatcoat, peaked cap, both hands low at the reins.
def rider():
    kit.lathe([(0.5, 2.28), (0.42, 2.55), (0.36, 2.8), (0.4, 3.05), (0.42, 3.32), (0.36, 3.46), (0.14, 3.55), (0.12, 3.64)], BRONZE, 0.0, 0.06, segments=14, squash=0.8)
    kit.blob(0.19, 0.23, BRONZE, 0.0, 0.1, 3.8, segments=12, steps=6)
    kit.lathe([(0.2, 3.86), (0.2, 3.94), (0.27, 4.04), (0.26, 4.09), (0.0, 4.1)], BRONZE, 0.0, 0.06, segments=16, squash=0.92)
    kit.prism([(0.24, 3.9), (0.24, 3.84), (0.42, 3.8), (0.42, 3.83)], -0.16, 0.16, BRONZE, axis="x")
    for sx in (1, -1):
        kit.tube([(sx * 0.26, 0.08, 2.42), (sx * 0.46, 0.34, 2.3), (sx * 0.58, 0.56, 2.14)], [0.18, 0.17, 0.14], BRONZE, segments=8)
        kit.tube([(sx * 0.58, 0.56, 2.2), (sx * 0.6, 0.5, 1.6), (sx * 0.6, 0.42, 1.06)], [0.14, 0.12, 0.1], BRONZE, segments=8, cap=True)
        kit.tube([(sx * 0.6, 0.36, 1.02), (sx * 0.6, 0.66, 0.95)], [0.1, 0.07], BRONZE, segments=6, cap=True)
        kit.tube([(sx * 0.38, 0.06, 3.36), (sx * 0.4, 0.2, 3.1), (sx * 0.36, 0.3, 2.88), (sx * 0.17, 0.62, 2.74)], [0.14, 0.13, 0.12, 0.09], BRONZE, segments=8)
        kit.blob(0.09, 0.08, BRONZE, sx * 0.14, 0.68, 2.73, segments=8, steps=4)


# A soldier 1.8 m tall at life size, `s` x that, facing +y; pose "watch" shades his eyes, "call" raises his left arm.
def soldier(s, pose):
    def p(x, y, z):
        lean = 0.08 * z / 1.8 if pose == "watch" else 0.0
        return (s * x, s * (y + lean), s * z)

    def limb(points, radii, cap=True, segments=8):
        kit.tube([p(*q) for q in points], [s * r for r in radii], BRONZE, segments=segments, cap=cap)

    stride = 0.12 if pose == "watch" else 0.04
    for sx, dy in ((1, stride), (-1, -stride)):
        limb([(sx * 0.1, 0.0, 0.92), (sx * 0.11, dy * 0.6, 0.48), (sx * 0.11, dy, 0.1)], [0.1, 0.07, 0.06], cap=False)
        limb([(sx * 0.11, dy - 0.05, 0.05), (sx * 0.11, dy + 0.15, 0.04)], [0.06, 0.045])
    profile = [(0.17, 0.82), (0.18, 0.92), (0.16, 1.02), (0.19, 1.28), (0.21, 1.42), (0.08, 1.5), (0.06, 1.56)]
    lean = 0.08 * 1.2 / 1.8 if pose == "watch" else 0.0
    kit.lathe([(s * r, s * z) for r, z in profile], BRONZE, 0.0, s * lean, segments=12, squash=0.62)
    kit.blob(s * 0.1, s * 0.12, BRONZE, *p(0.0, 0.01, 1.64), segments=10, steps=5)
    kit.blob(s * 0.13, s * 0.08, BRONZE, *p(0.0, 0.0, 1.7), segments=12, steps=4)
    if pose == "watch":
        limb([(0.21, 0.0, 1.42), (0.33, 0.16, 1.56), (0.1, 0.14, 1.7)], [0.07, 0.06, 0.05])
        limb([(-0.21, 0.0, 1.42), (-0.27, 0.08, 1.12), (-0.1, 0.24, 1.02)], [0.07, 0.06, 0.05])
        rifle = [(0.12, 0.22, 0.62), (-0.3, 0.3, 1.95)]
    else:
        limb([(-0.21, 0.0, 1.42), (-0.33, 0.08, 1.72), (-0.38, 0.14, 2.02)], [0.07, 0.06, 0.05])
        limb([(0.21, 0.0, 1.42), (0.28, 0.02, 1.16), (0.24, 0.16, 1.08)], [0.07, 0.06, 0.05])
        rifle = [(0.25, 0.2, 0.05), (0.25, 0.2, 1.62)]
    kit.bar(p(*rifle[0]), p(*rifle[1]), s * 0.04, BRONZE, sides=6)


# The Turkish woman on her rocks, facing +y here, a shell carried across her shoulders behind her head.
def woman(s):
    kit.blob(1.0, 0.55, BRONZE, 0.0, 0.0, 0.0, segments=7, steps=3, smooth=False)
    kit.blob(0.7, 0.75, BRONZE, 0.35, -0.3, 0.0, segments=6, steps=3, smooth=False)
    z = 0.5
    profile = [(0.2, 0.0), (0.26, 0.35), (0.24, 0.8), (0.17, 1.0), (0.2, 1.24), (0.21, 1.38), (0.07, 1.46), (0.06, 1.5)]
    kit.lathe([(s * r, z + s * h) for r, h in profile], BRONZE, segments=12, squash=0.65)
    kit.blob(s * 0.11, s * 0.13, BRONZE, 0.0, 0.0, z + s * 1.58, segments=10, steps=5)

    def p(x, y, h):
        return (s * x, s * y, z + s * h)

    kit.tube([p(0.32, -0.13, 1.76), p(0.27, -0.12, 1.74), p(-0.05, -0.1, 1.64), p(-0.4, -0.05, 1.52), p(-0.58, -0.02, 1.46)], [0.0, s * 0.08, s * 0.09, s * 0.08, 0.0], BRONZE, segments=10)
    for sx in (1, -1):
        kit.tube([p(sx * 0.2, 0.0, 1.38), p(sx * 0.38, 0.12, 1.56), p(sx * 0.22, -0.06, 1.66)], [s * 0.065, s * 0.055, s * 0.045], BRONZE, segments=8, cap=True)


terrace()
pedestal()
with kit.frame(z=TOP):
    horse()
    rider()
for sx, pose in ((1, "watch"), (-1, "call")):
    kit.box(sx * SOLDIER_X - 0.8, SOLDIER_Y - 0.8, TERRACE, sx * SOLDIER_X + 0.8, SOLDIER_Y + 0.8, TERRACE + SOLDIER_PLINTH, MARBLE)
    with kit.frame(sx * SOLDIER_X, SOLDIER_Y, TERRACE + SOLDIER_PLINTH):
        soldier(3.1 / 1.8, pose)
with kit.frame(0.0, WOMAN_Y, TERRACE, turn=180.0):
    woman(2.9 / 1.7)

kit.finish("victory_monument", cell=1.5)
