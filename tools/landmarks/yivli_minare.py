import math

import kit

STONE, SHADE, VOID, TILE, BRICK, LEAD, GILT = "travertine", "travertine_shade", "void", "brick_red", "brick_red", "lead", "gilt"

HALL_X, HALL_Y = 13.05, 7.15
HALL_CX = -0.05
EAVES, CORNICE = 7.8, 7.45
BAYS_X, BAYS_Y = (-8.7, 0.0, 8.7), (-3.575, 3.575)
DOOR_Y = (-2.44, -0.41)
DOME_SKIRT, DOME_R, DOME_FOOT, DOME_RISE = 3.55, 3.4, 8.3, 2.6

MX, MY = -21.03, 2.87
BASE_HALF, BASE_STONE, CHAMFER, BASE_TOP = 2.55, 5.0, 8.0, 9.4
DRUM_APOTHEM, DRUM_TOP = 2.45, 12.6
COLLAR_R, COLLAR_TOP = 2.2, 13.9
FLUTES, FOOT = 8, 14.6
SHAFT_R0, SHAFT_R1, SHAFT_TOP = 2.1, 1.95, 27.7
CORBEL_TOP, PARAPET_R, PARAPET_TOP = 29.85, 2.22, 30.85
PETEK_R, PETEK_TOP = 1.3, 33.6
CONE_R, CONE_TOP = 1.45, 37.4


def rect(u0, u1, z0, z1):
    return [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]


def arch(u, width, sill, spring):
    return kit.opening(width, sill, spring, spring + width * 0.62, u=u)


def hall_faces():
    x0, x1, y0, y1 = HALL_CX - HALL_X, HALL_CX + HALL_X, -HALL_Y, HALL_Y
    return {
        "qibla": ((x0, y1), (x1, y1)),
        "end": ((x1, y1), (x1, y0)),
        "court": ((x1, y0), (x0, y0)),
        "minaret": ((x0, y0), (x0, y1)),
    }


def hall_plan():
    return [(HALL_CX - HALL_X, -HALL_Y), (HALL_CX + HALL_X, -HALL_Y), (HALL_CX + HALL_X, HALL_Y), (HALL_CX - HALL_X, HALL_Y)]


def hall_body():
    kit.prism(hall_plan(), 0.0, EAVES, STONE, cap=TILE)


def hall_cuts():
    for name, (a, b) in hall_faces().items():
        with kit.side(a, b) as length:
            if name in ("qibla", "court"):
                for bay in BAYS_X:
                    u = length / 2 + (bay if name == "qibla" else -bay)
                    kit.hole(arch(u, 0.8, 5.0, 6.0), 0.7, SHADE, VOID)
                    for s in (-1, 1):
                        kit.hole(rect(u + s * 1.9 - 0.5, u + s * 1.9 + 0.5, 1.3, 2.9), 0.6, SHADE, VOID)
            else:
                for bay in BAYS_Y:
                    u = length / 2 + (bay if name == "end" else -bay)
                    kit.hole(arch(u, 0.8, 5.0, 6.0), 0.7, SHADE, VOID)
                if name == "minaret":
                    u = sum(DOOR_Y) / 2 + HALL_Y
                    kit.hole(kit.opening(1.6, 0.0, 2.6, 3.4, u=u), 0.9, SHADE, VOID)


def hall_trim():
    kit.wall(kit.Loop(hall_plan()), CORNICE, EAVES + 0.05, 0.2, STONE, offset=0.15)


def dome_profile(x, y):
    radius = (DOME_R * DOME_R + DOME_RISE * DOME_RISE) / (2 * DOME_RISE)
    centre = DOME_FOOT + DOME_RISE - radius
    start = math.asin(DOME_R / radius)
    steps = 10
    curve = [(radius * math.sin(start * (1 - i / steps)), centre + radius * math.cos(start * (1 - i / steps))) for i in range(steps + 1)]
    kit.lathe([(DOME_SKIRT, EAVES - 0.05)] + curve, TILE, x, y, segments=32)


def domes():
    for bx in BAYS_X:
        for by in BAYS_Y:
            dome_profile(HALL_CX + bx, by)


# The minaret's lobed section: `FLUTES` half-round flutes on a core, crests on radius r, the first flute facing +y.
def fluted(r, per=10):
    lobe = 0.295 * r
    c = r - lobe
    half = math.pi / FLUTES
    cusp = c * math.cos(half) + math.sqrt(lobe * lobe - (c * math.sin(half)) ** 2)
    points = []
    for k in range(FLUTES):
        t = 2 * math.pi * k / FLUTES
        cx, cy = c * math.sin(t), c * math.cos(t)
        ends = []
        for a in (t - half, t + half):
            px, py = cusp * math.sin(a), cusp * math.cos(a)
            ends.append(math.atan2(py - cy, px - cx))
        a0, a1 = ends
        while a0 < a1:
            a0 += 2 * math.pi
        for i in range(per):
            a = a0 + (a1 - a0) * i / per
            points.append((MX + cx + lobe * math.cos(a), MY + cy + lobe * math.sin(a)))
    return points


def square(h):
    return [(MX - h, MY - h), (MX + h, MY - h), (MX + h, MY + h), (MX - h, MY + h)]


def octagon(apothem):
    return kit.Polygon(apothem / math.cos(math.pi / 8), 8, start=22.5, x=MX, y=MY)


def base():
    corner = square(BASE_HALF)
    eight = kit.trace(octagon(BASE_HALF))
    ring = [min(corner, key=lambda p: math.dist(p, q)) for q in eight]
    kit.loft([(0.0, ring, STONE), (BASE_STONE, ring, BRICK), (CHAMFER, ring, BRICK), (BASE_TOP, eight)], BRICK, cap=STONE, smooth=False)


def drum_body():
    kit.prism(kit.trace(octagon(DRUM_APOTHEM)), BASE_TOP - 0.05, DRUM_TOP - 0.05, BRICK)


def drum_cuts():
    points = kit.trace(octagon(DRUM_APOTHEM))
    for k in range(8):
        a, b = points[k], points[(k + 1) % 8]
        with kit.side(a, b) as length:
            kit.hole(arch(length / 2, 1.3, BASE_TOP + 0.45, 11.45), 0.22, BRICK, STONE)


def minaret():
    base()
    kit.carve(drum_body, drum_cuts)
    kit.prism(kit.trace(octagon(DRUM_APOTHEM + 0.08)), DRUM_TOP - 0.3, DRUM_TOP, STONE)
    kit.lathe(
        [
            (COLLAR_R, DRUM_TOP - 0.05, STONE),
            (COLLAR_R, 13.15, BRICK),
            (COLLAR_R - 0.06, 13.15, BRICK),
            (COLLAR_R - 0.06, 13.3, BRICK),
            (COLLAR_R, 13.3, STONE),
            (COLLAR_R, COLLAR_TOP, STONE),
            (0.0, COLLAR_TOP),
        ],
        STONE,
        x=MX,
        y=MY,
        segments=40,
    )
    taper = (SHAFT_R0 - SHAFT_R1) / (SHAFT_TOP - COLLAR_TOP)
    kit.loft(
        [
            (COLLAR_TOP - 0.05, fluted(SHAFT_R0), STONE),
            (FOOT, fluted(SHAFT_R0 - taper * (FOOT - COLLAR_TOP)), BRICK),
            (SHAFT_TOP + 0.05, fluted(SHAFT_R1)),
        ],
        BRICK,
    )
    kit.lathe(
        [
            (SHAFT_R1 + 0.02, SHAFT_TOP, BRICK),
            (SHAFT_R1 + 0.02, 28.4, STONE),
            (SHAFT_R1 + 0.08, 28.4, STONE),
            (SHAFT_R1 + 0.08, 28.75, STONE),
            (2.05, 28.75, BRICK),
            (PARAPET_R - 0.04, 29.4, STONE),
            (PARAPET_R, CORBEL_TOP, STONE),
            (PARAPET_R, PARAPET_TOP, STONE),
            (PARAPET_R - 0.2, PARAPET_TOP, SHADE),
            (PARAPET_R - 0.2, CORBEL_TOP + 0.1, SHADE),
            (PETEK_R, CORBEL_TOP + 0.1, BRICK),
            (PETEK_R, PETEK_TOP, STONE),
            (CONE_R, PETEK_TOP, LEAD),
            (CONE_R, PETEK_TOP + 0.15, LEAD),
            (0.0, CONE_TOP),
        ],
        STONE,
        x=MX,
        y=MY,
        segments=40,
    )
    kit.cylinder(0.1, CONE_TOP - 0.2, 38.2, GILT, x=MX, y=MY, segments=6)
    kit.blob(0.26, 0.26, GILT, x=MX, y=MY, z=CONE_TOP + 0.35, segments=10, steps=5)


kit.carve(hall_body, hall_cuts)
hall_trim()
domes()
minaret()

kit.finish("yivli_minare")
