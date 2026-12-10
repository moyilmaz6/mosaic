import math

import kit

STONE, SHADE, VOID, ALABASTER, ROOF, TILE, BLUE = "ochre", "ochre_shade", "void", "glass_light", "travertine_shade", "tile", "seat_blue_deep"

AX = 3.2
NAVE_W, NAVE_E, AISLE_W, AISLE_E = 10.6, -4.2, 19.3, -13.2
FRONT, HIERROS_FRONT = 39.4, 45.1
CROSS_Y, TR_FRONT, TR_BACK = -23.5, -15.0, -31.9
APOSTLES_X, PALAU_X = 32.1, -25.8
BAY_LINES = [TR_FRONT, -2.6, 11.45, 25.4, FRONT]
NAVE_TOP, AISLE_TOP, CHAPEL_TOP = 21.0, 13.5, 10.0

CIMBORRIO_R, CIMBORRIO_TOP = 7.86, 38.5

MX, MY, MR, MSTART = 15.35, 52.3, 8.3, -7.2
BELFRY, TERRACE = 40.5, 50.85
GABLE_TURN = 17.5
SLITS = {2: (14.0, 30.0), 5: (20.0, 34.0), 7: (10.0, 26.0)}

APSE_Y, APSE_HALF = -34.5, 7.6
AMBULATORY_Y, AMBULATORY_R, AMBULATORY_TOP = -33.9, 16.6, 14.0
OBRA_R, OBRA_START, OBRA_END, OBRA_DEEP, OBRA_TOP = 31.9, 115.0, 169.5, 2.0, 14.0

DRUM_TOP = 12.4
DOMES = [(23.2, -9.6), (23.2, 4.2), (23.2, 17.9), (23.2, 32.0), (-17.5, -9.3), (-17.5, 4.7), (-17.5, 18.5), (-17.5, 30.5)]

CHAPTER_X, CHAPTER_Y, CHAPTER_TURN, CHAPTER_HALF, CHAPTER_TOP = -31.3, 31.8, -2.6, (8.6, 8.8), 17.0

HX = 3.4
HIERROS = [
    (-6.1, FRONT), (13.5, FRONT), (13.5, 45.4), (9.9, 47.6), (8.8, 46.5), (8.8, 45.9), (8.6, 44.6), (8.1, 43.5),
    (7.2, 42.7), (6.1, 42.4), (0.2, 42.4), (-0.9, 42.7), (-1.9, 43.4), (-2.7, 44.5), (-3.3, 45.8), (-3.4, 46.3),
    (-6.1, HIERROS_FRONT),
]
HIERROS_COLUMNS = [(0.5, 42.3), (6.4, 42.6), (-3.2, 46.0), (-3.05, 45.1), (8.6, 46.0), (8.45, 46.9)]
TOP_X0, TOP_X1, TOP_FRONT, TOP_Z = HX - 4.7, HX + 4.7, 41.7, 30.0

CHAPELS_W = [
    (AISLE_W, TR_FRONT), (26.7, TR_FRONT), (26.7, -14.1), (29.1, -14.1), (29.1, -4.3), (26.5, -4.3), (26.5, -0.9),
    (27.5, 0.3), (27.6, 8.2), (26.4, 9.4), (26.4, 13.4), (29.1, 13.4), (29.1, 23.2), (26.3, 23.2), (26.3, 27.0),
    (27.5, 28.2), (27.5, 36.1), (26.4, 37.2), (AISLE_W, 37.2),
]
CHAPELS_E = [
    (AISLE_E, TR_FRONT), (PALAU_X, TR_FRONT), (-26.4, -6.0), (-27.2, 3.3), (-36.8, 22.6), (-22.4, 22.6),
    (-22.4, 40.9), (-22.1, 43.3), (-19.4, HIERROS_FRONT), (AISLE_E, HIERROS_FRONT),
]
SACRISTY = [(-25.5, TR_BACK), (-13.7, TR_BACK), (-13.7, -45.7), (-10.6, -45.7), (-10.6, -50.4), (-22.3, -50.5), (-25.5, -45.0)]
SACRISTY_LOW = [(-22.3, -50.5), (-6.1, -50.4), (-6.1, -58.0), (-18.1, -57.9)]

ROSE_R, ROSE_Z = 3.22, 17.4
TURRET_X, TURRET_Y = 22.4, -32.2
PINNACLE_X, PINNACLE_Y = -23.8, 33.1


def around(r, bearing, x=0.0, y=0.0):
    t = math.radians(bearing)
    return x + r * math.sin(t), y + r * math.cos(t)


def octagon(r, x, y, start):
    return kit.Polygon(r, 8, start=start, x=x, y=y)


# Face centres (x, y, outward bearing) of a regular polygon whose corners lie on radius r from bearing start.
def facets(r, x, y, start, sides=8):
    apothem = r * math.cos(math.pi / sides)
    for k in range(sides):
        b = start + 180.0 / sides + 360.0 * k / sides
        yield (*around(apothem, b, x, y), b)


def hole(x, y, turn, w, sill, spring, crown, depth=0.9, back=VOID, reveal=SHADE):
    with kit.frame(x, y, turn=turn):
        kit.hole(kit.opening(w, sill, spring, crown, steps=3), depth, reveal, back)


def roundel(x, y, turn, r, z, depth, back, reveal=SHADE):
    with kit.frame(x, y, turn=turn):
        kit.hole(kit.trace(kit.Polygon(r, 16, y=z)), depth, reveal, back)


# A traceried window in a face frame: a shallow pointed recess, `lights` lancets behind stone mullions and a rosette in the head.
def tracery(w, sill, spring, crown, lights, back, depth=0.9):
    kit.hole(kit.opening(w, sill, spring, crown, steps=4), 0.3, SHADE, SHADE)
    bar, margin = 0.35, 0.3
    lw = (w - 2 * margin - (lights - 1) * bar) / lights
    low = spring - 1.0
    for i in range(lights):
        u = -w / 2 + margin + lw / 2 + i * (lw + bar)
        kit.hole(kit.opening(lw, sill + 0.25, low, low + 0.8 * lw, u=u, steps=3), depth, SHADE, back)
    top = low + 0.8 * lw
    r = 0.3 * (crown - top)
    kit.hole(kit.trace(kit.Polygon(r, 12, y=top + 0.12 + r)), depth, SHADE, back)


# A gable frame on a wall face: two raking bars from (+-half, z0) to an apex at z1, `t` wide, standing `proud` out.
def gablet(half, z0, z1, t=0.4, proud=0.3, finial=1.2):
    kit.prism([(-half, z0), (-half + t, z0), (0.0, z1 - t * 1.4), (half - t, z0), (half, z0), (0.0, z1)], -0.05, proud, STONE, axis="y")
    kit.needle(0.0, proud / 2, z1 - 0.2, z1 + finial, 0.3, STONE, sides=4)


def ring_band(r, x, y, start, z, height, inside, outside, colour=STONE):
    kit.sweep(octagon(r, x, y, start), [(-inside, z), (outside, z), (outside, z + height), (-inside, z + height)], colour, closed=True, smooth=False)


def cross(x, y, z, height, t=0.18, colour=VOID):
    kit.box(x - t, y - t, z, x + t, y + t, z + height, colour)
    kit.box(x - 0.3 * height, y - t, z + 0.62 * height, x + 0.3 * height, y + t, z + 0.62 * height + 2 * t, colour)


def obra_path(r=OBRA_R):
    return kit.Arc(r, start=OBRA_START, end=OBRA_END, x=AX, y=CROSS_Y)


def apse_plan():
    c = APSE_HALF * math.tan(math.pi / 8)
    x0, x1 = AX - APSE_HALF, AX + APSE_HALF
    return [(x0, TR_BACK), (x1, TR_BACK), (x1, APSE_Y - c), (AX + c, APSE_Y - APSE_HALF), (AX - c, APSE_Y - APSE_HALF), (x0, APSE_Y - c)]


def ambulatory_plan():
    arc = [around(AMBULATORY_R, 90.0 + 22.5 * k, AX, AMBULATORY_Y) for k in range(9)]
    return [(arc[0][0], TR_BACK)] + arc + [(arc[-1][0], TR_BACK)]


def ring_plan():
    inner = kit.trace(obra_path(OBRA_R - OBRA_DEEP), step=2.0)
    end = around(OBRA_R, OBRA_END, AX, CROSS_Y)
    return [(APOSTLES_X, TR_BACK), (APOSTLES_X, around(OBRA_R, OBRA_START, AX, CROSS_Y)[1])] + inner + [end, (7.1, -55.5), (-6.1, -58.0), (-6.1, -45.0), (AX, TR_BACK)]


def church():
    kit.box(NAVE_E, TR_FRONT - 0.1, 0.0, NAVE_W, FRONT, NAVE_TOP, STONE)
    kit.box(PALAU_X, TR_BACK, 0.0, APOSTLES_X, TR_FRONT, NAVE_TOP, STONE)
    kit.prism(apse_plan(), 0.0, NAVE_TOP, STONE, cap=ROOF)
    kit.prism(kit.trace(octagon(CIMBORRIO_R, AX, CROSS_Y, 22.5)), NAVE_TOP - 1.0, CIMBORRIO_TOP, STONE)
    kit.box(NAVE_W - 0.1, TR_FRONT - 0.1, 0.0, AISLE_W, 37.3, AISLE_TOP, STONE, top=ROOF)
    kit.box(NAVE_W - 0.1, 37.0, 0.0, 24.4, 47.6, AISLE_TOP, STONE, top=ROOF)
    kit.box(AISLE_E, TR_FRONT - 0.1, 0.0, NAVE_E + 0.1, HIERROS_FRONT, AISLE_TOP, STONE, top=ROOF)
    kit.prism(CHAPELS_W, 0.0, CHAPEL_TOP, STONE, cap=ROOF)
    kit.prism(CHAPELS_E, 0.0, CHAPEL_TOP, STONE, cap=ROOF)
    kit.prism(ambulatory_plan(), 0.0, AMBULATORY_TOP, STONE, cap=ROOF)
    kit.prism(ring_plan(), 0.0, CHAPEL_TOP, STONE, cap=ROOF)
    kit.prism(SACRISTY, 0.0, 16.0, STONE, cap=ROOF)
    kit.prism(SACRISTY_LOW, 0.0, 13.0, STONE, cap=ROOF)
    kit.prism(kit.trace(octagon(2.3, TURRET_X, TURRET_Y, 22.5)), 0.0, 22.5, STONE)


def doors():
    for y in (-28.7, -19.0):
        kit.box(APOSTLES_X - 0.1, y - 0.7, 0.0, 34.2, y + 0.7, 19.0, STONE)
    kit.box(APOSTLES_X - 0.1, -28.0, 0.0, 33.3, -19.7, 11.0, STONE)
    kit.prism([(-28.0, 11.0), (-19.7, 11.0), (-23.85, 13.5)], APOSTLES_X - 0.1, 33.3, STONE, axis="x")
    kit.box(-26.6, -28.3, 0.0, PALAU_X + 0.1, -18.6, 7.6, STONE)


def hierros():
    kit.prism(HIERROS, 0.0, NAVE_TOP, STONE, cap=ROOF)
    kit.box(TOP_X0, FRONT - 0.5, NAVE_TOP - 0.5, TOP_X1, TOP_FRONT, TOP_Z, STONE)


def micalet():
    kit.prism(kit.trace(octagon(MR, MX, MY, MSTART)), 0.0, TERRACE, STONE, cap=SHADE)
    with kit.frame(MX, MY, turn=GABLE_TURN):
        kit.box(-1.6, -1.6, TERRACE - 0.1, 1.6, 1.6, 56.4, STONE)
        kit.box(-1.0, -1.0, 56.9, 1.0, 1.0, 59.6, STONE)


def chapter():
    hx, hy = CHAPTER_HALF
    with kit.frame(CHAPTER_X, CHAPTER_Y, turn=CHAPTER_TURN):
        kit.box(-hx, -hy, 0.0, hx, hy, CHAPTER_TOP, STONE)
        kit.box(-hx + 0.35, -hy + 0.35, CHAPTER_TOP, hx - 0.35, hy - 0.35, 18.2, STONE)


def masses():
    church()
    doors()
    hierros()
    micalet()
    chapter()


def micalet_cuts():
    for k, (x, y, b) in enumerate(facets(MR, MX, MY, MSTART)):
        with kit.frame(x, y, turn=b):
            tracery(2.8, 41.6, 46.3, 48.0, 2, VOID, depth=1.2)
            for z in SLITS.get(k, ()):
                kit.hole(kit.opening(0.6, z, z + 1.4, z + 1.7), 0.8, SHADE, VOID)
    for k in range(4):
        with kit.frame(MX, MY, turn=GABLE_TURN + 90.0 * k):
            with kit.frame(y=1.6):
                kit.hole(kit.opening(1.5, 51.6, 54.6, 55.35), 1.2, SHADE, VOID)
            with kit.frame(y=1.0):
                kit.hole(kit.opening(0.8, 57.4, 58.6, 59.0), 0.8, SHADE, VOID)


def cimborrio_cuts():
    for x, y, b in facets(CIMBORRIO_R, AX, CROSS_Y, 22.5):
        with kit.frame(x, y, turn=b):
            tracery(4.4, 24.6, 27.6, 29.6, 3, ALABASTER)
            tracery(4.7, 31.6, 35.2, 37.4, 3, ALABASTER)


def church_cuts():
    for y0, y1 in zip(BAY_LINES, BAY_LINES[1:]):
        y = (y0 + y1) / 2
        hole(NAVE_W, y, 90.0, 3.2, 15.0, 18.6, 20.3)
        hole(NAVE_E, y, 270.0, 3.2, 15.0, 18.6, 20.3)
    for x in (15.0, 24.5, -8.7, -18.5):
        hole(x, TR_FRONT, 0.0, 3.2, 15.0, 18.4, 20.2)
    for x in (-8.0, -19.6):
        hole(x, TR_BACK, 180.0, 3.0, 16.6, 19.0, 20.4)
    c = APSE_HALF * math.tan(math.pi / 8)
    side = (TR_BACK + APSE_Y - c) / 2
    for x, y, b in ((AX, APSE_Y - APSE_HALF, 180.0), (AX + APSE_HALF, side, 90.0), (AX - APSE_HALF, side, 270.0)):
        hole(x, y, b, 1.8, 15.2, 18.4, 19.3, depth=0.8)
    for b in (135.0, 225.0):
        x, y = around(APSE_HALF, b, AX, APSE_Y)
        hole(x, y, b, 1.8, 15.2, 18.4, 19.3, depth=0.8)
    for y in (-38.0, -44.0):
        hole(-25.5, y, 270.0, 1.6, 9.0, 12.0, 12.6, depth=0.6)
    for x in (-15.0, -9.0):
        hole(x, -57.95, 180.0, 1.6, 6.0, 9.0, 9.6, depth=0.6)
    hole(28.0, TR_BACK, 180.0, 2.6, 12.5, 16.5, 18.0)
    hole((AISLE_E + NAVE_E) / 2 - 1.0, HIERROS_FRONT, 0.0, 2.4, 6.0, 10.0, 11.6)


def door_cuts():
    y = (-28.0 - 19.7) / 2
    hole(33.3, y, 90.0, 7.2, 0.0, 6.4, 10.6, depth=0.5, back=SHADE)
    hole(33.3, y, 90.0, 5.8, 0.0, 6.2, 9.8, depth=1.1, back=SHADE)
    hole(33.3, y, 90.0, 4.2, 0.0, 5.8, 8.6, depth=2.3)
    roundel(APOSTLES_X, -23.85, 90.0, ROSE_R + 0.38, ROSE_Z, 0.35, SHADE)
    roundel(APOSTLES_X, -23.85, 90.0, ROSE_R, ROSE_Z, 0.9, VOID)
    y = (-28.3 - 18.6) / 2
    hole(-26.6, y, 270.0, 7.0, 0.0, 3.6, 7.1, depth=0.55, back=SHADE)
    hole(-26.6, y, 270.0, 5.6, 0.0, 3.6, 6.4, depth=1.2, back=SHADE)
    hole(-26.6, y, 270.0, 3.6, 0.0, 3.4, 5.2, depth=2.4)
    hole(PALAU_X, -23.45, 270.0, 2.0, 10.0, 16.5, 18.3, depth=0.8)


def hierros_cuts():
    hole(HX, 42.4, 0.0, 5.0, 0.0, 7.0, 9.5, depth=0.5, back=SHADE)
    hole(HX, 42.4, 0.0, 3.6, 0.0, 6.5, 8.3, depth=2.2)
    for x, y, b in ((-1.9, 43.4, 45.0), (8.2, 43.4, -45.0)):
        hole(x, y, b, 1.5, 2.6, 7.4, 8.15, depth=0.7, back=SHADE)
        hole(x, y, b, 1.4, 12.6, 17.0, 17.7, depth=0.7, back=SHADE)
    hole(HX, 42.4, 0.0, 2.2, 12.4, 16.6, 17.7, depth=0.9)
    with kit.frame(HX, TOP_FRONT, turn=0.0):
        kit.hole(kit.trace(kit.Ellipse(1.4, 1.9, y=24.0), step=0.5), 1.0, SHADE, VOID)
        kit.hole([(-2.2, 26.4), (2.2, 26.4), (2.2, 29.4), (-2.2, 29.4)], 0.35, SHADE, SHADE)


def chapter_cuts():
    hx, hy = CHAPTER_HALF
    with kit.frame(CHAPTER_X, CHAPTER_Y, turn=CHAPTER_TURN), kit.frame(y=hy):
        kit.hole(kit.opening(6.4, 6.2, 11.0, 14.8, steps=4), 0.9, SHADE, SHADE)
        kit.hole(kit.trace(kit.Polygon(1.9, 16, y=12.0)), 1.4, SHADE, VOID)
        for u in (-1.6, 1.6):
            kit.hole(kit.opening(0.9, 7.2, 9.6, 10.2, u=u), 1.2, SHADE, VOID)


def cuts():
    micalet_cuts()
    cimborrio_cuts()
    church_cuts()
    door_cuts()
    hierros_cuts()
    chapter_cuts()


def roofs():
    kit.gable(NAVE_E, NAVE_W, TR_FRONT, FRONT - 0.5, NAVE_TOP, 1.6, STONE, ROOF)
    kit.prism([(TR_BACK, NAVE_TOP), (TR_FRONT, NAVE_TOP), (CROSS_Y, NAVE_TOP + 1.6)], PALAU_X + 0.4, APOSTLES_X - 0.4, STONE, axis="x", edges=[STONE, ROOF, ROOF])
    for x0, y0, x1, y1 in ((NAVE_E, TR_FRONT, NAVE_W, FRONT), (PALAU_X, TR_BACK, APOSTLES_X, TR_FRONT)):
        kit.prism(kit.offset([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], 0.35), NAVE_TOP - 0.6, NAVE_TOP, STONE)
    kit.prism([(TR_BACK, NAVE_TOP), (TR_FRONT, NAVE_TOP), (CROSS_Y - 0.35, 24.2)], PALAU_X - 0.2, PALAU_X + 0.6, STONE, axis="x")
    kit.prism([(-28.5, NAVE_TOP), (-19.2, NAVE_TOP), (-23.85, 24.6)], APOSTLES_X - 0.6, APOSTLES_X + 0.2, STONE, axis="x")
    kit.prism([(-26.9, 7.3), (PALAU_X, 7.3), (PALAU_X, 8.4)], -28.6, -18.3, STONE, axis="y", edges=[STONE, STONE, TILE])


def cimborrio():
    ring_band(CIMBORRIO_R, AX, CROSS_Y, 22.5, 30.4, 0.8, 0.3, 0.35)
    ring_band(CIMBORRIO_R, AX, CROSS_Y, 22.5, 23.7, 0.5, 0.3, 0.3)
    ring_band(CIMBORRIO_R, AX, CROSS_Y, 22.5, CIMBORRIO_TOP, 0.8, 0.6, 0.5)
    for k in range(8):
        b = 22.5 + 45.0 * k
        with kit.frame(AX, CROSS_Y, turn=b):
            kit.box(-0.45, CIMBORRIO_R - 0.5, 23.7, 0.45, CIMBORRIO_R + 0.45, CIMBORRIO_TOP, STONE)
            kit.pinnacle(0.0, CIMBORRIO_R - 0.05, CIMBORRIO_TOP + 0.8, CIMBORRIO_TOP + 1.8, CIMBORRIO_TOP + 3.6, 0.9, STONE, spikes=False)
    for x, y, b in facets(CIMBORRIO_R, AX, CROSS_Y, 22.5):
        with kit.frame(x, y, turn=b):
            gablet(3.0, 34.6, CIMBORRIO_TOP - 0.1, finial=0.0)
            gablet(2.6, 27.0, 30.3, t=0.35, finial=0.0)
    kit.needle(AX, CROSS_Y, CIMBORRIO_TOP + 0.8, CIMBORRIO_TOP + 2.0, CIMBORRIO_R - 0.3, ROOF)
    kit.cylinder(0.35, CIMBORRIO_TOP + 1.8, CIMBORRIO_TOP + 3.0, STONE, AX, CROSS_Y, segments=8)
    cross(AX, CROSS_Y, CIMBORRIO_TOP + 3.0, 2.4, t=0.2)


def micalet_top():
    ring_band(MR, MX, MY, MSTART, BELFRY - 0.4, 0.5, 0.3, 0.25)
    ring_band(MR, MX, MY, MSTART, TERRACE - 0.6, 0.6, 0.3, 0.45)
    for k in range(8):
        b = MSTART + 45.0 * k
        with kit.frame(MX, MY, turn=b):
            kit.box(-0.3, MR - 0.35, 0.0, 0.3, MR + 0.2, BELFRY - 0.4, STONE)
            kit.box(-0.4, MR - 0.4, BELFRY, 0.4, MR + 0.35, TERRACE - 0.6, STONE)
            kit.pinnacle(0.0, MR - 0.15, TERRACE + 1.4, TERRACE + 2.2, TERRACE + 4.0, 0.8, STONE, spikes=False)
    for x, y, b in facets(MR, MX, MY, MSTART):
        with kit.frame(x, y, turn=b):
            gablet(1.8, 46.0, TERRACE - 0.8, t=0.35, finial=0.0)
    parapet = octagon(MR - 0.2, MX, MY, MSTART)
    kit.openings(parapet, 40, TERRACE, TERRACE + 1.4, 0.6, TERRACE + 0.35, TERRACE + 1.05, STONE, VOID, depth=0.2, back=0.15)
    with kit.frame(MX, MY, turn=GABLE_TURN):
        for sx in (1, -1):
            for sy in (1, -1):
                kit.box(sx * 1.2, sy * 1.2, TERRACE, sx * 1.85, sy * 1.85, 56.4, STONE)
        kit.box(-1.85, -1.85, 56.4, 1.85, 1.85, 56.9, STONE)
        kit.box(-1.2, -1.2, 59.6, 1.2, 1.2, 59.95, STONE)
        kit.dome(1.05, 59.95, 1.0, STONE, segments=12, steps=4)
        kit.cylinder(0.12, 60.9, 61.5, VOID, segments=6)
        kit.blob(0.28, 0.28, VOID, z=61.6, segments=8, steps=4)
        cross(0.0, 0.0, 61.8, 1.4, t=0.12)


def hierros_front():
    for i, (x, y) in enumerate(HIERROS_COLUMNS):
        kit.column(x, y, 0.0, 10.6, 0.5, STONE, segments=10)
        kit.column(x, y, 11.4, 9.0, 0.42, STONE, segments=10)
    kit.prism(kit.offset(HIERROS, 0.35), 10.6, 11.4, STONE)
    kit.prism(kit.offset(HIERROS, 0.4), 20.4, 21.0, STONE)
    for x in (0.5, 6.3):
        kit.column(x, 42.0, 21.0, 8.4, 0.36, STONE, segments=8)
    for s in (1, -1):
        edge = HX + s * 4.7
        kit.prism([(edge, 21.0), (edge + s * 2.6, 21.0), (edge + s * 2.4, 21.9), (edge + s * 0.9, 23.0), (edge, 26.5)], FRONT - 0.5, 41.2, STONE, axis="y")
        kit.statue(HX + s * 8.6, 44.0, 21.0, 2.4, STONE, segments=6)
    kit.prism(kit.segmental(TOP_X0 - 0.3, TOP_X1 + 0.3, TOP_Z, 1.5), FRONT - 0.5, TOP_FRONT + 0.4, STONE, axis="y")
    kit.box(HX - 1.1, 40.2, 31.2, HX + 1.1, 41.6, 32.8, STONE)
    kit.blob(0.5, 0.5, STONE, HX, 40.9, 33.3, segments=10, steps=4)
    cross(HX, 40.9, 33.7, 2.6)
    for s in (1, -1):
        kit.statue(HX + s * 3.6, 41.2, TOP_Z, 1.8, STONE, segments=6)
    with kit.frame(HX, TOP_FRONT, turn=0.0):
        kit.surround(kit.trace(kit.Ellipse(1.4, 1.9, y=24.0), step=0.5), 0.35, 0.25, STONE)


def apostles():
    for y in (-28.7, -19.0):
        kit.pinnacle(33.2, y, 19.0, 21.6, 25.8, 1.3, STONE)
    with kit.frame(APOSTLES_X, -23.85, turn=90.0):
        kit.surround([(-3.8, 13.6), (3.8, 13.6), (3.8, 20.6), (-3.8, 20.6)], 0.35, 0.3, STONE)
        star = [around(ROSE_R - 0.15, a, 0.0, ROSE_Z) for a in (0.0, 120.0, 240.0, 60.0, 180.0, 300.0)]
        for tri in (star[:3], star[3:]):
            for (u0, z0), (u1, z1) in zip(tri, tri[1:] + tri[:1]):
                kit.bar((u0, -0.5, z0), (u1, -0.5, z1), 0.2, STONE, sides=4)
        gablet(3.6, NAVE_TOP, 24.6, t=0.45, proud=0.35)


def buttresses():
    for y in BAY_LINES[1:-1]:
        for s, nave, aisle, out in ((1, NAVE_W, AISLE_W, 26.4), (-1, NAVE_E, AISLE_E, -22.0)):
            a0, a1 = nave + s * 1.4, aisle - s * 1.4
            mid, half = (a0 + a1) / 2, abs(a1 - a0) / 2
            arc = [(mid - s * half * math.cos(math.pi * i / 8), AISLE_TOP + half * math.sin(math.pi * i / 8)) for i in range(9)]
            outline = [(nave, AISLE_TOP), (a0, AISLE_TOP)] + arc[1:-1] + [(a1, AISLE_TOP), (aisle, AISLE_TOP), (aisle, CHAPEL_TOP), (out, CHAPEL_TOP), (out, 11.4), (aisle, 14.9), (nave, NAVE_TOP - 0.4)]
            kit.prism(outline, y - 0.65, y + 0.65, STONE, axis="y")


def domes():
    for x, y in DOMES:
        kit.prism(kit.trace(octagon(4.0, x, y, 22.5)), CHAPEL_TOP, DRUM_TOP, STONE, cap=STONE)
        profile = [(3.8 * math.cos(math.pi / 2 * i / 6), DRUM_TOP + 3.3 * math.sin(math.pi / 2 * i / 6)) for i in range(7)]
        kit.dome(3.8, DRUM_TOP, 3.3, BLUE, x, y, segments=24, steps=6)
        kit.ribs(profile[:-1], 8, 0.28, 0.12, STONE, x, y, start=22.5)
        kit.cylinder(0.55, DRUM_TOP + 3.1, DRUM_TOP + 4.2, STONE, x, y, segments=8)
        kit.cap(0.75, DRUM_TOP + 4.2, 0.5, BLUE, x, y, segments=8, steps=3)
        kit.needle(x, y, DRUM_TOP + 4.65, DRUM_TOP + 5.6, 0.2, STONE, sides=4)


def obra_nova():
    path = obra_path()
    kit.openings(path, 9, 0.0, 5.6, 1.4, 1.5, 4.3, STONE, VOID, depth=0.6, back=OBRA_DEEP - 0.6, arch=True)
    kit.openings(path, 9, 5.6, 10.0, 2.3, 6.4, 9.3, STONE, VOID, depth=1.4, back=OBRA_DEEP - 1.4, arch=True)
    kit.openings(path, 9, 10.0, OBRA_TOP, 2.4, 10.6, 13.3, STONE, VOID, depth=1.6, back=OBRA_DEEP - 1.6, arch=True)
    for z in (5.5, 9.9):
        kit.wall(path, z, z + 0.35, OBRA_DEEP + 0.3, STONE, offset=0.3)
    kit.wall(path, OBRA_TOP, OBRA_TOP + 0.5, OBRA_DEEP + 0.4, STONE, offset=0.4)
    kit.colonnade(path, 10, 10.0, 3.5, 0.24, STONE, offset=0.15, segments=8)
    kit.colonnade(path, 10, 5.9, 3.8, 0.24, STONE, offset=0.15, segments=8)


def chapter_top():
    hx, hy = CHAPTER_HALF
    with kit.frame(CHAPTER_X, CHAPTER_Y, turn=CHAPTER_TURN):
        kit.box(-hx - 0.3, -hy - 0.3, CHAPTER_TOP - 0.5, hx + 0.3, hy + 0.3, CHAPTER_TOP, STONE)
        kit.hip(-hx - 0.2, hx + 0.2, -hy - 0.2, hy + 0.2, 18.2, 3.3, TILE)
        with kit.frame(y=hy):
            kit.surround(kit.opening(6.4, 6.2, 11.0, 14.8, steps=4), 0.35, 0.25, STONE)
    kit.prism(kit.trace(octagon(1.15, PINNACLE_X, PINNACLE_Y, 22.5)), CHAPTER_TOP - 1.0, 19.6, STONE)
    kit.needle(PINNACLE_X, PINNACLE_Y, 19.6, 25.0, 1.25, STONE)


def turret():
    ring_band(2.3, TURRET_X, TURRET_Y, 22.5, 22.5, 0.6, 0.3, 0.3)
    kit.needle(TURRET_X, TURRET_Y, 23.1, 30.0, 2.3, STONE)
    for cx, cy in kit.trace(octagon(2.35, TURRET_X, TURRET_Y, 22.5)):
        kit.needle(cx, cy, 23.1, 24.4, 0.3, STONE, sides=4)


kit.carve(masses, cuts)
roofs()
cimborrio()
micalet_top()
hierros_front()
apostles()
buttresses()
domes()
obra_nova()
chapter_top()
turret()

kit.finish("valencia_cathedral")
