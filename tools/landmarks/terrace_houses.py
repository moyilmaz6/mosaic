import math

import kit

MEMBRANE, PANELS, RUBBLE, FLOOR, BRICK, VOID, MARBLE = "trencadis", "concrete", "travertine", "travertine_shade", "brick_ochre", "void", "marble"

# Outlines in the look's frame (+y bearing 16, toward Curetes Street; the hill rises toward -y), from OpenStreetMap
# ways 183304708 (Terrace House 2), 183304726 (Terrace House 1) and 760906290 (Alytarch's Stoa).
HOUSE2 = [
    (1.7, -40.1), (-17.1, -40.0), (-54.2, -40.2), (-52.8, 49.9), (-49.7, 49.9), (-49.6, 56.7), (-31.6, 50.0),
    (-26.7, 50.2), (-15.7, 44.9), (2.2, 34.4), (2.2, 29.4),
]
HOUSE1 = [(51.4, -41.0), (1.7, -40.1), (2.2, 29.4), (46.3, 10.1), (46.9, 4.0)]
STOA = [(2.2, 34.4), (2.2, 29.4), (46.3, 10.1), (48.9, 13.9)]

# The protective roof's bays: 4 across, 7 down the slope, in three stepped blocks (rows from the hill down).
X0, BX, NX = -54.2, 14.1, 4
Y0, Y1, NY = -40.1, 56.7, 7
BY = (Y1 - Y0) / NY
BLOCKS = [(0, 2, 12.0), (2, 4, 10.0), (4, 7, 8.0)]
RISE, FASCIA, OVERHANG, VALLEY = 1.8, 0.5, 0.8, 0.6
LOUVRE, CHAMFER, POST_EVERY = 1.2, 0.35, 5.0

# Terrace House 1's shops on the street: the front line, the back line and the cross walls (OpenStreetMap).
SHOP_FRONT = ((2.2, 29.4), (46.3, 10.1))
SHOP_BACK = [(13.2, 18.2), (16.0, 17.0), (19.4, 15.5), (22.9, 14.1), (27.2, 12.3), (30.9, 10.7), (34.8, 9.1), (38.6, 7.5), (46.9, 4.0)]
SHOP_WALLS = [
    [(15.4, 23.6), (13.2, 18.2), (8.2, 6.3)], [(18.3, 22.4), (16.0, 17.0)], [(21.7, 20.9), (19.4, 15.5)],
    [(25.2, 19.4), (22.9, 14.1)], [(29.4, 17.5), (27.2, 12.3)], [(33.1, 15.9), (30.9, 10.7)],
    [(37.0, 14.2), (34.8, 9.1)], [(40.7, 12.5), (38.6, 7.5)],
]
SHOP_H, SHOP_DOOR, SHOP_CROWN = 4.6, 2.4, 3.6
HOUSE_WALLS = [
    [(4.9, -15.2), (13.2, -18.1), (18.3, -3.5), (16.5, -2.9), (17.4, -0.4), (19.3, -1.0), (20.6, 2.7), (24.0, 1.5),
     (22.1, -3.9), (20.6, -8.4), (16.9, -19.1), (15.1, -18.5), (11.3, -29.7)],
    [(24.0, 1.5), (29.3, -0.4)], [(29.6, -6.5), (28.1, -11.0)], [(22.1, -3.9), (29.6, -6.5), (34.6, -8.3)],
    [(20.6, -8.4), (28.1, -11.0), (33.1, -12.7)],
]
MAPPED = (3.0, 36.0, -31.0, 4.0)
GRID_TURN, GRID_U, GRID_W, THICK = 19.3, 7.5, 7.0, 0.9
VAULTS = [(30.0, -24.0), (40.0, -14.0), (12.0, -36.0)]
PEDESTALS = 7


def hull(points):
    pts = sorted(set(points))

    def half(seq):
        out = []
        for p in seq:
            while len(out) >= 2 and (out[-1][0] - out[-2][0]) * (p[1] - out[-2][1]) - (out[-1][1] - out[-2][1]) * (p[0] - out[-2][0]) <= 0:
                out.pop()
            out.append(p)
        return out[:-1]

    return half(pts) + half(pts[::-1])


def band(points, y0, y1):
    return kit.clip(kit.clip(points, (0.0, y0), (1.0, y0)), (1.0, y1), (0.0, y1))


def ccw(points):
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))
    return points if area > 0 else points[::-1]


def convex_clip(points, convex):
    for a, b in zip(convex, convex[1:] + convex[:1]):
        if not points:
            return []
        points = kit.clip(points, a, b)
    return points


def minus(points, convex):
    pieces, rest = [], points
    for a, b in zip(convex, convex[1:] + convex[:1]):
        if not rest:
            break
        outside = kit.clip(rest, b, a)
        if outside:
            pieces.append(outside)
        rest = kit.clip(rest, a, b)
    return pieces


def row_y(j):
    return Y0 + j * BY


# The roof's height over a block's rows: a low pyramid tent on each bay, flat at the eave outside them.
def surface(x, y, j0, j1, eave):
    i, j = math.floor((x - X0) / BX), math.floor((y - Y0) / BY)
    if not (0 <= i < NX and j0 <= j < j1):
        return eave
    cx, cy = X0 + (i + 0.5) * BX, Y0 + (j + 0.5) * BY
    return eave + RISE * max(0.0, 1.0 - max(abs(x - cx) / (BX / 2), abs(y - cy) / (BY / 2)))


def crossings(p, q, j0, j1):
    ts = {0.0, 1.0}

    def line(a, b):
        dx, dy = q[0] - p[0], q[1] - p[1]
        ex, ey = b[0] - a[0], b[1] - a[1]
        den = dx * ey - dy * ex
        if abs(den) > 1e-9:
            t = ((a[0] - p[0]) * ey - (a[1] - p[1]) * ex) / den
            if 0.0 < t < 1.0:
                ts.add(t)

    for i in range(NX + 1):
        line((X0 + i * BX, 0.0), (X0 + i * BX, 1.0))
    for j in range(j0, j1 + 1):
        line((0.0, row_y(j)), (1.0, row_y(j)))
    for i in range(NX):
        for j in range(j0, j1):
            x0, x1, y0, y1 = X0 + i * BX, X0 + (i + 1) * BX, row_y(j), row_y(j + 1)
            line((x0, y0), (x1, y1))
            line((x0, y1), (x1, y0))
    return sorted(ts)


def roof(plan, j0, j1, eave, step):
    plan = ccw(plan)
    z = lambda x, y: surface(x, y, j0, j1, eave)
    for i in range(NX):
        for j in range(j0, j1):
            x0, x1, y0, y1 = X0 + i * BX, X0 + (i + 1) * BX, row_y(j), row_y(j + 1)
            apex = ((x0 + x1) / 2, (y0 + y1) / 2)
            for a, b in (((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))):
                piece = convex_clip([a, b, apex], plan)
                if piece:
                    kit.face([(x, y, z(x, y)) for x, y in piece], (0, 0, 1), MEMBRANE)
    grid = [(X0, row_y(j0)), (X0 + NX * BX, row_y(j0)), (X0 + NX * BX, row_y(j1)), (X0, row_y(j1))]
    for piece in minus(plan, grid):
        kit.face([(x, y, eave) for x, y in piece], (0, 0, 1), MEMBRANE)
    kit.face([(x, y, eave - FASCIA) for x, y in plan], (0, 0, -1), PANELS)
    for p, q in zip(plan, plan[1:] + plan[:1]):
        if step is not None and abs(p[1] - step) < 1e-6 and abs(q[1] - step) < 1e-6:
            continue
        ts = crossings(p, q, j0, j1)
        top = [(p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])) for t in ts]
        wall = [(*p, eave - FASCIA), (*q, eave - FASCIA)] + [(x, y, z(x, y)) for x, y in top[::-1]]
        kit.face(wall, (q[1] - p[1], p[0] - q[0], 0.0), PANELS)
    for i in range(1, NX):
        x = X0 + i * BX
        for y0, y1 in spans_inside(plan, (x, -999.0), (x, 999.0)):
            kit.box(x - VALLEY / 2, y0, eave - 0.1, x + VALLEY / 2, y1, eave + 0.35, PANELS)
    for j in range(j0 + 1, j1):
        y = row_y(j)
        for x0, x1 in spans_inside(plan, (-999.0, y), (999.0, y)):
            kit.box(x0, y - VALLEY / 2, eave - 0.1, x1, y + VALLEY / 2, eave + 0.35, PANELS)


# The stretches of the line a -> b inside a polygon, as coordinates along the line's own axis (x or y).
def spans_inside(points, a, b):
    k = 1 if a[0] == b[0] else 0
    c = a[1 - k]
    hits = []
    for p, q in zip(points, points[1:] + points[:1]):
        if (p[1 - k] - c) * (q[1 - k] - c) < 0:
            t = (c - p[1 - k]) / (q[1 - k] - p[1 - k])
            hits.append(p[k] + t * (q[k] - p[k]))
    hits.sort()
    return [(u0 + 0.3, u1 - 0.3) for u0, u1 in zip(hits[::2], hits[1::2]) if u1 - u0 > 1.0]


def louvres(plan, z0, z1):
    section, z = [], z0
    while z < z1 - 1e-6:
        top = min(z + LOUVRE, z1)
        section += [(0.0, z), (CHAMFER, z + CHAMFER), (CHAMFER, top)]
        z = top
    section.append((0.0, z1))
    path = kit.Loop(plan)
    kit.sweep(path, section, PANELS, closed=False, smooth=False)
    for k in range(len(path.points)):
        a, b = path.bends[k], path.bends[k + 1]
        n = max(1, round((b - a) / POST_EVERY))
        for m in range(n):
            u = a + (b - a) * m / n
            x, y = path.point(u)
            _, normal = path.at(u)
            with kit.frame(x, y, turn=math.degrees(math.atan2(normal.x, normal.y))):
                kit.box(-0.3, -0.2, z0, 0.3, CHAMFER + 0.3, z1, PANELS)


# Walls rise in tiers, each block's from the eave of the block below; roofs overhang every side but the step up.
def enclosure():
    under = 0.0
    for j0, j1, eave in sorted(BLOCKS, key=lambda b: b[2]):
        plan = band(HOUSE2, -999.0, row_y(j1)) if j1 < NY else HOUSE2
        kit.prism(plan, under, eave - FASCIA, PANELS)
        louvres(plan, under, eave - FASCIA)
        under = eave - FASCIA
    for j0, j1, eave in BLOCKS:
        plan = hull(band(HOUSE2, -999.0 if j0 == 0 else row_y(j0), 999.0 if j1 == NY else row_y(j1)))
        wide = kit.offset(plan, OVERHANG)
        step = row_y(j0) if j0 else None
        if step is not None:
            wide = band(wide, step, 999.0)
        roof(wide, j0, j1, eave, step)


def broken(points, z0, heights, colour, thick=THICK):
    for k, (p, q) in enumerate(zip(points, points[1:])):
        kit.strip([p, q], -thick / 2, thick / 2, z0, heights[k % len(heights)], colour)


def wobble(k):
    return math.sin(k * 12.9898) * 43758.5453 % 1.0


def rotated(x, y, turn):
    t = math.radians(turn)
    return (x * math.cos(t) - y * math.sin(t), x * math.sin(t) + y * math.cos(t))


def inside(p, points):
    hit = False
    for a, b in zip(points, points[1:] + points[:1]):
        if (a[1] > p[1]) != (b[1] > p[1]) and p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]):
            hit = not hit
    return hit


def rooms():
    shell = kit.offset(HOUSE1, -1.6)
    back = SHOP_BACK[0], SHOP_BACK[-1]
    reach = math.dist(*back)
    k = 0
    for axis, gap in (("u", GRID_U), ("w", GRID_W)):
        for n in range(-12, 13):
            c = n * gap
            line = [((c, s) if axis == "u" else (s, c)) for s in (-80.0, 80.0)]
            a, b = (rotated(*p, -GRID_TURN) for p in line)
            steps = max(2, int(math.dist(a, b) / 1.0))
            run = []
            for m in range(steps + 1):
                t = m / steps
                p = (a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1]))
                side = (back[1][0] - back[0][0]) * (p[1] - back[0][1]) - (back[1][1] - back[0][1]) * (p[0] - back[0][0])
                x0, x1, y0, y1 = MAPPED
                ok = inside(p, shell) and side / reach < -1.5 and not (x0 < p[0] < x1 and y0 < p[1] < y1)
                if ok:
                    run.append(p)
                elif run:
                    walls(run, k)
                    k += 1
                    run = []
            if run:
                walls(run, k)
                k += 1


# A wall along a straight run, broken into lengths with doorways between them and ragged tops.
def walls(run, k):
    if len(run) < 3:
        return
    length = math.dist(run[0], run[-1])
    s = 0.0
    m = 0
    while s < length - 1.0:
        piece = 2.5 + 3.5 * wobble(k * 31 + m)
        e = min(length, s + piece)
        p = [run[0][i] + (run[-1][i] - run[0][i]) * s / length for i in (0, 1)]
        q = [run[0][i] + (run[-1][i] - run[0][i]) * e / length for i in (0, 1)]
        h = 1.8 + 2.6 * wobble(k * 17 + m * 7 + 3)
        kit.strip([tuple(p), tuple(q)], -THICK / 2, THICK / 2, 0.2, h, RUBBLE)
        s = e + 1.4
        m += 1


def shops():
    a, b = SHOP_FRONT
    front = kit.Line(a, b)
    kit.openings(front, 11, 0.2, SHOP_H, SHOP_DOOR, 0.2, SHOP_CROWN, RUBBLE, VOID, depth=0.9, back=0.1, arch=True)
    kit.strip([a, b], 0.0, 0.08, SHOP_H - 1.0, SHOP_H - 0.55, BRICK)
    broken(SHOP_BACK, 0.2, [4.2, 3.6, 4.4, 3.9], RUBBLE)
    for wall in SHOP_WALLS:
        broken(wall, 0.2, [SHOP_H - 0.1, 3.2], RUBBLE)


def house1():
    kit.prism(HOUSE1, 0.0, 0.2, FLOOR)
    shops()
    for k, wall in enumerate(HOUSE_WALLS):
        broken(wall, 0.2, [3.0 + 1.4 * wobble(k * 3 + i) for i in range(4)], RUBBLE)
    rooms()
    south = [(51.4, -41.0), (1.7, -40.1)]
    kit.strip(south, -0.6, 0.6, 0.2, 5.0, RUBBLE)
    kit.strip([(46.9, 4.0), (51.4, -41.0)], -0.5, 0.5, 0.2, 3.0, RUBBLE)
    for x, y in VAULTS:
        with kit.frame(x, y, turn=GRID_TURN):
            kit.box(-3.0, -3.0, 0.2, -2.0, 3.0, 2.8, BRICK)
            kit.box(2.0, -3.0, 0.2, 3.0, 3.0, 2.8, BRICK)
            kit.vault(-3.0, 3.0, -3.0, 3.0, 2.8, 2.0, BRICK, end=BRICK)


def stoa():
    kit.prism(STOA, 0.0, 0.3, MARBLE)
    a, b = (2.2, 34.4), (48.9, 13.9)
    for k in range(PEDESTALS):
        t = (k + 0.5) / PEDESTALS
        x, y = a[0] + t * (b[0] - a[0]) - 0.6, a[1] + t * (b[1] - a[1]) - 1.4
        with kit.frame(x, y, turn=GRID_TURN + 4.0):
            kit.box(-0.65, -0.65, 0.3, 0.65, 0.65, 0.6, MARBLE)
            kit.box(-0.5, -0.5, 0.6, 0.5, 0.5, 2.3, MARBLE)
            kit.box(-0.65, -0.65, 2.3, 0.65, 0.65, 2.6, MARBLE)


enclosure()
house1()
stoa()

kit.finish("terrace_houses")
