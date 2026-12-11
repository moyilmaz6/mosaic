import math

import kit

STONE, SHADE, VOID, LEAD, GILT, BRICK, FLUE = "travertine", "travertine_shade", "void", "granite", "gilt", "brick", "travertine"
COS8 = math.cos(math.radians(22.5))

GATE_FRONT, GATE_BACK, GATE_X0, GATE_X1 = -83.4, -66.5, -36.0, 6.0
GATE_AXIS, TOWERS, TOWER_Y, TOWER_R = -18.9, (-28.1, -9.7), -83.9, 2.7
WALL_TOP, MERLON_TOP, BAND = 10.6, 12.6, (9.6, 10.6)
CORE_TOP = 9.0
TOWER_TOP, CORBEL, LOFT, EAVE, CONE, FINIAL = 14.6, (14.6, 15.4), 17.4, 17.6, 26.3, 28.0
CANOPY = (-38.0, 6.0, -66.5, -59.5)
CANOPY_COLUMNS, COLUMN_TOP, CANOPY_EAVE, CANOPY_RISE, CANOPY_OVER = 12, 5.2, 6.0, 1.7, 1.4

WEST_RANGE = (-81.8, -36.0, -80.3, -74.1)
EAST_RANGE = ((6.0, 39.0, -91.7, -75.0), (39.0, 51.3, -82.2, -75.0))
RANGE_TOP = 7.0

COURT_FACE, PORTICO, HALLS_BACK, KITCHEN_Y0, KITCHEN_Y1, HALLS_Y1 = 44.2, 48.4, 55.8, -74.9, 81.8, 86.3
PORTICO_TOP, PORTICO_RISE, HALLS_TOP = 6.0, 1.2, 8.6
NORTH_BAR = (51.1, 81.8, 81.8, 90.0)
OUTER = ((60.6, 81.7, -24.4, 81.8), (68.3, 81.7, -83.2, -24.4))
OUTER_TOP = 8.6
CELLS, HOOD_R, HOOD_TOP, FLUE_R, FLUE_TOP = 20, 3.4, 12.0, 1.0, 17.8

DIVAN = (-56.4, -44.8, 26.0, 60.1)
DIVAN_WING = (-62.6, -56.4, 26.0, 33.2)
PORCH_X, PORCH_Y, PORCH_TOP = -40.4, 21.6, 5.6
JUSTICE = (-60.58, 37.64, 4.2)
SHAFT_TOP, LANTERN_HALF, LANTERN_TOP, SPIRE_R, SPIRE_TOP, JUSTICE_FINIAL = 18.0, 3.6, 25.2, 3.4, 34.0, 35.6

COLONNADE_AT, COLONNADE_TURN, COLONNADE_LENGTH, COLONNADE_DEPTH, COLONNADE_TOP = (-73.71, -46.72), 5.72, 70.5, 6.1, 5.2


def octagon(apothem, x=0.0, y=0.0):
    return kit.Polygon(apothem / COS8, 8, start=22.5, x=x, y=y)


def finial(x, y, z, height):
    s = height / 3.0
    profile = [(0.16, 0.0), (0.16, 0.2), (0.42, 0.3), (0.45, 0.42), (0.2, 0.55), (0.16, 0.65), (0.34, 0.75), (0.35, 0.85), (0.12, 0.95), (0.0, 1.0)]
    kit.lathe([(r * s, z + f * height) for r, f in profile], GILT, x, y, segments=10)


# A porch of `count` round arches cut `depth` deep into a band on the line a..b (outside on the left), its back in shade.
def porch(a, b, count, top, width, head, depth, colour=STONE):
    kit.openings(kit.Line(a, b), count, 0.0, top, width, 0.0, head, colour, SHADE, depth=depth, back=0.3, arch=True)


# The same porch with pointed arches, `depth` deep, their springing at `spring`.
def pointed(a, b, count, top, width, spring, crown, depth, colour=STONE):
    def band():
        kit.strip([a, b], -depth - 0.3, 0.0, 0.0, top, colour)

    def arches():
        with kit.side(a, b) as length:
            for k in range(count):
                kit.hole(kit.opening(width, -0.5, spring, crown, u=(k + 0.5) * length / count), depth, SHADE, SHADE)

    kit.carve(band, arches)


def gate_body():
    kit.box(GATE_X0, GATE_FRONT, 0.0, GATE_X1, GATE_FRONT + 3.0, WALL_TOP, STONE)
    kit.box(GATE_X0 - 2.3, GATE_FRONT + 2.9, 0.0, GATE_X1 + 0.3, GATE_BACK, CORE_TOP, STONE)
    for x in TOWERS:
        kit.prism(kit.trace(octagon(TOWER_R, x, TOWER_Y)), 0.0, TOWER_TOP, STONE)


def gate_cuts():
    with kit.side((GATE_X1, GATE_FRONT), (GATE_X0, GATE_FRONT)):
        u = GATE_X1 - GATE_AXIS
        kit.hole(kit.opening(6.8, -0.5, 5.6, 8.2, u=u), 1.6, SHADE, SHADE)
        kit.hole(kit.opening(2.8, -0.5, 3.6, 4.6, u=u), 3.6, SHADE, VOID)


def gate_top():
    with kit.side((GATE_X1, GATE_FRONT), (GATE_X0, GATE_FRONT)) as length:
        kit.box(0.0, -0.05, BAND[0], length, 0.45, BAND[1], STONE)
        kit.box(0.0, -0.05, 6.3, length, 0.15, 6.6, STONE)
    kit.box(GATE_X0, GATE_FRONT - 0.45, WALL_TOP, GATE_X1, GATE_FRONT + 2.0, WALL_TOP + 0.4, STONE)
    kit.merlons(kit.Line((GATE_X1, GATE_FRONT - 0.45), (GATE_X0, GATE_FRONT - 0.45)), 1.34, WALL_TOP + 0.4, MERLON_TOP - WALL_TOP - 0.4, 1.0, 0.9, STONE)
    kit.hip(GATE_X0 - 2.3, GATE_X1 + 0.3, GATE_FRONT + 3.0, GATE_BACK, CORE_TOP, 2.2, LEAD)
    for x in TOWERS:
        kit.prism(kit.trace(octagon(TOWER_R + 0.12, x, TOWER_Y)), BAND[0] - 0.1, BAND[0] + 0.25, STONE)
        kit.prism(kit.trace(octagon(TOWER_R, x, TOWER_Y)), CORBEL[0] - 0.01, CORBEL[0] + 0.4, STONE)
        kit.prism(kit.trace(octagon(TOWER_R + 0.35, x, TOWER_Y)), CORBEL[0] + 0.4, LOFT - 1.6, STONE)
        kit.openings(octagon(TOWER_R + 0.35, x, TOWER_Y), 8, LOFT - 1.6, LOFT, 0.6, LOFT - 1.4, LOFT - 0.3, STONE, VOID, depth=0.3, back=0.4, arch=True)
        kit.prism(kit.trace(octagon(TOWER_R + 0.6, x, TOWER_Y)), LOFT, EAVE, STONE)
        with kit.frame(x, TOWER_Y, turn=22.5):
            kit.lathe([(TOWER_R / COS8 + 0.75, EAVE), (TOWER_R + 0.2, EAVE + 2.0), (0.9, CONE - 2.0), (0.0, CONE)], LEAD, segments=8, smooth=False)
        finial(x, TOWER_Y, CONE - 0.3, FINIAL - CONE + 0.3)


def canopy():
    x0, x1, y0, y1 = CANOPY
    kit.colonnade(kit.Line((x0 + 0.5, y1 - 0.5), (x1 - 0.5, y1 - 0.5)), CANOPY_COLUMNS, 0.0, COLUMN_TOP, 0.28, STONE)
    kit.box(x0, y0, COLUMN_TOP, x1, y1, CANOPY_EAVE, STONE)
    o = CANOPY_OVER
    kit.box(x0 - o, y0, CANOPY_EAVE - 0.25, x1 + o, y1 + o, CANOPY_EAVE, LEAD)
    kit.hip(x0 - o, x1 + o, y0, y1 + o, CANOPY_EAVE, CANOPY_RISE, LEAD)


def ranges():
    x0, x1, y0, y1 = WEST_RANGE
    kit.box(x0, y0, 0.0, x1, y1 - 2.9, 6.0, STONE)
    porch((x0, y1), (x1, y1), 11, 6.0, 2.8, 4.2, 2.6)
    kit.hip(x0 - 0.5, x1, y0 - 0.5, y1 + 0.6, 6.0, 1.4, LEAD)
    for x0, x1, y0, y1 in EAST_RANGE:
        kit.box(x0, y0, 0.0, x1, y1 - 3.3, RANGE_TOP, BRICK)
        kit.hip(x0 - 0.4, x1 + 0.4, y0 - 0.4, y1 + 0.6, RANGE_TOP, 2.0, LEAD)
    porch((EAST_RANGE[0][0], -75.0), (COURT_FACE, -75.0), 9, RANGE_TOP, 3.0, 4.8, 3.0, BRICK)


# A kitchen bay's hood: a lead octagonal pyramid on the roof and its tall plastered chimney with a dark mouth.
def flue(x, y, z):
    with kit.frame(x, y, turn=22.5):
        kit.lathe([(HOOD_R, z), (HOOD_R - 0.3, z + 0.5), (1.1, HOOD_TOP), (0.0, HOOD_TOP)], LEAD, segments=8, smooth=False)
    kit.lathe([(FLUE_R, HOOD_TOP - 0.6), (FLUE_R, FLUE_TOP - 0.45), (FLUE_R + 0.15, FLUE_TOP - 0.45), (FLUE_R + 0.15, FLUE_TOP, VOID), (0.0, FLUE_TOP)], FLUE, x, y, segments=12)


def kitchens_body():
    kit.box(PORTICO - 0.1, KITCHEN_Y0, 0.0, HALLS_BACK, HALLS_Y1, HALLS_TOP, BRICK, top=LEAD)
    kit.box(NORTH_BAR[0], NORTH_BAR[2], 0.0, NORTH_BAR[1], NORTH_BAR[3], OUTER_TOP, BRICK, top=LEAD)
    for x0, x1, y0, y1 in OUTER:
        kit.box(x0, y0, 0.0, x1, y1, OUTER_TOP, BRICK, top=LEAD)


def kitchens_cuts():
    with kit.side((81.7, NORTH_BAR[3]), (81.7, -83.2)) as length:
        for k in range(CELLS):
            kit.hole(kit.opening(1.4, 3.4, 5.4, 6.1, u=(k + 0.5) * length / CELLS), 0.6, SHADE, VOID)
    with kit.side((HALLS_BACK, HALLS_Y1), (HALLS_BACK, KITCHEN_Y0)) as length:
        for k in range(CELLS):
            kit.hole(kit.opening(1.6, 4.6, 6.4, 7.2, u=(k + 0.5) * length / CELLS), 0.5, SHADE, VOID)


def kitchens():
    kit.carve(kitchens_body, kitchens_cuts)
    pointed((COURT_FACE, KITCHEN_Y0), (COURT_FACE, KITCHEN_Y1), 40, PORTICO_TOP, 3.1, 3.4, 5.2, PORTICO - COURT_FACE - 0.3, BRICK)
    kit.lean_to(COURT_FACE - 0.6, PORTICO, KITCHEN_Y0 - 0.3, KITCHEN_Y1 + 0.3, PORTICO_TOP, PORTICO_RISE, BRICK, LEAD, "-x")
    step = (KITCHEN_Y1 - KITCHEN_Y0) / CELLS
    for k in range(CELLS):
        flue((PORTICO + HALLS_BACK) / 2, KITCHEN_Y0 + (k + 0.5) * step, HALLS_TOP)
    step = (NORTH_BAR[3] - OUTER[1][2]) / CELLS
    for k in range(CELLS):
        y = OUTER[1][2] + (k + 0.5) * step
        flue((OUTER[0][0] if y > OUTER[0][2] else OUTER[1][0]) + 4.0, y, OUTER_TOP)


def divan():
    x0, x1, y0, y1 = DIVAN
    kit.box(x0, y0, 0.0, x1, y1, PORCH_TOP, STONE)
    wx0, wx1, wy0, wy1 = DIVAN_WING
    kit.box(wx0, wy0, 0.0, wx1 + 0.1, wy1, PORCH_TOP, STONE)
    pointed((PORCH_X, y1), (PORCH_X, PORCH_Y), 9, PORCH_TOP, 3.4, 3.1, 4.9, PORCH_X - x1 - 0.3)
    pointed((PORCH_X, PORCH_Y), (wx0, PORCH_Y), 6, PORCH_TOP, 3.0, 3.1, 4.9, wy0 - PORCH_Y - 0.3)
    kit.hip(x0 - 1.0, PORCH_X + 1.0, PORCH_Y - 1.0, y1 + 0.4, PORCH_TOP, 2.6, LEAD)
    kit.hip(wx0 - 1.0, x0 + 1.0, PORCH_Y - 1.0, wy1, PORCH_TOP, 2.0, LEAD)


def justice_body():
    cx, cy, h = JUSTICE
    kit.box(cx - h, cy - h, 0.0, cx + h, cy + h, SHAFT_TOP, STONE)


def justice_cuts():
    cx, cy, h = JUSTICE
    corners = [(cx - h, cy - h), (cx + h, cy - h), (cx + h, cy + h), (cx - h, cy + h)]
    for a, b in zip(corners, corners[1:] + corners[:1]):
        with kit.side(b, a) as length:
            for z in (9.5, 13.5):
                kit.hole(kit.opening(1.0, z, z + 1.6, z + 1.6, u=length / 2), 0.4, SHADE, VOID)


def justice_top():
    cx, cy, h = JUSTICE
    kit.box(cx - h - 0.4, cy - h - 0.4, SHAFT_TOP, cx + h + 0.4, cy + h + 0.4, SHAFT_TOP + 0.5, STONE)
    rail = kit.Loop([(cx - h - 0.2, cy - h - 0.2), (cx + h + 0.2, cy - h - 0.2), (cx + h + 0.2, cy + h + 0.2), (cx - h - 0.2, cy + h + 0.2)])
    kit.wall(rail, SHAFT_TOP + 0.5, SHAFT_TOP + 1.4, 0.3, STONE)
    l = LANTERN_HALF
    z0 = SHAFT_TOP + 0.5

    def lantern():
        kit.box(cx - l, cy - l, z0, cx + l, cy + l, LANTERN_TOP, STONE, top=LEAD)

    def windows():
        corners = [(cx - l, cy - l), (cx + l, cy - l), (cx + l, cy + l), (cx - l, cy + l)]
        for a, b in zip(corners, corners[1:] + corners[:1]):
            with kit.side(b, a) as length:
                kit.hole(kit.opening(1.7, z0 + 1.3, LANTERN_TOP - 2.2, LANTERN_TOP - 1.35, u=length / 2), 0.5, SHADE, VOID)

    kit.carve(lantern, windows)
    for turn in (0.0, 90.0, 180.0, 270.0):
        with kit.frame(cx, cy, turn=turn):
            for u in (-1.55, 1.55, -l + 0.1, l - 0.1):
                kit.cylinder(0.24, z0, LANTERN_TOP - 0.4, STONE, u, -l - 0.15, segments=8)
            kit.box(-l - 0.3, -l - 0.45, LANTERN_TOP - 0.45, l + 0.3, l + 0.3, LANTERN_TOP, STONE)
            arc = kit.segmental(-l - 0.3, l + 0.3, LANTERN_TOP, 1.2, steps=8)
            kit.prism(arc, -l - 0.45, -l + 0.6, STONE, axis="y")
    with kit.frame(cx, cy, turn=22.5):
        kit.lathe([(SPIRE_R, LANTERN_TOP), (SPIRE_R - 0.25, LANTERN_TOP + 0.6), (0.0, SPIRE_TOP)], LEAD, segments=8, smooth=False)
    finial(cx, cy, SPIRE_TOP - 0.3, JUSTICE_FINIAL - SPIRE_TOP + 0.3)


def colonnade():
    with kit.frame(*COLONNADE_AT, turn=COLONNADE_TURN):
        porch((0.0, COLONNADE_LENGTH), (0.0, 0.0), 17, COLONNADE_TOP, 3.0, 4.2, COLONNADE_DEPTH - 0.6)
        kit.hip(-COLONNADE_DEPTH, 0.6, -0.4, COLONNADE_LENGTH + 0.4, COLONNADE_TOP, 1.5, LEAD)


kit.carve(gate_body, gate_cuts)
gate_top()
canopy()
ranges()
kitchens()
divan()
kit.carve(justice_body, justice_cuts)
justice_top()
colonnade()

kit.finish("topkapi_second_court")
