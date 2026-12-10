import math

import kit

FIELD, LOUVRE, BLUE, WARM, PINK, RED, DARK = "glass_pale", "glass_light", "seat_blue", "brick_red", "rose", "girder_red", "glass"

TOP = 144.4
A, B = 20.0, 18.6
AXIS = 104.0
CENTRE = (0.0, -0.5)
SWELL = 0.012
DOME_Z = 70.0

SEGMENTS = 72
ROW = 2.0
PATCH = 7.0
WINDOWS = 0.24

CANOPY_FROM, CANOPY_TO = 285.0, 382.0
CANOPY_Z, CANOPY_OUT, CANOPY_T = 5.5, 4.5, 0.5
CANOPY_RISE = 55.0


def scale(z):
    if z <= DOME_Z:
        return 1.0 - SWELL * ((DOME_Z - z) / DOME_Z) ** 2
    t = min(1.0, (z - DOME_Z) / (TOP - DOME_Z))
    return math.sqrt(max(0.0, 1.0 - t * t))


def levels():
    r = (A + B) / 2
    dense = [TOP * i / 4000 for i in range(4001)]
    arc = [0.0]
    for z0, z1 in zip(dense, dense[1:]):
        arc.append(arc[-1] + math.hypot(z1 - z0, r * (scale(z1) - scale(z0))))
    rows = max(1, round(arc[-1] / ROW))
    zs, i = [], 0
    for k in range(rows):
        target = arc[-1] * k / rows
        while arc[i + 1] < target:
            i += 1
        zs.append(dense[i])
    return zs + [TOP]


def _hash(i, j, seed):
    h = (i * 73856093) ^ (j * 19349663) ^ (seed * 83492791)
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    return (h ^ (h >> 16)) / 0xFFFFFFFF


def _noise(u, z, period, seed):
    i, j = math.floor(u), math.floor(z)
    fu, fz = u - i, z - j
    fu, fz = fu * fu * (3 - 2 * fu), fz * fz * (3 - 2 * fz)
    a, b = _hash(i % period, j, seed), _hash((i + 1) % period, j, seed)
    c, d = _hash(i % period, j + 1, seed), _hash((i + 1) % period, j + 1, seed)
    return (a + (b - a) * fu) * (1 - fz) + (c + (d - c) * fu) * fz


def _ramp(t, t0, t1):
    return min(1.0, max(0.0, (t - t0) / (t1 - t0)))


def bearing_angle(bearing):
    b = math.radians(bearing - (AXIS - 90.0))
    return math.atan2(math.cos(b) / B, math.sin(b) / A)


def canopy_height(theta):
    lo, hi = bearing_angle(CANOPY_FROM), bearing_angle(CANOPY_TO)
    span = (lo - hi) % (2 * math.pi)
    f = ((lo - theta) % (2 * math.pi)) / span
    if f > 1.0:
        return 0.0
    rise = CANOPY_RISE / math.degrees(span)
    return CANOPY_Z * (_ramp(1.0 - f, 0.0, rise) ** 0.7)


def colour(j, k, z, theta, s):
    t = z / TOP
    if canopy_height(theta) > z + 0.5:
        return DARK
    period = max(4, round(math.pi * (A + B) / PATCH))
    u = j / SEGMENTS * period
    if k % 2 and s > 0.35 and t < 0.97 and _hash(j, k, 3) < WINDOWS * (1.0 - 0.5 * _ramp(t, 0.6, 0.95)):
        return DARK
    roll = _hash(j, k, 4)
    warm = _ramp(t, 0.0, 0.04) * (1.0 - _ramp(t, 0.3, 0.52)) * (1.5 * _noise(u, z / PATCH, period, 1) - 0.15)
    if roll < 0.6 * warm:
        pick = _hash(j, k, 6)
        return RED if pick < 0.3 else PINK if pick < 0.55 else WARM
    cool = _ramp(t, 0.22, 0.5) * (1.0 - _ramp(t, 0.86, 0.98)) * (1.4 * _noise(u, z / PATCH, period, 2) - 0.1)
    if roll > 1.0 - 0.5 * cool:
        return BLUE
    return LOUVRE if _hash(j, k, 5) < (0.45 if k % 2 == 0 else 0.15) + 0.5 * _ramp(t, 0.85, 1.0) else FIELD


def skin():
    zs = levels()
    thetas = [2 * math.pi * j / SEGMENTS for j in range(SEGMENTS)]
    rings = []
    for z in zs:
        s = scale(z)
        rings.append([(A * s * math.cos(a), B * s * math.sin(a), z) for a in thetas])
    with kit.welded():
        for k, (lo, hi) in enumerate(zip(rings, rings[1:])):
            zm = (zs[k] + zs[k + 1]) / 2
            s = scale(zm)
            for j in range(SEGMENTS):
                n = (j + 1) % SEGMENTS
                a = thetas[j] + math.pi / SEGMENTS
                quad = [lo[j], lo[n], hi[n], hi[j]]
                unique = [p for m, p in enumerate(quad) if p not in quad[:m]]
                kit.face(unique, (B * math.cos(a), A * math.sin(a), 0.0), colour(j, k, zm, a, s), smooth=True)


def _face(points, toward, c):
    unique = [p for m, p in enumerate(points) if all(math.dist(p, q) > 1e-3 for q in points[:m])]
    if len(unique) >= 3:
        kit.face(unique, toward, c)


def canopy():
    lo, hi = bearing_angle(CANOPY_FROM), bearing_angle(CANOPY_TO)
    span = (lo - hi) % (2 * math.pi)
    steps = 40
    inner, outer = [], []
    for i in range(steps + 1):
        theta = lo - span * i / steps
        h = canopy_height(theta - 1e-6 if i == 0 else theta)
        c, s = math.cos(theta), math.sin(theta)
        nx, ny = B * c, A * s
        d = math.hypot(nx, ny)
        nx, ny = nx / d, ny / d
        wall = scale(max(0.0, h))
        x, y = A * wall * c, B * wall * s
        inner.append(((x - nx * 0.6, y - ny * 0.6), h))
        outer.append(((x + nx * CANOPY_OUT, y + ny * CANOPY_OUT), max(0.0, h - 0.8)))
    with kit.welded():
        for i in range(steps):
            (pa, ha), (pb, hb) = inner[i], inner[i + 1]
            (qa, ga), (qb, gb) = outer[i], outer[i + 1]
            top = [(*pa, ha), (*pb, hb), (*qb, gb), (*qa, ga)]
            under = [(*pa, max(0.0, ha - CANOPY_T)), (*pb, max(0.0, hb - CANOPY_T)), (*qb, max(0.0, gb - CANOPY_T)), (*qa, max(0.0, ga - CANOPY_T))]
            out = (qa[0] + qb[0] - pa[0] - pb[0], qa[1] + qb[1] - pa[1] - pb[1], 0.0)
            _face(top, (out[0] * 0.15, out[1] * 0.15, 1.0), DARK)
            if max(ha, hb) > CANOPY_T:
                _face(under, (0.0, 0.0, -1.0), DARK)
            _face([(*qa, max(0.0, ga - CANOPY_T)), (*qb, max(0.0, gb - CANOPY_T)), (*qb, gb), (*qa, ga)], out, DARK)
        (p, h), (q, g) = inner[-1], outer[-1]
        end = [(*p, max(0.0, h - CANOPY_T)), (*q, max(0.0, g - CANOPY_T)), (*q, g), (*p, h)]
        a, b = inner[-2][0], inner[-1][0]
        _face(end, (b[0] - a[0], b[1] - a[1], 0.0), DARK)


with kit.frame(*CENTRE, turn=AXIS - 90.0):
    skin()
    canopy()

kit.finish("torre_glories")
