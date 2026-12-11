import math
from contextlib import contextmanager

import kit

BRICK, BRICK_SHADE = "brick_vermilion", "brick_vermilion_shade"
WHITE, WHITE_SHADE = "marble", "marble_shade"
LEAD, VOID, IRON = "lead", "void", "anthracite"

BASE_FOOT, BASE_HEAD, BASE_TOP = 3.9, 3.5, 10.7
BASE_CORNICE = (10.6, 11.1, 3.62)

LOWER, LOWER_TOP = 3.15, 26.0
STRING = (25.5, 26.1, 3.28)
UPPER, UPPER_TOP = 2.95, 41.0
CORBELS = [(39.0, 39.6, 3.1), (39.6, 40.2, 3.28)]

DECK, DECK_TOP, OVERHANG = 40.8, 41.4, 1.9
BRIDGE_HALF, BRIDGE_END = 1.7, -12.45
GIRDER = 40.35
RAIL, RAIL_T, POST, POST_TOP = 42.45, 0.15, 0.3, 42.65

HEAD, HEAD_TOP = 2.8, 47.6
HEAD_BANDS = [(47.6, 48.0, 2.95), (48.0, 48.5, 3.15)]
EAVE, DOME_Z, DOME_RISE = 3.3, 48.5, 3.1
KNOB, ROD_TOP = 0.36, 55.3

FRONT_PAIRS = [(LOWER, 15.2, 1.5), (LOWER, 20.8, 1.5), (UPPER, 31.2, 1.3), (UPPER, 35.6, 1.3)]
SLITS = (13.4, 17.8, 22.2)
PANEL = (1.8, 26.9, 38.4)

HALL_HALF, HALL_BACK, HALL_FRONT = 4.6, 3.2, 7.1
HALL_FRAME, HALL_EAVE, HALL_RISE = 3.9, 4.45, 1.0
DOORS = (-2.6, 0.0, 2.6)

GATE_Y, PIER = BRIDGE_END + 0.45, 0.7


def square(h):
    return [(-h, -h), (h, -h), (h, h), (-h, h)]


def rect(u0, u1, z0, z1):
    return [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]


def ellipse(u, z, a, b, sides=16):
    return [(u + a * math.cos(2 * math.pi * k / sides), z + b * math.sin(2 * math.pi * k / sides)) for k in range(sides)]


# Inside: u along face k (k quarter turns clockwise from the +y face) from its centre, y out of it, z up.
@contextmanager
def face(k, half):
    with kit.frame(turn=90.0 * k), kit.side((-half, half), (half, half)), kit.frame(x=half):
        yield


def shaft():
    kit.prism(square(LOWER), BASE_TOP - 0.2, LOWER_TOP, BRICK)
    kit.prism(square(UPPER), LOWER_TOP - 0.1, UPPER_TOP, BRICK)
    kit.prism(square(HEAD), DECK_TOP - 0.1, HEAD_TOP, BRICK)
    for z0, z1, half in [STRING] + CORBELS + HEAD_BANDS:
        kit.prism(square(half), z0, z1, BRICK)


def window(u, sill, tall, width):
    outline = kit.opening(width, sill, sill + tall - width / 4, sill + tall)
    kit.hole([(u + p, q) for p, q in outline], 0.5, BRICK_SHADE, VOID)


def shaft_cuts():
    for half, sill, tall in FRONT_PAIRS:
        with face(0, half):
            for u in (-0.95, 0.95):
                window(u, sill, tall, 0.8)
    for k in (1, 2, 3):
        with face(k, LOWER):
            for sill in SLITS:
                kit.hole(kit.opening(0.5, sill, sill + 1.45, sill + 1.7), 0.6, BRICK_SHADE, VOID)
        with face(k, UPPER):
            u, z0, z1 = PANEL
            kit.hole(rect(-u, u, z0, z1), 0.18, BRICK_SHADE, BRICK_SHADE)
    with face(2, HEAD):
        kit.hole(rect(-0.85, 0.85, DECK_TOP, DECK_TOP + 2.5), 0.5, BRICK_SHADE, VOID)
    for k in (0, 1, 3):
        with face(k, HEAD):
            window(0.0, 44.6, 1.4, 0.7)


def hoods():
    for half, sill, tall in FRONT_PAIRS:
        with face(0, half):
            for u in (-0.95, 0.95):
                kit.relief(u - 0.55, u + 0.55, sill - 0.2, sill, 0.12, WHITE, bottom=True)
                kit.relief(u - 0.55, u + 0.55, sill + tall, sill + tall + 0.25, 0.12, WHITE, bottom=True)


def base():
    kit.loft([(0.0, square(BASE_FOOT)), (BASE_TOP, square(BASE_HEAD))], WHITE, smooth=False, base=WHITE, cap=WHITE)
    z0, z1, half = BASE_CORNICE
    kit.prism(square(half), z0, z1, WHITE)


def hall_outline():
    arc = kit.segmental(-3.4, 3.4, HALL_EAVE, HALL_RISE)
    return [(-HALL_HALF, 0.0), (HALL_HALF, 0.0), (HALL_HALF, HALL_EAVE)] + arc[::-1] + [(-HALL_HALF, HALL_EAVE)]


def hall():
    def body():
        kit.prism(hall_outline(), HALL_BACK, HALL_FRONT, WHITE, axis="y")
        kit.box(-HALL_HALF + 0.3, HALL_FRONT - 0.1, 0.0, HALL_HALF - 0.3, HALL_FRONT + 0.15, HALL_FRAME, BRICK)

    def cuts():
        with kit.side((-HALL_HALF, HALL_FRONT + 0.15), (HALL_HALF, HALL_FRONT + 0.15)) as length:
            for u in DOORS:
                kit.hole(rect(length / 2 + u - 1.05, length / 2 + u + 1.05, 0.0, 3.2), 0.7, BRICK_SHADE, VOID)

    kit.carve(body, cuts)
    arc = kit.segmental(-3.4, 3.4, HALL_EAVE, HALL_RISE)
    top = [(-HALL_HALF - 0.2, HALL_EAVE)] + arc + [(HALL_HALF + 0.2, HALL_EAVE)]
    band = top + [(x, z - 0.35) for x, z in reversed(top)]
    kit.prism(band, HALL_FRONT - 0.2, HALL_FRONT + 0.35, WHITE, axis="y")
    cartouche = BASE_FOOT - (BASE_FOOT - BASE_HEAD) * 6.5 / BASE_TOP
    kit.prism(ellipse(0.0, 6.5, 1.15, 0.95), cartouche - 0.3, cartouche + 0.2, WHITE, axis="y")
    kit.prism(ellipse(0.0, 6.5, 0.75, 0.6), cartouche + 0.2, cartouche + 0.28, WHITE_SHADE, axis="y")


def deck_outline():
    w, b, o = BRIDGE_HALF, UPPER, UPPER + OVERHANG
    return [(-w, BRIDGE_END), (w, BRIDGE_END), (w, -b), (o, -b), (o, o), (-o, o), (-o, -b), (-w, -b)]


def rail_path():
    w, b, o, g = BRIDGE_HALF, UPPER, UPPER + OVERHANG, GATE_Y
    return [(w, g), (w, -b), (o, -b), (o, o), (-o, o), (-o, -b), (-w, -b), (-w, g)]


def deck():
    kit.prism(deck_outline(), DECK, DECK_TOP, WHITE_SHADE, cap=BRICK_SHADE)
    kit.box(-BRIDGE_HALF + 0.2, BRIDGE_END, GIRDER, BRIDGE_HALF - 0.2, -UPPER, DECK, IRON)
    path = rail_path()
    kit.strip(path, 0.0, RAIL_T, DECK_TOP - 0.05, RAIL, WHITE)
    for a, b in zip(path, path[1:]):
        length = math.dist(a, b)
        count = max(1, round(length / 2.4))
        for i in range(count + 1):
            f = i / count
            x, y = a[0] + f * (b[0] - a[0]), a[1] + f * (b[1] - a[1])
            dx, dy = (b[0] - a[0]) / length, (b[1] - a[1]) / length
            cx, cy = x - dy * RAIL_T / 2, y + dx * RAIL_T / 2
            kit.box(cx - POST / 2, cy - POST / 2, DECK_TOP - 0.05, cx + POST / 2, cy + POST / 2, POST_TOP, WHITE)


# Iron consoles under the balcony: triangles from the corbel table out to the deck's edge.
def consoles():
    for k in (0, 1, 3):
        with face(k, UPPER):
            for u in (-2.4, -0.8, 0.8, 2.4):
                kit.prism([(0.0, 39.0), (OVERHANG - 0.15, DECK), (0.0, DECK)], u - 0.13, u + 0.13, IRON, axis="x")


def gate():
    for s in (-1, 1):
        x = s * (BRIDGE_HALF - RAIL_T - PIER / 2)
        kit.box(x - PIER / 2, GATE_Y - PIER / 2, DECK_TOP - 0.05, x + PIER / 2, GATE_Y + PIER / 2, 43.6, BRICK)
        kit.box(x - PIER / 2 - 0.08, GATE_Y - PIER / 2 - 0.08, 43.6, x + PIER / 2 + 0.08, GATE_Y + PIER / 2 + 0.08, 43.85, WHITE)
        kit.lathe([(0.2, 43.85), (0.26, 44.3), (0.12, 44.5), (0.0, 44.6)], IRON, x, GATE_Y, segments=8)
    inner = BRIDGE_HALF - RAIL_T - PIER
    kit.box(-inner, GATE_Y - 0.06, DECK_TOP - 0.05, inner, GATE_Y + 0.06, 43.2, IRON)


def awning():
    with face(2, HEAD):
        kit.prism([(0.0, 44.7), (1.0, 44.15), (1.0, 43.95), (0.0, 44.5)], -1.15, 1.15, WHITE, axis="x")


def dome():
    rings = []
    for i in range(11):
        a = math.radians(84.0 * i / 10)
        rings.append((DOME_Z + DOME_RISE * math.sin(a), square(EAVE * math.cos(a))))
    kit.loft([(DOME_Z - 0.2, square(EAVE + 0.1)), (DOME_Z - 0.05, square(EAVE + 0.1))] + rings, LEAD, cap=LEAD, base=LEAD)
    top = rings[-1][0]
    kit.lathe([(KNOB, top - 0.1), (KNOB, top + 0.1), (0.22, top + 0.4), (0.12, top + 0.55), (0.0, top + 0.85)], LEAD, segments=12)
    kit.bar((0.0, 0.0, top + 0.6), (0.0, 0.0, ROD_TOP), 0.1, IRON, sides=6)


base()
kit.carve(shaft, shaft_cuts)
hoods()
hall()
deck()
consoles()
gate()
awning()
dome()

kit.finish("asansor")
