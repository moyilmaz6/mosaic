import math

import kit

PANEL, ROAD, RAIL, CLAD, DARK, GLASS, PAVING, SIGN = (
    "granite", "lead", "lead", "glass_pale", "void", "glass", "concrete", "brick_red_shade",
)

ENDS = (-224.5, 235.3)
RAMP = 50.0
OPEN, PIER = 35.2, 59.5
EDGE, LOWER_EDGE = 22.5, 22.8

LOW, SOFFIT, LEAF_SOFFIT, DECK, END_Z = 1.2, 7.0, 7.6, 9.5, 0.3
SLAB, ASPHALT = 0.3, 0.15
FRONT, FASCIA, CEILING, BAY = 18.5, 5.8, 0.4, 6.0
SIGNS = (SOFFIT - 0.5, SOFFIT + 1.4)

KERB, MEDIAN = 15.5, 3.5
RAIL_TOP, LOW_RAIL_TOP, POST_PITCH = 1.4, 1.1, 2.0

TOWER = (39.0, 54.0)
TOWER_X = (14.5, 24.5)
TOWER_TOP = 20.0
ARCH, SPRING = (15.5, 22.5), 4.5
SLOT, SLOT_DEPTH = 1.8, 0.8
PLATFORM, PLATFORM_Z, NOSE = 42.5, 1.5, 7.5

LAMP_PITCH, LAMP_H, ARM = 30.0, 9.0, 2.2


def deck(y):
    lo, hi = ENDS[0] + RAMP, ENDS[1] - RAMP
    if lo <= y <= hi:
        return DECK
    end, start = (ENDS[0], lo) if y < lo else (ENDS[1], hi)
    t = (y - end) / (start - end)
    return END_Z + (DECK - END_Z) * t * t * (3 - 2 * t)


def stations(y0, y1, step=2.5):
    n = max(1, math.ceil((y1 - y0) / step))
    ys = {y0 + (y1 - y0) * i / n for i in range(n + 1)}
    ys |= {y for y in (ENDS[0] + RAMP, ENDS[1] - RAMP) if y0 < y < y1}
    return sorted(ys)


# A band following the deck's profile from y0 to y1, lo..hi above it, across x0..x1.
def band(y0, y1, lo, hi, x0, x1, colour):
    ys = [y0, y1] if deck(y0) == deck(y1) == DECK else stations(y0, y1)
    kit.prism([(y, deck(y) + lo) for y in ys] + [(y, deck(y) + hi) for y in ys[::-1]], x0, x1, colour, axis="x")


def ramp_start(sign):
    return (ENDS[1] - RAMP) if sign > 0 else (ENDS[0] + RAMP)


def approaches():
    for sign in (-1, 1):
        end, start = (ENDS[1] if sign > 0 else ENDS[0]), ramp_start(sign)
        y0, y1 = sorted((sign * OPEN, start))
        kit.box(-EDGE, y0, SOFFIT, EDGE, y1, DECK - SLAB, PANEL)
        r0, r1 = sorted((sign * PIER, start))
        kit.box(-EDGE + 0.05, r0, SOFFIT - CEILING, EDGE - 0.05, r1, SOFFIT, DARK)
        ys = sorted(stations(*sorted((start, end))), key=lambda y: -sign * y)
        top = [(y, deck(y) - SLAB) for y in ys if deck(y) - SLAB > 0.02]
        kit.prism([(start, 0.0), (end, 0.0)] + top, -EDGE, EDGE, PAVING, axis="x")
        lower(r0, r1)


def lower(y0, y1):
    kit.box(-LOWER_EDGE, y0, 0.0, LOWER_EDGE, y1, LOW, PAVING)
    kit.box(-FRONT, y0, LOW, FRONT, y1, FASCIA, GLASS)
    kit.box(-FRONT, y0, FASCIA, FRONT, y1, SOFFIT - CEILING, DARK)
    count = max(1, round((y1 - y0) / BAY))
    for side in (-1, 1):
        a, b = sorted((side * (FRONT - 0.2), side * (FRONT + 0.35)))
        for i in range(count + 1):
            y = y0 + (y1 - y0) * i / count
            kit.box(a, max(y0, y - 0.3), LOW, b, min(y1, y + 0.3), FASCIA, PANEL)
        rail(side * (LOWER_EDGE - 0.1), y0 + 0.3, y1 - 0.3, LOW, LOW_RAIL_TOP, CLAD)
        a, b = sorted((side * (EDGE - 0.4), side * (EDGE + 0.08)))
        kit.box(a, y0 + 2.0, SIGNS[0], b, y1 - 2.0, SIGNS[1], SIGN)


# A railing on x from y0 to y1, `height` tall over z0, or over the deck's profile with follow.
def rail(x, y0, y1, z0, height, colour, follow=False):
    x0, x1 = x - 0.08, x + 0.08
    if follow:
        band(y0, y1, height - 0.18, height, x0 - 0.04, x1 + 0.04, colour)
        band(y0, y1, 0.15, 0.3, x0, x1, colour)
    else:
        kit.box(x0 - 0.04, y0, z0 + height - 0.18, x1 + 0.04, y1, z0 + height, colour)
        kit.box(x0, y0, z0 + 0.15, x1, y1, z0 + 0.3, colour)
    count = max(1, round((y1 - y0) / POST_PITCH))
    for i in range(count + 1):
        y = y0 + (y1 - y0) * i / count
        base = deck(y) if follow else z0
        kit.box(x0, y - 0.08, base, x1, y + 0.08, base + height - 0.1, colour)


def surface():
    for sign in (-1, 1):
        x0, x1 = sorted((sign * MEDIAN, sign * KERB))
        band(ENDS[0], ENDS[1], -SLAB, -ASPHALT, x0, x1, ROAD)
        x0, x1 = sorted((sign * KERB, sign * EDGE))
        band(ENDS[0], ENDS[1], -SLAB, 0.0, x0, x1, PAVING)
        x0, x1 = sorted((sign * KERB, sign * (KERB + 0.5)))
        band(ENDS[0], ENDS[1], 0.0, 0.8, x0, x1, PAVING)
        x0, x1 = sorted((sign * MEDIAN, sign * (MEDIAN + 0.4)))
        band(ENDS[0], ENDS[1], -ASPHALT, 0.45, x0, x1, PAVING)
    band(ENDS[0], ENDS[1], -SLAB, -ASPHALT, -MEDIAN, MEDIAN, ROAD)


def towers_along():
    return [tuple(sorted((s * TOWER[0], s * TOWER[1]))) for s in (-1, 1)]


def railings():
    for side in (-1, 1):
        for y0, y1 in kit.spans(ENDS[0] + 0.3, ENDS[1] - 0.3, towers_along()):
            rail(side * (EDGE - 0.12), y0, y1, 0.0, RAIL_TOP, RAIL, follow=True)


def leaves():
    for sign in (-1, 1):
        y0, y1 = sorted((sign * 0.15, sign * OPEN))
        kit.box(-EDGE, y0, LEAF_SOFFIT, EDGE, y1, DECK - SLAB, RAIL)
        kit.box(-EDGE + 0.6, y0, LEAF_SOFFIT - CEILING, EDGE - 0.6, y1, LEAF_SOFFIT, DARK)


def piers():
    for sign in (-1, 1):
        y0, y1 = sorted((sign * OPEN, sign * PIER))
        kit.box(-EDGE, y0, 0.0, EDGE, y1, SOFFIT, CLAD)
        for side in (-1, 1):
            platform(side, sign)
            tower(side, sign)


def platform(side, sign):
    mid, half = sign * (TOWER[0] + TOWER[1]) / 2, (TOWER[1] - TOWER[0]) / 2
    reach = PLATFORM - NOSE

    def outline(inset, start, steps):
        out = [(side * start, mid - half + inset), (side * reach, mid - half + inset)]
        out += [(side * (reach + (NOSE - inset) * math.sin(math.pi * i / steps)), mid - (half - inset) * math.cos(math.pi * i / steps)) for i in range(1, steps)]
        return out + [(side * reach, mid + half - inset), (side * start, mid + half - inset)]

    kit.prism(outline(0.0, EDGE - 0.5, 12), 0.0, PLATFORM_Z, PAVING)
    a, b = sorted((side * EDGE, side * TOWER_X[1]))
    kit.box(a, mid - half + 1.0, PLATFORM_Z, b, mid + half - 1.0, DECK, CLAD)
    path = outline(0.3, TOWER_X[1] + 0.3, 8)
    for p, q in zip(path, path[1:]):
        kit.bar((*p, PLATFORM_Z + LOW_RAIL_TOP), (*q, PLATFORM_Z + LOW_RAIL_TOP), 0.09, CLAD, sides=4)
        count = max(1, round(math.dist(p, q) / POST_PITCH))
        for i in range(count + 1):
            x, y = p[0] + i / count * (q[0] - p[0]), p[1] + i / count * (q[1] - p[1])
            kit.box(x - 0.07, y - 0.07, PLATFORM_Z, x + 0.07, y + 0.07, PLATFORM_Z + LOW_RAIL_TOP, CLAD)


# A tower's cross-section (x, z) with the footway's round arch through it, and its sides' colours.
def section(outer, steps=12):
    a0, a1 = ARCH
    r, c = (a1 - a0) / 2, (a0 + a1) / 2
    curve = [(c - r * math.cos(math.pi * i / steps), DECK + SPRING + r * math.sin(math.pi * i / steps)) for i in range(steps + 1)]
    points = [(TOWER_X[0], DECK), (a0, DECK)] + curve + [(a1, DECK), (outer, DECK), (outer, TOWER_TOP), (TOWER_X[0], TOWER_TOP)]
    edges = [PANEL] + [DARK] * (len(curve) + 1) + [PANEL] * 4
    if outer < TOWER_X[1]:
        edges[-3] = DARK
    return points, edges


def tower(side, sign):
    y0, y1 = sorted((sign * TOWER[0], sign * TOWER[1]))
    mid = (y0 + y1) / 2
    pieces = [(y0, mid - SLOT / 2, TOWER_X[1]), (mid - SLOT / 2, mid + SLOT / 2, TOWER_X[1] - SLOT_DEPTH), (mid + SLOT / 2, y1, TOWER_X[1])]
    for a, b, outer in pieces:
        points, edges = section(outer)
        kit.prism([(side * x, z) for x, z in points], a, b, PANEL, axis="y", edges=edges)
    for z in (DECK + SPRING + 4.0, TOWER_TOP - 4.0):
        for x in (TOWER_X[0] - 0.2, TOWER_X[1]):
            a, b = sorted((side * x, side * (x + 0.2)))
            kit.box(a, y0, z, b, y1, z + 0.3, PANEL)
    a, b = sorted((side * (TOWER_X[0] - 0.3), side * (TOWER_X[1] + 0.3)))
    kit.box(a, y0 - 0.3, TOWER_TOP, b, y1 + 0.3, TOWER_TOP + 0.6, PANEL)
    a, b = sorted((side * (TOWER_X[0] + 2.5), side * (TOWER_X[0] + 6.5)))
    kit.box(a, mid - 2.5, TOWER_TOP + 0.6, b, mid + 2.5, TOWER_TOP + 2.4, PANEL)


def lamp(y):
    z = deck(y)
    kit.box(-0.35, y - 0.35, z - ASPHALT, 0.35, y + 0.35, z + 0.8, RAIL)
    kit.cylinder(0.2, z + 0.8, z + LAMP_H, RAIL, y=y, segments=8, top=0.13)
    for d in (-1, 1):
        kit.bar((0.0, y, z + LAMP_H - 0.3), (d * ARM, y, z + LAMP_H - 0.1), 0.1, RAIL, sides=4)
        kit.box(d * ARM - 0.45, y - 0.25, z + LAMP_H - 0.35, d * ARM + 0.45, y + 0.25, z + LAMP_H - 0.05, RAIL)


def lamps():
    n = math.floor((ENDS[1] - ENDS[0] - 20.0) / LAMP_PITCH)
    start = (ENDS[0] + ENDS[1]) / 2 - n * LAMP_PITCH / 2
    for i in range(n + 1):
        y = start + i * LAMP_PITCH
        if abs(y) > 2.0:
            lamp(y)


approaches()
leaves()
piers()
surface()
railings()
lamps()

kit.finish("galata_bridge")
