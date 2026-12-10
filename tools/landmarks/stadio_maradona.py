import itertools
import math

from mathutils import Vector

import kit

CONCRETE, SEATS, WHITE, PANEL, DARK, TRACK = "concrete", "seat_blue", "marble", "lead_pale", "anthracite", "glass_pale"

TRUE_TURN, CENTRE = -2.8, (-0.1, 0.4)
FACE = kit.Superellipse(112.2, 144.4, 2.3)

PYLONS = 28
ROOF_IN, ROOF_OUT_Z, ROOF_IN_Z, ROOF_T = -42.0, 29.0, 30.0, 0.8
BARREL, FOLDS, FOLD_H = 1.8, 8, 0.5
FRONT = -51.6
GRASS = (37.0, 55.5)
TRACK_Z, APRON = 0.1, 5.0

BOWL = [
    (-26.0, 0.0, DARK),
    (-26.0, 5.0, CONCRETE),
    (-5.0, 13.2, CONCRETE),
    (-5.0, 17.3, CONCRETE),
    (-7.0, 17.3, CONCRETE),
    (-7.0, 16.5, CONCRETE),
    (-9.0, 16.5, SEATS),
    (-36.0, 8.5, CONCRETE),
    (-36.0, 7.2, CONCRETE),
    (-39.0, 7.2, SEATS),
    (FRONT, 2.2, CONCRETE),
    (FRONT, 0.0),
]
UPPER, LOWER = (BOWL[6], BOWL[7]), (BOWL[9], BOWL[10])

THIRD = [(-15.0, 18.0, DARK), (-3.5, 22.3, CONCRETE), (-3.5, 25.0, CONCRETE), (-15.0, 20.0, CONCRETE)]
GIRDER = [(-3.6, 22.3), (-1.4, 22.3), (-1.4, 24.0), (-3.6, 24.0)]

LEG, LEG_X, LEG_Y = 1.1, 2.2, (-0.55, -3.55)
LEVELS = [0.5, 7.0, 14.0, 21.0, ROOF_OUT_Z - ROOF_T]
BRACE = 0.4


def station(u):
    p, n = FACE.at(u % FACE.length)
    return p, math.degrees(math.atan2(n.x, n.y))


def pylon_u(k):
    return (k + 0.5) * FACE.length / PYLONS


def roof_z(v):
    return ROOF_OUT_Z + (ROOF_IN_Z - ROOF_OUT_Z) * v / ROOF_IN


def bowl():
    kit.sweep(FACE, BOWL, CONCRETE)
    kit.sweep(FACE, [(0.0, TRACK_Z), (BOWL[0][0], TRACK_Z)], CONCRETE)
    kit.sweep(FACE, THIRD, CONCRETE, closed=True)
    kit.sweep(FACE, GIRDER, WHITE, closed=True)
    for k in range(PYLONS * 2):
        p, bearing = station((k + 0.25) * FACE.length / (PYLONS * 2))
        with kit.frame(p.x, p.y, turn=bearing):
            kit.prism([(-16.6, 0.0), (-15.0, 0.0), (-5.4, 13.0), (-7.0, 13.0)], -0.6, 0.6, CONCRETE, axis="x")
            for (v0, z0, _), (v1, z1, _) in (UPPER, LOWER):
                strip = [(v0 - 0.1, z0 + 0.12), (v1 + 0.1, z1 + 0.12), (v1 + 0.1, z1 - 0.2), (v0 - 0.1, z0 - 0.2)]
                kit.prism(strip, -0.7, 0.7, CONCRETE, axis="x")


def pylon(k):
    p, bearing = station(pylon_u(k))
    top = LEVELS[-1]
    with kit.frame(p.x, p.y, turn=bearing):
        for x in (-LEG_X, LEG_X):
            for y in LEG_Y:
                kit.box(x - LEG / 2, y - LEG / 2, 0.0, x + LEG / 2, y + LEG / 2, top, WHITE)
        y_out, y_in = LEG_Y
        for i, (z0, z1) in enumerate(itertools.pairwise(LEVELS)):
            for y in LEG_Y:
                kit.bar((-LEG_X, y, z0), (LEG_X, y, z1), BRACE, WHITE, capped=False)
                kit.bar((LEG_X, y, z0), (-LEG_X, y, z1), BRACE, WHITE, capped=False)
            for x in (-LEG_X, LEG_X):
                a, b = (y_out, y_in) if i % 2 else (y_in, y_out)
                kit.bar((x, a, z0), (x, b, z1), BRACE, WHITE, capped=False)
            if i:
                for y in LEG_Y:
                    kit.bar((-LEG_X, y, z0), (LEG_X, y, z0), BRACE, WHITE, capped=False)
    a, b = FACE.point(pylon_u(k), -1.0), FACE.point(pylon_u(k), ROOF_IN + 0.6)
    bottom = ROOF_OUT_Z - ROOF_T - 3.4
    kit.truss(a, b, bottom, top, 1.6, 0.8, WHITE, panel=6.0, brace=0.7, rise0=2.6, rise1=ROOF_IN_Z - ROOF_OUT_Z)
    tip = Vector(FACE.point(pylon_u(k), ROOF_IN + 1.0))
    with kit.frame(tip.x, tip.y, turn=bearing):
        kit.box(-2.0, -0.6, roof_z(ROOF_IN) - 3.0, 2.0, 0.6, roof_z(ROOF_IN) + 1.6, WHITE)


# One bay's roof section across its width, as (fraction of the bay, height above the roof line, colour of the strip after it).
def profile(width):
    f0 = BARREL / width
    out = [(f0 * math.cos(math.pi / 2 * (1 - i / 4)), BARREL * math.sin(math.pi / 2 * (1 - i / 4)), WHITE) for i in range(4)]
    for j in range(2 * FOLDS + 1):
        f = f0 + (1 - 2 * f0) * j / (2 * FOLDS)
        out.append((f, FOLD_H * (j % 2), PANEL if j < 2 * FOLDS else WHITE))
    out += [(1 - f, h, WHITE) for f, h, _ in reversed(out[:4])]
    return out


def roof():
    width = FACE.length / PYLONS
    shape = profile(width)
    for k in range(PYLONS):
        u0 = pylon_u(k)
        cols = []
        for f, h, colour in shape:
            u = u0 + f * width
            o, i = Vector(FACE.point(u % FACE.length, 0.0)), Vector(FACE.point(u % FACE.length, ROOF_IN))
            cols.append(
                (
                    o.to_3d() + Vector((0, 0, ROOF_OUT_Z + h)),
                    i.to_3d() + Vector((0, 0, ROOF_IN_Z + h)),
                    o.to_3d() + Vector((0, 0, ROOF_OUT_Z - ROOF_T)),
                    i.to_3d() + Vector((0, 0, ROOF_IN_Z - ROOF_T)),
                    colour,
                )
            )
        outward = Vector(FACE.at((u0 + width / 2) % FACE.length)[1]).to_3d()
        with kit.welded():
            for (to0, ti0, bo0, bi0, colour), (to1, ti1, bo1, bi1, _) in itertools.pairwise(cols):
                kit.face([to0, to1, ti1, ti0], (0, 0, 1), colour, smooth=True)
        for (to0, ti0, bo0, bi0, colour), (to1, ti1, bo1, bi1, _) in itertools.pairwise(cols):
            kit.face([bo0, bo1, bi1, bi0], (0, 0, -1), PANEL)
            kit.face([bo0, bo1, to1, to0], outward, WHITE)
            kit.face([bi0, bi1, ti1, ti0], -outward, WHITE if colour == WHITE else PANEL)


def _hit(direction, half):
    sx = half[0] / abs(direction.x) if abs(direction.x) > 1e-9 else math.inf
    sy = half[1] / abs(direction.y) if abs(direction.y) > 1e-9 else math.inf
    return direction * min(sx, sy)


def track():
    kit.sweep(FACE, [(FRONT, TRACK_Z), (FRONT - APRON, TRACK_Z)], TRACK)
    edge = [Vector(p) for p in kit.trace(FACE, FRONT - APRON, step=3.0)]
    inner = [_hit(p.normalized(), GRASS) for p in edge]
    corners = [Vector((sx * GRASS[0], sy * GRASS[1])) for sx, sy in ((1, 1), (1, -1), (-1, -1), (-1, 1))]

    def bearing(p):
        return math.atan2(p.x, p.y) % (2 * math.pi)

    def lift(p, z=TRACK_Z):
        return (p.x, p.y, z)

    for i in range(len(edge)):
        j = (i + 1) % len(edge)
        b0 = bearing(inner[i])
        span = (bearing(inner[j]) - b0) % (2 * math.pi)
        between = sorted((c for c in corners if 0 < (bearing(c) - b0) % (2 * math.pi) < span), key=lambda c: (bearing(c) - b0) % (2 * math.pi))
        hole = [inner[i], *between, inner[j]]
        kit.face([lift(edge[i]), lift(edge[j]), *(lift(p) for p in hole[::-1])], (0, 0, 1), TRACK)
    for a, b in itertools.pairwise(corners + corners[:1]):
        mid = (a + b) / 2
        kit.face([lift(a, 0.0), lift(b, 0.0), lift(b), lift(a)], (-mid.x, -mid.y, 0.0), TRACK)


with kit.frame(*CENTRE, turn=TRUE_TURN):
    bowl()
    for k in range(PYLONS):
        pylon(k)
    roof()
    track()
kit.finish("stadio_maradona")
