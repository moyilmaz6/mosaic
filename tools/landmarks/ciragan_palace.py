import kit

STONE, SHADE, GLASS, ROOF, VOID = "travertine", "travertine_shade", "glass", "copper", "void"

E, P, C = 61.1, 29.9, 18.35
FRONT, LINK, BACK = 21.7, 17.9, -20.9

BASE_BAND, FLOOR1, BAND, FLOOR2, ENT, CORNICE = 4.0, 4.9, 10.6, 12.4, 18.3, 19.9
ATTIC, LINK_ATTIC = 22.2, 21.2
COUPLE = 1.2

# (sill, flat head, arch crown) of the two main floors.
STOREYS = ((5.3, 9.6, 10.0), (12.9, 17.3, 17.8))
WIDTHS = {"flat": 1.4, "arched": 1.9}

PLAN = [(-E, BACK), (E, BACK), (E, FRONT), (P, FRONT), (P, LINK), (C, LINK), (C, FRONT), (-C, FRONT), (-C, LINK),
        (-P, LINK), (-P, FRONT), (-E, FRONT)]

# Each wall face (a, b, kind), the outside on the left of a to b.
FACES = [
    ((-E, FRONT), (-P, FRONT), "pavilion"),
    ((-P, FRONT), (-P, LINK), "plain"),
    ((-P, LINK), (-C, LINK), "link"),
    ((-C, LINK), (-C, FRONT), "plain"),
    ((-C, FRONT), (C, FRONT), "front_centre"),
    ((C, FRONT), (C, LINK), "plain"),
    ((C, LINK), (P, LINK), "link"),
    ((P, LINK), (P, FRONT), "plain"),
    ((P, FRONT), (E, FRONT), "pavilion"),
    ((E, FRONT), (E, BACK), "end"),
    ((E, BACK), (P, BACK), "pavilion"),
    ((P, BACK), (C, BACK), "back_link"),
    ((C, BACK), (-C, BACK), "centre"),
    ((-C, BACK), (-P, BACK), "back_link"),
    ((-P, BACK), (-E, BACK), "pavilion"),
    ((-E, BACK), (-E, FRONT), "end"),
]


# A front of tripartite groups at both ends and n wide bays between, coupled columns round every wide bay: windows (u, kind, width), columns (u, coupled).
def module(length, tri, n, axis=False):
    w = (length - 2 * tri - (n + 1) * COUPLE) / n
    windows, columns = [], []
    for start, way in ((0.0, 1), (length, -1)):
        for f, kind in ((1 / 6, "flat"), (1 / 2, "arched"), (5 / 6, "flat")):
            windows.append((start + way * f * tri, kind, WIDTHS[kind]))
        columns += [(start + way * tri / 3, False), (start + way * 2 * tri / 3, False)]
    u = tri
    for k in range(n + 1):
        columns.append((u + COUPLE / 2, True))
        u += COUPLE
        if k < n:
            windows.append((u + w / 2, "axis" if axis and k == n // 2 else "wide", min(2.6, w - 1.0)))
            u += w
    return windows, columns


def link(length):
    windows = [(length * f, kind, WIDTHS[kind]) for f, kind in ((1 / 6, "flat"), (1 / 2, "arched"), (5 / 6, "flat"))]
    return windows, [(length / 3, False), (2 * length / 3, False)]


def layout(kind, length):
    if kind == "pavilion":
        return module(length, 8.4, 3)
    if kind in ("centre", "front_centre"):
        return module(length, 9.4, 3, axis=True)
    if kind == "end":
        return module(length, 8.4, 5)
    if kind in ("link", "back_link"):
        return link(length)
    return [], []


def attic_top(kind):
    return LINK_ATTIC if kind in ("link", "back_link") else ATTIC


def outline(kind, width, sill, head, crown, u):
    if kind in ("arched", "axis"):
        return kit.opening(width, sill, crown - width / 2, crown, u=u)
    return kit.opening(width, sill, head, head, u=u)


def under_stair(kind, u):
    return kind == "front_centre" and abs(u - C) < 12.6


def body():
    kit.prism(PLAN, 0.0, CORNICE, STONE)
    kit.wall(kit.Loop(PLAN), CORNICE, LINK_ATTIC, 0.6, STONE)
    for line in (
        [(-P, LINK), (-P, FRONT), (-E, FRONT), (-E, BACK), (-P, BACK)],
        [(C, BACK), (P, BACK), (E, BACK), (E, FRONT), (P, FRONT), (P, LINK)],
        [(C, LINK), (C, FRONT), (-C, FRONT), (-C, LINK)],
        [(-C, BACK), (C, BACK)],
    ):
        kit.strip(line, 0.0, 0.6, LINK_ATTIC - 0.01, ATTIC, STONE)


def pedestals(kind, length):
    _, columns = layout(kind, length)
    out = [(0.55, 0.55), (length - 0.55, 0.55)]
    out += [(u, 0.95 if coupled else 0.5) for u, coupled in columns]
    return sorted(out)


def cuts():
    for a, b, kind in FACES:
        with kit.side(a, b) as length:
            windows, _ = layout(kind, length)
            for u, k, width in windows:
                if not under_stair(kind, u):
                    kit.hole(kit.opening(1.2, 1.5, 2.9, 2.9, u=u), 0.5, SHADE, VOID)
                for floor, (sill, head, crown) in enumerate(STOREYS):
                    door = k == "axis" and floor == 0
                    shape = outline(k, width, FLOOR1 + 0.05 if door else sill, head, crown + (0.2 if k == "axis" else 0.0), u)
                    kit.hole(shape, 0.7, SHADE, VOID if door else GLASS)
            top = attic_top(kind)
            marks = pedestals(kind, length)
            for (u0, h0), (u1, h1) in zip(marks, marks[1:]):
                if u1 - h1 - (u0 + h0) > 1.2:
                    kit.hole([(u0 + h0 + 0.35, CORNICE + 0.45), (u1 - h1 - 0.35, CORNICE + 0.45),
                              (u1 - h1 - 0.35, top - 0.45), (u0 + h0 + 0.35, top - 0.45)], 0.2, SHADE, SHADE)


def engaged(u, coupled, z0, z1):
    half = 0.88 if coupled else 0.45
    kit.relief(u - half, u + half, z0, z0 + 0.8, 0.75, STONE)
    for du in (-0.42, 0.42) if coupled else (0.0,):
        kit.cylinder(0.3, z0 + 0.8, z1 - 0.55, STONE, x=u + du, y=0.35, segments=8)
    kit.relief(u - half - 0.05, u + half + 0.05, z1 - 0.55, z1, 0.8, STONE, bottom=True)


def loggia(length):
    for z0, z1, top in ((4.65, 5.05, BAND), (BAND, 12.8, ENT)):
        kit.box(0.0, -0.05, z0, length, 1.75, z1, STONE)
        kit.box(0.0, 1.6, z1, length, 1.75, z1 + 1.0, ROOF)
        for u in (0.7, length / 3, 2 * length / 3, length - 0.7):
            kit.column(u, 1.2, z1, top - z1, 0.32, STONE, segments=8)
    kit.box(0.0, -0.05, ENT, length, 1.75, ENT + 1.0, STONE)


def fronts():
    for a, b, kind in FACES:
        with kit.side(a, b) as length:
            windows, columns = layout(kind, length)
            for u, k, width in windows:
                for sill, head, crown in STOREYS:
                    top = (crown + (0.2 if k == "axis" else 0.0)) if k in ("arched", "axis") else head
                    lift = 0.15 if k in ("arched", "axis") else 0.3
                    kit.relief(u - width / 2 - 0.35, u + width / 2 + 0.35, top + lift, top + lift + 0.4, 0.3, STONE, bottom=True)
            if kind == "link":
                loggia(length)
            else:
                for u, coupled in columns:
                    engaged(u, coupled, FLOOR1, BAND)
                    engaged(u, coupled, FLOOR2, ENT)
                if kind != "plain":
                    for u0, u1 in ((0.0, 0.9), (length - 0.9, length)):
                        kit.relief(u0, u1, FLOOR1, ENT, 0.25, STONE)
            top = attic_top(kind)
            for u, half in pedestals(kind, length):
                kit.relief(u - half, u + half, CORNICE, top + 0.3, 0.15, STONE)


def bands():
    for out, z0, z1 in ((0.3, BASE_BAND, FLOOR1), (0.25, BAND, FLOOR2), (0.3, ENT, ENT + 1.0), (0.8, ENT + 1.0, CORNICE)):
        kit.prism(kit.offset(PLAN, out), z0, z1, STONE)


def roofs():
    kit.hip(-E + 0.6, E - 0.6, BACK + 0.6, LINK - 0.6, CORNICE, 3.5, ROOF)
    for x0, x1 in ((-E, -P), (-C, C), (P, E)):
        kit.hip(x0 + 0.6, x1 - 0.6, BACK + 0.6, FRONT - 0.6, CORNICE, 5.5, ROOF)


def stair():
    landing, foot, deep = 3.2, 12.4, 3.2

    def block():
        kit.box(-landing, FRONT - 0.1, 0.0, landing, FRONT + deep + 0.4, FLOOR1, STONE)

    def passage():
        with kit.side((-landing, FRONT + deep + 0.4), (landing, FRONT + deep + 0.4)) as length:
            kit.hole(kit.opening(2.6, 0.0, 2.5, 3.8, u=length / 2), 2.4, SHADE, VOID)

    kit.carve(block, passage)
    kit.box(-landing, FRONT + deep, FLOOR1, landing, FRONT + deep + 0.4, FLOOR1 + 1.1, STONE)
    n = 14
    run, rise = (foot - landing) / n, FLOOR1 / n
    for s in (-1, 1):
        profile = [(landing, 0.0), (foot, 0.0)]
        for k in range(n):
            profile += [(foot - k * run, (k + 1) * rise), (foot - (k + 1) * run, (k + 1) * rise)]
        profile = [(s * x, z) for x, z in profile]
        kit.prism(profile, FRONT - 0.1, FRONT + deep, STONE, axis="y")
        rail = [(s * landing, FLOOR1), (s * (foot + 0.4), 0.0), (s * (foot + 0.4), 1.1), (s * landing, FLOOR1 + 1.1)]
        kit.prism(rail, FRONT + deep, FRONT + deep + 0.4, STONE, axis="y")
        kit.box(min(s * foot, s * (foot + 0.8)), FRONT - 0.1, 0.0, max(s * foot, s * (foot + 0.8)), FRONT + deep + 0.4, 1.6, STONE)


def urn(x, y, z):
    kit.lathe([(0.3, z), (0.2, z + 0.2), (0.42, z + 0.55), (0.36, z + 0.9), (0.15, z + 1.05), (0.0, z + 1.15)], STONE, x, y, segments=6)


# Inside a frame: a balustrade from x0 to x1 along y = 0, its solid base `base` tall, piers about `pitch` apart.
def balustrade(x0, x1, base, pitch=9.0, urns=True):
    top = base + 1.0
    kit.box(x0, -0.4, 0.0, x1, 0.4, base, STONE)
    kit.box(x0, -0.5, base, x1, 0.5, base + 0.2, STONE)
    kit.box(x0, -0.2, base + 0.2, x1, 0.2, top - 0.2, SHADE)
    kit.box(x0, -0.45, top - 0.2, x1, 0.45, top, STONE)
    n = max(1, round((x1 - x0) / pitch))
    for k in range(n + 1):
        u = x0 + (x1 - x0) * k / n
        kit.box(u - 0.5, -0.5, 0.0, u + 0.5, 0.5, top + 0.4, STONE)
        if urns:
            urn(u, 0.0, top + 0.4)
    posts = max(1, round((x1 - x0) / 2.2))
    for k in range(1, posts):
        u = x0 + (x1 - x0) * k / posts
        kit.box(u - 0.18, -0.3, base + 0.2, u + 0.18, 0.3, top - 0.2, STONE)


QUAY_Y, QUAY_BASE = 42.6, 2.0
QUAY = [(-100.0, -27.0), (-23.0, 23.0), (27.0, 100.0)]


def quay():
    with kit.frame(0.0, QUAY_Y):
        for x0, x1 in QUAY:
            balustrade(x0, x1, QUAY_BASE)
        for x in (-27.0, -23.0, 23.0, 27.0):
            kit.box(x - 0.7, -0.7, 0.0, x + 0.7, 0.7, QUAY_BASE + 2.0, STONE)
            urn(x, 0.0, QUAY_BASE + 2.0)


GATE_W, GATE_D, GATE_H = 4.6, 1.3, 7.8


def gate(x, y, turn, wings):
    with kit.frame(x, y, turn=turn):
        def mass():
            kit.box(-GATE_W, -GATE_D, 0.0, GATE_W, GATE_D, GATE_H, STONE)

        def arch():
            kit.prism(kit.opening(4.2, -0.5, 4.7, 6.8), -GATE_D - 1.0, GATE_D + 1.0, SHADE, axis="y")

        kit.carve(mass, arch)
        for s in (-1, 1):
            for gx in (2.75, 3.95):
                for gy in (-1, 1):
                    kit.column(s * gx, gy * (GATE_D + 0.3), 0.0, GATE_H, 0.33, STONE, segments=8)
        kit.box(-GATE_W - 0.3, -GATE_D - 0.75, GATE_H, GATE_W + 0.3, GATE_D + 0.75, GATE_H + 1.0, STONE)
        kit.box(-GATE_W - 0.6, -GATE_D - 1.0, GATE_H + 1.0, GATE_W + 0.6, GATE_D + 1.0, GATE_H + 1.5, STONE)
        z = GATE_H + 1.5
        kit.box(-GATE_W, -GATE_D - 0.2, z, GATE_W, GATE_D + 0.2, z + 0.2, STONE)
        kit.box(-GATE_W + 0.2, -GATE_D, z + 0.2, GATE_W - 0.2, GATE_D, z + 1.0, SHADE)
        kit.box(-GATE_W, -GATE_D - 0.2, z + 1.0, GATE_W, GATE_D + 0.2, z + 1.2, STONE)
        kit.box(-1.6, -0.6, z, 1.6, 0.6, z + 1.9, STONE)
        for s in (-1, 1):
            for gy in (-1, 1):
                gx, gyy = s * (GATE_W - 0.4), gy * (GATE_D + 0.2)
                kit.box(gx - 0.45, gyy - 0.45, z, gx + 0.45, gyy + 0.45, z + 1.6, STONE)
                kit.needle(gx, gyy, z + 1.6, z + 3.2, 0.4, STONE)
        for x0, x1 in wings:
            balustrade(x0, x1, 1.0, pitch=6.0, urns=False)


kit.carve(body, cuts)
fronts()
bands()
roofs()
stair()
quay()
gate(72.0, 30.0, 0.0, [(-GATE_W - 5.4, -GATE_W), (GATE_W, GATE_W + 14.0)])
gate(-99.0, 16.0, -90.0, [(-GATE_W - 7.4, -GATE_W), (GATE_W, GATE_W + 10.0)])

kit.finish("ciragan_palace")
