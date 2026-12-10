import math

import kit

MARBLE, SHADE, VERDE, BRONZE, GILT, VOID = "marble", "marble_shade", "verde_dark", "bronze", "gilt", "void"

CX, CY = 0.5, 2.0
APOTHEM = 16.75
COS = math.cos(math.radians(22.5))

PLINTH = 0.45
LOWER = 6.8
FRIEZE, MIDDLE, CORNICE = 15.9, 16.8, 17.5
ATTIC, EAVES = 22.3, 23.1
APEX = 30.0

PIER, PIER_PROUD, STRIPE = 1.5, 0.3, 0.84
DOORS = {0: MARBLE, 90: BRONZE, 270: BRONZE}

PEDESTAL, PEDESTAL_TOP = 2.0, 29.6
COLUMNS, LANTERN_TOP, ENTABLATURE = 1.6, 32.9, 33.6
CONE_TOP = 36.6

SCARSELLA = 6.5
WEST = CY - APOTHEM
SCARSELLA_Y = WEST - 4.25
SCARSELLA_EAVES, SCARSELLA_RIDGE = 12.0, 15.2


def octagon(apothem):
    return kit.Polygon(apothem / COS, 8, start=22.5, x=CX, y=CY)


def faces(apothem=APOTHEM):
    points = kit.trace(octagon(apothem))
    for k in range(8):
        a, b = points[k], points[(k + 1) % 8]
        bearing = round(math.degrees(math.atan2((a[0] + b[0]) / 2 - CX, (a[1] + b[1]) / 2 - CY))) % 360
        yield a, b, bearing


def roof_z(apothem):
    return APEX - (APEX - EAVES) * apothem / (APOTHEM + 0.55)


def bands(z0, z1, first, second):
    n = max(1, round((z1 - z0) / STRIPE))
    return [(z0 + (z1 - z0) * i / n, first if i % 2 == 0 else second) for i in range(n)]


# A pier wrapping corner `corner` of a Loop, `width` along each face, from v0 to v1 out; stripes are (z, colour) up to z1.
def pier(path, corner, width, v0, v1, stripes, z1, cap):
    u, n = path.bends[corner], path.length
    ring = [path.point((u + d) % n, v) for v, ds in ((v0, (-width, 0.0, width)), (v1, (width, 0.0, -width))) for d in ds]
    kit.loft([(z, ring, c) for z, c in stripes] + [(z1, ring)], cap, cap=cap, smooth=False)


def square_pier(x, y, half, z0, z1):
    ring = [(x - half, y - half), (x + half, y - half), (x + half, y + half), (x - half, y + half)]
    kit.loft([(z, ring, c) for z, c in bands(z0, z1, MARBLE, VERDE)] + [(z1, ring)], MARBLE, cap=MARBLE, smooth=False)


def frame(width, sill, head, u, band, colour=VERDE, proud=0.1):
    kit.surround(kit.opening(width, sill, head, head, u=u), band, proud, colour)


def arch(width, sill, crown, u, steps=6):
    return kit.opening(width, sill, crown - width / 2, crown, u=u, steps=steps)


def pediment(u, half, z, rise):
    kit.prism([(u - half, z), (u + half, z), (u, z + rise)], -0.05, 0.3, MARBLE, axis="y")


def middle_bays(bearing):
    if bearing in DOORS:
        return [(-4.05, 2.6, "round"), (0.0, 4.4, "pediment"), (4.05, 2.6, "round")]
    return [(-3.6, 3.0, "pediment"), (0.0, 3.0, "pediment"), (3.6, 3.0, "pediment")]


def window(kind, u):
    if kind == "round":
        return arch(1.0, 10.9, 13.4, u), (1.0, 10.9, 13.4)
    return kit.opening(1.2, 10.7, 12.9, 12.9, u=u), (1.2, 10.7, 12.9)


def body():
    kit.prism(kit.trace(octagon(APOTHEM)), 0.0, EAVES, MARBLE)


def cuts():
    for a, b, bearing in faces():
        with kit.side(a, b) as length:
            mid = length / 2
            if bearing in DOORS:
                kit.hole(kit.opening(3.1, -0.5, 5.1, 5.1, u=mid), 0.7, BRONZE, GILT)
            for u, _, kind in middle_bays(bearing):
                outline, _ = window(kind, mid + u)
                kit.hole(outline, 0.6, SHADE, VOID)


def lower_storey(mid, bearing):
    if bearing in DOORS:
        for s in (-1, 1):
            kit.box(mid + s * 1.55, -0.05, 0.0, mid + s * 2.2, 0.25, 5.75, BRONZE)
            kit.box(mid + s * 2.2, -0.05, 0.0, mid + s * 2.8, 0.35, LOWER - 0.8, MARBLE)
            frame(1.8, 0.9, 5.4, mid + s * 4.12, 0.28)
        kit.box(mid - 2.2, -0.05, 5.1, mid + 2.2, 0.25, 5.75, BRONZE)
        kit.box(mid - 2.9, -0.05, LOWER - 0.8, mid + 2.9, 0.85, LOWER, MARBLE)
        colour = DOORS[bearing]
        for du, h in ((-1.35, 2.5), (0.0, 2.7), (1.35, 2.6)):
            kit.statue(mid + du, 0.45, LOWER, h, colour, segments=8)
        return
    for s in (-1, 1):
        kit.box(mid + s * 1.815 - 0.22, -0.05, PLINTH, mid + s * 1.815 + 0.22, 0.2, LOWER - 0.8, MARBLE)
    for c in (-3.63, 0.0, 3.63):
        for d in (-0.78, 0.78):
            frame(1.0, 0.9, 5.4, mid + c + d, 0.24)


def middle_storey(mid, bearing):
    bays = middle_bays(bearing)
    for (u0, w0, _), (u1, w1, _) in zip(bays, bays[1:]):
        edge = (u0 + w0 / 2 + u1 - w1 / 2) / 2
        kit.box(mid + edge - 0.25, -0.05, LOWER, mid + edge + 0.25, 0.22, 15.45 - max(w0, w1) / 2, MARBLE)
    for u, w, kind in bays:
        kit.surround(arch(w, LOWER + 0.35, 15.45, mid + u), 0.35, 0.15, VERDE)
        inner = w - 0.7
        n = max(3, round(inner / 0.75))
        for i in range(n):
            c = mid + u - inner / 2 + (i + 0.5) * inner / n
            kit.surround(arch(inner / n - 0.38, 7.5, 9.9, c, steps=3), 0.18, 0.1, VERDE)
        _, (ww, sill, head) = window(kind, mid + u)
        if kind == "round":
            kit.surround(arch(ww, sill, head, mid + u), 0.22, 0.18, MARBLE)
        else:
            kit.surround(kit.opening(ww, sill, head, head, u=mid + u), 0.28, 0.2, MARBLE)
            pediment(mid + u, ww / 2 + 0.45, head + 0.28, 0.75)


def attic(mid):
    for s in (-1, 1):
        kit.box(mid + s * 2.08 - 0.3, -0.05, CORNICE, mid + s * 2.08 + 0.3, 0.2, ATTIC, MARBLE)
    for c in (-4.16, 0.0, 4.16):
        frame(2.66, 18.1, 21.8, mid + c, 0.3)
        for d in (-0.44, 0.44):
            kit.box(mid + c + d - 0.11, -0.05, 18.1, mid + c + d + 0.11, 0.1, 21.8, VERDE)


def octagon_trim():
    path = octagon(APOTHEM)
    kit.sweep(path, [(-0.1, 0.0), (0.2, 0.0), (0.2, PLINTH), (-0.1, PLINTH)], MARBLE, smooth=False)
    kit.sweep(path, [(-0.1, 6.0, VERDE), (0.18, 6.0, VERDE), (0.18, 6.4, MARBLE), (0.25, 6.4, MARBLE), (0.25, LOWER, MARBLE), (-0.1, LOWER)], MARBLE, smooth=False)
    kit.sweep(
        path,
        [(-0.1, FRIEZE, VERDE), (0.12, FRIEZE, VERDE), (0.12, 16.3, MARBLE), (0.12, MIDDLE, MARBLE), (0.75, 17.1, VERDE), (0.75, CORNICE, MARBLE), (-0.1, CORNICE)],
        MARBLE,
        smooth=False,
    )
    kit.sweep(path, [(-0.1, ATTIC, VERDE), (0.15, ATTIC, VERDE), (0.15, 22.6, MARBLE), (0.7, 22.85, MARBLE), (0.7, EAVES, MARBLE), (-0.1, EAVES)], MARBLE, smooth=False)
    for corner in range(8):
        pier(path, corner, PIER, -0.1, PIER_PROUD, bands(0.0, MIDDLE, MARBLE, VERDE), MIDDLE, MARBLE)
        pier(path, corner, 1.0, -0.1, 0.2, [(CORNICE, MARBLE)], ATTIC, MARBLE)
    for a, b, bearing in faces():
        with kit.side(a, b) as length:
            mid = length / 2
            if bearing != 180:
                lower_storey(mid, bearing)
            middle_storey(mid, bearing)
            attic(mid)


def roof():
    eave = APOTHEM + 0.55
    with kit.frame(CX, CY, turn=22.5):
        kit.lathe([(eave / COS, EAVES), (PEDESTAL / COS, roof_z(PEDESTAL))], MARBLE, segments=8, smooth=False)
    low = kit.trace(octagon(eave))
    high = kit.trace(octagon(PEDESTAL))
    for (x0, y0), (x1, y1) in zip(low, high):
        kit.bar((x0, y0, EAVES + 0.05), (x1, y1, roof_z(PEDESTAL) + 0.05), 0.2, MARBLE)


def lantern():
    kit.prism(kit.trace(octagon(PEDESTAL)), roof_z(PEDESTAL) - 0.4, PEDESTAL_TOP, MARBLE)
    kit.prism(kit.trace(octagon(1.1)), PEDESTAL_TOP, LANTERN_TOP, VOID)
    for x, y in kit.trace(kit.Polygon(COLUMNS, 8, start=22.5, x=CX, y=CY)):
        kit.column(x, y, PEDESTAL_TOP, LANTERN_TOP - PEDESTAL_TOP, 0.22, MARBLE, segments=8)
    kit.prism(kit.trace(octagon(1.8)), LANTERN_TOP, ENTABLATURE, MARBLE)
    with kit.frame(CX, CY, turn=22.5):
        kit.lathe([(2.0 / COS, ENTABLATURE), (2.0 / COS, ENTABLATURE + 0.2), (0.25, CONE_TOP)], MARBLE, segments=8, smooth=False)
        kit.lathe([(0.25, CONE_TOP - 0.1), (0.18, CONE_TOP + 0.5)], MARBLE, segments=8)
    ball = [(0.55 * math.sin(math.pi * i / 8), CONE_TOP + 1.05 - 0.55 * math.cos(math.pi * i / 8)) for i in range(9)]
    kit.lathe(ball, GILT, x=CX, y=CY, segments=16)
    kit.box(CX - 0.08, CY - 0.08, CONE_TOP + 1.5, CX + 0.08, CY + 0.08, 38.9, GILT)
    kit.box(CX - 0.08, CY - 0.45, 38.2, CX + 0.08, CY + 0.45, 38.36, GILT)


def scarsella_body():
    kit.box(CX - SCARSELLA, SCARSELLA_Y, 0.0, CX + SCARSELLA, WEST + 0.75, SCARSELLA_EAVES, MARBLE)


def scarsella_cuts():
    with kit.side((CX + SCARSELLA, SCARSELLA_Y), (CX - SCARSELLA, SCARSELLA_Y)) as length:
        for u in (length * 0.3, length * 0.7):
            kit.hole([(u, 8.8), (u + 0.75, 9.55), (u, 10.3), (u - 0.75, 9.55)], 0.6, SHADE, VOID)


def scarsella_trim():
    x0, x1 = CX - SCARSELLA, CX + SCARSELLA
    kit.box(x0 - 0.2, SCARSELLA_Y - 0.2, 0.0, x1 + 0.2, WEST, PLINTH, MARBLE)
    kit.box(x0 - 0.18, SCARSELLA_Y - 0.18, 6.0, x1 + 0.18, WEST, 6.4, VERDE)
    kit.box(x0 - 0.25, SCARSELLA_Y - 0.25, 6.4, x1 + 0.25, WEST, LOWER, MARBLE)
    kit.box(x0 - 0.15, SCARSELLA_Y - 0.15, 11.0, x1 + 0.15, WEST, 11.4, VERDE)
    kit.box(x0 - 0.5, SCARSELLA_Y - 0.5, 11.4, x1 + 0.5, WEST, SCARSELLA_EAVES, MARBLE)
    kit.gable(x0 - 0.5, x1 + 0.5, SCARSELLA_Y - 0.5, WEST + 0.75, SCARSELLA_EAVES, SCARSELLA_RIDGE - SCARSELLA_EAVES, MARBLE, MARBLE)
    for x in (x0 + 0.45, x1 - 0.45):
        square_pier(x, SCARSELLA_Y + 0.45, 0.75, 0.0, 11.0)
    with kit.side((x1, SCARSELLA_Y), (x0, SCARSELLA_Y)) as length:
        for u in (length * 0.3, length * 0.7):
            kit.surround(arch(4.2, LOWER + 0.35, 10.9, u), 0.35, 0.15, VERDE)
            kit.surround([(u, 8.8), (u + 0.75, 9.55), (u, 10.3), (u - 0.75, 9.55)], 0.2, 0.15, MARBLE)
        for u in (2.4, 5.0, 8.0, 10.6):
            frame(1.6, 0.9, 5.4, u, 0.26)
    with kit.side((x1 + 0.5, SCARSELLA_Y - 0.5), (x0 - 0.5, SCARSELLA_Y - 0.5)) as length:
        kit.surround([(1.6, 12.25), (length - 1.6, 12.25), (length / 2, SCARSELLA_RIDGE - 0.75)], 0.25, 0.1, VERDE)
    for a, b in (((x0, SCARSELLA_Y), (x0, WEST)), ((x1, WEST), (x1, SCARSELLA_Y))):
        with kit.side(a, b) as length:
            frame(1.6, 0.9, 5.4, length / 2 + 0.3, 0.26)
            frame(1.6, 7.6, 10.4, length / 2 + 0.3, 0.26)


kit.carve(body, cuts)
octagon_trim()
roof()
lantern()
kit.carve(scarsella_body, scarsella_cuts)
scarsella_trim()

kit.finish("baptistery_florence")
