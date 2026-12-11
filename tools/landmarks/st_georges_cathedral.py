import math

import kit

WALL, TRIM, ROOF, GOLD, STONE, VOID, PANEL = "stucco_pale", "marble", "anthracite", "gold", "limestone", "void", "stucco_pale"

ARM, SIDE = 6.7, 12.05
FRONT, CORE_F, CORE_B, BACK = -20.65, -11.4, 12.7, 21.1
CY = (CORE_F + CORE_B) / 2
NAVE_F, NAVE_B = CY - ARM, CY + ARM

F = 2.4
CHAPEL = F + 10.0
CORNICE = F + 15.5
ATTIC = CORNICE + 3.0
TW, TOWER = 5.6, CORNICE + 13.0

TERRACE_X0, TERRACE_X1, TERRACE_Y = -12.6, 14.0, -27.7
LANDING, LANDING_Y, FLIGHT_X, FLIGHT_Y = 2.4, -31.6, 6.6, -30.6

PLAN = [(-ARM, FRONT), (ARM, FRONT), (ARM, CORE_F), (SIDE, CORE_F), (SIDE, CORE_B), (ARM, CORE_B), (ARM, BACK), (-ARM, BACK), (-ARM, CORE_B), (-SIDE, CORE_B), (-SIDE, CORE_F), (-ARM, CORE_F)]
CROSS = [(-ARM, FRONT), (ARM, FRONT), (ARM, NAVE_F), (SIDE, NAVE_F), (SIDE, NAVE_B), (ARM, NAVE_B), (ARM, BACK), (-ARM, BACK), (-ARM, NAVE_B), (-SIDE, NAVE_B), (-SIDE, NAVE_F), (-ARM, NAVE_F)]

ENDS = [((ARM, FRONT), (-ARM, FRONT)), ((-ARM, BACK), (ARM, BACK)), ((SIDE, NAVE_B), (SIDE, NAVE_F)), ((-SIDE, NAVE_F), (-SIDE, NAVE_B))]
FLANKS = [((-ARM, CORE_F), (-ARM, FRONT)), ((ARM, FRONT), (ARM, CORE_F)), ((-ARM, BACK), (-ARM, CORE_B)), ((ARM, CORE_B), (ARM, BACK))]
CLERESTORY = [((ARM, CORE_F), (ARM, NAVE_F)), ((ARM, NAVE_B), (ARM, CORE_B)), ((-ARM, NAVE_F), (-ARM, CORE_F)), ((-ARM, CORE_B), (-ARM, NAVE_B))]
CHAPELS = [(sx, sy) for sx in (1, -1) for sy in (1, -1)]

VASE = [(0.2, 0.0), (0.22, 0.07), (0.12, 0.16), (0.11, 0.3), (0.2, 0.42), (0.22, 0.52), (0.17, 0.64), (0.08, 0.72), (0.11, 0.8), (0.04, 0.92), (0.0, 1.0)]
DOME = [(5.05, 0.0), (5.05, 0.9), (4.9, 1.9), (4.5, 3.0), (3.85, 4.0), (3.0, 4.85), (2.3, 5.4), (0.0, 5.55)]
BULB = [(1.6, 0.0), (1.68, 0.25), (1.6, 0.6), (1.35, 1.0), (0.95, 1.4), (0.5, 1.7), (0.28, 1.85), (0.36, 2.05), (0.3, 2.3), (0.16, 2.5), (0.13, 3.4), (0.0, 3.45)]


def chapel_box(sx, sy):
    x0, x1 = sorted((sx * ARM, sx * SIDE))
    y0, y1 = (CORE_F, NAVE_F) if sy < 0 else (NAVE_B, CORE_B)
    return x0, x1, y0, y1


# A chapel's two outer wall faces, each walked with the outside on its left.
def chapel_faces(sx, sy):
    x0, x1, y0, y1 = chapel_box(sx, sy)
    side = ((SIDE, y1), (SIDE, y0)) if sx > 0 else ((-SIDE, y0), (-SIDE, y1))
    end = ((x1, CORE_F), (x0, CORE_F)) if sy < 0 else ((x0, CORE_B), (x1, CORE_B))
    return [side, end]


def vase(x, y, z, h, colour=TRIM):
    kit.lathe([(r * h, z + f * h) for r, f in VASE], colour, x, y, segments=10)


def pinnacle(x, y, z, h):
    w = 0.11 * h + 0.15
    kit.box(x - w, y - w, z, x + w, y + w, z + 0.3 * h, TRIM)
    kit.box(x - 1.2 * w, y - 1.2 * w, z + 0.3 * h, x + 1.2 * w, y + 1.2 * w, z + 0.36 * h, TRIM)
    vase(x, y, z + 0.36 * h, 0.64 * h)


def body():
    kit.prism(PLAN, 0.0, CHAPEL, WALL)
    kit.prism(CROSS, CHAPEL - 0.6, CORNICE - 1.3, WALL)
    kit.box(-TW, CY - TW, CORNICE - 1.0, TW, CY + TW, TOWER - 1.3, PANEL)


def arched(width, sill, crown, u):
    return kit.opening(width, sill, crown - width / 2, crown, u=u)


def cuts():
    for i, (a, b) in enumerate(ENDS):
        with kit.side(a, b) as length:
            mid = length / 2
            if i == 0:
                kit.hole(arched(2.8, F, F + 6.0, mid), 1.0, TRIM, VOID)
                kit.hole(arched(2.3, F + 8.0, F + 13.0, mid), 0.8, TRIM, VOID)
            else:
                kit.hole(arched(2.8, F + 5.6, F + 13.2, mid), 0.8, TRIM, VOID)
                kit.hole(arched(2.2, F + 0.0, F + 4.4, mid), 0.8, TRIM, VOID)
    for a, b in FLANKS:
        with kit.side(a, b) as length:
            kit.hole(arched(1.8, F + 2.6, F + 7.2, length / 2), 0.7, TRIM, VOID)
            kit.hole(arched(1.8, F + 10.2, F + 13.6, length / 2), 0.7, TRIM, VOID)
    for a, b in CLERESTORY:
        with kit.side(a, b) as length:
            kit.hole(arched(1.6, CHAPEL + 1.2, CHAPEL + 4.2, length / 2), 0.6, TRIM, VOID)
    for sx, sy in CHAPELS:
        for a, b in chapel_faces(sx, sy):
            with kit.side(a, b) as length:
                kit.hole(arched(1.6, F + 2.6, F + 7.0, length / 2), 0.6, TRIM, VOID)
    for k in range(4):
        with kit.frame(0.0, CY, turn=90.0 * k), kit.side((TW, -TW), (-TW, -TW)) as length:
            kit.hole(arched(2.0, CORNICE + 3.6, TOWER - 2.4, length / 2), 0.7, TRIM, VOID)


def pilasters(length, z0, z1, us, width=0.9, out=0.3):
    for u in us:
        kit.relief(u - width / 2, u + width / 2, z0, z1, out, TRIM)
        kit.relief(u - width / 2 - 0.15, u + width / 2 + 0.15, z1 - 0.7, z1, out + 0.12, TRIM)


def dress():
    kit.prism(kit.offset(PLAN, 0.3), 0.0, F + 0.7, STONE)
    kit.prism(kit.offset(PLAN, 0.3), CHAPEL - 0.6, CHAPEL, TRIM)
    kit.prism(kit.offset(CROSS, 0.35), CORNICE - 1.3, CORNICE - 0.45, TRIM)
    kit.prism(kit.offset(CROSS, 0.8), CORNICE - 0.45, CORNICE, TRIM)
    for i, (a, b) in enumerate(ENDS):
        with kit.side(a, b) as length:
            pilasters(length, F + 0.7, CORNICE - 1.3, [0.6, 1.7, length - 1.7, length - 0.6])
            if i:
                kit.surround(arched(2.8, F + 5.6, F + 13.2, length / 2), 0.4, 0.25, TRIM)
                kit.surround(arched(2.2, F + 0.0, F + 4.4, length / 2), 0.4, 0.25, TRIM)
    for a, b in FLANKS:
        with kit.side(a, b) as length:
            pilasters(length, F + 0.7, CORNICE - 1.3, [0.6, length - 0.6], width=0.8)
            kit.surround(arched(1.8, F + 2.6, F + 7.2, length / 2), 0.3, 0.2, TRIM)
            kit.surround(arched(1.8, F + 10.2, F + 13.6, length / 2), 0.3, 0.2, TRIM)
    for a, b in CLERESTORY:
        with kit.side(a, b) as length:
            kit.surround(arched(1.6, CHAPEL + 1.2, CHAPEL + 4.2, length / 2), 0.3, 0.2, TRIM)
    for sx, sy in CHAPELS:
        for a, b in chapel_faces(sx, sy):
            with kit.side(a, b) as length:
                pilasters(length, F + 0.7, CHAPEL - 0.6, [0.5, length - 0.5], width=0.8)
                kit.surround(arched(1.6, F + 2.6, F + 7.0, length / 2), 0.3, 0.2, TRIM)
    front()
    roofs()
    chapels()
    attics()


def front():
    with kit.side(*ENDS[0]) as length:
        mid = length / 2
        pilasters(length, F + 0.7, CORNICE - 1.3, [mid - 3.3, mid - 2.3, mid + 2.3, mid + 3.3], width=0.75, out=0.55)
        kit.surround(arched(2.8, F, F + 6.0, mid), 0.45, 0.35, TRIM)
        kit.surround(arched(2.3, F + 8.0, F + 13.0, mid), 0.4, 0.3, TRIM)
        kit.box(mid - 1.8, -0.05, F + 6.9, mid + 1.8, 1.0, F + 7.3, TRIM)
        kit.box(mid - 1.7, 0.75, F + 7.3, mid + 1.7, 0.95, F + 8.3, VOID)
        kit.box(mid - 1.8, 0.7, F + 8.2, mid + 1.8, 1.0, F + 8.45, TRIM)
        for s in (-1, 1):
            u = mid + s * 2.8
            kit.box(u - 0.7, -0.05, F + 6.0, u + 0.7, 1.3, F + 6.7, TRIM)
            kit.statue(u, 0.65, F + 6.7, 2.7, STONE, width=1.25, squash=0.8)
        kit.box(mid - 1.6, -0.05, CORNICE - 1.3, mid + 1.6, 0.6, CORNICE + 0.2, TRIM)
        for u in (0.6, length - 0.6):
            pinnacle(u, 0.2, CORNICE, 3.2)
        kit.box(mid - 5.6, -0.6, CORNICE, mid + 5.6, 0.4, ATTIC, WALL)
        kit.box(mid - 5.75, -0.7, ATTIC, mid + 5.75, 0.55, ATTIC + 0.35, TRIM)
        for u in (mid - 5.1, mid - 3.9, mid + 3.9, mid + 5.1):
            kit.relief(u - 0.4, u + 0.4, CORNICE, ATTIC, 0.6, TRIM)
        top = ATTIC + 0.35
        gable = [(mid - 5.0, top), (mid + 5.0, top), (mid + 3.4, top + 1.4), (mid + 3.4, top + 2.8)]
        gable += kit.segmental(mid + 3.4, mid - 3.4, top + 2.8, 1.0, steps=10)[1:-1]
        gable += [(mid - 3.4, top + 2.8), (mid - 3.4, top + 1.4)]
        kit.prism(gable, -0.5, 0.3, WALL, axis="y")
        with kit.frame(0.0, 0.3):
            kit.surround(gable, 0.3, 0.2, TRIM)
            kit.prism([(mid + 0.9 * math.sin(2 * math.pi * k / 16), top + 1.9 + 1.15 * math.cos(2 * math.pi * k / 16)) for k in range(16)], -0.2, 0.25, TRIM, axis="y")
        for s in (-1, 1):
            vase(mid + s * 5.1, 0.0, top, 2.2)
            vase(mid + s * 3.2, 0.0, top + 2.8, 1.3)
        george(mid, -0.1, top + 4.1)


def george(x, y, z):
    kit.box(x - 1.3, y - 0.55, z - 0.4, x + 1.3, y + 0.55, z + 0.5, STONE)
    z += 0.5
    kit.blob(0.9, 0.7, STONE, x + 0.9, y - 0.1, z + 0.45, segments=8, steps=4)
    kit.bar((x - 1.0, y, z + 1.3), (x + 0.6, y, z + 2.3), 0.5, STONE, sides=8)
    kit.bar((x + 0.6, y, z + 2.3), (x + 1.0, y, z + 3.2), 0.3, STONE, sides=6)
    kit.bar((x + 1.0, y, z + 3.2), (x + 1.5, y, z + 2.85), 0.2, STONE, sides=6)
    for d in (-0.25, 0.25):
        kit.bar((x - 0.9, y + d, z + 1.3), (x - 0.7, y + d, z), 0.14, STONE, sides=5)
        kit.bar((x + 0.5, y + d, z + 2.0), (x + 1.2, y + d, z + 1.7), 0.12, STONE, sides=5)
    kit.statue(x - 0.1, y, z + 2.0, 1.9, STONE, width=1.2)
    kit.bar((x - 0.4, y - 0.5, z + 3.3), (x + 1.3, y - 0.5, z + 0.3), 0.07, STONE, sides=4)


def roofs():
    z = CORNICE
    kit.gable(-ARM + 0.4, ARM - 0.4, FRONT + 1.0, BACK - 1.0, z, 3.0, WALL, ROOF)
    with kit.frame(0.0, CY, turn=90.0):
        kit.gable(-ARM + 0.4, ARM - 0.4, -SIDE + 1.0, SIDE - 1.0, z, 3.0, WALL, ROOF)


def chapels():
    for sx, sy in CHAPELS:
        x0, x1, y0, y1 = chapel_box(sx, sy)
        kit.hip(x0 - 0.2, x1 + 0.2, y0 - 0.2, y1 + 0.2, CHAPEL, 1.6, ROOF)
        for a, b in chapel_faces(sx, sy):
            with kit.side(a, b) as length:
                balustrade(length, CHAPEL, 1.1)
        cx, cy = x1 if sx > 0 else x0, y0 if sy < 0 else y1
        pinnacle(cx - sx * 0.4, cy + (0.4 if sy < 0 else -0.4), CHAPEL, 3.6)


def balustrade(length, z, h, t=0.4):
    kit.box(0.0, -t, z, length, 0.05, z + 0.25, TRIM)
    kit.box(0.0, -t + 0.12, z + 0.25, length, -0.12, z + h - 0.2, VOID)
    kit.box(0.0, -t, z + h - 0.2, length, 0.05, z + h, TRIM)
    posts = max(1, round(length / 1.5))
    for k in range(posts + 1):
        u = min(max(k * length / posts, 0.2), length - 0.2)
        kit.box(u - 0.2, -t, z + 0.25, u + 0.2, 0.05, z + h - 0.2, TRIM)


def attics():
    for a, b in ENDS[1:]:
        with kit.side(a, b) as length:
            mid = length / 2
            kit.box(0.2, -0.9, CORNICE, length - 0.2, 0.3, ATTIC, WALL)
            kit.box(0.0, -0.95, ATTIC, length, 0.4, ATTIC + 0.35, TRIM)
            for u in (0.9, 2.1, length - 2.1, length - 0.9):
                kit.relief(u - 0.4, u + 0.4, CORNICE, ATTIC, 0.5, TRIM)
            kit.box(mid - 2.2, -0.9, ATTIC, mid + 2.2, 0.3, ATTIC + 1.1, WALL)
            kit.box(mid - 2.4, -0.95, ATTIC + 1.1, mid + 2.4, 0.4, ATTIC + 1.4, TRIM)
            for u in (0.9, length - 0.9):
                pinnacle(u, -0.25, ATTIC + 0.35, 4.6)
            for u in (mid - 1.5, mid + 1.5):
                vase(u, -0.25, ATTIC + 1.4, 2.2)


def tower():
    for k in range(4):
        with kit.frame(0.0, CY, turn=90.0 * k), kit.side((TW, -TW), (-TW, -TW)) as length:
            pilasters(length, CORNICE - 1.0, TOWER - 1.2, [0.55, 1.75, length - 1.75, length - 0.55], width=0.9, out=0.35)
            kit.surround(arched(2.0, CORNICE + 3.6, TOWER - 2.4, length / 2), 0.35, 0.25, TRIM)
    square = [(-TW, CY - TW), (TW, CY - TW), (TW, CY + TW), (-TW, CY + TW)]
    kit.prism(kit.offset(square, 0.45), TOWER - 1.2, TOWER - 0.4, TRIM)
    kit.prism(kit.offset(square, 0.85), TOWER - 0.4, TOWER, TRIM)
    edge = TW + 0.75
    for k in range(4):
        with kit.frame(0.0, CY, turn=90.0 * k), kit.side((edge, -edge), (-edge, -edge)) as length:
            balustrade(length, TOWER, 1.45, t=0.45)
            for u in (length / 2 - 1.8, length / 2 + 1.8):
                vase(u, -0.22, TOWER + 1.45, 2.2)
        with kit.frame(0.0, CY, turn=90.0 * k):
            for dx, dy in ((edge - 0.25, -edge + 1.1), (edge - 1.1, -edge + 0.25)):
                kit.box(dx - 0.3, dy - 0.3, TOWER + 1.45, dx + 0.3, dy + 0.3, TOWER + 1.8, TRIM)
                vase(dx, dy, TOWER + 1.8, 2.9)


def dome():
    z0 = TOWER
    kit.lathe([(r, z0 + h) for r, h in DOME], ROOF, 0.0, CY, segments=48)
    for k in range(4):
        with kit.frame(0.0, CY, turn=90.0 * k):
            zd = z0 + 0.9
            kit.box(-0.8, 3.9, zd, 0.8, 5.15, zd + 1.7, TRIM)
            kit.prism(kit.segmental(-1.0, 1.0, zd + 1.7, 0.45), 3.9, 5.35, ROOF, axis="y")
            ring = [(0.45 * math.sin(2 * math.pi * j / 14), zd + 0.9 + 0.58 * math.cos(2 * math.pi * j / 14)) for j in range(14)]
            kit.prism(ring, 5.05, 5.28, VOID, axis="y")
        with kit.frame(0.0, CY, turn=90.0 * k + 45.0):
            vase(0.0, 4.2, z0 + 2.6, 1.4)
    z1 = z0 + 5.2
    kit.cylinder(2.5, z1, z1 + 0.25, TRIM, 0.0, CY, segments=32)
    kit.cylinder(2.35, z1 + 0.25, z1 + 0.7, VOID, 0.0, CY, segments=32)
    kit.cylinder(2.55, z1 + 0.7, z1 + 0.9, TRIM, 0.0, CY, segments=32)
    for k in range(12):
        t = 2 * math.pi * k / 12
        kit.box(2.42 * math.cos(t) - 0.12, CY + 2.42 * math.sin(t) - 0.12, z1 + 0.25, 2.42 * math.cos(t) + 0.12, CY + 2.42 * math.sin(t) + 0.12, z1 + 0.7, TRIM)
    for k in range(4):
        t = math.radians(45.0 + 90.0 * k)
        vase(2.2 * math.cos(t), CY + 2.2 * math.sin(t), z1 + 0.9, 1.3)
    z2 = z1 + 0.9
    kit.openings(kit.Arc(1.6, x=0.0, y=CY), 8, z2, z2 + 2.5, 0.6, z2 + 0.4, z2 + 2.1, TRIM, VOID, depth=0.25, back=0.5, arch=True)
    kit.lathe([(1.6, z2 + 2.5), (1.85, z2 + 2.7), (1.85, z2 + 2.9), (0.0, z2 + 2.9)], TRIM, 0.0, CY, segments=32)
    z3 = z2 + 2.9
    kit.lathe([(r, z3 + h) for r, h in BULB], GOLD, 0.0, CY, segments=32)
    kit.blob(0.32, 0.32, GOLD, 0.0, CY, z3 + 3.65, segments=12, steps=6)
    cross(0.0, CY, z3 + 3.9, 2.6)


def cross(x, y, z, h):
    t = 0.14
    kit.box(x - t, y - t, z, x + t, y + t, z + h, GOLD)
    kit.box(x - 0.8, y - t, z + 0.62 * h, x + 0.8, y + t, z + 0.62 * h + 2 * t, GOLD)


def terrace():
    kit.box(TERRACE_X0, TERRACE_Y, 0.0, TERRACE_X1, FRONT + 0.1, F, STONE)
    for x0, x1 in ((TERRACE_X0, -LANDING), (LANDING, TERRACE_X1)):
        with kit.side((x1, TERRACE_Y), (x0, TERRACE_Y)) as length:
            stone_rail(length, F, 1.0)
    kit.box(-LANDING, LANDING_Y, 0.0, LANDING, TERRACE_Y + 0.1, F, STONE)
    with kit.side((LANDING, LANDING_Y), (-LANDING, LANDING_Y)) as length:
        stone_rail(length, F, 1.0)
        grotto = arched(1.5, 0.3, 1.85, length / 2)
        kit.prism(arched(1.5, 0.0, 1.85, length / 2), -0.05, 0.06, VOID, axis="y")
        kit.surround(grotto, 0.3, 0.2, STONE)
    for s in (-1, 1):
        ends = [(s * LANDING, FLIGHT_Y), (s * LANDING, LANDING_Y)]
        with kit.side(*ends[:: s]) as length:
            stone_rail(length, F, 1.0)
        flight(s)
        kit.statue(s * (LANDING - 0.25), LANDING_Y + 0.25, F + 1.0, 1.1, STONE)
        kit.statue(s * (FLIGHT_X + 0.1), FLIGHT_Y + 0.25, 1.0, 1.1, STONE)


def stone_rail(length, z, h, t=0.45):
    kit.box(0.0, -t, z, length, 0.05, z + 0.3, STONE)
    kit.box(0.0, -t + 0.12, z + 0.3, length, -0.12, z + h - 0.2, VOID)
    kit.box(0.0, -t, z + h - 0.2, length, 0.05, z + h, STONE)
    posts = max(1, round(length / 1.2))
    for k in range(posts + 1):
        u = min(max(k * length / posts, 0.22), length - 0.22)
        kit.box(u - 0.22, -t, z + 0.3, u + 0.22, 0.05, z + h - 0.2, STONE)


# One of the two flights running down from the landing to the ground at x = s * FLIGHT_X, its sloped parapet on the open side.
def flight(s):
    x0, x1 = LANDING, FLIGHT_X
    n = 14
    run, rise = (x1 - x0) / n, F / n
    with kit.frame(mirror=s < 0):
        points, z, x = [(x0, 0.0), (x0, F)], F, x0
        for _ in range(n):
            x += run
            points.append((x, z))
            z -= rise
            if z > 1e-6:
                points.append((x, z))
        points.append((x1, 0.0))
        kit.prism(points, FLIGHT_Y, TERRACE_Y + 0.1, STONE, axis="y")
        y0, y1 = FLIGHT_Y, FLIGHT_Y + 0.45

        def band(z0, z1, a, b):
            kit.prism([(x0, F + z0), (x1, z0), (x1, z1), (x0, F + z1)], a, b, STONE if a == y0 else VOID, axis="y")

        band(0.0, 0.3, y0, y1)
        band(0.3, 0.8, y0 + 0.12, y1 - 0.12)
        band(0.8, 1.0, y0, y1)
        for k in range(1, 4):
            px = x0 + k * (x1 - x0) / 4
            pz = F * (1 - k / 4)
            kit.box(px - 0.2, y0, pz + 0.3, px + 0.2, y1, pz + 0.8, STONE)
        kit.box(x1 - 0.1, y0, 0.0, x1 + 0.45, y1, 1.0, STONE)


kit.carve(body, cuts)
dress()
tower()
dome()
terrace()

kit.finish("st_georges_cathedral")
