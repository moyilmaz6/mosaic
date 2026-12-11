import math

import kit

from mathutils import Vector

BRICK, TRIM, TILE, GREEN, BLUE, SLATE = "brick_vermilion", "marble", "brick_vermilion_shade", "emerald", "sky", "glass"

PLINTH, DEPTH, BACK = 1.0, 0.6, 0.4
WALL = DEPTH + BACK


def area(poly):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(poly, poly[1:] + poly[:1])) / 2


# A tile pattern: lozenges w across and h tall in z, each side cut at `cuts` (fractions from 0), its cells painted paint(na, ma, nb, mb) by period and cut along both diagonals.
class Carpet:
    def __init__(self, w, h, cuts, paint):
        self.w, self.h, self.cuts, self.paint = w, h, cuts, paint

    def lines(self, lo, hi):
        out = []
        for n in range(math.floor(lo) - 1, math.ceil(hi) + 1):
            out += [(n + c, n, m) for m, c in enumerate(self.cuts)]
        return out


# A convex roof plane through pts, laid with a carpet.
def tiled(pts, carpet):
    w, h = carpet.w, carpet.h
    pts = [Vector(p) for p in pts]
    n = (pts[1] - pts[0]).cross(pts[2] - pts[0]).normalized()
    if n.z < 0:
        n = -n
    es = Vector((-n.y, n.x, 0.0)).normalized()
    if es.x + 0.001 * es.y < 0:
        es = -es
    et = n.cross(es)
    if et.z < 0:
        et = -et
    p0 = pts[0]

    def lift(s, z):
        return tuple(p0 + es * (s - p0.dot(es)) + et * ((z - p0.z) / et.z))

    poly = [(p.dot(es), p.z) for p in pts]
    if area(poly) < 0:
        poly = poly[::-1]
    s0, s1 = min(p[0] for p in poly), max(p[0] for p in poly)
    z0, z1 = min(p[1] for p in poly), max(p[1] for p in poly)
    rows = carpet.lines(z0 / h - s1 / w, z1 / h - s0 / w)
    cols = carpet.lines(z0 / h + s0 / w, z1 / h + s1 / w)
    with kit.welded():
        for (a0, na, ma), (a1, _, _) in zip(rows, rows[1:]):
            for (b0, nb, mb), (b1, _, _) in zip(cols, cols[1:]):
                cell = [((b - a) / 2 * w, (a + b) / 2 * h) for a, b in ((a0, b0), (a0, b1), (a1, b1), (a1, b0))]
                for p, q in zip(poly, poly[1:] + poly[:1]):
                    cell = kit.clip(cell, p, q)
                    if not cell:
                        break
                if cell and abs(area(cell)) > 1e-3:
                    kit.face([lift(s, z) for s, z in cell], tuple(n), carpet.paint(na, ma, nb, mb))


# A net of thin `line` lozenges w across on TILE, the lozenges of every `every`-th row filled with `fill`.
def net(w, h, line, fill=None, every=3):
    def paint(na, ma, nb, mb):
        if ma == 0 or mb == 0:
            return TRIM
        return fill if fill and (na + nb) % every == 0 else TILE

    return Carpet(w, h, [0.0, line], paint)


# Rows of lozenges w across on TILE, the top edges of every `every`-th row a zigzag of `line`, the rows between filled with `fill`.
def chevrons(w, h, line, every, fill=None):
    def paint(na, ma, nb, mb):
        rows = set()
        if ma == 0:
            rows.add(na - 1 + nb)
        if mb == 0:
            rows.add(na + nb - 1)
        if ma == 0 and mb == 0:
            rows.add(na + nb - 2)
        if any(r % every == 0 for r in rows):
            return TRIM
        if fill and ma == 1 and mb == 1 and (na + nb) % every == every // 2:
            return fill
        return TILE

    return Carpet(w, h, [0.0, line], paint)


# A gabled roof over x0..x1, y0..y1 from z, its ridge `rise` up along `along`; ends lists which gable ends ("lo", "hi") get a brick face.
def roof(x0, x1, y0, y1, z, rise, along, carpet, ends=("lo", "hi")):
    if along == "x":
        ym = (y0 + y1) / 2
        tiled([(x0, y0, z), (x1, y0, z), (x1, ym, z + rise), (x0, ym, z + rise)], carpet)
        tiled([(x0, y1, z), (x1, y1, z), (x1, ym, z + rise), (x0, ym, z + rise)], carpet)
        for end, x, s in (("lo", x0, -1), ("hi", x1, 1)):
            if end in ends:
                kit.face([(x, y0, z), (x, y1, z), (x, ym, z + rise)], (s, 0, 0), BRICK)
    else:
        xm = (x0 + x1) / 2
        tiled([(x0, y0, z), (x0, y1, z), (xm, y1, z + rise), (xm, y0, z + rise)], carpet)
        tiled([(x1, y0, z), (x1, y1, z), (xm, y1, z + rise), (xm, y0, z + rise)], carpet)
        for end, y, s in (("lo", y0, -1), ("hi", y1, 1)):
            if end in ends:
                kit.face([(x0, y, z), (x1, y, z), (xm, y, z + rise)], (0, s, 0), BRICK)


# A pyramid roof over a square from z, its four faces tiled.
def pyramid(x0, x1, y0, y1, z, rise, carpet):
    top = ((x0 + x1) / 2, (y0 + y1) / 2, z + rise)
    corners = [(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)]
    for a, b in zip(corners, corners[1:] + corners[:1]):
        tiled([a, b, top], carpet)
    for a in corners:
        kit.bar(a, top, 0.25, TRIM, capped=False)


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x0, y1), (x1, y1), (x1, y0)]


# The faces of a rectangle as (a, b) with the outside on the left; `skip` names faces left plain ("s", "w", "n", "e" for -y, -x, +y, +x).
def faces(x0, y0, x1, y1):
    return {"w": ((x0, y0), (x0, y1)), "n": ((x0, y1), (x1, y1)), "e": ((x1, y1), (x1, y0)), "s": ((x1, y0), (x0, y0))}


# A dark recess sill..head along the face a..b behind n windows `width` wide: brick piers between, a stone sill.
def recess(a, b, sill, head, width, n):
    with kit.side(a, b) as length:
        bay = length / n
        y = -WALL + 0.02
        kit.face([(0.0, y, sill), (length, y, sill), (length, y, head), (0.0, y, head)], (0, 1, 0), SLATE)
        kit.face([(0.0, -WALL, sill), (length, -WALL, sill), (length, 0.0, sill), (0.0, 0.0, sill)], (0, 0, 1), TRIM)
        kit.face([(0.0, -WALL, head), (length, -WALL, head), (length, 0.0, head), (0.0, 0.0, head)], (0, 0, -1), BRICK)
        for k in range(n + 1):
            u0, u1 = max(0.0, k * bay - (bay - width) / 2), min(length, k * bay + (bay - width) / 2)
            kit.face([(u0, 0.0, sill), (u1, 0.0, sill), (u1, 0.0, head), (u0, 0.0, head)], (0, 1, 0), BRICK)
            for u, side in ((u0, -1), (u1, 1)):
                kit.face([(u, -WALL, sill), (u, 0.0, sill), (u, 0.0, head), (u, -WALL, head)], (side, 0, 0), TILE)


# The wall of the face a..b from z0 to z1 with rows of windows (sill, head, width, pitch): round-headed openings when arched, else a recess behind piers.
def facade(a, b, z0, z1, rows, arched=False):
    length = math.dist(a, b)
    z = z0
    for sill, head, width, pitch in rows:
        n = max(1, round(length / pitch))
        if sill > z:
            kit.strip([a, b], -WALL, 0.0, z, sill, BRICK)
        if arched:
            top = head + 0.4
            kit.openings(kit.Line(a, b), n, sill, top, width, sill, head, BRICK, SLATE, depth=DEPTH, back=BACK, arch=True, segments=3)
        else:
            top = head
            recess(a, b, sill, head, width, n)
        z = top
    if z < z1:
        kit.strip([a, b], -WALL, 0.0, z, z1, BRICK)


# A brick range over a rectangle to `eaves`: a stone plinth, the window rows on the faces in `sides` (round-headed on those in `arched`), sill courses and a cornice.
def range_(x0, y0, x1, y1, eaves, rows, sides="swne", arched="", cornice=True):
    kit.prism(kit.offset(rect(x0, y0, x1, y1), -WALL), 0.0, eaves, BRICK)
    for key, (a, b) in faces(x0, y0, x1, y1).items():
        if key in sides and math.dist(a, b) >= 3.0:
            facade(a, b, 0.0, eaves, rows, key in arched)
        else:
            kit.strip([a, b], -WALL, 0.0, 0.0, eaves, BRICK)
    ring = rect(x0, y0, x1, y1)
    mid = ((ring[0][0] + ring[1][0]) / 2, (ring[0][1] + ring[1][1]) / 2)
    line = [mid] + ring[1:] + ring[:1] + [mid]
    kit.strip(line, -0.1, 0.15, 0.0, PLINTH, TRIM)
    for sill, *_ in rows[1:]:
        kit.strip(line, -0.1, 0.15, sill - 0.35, sill, TRIM)
    if cornice:
        kit.strip(line, -0.1, 0.45, eaves - 0.6, eaves, TRIM)


# Merlons along the face a..b (outside on the left) from z.
def crenel(a, b, z, height=1.4, pitch=2.0, width=1.0):
    kit.merlons(kit.Line(a, b), pitch, z, height, width, 0.7, BRICK, offset=0.2)


# A stepped gable on the face a..b (outside on the left) from z: `steps` a side up to `top`, a small crenellated turret on every step.
def stepped(a, b, z, top, steps, cap=1.4):
    with kit.side(a, b) as length:
        width = length / (2 * steps + 1)
        rise = (top - z) / (steps + 1)
        outline = [(0.0, z)]
        for k in range(steps):
            zk = z + rise * (k + 1)
            outline += [(k * width, zk), ((k + 1) * width, zk)]
        outline += [(steps * width, top), ((steps + 1) * width, top)]
        for k in reversed(range(steps)):
            zk = z + rise * (k + 1)
            outline += [(length - (k + 1) * width, zk), (length - k * width, zk)]
        outline.append((length, z))
        heads = [((k + 0.5) * width, z + rise * (k + 1)) for k in range(steps)]
        heads += [(length - u, zk) for u, zk in heads] + [(length / 2, top)]
        kit.prism(outline, -0.9, 0.0, BRICK, axis="y")
        for u, zk in heads:
            half = min(0.8, width / 2 - 0.15)
            kit.box(u - half, -0.95, zk, u + half, 0.1, zk + cap, BRICK)
            kit.box(u - half - 0.15, -1.05, zk + cap, u + half + 0.15, 0.2, zk + cap + 0.35, TRIM)
            kit.needle(u, -0.42, zk + cap + 0.35, zk + cap + 1.3, half * 0.9, BRICK, sides=4)


# A round drum with a ribbed dome, standing on (x, y, z): the drum `drum` tall, the dome `rise` high, a cross on top.
def cupola(x, y, z, r, drum, rise, colour=BRICK, dome=SLATE, windows=0, cross=1.6, segments=16):
    zd = z + drum
    if windows:
        kit.openings(kit.Polygon(r / math.cos(math.pi / windows), windows, start=180.0 / windows, x=x, y=y), windows, z, zd, 2 * r * math.sin(math.pi / windows) * 0.5, z + 0.25 * drum, zd - 0.12 * drum, colour, SLATE, depth=0.3, back=0.3, arch=True, segments=3)
    else:
        kit.cylinder(r, z, zd, colour, x, y, segments=segments)
    kit.lathe([(r + 0.25, zd), (r + 0.25, zd + 0.35)], TRIM, x, y, segments=segments)
    profile = [(r * math.cos(0.5 * math.pi * k / 6), zd + 0.35 + rise * math.sin(0.5 * math.pi * k / 6)) for k in range(7)]
    kit.lathe([(r + 0.05, zd + 0.35)] + profile[1:], dome, x, y, segments=segments)
    top = zd + 0.35 + rise
    if cross:
        kit.box(x - 0.1, y - 0.1, top - 0.1, x + 0.1, y + 0.1, top + cross, SLATE)
        kit.box(x - 0.45, y - 0.1, top + 0.6 * cross, x + 0.45, y + 0.1, top + 0.6 * cross + 0.2, SLATE)


ROOF_R = net(4.4, 3.2, 0.24, BLUE, 3)
ROOF_M = net(4.0, 3.0, 0.26, GREEN, 2)
ROOF_S = chevrons(4.4, 3.0, 0.26, 3, GREEN)

R_EAVES, R_RIDGE, RIS_EAVES, RIS_RIDGE = 15.0, 25.0, 17.0, 30.0
R_GROUND = (1.4, 5.6, 1.7, 4.0)
R_FIRST = (7.6, 12.6, 1.9, 4.0)
WINGS = ((-54.9, -38.7), (38.5, 54.7))
CHAPEL = [(-54.9, -85.2), (-60.9, -85.2), (-60.9, -81.3), (-63.4, -81.3), (-65.6, -79.7), (-65.6, -76.8), (-63.4, -75.5), (-60.9, -75.5), (-60.9, -71.8), (-54.9, -71.8)]
TOWER_C = (-46.8, -78.4)


def residence():
    for x0, x1 in ((-38.7, -9.5), (9.4, 38.5)):
        range_(x0, -95.2, x1, -72.9, R_EAVES, [R_GROUND, R_FIRST], sides="sn", arched="n")
        for a, b in (((x0, -72.9), (x1, -72.9)), ((x1, -95.2), (x0, -95.2))):
            crenel(a, b, R_EAVES)
    roof(-46.8, 0.0, -95.2, -72.9, R_EAVES, R_RIDGE - R_EAVES, "x", ROOF_R, ends=())
    roof(0.0, 46.6, -95.2, -72.9, R_EAVES, R_RIDGE - R_EAVES, "x", ROOF_R, ends=())
    for x0, x1 in WINGS:
        outer, inner = ("w", "e") if x0 < 0 else ("e", "w")
        range_(x0, -72.9, x1, -52.0, R_EAVES, [R_GROUND, R_FIRST], sides="wne", arched="n" + inner)
        range_(x0, -105.4, x1, -72.9, R_EAVES, [R_GROUND, R_FIRST], sides="s" + outer)
        for a, b in (((x0, -105.4), (x0, -52.0)), ((x1, -52.0), (x1, -105.4))):
            crenel(a, b, R_EAVES)
        roof(x0, x1, -105.4, -52.0, R_EAVES, R_RIDGE - R_EAVES, "y", ROOF_R, ends=())
        stepped((x0, -52.0), (x1, -52.0), R_EAVES, 27.5, 3)
        stepped((x1, -105.4), (x0, -105.4), R_EAVES, 26.5, 3)
    range_(-9.5, -95.2, 9.4, -66.3, RIS_EAVES, [R_GROUND, R_FIRST, (14.0, 15.8, 1.2, 2.7)], sides="sn", arched="n")
    roof(-9.5, 9.4, -95.2, -66.3, RIS_EAVES, RIS_RIDGE - RIS_EAVES, "y", ROOF_R, ends=())
    stepped((-9.5, -66.3), (9.4, -66.3), RIS_EAVES, 34.5, 3, cap=1.8)
    stepped((9.4, -95.2), (-9.5, -95.2), RIS_EAVES, 32.5, 3, cap=1.8)
    portico()
    chapel()


def portico():
    x0, x1, y0, y1, top = -6.4, 6.6, -66.6, -61.7, 7.0
    kit.box(x0 + 0.8, y0, 0.0, x1 - 0.8, y1 - 0.8, top, SLATE)
    with kit.side((x0, y1), (x1, y1)) as length:
        kit.openings(kit.Line((0.0, 0.0), (length, 0.0)), 3, 0.0, top - 0.8, 2.8, 0.0, 5.6, TRIM, SLATE, depth=0.6, back=0.2, arch=True, segments=4)
    for a, b in (((x0, y0), (x0, y1)), ((x1, y1), (x1, y0))):
        kit.openings(kit.Line(a, b), 1, 0.0, top - 0.8, 2.4, 0.0, 5.2, TRIM, SLATE, depth=0.6, back=0.2, arch=True, segments=4)
    kit.box(x0 - 0.2, y0, top - 0.8, x1 + 0.2, y1 + 0.2, top, TRIM)
    line = [(x0, y0), (x0, y1), (x1, y1), (x1, y0)]
    kit.strip(line, -0.35, 0.0, top, top + 1.1, TRIM)


def chapel():
    kit.prism(CHAPEL, 0.0, 13.0, BRICK)
    kit.strip(CHAPEL, -0.1, 0.4, 12.4, 13.0, TRIM)
    kit.prism(kit.offset(CHAPEL, -0.6), 13.0, 15.5, TILE)
    x, y = TOWER_C
    kit.box(x - 3.4, y - 3.4, R_EAVES, x + 3.4, y + 3.4, 25.0, BRICK)
    for sx in (-1, 1):
        for sy in (-1, 1):
            kit.box(x + sx * 3.4 - 0.6, y + sy * 3.4 - 0.6, 23.0, x + sx * 3.4 + 0.6, y + sy * 3.4 + 0.6, 26.6, BRICK)
            kit.box(x + sx * 3.4 - 0.75, y + sy * 3.4 - 0.75, 26.6, x + sx * 3.4 + 0.75, y + sy * 3.4 + 0.75, 27.0, TRIM)
    kit.prism(kit.trace(kit.Polygon(3.9, 8, start=22.5, x=x, y=y)), 25.0, 25.6, TRIM)
    octagon = kit.Polygon(3.0, 8, start=22.5, x=x, y=y)
    kit.openings(octagon, 8, 25.6, 31.4, 1.1, 26.4, 30.6, TRIM, SLATE, depth=0.4, back=0.5, arch=True, segments=3)
    kit.prism(kit.trace(kit.Polygon(3.35, 8, start=22.5, x=x, y=y)), 31.4, 32.0, TRIM)
    profile = [(3.1 * math.cos(0.5 * math.pi * k / 8), 32.0 + 3.6 * math.sin(0.5 * math.pi * k / 8)) for k in range(9)]
    kit.lathe(profile[:-1] + [(0.9, 35.4)], SLATE, x, y, segments=16)
    kit.ribs(profile[:7], 8, 0.25, 0.12, TRIM, x, y, start=22.5)
    kit.prism(kit.trace(kit.Polygon(0.95, 8, start=22.5, x=x, y=y)), 35.3, 37.0, TRIM)
    cupola(x, y, 37.0, 0.95, 0.01, 0.9, dome=SLATE, cross=1.6, segments=8)


M_EAVES = 12.5
M_GROUND = (1.4, 5.0, 1.5, 3.6)
M_FIRST = (6.9, 10.9, 1.6, 3.6)
TOWER_M = (-44.6, -4.0, -36.9, 3.6)


def monastery():
    range_(-52.6, -18.9, -39.5, 18.9, M_EAVES, [M_GROUND, M_FIRST], sides="we")
    roof(-52.6, -39.5, -26.15, 25.65, M_EAVES, 7.0, "y", ROOF_M, ends=())
    for y0, y1 in ((-33.4, -18.9), (18.9, 32.4)):
        range_(-58.8, y0, -38.7, y1, M_EAVES, [M_GROUND, M_FIRST], sides="swe" if y0 < 0 else "nwe")
        roof(-58.8, -38.7, y0, y1, M_EAVES, 8.5, "x", ROOF_M, ends=("lo",))
        stepped((-38.7, y1), (-38.7, y0), M_EAVES, 24.0, 2)
        x, y = -38.7 - 0.45, (y0 + y1) / 2
        cupola(x, y, 25.6, 0.9, 1.2, 1.0, cross=1.0, segments=10)
    clock_tower()


def clock_tower():
    x0, y0, x1, y1 = TOWER_M
    xm, ym = (x0 + x1) / 2, (y0 + y1) / 2
    range_(x0, y0, x1, y1, 19.0, [(0.3, 5.4, 2.2, 9.0), (7.6, 12.0, 2.6, 9.0), (14.0, 17.4, 1.0, 2.5)], sides="wne")
    kit.box(x1 - 0.1, ym - 2.0, 7.0, x1 + 1.0, ym + 2.0, 7.4, TRIM)
    stage = (x0 + 0.5, y0 + 0.5, x1 - 0.5, y1 - 0.5)
    kit.box(*stage[:2], 19.0, *stage[2:], 24.5, BRICK)
    kit.prism(kit.offset(rect(*stage), 0.4), 24.5, 25.0, TRIM)
    for sx, x in ((-1, stage[0]), (1, stage[2])):
        for sy, y in ((-1, stage[1]), (1, stage[3])):
            kit.box(x - 0.55, y - 0.55, 18.4, x + 0.55, y + 0.55, 27.0, BRICK)
            kit.box(x - 0.7, y - 0.7, 27.0, x + 0.7, y + 0.7, 27.4, TRIM)
    for a, b in faces(*stage).values():
        with kit.side(a, b) as length:
            kit.prism(kit.trace(kit.Polygon(1.35, 16, x=length / 2, y=21.8)), -0.05, 0.25, TRIM, axis="y")
            kit.prism(kit.trace(kit.Polygon(0.35, 6, x=length / 2, y=21.8)), 0.2, 0.32, SLATE, axis="y")
    kit.cylinder(2.4, 25.0, 29.0, BRICK, xm, ym, segments=16)
    kit.lathe([(2.4, 29.0), (2.85, 29.6), (2.85, 30.2), (2.5, 30.2)], TRIM, xm, ym, segments=16)
    cupola(xm, ym, 30.2, 2.45, 0.01, 2.4, cross=1.8)


S_EAVES, S_RIDGE = 13.5, 21.0
S_GROUND = (1.6, 5.2, 1.6, 3.8)
S_FIRST = (7.2, 11.8, 1.8, 3.8)
CHURCH = (40.4, -9.5, 59.6, 9.7)
DOME = (50.0, 0.1)


def seminary():
    for y0, y1, x1, ridge in ((-33.2, -18.7, 102.9, -25.95), (18.3, 33.0, 104.1, 25.65)):
        range_(38.5, y0, x1, y1, S_EAVES, [S_GROUND, S_FIRST], sides="wsn")
        roof(38.5, x1, y0, y1, S_EAVES, S_RIDGE - S_EAVES, "x", ROOF_S, ends=())
        stepped((38.5, y0), (38.5, y1), S_EAVES, 24.5, 4, cap=1.2)
    range_(86.7, -18.7, 101.5, 18.3, S_EAVES, [S_GROUND, S_FIRST], sides="ew")
    roof(86.7, 101.5, -25.95, 25.65, S_EAVES, S_RIDGE - S_EAVES, "y", ROOF_S, ends=())
    for x0, y0, x1, y1 in ((94.0, -33.2, 102.9, -24.3), (95.2, 24.1, 104.1, 33.0)):
        range_(x0, y0, x1, y1, 19.0, [S_GROUND, S_FIRST, (14.0, 17.0, 1.2, 2.6)])
        pyramid(x0, x1, y0, y1, 19.0, 7.0, ROOF_S)
    for y0, y1 in ((-18.7, -9.5), (9.7, 18.3)):
        range_(45.1, y0, 54.7, y1, 10.5, [S_GROUND, (6.8, 9.4, 1.6, 3.4)], sides="we")
        roof(45.1, 54.7, y0 - 3.0, y1 + 3.0, 10.5, 4.5, "y", ROOF_S, ends=())
    church()


def church():
    x0, y0, x1, y1 = CHURCH
    range_(x0, y0, x1, y1, S_EAVES, [(3.0, 10.5, 2.0, 6.0)], sides="w", arched="w")
    range_(59.6, -3.9, 62.9, 4.9, 11.0, [(0.3, 6.5, 2.4, 9.0)], sides="e")
    kit.prism(kit.offset(rect(x0, y0, x1, y1), -0.6), S_EAVES, S_EAVES + 1.6, TILE)
    apse = [(38.3 + 3.6 * math.cos(math.pi / 2 + math.pi * k / 10), 0.1 + 3.6 * math.sin(math.pi / 2 + math.pi * k / 10)) for k in range(11)]
    kit.prism([(x0, 3.7)] + apse + [(x0, -3.5)], 0.0, 9.5, BRICK)
    kit.lathe([(3.9, 9.5), (3.7, 9.9), (0.0, 12.0)], SLATE, 38.3, 0.1, segments=20)
    x, y = DOME
    kit.box(x - 4.6, y - 4.6, S_EAVES, x + 4.6, y + 4.6, 16.6, BRICK)
    kit.prism(kit.offset(rect(x - 4.6, y - 4.6, x + 4.6, y + 4.6), 0.3), 16.6, 17.0, TRIM)
    kit.lathe([(4.3, 17.0), (4.3, 17.8)], TRIM, x, y, segments=24)
    cupola(x, y, 17.8, 3.8, 6.6, 4.4, windows=12, cross=2.2)
    for tx in (42.6, 57.4):
        for ty in (-6.8, 7.0):
            kit.box(tx - 2.0, ty - 2.0, S_EAVES, tx + 2.0, ty + 2.0, 15.0, BRICK)
            cupola(tx, ty, 15.0, 2.0, 4.6, 2.3, windows=8, cross=1.4, segments=12)


# A brick chimney stack at (x, y) standing `above` over a roof whose surface there is at z.
def chimney(x, y, z, above=2.2):
    kit.box(x - 0.6, y - 0.8, z - 2.0, x + 0.6, y + 0.8, z + above, BRICK)
    kit.box(x - 0.8, y - 1.0, z + above, x + 0.8, y + 1.0, z + above + 0.4, TRIM)


# The height of a gabled roof's surface at distance d from its ridge.
def slope(eaves, ridge, half, d):
    return ridge - (ridge - eaves) * abs(d) / half


def chimneys():
    for x, y in ((-30.0, -90.5), (-17.0, -77.5), (17.0, -77.5), (30.0, -90.5), (-24.0, -77.5), (24.0, -90.5)):
        chimney(x, y, slope(R_EAVES, R_RIDGE, 11.15, y + 84.05))
    for xm in (-46.8, 46.6):
        for dx, y in ((-4.0, -60.0), (4.0, -86.0), (-4.0, -100.0)):
            chimney(xm + dx, y, slope(R_EAVES, R_RIDGE, 8.1, dx))
    for ym in (-25.95, 25.65):
        for x, dy in ((58.0, 3.5), (72.0, -3.5), (84.0, 3.5)):
            chimney(x, ym + dy, slope(S_EAVES, S_RIDGE, 7.25, dy))
    for y, dx in ((-10.0, 3.0), (10.0, -3.0)):
        chimney(-46.05 + dx, y, slope(M_EAVES, M_EAVES + 7.0, 6.55, dx))


GATE_Y = 32.4


def gate():
    y0, y1 = GATE_Y - 1.4, GATE_Y + 1.4
    for x, half, top in ((-3.6, 1.2, 11.5), (3.6, 1.2, 11.5), (-7.6, 0.9, 8.6), (7.6, 0.9, 8.6)):
        kit.box(x - half, y0, 0.0, x + half, y1, top, BRICK)
        kit.box(x - half - 0.2, y0 - 0.2, top, x + half + 0.2, y1 + 0.2, top + 0.4, TRIM)
        cupola(x, GATE_Y, top + 0.4, half * 0.85, 0.8, half * 0.9, cross=0.0, segments=8)
    span = [(-2.4, 2.4, 6.4, 9.6), (-6.7, -4.8, 3.8, 6.4), (4.8, 6.7, 3.8, 6.4)]
    for a, b, crown, top in span:
        half = (b - a) / 2
        mid = (a + b) / 2
        arch = [(mid + half * math.cos(math.pi * k / 8), crown - half + half * math.sin(math.pi * k / 8)) for k in range(9)]
        kit.prism([(a - 0.05, top), (b + 0.05, top), (b + 0.05, crown - half)] + arch + [(a - 0.05, crown - half)], y0 + 0.2, y1 - 0.2, TRIM, axis="y")
        kit.box(a - 0.05, y0 + 0.2, top, b + 0.05, y1 - 0.2, top + 1.0, BRICK)


def fence(a, b, piers):
    line = kit.Line(a, b)
    kit.strip([a, b], -0.25, 0.25, 0.0, 0.9, BRICK)
    for k in range(piers):
        px, py = line.point(line.length * k / (piers - 1))
        kit.box(px - 0.45, py - 0.45, 0.0, px + 0.45, py + 0.45, 3.0, BRICK)
        kit.box(px - 0.55, py - 0.55, 3.0, px + 0.55, py + 0.55, 3.3, TRIM)
    kit.strip([a, b], -0.06, 0.06, 2.5, 2.62, SLATE)


residence()
monastery()
seminary()
gate()
chimneys()
fence((-38.7, GATE_Y), (-8.5, GATE_Y), 8)
fence((8.5, GATE_Y), (38.5, GATE_Y), 8)
fence((-38.7, -52.0), (-38.7, -33.5), 6)
fence((38.5, -33.2), (38.5, -52.0), 6)

kit.finish("chernivtsi_university")
