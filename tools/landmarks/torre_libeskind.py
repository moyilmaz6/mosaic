import math

import kit

GLASS, BAND, DARK, RIB = "glass_light", "steel", "glass", "steel"

TOP = 175.0
LOBBY = 9.0
FLOORS = 28
PITCH = 4.4
ROOF = LOBBY + FLOORS * PITCH
SPANDREL = 0.85
CROWN_PITCH = 4.4

FRONT = [(15.1, -22.8), (13.9, -11.4), (13.8, 0.0), (14.2, 10.7), (14.8, 20.4)]
END_N = [(-3.1, 25.0)]
BACK = [(-9.9, 26.7), (-12.8, 13.8), (-14.3, 0.9), (-12.4, -12.7), (-7.4, -26.4)]
BACK_X, FRONT_X = -14.3, 15.1
LEAN_BACK, LEAN_FRONT, BOW = 17.0, 7.0, 1.2
HOOD, HOOD_H = 6.0, 25.0

FALL = (0.60, -0.80)
RIB_PITCH, RIB_W = 4.0, 1.0
MARGIN = 4.0


def spline(points, steps):
    pts = [points[0]] + points + [points[-1]]
    out = []
    for i in range(1, len(pts) - 2):
        p0, p1, p2, p3 = pts[i - 1], pts[i], pts[i + 1], pts[i + 2]
        for k in range(steps):
            t = k / steps
            out.append(
                tuple(
                    0.5 * (2 * p1[c] + (-p0[c] + p2[c]) * t + (2 * p0[c] - 5 * p1[c] + 4 * p2[c] - p3[c]) * t * t + (-p0[c] + 3 * p1[c] - 3 * p2[c] + p3[c]) * t ** 3)
                    for c in range(2)
                )
            )
    return out


def plan():
    return spline(FRONT, 3) + [FRONT[-1]] + END_N + spline(BACK, 4) + [BACK[-1]]


def lean(z):
    t = z / TOP
    hood = HOOD * max(0.0, (z - TOP + HOOD_H) / HOOD_H) ** 2
    return BACK_X + LEAN_BACK * t * t + hood, FRONT_X + LEAN_FRONT * t ** 3 - BOW * math.sin(math.pi * min(t, 1.0)) + hood


def ring(z, base):
    xb, xf = lean(z)
    return [(xb + (x - BACK_X) / (FRONT_X - BACK_X) * (xf - xb), y, z) for x, y in base]


def levels():
    out = [(0.0, DARK)]
    for f in range(FLOORS):
        z0 = LOBBY + f * PITCH
        out += [(z0, GLASS), (z0 + PITCH - SPANDREL, BAND)]
    z = ROOF
    while z < TOP + MARGIN:
        out += [(z, GLASS), (z + CROWN_PITCH - SPANDREL, BAND)]
        z += CROWN_PITCH
    out.append((z, None))
    return out


def body():
    base = plan()
    rows = levels()
    rings = [ring(z, base) for z, _ in rows]
    n = len(base)
    with kit.welded():
        for (lo, hi), (_, colour) in zip(zip(rings, rings[1:]), rows):
            for j in range(n):
                k = (j + 1) % n
                a, b = lo[j], lo[k]
                kit.face([a, b, hi[k], hi[j]], (b[1] - a[1], -(b[0] - a[0]), 0.0), colour, smooth=True)
    kit.face(rings[-1], (0, 0, 1), DARK)


def crown_cut():
    base = plan()
    pts = [p for z in (ROOF, TOP + MARGIN) for p in ring(z, base)]
    along = [p[0] * FALL[0] + p[1] * FALL[1] for p in pts]
    across = [-p[0] * FALL[1] + p[1] * FALL[0] for p in pts]
    a0, a1 = min(along) - 2.0, max(along) + 4.0
    c0, c1 = min(across) - 4.0, max(across) + 4.0
    reach = max(along) + MARGIN - a0

    def height(a):
        u = min(1.0, (a - a0) / reach)
        return ROOF + (TOP - ROOF) * math.sqrt(1 - u * u)

    def xy(a, c):
        return a * FALL[0] - c * FALL[1], a * FALL[1] + c * FALL[0]

    us = [a0]
    while us[-1] < a1:
        us += [us[-1] + RIB_PITCH - RIB_W, us[-1] + RIB_PITCH]
    cs = [c0, c1]
    sky = TOP + 60.0
    with kit.welded():
        for i, (a, b) in enumerate(zip(us, us[1:])):
            quad = [(*xy(a, cs[0]), height(a)), (*xy(b, cs[0]), height(b)), (*xy(b, cs[1]), height(b)), (*xy(a, cs[1]), height(a))]
            kit.face(quad, (0, 0, -1), RIB if i % 2 else DARK)
            kit.face([(*xy(a, cs[1]), sky), (*xy(b, cs[1]), sky), (*xy(b, cs[0]), sky), (*xy(a, cs[0]), sky)], (0, 0, 1), DARK)
            for c, sign in ((cs[0], -1), (cs[1], 1)):
                kit.face([(*xy(a, c), height(a)), (*xy(b, c), height(b)), (*xy(b, c), sky), (*xy(a, c), sky)], (-FALL[1] * sign, FALL[0] * sign, 0), DARK)
        for a, sign in ((a0, -1), (a1, 1)):
            kit.face([(*xy(a, cs[0]), height(a)), (*xy(a, cs[1]), height(a)), (*xy(a, cs[1]), sky), (*xy(a, cs[0]), sky)], (FALL[0] * sign, FALL[1] * sign, 0), DARK)


kit.carve(body, crown_cut)

kit.finish("torre_libeskind")
