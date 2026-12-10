import math
import random

import kit

STONE, PALE, OCHRE, OCHRE_SHADE, WARM, ROOF, VOID = (
    "brick", "travertine", "ochre", "ochre_shade", "brick_red", "tile", "void",
)

TWIST, SHIFT = 2.5, 1.0

SOUTH, NORTH = -50.0, 52.5
BANKS = (-45.5, 49.5)
DECK = 9.5
FACE = 10.0
ROAD = 4.5
SPANS = [(-45.5, -18.5, 3.8, 3.6), (-13.0, 17.0, 3.6, 4.4), (22.5, 49.5, 3.8, 3.6)]
PIERS = [(-18.5, -13.0), (17.0, 22.5)]
CUTWATER = 3.2
CUT_TOP = DECK - 1.6
TERRACE = (-8.0, 12.4)
FLOOR = DECK + 6.5
EAVE = FLOOR + 4.6
SKIN = 0.7
GROUND_FLOOR = DECK + 4.4


def intrados(y0, y1, spring, rise, steps=16):
    half = (y1 - y0) / 2
    r = (half * half + rise * rise) / (2 * rise)
    yc, zc = (y0 + y1) / 2, spring + rise - r
    t = math.asin(half / r)
    return [(yc + r * math.sin(t - 2 * t * i / steps), zc + r * math.cos(t - 2 * t * i / steps)) for i in range(steps + 1)]


def soffit(y):
    for y0, y1, spring, rise in SPANS:
        if y0 <= y <= y1:
            half = (y1 - y0) / 2
            r = (half * half + rise * rise) / (2 * rise)
            return spring + rise - r + math.sqrt(r * r - (y - (y0 + y1) / 2) ** 2)
    return 0.0


def bridge():
    kit.box(-FACE, SOUTH, 0.0, FACE, NORTH, DECK, STONE)


def arches():
    for y0, y1, spring, rise in SPANS:
        kit.prism([(y0, -1.0), (y1, -1.0)] + intrados(y0, y1, spring, rise), -FACE - 1.0, FACE + 1.0, STONE, axis="x")


def cutwater(y0, y1):
    kit.prism([(FACE - 0.2, y0), (FACE + CUTWATER, (y0 + y1) / 2), (FACE - 0.2, y1)], 0.0, CUT_TOP, STONE)


def lane(ya, yb, x):
    return kit.Line((x, yb), (x, ya))


def street(ya, yb):
    return kit.Line((ROAD, ya), (ROAD, yb))


def windows(path, z0, z1, colour, pitch=2.3, width=1.0):
    count = max(1, round(path.length / pitch))
    rows = [(z0, z1)] if z1 - z0 < 5.0 else [(z0, (z0 + z1) / 2), ((z0 + z1) / 2, z1)]
    for a, b in rows:
        head = min(a + 2.3, b - 0.4)
        kit.openings(path, count, a, b, width, head - 1.3, head, colour, VOID, depth=0.4, back=SKIN - 0.4)


def hanging(ya, yb, reach, bottom, top, colour, ceiling, brackets=True):
    inner, outer = FACE - 0.4, FACE + reach - SKIN
    ridge = max(top + 0.2, min(top + 0.35 * (outer - inner), ceiling))
    kit.prism(
        [(inner, bottom), (outer, bottom), (outer, top), (inner, ridge)],
        ya, yb, colour, axis="y", edges=[VOID, colour, ROOF, colour],
    )
    windows(lane(ya, yb, outer + SKIN), bottom, top, colour)
    slope = (ridge - top) / (outer - inner)
    over = SKIN + 0.4
    kit.prism(
        [(outer, top), (outer + over, top - slope * over), (outer + over, top - slope * over + 0.22), (outer, top + 0.22)],
        ya, yb, ROOF, axis="y",
    )
    if not brackets:
        return
    count = max(2, round((yb - ya) / 1.6))
    for k in range(count):
        y = ya + (k + 0.5) * (yb - ya) / count
        foot = max(bottom - 0.8 * reach - 0.4, soffit(y) + 1.0)
        if bottom - foot > 0.4:
            kit.bar((outer + SKIN - 0.3, y, bottom + 0.05), (FACE + 0.05, y, foot), 0.35, VOID)


def shopfront(ya, yb, top, colour):
    kit.openings(street(ya, yb), 1, DECK, GROUND_FLOOR, min(2.8, yb - ya - 1.2), DECK, DECK + 3.6, STONE, VOID, depth=0.6, back=0.3, arch=True)
    if top > GROUND_FLOOR + 1.5:
        windows(street(ya, yb), GROUND_FLOOR, top, colour)


def layout(spans, rng):
    units = []
    for y0, y1 in spans:
        n = max(1, round((y1 - y0) / 4.0))
        weights = [rng.uniform(0.75, 1.3) for _ in range(n)]
        edges = [y0]
        for w in weights:
            edges.append(edges[-1] + (y1 - y0) * w / sum(weights))
        units += list(zip(edges, edges[1:]))
    return sorted(units)


def palette(rng, n, mix):
    out = []
    for _ in range(n):
        choices = [c for c in mix if not out or c != out[-1]]
        out.append(rng.choice(choices))
    return out


def row(rng, east):
    piers = [(p0 - 0.3, p1 + 0.3) for p0, p1 in PIERS]
    spans = [(SOUTH, piers[0][0]), (piers[0][1], TERRACE[0]), (TERRACE[1], piers[1][0]), (piers[1][1], NORTH)]
    units = layout(spans, rng) + piers
    units.sort()
    mix = (OCHRE, OCHRE, OCHRE, OCHRE, PALE, OCHRE_SHADE, WARM) if east else (OCHRE, OCHRE, OCHRE, OCHRE_SHADE, OCHRE_SHADE, WARM)
    colours = palette(rng, len(units), mix)
    for (ya, yb), colour in zip(units, colours):
        mid = (ya + yb) / 2
        over_pier = (ya, yb) in piers
        top = FLOOR if east else DECK + rng.choice([6.2, 6.8, 7.4, 8.2, 9.0])
        kit.box(ROAD + 0.9, ya, DECK, FACE, yb, top, colour)
        shopfront(ya, yb, top, colour)
        if not east:
            kit.gable(ROAD - 0.2, FACE + 0.1, ya, yb, top, 1.3, colour, ROOF)
        if not BANKS[0] < mid < BANKS[1]:
            windows(lane(ya, yb, FACE + SKIN), DECK, top - 0.4, colour)
            continue
        high = (FLOOR - 1.0) if east else (top - 0.9)
        ceiling = (FLOOR - 0.1) if east else (top - 0.15)
        if over_pier:
            hanging(ya, yb, CUTWATER + 0.6, CUT_TOP, high, colour, ceiling, brackets=False)
            continue
        lowest = max(soffit(ya), soffit(yb), soffit(mid)) + 1.2
        bottom = max(DECK - rng.uniform(0.0, 1.1), lowest)
        hanging(ya, yb, rng.uniform(1.2, 3.4), bottom, max(bottom + 2.8, rng.uniform(high - 2.0, high)), colour, ceiling)


def corridor():
    for ya, yb, width, pitch in ((SOUTH, TERRACE[0], 1.0, 3.6), (TERRACE[0], TERRACE[1], 2.4, 6.8), (TERRACE[1], NORTH, 1.0, 3.6)):
        kit.box(ROAD + SKIN, ya, FLOOR, FACE - SKIN, yb, EAVE, PALE)
        for path in (lane(ya, yb, FACE), street(ya, yb)):
            count = max(1, round(path.length / pitch))
            kit.openings(path, count, FLOOR, EAVE, width, FLOOR + 2.3, FLOOR + 3.6, PALE, VOID, depth=0.4, back=SKIN - 0.4)
    kit.gable(ROAD - 0.3, FACE + 0.3, SOUTH, NORTH, EAVE, 1.4, PALE, ROOF)


def loggia():
    kit.box(ROAD, TERRACE[0], DECK, FACE, TERRACE[1], FLOOR, PALE)


def loggia_arches():
    pier = 1.2
    width = (TERRACE[1] - TERRACE[0] - 4 * pier) / 3
    for k in range(3):
        y = TERRACE[0] + pier + width / 2 + k * (width + pier)
        outline = [(y - width / 2, DECK - 1.0), (y + width / 2, DECK - 1.0)]
        outline += [(y + width / 2 * math.cos(math.pi * i / 12), DECK + 3.4 + width / 2 * math.sin(math.pi * i / 12)) for i in range(13)]
        kit.prism(outline, ROAD - 1.0, FACE + 1.0, STONE, axis="x")
    kit.box(ROAD + 1.0, TERRACE[0] + pier, DECK - 1.0, FACE - 1.0, TERRACE[1] - pier, DECK + 4.8, STONE)


with kit.frame(x=SHIFT, turn=TWIST):
    kit.carve(bridge, arches)
    for s in (False, True):
        with kit.frame(mirror=s):
            for p0, p1 in PIERS:
                cutwater(p0, p1)
            kit.box(FACE - 0.1, SOUTH, DECK - 0.7, FACE + 0.35, NORTH, DECK - 0.2, STONE)
    with kit.frame(mirror=True):
        row(random.Random(11), east=False)
        kit.box(FACE - 0.6, TERRACE[0], DECK, FACE, TERRACE[1], DECK + 1.1, STONE)
    row(random.Random(5), east=True)
    corridor()
    kit.carve(loggia, loggia_arches)

kit.finish("ponte_vecchio", cell=4.0)
