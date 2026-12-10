import kit

WALL, SHADE, VOID, ROOF = "marble", "marble_shade", "void", "brick_red"
BRICK, STUCCO, WATER = "travertine", "brick_ochre", "seat_blue"

AXIS = 2.35
COURT = (-3.0, 7.7, -23.1, 27.5)

GALLERY = (-7.0, -3.0, -16.7, 30.9)
ARCADE = (-16.7, 27.5)
LOOKOUT = (-9.1, -4.0, 1.4, 7.9)
PORTICO = (-3.0, 7.7, 27.5, 30.9)
HALL = (-3.2, 12.7, 30.9, 36.3)
TOWER = (-8.6, -3.2, 30.9, 36.3)
BAY = (1.1, 6.4, 36.3, 40.8)
EAST = (7.7, 13.3, -23.1, 30.9)
SOUTH = (-3.7, 8.9, -29.0, -23.1)
SOUTH_BAY = (AXIS - 2.0, AXIS + 2.0, -29.0, -22.3)
SULTANA = (12.7, 32.6, 29.4, 35.3)
SULTANA_END = (12.5, 16.3, 35.3, 38.7)
ENTRANCE = [
    ((-29.0, -14.2, -37.2, -30.5), 6.5),
    ((-14.2, -3.7, -37.2, -32.2), 6.5),
    ((-29.0, -14.2, -21.8, -16.7), 6.0),
    ((-14.2, -3.0, -20.4, -16.7), 6.0),
    ((-18.4, -14.2, -30.5, -21.8), 6.0),
    ((8.9, 14.6, -45.5, -23.1), 6.5),
    ((6.3, 8.9, -32.8, -29.0), 4.5),
]
OUTWARD = ["sw", "s", "", "", "", "es", ""]
COURT_WALLS = [(-29.0, -27.1, -30.5, -21.8), (-4.5, -3.0, -32.2, -20.4)]

GALLERY_EAVE, GALLERY_RIDGE = 4.6, 5.9
LOOKOUT_EAVE, LOOKOUT_RIDGE = 6.2, 7.4
PORTICO_TOP, PORTICO_ROOF = 5.2, 7.0
HALL_EAVE, HALL_RISE = 12.5, 2.0
TOWER_EAVE, TOWER_RISE = 14.0, 2.0
EAST_EAVE, EAST_RISE = 6.5, 1.5
SOUTH_EAVE, BAY_EAVE = 6.6, 8.4
SULTANA_EAVE = 8.0
EAVES = 0.3
SLOPE = 0.28

CHANNEL, KERB, WALK, WATER_TOP, KERB_TOP, WALK_TOP = 0.8, 0.25, 1.25, 0.12, 0.35, 0.15
POOL = [(15.5, 9.6), (25.6, 9.6), (25.6, 25.8), (22.3, 25.8), (22.3, 12.3), (18.5, 12.3), (18.5, 25.8), (15.5, 25.8)]
BASIN = (19.1, 21.8, 17.7, 19.4)


# The sides of a box (x0, x1, y0, y1) walked clockwise from its +y face: +y, +x, -y, -x; each outside on the left.
def sides(box):
    x0, x1, y0, y1 = box
    corners = [(x0, y1), (x1, y1), (x1, y0), (x0, y0)]
    return list(zip(corners, corners[1:] + corners[:1]))


# The side of a box facing "n", "e", "s" or "w" (model frame), and a map from a model coordinate along it to u.
def face(box, which):
    x0, x1, y0, y1 = box
    north, east, south, west = sides(box)
    return {
        "n": (north, lambda x: x - x0),
        "e": (east, lambda y: y1 - y),
        "s": (south, lambda x: x1 - x),
        "w": (west, lambda y: y - y0),
    }[which]


def prism(box, z0, z1, colour, edges=None):
    x0, x1, y0, y1 = box
    kit.prism([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], z0, z1, colour, edges=edges)


def hip(box, z, rise=None):
    x0, x1, y0, y1 = box
    rise = SLOPE * min(x1 - x0, y1 - y0) if rise is None else rise
    kit.hip(x0 - EAVES, x1 + EAVES, y0 - EAVES, y1 + EAVES, z, rise, ROOF)


def arch(u, width, sill, crown, depth, reveal=SHADE, back=VOID):
    kit.hole(kit.opening(width, sill, crown - width / 2, crown, u=u), depth, reveal, back)


def window(u, width, sill, head, depth, reveal=SHADE, back=VOID):
    kit.hole(kit.opening(width, sill, head, head, u=u), depth, reveal, back)


def bays(a, b, count):
    step = (b - a) / count
    return [a + (k + 0.5) * step for k in range(count)]


def gallery():
    x0, x1, y0, y1 = GALLERY

    def gallery_body():
        prism(GALLERY, 0.0, GALLERY_EAVE, WALL)

    def gallery_cuts():
        prism((x0 + 0.6, x1 - 0.6, ARCADE[0] + 0.5, ARCADE[1] - 0.5), -0.5, 3.6, SHADE)
        (a, b), u = face(GALLERY, "e")
        with kit.side(a, b):
            for y in bays(*ARCADE, 18):
                arch(u(y), 1.6, -0.5, 3.4, 1.0)
        (a, b), u = face(GALLERY, "w")
        with kit.side(a, b):
            for y in bays(ARCADE[0], LOOKOUT[2] - 0.4, 9) + bays(LOOKOUT[3] + 0.4, ARCADE[1], 9):
                arch(u(y), 1.4, 1.1, 3.2, 1.0)

    kit.carve(gallery_body, gallery_cuts)
    kit.gable(x0 - EAVES, x1 + EAVES, y0, y1, GALLERY_EAVE, GALLERY_RIDGE - GALLERY_EAVE, WALL, ROOF)

    lx0, lx1, ly0, ly1 = LOOKOUT

    def lookout_body():
        prism(LOOKOUT, 0.0, LOOKOUT_EAVE, WALL)

    def lookout_cuts():
        (a, b), u = face(LOOKOUT, "w")
        with kit.side(a, b):
            for y in bays(ly0, ly1, 3):
                arch(u(y), 1.2, 1.1, 3.4, 0.9)
            window(u((ly0 + ly1) / 2), 0.7, 4.4, 5.3, 0.4)

    kit.carve(lookout_body, lookout_cuts)
    gable_end = [(ly0 - EAVES, LOOKOUT_EAVE), (ly1 + EAVES, LOOKOUT_EAVE), ((ly0 + ly1) / 2, LOOKOUT_RIDGE)]
    kit.prism(gable_end, lx0 - EAVES, lx1, WALL, axis="x", edges=[WALL, ROOF, ROOF])


def north_pavilion():
    px0, px1, py0, py1 = PORTICO
    widths, crowns, offsets = (1.4, 1.9, 2.8, 1.9, 1.4), (3.3, 3.8, 4.4, 3.8, 3.3), (-4.1, -2.3, 0.0, 2.3, 4.1)

    def portico_body():
        prism(PORTICO, 0.0, PORTICO_TOP, WALL, edges=[STUCCO, WALL, WALL, WALL])

    def portico_cuts():
        prism((px0 + 0.4, px1 - 0.4, py0 + 0.6, py1 - 0.6), -0.5, 4.5, SHADE)
        (a, b), u = face(PORTICO, "s")
        with kit.side(a, b):
            for w, c, d in zip(widths, crowns, offsets):
                arch(u(AXIS + d), w, -0.5, c, 1.0)

    kit.carve(portico_body, portico_cuts)
    kit.prism([(py0 - EAVES, PORTICO_TOP), (py1, PORTICO_TOP), (py1, PORTICO_ROOF)], px0, px1, ROOF, axis="x")

    def hall_body():
        prism(HALL, 0.0, HALL_EAVE, WALL)

    def hall_cuts():
        (a, b), u = face(HALL, "s")
        with kit.side(a, b):
            for d in (-3.7, 0.0, 3.7):
                window(u(AXIS + d), 3.0, 9.6, 12.0, 1.6)
                for e in (-0.75, 0.75):
                    arch(u(AXIS + d + e), 0.9, 7.4, 8.75, 0.5)
            window(u(11.0), 0.6, 9.0, 9.9, 0.4)
        (a, b), u = face(HALL, "n")
        with kit.side(a, b):
            for x in (-1.5, 8.0, 11.0):
                arch(u(x), 0.9, 9.4, 10.9, 0.5)
        (a, b), u = face(HALL, "e")
        with kit.side(a, b):
            arch(u(33.6), 1.0, 9.4, 11.0, 0.5)

    kit.carve(hall_body, hall_cuts)
    hip(HALL, HALL_EAVE, HALL_RISE)

    def tower_body():
        prism(TOWER, 0.0, TOWER_EAVE, WALL)

    def tower_cuts():
        for which in "nsw":
            (a, b), _ = face(TOWER, which)
            with kit.side(a, b) as length:
                for e in (-0.6, 0.6):
                    arch(length / 2 + e, 0.8, 12.0, 13.4, 0.6)
        (a, b), _ = face(TOWER, "w")
        with kit.side(a, b) as length:
            for sill in (3.8, 6.8, 9.6):
                arch(length / 2, 0.8, sill, sill + 1.4, 0.5)
        (a, b), _ = face(TOWER, "s")
        with kit.side(a, b) as length:
            window(length / 2, 0.8, 8.2, 9.0, 0.4)

    kit.carve(tower_body, tower_cuts)
    hip(TOWER, TOWER_EAVE, TOWER_RISE)

    def bay_body():
        prism(BAY, 0.0, 8.0, WALL)

    def bay_cuts():
        (a, b), u = face(BAY, "n")
        with kit.side(a, b) as length:
            for k in (-1, 0, 1):
                arch(length / 2 + 1.5 * k, 1.0, 4.6, 6.4, 0.6)

    kit.carve(bay_body, bay_cuts)
    hip(BAY, 8.0)


def east_range():
    x0, x1, y0, y1 = EAST

    def east_body():
        prism(EAST, 0.0, EAST_EAVE, BRICK)

    def east_cuts():
        (a, b), u = face(EAST, "w")
        with kit.side(a, b):
            for y in bays(y0 + 1.0, y1 - 4.0, 20):
                arch(u(y), 0.8, 4.0, 5.4, 0.5)
            for y in bays(y0 + 1.0, y1 - 4.0, 7):
                window(u(y), 1.5, -0.5, 2.7, 0.6)
        (a, b), u = face(EAST, "e")
        with kit.side(a, b):
            for y in bays(y0 + 1.0, SULTANA[2] - 0.6, 14):
                arch(u(y), 0.8, 4.0, 5.4, 0.5)

    kit.carve(east_body, east_cuts)
    kit.gable(x0 - EAVES, x1 + EAVES, y0, y1, EAST_EAVE, EAST_RISE, BRICK, ROOF)


def south_pavilion():
    def south_body():
        prism(SOUTH, 0.0, SOUTH_EAVE, WALL)

    def south_cuts():
        (a, b), u = face(SOUTH, "n")
        with kit.side(a, b):
            for d in (-4.2, 4.2):
                for e in (-0.55, 0.55):
                    arch(u(AXIS + d + e), 0.8, 3.9, 5.4, 0.5)

    kit.carve(south_body, south_cuts)
    hip(SOUTH, SOUTH_EAVE)

    def bay_body():
        prism(SOUTH_BAY, 0.0, BAY_EAVE, WALL, edges=[WALL, WALL, STUCCO, WALL])

    def bay_cuts():
        (a, b), u = face(SOUTH_BAY, "n")
        with kit.side(a, b):
            for d in (-1.2, 0.0, 1.2):
                arch(u(AXIS + d), 0.9, -0.5, 2.45, 0.7)
            arch(u(AXIS), 1.3, 3.6, 5.65, 0.7)
            arch(u(AXIS), 1.0, 6.6, 7.9, 0.5)

    kit.carve(bay_body, bay_cuts)
    hip(SOUTH_BAY, BAY_EAVE)


def entrance():
    for (box, eave), outward in zip(ENTRANCE, OUTWARD):

        def range_body(box=box, eave=eave):
            prism(box, 0.0, eave, WALL)

        def range_cuts(box=box, outward=outward):
            for which in outward:
                (a, b), _ = face(box, which)
                with kit.side(a, b) as length:
                    for u in bays(0.0, length, max(1, round(length / 3.2))):
                        arch(u, 0.8, 3.6, 5.0, 0.5)

        if outward:
            kit.carve(range_body, range_cuts)
        else:
            range_body()
        hip(box, eave)
    for box in COURT_WALLS:
        x0, x1, y0, y1 = box
        prism(box, 0.0, 4.2, WALL)
        kit.gable(x0 - 0.1, x1 + 0.1, y0, y1, 4.2, 0.4, WALL, ROOF)


def sultana():
    x0, x1, y0, y1 = SULTANA

    def sultana_body():
        prism(SULTANA, 0.0, SULTANA_EAVE, WALL)

    def sultana_cuts():
        prism((x0 + 0.6, x1 - 0.6, y0 + 0.6, y0 + 3.0), -0.5, 3.8, SHADE)
        (a, b), u = face(SULTANA, "s")
        with kit.side(a, b):
            for x in bays(x0 + 0.6, x1 - 0.6, 7):
                arch(u(x), 2.1, -0.5, 3.6, 1.0)
            for x in bays(x0 + 0.6, x1 - 0.6, 8):
                arch(u(x), 1.7, 5.0, 7.2, y1 - y0 + 0.5)

    kit.carve(sultana_body, sultana_cuts)
    hip(SULTANA, SULTANA_EAVE, 1.6)
    prism(SULTANA_END, 0.0, 7.0, WALL)
    hip(SULTANA_END, 7.0)


def acequia():
    x0, x1, y0, y1 = COURT
    c0, c1 = y0 + 1.1, y1 - 1.3
    half = CHANNEL
    for side in (-1, 1):
        inner, outer = AXIS + side * (half + KERB), AXIS + side * (half + KERB + WALK)
        prism((min(inner, outer), max(inner, outer), c0, c1), 0.0, WALK_TOP, BRICK)
        kerb = AXIS + side * half
        prism((min(kerb, inner), max(kerb, inner), c0, c1), 0.0, KERB_TOP, BRICK)
    prism((x0, x1, c1, y1), 0.0, WALK_TOP, BRICK)
    prism((x0, x1, y0, c0), 0.0, WALK_TOP, BRICK)
    prism((AXIS - half, AXIS + half, c0, c1), 0.0, WATER_TOP, WATER)


def sultana_pool():
    kit.prism(POOL, 0.0, WATER_TOP, WATER)
    kit.wall(kit.Loop(POOL), 0.0, KERB_TOP, 0.3, BRICK, offset=0.3)
    bx0, bx1, by0, by1 = BASIN
    prism(BASIN, 0.0, WATER_TOP, WATER)
    kit.wall(kit.Loop([(bx0, by0), (bx1, by0), (bx1, by1), (bx0, by1)]), 0.0, KERB_TOP, 0.25, BRICK, offset=0.25)


gallery()
north_pavilion()
east_range()
south_pavilion()
entrance()
sultana()
acequia()
sultana_pool()

kit.finish("generalife")
