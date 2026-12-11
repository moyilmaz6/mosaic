import math

import kit

RUBBLE, RUBBLE_SHADE, MARBLE, MARBLE_SHADE, VOID = "travertine", "travertine_shade", "marble", "marble_shade", "void"
FLOOR_COLOUR = "travertine_shade"

FLOOR = 0.2
HALF_W, WEST, BEND = 37.8, -134.0, 103.0
END_B, END_POWER = 31.0, 2.4
TRACK = 15.0
BANKS_FROM = -116.0
PODIUM = 1.2

NORTH_CRESTS = [
    (BANKS_FROM, 5.0), (-96.0, 4.4), (-70.0, 3.6), (-44.0, 4.0), (-28.0, 3.6), (-24.0, 1.6), (-14.0, 1.6), (-10.0, 3.2),
    (14.0, 2.9), (24.0, 3.0), (28.0, 1.5), (36.0, 1.5), (40.0, 3.3), (58.0, 3.0), (68.0, 2.6), (71.0, 1.5), (77.0, 1.5),
    (80.0, 2.7), (BEND, 2.8),
]
SOUTH_CRESTS = [
    (BANKS_FROM, 4.6), (-90.0, 5.2), (-60.0, 4.6), (-30.0, 5.3), (0.0, 4.9), (30.0, 5.5), (60.0, 4.7), (85.0, 5.1), (BEND, 3.6),
]
END_CREST = 2.8

INNER_MOUTHS = (-104.0, -78.0, -52.0)
OUTER_MOUTHS = (-108.0, -84.0, -60.0, -34.0)

VAULT = (-35.6, -21.6, WEST, -119.0)
VAULT_WALL, VAULT_RISE = 7.0, 3.2
VAULT_ARCH = (6.0, 2.9, 5.9)

ARCH_AT = (52.85, -130.8, 12.9)
ARCH = (-6.25, 6.25, -2.0, 2.0)
ARCH_TOP = [(6.25, 8.6), (5.45, 10.3), (3.45, 11.4), (0.65, 11.8), (-2.15, 11.0), (-4.15, 9.4), (-6.25, 7.2)]
ARCH_OPENING = (0.85, 4.4, 5.2, 7.4)
ARCH_FLOOR = [(45.4, -131.4), (46.3, -127.2), (52.4, -122.7), (63.2, -124.6), (61.9, -132.5), (59.4, -134.5)]

ROWS = (-130.0, -124.5, -119.0)
COLUMNS = (-18.5, -13.5, -8.5, -3.5, 3.5, 8.5, 13.5, 18.5)
DRUMS = {(0, 1), (0, 6), (1, 2), (1, 5), (2, 0), (2, 7)}


def lerp(a, b, t):
    return a + (b - a) * t


def crest(points, y):
    for (y0, h0), (y1, h1) in zip(points, points[1:]):
        if y0 <= y <= y1:
            return lerp(h0, h1, (y - y0) / (y1 - y0))
    return points[-1][1]


def end_point(t):
    c, s = math.cos(math.radians(t)), math.sin(math.radians(t))
    return (math.copysign(HALF_W * abs(c) ** (2 / END_POWER), c), BEND + END_B * abs(s) ** (2 / END_POWER))


def outline():
    end = [end_point(t) for t in range(0, 181, 6)]
    return [(-HALF_W, WEST), (HALF_W, WEST)] + end


# Bank sections (s across from the track edge to the outer wall as 0..1, z), walked up from the track and down the outer wall.
def north_section(h):
    return [(0.0, FLOOR), (0.0, PODIUM), (0.3, 0.75 * h), (0.57, h), (1.0, h - 0.3), (1.0, FLOOR)]


def south_section(h):
    return [(0.0, FLOOR), (0.0, PODIUM), (0.35, PODIUM + 0.4 * (h - PODIUM)), (0.88, h), (1.0, h), (1.0, FLOOR)]


def blend(a, b, t):
    return [(lerp(p[0], q[0], t), lerp(p[1], q[1], t)) for p, q in zip(a, b)]


# The banks as one closed ribbon round the U: samples of (inner plan point, outer plan point, section).
def bank_samples():
    out = []
    grid = {round(BANKS_FROM + 4.0 * k, 3) for k in range(int((BEND - BANKS_FROM) / 4.0))}
    ys = sorted(grid | {y for y, _ in NORTH_CRESTS + SOUTH_CRESTS})
    for y in ys:
        out.append(((-TRACK, y), (-HALF_W, y), north_section(crest(NORTH_CRESTS, y))))
    for t in range(6, 180, 6):
        c, s = math.cos(math.radians(t)), math.sin(math.radians(t))
        inner = (-TRACK * c, BEND + TRACK * s)
        outer = end_point(180 - t)
        if t < 90:
            h = lerp(crest(NORTH_CRESTS, BEND), END_CREST, t / 90)
            section = north_section(h)
        else:
            h = lerp(END_CREST, crest(SOUTH_CRESTS, BEND), (t - 90) / 90)
            section = blend(north_section(h), south_section(h), (t - 90) / 90)
        out.append((inner, outer, section))
    for y in reversed(ys):
        out.append(((TRACK, y), (HALF_W, y), south_section(crest(SOUTH_CRESTS, y))))
    return out


def ribbon(samples, colour):
    rings = []
    for inner, outer, section in samples:
        rings.append([(lerp(inner[0], outer[0], s), lerp(inner[1], outer[1], s), z) for s, z in section])
    n = len(rings[0])
    with kit.welded():
        for (ra, (ia, oa, _)), (rb, (ib, ob, _)) in zip(zip(rings, samples), zip(rings[1:], samples[1:])):
            dx, dy = (oa[0] + ob[0] - ia[0] - ib[0]) / 2, (oa[1] + ob[1] - ia[1] - ib[1]) / 2
            for k in range(n):
                j = (k + 1) % n
                a, b = ra[k], ra[j]
                run, rise = math.hypot(b[0] - a[0], b[1] - a[1]) * (1 if (b[0] - a[0]) * dx + (b[1] - a[1]) * dy >= 0 else -1), b[2] - a[2]
                width = math.hypot(dx, dy)
                toward = (-rise * dx / width, -rise * dy / width, run)
                kit.face([ra[k], ra[j], rb[j], rb[k]], toward, colour)
        for ring, (inner, outer, _), step in ((rings[0], samples[0], samples[1]), (rings[-1], samples[-1], samples[-2])):
            mid = ((inner[0] + outer[0]) / 2, (inner[1] + outer[1]) / 2)
            nxt = ((step[0][0] + step[1][0]) / 2, (step[0][1] + step[1][1]) / 2)
            kit.face(ring, (mid[0] - nxt[0], mid[1] - nxt[1], 0.0), colour)


def banks():
    def body():
        ribbon(bank_samples(), RUBBLE)

    def cuts():
        for y in INNER_MOUTHS:
            kit.prism(kit.opening(3.4, -0.5, 1.6, 3.3, u=y, steps=6), -TRACK + 1.0, -TRACK - 6.5, RUBBLE_SHADE, axis="x", cap=VOID)
        for y in OUTER_MOUTHS:
            kit.prism(kit.opening(3.2, -0.5, 1.4, 3.0, u=y, steps=6), -HALF_W - 1.0, -HALF_W + 3.0, RUBBLE_SHADE, axis="x", cap=VOID)

    kit.carve(body, cuts)


def vault():
    x0, x1, y0, y1 = VAULT
    width, spring, crown = VAULT_ARCH

    def body():
        half = (x1 - x0) / 2
        top = [((x0 + x1) / 2 + half * math.cos(math.pi * i / 12), VAULT_WALL + VAULT_RISE * math.sin(math.pi * i / 12)) for i in range(13)]
        kit.prism([(x0, FLOOR), (x1, FLOOR)] + top, y0, y1, RUBBLE, axis="y")

    def cuts():
        kit.prism(kit.opening(width, -1.0, spring, crown, u=(x0 + x1) / 2, steps=8), y0 - 1.0, y1 + 1.0, RUBBLE_SHADE, axis="y")

    kit.carve(body, cuts)
    kit.box(-HALF_W, WEST, FLOOR, x0 + 0.1, y1 - 3.0, 3.6, RUBBLE)
    kit.box(-HALF_W, WEST + 2.0, 3.6, x0 + 0.1, y1 - 6.0, 4.8, RUBBLE)


def arch():
    x0, x1, y0, y1 = ARCH
    u, width, spring, crown = ARCH_OPENING

    def body():
        kit.prism([(x0, FLOOR), (x1, FLOOR)] + ARCH_TOP, y0, y1, RUBBLE, axis="y")

    def cuts():
        kit.prism(kit.opening(width, -1.0, spring, crown, u=u, steps=8), y0 - 1.0, y1 + 1.0, RUBBLE_SHADE, axis="y")

    kit.carve(body, cuts)


def entrance():
    for r, y in enumerate(ROWS):
        kit.box(COLUMNS[0] - 1.6, y - 1.4, FLOOR, COLUMNS[-1] + 1.6, y + 1.4, FLOOR + 0.12, MARBLE_SHADE)
        for c, x in enumerate(COLUMNS):
            z = FLOOR + 0.12
            kit.box(x - 1.0, y - 1.0, z, x + 1.0, y + 1.0, z + 0.3, MARBLE)
            kit.box(x - 0.85, y - 0.85, z + 0.3, x + 0.85, y + 0.85, z + 1.35, MARBLE)
            kit.box(x - 1.0, y - 1.0, z + 1.35, x + 1.0, y + 1.0, z + 1.65, MARBLE)
            if (r, c) in DRUMS:
                kit.cylinder(0.65, z + 1.65, z + 2.5, MARBLE, x=x, y=y, segments=10)


kit.prism(outline(), 0.0, FLOOR, FLOOR_COLOUR)
banks()
vault()
with kit.frame(*ARCH_AT[:2], turn=ARCH_AT[2]):
    arch()
kit.prism(ARCH_FLOOR, 0.0, FLOOR, FLOOR_COLOUR)
entrance()

kit.finish("ephesus_stadium")
