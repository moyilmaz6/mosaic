import math

import kit

WHITE, SOFFIT, ROAD, CABLE, DARK = "marble", "marble_shade", "steel", "lead", "void"

SOUTH, TWIST = 16.0, 0.9

LEAN = math.radians(58.0)
BACK = (0.0, -math.cos(LEAN), math.sin(LEAN))
FRONT = (0.0, math.sin(LEAN), math.cos(LEAN))
HEIGHT = 142.0
LENGTH = HEIGHT / math.sin(LEAN)
DEPTH, WIDTH, TAPER = 16.0, 7.0, 0.72
FOOT = -108.0
BASE = FOOT - DEPTH / 2 / math.sin(LEAN)

DECK = 4.5
SPINE = 1.6
HALF = 16.5
WEST, EAST = -132.0, 72.0
WEST_END, EAST_END = -158.0, 96.0
LANDING = 0.15

PAIRS, GAP, RADIUS = 13, 0.9, 0.35
LOWEST, HIGHEST = LENGTH / 3, LENGTH - 9.0


def scale(s):
    return 1.0 - (1.0 - TAPER) * s / LENGTH


def tilted(x, u, s):
    return (x, BASE + s * BACK[1] + u * FRONT[1], s * BACK[2] + u * FRONT[2])


def hexagon(s):
    d, w = DEPTH * scale(s) / 2, WIDTH * scale(s) / 2
    return [(0.5 * w, d), (-0.5 * w, d), (-w, -0.1 * d), (-0.6 * w, -d), (0.6 * w, -d), (w, -0.1 * d)]


def grounded(x, u):
    return tilted(x, u, -u * FRONT[2] / BACK[2])


def solid(rings, colour, centre, ends):
    n = len(rings[0])
    for lo, hi in zip(rings, rings[1:]):
        for i in range(n):
            j = (i + 1) % n
            quad = [lo[i], lo[j], hi[j], hi[i]]
            mid = [sum(p[k] for p in quad) / 4 for k in range(3)]
            kit.face(quad, [mid[k] - centre(mid)[k] for k in range(3)], colour)
    kit.face(rings[0], ends[0], colour)
    kit.face(rings[-1], ends[1], colour)


def along(p):
    s = sum((p[k] - tilted(0.0, 0.0, 0.0)[k]) * BACK[k] for k in range(3))
    return tilted(0.0, 0.0, s)


def pylon():
    foot = [grounded(x, u) for x, u in hexagon(0.0)]
    head = [tilted(x, u, LENGTH) for x, u in hexagon(LENGTH)]
    solid([foot, head], WHITE, along, ((0.0, 0.0, -1.0), BACK))


def block(x0, x1, u0, u1, s0, s1, colour):
    rings = [[tilted(x, u, s) for x, u in ((x1, u1), (x0, u1), (x0, u0), (x1, u0))] for s in (s0, s1)]
    centre = tilted((x0 + x1) / 2, (u0 + u1) / 2, (s0 + s1) / 2)
    solid(rings, colour, lambda p: centre, ([-c for c in BACK], BACK))


def lookout():
    s0, s1 = LENGTH - 7.5, LENGTH - 2.0
    d = DEPTH * scale(s1) / 2
    block(-1.9, 1.9, d - 1.0, d + 2.2, s0, s1, WHITE)
    block(-1.4, 1.4, d + 2.2, d + 2.4, s0 + 1.2, s0 + 3.0, DARK)


def eye(side):
    s = LENGTH - 4.5
    d, w = DEPTH * scale(s) / 2, WIDTH * scale(s) / 2
    a, b = (side * w, -0.1 * d), (side * 0.6 * w, -d)
    t = 0.4
    cx, cu = a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])
    ex, eu = b[0] - a[0], b[1] - a[1]
    n = math.hypot(ex, eu)
    ex, eu = ex / n, eu / n
    nx, nu = eu * side, -ex * side
    if nx * side < 0:
        nx, nu = -nx, -nu
    r = 1.2
    rings = []
    for off in (-0.2, 0.12):
        rings.append([
            tilted(cx + r * math.cos(k * math.pi / 8) * ex + off * nx, cu + r * math.cos(k * math.pi / 8) * eu + off * nu, s + r * math.sin(k * math.pi / 8))
            for k in range(16)
        ])
    centre = tilted(cx, cu, s)
    out = [rings[1][0][k] - rings[0][0][k] for k in range(3)]
    solid(rings, DARK, lambda p: centre, ([-c for c in out], out))


def fillet():
    z = DECK + SPINE
    s = (z - FRONT[2] * DEPTH / 2) / BACK[2]
    corner = tilted(0.0, DEPTH * scale(s) / 2, s)[1:]
    top_s = s + 22.0
    top = tilted(0.0, DEPTH * scale(top_s) / 2, top_s)[1:]
    reach = (corner[0] + 18.0, z)
    curve = []
    for i in range(9):
        t = i / 8
        curve.append((
            (1 - t) ** 2 * reach[0] + 2 * t * (1 - t) * corner[0] + t * t * top[0],
            (1 - t) ** 2 * reach[1] + 2 * t * (1 - t) * corner[1] + t * t * top[1],
        ))
    w = WIDTH * scale(s) * 0.3
    kit.prism([(corner[0] - 2.0, z - 0.5), (reach[0], z - 0.5)] + curve + [(top[0] - 2.0, top[1])], -w, w, WHITE, axis="x")
    return reach[0]


def deck(reach):
    section = [
        (HALF, DECK), (HALF, DECK - 0.5), (3.2, DECK - 1.3), (2.4, DECK - 3.6), (-2.4, DECK - 3.6), (-3.2, DECK - 1.3),
        (-HALF, DECK - 0.5), (-HALF, DECK), (-3.0, DECK), (-2.2, DECK + SPINE), (2.2, DECK + SPINE), (3.0, DECK),
    ]
    edges = [WHITE, SOFFIT, SOFFIT, SOFFIT, SOFFIT, SOFFIT, WHITE, ROAD, WHITE, WHITE, WHITE, ROAD]
    kit.prism(section, WEST, EAST, WHITE, axis="y", edges=edges)
    for x in (-1, 1):
        kit.box(min(x * HALF, x * (HALF - 0.4)), WEST, DECK, max(x * HALF, x * (HALF - 0.4)), EAST, DECK + 1.1, WHITE)
        for y0, y1 in ((WEST, BASE - DEPTH / 2), (reach, EAST)):
            kit.box(min(x * 2.2, x * 1.9), y0, DECK + SPINE, max(x * 2.2, x * 1.9), y1, DECK + SPINE + 1.0, WHITE)


def ramp(y0, y1, top0, x0, x1, colour, top):
    kit.prism([(y0, 0.0), (y1, 0.0), (y1, LANDING), (y0, top0)], x0, x1, colour, axis="x", edges=[colour, colour, top, colour])


def ramps():
    for y0, y1 in ((EAST, EAST_END), (WEST, WEST_END)):
        for x in (-1, 1):
            ramp(y0, y1, DECK, min(x * 3.0, x * HALF), max(x * 3.0, x * HALF), WHITE, ROAD)
            kit.prism(
                [(y0, DECK), (y1, LANDING), (y1, LANDING + 1.1), (y0, DECK + 1.1)],
                min(x * HALF, x * (HALF - 0.4)), max(x * HALF, x * (HALF - 0.4)), WHITE, axis="x",
            )
        ramp(y0, y1, DECK + SPINE, -3.0, 3.0, WHITE, WHITE)


def anchor(s):
    return tilted(0.0, DEPTH * scale(s) / 2, s)


def landing(s, cot):
    _, y, z = anchor(s)
    return y + (z - DECK - SPINE) * cot


def slope():
    lo, hi = 0.5, 4.0
    for _ in range(60):
        mid = (lo + hi) / 2
        if landing(HIGHEST, mid) > EAST - 2.0:
            hi = mid
        else:
            lo = mid
    return (lo + hi) / 2


def cables():
    cot = slope()
    for k in range(PAIRS):
        s = LOWEST + k * (HIGHEST - LOWEST) / (PAIRS - 1)
        _, y, z = anchor(s)
        foot = landing(s, cot)
        for x in (-GAP, GAP):
            kit.bar((x, foot, DECK + SPINE - 0.2), (x, y - 0.4 * cot, z + 0.4), RADIUS, CABLE, sides=6)


with kit.frame(x=SOUTH, turn=TWIST):
    pylon()
    lookout()
    for side in (-1, 1):
        eye(side)
    deck(fillet())
    ramps()
    cables()

kit.finish("alamillo_bridge")
