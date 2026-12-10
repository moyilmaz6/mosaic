import math

from mathutils import Vector

import kit

NAME = "maestranza"
TURN = kit.placement(NAME)["turn"]

WHITE, STONE, ALBERO, TIER, TILE, RED, DARK = "marble", "marble_shade", "gilt", "ochre_shade", "tile", "brick_vermilion_shade", "void"

CENTRE, ROT, A, B = Vector((2.52, 4.81)), -9.9, 29.39, 32.07

OUTLINE = [
    (-24.5, 45.8), (-30.1, 53.1), (-41.0, 44.1), (-48.1, 35.7), (-55.9, 15.8), (-56.0, -5.9), (-51.9, -20.9),
    (-43.8, -33.5), (-38.5, -40.2), (-29.9, -46.7), (-19.1, -53.2), (-6.7, -56.9), (4.4, -58.2), (18.7, -56.9),
    (29.5, -54.6), (44.4, -42.2), (51.2, -30.9), (54.4, -20.1), (48.7, -18.6), (50.2, -12.0), (55.6, -13.3),
    (58.1, -4.6), (59.9, 13.8), (52.1, 13.2), (49.4, 24.6), (47.4, 29.8), (39.9, 38.5), (27.9, 48.2), (13.4, 54.1),
    (-2.5, 54.2), (-17.9, 49.6),
]
GATE, FRONT = 6, range(7, 14)
GATE_X = 7.1

CALLEJON, FLOOR, BARRIER, CONTRA = 2.0, 0.12, 1.5, 1.9
GALLERY, PLINTH_V, STEP_Z = 9.4, 11.2, 8.6
COLUMN_V, BAYS, COLUMN_R, PIER = 11.8, 120, 0.25, 0.36
SPRING, BAND_TOP = 13.0, 15.3
BACK_V, GRADAS_Z = 15.6, 12.2
EAVE, RIDGE = (11.3, 15.4), (16.2, 17.5)
PITCH, OVERHANG = 0.42, 0.4

FINIAL = [(0.4, 0.0), (0.4, 0.45), (0.22, 0.6), (0.42, 1.0), (0.4, 1.25), (0.15, 1.45), (0.2, 1.7), (0.0, 2.1)]


def ring(v, inward=False):
    return kit.Ellipse(A + v, B + v, inward=inward)


def toward(bearing, v):
    d = Vector((math.sin(math.radians(bearing)), math.cos(math.radians(bearing))))
    return on_ring(CENTRE + d, v)


# Where the ray from the ring's centre through p meets the ring v out from the barrier.
def on_ring(p, v):
    d = Vector(p) - CENTRE
    t = math.radians(ROT)
    x, y = d.x * math.cos(t) - d.y * math.sin(t), d.x * math.sin(t) + d.y * math.cos(t)
    return CENTRE + d / math.hypot(x / (A + v), y / (B + v))


def stairs(v0, z0, v1, z1, rows, colour):
    out = []
    for k in range(rows):
        z = z0 + (z1 - z0) * k / rows
        out += [(v0 + (v1 - v0) * k / rows, z, colour), (v0 + (v1 - v0) * (k + 1) / rows, z, colour)]
    return out


def finial(x, y, z, scale=1.0):
    kit.lathe([(r * scale, z + h * scale) for r, h in FINIAL], WHITE, x, y, segments=8)


def arena():
    kit.prism(kit.trace(ring(0.0), CALLEJON), 0.0, FLOOR, ALBERO)
    kit.wall(ring(0.0), FLOOR, BARRIER, 0.3, RED, offset=0.3)


def stands():
    section = (
        stairs(BACK_V, GRADAS_Z, 12.0, GALLERY, 4, TIER)
        + [(12.0, GALLERY, STONE), (PLINTH_V, GALLERY, WHITE)]
        + stairs(PLINTH_V, STEP_Z, CALLEJON, CONTRA, 10, TIER)
        + [(CALLEJON, CONTRA, RED), (CALLEJON, FLOOR)]
    )
    kit.sweep(ring(0.0), section, TIER)


def spandrel(length, steps=5):
    r = length / 2 - PIER
    arc = [(length / 2 - r * math.cos(math.pi * i / steps), SPRING + r * math.sin(math.pi * i / steps)) for i in range(steps + 1)]
    return [(0.0, SPRING), *arc, (length, SPRING), (length, BAND_TOP), (0.0, BAND_TOP)]


def arcade():
    path = ring(COLUMN_V)
    bay = path.length / BAYS
    points = [Vector(path.point(k * bay)) for k in range(BAYS)]
    for k, p in enumerate(points):
        _, n = path.at(k * bay)
        with kit.frame(p.x, p.y, turn=math.degrees(math.atan2(n.x, n.y))):
            kit.cylinder(COLUMN_R, GALLERY, SPRING - 0.3, WHITE, segments=8)
            kit.box(-PIER, -PIER, SPRING - 0.3, PIER, PIER, SPRING, WHITE)
        with kit.side(points[(k + 1) % BAYS], p) as length:
            kit.prism(spandrel(length), -0.3, 0.3, ALBERO, axis="y")


def gallery():
    kit.wall(ring(BACK_V, inward=True), GALLERY, 16.9, 0.6, ALBERO)
    roof = [(RIDGE[0], RIDGE[1] - 0.4, TILE), (*RIDGE, TILE), (*EAVE, WHITE), (EAVE[0], EAVE[1] - 0.35, WHITE)]
    kit.sweep(ring(0.0), roof, TILE, closed=True)


def densify(points, step=3.0):
    out = []
    for a, b in zip(points, points[1:] + points[:1]):
        a, b = Vector(a), Vector(b)
        n = max(1, math.ceil((b - a).length / step))
        out += [a.lerp(b, i / n) for i in range(n)]
    return out


def top(p):
    return RIDGE[1] - PITCH * (Vector(p) - on_ring(p, RIDGE[0])).length


# The ring's outer walls along the block's outline, their tops following one roof pitch down from the gallery's ridge.
def outer():
    feet = densify(OUTLINE)
    eaves = [Vector(p) for p in kit.offset([tuple(p) for p in feet], OVERHANG)]
    ridge = [on_ring(p, RIDGE[0]) for p in feet]
    tops = [top(p) for p in feet]
    with kit.welded():
        for i in range(len(feet)):
            j = (i + 1) % len(feet)
            p, q, pe, qe, zi, zj = feet[i], feet[j], eaves[i], eaves[j], tops[i], tops[j]
            e = q - p
            out = (e.y, -e.x, 0.0)
            rows = [(0.0, 0.0, ALBERO), (0.8, 0.8, WHITE), (zi - 1.25, zj - 1.25, ALBERO), (zi - 0.4, zj - 0.4, None)]
            for (a0, b0, colour), (a1, b1, _) in zip(rows, rows[1:]):
                kit.face([(p.x, p.y, a0), (q.x, q.y, b0), (q.x, q.y, b1), (p.x, p.y, a1)], out, colour)
            kit.face([(p.x, p.y, zi - 0.4), (q.x, q.y, zj - 0.4), (qe.x, qe.y, zj - 0.4), (pe.x, pe.y, zi - 0.4)], (0, 0, -1), WHITE)
            kit.face([(pe.x, pe.y, zi - 0.4), (qe.x, qe.y, zj - 0.4), (qe.x, qe.y, zj), (pe.x, pe.y, zi)], out, WHITE)
            r, s = ridge[i], ridge[j]
            kit.face([(pe.x, pe.y, zi), (qe.x, qe.y, zj), (s.x, s.y, RIDGE[1]), (r.x, r.y, RIDGE[1])], (0, 0, 1), TILE)


def facade():
    for i in FRONT:
        a, b = OUTLINE[i + 1], OUTLINE[i]
        high = min(top(a), top(b)) - 1.35
        with kit.side(a, b) as length:
            face = kit.Line((0.0, 0.3), (length, 0.3))
            doors = max(1, round(length / 7.0))
            kit.openings(face, doors, 0.0, 4.4, 2.2, 0.0, 3.6, WHITE, RED, depth=0.3, back=0.05)
            centres = [(k + 0.5) * length / doors for k in range(doors)]
            for s0, s1 in kit.spans(0.0, length, [(c - 1.5, c + 1.5) for c in centres]):
                kit.box(s0, 0.3, 0.0, s1, 0.4, 0.8, ALBERO)
            for c in centres:
                kit.box(c - 1.5, 0.3, 0.0, c - 1.1, 0.45, 4.0, ALBERO)
                kit.box(c + 1.1, 0.3, 0.0, c + 1.5, 0.45, 4.0, ALBERO)
                kit.box(c - 1.5, 0.3, 3.6, c + 1.5, 0.45, 4.0, ALBERO)
            low = 5.6
            kit.box(0.0, 0.0, low - 0.3, length, 0.6, low, ALBERO)
            bays = max(1, round(length / 3.2))
            kit.openings(face, bays, low, high, 2.0, low + 1.0, high - 0.5, WHITE, DARK, depth=0.3, back=0.0, arch=True, segments=4)


def tower(x0, x1):
    xm = (x0 + x1) / 2
    kit.box(x0, -5.5, 0.0, x1, 0.4, 12.6, WHITE)
    kit.box(x0 - 0.05, 0.4, 0.0, x1 + 0.05, 0.5, 0.8, ALBERO)
    kit.box(x0 - 0.1, -5.6, 12.6, x1 + 0.1, 0.5, 13.3, ALBERO)
    kit.box(x0 - 0.35, -5.85, 13.3, x1 + 0.35, 0.75, 13.6, WHITE)
    kit.hip(x0 - 0.35, x1 + 0.35, -5.85, 0.75, 13.6, 3.6, TILE)
    eye = kit.trace(kit.Polygon(0.95, 16, x=xm, y=9.4))
    kit.prism(eye, 0.4, 0.45, DARK, axis="y")
    kit.surround(eye, 0.45, 0.62, ALBERO, back=0.35)
    kit.surround([(xm - 1.1, 4.6), (xm + 1.1, 4.6), (xm + 1.1, 5.9), (xm - 1.1, 5.9)], 0.3, 0.6, ALBERO, back=0.35)
    for x in (x0 - 0.15, x1 + 0.15):
        for y in (-5.65, 0.55):
            finial(x, y, 13.6)
    finial(xm, -2.55, 17.2, 1.3)


def gate():
    with kit.side(OUTLINE[GATE + 1], OUTLINE[GATE]):
        x = GATE_X
        tower(x - 7.5, x - 2.0)
        tower(x + 2.0, x + 7.5)
        kit.box(x - 2.0, -5.5, 0.0, x + 2.0, 0.4, 12.6, WHITE)
        kit.openings(kit.Line((x - 2.0, 0.9), (x + 2.0, 0.9)), 1, 0.0, 7.0, 3.2, 0.0, 6.4, STONE, RED, depth=0.8, back=0.1, arch=True)
        for s in (-1, 1):
            kit.column(x + s * 2.35, 1.25, 0.0, 6.9, 0.32, STONE)
        kit.box(x - 2.9, -0.2, 6.9, x + 2.9, 1.85, 7.35, STONE)
        kit.box(x - 2.7, 1.55, 7.35, x + 2.7, 1.8, 8.3, WHITE)
        for s in (-1, 1):
            kit.box(x + s * 2.7 - 0.25, 0.4, 7.35, x + s * 2.7, 1.55, 8.3, WHITE)
        kit.openings(kit.Line((x - 2.0, 0.65), (x + 2.0, 0.65)), 1, 7.35, 12.6, 1.7, 7.35, 10.3, WHITE, RED, depth=0.25, back=0.05)
        for s in (-1, 1):
            kit.box(x + s * 1.75 - 0.25, 0.65, 7.35, x + s * 1.75 + 0.25, 0.8, 12.6, ALBERO)
        kit.box(x - 1.5, 0.65, 10.3, x + 1.5, 0.8, 10.75, ALBERO)
        kit.pediment(x - 2.4, x + 2.4, -2.0, 0.9, 12.6, 1.6, ALBERO, TILE, WHITE, depth=0.3, frame=0.35)


def palcos():
    gate_axis = (Vector(OUTLINE[GATE]) + Vector(OUTLINE[GATE + 1])) / 2 - CENTRE
    bearing = math.degrees(math.atan2(gate_axis.x, gate_axis.y))
    p = toward(bearing, COLUMN_V)
    with kit.frame(p.x, p.y, turn=bearing + 180.0):
        kit.box(-3.0, -0.6, 6.8, 3.0, 1.8, GALLERY, STONE)
        kit.box(-3.0, 1.5, GALLERY, 3.0, 1.8, GALLERY + 1.0, WHITE)
        kit.box(-2.6, -2.2, GALLERY, 2.6, -0.6, 15.6, STONE)
        kit.openings(kit.Line((-2.6, 1.2), (2.6, 1.2)), 1, GALLERY, 15.6, 3.0, GALLERY, 14.4, STONE, ALBERO, depth=1.4, back=0.4, arch=True)
        for s in (-1, 1):
            kit.column(s * 2.25, 1.55, GALLERY, 6.2, 0.3, STONE)
        kit.box(-3.0, -2.5, 15.6, 3.0, 2.0, 16.5, STONE)
        kit.dome(2.2, 16.5, 1.9, WHITE, y=-0.25, segments=24, steps=6)
        kit.statue(0.0, 1.2, 16.5, 2.4, STONE, width=1.6)
        finial(0.0, -0.25, 18.4, 1.1)
    p = toward(bearing + 180.0, COLUMN_V)
    with kit.frame(p.x, p.y, turn=bearing):
        kit.box(-2.6, -0.6, 7.6, 2.6, 1.4, GALLERY, STONE)
        kit.box(-2.6, 1.1, GALLERY, 2.6, 1.4, GALLERY + 1.0, WHITE)
        kit.box(-2.4, -1.5, GALLERY, 2.4, 0.9, 15.6, WHITE)
        kit.openings(kit.Line((-2.4, 0.9), (2.4, 0.9)), 1, GALLERY, 14.0, 2.6, GALLERY, 13.3, WHITE, ALBERO, depth=1.0, back=0.4, arch=True)
        kit.prism(kit.trace(kit.Polygon(0.8, 16, y=14.85)), 0.9, 0.98, DARK, axis="y")
        kit.pediment(-2.6, 2.6, -1.5, 1.1, 15.6, 1.4, WHITE, TILE, ALBERO, depth=0.3, frame=0.3)


with kit.frame(turn=-TURN):
    with kit.frame(CENTRE.x, CENTRE.y, turn=ROT):
        arena()
        stands()
        arcade()
        gallery()
    outer()
    facade()
    gate()
    palcos()
kit.finish(NAME)
