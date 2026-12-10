import math

import kit

STONE, SHADE, VOID, WHITE, GOLD, RED, NAVE = "ochre", "ochre_shade", "void", "marble", "gilt", "girder_red", "travertine"

CROSSING = (-6.0, -4.8)

NAVE_HALF, NAVE_IN, GLORY = 23.4, 8.6, 52.5
TRANSEPT_HALF, TRANSEPT_IN, ARM = 17.5, 8.6, 31.0
AISLE_TOP, GABLE_TOP, CLEAR_TOP, RIDGE = 32.0, 50.0, 47.0, 57.0
BAY = 7.0

NATIVITY_X, NATIVITY_R, NATIVITY = -34.1, 4.4, [(15.8, 98.0), (8.4, 107.0), (-7.0, 107.0), (-14.5, 98.0)]
PASSION_X, PASSION_R, PASSION = 36.2, 4.6, [(13.8, 107.0), (6.6, 112.0), (-7.5, 112.0), (-14.7, 107.0)]
PORTICO_Y, PORTICO_HALF = -0.45, 18.55
PORTICO_FEET = [(45.1, -22.66, 1.15), (47.95, -17.05, 1.44), (49.97, -9.44, 1.6), (50.2, 8.46, 1.6), (48.27, 16.09, 1.44), (45.47, 21.79, 1.15)]
EVANGELISTS = [(-10.9, -10.8), (-10.7, 10.9), (11.1, 10.4), (10.6, -11.3)]
EVANGELIST_TOP, MARY_TOP, JESUS_BODY, JESUS_TOP = 135.0, 138.0, 155.5, 172.5
APSE_Y, APSE_R, APSE_IN = -19.5, 24.3, 13.5
MARY = (0.0, -23.4)


def ring(r, z, x=0.0, y=0.0, sides=16, start=0.0):
    return [
        (x + r * math.cos(start + 2 * math.pi * k / sides), y + r * math.sin(start + 2 * math.pi * k / sides), z)
        for k in range(sides)
    ]


# A surface of revolution through rings (z, r) round (x, y), `sides` faces round; slot(i, j) sinks a dark slot `depth` into the cell above ring i, side j.
def shell(x, y, rings, sides, colour, slot=None, depth=0.45, width=0.42, height=0.76, start=0.0, cap=None):
    grid = [ring(r, z, x, y, sides, start) for z, r in rings]

    def out(p):
        return (p[0] - x, p[1] - y, 0.0)

    with kit.welded():
        for i in range(len(grid) - 1):
            for j in range(sides):
                k = (j + 1) % sides
                corners = [grid[i][j], grid[i][k], grid[i + 1][k], grid[i + 1][j]]
                mid = [sum(p[n] for p in corners) / 4 for n in range(3)]
                if not (slot and slot(i, j)):
                    kit.face(corners, out(mid), colour, smooth=True)
                    continue
                a, b, c, d = corners

                def at(u, v):
                    lo = [a[n] + (b[n] - a[n]) * u for n in range(3)]
                    hi = [d[n] + (c[n] - d[n]) * u for n in range(3)]
                    return tuple(lo[n] + (hi[n] - lo[n]) * v for n in range(3))

                u0, u1, v0, v1 = (1 - width) / 2, (1 + width) / 2, (1 - height) / 2, (1 + height) / 2
                inner = [at(u0, v0), at(u1, v0), at(u1, v1), at(u0, v1)]
                for m in range(4):
                    n = (m + 1) % 4
                    kit.face([corners[m], corners[n], inner[n], inner[m]], out(mid), colour, smooth=True)
                normal = out(mid)
                scale = depth / math.hypot(normal[0], normal[1])
                back = [(p[0] - normal[0] * scale, p[1] - normal[1] * scale, p[2]) for p in inner]
                for m in range(4):
                    n = (m + 1) % 4
                    toward = [mid[q] - (inner[m][q] + inner[n][q]) / 2 for q in range(3)]
                    kit.face([inner[m], inner[n], back[n], back[m]], toward, SHADE)
                kit.face(back, normal, VOID)
        if cap:
            kit.face(grid[-1], (0, 0, 1), cap)


# Rings (z, r) up a parabolic spire from r0 at z0 to r1 at z1, about `step` apart.
def parabola(z0, z1, r0, r1, step=3.0):
    apex = (z1 * r0 * r0 - z0 * r1 * r1) / (r0 * r0 - r1 * r1)
    n = max(2, round((z1 - z0) / step))
    zs = [z0 + (z1 - z0) * i / n for i in range(n + 1)]
    return [(z, r0 * math.sqrt((apex - z) / (apex - z0))) for z in zs]


def arm(p, q, r0, r1, colour):
    kit.tube([p, q], [r0, r1], colour, segments=4, cap=True, smooth=False)


# Gaudí's cross of four arms and a head on a stem, `height` tall from z0 on (x, y), its arms `span` across, flaring to their ends.
def cross(x, y, z0, height, span, thick, colour):
    zc = z0 + 0.6 * height
    h = thick / 2
    kit.box(x - h, y - h, z0, x + h, y + h, zc, colour)
    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        arm((x, y, zc), (x + dx * span / 2, y + dy * span / 2, zc), h, 1.35 * h, colour)
    arm((x, y, zc), (x, y, z0 + height), h, 1.35 * h, colour)


def finial_nativity(x, y, z, f, rn):
    kit.lathe(
        [
            (rn, z, WHITE),
            (rn, z + 0.12 * f, RED),
            (rn, z + 0.18 * f, GOLD),
            (0.95 * rn, z + 0.32 * f, GOLD),
            (0.55 * rn, z + 0.42 * f, WHITE),
            (0.9 * rn, z + 0.52 * f, WHITE),
            (0.5 * rn, z + 0.64 * f, WHITE),
            (0.0, z + 0.68 * f),
        ],
        WHITE, x, y, segments=10,
    )
    cross(x, y, z + 0.62 * f, 0.36 * f, 2.0 * rn, 0.5 * rn, WHITE)


def finial_passion(x, y, z, f, rn):
    rd = 0.9 * rn
    zd = z + 0.96 * f - rd
    h = zd - rd + 0.3 * rn - z
    kit.lathe(
        [
            (rn, z, WHITE),
            (rn, z + 0.12 * f, RED),
            (rn, z + 0.18 * f, WHITE),
            (0.9 * rn, z + 0.55 * h, GOLD),
            (0.55 * rn, z + 0.8 * h, GOLD),
            (0.0, z + h),
        ],
        WHITE, x, y, segments=10,
    )
    disc = [(y + rd * math.cos(2 * math.pi * k / 12), zd + rd * math.sin(2 * math.pi * k / 12)) for k in range(12)]
    kit.prism(disc, x - 0.25 * rn, x + 0.25 * rn, WHITE, axis="x", cap=WHITE, base=WHITE, edges=[GOLD] * 12)


# An apostle's spire on (x, y): a round body r0 to `free`, the pierced parabolic shaft to its neck, then the mosaic finial to `top`.
def apostle(x, y, r0, top, free, passion):
    neck = 0.85 * top
    rn = 0.42 * r0
    kit.cylinder(r0, 0.0, free, STONE, x, y, segments=10, smooth=True)
    rows = parabola(free, neck, r0, rn, step=4.4)
    last = len(rows) - 2
    shell(x, y, rows, 10, STONE, slot=lambda i, j: 0 < i < last, height=0.8, start=math.pi / 10)
    if passion:
        finial_passion(x, y, neck, top - neck, rn)
    else:
        finial_nativity(x, y, neck, top - neck, rn)


def evangelist(x, y):
    kit.cylinder(5.2, 60.0, 82.0, STONE, x, y, segments=8, top=4.9, smooth=False)
    rows = parabola(82.0, 123.0, 4.9, 1.6, step=3.6)
    last = len(rows) - 2
    shell(x, y, rows, 8, STONE, slot=lambda i, j: 0 < i < last and (i + j) % 2 == 0, start=math.pi / 8)
    kit.lathe([(1.6, 123.0, GOLD), (2.4, 124.5, GOLD), (2.4, 125.5, GOLD), (1.0, 126.0, WHITE), (0.0, 126.0)], GOLD, x, y, segments=10)
    kit.statue(x, y, 125.8, EVANGELIST_TOP - 125.8, WHITE, segments=8, width=1.3)
    out = math.atan2(y, x)
    for s in (-1, 1):
        t = out + s * math.pi / 2
        wx, wy = math.cos(t), math.sin(t)
        kit.bar((x + 0.6 * wx, y + 0.6 * wy, 128.0), (x + 2.2 * wx, y + 2.2 * wy, 134.5), 0.45, WHITE, sides=4)


def mary():
    x, y = MARY
    rows = parabola(76.0, 127.0, 8.4, 1.8, step=4.0)
    last = len(rows) - 2
    shell(x, y, rows, 12, STONE, slot=lambda i, j: 0 < i < last and (i + j) % 2 == 0, start=math.pi / 12, cap=STONE)
    kit.cylinder(0.9, 127.0, 133.0, WHITE, x, y, segments=8, top=0.6)
    zs = MARY_TOP - 3.4
    for k in range(6):
        t = math.pi * k / 6
        dx, dz = 3.5 * math.cos(t), 3.4 * math.sin(t)
        kit.bar((x - dx, y, zs - dz), (x + dx, y, zs + dz), 0.55, WHITE, sides=4)
        kit.bar((x, y - dx, zs - dz), (x, y + dx, zs + dz), 0.55, WHITE, sides=4)


def jesus():
    kit.cylinder(8.8, 80.0, 100.0, STONE, 0.0, 0.0, segments=24, top=8.5)
    rows = [(100.0, 8.5), (106.0, 8.3), (112.0, 7.9), (118.0, 7.5), (124.0, 7.0), (130.0, 6.4), (136.0, 5.6), (142.0, 4.8), (147.0, 4.0), (151.5, 3.2), (JESUS_BODY, 2.4)]
    last = len(rows) - 2
    shell(0.0, 0.0, rows, 24, STONE, slot=lambda i, j: 0 < i < last and j % 2 == 0, width=0.32, height=0.84, cap=STONE)
    cross(0.0, 0.0, JESUS_BODY - 0.5, JESUS_TOP - JESUS_BODY + 0.5, 13.5, 3.0, WHITE)


def diamond(r, cut):
    return [(r, -cut), (r, cut), (cut, r), (-cut, r), (-r, cut), (-r, -cut), (-cut, -r), (cut, -r)]


def gables(a, b, count, z, top):
    (ax, ay), (bx, by) = a, b
    for k in range(count):
        u0, u1 = k / count, (k + 1) / count
        p0 = (ax + (bx - ax) * u0, ay + (by - ay) * u0)
        p1 = (ax + (bx - ax) * u1, ay + (by - ay) * u1)
        pm = ((p0[0] + p1[0]) / 2, (p0[1] + p1[1]) / 2)
        with kit.side(p0, p1) as length:
            kit.prism([(0.0, z), (length, z), (length / 2, top)], -1.6, 0.0, NAVE, axis="y")
        kit.lathe([(0.7, top - 0.6, GOLD), (1.0, top + 0.6, GOLD), (0.6, top + 1.8, RED), (0.0, top + 2.6)], GOLD, pm[0], pm[1], segments=8)


def masses():
    kit.box(-NAVE_HALF, TRANSEPT_HALF - 1.0, 0.0, NAVE_HALF, GLORY, AISLE_TOP, NAVE)
    kit.box(-NAVE_IN, TRANSEPT_IN, AISLE_TOP - 1.0, NAVE_IN, GLORY, CLEAR_TOP, NAVE)
    kit.box(-ARM, -TRANSEPT_HALF, 0.0, ARM, TRANSEPT_HALF, AISLE_TOP, STONE)
    kit.box(-ARM, -TRANSEPT_IN, AISLE_TOP - 1.0, ARM, TRANSEPT_IN, CLEAR_TOP, STONE)
    kit.prism(diamond(20.6, 2.4), 0.0, 62.0, STONE)
    kit.prism(diamond(18.6, 2.0), 62.0, 80.0, STONE)
    half = [(APSE_R * math.cos(t), APSE_Y + APSE_R * math.sin(t)) for t in (math.pi + math.pi * k / 10 for k in range(11))]
    kit.prism(half, 0.0, AISLE_TOP + 2.0, STONE)
    inner = [(APSE_IN * math.cos(t), APSE_Y + APSE_IN * math.sin(t)) for t in (math.pi + math.pi * k / 10 for k in range(11))]
    kit.prism(inner + [(APSE_IN, -10.0), (-APSE_IN, -10.0)], 0.0, 62.0, STONE)
    kit.box(-40.0, -19.5, 0.0, -ARM, 20.5, 30.0, STONE)
    kit.prism([(-5.5, 30.0), (5.5, 30.0), (0.0, 55.0)], -39.0, -31.5, STONE, axis="x")
    kit.box(ARM, -19.5, 0.0, 40.0, 19.5, 30.0, STONE)
    kit.box(14.8, -53.3, 0.0, 40.4, -33.1, 16.0, STONE)
    kit.box(32.6, -33.2, 0.0, 40.0, -17.0, 14.0, STONE)
    kit.box(32.9, 19.8, 0.0, 40.6, 45.3, 16.0, STONE)
    kit.box(-39.6, -19.4, 0.0, -ARM, -14.0, 16.0, STONE)


def window(x, y, turn, w, sill, spring, crown, depth=1.2, back=VOID):
    with kit.frame(x, y, turn=turn):
        kit.hole(kit.opening(w, sill, spring, crown, steps=3), depth, SHADE, back)


def cuts():
    for s in (1, -1):
        for k in range(5):
            y = TRANSEPT_HALF + BAY * (k + 0.5)
            window(s * NAVE_HALF, y, 90.0 * s, 3.2, 8.0, 24.0, 27.5)
            window(s * NAVE_IN, y, 90.0 * s, 2.6, 36.0, 42.0, 44.5, depth=0.8)
        window(s * 3.6, GLORY, 0.0, 3.0, 4.0, 24.0, 27.0)
        window(s * 15.0, GLORY, 0.0, 3.4, 4.0, 22.0, 25.5)
        for k in range(10):
            t = math.pi + math.pi * (k + 0.5) / 10
            r = APSE_R * math.cos(math.pi / 20)
            window(r * math.cos(t), APSE_Y + r * math.sin(t), 90.0 - math.degrees(t), 3.0, 9.0, 24.0, 27.5)
    window(-40.0, 0.0, -90.0, 7.0, 0.0, 16.0, 24.0, depth=2.5)
    window(40.0, 0.0, 90.0, 9.0, 0.0, 18.0, 18.0, depth=2.5)
    for y in (-11.5, 11.5):
        window(-40.0, y, -90.0, 4.4, 0.0, 12.0, 17.0, depth=2.0)
        window(40.0, y, 90.0, 4.4, 0.0, 14.0, 14.0, depth=2.0)
    window(0.0, GLORY, 0.0, 4.2, 30.0, 40.0, 44.0, depth=0.8)
    window(0.0, GLORY, 0.0, 6.0, 0.0, 14.0, 17.0, depth=1.6)


def roofs():
    kit.prism([(-NAVE_IN, CLEAR_TOP), (NAVE_IN, CLEAR_TOP), (0.0, RIDGE)], TRANSEPT_IN, GLORY, NAVE, axis="y")
    kit.prism([(-TRANSEPT_IN, CLEAR_TOP), (TRANSEPT_IN, CLEAR_TOP), (0.0, RIDGE)], -ARM, ARM, STONE, axis="x")
    gables((NAVE_HALF, GLORY), (NAVE_HALF, TRANSEPT_HALF), 5, AISLE_TOP, GABLE_TOP)
    gables((-NAVE_HALF, TRANSEPT_HALF), (-NAVE_HALF, GLORY), 5, AISLE_TOP, GABLE_TOP)
    kit.lathe([(APSE_IN, 62.0), (9.0, 70.0), (7.0, 76.0)], STONE, MARY[0], MARY[1], segments=12)
    for k in range(11):
        t = math.pi + math.pi * k / 10
        kit.needle(APSE_R * 0.93 * math.cos(t), APSE_Y + APSE_R * 0.93 * math.sin(t), AISLE_TOP + 2.0, 50.0, 1.3, STONE, sides=6)
        kit.needle(APSE_IN * 0.9 * math.cos(t), APSE_Y + APSE_IN * 0.9 * math.sin(t), 62.0, 72.0, 1.0, STONE, sides=6)


def nativity():
    kit.needle(-36.0, 0.0, 53.0, 64.0, 2.4, STONE, sides=8)
    for y, top in NATIVITY:
        apostle(NATIVITY_X, y, NATIVITY_R, top, 28.0, False)


# A chevron in (y, z) across the Passion front, extruded x0 to x1: from z_end at both ends to z_mid on the axis, `thick` deep.
def chevron(x0, x1, z_end, z_mid, thick, colour):
    for s in (-1, 1):
        y = PORTICO_Y + s * PORTICO_HALF
        kit.prism([(y, z_end), (PORTICO_Y, z_mid), (PORTICO_Y, z_mid + thick), (y, z_end + thick)], x0, x1, colour, axis="x")


def chevron_z(y, z_end, z_mid):
    return z_mid - (z_mid - z_end) * abs(y - PORTICO_Y) / PORTICO_HALF


def portico():
    for x, y, r in PORTICO_FEET:
        ty = PORTICO_Y + 0.75 * (y - PORTICO_Y)
        top = chevron_z(ty, 22.5, 26.5) + 0.5
        path = [(x, y, 0.0), (x, y, 1.5), ((x + 45.5) / 2, (y + ty) / 2, top / 2), (45.5, ty, top)]
        kit.tube(path, [r + 0.2, r + 0.1, 0.85 * r, 1.05 * r], STONE, segments=10, cap=True)
    chevron(39.5, 47.5, 22.5, 26.5, 1.5, STONE)
    chevron(44.5, 46.5, 26.0, 44.0, 1.8, WHITE)
    for k in range(18):
        y = PORTICO_Y + PORTICO_HALF * (2 * (k + 0.5) / 18 - 1)
        kit.bar((45.5, y, chevron_z(y, 24.0, 28.0) - 0.2), (45.3, y, chevron_z(y, 26.0, 44.0) + 0.2), 0.5, WHITE, sides=6)


def passion():
    kit.prism([(-15.0, 27.0), (15.0, 27.0), (0.0, 46.0)], 38.5, 40.0, STONE, axis="x")
    portico()
    cross(41.0, 0.0, 45.0, 6.0, 4.0, 0.8, STONE)
    for y, top in PASSION:
        apostle(PASSION_X, y, PASSION_R, top, 30.0, True)


def sacristy():
    xm, ym = 27.6, -43.2
    kit.lathe([(11.0, 16.0), (10.2, 22.0), (8.0, 28.0), (4.6, 33.0), (1.6, 35.0), (0.0, 35.4)], STONE, xm, ym, segments=24)
    kit.needle(xm, ym, 35.0, 42.0, 1.2, STONE, sides=8)


with kit.frame(*CROSSING):
    kit.carve(masses, cuts)
    roofs()
    nativity()
    passion()
    sacristy()
    for x, y in EVANGELISTS:
        evangelist(x, y)
    mary()
    jesus()

kit.finish("sagrada_familia")
