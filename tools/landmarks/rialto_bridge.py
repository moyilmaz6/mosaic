import math

import kit

STONE, SHADE, DARK, ROOF, PAVE = "marble", "marble_shade", "anthracite", "lead_pale", "marble_shade"

END = 24.0
EDGE = 11.2
SPAN, RISE = 14.4, 6.4
RADIUS = (SPAN * SPAN + RISE * RISE) / (2 * RISE)
CENTRE = RISE - RADIUS
RING = 1.0

TOP, SUMMIT = 7.9, 3.75
SLOPE, FLIGHT, LAND = 0.25, 21.5, 1.2

INNER, OUTER = 2.95, 8.45
BAY, BAYS = 3.2, 6
ROW_END = SUMMIT + BAY * BAYS
EAVE, EAVE_SLOPE = 12.1, 0.18
CORNICE = 0.35
ROOF_RISE, HIP = 1.6, 1.6

PORTICO = 9.05
PASSAGE, PASSAGE_SPRING = 4.0, 11.3
ENTABLATURE, PEDIMENT = 13.4, 14.2

BREAKS = [SUMMIT, FLIGHT, END]


def deck(y):
    y = abs(y)
    if y <= SUMMIT:
        return TOP
    if y <= FLIGHT:
        return TOP - SLOPE * (y - SUMMIT)
    low = TOP - SLOPE * (FLIGHT - SUMMIT)
    return low + (LAND - low) * (y - FLIGHT) / (END - FLIGHT)


def eave(y):
    return EAVE - EAVE_SLOPE * (abs(y) - SUMMIT)


def stations(y0, y1):
    return sorted({y0, y1, *(s * b for b in BREAKS for s in (-1, 1) if y0 < s * b < y1)})


def band(y0, y1, lo, hi, x0, x1, colour):
    ys = stations(y0, y1)
    kit.prism([(y, deck(y) + lo) for y in ys] + [(y, deck(y) + hi) for y in ys[::-1]], x0, x1, colour, axis="x")


def arc(r, steps=28):
    half = math.sqrt(r * r - CENTRE * CENTRE)
    t = math.asin(half / r)
    return [(r * math.sin(-t + 2 * t * i / steps), CENTRE + r * math.cos(-t + 2 * t * i / steps)) for i in range(steps + 1)]


def body():
    soffit = arc(RADIUS)
    top = [(y, deck(y)) for y in stations(-END, END)[::-1]]
    points = [(-END, 0.0)] + soffit + [(END, 0.0)] + top
    edges = [STONE] + [SHADE] * (len(soffit) - 1) + [STONE, STONE] + [PAVE] * (len(top) - 1) + [STONE]
    kit.prism(points, -EDGE, EDGE, STONE, axis="x", edges=edges)


def face():
    kit.prism(arc(RADIUS + RING) + arc(RADIUS)[::-1], EDGE - 0.1, EDGE + 0.2, STONE, axis="x")
    kit.box(EDGE - 0.1, -0.45, RISE - 0.2, EDGE + 0.35, 0.45, RISE + RING + 0.3, STONE)
    band(-END, END, -0.8, 0.0, EDGE - 0.1, EDGE + 0.35, STONE)
    band(-END, END, 0.0, 0.2, EDGE - 0.25, EDGE + 0.2, STONE)
    band(-END, END, 0.85, 1.05, EDGE - 0.3, EDGE + 0.25, STONE)
    posts = round((2 * END - 0.6) / 0.5)
    for i in range(posts + 1):
        y = -END + 0.3 + i * (2 * END - 0.6) / posts
        kit.box(EDGE - 0.15, y - 0.1, deck(y) + 0.15, EDGE + 0.05, y + 0.1, deck(y) + 0.9, STONE)
    pedestals = [SUMMIT + BAY * k for k in range(0, BAYS + 1, 2)]
    for y in [s * p for p in pedestals for s in (-1, 1)] + [-END + 0.3, END - 0.3]:
        kit.box(EDGE - 0.3, y - 0.28, deck(y) - 0.1, EDGE + 0.25, y + 0.28, deck(y) + 1.15, STONE)


def bay_centres():
    return [SUMMIT + BAY * (k + 0.5) for k in range(BAYS)]


def bay(y):
    crown = eave(y) - 0.95
    return 2.45, deck(y) - 0.1, crown - 1.225, crown


def bay_outline(y, u):
    width, sill, spring, crown = bay(y)
    return kit.opening(width, sill, spring, crown, u=u, steps=6)


def row_faces():
    yield (OUTER, ROW_END), (OUTER, SUMMIT), [(y, ROW_END - y) for y in bay_centres()]
    yield (INNER, SUMMIT), (INNER, ROW_END), [(y, y - SUMMIT) for y in bay_centres()]
    yield (INNER, ROW_END), (OUTER, ROW_END), [(ROW_END, (OUTER - INNER) / 2)]


def quarters():
    for mirror in (False, True):
        for turn in (0.0, 180.0):
            yield kit.frame(turn=turn, mirror=mirror)


def rows():
    for quarter in quarters():
        with quarter:
            ys = stations(SUMMIT, ROW_END)
            kit.prism(
                [(y, deck(y) - 0.4) for y in ys] + [(ROW_END, eave(ROW_END)), (SUMMIT, eave(SUMMIT))],
                INNER, OUTER, STONE, axis="x",
            )


def shop_cuts():
    for quarter in quarters():
        with quarter:
            for a, b, bays in row_faces():
                with kit.side(a, b):
                    for y, u in bays:
                        kit.hole(bay_outline(y, u), 0.6, SHADE, DARK)


def shop_dress():
    for a, b, bays in row_faces():
        with kit.side(a, b):
            for y, u in bays:
                width, _, spring, _ = bay(y)
                kit.surround(bay_outline(y, u), 0.3, 0.12, STONE)
                kit.box(u - width / 2, -0.6, spring - 0.3, u + width / 2, -0.35, spring, STONE)
    end = ROW_END + CORNICE
    for x0, x1, y0, y1 in ((OUTER, OUTER + CORNICE, SUMMIT, end), (INNER - CORNICE, INNER, SUMMIT, end), (INNER - CORNICE, OUTER + CORNICE, ROW_END, end)):
        kit.prism([(y0, eave(y0) - 0.45), (y1, eave(y1) - 0.45), (y1, eave(y1)), (y0, eave(y0))], x0, x1, STONE, axis="x")


def roof():
    x0, x1, steps = INNER - CORNICE, OUTER + CORNICE, 10
    section = [(x0 + (x1 - x0) * i / steps, ROOF_RISE * (1 - (2 * i / steps - 1) ** 2)) for i in range(steps + 1)]
    end = ROW_END + CORNICE
    y0, y1 = SUMMIT, end - HIP

    def at(x, h, y):
        return (x, y, eave(y) + h)

    with kit.welded():
        for (xa, ha), (xb, hb) in zip(section, section[1:]):
            kit.face([at(xa, ha, y0), at(xb, hb, y0), at(xb, hb, y1), at(xa, ha, y1)], ((xa + xb) / 2 - (x0 + x1) / 2, 0.0, 1.0), ROOF, smooth=True)
            kit.face([at(xa, ha, y1), at(xb, hb, y1), at(xb, 0.0, end), at(xa, 0.0, end)], ((xa + xb) / 2 - (x0 + x1) / 2, 1.0, 1.0), ROOF, smooth=True)
    kit.face([at(x, h, y0) for x, h in section], (0.0, -1.0, 0.0), ROOF)
    kit.face([at(x0, 0.0, y0), at(x1, 0.0, y0), at(x1, 0.0, end), at(x0, 0.0, end)], (0.0, 0.0, -1.0), ROOF)


def porticoes():
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            kit.box(INNER, -SUMMIT, TOP - 0.4, PORTICO, SUMMIT, ENTABLATURE, STONE)


def passages():
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            outline = kit.opening(PASSAGE, TOP - 1.0, PASSAGE_SPRING, PASSAGE_SPRING + PASSAGE / 2, steps=8)
            kit.prism(outline, INNER - 1.0, PORTICO + 1.0, SHADE, axis="x")


def portico_dress():
    passage = kit.opening(PASSAGE, TOP - 1.0, PASSAGE_SPRING, PASSAGE_SPRING + PASSAGE / 2, steps=8)
    for a, b in (((PORTICO, SUMMIT), (PORTICO, -SUMMIT)), ((INNER, -SUMMIT), (INNER, SUMMIT))):
        with kit.side(a, b) as length:
            mid = length / 2
            kit.surround([(u + mid, z) for u, z in passage], 0.35, 0.15, STONE)
            for s in (-1, 1):
                p0, p1 = sorted((mid + s * (PASSAGE / 2 + 0.55), mid + s * (PASSAGE / 2 + 1.55)))
                kit.box(p0, -0.05, TOP, p1, 0.22, ENTABLATURE - 0.45, STONE)
                kit.box(p0 - 0.1, -0.05, ENTABLATURE - 0.45, p1 + 0.1, 0.3, ENTABLATURE, STONE)
            kit.box(mid - 0.35, -0.05, PASSAGE_SPRING + PASSAGE / 2 - 0.25, mid + 0.35, 0.3, ENTABLATURE + 0.3, STONE)
    kit.box(INNER - 0.25, -SUMMIT - 0.25, ENTABLATURE, PORTICO + 0.25, SUMMIT + 0.25, PEDIMENT, STONE)
    middle = (INNER + PORTICO) / 2
    for turn, y0, y1 in ((90.0, middle, PORTICO + 0.25), (270.0, -middle, -(INNER - 0.25))):
        with kit.frame(turn=turn):
            kit.pediment(-SUMMIT - 0.25, SUMMIT + 0.25, y0, y1, PEDIMENT, 1.25, STONE, ROOF, SHADE, depth=0.5, frame=0.4)


body()
for mirror in (False, True):
    with kit.frame(mirror=mirror):
        face()
kit.carve(rows, shop_cuts)
for quarter in quarters():
    with quarter:
        shop_dress()
        roof()
kit.carve(porticoes, passages)
for mirror in (False, True):
    with kit.frame(mirror=mirror):
        portico_dress()

kit.finish("rialto_bridge")
