import itertools
import random

from mathutils import Vector

import kit

WALL, SHADE, GLASS, ROOF, CORE, MAST = "brick", "brick_shade", "glass", "eucalyptus", "brick_red", "steel"

UX, UY = 13.9, 22.9
OVERHANG = 3.4
SX, SY = UX - OVERHANG, UY - OVERHANG

GROUND, FLOOR, SHAFT_FLOORS = 4.9, 3.3, 17
SHAFT_TOP = GROUND + FLOOR * SHAFT_FLOORS
STRUT_FOOT = 51.5
STRUT, CORNER_STRUT = 1.4, 1.6
SLAB_TOP = SHAFT_TOP + 0.6
BAND_TOP, BAND_IN = SLAB_TOP + 2.8, 1.5
UPPER_FLOOR, UPPER_FLOORS = 3.5, 7
UPPER_TOP = BAND_TOP + UPPER_FLOOR * UPPER_FLOORS
PARAPET, PARAPET_T = 1.0, 0.3

EAVES_X, EAVES_Y = 11.5, 20.5
MANSARD, MANSARD_IN = 3.2, 2.1
DORMER, DORMER_IN = 1.2, 0.5
RIDGE = 5.5
CORE_X, CORE_Y, CORE_FOOT, CORE_TOP = 5.0, 11.0, 93.5, 102.5
STAIR_END, STAIR_TOP = 4.5, 105.0
CHIMNEYS = [(-3.0, -8.5), (3.0, -8.5)]
CHIMNEY, CHIMNEY_TOP = 0.7, 104.5
ANTENNA = (-0.5, 9.2)
ANTENNA_R, ANTENNA_TOP = 0.35, 116.0

GAP, MARGIN, WINDOW_DEPTH, SHOPFRONT_DEPTH = 0.35, 0.3, 0.5, 1.2

NORMALS = [Vector((0.0, 1.0)), Vector((1.0, 0.0)), Vector((0.0, -1.0)), Vector((-1.0, 0.0))]


# One block's outer walls: (half x, half y) of the faces the ribs stand on, ribs `proud` in front, bays per side.
class Block:
    def __init__(self, hx, hy, proud, corner, bays, widths, window, loggia):
        self.hx, self.hy, self.proud, self.corner = hx, hy, proud, corner
        self.bays, self.widths, self.window, self.loggia = bays, widths, window, loggia

    def side(self, k):
        return Side(k, self)


# Side k of a block: u runs along it (toward side k + 1), v out from its wall line, z up.
class Side:
    def __init__(self, k, block):
        self.block = block
        self.n, self.t = NORMALS[k], NORMALS[(k + 1) % 4]
        self.half = block.hx if k % 2 == 0 else block.hy
        self.dist = block.hy if k % 2 == 0 else block.hx
        self.out = (self.n.x, self.n.y, 0.0)
        extent = self.half + block.proud
        bays = block.bays[k % 2]
        self.width = block.widths[k % 2]
        self.ribs = [-extent + 2 * extent * i / bays for i in range(1, bays)]

    def at(self, u, v, z):
        p = self.n * (self.dist + v) + self.t * u
        return (p.x, p.y, z)

    def along(self, s):
        return (self.t.x * s, self.t.y * s, 0.0)

    def rect(self, u0, u1, z0, z1, colour, v=0.0):
        kit.face([self.at(u0, v, z0), self.at(u1, v, z0), self.at(u1, v, z1), self.at(u0, v, z1)], self.out, colour)

    def bays(self):
        edge = self.half - self.block.corner
        cuts = [-edge] + [e for u in self.ribs for e in (u - self.width / 2, u + self.width / 2)] + [edge]
        return list(zip(cuts[::2], cuts[1::2]))

    def solid(self):
        return [(u - self.width / 2, u + self.width / 2) for u in self.ribs]


def spans(lo, hi, covered):
    out, u = [], lo
    for a, b in sorted(covered):
        if a > u:
            out.append((u, a))
        u = max(u, b)
    if u < hi:
        out.append((u, hi))
    return out


def pocket(side, ua, ub, za, zb, depth, back):
    kit.face([side.at(ua, 0.0, za), side.at(ua, 0.0, zb), side.at(ua, -depth, zb), side.at(ua, -depth, za)], side.along(1), SHADE)
    kit.face([side.at(ub, 0.0, za), side.at(ub, 0.0, zb), side.at(ub, -depth, zb), side.at(ub, -depth, za)], side.along(-1), SHADE)
    kit.face([side.at(ua, 0.0, zb), side.at(ub, 0.0, zb), side.at(ub, -depth, zb), side.at(ua, -depth, zb)], (0, 0, -1), SHADE)
    if za > 0.01:
        kit.face([side.at(ua, 0.0, za), side.at(ub, 0.0, za), side.at(ub, -depth, za), side.at(ua, -depth, za)], (0, 0, 1), SHADE)
    side.rect(ua, ub, za, zb, back, v=-depth)


# One storey of a side: the wall line from z0 to z1 with its holes (ua, ub, za, zb, depth, back), ribs left out.
def storey(side, z0, z1, holes):
    edge = side.half - side.block.corner
    levels = sorted({z0, z1, *(h[2] for h in holes), *(h[3] for h in holes)})
    for zl, zh in itertools.pairwise(levels):
        covered = side.solid() + [(h[0], h[1]) for h in holes if h[2] <= zl and h[3] >= zh]
        for u0, u1 in spans(-edge, edge, covered):
            side.rect(u0, u1, zl, zh, WALL)
    for hole in holes:
        pocket(side, *hole)


# Windows on a bay's slots for the floor at z, a few at random; sometimes a loggia over two slots.
def fill(rng, a, b, z, block, chance, occupancy):
    w, sill, head = block.window
    l_sill, l_depth = block.loggia
    n = int((b - a - 2 * MARGIN + GAP) // (w + GAP))
    if n < 1:
        return []
    pitch = (b - a - 2 * MARGIN - w) / (n - 1) if n > 1 else 0.0
    centres = [(a + b) / 2] if n == 1 else [a + MARGIN + w / 2 + i * pitch for i in range(n)]
    holes, taken = [], set()
    if n >= 2 and rng.random() < chance:
        i = rng.randrange(n - 1)
        holes.append((centres[i] - w / 2, centres[i + 1] + w / 2, z + l_sill, z + head, l_depth, GLASS))
        taken = {i, i + 1}
    free = [i for i in range(n) if i not in taken]
    count = round(len(free) * occupancy + rng.uniform(-0.6, 0.6))
    count = max(0 if taken else 1, min(len(free), count))
    for i in sorted(rng.sample(free, count)):
        holes.append((centres[i] - w / 2, centres[i] + w / 2, z + sill, z + head, WINDOW_DEPTH, GLASS))
    return holes


def upright(points, z0, z1, toward, colour):
    (ax, ay), (bx, by) = points
    kit.face([(ax, ay, z0), (bx, by, z0), (bx, by, z1), (ax, ay, z1)], (*toward, 0.0), colour)


# The part of a corner pier outside the wall lines (L in plan) from z0 to z1; with top, its top too.
def corner_pier(block, sx, sy, z0, z1, colour, top=False):
    hx, hy, r, c = block.hx, block.hy, block.proud, block.corner
    plan = [(hx, hy - c), (hx + r, hy - c), (hx + r, hy + r), (hx - c, hy + r), (hx - c, hy)]
    for (ax, ay), (bx, by) in itertools.pairwise(plan):
        upright([(sx * ax, sy * ay), (sx * bx, sy * by)], z0, z1, (sx * (by - ay), -sy * (bx - ax)), colour)
    if top:
        for x0, y0, x1, y1 in ((hx - c, hy, hx + r, hy + r), (hx, hy - c, hx + r, hy)):
            kit.face([(sx * x0, sy * y0, z1), (sx * x1, sy * y0, z1), (sx * x1, sy * y1, z1), (sx * x0, sy * y1, z1)], (0, 0, 1), colour)


# A square column over (x0, y0)..(x1, y1), its four sides from z0 to z1.
def column(x0, y0, x1, y1, z0, z1, colour):
    corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    centre = ((x0 + x1) / 2, (y0 + y1) / 2)
    for p, q in zip(corners, corners[1:] + corners[:1]):
        mid = ((p[0] + q[0]) / 2 - centre[0], (p[1] + q[1]) / 2 - centre[1])
        upright([p, q], z0, z1, mid, colour)


# A raking beam between two horizontal quads (corners in the same order), its sides only: both ends are buried.
def beam(low, z0, high, z1, colour):
    lo = [(x, y, z0) for x, y in low]
    hi = [(x, y, z1) for x, y in high]
    axis = Vector(sum((Vector(p) for p in lo + hi), Vector())) / 8
    for i in range(4):
        j = (i + 1) % 4
        quad = [lo[i], lo[j], hi[j], hi[i]]
        mid = sum((Vector(p) for p in quad), Vector()) / 4
        kit.face(quad, tuple(mid - axis), colour)


# Faces between the rectangle (±ax, ±ay) at z0 and (±bx, ±by) at z1.
def frustum(ax, ay, z0, bx, by, z1, colour):
    for n in NORMALS:
        t = Vector((n.y, -n.x))
        a, b = (ay, ax) if n.x == 0 else (ax, ay)
        c, d = (by, bx) if n.x == 0 else (bx, by)

        def at(depth, half, z):
            p = n * depth + t * half
            return (p.x, p.y, z)

        kit.face([at(a, -b, z0), at(a, b, z0), at(c, d, z1), at(c, -d, z1)], (n.x, n.y, 0.0 if z0 == z1 else 1.0), colour)


# A flat ring between the rectangles (±ox, ±oy) and (±ix, ±iy) at z, facing up or down.
def ring(ox, oy, ix, iy, z, up, colour):
    for n in NORMALS:
        t = Vector((n.y, -n.x))
        a, b = (oy, ox) if n.x == 0 else (ox, oy)
        c, d = (iy, ix) if n.x == 0 else (ix, iy)

        def at(depth, half):
            p = n * depth + t * half
            return (p.x, p.y, z)

        kit.face([at(a, -b), at(a, b), at(c, d), at(c, -d)], (0, 0, 1 if up else -1), colour)


def walls(hx, hy, z0, z1, colour, inward=False):
    s = -1 if inward else 1
    for n in NORMALS:
        t = Vector((n.y, -n.x))
        depth, half = (hy, hx) if n.x == 0 else (hx, hy)
        a, b = n * depth - t * half, n * depth + t * half
        upright([(a.x, a.y), (b.x, b.y)], z0, z1, (s * n.x, s * n.y), colour)


SHAFT = Block(SX - 0.6, SY - 0.6, 0.6, 0.8, (3, 9), (1.6, 1.0), (1.1, 0.9, 2.5), (0.2, 1.2))
UPPER = Block(UX - 0.5, UY - 0.5, 0.5, 0.8, (3, 9), (1.2, 0.9), (1.2, 0.8, 2.6), (0.1, 1.4))
UPPER_RIB_TOP = 0.15
STUDIOS, SHAFT_LOGGIAS, UPPER_LOGGIAS = 10, 0.12, 0.3
SHAFT_WINDOWS, UPPER_WINDOWS = 0.45, 0.5


def shaft():
    for k in range(4):
        side = SHAFT.side(k)
        holes = [(a + MARGIN, b - MARGIN, 0.0, GROUND - 1.0, SHOPFRONT_DEPTH, GLASS) for a, b in side.bays()]
        storey(side, 0.0, GROUND, holes)
        for f in range(SHAFT_FLOORS):
            z = GROUND + f * FLOOR
            rng = random.Random(f"shaft-{k}-{f}")
            chance = SHAFT_LOGGIAS if f >= STUDIOS else 0.0
            holes = [h for a, b in side.bays() for h in fill(rng, a, b, z, SHAFT, chance, SHAFT_WINDOWS)]
            storey(side, z, z + FLOOR, holes)
        r = SHAFT.proud
        for u in side.ribs:
            w = side.width / 2
            side.rect(u - w, u + w, 0.0, SHAFT_TOP, WALL, v=r)
            kit.face([side.at(u - w, 0.0, 0.0), side.at(u - w, r, 0.0), side.at(u - w, r, SHAFT_TOP), side.at(u - w, 0.0, SHAFT_TOP)], side.along(-1), WALL)
            kit.face([side.at(u + w, 0.0, 0.0), side.at(u + w, r, 0.0), side.at(u + w, r, SHAFT_TOP), side.at(u + w, 0.0, SHAFT_TOP)], side.along(1), WALL)
    for sx, sy in ((1, 1), (-1, 1), (-1, -1), (1, -1)):
        corner_pier(SHAFT, sx, sy, 0.0, SHAFT_TOP, WALL)


def struts():
    for k in range(4):
        low_side, high_side = SHAFT.side(k), UPPER.side(k)
        r_low, r_high = SHAFT.proud, UPPER.proud
        for u_low, u_high in zip(low_side.ribs, high_side.ribs):
            f, s = low_side.width / 2, STRUT / 2
            low = [low_side.at(u_low - f, 0.0, 0.0), low_side.at(u_low + f, 0.0, 0.0), low_side.at(u_low + f, r_low, 0.0), low_side.at(u_low - f, r_low, 0.0)]
            high = [high_side.at(u_high - s, r_high - STRUT, 0.0), high_side.at(u_high + s, r_high - STRUT, 0.0), high_side.at(u_high + s, r_high, 0.0), high_side.at(u_high - s, r_high, 0.0)]
            beam([p[:2] for p in low], STRUT_FOOT, [p[:2] for p in high], SHAFT_TOP, WALL)
    c = CORNER_STRUT
    for sx, sy in ((1, 1), (-1, 1), (-1, -1), (1, -1)):
        low = [(sx * (SX - c), sy * (SY - c)), (sx * SX, sy * (SY - c)), (sx * SX, sy * SY), (sx * (SX - c), sy * SY)]
        high = [(sx * (UX - c), sy * (UY - c)), (sx * UX, sy * (UY - c)), (sx * UX, sy * UY), (sx * (UX - c), sy * UY)]
        beam(low, STRUT_FOOT - 1.5, high, SHAFT_TOP, WALL)


def slab():
    walls(UX, UY, SHAFT_TOP, SLAB_TOP, WALL)
    ring(UX, UY, SHAFT.hx, SHAFT.hy, SHAFT_TOP, False, SHADE)
    bx, by = UPPER.hx - BAND_IN, UPPER.hy - BAND_IN
    ring(UX, UY, bx, by, SLAB_TOP, True, WALL)
    walls(bx, by, SLAB_TOP, BAND_TOP, GLASS)
    ring(UPPER.hx, UPPER.hy, bx, by, BAND_TOP, False, SHADE)
    for k in range(4):
        side = UPPER.side(k)
        for u in side.ribs:
            w = side.width / 2
            a, b = side.at(u - w, -0.5, 0.0), side.at(u + w, UPPER.proud, 0.0)
            column(min(a[0], b[0]), min(a[1], b[1]), max(a[0], b[0]), max(a[1], b[1]), SLAB_TOP, BAND_TOP, WALL)
    c, r = UPPER.corner, UPPER.proud
    for sx, sy in ((1, 1), (-1, 1), (-1, -1), (1, -1)):
        xs, ys = sorted((sx * (UPPER.hx - c), sx * (UPPER.hx + r))), sorted((sy * (UPPER.hy - c), sy * (UPPER.hy + r)))
        column(xs[0], ys[0], xs[1], ys[1], SLAB_TOP, BAND_TOP, WALL)


def upper():
    for k in range(4):
        side = UPPER.side(k)
        for f in range(UPPER_FLOORS):
            z = BAND_TOP + f * UPPER_FLOOR
            rng = random.Random(f"upper-{k}-{f}")
            holes = [h for a, b in side.bays() for h in fill(rng, a, b, z, UPPER, UPPER_LOGGIAS, UPPER_WINDOWS)]
            storey(side, z, z + UPPER_FLOOR, holes)
        edge = side.half - UPPER.corner
        side.rect(-edge, edge, UPPER_TOP, UPPER_TOP + PARAPET, WALL)
        for u in side.ribs:
            w = side.width / 2
            z0, z1, r0, r1 = BAND_TOP, UPPER_TOP, UPPER.proud, UPPER_RIB_TOP
            kit.face([side.at(u - w, r0, z0), side.at(u + w, r0, z0), side.at(u + w, r1, z1), side.at(u - w, r1, z1)], (side.n.x, side.n.y, 0.0), WALL)
            for s in (-1, 1):
                kit.face([side.at(u + s * w, 0.0, z0), side.at(u + s * w, r0, z0), side.at(u + s * w, r1, z1), side.at(u + s * w, 0.0, z1)], side.along(s), WALL)
            kit.face([side.at(u - w, 0.0, z1), side.at(u + w, 0.0, z1), side.at(u + w, r1, z1), side.at(u - w, r1, z1)], (0, 0, 1), WALL)
    for sx, sy in ((1, 1), (-1, 1), (-1, -1), (1, -1)):
        corner_pier(UPPER, sx, sy, BAND_TOP, UPPER_TOP + PARAPET, WALL, top=True)
    ix, iy = UPPER.hx - PARAPET_T, UPPER.hy - PARAPET_T
    walls(ix, iy, UPPER_TOP, UPPER_TOP + PARAPET, WALL, inward=True)
    ring(UPPER.hx, UPPER.hy, ix, iy, UPPER_TOP + PARAPET, True, WALL)
    ring(ix, iy, EAVES_X, EAVES_Y, UPPER_TOP, True, WALL)


def roof():
    z0, z1 = UPPER_TOP, UPPER_TOP + MANSARD
    mx, my = EAVES_X - MANSARD_IN, EAVES_Y - MANSARD_IN
    frustum(EAVES_X, EAVES_Y, z0, mx, my, z1, ROOF)
    dx, dy = mx - DORMER_IN, my - DORMER_IN
    ring(mx, my, dx, dy, z1, True, ROOF)
    walls(dx, dy, z1, z1 + DORMER, GLASS)
    kit.hip(-dx, dx, -dy, dy, z1 + DORMER, RIDGE, ROOF)
    kit.box(-CORE_X, -CORE_Y, CORE_FOOT, CORE_X, CORE_Y, CORE_TOP, CORE)
    kit.box(-CORE_X, STAIR_END, CORE_TOP, CORE_X, CORE_Y, STAIR_TOP, CORE)
    for x, y in CHIMNEYS:
        kit.box(x - CHIMNEY, y - CHIMNEY, CORE_TOP, x + CHIMNEY, y + CHIMNEY, CHIMNEY_TOP, CORE)
    kit.cylinder(ANTENNA_R, STAIR_TOP, ANTENNA_TOP, MAST, *ANTENNA, segments=8)


with kit.welded():
    shaft()
    struts()
    slab()
    upper()
roof()

kit.finish("torre_velasca")
