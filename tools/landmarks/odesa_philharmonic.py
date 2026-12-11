import kit

WALL, STONE, SHADE, GLASS, TRACERY, ROOF, CAP = "brick_ochre", "concrete", "void", "glass", "marble", "lead", "anthracite"

N, W, E = -25.0, -31.3, 31.4
SW, SE = (23.2, W), (24.4, 27.9)
PLAN = [(N, W), SW, SE, (19.0, 28.0), (19.0, E), (N, E)]
COURT = [(-9.8, 7.8), (17.2, 7.8), (17.2, 19.7), (-9.8, 19.7)]

BASE, WALL_TOP, ARCADE_TOP, PARAPET_TOP = 4.6, 15.4, 17.4, 19.2
CROWN = 0.45

NORTH = [
    ("corner", 0.0, 5.6), ("window", 5.6, 12.6), ("niche", 12.6, 16.0), ("window", 16.0, 23.0),
    ("loggia", 23.0, 35.6), ("window", 35.6, 42.6), ("gate", 42.6, 48.0), ("window", 48.0, 55.0), ("end", 55.0, E - W),
]
WEST = [
    ("portal", 0.0, 8.0), ("rose", 8.0, 16.4), ("window", 16.4, 23.8), ("niche", 23.8, 27.4),
    ("window", 27.4, 34.8), ("window", 34.8, 42.2), ("corner", 42.2, SW[0] - N),
]
FRONTS = [((N, W), (N, E), NORTH), (SW, (N, W), WEST)]

LOGGIA_SPAN, LOGGIA_SPRING, LOGGIA_CROWN, LOGGIA_DEPTH, PYLON = 7.4, 10.6, 14.3, 9.0, 2.6

PAVILIONS = {
    "northwest": (N, -19.0, W, -25.7, 21.0, 2.2),
    "rose": (6.8, 15.2, W, -25.3, 21.0, 2.2),
    "loggia": (N, -14.0, W + 23.0, W + 35.6, 23.4, 5.0),
}
PARAPET_GAPS = {0: [(0.0, 5.6), (23.0, 35.6)], 1: [(8.0, 16.4), (42.2, SW[0] - N)]}


def circle(u, z, r, sides=16):
    return kit.trace(kit.Polygon(r, sides, x=u, y=z))


def window_outer(uc):
    return kit.opening(4.4, 5.8, 10.9, 13.1, u=uc)


def window_inner(uc):
    return kit.opening(3.4, 6.9, 10.9, 12.6, u=uc)


def narrow(uc):
    return kit.opening(1.4, 7.4, 11.0, 11.7, u=uc)


def gate(uc):
    return kit.opening(3.4, -1.0, 2.9, 4.6, u=uc)


def loggia(uc):
    return kit.opening(LOGGIA_SPAN, -1.0, LOGGIA_SPRING, LOGGIA_CROWN, u=uc)


def portal(uc):
    return kit.opening(3.6, -1.0, 6.2, 9.0, u=uc)


def rose_outer(uc):
    return kit.opening(3.8, 6.6, 11.3, 13.2, u=uc)


# Inside a side frame: the jambs and arch of a surround round an opening standing on the ground, open below (kit.surround dips under the sill).
def arch_band(width, spring, crown, u, band, proud):
    inner = kit.opening(width, 0.0, spring, crown, u=u)
    outer = kit.opening(width + 2 * band, 0.0, spring, crown + band * (1.0 if crown - spring <= width / 2 + 1e-6 else 1.3), u=u)
    ring = [inner[1], outer[1]] + outer[2:] + [outer[0], inner[0]] + inner[:1:-1]
    kit.prism(ring, -0.05, proud, STONE, axis="y")


def ground_windows(kind, uc):
    return [(uc - 0.65, uc + 0.65)] if kind == "window" else []


def bay_cuts(kind, u0, u1):
    uc = (u0 + u1) / 2
    if kind == "window":
        kit.hole(window_outer(uc), 0.35, STONE, TRACERY)
        kit.hole(window_inner(uc), 1.2, TRACERY, GLASS)
    elif kind == "niche":
        kit.hole(kit.opening(1.6, 7.2, 11.2, 12.9, u=uc), 0.5, STONE, WALL)
    elif kind in ("corner", "end", "gate"):
        kit.hole(narrow(uc), 0.8, STONE, GLASS)
        kit.hole(circle(uc, 13.3, 0.75), 0.6, STONE, GLASS)
        if kind == "gate":
            kit.hole(gate(uc), 4.0, STONE, SHADE)
    elif kind == "loggia":
        kit.hole(loggia(uc), LOGGIA_DEPTH, STONE, SHADE)
    elif kind == "portal":
        kit.hole(portal(uc), 0.5, STONE, STONE)
        kit.hole(kit.opening(2.4, -1.0, 4.6, 4.6, u=uc), 1.4, STONE, SHADE)
        kit.hole(circle(uc, 6.9, 0.95), 1.0, STONE, GLASS)
        for du in (-2.0, 0.0, 2.0):
            kit.hole(circle(uc + du, 13.6, 0.5, 12), 0.5, STONE, SHADE)
    elif kind == "rose":
        kit.hole(rose_outer(uc), 0.35, STONE, STONE)
        kit.hole(kit.opening(2.6, 7.2, 10.0, 11.3, u=uc), 1.2, STONE, GLASS)
        kit.hole(circle(uc, 12.2, 0.8), 0.9, STONE, GLASS)
    for a, b in ground_windows(kind, uc):
        kit.hole(kit.opening(b - a, 1.4, 3.2, 3.2, u=uc), 0.6, STONE, GLASS)


def quoins(u0, u1, width=0.6):
    kit.relief(u0, u0 + width, BASE, WALL_TOP, 0.2, STONE)
    kit.relief(u1 - width, u1, BASE, WALL_TOP, 0.2, STONE)


def bay_trim(kind, u0, u1):
    uc = (u0 + u1) / 2
    if kind == "window":
        kit.surround(window_outer(uc), 0.55, 0.25, STONE)
        for du in (-0.57, 0.57):
            kit.box(uc + du - 0.12, -1.2, 6.9, uc + du + 0.12, -0.5, 10.9, TRACERY)
        kit.surround(circle(uc, 11.75, 0.45, 12), 0.12, -0.5, TRACERY, back=-1.2)
        kit.relief(uc - 0.4, uc + 0.4, 13.95, 14.75, 0.2, STONE)
    elif kind == "niche":
        kit.prism([(uc - 1.2, 12.7), (uc + 1.2, 12.7), (uc, 14.3)], -0.1, 0.35, STONE, axis="y")
        kit.relief(uc - 1.0, uc + 1.0, 6.6, 7.2, 0.35, STONE, bottom=True)
    elif kind in ("corner", "end", "gate"):
        quoins(u0, u1)
        kit.surround(narrow(uc), 0.3, 0.2, STONE)
        kit.surround(circle(uc, 13.3, 0.75), 0.25, 0.2, STONE)
        if kind == "gate":
            arch_band(3.4, 2.9, 4.6, uc, 0.6, 0.35)
    elif kind == "loggia":
        kit.relief(u0, u0 + PYLON, 0.0, WALL_TOP, 0.8, STONE)
        kit.relief(u1 - PYLON, u1, 0.0, WALL_TOP, 0.8, STONE)
        arch_band(LOGGIA_SPAN, LOGGIA_SPRING, LOGGIA_CROWN, uc, 0.9, 0.6)
    elif kind == "portal":
        quoins(u0, u1, 0.9)
        arch_band(3.6, 6.2, 9.0, uc, 0.7, 0.3)
        kit.relief(u0 + 0.9, u1 - 0.9, 12.6, 14.6, 0.08, STONE)
    elif kind == "rose":
        quoins(u0, u1, 0.9)
        kit.surround(rose_outer(uc), 0.6, 0.25, STONE)


def base_cladding(bays, length):
    full, belt, windows = [], [], []
    for kind, u0, u1 in bays:
        uc = (u0 + u1) / 2
        if kind == "loggia":
            full.append((u0, u1))
            belt.append((u0, u1))
        elif kind == "gate":
            full.append((uc - 2.3, uc + 2.3))
        elif kind == "portal":
            full.append((uc - 2.5, uc + 2.5))
            belt.append((uc - 2.5, uc + 2.5))
        windows += ground_windows(kind, uc)
    for a, b in kit.spans(-0.3, length + 0.3, full + windows):
        kit.relief(a, b, 0.0, BASE, 0.3, STONE)
    for a, b in windows:
        kit.relief(a, b, 0.0, 1.4, 0.3, STONE)
        kit.relief(a, b, 3.2, BASE, 0.3, STONE)
    for a, b in kit.spans(-0.3, length + 0.3, belt):
        kit.relief(a, b, BASE - 0.1, BASE + 0.5, 0.5, STONE, bottom=True)


def body():
    kit.prism(PLAN, 0.0, WALL_TOP, WALL, cap=ROOF)


def cuts():
    for a, b, bays in FRONTS:
        with kit.side(a, b):
            for kind, u0, u1 in bays:
                bay_cuts(kind, u0, u1)
    kit.prism(COURT, -1.0, WALL_TOP + 5.0, STONE)
    with kit.side((N, E), (19.0, E)) as length:
        for k in range(8):
            u = 15.5 + 3.8 * k
            kit.hole(kit.opening(1.3, 1.4, 3.4, 3.4, u=u), 0.6, STONE, GLASS)
            kit.hole(kit.opening(1.6, 7.4, 10.8, 11.6, u=u), 0.7, STONE, GLASS)
    for a, b in (((-9.8, 19.7), (-9.8, 7.8)), ((17.2, 7.8), (17.2, 19.7)), ((-9.8, 7.8), (17.2, 7.8)), ((17.2, 19.7), (-9.8, 19.7))):
        with kit.side(a, b) as length:
            count = max(2, round(length / 4.2))
            for k in range(count):
                u = length * (k + 0.5) / count
                kit.hole(kit.opening(2.4, -1.0, 2.6, 3.8, u=u), 0.9, STONE, SHADE)
                kit.hole(kit.opening(1.4, 6.6, 9.6, 10.3, u=u), 0.6, STONE, GLASS)
                kit.hole(kit.opening(1.2, 11.6, 13.4, 14.0, u=u), 0.6, STONE, GLASS)


def front_trim():
    for a, b, bays in FRONTS:
        with kit.side(a, b) as length:
            base_cladding(bays, length)
            for kind, u0, u1 in bays:
                bay_trim(kind, u0, u1)
            kit.relief(-0.3, length + 0.3, WALL_TOP - 0.6, WALL_TOP, 0.35, STONE, bottom=True)


def crown_line(i, u0, u1):
    if i == 0:
        return kit.Line((N - CROWN, W + u0), (N - CROWN, W + u1))
    return kit.Line((SW[0] - u0, W - CROWN), (SW[0] - u1, W - CROWN))


def crowns():
    for i, (_, _, bays) in enumerate(FRONTS):
        length = bays[-1][2]
        line = crown_line(i, -CROWN, length)
        kit.openings(line, round(line.length / 1.45), WALL_TOP, ARCADE_TOP, 0.85, 15.8, 17.0, STONE, SHADE, depth=0.35, back=0.5, arch=True)
        for a, b in kit.spans(-CROWN, length, PARAPET_GAPS[i]):
            part = crown_line(i, a, b)
            kit.openings(part, max(1, round(part.length / 1.6)), ARCADE_TOP, PARAPET_TOP - 0.35, 0.8, 17.8, 18.6, STONE, SHADE, depth=0.25, back=0.4)
            kit.wall(part, PARAPET_TOP - 0.35, PARAPET_TOP, 0.85, STONE, offset=0.1)


def pavilion(name):
    x0, x1, y0, y1, top, rise = PAVILIONS[name]
    faces = [((x0, y0), (x0, y1)), ((x1, y0), (x0, y0))]

    def stage():
        kit.box(x0, y0, WALL_TOP - 0.1, x1, y1, top, STONE)

    def stage_cuts():
        if name == "loggia":
            return
        for a, b in faces:
            with kit.side(a, b) as length:
                kit.hole(kit.opening(length * 0.55, ARCADE_TOP + 0.2, 19.0, 19.0 + length * 0.275, u=length / 2), 0.9, STONE, SHADE)

    kit.carve(stage, stage_cuts)
    if name == "loggia":
        with kit.side(*faces[0]) as length:
            for du in (-2.6, 2.6):
                kit.relief(length / 2 + du - 0.55, length / 2 + du + 0.55, 18.0, 19.4, 0.2, STONE)
    ring = kit.Loop([(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
    kit.openings(ring, 4 * max(3, round(ring.length / 4 / 1.3)), top, top + 1.3, 0.6, top + 0.25, top + 1.05, STONE, SHADE, depth=0.3, back=0.4, arch=True)
    kit.box(x0 - 0.35, y0 - 0.35, top + 1.3, x1 + 0.35, y1 + 0.35, top + 1.7, STONE)
    kit.hip(x0 - 0.2, x1 + 0.2, y0 - 0.2, y1 + 0.2, top + 1.7, rise, CAP)
    if name == "loggia":
        xm, ym, z = (x0 + x1) / 2, (y0 + y1) / 2, top + 1.7 + rise
        kit.box(xm - 0.8, ym - 0.8, z - 0.6, xm + 0.8, ym + 0.8, z + 1.0, STONE)
        kit.needle(xm, ym, z + 1.0, z + 2.4, 1.1, CAP, sides=4)


def loggia_floor():
    x0, x1, y0, y1, _, _ = PAVILIONS["loggia"]
    ym = (y0 + y1) / 2
    for k in range(8):
        kit.box(N + 0.3 + 0.38 * k, ym - LOGGIA_SPAN / 2 + 0.05, 0.0, N + LOGGIA_DEPTH - 0.05, ym + LOGGIA_SPAN / 2 - 0.05, 0.2 * (k + 1), STONE)


def roofs():
    kit.hip(-22.0, 20.6, -28.4, 5.0, WALL_TOP, 3.8, ROOF)
    kit.hip(-23.6, -9.8, 5.0, 30.0, WALL_TOP, 2.6, ROOF)
    kit.hip(-9.8, 19.0, 19.7, 30.0, WALL_TOP, 2.4, ROOF)
    kit.hip(17.2, 23.0, 5.0, 27.0, WALL_TOP, 1.6, ROOF)


kit.carve(body, cuts)
front_trim()
crowns()
for name in PAVILIONS:
    pavilion(name)
loggia_floor()
roofs()

kit.finish("odesa_philharmonic")
