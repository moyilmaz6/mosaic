import math

import kit

MARBLE, MARBLE_SHADE = "marble", "marble_shade"
RUBBLE, RUBBLE_SHADE = "travertine", "travertine_shade"
BRICK = "brick_ochre"

# The frame: +y along 101 degrees, the outline's long axis (OpenStreetMap way 183304727): the baths at -y (west), the
# palaestra at +y (east), +x toward the stadium (south-south-west).
X0, X1, Y0, Y1 = -38.4, 39.4, -63.8, 64.6
SLAB = 0.2
OUTER = 2.6
FRONT = 12.0

COLUMN_R = 0.5
STYLOBATE = (2.2, 0.45)
PORTICO_N, PORTICO_S, PORTICO_E, PORTICO_W = 11.0, 7.0, 8.0, 7.0

N_IN, S_IN, W_IN = X0 + OUTER, X1 - OUTER, Y0 + OUTER


def lerp(a, b, t):
    return a + (b - a) * t


def axis(along):
    return "y" if along == "x" else "x"


# A wall u0..u1 along "x" or "y", v0..v1 across, its broken top (t, height) from t = 0 at u0 to t = 1 at u1.
def run(u0, u1, v0, v1, tops, along, colour=RUBBLE):
    if not isinstance(tops, list):
        tops = [(0.0, tops), (1.0, tops)]
    points = [(u0, 0.0), (u1, 0.0)] + [(lerp(u0, u1, t), h) for t, h in reversed(tops)]
    kit.prism(points, v0, v1, colour, axis=axis(along))


# Through-openings in a wall along "x" or "y", v0..v1 across: round-headed (u, width, spring) from the ground.
def gaps(v0, v1, holes, along):
    for u, width, spring in holes:
        kit.prism(kit.opening(width, -0.5, spring, spring + width / 2, u=u, steps=6), v0 - 1.0, v1 + 1.0, RUBBLE_SHADE, axis=axis(along))


# Windows: (u, width, sill, spring).
def windows(v0, v1, holes, along):
    for u, width, sill, spring in holes:
        kit.prism(kit.opening(width, sill, spring, spring + width / 2, u=u, steps=6), v0 - 1.0, v1 + 1.0, RUBBLE_SHADE, axis=axis(along))


# A lost barrel vault's spring over a0..a1 (across), standing on the wall at a0 (side -1) or a1 (side 1) at z along
# u0..u1: a rubble stub curving inward `angle` degrees on a half ellipse `rise` high, `band` thick, its soffit brick.
def spring(a0, a1, z, rise, along, side, u0, u1, angle=32.0, band=2.0, steps=4):
    mid, half = (a0 + a1) / 2, (a1 - a0) / 2
    reach = math.radians(angle)
    inner = [(mid + side * half * math.cos(reach * i / steps), z + rise * math.sin(reach * i / steps)) for i in range(steps + 1)]
    outer = [(mid + side * (half + band) * math.cos(reach * i / steps), z + (rise + band) * math.sin(reach * i / steps)) for i in range(steps + 1)]
    points = inner + outer[::-1]
    edges = [BRICK] * steps + [RUBBLE] * (steps + 2)
    kit.prism(points, u0, u1, RUBBLE, axis="x" if along == "x" else "y", edges=edges)


BASILICA_Z = 6.8
BASILICA_TOPS = [(0.0, 5.0), (0.12, BASILICA_Z), (0.88, BASILICA_Z), (1.0, 4.6)]
BASILICA_DOORS = [(-28.0, 3.6, 3.4), (-14.0, 3.6, 3.4), (0.0, 4.6, 3.4), (14.0, 3.6, 3.4), (28.0, 3.6, 3.4)]

# The bath block's walls: (u0, u1, v0, v1, tops, along, doors, windows).
WALLS = [
    # the outer walls: north (-x), south (+x), west
    (Y0, FRONT, X0, N_IN,
     [(0.0, 7.4), (0.08, 8.6), (0.16, 6.0), (0.24, 6.4), (0.3, 3.0), (0.36, 3.2), (0.42, 6.8), (0.55, 7.4), (0.62, 4.0),
      (0.72, 5.2), (0.82, 2.4), (0.9, 3.6), (1.0, 3.0)], "y", [(-55.0, 3.6, 3.4), (-33.0, 3.6, 3.4)], []),
    (Y0, FRONT, S_IN, X1,
     [(0.0, 6.2), (0.1, 7.0), (0.2, 4.6), (0.3, 6.6), (0.4, 7.2), (0.48, 3.4), (0.58, 3.0), (0.66, 5.8), (0.78, 4.2),
      (0.9, 2.8), (1.0, 2.6)], "y", [(-40.0, 3.6, 3.4)], []),
    (X0, X1, Y0, W_IN,
     [(0.0, 6.0), (0.1, 7.2), (0.2, 5.4), (0.29, 10.2), (0.45, 10.8), (0.55, 10.8), (0.71, 10.2), (0.8, 6.2), (0.9, 7.0),
      (1.0, 5.6)], "x", [], [(-7.0, 3.6, 3.6, 7.0), (0.0, 3.6, 3.6, 7.0), (7.0, 3.6, 3.6, 7.0)]),
    # the caldarium's side walls
    (W_IN, -45.4, -15.6, -13.0, [(0.0, 10.5), (0.6, 10.5), (0.8, 8.6), (1.0, 7.8)], "y", [(-55.0, 4.0, 4.5)], []),
    (W_IN, -45.4, 13.0, 15.6, [(0.0, 10.5), (0.7, 10.5), (1.0, 9.2)], "y", [(-55.0, 4.0, 4.5)], []),
    # the cross wall to the tepidarium, and the rooms beside the caldarium
    (-15.6, 15.6, -48.0, -45.4, [(0.0, 10.0), (0.25, 9.2), (0.75, 9.2), (1.0, 10.4)], "x", [(0.0, 5.0, 5.0)], []),
    (N_IN, -15.6, -48.0, -45.4, [(0.0, 4.4), (0.4, 5.6), (0.7, 3.8), (1.0, 5.0)], "x", [(-27.0, 3.2, 2.6)], []),
    (15.6, S_IN, -48.0, -45.4, [(0.0, 4.6), (0.5, 3.6), (1.0, 4.2)], "x", [(27.0, 3.2, 2.0)], []),
    # the tepidarium, then the cross wall to the frigidarium
    (-45.4, -37.4, -12.6, -10.0, 9.5, "y", [], []),
    (-45.4, -37.4, 10.0, 12.6, 9.5, "y", [], []),
    (-16.6, 16.6, -37.4, -34.8, [(0.0, 8.0), (0.3, 8.6), (0.7, 8.6), (1.0, 7.6)], "x", [(0.0, 4.6, 4.4)], []),
    # the frigidarium, open to the apodyteria
    (-34.8, -24.6, -16.6, -14.0, 8.0, "y", [(-29.7, 4.2, 4.0)], []),
    (-34.8, -24.6, 14.0, 16.6, [(0.0, 7.4), (0.5, 6.6), (1.0, 5.8)], "y", [(-29.7, 4.2, 3.4)], []),
    # the apodyteria's middle walls
    (-45.4, -24.6, -28.4, -26.0, [(0.0, 5.0), (0.4, 3.0), (0.6, 3.4), (1.0, 4.4)], "y", [], []),
    (-45.4, -24.6, 26.0, 28.4, [(0.0, 3.6), (0.5, 4.8), (1.0, 3.2)], "y", [], []),
    # the basilica thermarum, the transverse hall between the baths and the palaestra
    (N_IN, S_IN, -24.6, -22.0, BASILICA_TOPS, "x", BASILICA_DOORS, []),
    (N_IN, S_IN, -14.6, -12.0, BASILICA_TOPS, "x", BASILICA_DOORS, []),
]

# Vault springs: (a0, a1, z, rise, along, [(side, u0, u1)]).
SPRINGS = [
    (-13.0, 13.0, 10.5, 6.5, "y", [(-1, W_IN, -52.0), (1, W_IN, -50.6)]),
    (-10.0, 10.0, 9.5, 5.0, "y", [(-1, -45.4, -37.4), (1, -45.4, -37.4)]),
    (-22.0, -14.6, BASILICA_Z, 3.7, "x", [(-1, -26.0, -3.0), (-1, 6.0, 26.0), (1, -20.0, 10.0)]),
    (-14.0, 14.0, 8.0, 6.0, "y", [(-1, -34.8, -31.8), (-1, -27.6, -24.6)]),
]

# Collapsed vaults as rubble mounds: (x0, x1, y0, y1, rise).
MOUNDS = [
    (N_IN, -15.6, W_IN, -48.0, 3.0),
    (15.6, S_IN, W_IN, -48.0, 2.2),
    (N_IN, -28.4, -45.4, -24.6, 2.6),
    (28.4, S_IN, -45.4, -24.6, 1.8),
    (-26.0, -16.6, -45.4, -37.4, 2.0),
]


def baths():
    def body():
        for u0, u1, v0, v1, tops, along, _, _ in WALLS:
            run(u0, u1, v0, v1, tops, along)

    def cuts():
        for _, _, v0, v1, _, along, doors, lights in WALLS:
            gaps(v0, v1, doors, along)
            windows(v0, v1, lights, along)

    kit.carve(body, cuts)
    for a0, a1, z, rise, along, runs in SPRINGS:
        for side, u0, u1 in runs:
            spring(a0, a1, z, rise, along, side, u0, u1)
    for x0, x1, y0, y1, rise in MOUNDS:
        kit.hip(x0, x1, y0, y1, SLAB, rise, RUBBLE)


# The Marmorsaal (the emperor's hall) opening onto the palaestra, and the rooms beside it.
def marble_hall():
    kit.box(-11.0, -12.0, 0.0, 11.0, FRONT, SLAB + 0.25, MARBLE, top=MARBLE_SHADE)
    run(-12.0, FRONT, -12.6, -11.0, [(0.0, 4.4), (1.0, 3.4)], "y")
    run(-12.0, FRONT, 11.0, 12.6, [(0.0, 4.0), (1.0, 3.6)], "y")
    for x0, x1 in kit.spans(-12.6, 12.6, [(-7.0, -3.0), (-2.0, 2.0), (3.0, 7.0)]):
        kit.box(x0, FRONT - 1.6, 0.0, x1, FRONT, 3.0, MARBLE)
    for x0, x1 in kit.spans(N_IN, -12.6, [(-25.0, -22.0)]) + kit.spans(12.6, S_IN, [(22.0, 25.0)]):
        kit.box(x0, FRONT - 1.6, 0.0, x1, FRONT, 2.4, RUBBLE)
    for x in (-25.6, 24.4):
        kit.box(x, -12.0, 0.0, x + 1.2, FRONT - 1.6, 2.8, RUBBLE)
    for x0, x1 in ((N_IN, -12.6), (12.6, S_IN)):
        for a, b in kit.spans(x0, x1, [(-21.0, -18.0), (18.0, 21.0), (-33.0, -31.0), (31.0, 33.0)]):
            kit.box(a, -0.6, 0.0, b, 0.6, 2.2, RUBBLE)


def stumps(points, z):
    heights = (1.2, 2.2, 1.6, 0.9, 2.6, 1.4, 1.9)
    for k, (x, y) in enumerate(points):
        kit.column(x, y, z, heights[(k * 3) % len(heights)], COLUMN_R, MARBLE, capital=False)


def palaestra():
    run(FRONT, Y1, X0, X0 + 1.6, [(0.0, 2.8), (0.3, 1.8), (0.6, 2.4), (1.0, 1.6)], "y")
    run(FRONT, Y1, X1 - 1.6, X1, [(0.0, 2.4), (0.4, 1.6), (0.7, 2.2), (1.0, 1.6)], "y")
    for x0, x1 in kit.spans(X0, X1, [(-5.0, 5.0)]):
        kit.box(x0, Y1 - 1.6, 0.0, x1, Y1, 2.2, RUBBLE)
    for x in (-8.6, 5.0):
        kit.box(x, Y1 - 4.6, 0.0, x + 3.6, Y1, 4.8, RUBBLE)
    w, h = STYLOBATE
    north, south, east, west = X0 + PORTICO_N, X1 - PORTICO_S, Y1 - PORTICO_E, FRONT + PORTICO_W
    kit.box(north, west, SLAB, north + w, east, h, MARBLE, top=MARBLE_SHADE)
    kit.box(south - w, west, SLAB, south, east, h, MARBLE, top=MARBLE_SHADE)
    kit.box(north, east - w, SLAB, south, east, h, MARBLE, top=MARBLE_SHADE)
    kit.box(north, west, SLAB, south, west + w, h, MARBLE, top=MARBLE_SHADE)
    n = int((east - west - 2.0) / 3.3)
    stumps([(north + w / 2, west + 1.1 + 3.3 * k) for k in range(1, n)], h)
    stumps([(south - w / 2, west + 1.1 + 3.3 * k) for k in range(2, n, 1)], h)
    m = int((south - north - 2.0) / 3.3)
    stumps([(north + 1.1 + 3.3 * k, east - w / 2) for k in range(1, m)], h)
    stumps([(north + 1.1 + 3.3 * k, west + w / 2) for k in range(2, m, 2)], h)


kit.box(X0, Y0, 0.0, X1, Y1, SLAB, RUBBLE, top=RUBBLE_SHADE)
baths()
marble_hall()
palaestra()

kit.finish("vedius_gymnasium")
