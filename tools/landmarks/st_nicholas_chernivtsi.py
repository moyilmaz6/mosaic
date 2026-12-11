import math

from mathutils import Vector

import kit

WALL, SHADE, GLASS, BLUE, GOLD, ROOF = "marble", "marble_shade", "glass", "seat_blue_deep", "gold", "brick_vermilion_shade"

HX, HY = 7.15, 7.7
TXO, TYO = 10.91, 11.3
S_END, N_END, E_END, W_END = 14.2, -13.7, 14.2, -14.3
SOCLE, EAVES, RISE, EAVE_OUT = 1.0, 15.0, 3.3, 0.6
TOWER_TOP = 18.25

APSE_R, APSE_EAVES, APSE_RISE = 5.9, 10.0, 3.2
PORCH_HALF, PORCH_DEPTH, PORCH_TOP = 5.85, 2.2, 6.6

BASE, BASE_TOP = 4.4, 18.8
DRUM_R, DRUM_TOP = 3.3, 25.5
DOME_Z, DOME_R, DOME_RISE = 26.4, 3.45, 5.2

SMALL_R, SMALL_Z0, SMALL_Z1 = 1.75, 18.6, 22.6
SMALL_DOME_Z, SMALL_DOME_R, SMALL_DOME_RISE = 23.25, 1.85, 2.3
SLANT = 30.0
TOWERS = [(sx * (HX + TXO) / 2, sy * (HY + TYO) / 2, sx * sy) for sx in (1, -1) for sy in (1, -1)]

ONION = [(1.0, 0.0), (1.035, 0.07), (1.055, 0.18), (1.04, 0.32), (0.97, 0.46), (0.85, 0.59), (0.69, 0.71), (0.51, 0.81), (0.33, 0.89), (0.18, 0.95), (0.08, 0.985), (0.0, 1.0)]
STEP = 0.4


def outline():
    return [(S_END, -HY), (S_END, HY), (TXO, HY), (TXO, TYO), (HX, TYO), (HX, E_END), (-HX, E_END), (-HX, TYO), (-TXO, TYO), (-TXO, HY),
            (N_END, HY), (N_END, -HY), (-TXO, -HY), (-TXO, -TYO), (-HX, -TYO), (-HX, W_END), (HX, W_END), (HX, -TYO), (TXO, -TYO), (TXO, -HY)]


def apse_plan(sign, r=APSE_R, back=0.5):
    yc = E_END if sign > 0 else W_END
    pts = [(r * math.sin(math.radians(b)), yc + sign * r * math.cos(math.radians(b))) for b in (-90 + 36 * k for k in range(6))]
    return [(pts[0][0], yc - sign * back)] + pts + [(pts[-1][0], yc - sign * back)]


def apse_faces(sign, r=APSE_R):
    yc = E_END if sign > 0 else W_END
    pts = [(r * math.sin(math.radians(b)), yc + sign * r * math.cos(math.radians(b))) for b in (-90 + 36 * k for k in range(6))]
    pairs = list(zip(pts, pts[1:]))
    return pairs if sign > 0 else [(b, a) for a, b in pairs]


def porch_frame(south):
    return kit.frame(x=S_END if south else N_END, turn=0.0 if south else 180.0)


def towers():
    for x, y, _ in TOWERS:
        yield x, y, (TXO - HX) / 2, (TYO - HY) / 2


def body():
    kit.prism(outline(), 0.0, EAVES, WALL)
    for x, y, hx, hy in towers():
        kit.box(x - hx, y - hy, EAVES - 1.0, x + hx, y + hy, TOWER_TOP, WALL)
    for sign in (1, -1):
        kit.prism(apse_plan(sign), 0.0, APSE_EAVES, WALL)
    for south in (True, False):
        with porch_frame(south):
            kit.box(-0.3, -PORCH_HALF, 0.0, PORCH_DEPTH, PORCH_HALF, PORCH_TOP, WALL)


def arched(width, sill, crown, u):
    return kit.opening(width, sill, crown - width / 2, crown, u=u, steps=6)


TRIPLE = [(-1.45, 0.85, 11.2), (0.0, 1.05, 11.8), (1.45, 0.85, 11.2)]
TRIPLE_SILL = 9.4


def front_faces():
    yield (S_END, HY), (S_END, -HY)
    yield (N_END, -HY), (N_END, HY)


def tower_faces(x, y, hx, hy):
    sx, sy = (1 if x > 0 else -1), (1 if y > 0 else -1)
    xo, yo = x + sx * hx, y + sy * hy
    if sx > 0:
        yield (xo, y + hy), (xo, y - hy)
    else:
        yield (xo, y - hy), (xo, y + hy)
    if sy > 0:
        yield (x - hx, yo), (x + hx, yo)
    else:
        yield (x + hx, yo), (x - hx, yo)


def cuts():
    for a, b in front_faces():
        with kit.side(a, b) as length:
            for u, w, crown in TRIPLE:
                kit.hole(arched(w, TRIPLE_SILL, crown, length / 2 + u), 0.7, SHADE, GLASS)
    for x, y, hx, hy in towers():
        for k, (a, b) in enumerate(tower_faces(x, y, hx, hy)):
            with kit.side(a, b) as length:
                for sill in (6.2, 11.4):
                    kit.hole(kit.opening(0.55, sill, sill + 1.5, sill + 1.5, u=length / 2), 0.5, SHADE, GLASS)
                if k == 0:
                    kit.hole(kit.opening(1.3, 0.0, 2.4, 3.05, u=length / 2), 0.6, SHADE, GLASS)
    for south in (True, False):
        with porch_frame(south):
            floor = 1.5 if south else 0.9
            with kit.side((PORCH_DEPTH, PORCH_HALF), (PORCH_DEPTH, -PORCH_HALF)) as length:
                for u in (-3.6, 0.0, 3.6):
                    kit.hole(arched(2.3, floor, 5.6, length / 2 + u), 1.7, SHADE, GLASS)
            for a, b in (((PORCH_DEPTH, -PORCH_HALF), (0.0, -PORCH_HALF)), ((0.0, PORCH_HALF), (PORCH_DEPTH, PORCH_HALF))):
                with kit.side(a, b) as length:
                    kit.hole(arched(1.2, floor, 4.6, length / 2), 0.7, SHADE, SHADE)
    for sign in (1, -1):
        for k, (a, b) in enumerate(apse_faces(sign)):
            with kit.side(a, b) as length:
                back = GOLD if k in (1, 2, 3) else GLASS
                kit.hole(arched(1.4, 5.9, 8.4, length / 2), 0.5, SHADE, back)
                if k in (0, 4):
                    kit.hole(kit.opening(0.6, 2.6, 4.0, 4.3, u=length / 2), 0.4, SHADE, GLASS)


def frieze(a, b, z0, z1, pitch=1.05):
    with kit.side(a, b) as length:
        count = max(1, round((length - 0.6) / pitch))
        line = kit.Line((0.3, 0.12), (length - 0.3, 0.12))
        kit.openings(line, count, z0, z1, 0.62, z0 + 0.25, z1 - 0.2, WALL, SHADE, depth=0.14, back=0.1, arch=True)
        kit.box(0.0, -0.05, z1, length, 0.36, z1 + 0.3, WALL)


def ends():
    yield from front_faces()
    yield (-HX, E_END), (HX, E_END)
    yield (HX, W_END), (-HX, W_END)


def walls_dress():
    kit.prism(kit.offset(outline(), 0.12), 0.0, SOCLE, SHADE)
    for sign in (1, -1):
        kit.prism(kit.offset(apse_plan(sign), 0.12), 0.0, SOCLE, SHADE)
    for a, b in ends():
        frieze(a, b, EAVES - 1.85, EAVES - 0.35)
    for sign in (1, -1):
        for a, b in apse_faces(sign):
            frieze(a, b, APSE_EAVES - 1.3, APSE_EAVES - 0.3, pitch=1.2)
    for a, b in front_faces():
        with kit.side(a, b) as length:
            m = length / 2
            kit.box(m - 2.6, -0.05, TRIPLE_SILL - 0.45, m + 2.6, 0.45, TRIPLE_SILL, SHADE)
            for u in (-2.3, -1.85, -1.05, -0.45, 0.45, 1.05, 1.85, 2.3):
                kit.cylinder(0.11, TRIPLE_SILL, TRIPLE_SILL + 0.9, WALL, m + u, 0.28, segments=6)
                kit.box(m + u - 0.16, 0.12, TRIPLE_SILL + 0.9, m + u + 0.16, 0.44, TRIPLE_SILL + 1.08, GOLD)
            kit.box(m - 2.6, -0.05, TRIPLE_SILL + 1.08, m + 2.6, 0.48, TRIPLE_SILL + 1.2, WALL)
            for u, w, crown in TRIPLE:
                kit.surround(arched(w, crown - w / 2 - 0.05, crown, m + u), 0.22, 0.18, WALL)


# A planar roof face, eave p0..p1 and top q0..q1, in `base` with chevron stripes (t0, t1, colour) between fractions of its height.
def tiled(p0, p1, q0, q1, toward, bands, base):
    def point(u, t):
        return Vector(p0).lerp(Vector(q0), t).lerp(Vector(p1).lerp(Vector(q1), t), u)

    at = 0.0
    for t0, t1, colour in bands + [(1.0, 1.0, None)]:
        if t0 > at:
            kit.face([point(0.0, at), point(1.0, at), point(1.0, t0), point(0.0, t0)], toward, base)
        if colour is None:
            break
        rise, width = 0.55 * (t1 - t0), 0.45 * (t1 - t0)
        n = max(1, round((point(1.0, t0) - point(0.0, t0)).length / 2.6))
        us = [k / (2 * n) for k in range(2 * n + 1)]
        low = [point(u, t0 + (rise if k % 2 else 0.0)) for k, u in enumerate(us)]
        high = [point(u, t0 + width + (rise if k % 2 else 0.0)) for k, u in enumerate(us)]
        for k in range(2 * n):
            kit.face([low[k], low[k + 1], high[k + 1], high[k]], toward, colour)
            if k % 2 == 0:
                kit.face([low[k], low[k + 2], low[k + 1]], toward, base)
        kit.face([point(0.0, t1), high[0], high[1]], toward, base)
        kit.face([high[-2], high[-1], point(1.0, t1)], toward, base)
        for k in range(1, 2 * n - 1, 2):
            kit.face([high[k], high[k + 1], high[k + 2]], toward, base)
        at = t1


PATTERN = [(0.3, 0.44, GOLD), (0.6, 0.7, BLUE)]


# A hipped roof over x0..x1, y0..y1 from eaves z, its ridge `rise` up along the longer side, in patterned tiles over a blue fascia.
def hipped(x0, x1, y0, y1, z, rise, bands=PATTERN, base=ROOF):
    kit.box(x0, y0, z - 0.3, x1, y1, z, BLUE)
    along = x1 - x0 >= y1 - y0
    if along:
        h, ym = (y1 - y0) / 2, (y0 + y1) / 2
        r0, r1 = (x0 + h, ym, z + rise), (x1 - h, ym, z + rise)
    else:
        h, xm = (x1 - x0) / 2, (x0 + x1) / 2
        r0, r1 = (xm, y0 + h, z + rise), (xm, y1 - h, z + rise)
    a, b, c, d = (x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)
    if along:
        faces = [(a, b, r0, r1, (0, -1, 1)), (c, d, r1, r0, (0, 1, 1)), (d, a, r0, r0, (-1, 0, 1)), (b, c, r1, r1, (1, 0, 1))]
    else:
        faces = [(b, c, r0, r1, (1, 0, 1)), (d, a, r1, r0, (-1, 0, 1)), (a, b, r0, r0, (0, -1, 1)), (c, d, r1, r1, (0, 1, 1))]
    for p0, p1, q0, q1, toward in faces:
        tiled(p0, p1, q0, q1, toward, bands, base)


def apse_roof(sign):
    yc = E_END if sign > 0 else W_END
    plan = apse_plan(sign, APSE_R + 0.5, 0.2)
    kit.prism(plan, APSE_EAVES - 0.3, APSE_EAVES, BLUE)
    apex = (0.0, yc, APSE_EAVES + APSE_RISE)
    ring = plan[1:-1]
    for p, q in zip(ring, ring[1:]):
        mid = ((p[0] + q[0]) / 2, (p[1] + q[1]) / 2)
        toward = (mid[0], mid[1] - yc, 1.5)
        tiled((*p, APSE_EAVES), (*q, APSE_EAVES), apex, apex, toward, PATTERN, ROOF)
    cross(0.0, yc + sign * 0.25, apex[2] - 0.3, 1.6, 0.16)


def roofs():
    o = EAVE_OUT
    hipped(N_END - o, S_END + o, -HY - o, HY + o, EAVES, RISE)
    hipped(-HX - o, HX + o, W_END - o, E_END + o, EAVES, RISE)
    for sign in (1, -1):
        apse_roof(sign)


def porch(south):
    floor = 1.5 if south else 0.9
    steps = 8 if south else 5
    with porch_frame(south):
        d, h = PORCH_DEPTH, PORCH_HALF
        kit.box(-0.3, -h - 0.1, 0.0, d + 0.1, h + 0.1, floor, SHADE)
        kit.box(-0.3, -h - 0.1, PORCH_TOP - 0.55, d + 0.12, h + 0.12, PORCH_TOP, GOLD)
        hipped(-0.3, d + 0.5, -h - 0.4, h + 0.4, PORCH_TOP, 1.1, [], BLUE)
        for pier in (-5.4, -1.8, 1.8, 5.4):
            for dy in (-0.3, 0.3):
                y = pier + dy
                if abs(y) > h - 0.05:
                    continue
                kit.box(d - 0.05, y - 0.22, floor, d + 0.4, y + 0.22, floor + 0.5, WALL)
                kit.cylinder(0.17, floor + 0.5, 4.3, WALL, d + 0.18, y, segments=8)
                kit.box(d - 0.05, y - 0.24, 4.3, d + 0.42, y + 0.24, 4.6, GOLD)
        run = 0.36
        width = h + 0.4
        for k in range(steps):
            kit.box(d + 0.1 + run * k, -width, 0.0, d + 0.1 + run * (k + 1), width, floor * (steps - k) / steps, SHADE)
        for sy in (-1, 1):
            y0, y1 = sorted((sy * width, sy * (width + 0.7)))
            reach = d + 0.1 + run * steps
            kit.prism([(d, 0.0), (reach + 0.2, 0.0), (reach + 0.2, 0.7), (d + 0.6, floor + 0.6), (d, floor + 0.6)], y0, y1, SHADE, axis="y")


def gables(x, y, hx, hy, z, rise, depth=0.35):
    for turn, half, reach in ((0.0, hx, hy), (90.0, hy, hx), (180.0, hx, hy), (270.0, hy, hx)):
        with kit.frame(x, y, turn=turn):
            kit.prism([(-half, z), (half, z), (0.0, z + rise)], reach - depth, reach + 0.05, WALL, axis="y")


def tower_top(x, y, hx, hy):
    kit.box(x - hx - 0.2, y - hy - 0.2, TOWER_TOP - 0.35, x + hx + 0.2, y + hy + 0.2, TOWER_TOP, WALL)
    kit.box(x - hx, y - hy, TOWER_TOP, x + hx, y + hy, SMALL_Z0, WALL)
    gables(x, y, hx, hy, TOWER_TOP, 1.0)


def central_base():
    b = BASE
    kit.box(-b, -b, EAVES, b, b, BASE_TOP, WALL)
    kit.box(-b - 0.2, -b - 0.2, BASE_TOP - 0.35, b + 0.2, b + 0.2, BASE_TOP, WALL)
    gables(0.0, 0.0, b - 0.6, b - 0.6, BASE_TOP, 1.0, depth=0.3)
    kit.openings(kit.Polygon(4.05, 8, start=22.5), 24, BASE_TOP, BASE_TOP + 0.95, 0.3, BASE_TOP + 0.15, BASE_TOP + 0.7, WALL, SHADE, depth=0.25, back=0.2)
    kit.prism(kit.trace(kit.Polygon(4.2, 8, start=22.5)), BASE_TOP + 0.95, BASE_TOP + 1.15, WALL)


def central_drum():
    arc = kit.Arc(DRUM_R)
    kit.openings(arc, 12, BASE_TOP, DRUM_TOP, 0.8, BASE_TOP + 1.3, DRUM_TOP - 0.8, WALL, GLASS, depth=0.55, back=0.6, arch=True)
    for k in range(12):
        t = 360.0 * k / 12
        with kit.frame(DRUM_R * math.sin(math.radians(t)), DRUM_R * math.cos(math.radians(t)), turn=t):
            kit.box(-0.22, -0.3, BASE_TOP, 0.22, 0.2, DRUM_TOP, WALL)
    flare(0.0, 0.0, DRUM_R + 0.1, DRUM_TOP, 0.9, DOME_Z - DRUM_TOP - 0.2, 0.2, 48)
    dome(0.0, 0.0, DOME_Z, DOME_R, DOME_RISE, 16, [(2, 18, 0.0), (4, 14, 0.5), (6, 10, 0.0), (8, 6, 0.5)], 0.22)
    top = DOME_Z + DOME_RISE
    knob(0.0, 0.0, top - 0.1, 0.45)
    cross(0.0, 0.0, top + 0.7, 2.4, 0.26)


# The bell-shaped cornice under a dome: from radius r at z curving out by `out` over `rise`, then a lip.
def flare(x, y, r, z, out, rise, lip, segments):
    profile = [(r - 0.1, z)] + [(r + out * (i / 5) ** 2, z + rise * i / 5) for i in range(1, 6)]
    kit.lathe(profile + [(r + out, z + rise + lip), (0.0, z + rise + lip)], WALL, x, y, segments=segments)


def dome(x, y, z, r, rise, ribs, star_rows, star):
    profile = [(r * p, z + rise * q) for p, q in ONION]
    kit.lathe(profile, BLUE, x, y, segments=40)
    kit.ribs(profile[:-2], ribs, 0.1 if r < 2.5 else 0.16, 0.05, BLUE, x, y, start=180.0 / ribs)
    stars(x, y, profile, star_rows, star)


def knob(x, y, z, r):
    kit.lathe([(0.35 * r, z), (0.6 * r, z + 0.3 * r), (r, z + 0.9 * r), (0.85 * r, z + 1.35 * r), (0.35 * r, z + 1.6 * r), (0.0, z + 1.7 * r)], GOLD, x, y, segments=12)


# Gilt stars on a revolved profile: rows of (profile index, count, phase).
def stars(x, y, profile, rows, size, lift=0.1):
    for i, count, phase in rows:
        r, z = profile[i]
        a, b = profile[i - 1], profile[i + 1]
        tr, tz = b[0] - a[0], b[1] - a[1]
        n = math.hypot(tr, tz)
        nr, nz = tz / n, -tr / n
        for k in range(count):
            t = 2 * math.pi * (k + phase) / count
            radial = Vector((math.sin(t), math.cos(t), 0.0))
            around = Vector((math.cos(t), -math.sin(t), 0.0))
            normal = radial * nr + Vector((0.0, 0.0, nz))
            up = Vector((0.0, 0.0, nr)) - radial * nz
            c = Vector((x, y, z)) + radial * r - normal * 0.04
            tip = c + normal * (lift + 0.04)
            corners = [c + up * size, c + around * size, c - up * size, c - around * size]
            for p, q in zip(corners, corners[1:] + corners[:1]):
                kit.face([p, q, tip], normal + (p + q - 2 * c).normalized(), GOLD)


# An Orthodox cross h tall from z, its bars t thick, its arms across x.
def cross(x, y, z, h, t):
    kit.box(x - t / 2, y - t / 2, z, x + t / 2, y + t / 2, z + h, GOLD)
    kit.box(x - 0.26 * h, y - t / 2, z + 0.66 * h - t / 2, x + 0.26 * h, y + t / 2, z + 0.66 * h + t / 2, GOLD)
    kit.box(x - 0.14 * h, y - t / 2, z + 0.86 * h - t / 2, x + 0.14 * h, y + t / 2, z + 0.86 * h + t / 2, GOLD)
    kit.bar((x - 0.17 * h, y, z + 0.36 * h), (x + 0.17 * h, y, z + 0.26 * h), t / 2, GOLD)


# A round drum whose `count` windows and the ribs between them run up a helix slanting `slant` degrees, `hand` +1 or -1.
def twisted_drum(cx, cy, z0, z1, r, count, window, hand, slant=SLANT, depth=0.45, rib=(0.36, 0.2)):
    width, sill, spring = window
    lean = hand * math.tan(math.radians(slant)) / r
    mid = (z0 + z1) / 2

    def turn(s, z):
        return s / r + lean * (z - mid)

    def at(s, z, d):
        t = turn(s, z)
        return (cx + (r + d) * math.sin(t), cy + (r + d) * math.cos(t), z)

    def radial(s, z):
        t = turn(s, z)
        return Vector((math.sin(t), math.cos(t), 0.0))

    def along(s, z):
        t = turn(s, z)
        return Vector((math.cos(t), -math.sin(t), 0.0))

    def patch(sa, sb, bottom, top, d, paint):
        rows = max(1, math.ceil(max(top[0] - bottom[0], top[1] - bottom[1]) / STEP))
        cols = max(1, math.ceil((sb - sa) / STEP))
        for i in range(cols):
            for j in range(rows):
                corners = []
                for a, b in ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)):
                    f = a / cols
                    lo = bottom[0] + (bottom[1] - bottom[0]) * f
                    hi = top[0] + (top[1] - top[0]) * f
                    corners.append((sa + (sb - sa) * f, lo + (hi - lo) * b / rows))
                sm, zm = sum(c[0] for c in corners) / 4, sum(c[1] for c in corners) / 4
                kit.face([at(s, z, d) for s, z in corners], radial(sm, zm), paint, smooth=True)

    def cheek(s, za, zb, d0, d1, toward, paint):
        rows = max(1, math.ceil((zb - za) / STEP))
        for j in range(rows):
            a, b = za + (zb - za) * j / rows, za + (zb - za) * (j + 1) / rows
            kit.face([at(s, a, d0), at(s, a, d1), at(s, b, d1), at(s, b, d0)], along(s, (a + b) / 2) * toward, paint)

    bay = 2 * math.pi * r / count
    half, steps = width / 2, 6
    rib_w, rib_out = rib
    with kit.welded():
        for k in range(count):
            s0 = k * bay
            uc = s0 + bay / 2
            arch = [(uc - half * math.cos(math.pi * i / steps), spring + half * math.sin(math.pi * i / steps)) for i in range(steps + 1)]
            patch(s0 + rib_w / 2, arch[0][0], (z0, z0), (z1, z1), 0.0, WALL)
            patch(arch[-1][0], s0 + bay - rib_w / 2, (z0, z0), (z1, z1), 0.0, WALL)
            for (sa, za), (sb, zb) in zip(arch, arch[1:]):
                patch(sa, sb, (z0, z0), (sill, sill), 0.0, WALL)
                patch(sa, sb, (za, zb), (z1, z1), 0.0, WALL)
                patch(sa, sb, (sill, sill), (za, zb), -depth, GLASS)
                n = Vector((zb - za, sa - sb))
                toward = along((sa + sb) / 2, (za + zb) / 2) * n.x + Vector((0.0, 0.0, n.y))
                kit.face([at(sa, za, 0.0), at(sb, zb, 0.0), at(sb, zb, -depth), at(sa, za, -depth)], toward, GLASS)
            cheek(arch[0][0], sill, spring, 0.0, -depth, 1.0, GLASS)
            cheek(arch[-1][0], sill, spring, 0.0, -depth, -1.0, GLASS)
            cols = max(1, math.ceil(width / STEP))
            for i in range(cols):
                sa, sb = arch[0][0] + width * i / cols, arch[0][0] + width * (i + 1) / cols
                kit.face([at(sa, sill, 0.0), at(sb, sill, 0.0), at(sb, sill, -depth), at(sa, sill, -depth)], (0.0, 0.0, 1.0), SHADE)
            patch(s0 - rib_w / 2, s0 + rib_w / 2, (z0, z0), (z1, z1), rib_out, WALL)
            cheek(s0 - rib_w / 2, z0, z1, 0.0, rib_out, -1.0, WALL)
            cheek(s0 + rib_w / 2, z0, z1, 0.0, rib_out, 1.0, WALL)


def small_tower(x, y, hand):
    twisted_drum(x, y, SMALL_Z0, SMALL_Z1, SMALL_R, 6, (0.6, SMALL_Z0 + 0.6, SMALL_Z1 - 0.75), hand)
    flare(x, y, SMALL_R + 0.05, SMALL_Z1, 0.6, SMALL_DOME_Z - SMALL_Z1 - 0.15, 0.15, 32)
    dome(x, y, SMALL_DOME_Z, SMALL_DOME_R, SMALL_DOME_RISE, 10, [(2, 9, 0.0), (5, 6, 0.5)], 0.17)
    top = SMALL_DOME_Z + SMALL_DOME_RISE
    knob(x, y, top - 0.05, 0.25)
    cross(x, y, top + 0.35, 1.5, 0.17)


def chimney():
    kit.box(-0.8, E_END - 0.4, APSE_EAVES, 0.8, E_END + 1.2, 20.5, WALL)
    kit.box(-0.95, E_END - 0.55, 20.5, 0.95, E_END + 1.35, 20.9, SHADE)


kit.carve(body, cuts)
walls_dress()
roofs()
for south in (True, False):
    porch(south)
for x, y, hx, hy in towers():
    tower_top(x, y, hx, hy)
for x, y, hand in TOWERS:
    small_tower(x, y, hand)
central_base()
central_drum()
chimney()

kit.finish("st_nicholas_chernivtsi")
