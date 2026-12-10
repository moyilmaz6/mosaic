import math

import kit

STONE, ROOF, GLASS, PANE, IRON, TILES, GREEN = "travertine", "tile", "glass", "glass_light", "lead", "seat_blue", "copper"

# The hall's outline in the look's frame, clockwise from OpenStreetMap way 5007139, less the stone block at the back.
HALL = [
    (48.8, -27.2), (30.8, -45.3), (23.4, -47.7), (-3.3, -47.7), (-12.0, -44.5), (-29.3, -27.4), (-29.4, -15.5),
    (-28.8, -7.0), (-36.1, -6.5), (-49.7, 6.3), (-49.4, 29.5), (-36.4, 42.8), (-30.1, 43.1), (-16.6, 57.1),
    (34.4, 57.2), (37.4, 54.1), (44.3, 47.3), (47.7, 43.9), (34.5, 30.5), (34.9, 6.4), (48.6, -6.9),
]
BACK = (-1.8, 21.5, -56.7, -47.7)
TURRETS = (0.9, 18.75)
OCTAGON = [(-36.1, -6.5), (-49.7, 6.3), (-49.4, 29.5), (-36.4, 42.8), (-15.1, 42.8), (-1.8, 29.5), (-1.8, 6.3), (-15.4, -6.5)]
FISH = (-25.7, 18.0)
CROSSING = (9.85, 18.45)

WALL, HIGH, PITCH = 13.5, 15.0, 0.58
SILL, CROWN, DEPTH, WIDEST = 3.0, 12.4, 0.7, 4.8
PIER, FINIAL = 15.0, 16.6

# Openings per hall side (index of its first corner): bays, and the bays that are doors.
BAYS = {
    0: (4, ()), 1: (1, ()), 3: (1, ()), 4: (4, ()), 5: (2, ()), 6: (1, ()), 7: (1, ()), 8: (3, ()), 9: (3, (1,)),
    10: (3, ()), 11: (1, ()), 12: (3, ()), 17: (3, ()), 18: (3, (1,)), 19: (3, ()), 20: (3, (1,)),
}
FRONT = 13
FRONT_PIERS = (7.4, 14.8, 38.1, 44.6)
FRONT_BAYS = [(3.7, 4.8, SILL), (11.1, 4.8, SILL), (18.75, 5.0, 1.2), (34.15, 5.0, 1.2), (41.35, 4.8, SILL), (47.8, 4.6, SILL)]
TOWER = (22.7, 30.2)
PARTY = (14, 15, 16)

# Naves as (x0, x1, y0, y1, ridge axis, eave, rise, clear of the octagon, lantern gaps along the ridge).
NAVES = [
    (-1.8, 21.5, -48.0, 57.5, "y", HIGH, 5.0, False, [(8.4, 28.6)]),
    (15.0, 35.5, 6.4, 30.5, "x", HIGH, 5.0, False, [(-99.0, 19.6)]),
    (21.5, 35.2, -48.0, 6.4, "y", WALL, None, False, []),
    (35.2, 49.0, -48.0, 6.4, "y", WALL, None, False, []),
    (21.5, 34.5, 30.5, 57.5, "y", WALL, None, False, []),
    (34.5, 48.0, 30.5, 57.5, "y", WALL, None, False, []),
    (-29.6, -15.65, -48.0, 7.0, "y", WALL, None, True, []),
    (-15.65, -1.8, -48.0, 7.0, "y", WALL, None, True, []),
    (-30.3, -16.6, 29.0, 57.5, "y", WALL, None, True, []),
    (-16.6, -1.8, 29.0, 57.5, "y", WALL, None, True, []),
]


def area(poly):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(poly, poly[1:] + poly[:1])) / 2


def tidy(poly):
    out = []
    for p in poly:
        if not out or math.dist(p, out[-1]) > 1e-3:
            out.append(p)
    if len(out) > 1 and math.dist(out[0], out[-1]) <= 1e-3:
        out.pop()
    return out if len(out) >= 3 and area(out) > 0.5 else []


# The part of a counter-clockwise polygon left of the line a -> b.
def clip(poly, a, b):
    def side(p):
        return (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])

    out = []
    for p, q in zip(poly, poly[1:] + poly[:1]):
        sp, sq = side(p), side(q)
        if sp >= 0:
            out.append(p)
        if (sp >= 0) != (sq >= 0):
            t = sp / (sp - sq)
            out.append((p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])))
    return tidy(out)


def box_clip(poly, x0, x1, y0, y1):
    for a, b in (((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))):
        poly = clip(poly, a, b) if poly else []
    return poly


def minus(poly, convex):
    pieces, rest = [], poly
    for a, b in zip(convex, convex[1:] + convex[:1]):
        if not rest:
            break
        outside = clip(rest, b, a)
        if outside:
            pieces.append(outside)
        rest = clip(rest, a, b)
    return pieces


HALL_CCW = HALL[::-1]
OCTAGON_CCW = OCTAGON[::-1]


def on(p, a, b):
    ax, ay = b[0] - a[0], b[1] - a[1]
    t = ((p[0] - a[0]) * ax + (p[1] - a[1]) * ay) / (ax * ax + ay * ay)
    return -0.01 <= t <= 1.01 and math.dist(p, (a[0] + t * ax, a[1] + t * ay)) < 0.08


def exterior(p, q):
    return any(on(p, a, b) and on(q, a, b) for a, b in zip(HALL, HALL[1:] + HALL[:1]))


def halves(piece, axis, c):
    lines = (((c, 0.0), (c, 1.0)), ((c, 1.0), (c, 0.0))) if axis == "y" else (((1.0, c), (0.0, c)), ((0.0, c), (1.0, c)))
    return [h for h in (clip(piece, a, b) for a, b in lines) if h]


# A pitched roof over a counter-clockwise piece: z(p) on top, gable walls round it from the eave, tile fields with copings on the fronts.
def pitched(piece, axis, across, c, z, eave):
    for half in halves(piece, axis, c):
        kit.face([(x, y, z((x, y))) for x, y in half], (0, 0, 1), ROOF)
    for p, q in zip(piece, piece[1:] + piece[:1]):
        top = [p]
        u, w = across(p) - c, across(q) - c
        if u * w < 0:
            t = u / (u - w)
            top.append((p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])))
        top.append(q)
        if max(z(t) for t in top) - eave < 0.02:
            continue
        front = exterior(p, q)
        wall = [(*p, eave), (*q, eave)] + [(*t, z(t)) for t in reversed(top)]
        wall = [v for k, v in enumerate(wall) if math.dist(v, wall[k - 1]) > 1e-3]
        kit.face(wall, (q[1] - p[1], p[0] - q[0], 0.0), TILES if front else ROOF)
        if front:
            for s, t in zip(top, top[1:]):
                if max(z(s), z(t)) - eave > 0.02:
                    kit.bar((*s, z(s) + 0.15), (*t, z(t) + 0.15), 0.32, STONE)


def ridge_span(pieces, along, across, c):
    hits = []
    for piece in pieces:
        for p, q in zip(piece, piece[1:] + piece[:1]):
            u, w = across(p) - c, across(q) - c
            if abs(u) < 1e-9:
                hits.append(along(p))
            elif u * w < 0:
                t = u / (u - w)
                hits.append(along(p) + t * (along(q) - along(p)))
    return (min(hits), max(hits)) if hits else None


def nave(x0, x1, y0, y1, axis, eave, rise, octagon, gaps):
    pieces = [box_clip(HALL_CCW, x0, x1, y0, y1)]
    if octagon and pieces[0]:
        pieces = minus(pieces[0], OCTAGON_CCW)
    pieces = [p for p in pieces if p]
    lo, hi = (x0, x1) if axis == "y" else (y0, y1)
    c, h = (lo + hi) / 2, (hi - lo) / 2
    rise = rise or PITCH * h

    def across(p):
        return p[0] if axis == "y" else p[1]

    def along(p):
        return p[1] if axis == "y" else p[0]

    def z(p):
        return eave + rise * max(0.0, 1.0 - abs(across(p) - c) / h)

    for piece in pieces:
        if eave > WALL:
            edges = [TILES if exterior(p, q) else PANE for p, q in zip(piece, piece[1:] + piece[:1])]
            kit.prism(piece, WALL, eave, PANE, edges=edges)
        pitched(piece, axis, across, c, z, eave)
    span = ridge_span(pieces, along, across, c)
    if span:
        ridge = eave + rise
        w, tall = (1.7, 1.8) if eave > WALL else (1.1, 1.2)
        section = [(c - w, ridge - 0.6), (c + w, ridge - 0.6), (c + w, ridge + tall), (c, ridge + tall + 0.5), (c - w, ridge + tall)]
        for s0, s1 in kit.spans(span[0] + 2.0, span[1] - 2.0, gaps, least=4.0):
            kit.prism(section, s0, s1, PANE, axis=axis)


def bays(i):
    a, b = HALL[i], HALL[(i + 1) % len(HALL)]
    if i == FRONT:
        return a, b, FRONT_BAYS, FRONT_PIERS
    count, doors = BAYS[i]
    length = math.dist(a, b)
    bay = length / count
    width = min(WIDEST, bay - 1.6)
    return a, b, [(bay * (k + 0.5), width, 0.0 if k in doors else SILL) for k in range(count)], [bay * k for k in range(1, count)]


SIDES = sorted(BAYS) + [FRONT]


def hall_body():
    kit.prism(HALL, 0.0, WALL, STONE, cap=ROOF)


def hall_cuts():
    for i in SIDES:
        a, b, openings, _ = bays(i)
        with kit.side(a, b):
            for u, width, sill in openings:
                kit.hole(kit.opening(width, sill, CROWN - width / 2, CROWN, u=u), DEPTH, STONE, GLASS)


def fronts():
    for i in SIDES:
        a, b, openings, piers = bays(i)
        with kit.side(a, b):
            for u, width, sill in openings:
                spring = CROWN - width / 2
                low = sill if sill >= SILL else 7.2
                kit.box(u - width / 2, -DEPTH, low, u + width / 2, -DEPTH + 0.2, spring, IRON)
                if sill < SILL:
                    kit.box(u - width / 2, -DEPTH, low - 0.4, u + width / 2, -DEPTH + 0.35, low, STONE)
                else:
                    kit.box(u - width / 2 - 0.3, -0.05, 0.35, u + width / 2 + 0.3, 0.07, 2.7, TILES)
            for u in piers:
                kit.box(u - 0.55, -0.05, 0.0, u + 0.55, 0.45, PIER, STONE)
                kit.needle(u, 0.2, PIER, FINIAL, 0.45, STONE, sides=4)
    for k, (x, y) in enumerate(HALL):
        if k not in (15, 16):
            kit.cylinder(0.75, 0.0, PIER + 0.4, STONE, x, y, segments=8, smooth=False)
            kit.needle(x, y, PIER + 0.4, FINIAL + 0.6, 0.55, STONE, sides=8)
    plan = kit.Loop(HALL)
    kit.wall(plan, 2.7, 3.0, 0.3, ROOF, offset=0.1)
    kit.wall(plan, WALL - 0.4, WALL + 0.35, 0.9, STONE, offset=0.45)


def main_front():
    with kit.side(HALL[FRONT], HALL[FRONT + 1]):
        u0, u1 = TOWER
        um = (u0 + u1) / 2
        rose = kit.trace(kit.Polygon(2.5, 20, x=um, y=12.6))

        def tower():
            kit.box(u0, -0.5, 0.0, u1, 0.8, 23.0, STONE)

        def tower_cuts():
            kit.hole(kit.opening(3.8, 1.2, 5.6, 7.5, u=um), 0.4, STONE, GLASS)
            kit.hole(rose, 0.4, STONE, GLASS)
            kit.hole(kit.opening(4.4, 18.6, 21.6, 21.6, u=um), 0.4, STONE, GLASS)

        kit.carve(tower, tower_cuts)
        kit.surround(rose, 0.4, 1.0, STONE)
        kit.box(u0 + 0.8, 0.8, 15.7, u1 - 0.8, 0.9, 18.0, TILES)
        kit.box(u0 - 0.4, -0.5, 23.0, u1 + 0.4, 1.15, 23.6, STONE)
        for u in (u0 + 0.2, u1 - 0.2):
            kit.box(u - 0.5, 0.8, 0.0, u + 0.5, 1.3, 23.0, STONE)
            kit.needle(u, 1.05, 23.6, 25.8, 0.5, STONE, sides=4)
    for k in range(6):
        kit.box(2.0, 57.1, 0.2 * k, 17.7, 59.5 - 0.4 * k, 0.2 * (k + 1), STONE)
    kit.box(1.0, 57.1, 7.0, 18.7, 58.9, 7.35, IRON)


def turret(x, y):
    kit.cylinder(2.1, 14.0, 16.4, STONE, x, y, segments=16)
    kit.cylinder(1.35, 16.4, 18.6, GLASS, x, y, segments=12)
    for k in range(8):
        t = 2 * math.pi * k / 8
        kit.cylinder(0.24, 16.4, 18.6, STONE, x + 1.75 * math.cos(t), y + 1.75 * math.sin(t), segments=6)
    kit.cylinder(2.15, 18.6, 19.1, STONE, x, y, segments=16)
    kit.dome(1.95, 19.1, 1.7, STONE, x, y, segments=16, steps=5)
    kit.bar((x, y, 20.6), (x, y, 22.4), 0.12, IRON, sides=4)


def back():
    x0, x1, y0, y1 = BACK

    def body():
        kit.box(x0, y0, 0.0, x1, y1, 12.5, STONE)
        for tx in TURRETS:
            kit.box(tx - 2.7, y0, 0.0, tx + 2.7, y0 + 5.2, 14.0, STONE)

    def cuts():
        with kit.side((x1, y0), (x0, y0)) as length:
            for u in (x1 - TURRETS[1], x1 - TURRETS[0]):
                kit.hole(kit.opening(1.8, 1.0, 3.6, 4.5, u=u), 0.5, STONE, GLASS)
                kit.hole(kit.opening(1.8, 6.0, 9.0, 9.9, u=u), 0.5, STONE, GLASS)
            mid = length / 2
            kit.hole(kit.opening(3.2, 0.0, 3.4, 5.0, u=mid), 0.6, STONE, GLASS)
            for u in (mid - 4.0, mid + 4.0):
                kit.hole(kit.opening(2.0, 1.0, 3.5, 4.5, u=u), 0.5, STONE, GLASS)
            for u in (mid - 3.7, mid, mid + 3.7):
                kit.hole(kit.opening(2.8, 6.0, 9.6, 9.6, u=u), 0.5, STONE, GLASS)
        for a, b in (((x0, y0), (x0, y1)), ((x1, y1), (x1, y0))):
            with kit.side(a, b) as length:
                kit.hole(kit.opening(1.8, 1.0, 3.6, 4.5, u=length / 2 + 1.5), 0.5, STONE, GLASS)
                kit.hole(kit.opening(2.4, 6.0, 9.6, 9.6, u=length / 2 + 1.5), 0.5, STONE, GLASS)

    kit.carve(body, cuts)
    kit.box(x0 - 0.3, y0 - 0.45, 12.2, x1 + 0.3, y1, 12.8, STONE)
    for tx in TURRETS:
        kit.prism([(tx - 2.9, 14.0), (tx + 2.9, 14.0), (tx, 16.5)], y0 - 0.2, y0 + 5.2, STONE, axis="y")
        turret(tx, y0 + 2.6)
    with kit.side((x1, y1), (x0, y1)):
        mid = (x1 - x0) / 2

        def crown():
            kit.prism(kit.opening(8.6, 12.5, 18.8, 21.8, u=mid), -1.0, 0.4, STONE, axis="y")

        def crown_cut():
            kit.hole(kit.opening(5.6, 14.0, 17.4, 20.2, u=mid), 0.6, STONE, GLASS)

        kit.carve(crown, crown_cut)


def cupola(r0, z0, rise, r1, steps=8):
    radius = (r0 * r0 + rise * rise) / (2 * rise)
    centre = z0 + rise - radius
    t0, t1 = math.asin(r0 / radius), math.asin(r1 / radius)
    return [(radius * math.sin(t), centre + radius * math.cos(t)) for t in (t0 + (t1 - t0) * i / steps for i in range(steps + 1))]


def crown_and_mast(z, height):
    kit.cylinder(0.75, z, z + 0.45, IRON, segments=8)
    for k in range(8):
        t = 2 * math.pi * k / 8
        kit.needle(0.62 * math.cos(t), 0.62 * math.sin(t), z + 0.45, z + 1.0, 0.14, IRON, sides=4)
    kit.bar((0.0, 0.0, z), (0.0, 0.0, z + height), 0.15, IRON, sides=6)


def parrot(z):
    points = [(1.35, 0.0, 1.0), (1.0, 0.0, 0.85), (0.6, 0.0, 0.6), (0.15, 0.0, 0.15), (-0.3, 0.0, -0.2), (-0.75, 0.0, -0.55), (-1.6, 0.0, -1.35)]
    radii = [0.0, 0.33, 0.43, 0.56, 0.5, 0.28, 0.05]
    kit.tube([(x, y, z + h) for x, y, h in points], radii, GREEN, segments=8, cap=True)


def swordfish(z):
    points = [(2.1, 0.0, 0.0), (1.0, 0.0, 0.02), (0.6, 0.0, 0.05), (0.0, 0.0, 0.05), (-0.7, 0.0, 0.0), (-1.2, 0.0, 0.0)]
    radii = [0.0, 0.09, 0.32, 0.42, 0.24, 0.07]
    kit.tube([(x, y, z + h) for x, y, h in points], radii, IRON, segments=8, cap=True)
    for dz in (0.55, -0.55):
        kit.bar((-1.15, 0.0, z), (-1.65, 0.0, z + dz), 0.12, IRON)


def main_dome():
    with kit.frame(*CROSSING):
        kit.openings(kit.Polygon(9.0, 16), 16, 14.0, 24.0, 2.3, 19.4, 23.4, STONE, GLASS, depth=0.6, back=0.7, arch=True)
        kit.ring(8.4, 9.6, 24.0, 24.6, STONE)
        profile = cupola(9.0, 24.6, 5.4, 2.6)
        kit.lathe(profile, IRON, segments=48)
        kit.ribs(profile, 16, 0.55, 0.25, STONE, start=90.0)
        for k in range(8):
            t = 2 * math.pi * (k + 0.5) / 8
            r, z = profile[4]
            kit.bar(((r - 0.6) * math.cos(t), (r - 0.6) * math.sin(t), z), ((r + 0.5) * math.cos(t), (r + 0.5) * math.sin(t), z), 0.55, STONE, sides=8)
        top = profile[-1][1]
        kit.openings(kit.Arc(2.6), 12, top, top + 1.6, 0.8, top + 0.25, top + 1.35, STONE, GLASS, depth=0.3, back=0.5)
        hat = [(2.9, top + 1.6), (2.9, top + 1.85), (1.7, top + 2.25), (0.0, top + 2.45)]
        kit.lathe(hat, IRON, segments=24)
        crown_and_mast(hat[-1][1] - 0.1, 3.6)
        parrot(hat[-1][1] + 2.2)


def fish_hall():
    cx, cy = FISH
    inner = [(cx + 0.38 * (x - cx), cy + 0.38 * (y - cy)) for x, y in OCTAGON]
    kit.loft([(WALL, OCTAGON, ROOF), (18.6, inner, PANE), (20.0, inner)], ROOF, cap=IRON, smooth=False)
    for i in (0, 1, 2):
        a, b = OCTAGON[i], OCTAGON[i + 1]
        with kit.side(a, b) as length:
            u0, u1 = length * 0.2, length * 0.8
            rise = PITCH * (u1 - u0) / 2
            gable = [(u0, WALL), (u1, WALL), ((u0 + u1) / 2, WALL + rise)]
            kit.prism(gable, -12.0, 0.0, ROOF, axis="y", cap=TILES)
            for p, q in ((gable[0], gable[2]), (gable[2], gable[1])):
                kit.bar((p[0], 0.1, p[1] + 0.15), (q[0], 0.1, q[1] + 0.15), 0.32, STONE)
    with kit.frame(cx, cy):
        kit.openings(kit.Polygon(5.6, 8, start=22.5), 8, 19.8, 24.0, 2.4, 20.6, 23.4, STONE, IRON, depth=0.5, back=0.6, arch=True)
        kit.ring(5.4, 6.0, 24.0, 24.5, TILES)
        steps = 10
        profile = [(5.8 * math.cos(math.pi / 2 * i / steps), 24.5 + 3.4 * math.sin(math.pi / 2 * i / steps), TILES if i < 2 else GREEN) for i in range(steps)]
        kit.lathe(profile + [(0.0, 27.9)], GREEN, segments=32)
        crown_and_mast(27.8, 3.4)
        swordfish(30.3)


kit.carve(hall_body, hall_cuts)
fronts()
main_front()
for spec in NAVES:
    nave(*spec)
main_dome()
fish_hall()
back()

kit.finish("mercado_central")
