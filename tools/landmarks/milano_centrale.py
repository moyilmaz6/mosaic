import math

from mathutils import Vector

import kit

STONE, SHADE, DARK, GLAZING, SKYLIGHT, COPPER = "marble", "marble_shade", "void", "glass", "lead_pale", "copper"

AXIS = -24.0
BACK = dict(x=-23.3, y=-0.2, turn=-0.72)
SHED = -12.2
GAP = 0.1

PIERS = (-25.4, -8.4, 8.4, 25.4)
PORTALS = (-16.8, 0.0, 16.8)
CRESTS = ((-23.4, -7.6), (-7.6, 7.6), (7.6, 23.4))


# A wall face from a to b looking along `out`: u runs from a to b, v outward, z up.
class Side:
    def __init__(self, a, b, out):
        self.a = Vector(a)
        d = Vector(b) - self.a
        self.length = d.length
        self.t = d / self.length
        n = Vector((self.t.y, -self.t.x))
        self.n = n if n.dot(Vector(out)) > 0 else -n
        self.out = (self.n.x, self.n.y, 0.0)

    def at(self, u, v, z):
        p = self.a + self.t * u + self.n * v
        return (p.x, p.y, z)

    def along(self, du, dz):
        return (self.t.x * du, self.t.y * du, dz)

    def rect(self, u0, u1, z0, z1, colour):
        if u1 - u0 > 1e-6 and z1 - z0 > 1e-6:
            kit.face([self.at(u0, 0, z0), self.at(u1, 0, z0), self.at(u1, 0, z1), self.at(u0, 0, z1)], self.out, colour)

    def pocket(self, outline, depth, wall, back):
        n = len(outline)
        cu, cz = sum(u for u, _ in outline) / n, sum(z for _, z in outline) / n
        for i in range(n):
            (pu, pz), (qu, qz) = outline[i], outline[(i + 1) % n]
            if i == n - 1 and pz < 0.01:
                continue
            quad = [self.at(pu, 0, pz), self.at(qu, 0, qz), self.at(qu, -depth, qz), self.at(pu, -depth, pz)]
            kit.face(quad, self.along(cu - (pu + qu) / 2, cz - (pz + qz) / 2), wall)
        kit.face([self.at(u, -depth, z) for u, z in outline], self.out, back)

    def band(self, z0, z1, holes=(), colour=STONE):
        cursor = 0.0
        for outline, depth, wall, back in sorted(holes, key=lambda h: h[0][0][0]):
            ua, ub, sill = outline[0][0], outline[-1][0], outline[0][1]
            self.rect(cursor, ua, z0, z1, colour)
            self.rect(ua, ub, z0, sill, colour)
            if max(z for _, z in outline) < z1 - 1e-6:
                above = [self.at(ua, 0, z1), *[self.at(u, 0, z) for u, z in outline[1:-1]], self.at(ub, 0, z1)]
                kit.face(above, self.out, colour)
            self.pocket(outline, depth, wall, back)
            cursor = ub
        self.rect(cursor, self.length, z0, z1, colour)


def square(uc, width, sill, head, depth, back, wall=SHADE):
    a, b = uc - width / 2, uc + width / 2
    return [(a, sill), (a, head), (b, head), (b, sill)], depth, wall, back


def arched(uc, width, sill, head, depth, back, wall=SHADE, segments=8):
    r = width / 2
    spring = head - r
    arc = [(uc - r * math.cos(math.pi * i / segments), spring + r * math.sin(math.pi * i / segments)) for i in range(segments + 1)]
    return [(uc - r, sill), *arc, (uc + r, sill)], depth, wall, back


def centres(c0, c1, count):
    return [c0 + (k + 0.5) * (c1 - c0) / count for k in range(count)]


# A closed block; each face ("s", "e", "n", "w") takes bands (z0, z1, hole(u), centres along x or y).
def block(x0, x1, y0, y1, z0, z1, top=STONE, **faces):
    corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    outs = {"s": (0, -1), "e": (1, 0), "n": (0, 1), "w": (-1, 0)}
    to_u = {"s": lambda c: c - x0, "e": lambda c: c - y0, "n": lambda c: x1 - c, "w": lambda c: y1 - c}
    for i, key in enumerate("senw"):
        side = Side(corners[i], corners[(i + 1) % 4], outs[key])
        z = z0
        for zb0, zb1, hole, cs in faces.get(key, []):
            side.band(z, zb0)
            side.band(zb0, zb1, [hole(to_u[key](c)) for c in cs])
            z = zb1
        side.band(z, z1)
    kit.face([(x, y, z1) for x, y in corners], (0, 0, 1), top)
    if z0 > 0.01:
        kit.face([(x, y, z0) for x, y in corners], (0, 0, -1), top)


# A segmental barrel over x0..x1, y0..y1 from z, its axis along "x" or "y", rising `rise`; `end` colours its two end faces.
def vault(x0, x1, y0, y1, z, rise, colour, along, end=STONE, steps=12):
    a0, a1, e0, e1 = (y0, y1, x0, x1) if along == "x" else (x0, x1, y0, y1)
    half = (a1 - a0) / 2
    radius = (half * half + rise * rise) / (2 * rise)
    middle, low = (a0 + a1) / 2, z + rise - radius
    spread = math.asin(half / radius)
    arc = [
        (middle + radius * math.sin(spread * (2 * i / steps - 1)), low + radius * math.cos(spread * (2 * i / steps - 1)))
        for i in range(steps + 1)
    ]
    kit.prism(arc, e0, e1, colour, axis=along, cap=end, base=end, smooth=True)


def pegasus(x, y, z, s):
    kit.box(x - 0.6, y + 1.1, z, x + 0.6, y + 1.8, z + 2.5, STONE)
    kit.box(x - 0.6, y - 1.9, z, x + 0.6, y - 1.2, z + 2.5, STONE)
    kit.clumps([(0, 0, 0, 0.85, 2.2, 0.95), (0, 1.4, 0.35, 0.8, 0.9, 1.0), (0, -1.3, 0.1, 0.85, 0.95, 0.95)], STONE, x, y, z + 3.0)
    kit.tube([(x, y + 1.6, z + 3.4), (x, y + 2.4, z + 4.6), (x, y + 2.9, z + 5.4)], [0.62, 0.48, 0.38], STONE, segments=8)
    kit.clumps([(0, 0, 0, 0.36, 0.75, 0.42)], STONE, x, y + 3.3, z + 5.4)
    wing = [(1.0, 3.7), (0.0, 3.9), (-1.1, 5.0), (-2.0, 6.6), (-1.2, 6.5), (-0.2, 5.6), (0.7, 4.6)]
    for side in (-1, 1):
        a, b = sorted((x + side * 0.5, x + side * 0.85))
        kit.prism([(y + p, z + q) for p, q in wing], a, b, STONE, axis="x")
    kit.statue(x + s * 1.4, y + 0.6, z, 4.3, STONE)


def portico():
    front = Side((29.6, 99.0), (-29.6, 99.0), (0, 1))
    front.band(0.0, 20.2, [square(29.6 - c, 8.8, 0.0, 16.5, 6.8, DARK) for c in PORTALS])
    for s in (-1, 1):
        Side((s * 29.6, 91.5), (s * 29.6, 99.0), (s, 0)).band(0.0, 20.2)
    for c in PIERS:
        kit.box(c - 3.3, 99.0, 0.0, c + 3.3, 100.5, 2.6, STONE)
        for d in (-1.9, 1.9):
            kit.column(c + d, 99.75, 2.6, 17.6, 0.8, STONE, segments=12)
    kit.box(-30.4, 89.5, 20.2, 30.4, 100.6, 24.5, STONE)
    kit.box(-30.9, 89.0, 24.5, 30.9, 101.2, 25.4, STONE)


def centre():
    block(-32.5, 32.5, 59.0, 91.5, 0.0, 25.2)
    portico()
    block(-29.4, 29.4, 61.0, 98.4, 25.4, 31.0, n=[(26.9, 29.4, lambda u: square(u, 17.0, 26.9, 29.4, 0.35, SHADE), [0.0])])
    kit.box(-29.8, 60.6, 30.4, 29.8, 98.9, 31.2, STONE)
    for c in PIERS[1:3]:
        kit.box(c - 2.0, 98.4, 25.4, c + 2.0, 99.1, 30.4, STONE)
    windows = [c + d for a, b in CRESTS for c in [(a + b) / 2] for d in (-2.6, 0.0, 2.6)]
    block(-23.4, 23.4, 61.0, 95.8, 31.2, 36.2, n=[(32.2, 35.8, lambda u: square(u, 1.8, 32.2, 35.8, 0.6, GLAZING), windows)])
    kit.box(-23.8, 60.6, 36.2, 23.8, 96.3, 36.8, STONE)
    for a, b in CRESTS:
        vault(a, b, 61.0, 95.8, 36.8, 4.7, SHADE, "y")
    for c, top in ((-22.9, 40.6), (-7.6, 41.0), (7.6, 41.0), (22.9, 40.6)):
        kit.box(c - 1.0, 93.4, 36.8, c + 1.0, 96.6, top, STONE)
    for s in (-1, 1):
        lo, hi = sorted((s * 23.4, s * 29.2))
        kit.box(lo, 90.6, 31.2, hi, 98.6, 33.4, STONE)
        kit.box(lo - 0.3, 90.3, 33.4, hi + 0.3, 98.9, 33.8, STONE)
        pegasus(s * 26.3, 94.6, 33.8, s)


def wing():
    u0, u1 = 32.5, 84.0
    bays = centres(u0, u1, 7)
    block(
        u0, u1, 59.0, 87.8, 0.0, 21.0,
        n=[
            (0.0, 9.6, lambda u: arched(u, 3.8, 0.0, 8.6, 1.0, DARK), bays),
            (9.6, 19.0, lambda u: square(u, 4.2, 10.8, 17.8, 0.6, GLAZING), bays),
        ],
    )
    for k in range(1, 7):
        e = u0 + k * (u1 - u0) / 7
        kit.box(e - 0.55, 87.8, 0.0, e + 0.55, 88.4, 19.0, STONE)
    kit.box(u0, 86.4, 20.5, u1, 88.8, 21.3, STONE)
    block(u0, u1, 86.2, 87.7, 21.3, 24.2, n=[(21.9, 23.7, lambda u: square(u, 5.0, 21.9, 23.7, 0.3, SHADE), bays)])
    kit.box(u0, 86.0, 24.2, u1, 87.9, 24.6, STONE)
    vault(u0, u1, 60.0, 86.2, 21.0, 4.5, SHADE, "x")
    for c in centres(u0 + 2.0, u1 - 2.0, 3):
        kit.box(c - 5.0, 69.6, 24.9, c + 5.0, 76.6, 25.9, SKYLIGHT)


def pavilion():
    block(
        84.0, 92.5, 59.0, 92.6, 0.0, 22.6,
        n=[
            (0.0, 14.5, lambda u: arched(u, 5.0, 0.0, 13.5, 1.2, DARK), [88.25]),
            (15.5, 21.5, lambda u: square(u, 3.2, 16.0, 21.0, 0.6, GLAZING), [88.25]),
        ],
        e=[
            (0.0, 16.5, lambda u: square(u, 8.0, 0.0, 15.0, 3.0, DARK), [76.0]),
            (17.5, 21.5, lambda u: square(u, 3.0, 18.0, 21.2, 0.6, GLAZING), [65.0, 87.0]),
        ],
    )
    for y in (70.7, 81.3):
        kit.column(93.25, y, 0.0, 15.8, 0.75, STONE, segments=12)
    kit.box(83.6, 58.6, 22.6, 92.9, 93.0, 23.4, STONE)
    block(84.3, 92.2, 59.3, 92.3, 23.4, 26.5)
    vault(84.3, 92.2, 59.3, 92.3, 26.5, 2.2, STONE, "y")


def side_block():
    ys, xs = centres(11.5, 59.0, 8), centres(92.5, 108.0, 3)
    rows = [(z0, z0 + 4.2, lambda u, z0=z0: square(u, 2.4, z0 + 0.4, z0 + 3.6, 0.6, GLAZING)) for z0 in (0.8, 6.0, 11.2)]
    block(
        32.2, 108.0, 11.5, 59.0, 0.0, 17.0, top=SHADE,
        e=[(z0, z1, hole, ys) for z0, z1, hole in rows],
        n=[(z0, z1, hole, xs) for z0, z1, hole in rows],
    )
    kit.box(107.4, 11.0, 16.2, 108.6, 59.6, 17.3, STONE)
    kit.box(92.5, 58.4, 16.2, 108.6, 59.6, 17.3, STONE)


# A hipped roof cut flat `rise` above its eaves at z, its top drawn in by `inset` on every side.
def tray(x0, x1, y0, y1, z, rise, inset, colour):
    lo = [(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)]
    hi = [(x0 + inset, y0 + inset, z + rise), (x1 - inset, y0 + inset, z + rise), (x1 - inset, y1 - inset, z + rise), (x0 + inset, y1 - inset, z + rise)]
    for i, out in enumerate([(0, -1), (1, 0), (0, 1), (-1, 0)]):
        j = (i + 1) % 4
        kit.face([lo[i], lo[j], hi[j], hi[i]], (*out, inset / rise), colour)
    kit.face(hi, (0, 0, 1), colour)
    kit.face(lo, (0, 0, -1), colour)


def ticket_hall():
    ys = centres(17.3, 59.0, 3)
    flank = [(25.5, 37.0, lambda u: arched(u, 7.0, 25.5, 36.2, 1.2, GLAZING), ys)]
    block(
        -32.2, 32.2, 17.3, 59.0, 0.0, 37.5,
        e=flank, w=flank,
        s=[(27.5, 36.5, lambda u: arched(u, 5.0, 27.5, 35.8, 1.0, GLAZING), [-16.0, 0.0, 16.0])],
    )
    kit.box(-32.7, 16.8, 36.7, 32.7, 59.3, 37.9, STONE)
    tray(-31.8, 31.8, 17.6, 58.8, 37.9, 1.6, 3.0, COPPER)
    ym = (17.6 + 58.8) / 2
    for xa in (-27.7, -13.6, 0.6, 14.7):
        kit.hip(xa, xa + 13.0, ym - 15.0, ym + 15.0, 39.45, 2.2, SKYLIGHT)
    block(-32.2, 32.2, 11.5, 17.6, 0.0, 18.0)


def head_gallery():
    y0, y1 = SHED + GAP, 12.35
    ends = [
        (0.0, 9.0, lambda u: arched(u, 4.0, 0.0, 8.0, 1.0, DARK), [-6.0, 6.0]),
        (10.0, 22.5, lambda u: arched(u, 5.0, 11.0, 21.5, 1.0, GLAZING), [-6.0, 6.0]),
    ]
    clerestory = [c for c in centres(-107.6, 107.6, 40) if abs(c + 0.7) > 34.0]
    block(
        -107.6, 107.6, y0, y1, 0.0, 23.5,
        e=ends, w=ends,
        n=[(18.6, 22.8, lambda u: square(u, 2.6, 19.2, 22.4, 0.5, GLAZING), clerestory)],
    )
    kit.box(-108.0, y0, 22.8, 108.0, y1 + 0.4, 23.7, STONE)
    vault(-107.6, 107.6, y0, y1, 23.7, 3.3, SHADE, "x")
    for c in centres(-104.0, 104.0, 16):
        kit.box(c - 4.0, (y0 + y1) / 2 - 3.0, 26.7, c + 4.0, (y0 + y1) / 2 + 3.0, 27.5, SKYLIGHT)


def track_wing(x0, x1, y0, outer, bumps):
    s = 1 if outer == "e" else -1
    skip = [(b[2], b[3]) for b in bumps]
    ys = [c for c in centres(y0, SHED, 20) if not any(a - 2.0 < c < b + 2.0 for a, b in skip)]
    bands = [
        (0.0, 7.6, lambda u: arched(u, 3.6, 0.0, 7.2, 1.0, DARK), ys),
        (8.6, 14.6, lambda u: square(u, 2.6, 9.4, 14.0, 0.5, GLAZING), ys),
    ]
    block(x0, x1, y0, -11.0, 0.0, 17.0, top=SHADE, **{outer: bands})
    edge = x1 if s > 0 else x0
    lo, hi = sorted((edge - s * 1.2, edge + s * 0.4))
    kit.box(lo, y0 - 0.4, 16.2, hi, SHED, 17.3, STONE)
    kit.box(min(x0, lo), y0 - 0.4, 16.2, max(x1, hi), y0 + 0.8, 17.3, STONE)
    for bx0, bx1, by0, by1 in bumps:
        doors = centres(by0, by1, max(1, round((by1 - by0) / 9.0)))
        block(
            bx0, bx1, by0, by1, 0.0, 18.0, top=SHADE,
            **{outer: [(0.0, 9.0, lambda u: arched(u, 4.0, 0.0, 8.4, 1.0, DARK), doors),
                       (10.0, 15.0, lambda u: square(u, 2.6, 10.6, 14.4, 0.5, GLAZING), doors)]},
        )


with kit.welded():
    with kit.frame(x=AXIS):
        centre()
        ticket_hall()
        for mirror in (False, True):
            with kit.frame(mirror=mirror):
                wing()
                pavilion()
                side_block()
    with kit.frame(**BACK):
        head_gallery()
        track_wing(-107.4, -90.9, -163.0, "w", [(-108.9, -107.4, -57.7, -43.2)])
        track_wing(92.4, 104.3, -164.0, "e", [(104.3, 108.3, -154.6, -117.5), (104.3, 108.2, -57.7, -44.7)])

kit.finish("milano_centrale")
