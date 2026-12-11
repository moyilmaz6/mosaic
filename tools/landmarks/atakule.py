import math

import kit

STONE, SLOT, BAND, DOME, METAL = "marble", "glass", "glass_pale", "glass_light", "steel"

SHAFT_BASE, SHAFT_TOP, NOTCH = 4.8, 3.7, 0.8
SHAFT_Z, COLLAR_Z = 89.0, 94.4
PLINTH_R, PLINTH_Z = 11.8, 9.2

# (z, apothem of the long sides, colour of the band above): the lower cone, its tray, the dark glazing, the middle tray, the pale glazing.
TIERS = [
    (COLLAR_Z, 3.2, STONE),
    (97.6, 9.0, STONE),
    (98.6, 9.0, STONE),
    (98.6, 8.5, SLOT),
    (102.4, 8.5, STONE),
    (103.4, 11.3, STONE),
    (104.6, 11.3, STONE),
    (104.6, 10.3, BAND),
    (106.4, 10.3, None),
]

SAUCER = [
    (11.2, 106.2), (12.6, 106.5), (13.9, 107.3), (14.8, 108.5), (15.25, 109.8), (15.3, 110.8),
    (15.15, 112.3), (14.85, 113.8), (14.6, 115.0), (12.7, 115.0),
]
DECK_Z = 115.0
DOME_R, DOME_RISE = 12.7, 10.0
DOME_SIDES, DOME_ROWS = 20, 6
LATTICE = 0.16
FINIAL = 127.7
SHORT = 1.096


def notched(h, n):
    out = []
    for sx, sy in ((1, 1), (-1, 1), (-1, -1), (1, -1)):
        corner = [(sx * h, sy * (h - n)), (sx * (h - n), sy * (h - n)), (sx * (h - n), sy * h)]
        out += corner if sx * sy > 0 else corner[::-1]
    return out


# The tiers' plan: twelve sides at 30 degree steps, four long ones facing the shaft's corners, two short ones across each corner between.
def twelve(apothem):
    lines = []
    for k in range(12):
        a = math.radians(45.0 + 30.0 * k)
        lines.append((math.cos(a), math.sin(a), apothem * (1.0 if k % 3 == 0 else SHORT)))
    out = []
    for (a1, b1, c1), (a2, b2, c2) in zip(lines[-1:] + lines[:-1], lines):
        det = a1 * b2 - a2 * b1
        out.append(((c1 * b2 - c2 * b1) / det, (a1 * c2 - a2 * c1) / det))
    return out


def shaft():
    def at(z):
        return SHAFT_BASE + (SHAFT_TOP - SHAFT_BASE) * z / SHAFT_Z

    rings = [(z, notched(at(z), NOTCH * at(z) / SHAFT_TOP)) for z in (0.0, SHAFT_Z)]
    edges = [SLOT, SLOT, STONE] * 4
    kit.loft(rings, STONE, edges=edges, smooth=False)
    kit.box(-SHAFT_TOP, -SHAFT_TOP, SHAFT_Z, SHAFT_TOP, SHAFT_TOP, COLLAR_Z, STONE)


def head():
    rings = [(z, twelve(a), c) if c else (z, twelve(a)) for z, a, c in TIERS]
    kit.loft(rings, STONE, cap=STONE, smooth=False)
    kit.lathe(SAUCER, STONE, segments=96)
    kit.wall(kit.Loop(twelve(11.3)), 104.6, 105.7, 0.25, METAL, offset=-0.1)
    kit.ring(14.3, 14.5, DECK_Z, DECK_Z + 1.2, METAL, segments=96)


def dome_point(row, j):
    t = (math.pi / 2) * row / DOME_ROWS
    r, z = DOME_R * math.cos(t), DECK_Z + DOME_RISE * math.sin(t)
    a = 2 * math.pi * (j + 0.5 * row) / DOME_SIDES
    return (r * math.cos(a), r * math.sin(a), z)


# The dome as a geodesic-like shell: rings staggered by half a bay, flat triangular facets, a lattice of bars on their edges.
def dome():
    apex = (0.0, 0.0, DECK_Z + DOME_RISE)
    grid = [[dome_point(row, j) for j in range(DOME_SIDES)] for row in range(DOME_ROWS)]
    edges = set()
    for row in range(DOME_ROWS - 1):
        lo, hi = grid[row], grid[row + 1]
        for j in range(DOME_SIDES):
            k = (j + 1) % DOME_SIDES
            for tri in ((lo[j], lo[k], hi[j]), (lo[k], hi[k], hi[j])):
                kit.face(list(tri), outward(tri), DOME)
            edges |= {(lo[j], lo[k]), (lo[k], hi[j]), (lo[j], hi[j])}
    top = grid[-1]
    for j in range(DOME_SIDES):
        k = (j + 1) % DOME_SIDES
        tri = (top[j], top[k], apex)
        kit.face(list(tri), outward(tri), DOME)
        edges |= {(top[j], top[k]), (top[j], apex)}
    for p, q in edges:
        kit.bar(proud(p), proud(q), LATTICE, METAL, sides=4)
    kit.ring(DOME_R - 0.3, DOME_R + 0.3, DECK_Z, DECK_Z + 0.5, METAL, segments=DOME_SIDES * 2, smooth=False)
    kit.cylinder(0.4, apex[2] - 0.6, apex[2] + 0.4, METAL, segments=10)
    kit.cylinder(0.25, apex[2] + 0.4, FINIAL, METAL, segments=8, top=0.12)


def outward(points):
    x, y, z = (sum(p[i] for p in points) / len(points) for i in range(3))
    return (x, y, z - DECK_Z)


def proud(p):
    x, y, z = p
    d = math.sqrt(x * x + y * y + (z - DECK_Z) ** 2) or 1.0
    return (x + x / d * LATTICE, y + y / d * LATTICE, z + (z - DECK_Z) / d * LATTICE)


kit.cylinder(PLINTH_R, 0.0, PLINTH_Z, STONE, segments=48)
shaft()
head()
dome()

kit.finish("atakule")
