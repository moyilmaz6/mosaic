import kit

STEEL, SOFFIT, DECK, STONE = "lead", "lead_shade", "granite", "granite"

SPAN = 1074.0
TOWER = SPAN / 2
ENDS = (-759.0, 798.0)

TOP = 64.0
BOX, WALK, DEPTH = 14.0, 16.7, 3.0
PARAPET, MEDIAN = 1.2, 0.9

LEG_IN, LEG_OUT, LEG_TOP_OUT = 15.0, 21.5, 19.6
LEG_DEPTH, LEG_TOP_DEPTH = 6.0, 4.4
LEG_HEIGHT = 162.0
BEAMS = [(52.0, TOP - DEPTH - 0.2, 5.0), (104.0, 110.0, 3.6), (155.0, LEG_HEIGHT, 4.0)]
HOUSING = (161.0, 165.0, 8.0)

CABLE_X, CABLE_R = 16.2, 0.75
SADDLE, LOW = 163.0, 66.5
PANEL = SPAN / 60
HANGER_R = 0.32

ANCHOR, ANCHOR_HALF, ANCHOR_IN = 32.0, 21.0, 12.0
PIER_X, PIER_HALF, PIER_PITCH = 9.0, 1.75, 50.0


def cable_z(y):
    return LOW + (SADDLE - LOW) * (y / TOWER) ** 2


def tower(y):
    for side in (-1, 1):
        rings = []
        for z, out, depth in ((0.0, LEG_OUT, LEG_DEPTH), (LEG_HEIGHT, LEG_TOP_OUT, LEG_TOP_DEPTH)):
            x0, x1 = sorted((side * LEG_IN, side * out))
            rings.append((z, [(x0, y - depth / 2), (x1, y - depth / 2), (x1, y + depth / 2), (x0, y + depth / 2)]))
        kit.loft(rings, STEEL, cap=STEEL, smooth=False)
        z0, z1, reach = HOUSING
        x0, x1 = sorted((side * (LEG_IN + 0.4), side * (LEG_TOP_OUT - 0.4)))
        kit.box(x0, y - reach, z0, x1, y + reach, z1, STEEL)
    for z0, z1, depth in BEAMS:
        kit.box(-LEG_IN - 0.5, y - depth / 2, z0, LEG_IN + 0.5, y + depth / 2, z1, STEEL)


def deck():
    section = [
        (WALK, TOP), (WALK, TOP - 0.6), (BOX, TOP - 1.0), (BOX - 4.0, TOP - DEPTH),
        (4.0 - BOX, TOP - DEPTH), (-BOX, TOP - 1.0), (-WALK, TOP - 0.6), (-WALK, TOP),
    ]
    kit.prism(section, ENDS[0], ENDS[1], STEEL, axis="y", edges=[STEEL] * 3 + [SOFFIT] + [STEEL] * 3 + [DECK])
    for side in (-1, 1):
        x0, x1 = sorted((side * (WALK - 0.35), side * WALK))
        kit.box(x0, ENDS[0], TOP, x1, ENDS[1], TOP + PARAPET, STEEL)
    kit.box(-0.4, ENDS[0], TOP, 0.4, ENDS[1], TOP + MEDIAN, STEEL)


def piers(y0, y1):
    count = max(1, round(abs(y1 - y0) / PIER_PITCH))
    for k in range(1, count):
        y = y0 + (y1 - y0) * k / count
        for x in (-PIER_X, PIER_X):
            kit.box(x - PIER_HALF, y - PIER_HALF, 0.0, x + PIER_HALF, y + PIER_HALF, TOP - DEPTH + 0.1, STONE)


def anchorage(end, sign):
    y0, y1 = sorted((end, end - sign * ANCHOR))
    kit.box(-ANCHOR_HALF, y0, 0.0, ANCHOR_HALF, y1, TOP, STONE)


def cables():
    ys = [-TOWER + PANEL / 2 * k for k in range(121)]
    for x in (-CABLE_X, CABLE_X):
        path = (
            [(x, ENDS[0] + ANCHOR_IN, TOP - 2.0), (x, -TOWER, SADDLE)]
            + [(x, y, cable_z(y)) for y in ys[1:-1]]
            + [(x, TOWER, SADDLE), (x, ENDS[1] - ANCHOR_IN, TOP - 2.0)]
        )
        kit.tube(path, [CABLE_R] * len(path), STEEL, segments=8)


def hangers():
    for x in (-CABLE_X, CABLE_X):
        for j in range(1, 60):
            y = -TOWER + PANEL * j
            kit.bar((x, y, cable_z(y) - CABLE_R + 0.1), (x, y, TOP + PARAPET - 0.2), HANGER_R, STEEL, sides=6)


for sign, end in ((-1, ENDS[0]), (1, ENDS[1])):
    tower(sign * TOWER)
    piers(sign * (TOWER + LEG_DEPTH / 2), end - sign * ANCHOR)
    anchorage(end, sign)
deck()
cables()
hangers()

kit.finish("bosphorus_bridge")
