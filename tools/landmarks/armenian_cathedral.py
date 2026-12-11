import math

import kit

WALL, STONE, ROOF, DARK, GREEN, GLASS, GOLD = "stucco_pale", "limestone", "lead", "anthracite", "copper_dark", "glass", "gold"
SHADE = STONE

AX = 0.45
CN, CS, CW, CE = -6.0, 6.9, 1.0, 15.5
CY = (CW + CE) / 2
CORE_EAVES, CORE_RISE, ARM_HALF, ARM_RIDGE = 10.0, 1.6, 4.0, 13.8

NN, NS, NW = AX - 4.85, AX + 4.85, -10.0
NAVE_EAVES, NAVE_RIDGE = 10.6, 14.6
WING_X0, WING_X1, WING_Y0 = 0.0, 8.0, -20.4
WING_EAVES, WING_RISE = 8.6, 2.6
SAC_X0, SAC_MID, SAC_Y1 = -9.1, 3.0, 17.0
HOUSE_EAVES, HOUSE_RISE, SAC_EAVES, SAC_RISE = 9.0, 1.6, 6.0, 1.8
GAL_X1, GAL_Y0, GAL_Y1, GAL_OPEN0, GAL_OPEN1 = 10.0, -1.0, 17.6, 1.6, 16.6
GAL_EAVES, GAL_HIGH = 5.0, 7.6

DRUM_R, DRUM_Z0, DRUM_WIN, DRUM_TOP, CONE_RISE = 3.0, 10.0, 14.4, 18.8, 2.1
APSE_R, APSE_TOP, APSE_ROOF = 3.4, 9.6, 2.0
SIDE_R, SIDE_TOP, SIDE_ROOF, SIDE_DX = 1.6, 7.6, 1.4, 4.95

TOWER = (26.42, 25.83, -5.8)
T_HALF, T_LOWER, T_BAND = 4.45, 12.4, 0.5
T_CORE, T_TURRET, T_EAVES, T_CORNICE = 3.3, 1.15, 24.2, 0.55


def arched(width, sill, crown, u):
    return kit.opening(width, sill, crown - width / 2, crown, u=u, steps=6)


def spread(lo, hi, count):
    return [lo + (hi - lo) * (k + 0.5) / count for k in range(count)]


# A gilt cross `height` tall from z on (x, y), its arm across y.
def cross(x, y, z, height):
    t = 0.12
    kit.box(x - t, y - t, z, x + t, y + t, z + height, GOLD)
    kit.box(x - t, y - 0.3 * height, z + 0.62 * height, x + t, y + 0.3 * height, z + 0.62 * height + 2 * t, GOLD)


def body():
    kit.box(CN, CW, 0.0, CS, CE, CORE_EAVES, WALL)
    kit.prism([(CY - ARM_HALF, CORE_EAVES - 0.2), (CY + ARM_HALF, CORE_EAVES - 0.2), (CY, ARM_RIDGE)], CN, CS, WALL, axis="x", edges=[WALL, ROOF, ROOF])
    kit.gable(AX - ARM_HALF, AX + ARM_HALF, CW, CE, CORE_EAVES - 0.2, ARM_RIDGE - CORE_EAVES + 0.2, WALL, ROOF)
    kit.box(NN, NW, 0.0, NS, CW + 0.2, NAVE_EAVES, WALL)
    kit.gable(NN, NS, NW, CW + 0.2, NAVE_EAVES, NAVE_RIDGE - NAVE_EAVES, WALL, ROOF)
    kit.box(WING_X0, WING_Y0, 0.0, WING_X1, NW + 0.2, WING_EAVES, WALL)
    kit.box(SAC_X0, NW, 0.0, NN + 0.2, SAC_MID, HOUSE_EAVES, WALL)
    kit.box(SAC_X0, SAC_MID - 0.2, 0.0, CN + 0.2, SAC_Y1, SAC_EAVES, WALL)


def cuts():
    with kit.side((NS, CW), (NS, NW)) as length:
        for u in (3.4, 7.8):
            kit.hole(arched(1.7, 4.2, 9.0, u), 0.7, SHADE, GLASS)
    with kit.side((SAC_X0, NW), (SAC_X0, SAC_MID)):
        for u in spread(0.0, SAC_MID - NW, 4):
            for sill in (2.0, 5.6):
                kit.hole(kit.opening(1.0, sill, sill + 1.5, sill + 1.5, u=u), 0.5, SHADE, GLASS)
    with kit.side((SAC_X0, SAC_MID), (SAC_X0, SAC_Y1)):
        for u in spread(0.0, SAC_Y1 - SAC_MID, 4):
            kit.hole(arched(1.1, 2.2, 4.6, u), 0.5, SHADE, GLASS)
    with kit.side((CS, CE), (CS, CW)) as length:
        kit.hole(arched(1.5, 8.0, 11.0, CE - CY), 0.7, SHADE, GLASS)
    with kit.side((CN, CW), (CN, CE)):
        kit.hole(arched(1.5, 9.2, 11.8, CY - CW), 0.7, SHADE, GLASS)
    with kit.side((AX - ARM_HALF, CE), (AX + ARM_HALF, CE)) as length:
        kit.hole(arched(0.9, 12.1, 13.0, length / 2), 0.5, SHADE, GLASS)
    with kit.side((NS, NW), (NN, NW)) as length:
        kit.hole(arched(1.4, 10.8, 13.0, length / 2), 0.6, SHADE, GLASS)
    with kit.side((WING_X1, NW), (WING_X1, WING_Y0)):
        for u in spread(0.0, NW - WING_Y0, 3):
            kit.hole(arched(1.3, 4.6, 7.2, u), 0.5, SHADE, GLASS)
    with kit.side((WING_X1, WING_Y0), (WING_X0, WING_Y0)) as length:
        kit.hole(arched(2.4, 0.0, 4.0, length / 2), 1.2, SHADE, GLASS)
    with kit.side((SAC_X0, SAC_Y1), (CN, SAC_Y1)) as length:
        roundel = kit.trace(kit.Polygon(0.75, 16, x=length / 2, y=4.6))
        kit.hole(roundel, 0.5, SHADE, GLASS)


def roofs():
    kit.hip(CN - 0.25, CS + 0.25, CW, CE + 0.25, CORE_EAVES, CORE_RISE, ROOF)
    kit.hip(WING_X0 - 0.25, WING_X1 + 0.25, WING_Y0 - 0.25, NW + 0.6, WING_EAVES, WING_RISE, ROOF)
    kit.lean_to(SAC_X0 - 0.3, NN + 0.2, NW - 0.25, SAC_MID, HOUSE_EAVES, HOUSE_RISE, WALL, ROOF, "-x")
    kit.lean_to(SAC_X0 - 0.3, CN + 0.2, SAC_MID, SAC_Y1 + 0.25, SAC_EAVES, SAC_RISE, WALL, ROOF, "-x")
    for x, s in ((NN, -1), (NS, 1)):
        x0, x1 = sorted((x, x + s * 0.3))
        kit.box(x0, NW - 0.3, NAVE_EAVES - 0.35, x1, CW, NAVE_EAVES, WALL)
    finial(AX, NW, NAVE_RIDGE)


# The stone pier on the nave's west gable: a block, a pyramid cap and the cross.
def finial(x, y, z):
    kit.box(x - 0.45, y - 0.45, z - 1.0, x + 0.45, y + 0.45, z + 1.0, STONE)
    kit.box(x - 0.55, y - 0.55, z + 1.0, x + 0.55, y + 0.55, z + 1.25, STONE)
    kit.needle(x, y, z + 1.25, z + 2.4, 0.5, STONE, sides=4)
    cross(x, y, z + 2.3, 1.3)


def gallery():
    path = kit.Line((GAL_X1, GAL_OPEN1), (GAL_X1, GAL_OPEN0))
    kit.openings(path, 5, 0.0, GAL_EAVES, 2.3, 0.0, 3.9, WALL, SHADE, depth=3.0, back=0.1, arch=True, segments=8)
    for y0, y1 in ((GAL_Y0, GAL_OPEN0), (GAL_OPEN1, GAL_Y1)):
        kit.box(CS - 0.1, y0, 0.0, GAL_X1, y1, GAL_EAVES, WALL)
    kit.lean_to(CS - 0.1, GAL_X1 + 0.3, GAL_Y0 - 0.3, GAL_Y1 + 0.3, GAL_EAVES, GAL_HIGH - GAL_EAVES, WALL, ROOF, "+x")


def apse(x, r, top, rise):
    path = kit.Arc(r, start=-90.0, end=90.0, x=x, y=CE)
    count = 5 if r > 2.5 else 3
    kit.openings(path, count, 0.0, top, 1.0 if r > 2.5 else 0.6, 1.0, top - 1.6, STONE, STONE, depth=0.35, back=0.8, arch=True)
    kit.wall(path, 0.0, 0.7, 1.4, STONE, offset=0.12)
    kit.sweep(path, [(-1.0, top), (0.3, top), (0.3, top + 0.4), (-1.0, top + 0.4)], STONE, closed=True)
    half = [(x + (r + 0.35) * math.sin(math.radians(a)), CE + (r + 0.35) * math.cos(math.radians(a))) for a in range(-90, 91, 10)]
    kit.loft([(top + 0.4, half + [(x, CE - 0.6)]), (top + 0.4 + rise, [(x, CE)] * len(half) + [(x, CE - 0.6)])], ROOF)


def drum():
    ring = kit.Polygon(DRUM_R, 12)
    with kit.frame(AX, CY):
        kit.prism(kit.trace(ring), DRUM_Z0, DRUM_WIN, STONE)
        kit.openings(ring, 12, DRUM_WIN, DRUM_TOP, 0.62, DRUM_WIN + 0.8, DRUM_TOP - 0.9, STONE, GLASS, depth=0.35, back=0.6, arch=True)
        kit.prism(kit.trace(kit.Polygon(DRUM_R + 0.25, 12)), DRUM_TOP, DRUM_TOP + 0.4, STONE)
    kit.lathe([(DRUM_R + 0.45, DRUM_TOP + 0.4), (0.0, DRUM_TOP + 0.4 + CONE_RISE)], GREEN, AX, CY, segments=12, smooth=False)
    top = DRUM_TOP + 0.4 + CONE_RISE
    kit.lathe([(0.0, top - 0.2), (0.3, top), (0.0, top + 0.6)], GOLD, AX, CY, segments=10)
    cross(AX, CY, top + 0.5, 1.6)


def tower_body():
    kit.box(-T_HALF, -T_HALF, 0.0, T_HALF, T_HALF, T_LOWER, WALL)
    kit.box(-T_HALF - 0.2, -T_HALF - 0.2, T_LOWER, T_HALF + 0.2, T_HALF + 0.2, T_LOWER + T_BAND, STONE)
    kit.box(-T_CORE, -T_CORE, T_LOWER + T_BAND, T_CORE, T_CORE, T_EAVES, WALL)


def tower_cuts():
    for a, b in (((T_HALF, T_HALF), (T_HALF, -T_HALF)), ((-T_HALF, -T_HALF), (-T_HALF, T_HALF))):
        with kit.side(a, b) as length:
            kit.hole(arched(3.0, 0.0, 4.6, length / 2), 2.0, SHADE, GLASS)
    for a, b in (((T_HALF, T_HALF), (T_HALF, -T_HALF)), ((-T_HALF, -T_HALF), (-T_HALF, T_HALF)), ((-T_HALF, T_HALF), (T_HALF, T_HALF)), ((T_HALF, -T_HALF), (-T_HALF, -T_HALF))):
        with kit.side(a, b) as length:
            kit.hole(arched(1.5, 8.2, 11.0, length / 2), 0.6, SHADE, GLASS)
    for a, b in (((T_CORE, T_CORE), (T_CORE, -T_CORE)), ((-T_CORE, -T_CORE), (-T_CORE, T_CORE)), ((-T_CORE, T_CORE), (T_CORE, T_CORE)), ((T_CORE, -T_CORE), (-T_CORE, -T_CORE))):
        with kit.side(a, b) as length:
            kit.hole(arched(1.7, 15.8, 21.8, length / 2), 0.7, SHADE, GLASS)


def tower_dress():
    for sx in (-1, 1):
        for sy in (-1, 1):
            for k in range(6):
                z0 = 0.4 + k * 2.0
                w = 1.1 if k % 2 else 0.75
                x0, y0 = sx * T_HALF, sy * T_HALF
                kit.box(min(x0, x0 - sx * w), min(y0 - sy * 0.08, y0 + sy * 0.08), z0, max(x0, x0 - sx * w), max(y0 - sy * 0.08, y0 + sy * 0.08), z0 + 1.0, STONE)
                kit.box(min(x0 - sx * 0.08, x0 + sx * 0.08), min(y0, y0 - sy * w), z0, max(x0 - sx * 0.08, x0 + sx * 0.08), max(y0, y0 - sy * w), z0 + 1.0, STONE)
            x, y = sx * T_CORE, sy * T_CORE
            kit.cylinder(T_TURRET, T_LOWER + T_BAND, T_EAVES + 2.0, WALL, x, y, segments=20)
            for z in (T_LOWER + 5.6, T_EAVES - 0.1):
                kit.cylinder(T_TURRET + 0.15, z, z + 0.35, STONE, x, y, segments=20)
            kit.cylinder(T_TURRET + 0.12, T_EAVES + 2.0, T_EAVES + 2.3, STONE, x, y, segments=20)
            onion(x, y, T_EAVES + 2.3, 0.95, 2.2, 1.2)
    kit.box(-T_CORE - 0.3, -T_CORE - 0.3, T_EAVES, T_CORE + 0.3, T_CORE + 0.3, T_EAVES + T_CORNICE, STONE)
    z = T_EAVES + T_CORNICE
    kit.hip(-T_CORE - 0.3, T_CORE + 0.3, -T_CORE - 0.3, T_CORE + 0.3, z, 2.4, DARK)
    lantern = kit.Polygon(1.55, 8, start=22.5)
    kit.prism(kit.trace(lantern), z + 1.0, z + 2.6, DARK)
    kit.openings(lantern, 8, z + 2.6, z + 5.0, 0.6, z + 2.9, z + 4.6, DARK, GLASS, depth=0.3, back=0.5, arch=True)
    kit.prism(kit.trace(kit.Polygon(1.8, 8, start=22.5)), z + 5.0, z + 5.3, DARK)
    onion(0.0, 0.0, z + 5.3, 1.45, 2.4, 1.8)
    top = z + 5.3 + 2.4 + 1.8
    kit.lathe([(0.0, top - 0.3)] + [(0.36 * math.sin(math.pi * i / 6), top + 0.06 - 0.36 * math.cos(math.pi * i / 6)) for i in range(1, 6)] + [(0.0, top + 0.42)], GOLD, segments=12)
    cross(0.0, 0.0, top + 0.35, 1.8)


ONION = [(1.0, 0.0), (1.12, 0.2), (1.08, 0.42), (0.82, 0.66), (0.45, 0.86), (0.2, 1.0)]


# A dark sheet onion r wide and `height` tall from z, drawn out into a spike `spike` long.
def onion(x, y, z, r, height, spike):
    kit.lathe([(r * a, z + height * b) for a, b in ONION] + [(0.07, z + height + spike), (0.0, z + height + spike + 0.05)], DARK, x, y, segments=20)


kit.carve(body, cuts)
roofs()
gallery()
apse(AX, APSE_R, APSE_TOP, APSE_ROOF)
for s in (-1, 1):
    apse(AX + s * SIDE_DX, SIDE_R, SIDE_TOP, SIDE_ROOF)
drum()
with kit.frame(TOWER[0], TOWER[1], turn=TOWER[2]):
    kit.carve(tower_body, tower_cuts)
    tower_dress()

kit.finish("armenian_cathedral")
