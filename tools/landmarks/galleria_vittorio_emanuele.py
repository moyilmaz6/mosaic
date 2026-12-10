import math

from mathutils import Vector

import kit

PANE, IRON = "glass_light", "anthracite"
STONE, STONE_SHADE = "travertine", "travertine_shade"

CENTRE = (-1.4, -2.3)
SPRING = 30.0
HALF, RISE = 6.9, 8.1
PROUD, RIB = 0.35, 0.8
DRUM = SPRING + RISE + PROUD + 0.05
ARC = 16
APOTHEM = 18.9
BAY = 3.7
CLERESTORY, EAVES, LIFT, SLAB = 1.2, 1.6, 1.1, 0.3

ARMS = [(0.0, 85.3, 5.6, False), (90.0, 52.2, 0.0, True), (180.0, 83.7, 0.0, False), (270.0, 52.5, 0.0, True)]
END_WALL, END_PROUD = 1.0, 0.6

LOWER = [(18.9, 0.0), (18.6, 2.2), (18.1, 4.4), (17.35, 6.5), (16.4, 8.4)]
LEDGE = [(16.4, 8.4), (17.2, 8.4), (17.2, 9.0)]
UPPER = [(16.0, 9.0), (14.6, 10.6), (12.6, 12.0), (10.2, 13.1), (7.6, 13.8), (6.4, 14.0)]
BAND = (17.6, 18.45, 4.15, 4.65)
LANTERN, LANTERN_TALL = 5.6, 2.4
HAT = [(7.4, 0.0), (7.4, 0.3), (5.9, 1.1), (3.6, 1.9), (1.4, 2.4), (0.0, 2.5)]


def arc(a, b, z=SPRING, steps=ARC):
    return [(a * math.cos(math.pi * i / steps), z + b * math.sin(math.pi * i / steps)) for i in range(steps + 1)]


# A closed iron band along surface points: centres, outward normals and side directions per point.
def band(points, outs, sides, width, height, colour):
    rows = []
    for c, out, side in zip(points, outs, sides):
        rows.append([c + out * h + side * s for h, s in ((-0.2, -width / 2), (height, -width / 2), (height, width / 2), (-0.2, width / 2))])
    for lo, hi, out, side in zip(rows, rows[1:], outs, sides):
        for j, toward in enumerate((-side, out, side, -out)):
            k = (j + 1) % 4
            kit.face([lo[j], lo[k], hi[k], hi[j]], toward, colour)
    along = [points[1] - points[0], points[-1] - points[-2]]
    kit.face(rows[0], -along[0], colour)
    kit.face(rows[-1], along[1], colour)


def rib(y, width=RIB, proud=PROUD, colour=IRON):
    ring = arc(HALF + proud, RISE + proud) + arc(HALF - 0.3, RISE - 0.3)[::-1]
    kit.prism(ring, y - width / 2, y + width / 2, colour, axis="y", smooth=True)


# A half-dome closing a vault at y: semi-axes HALF across, depth along +y, RISE up.
def hood(y, depth, steps=6):
    def at(u, phi):
        return Vector((HALF * math.cos(phi) * math.cos(u), y + depth * math.sin(u), SPRING + RISE * math.sin(phi) * math.cos(u)))

    us = [math.pi / 2 * i / steps for i in range(steps + 1)]
    phis = [math.pi * j / ARC for j in range(ARC + 1)]
    centre = Vector((0.0, y, SPRING))
    with kit.welded():
        for u0, u1 in zip(us, us[1:]):
            for p0, p1 in zip(phis, phis[1:]):
                quad = [at(u0, p0), at(u0, p1), at(u1, p1), at(u1, p0)]
                unique = [q for n, q in enumerate(quad) if all((q - r).length > 1e-6 for r in quad[:n])]
                mid = sum(unique, Vector()) / len(unique)
                kit.face(unique, mid - centre, PANE, smooth=True)
    kit.face([at(u, 0.0) for u in us] + [at(u, math.pi) for u in us[::-1][1:]], (0, 0, -1), PANE)
    kit.face([at(0.0, p) for p in phis], (0, -1, 0), PANE)
    for k in range(1, 6):
        phi = math.pi * k / 6
        points = [at(u, phi) for u in us]
        outs = [
            Vector((p.x / HALF**2, (p.y - y) / depth**2, (p.z - SPRING) / RISE**2)).normalized() if u < math.pi / 2 else Vector((0, 1, 0))
            for p, u in zip(points, us)
        ]
        alongs = [(b - a).normalized() for a, b in zip(points, points[1:])]
        alongs.append(alongs[-1])
        sides = [o.cross(a).normalized() for o, a in zip(outs, alongs)]
        band(points, outs, sides, RIB, PROUD, IRON)


def arm(length, depth, walled):
    n = max(1, round((length - APOTHEM) / BAY))
    ys = [APOTHEM + (length - APOTHEM) * i / n for i in range(n + 1)]
    edges = [APOTHEM - 0.5] + ys[1:]
    for y0, y1 in zip(edges, edges[1:]):
        kit.prism(arc(HALF, RISE), y0, y1, PANE, axis="y", smooth=True)
    for y in ys[1:-1]:
        rib(y)
    if walled:
        kit.prism(arc(HALF + END_PROUD, RISE + END_PROUD), length - END_WALL, length + 0.05, STONE, axis="y")
    else:
        rib(ys[-1] if depth else ys[-1] - RIB / 2)
    rib(APOTHEM + 0.6, width=1.2, proud=0.6, colour=STONE)
    crown = SPRING + RISE
    kit.box(-CLERESTORY, APOTHEM, crown - 0.6, CLERESTORY, length, crown + LIFT, PANE, top=IRON)
    kit.box(-EAVES, APOTHEM, crown + LIFT, EAVES, length, crown + LIFT + SLAB, IRON)
    if depth:
        hood(length, depth)


def octagon(apothem):
    r = apothem / math.cos(math.pi / 8)
    return [(r * math.cos(math.pi / 8 + k * math.pi / 4), r * math.sin(math.pi / 8 + k * math.pi / 4)) for k in range(8)]


def drum():
    kit.prism(octagon(APOTHEM), SPRING, DRUM, STONE)


def lunettes():
    for turn in (45.0, 135.0, 225.0, 315.0):
        with kit.frame(turn=turn):
            kit.prism(arc(6.2, 6.0, SPRING + 1.0, 12), APOTHEM - 0.6, APOTHEM + 0.5, STONE_SHADE, axis="y")


def dome():
    z = DRUM
    lower = [(r, z + h) for r, h in LOWER]
    upper = [(r, z + h) for r, h in UPPER]
    profile = [(r, h, PANE) for r, h in lower[:-1]]
    profile += [(r, z + h, IRON) for r, h in LEDGE]
    profile += [(r, h, PANE) for r, h in upper[:-1]] + [(*upper[-1], IRON)]
    kit.lathe(profile, PANE, segments=48)
    kit.ribs(lower, 16, RIB, PROUD, IRON)
    kit.ribs(upper, 16, RIB, PROUD, IRON)
    r0, r1, h0, h1 = BAND
    kit.ring(r0, r1, z + h0, z + h1, IRON)
    top = z + UPPER[-1][1]
    kit.openings(kit.Arc(LANTERN), 16, top, top + LANTERN_TALL, 1.2, top + 0.2, top + LANTERN_TALL - 0.25, IRON, PANE, depth=0.6, back=0.6)
    hat = [(r, top + LANTERN_TALL + h) for r, h in HAT]
    kit.lathe(hat, PANE, segments=32)
    kit.ribs(hat[1:-1], 16, RIB, PROUD, IRON)


with kit.frame(*CENTRE):
    kit.carve(drum, lunettes)
    for turn, length, depth, walled in ARMS:
        with kit.frame(turn=turn):
            arm(length, depth, walled)
    dome()

kit.finish("galleria_vittorio_emanuele")
