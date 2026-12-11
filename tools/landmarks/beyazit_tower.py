import math
from contextlib import contextmanager

import kit

STONE, SHADE, VOID, RED, GILT, METAL = "marble", "marble_shade", "void", "brick_red", "gilt", "anthracite"

TAN = math.tan(math.radians(22.5))

BASE_FOOT, BASE_TOP, BASE_Z = 6.4, 5.05, 6.0
BASE_CORNICE, BASE_CORNICE_Z = 5.4, 6.6
BATTER = (BASE_FOOT - BASE_TOP) / BASE_Z
INSCRIPTION = 4

SKIRT = [(4.45, BASE_CORNICE_Z - 0.1), (4.15, 7.5)]
LOWER_BULB = [(4.15, 7.5), (4.3, 8.5), (4.25, 9.8), (3.95, 11.1), (3.65, 12.1), (3.55, 12.6)]
LOWER_RINGS = [(3.55, 12.6), (3.85, 12.7), (3.85, 13.05), (3.65, 13.15), (3.8, 13.25), (3.8, 13.55), (3.55, 13.65)]

SIDES, FACE_TURN = 16, 11.25
SHAFT_FOOT, SHAFT_TOP, SHAFT_Z0, SHAFT_Z1 = 3.6, 3.48, 13.6, 34.3
SLITS = (15.8, 19.0, 22.2, 25.4, 28.4)

RING_B = [(3.5, 31.0), (3.72, 31.1), (3.72, 31.45), (3.56, 31.55), (3.74, 31.65), (3.74, 31.9), (3.5, 32.0)]
RING_A = [(3.48, 34.3), (3.8, 34.4), (3.8, 34.75), (3.62, 34.85), (3.62, 35.2)]
UPPER_BULB = [(3.62, 35.2), (4.1, 35.6), (4.5, 36.3), (4.72, 37.2), (4.75, 38.1), (4.6, 38.9), (4.45, 39.4), (4.5, 39.7)]
LOBES = 16

DRUM_R, DRUM_Z0, DRUM_Z1 = 4.75, 40.4, 44.7
DRUM_RING = [(4.5, 39.7), (4.88, 39.8), (4.88, 40.25), (DRUM_R - 0.3, 40.45)]
WATCH_WINDOWS = 13
EAVES = [(DRUM_R, DRUM_Z1 - 0.05), (5.3, 45.05), (5.45, 45.2), (5.45, 45.55), (5.3, 45.7), (0.0, 45.7)]
TERRACE = 45.7

# (apothem, foot, top, cornice apothem, cornice top, oculus radius); the pedestal under the first storey has no oculi.
PEDESTAL = (3.4, TERRACE, 48.1)
STOREYS = [
    (2.95, 48.1, 51.0, 3.3, 51.7, 0.5),
    (2.55, 51.7, 54.6, 2.95, 55.3, 0.45),
    (2.3, 55.3, 57.9, 2.6, 58.4, 0.4),
]
ROOF_TOP = 59.3
CAGE_R, CAGE_Z0, CAGE_Z1 = 2.1, 58.4, 60.3
MAST_TOP, FINIAL = 64.5, 1.1


def octagon(apothem):
    return kit.trace(kit.Polygon(apothem / math.cos(math.radians(22.5)), 8, start=22.5))


# Inside: u along face k (k eighth turns clockwise from the north face) from its centre, y out of it, z up.
@contextmanager
def face(k, apothem):
    half = apothem * TAN
    with kit.frame(turn=45.0 * k), kit.side((-half, apothem), (half, apothem)), kit.frame(x=half):
        yield


def lobed(profile, depth, count=LOBES, per=6):
    rings = []
    n = count * per
    for r, z in profile:
        points = []
        for i in range(n):
            t = 2 * math.pi * i / n
            s = abs(math.sin(count * t / 2))
            rr = r - depth * (1.0 - min(1.0, 1.6 * s) ** 0.5)
            points.append((rr * math.sin(t), rr * math.cos(t)))
        rings.append((z, points))
    return rings


# A solid on the base's battered face k: an outline (u, z) pushed along the face's normal from o0 to o1; back colours the face at o0 (None: left open).
def battered(k, outline, o0, o1, colour, back=None):
    tilt = math.atan(BATTER)

    def at(u, z, o):
        return (u, BASE_FOOT - BATTER * z + o * math.cos(tilt), z + o * math.sin(tilt))

    normal = (0.0, math.cos(tilt), math.sin(tilt))
    points = list(outline)
    with kit.frame(turn=45.0 * k), kit.welded():
        kit.face([at(u, z, o1) for u, z in points], normal, colour)
        if back:
            kit.face([at(u, z, o0) for u, z in points], tuple(-c for c in normal), back)
        cu = sum(u for u, _ in points) / len(points)
        cz = sum(z for _, z in points) / len(points)
        for (pu, pz), (qu, qz) in zip(points, points[1:] + points[:1]):
            mid = at((pu + qu) / 2, (pz + qz) / 2, 0.0)
            centre = at(cu, cz, 0.0)
            away = tuple(m - c for m, c in zip(mid, centre))
            kit.face([at(pu, pz, o0), at(qu, qz, o0), at(qu, qz, o1), at(pu, pz, o1)], away, colour)


def panel():
    return [(-1.7, 2.2), (1.7, 2.2)] + [(u, z) for u, z in kit.segmental(1.7, -1.7, 4.0, 0.55)]


def roundel(r, z, sides=16):
    return [(r * math.sin(2 * math.pi * i / sides), z + r * math.cos(2 * math.pi * i / sides)) for i in range(sides)]


def base_body():
    rings = [
        (0.0, octagon(BASE_FOOT)),
        (BASE_Z, octagon(BASE_TOP)),
        (BASE_Z, octagon(BASE_CORNICE)),
        (BASE_CORNICE_Z, octagon(BASE_CORNICE)),
    ]
    kit.loft(rings, STONE, cap=STONE, smooth=False, base=STONE)


def base_cuts():
    battered(INSCRIPTION, panel(), -0.25, 0.8, SHADE, back=SHADE)


def base():
    kit.carve(base_body, base_cuts)
    battered(INSCRIPTION, roundel(0.42, 3.95), -0.3, -0.12, GILT)
    kit.lathe(SKIRT, STONE, segments=48)


def lower():
    kit.loft(lobed(LOWER_BULB, 0.28), STONE)
    kit.lathe(LOWER_RINGS, STONE, segments=48)


def radius(z):
    return SHAFT_FOOT + (SHAFT_TOP - SHAFT_FOOT) * (z - SHAFT_Z0) / (SHAFT_Z1 - SHAFT_Z0)


def shaft_body():
    with kit.frame(turn=FACE_TURN):
        kit.lathe([(SHAFT_FOOT, SHAFT_Z0), (SHAFT_TOP, SHAFT_Z1)], STONE, segments=SIDES, smooth=False)


def shaft_cuts():
    apothem = math.cos(math.pi / SIDES)
    for sill in SLITS:
        r = radius(sill) * apothem
        for bearing in (0.0, 90.0, 180.0, 270.0):
            with kit.frame(turn=bearing):
                kit.prism(kit.opening(0.5, sill, sill + 0.95, sill + 1.2), r - 0.45, r + 0.6, VOID, axis="y")


def shaft():
    kit.carve(shaft_body, shaft_cuts)
    with kit.frame(turn=FACE_TURN):
        kit.lathe(RING_B, STONE, segments=SIDES * 2)
        kit.lathe(RING_A, STONE, segments=SIDES * 2)


def upper():
    kit.loft(lobed(UPPER_BULB, 0.22), STONE)
    kit.lathe(DRUM_RING, STONE, segments=64)


def watch_room():
    kit.openings(kit.Arc(DRUM_R), WATCH_WINDOWS, DRUM_Z0, DRUM_Z1, 0.9, 42.3, 44.2, STONE, VOID, depth=0.5, back=0.4, arch=True)
    kit.cylinder(DRUM_R - 0.85, DRUM_Z0, DRUM_Z1, STONE, segments=26)
    kit.ring(DRUM_R - 0.1, DRUM_R + 0.05, 44.33, 44.5, RED, segments=64)
    kit.lathe(EAVES, STONE, segments=64)


def storeys_body():
    apothem, z0, z1 = PEDESTAL
    kit.prism(octagon(apothem), z0 - 0.1, z1, STONE)
    for apothem, z0, z1, _, _, _ in STOREYS:
        kit.prism(octagon(apothem), z0 - 0.1, z1, STONE)


def storeys_cuts():
    apothem, z0, z1 = PEDESTAL
    half = apothem * TAN
    for k in range(8):
        with face(k, apothem):
            kit.hole([(-half + 0.45, z0 + 0.6), (half - 0.45, z0 + 0.6), (half - 0.45, z1 - 0.55), (-half + 0.45, z1 - 0.55)], 0.12, RED, RED)
        for apothem_s, s0, s1, _, _, r in STOREYS:
            with face(k, apothem_s):
                kit.hole(roundel(r, (s0 + s1) / 2, 12), 0.35, SHADE, VOID)


def storeys():
    kit.carve(storeys_body, storeys_cuts)
    apothem, z0, z1 = PEDESTAL
    kit.loft([(z1 - 0.05, octagon(apothem)), (z1 - 0.05, octagon(apothem + 0.12)), (z1 + 0.15, octagon(apothem + 0.12))], STONE, cap=STONE, smooth=False)
    for apothem, s0, s1, cornice, top, r in STOREYS:
        kit.loft(
            [(s1, octagon(apothem)), (s1 + 0.25, octagon(apothem + 0.12)), (top - 0.25, octagon(cornice)), (top, octagon(cornice))],
            STONE,
            cap=STONE,
            smooth=False,
        )
        half = apothem * TAN
        for k in range(8):
            with face(k, apothem):
                kit.surround(roundel(r, (s0 + s1) / 2, 12), 0.15, 0.1, STONE)
                for s in (-1, 1):
                    kit.box(s * (half - 0.05) - 0.17, -0.05, s0, s * (half - 0.05) + 0.17, 0.12, s1, STONE)


def crown():
    top_apothem = STOREYS[-1][3]
    kit.loft([(CAGE_Z0, octagon(top_apothem - 0.1)), (ROOF_TOP, [(0.0, 0.0)] * 8)], STONE, smooth=False)
    for i in range(8):
        t = 2 * math.pi * (i + 0.5) / 8
        x, y = CAGE_R * math.sin(t), CAGE_R * math.cos(t)
        kit.bar((0.8 * x, 0.8 * y, CAGE_Z0 + 0.3), (x, y, CAGE_Z1), 0.1, METAL, sides=4)
    for z in (59.2, CAGE_Z1 - 0.15):
        kit.ring(CAGE_R - 0.12, CAGE_R + 0.06, z, z + 0.15, METAL, segments=24, smooth=False)
    kit.cylinder(0.24, ROOF_TOP - 0.3, MAST_TOP, GILT, segments=8, top=0.13)
    kit.alem(0.0, 0.0, MAST_TOP, FINIAL)


base()
lower()
shaft()
upper()
watch_room()
storeys()
crown()

kit.finish("beyazit_tower")
