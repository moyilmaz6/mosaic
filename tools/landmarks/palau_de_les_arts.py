import bisect
import math

import kit

WHITE, INSIDE, GLASS = "trencadis", "marble_shade", "glass"

# The shells' plan (OpenStreetMap way 23433773, a pointed oval): half-width at y metres from the centre along the axis.
PLAN = [
    (0.0, 44.2), (10.0, 43.0), (20.0, 40.3), (30.0, 36.9), (40.0, 32.8), (50.0, 27.8), (60.0, 22.0),
    (65.0, 18.7), (70.0, 15.3), (75.0, 11.5), (80.0, 7.4), (84.0, 3.9), (86.0, 2.1), (88.3, 0.0),
]
REACH = 88.3

# The south-west shell along s = y / REACH: its beak at s = 1 (south-east), its eye toward s = -1; the other shell is it turned 180 degrees.
CREST = [
    (-1.0, 26.0), (-0.95, 36.0), (-0.9, 42.0), (-0.84, 47.5), (-0.7, 55.0), (-0.55, 61.0), (-0.35, 63.5),
    (-0.21, 64.0), (0.0, 61.5), (0.18, 55.0), (0.4, 48.0), (0.62, 41.0), (0.85, 33.5), (1.0, 29.0),
]
FOOT = [
    (-1.0, 22.0), (-0.97, 21.0), (-0.9, 15.0), (-0.8, 9.0), (-0.7, 4.0), (-0.6, 0.0), (0.1, 0.0), (0.18, 5.5),
    (0.39, 13.0), (0.55, 19.5), (0.65, 23.0), (0.8, 25.5), (1.0, 26.5),
]
# The eye: (s, middle, half height) of the opening between the shell's foot band and its rim.
EYE = [
    (-1.0, 24.0, 0.0), (-0.97, 24.0, 0.0), (-0.9, 28.5, 7.5), (-0.8, 31.0, 13.0), (-0.65, 32.5, 18.5),
    (-0.5, 33.0, 22.0), (-0.4, 32.0, 21.0), (-0.3, 29.25, 16.75), (-0.22, 25.5, 10.5), (-0.15, 19.1, 0.0),
]
EYE_END = -0.15
GAP, SKIN, BULGE, POINT = 2.5, 1.2, 2.5, 4.0
COLUMNS, FOOT_ROWS, RIM_ROWS = 110, 6, 16

# The body between the shells: (z0, z1, colour, set back from the shells, longest reach along y).
LEVELS = [
    (0.0, 17.0, GLASS, 4.0, 64.0),
    (6.0, 7.2, WHITE, 1.5, 46.0),
    (12.0, 13.2, WHITE, 1.5, 46.0),
    (17.0, 20.5, WHITE, 1.0, 90.0),
    (20.5, 26.0, GLASS, 4.0, 90.0),
    (26.0, 31.0, WHITE, 1.5, 90.0),
    (31.0, 37.0, GLASS, 4.5, 90.0),
    (37.0, 38.2, WHITE, 1.5, 90.0),
    (38.2, 44.0, GLASS, 4.5, 90.0),
    (44.0, 45.2, WHITE, 1.5, 90.0),
    (45.2, 57.0, WHITE, 2.5, 90.0),
]
ROUND = (30.0, 3.0)
FAN_FROM, FAN_TOP, FIN_PITCH, FIN_R = 40.0, 17.0, 3.0, 0.4
# The row of round windows in the terrace wall inside each eye: the wall's level, height, radius, pitch and stretch along y.
PORTHOLES = (5, 28.5, 0.9, 4.5, 22.0, 80.0)

# The feather's top centreline (y, z), from its foot on the ground in the north-west to its tip over the south-east end.
SPINE = [
    (-126.0, 0.0), (-110.0, 20.0), (-90.0, 37.0), (-65.0, 53.0), (-30.0, 67.0), (5.0, 75.0), (35.0, 73.5),
    (58.0, 67.0), (74.0, 58.0), (85.0, 48.0), (92.0, 40.0), (96.0, 33.0),
]
# Along the feather by y: (y, half width, depth).
BLADE = [(-126.0, 2.8, 1.4), (-90.0, 5.2, 2.4), (-40.0, 7.5, 3.6), (45.0, 7.5, 3.6), (80.0, 6.2, 2.8), (96.0, 4.8, 1.8)]
POST = (59.0, 0.9, 3.0, 37.0)


def curve(table, column=1):
    xs = [p[0] for p in table]
    ys = [p[column] for p in table]
    n = len(xs)
    slopes = []
    for i in range(n):
        if i in (0, n - 1):
            j = 1 if i == 0 else n - 1
            slopes.append((ys[j] - ys[j - 1]) / (xs[j] - xs[j - 1]))
            continue
        d0 = (ys[i] - ys[i - 1]) / (xs[i] - xs[i - 1])
        d1 = (ys[i + 1] - ys[i]) / (xs[i + 1] - xs[i])
        slopes.append(0.0 if d0 * d1 <= 0 else 2.0 / (1.0 / d0 + 1.0 / d1))

    def at(x):
        x = min(max(x, xs[0]), xs[-1])
        i = min(bisect.bisect_right(xs, x) - 1, n - 2)
        h = xs[i + 1] - xs[i]
        t = (x - xs[i]) / h
        return (
            (2 * t**3 - 3 * t**2 + 1) * ys[i]
            + (t**3 - 2 * t**2 + t) * h * slopes[i]
            + (-2 * t**3 + 3 * t**2) * ys[i + 1]
            + (t**3 - t**2) * h * slopes[i + 1]
        )

    return at


width_at, crest_at, foot_at = curve(PLAN), curve(CREST), curve(FOOT)
eye_mid, eye_half = curve(EYE, 1), curve(EYE, 2)


def width(y):
    return width_at(abs(y)) if abs(y) < REACH else 0.0


def section_x(y, z, crest):
    w = max(width(y), GAP + 0.3)
    u = min(1.0, max(0.0, z / crest))
    return GAP + (w - GAP) * max(0.0, 1.0 - u**BULGE) ** (0.5 + 0.5 * u**POINT)


def bands(s):
    lo, top = foot_at(s), crest_at(s)
    if s <= EYE_END:
        mid, half = eye_mid(s), max(0.0, eye_half(s))
    else:
        mid, half = lo + 0.3 * (top - lo), 0.0
    return lo, mid - half, mid + half, top


def surface(y, th):
    crest = crest_at(y / REACH)
    z = crest * math.sin(th)
    return (section_x(y, z, crest), y, z)


def normal(y, th):
    e = 1e-3
    p = surface(y, th)
    dy = [(a - b) / (2 * e) for a, b in zip(surface(y + e, th), surface(y - e, th))]
    if th + e > math.pi / 2:
        dt = [(a - b) / e for a, b in zip(p, surface(y, th - e))]
    else:
        dt = [(a - b) / (2 * e) for a, b in zip(surface(y, th + e), surface(y, th - e))]
    n = (dy[1] * dt[2] - dy[2] * dt[1], dy[2] * dt[0] - dy[0] * dt[2], dy[0] * dt[1] - dy[1] * dt[0])
    if n[0] + 0.5 * n[2] < 0:
        n = tuple(-c for c in n)
    length = math.sqrt(sum(c * c for c in n))
    return tuple(c / length for c in n)


def face(points, toward, colour, smooth=False):
    unique = []
    for p in points:
        key = tuple(round(c, 4) for c in p)
        if key not in [tuple(round(c, 4) for c in q) for q in unique]:
            unique.append(p)
    if len(unique) >= 3:
        kit.face(unique, toward, colour, smooth)


def sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def mid(points):
    return tuple(sum(c) / len(points) for c in zip(*points))


# A thickened skin over a grid of outer points (columns along y, rows up the section): outer faces white, inner shaded, all four rims closed.
def skin(outer, inner, normals, rims):
    cols, rows = len(outer), len(outer[0])
    for j in range(cols - 1):
        for k in range(rows - 1):
            o = [outer[j][k], outer[j + 1][k], outer[j + 1][k + 1], outer[j][k + 1]]
            i = [inner[j][k], inner[j + 1][k], inner[j + 1][k + 1], inner[j][k + 1]]
            n = mid([normals[j][k], normals[j + 1][k + 1]])
            face(o, n, WHITE, smooth=True)
            face(i, tuple(-c for c in n), INSIDE, smooth=True)
        for k, other, open_ in ((0, 1, rims[0]), (rows - 1, rows - 2, rims[1])):
            if not (open_(j) or open_(j + 1)):
                continue
            rim = [outer[j][k], outer[j + 1][k], inner[j + 1][k], inner[j][k]]
            face(rim, sub(mid(rim), mid([outer[j][other], outer[j + 1][other]])), WHITE)
    for j, sign in ((0, -1.0), (cols - 1, 1.0)):
        face(outer[j] + inner[j][::-1], (0.0, sign, 0.0), WHITE)


def strip(s_values, rows, low, high, rims):
    outer, inner, normals = [], [], []
    for s in s_values:
        y = s * REACH
        crest = crest_at(s)
        t0 = math.asin(min(1.0, low(s) / crest))
        t1 = math.asin(min(1.0, high(s) / crest))
        col_o, col_i, col_n = [], [], []
        for k in range(rows + 1):
            th = t0 + (t1 - t0) * k / rows
            p, n = surface(y, th), normal(y, th)
            col_o.append(p)
            col_n.append(n)
            q = [a - SKIN * b for a, b in zip(p, n)]
            col_i.append((q[0], q[1], max(0.0, q[2])))
        outer.append(col_o)
        inner.append(col_i)
        normals.append(col_n)
    skin(outer, inner, normals, rims)


def shell():
    s_values = [-1.0 + 2.0 * j / COLUMNS for j in range(COLUMNS + 1)]

    def eye(j):
        _, a, b, _ = bands(s_values[j])
        return b - a > 1e-6

    def always(j):
        return True

    with kit.welded():
        strip(s_values, FOOT_ROWS, lambda s: bands(s)[0], lambda s: bands(s)[1], (always, eye))
        strip(s_values, RIM_ROWS, lambda s: bands(s)[2], lambda s: bands(s)[3], (eye, always))


# How far out from the axis the body may reach at (y, z) inside both shells, 0 where a shell's crest is too low.
def room(y, z):
    out = math.inf
    for yy in (y, -y):
        crest = crest_at(yy / REACH)
        if z + SKIN + 1.0 > crest:
            return 0.0
        out = min(out, section_x(yy, z + SKIN, crest) - SKIN)
    return out


def ring(z, back, reach, step=1.5):
    a, p = ROUND
    ys = [-reach + step * i for i in range(int(2 * reach / step) + 1)]
    half = []
    for y in ys:
        end = a * max(0.0, 1.0 - abs(y / reach) ** p) ** (1.0 / p)
        half.append(min(room(y, z) - back, end))
    kept = [(y, w) for y, w in zip(ys, half) if w > 1.0]
    right = [(w, y) for y, w in kept]
    left = [(-w, y) for y, w in reversed(kept)]
    return right + left


def body():
    for z0, z1, colour, back, reach in LEVELS:
        points = ring(z1, back, reach)
        kit.prism(points, z0, z1, colour, cap=GLASS if z1 == LEVELS[-1][1] else None)


# White fins standing on the glazed fan at each end, under the deck.
def fans():
    for sign in (1.0, -1.0):
        points = ring(FAN_TOP, LEVELS[0][3], LEVELS[0][4], step=0.5)
        ends = [q for q in points if sign * q[1] > FAN_FROM]
        ends.sort(key=lambda q: math.atan2(q[0], sign * q[1]))
        run = [0.0]
        for q0, q1 in zip(ends, ends[1:]):
            run.append(run[-1] + math.dist(q0, q1))
        count = int(run[-1] / FIN_PITCH)
        for f in range(count + 1):
            u = run[-1] * (f + 0.5) / (count + 1)
            i = min(bisect.bisect_right(run, u), len(ends) - 1)
            x, y = ends[i]
            out = math.atan2(x, sign * y - FAN_FROM * 0.5)
            dx, dy = math.sin(out) * FIN_R, sign * math.cos(out) * FIN_R
            kit.bar((x + dx, y + dy, 0.5), (x + dx, y + dy, FAN_TOP), FIN_R, WHITE, sides=4)


# Dark round windows along the terrace wall where the other shell's eye shows it, on the north-east side toward the south-east end.
def portholes():
    level, z, r, pitch, y0, y1 = PORTHOLES
    _, z1, _, back, reach = LEVELS[level]
    wall = [q for q in ring(z1, back, reach, step=0.5) if q[0] < 0 and y0 <= q[1] <= y1]
    wall.sort(key=lambda q: q[1])
    run = [0.0]
    for q0, q1 in zip(wall, wall[1:]):
        run.append(run[-1] + math.dist(q0, q1))
    for f in range(int(run[-1] / pitch)):
        i = bisect.bisect_right(run, (f + 0.5) * pitch)
        (xa, ya), (xb, yb) = wall[i - 1], wall[i]
        ox, oy = -(yb - ya), xb - xa
        length = math.hypot(ox, oy)
        ox, oy = ox / length, oy / length
        if ox > 0:
            ox, oy = -ox, -oy
        x, y = (xa + xb) / 2, (ya + yb) / 2
        kit.bar((x - 0.6 * ox, y - 0.6 * oy, z), (x + 0.15 * ox, y + 0.15 * oy, z), r, GLASS, sides=8)


def spine():
    zs = curve(SPINE)
    y0, y1 = SPINE[0][0], SPINE[-1][0]
    count = math.ceil((y1 - y0) / 2.0)
    return [(y0 + (y1 - y0) * i / count, zs(y0 + (y1 - y0) * i / count)) for i in range(count + 1)]


def feather():
    w_at, h_at = curve(BLADE, 1), curve(BLADE, 2)
    pts = spine()
    rings = []
    for i, (y, z) in enumerate(pts):
        a, b = pts[max(0, i - 1)], pts[min(len(pts) - 1, i + 1)]
        ty, tz = b[0] - a[0], b[1] - a[1]
        length = math.hypot(ty, tz)
        uy, uz = -tz / length, ty / length
        w, h = w_at(y), h_at(y)
        section = [(f * w, -0.4 * h * f * f) for f in (-1.0, -0.6, -0.25, 0.0, 0.25, 0.6, 1.0)]
        section += [(f * w, -h + 0.6 * h * f * f - 0.5 * f * f) for f in (0.5, 0.0, -0.5)]
        rings.append([(sx, y + uy * sn, max(0.0, z + uz * sn)) for sx, sn in section])
    n = len(rings[0])
    with kit.welded():
        for r0, r1 in zip(rings, rings[1:]):
            centre = mid(r0 + r1)
            for k in range(n):
                quad = [r0[k], r0[(k + 1) % n], r1[(k + 1) % n], r1[k]]
                colour = WHITE if k < 6 else INSIDE
                face(quad, sub(mid(quad), centre), colour, smooth=True)
    for r, other in ((rings[0], rings[1]), (rings[-1], rings[-2])):
        face(r, sub(mid(r), mid(other)), WHITE)


def post():
    y, half, depth, z0 = POST
    top = curve(SPINE)(y) - curve(BLADE, 2)(y) + 0.3
    kit.box(-half, y - depth / 2, z0, half, y + depth / 2, top, WHITE)


shell()
with kit.frame(turn=180.0):
    shell()
body()
fans()
portholes()
with kit.frame(turn=180.0):
    portholes()
feather()
post()
kit.finish("palau_de_les_arts")
