import math

import kit

WALL, SHADE, VOID, LEAD, BRICK = "travertine", "travertine_shade", "void", "granite", "brick_red"

# Plan pieces from OpenStreetMap (the Harem, relation 4743322; the Halberdiers' dormitory, way 32396154) in the frame of at 28.98299, 41.01276, turn 32, as (outline, eave).
PIECES = {
    "west": ([(-48.1, -27.1), (-36.5, -27.3), (-34.33, 26.85), (-43.6, 27.4)], 12.5),
    "south_of_court": ([(-36.5, -27.3), (-28.69, -27.4), (-28.0, -10.2), (-35.8, -9.8)], 9.0),
    "north_of_court": ([(-34.8, 15.1), (-27.0, 14.8), (-26.54, 26.4), (-34.33, 26.85)], 9.0),
    "between_courts": ([(-28.69, -27.4), (-20.7, -27.5), (-17.07, -27.14), (-16.5, -19.7), (-14.0, 14.3), (-13.5, 25.6), (-26.54, 26.4), (-27.0, 14.8), (-28.0, -10.2)], 10.0),
    "consorts": ([(-17.07, -27.14), (-12.7, -26.7), (16.2, -26.4), (16.4, -18.3), (16.4, 25.6), (-13.5, 25.6), (-14.0, 14.3), (-6.5, 13.8), (-9.0, -19.6), (-16.5, -19.7)], 10.0),
    "entrance": ([(38.3, -8.9), (46.5, -8.1), (45.3, 5.3), (35.4, 4.7), (35.6, -9.1)], 8.0),
    "eunuchs": ([(16.4, -18.3), (39.1, -17.6), (38.3, -8.9), (35.6, -9.1), (35.4, 4.7), (34.5, 23.7), (42.7, 24.8), (47.9, 26.2), (46.82, 36.0), (16.4, 36.0)], 11.0),
    "stair_garden": ([(-13.5, 25.6), (1.5, 25.6), (1.5, 51.0), (-19.4, 51.0), (-19.5, 34.8), (-13.4, 34.3)], 10.0),
    "golden_horn": ([(-19.4, 51.0), (-19.4, 90.95), (-41.3, 91.5), (-41.6, 80.9), (-47.1, 81.1), (-47.4, 70.4), (-42.3, 70.3), (-42.6, 60.4), (-29.9, 60.0), (-30.0, 51.6)], 13.0),
    "inner": ([(-19.4, 51.0), (1.5, 51.0), (1.5, 95.7), (-9.0, 96.5), (-9.4, 90.7), (-19.4, 90.95)], 10.5),
    "valide_west": ([(1.5, 25.6), (16.4, 25.6), (16.4, 36.0), (17.2, 46.9), (16.5, 62.8), (16.5, 64.0), (1.5, 64.0)], 10.0),
    "valide_south": ([(16.4, 36.0), (46.82, 36.0), (46.1, 42.5), (45.54, 47.2), (31.3, 47.5), (17.2, 46.9)], 10.0),
    "valide_east": ([(31.3, 47.5), (45.54, 47.2), (44.9, 52.6), (43.6, 64.0), (30.6, 64.0), (30.6, 63.4), (31.1, 51.0)], 10.0),
    "imperial_hall": ([(1.5, 64.0), (16.5, 64.0), (16.5, 62.8), (21.0, 63.0), (21.0, 81.0), (1.5, 81.0)], 13.0),
    "baths": ([(21.0, 63.0), (30.6, 63.4), (30.6, 64.0), (43.6, 64.0), (42.5, 73.1), (41.9, 81.0), (21.0, 81.0)], 9.0),
    "murad": ([(1.5, 81.0), (19.0, 81.0), (19.0, 101.4), (11.1, 101.4), (3.1, 101.7), (1.5, 95.7)], 12.0),
    "twin_kiosk": ([(19.0, 81.0), (41.9, 81.0), (40.3, 101.4), (19.0, 101.4)], 11.0),
    "favourites": ([(27.8, 101.4), (40.3, 101.4), (38.1, 130.2), (29.5, 129.8), (29.4, 131.9), (19.9, 133.3), (14.9, 133.3), (15.1, 121.2), (27.2, 121.5)], 12.0),
    "halberdiers_gate": ([(16.2, -26.4), (41.6, -26.3), (40.9, -17.4), (39.1, -17.6), (16.4, -18.3)], 9.0),
    "halberdiers": ([(-12.7, -26.7), (16.2, -26.4), (31.9, -26.5), (31.8, -30.4), (31.6, -48.9), (22.0, -49.2), (7.6, -49.6), (7.5, -43.0), (-0.1, -43.3), (-13.3, -43.7)], 9.0),
    "stables": ([(-13.3, -43.7), (-0.1, -43.3), (-3.4, -132.7), (-16.8, -132.2), (-14.5, -77.9)], 7.0),
}

# Fronts: (piece, a, b, style); a..b lies on the piece's outline, the openings face away from the piece: rows of windows, sparse ones in the high blank walls, porticoes, the garden arcade, the stables' slits.
FRONTS = [
    ("west", (-48.1, -27.1), (-43.6, 27.4), "sparse"),
    ("west", (-43.6, 27.4), (-34.33, 26.85), "sparse"),
    ("west", (-35.8, -9.8), (-34.8, 15.1), "portico"),
    ("south_of_court", (-35.8, -9.8), (-28.0, -10.2), "portico"),
    ("north_of_court", (-34.8, 15.1), (-27.0, 14.8), "portico"),
    ("north_of_court", (-34.33, 26.85), (-26.54, 26.4), "sparse"),
    ("between_courts", (-28.0, -10.2), (-27.0, 14.8), "portico"),
    ("between_courts", (-16.5, -19.7), (-14.0, 14.3), "portico"),
    ("between_courts", (-26.54, 26.4), (-13.5, 25.6), "sparse"),
    ("consorts", (-9.0, -19.6), (-6.5, 13.8), "portico"),
    ("consorts", (-14.0, 14.3), (-6.5, 13.8), "rows"),
    ("eunuchs", (35.4, 4.7), (34.5, 23.7), "portico"),
    ("stair_garden", (-13.4, 34.3), (-19.5, 34.8), "rows"),
    ("stair_garden", (-19.5, 34.8), (-19.4, 51.0), "rows"),
    ("golden_horn", (-19.4, 51.0), (-30.0, 51.6), "rows"),
    ("golden_horn", (-30.0, 51.6), (-29.9, 60.0), "rows"),
    ("golden_horn", (-29.9, 60.0), (-42.6, 60.4), "rows"),
    ("golden_horn", (-42.6, 60.4), (-42.3, 70.3), "rows"),
    ("golden_horn", (-47.4, 70.4), (-47.1, 81.1), "rows"),
    ("golden_horn", (-41.6, 80.9), (-41.3, 91.5), "rows"),
    ("golden_horn", (-41.3, 91.5), (-19.4, 90.95), "rows"),
    ("inner", (-19.4, 90.95), (-9.4, 90.7), "rows"),
    ("inner", (-9.0, 96.5), (1.5, 95.7), "arcade"),
    ("murad", (3.1, 101.7), (11.1, 101.4), "arcade"),
    ("murad", (11.1, 101.4), (19.0, 101.4), "portico"),
    ("twin_kiosk", (19.0, 101.4), (27.8, 101.4), "portico"),
    ("valide_west", (17.2, 46.9), (16.5, 62.8), "portico"),
    ("valide_south", (17.2, 46.9), (31.3, 47.5), "portico"),
    ("valide_east", (31.1, 51.0), (30.6, 63.4), "portico"),
    ("imperial_hall", (16.5, 62.8), (21.0, 63.0), "portico"),
    ("baths", (21.0, 63.0), (30.6, 63.4), "portico"),
    ("favourites", (27.8, 101.4), (27.2, 121.5), "rows"),
    ("favourites", (27.2, 121.5), (15.1, 121.2), "rows"),
    ("favourites", (15.1, 121.2), (14.9, 133.3), "rows"),
    ("favourites", (14.9, 133.3), (29.4, 131.9), "rows"),
    ("stables", (-14.5, -77.9), (-16.8, -132.2), "slits"),
    ("stables", (-3.4, -132.7), (-0.1, -43.3), "slits"),
    ("halberdiers", (31.6, -48.9), (7.6, -49.6), "rows"),
    ("halberdiers", (-0.1, -43.3), (7.5, -43.0), "rows"),
]

# Hipped lead roofs over (x0, x1, y0, y1, rise), standing on their piece's eaves.
HIPS = {
    "west": [(-45.6, -35.9, -26.6, -1.0, 2.6), (-43.4, -35.1, 1.0, 26.4, 2.2)],
    "between_courts": [(-27.2, -18.0, -24.0, -2.0, 2.2), (-26.0, -15.2, 18.0, 25.6, 1.6)],
    "consorts": [(-5.0, 15.6, 17.5, 25.2, 1.8), (7.5, 15.8, -18.0, 12.0, 2.2)],
    "eunuchs": [(17.0, 34.0, -17.6, -10.5, 1.8), (17.0, 30.5, 26.0, 35.6, 2.0), (35.0, 46.4, 25.6, 35.6, 2.0)],
    "stair_garden": [(-12.8, 0.9, 34.5, 50.4, 2.4)],
    "golden_horn": [(-41.9, -20.0, 61.0, 69.8, 2.4), (-46.6, -20.0, 71.0, 80.4, 2.4), (-40.8, -20.0, 81.5, 90.4, 2.4), (-29.4, -20.0, 52.2, 59.4, 1.8)],
    "valide_west": [(2.0, 15.9, 26.2, 34.0, 1.8)],
    "valide_south": [(17.8, 30.0, 36.6, 46.4, 2.0)],
    "valide_east": [(31.8, 43.6, 53.0, 63.4, 2.0)],
    "favourites": [(28.4, 37.6, 102.0, 129.2, 2.6), (15.6, 28.8, 121.8, 132.6, 2.4)],
    "halberdiers": [(-12.2, 31.2, -42.4, -27.2, 2.6), (8.2, 31.0, -48.4, -42.4, 1.6)],
    "halberdiers_gate": [(16.8, 38.6, -25.8, -18.9, 1.6)],
}

# Tent roofs of the Twin Kiosk and pavilions: square pyramids (x, y, half, rise).
TENTS = [(25.0, 89.0, 5.6, 3.4), (34.2, 95.0, 5.0, 3.0), (23.0, 97.9, 3.3, 2.2)]

# Lead domes (x, y, r, rise, drum).
DOMES = [
    (41.5, -4.6, 3.3, 3.0, 0.8),
    (41.0, 1.4, 2.6, 2.4, 0.6),
    (24.0, -2.0, 3.2, 2.9, 0.8),
    (29.5, 11.0, 2.4, 2.2, 0.5),
    (24.0, 17.0, 2.4, 2.2, 0.5),
    (-2.0, 1.5, 2.8, 2.5, 0.6),
    (4.5, 1.5, 2.4, 2.2, 0.5),
    (-2.0, -6.0, 2.4, 2.2, 0.5),
    (4.5, -6.0, 2.8, 2.5, 0.6),
    (-1.0, -15.0, 2.2, 2.0, 0.5),
    (-22.0, 5.0, 2.6, 2.4, 0.6),
    (-22.0, 12.0, 2.0, 1.9, 0.5),
    (-31.8, -20.0, 2.6, 2.4, 0.6),
    (-6.0, 29.8, 2.4, 2.2, 0.5),
    (-12.0, 60.5, 3.6, 3.2, 0.8),
    (-4.0, 69.0, 2.8, 2.5, 0.6),
    (-11.5, 79.0, 2.6, 2.4, 0.6),
    (-4.0, 86.5, 2.2, 2.0, 0.5),
    (8.5, 40.0, 3.0, 2.7, 0.7),
    (8.5, 53.0, 2.6, 2.4, 0.6),
    (38.0, 41.0, 2.4, 2.2, 0.5),
    (37.5, 50.0, 2.4, 2.2, 0.5),
    (25.0, 68.5, 3.0, 2.7, 0.7),
    (31.5, 68.5, 2.6, 2.4, 0.6),
    (37.5, 68.5, 2.4, 2.2, 0.5),
    (25.0, 76.0, 2.6, 2.4, 0.6),
    (31.5, 76.0, 3.2, 2.9, 0.7),
    (37.5, 76.0, 2.2, 2.0, 0.5),
]

IMPERIAL_HALL = (11.25, 72.0, 7.4, 6.6, 1.6)
MURAD = (10.25, 89.5, 6.4, 5.8, 1.4)

# Chimneys (x, y, wide): slender brick shafts with stone needles, or wide ones under small lead domes.
CHIMNEYS = [
    (-44.5, -20.0, False), (-44.0, -6.0, False), (-43.0, 8.0, True), (-41.0, 20.0, False),
    (-39.0, -22.0, False), (-38.5, 12.0, False),
    (-24.0, -10.0, False), (-20.0, -22.0, True), (-31.0, 21.0, False),
    (9.0, -21.0, False), (12.5, 20.5, True), (2.0, 20.0, False), (-10.0, 20.5, False),
    (20.0, -14.0, True), (27.0, -14.0, False), (32.0, -12.5, False), (21.0, 5.0, False), (31.0, 4.0, False), (20.0, 30.5, False), (28.0, 30.5, True), (40.0, 30.5, False),
    (-38.0, 65.5, False), (-31.0, 65.5, True), (-24.0, 65.5, False),
    (-44.0, 75.5, False), (-36.0, 75.5, False), (-28.0, 75.5, True), (-22.0, 75.5, False),
    (-37.0, 86.0, False), (-30.0, 86.0, True), (-23.0, 86.0, False),
    (-24.0, 55.5, False), (-8.0, 41.0, False), (-3.0, 46.0, True),
    (12.0, 30.0, False), (23.0, 42.0, False), (36.0, 58.0, False), (41.0, 55.0, True),
    (24.0, 83.0, False), (38.0, 85.0, False),
    (30.5, 108.0, False), (35.5, 108.0, True), (30.5, 118.0, False), (35.5, 118.0, False), (33.0, 126.5, True),
    (18.5, 124.5, False), (24.0, 130.0, False),
    (0.0, -32.0, False), (12.0, -32.0, True), (24.0, -38.0, False), (-6.0, -38.0, False),
]

PORTICO_HEAD, PORTICO_DEPTH = 4.0, 2.2
WINDOW, PITCH = 1.1, 3.2


def inside(p, poly):
    x, y = p
    hit = False
    for (ax, ay), (bx, by) in zip(poly, poly[1:] + poly[:1]):
        if (ay > y) != (by > y) and x < ax + (y - ay) * (bx - ax) / (by - ay):
            hit = not hit
    return hit


def eave_at(x, y):
    for poly, eave in PIECES.values():
        if inside((x, y), poly):
            return eave
    raise ValueError(f"({x}, {y}) is on no piece")


# The face a..b of poly with its outside on the left, as kit.side wants it.
def outward(a, b, poly):
    dx, dy = b[0] - a[0], b[1] - a[1]
    n = math.hypot(dx, dy)
    probe = ((a[0] + b[0]) / 2 - dy / n * 0.3, (a[1] + b[1]) / 2 + dx / n * 0.3)
    return (b, a) if inside(probe, poly) else (a, b)


def rows(eave):
    out, z = [], 1.6
    while z + 1.8 <= eave - 1.2:
        out.append((z, z + 1.8))
        z += 3.8
    return out


def windows(length, eave, first=0, width=WINDOW, pitch=PITCH):
    n = max(1, int(length // pitch))
    for k in range(n):
        for sill, head in rows(eave)[first:]:
            kit.hole(kit.opening(width, sill, head, head, u=(k + 0.5) * length / n), 0.6, SHADE, VOID)


def cuts_for(name, poly, eave):
    def cuts():
        for piece, a, b, style in FRONTS:
            if piece != name:
                continue
            with kit.side(*outward(a, b, poly)) as length:
                if style == "rows":
                    windows(length, eave)
                elif style == "sparse":
                    windows(length, eave, first=1, pitch=7.0)
                elif style == "slits":
                    n = max(1, int(length // 4.5))
                    for k in range(n):
                        kit.hole(kit.opening(0.9, 3.4, 5.0, 5.45, u=(k + 0.5) * length / n), 0.5, SHADE, VOID)
                else:
                    width, head = (2.6, PORTICO_HEAD) if style == "portico" else (3.6, 6.0)
                    n = max(1, round(length / (width + 1.0)))
                    for k in range(n):
                        kit.hole(kit.opening(width, 0.0, head - width * 0.55, head, u=(k + 0.5) * length / n), PORTICO_DEPTH, SHADE, VOID)
                    if style == "portico":
                        windows(length, eave, first=1)

    return cuts


# The eaves' cornice along the outline's runs that face the open air or a lower neighbour.
def cornice(name):
    poly, eave = PIECES[name]
    if area(poly) > 0:
        poly = poly[::-1]
    n = len(poly)
    keep = []
    for i in range(n):
        (ax, ay), (bx, by) = poly[i], poly[(i + 1) % n]
        d = math.hypot(bx - ax, by - ay)
        probe = ((ax + bx) / 2 - (by - ay) / d * 0.6, (ay + by) / 2 + (bx - ax) / d * 0.6)
        keep.append(not any(e >= eave - 0.01 and inside(probe, q) for other, (q, e) in PIECES.items() if other != name))
    if all(keep):
        kit.wall(kit.Loop(poly), eave - 0.45, eave, 0.35, WALL, offset=0.35)
        return
    start = keep.index(False)
    run = []
    for k in range(1, n + 1):
        i = (start + k) % n
        if keep[i]:
            run = run or [poly[i]]
            run.append(poly[(i + 1) % n])
        elif run:
            kit.strip(run, 0.0, 0.35, eave - 0.45, eave, WALL)
            run = []
    if run:
        kit.strip(run, 0.0, 0.35, eave - 0.45, eave, WALL)


def area(poly):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(poly, poly[1:] + poly[:1])) / 2


def piece(name):
    poly, eave = PIECES[name]

    def body():
        kit.prism(poly, 0.0, eave, WALL, cap=LEAD)

    body.__name__ = f"body_{name}"
    if any(p == name for p, *_ in FRONTS):
        kit.carve(body, cuts_for(name, poly, eave))
    else:
        body()
    cornice(name)
    for x0, x1, y0, y1, rise in HIPS.get(name, []):
        kit.hip(x0, x1, y0, y1, eave, rise, LEAD)


# The stable range's roof, along its own slightly skewed axis.
def stables_roof():
    (ax, ay), (bx, by) = (-6.7, -43.5), (-10.1, -132.45)
    _, eave = PIECES["stables"]
    with kit.frame((ax + bx) / 2, (ay + by) / 2, turn=math.degrees(math.atan2(bx - ax, by - ay)) + 180.0):
        kit.hip(-6.2, 6.2, -44.0, 44.0, eave, 3.0, LEAD)


def chimney(x, y, wide):
    z = eave_at(x, y)
    if wide:
        kit.cylinder(1.0, z, z + 3.0, BRICK, x, y, segments=12)
        kit.cylinder(1.05, z + 3.0, z + 3.9, WALL, x, y, segments=12)
        kit.dome(1.05, z + 3.9, 0.9, LEAD, x, y, segments=12, steps=4)
    else:
        kit.cylinder(0.65, z, z + 6.0, BRICK, x, y, segments=8)
        kit.cylinder(0.75, z + 6.0, z + 6.4, WALL, x, y, segments=8)
        kit.needle(x, y, z + 6.4, z + 9.0, 0.65, WALL, sides=8)


def great_dome(x, y, r, rise, drum):
    z = eave_at(x, y)
    kit.prism(kit.trace(kit.Polygon(r + 0.9, 16, start=11.25, x=x, y=y)), z, z + 0.6, WALL, cap=LEAD)
    kit.domed(x, y, z + 0.6, r, rise, drum, WALL, LEAD, windows=(1.0, z + 0.9, z + 0.6 + drum - 0.2), finial=1.8, segments=48, sides=16)


for name in PIECES:
    piece(name)
for x, y, r, rise, drum in DOMES:
    kit.domed(x, y, eave_at(x, y), r, rise, drum, WALL, LEAD, segments=24)
great_dome(*IMPERIAL_HALL)
great_dome(*MURAD)
stables_roof()
for x, y, half, rise in TENTS:
    kit.hip(x - half, x + half, y - half, y + half, eave_at(x, y), rise, LEAD)
for x, y, wide in CHIMNEYS:
    chimney(x, y, wide)

kit.finish("topkapi_harem")
