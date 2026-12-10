import math

from mathutils import Vector

import kit

BRICK, STONE, ROOF, VOID, BLUE = "brick_orange", "marble", "piperno", "void", "seat_blue"

SHIFT, TURN = -0.4, 0.37
A, B, CY = 135.8, 115.1, 77.5
END = 96.4
DEPTH, UPPER, GALLERY = 28.0, 7.0, 4.0
DECK, RAIL, EAVES, RIDGE = 7.0, 1.1, 12.5, 17.0
SPAN, SPRING, BAY = 3.5, 3.9, 5.0
T_PAV0, T_PAV1, T_PAV, T_CENTRE, T_INTO = 119.4, 128.7, 124.0, 162.9, 165.0
INTO = 1.5
TOWER = (122.8, 106.6)
FOOT = (113.0, 96.4, 135.8, 116.5)
LINK = 142.5
WING = (9.0, -87.6, 44.3, -38.0)
FRONT_Y, CENTRE_X = -31.1, 9.0
END_BLOCK = (141.7, 94.2, 170.6, 118.8)
TURRETS = ((144.45, 96.35), (168.65, 96.35), (144.45, 116.65), (168.65, 116.65))
WING_TOP, CENTRE_TOP = 23.5, 26.5


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


# The ring's faces: a path `d` in from the arcade face (negative: into the building), facing the plaza or, with out, away.
def curve(t0, t1):
    return lambda d, out=False: kit.Ellipse(A - d, B - d, t0, t1, y=CY, inward=not out)


def straight(y0, y1):
    def path(d, out=False):
        x = A - d
        return kit.Line((x, y1), (x, y0)) if out else kit.Line((x, y0), (x, y1))

    return path


SECTION = [
    (-DEPTH + 0.8, 0.0, BRICK), (-GALLERY + 0.1, 0.0, BRICK), (-GALLERY + 0.1, DECK, BRICK),
    (-UPPER - 0.7, DECK, BRICK), (-UPPER - 0.7, EAVES, STONE), (-UPPER + 0.7, EAVES, STONE),
    (-UPPER + 0.7, EAVES + 0.6, ROOF), (-(UPPER + DEPTH) / 2, RIDGE, ROOF), (-DEPTH - 0.7, EAVES + 0.6, STONE),
    (-DEPTH - 0.7, EAVES, STONE), (-DEPTH + 0.8, EAVES, BRICK),
]


# A flat face closing a section (v, z) swept along a path, at u; sign -1 at the start, 1 at the end.
def cap(path, u, section, sign, colour):
    probe = Vector(path.point(min(path.length, u + 0.05))) - Vector(path.point(max(0.0, u - 0.05)))
    points = [(*path.point(u, p[0]), p[1]) for p in section]
    kit.face(points, (probe.x * sign, probe.y * sign, 0.0), colour)


def closed(path, section, colour):
    kit.sweep(path, section, colour, closed=True)
    cap(path, 0.0, section, -1, colour)
    cap(path, path.length, section, 1, colour)


def pillar(x, y, z0, z1, r=0.27):
    kit.lathe([(r, z0), (0.92 * r, z1 - 0.5), (1.55 * r, z1), (0.0, z1)], STONE, x, y, segments=8)


# Round arches on paired white columns along a path, the gallery behind them in shade.
def arcade(path, count, top=DECK, span=SPAN, spring=SPRING):
    kit.openings(path, count, 0.0, top, span, 0.0, spring + span / 2, BRICK, VOID, depth=GALLERY - 0.5, back=0.5, arch=True)
    bay = path.length / count
    for k in range(1, count):
        for s in (-0.45, 0.45):
            x, y = path.point(k * bay + s, 0.3)
            pillar(x, y, 0.0, spring)


def rail(path, z, v=0.0):
    closed(path, [(v - 0.5, z), (v, z), (v, z + RAIL), (v - 0.5, z + RAIL)], STONE)


# `count` windows or arches as a band from z0 to z1 on the face from a to b (the outside on the left).
def band(a, b, count, z0, z1, width, sill, head, arch=False, depth=0.5):
    kit.openings(kit.Line(a, b), count, z0, z1, width, sill, head, BRICK, VOID, depth=depth, back=0.3, arch=arch)


# One stretch of the ring: the arcade, the terrace and its balustrade, the upper storey, the roof, the outer wall.
def stretch(face, solid, ends=(True, True)):
    body = solid(0.0)
    kit.sweep(body, SECTION, BRICK, closed=True)
    for u, sign, keep in ((0.0, -1, ends[0]), (body.length, 1, ends[1])):
        if keep:
            cap(body, u, SECTION, sign, BRICK)
    base = face(0.0)
    count = max(1, round(base.length / BAY))
    arcade(base, count)
    rail(base, DECK)
    kit.openings(face(-UPPER), count, DECK, EAVES, 1.6, DECK + 1.3, EAVES - 1.2, BRICK, VOID, depth=0.5, back=0.3)
    outer = solid(-DEPTH, out=True)
    n = max(1, round(outer.length / 6.5))
    kit.openings(outer, n, 0.0, 6.0, 1.7, 1.4, 4.8, BRICK, VOID, depth=0.5, back=0.3)
    kit.openings(outer, n, 6.0, EAVES, 1.6, 7.6, 11.0, BRICK, VOID, depth=0.5, back=0.3)
    m = max(1, round(base.length / 13.0))
    for k in range(m):
        u = (k + 0.5) * base.length / m
        x, y = base.point(u, -DEPTH + 1.8)
        _, n = base.at(u)
        with kit.frame(x, y, turn=math.degrees(math.atan2(-n.x, -n.y))):
            dormer()


# A dormer on the outer slope, its window facing out at y = 0.
def dormer():
    kit.prism(rect(-1.2, -2.8, 1.2, 0.0), EAVES + 1.1, EAVES + 3.4, STONE, edges=[STONE, STONE, VOID, STONE])
    kit.gable(-1.45, 1.45, -2.8, 0.25, EAVES + 3.4, 1.1, STONE, ROOF)


def ring():
    stretch(straight(CY, END), straight(CY, END), ends=(False, True))
    stretch(curve(90.0, T_PAV0), curve(90.0, T_PAV0 + INTO), ends=(False, True))
    stretch(curve(T_PAV1, T_CENTRE), curve(T_PAV1 - INTO, T_INTO))


def ring_frame(t):
    r = math.radians(t)
    n = (-math.sin(r) / A, -math.cos(r) / B)
    return (A * math.sin(r), CY + B * math.cos(r)), math.degrees(math.atan2(n[0], n[1]))


# The pavilion between the centre and each end: the gate block before a taller hipped block, corner turrets with spires.
def pavilion():
    (px, py), turn = ring_frame(T_PAV)
    w = kit.Ellipse(A, B, T_PAV0, T_PAV1, y=CY).length / 2 + 0.6
    back, front = -29.0, 2.6
    with kit.frame(px, py, turn=turn):
        kit.box(-w + 0.5, back + 0.8, 0.0, w - 0.5, -6.8, 19.0, BRICK)
        band((-w + 0.5, -6.0), (w - 0.5, -6.0), 4, 13.8, 19.0, 1.6, 14.8, 17.6)
        band((w - 0.5, back), (-w + 0.5, back), 4, 0.0, 7.0, 1.8, 1.4, 5.4, arch=True)
        band((w - 0.5, back), (-w + 0.5, back), 4, 7.0, 19.0, 1.6, 8.4, 11.8)
        kit.box(-w + 0.1, back - 0.4, 18.6, w - 0.1, -5.6, 19.4, STONE)
        kit.hip(-w + 0.3, w - 0.3, back - 0.2, -5.8, 19.4, 5.0, ROOF)
        kit.box(-w, -7.0, 0.0, w, front - 2.8, 13.2, BRICK)
        band((-w, front), (w, front), 1, 0.0, 13.2, 6.0, 0.0, 10.2, arch=True, depth=2.5)
        kit.box(-w - 0.3, -6.3, 13.2, w + 0.3, front + 0.3, 13.8, STONE)
        rail(kit.Line((-w, front), (w, front)), 13.8)
        for s in (-1, 1):
            x = s * (w - 2.0)
            kit.box(x - 2.0, front - 4.0, 0.0, x + 2.0, front + 0.6, 21.0, BRICK)
            kit.box(x - 2.3, front - 4.3, 20.4, x + 2.3, front + 0.9, 21.2, STONE)
            kit.needle(x, front - 1.7, 21.2, 27.0, 2.2, ROOF, sides=8)
            kit.needle(x, front - 1.7, 26.5, 28.2, 0.25, STONE, sides=4)


def tower():
    s = 5.6
    shaft = kit.Loop(rect(-s, -s, s, s))
    kit.openings(shaft, 4, 0.0, 12.0, 3.6, 0.0, 8.2, BRICK, VOID, depth=0.8, back=0.4, arch=True)
    kit.openings(shaft, 4, 12.0, 23.0, 2.2, 14.0, 20.5, BRICK, VOID, depth=0.6, back=0.6, arch=True)
    kit.openings(shaft, 4, 23.0, 33.6, 2.2, 25.0, 31.0, BRICK, VOID, depth=0.6, back=0.6, arch=True)
    kit.box(-s - 0.5, -s - 0.5, 33.6, s + 0.5, s + 0.5, 34.4, STONE)
    for dx, dy in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
        x, y = dx * s, dy * s
        kit.cylinder(2.0, 0.0, 21.0, BRICK, x, y, segments=8)
        kit.cylinder(2.3, 21.0, 21.7, STONE, x, y, segments=8)
        kit.dome(2.0, 21.7, 2.6, STONE, x, y, segments=8, steps=3)
        kit.needle(x, y, 24.2, 25.6, 0.3, STONE, sides=4)
    for k in range(4):
        with kit.frame(turn=90.0 * k):
            kit.box(-s - 0.5, s - 0.4, 34.4, s + 0.5, s + 0.5, 35.4, STONE)
    t = 4.1
    kit.openings(kit.Loop(rect(-t, -t, t, t)), 4, 34.4, 43.4, 2.4, 36.0, 41.6, BRICK, VOID, depth=0.6, back=0.4, arch=True)
    kit.box(-t - 0.4, -t - 0.4, 43.4, t + 0.4, t + 0.4, 44.2, STONE)
    for dx, dy in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
        x, y = dx * (t - 0.2), dy * (t - 0.2)
        kit.box(x - 0.6, y - 0.6, 34.4, x + 0.6, y + 0.6, 43.4, STONE)
        kit.box(x - 0.5, y - 0.5, 44.2, x + 0.5, y + 0.5, 45.4, STONE)
        kit.needle(x, y, 45.4, 47.6, 0.5, STONE, sides=4)
    kit.prism(kit.trace(kit.Polygon(4.6, 8, start=22.5)), 44.2, 44.8, STONE)
    kit.openings(kit.Polygon(3.9, 8, start=22.5), 8, 44.8, 52.4, 1.6, 45.8, 50.8, BRICK, VOID, depth=0.5, back=0.5, arch=True)
    kit.prism(kit.trace(kit.Polygon(4.3, 8, start=22.5)), 52.4, 53.1, STONE)
    kit.openings(kit.Polygon(3.0, 8, start=22.5), 8, 53.1, 57.4, 1.0, 54.0, 56.6, BRICK, VOID, depth=0.4, back=0.4, arch=True)
    kit.prism(kit.trace(kit.Polygon(3.4, 8, start=22.5)), 57.4, 58.0, STONE)
    profile = [(2.9 * math.cos(math.pi / 2 * i / 8), 58.0 + 3.8 * math.sin(math.pi / 2 * i / 8)) for i in range(9)]
    kit.lathe(profile[:-1] + [(0.0, profile[-1][1])], STONE, segments=16)
    kit.ribs(profile[:-2], 8, 0.35, 0.18, BLUE, start=22.5)
    kit.cylinder(1.1, 61.4, 64.6, STONE, segments=8)
    kit.lathe([(1.3, 64.6), (1.25, 65.2), (0.8, 66.2), (0.35, 66.7), (0.0, 66.8)], BLUE, segments=8)
    kit.blob(0.45, 0.45, STONE, z=68.4, segments=8, steps=3)
    kit.needle(0.0, 0.0, 66.6, 74.0, 0.35, STONE, sides=6)


# The tower's foot (the arcade wrapped round it), the tower, and the end pavilion with its four domed turrets.
def end():
    x0, y0, x1, y1 = FOOT
    g = GALLERY - 0.5
    arch = dict(arch=True, depth=g)
    band((x0, y0 + 3.8), (x0, y1 - 3.8), 3, 0.0, DECK, SPAN, 0.0, SPRING + SPAN / 2, **arch)
    band((x1, y0), (x0, y0), 4, 0.0, DECK, SPAN, 0.0, SPRING + SPAN / 2, **arch)
    band((x0, y1), (x1 - 0.2, y1), 5, 0.0, DECK, SPAN, 0.0, SPRING + SPAN / 2, **arch)
    kit.box(x0 + 3.9, y0 + 3.9, 0.0, LINK, y1 - 3.9, DECK, BRICK)
    kit.box(x1 - 0.2, END, 0.0, LINK, y1 + 2.5 - 0.8, DECK, BRICK)
    band((x1 - 0.2, y1 + 2.5), (LINK, y1 + 2.5), 1, 0.0, DECK, 2.6, 0.0, 4.6, arch=True)
    rail(kit.Line((x0, y0), (x0, y1)), DECK)
    rail(kit.Line((x1, y0), (x0, y0)), DECK)
    rail(kit.Line((x0, y1), (x1 - 0.2, y1)), DECK)
    rail(kit.Line((x1 - 0.2, y1 + 2.5), (LINK, y1 + 2.5)), DECK)
    with kit.frame(*TOWER):
        tower()
    ex0, ey0, ex1, ey1 = END_BLOCK
    kit.box(ex0, ey0 + 0.9, 0.0, ex1 - 0.9, ey1 - 0.9, 17.0, BRICK)
    faces = (((ex1, ey1 - 0.9), (ex1, ey0 + 0.9), 3), ((ex1 - 0.9, ey0), (ex0, ey0), 4), ((ex0, ey1), (ex1 - 0.9, ey1), 4))
    for a, b, n in faces:
        band(a, b, n, 0.0, 6.5, 1.8, 1.4, 5.0, depth=0.6)
        band(a, b, n, 6.5, 12.0, 1.7, 7.6, 10.6, depth=0.6)
        band(a, b, n, 12.0, 17.0, 1.6, 12.8, 15.4, depth=0.6)
    kit.box(ex0, ey0 - 0.3, 17.0, ex1 + 0.3, ey1 + 0.3, 17.8, STONE)
    for a, b, _ in faces:
        rail(kit.Line(a, b), 17.8, v=0.2)
    kit.box(ex0 + 1.5, ey0 + 1.5, 17.8, ex1 - 1.5, ey1 - 1.5, 18.6, ROOF)
    for x, y in TURRETS:
        kit.cylinder(2.6, 0.0, 21.0, BRICK, x, y, segments=8)
        kit.cylinder(2.9, 21.0, 21.7, STONE, x, y, segments=8)
        kit.dome(2.5, 21.7, 2.8, STONE, x, y, segments=8, steps=3)
        kit.needle(x, y, 24.4, 26.0, 0.3, STONE, sides=4)


# A bridge over the canal along y, `length` long and `width` wide: stairs to a low arch, balustrades in white and blue tile.
def bridge(length, width):
    h = length / 2
    steps, rise, run = 6, 0.42, 0.78
    up = [(-h, 0.0)]
    for k in range(steps):
        y = -h + k * run
        up += [(y, (k + 1) * rise), (y + run, (k + 1) * rise)]
    arc = kit.segmental(up[-1][0], -up[-1][0], steps * rise, 0.45, steps=6)
    stairs = up + arc[1:-1] + [(-y, z) for y, z in reversed(up)]
    slope = [(-h, 0.0)] + arc + [(h, 0.0)]
    hole = kit.segmental(-(h - 2.4), h - 2.4, 0.0, 2.1, steps=8)
    w = width / 2
    kit.prism(stairs[::-1] + hole, -w + 0.4, w - 0.4, BRICK, axis="x")
    wall = slope + [(y, z + 1.0) for y, z in reversed(slope)]
    coping = [(y, z + 1.0) for y, z in slope] + [(y, z + 1.3) for y, z in reversed(slope)]
    crown = arc[len(arc) // 2][1]
    for s in (-1, 1):
        x0, x1 = (w - 0.4, w) if s > 0 else (-w, -w + 0.4)
        kit.prism(slope[::-1] + hole, x0, x1, BRICK, axis="x")
        kit.prism(wall, x0, x1, STONE, axis="x")
        kit.prism(coping, x0 - 0.05, x1 + 0.05, BLUE, axis="x")
        xm = s * (w - 0.2)
        for y, z in ((-h + 0.4, 0.0), (h - 0.4, 0.0), (0.0, crown)):
            kit.box(xm - 0.45, y - 0.45, z, xm + 0.45, y + 0.45, z + 1.6, BLUE)
            kit.blob(0.32, 0.32, STONE, xm, y, z + 1.9, segments=6, steps=2)


def bridges():
    with kit.frame(12.5, 0.4):
        bridge(18.4, 8.3)
    with kit.frame(83.6, 35.0, turn=127.7):
        bridge(18.0, 8.2)


# The centre's right half: its arcade, the wing with a short domed tower, the step to the ring.
def centre_half():
    x0, y0, x1, y1 = WING
    gallery = kit.Line((CENTRE_X, FRONT_Y), (30.0, FRONT_Y))
    kit.box(CENTRE_X, y1 - 1.0, 0.0, 30.0, FRONT_Y - GALLERY + 0.1, DECK, BRICK)
    arcade(gallery, 4)
    rail(gallery, DECK)
    kit.box(30.0, y1 - 1.0, 0.0, 39.9, -31.2, DECK + 1.6, BRICK)
    band((30.0, -29.2), (39.9, -29.2), 1, 0.0, DECK + 1.6, 3.4, 0.0, 6.0, arch=True, depth=1.6)
    kit.box(29.7, -38.3, DECK + 1.6, 40.2, -28.9, DECK + 2.2, STONE, top=BRICK)
    kit.box(x0, y0 + 0.8, 0.0, x1, y1 - 0.8, WING_TOP, BRICK)
    band((x0, y1), (x1, y1), 6, DECK, 15.0, 2.0, 8.6, 13.0, arch=True)
    band((x0, y1), (x1, y1), 6, 15.0, WING_TOP - 0.8, 1.8, 16.4, 20.6)
    band((x1, y0), (x0, y0), 6, 0.0, 8.0, 2.0, 1.6, 6.0, arch=True)
    band((x1, y0), (x0, y0), 6, 8.0, WING_TOP - 0.8, 1.8, 10.0, 14.0)
    kit.box(x0, y0 - 0.5, WING_TOP - 0.8, x1 + 0.5, y1 + 0.5, WING_TOP, STONE)
    kit.hip(x0, x1 - 0.3, y0 + 0.3, y1 - 0.3, WING_TOP, 4.0, ROOF)
    rail(kit.Line((x0, y1), (x1, y1)), WING_TOP, v=0.3)
    tx, ty, top = 34.8, -39.8, WING_TOP
    kit.box(tx - 3.1, ty - 3.1, DECK, tx + 3.1, ty + 3.1, top + 2.0, BRICK)
    kit.box(tx - 3.4, ty - 3.4, top + 2.0, tx + 3.4, ty + 3.4, top + 2.6, STONE)
    with kit.frame(tx, ty):
        kit.openings(kit.Loop(rect(-2.2, -2.2, 2.2, 2.2)), 4, top + 2.6, top + 5.8, 1.4, top + 3.1, top + 5.1, BRICK, VOID, depth=0.4, back=0.4, arch=True)
    kit.box(tx - 2.5, ty - 2.5, top + 5.8, tx + 2.5, ty + 2.5, top + 6.3, STONE)
    bulb = [(2.2, 6.3), (2.3, 7.2), (1.8, 8.3), (0.9, 9.1), (0.35, 9.4), (0.0, 9.5)]
    kit.lathe([(r, top + z) for r, z in bulb], ROOF, tx, ty, segments=12)
    kit.needle(tx, ty, top + 9.3, top + 11.3, 0.3, STONE, sides=4)


# On the axis: the tall middle bay with its crowning gable, the porch reaching to the canal, the blocks behind.
def centre():
    x = CENTRE_X
    kit.box(-x, -46.0, 0.0, x, FRONT_Y, DECK, BRICK)
    kit.box(-x, -46.0, DECK, x, FRONT_Y - 1.2, CENTRE_TOP, BRICK)
    band((-x, FRONT_Y), (x, FRONT_Y), 3, DECK, 14.0, 2.2, 8.4, 12.6, arch=True)
    band((-x, FRONT_Y), (x, FRONT_Y), 1, 14.0, 21.0, 4.0, 14.8, 20.0, arch=True, depth=0.8)
    band((-x, FRONT_Y), (x, FRONT_Y), 3, 21.0, CENTRE_TOP - 0.8, 1.6, 21.8, 24.6)
    kit.box(-x - 0.5, -46.5, CENTRE_TOP - 0.8, x + 0.5, FRONT_Y + 0.5, CENTRE_TOP, STONE)
    kit.hip(-x, x, -46.0, FRONT_Y - 1.2, CENTRE_TOP, 3.5, ROOF)
    kit.pediment(-7.6, 7.6, -40.0, FRONT_Y, CENTRE_TOP, 4.6, BRICK, STONE, VOID, depth=0.6, frame=0.8)
    kit.box(-1.0, FRONT_Y - 1.6, CENTRE_TOP + 4.0, 1.0, FRONT_Y - 0.4, CENTRE_TOP + 6.0, STONE)
    for px in (-8.4, 8.4):
        kit.box(px - 0.6, FRONT_Y - 1.0, CENTRE_TOP, px + 0.6, FRONT_Y + 0.2, CENTRE_TOP + 1.8, STONE)
        kit.needle(px, FRONT_Y - 0.4, CENTRE_TOP + 1.8, CENTRE_TOP + 3.6, 0.45, STONE, sides=4)
    kit.box(-x, -74.4, 0.0, x, -46.0, 21.0, BRICK)
    kit.box(-x, -86.8, 0.0, x, -74.4, 22.5, BRICK)
    kit.hip(-x, x, -86.8, -74.4, 22.5, 4.5, ROOF)
    kit.hip(-x, x, -74.4, -46.0, 21.0, 3.0, ROOF)
    kit.box(-12.3, -96.6, 0.0, 21.6, -85.8, 20.0, BRICK)
    kit.box(-12.3, -117.9, 0.0, 21.6, -96.6, 20.0, BRICK)
    band((21.6, -119.4), (-12.3, -119.4), 5, 0.0, 12.0, 4.2, 0.0, 9.6, arch=True, depth=1.2)
    band((21.6, -119.4), (-12.3, -119.4), 5, 12.0, 19.4, 1.8, 13.6, 17.6)
    kit.box(-12.6, -119.7, 19.4, 21.9, -85.5, 20.2, STONE)
    kit.box(-11.8, -118.9, 20.2, 21.1, -86.3, 20.6, ROOF)
    kit.box(-8.3, -114.7, 20.2, 9.7, -96.6, 23.0, BRICK)
    kit.hip(-8.3, 9.7, -114.7, -96.6, 23.0, 4.5, ROOF)
    for tx in (-9.7, 11.1):
        kit.box(tx - 3.2, -119.4, 20.2, tx + 3.2, -112.9, 26.0, BRICK)
        kit.box(tx - 3.5, -119.7, 26.0, tx + 3.5, -112.6, 26.6, STONE)
        kit.dome(2.4, 26.6, 2.8, ROOF, tx, -116.1, segments=12, steps=4)
        kit.needle(tx, -116.1, 29.2, 30.8, 0.3, STONE, sides=4)
    porch, front = 8.6, -7.1
    kit.box(-porch + 2.0, FRONT_Y, 0.0, porch - 2.0, front - GALLERY, 6.4, BRICK)
    for a, b in (((porch, front), (porch, FRONT_Y)), ((-porch, FRONT_Y), (-porch, front))):
        kit.openings(kit.Line(a, b), 5, 0.0, 6.4, 3.0, 0.0, 4.9, BRICK, VOID, depth=1.5, back=0.5, arch=True)
    arcade(kit.Line((-porch + 2.0, front), (porch - 2.0, front)), 3, top=6.4, span=3.0, spring=3.4)
    for a, b in (((porch, front), (porch, FRONT_Y)), ((-porch, FRONT_Y), (-porch, front)), ((-porch, front), (porch, front))):
        rail(kit.Line(a, b), 6.4)
    for px in (-porch + 0.3, porch - 0.3):
        kit.box(px - 0.5, front - 0.8, 6.4, px + 0.5, front + 0.2, 8.2, STONE)
        kit.blob(0.4, 0.4, STONE, px, front - 0.3, 8.6, segments=6, steps=2)


def half():
    ring()
    pavilion()
    end()
    bridges()
    centre_half()


with kit.frame(x=SHIFT, turn=TURN):
    half()
    with kit.frame(mirror=True):
        half()
    centre()

kit.finish("plaza_de_espana_seville")
