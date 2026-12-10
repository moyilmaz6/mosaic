import math

import kit

STONE, SHADE, GLASS, ROOF, GLAZE = "marble", "marble_shade", "glass", "lead", "glass_light"

# The front faces the look's turn, 308.4, onto the plaza; the frame's origin is under the central tower.
FRONT_FRAME = dict(x=2.537, y=12.32)
PASAJE_TURN = 50.6

STRING, CORNICE, RAIL = (9.6, 10.2), 26.5, 27.7
INNER, COURT, HALL = 23.0, 19.0, 18.5
GROUND = (2.3, 1.0, 6.6, 7.75)
FLOORS = [(10.8, 14.4), (15.8, 19.4), (20.8, 24.2)]
HIP = 3.8

FRONT_Y = 16.4
HEX_R, HEX_X, HEX_Y = 3.9, 27.35, 19.75
HEX = [(HEX_X + HEX_R * math.sin(math.radians(b)), HEX_Y + HEX_R * math.cos(math.radians(b))) for b in range(90, 450, 60)]
APEX, OUTER, BACK = (37.1, 28.4), (43.65, 23.5), (40.0, 16.4)
PAVILION = [HEX[1], HEX[0], HEX[5], APEX, OUTER, BACK]
PAVILION_TOP = 30.0
PAVILION_SPIRES = [(32.4, 16.9), (30.4, 23.9), (37.0, 27.7), (42.7, 22.9), (39.8, 16.9)]

BAY_X, BAY_TOP = 10.0, 32.5
TOWER_Y, TOWER_HALF, CHAMFER = 0.3, 6.0, 1.6
BASE_TOP, SHAFT_TOP = 38.5, 62.0
TURRET, TURRET_R, TURRET_TOP, CROWN_TIP, FLANK_TIP = 4.6, 1.35, 65.8, 70.0, 68.4
BLOCK = (-8.5, -8.2, 8.5, 8.8)

PRADO = ((-72.1, 3.9), (-43.0, 21.8))
ALCALA = ((42.9, 21.7), (75.6, -7.3))
MONTALBAN = ((-16.7, -101.1), (-74.7, -17.4))
DEPTHS = {PRADO: 13.0, ALCALA: 13.0, MONTALBAN: 10.5}
PASSAGE = (22.4, 37.9)
END_FACE = ((76.7, -6.4), (83.0, -12.3))
END_DEPTH, END_TOP = 9.0, 32.5
SW = [(-82.7, -5.9), (-80.0, 1.4), (-73.2, 5.6), (-72.1, 3.9), (-64.0, -8.7), (-74.7, -17.4)]
SW_TOP = 30.0

INTERIOR = [(-40.0, 16.4), (40.0, 16.4), (42.9, 21.7), (75.6, -7.3), (76.7, -6.4), (83.0, -12.3), (82.1, -13.0),
            (86.1, -16.5), (77.8, -23.4), (70.6, -29.3), (67.4, -25.2), (59.5, -31.5), (62.9, -35.7), (-16.7, -101.1),
            (-82.7, -5.9), (-80.0, 1.4), (-73.2, 5.6), (-72.1, 3.9), (-43.0, 21.8)]

HALL_SIDE = [(10.2, -5.6), (24.1, -5.6), (27.8, -2.2), (27.8, 3.0), (24.3, 6.7), (10.2, 6.7)]
HALL_REAR = [(-6.95, -9.85), (-6.95, -17.6), (-2.7, -21.4), (2.7, -21.4), (6.95, -17.6), (6.95, -9.85)]

# In the pasaje frame: +y north along the Pasaje de Alarcon, +x east to the party wall.
GALERIA = [(1.6, -21.8), (5.3, -24.8), (18.6, -23.8), (25.8, -15.3), (25.8, -0.6), (21.8, 2.7), (25.9, 7.8), (32.4, 2.6),
           (32.5, 36.3), (47.8, 36.3), (47.9, -64.2), (0.3, -60.6), (2.7, -32.1), (-3.1, -27.4)]
PASAJE = (32.5, 47.8, -64.0, 36.3)
PATIO = (1.0, 40.15, -60.5, -24.5)
GLAZED_COURT = (-27.8, -7.9, -50.0, -28.6)
SKYLIGHT = (53.5, 61.8, 0.0, 19.7)


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def centres(length, count):
    return [length * (k + 0.5) / count for k in range(count)]


def along(a, b, u):
    d = math.dist(a, b)
    return (a[0] + (b[0] - a[0]) * u / d, a[1] + (b[1] - a[1]) * u / d)


def inward(a, b, depth):
    d = math.dist(a, b)
    return ((b[1] - a[1]) / d * depth, -(b[0] - a[0]) / d * depth)


# The block behind a face from a to b (the outside on its left), `depth` deep.
def block(a, b, depth):
    dx, dy = inward(a, b, depth)
    return [a, b, (b[0] + dx, b[1] + dy), (a[0] + dx, a[1] + dy)]


def octagon(half, chamfer, x=0.0, y=0.0):
    h, c = half, half - chamfer
    return [(x + px, y + py) for px, py in ((c, -h), (-c, -h), (-h, -c), (-h, c), (-c, h), (c, h), (h, c), (h, -c))]


def edges(points):
    return [(points[i], points[(i + 1) % len(points)]) for i in range(len(points))]


def halves():
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            yield


SHAFT = octagon(TOWER_HALF, CHAMFER, 0.0, TOWER_Y)
ALCALA_A, ALCALA_B = along(*ALCALA, PASSAGE[0]), along(*ALCALA, PASSAGE[1])
END = block(*END_FACE, END_DEPTH)


def body():
    kit.prism(INTERIOR, 0.0, INNER, STONE)
    for face, depth in DEPTHS.items():
        kit.prism(block(*face, depth), 0.0, CORNICE, STONE)
    kit.prism(block(ALCALA_A, ALCALA_B, 15.0), 0.0, PAVILION_TOP, STONE)
    kit.prism(END, 0.0, END_TOP, STONE)
    kit.prism(SW, 0.0, SW_TOP, STONE)
    kit.prism(rect(-25.4, 6.8, 25.4, FRONT_Y), 0.0, CORNICE, STONE)
    kit.prism(rect(-BAY_X, 6.8, BAY_X, FRONT_Y), 0.0, BAY_TOP, STONE)
    kit.prism(rect(-5.3, FRONT_Y - 0.5, 5.3, 17.7), 0.0, STRING[1], STONE, cap=STONE)
    kit.prism(rect(*BLOCK), 0.0, BASE_TOP, STONE)
    kit.prism(SHAFT, BASE_TOP - 1.0, SHAFT_TOP, STONE)
    for _ in halves():
        kit.prism(HEX, 0.0, 36.0, STONE)
        kit.prism(PAVILION, 0.0, PAVILION_TOP, STONE)


def bay(u, floors=FLOORS, ground=GROUND, width=1.6):
    w, sill, spring, crown = ground
    kit.hole(kit.opening(w, sill, spring, crown, u=u), 0.8, SHADE, GLASS)
    for lo, hi in floors:
        kit.hole(kit.opening(width, lo, hi, hi, u=u), 0.5, SHADE, GLASS)


def attic(u, lo=27.8, hi=30.0, width=1.4):
    kit.hole(kit.opening(width, lo, hi, hi, u=u), 0.45, SHADE, GLASS)


def arch(u, width=6.0, crown=9.5, depth=3.0):
    kit.hole(kit.opening(width, 0.0, crown - width / 2, crown, u=u), depth, SHADE, GLASS)


def facade(a, b, count, big=(), top=None):
    with kit.side(a, b) as n:
        for k, u in enumerate(centres(n, count)):
            if k in big:
                arch(u)
                for lo, hi in FLOORS:
                    kit.hole(kit.opening(1.6, lo, hi, hi, u=u), 0.5, SHADE, GLASS)
            else:
                bay(u)
            if top:
                attic(u, *top)


def cuts():
    facade(*PRADO, 7)
    facade(ALCALA[0], ALCALA_A, 5)
    facade(ALCALA_A, ALCALA_B, 3, big=(1,), top=(27.8, 30.0))
    facade(ALCALA_B, ALCALA[1], 1)
    facade(*END_FACE, 2)
    facade(*MONTALBAN, 23, big=(6,))
    facade(SW[0], SW[1], 1, top=(27.4, 29.0))
    facade(SW[1], SW[2], 2, top=(27.4, 29.0))
    facade(SW[5], SW[0], 3, top=(27.4, 29.0))
    for a, b in edges(END):
        with kit.side(a, b) as n:
            for u in centres(n, 3):
                kit.hole(kit.opening(1.5, 27.6, 30.6, 31.35, u=u), 0.9, SHADE, GLASS)
    for _ in halves():
        facade(HEX[5], APEX, 2, top=(27.8, 30.0))
        facade(APEX, OUTER, 2, top=(27.8, 30.0))
        with kit.side((BAY_X, FRONT_Y), (25.4, FRONT_Y)) as n:
            for u in centres(n, 3):
                bay(u)
        with kit.side((-BAY_X, FRONT_Y), (BAY_X, FRONT_Y)) as n:
            u = n / 2 + 7.0
            bay(u)
            for d in (3.0, 6.0):
                attic(u - 7.0 + d, 27.6, 31.0, 1.5)
        for a, b in edges(HEX)[1:5]:
            with kit.side(a, b) as n:
                kit.hole(kit.opening(1.4, 30.8, 34.4, 35.1, u=n / 2), 0.7, SHADE, GLASS)
                if a != HEX[1]:
                    bay(n / 2, ground=(1.8, 1.0, 6.6, 7.5), width=1.3)
        with kit.side((BLOCK[2], BLOCK[3]), (BLOCK[2], BLOCK[1])) as n:
            kit.hole(kit.opening(9.0, 32.8, 32.8, 37.3, u=n / 2), 0.8, SHADE, GLASS)
            for u in (n / 2 - 4.5, n / 2, n / 2 + 4.5):
                kit.hole(kit.opening(1.5, 24.5, 29.5, 29.5, u=u), 0.5, SHADE, GLASS)
    with kit.side((-BAY_X, FRONT_Y), (BAY_X, FRONT_Y)) as n:
        m = n / 2
        attic(m, 27.6, 31.0, 1.5)
        kit.hole(kit.opening(7.0, 11.0, 15.5, 19.0, u=m), 0.6, SHADE, SHADE)
        kit.hole(kit.opening(2.6, 12.0, 16.5, 17.8, u=m), 1.4, SHADE, GLASS)
        kit.hole(kit.opening(1.6, 20.8, 24.2, 24.2, u=m), 0.5, SHADE, GLASS)
    with kit.side((-5.3, 17.7), (5.3, 17.7)) as n:
        for u in (n / 2 - 3.4, n / 2, n / 2 + 3.4):
            kit.hole(kit.opening(2.6, 0.0, 5.8, 7.1, u=u), 2.0, SHADE, GLASS)
    for a, b in (((BLOCK[0], BLOCK[3]), (BLOCK[2], BLOCK[3])), ((BLOCK[2], BLOCK[1]), (BLOCK[0], BLOCK[1]))):
        with kit.side(a, b) as n:
            kit.hole(kit.opening(9.0, 32.8, 32.8, 37.3, u=n / 2), 0.8, SHADE, GLASS)
    for a, b in edges(SHAFT)[::2]:
        with kit.side(a, b) as n:
            for d in (-2.6, 0.0, 2.6):
                kit.hole(kit.opening(1.3, 41.5, 50.9, 51.55, u=n / 2 + d), 0.7, SHADE, GLASS)
    courts()


def courts():
    for _ in halves():
        kit.prism(HALL_SIDE, HALL, 45.0, STONE, base=GLAZE)
    kit.prism(HALL_REAR, HALL, 45.0, STONE, base=GLAZE)
    with kit.frame(turn=PASAJE_TURN):
        kit.prism(GALERIA, COURT, 45.0, STONE, base=GLAZE)
        x0, x1, y0, y1 = GLAZED_COURT
        kit.prism(rect(x0, y0, x1, y1), HALL, 45.0, STONE, base=GLAZE)


def dressing(a, b, count, top=CORNICE, rail=True, pilasters=True):
    with kit.side(a, b) as n:
        kit.box(0.0, -0.05, STRING[0], n, 0.45, STRING[1], STONE)
        kit.box(0.0, -0.05, CORNICE - 0.9, n, 0.9, CORNICE, STONE)
        if pilasters:
            for k in range(1, count):
                u = n * k / count
                kit.box(u - 0.45, -0.05, STRING[1], u + 0.45, 0.35, CORNICE - 0.9, STONE)
        if top > CORNICE:
            kit.box(0.0, -0.05, top - 0.6, n, 0.6, top, STONE)
        if rail:
            kit.box(0.0, -0.6, top, n, 0.1, top + 1.0, STONE)
            kit.box(0.0, -0.75, top + 1.0, n, 0.25, top + 1.25, STONE)
            for k in range(1, count) if top == CORNICE else ():
                kit.pinnacle(n * k / count, -0.25, top + 1.25, top + 1.9, top + 3.8, 0.6, STONE, spikes=False)


def roofs(a, b, depth):
    with kit.side(a, b) as n:
        kit.hip(0.5, n - 0.5, -depth + 0.6, -0.8, CORNICE, HIP, ROOF)


def ranges():
    dressing(*PRADO, 7)
    dressing(ALCALA[0], ALCALA_A, 5)
    dressing(ALCALA_A, ALCALA_B, 3, top=PAVILION_TOP)
    dressing(ALCALA_B, ALCALA[1], 1)
    dressing(*MONTALBAN, 23)
    for face, depth in DEPTHS.items():
        roofs(*face, depth)
    dressing(SW[0], SW[1], 1, top=SW_TOP)
    dressing(SW[1], SW[2], 2, top=SW_TOP)
    dressing(SW[5], SW[0], 3, top=SW_TOP)
    dressing(*END_FACE, 2, rail=False)
    for x, y in (SW[0], SW[1], SW[2], SW[5]):
        kit.pinnacle(x + 0.06 * (-64.0 - x), y + 0.06 * (-8.7 - y), SW_TOP, SW_TOP + 2.2, SW_TOP + 6.0, 1.1, STONE)
    with kit.side(ALCALA_A, ALCALA_B) as n:
        for u in (0.6, n / 3, 2 * n / 3, n - 0.6):
            kit.pinnacle(u, -0.6, PAVILION_TOP + 1.25, PAVILION_TOP + 3.0, PAVILION_TOP + 6.0, 1.0, STONE)


def end_tower():
    top = END_TOP
    kit.prism(kit.offset(END, 0.4), top - 0.8, top - 0.1, STONE)
    kit.wall(kit.Loop(END), top, top + 1.0, 0.5, STONE)
    for x, y in END:
        cx, cy = sum(p[0] for p in END) / 4, sum(p[1] for p in END) / 4
        px, py = x + 0.1 * (cx - x), y + 0.1 * (cy - y)
        kit.cylinder(0.9, top, top + 2.0, STONE, px, py, segments=8, smooth=False)
        kit.needle(px, py, top + 2.0, top + 4.2, 1.0, STONE)


def front():
    with kit.side((-25.4, FRONT_Y), (25.4, FRONT_Y)) as n:
        kit.box(0.0, -0.05, STRING[0], n, 0.45, STRING[1], STONE)
        kit.box(0.0, -0.05, CORNICE - 0.9, n, 0.9, CORNICE, STONE)
    for _ in halves():
        with kit.side((BAY_X, FRONT_Y), (25.4, FRONT_Y)) as n:
            for k in range(4):
                u = 0.6 + (n - 1.2) * k / 3
                if 0 < k < 3:
                    kit.box(u - 0.45, -0.05, STRING[1], u + 0.45, 0.35, CORNICE - 0.9, STONE)
                kit.pinnacle(u, -0.3, RAIL, RAIL + 0.9, RAIL + 3.8, 0.8, STONE, spikes=False)
            kit.box(0.0, -0.6, CORNICE, n, 0.1, RAIL, STONE)
            kit.box(0.0, -0.75, RAIL, n, 0.25, RAIL + 0.25, STONE)
        kit.hip(10.4, 25.0, 7.2, 15.6, CORNICE, 3.4, ROOF)
        pavilion()
        hex_tower()
        kit.box(BAY_X - 1.2, FRONT_Y - 0.1, STRING[1], BAY_X + 0.6, FRONT_Y + 0.8, BAY_TOP + 1.5, STONE)
        kit.statue(BAY_X - 0.3, FRONT_Y + 0.2, BAY_TOP + 1.5, 3.4, STONE, width=1.4)
        for x in (3.0, 6.0):
            kit.box(x - 1.5 - 0.3, FRONT_Y - 0.05, CORNICE, x - 1.5 + 0.3, FRONT_Y + 0.3, BAY_TOP - 0.6, STONE)
        kit.pinnacle(BLOCK[2] - 0.7, BLOCK[3] - 0.7, BASE_TOP, BASE_TOP + 2.0, BASE_TOP + 5.0, 1.4, STONE)
        kit.pinnacle(BLOCK[2] - 0.7, BLOCK[1] + 0.7, BASE_TOP, BASE_TOP + 2.0, BASE_TOP + 5.0, 1.4, STONE)
    kit.box(-BAY_X, FRONT_Y - 0.05, BAY_TOP - 0.6, BAY_X, FRONT_Y + 0.6, BAY_TOP, STONE)
    kit.wall(kit.Loop(rect(-BAY_X, 6.8, BAY_X, FRONT_Y)), BAY_TOP, BAY_TOP + 1.0, 0.5, STONE)
    kit.wall(kit.Loop(rect(*BLOCK)), BASE_TOP - 0.7, BASE_TOP, 0.6, STONE, offset=0.5)
    kit.wall(kit.Loop(rect(*BLOCK)), BASE_TOP, BASE_TOP + 1.0, 0.5, STONE)
    kit.box(-5.3, FRONT_Y - 0.5, STRING[1], 5.3, 17.9, STRING[1] + 0.8, STONE)
    tower()


def pavilion():
    kit.prism(kit.offset(PAVILION, 0.4), PAVILION_TOP - 0.8, PAVILION_TOP - 0.1, STONE)
    for a, b in ((HEX[5], APEX), (APEX, OUTER)):
        with kit.side(a, b) as n:
            kit.box(0.0, -0.05, STRING[0], n, 0.45, STRING[1], STONE)
            kit.box(0.0, -0.05, CORNICE - 0.9, n, 0.9, CORNICE, STONE)
            kit.box(n / 2 - 0.45, -0.05, STRING[1], n / 2 + 0.45, 0.35, CORNICE - 0.9, STONE)
            kit.box(0.0, -0.5, PAVILION_TOP, n, 0.1, PAVILION_TOP + 1.2, STONE)
    for x, y in PAVILION_SPIRES:
        kit.pinnacle(x, y, PAVILION_TOP, PAVILION_TOP + 2.0, PAVILION_TOP + 5.2, 1.1, STONE)


def hex_tower():
    kit.prism(kit.offset(HEX, 0.45), 35.4, 36.2, STONE)
    kit.prism(kit.offset(HEX, 0.25), PAVILION_TOP - 0.6, PAVILION_TOP, STONE)
    kit.prism(kit.offset(HEX, 0.3), CORNICE - 0.9, CORNICE, STONE)
    kit.wall(kit.Loop(HEX), 36.2, 37.6, 0.45, STONE)
    kit.needle(HEX_X, HEX_Y, 36.0, 39.8, 3.5, ROOF, sides=6)
    for x, y in HEX:
        px, py = HEX_X + 0.9 * (x - HEX_X), HEX_Y + 0.9 * (y - HEX_Y)
        kit.pinnacle(px, py, 37.6, 39.4, 43.5, 0.9, STONE)


def crown_spire(x, y, z0, tip, r):
    h = tip - z0
    rings = [(1.0, 0.0), (1.0, 0.3), (1.3, 0.32), (1.3, 0.36), (0.75, 0.38), (0.75, 0.55), (1.05, 0.58), (0.6, 0.62), (0.4, 0.64)]
    kit.lathe([(r * a, z0 + h * b) for a, b in rings] + [(0.0, tip)], STONE, x, y, segments=8, smooth=False)


def turret(x, y):
    kit.cylinder(TURRET_R, SHAFT_TOP + 1.0, TURRET_TOP, STONE, x, y, segments=8, smooth=False)
    kit.cylinder(TURRET_R + 0.25, TURRET_TOP, TURRET_TOP + 0.4, STONE, x, y, segments=8, smooth=False)
    crown_spire(x, y, TURRET_TOP + 0.4, CROWN_TIP, 0.5)
    for dx, dy in ((1.15, 0.0), (-1.15, 0.0), (0.0, 1.15), (0.0, -1.15)):
        crown_spire(x + dx, y + dy, TURRET_TOP - 0.8, FLANK_TIP, 0.32)


def tower():
    y = TOWER_Y
    kit.prism(kit.offset(SHAFT, 0.3), BASE_TOP + 2.6, BASE_TOP + 3.1, STONE)
    kit.prism(kit.offset(SHAFT, 0.25), 52.6, 53.2, STONE)
    kit.prism(kit.offset(SHAFT, 0.7), SHAFT_TOP, SHAFT_TOP + 1.0, STONE)
    kit.wall(kit.Loop(SHAFT), SHAFT_TOP + 1.0, SHAFT_TOP + 2.2, 0.5, STONE)
    for a, b in edges(SHAFT)[::2]:
        with kit.side(a, b) as n:
            dial = kit.trace(kit.Polygon(1.5, 20, x=n / 2, y=57.0))
            kit.surround(dial, 0.35, 0.3, GLASS)
            kit.prism(dial, -0.05, 0.12, STONE, axis="y")
            kit.box(n / 2 - 0.1, 0.1, 57.0, n / 2 + 0.1, 0.2, 58.2, GLASS)
            kit.box(n / 2 - 0.1, 0.1, 56.9, n / 2 + 0.8, 0.2, 57.1, GLASS)
            kit.box(n / 2 - 1.3, -0.6, SHAFT_TOP + 2.2, n / 2 + 1.3, 0.1, TURRET_TOP + 0.2, STONE)
            kit.prism([(n / 2 - 1.3, TURRET_TOP + 0.2), (n / 2 + 1.3, TURRET_TOP + 0.2), (n / 2, TURRET_TOP + 1.2)], -0.6, 0.1, STONE, axis="y")
            crown_spire(n / 2, -0.25, TURRET_TOP + 1.0, 67.6, 0.3)
    for sx in (-1, 1):
        for sy in (-1, 1):
            turret(sx * TURRET, y + sy * TURRET)
            kit.pinnacle(sx * 5.6, y + sy * 5.6, BASE_TOP, BASE_TOP + 1.6, BASE_TOP + 4.6, 0.9, STONE, spikes=False)


def galeria():
    with kit.frame(turn=PASAJE_TURN):
        x0, x1, y0, y1 = PASAJE
        kit.vault(x0, x1, y0, y1, COURT, 3.5, GLAZE, steps=10)
        x0, x1, y0, y1 = PATIO
        kit.vault(x0, x1, y0, y1, COURT, 3.5, GLAZE, along="x", steps=12)
        x0, x1, y0, y1 = GLAZED_COURT
        kit.gable(x0, x1, y0, y1, HALL, 3.0, GLAZE, GLAZE)
        x0, x1, y0, y1 = SKYLIGHT
        kit.hip(x0, x1, y0, y1, INNER, 2.0, GLAZE)
    for _ in halves():
        kit.hip(10.2, 27.8, -5.6, 6.7, HALL, 3.2, GLAZE)
    kit.hip(-6.95, 6.95, -21.4, -9.85, HALL, 3.2, GLAZE)


with kit.frame(**FRONT_FRAME):
    kit.carve(body, cuts)
    ranges()
    end_tower()
    front()
    galeria()

kit.finish("palacio_cibeles", cell=10.0)
