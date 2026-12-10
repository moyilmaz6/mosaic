import math

import kit

WALL, ROOF, WHITE, SHADE, WATER, VOID = "brick_ochre", "brick_red", "marble", "marble_shade", "seat_blue", "void"
FLOOR, OVER = 0.12, 0.5

MYRTLES = (-26.6, -5.6, -30.8, 3.9)
POOL = (-19.65, -12.55, -29.5, 2.6)
HEDGES = ((-22.65, -21.05), (-11.15, -9.55))
HEDGE_Y = (-27.3, 0.4)
PORTICO_N, PORTICO_S = 8.2, -34.8
COMARES = (-24.4, -8.7, 15.4, 31.2)
COMARES_TOP = 25.4

LIONS_OUT = (4.7, 38.8, -40.0, -20.2)
LIONS_IN = (8.3, 35.3, -37.2, -23.1)
PAVILIONS = (12.7, 31.6)
PAVILION_Y = (-33.1, -27.1)
FOUNTAIN = (22.15, -30.15)
GALLERY_EAVE, GALLERY_TOP, PAVILION_EAVE = 5.6, 7.0, 8.0

PEINADOR = (23.65, 30.35, -14.4)


# The faces of a box (x0, x1, y0, y1) as plan segments, each with its outside on the left: n, e, s, w.
def faces(box):
    x0, x1, y0, y1 = box
    c = [(x0, y1), (x1, y1), (x1, y0), (x0, y0)]
    return dict(zip("nesw", zip(c, c[1:] + c[:1])))


def loop(box):
    return kit.Loop([a for a, _ in faces(box).values()])


def window(u, width, sill, spring, crown, depth, reveal=WALL):
    kit.hole(kit.opening(width, sill, spring, crown, u=u), depth, reveal, VOID)


# A walled block to its eaves under a hipped tile roof; `white` names the faces (of "nesw") that are court fronts; windows are (faces, count, width, sill, spring, crown, depth).
def block(box, eave, rise, white="", windows=(), over=OVER):
    x0, x1, y0, y1 = box
    edges = [WHITE if s in white else WALL for s in "senw"]

    def body():
        kit.prism([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], 0.0, eave, WALL, edges=edges)

    def cuts():
        sides = faces(box)
        for which, count, width, sill, spring, crown, depth in windows:
            for f in which:
                with kit.side(*sides[f]) as length:
                    for k in range(count):
                        window((k + 0.5) * length / count, width, sill, spring, crown, depth, WHITE if f in white else WALL)

    if windows:
        kit.carve(body, cuts)
    else:
        body()
    if rise:
        kit.hip(x0 - over, x1 + over, y0 - over, y1 + over, eave, rise, ROOF)


# A block along the plan segment a to b, `width` wide.
def band(a, b, width, eave, rise):
    dx, dy = b[0] - a[0], b[1] - a[1]
    with kit.frame(a[0], a[1], turn=math.degrees(math.atan2(dx, dy))):
        block((-width / 2, width / 2, 0.0, math.hypot(dx, dy)), eave, rise)


# A lean-to tile roof over a gallery: low at the arcade line a..b (outside on the left), rising `depth` back.
def shed(a, b, depth, z0, z1, over=0.6, ends=0.0):
    with kit.side(a, b) as length:
        kit.prism([(over, z0 - 0.25), (over, z0), (-depth, z1), (-depth, z1 - 0.25)], -ends, length + ends, ROOF, axis="x")


def arcade(a, b, count, z1, width, head, depth, back=0.3, colour=WHITE, shade=SHADE, z0=0.0, sill=0.0):
    kit.openings(kit.Line(a, b), count, z0, z1, width, sill, head, colour, shade, depth=depth, back=back, arch=True)


# An arcade of a wide middle arch between two runs of `side` arches, on the line a..b.
def triple(a, b, side, middle, z1, width, head, wide, high, depth):
    (ax, ay), (bx, by) = a, b
    length = math.hypot(bx - ax, by - ay)
    f0, f1 = (length - middle) / 2 / length, (length + middle) / 2 / length
    p = (ax + (bx - ax) * f0, ay + (by - ay) * f0)
    q = (ax + (bx - ax) * f1, ay + (by - ay) * f1)
    arcade(a, p, side, z1, width, head, depth)
    arcade(p, q, 1, z1, wide, high, depth)
    arcade(q, b, side, z1, width, head, depth)


def tower(box, top, pitch=1.45, merlon=1.3):
    ring = loop(box)
    kit.wall(ring, top, top + 0.6, 0.7, WALL)
    kit.merlons(ring, pitch, top + 0.6, merlon, 0.85, 0.7, WALL)


def comares():
    x0, x1, y0, y1 = COMARES

    def comares_body():
        kit.box(x0, y0, 0.0, x1, y1, COMARES_TOP, WALL)

    def comares_cuts():
        sides = faces(COMARES)
        for f in "new":
            with kit.side(*sides[f]) as length:
                for u in (length / 2 - 4.6, length / 2, length / 2 + 4.6):
                    window(u, 2.4, 4.6, 7.6, 8.8, 0.9)
                n = 5 if f == "n" else 4
                for i in range(n):
                    window(length / 2 + (i - (n - 1) / 2) * 2.1, 1.0, 16.2, 17.4, 17.9, 0.6)
        with kit.side(*sides["s"]) as length:
            window(length / 2, 1.4, 15.4, 17.2, 17.9, 0.6)
            for u in (length / 2 - 4.8, length / 2 + 4.8):
                window(u, 0.9, 18.8, 20.0, 20.45, 0.5)

    kit.carve(comares_body, comares_cuts)
    tower(COMARES, COMARES_TOP)


def myrtles():
    x0, x1, y0, y1 = MYRTLES
    px0, px1, py0, py1 = POOL
    (wa, wb), (ea, eb) = HEDGES
    hy0, hy1 = HEDGE_Y
    kit.box(x0, PORTICO_S, 0.0, x1, py0, FLOOR, WHITE)
    kit.box(x0, py1, 0.0, x1, PORTICO_N, FLOOR, WHITE)
    for a, b in ((x0, wa), (wb, px0), (px1, ea), (eb, x1)):
        kit.box(a, py0, 0.0, b, py1, FLOOR, WHITE)
    for a, b in HEDGES:
        kit.box(a, py0, 0.0, b, hy0, FLOOR, WHITE)
        kit.box(a, hy1, 0.0, b, py1, FLOOR, WHITE)
    kit.box(px0, py0, 0.0, px1, py1, 0.05, WATER)

    triple((x1, y1), (x0, y1), 3, 3.5, 7.4, 2.2, 5.3, 2.8, 6.2, PORTICO_N - y1 - 0.3)
    shed((x1 + 0.6, y1), (x0 - 0.6, y1), PORTICO_N - y1, 7.4, 8.6)
    triple((x0, y0), (x1, y0), 3, 3.5, 6.0, 2.2, 5.0, 2.8, 5.8, y0 - PORTICO_S - 0.3)
    arcade((x0, y0), (x1, y0), 7, 9.4, 2.0, 8.7, 2.0, back=2.0, z0=6.0, sill=6.4)
    shed((x0 - 0.6, y0), (x1 + 0.6, y0), y0 - PORTICO_S, 9.4, 10.4)

    south = [(-33.6, -30.7), (x0, y0), (x0, PORTICO_S), (x1, PORTICO_S), (x1, -31.0), (-1.0, -31.2), (-1.0, -38.9), (-1.6, -41.0), (-34.5, -35.2)]
    kit.prism(south, 0.0, 10.4, WALL, cap=ROOF)

    for box, f in (((-33.4, x0, -30.7, PORTICO_N), "e"), ((x1, 0.8, -31.0, PORTICO_N), "w")):
        block(box, 8.4, 2.0, white=f, windows=[(f, 4, 1.4, 0.0, 2.4, 3.1, 0.6), (f, 6, 0.9, 4.8, 5.8, 6.25, 0.5)])
    block((-33.2, -2.3, PORTICO_N, 15.4), 12.0, 1.6)
    for tx in (-25.9, -7.3):
        turret = (tx - 2.3, tx + 2.3, PORTICO_N, PORTICO_N + 4.6)
        block(turret, 15.2, 0.0, windows=[("s", 1, 0.9, 13.0, 14.0, 14.45, 0.4)])
        kit.merlons(loop(turret), 0.9, 15.2, 0.6, 0.5, 0.4, WALL)


def lions():
    ox0, ox1, oy0, oy1 = LIONS_OUT
    ix0, ix1, iy0, iy1 = LIONS_IN
    pw, pe = PAVILIONS
    py0, py1 = PAVILION_Y
    kit.box(ox0, oy0, 0.0, ox1, oy1, FLOOR, WHITE)

    arcade((ix1, iy1), (ix0, iy1), 13, GALLERY_EAVE, 1.55, 4.4, oy1 - iy1 - 0.3)
    arcade((ix0, iy0), (ix1, iy0), 13, GALLERY_EAVE, 1.55, 4.4, iy0 - oy0 - 0.3)
    arcade((ix0, iy1), (ix0, py1), 2, GALLERY_EAVE, 1.4, 4.4, ix0 - ox0 - 0.3)
    arcade((ix0, py0), (ix0, iy0), 2, GALLERY_EAVE, 1.4, 4.4, ix0 - ox0 - 0.3)
    arcade((ix1, iy0), (ix1, py0), 2, GALLERY_EAVE, 1.4, 4.4, ox1 - ix1 - 0.3)
    arcade((ix1, py1), (ix1, iy1), 2, GALLERY_EAVE, 1.4, 4.4, ox1 - ix1 - 0.3)
    for a, b, c, d in ((ox0, ix0, iy1, oy1), (ix1, ox1, iy1, oy1), (ox0, ix0, oy0, iy0), (ix1, ox1, oy0, iy0)):
        kit.box(a, c, 0.0, b, d, GALLERY_EAVE, WHITE)
    kit.box(ox0, py0, 0.0, ix0, py1, GALLERY_EAVE, SHADE)
    kit.box(ix1, py0, 0.0, ox1, py1, GALLERY_EAVE, SHADE)

    shed((ox1, iy1), (ox0, iy1), oy1 - iy1, GALLERY_EAVE, GALLERY_TOP)
    shed((ox0, iy0), (ox1, iy0), iy0 - oy0, GALLERY_EAVE, GALLERY_TOP)
    shed((ix0, oy1), (ix0, oy0), ix0 - ox0, GALLERY_EAVE, GALLERY_TOP)
    shed((ix1, oy0), (ix1, oy1), ox1 - ix1, GALLERY_EAVE, GALLERY_TOP)

    for front, back in ((pw, ix0), (pe, ix1)):
        sign = 1.0 if front > back else -1.0
        if sign > 0:
            arcade((front, py1), (front, py0), 3, GALLERY_EAVE, 1.45, 4.8, 1.2, back=0.2)
            arcade((back, py1), (front, py1), 2, GALLERY_EAVE, 1.3, 4.6, 1.2, back=0.2)
            arcade((front, py0), (back, py0), 2, GALLERY_EAVE, 1.3, 4.6, 1.2, back=0.2)
        else:
            arcade((front, py0), (front, py1), 3, GALLERY_EAVE, 1.45, 4.8, 1.2, back=0.2)
            arcade((front, py1), (back, py1), 2, GALLERY_EAVE, 1.3, 4.6, 1.2, back=0.2)
            arcade((back, py0), (front, py0), 2, GALLERY_EAVE, 1.3, 4.6, 1.2, back=0.2)
        rear = front - sign * (py1 - py0)
        kit.box(min(front, rear), py0, GALLERY_EAVE, max(front, rear), py1, PAVILION_EAVE, WHITE)
        cx, cy, h = (front + rear) / 2, (py0 + py1) / 2, (py1 - py0) / 2 + 0.7
        kit.hip(cx - h, cx + h, cy - h, cy + h, PAVILION_EAVE, 3.4, ROOF)

    fx, fy = FOUNTAIN
    for a, b, c, d in ((pw, fx - 2.0, fy - 0.3, fy + 0.3), (fx + 2.0, pe, fy - 0.3, fy + 0.3), (fx - 0.3, fx + 0.3, fy + 2.0, oy1), (fx - 0.3, fx + 0.3, oy0, fy - 2.0)):
        kit.box(a, c, 0.06, b, d, FLOOR + 0.02, WATER)
    kit.prism(kit.trace(kit.Polygon(2.3, 12, x=fx, y=fy)), 0.0, 0.25, WHITE, cap=WATER)
    for k in range(12):
        with kit.frame(fx, fy, turn=15.0 + 30.0 * k):
            kit.box(-0.22, 0.95, 0.25, 0.22, 1.75, 1.0, WHITE)
    kit.cylinder(0.8, 0.25, 1.0, WHITE, fx, fy, segments=12)
    kit.prism(kit.trace(kit.Polygon(1.7, 12, x=fx, y=fy)), 1.0, 1.45, WHITE, cap=WATER)
    kit.cylinder(0.22, 1.45, 2.1, WHITE, fx, fy, segments=8)
    kit.cylinder(0.6, 2.1, 2.35, WHITE, fx, fy, segments=12, top=0.7)


def lantern(cx, cy, half, top, rise, count):
    box = (cx - half, cx + half, cy - half, cy + half)
    block(box, top, rise, windows=[("nesw", count, 0.9, top - 2.4, top - 1.4, top - 0.95, 0.5)], over=0.4)


def abencerrajes(cx, cy, r, top, rise):
    ring = kit.Polygon(r, 8, start=22.5, x=cx, y=cy)

    def lantern_body():
        kit.prism(kit.trace(ring), 0.0, top, WALL)

    def lantern_cuts():
        pts = kit.trace(ring)
        for a, b in zip(pts, pts[1:] + pts[:1]):
            with kit.side(a, b) as length:
                window(length / 2, 1.0, top - 2.4, top - 1.4, top - 0.9, 0.5)

    kit.carve(lantern_body, lantern_cuts)
    eave = r + 0.5
    kit.prism(kit.trace(kit.Polygon(eave, 8, start=22.5, x=cx, y=cy)), top - 0.2, top, ROOF)
    kit.needle(cx, cy, top, top + rise, eave / math.cos(math.pi / 8), ROOF, sides=8)


def lion_halls():
    block((-1.0, 4.7, -39.2, -18.4), 9.0, 2.0)
    block((0.5, 38.9, -20.2, -15.9), 9.5, 1.6)
    block((10.3, 30.9, -16.0, -8.4), 9.5, 2.0)
    lantern(22.5, -12.6, 4.0, 14.2, 2.8, 2)
    block((10.3, 30.9, -8.4, -3.4), 9.0, 1.8)
    block((20.1, 25.2, -3.6, -1.2), 10.5, 1.4, windows=[("n", 1, 1.6, 4.5, 6.6, 7.4, 0.6)])
    block((3.5, 45.9, -51.0, -40.0), 9.0, 2.0)
    abencerrajes(20.6, -45.5, 4.0, 13.2, 2.8)
    block((38.8, 46.0, -43.1, -16.1), 9.0, 1.8)
    for y in (-37.0, -29.6, -22.2):
        lantern(42.4, y, 2.2, 11.6, 1.6, 1)


def northeast():
    block((0.7, 10.4, -15.9, 0.8), 6.0, 1.6)
    lantern(5.5, -6.0, 2.4, 8.4, 1.4, 1)
    block((1.1, 7.8, 0.8, 8.5), 7.0, 1.5)
    block((7.6, 14.6, -3.4, 7.4), 8.0, 1.6)
    block((-8.7, 6.3, 19.3, 23.8), 9.0, 1.8, windows=[("n", 4, 1.0, 4.0, 5.6, 6.1, 0.5)])
    block((-8.7, -2.4, 15.4, 19.3), 9.0, 1.6)
    block((6.3, 14.6, 7.4, 19.8), 9.0, 1.8)
    block((14.6, 25.7, 17.9, 25.4), 9.0, 1.8)
    band((6.3, 22.4), (21.4, 26.2), 5.0, 9.0, 1.8)
    band((24.0, 17.6), (38.0, 13.8), 5.4, 9.0, 1.8)
    band((33.4, -8.5), (37.3, 12.5), 5.0, 9.0, 1.8)
    x, y, turn = PEINADOR
    with kit.frame(x, y, turn=turn):
        block(
            (-2.63, 2.63, -4.02, 4.02),
            13.8,
            1.8,
            windows=[("ns", 2, 1.5, 11.3, 12.9, 13.35, 1.2), ("ew", 3, 1.5, 11.3, 12.9, 13.35, 1.2), ("ew", 2, 0.9, 7.0, 8.0, 8.4, 0.5)],
        )


def west():
    block(
        (-51.7, -40.4, -22.2, 11.4),
        9.5,
        2.6,
        windows=[("w", 6, 1.1, 1.8, 3.4, 3.4, 0.5), ("w", 6, 1.2, 5.6, 7.4, 7.4, 0.5), ("n", 2, 1.2, 5.6, 7.4, 7.4, 0.5)],
    )
    block((-49.8, -40.5, 11.4, 16.6), 7.5, 1.6)
    block((-40.5, -33.1, 8.1, 15.6), 8.5, 1.6)
    block((-42.2, -32.9, -22.2, -0.1), 8.5, 1.6, white="n")

    arcade((-49.8, 11.2), (-73.9, 11.2), 9, 5.0, 1.9, 3.8, 2.2, colour=WALL, shade=VOID)
    block((-73.9, -49.8, 13.7, 17.6), 5.0, 0.0)
    kit.hip(-74.3, -49.4, 10.8, 18.0, 5.0, 1.6, ROOF)
    machuca = (-62.8, -58.5, 15.8, 20.9)
    block(machuca, 9.4, 0.0)
    tower(machuca, 9.4, pitch=1.2, merlon=1.0)


comares()
myrtles()
lions()
lion_halls()
northeast()
west()

kit.finish("nasrid_palaces")
