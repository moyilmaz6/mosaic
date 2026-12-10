import math

import kit

IRON, IRON_SHADE, STONE, STONE_SHADE, ROAD, DARK, LAMP = (
    "steel", "lead", "travertine", "travertine_shade", "concrete", "anthracite", "gilt",
)
WALK, RAIL = IRON, DARK

SHIFT, SLIDE, TWIST = 0.7, -2.0, 1.6

SPAN, PIER = 39.2, 5.5
BANK = 1.5 * SPAN + PIER
ENDS = (-78.8, 86.2)
SPANS = [(-BANK, -BANK + SPAN), (-SPAN / 2, SPAN / 2), (BANK - SPAN, BANK)]
PIERS = [(-SPAN / 2 - PIER, -SPAN / 2), (SPAN / 2, SPAN / 2 + PIER)]

SPRING, RIB, SLAB = 0.5, 0.8, 0.7
DECK_BANK, CAMBER, END_Z = 4.6, 1.4, 0.3

EDGE = 8.1
CARRIAGE = 5.5
RIBS = [(7.2, 7.8), (2.1, 2.7), (-2.7, -2.1), (-7.8, -7.2)]
BAND, GAP, LEAST = 0.55, 0.22, 0.55
BACKING = 6.0

NOSE, NOSE_TOP, NOSE_CAP = PIER / 2, 2.0, 3.4
PEDESTAL = 1.3
RAIL_TOP, POST_PITCH = 1.1, 1.0
POLE = 4.6


def deck(y):
    if abs(y) <= BANK:
        return DECK_BANK + CAMBER * (1 - (y / BANK) ** 2)
    end = ENDS[0] if y < 0 else ENDS[1]
    return END_Z + (DECK_BANK - END_Z) * (y - end) / (math.copysign(BANK, y) - end)


def stations(y0, y1, step=2.0):
    n = max(1, math.ceil((y1 - y0) / step))
    ys = {y0 + (y1 - y0) * i / n for i in range(n + 1)}
    ys |= {s * BANK for s in (-1, 1) if y0 < s * BANK < y1}
    return sorted(ys)


def band(y0, y1, lo, hi, x0, x1, colour):
    ys = stations(y0, y1)
    kit.prism([(y, deck(y) + lo) for y in ys] + [(y, deck(y) + hi) for y in ys[::-1]], x0, x1, colour, axis="x")


def rise(a0, a1):
    return deck((a0 + a1) / 2) - SLAB - RIB - SPRING


def soffit(a0, a1, steps=24):
    return kit.segmental(a0, a1, SPRING, rise(a0, a1), steps)


def extrados(a0, a1, y):
    r = rise(a0, a1)
    half = (a1 - a0) / 2
    radius = (half * half + r * r) / (2 * r)
    return SPRING + RIB + r - radius + math.sqrt(radius * radius - (y - (a0 + a1) / 2) ** 2)


# A ring standing across x0..x1, centred (y, z) in the bridge's elevation: outer radius r, `width` from rim to hole.
def ring(y, z, r, width, x0, x1, colour, segments=16):
    inner = r - width
    angles = [2 * math.pi * k / segments for k in range(segments + 1)]
    with kit.welded():
        for t0, t1 in zip(angles, angles[1:]):
            c0, s0, c1, s1 = math.cos(t0), math.sin(t0), math.cos(t1), math.sin(t1)
            out = ((y + r * c0, z + r * s0), (y + r * c1, z + r * s1))
            hole = ((y + inner * c0, z + inner * s0), (y + inner * c1, z + inner * s1))
            mid = ((c0 + c1) / 2, (s0 + s1) / 2)
            kit.face([(x0, *out[0]), (x1, *out[0]), (x1, *out[1]), (x0, *out[1])], (0.0, *mid), colour, smooth=True)
            kit.face([(x0, *hole[0]), (x1, *hole[0]), (x1, *hole[1]), (x0, *hole[1])], (0.0, -mid[0], -mid[1]), colour, smooth=True)
            for x, toward in ((x0, -1.0), (x1, 1.0)):
                kit.face([(x, *out[0]), (x, *out[1]), (x, *hole[1]), (x, *hole[0])], (toward, 0.0, 0.0), colour)


def spandrel_rings(a0, a1):
    mid = (a0 + a1) / 2
    for sign, start in ((1, a0), (-1, a1)):
        s = start
        while True:
            d = 1.0
            for _ in range(8):
                c = s + sign * d / 2
                d = deck(c) - SLAB - extrados(a0, a1, c)
            if d < LEAST or sign * (c - mid) > 0:
                break
            yield c, extrados(a0, a1, c) + d / 2, d / 2
            s += sign * (d + GAP)


def arches():
    for a0, a1 in SPANS:
        arc = soffit(a0, a1)
        top = [(y, z + RIB) for y, z in arc[::-1]]
        rings = list(spandrel_rings(a0, a1))
        for x0, x1 in RIBS:
            outer = abs(x0) > 5.0
            kit.prism(arc + top, x0, x1, IRON if outer else IRON_SHADE, axis="x", smooth=True)
            if outer:
                for y, z, r in rings:
                    ring(y, z, r, min(BAND, 0.42 * r), x0 + 0.05, x1 - 0.05, IRON)
        ys = stations(a0, a1, 1.0)
        back = [(y, extrados(a0, a1, y) - 0.1) for y in ys] + [(y, deck(y) - SLAB + 0.05) for y in ys[::-1]]
        for sign in (-1, 1):
            kit.prism(back, sign * (BACKING - 0.2), sign * (BACKING + 0.2), DARK, axis="x")


def nose_plan(sign, steps=10):
    return [(sign * EDGE + sign * NOSE * math.sin(math.pi * i / steps), -NOSE * math.cos(math.pi * i / steps)) for i in range(steps + 1)]


def pier(y0, y1):
    mid = (y0 + y1) / 2
    plan = [(x, mid + y) for x, y in nose_plan(1)] + [(x, mid - y) for x, y in nose_plan(-1)]
    kit.prism(kit.offset(plan, 0.45), 0.0, 0.6, STONE_SHADE)
    kit.prism(plan, 0.0, NOSE_TOP, STONE)
    for sign in (-1, 1):
        kit.lathe([(NOSE, NOSE_TOP), (0.0, NOSE_CAP)], STONE, x=sign * EDGE, y=mid, segments=24)
    kit.box(-EDGE, y0, 0.0, EDGE, y1, deck(mid) - SLAB + 0.05, STONE)
    kit.box(-EDGE + 0.4, y0 - 0.25, deck(mid) - SLAB - 0.45, EDGE - 0.4, y1 + 0.25, deck(mid) - SLAB + 0.05, STONE)
    for sign in (-1, 1):
        x0, x1 = sorted((sign * (EDGE - 0.2), sign * (EDGE + 0.55)))
        kit.box(x0, mid - 1.6, NOSE_CAP - 0.6, x1, mid + 1.6, deck(mid) + PEDESTAL, STONE)
        kit.box(x0 - 0.12, mid - 1.75, deck(mid) + PEDESTAL, x1 + 0.12, mid + 1.75, deck(mid) + PEDESTAL + 0.25, STONE)


def abutment(sign):
    face, end = sign * BANK, ENDS[0] if sign < 0 else ENDS[1]
    ys = stations(*sorted((face, end)))
    kit.prism([(face, 0.0), (end, 0.0)] + [(y, deck(y) - 0.05) for y in sorted(ys, key=lambda y: -sign * y)], -EDGE - 0.3, EDGE + 0.3, STONE, axis="x")
    for side in (-1, 1):
        x0, x1 = sorted((side * (EDGE - 0.2), side * (EDGE + 0.55)))
        y0, y1 = sorted((face, face + sign * 3.2))
        kit.box(x0, y0, 0.0, x1, y1, deck(face) + PEDESTAL, STONE)
        kit.box(x0 - 0.12, y0 - 0.15, deck(face) + PEDESTAL, x1 + 0.12, y1 + 0.15, deck(face) + PEDESTAL + 0.25, STONE)


def slab():
    band(-BANK, BANK, -SLAB, 0.0, -EDGE, EDGE, IRON)
    band(-BANK, BANK, -SLAB - 0.12, -SLAB + 0.25, EDGE - 0.15, EDGE + 0.12, IRON)
    band(-BANK, BANK, -SLAB - 0.12, -SLAB + 0.25, -EDGE - 0.12, -EDGE + 0.15, IRON)


def surface():
    band(ENDS[0], ENDS[1], -0.05, 0.06, -CARRIAGE, CARRIAGE, ROAD)
    for sign in (-1, 1):
        x0, x1 = sorted((sign * CARRIAGE, sign * EDGE))
        band(ENDS[0], ENDS[1], -0.05, 0.2, x0, x1, WALK)


def pedestals():
    return [((p0 + p1) / 2 - 1.75, (p0 + p1) / 2 + 1.75) for p0, p1 in PIERS] + [(-BANK - 3.35, -BANK + 0.15), (BANK - 0.15, BANK + 3.35)]


def railing(sign):
    x0, x1 = sorted((sign * (EDGE - 0.22), sign * (EDGE - 0.02)))
    for y0, y1 in kit.spans(ENDS[0] + 0.3, ENDS[1] - 0.3, pedestals()):
        band(y0, y1, RAIL_TOP - 0.16, RAIL_TOP, x0 - 0.03, x1 + 0.03, RAIL)
        band(y0, y1, 0.2, 0.34, x0, x1, RAIL)
        count = max(1, round((y1 - y0) / POST_PITCH))
        for i in range(count + 1):
            y = y0 + (y1 - y0) * i / count
            kit.box(x0, y - 0.07, deck(y) + 0.15, x1, y + 0.07, deck(y) + RAIL_TOP - 0.1, RAIL)


def lamp(x, y, z):
    kit.box(x - 0.3, y - 0.3, z - 0.05, x + 0.3, y + 0.3, z + 0.7, RAIL)
    kit.cylinder(0.16, z + 0.7, z + POLE, RAIL, x=x, y=y, segments=8, top=0.11)
    kit.bar((x, y - 0.8, z + POLE - 0.35), (x, y + 0.8, z + POLE - 0.35), 0.08, RAIL, sides=4)
    for dy, dz in ((-0.8, POLE - 0.35), (0.8, POLE - 0.35), (0.0, POLE + 0.05)):
        kit.lathe([(0.0, z + dz - 0.1), (0.24, z + dz + 0.05), (0.3, z + dz + 0.4), (0.12, z + dz + 0.62), (0.0, z + dz + 0.75)], LAMP, x=x, y=y + dy, segments=8)


def lamps():
    middles = [(a0 + a1) / 2 for a0, a1 in SPANS]
    for sign in (-1, 1):
        for p0, p1 in PIERS:
            y = (p0 + p1) / 2
            lamp(sign * (EDGE + 0.17), y, deck(y) + PEDESTAL + 0.25)
        for y in (-BANK - 1.6, BANK + 1.6):
            lamp(sign * (EDGE + 0.17), y, deck(BANK) + PEDESTAL + 0.25)
        for y in middles:
            lamp(sign * (EDGE - 0.6), y, deck(y) + 0.2)


with kit.frame(x=SHIFT, y=SLIDE, turn=TWIST):
    arches()
    for p0, p1 in PIERS:
        pier(p0, p1)
    for sign in (-1, 1):
        abutment(sign)
        railing(sign)
    slab()
    surface()
    lamps()

kit.finish("triana_bridge")
