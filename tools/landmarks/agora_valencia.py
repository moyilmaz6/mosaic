import math

import kit

TILE, GLAZING, WHITE, FOOT = "trencadis_blue", "glass_pale", "trencadis", "glass"

A, B = 51.8, 33.1
R = (A * A + B * B) / (2 * B)
CREST, CREST_POWER = 66.8, 2.2
FIN, FIN_DEPTH, FIN_RISE, SLOT_DROP = 3.6, 1.9, 3.2, 0.5
FOOT_Z, FOOT_IN, FOOT_FULL, FOOT_NONE = 5.0, 1.4, 0.78, 0.93
LINE, EDGE = 0.6, 0.035
TRIM = 0.025
PROW_FROM, PROW_TO = 0.86, 0.97
RIBS, RIB_REACH = 36, 0.86
RIB_WIDTH, RIB_OUT0, RIB_OUT1 = 0.9, 1.6, 0.5
STEP = 1.0


def smooth(t):
    t = min(1.0, max(0.0, t))
    return t * t * (3 - 2 * t)


def half_width(y):
    return max(0.0, math.sqrt(max(0.0, R * R - y * y)) - (R - B))


def crest(y):
    return CREST * max(0.0, 1.0 - abs(y / A) ** CREST_POWER) ** (1.0 / CREST_POWER)


def foot(y):
    return FOOT_Z * (1.0 - smooth((abs(y) / A - FOOT_FULL) / (FOOT_NONE - FOOT_FULL)))


def line(y):
    return LINE + (1.0 - EDGE - LINE) * smooth((abs(y) / A - PROW_FROM) / (PROW_TO - PROW_FROM))


def scale(y):
    return half_width(y) / B


def rows(y):
    b = line(y)
    glass = min(b + TRIM, 1.0 - EDGE)
    return [0.0, b / 2, b, glass, (glass + 1.0 - EDGE) / 2, 1.0 - EDGE, 1.0]


def colours(y):
    prow = line(y) >= 1.0 - EDGE - 1e-6
    return [TILE, TILE, WHITE, GLAZING, GLAZING, WHITE if not prow else TILE]


def point(s, y, t):
    w, c, z0, z1 = half_width(y), FIN * scale(y), foot(y), crest(y)
    return (s * ((1 - t) * w + t * c), y, (1 - t) * z0 + t * z1)


def outward(s, y):
    w = half_width(y)
    return (s * (w + R - B), y, 0.35 * R)


def quad(points, toward, colour, smooth=False):
    unique = [p for m, p in enumerate(points) if all(math.dist(p, q) > 1e-4 for q in points[:m])]
    if len(unique) >= 3:
        kit.face(unique, toward, colour, smooth)


def stations():
    ys, y = [-A], -A
    while y < A:
        w = half_width(y)
        y += STEP * max(0.35, min(1.0, w / 12.0))
        ys.append(min(y, A))
    return ys


def walls(ys):
    for s in (-1, 1):
        with kit.welded():
            for y0, y1 in zip(ys, ys[1:]):
                t0, t1 = rows(y0), rows(y1)
                for j, colour in enumerate(colours((y0 + y1) / 2)):
                    p = [point(s, y0, t0[j]), point(s, y1, t1[j]), point(s, y1, t1[j + 1]), point(s, y0, t0[j + 1])]
                    quad(p, outward(s, (y0 + y1) / 2), colour, smooth=True)


def ridge(ys):
    def section(s, y):
        k, h = scale(y), crest(y)
        c, f, e = FIN * k, FIN_DEPTH * k, FIN_RISE * k
        return [(s * c, y, h), (s * c, y, h + e), (s * (c - f), y, h + e), (s * (c - f), y, h - SLOT_DROP * k)]

    for y0, y1 in zip(ys, ys[1:]):
        for s in (-1, 1):
            a, b = section(s, y0), section(s, y1)
            quad([a[0], b[0], b[1], a[1]], (s, 0, 0), WHITE)
            quad([a[1], b[1], b[2], a[2]], (0, 0, 1), WHITE)
            quad([a[2], b[2], b[3], a[3]], (-s, 0, 0), WHITE)
        l0, l1, r0, r1 = section(-1, y0)[3], section(-1, y1)[3], section(1, y0)[3], section(1, y1)[3]
        quad([l0, l1, r1, r0], (0, 0, 1), GLAZING)


def footing(ys):
    for s in (-1, 1):
        for y0, y1 in zip(ys, ys[1:]):
            out = outward(s, (y0 + y1) / 2)
            w0, w1, z0, z1 = half_width(y0), half_width(y1), foot(y0), foot(y1)
            i0, i1 = max(0.0, w0 - FOOT_IN), max(0.0, w1 - FOOT_IN)
            quad([(s * i0, y0, 0.0), (s * i1, y1, 0.0), (s * i1, y1, z1), (s * i0, y0, z0)], (out[0], out[1], 0), FOOT)
            quad([(s * i0, y0, z0), (s * i1, y1, z1), (s * w1, y1, z1), (s * w0, y0, z0)], (0, 0, -1), TILE)


def ribs():
    def frame(s, y, t):
        e = 1e-3
        p = point(s, y, t)
        dy = [(a - b) / (2 * e) for a, b in zip(point(s, y + e, t), point(s, y - e, t))]
        dt = [(a - b) / (2 * e) for a, b in zip(point(s, y, t + e), point(s, y, t - e))]
        n = (dy[1] * dt[2] - dy[2] * dt[1], dy[2] * dt[0] - dy[0] * dt[2], dy[0] * dt[1] - dy[1] * dt[0])
        if sum(a * b for a, b in zip(n, outward(s, y))) < 0:
            n = tuple(-a for a in n)
        nl, yl = math.hypot(*n), math.hypot(*dy)
        return p, tuple(a / nl for a in n), tuple(a / yl for a in dy)

    reach = math.asin(RIB_REACH * A / R)
    for s in (-1, 1):
        for i in range(RIBS):
            y = R * math.sin(-reach + 2 * reach * (i + 0.5) / RIBS)
            top = line(y) - 0.01
            corners = []
            for t, out in ((0.0, RIB_OUT0), (top, RIB_OUT1)):
                p, n, a = frame(s, y, t)
                h = RIB_WIDTH / 2
                corners.append(
                    [tuple(p[k] + a[k] * u * h + n[k] * v for k in range(3)) for u, v in ((-1, -0.1), (1, -0.1), (1, out), (-1, out))]
                )
            lo, hi = corners
            _, n0, a0 = frame(s, y, top / 2)
            up = tuple(b - c for b, c in zip(point(s, y, top), point(s, y, 0.0)))
            for j, toward in enumerate((a0, n0, tuple(-c for c in a0)), start=1):
                k = (j + 1) % 4
                quad([lo[j], lo[k], hi[k], hi[j]], toward, TILE)
            quad(hi, up, TILE)
            quad(lo, tuple(-c for c in up), TILE)


ys = stations()
walls(ys)
ridge(ys)
footing(ys)
ribs()

kit.finish("agora_valencia")
