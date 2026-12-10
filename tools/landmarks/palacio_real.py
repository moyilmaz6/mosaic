import math

import kit

STONE, SHADE, GRANITE, REVEAL, SLATE, GLASS, VOID = (
    "marble", "marble_shade", "concrete", "piperno", "lead", "glass", "void",
)

TURN = 4.6
BAY = 5.6
BASE, ORDER, ENT, CORNICE, RAIL = 10.5, 26.6, 28.4, 29.2, 31.2
RING_RISE, PAVILION_RISE = 5.0, 6.0
EAST_TOP, WEST_TOP = 12.0, 9.4
SW_TOP, LOW_TOP = 9.0, 7.5
CX = 0.5
CHAPEL = (0.9, -120.0)


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


NORTH = [(65.6, -138.0), (65.6, -111.8), (59.0, -111.8), (59.0, -102.3), (-57.6, -102.3), (-57.6, -111.8),
         (-63.9, -111.8), (-63.9, -138.0), (-40.2, -138.0), (-40.2, -132.6), (-15.5, -132.6), (-15.5, -138.0),
         (17.3, -138.0), (17.3, -132.6), (42.1, -132.6), (42.1, -138.0)]
EAST_RANGE = [(-57.6, -102.3), (-24.7, -102.3), (-24.7, -51.5), (-57.6, -51.5), (-57.6, -61.5), (-58.3, -61.5),
              (-58.3, -80.9), (-57.6, -80.9)]
WEST_RANGE = [(26.2, -102.3), (59.0, -102.3), (59.0, -80.9), (59.7, -80.9), (59.7, -61.5), (59.0, -61.5),
              (59.0, -51.5), (26.2, -51.5)]
SOUTH = [(-57.6, -51.5), (59.0, -51.5), (59.0, -30.4), (65.1, -30.4), (65.1, -4.6), (41.7, -4.6), (41.7, -9.6),
         (-40.7, -9.6), (-40.7, -4.6), (-54.2, -4.6), (-54.2, -9.8), (-64.2, -9.8), (-64.2, -30.8), (-57.6, -30.8)]
SAN_GIL = rect(-81.9, -9.8, -54.2, 43.0)
EAST_GALLERY = rect(-81.6, 43.0, -54.7, 137.1)
WEST_GALLERY = rect(54.8, -4.6, 62.0, 116.7)
WEST_END = rect(54.4, 116.7, 63.0, 137.6)
SW_BLOCK = rect(62.0, -9.2, 82.5, 52.8)
SW_LOW = rect(62.0, 92.6, 81.7, 137.7)
COURT = (-24.7, 26.2, -102.3, -51.5)

# (plan, top): True is granite to BASE under white stone to ENT; a number is granite alone to that height.
MASSES = [(NORTH, True), (EAST_RANGE, True), (WEST_RANGE, True), (SOUTH, True), (SAN_GIL, True),
          (EAST_GALLERY, EAST_TOP), (WEST_END, EAST_TOP), (WEST_GALLERY, WEST_TOP), (SW_BLOCK, SW_TOP),
          (SW_LOW, LOW_TOP)]

# Each wall face (a, b, kind, columns), the outside on the left of a to b; columns "all" or the lines (k0, k1).
FACES = [
    ((65.6, -138.0), (42.1, -138.0), "palace", "all"),
    ((42.1, -138.0), (42.1, -132.6), "palace", None),
    ((42.1, -132.6), (17.3, -132.6), "palace", None),
    ((17.3, -132.6), (17.3, -138.0), "palace", None),
    ((17.3, -138.0), (-15.5, -138.0), "palace", "all"),
    ((-15.5, -138.0), (-15.5, -132.6), "palace", None),
    ((-15.5, -132.6), (-40.2, -132.6), "palace", None),
    ((-40.2, -132.6), (-40.2, -138.0), "palace", None),
    ((-40.2, -138.0), (-63.9, -138.0), "palace", "all"),
    ((-63.9, -138.0), (-63.9, -111.8), "palace", "all"),
    ((-63.9, -111.8), (-57.6, -111.8), "palace", None),
    ((-57.6, -111.8), (-57.6, -80.9), "palace", None),
    ((-57.6, -80.9), (-58.3, -80.9), "plain", None),
    ((-58.3, -80.9), (-58.3, -61.5), "palace", "all"),
    ((-58.3, -61.5), (-57.6, -61.5), "plain", None),
    ((-57.6, -61.5), (-57.6, -30.8), "palace", None),
    ((-57.6, -30.8), (-64.2, -30.8), "palace", None),
    ((-64.2, -30.8), (-64.2, -9.8), "palace", "all"),
    ((-64.2, -9.8), (-81.9, -9.8), "palace", None),
    ((-81.9, -9.8), (-81.9, 43.0), "palace", None),
    ((-81.9, 43.0), (-54.2, 43.0), "upper", None),
    ((-81.6, 43.0), (-81.6, 137.1), "east", None),
    ((-81.6, 137.1), (-54.7, 137.1), "east", None),
    ((-54.7, 137.1), (-54.7, 43.0), "east_plaza", None),
    ((-54.2, 43.0), (-54.2, -4.6), "portico", None),
    ((-54.2, -4.6), (-40.7, -4.6), "palace", "all"),
    ((-40.7, -4.6), (-40.7, -9.6), "palace", None),
    ((-40.7, -9.6), (41.7, -9.6), "south", (6, 9)),
    ((41.7, -9.6), (41.7, -4.6), "palace", None),
    ((41.7, -4.6), (54.8, -4.6), "palace", "all"),
    ((54.8, -4.6), (54.8, 116.7), "arcade", None),
    ((54.4, 116.7), (54.4, 137.6), "east", None),
    ((54.4, 137.6), (62.0, 137.6), "east", None),
    ((62.0, 137.7), (81.7, 137.7), "low", None),
    ((81.7, 137.7), (81.7, 92.6), "low", None),
    ((81.7, 92.6), (62.0, 92.6), "low", None),
    ((62.0, 92.6), (62.0, 52.8), "arcade_back", None),
    ((62.0, 52.8), (82.5, 52.8), "sw", None),
    ((82.5, 52.8), (82.5, -9.2), "sw", None),
    ((82.5, -9.2), (65.1, -9.2), "sw", None),
    ((65.1, -9.2), (65.1, -30.4), "palace", "all"),
    ((65.1, -30.4), (59.0, -30.4), "palace", None),
    ((59.0, -30.4), (59.0, -61.5), "palace", None),
    ((59.0, -61.5), (59.7, -61.5), "plain", None),
    ((59.7, -61.5), (59.7, -80.9), "palace", "all"),
    ((59.7, -80.9), (59.0, -80.9), "plain", None),
    ((59.0, -80.9), (59.0, -111.8), "palace", None),
    ((59.0, -111.8), (65.6, -111.8), "palace", None),
    ((65.6, -111.8), (65.6, -138.0), "palace", "all"),
    ((COURT[0], COURT[2]), (COURT[1], COURT[2]), "court", None),
    ((COURT[1], COURT[2]), (COURT[1], COURT[3]), "court", None),
    ((COURT[1], COURT[3]), (COURT[0], COURT[3]), "court", None),
    ((COURT[0], COURT[3]), (COURT[0], COURT[2]), "court", None),
]

ORDERED = {"palace", "south", "court", "upper", "portico"}
BAYS = {"east": 6.2, "east_plaza": 6.3, "arcade": 6.07, "low": 5.0, "sw": 5.2}
TOPS = {"east": EAST_TOP, "east_plaza": EAST_TOP, "arcade": WEST_TOP, "arcade_back": WEST_TOP, "low": LOW_TOP,
        "sw": SW_TOP}


def count(kind, length):
    return max(1, round(length / BAYS.get(kind, BAY)))


def square(u, width, sill, head, depth=0.6, reveal=SHADE, back=GLASS):
    return (kit.opening(width, sill, head, head, u=u), depth, reveal, back)


def arched(u, width, crown, depth, reveal=REVEAL, back=VOID, sill=0.0):
    return (kit.opening(width, sill, crown - width / 2, crown, u=u), depth, reveal, back)


def stone_floors(u):
    return [square(u, 2.2, 12.0, 16.8), square(u, 2.0, 19.4, 22.4)]


def granite_floors(u):
    return [square(u, 2.0, 1.4, 4.6, reveal=REVEAL), square(u, 1.6, 6.4, 8.4, 0.5, REVEAL)]


# The openings of a face: (outline, depth, reveal colour, back colour).
def openings(kind, length):
    n = count(kind, length)
    us = [length * (k + 0.5) / n for k in range(n)]
    ops = []
    for k, u in enumerate(us):
        if kind == "palace":
            ops += granite_floors(u) + stone_floors(u)
        elif kind == "south":
            if k in (2, 6, 7, 8, 12):
                ops += [arched(u, 3.4, 7.2, 1.2)]
            else:
                ops += granite_floors(u)
            ops += stone_floors(u)
        elif kind == "upper":
            ops += [square(u, 2.0, 19.4, 22.4)]
        elif kind == "court":
            ops += [arched(u, 3.4, 7.4, 2.0)] + stone_floors(u)
        elif kind == "portico":
            ops += [arched(u, 3.9, 8.8, 3.5)] + stone_floors(u)
        elif kind == "east_plaza" and k >= 3:
            ops += [arched(u, 4.0, 10.0, 2.2)]
        elif kind in ("east", "east_plaza"):
            ops += [square(u, 1.8, 1.4, 4.6, reveal=REVEAL), square(u, 1.8, 6.8, 9.8, reveal=REVEAL)]
        elif kind == "arcade":
            ops += [arched(u, 4.2, 8.0, 7.6)]
        elif kind in ("low", "sw"):
            ops += [square(u, 1.7, 1.4, 4.2, reveal=REVEAL), square(u, 1.7, 5.4, 7.0 if kind == "low" else 7.8, reveal=REVEAL)]
    return ops


def body():
    for plan, top in MASSES:
        if top is True:
            kit.prism(plan, 0.0, BASE, GRANITE)
            kit.prism(plan, BASE, ENT, STONE)
        else:
            kit.prism(plan, 0.0, top, GRANITE)


def cuts():
    for a, b, kind, _ in FACES:
        with kit.side(a, b) as length:
            for outline, depth, reveal, back in openings(kind, length):
                kit.hole(outline, depth, reveal, back)


VASE = [(0.32, 0.0), (0.22, 0.25), (0.48, 0.7), (0.42, 1.15), (0.18, 1.35), (0.3, 1.55), (0.0, 1.75)]


def vase(x, y, z):
    kit.lathe([(r, z + h) for r, h in VASE], STONE, x, y, segments=6)


# Inside a side frame: a block standing `out` from the wall face, without the back it would hide.
def relief(u0, u1, z0, z1, out, colour=STONE, bottom=False):
    kit.face([(u0, out, z0), (u1, out, z0), (u1, out, z1), (u0, out, z1)], (0, 1, 0), colour)
    kit.face([(u0, -0.05, z1), (u1, -0.05, z1), (u1, out, z1), (u0, out, z1)], (0, 0, 1), colour)
    kit.face([(u0, -0.05, z0), (u0, out, z0), (u0, out, z1), (u0, -0.05, z1)], (-1, 0, 0), colour)
    kit.face([(u1, -0.05, z0), (u1, out, z0), (u1, out, z1), (u1, -0.05, z1)], (1, 0, 0), colour)
    if bottom:
        kit.face([(u0, -0.05, z0), (u1, -0.05, z0), (u1, out, z0), (u0, out, z0)], (0, 0, -1), colour)


def column(u, z0, z1):
    relief(u - 1.0, u + 1.0, z0, z0 + 0.6, 1.15)
    kit.cylinder(0.8, z0 + 0.6, z1 - 0.8, STONE, x=u, y=0.25, segments=12, top=0.7)
    relief(u - 1.05, u + 1.05, z1 - 0.8, ENT, 1.2, bottom=True)
    relief(u - 1.4, u + 1.4, ENT, CORNICE, 1.6, bottom=True)


# Inside a side frame: a balustrade on z along the face, its front `out` from it.
def rail(length, z, out, height=2.0, extend=0.0):
    kit.box(-extend, out - 0.55, z, length + extend, out, z + 0.4, STONE)
    kit.box(-extend, out - 0.45, z + 0.4, length + extend, out - 0.12, z + height - 0.35, SHADE)
    kit.box(-extend, out - 0.6, z + height - 0.35, length + extend, out + 0.05, z + height, STONE)


def order(length, n, columns, z0=BASE, hoods=True):
    lines = [length * k / n for k in range(n + 1)]
    kit.box(0.0, -0.05, z0 - 0.6, length, 0.3, z0, GRANITE)
    kit.box(0.0, -0.05, ORDER, length, 0.3, ENT, STONE)
    for k, u in enumerate(lines):
        inner = 0 < k < n
        if inner and (columns == "all" or (columns and columns[0] <= k <= columns[1])):
            column(u, z0, ORDER)
        else:
            relief(min(max(u - 0.55, 0.0), length - 1.1), min(max(u + 0.55, 1.1), length), z0, ORDER, 0.35)
    for u in [length * (k + 0.5) / n for k in range(n)] if hoods else []:
        kit.prism([(u - 1.5, 17.1), (u + 1.5, 17.1), (u + 1.5, 17.5), (u, 18.3), (u - 1.5, 17.5)], -0.05, 0.4, STONE, axis="y")


def crown(length, n, kind, columns, z, out):
    rail(length, z, out, extend=0.55)
    if kind == "court":
        return
    for k in range(n):
        u = max(0.5, length * k / n)
        if k == 0 and columns == "all":
            kit.box(u - 0.6, out - 0.8, z, u + 0.6, out + 0.1, z + 2.3, STONE)
            kit.statue(u, out - 0.35, z + 2.3, 3.2, STONE, segments=6)
        else:
            vase(u, out - 0.3, z + 2.0)


def fronts():
    for a, b, kind, columns in FACES:
        with kit.side(a, b) as length:
            n = count(kind, length)
            if kind == "plain":
                kit.box(-1.0, -0.6, ENT, length + 1.0, 1.0, CORNICE, STONE)
                rail(length, CORNICE, 0.1, extend=0.55)
                continue
            if kind in ORDERED:
                if kind == "upper":
                    order(length, n, columns, EAST_TOP + 2.6, hoods=False)
                else:
                    order(length, n, columns, hoods=kind != "court")
                kit.box(-1.0, -0.6, ENT, length + 1.0, 1.0, CORNICE, STONE)
                crown(length, n, kind, columns, CORNICE, 0.1)
                continue
            top = TOPS[kind]
            kit.box(-0.5, -0.5, top, length + 0.5, 0.6, top + 0.6, GRANITE)
            if kind in ("east", "east_plaza", "arcade", "arcade_back"):
                rail(length, top + 0.6, 0.0, height=1.4 if kind.startswith("arcade") else 1.6, extend=0.5)
                for k in range(n + 1):
                    u = min(max(length * k / n, 0.45), length - 0.45)
                    kit.box(u - 0.45, -0.6, top + 0.6, u + 0.45, 0.1, top + 2.2, GRANITE)


def roofs():
    outer = rect(-57.0, -132.0, 58.4, -10.2)
    ridge = rect(-41.15, -117.45, 42.6, -30.55)
    inner = rect(COURT[0] - 0.6, COURT[2] - 0.6, COURT[1] + 0.6, COURT[3] + 0.6)
    kit.loft([(CORNICE, outer), (CORNICE + RING_RISE, ridge), (CORNICE, inner)], SLATE)
    for x0, x1, y0, y1 in ((-63.9, -40.2, -138.0, -111.8), (42.1, 65.6, -138.0, -111.8),
                           (-64.2, -40.7, -30.8, -4.6), (41.7, 65.1, -30.4, -4.6)):
        kit.hip(x0 + 0.6, x1 - 0.6, y0 + 0.6, y1 - 0.6, CORNICE, PAVILION_RISE, SLATE)
    kit.hip(-14.9, 16.7, -137.4, -126.0, CORNICE, 4.0, SLATE)
    kit.hip(-81.3, -54.8, -9.2, 42.4, CORNICE, 5.0, SLATE)
    kit.hip(-81.0, -55.3, 43.6, 136.5, EAST_TOP + 0.6, 3.5, SLATE)
    kit.hip(55.0, 62.4, 117.3, 137.0, EAST_TOP + 0.6, 3.0, SLATE)
    kit.hip(62.5, 82.0, -8.7, 52.3, SW_TOP + 0.6, 2.2, SLATE)
    kit.hip(62.5, 81.2, 93.1, 137.2, LOW_TOP + 0.6, 2.0, SLATE)


def clock():
    x0, x1, front = CX - 8.5, CX + 8.5, -9.3
    kit.box(x0, -14.0, CORNICE, x1, front, 35.6, STONE)
    for u in (-7.8, -3.0, 3.0, 7.8):
        kit.box(CX + u - 0.5, front - 0.05, CORNICE, CX + u + 0.5, front + 0.3, 35.6, STONE)
    kit.box(x0 - 0.5, -14.5, 35.6, x1 + 0.5, front + 0.5, 36.4, STONE)
    face = [(CX + 1.9 * math.sin(math.radians(a)), 32.4 + 1.9 * math.cos(math.radians(a))) for a in range(0, 360, 15)]
    dial = [(CX + 1.55 * math.sin(math.radians(a)), 32.4 + 1.55 * math.cos(math.radians(a))) for a in range(0, 360, 15)]
    kit.prism(face, front - 0.05, front + 0.15, VOID, axis="y")
    kit.prism(dial, front - 0.05, front + 0.25, SHADE, axis="y")
    kit.box(CX - 2.2, -13.0, 36.4, CX + 2.2, -10.0, 37.6, STONE)
    for s in (-1, 1):
        kit.statue(CX + s * 8.0, front - 0.2, 36.4, 2.6, STONE, segments=6)
        kit.statue(CX + s * 4.6, front - 0.2, 36.4, 2.4, STONE, segments=6)
    top = (CX, -11.5, 41.0)
    for dx in (-1.5, 1.5):
        for y in (-12.7, -10.3):
            kit.bar((CX + dx, y, 37.6), top, 0.14, SLATE, sides=4)
    kit.lathe([(0.0, 38.6), (0.6, 38.8), (0.7, 39.6), (0.3, 40.0), (0.0, 40.1)], SLATE, CX, -11.5, segments=8)
    kit.needle(CX, -11.5, 40.9, 42.0, 0.3, SLATE, sides=6)


def chapel():
    x, y = CHAPEL
    kit.openings(kit.Arc(7.0, x=x, y=y), 8, CORNICE, 37.0, 1.4, 32.4, 35.6, STONE, GLASS, depth=0.5, back=0.6, arch=True)
    kit.ring(6.0, 7.7, 37.0, 37.6, STONE, x, y, segments=32)
    steps = 8
    profile = [(7.0 * math.cos(math.pi / 2 * i / steps), 37.6 + 5.8 * math.sin(math.pi / 2 * i / steps)) for i in range(steps + 1)]
    kit.lathe(profile[:-1] + [(0.0, profile[-1][1])], SLATE, x, y, segments=32)
    kit.ribs(profile[:-2], 8, 0.45, 0.22, STONE, x, y, start=22.5)
    kit.cylinder(1.4, 43.0, 45.4, STONE, x, y, segments=12)
    kit.dome(1.7, 45.4, 1.2, SLATE, x, y, segments=16, steps=4)
    kit.needle(x, y, 46.5, 48.6, 0.35, SLATE, sides=6)


def railing():
    y = 137.2
    x0, x1 = -54.7, 54.4
    gate = (CX - 3.2, CX + 3.2)
    for a, b in ((x0, gate[0]), (gate[1], x1)):
        kit.box(a, y - 0.4, 0.0, b, y + 0.4, 0.9, GRANITE)
        kit.box(a, y - 0.06, 0.9, b, y + 0.06, 2.4, VOID)
        kit.box(a, y - 0.1, 2.4, b, y + 0.1, 2.55, VOID)
        n = max(1, round((b - a) / 8.5))
        for k in range(n + 1):
            u = a + (b - a) * k / n
            kit.box(u - 0.6, y - 0.6, 0.0, u + 0.6, y + 0.6, 3.0, GRANITE)
            vase(u, y, 3.0)
    for u in gate:
        kit.box(u - 0.9, y - 0.9, 0.0, u + 0.9, y + 0.9, 4.6, GRANITE)
        kit.statue(u, y, 4.6, 2.2, STONE, segments=6)


with kit.frame(turn=TURN):
    kit.carve(body, cuts)
    fronts()
    roofs()
    clock()
    chapel()
    railing()

kit.finish("palacio_real")
