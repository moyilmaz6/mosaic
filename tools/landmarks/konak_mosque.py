import math

import kit

WALLS, STONE, VOID, LEAD, MARBLE, TILE, TURQUOISE = "brick", "limestone", "void", "lead", "marble", "seat_blue", "turquoise"

APOTHEM = 5.3
COS = math.cos(math.radians(22.5))
PLINTH, CORNICE, WALL = 0.5, 5.65, 6.1
EAVE, ROOF = 6.25, 6.4

DOOR, MINARET_FACE, TURRET_CORNER = 180, 225, 67.5

PANEL_W, PANEL = 2.8, (0.6, 5.3)
WINDOW_W, SILL, HEAD = 1.45, 1.15, 3.3
SPRING, CROWN, LINTEL = 3.5, 4.5, 3.42
FRAME, TILE_PROUD = 0.25, 0.04

DOOR_PANEL_W, DOOR_PANEL_TOP = 2.6, 5.35
DOOR_W, DOOR_SPRING, DOOR_CROWN = 1.15, 2.45, 3.03
PORTAL_HALF, PORTAL_TOP, CREST = 0.98, 3.9, 4.55

DOME_R, DOME_DRUM, DOME_RISE, ALEM = 4.45, 0.2, 2.85, 1.5

MINARET_AT = 6.0
FOOT, FOOT_TOP = 0.95, 6.3
SHAFT_R, SHAFT_TOP_R = 0.88, 0.82
BALCONY, BALCONY_R = 15.0, 1.45
CONE_BASE, CONE_R, CONE_TIP, MINARET_ALEM = 17.9, 0.85, 23.0, 0.8
CONE = [(1.0, 0.0), (0.75, 0.29), (0.5, 0.57), (0.24, 0.83), (0.0, 1.0)]

TURRET_R, TURRET_TOP, TURRET_CAP = 0.65, 3.45, 0.75


def octagon(apothem):
    return kit.Polygon(apothem / COS, 8, start=22.5)


def faces():
    points = kit.trace(octagon(APOTHEM))
    for k in range(8):
        a, b = points[k], points[(k + 1) % 8]
        yield a, b, round(math.degrees(math.atan2(a[0] + b[0], a[1] + b[1]))) % 360


def polar(bearing, distance):
    t = math.radians(bearing)
    return distance * math.sin(t), distance * math.cos(t)


def pointed(u):
    return kit.opening(WINDOW_W, SILL, SPRING, CROWN, u=u)


def door(u):
    return kit.opening(DOOR_W, 0.0, DOOR_SPRING, DOOR_CROWN, u=u)


def body():
    kit.prism(kit.trace(octagon(APOTHEM)), 0.0, WALL, WALLS)
    kit.sweep(octagon(APOTHEM), [(-0.1, 0.0), (0.1, 0.0), (0.1, PLINTH), (-0.1, PLINTH)], LEAD, smooth=False)
    for a, b, bearing in faces():
        with kit.side(a, b) as length:
            mid = length / 2
            if bearing == DOOR:
                kit.box(mid - DOOR_PANEL_W / 2, -0.1, PLINTH, mid + DOOR_PANEL_W / 2, TILE_PROUD, DOOR_PANEL_TOP, TURQUOISE)
                kit.box(mid - PORTAL_HALF, -0.1, 0.0, mid + PORTAL_HALF, 0.15, PORTAL_TOP, MARBLE)
            else:
                kit.box(mid - PANEL_W / 2, -0.1, PANEL[0], mid + PANEL_W / 2, TILE_PROUD, PANEL[1], TILE)


def cuts():
    for a, b, bearing in faces():
        with kit.side(a, b) as length:
            mid = length / 2
            if bearing == DOOR:
                kit.hole(door(mid), 0.5, MARBLE, VOID)
            else:
                kit.hole(kit.opening(WINDOW_W - 0.1, LINTEL, SPRING, CROWN - 0.05, u=mid), 0.2, MARBLE, TURQUOISE)
                kit.hole(kit.opening(WINDOW_W, SILL, HEAD, HEAD, u=mid), 0.45, MARBLE, VOID)


def trim():
    path = octagon(APOTHEM)
    kit.sweep(path, [(-0.1, CORNICE), (0.12, CORNICE), (0.12, CORNICE + 0.2), (0.25, CORNICE + 0.3), (0.25, WALL), (-0.1, WALL)], WALLS, smooth=False)
    for a, b, bearing in faces():
        with kit.side(a, b) as length:
            mid = length / 2
            if bearing == DOOR:
                half = PORTAL_HALF + 0.1
                kit.prism([(mid - half, PORTAL_TOP), (mid + half, PORTAL_TOP), (mid, CREST)], -0.1, 0.2, MARBLE, axis="y")
                kit.relief(mid - half, mid + half, PORTAL_TOP - 0.12, PORTAL_TOP, 0.2, MARBLE, bottom=True)
                continue
            kit.surround(pointed(mid), FRAME, TILE_PROUD + 0.05, MARBLE)


def roof():
    eave = APOTHEM + 0.35
    kit.prism(kit.trace(octagon(eave)), WALL, EAVE, LEAD)
    with kit.frame(turn=22.5):
        kit.lathe([(eave / COS, EAVE), (DOME_R + 0.3, ROOF + 0.05), (0.0, ROOF + 0.05)], LEAD, segments=8, smooth=False)
    kit.domed(0.0, 0.0, ROOF, DOME_R, DOME_RISE, DOME_DRUM, LEAD, LEAD, segments=48)
    kit.alem(0.0, 0.0, ROOF + DOME_DRUM + 0.3 + DOME_RISE, ALEM, LEAD)


def turret():
    x, y = polar(TURRET_CORNER, APOTHEM / COS + 0.25)
    kit.prism(kit.trace(kit.Polygon(TURRET_R / math.cos(math.pi / 8), 8, start=22.5, x=x, y=y)), 0.0, TURRET_TOP, WALLS)
    kit.prism(kit.trace(kit.Polygon((TURRET_R + 0.25) / COS, 8, start=22.5, x=x, y=y)), TURRET_TOP, TURRET_TOP + 0.15, LEAD)
    kit.dome(TURRET_R + 0.2, TURRET_TOP + 0.15, TURRET_CAP, LEAD, x=x, y=y, segments=16, steps=6)


# kit.minaret's form with the cone's base radius free: the kit ties it to the shaft's top radius + 0.3, too wide for this slender minaret.
def minaret():
    x, y = polar(MINARET_FACE, MINARET_AT)
    sides, face = 16, math.pi / 4
    kit.prism(kit.trace(kit.Polygon(FOOT / COS, 8, start=22.5, x=x, y=y)), 0.0, FOOT_TOP, STONE)
    kit.prism(kit.trace(kit.Polygon((FOOT + 0.25) / COS, 8, start=22.5, x=x, y=y)), FOOT_TOP, FOOT_TOP + 0.6, STONE)
    z0, petek = FOOT_TOP + 0.6, CONE_BASE - 0.5
    angles = [2 * math.pi * k / sides for k in range(sides)]
    under = [FOOT / math.cos(min(d, face - d)) for d in ((t - math.pi / 2) % face for t in angles)]
    rings = [(z0, under), (z0 + 3.0, [SHAFT_R] * sides)]
    kit.loft([(z, [(x + r * math.cos(t), y + r * math.sin(t)) for r, t in zip(rs, angles)]) for z, rs in rings], STONE, smooth=False)
    kit.lathe([(SHAFT_R, z0 + 3.0), (SHAFT_TOP_R, petek)], STONE, x, y, segments=sides)
    r = SHAFT_R - (SHAFT_R - SHAFT_TOP_R) * (BALCONY - z0) / (petek - z0)
    corbel = [(r - 0.05, BALCONY - 1.6), (r + 0.15, BALCONY - 1.2), (r + 0.45, BALCONY - 0.8), (BALCONY_R - 0.3, BALCONY - 0.45), (BALCONY_R, BALCONY - 0.25), (BALCONY_R, BALCONY)]
    kit.lathe(corbel, STONE, x, y, segments=24)
    kit.ring(BALCONY_R - 0.3, BALCONY_R, BALCONY, BALCONY + 1.2, STONE, x, y, segments=24)
    kit.lathe([(SHAFT_TOP_R - 0.05, petek - 0.4), (CONE_R + 0.1, petek), (CONE_R + 0.1, CONE_BASE), (0.0, CONE_BASE)], STONE, x, y, segments=24)
    kit.lathe([(CONE_R * k, CONE_BASE + (CONE_TIP - CONE_BASE) * f) for k, f in CONE], LEAD, x, y, segments=24)
    kit.alem(x, y, CONE_TIP - 0.3, MINARET_ALEM, LEAD)


kit.carve(body, cuts)
trim()
roof()
turret()
minaret()

kit.finish("konak_mosque")
