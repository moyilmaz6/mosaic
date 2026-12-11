import kit

GIRDER, CABLE, DECK, STONE = "steel", "lead", "granite", "granite"

SPAN = 1074.0
TOWER = SPAN / 2
ENDS = (-759.0, 798.0)

TRUE_TOP, TOP = 64.0, 3.0
DROP = TRUE_TOP - TOP
BOX, WALK = 14.0, 16.7
PARAPET, MEDIAN = 1.2, 0.9
RAMP, END_TOP = 40.0, 0.3

LEG_IN = 15.0
LEG_FOOT, LEG_HEAD = (21.5, 6.0), (19.6, 4.4)
LEG_TRUE = 162.0
BEAMS = [(104.0, 110.0, 3.6), (155.0, LEG_TRUE, 4.0)]
HOUSING = (161.0, 165.0, 8.0)

CABLE_X, CABLE_R = 16.2, 0.75
SADDLE, LOW = 163.0 - DROP, 66.5 - DROP
PANEL = SPAN / 60
HANGER_R = 0.32

ANCHOR, ANCHOR_IN, ANCHOR_OUT, ANCHOR_TOP, ANCHOR_IN_Y = 32.0, BOX, 21.0, 6.0, 12.0


def cable_z(y):
    return LOW + (SADDLE - LOW) * (y / TOWER) ** 2


def leg_section(true_z):
    t = true_z / LEG_TRUE
    return tuple(f + (h - f) * t for f, h in zip(LEG_FOOT, LEG_HEAD))


def tower(y):
    for side in (-1, 1):
        rings = []
        for z in (0.0, LEG_TRUE - DROP):
            out, depth = leg_section(z + DROP)
            x0, x1 = sorted((side * LEG_IN, side * out))
            rings.append((z, [(x0, y - depth / 2), (x1, y - depth / 2), (x1, y + depth / 2), (x0, y + depth / 2)]))
        kit.loft(rings, GIRDER, cap=GIRDER, smooth=False)
        z0, z1, reach = HOUSING
        x0, x1 = sorted((side * (LEG_IN + 0.4), side * (LEG_HEAD[0] - 0.4)))
        kit.box(x0, y - reach, z0 - DROP, x1, y + reach, z1 - DROP, GIRDER)
    for z0, z1, depth in BEAMS:
        kit.box(-LEG_IN - 0.5, y - depth / 2, z0 - DROP, LEG_IN + 0.5, y + depth / 2, z1 - DROP, GIRDER)


def rail(x0, x1, y0, y1, height):
    kit.box(x0, y0, TOP, x1, y1, TOP + height, CABLE)
    for end, inner in ((ENDS[0], y0), (ENDS[1], y1)):
        kit.prism([(end, END_TOP), (inner, TOP), (inner, TOP + height), (end, END_TOP + height)], x0, x1, CABLE, axis="x")


def deck():
    y0, y1 = ENDS[0] + RAMP, ENDS[1] - RAMP
    kit.box(-WALK, y0, 0.0, WALK, y1, TOP, GIRDER, top=DECK)
    for end, inner in ((ENDS[0], y0), (ENDS[1], y1)):
        kit.prism([(end, 0.0), (inner, 0.0), (inner, TOP), (end, END_TOP)], -WALK, WALK, GIRDER, axis="x",
                  edges=[GIRDER, GIRDER, DECK, GIRDER])
    for side in (-1, 1):
        rail(*sorted((side * (WALK - 0.35), side * WALK)), y0, y1, PARAPET)
    rail(-0.4, 0.4, y0, y1, MEDIAN)


def anchorage(end, sign):
    y0, y1 = sorted((end, end - sign * ANCHOR))
    for side in (-1, 1):
        x0, x1 = sorted((side * ANCHOR_IN, side * ANCHOR_OUT))
        kit.box(x0, y0, 0.0, x1, y1, ANCHOR_TOP, STONE)


def cables():
    ys = [-TOWER + PANEL / 2 * k for k in range(121)]
    for x in (-CABLE_X, CABLE_X):
        path = (
            [(x, ENDS[0] + ANCHOR_IN_Y, ANCHOR_TOP - 2.0), (x, -TOWER, SADDLE)]
            + [(x, y, cable_z(y)) for y in ys[1:-1]]
            + [(x, TOWER, SADDLE), (x, ENDS[1] - ANCHOR_IN_Y, ANCHOR_TOP - 2.0)]
        )
        kit.tube(path, [CABLE_R] * len(path), CABLE, segments=8)


def hangers():
    for x in (-CABLE_X, CABLE_X):
        for j in range(1, 60):
            y = -TOWER + PANEL * j
            kit.bar((x, y, cable_z(y) - CABLE_R + 0.1), (x, y, TOP + PARAPET - 0.2), HANGER_R, CABLE, sides=6)


for sign, end in ((-1, ENDS[0]), (1, ENDS[1])):
    tower(sign * TOWER)
    anchorage(end, sign)
deck()
cables()
hangers()

kit.finish("bosphorus_bridge")
