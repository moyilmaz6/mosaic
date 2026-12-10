import math

import kit

STONE, TUFF, SHADE, MARBLE, RECESS, VOID, TERRACE = (
    "piperno", "ochre", "ochre_shade", "marble", "marble_shade", "void", "tile",
)

BASE = 5.5
BASE_R = 13.5
SEA_BASE = 9.0
RANGE = 24.6
HALL = 34.0
CHAPEL = 30.0
GATEHOUSE = 33.0
BELT = 4.5

T76 = (35.5, 45.6, 9.2)
T78 = (5.7, 46.3, 8.8)
T77 = (-19.3, 46.2, 8.9)
T79 = (-43.4, -21.0, 9.0)
T75 = (43.2, -45.8, 9.4)

ARCH_A, ARCH_B = (-11.8, 50.0), (-1.8, 50.0)
ARCH_TOP, TYMPANUM = 30.3, 33.8
PASSAGE = (-9.3, -4.3)

FRONT = [(-11.9, 29.1), (33.2, 29.5), (32.8, 36.8), (28.0, 42.9), (13.0, 43.0), (11.8, 40.0), (-11.9, 40.2)]
EAST = [(22.4, 29.3), (33.2, 29.5), (36.1, -18.8), (36.2, -20.3), (24.3, -20.3), (23.4, 3.0)]
HALL_PLAN = [(3.6, -20.9), (36.2, -20.3), (36.8, -37.0), (36.3, -54.6), (3.6, -55.4)]
WEST = [(-10.6, 29.0), (-11.9, 29.1), (-11.9, 40.2), (-18.7, 36.8), (-36.8, -14.1), (-26.1, -17.1)]
CORNER = [
    (-26.1, -17.1), (-36.8, -14.1), (-41.0, -30.1), (-42.9, -33.7), (-40.9, -34.9), (-26.0, -44.0), (-29.7, -54.6),
    (-18.5, -60.2), (-17.1, -56.7), (-11.4, -56.5), (-9.7, -53.8), (-9.7, -20.8),
]
CHAPEL_X0, CHAPEL_X1, CHAPEL_Y0, CHAPEL_Y1 = -9.7, 3.6, -56.0, -20.8


def around(x, y, r, count, offset=0.5):
    for k in range(count):
        b = 360.0 * (k + offset) / count
        yield kit.frame(x + r * math.sin(math.radians(b)), y + r * math.cos(math.radians(b)), turn=b)


# Merlons along a face from a to b (outside on the left), standing on z.
def crenel(a, b, z, colour, height=1.4, width=1.3, depth=0.6, pitch=2.6):
    with kit.side(a, b) as length:
        count = max(1, round(length / pitch))
        for k in range(count):
            u = (k + 0.5) * length / count
            kit.box(u - width / 2, -depth, z, u + width / 2, 0.0, z + height, colour)


def ring_merlons(x, y, r, z, colour, height=1.7, width=1.4, depth=0.7, pitch=2.5):
    for f in around(x, y, r, round(2 * math.pi * r / pitch)):
        with f:
            kit.box(-width / 2, -depth, z, width / 2, 0.0, z + height, colour)


# Openings in a row along the face a to b, inside carve's cuts; head is the spring, round-headed with arch.
def row(a, b, count, sill, head, width, depth=0.7, arch=False, reveal=SHADE, back=VOID):
    with kit.side(a, b) as length:
        for k in range(count):
            u = (k + 0.5) * length / count
            kit.hole(kit.opening(width, sill, head, head + width / 2 if arch else head, u=u), depth, reveal, back)


def one(a, b, u, width, sill, head, crown, depth, reveal=SHADE, back=VOID):
    with kit.side(a, b):
        kit.hole(kit.opening(width, sill, head, crown, u=u), depth, reveal, back)


# The flared base: sixteen facets twisted half a facet from the ground to the walk, its crenellated parapet.
def base(x, y, r, top=BASE):
    low = kit.trace(kit.Polygon(BASE_R, 16, start=0.0, x=x, y=y))
    walk = kit.trace(kit.Polygon(r + 2.3, 16, start=11.25, x=x, y=y))
    inner = kit.trace(kit.Polygon(r + 1.6, 16, start=11.25, x=x, y=y))
    kit.loft([(0.0, low), (top, walk)], STONE, cap=STONE, smooth=False)
    kit.loft([(top, walk), (top + 1.2, walk), (top + 1.2, inner), (top, inner)], STONE, smooth=False)
    for a, b in zip(walk, walk[1:] + walk[:1]):
        with kit.side(a, b) as length:
            for u in (length / 4, 3 * length / 4):
                kit.box(u - 0.65, -0.6, top + 1.2, u + 0.65, 0.0, top + 2.5, STONE)


def tower(spot, top, windows, shaft=STONE):
    x, y, r = spot
    c1 = top - 3.9
    c0 = c1 - 3.5
    parapet = top - 1.7
    floor = parapet - 1.3
    reach = 1.2

    def drum():
        kit.lathe(
            [
                (r, 0.0, shaft),
                (r, c0, VOID),
                (r, c1, STONE),
                (r + reach, c1, STONE),
                (r + reach, parapet, STONE),
                (r + reach - 0.8, parapet, STONE),
                (r + reach - 0.8, floor, TERRACE),
                (0.0, floor, TERRACE),
            ],
            shaft,
            x,
            y,
            segments=48,
        )

    def lights():
        for bearing, z in windows:
            with kit.frame(x + r * math.sin(math.radians(bearing)), y + r * math.cos(math.radians(bearing)), turn=bearing):
                kit.hole(kit.opening(1.1, z, z + 1.7, z + 1.7), 0.6, shaft, VOID)

    kit.carve(drum, lights)
    for f in around(x, y, r, round(2 * math.pi * r / 2.0), offset=0.0):
        with f:
            kit.prism([(-0.4, c0), (0.1, c0), (reach - 0.05, c1 - 1.2), (reach - 0.05, c1), (-0.4, c1)], -0.6, 0.6, STONE, axis="x")
    ring_merlons(x, y, r + reach, parapet, STONE)


def bases():
    def front():
        base(*T77)
        base(*T78)

    def passage():
        kit.box(PASSAGE[0], 47.0, -1.0, PASSAGE[1], 64.0, 9.0, STONE)

    kit.carve(front, passage)
    base(*T76)
    base(*T79)
    base(*T75, top=SEA_BASE)


def towers():
    tower(T76, 40.0, [(20.0, 4.5), (20.0, 9.5), (20.0, 16.5), (20.0, 23.5), (75.0, 14.0)])
    tower(T78, 40.0, [(-5.0, 3.5), (-5.0, 8.5), (-5.0, 17.0), (-5.0, 24.5)])
    tower(T77, 40.0, [(-10.0, 9.0), (-10.0, 17.0), (-10.0, 24.5), (-70.0, 13.0)])
    tower(T79, 38.0, [(-100.0, 11.0), (-100.0, 19.0), (-100.0, 27.0), (200.0, 16.0)], shaft=TUFF)
    tower(T75, 39.0, [(120.0, 12.0), (120.0, 20.0), (60.0, 16.0)])


def block(points, top, roof=TERRACE):
    kit.prism(points, 0.0, top, TUFF, cap=roof)


def ranges():
    def front():
        block(FRONT, RANGE)

    def front_cuts():
        row((13.9, 43.0), (26.7, 42.9), 8, 16.6, 18.0, 1.0, depth=0.9, arch=True)
        row((13.9, 43.0), (26.7, 42.9), 2, 8.0, 10.0, 1.1)
        row((22.4, 29.3), (-2.6, 29.1), 5, 6.0, 8.2, 1.4)
        row((22.4, 29.3), (-2.6, 29.1), 5, 12.0, 14.2, 1.4)
        row((22.4, 29.3), (-2.6, 29.1), 5, 18.0, 20.2, 1.4)
        one((22.4, 29.3), (-10.6, 29.0), 29.2, 4.6, 0.0, 4.8, 7.1, 6.0)

    def east():
        block(EAST, RANGE)

    def east_cuts():
        for sill in (10.6, 15.4):
            row((33.2, 29.5), (36.1, -18.8), 9, sill, sill + 2.2, 1.5)
        row((33.2, 29.5), (36.1, -18.8), 9, 20.6, 21.8, 1.0)
        for a, b, count in (((24.3, -20.3), (23.4, 3.0), 4), ((23.4, 3.0), (22.4, 29.3), 5)):
            for sill in (6.0, 12.0, 18.0):
                row(a, b, count, sill, sill + 2.2, 1.4)

    def west():
        block(WEST, RANGE)

    def west_cuts():
        row((-36.8, -14.1), (-18.7, 36.8), 20, 20.0, 21.6, 1.1, depth=0.9, arch=True)
        row((-36.8, -14.1), (-18.7, 36.8), 4, 12.0, 14.2, 1.3)
        row((-10.6, 29.0), (-26.1, -17.1), 7, 0.0, 4.8, 4.2, depth=3.0, arch=True)
        for sill in (10.0, 16.0):
            row((-10.6, 29.0), (-26.1, -17.1), 8, sill, sill + 2.2, 1.4)

    def corner():
        block(CORNER, RANGE)

    def corner_cuts():
        for sill in (8.0, 14.0):
            row((-18.5, -60.2), (-29.7, -54.6), 4, sill, sill + 2.4, 1.6, depth=1.0, arch=True)
            row((-26.0, -44.0), (-40.9, -34.9), 5, sill, sill + 2.4, 1.4)
        row((-29.7, -54.6), (-26.0, -44.0), 3, 11.0, 13.2, 1.3)
        row((-26.1, -17.1), (-9.7, -20.8), 4, 0.0, 4.0, 3.0, depth=2.5, arch=True)
        one((-26.1, -17.1), (-9.7, -20.8), 8.4, 3.6, 9.0, 12.0, 13.8, 0.9)

    for body, cuts in ((front, front_cuts), (east, east_cuts), (west, west_cuts), (corner, corner_cuts)):
        kit.carve(body, cuts)
    kit.box(-11.6, 40.0, 0.0, -2.0, 46.7, GATEHOUSE, STONE, top=TERRACE)

    for a, b in (
        ((13.0, 43.0), (28.0, 42.9)),
        ((32.8, 36.8), (36.1, -18.8)),
        ((-36.8, -14.1), (-18.7, 36.8)),
        ((-17.1, -56.7), (-18.5, -60.2)),
        ((-18.5, -60.2), (-29.7, -54.6)),
        ((-29.7, -54.6), (-26.0, -44.0)),
        ((-26.0, -44.0), (-40.9, -34.9)),
    ):
        crenel(a, b, RANGE, TUFF)


def hall():
    def body():
        block(HALL_PLAN, HALL)

    def cuts():
        one((3.6, -20.9), (24.3, -20.3), 9.0, 3.4, 0.0, 4.6, 6.3, 2.0)
        row((3.6, -20.9), (24.3, -20.3), 2, 14.0, 19.0, 2.6, depth=0.9)
        row((3.6, -20.9), (24.3, -20.3), 3, 27.0, 29.0, 1.4)
        row((36.2, -20.3), (36.8, -37.0), 3, 27.0, 29.0, 1.4)
        for sill in (10.6, 15.4):
            row((36.2, -20.3), (36.8, -37.0), 3, sill, sill + 2.2, 1.5)
        for sill in (12.0, 22.0):
            row((36.3, -54.6), (3.6, -55.4), 4, sill, sill + 2.4, 1.5)
        one((36.3, -54.6), (3.6, -55.4), 16.4, 2.8, 16.0, 20.5, 20.5, 0.9)

    kit.carve(body, cuts)
    for a, b in zip(HALL_PLAN, HALL_PLAN[1:] + HALL_PLAN[:1]):
        crenel(a, b, HALL, TUFF, height=1.5)
    cx, cy = 19.8, -37.6
    kit.dome(11.0, HALL, 4.0, MARBLE, cx, cy, segments=48, steps=8)
    kit.cylinder(1.3, HALL + 3.6, HALL + 5.6, MARBLE, cx, cy, segments=12)
    kit.dome(1.5, HALL + 5.6, 0.9, MARBLE, cx, cy, segments=12, steps=3)


def chapel():
    mid = (CHAPEL_X1 - CHAPEL_X0) / 2
    court = ((CHAPEL_X0, CHAPEL_Y1), (CHAPEL_X1, CHAPEL_Y1))
    sea = ((CHAPEL_X1, CHAPEL_Y0), (CHAPEL_X0, CHAPEL_Y0))

    def body():
        kit.box(CHAPEL_X0, CHAPEL_Y0, 0.0, CHAPEL_X1, CHAPEL_Y1, CHAPEL, TUFF)
        kit.gable(CHAPEL_X0, CHAPEL_X1, CHAPEL_Y0, CHAPEL_Y1, CHAPEL, 5.0, TUFF, TERRACE)

    def cuts():
        one(*court, mid, 2.4, 0.0, 4.6, 4.6, 1.2, reveal=MARBLE)
        one(*court, mid, 1.2, 8.0, 9.6, 10.2, 0.6)
        with kit.side(*court):
            kit.hole(kit.trace(kit.Polygon(2.3, 20, x=mid, y=19.5)), 0.8, SHADE, VOID)
        one(*sea, mid, 1.8, 11.0, 20.5, 22.0, 0.9)

    kit.carve(body, cuts)
    with kit.side(*court):
        for u0, u1 in ((mid - 1.9, mid - 1.2), (mid + 1.2, mid + 1.9)):
            kit.box(u0, -0.05, 0.0, u1, 0.35, 4.6, MARBLE)
        kit.box(mid - 2.1, -0.05, 4.6, mid + 2.1, 0.45, 5.6, MARBLE)
        kit.surround(kit.trace(kit.Polygon(2.3, 20, x=mid, y=19.5)), 0.5, 0.25, TUFF)
    for x, y in ((-9.6, -56.4), (1.6, -56.6)):
        kit.prism(kit.trace(kit.Polygon(2.0, 8, start=22.5, x=x, y=y)), 0.0, 37.0, STONE)
        kit.needle(x, y, 37.0, 39.5, 2.15, STONE)
    kit.box(2.2, -24.0, 0.0, 5.4, -20.4, 36.0, STONE, top=TERRACE)


def tympanum(inset=0.0):
    half, rise = 5.1 - inset, 3.5 - inset * 0.8
    radius = (half * half + rise * rise) / (2 * rise)
    centre = ARCH_TOP + rise - radius
    reach = math.asin(half / radius)
    return [(5.0 + radius * math.sin(t), centre + radius * math.cos(t)) for t in (-reach + 2 * reach * i / 16 for i in range(17))]


def arch():
    def body():
        kit.box(0.0, -3.3, 0.0, 10.0, 0.0, ARCH_TOP, MARBLE)
        kit.prism(tympanum(), -3.3, 0.0, MARBLE, axis="y")

    def cuts():
        kit.hole(kit.opening(4.4, 0.0, 5.9, 8.1, u=5.0, steps=6), 3.2, RECESS, VOID)
        kit.hole([(1.0, 11.6), (9.0, 11.6), (9.0, 15.2), (1.0, 15.2)], 0.5, RECESS, RECESS)
        kit.hole(kit.opening(4.6, 17.4, 20.9, 23.2, u=5.0, steps=6), 3.0, RECESS, VOID)
        for u in (1.55, 3.85, 6.15, 8.45):
            kit.hole(kit.opening(1.6, 25.0, 27.9, 28.7, u=u), 0.8, RECESS, RECESS)
        kit.hole(tympanum(0.7), 0.4, RECESS, RECESS)

    with kit.side(ARCH_A, ARCH_B):
        kit.carve(body, cuts)
        for u0, u1 in ((0.4, 2.8), (7.2, 9.6)):
            kit.box(u0, -0.1, 0.0, u1, 1.1, 1.6, MARBLE)
        for u in (1.05, 2.15, 7.85, 8.95):
            kit.column(u, 0.55, 1.6, 8.4, 0.42, MARBLE)
        kit.box(-0.3, -0.1, 10.0, 10.3, 1.2, 11.2, MARBLE)
        for u0, u1 in ((0.2, 1.0), (9.0, 9.8)):
            kit.box(u0, -0.1, 11.2, u1, 0.5, 15.6, MARBLE)
        for k in range(6):
            kit.statue(1.75 + k * 1.3, -0.45, 11.7, 3.1, MARBLE, squash=0.45, width=0.9, segments=6)
        kit.box(-0.4, -0.1, 15.6, 10.4, 1.0, 16.4, MARBLE)
        for u0, u1 in ((0.6, 2.6), (7.4, 9.4)):
            kit.box(u0, -0.1, 16.4, u1, 0.9, 17.2, MARBLE)
        for u in (1.1, 2.1, 7.9, 8.9):
            kit.column(u, 0.45, 17.2, 6.4, 0.36, MARBLE)
        kit.box(-0.2, -0.1, 23.6, 10.2, 1.0, 24.6, MARBLE)
        for u in (1.55, 3.85, 6.15, 8.45):
            kit.statue(u, -0.4, 25.0, 2.7, MARBLE, squash=0.7)
        kit.box(-0.3, -0.1, 29.6, 10.3, 0.8, ARCH_TOP, MARBLE)
        kit.box(4.3, -2.2, TYMPANUM - 0.3, 5.7, -0.8, TYMPANUM + 0.6, MARBLE)
        kit.statue(5.0, -1.5, TYMPANUM + 0.6, 3.2, MARBLE, width=1.4)


def belts():
    for plan, outer in (
        ([(32.8, 36.8), (36.1, -18.8), (43.3, -18.5), (40.5, 31.9)], ((40.5, 31.9), (43.3, -18.5))),
        ([(-18.7, 36.8), (-28.4, 36.7), (-43.2, -6.5), (-36.8, -14.1)], ((-43.2, -6.5), (-28.4, 36.7))),
    ):
        kit.prism(plan, 0.0, BELT, STONE)
        crenel(*outer, BELT, STONE, height=1.3)


bases()
towers()
ranges()
hall()
chapel()
arch()
belts()

kit.finish("castel_nuovo")
