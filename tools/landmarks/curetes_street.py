import math

import kit

MARBLE, MARBLE_SHADE = "marble", "marble_shade"
RUBBLE, RUBBLE_SHADE = "travertine", "travertine_shade"
FLOOR = "travertine_shade"
BRICK = "brick_ochre"
VOID = "void"
SLAB = 0.2

MEMMIUS_PLAN = [(0.5, 51.5), (-7.3, 62.2), (5.2, 71.3), (12.9, 60.7), (10.2, 58.7)]
MEMMIUS_AT = (2.83, 61.43, -36.6)
MEMMIUS_HALF = (7.72, 6.55)

TRAJAN_PLAN = [(5.8, -62.8), (4.4, -49.8), (-3.5, -50.6), (-2.1, -63.6)]
GATEHOUSE_PLAN = [(-4.3, -42.7), (3.6, -41.9), (4.4, -49.8), (-3.5, -50.6)]
TRAJAN_AT = (1.15, -56.7, 83.9)
TRAJAN_SPAN = (-14.4, 6.5)
TRAJAN_CENTRE = -3.5
TRAJAN_COLUMNS = (4.9, 2.3, -1.2, -5.8, -9.7, -13.2)
TRAJAN_FRONT, TRAJAN_BACK = 3.2, 1.6
TRAJAN_ENTABLATURES = ((1.6, 5.6, 5.5), (-1.9, -0.5, 6.2), (-10.4, -5.1, 6.2))

BEHIND_PLAN = [(-11.5, -59.8), (-10.7, -59.8), (-6.5, -64.3), (-11.1, -68.6), (-13.3, -67.8), (-16.4, -63.1)]
BEHIND_WALL = (1.0, 2.0)

HERCULES_AT = (10.1, 30.7, 3.3)
HERCULES_HALF = 1.5

HADRIAN_PLAN = [(28.6, -200.5), (27.2, -192.7), (25.6, -192.9), (27.1, -200.8)]
HADRIAN_AT = (27.1, -196.7, -100.5)
HADRIAN_SUPPORTS = (-3.3, -0.4, 3.3)

OCTAGON_AT = (24.8, -166.3)


def floor(plan):
    kit.prism(plan, 0.0, SLAB, FLOOR)


def pier(x, y, z0, z1, w, d, colour=MARBLE, cap=0.0):
    kit.box(x - w / 2, y - d / 2, z0, x + w / 2, y + d / 2, z1, colour)
    if cap:
        kit.box(x - w / 2 - cap, y - d / 2 - cap, z1, x + w / 2 + cap, y + d / 2 + cap, z1 + 0.35, colour)


def memmius():
    floor(MEMMIUS_PLAN)
    hx, hy = MEMMIUS_HALF
    with kit.frame(*MEMMIUS_AT[:2], turn=MEMMIUS_AT[2]):
        kit.box(-hx + 0.4, -hy + 0.4, SLAB, hx - 0.4, hy - 0.4, 1.4, RUBBLE)
        kit.box(-hx + 0.8, -hy + 0.8, 1.4, hx - 0.8, hy - 0.8, 1.75, MARBLE)
        kit.box(-hx + 1.2, -hy + 1.2, 1.75, hx - 1.2, hy - 1.2, 2.1, MARBLE)
        top = 2.1
        cx, cy = hx - 3.6, -hy + 3.2
        kit.box(cx - 2.4, cy - 1.6, top, cx + 2.4, cy + 1.6, top + 0.6, MARBLE_SHADE)
        kit.box(cx - 2.2, cy - 1.4, top + 0.6, cx + 2.2, cy + 1.4, top + 1.7, MARBLE)
        kit.box(cx - 2.45, cy - 1.65, top + 1.7, cx + 2.45, cy + 1.65, top + 2.25, MARBLE)
        for u in (-1.2, 1.2):
            kit.box(cx + u - 1.0, cy - 0.9, top + 2.25, cx + u + 1.0, cy - 0.3, top + 4.7, MARBLE)
        kit.box(cx - 0.25, cy - 0.85, top + 2.25, cx + 0.25, cy + 0.6, top + 5.0, MARBLE_SHADE)
        for u in (-1.3, 1.3):
            pier(cx + u, cy + 1.0, top + 2.25, top + 6.0, 0.9, 0.9, MARBLE)
        kit.box(cx - 2.0, cy + 0.45, top + 6.0, cx + 2.0, cy + 1.55, top + 6.6, MARBLE)
        for x, y, h in ((-hx + 2.0, -hy + 2.0, 3.6), (-1.5, -hy + 2.0, 2.8), (-hx + 2.0, 1.5, 2.2), (hx - 2.0, hy - 2.0, 3.0)):
            pier(x, y, top, top + h, 1.0, 1.0, MARBLE, cap=0.1)
        kit.cylinder(0.4, top, top + 4.2, MARBLE, -hx + 1.4, hy - 1.4, segments=12)


def corinthian(x, y, z0, z1, r):
    kit.lathe([(1.3 * r, z0), (1.3 * r, z0 + 0.15), (r, z0 + 0.3)], MARBLE, x, y, segments=12)
    kit.cylinder(r, z0 + 0.3, z1 - 2.2 * r, MARBLE, x, y, segments=12, top=0.9 * r)
    kit.lathe([(0.9 * r, z1 - 2.2 * r), (1.25 * r, z1 - 0.6 * r), (1.6 * r, z1 - 0.25 * r)], MARBLE, x, y, segments=12)
    kit.box(x - 1.6 * r, y - 1.6 * r, z1 - 0.25 * r, x + 1.6 * r, y + 1.6 * r, z1, MARBLE)


def pedestal(x, y, z0, z1, w):
    kit.box(x - w / 2 - 0.12, y - w / 2 - 0.12, z0, x + w / 2 + 0.12, y + w / 2 + 0.12, z0 + 0.3, MARBLE)
    kit.box(x - w / 2, y - w / 2, z0 + 0.3, x + w / 2, y + w / 2, z1 - 0.3, MARBLE)
    kit.box(x - w / 2 - 0.12, y - w / 2 - 0.12, z1 - 0.3, x + w / 2 + 0.12, y + w / 2 + 0.12, z1, MARBLE)


def entablature(x0, x1, y0, y1, z0, z1):
    kit.box(x0, y0, z0, x1, y1, z0 + 0.45 * (z1 - z0), MARBLE)
    kit.box(x0 - 0.1, y0, z0 + 0.45 * (z1 - z0), x1 + 0.1, y1 + 0.1, z0 + 0.7 * (z1 - z0), MARBLE_SHADE)
    kit.box(x0 - 0.3, y0, z0 + 0.7 * (z1 - z0), x1 + 0.3, y1 + 0.3, z1, MARBLE)


def trajan():
    floor(TRAJAN_PLAN)
    floor(GATEHOUSE_PLAN)
    x0, x1 = TRAJAN_SPAN
    with kit.frame(*TRAJAN_AT[:2], turn=TRAJAN_AT[2]):
        kit.box(x0, -3.9, SLAB, x1, -2.2, 4.4, RUBBLE, top=RUBBLE_SHADE)
        kit.box(x0, -2.2, SLAB, x1, -2.0, 1.2, MARBLE)
        kit.box(x0, TRAJAN_FRONT - 0.7, SLAB, x1, TRAJAN_FRONT + 0.7, 1.8, BRICK)
        kit.box(x0, TRAJAN_FRONT - 0.8, 1.8, x1, TRAJAN_FRONT + 0.8, 2.0, MARBLE)
        for x in TRAJAN_COLUMNS:
            kit.box(x - 0.7, TRAJAN_FRONT - 0.7, SLAB, x + 0.7, TRAJAN_FRONT + 0.75, 1.8, RUBBLE)
            pedestal(x, TRAJAN_FRONT, 2.0, 3.5, 1.0)
            corinthian(x, TRAJAN_FRONT, 3.5, 4.8, 0.36)
        for x in TRAJAN_COLUMNS[1:5]:
            kit.box(x - 0.6, TRAJAN_BACK - 0.6, SLAB, x + 0.6, TRAJAN_BACK + 0.6, 2.0, RUBBLE)
            pedestal(x, TRAJAN_BACK, 2.0, 3.5, 0.9)
            corinthian(x, TRAJAN_BACK, 3.5, 4.8, 0.33)
        c = TRAJAN_CENTRE
        kit.box(c - 0.6, 1.4, SLAB, c + 0.6, 2.4, 2.9, MARBLE)
        kit.box(c - 0.75, 1.25, 2.9, c + 0.75, 2.55, 3.3, MARBLE)
        kit.box(c - 1.5, -2.0, SLAB, c + 1.5, -1.2, 3.8, MARBLE_SHADE)
        for a, b, z1 in TRAJAN_ENTABLATURES:
            entablature(a + 0.3, b - 0.3, TRAJAN_BACK - 0.8, TRAJAN_FRONT + 0.6, 4.8, z1)
        for x in (c - 2.3, c + 2.3):
            for y in (TRAJAN_FRONT, TRAJAN_BACK):
                pedestal(x, y, 6.2, 6.9, 0.8)
                corinthian(x, y, 6.9, 8.4, 0.3)
        entablature(c - 2.9, c + 2.9, TRAJAN_BACK - 0.5, TRAJAN_FRONT + 0.5, 8.4, 9.0)
        kit.pediment(c - 3.3, c + 3.3, TRAJAN_BACK - 0.6, TRAJAN_FRONT + 0.8, 9.0, 1.1, MARBLE, MARBLE, MARBLE_SHADE, depth=0.35, frame=0.35)


def behind():
    floor(BEHIND_PLAN)
    thick, height = BEHIND_WALL
    ring, inner = kit.offset(BEHIND_PLAN, 0.0), kit.offset(BEHIND_PLAN, -thick)
    kit.loft([(SLAB, ring), (height, ring), (height, inner), (SLAB, inner)], RUBBLE, smooth=False)
    kit.prism(inner, SLAB, 0.5, RUBBLE_SHADE)


def hercules():
    with kit.frame(*HERCULES_AT[:2], turn=HERCULES_AT[2]):
        for s in (-1, 1):
            x = s * HERCULES_HALF
            kit.box(x - 0.85, -1.15, 0.0, x + 0.85, 1.15, 0.35, MARBLE)
            kit.box(x - 0.7, -1.0, 0.35, x + 0.7, 1.0, 0.7, MARBLE)
            kit.box(x - 0.55, -0.85, 0.7, x + 0.55, 0.85, 3.9, MARBLE)
            kit.box(x - 0.32, -1.0, 1.2, x + 0.32, -0.85, 3.6, MARBLE)
            kit.box(x - 0.68, -0.98, 3.9, x + 0.68, 0.98, 4.35, MARBLE)
            kit.box(x - 0.55, -0.85, 4.35, x + 0.55, 0.85, 4.6, MARBLE_SHADE)


def hadrians_gate():
    floor(HADRIAN_PLAN)
    with kit.frame(*HADRIAN_AT[:2], turn=HADRIAN_AT[2]):
        kit.box(-4.0, -0.8, SLAB, 4.0, 0.8, 0.5, MARBLE)
        for x in HADRIAN_SUPPORTS:
            pier(x, 0.38, 0.5, 6.7, 0.72, 0.72, MARBLE)
            kit.box(x - 0.48, -0.88, 0.5, x + 0.48, 0.08, 0.8, MARBLE)
            corinthian(x, -0.4, 0.8, 6.7, 0.33)
        a, b = HADRIAN_SUPPORTS[0], HADRIAN_SUPPORTS[1]
        entablature(a - 0.6, b + 0.6, -0.95, 0.8, 6.7, 8.0)
        c = HADRIAN_SUPPORTS[2]
        kit.box(c - 0.6, -0.95, 6.7, c + 0.6, 0.85, 7.3, MARBLE)


def octagon():
    x, y = OCTAGON_AT
    for r, z0, z1, colour in ((2.44, 0.0, 0.55, MARBLE), (2.15, 0.55, 0.9, MARBLE), (1.85, 0.9, 2.6, RUBBLE), (1.95, 2.6, 2.9, MARBLE)):
        kit.prism(kit.trace(kit.Polygon(r, 8, start=22.5, x=x, y=y)), z0, z1, colour)


memmius()
trajan()
behind()
hercules()
hadrians_gate()
octagon()

kit.finish("curetes_street", cell=1.0)
