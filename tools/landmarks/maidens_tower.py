import math

import kit

STONE, WHITE, LEAD, TILE, IRON, RED, GOLD = "travertine", "marble", "lead_shade", "brick_red", "anthracite", "girder_red", "gilt"

X0, X1, Y0, Y1 = -4.8, 2.2, 2.07, 9.07
CX, CY, HALF = (X0 + X1) / 2, (Y0 + Y1) / 2, (X1 - X0) / 2
SHAFT, CORBEL, FLOOR, RAIL = 12.4, 13.8, 14.15, 15.25
BALCONY = 5.0
LANTERN, LANTERN_TOP, CORNICE, CORNICE_TOP = 3.85, 18.2, 4.15, 18.7
DOME = [(4.1, 18.65), (3.92, 18.95), (3.84, 19.4), (3.72, 20.1), (3.47, 20.9), (3.12, 21.6), (2.72, 22.3), (2.35, 22.8), (2.2, 22.98), (0.0, 22.98)]
TOP_R, TOP, TOP_RAIL = 2.25, 23.25, 24.3
POLE_FOOT, POLE_TOP, FINIAL = 25.0, 34.3, 4.1
FLAG = (31.1, 33.3, 2.3)

BX0, BX1, BY0, BY1 = -4.8, 9.0, -9.15, 9.07
COURT = (-1.0, 6.6, -4.0, Y0)
RANGE, PARAPET, MERLON = 4.6, 5.6, 0.85
PX0, PX1, PY0, PY1 = -12.2, -4.8, -9.2, 9.1
PLINTH, EAVES, RIDGE_RISE, OVERHANG = 0.5, 4.0, 2.0, 0.5
PORTICO_W, PORTICO_D = 4.0, 1.6

BEACON = (10.6, -16.6)
QUAY = [(-23.76, 2.28), (-23.78, 19.05), (10.09, 20.25), (13.49, 17.07), (15.23, 14.31), (11.34, -14.11), (9.72, -15.29), (-16.47, -14.89), (-21.0, -4.55)]


# Octagon corners round the tower's axis, its flats facing the square's sides.
def octagon(apothem):
    r = apothem / math.cos(math.radians(22.5))
    return [(CX + r * math.sin(math.radians(22.5 + 45.0 * k)), CY + r * math.cos(math.radians(22.5 + 45.0 * k))) for k in range(8)]


# The square's corner under each octagon corner, so a loft between them flares from the shaft to the balcony.
def square_under():
    out = []
    for k in range(8):
        b = math.radians(45.0 + 90.0 * (k // 2))
        out.append((CX + HALF * math.sqrt(2.0) * math.sin(b), CY + HALF * math.sqrt(2.0) * math.cos(b)))
    return out


# The four faces of a rectangle as (a, b) with the outside on the left, by the axis they face.
def faces(x0, x1, y0, y1):
    corners = [(x0, y1), (x1, y1), (x1, y0), (x0, y0)]
    return {side: (corners[k], corners[(k + 1) % 4]) for k, side in enumerate(("+y", "+x", "-y", "-x"))}


def tower():
    sq = square_under()
    sides = faces(X0, X1, Y0, Y1)

    def body():
        rings = [(0.0, sq, STONE), (SHAFT, sq, WHITE), (CORBEL, octagon(BALCONY), WHITE), (FLOOR, octagon(BALCONY))]
        kit.loft(rings, STONE, cap=WHITE, base=STONE, smooth=False)

    def cuts():
        for side, (a, b) in sides.items():
            with kit.side(a, b) as length:
                kit.hole(kit.opening(0.85, 10.5, 11.45, 11.87, u=length / 2), 0.6, IRON, IRON)
                if side in ("+y", "+x"):
                    kit.hole(kit.opening(0.35, 7.6, 8.8, 8.8, u=length / 2), 0.5, IRON, IRON)
        with kit.side(*sides["-y"]):
            kit.hole(kit.opening(1.5, 0.0, 2.4, 3.15, u=X1 - 0.6), 0.8, IRON, IRON)

    kit.carve(body, cuts)
    kit.wall(kit.Loop(octagon(BALCONY)), FLOOR, RAIL, 0.22, IRON, offset=-0.05)


def lantern():
    path = kit.Polygon(LANTERN / math.cos(math.radians(22.5)), 8, start=22.5, x=CX, y=CY)
    kit.openings(path, 8, FLOOR, LANTERN_TOP, 1.0, 14.9, 16.8, WHITE, IRON, depth=0.35, back=0.45)
    kit.prism(octagon(CORNICE), LANTERN_TOP, CORNICE_TOP, WHITE)
    kit.lathe(DOME, LEAD, CX, CY, segments=48)
    for bearing in (0.0, 90.0, 180.0, 270.0):
        b = math.radians(bearing)
        with kit.frame(CX + 3.0 * math.sin(b), CY + 3.0 * math.cos(b), turn=bearing):
            kit.box(-0.45, -0.8, 21.4, 0.45, 0.45, 22.3, LEAD)
            kit.box(-0.27, 0.45, 21.55, 0.27, 0.52, 22.1, IRON)
    kit.lathe([(TOP_R, 22.75), (TOP_R, TOP), (0.0, TOP)], LEAD, CX, CY, segments=24)
    kit.ring(TOP_R - 0.22, TOP_R, TOP, TOP_RAIL, IRON, CX, CY, segments=24)


def flagpole():
    kit.cylinder(0.45, TOP, POLE_FOOT, WHITE, CX, CY, segments=12, top=0.38)
    kit.cylinder(0.2, POLE_FOOT, POLE_TOP, WHITE, CX, CY, segments=8, top=0.15)
    kit.alem(CX, CY, POLE_TOP - 0.1, FINIAL, GOLD)
    z0, z1, length = FLAG
    kit.box(CX - 0.08, CY - 0.15 - length, z0, CX + 0.08, CY - 0.15, z1, RED)


def block():
    cx0, cx1, cy0, cy1 = COURT
    plan = [(BX0, BY0), (BX1, BY0), (BX1, BY1), (X1, BY1), (X1, Y0), (cx1, cy1), (cx1, cy0), (cx0, cy0), (cx0, cy1), (BX0, Y0)]

    def body():
        kit.prism(plan, 0.0, RANGE, STONE, cap=STONE)

    def cuts():
        with kit.side((BX1, BY1), (BX1, BY0)):
            for y in (7.0, 4.2, -6.6):
                kit.hole(kit.opening(1.0, 0.0, 0.8, 1.3, u=BY1 - y), 0.9, IRON, IRON)
            kit.hole(kit.opening(1.6, 0.0, 2.2, 3.0, u=BY1 - (cy0 + cy1) / 2), BX1 - cx1 + 0.5, STONE, IRON)

    kit.carve(body, cuts)
    kit.box(cx0, cy0, 0.0, cx1, cy1, 0.1, WHITE)
    outer = [(X1, BY1), (BX1, BY1), (BX1, BY0), (BX0, BY0), (BX0, Y0)]
    kit.strip(outer, -0.7, 0.0, RANGE, PARAPET, STONE)
    for a, b in zip(outer, outer[1:]):
        kit.merlons(kit.Line(a, b), 2.0, PARAPET, MERLON, 1.1, 0.7, STONE)


# The pavilion's walls with their windows' u along each: three each side of the portico on the front, two on each end.
def pavilion_walls():
    mid = (PY0 + PY1) / 2 - PY0
    front = [mid + s * d for d in (3.6, 5.7, 7.8) for s in (-1.0, 1.0)]
    ends = [0.3 * (PX1 - PX0), 0.7 * (PX1 - PX0)]
    return [((PX0, PY0), (PX0, PY1), front), ((PX1, PY0), (PX0, PY0), ends), ((PX0, PY1), (PX1, PY1), ends)]


def pavilion():
    mid = (PY0 + PY1) / 2
    kit.box(PX0 - 0.1, PY0 - 0.1, 0.0, PX1, PY1 + 0.1, PLINTH, WHITE)

    def body():
        kit.box(PX0, PY0, PLINTH, PX1, PY1, EAVES - 0.25, WHITE)

    def cuts():
        for a, b, us in pavilion_walls():
            with kit.side(a, b):
                for u in us:
                    kit.hole(kit.opening(1.05, 1.5, 3.15, 3.15, u=u), 0.2, WHITE, TILE)
        with kit.side((PX0, PY0), (PX0, PY1)):
            kit.hole(kit.opening(1.4, PLINTH, 3.0, 3.0, u=mid - PY0), 0.3, WHITE, TILE)

    kit.carve(body, cuts)
    for a, b, us in pavilion_walls():
        with kit.side(a, b):
            for u in us:
                kit.prism([(u - 0.8, 3.3), (u + 0.8, 3.3), (u, 3.72)], -0.05, 0.18, WHITE, axis="y")
    kit.box(PX0 - OVERHANG, PY0 - OVERHANG, EAVES - 0.25, PX1, PY1 + OVERHANG, EAVES, WHITE)
    kit.hip(PX0 - OVERHANG, PX1, PY0 - OVERHANG, PY1 + OVERHANG, EAVES, RIDGE_RISE, TILE)
    with kit.frame(PX0, mid, turn=270.0):
        w = PORTICO_W / 2
        kit.box(-w, -0.05, 0.0, w, PORTICO_D, PLINTH, WHITE)
        kit.pediment(-w, w, -2.5, PORTICO_D, EAVES - 0.25, 1.3, WHITE, TILE, WHITE, depth=0.3, frame=0.3)
        for x in (-w + 0.35, w - 0.35):
            kit.column(x, PORTICO_D - 0.35, PLINTH, EAVES - 0.25 - PLINTH, 0.25, WHITE, segments=10)


def beacon():
    x, y = BEACON
    kit.lathe([(1.75, 0.0), (1.3, 3.0, RED), (1.17, 3.9), (1.0, 5.6), (0.0, 5.6)], WHITE, x, y, segments=8, smooth=False)
    kit.ring(0.78, 0.95, 5.6, 6.3, IRON, x, y, segments=8, smooth=False)
    kit.cylinder(0.32, 5.6, 6.8, IRON, x, y, segments=8, smooth=False)
    kit.lathe([(0.42, 6.8), (0.0, 7.2)], WHITE, x, y, segments=8, smooth=False)


tower()
lantern()
flagpole()
block()
pavilion()
beacon()
kit.strip(QUAY, -0.9, -0.4, 0.0, 0.9, WHITE)

kit.finish("maidens_tower")
