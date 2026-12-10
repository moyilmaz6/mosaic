import math

import kit

WALL, CUT, VOID, TERRACE, ROOF, PLASTER, TILE, GROUND = (
    "ochre", "ochre_shade", "void", "travertine", "travertine", "marble", "tile", "brick",
)

PLAN = [
    (67.69, 19.48), (39.99, 49.99), (35.72, 101.9), (-9.95, 83.35), (-61.03, 101.89), (-55.92, 61.17),
    (-55.66, 59.17), (-55.4, 57.16), (-52.72, 34.87), (-67.43, 14.21), (-46.9, -13.45), (-42.0, -102.41),
    (-16.32, -91.51), (6.18, -81.97), (49.62, -95.48), (46.75, -12.04),
]

CORDON = 26.0
ROLL = 0.95
BATTER = 2.0
TOP = 32.0
PARAPET = 1.2
COPING = 1.1
SUNK = 6.0
FLOOR = TOP - SUNK

TRENCH = [
    (8.49, 22.0), (27.5, 22.0), (21.4, 45.8), (20.2, 56.8), (19.8, 59.6), (18.0, 74.9), (15.4, 83.8),
    (6.4, 83.8), (6.09, 70.97), (6.71, 58.95), (6.85, 56.1), (8.25, 28.59),
]
WAY = [(23.2, 27.3, 22.5, -36.5), (23.2, 33.8, -35.5, -42.5), (30.6, 33.8, -41.5, -64.0)]

CHURCH = [(-22.99, 22.36), (8.49, 23.96), (8.25, 28.59), (7.67, 40.0), (-22.99, 39.97)]
BUILDINGS = [
    ([(-22.46, 11.97), (-19.27, -50.56), (2.24, -49.46), (-0.95, 13.07)], 8.5),
    ([(6.25, 13.44), (9.44, -49.09), (22.55, -48.42), (19.36, 14.1)], 7.5),
    ([(-22.99, 39.97), (7.67, 40.0), (6.85, 56.1), (6.77, 57.52), (6.71, 58.95), (6.09, 70.97), (-25.35, 69.37),
      (-24.74, 57.4), (-27.53, 57.25), (-27.26, 51.9), (-23.6, 52.08), (-22.99, 39.97)][:-1], 8.0),
    ([(-34.79, 89.05), (-22.62, 85.14), (-24.81, 78.33), (-30.97, 80.31), (-36.99, 82.24)], 4.5),
]
SKEW = -2.92


def ring(inset):
    return kit.offset(PLAN, -inset)


def inset(z):
    return BATTER * min(z, CORDON) / CORDON


def centre(points):
    return (sum(p[0] for p in points) / len(points), sum(p[1] for p in points) / len(points))


# Faces of the ring `points` (counter-clockwise), each as (a, b) walked with the outside on the left.
def faces(points):
    return [(points[(i + 1) % len(points)], points[i]) for i in range(len(points))]


def reflex(points, i):
    a, b, c = points[i - 1], points[i], points[(i + 1) % len(points)]
    return (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]) < 0


def body():
    roll = [
        (CORDON + ROLL + ROLL * math.sin(math.radians(a)), ring(BATTER - ROLL * math.cos(math.radians(a))))
        for a in range(-60, 91, 30)
    ]
    rows = (
        [(0.0, [centre(PLAN)] * len(PLAN)), (0.0, ring(0.0)), (CORDON, ring(BATTER))]
        + roll
        + [
            (TOP + PARAPET, ring(BATTER), TERRACE),
            (TOP + PARAPET, ring(BATTER + COPING)),
            (TOP, ring(BATTER + COPING)),
        ]
    )
    kit.loft(rows, WALL, cap=GROUND)


def floor(y):
    return FLOOR + (SUNK - 0.4) * (22.0 - min(y, 22.0)) / 86.0


def port(a, b, u, sill, spring, crown, width, depth):
    with kit.side(a, b):
        kit.hole(kit.opening(width, sill, spring, crown, u=u), depth, CUT, VOID)


def cuts():
    kit.prism(TRENCH, FLOOR, TOP + 3.0, CUT, base=ROOF)
    for x0, x1, y0, y1 in WAY:
        section = [(y0, floor(y0)), (y1, floor(y1)), (y1, TOP + 3.0), (y0, TOP + 3.0)]
        kit.prism(section, x0, x1, CUT, axis="x", edges=[ROOF, CUT, CUT, CUT])

    band = CORDON + 2 * ROLL
    upper = ring(BATTER)
    for i, (a, b) in enumerate(faces(upper)):
        length = math.dist(a, b)
        if length < 12.0:
            continue
        if reflex(upper, (i + 1) % len(upper)):
            port(a, b, 4.0, band + 1.0, band + 2.4, band + 3.1, 1.4, 1.5)
        if reflex(upper, i):
            port(a, b, length - 4.0, band + 1.0, band + 2.4, band + 3.1, 1.4, 1.5)

    a, b = upper[8], upper[4]
    for k in range(7):
        port(a, b, 30.0 + 5.2 * k, band + 0.9, band + 2.6, band + 3.6, 2.0, 1.2)
    for u in (6.0, 13.0):
        port(a, b, u, band + 1.2, band + 2.8, band + 2.8, 1.4, 1.2)

    mid = ring(inset(14.0))
    a, b = mid[8], mid[4]
    for u in (8.0, 36.0, 47.0):
        port(a, b, u, 13.0, 14.6, 14.6, 1.2, 1.2)

    base = ring(0.0)
    with kit.side(base[8], base[4]):
        kit.hole(kit.opening(3.8, 0.0, 5.4, 7.3, u=GATE), 3.0, CUT, VOID)


# Inside a side frame: a door's frame `band` wide up its jambs and round its arch, from y = back out to proud; nothing under the sill.
def jambs(width, sill, spring, crown, u, band, back, proud, colour):
    inner = kit.opening(width, sill, spring, crown, u=u)
    outer = kit.opening(width + 2 * band, sill, spring, crown + band, u=u)
    kit.prism(outer[:1] + outer[2:][::-1] + outer[1:2] + inner[1:2] + inner[2:] + inner[:1], back, proud, colour, axis="y")


def gate():
    base = ring(0.0)
    with kit.side(base[8], base[4]):
        jambs(3.8, 0.0, 5.4, 7.3, GATE, 0.6, -0.7, 0.35, TERRACE)
        kit.box(GATE - 2.0, -1.2, 9.0, GATE + 2.0, 0.25, 12.8, TERRACE)


def trench_bridge():
    hole = kit.opening(12.0, FLOOR, TOP - 3.2, TOP - 1.0, u=13.4)
    section = [(6.0, FLOOR), (7.4, FLOOR)] + hole[2:][::-1] + [(19.4, FLOOR), (20.8, FLOOR), (20.8, TOP), (6.0, TOP)]
    edges = [WALL] * len(section)
    edges[-2] = GROUND
    kit.prism(section, 56.1, 59.6, WALL, axis="y", edges=edges)
    for y0, y1 in ((56.1, 56.6), (59.1, 59.6)):
        kit.box(7.0, y0, TOP, 19.8, y1, TOP + 1.0, WALL, top=TERRACE)


def windows(points, height):
    storeys = [(TOP, TOP + 4.0, TOP + 1.1, TOP + 3.0)]
    if height > 6.0:
        storeys.append((TOP + 4.0, TOP + height - 0.7, TOP + 5.0, TOP + height - 1.4))
    for a, b in faces(kit.offset(points, 0.0)):
        length = math.dist(a, b)
        count = round(length / 4.6)
        if count < 1:
            continue
        with kit.side(a, b):
            line = kit.Line((0.0, 0.12), (length, 0.12))
            for z0, z1, sill, head in storeys:
                kit.openings(line, count, z0, z1, 1.2, sill, head, PLASTER, VOID, depth=0.35, back=0.3)


def buildings():
    for points, height in BUILDINGS:
        kit.prism(points, TOP, TOP + height, PLASTER, cap=ROOF)
        if height > 5.0:
            windows(points, height)
        kit.wall(kit.Loop(points), TOP + height - 0.35, TOP + height + 0.25, 0.6, TERRACE, offset=0.25)


def church():
    t = math.radians(SKEW)
    local = [(x * math.cos(t) - y * math.sin(t), x * math.sin(t) + y * math.cos(t)) for x, y in CHURCH]
    x0, x1 = min(p[0] for p in local), max(p[0] for p in local)
    y0, y1 = min(p[1] for p in local), max(p[1] for p in local)
    eave = TOP + 10.5
    kit.prism(CHURCH, TOP, eave, PLASTER)
    with kit.side(CHURCH[0], CHURCH[-1]) as length:
        jambs(2.6, TOP, TOP + 4.0, TOP + 5.3, length / 2, 0.4, -0.05, 0.25, TERRACE)
        kit.openings(kit.Line((length / 2 - 1.8, 0.1), (length / 2 + 1.8, 0.1)), 1, TOP, TOP + 5.6, 2.6, TOP, TOP + 5.3, PLASTER, VOID, depth=0.8, back=0.2, arch=True)
        rose = kit.trace(kit.Polygon(1.0, 16, x=length / 2, y=TOP + 8.0))
        kit.surround(rose, 0.35, 0.25, TERRACE)
        kit.prism(rose, -0.05, 0.12, VOID, axis="y")
    yc = (y0 + y1) / 2
    with kit.frame(turn=SKEW):
        kit.prism([(y0 - 0.5, eave), (y1 + 0.5, eave), (yc, eave + 4.2)], x0 - 0.4, x1 + 0.4, PLASTER, axis="x", edges=[PLASTER, TILE, TILE])
        bx = x0 + 1.2
        kit.box(bx - 0.6, yc - 2.0, eave, bx + 0.6, yc + 2.0, eave + 7.2, PLASTER)
        kit.prism([(yc - 2.3, eave + 7.2), (yc + 2.3, eave + 7.2), (yc, eave + 8.2)], bx - 0.7, bx + 0.7, TERRACE, axis="x")
        with kit.side((bx - 0.6, yc - 2.0), (bx - 0.6, yc + 2.0)):
            kit.openings(kit.Line((0.6, 0.05), (3.4, 0.05)), 1, eave + 4.4, eave + 7.0, 1.6, eave + 4.6, eave + 6.7, PLASTER, VOID, depth=0.6, back=0.6, arch=True)


GATE = math.dist(PLAN[8], (-55.66, 59.17))

kit.carve(body, cuts)
gate()
trench_bridge()
buildings()
church()

kit.finish("castel_sant_elmo")
