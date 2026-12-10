import math

import kit

STONE, SHADE, GLASS, ROOF = "ochre", "ochre_shade", "glass", "lead"

AXIS = -2.7

HALF, BACK, FRONT = 6.3, -10.0, 9.9
BATTER = 0.3
WALL_TOP, COPING_TOP = 5.6, 6.4
PARAPET = 0.35
ROOF_EAVES, ROOF_RISE = 5.9, 0.45

PIER = 1.7
RECESS_TOP, RECESS_DEPTH = 4.7, 1.8
COLUMNS = (-3.1, -1.4, 1.4, 3.1)
SHAFT = 0.38
SCREEN_TOP, SCREEN_FACE, SCREEN_BACK = 2.4, 0.3, 0.9
JAMB, JAMB_TOP = (0.7, 1.4), 3.4
PANELS = ((1.6, 2.95), (3.2, 4.45))

ANNEX_X, ANNEX_Y = (HALF + AXIS - 0.2, 9.6), (4.1, 8.6)
ANNEX_TOP, ANNEX_COPING = 3.1, 3.7

# (y0, y1, width, passage top, cornice from, cornice flare, top), as measured from the photographs.
GATES = [
    (38.3, 40.7, 3.6, 4.0, 5.0, 0.25, 6.0),
    (58.3, 61.4, 3.9, 4.5, 5.6, 0.45, 7.0),
]
PASSAGE = 1.4
GATE_BATTER = 0.2


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


# The cavetto: a torus roll (unless roll=False), the concave flare `flare` out to the top slab, `height` from z.
def cavetto(z, height, flare, roll=True, steps=5):
    section, z0 = [(0.0, z)], z
    if roll:
        r = min(0.12, flare * 0.4)
        section += [(r, z + 0.06), (r, z + 0.18), (0.0, z + 0.24)]
        z0 = z + 0.24
    slab = min(0.22, height * 0.3)
    rise = z + height - slab - z0
    for i in range(1, steps + 1):
        t = i / steps
        section.append((flare * (1 - math.cos(t * math.pi / 2)), z0 + rise * math.sin(t * math.pi / 2)))
    section.append((flare, z + height))
    return section


def temple_rings():
    x0, x1 = AXIS - HALF, AXIS + HALF
    base = rect(x0, BACK, x1, FRONT)
    top = rect(x0 + BATTER, BACK + BATTER, x1 - BATTER, FRONT)
    return base, top


def gate_rings(y0, y1, width, z):
    w = width / 2
    base = rect(AXIS - w, y0, AXIS + w, y1)
    top = rect(AXIS - w + GATE_BATTER, y0 + GATE_BATTER / 2, AXIS + w - GATE_BATTER, y1 - GATE_BATTER / 2)
    return base, top


# A battered block from its base ring to its top ring at z, closed below so a boolean can cut it.
def block(base, top, z):
    middle = (sum(x for x, _ in base) / len(base), sum(y for _, y in base) / len(base))
    kit.loft([(0.0, [middle] * len(base)), (0.0, base), (z, top)], STONE, cap=STONE, smooth=False)


def body():
    block(*temple_rings(), WALL_TOP)
    for y0, y1, width, _, zc, _, _ in GATES:
        block(*gate_rings(y0, y1, width, zc), zc)


def cuts():
    with kit.side((AXIS - HALF, FRONT), (AXIS + HALF, FRONT)) as length:
        kit.hole(kit.opening(length - 2 * PIER, -1.0, RECESS_TOP, RECESS_TOP, u=length / 2), RECESS_DEPTH, SHADE, GLASS)
    for y0, y1, _, top, _, _, _ in GATES:
        kit.prism(rect(AXIS - PASSAGE / 2, -1.0, AXIS + PASSAGE / 2, top), y0 - 1.0, y1 + 1.0, SHADE, axis="y")


def screens():
    y0, y1 = FRONT - SCREEN_BACK, FRONT - SCREEN_FACE
    for side in (-1, 1):
        a, b = sorted((AXIS + side * JAMB[1], AXIS + side * (HALF - PIER + 0.05)))
        kit.box(a, y0, 0.0, b, y1, SCREEN_TOP, STONE)
        kit.box(a, y0 - 0.1, SCREEN_TOP, b, y1 + 0.12, SCREEN_TOP + 0.22, STONE)
        a, b = sorted((AXIS + side * JAMB[0], AXIS + side * JAMB[1]))
        kit.box(a, y0, 0.0, b, y1 + 0.15, JAMB_TOP, STONE)
        kit.box(a - 0.1, y0 - 0.1, JAMB_TOP, b + 0.1, y1 + 0.27, JAMB_TOP + 0.22, STONE)


def panels():
    with kit.side((AXIS - HALF, FRONT - SCREEN_FACE), (AXIS + HALF, FRONT - SCREEN_FACE)) as length:
        for side in (-1, 1):
            for a, b in PANELS:
                u = HALF + side * (a + b) / 2
                kit.hole(kit.opening(b - a, 0.3, 2.0, 2.0, u=u), 0.1, SHADE, SHADE, proud=0.3)


def column(x, y):
    profile = [(SHAFT + 0.06, 0.0), (SHAFT + 0.06, 0.25), (SHAFT, 0.3), (SHAFT * 0.92, 3.7)]
    profile += [(SHAFT * 0.92 + 0.32 * math.sin(math.pi / 2 * i / 4) ** 1.5, 3.7 + 0.75 * i / 4) for i in range(1, 5)]
    profile += [(0.0, 4.45)]
    kit.lathe(profile, STONE, x, y, segments=16)
    kit.box(x - 0.42, y - 0.42, 4.45, x + 0.42, y + 0.42, RECESS_TOP + 0.05, STONE)


def coping(points, z, height, flare, parapet=0.0, eaves=0.0, roll=True):
    section = cavetto(z, height, flare, roll)
    if parapet:
        section += [(-parapet, z + height), (-parapet, eaves)]
    kit.sweep(kit.Loop(points), section, STONE, cap=None if parapet else STONE)


def roof(x0, y0, x1, y1, z0, eaves, rise):
    kit.box(x0, y0, z0, x1, y1, eaves, STONE)
    kit.hip(x0, x1, y0, y1, eaves, rise, ROOF)


def temple():
    _, top = temple_rings()
    coping(top, WALL_TOP, COPING_TOP - WALL_TOP, 0.3, PARAPET, ROOF_EAVES)
    (x0, y0), _, (x1, y1), _ = top
    roof(x0 + PARAPET, y0 + PARAPET, x1 - PARAPET, y1 - PARAPET, WALL_TOP, ROOF_EAVES, ROOF_RISE)
    for u in COLUMNS:
        column(AXIS + u, FRONT - 0.55)


def annex():
    (x0, x1), (y0, y1) = ANNEX_X, ANNEX_Y
    b = 0.12
    base, top = rect(x0, y0, x1, y1), rect(x0, y0 + b, x1 - b, y1 - b)
    block(base, top, ANNEX_TOP)
    eaves = ANNEX_COPING - 0.4
    coping(top, ANNEX_TOP, ANNEX_COPING - ANNEX_TOP, 0.15, 0.3, eaves, roll=False)
    (x0, y0), _, (x1, y1), _ = top
    roof(x0 + 0.3, y0 + 0.3, x1 - 0.3, y1 - 0.3, ANNEX_TOP, eaves, 0.3)


def gates():
    for y0, y1, width, top, zc, flare, z1 in GATES:
        _, ring = gate_rings(y0, y1, width, zc)
        coping(ring, zc, z1 - zc, flare)


kit.carve(body, cuts)
kit.carve(screens, panels)
temple()
annex()
gates()

kit.finish("templo_de_debod", cell=1.0)
