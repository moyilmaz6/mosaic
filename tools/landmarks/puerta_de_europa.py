import math

import kit

GLASS, FRAME, RED, ROOF, DECK = "glass", "steel", "girder_red", "concrete", "anthracite"

H = 114.7
W, DEPTH = 36.0, 36.0
LEAN = math.tan(math.radians(15.0))
TIERS = 4
BAND = 2.0
POST = 2.2
PROUD = 0.4

CORE_IN, CORE_W = 1.2, 2.4
X_W = 2.2
RED_W = 0.9
RED_EDGE = 0.9

PAD, PAD_Z, PAD_RIM = 25.0, 0.6, 1.2
H_LEG, H_SPAN, H_STROKE = 10.0, 7.0, 1.5

WEST_FOOT = (-107.07, 0.22)
EAST_FOOT = (108.25, 0.37)

SHIFT = H * LEAN
NORM = math.hypot(1.0, LEAN)


def s(z):
    return z * LEAN


def bands():
    return [H * k / TIERS for k in range(1, TIERS)]


# Frame of one tower: u from the foot's back edge toward the avenue, v across (along the Castellana), z up.
def point(face, a, z, d):
    if face == "front":
        return (W + s(z) + d / NORM, a, max(0.0, z - d * LEAN / NORM))
    if face == "back":
        return (s(z) - d / NORM, a, max(0.0, z + d * LEAN / NORM))
    if face == "north":
        return (a, DEPTH / 2 + d, z)
    return (a, -DEPTH / 2 - d, z)


def normal(face):
    return {"front": (1.0, 0.0, -LEAN), "back": (-1.0, 0.0, LEAN), "north": (0.0, 1.0, 0.0), "south": (0.0, -1.0, 0.0)}[face]


# A flat plate on a face: outline (a, z) with a = v on front and back, absolute u on north and south; it stands `proud` out of the glass.
def plate(face, outline, proud, colour):
    inner = [point(face, a, z, -0.1) for a, z in outline]
    outer = [point(face, a, z, proud) for a, z in outline]
    kit.face(outer, normal(face), colour)
    centre = [sum(p[i] for p in outer) / len(outer) for i in range(3)]
    n = len(outline)
    for i in range(n):
        j = (i + 1) % n
        quad = [inner[i], inner[j], outer[j], outer[i]]
        mid = [sum(p[k] for p in quad) / 4 for k in range(3)]
        kit.face(quad, [mid[k] - centre[k] for k in range(3)], colour)


def strip(face, a0, z0, a1, z1, width, proud, colour):
    dz, da = z1 - z0, a1 - a0
    half = width / 2 * math.hypot(da, dz) / abs(dz)
    plate(face, [(a0 - half, z0), (a0 + half, z0), (a1 + half, z1), (a1 - half, z1)], proud, colour)


def ledge(face, a0, a1, z, height, proud, colour):
    plate(face, [(a0, z), (a1, z), (a1, z + height), (a0, z + height)], proud, colour)


# A box sheared with the lean: u0..u1 measured from the back face at each height.
def leaning(u0, u1, v0, v1, z0, z1, colour, top=None):
    lo = [(s(z0) + u, v, z0) for u, v in ((u0, v0), (u1, v0), (u1, v1), (u0, v1))]
    hi = [(s(z1) + u, v, z1) for u, v in ((u0, v0), (u1, v0), (u1, v1), (u0, v1))]
    kit.face(lo, (0, 0, -1), colour)
    kit.face(hi, (0, 0, 1), top or colour)
    for i, toward in enumerate(((0, -1, 0), (1, 0, -LEAN), (0, 1, 0), (-1, 0, LEAN))):
        j = (i + 1) % 4
        kit.face([lo[i], lo[j], hi[j], hi[i]], toward, colour)


def body():
    leaning(0.0, W, -DEPTH / 2, DEPTH / 2, 0.0, H, GLASS, top=ROOF)


def frame():
    half = DEPTH / 2
    for u0, u1 in ((-PROUD, POST - PROUD), (W - POST + PROUD, W + PROUD)):
        for v0, v1 in ((-half - PROUD, -half + POST - PROUD), (half - POST + PROUD, half + PROUD)):
            leaning(u0, u1, v0, v1, 0.0, H + 0.8, FRAME)
    for z in bands():
        leaning(-PROUD, W + PROUD, -half - PROUD, half + PROUD, z - BAND / 2, z + BAND / 2, FRAME)
    leaning(-PROUD, W + PROUD, -half - PROUD, half + PROUD, 0.0, 1.0, FRAME)
    rim = POST - PROUD
    for u0, u1, v0, v1 in (
        (-PROUD, W + PROUD, -half - PROUD, -half + rim),
        (-PROUD, W + PROUD, half - rim, half + PROUD),
        (-PROUD, rim, -half + rim, half - rim),
        (W - rim, W + PROUD, -half + rim, half - rim),
    ):
        leaning(u0, u1, v0, v1, H - BAND, H + 0.8, FRAME)


def core():
    c0 = SHIFT + CORE_IN
    for face in ("north", "south"):
        ledge(face, c0, c0 + CORE_W, 0.0, H, 0.3, FRAME)


def crosses():
    half = DEPTH / 2 - POST + PROUD
    for face in ("front", "back"):
        for k, (z0, z1) in enumerate(((0.0, H / 2), (H / 2, H))):
            strip(face, -half + X_W / 2, z0, half - X_W / 2, z1, X_W, 0.3, FRAME)
            strip(face, half - X_W / 2, z0, -half + X_W / 2, z1, X_W, 0.35, FRAME)


def tiers():
    edges = [0.0] + bands() + [H]
    return list(zip(edges, edges[1:]))


def red_lines():
    half = DEPTH / 2 - POST + PROUD
    c0, c1 = SHIFT + CORE_IN, SHIFT + CORE_IN + CORE_W
    for z0, z1 in tiers():
        mid = (z0 + z1) / 2
        lo, hi = z0 + BAND / 2, z1 - BAND / 2
        for face in ("front", "back"):
            ledge(face, -half, half, mid - RED_W / 2, RED_W, 0.15, RED)
            strip(face, 0.0, lo, 0.0, hi, RED_W, 0.17, RED)
            for a in (-half + RED_EDGE, half - RED_EDGE):
                strip(face, a, lo, a, hi, RED_W, 0.17, RED)
        for face in ("north", "south"):
            plate(face, [(s(mid - RED_W / 2) + POST, mid - RED_W / 2), (s(mid - RED_W / 2) + W - POST, mid - RED_W / 2), (s(mid + RED_W / 2) + W - POST, mid + RED_W / 2), (s(mid + RED_W / 2) + POST, mid + RED_W / 2)], 0.15, RED)
            for edge, core_side in ((0.0, c0), (W, c1)):
                at_lo, at_hi = (s(lo) + edge + core_side) / 2, (s(hi) + edge + core_side) / 2
                if abs(s(mid) + edge - core_side) > 8.0:
                    strip(face, at_lo, lo, at_hi, hi, RED_W, 0.17, RED)


def helipad(colour):
    cu, z = SHIFT + W / 2, H
    h = PAD / 2
    kit.box(cu - h, -h, z, cu + h, h, z + PAD_Z, DECK)
    top = z + PAD_Z
    r = h - PAD_RIM
    for x0, y0, x1, y1 in ((-h, -h, h, -r), (-h, r, h, h), (-h, -r, -r, r), (r, -r, h, r)):
        kit.box(cu + x0, y0, top, cu + x1, y1, top + 0.1, colour)
    leg = H_LEG / 2
    for x in (-H_SPAN / 2, H_SPAN / 2 - H_STROKE):
        kit.box(cu + x, -leg, top, cu + x + H_STROKE, leg, top + 0.1, FRAME)
    kit.box(cu - H_SPAN / 2 + H_STROKE, -H_STROKE / 2, top, cu + H_SPAN / 2 - H_STROKE, H_STROKE / 2, top + 0.1, FRAME)


def tower(pad):
    body()
    frame()
    core()
    crosses()
    red_lines()
    helipad(pad)


with kit.frame(*WEST_FOOT):
    tower("seat_blue")
with kit.frame(*EAST_FOOT, mirror=True):
    tower(RED)

kit.finish("puerta_de_europa")
