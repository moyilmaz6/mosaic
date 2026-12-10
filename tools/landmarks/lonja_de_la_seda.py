import kit

STONE, SHADE, VOID, ROOF = "ochre", "ochre_shade", "void", "tile"

HALL = (-25.8, -1.6, -19.4, 19.6)
TOWER = (-2.8, 6.9, 9.7, 19.6)
CONSOLAT = (6.9, 25.8, 9.7, 19.6)
GALLERY = (6.9, 26.15, 9.35, 19.95)
RANGE = (-1.6, 25.4, -19.5, -10.6)
COURT_WALL = (24.5, 25.4, -10.6, 9.7)
TURRET = (-0.1, 8.2, 1.7)

HALL_CORNICE, HALL_WALK, HALL_PARAPET, HALL_RIDGE = 18.3, 18.9, 19.6, 4.2
TOWER_CORNICE, TOWER_WALK, TOWER_PARAPET = 25.6, 26.0, 27.0
CORBEL, GALLERY_SILL, CONSOLAT_WALK, CONSOLAT_PARAPET, CONSOLAT_RIDGE = 15.9, 17.1, 21.2, 21.7, 2.4
RANGE_WALK, RANGE_PARAPET = 8.0, 8.6
COURT_TOP = 7.0
TURRET_TOP = 19.6


# The sides of a box (x0, x1, y0, y1) walked clockwise from its +y face: +y, +x, -y, -x; each outside on the left.
def sides(box):
    x0, x1, y0, y1 = box
    corners = [(x0, y1), (x1, y1), (x1, y0), (x0, y0)]
    return list(zip(corners, corners[1:] + corners[:1]))


def loop(box):
    return kit.Loop([a for a, _ in sides(box)])


def hole(u, width, sill, spring, crown, depth, reveal=SHADE, back=VOID):
    kit.hole(kit.opening(width, sill, spring, crown, u=u), depth, reveal, back)


def roundel(u, z, r, depth):
    kit.hole(kit.trace(kit.Polygon(r, 10, x=u, y=z)), depth, SHADE, SHADE)


# Inside a side frame: merlons from z on the face, one square in plan at the side's first corner, the rest evenly spaced.
def battlement(z, height, pitch, width, depth, length, corner=True):
    n = max(1, round((length - width) / pitch))
    step = (length - width) / n
    for k in range(1, n):
        u = width / 2 + k * step
        kit.box(u - width / 2, -depth, z, u + width / 2, 0.0, z + height, STONE)
    if corner:
        notch = [(0.0, 0.0), (width, 0.0), (width, -depth), (depth, -depth), (depth, -width), (0.0, -width)]
        kit.prism(notch, z, z + height, STONE)


def spout(u, z):
    kit.box(u - 0.3, -0.2, z - 0.3, u + 0.3, 1.1, z + 0.3, STONE)


def corner_spouts(box, z, which=(0, 1, 2, 3)):
    x0, x1, y0, y1 = box
    corners = ((x1, y1, 45.0), (x1, y0, 135.0), (x0, y0, 225.0), (x0, y1, 315.0))
    for x, y, bearing in (corners[i] for i in which):
        with kit.frame(x, y, turn=bearing):
            kit.box(-0.3, -0.2, z - 0.3, 0.3, 1.3, z + 0.3, STONE)


def panel(u, width, z0, z1):
    kit.surround(kit.opening(width, z0, z1, z1, u=u), 0.3, 0.2, STONE)


def frame_window(u, width, sill, spring, crown):
    kit.surround(kit.opening(width, sill, spring, crown, u=u), 0.3, 0.2, STONE)


def hall():
    front, east, back, west = sides(HALL)

    def centre(a, b, length):
        return (TOWER[0] - HALL[0]) / 2 if (a, b) == front else length / 2

    def hall_body():
        kit.prism([a for a, _ in sides(HALL)], 0.0, HALL_WALK, STONE)

    def hall_cuts():
        for a, b in (front, back):
            with kit.side(a, b) as length:
                c = centre(a, b, length)
                sill = 0.75 if (a, b) == front else 0.0
                hole(c, 5.4, sill, 8.6, 11.8, 0.5, SHADE, SHADE)
                hole(c, 3.6, sill, 8.2, 10.6, 1.4)
                for u in (c - 6.6, c + 6.6):
                    hole(u, 3.0, 2.4, 7.7, 9.6, 0.9)
        with kit.side(*west) as length:
            for k in range(5):
                u = (k + 0.5) * length / 5
                if k == 2:
                    hole(u, 4.6, 0.0, 8.0, 11.0, 0.5, SHADE, SHADE)
                    hole(u, 3.2, 0.0, 7.6, 9.6, 1.4)
                else:
                    hole(u, 2.8, 1.8, 7.0, 8.8, 0.9)
        with kit.side(*east) as length:
            c = HALL[3] - (TOWER[2] + RANGE[3]) / 2
            hole(c, 3.0, 0.0, 5.6, 7.3, 1.2)
            for u in (c - 5.2, c + 5.2):
                hole(u, 2.6, 1.4, 6.6, 8.3, 0.9)

    kit.carve(hall_body, hall_cuts)

    for a, b in (front, back):
        with kit.side(a, b) as length:
            c = centre(a, b, length)
            for u in (c - 6.6, c + 6.6):
                frame_window(u, 3.0, 2.4, 7.7, 9.6)
                panel(u, 5.6, 11.6, 16.6)
            for u in (c - 3.4, c + 3.4):
                kit.box(u - 0.3, 0.0, 0.5, u + 0.3, 0.3, HALL_CORNICE, STONE)
                spout(u, HALL_CORNICE)
            kit.box(c - 0.3, 0.0, 11.8, c + 0.3, 0.35, 14.6, STONE)
            if (a, b) == front:
                for k, run in enumerate((1.2, 0.8, 0.4)):
                    kit.box(c - 3.0, 0.0, 0.25 * k, c + 3.0, run, 0.25 * (k + 1), STONE)
    with kit.side(*west) as length:
        for k in range(5):
            u = (k + 0.5) * length / 5
            panel(u, 5.6, 11.2, 16.4)
            if k != 2:
                frame_window(u, 2.8, 1.8, 7.0, 8.8)
            if k:
                spout(k * length / 5, HALL_CORNICE)
    with kit.side(*east) as length:
        c = HALL[3] - (TOWER[2] + RANGE[3]) / 2
        for u in (c - 5.2, c + 5.2):
            frame_window(u, 2.6, 1.4, 6.6, 8.3)
            spout(u, HALL_CORNICE)

    ring = loop(HALL)
    kit.wall(ring, HALL_CORNICE, HALL_WALK, 0.6, STONE, offset=0.35)
    kit.wall(ring, HALL_WALK, HALL_PARAPET, 0.7, STONE)
    for a, b in sides(HALL):
        with kit.side(a, b) as length:
            battlement(HALL_PARAPET, 1.7, 2.1, 1.3, 0.7, length)
    corner_spouts(HALL, HALL_CORNICE)
    x0, x1, y0, y1 = HALL
    kit.hip(x0 + 0.7, x1 - 0.7, y0 + 0.7, y1 - 0.7, HALL_WALK, HALL_RIDGE, ROOF)


def tower():
    front, east, back, west = sides(TOWER)

    def tower_body():
        kit.prism([a for a, _ in sides(TOWER)], 0.0, TOWER_WALK, STONE)

    def tower_cuts():
        with kit.side(*front) as length:
            c = length / 2
            hole(c, 2.2, 5.2, 9.0, 10.7, 0.8)
            hole(c, 2.4, 13.0, 16.6, 16.6, 0.6)
            hole(c, 1.4, 20.6, 23.0, 23.0, 0.6)
        with kit.side(*back) as length:
            for z in (10.0, 14.2):
                hole(3.0, 1.2, z, z + 2.2, z + 2.2, 0.5)
            hole(length / 2, 1.4, 20.6, 23.0, 23.0, 0.6)
        with kit.side(*west) as length:
            hole(length / 2, 1.4, 21.4, 23.6, 23.6, 0.6)
        with kit.side(*east) as length:
            hole(length / 2, 1.2, 23.8, 25.0, 25.0, 0.5)

    kit.carve(tower_body, tower_cuts)
    with kit.side(*front) as length:
        c = length / 2
        kit.box(c - 0.15, -0.6, 13.0, c + 0.15, 0.0, 16.6, STONE)
        frame_window(c, 2.2, 5.2, 9.0, 10.7)

    ring = loop(TOWER)
    kit.wall(ring, TOWER_CORNICE, TOWER_WALK, 0.6, STONE, offset=0.3)
    kit.wall(ring, TOWER_WALK, TOWER_PARAPET, 0.6, STONE)
    for a, b in sides(TOWER):
        with kit.side(a, b) as length:
            battlement(TOWER_PARAPET, 1.7, 1.9, 1.2, 0.6, length)
    corner_spouts(TOWER, TOWER_CORNICE)


def turret():
    x, y, r = TURRET
    kit.cylinder(r, 0.0, TURRET_TOP, STONE, x, y, segments=16)
    kit.dome(r + 0.15, TURRET_TOP, 1.3, STONE, x, y, segments=16, steps=4)


def consolat():
    front, east, back, _ = sides(CONSOLAT)

    def consolat_body():
        kit.prism([a for a, _ in sides(CONSOLAT)], 0.0, CORBEL, STONE)

    def consolat_cuts():
        with kit.side(*front) as length:
            for k in range(4):
                u = (k + 0.5) * length / 4
                hole(u, 1.9, 8.0, 12.2, 12.2, 0.6)
                hole(u, 1.3, 2.6, 4.8, 4.8, 0.6)
        with kit.side(*back) as length:
            for u in (0.3 * length, 0.7 * length):
                hole(u, 2.3, 9.8, 13.4, 13.4, 0.6)
            hole(0.5 * length, 2.0, 0.0, 2.8, 3.8, 0.8)
        with kit.side(*east) as length:
            for u in (0.3 * length, 0.7 * length):
                hole(u, 1.9, 8.0, 12.2, 12.2, 0.6)
            hole(0.5 * length, 1.3, 2.6, 4.8, 4.8, 0.6)

    kit.carve(consolat_body, consolat_cuts)
    for a, b in (front, east):
        with kit.side(a, b) as length:
            count = 4 if (a, b) == front else 2
            for k in range(count):
                u = (k + 0.5) * length / count if (a, b) == front else (0.3 + 0.4 * k) * length
                kit.box(u - 0.15, -0.6, 8.0, u + 0.15, 0.0, 12.2, STONE)
    with kit.side(*back) as length:
        for u in (0.3 * length, 0.7 * length):
            kit.box(u - 0.15, -0.6, 9.8, u + 0.15, 0.0, 13.4, STONE)
    kit.wall(loop(CONSOLAT), CORBEL - 0.5, CORBEL, 0.6, STONE, offset=0.35)

    gallery_sides = sides(GALLERY)[:3]

    def gallery_body():
        kit.prism([a for a, _ in sides(GALLERY)], CORBEL, CONSOLAT_WALK, STONE)

    def gallery_cuts():
        for i, (a, b) in enumerate(gallery_sides):
            with kit.side(a, b) as length:
                n = 4 if i == 1 else 8
                for k in range(n):
                    u = (k + 0.5) * length / n
                    blind = i == 2 and k == 0
                    hole(u, 1.3, GALLERY_SILL, 18.75, 19.4, 0.15 if blind else 0.5, SHADE, SHADE if blind else VOID)
                    hole(u, 1.4, 16.2, 16.85, 16.85, 0.12, SHADE, SHADE)
                    for f in (0.25, 0.75):
                        roundel((k + f) * length / n, 20.7, 0.45, 0.15)

    kit.carve(gallery_body, gallery_cuts)
    for i, (a, b) in enumerate(gallery_sides):
        with kit.side(a, b) as length:
            kit.box(0.0, 0.0, 19.75, length, 0.2, 20.05, STONE)
            for k in (1, 2, 3) if i != 1 else (1,):
                spout(k * length / (4 if i != 1 else 2), 20.0)
    corner_spouts(GALLERY, 20.0, which=(0, 1))

    kit.wall(loop(GALLERY), CONSOLAT_WALK, CONSOLAT_PARAPET, 0.6, STONE)
    for a, b in gallery_sides:
        with kit.side(a, b) as length:
            battlement(CONSOLAT_PARAPET, 1.6, 2.2, 1.3, 0.6, length)
    x0, x1, y0, y1 = GALLERY
    kit.hip(x0 + 0.6, x1 - 0.6, y0 + 0.6, y1 - 0.6, CONSOLAT_WALK, CONSOLAT_RIDGE, ROOF)


def back_range():
    front, east, back, _ = sides(RANGE)

    def range_body():
        kit.prism([a for a, _ in sides(RANGE)], 0.0, RANGE_WALK, STONE)

    def range_cuts():
        for a, b in (front, back):
            with kit.side(a, b) as length:
                for k in range(6):
                    u = (k + 0.5) * length / 6
                    hole(u, 1.3, 1.2, 3.2, 3.2, 0.5)
                    hole(u, 1.2, 4.8, 6.6, 6.6, 0.5)
        with kit.side(*east) as length:
            for u in (0.3 * length, 0.7 * length):
                hole(u, 1.3, 1.2, 3.2, 3.2, 0.5)
                hole(u, 1.2, 4.8, 6.6, 6.6, 0.5)

    kit.carve(range_body, range_cuts)
    kit.wall(loop(RANGE), RANGE_WALK, RANGE_PARAPET, 0.5, STONE)
    for a, b in (east, back):
        with kit.side(a, b) as length:
            battlement(RANGE_PARAPET, 1.5, 2.2, 1.2, 0.5, length)


def court_wall():
    _, east, _, _ = sides(COURT_WALL)

    def court_body():
        kit.prism([a for a, _ in sides(COURT_WALL)], 0.0, COURT_TOP, STONE)

    def court_cuts():
        with kit.side(*east) as length:
            hole(0.3 * length, 2.2, 0.0, 2.4, 3.5, 0.5)
            for u in (0.55 * length, 0.8 * length):
                hole(u, 2.6, 2.6, 5.6, 5.6, 0.5)

    kit.carve(court_body, court_cuts)
    with kit.side(*east) as length:
        battlement(COURT_TOP, 1.5, 2.2, 1.2, COURT_WALL[1] - COURT_WALL[0], length, corner=False)


hall()
tower()
turret()
consolat()
back_range()
court_wall()

kit.finish("lonja_de_la_seda")
