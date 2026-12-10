import math
from contextlib import contextmanager

import kit

MARBLE, SHADE, VERDE, ROSE, TILE, VOID = "marble", "marble_shade", "verde_dark", "rose", "tile", "void"

T = math.tan(math.radians(22.5))
FACE = 6.6
PROUD, APOTHEM = 0.6, 1.3
EDGE = FACE + PROUD
CORE = EDGE - APOTHEM
JOIN = CORE - APOTHEM * T - PROUD
BASE_OUT = 0.25
BASE_FACE, BASE_JOIN = FACE + BASE_OUT, JOIN - BASE_OUT * T

BASE_TOP = 12.2
SHAFT_TOP = 78.7
CROWN, CHAMFER = 8.0, 1.2
CORBEL_FOOT = 76.3
TERRACE, PARAPET = 83.6, 84.7
ROOF, ROOF_RISE, ROOF_TOP = 6.3, 4.6, 89.4
MAST_R, MAST_TOP = 0.22, 100.0

BANDS = [
    (0.0, 0.7, MARBLE), (0.7, 1.1, VERDE), (1.1, 5.2, MARBLE), (5.2, 5.6, VERDE), (5.6, 10.4, MARBLE),
    (10.4, 11.0, VERDE), (11.0, BASE_TOP, MARBLE),
]
SHAFT_BANDS = [
    (BASE_TOP, 13.5, VERDE), (13.5, 20.3, MARBLE), (20.3, 20.8, VERDE), (20.8, 27.9, MARBLE), (27.9, 28.4, VERDE),
    (28.4, 41.3, MARBLE), (41.3, 41.8, VERDE), (41.8, 56.0, MARBLE), (56.0, 56.5, VERDE), (56.5, 75.2, MARBLE),
    (75.2, 75.8, VERDE), (75.8, SHAFT_TOP, MARBLE),
]
CORNICES = [(29.2, 29.9), (42.2, 42.9), (56.9, 57.6)]
CROWN_BANDS = [(SHAFT_TOP, 80.4, MARBLE), (80.4, 81.8, VERDE), (81.8, 82.9, MARBLE), (82.9, 83.2, VERDE), (83.2, TERRACE, MARBLE)]

PANELS = [(14.0, 20.0), (21.2, 27.4), (31.0, 40.6), (44.4, 55.2), (58.8, 74.6)]

NICHES = (-3.3, -1.3, 1.3, 3.3)
NICHE_W, NICHE_FRAME = 1.3, 0.8
STATUE_SILL, STATUE_SPRING, STATUE_CROWN, STATUE_TOP = 14.6, 18.8, 19.9, 20.1
BLIND_SILL, BLIND_SPRING, BLIND_CROWN, BLIND_TOP = 21.8, 26.0, 27.1, 27.3

# (sill, spring, crown, gable apex) of the two paired-light storeys.
BIFORE = [(31.6, 36.4, 38.4, 41.0), (45.0, 50.6, 52.8, 55.6)]
BIFORA_U, BIFORA_W, BIFORA_GABLE = 2.05, 2.2, 1.75
TRIFORA = (59.4, 67.0, 70.0, 75.0)
TRIFORA_W, TRIFORA_GABLE = 4.0, 3.4


def corner(k):
    pts = [(JOIN, FACE), (CORE - APOTHEM * T, EDGE), (CORE + APOTHEM * T, EDGE), (EDGE, CORE + APOTHEM * T), (EDGE, CORE - APOTHEM * T), (FACE, JOIN)]
    for _ in range(k):
        pts = [(y, -x) for x, y in pts]
    return pts


SHAFT = [p for k in range(4) for p in corner(k)]
BASE = kit.offset(SHAFT, BASE_OUT)


def crown_plan(half, chamfer):
    pts = [(half - chamfer, half), (half, half - chamfer)]
    out = []
    for _ in range(4):
        out += pts
        pts = [(y, -x) for x, y in pts]
    return out


def rect(u0, u1, z0, z1):
    return [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]


def inlay(points, colour, proud):
    kit.prism(points, -0.05, proud, colour, axis="y")


# Inside: u along face k (k quarter turns clockwise from the +y face) from its centre, y out of it, z up.
@contextmanager
def face(k, plane=FACE, half=JOIN):
    with kit.frame(turn=90.0 * k), kit.side((-half, plane), (half, plane)), kit.frame(x=half):
        yield


def flats():
    a, b = CORE - APOTHEM * T, CORE + APOTHEM * T
    return [((a, EDGE), (b, EDGE)), ((b, EDGE), (EDGE, b)), ((-b, EDGE), (-a, EDGE))]


def gable(u, width, spring, crown, half, apex, band, colour, proud):
    arch = kit.opening(width + 2 * band, spring, spring, crown + band, u=u, steps=5)[2:]
    inlay([(u - half, spring)] + arch[::-1] + [(u + half, spring), (u, apex)], colour, proud)


def window(u, width, sill, spring, crown):
    return kit.opening(width, sill, spring, crown, u=u, steps=5)


def body():
    for z0, z1, colour in BANDS:
        kit.prism(BASE, z0, z1, colour)
    for z0, z1, colour in SHAFT_BANDS:
        kit.prism(SHAFT, z0, z1, colour)


def cuts():
    for k in range(4):
        with face(k):
            for u in NICHES:
                kit.hole(window(u, NICHE_W, STATUE_SILL, STATUE_SPRING, STATUE_CROWN), 0.7, SHADE, VERDE)
            for z0, z1 in ((14.8, 19.8), (22.0, 27.0)):
                kit.hole(rect(-0.25, 0.25, z0, z1), 0.35, SHADE, SHADE)
            for sill, spring, crown, _ in BIFORE:
                for s in (-1, 1):
                    u = s * BIFORA_U
                    kit.hole(window(u, BIFORA_W, sill, spring, crown), 0.3, SHADE, SHADE)
                    for d in (-0.55, 0.55):
                        kit.hole(window(u + d, 0.8, sill, spring - 0.3, spring + 0.7), 1.2, SHADE, VOID)
            sill, spring, crown, _ = TRIFORA
            kit.hole(window(0.0, TRIFORA_W, sill, spring, crown), 0.35, SHADE, SHADE)
            for d in (-1.3, 0.0, 1.3):
                kit.hole(window(d, 1.0, sill, spring - 0.8, spring + 0.4), 1.3, SHADE, VOID)
            kit.hole(kit.trace(kit.Polygon(0.6, 12, y=68.6)), 0.9, SHADE, VOID)
    with face(2, BASE_FACE, BASE_JOIN):
        kit.hole(window(0.0, 1.4, 0.0, 3.6, 4.6), 1.2, SHADE, VOID)


def base_registers():
    for k in range(4):
        with face(k, BASE_FACE, BASE_JOIN):
            for i in range(7):
                u = 1.3 * (i - 3)
                if not (k == 2 and i == 3):
                    kit.surround(rect(u - 0.5, u + 0.5, 1.6, 4.7), 0.14, 0.08, VERDE)
                    hexagon = [(u + 0.45 * math.sin(math.radians(60 * j + 30)), 3.15 + 0.5 * math.cos(math.radians(60 * j + 30))) for j in range(6)]
                    inlay(hexagon, SHADE, 0.14)
                kit.surround(rect(u - 0.5, u + 0.5, 6.0, 10.0), 0.14, 0.08, VERDE)
                inlay(rect(u - 0.5, u + 0.5, 6.0, 10.0), ROSE, 0.06)
                inlay([(u, 7.1), (u + 0.38, 8.0), (u, 8.9), (u - 0.38, 8.0)], MARBLE, 0.12)
            if k == 2:
                kit.surround(window(0.0, 1.4, 0.25, 3.6, 4.6), 0.25, 0.15, MARBLE)
    kit.prism(kit.offset(SHAFT, BASE_OUT + 0.4), BASE_TOP, BASE_TOP + 0.7, MARBLE)


def niche_registers():
    for k in range(4):
        with face(k):
            for u in NICHES:
                h = NICHE_FRAME
                kit.surround(rect(u - h, u + h, STATUE_SILL - 0.2, STATUE_TOP), 0.22, 0.1, VERDE)
                arch = window(u, NICHE_W, STATUE_SPRING, STATUE_SPRING, STATUE_CROWN)[2:]
                inlay([(u - h, STATUE_SPRING)] + arch[::-1] + [(u + h, STATUE_SPRING), (u + h, STATUE_TOP), (u - h, STATUE_TOP)], ROSE, 0.06)
                kit.statue(u, -0.35, STATUE_SILL, 3.4, MARBLE, squash=0.65)
                kit.surround(rect(u - h, u + h, BLIND_SILL - 0.2, BLIND_TOP), 0.22, 0.1, VERDE)
                inlay(window(u, NICHE_W, BLIND_SILL, BLIND_SPRING, BLIND_CROWN), ROSE, 0.08)
    for z0, z1 in CORNICES:
        kit.prism(kit.offset(SHAFT, 0.35), z0, z1, MARBLE)


def window_storeys():
    for k in range(4):
        with face(k):
            for sill, spring, crown, apex in BIFORE:
                for s in (-1, 1):
                    u = s * BIFORA_U
                    kit.box(u - BIFORA_W / 2 - 0.2, -0.05, sill - 0.9, u + BIFORA_W / 2 + 0.2, 0.3, sill, MARBLE)
                    gable(u, BIFORA_W, spring, crown, BIFORA_GABLE + 0.25, apex + 0.45, 0.16, VERDE, 0.06)
                    gable(u, BIFORA_W, spring, crown, BIFORA_GABLE, apex, 0.16, ROSE, 0.12)
                    kit.surround(window(u, BIFORA_W, sill, spring, crown), 0.2, 0.16, MARBLE)
                    inlay(rect(s * 3.95, s * 4.55, sill, apex - 0.4), ROSE, 0.08)
            sill, spring, crown, apex = TRIFORA
            kit.box(-TRIFORA_W / 2 - 0.3, -0.05, sill - 1.0, TRIFORA_W / 2 + 0.3, 0.3, sill, MARBLE)
            gable(0.0, TRIFORA_W, spring, crown, TRIFORA_GABLE + 0.3, apex + 0.5, 0.2, VERDE, 0.06)
            gable(0.0, TRIFORA_W, spring, crown, TRIFORA_GABLE, apex, 0.2, ROSE, 0.12)
            kit.surround(window(0.0, TRIFORA_W, sill, spring, crown), 0.25, 0.18, MARBLE)
            kit.surround(kit.trace(kit.Polygon(0.6, 12, y=68.6)), 0.2, 0.1, MARBLE)
            for s in (-1, 1):
                for z0 in (sill, sill + 4.6, sill + 9.2):
                    inlay(rect(s * 3.75, s * 4.5, z0, z0 + 4.0), ROSE, 0.08)


def buttresses():
    for k in range(4):
        with kit.frame(turn=90.0 * k):
            for a, b in flats():
                with kit.side(a, b) as length:
                    for z0, z1 in PANELS:
                        inlay(rect(0.24, length - 0.24, z0, z1), ROSE, 0.08)


def crown():
    plan = crown_plan(CROWN, CHAMFER)
    inner = CROWN - CHAMFER
    for k in range(4):
        with kit.frame(turn=90.0 * k):
            kit.openings(kit.Line((-inner, CROWN), (inner, CROWN)), 11, CORBEL_FOOT, SHAFT_TOP, 0.78, CORBEL_FOOT, 78.1, MARBLE, SHADE, depth=0.7, back=0.7, arch=True)
            kit.prism([(inner, inner), (CROWN, inner), (inner, CROWN)], CORBEL_FOOT, SHAFT_TOP, MARBLE)
    for z0, z1, colour in CROWN_BANDS:
        kit.prism(plan, z0, z1, colour, cap=SHADE if z1 == TERRACE else None)
    kit.wall(kit.Loop(plan), TERRACE, PARAPET, 0.4, MARBLE)
    kit.hip(-ROOF, ROOF, -ROOF, ROOF, TERRACE, ROOF_RISE, TILE)
    kit.box(-0.55, -0.55, TERRACE + ROOF_RISE - 0.6, 0.55, 0.55, ROOF_TOP, TILE)
    kit.cylinder(MAST_R, ROOF_TOP, MAST_TOP, VOID, segments=6)


kit.carve(body, cuts)
base_registers()
niche_registers()
window_storeys()
buttresses()
crown()

kit.finish("giotto_campanile")
