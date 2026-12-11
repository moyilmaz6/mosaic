import math

import kit

WALL, SHADE, TRIM, TRIM_SHADE, GLASS, ROOF, STONE = "stucco_pale", "stucco_pale_shade", "marble", "marble_shade", "glass", "lead", "concrete"

PLINTH, STRING, CORNICE, TOP = 0.8, 5.6, 10.3, 11.3
GROUND, UPPER = (1.5, 1.4, 4.4), (1.4, 6.8, 9.4)
DOOR = (1.8, 0.3, 4.4)
PITCH = 3.6

BAY_X, BAY_Y, BAY_A, BAY_B, BAY_FACETS = 11.8, -6.9, 5.7, 6.9, 11


def bay_arc():
    return [(BAY_X + BAY_A * math.cos(math.pi * i / BAY_FACETS), BAY_Y + BAY_B * math.sin(math.pi * i / BAY_FACETS)) for i in range(BAY_FACETS + 1)]


MAIN = [
    (-3.1, -6.9), (-3.1, -15.1), (1.5, -15.1), (1.5, -40.4), (26.2, -40.4), (26.2, -31.0), (27.3, -31.0),
    (27.3, -16.9), (26.2, -16.9), (26.2, -6.9),
] + bay_arc()
WING = [(-4.9, -23.0), (1.5, -23.0), (1.5, -36.2), (-4.9, -36.2)]
WING_TOP = 6.0

WEST_COLUMNS = (-14.6, -12.2, -9.8, -7.4)
EAST_PILASTERS = (-30.5, -26.13, -21.77, -17.4)

GALLERY_COLUMNS = [
    (0.5, -48.8), (5.4, -48.8), (10.3, -48.8), (15.3, -48.8), (20.2, -48.8), (25.2, -48.8), (25.2, -41.6),
    (-2.8, -47.4), (-4.0, -43.9), (-4.0, -40.6), (-4.0, -37.1),
    (-9.1, -35.2), (-9.1, -32.9), (-9.1, -29.7), (-9.1, -27.4),
]
GALLERY_FLOOR, GALLERY_BEAM, GALLERY_CORNICE, GALLERY_TERRACE = 0.3, 5.0, 6.0, 6.4
CORNER_X, CORNER_Y, CORNER_R = 0.0, -44.8, 5.0


def corner(steps=8):
    return [(CORNER_X - CORNER_R * math.cos(0.5 * math.pi * i / steps), CORNER_Y - CORNER_R * math.sin(0.5 * math.pi * i / steps)) for i in range(steps + 1)]


SOUTH_GALLERY = [(26.2, -40.4), (1.5, -40.4), (1.5, -36.2), (-5.0, -36.2)] + corner() + [(26.2, -49.9)]
WEST_GALLERY = [(-5.0, -36.2), (-10.3, -36.2), (-10.3, -26.3), (-4.9, -26.3)]
GALLERY_EDGE = (
    [(26.2, -40.4), (26.2, -49.9)] + corner()[::-1] + [(-5.0, -36.2), (-10.3, -36.2), (-10.3, -26.3), (-4.9, -26.3), (-4.9, -23.0), (1.5, -23.0)]
)

SKYLIGHT = (10.2, -30.3, 16.7, -20.4)

CENTRE = (-17.95, 26.85)
INNER, OUTER = 10.7, 15.3
ANGLES = [5.4 + 10.8 * k for k in range(5)]
PODIUM, PODIUM_IN, PODIUM_OUT, PODIUM_END = 1.5, 9.4, 16.3, 53.7
COLUMN_R = 0.56
ARCHITRAVE, FRIEZE, CORNICE_TOP, RIDGE = 9.0, 9.6, 10.55, 11.55
ENTABLATURE_END, CORNICE_END = 52.8, 53.6


def outside(points):
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))
    pts = list(points) if area < 0 else list(points)[::-1]
    return list(zip(pts, pts[1:] + pts[:1]))


def loop_line(points, start):
    edges = outside(points)
    a, b = edges[start]
    mid = ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)
    pts = [a for a, _ in edges[start + 1 :] + edges[: start + 1]]
    return [mid] + pts + [mid]


def bay_us(length, pitch=PITCH, margin=1.2):
    n = max(0, round((length - margin) / pitch))
    return [length * (k + 0.5) / n for k in range(n)]


def under_gallery(p):
    return p[1] < -40.0 or (p[0] < -4.5 and p[1] < -26.4) or (p[1] < -36.0 and p[0] < 1.6)


def along(a, b, u):
    t = u / math.dist(a, b)
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)


def is_bay(a, b):
    return a[1] > BAY_Y + 0.01 or b[1] > BAY_Y + 0.01


# The window centres along the face a to b of the main block, each with whether it has a ground-floor opening: between the engaged columns and pilasters, under the gallery between its columns, none behind the wing.
def main_us(a, b):
    length = math.dist(a, b)
    if is_bay(a, b):
        return []
    if abs(a[0] + 3.1) < 0.01 and abs(b[0] + 3.1) < 0.01:
        us = [abs((p + q) / 2 - a[1]) for p, q in zip(WEST_COLUMNS, WEST_COLUMNS[1:])]
    elif abs(a[0] - 27.3) < 0.01 and abs(b[0] - 27.3) < 0.01:
        us = [abs((p + q) / 2 - a[1]) for p, q in zip(EAST_PILASTERS, EAST_PILASTERS[1:])]
    elif abs(a[1] + 40.4) < 0.01 and abs(b[1] + 40.4) < 0.01:
        us = [abs((p + q) / 2 - a[0]) for (p, _), (q, _) in zip(GALLERY_COLUMNS[:5], GALLERY_COLUMNS[1:6])]
    else:
        us = bay_us(length)
    return [(u, not (abs(a[0] - 1.5) < 0.01 and abs(b[0] - 1.5) < 0.01 and along(a, b, u)[1] < -22.5)) for u in us]


def ground_outline(p, u):
    if under_gallery(p):
        w, sill, head = DOOR
        return kit.opening(w, sill, head - w / 2, head, u=u)
    w, sill, head = GROUND
    return kit.opening(w, sill, head, head, u=u)


def upper_outline(u):
    w, sill, head = UPPER
    return kit.opening(w, sill, head, head, u=u)


def bay_facets():
    edges = [(a, b) for a, b in outside(MAIN) if is_bay(a, b)]
    return [e for i, e in enumerate(sorted(edges, key=lambda e: e[0][0])) if i % 2 == 1]


def main_body():
    kit.prism(MAIN, 0.0, TOP, WALL, cap=ROOF)


def main_cuts():
    for a, b in outside(MAIN):
        with kit.side(a, b):
            for u, ground in main_us(a, b):
                if ground:
                    kit.hole(ground_outline(along(a, b, u), u), 0.5, SHADE, GLASS)
                kit.hole(upper_outline(u), 0.45, SHADE, GLASS)
    for a, b in bay_facets():
        with kit.side(a, b) as length:
            kit.hole(kit.opening(1.1, 1.4, 4.4, 4.4, u=length / 2), 0.45, SHADE, GLASS)
            kit.hole(kit.opening(1.0, 6.8, 9.2, 9.2, u=length / 2), 0.4, SHADE, GLASS)


def wing_body():
    kit.prism(WING, 0.0, GALLERY_TERRACE, WALL, cap=STONE)


def wing_us(a, b):
    if abs(a[0] - 1.5) < 0.01 and abs(b[0] - 1.5) < 0.01:
        return []
    return bay_us(math.dist(a, b))


def wing_cuts():
    for a, b in outside(WING):
        with kit.side(a, b):
            for u in wing_us(a, b):
                kit.hole(ground_outline(along(a, b, u), u), 0.5, SHADE, GLASS)


def window_dress(u, z_head, width, cornice):
    kit.relief(u - width / 2 - 0.3, u + width / 2 + 0.3, z_head + 0.2, z_head + 0.5, 0.3 if cornice else 0.15, TRIM, bottom=True)


def main_dress():
    for a, b in outside(MAIN):
        with kit.side(a, b):
            for u, ground in main_us(a, b):
                p = along(a, b, u)
                if ground:
                    kit.surround(ground_outline(p, u), 0.2, 0.12, TRIM)
                    if not under_gallery(p):
                        window_dress(u, GROUND[2], GROUND[0], False)
                kit.surround(upper_outline(u), 0.2, 0.12, TRIM)
                window_dress(u, UPPER[2], UPPER[0], True)
    for a, b in bay_facets():
        with kit.side(a, b) as length:
            kit.surround(kit.opening(1.0, 6.8, 9.2, 9.2, u=length / 2), 0.15, 0.1, TRIM)
    for y in WEST_COLUMNS:
        kit.column(-3.1, y, PLINTH, CORNICE - PLINTH, 0.5, TRIM, segments=12)
    with kit.side((27.3, -31.0), (27.3, -16.9)) as length:
        for y in EAST_PILASTERS:
            u = y + 31.0
            kit.relief(u - 0.45, u + 0.45, PLINTH, CORNICE - 0.5, 0.25, TRIM)
            kit.relief(u - 0.6, u + 0.6, CORNICE - 0.5, CORNICE, 0.35, TRIM, bottom=True)
    line = loop_line(MAIN, 3)
    for z0, z1, out in ((0.0, PLINTH, 0.15), (STRING, STRING + 0.4, 0.2), (CORNICE, CORNICE + 0.6, 0.3), (CORNICE + 0.6, TOP, 0.6)):
        kit.strip(line, -0.1, out, z0, z1, TRIM)
    balustrade(line, TOP)
    x0, y0, x1, y1 = SKYLIGHT
    kit.box(x0 - 0.3, y0 - 0.3, TOP, x1 + 0.3, y1 + 0.3, TOP + 0.4, TRIM)
    kit.hip(x0, x1, y0, y1, TOP + 0.4, 2.2, GLASS)


def wing_dress():
    line = loop_line(WING, 0)
    for z0, z1, out in ((0.0, PLINTH, 0.15), (WING_TOP - 0.1, GALLERY_TERRACE, 0.3)):
        kit.strip(line, -0.1, out, z0, z1, TRIM)
    for a, b in outside(WING):
        with kit.side(a, b):
            for u in wing_us(a, b):
                p = along(a, b, u)
                kit.surround(ground_outline(p, u), 0.2, 0.12, TRIM)
                if not under_gallery(p):
                    window_dress(u, GROUND[2], GROUND[0], True)


# A balustrade on the open line of plan points (outside on its left) from z: plinth, rail and posts in trim, the balusters a recessed band in shade.
def balustrade(line, z, height=1.0, post=2.6):
    kit.strip(line, -0.45, 0.05, z, z + 0.2, TRIM)
    kit.strip(line, -0.35, -0.12, z + 0.2, z + height - 0.2, TRIM_SHADE)
    kit.strip(line, -0.5, 0.08, z + height - 0.2, z + height, TRIM)
    for a, b in zip(line, line[1:]):
        length = math.dist(a, b)
        if length < 0.6:
            continue
        n = max(1, round(length / post))
        with kit.side(a, b):
            for k in range(n + 1):
                u = length * k / n
                kit.box(u - 0.22, -0.42, z + 0.2, u + 0.22, 0.04, z + height - 0.2, TRIM)


def gallery():
    for plan in (SOUTH_GALLERY, WEST_GALLERY):
        kit.prism(plan, 0.0, GALLERY_FLOOR, STONE)
        kit.prism(plan, GALLERY_BEAM, GALLERY_CORNICE, TRIM)
        kit.prism(kit.offset(plan, 0.3), GALLERY_CORNICE, GALLERY_TERRACE, TRIM, cap=STONE)
    for x, y in GALLERY_COLUMNS:
        kit.column(x, y, GALLERY_FLOOR, GALLERY_BEAM - GALLERY_FLOOR, 0.42, TRIM, segments=12)
    balustrade(GALLERY_EDGE, GALLERY_TERRACE, height=0.9, post=2.5)


def polar(r, a):
    t = math.radians(a)
    return (CENTRE[0] + r * math.sin(t), CENTRE[1] + r * math.cos(t))


def arc(r, a0, a1, step=2.0):
    n = max(2, math.ceil(abs(a1 - a0) / step))
    return [polar(r, a0 + (a1 - a0) * i / n) for i in range(n + 1)]


def sector(r0, r1, a0, a1, step=2.0):
    return arc(r1, a0, a1, step) + arc(r0, a1, a0, step)


def colonnade():
    kit.prism(sector(PODIUM_IN, PODIUM_OUT, -PODIUM_END, PODIUM_END), 0.0, PODIUM, STONE)
    kit.strip(arc(PODIUM_OUT, -PODIUM_END, PODIUM_END), -0.1, 0.15, PODIUM - 0.25, PODIUM, TRIM)
    for s in (-1, 1):
        a0, a1 = sorted((s * 22.0, s * PODIUM_END))
        kit.prism(sector(PODIUM_IN - 0.45, PODIUM_IN, a0, a1), 0.0, PODIUM - 0.5, STONE)
        kit.prism(sector(PODIUM_IN - 0.9, PODIUM_IN - 0.45, a0, a1), 0.0, PODIUM - 1.0, STONE)
    for a in ANGLES:
        for s in (-1, 1):
            for r in (INNER, OUTER):
                x, y = polar(r, s * a)
                with kit.frame(x, y, turn=s * a):
                    kit.column(0.0, 0.0, PODIUM, ARCHITRAVE - PODIUM, COLUMN_R, TRIM, segments=14)
    kit.prism(sector(INNER - 0.7, OUTER + 0.7, -ENTABLATURE_END + 0.2, ENTABLATURE_END - 0.2), ARCHITRAVE, FRIEZE, TRIM)
    kit.prism(sector(INNER - 0.8, OUTER + 0.8, -ENTABLATURE_END, ENTABLATURE_END), FRIEZE, CORNICE_TOP - 0.4, TRIM)
    kit.prism(sector(INNER - 1.25, OUTER + 1.2, -CORNICE_END, CORNICE_END), CORNICE_TOP - 0.4, CORNICE_TOP, TRIM)
    roof()


def roof():
    r0, r1 = INNER - 1.25, OUTER + 1.2
    mid = (r0 + r1) / 2
    eaves = arc(r1, -CORNICE_END, CORNICE_END) + arc(r0, CORNICE_END, -CORNICE_END)
    ridge = arc(mid, -CORNICE_END, CORNICE_END) + arc(mid, CORNICE_END, -CORNICE_END)
    n = len(eaves) // 2
    edges = [None] * (2 * n)
    edges[n - 1] = edges[2 * n - 1] = TRIM
    kit.loft([(CORNICE_TOP, eaves), (RIDGE, ridge)], ROOF, edges=edges, smooth=False)


kit.carve(main_body, main_cuts)
main_dress()
kit.carve(wing_body, wing_cuts)
wing_dress()
gallery()
colonnade()

kit.finish("vorontsov_palace")
