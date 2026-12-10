import math

import kit

CONCRETE, WHITE, DARK, BLUE, GARNET, GLASS = "concrete", "marble", "anthracite", "seat_blue_deep", "garnet", "glass"

FACE = kit.Superellipse(110.0, 125.0, 2.6)
CORE = -6.0

BOWL = [
    (CORE, 0.0, DARK),
    (CORE, 46.0, CONCRETE),
    (-2.0, 49.0, CONCRETE),
    (-4.5, 49.0, GARNET),
    (-28.0, 31.0, WHITE),
    (-28.0, 29.6, DARK),
    (-22.0, 29.6, GLASS),
    (-22.0, 26.8, CONCRETE),
    (-23.0, 26.8, BLUE),
    (-45.0, 14.0, WHITE),
    (-45.0, 12.6, DARK),
    (-41.0, 12.6, GLASS),
    (-41.0, 10.6, CONCRETE),
    (-42.0, 10.6, GARNET),
    (-63.0, 1.2, CONCRETE),
    (-63.0, 0.0),
]
TIERS = [(BOWL[3], BOWL[4]), (BOWL[8], BOWL[9]), (BOWL[13], BOWL[14])]

# Terrace rings round the outside: (z, thickness, reach beyond the facade).
TERRACES = [(13.0, 2.2, 4.0), (24.0, 2.2, 7.0), (35.0, 2.2, 10.0)]
RING_Z, RING_TOP, RING_OUT = 44.0, 49.6, 15.0

BAYS = 56
AISLES = 112

MAIN = (62.0, 118.0)
BOXES = [(-22.0, 22.0, DARK), (-22.0, 29.6, CONCRETE), (-26.0, 29.6, GLASS), (-26.0, 22.0, CONCRETE)]


def station(u):
    p, n = FACE.at(u % FACE.length)
    return p, math.degrees(math.atan2(n.x, n.y))


def ring(v0, v1, z0, z1, face, top, under):
    kit.sweep(FACE, [(v1, z0, face), (v1, z1, top), (v0, z1, under), (v0, z0, under)], face, closed=True)


def terraces():
    for z, t, reach in TERRACES:
        ring(CORE - 0.5, reach, z, z + t, WHITE, CONCRETE, CONCRETE)
    ring(CORE - 0.5, RING_OUT, RING_Z, RING_TOP, WHITE, WHITE, CONCRETE)


def posts():
    for k in range(BAYS):
        p, bearing = station((k + 0.5) * FACE.length / BAYS)
        with kit.frame(p.x, p.y, turn=bearing):
            kit.box(-0.8, 0.0, 0.0, 0.8, 1.6, TERRACES[0][0], WHITE)
            kit.box(-0.45, 2.2, TERRACES[0][0] + TERRACES[0][1], 0.45, 3.1, RING_Z, WHITE)
            kit.prism([(CORE, RING_Z), (RING_OUT - 0.5, RING_Z), (RING_OUT - 0.5, RING_Z - 0.6), (CORE, RING_Z - 3.0)], -0.4, 0.4, DARK, axis="x")


# A stair aisle down a tier's rake and, every other one, a vomitory mouth halfway down.
def aisles():
    for k in range(AISLES):
        p, bearing = station((k + 0.25) * FACE.length / AISLES)
        with kit.frame(p.x, p.y, turn=bearing):
            for i, ((v0, z0, _), (v1, z1, _)) in enumerate(TIERS):
                kit.prism([(v0, z0 + 0.15), (v1, z1 + 0.15), (v1, z1 - 0.3), (v0, z0 - 0.3)], -0.6, 0.6, CONCRETE, axis="x")
                if i and k % 2:
                    vm = (v0 + v1) / 2
                    zm = (z0 + z1) / 2
                    slope = (z0 - z1) / (v0 - v1)
                    back = vm + 3.5
                    hood = [(vm, zm - 0.4), (vm, zm + 2.2), (back, zm + 2.2), (back, zm + slope * 3.5 - 0.4)]
                    kit.prism(hood, 0.8, 3.6, CONCRETE, axis="x", edges=[DARK, CONCRETE, CONCRETE, CONCRETE])


# The main stand's double ring of boxes, a second glazed row under the first along the west side.
def boxes():
    arc = kit.Superellipse(110.0, 125.0, 2.6, start=MAIN[0], end=MAIN[1])
    kit.sweep(arc, BOXES, CONCRETE, closed=True)
    for u, sign in ((0.0, -1.0), (arc.length, 1.0)):
        p, n = arc.at(u)
        t = (sign * n.y, -sign * n.x, 0.0)
        kit.face([(p.x + n.x * v, p.y + n.y * v, z) for v, z, _ in BOXES], t, CONCRETE)


kit.sweep(FACE, BOWL, CONCRETE)
terraces()
posts()
aisles()
boxes()
kit.finish("camp_nou")
