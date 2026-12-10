import math

import kit

STONE, SHADE, VOID, GOLD, TILE = "ochre", "ochre_shade", "void", "gilt", "verde"

CENTRE = (0.39, 0.28)
CORNER = 10.3
DOOR = 2

R1 = 7.9
PLINTH_R, PLINTH = 8.09, 0.6
STRING = 18.0
CORNICE_R, CORNICE, WALL = 8.22, 21.7, 22.4
PARAPET_R, TERRACE = 7.45, 21.6

R2 = 2.55
TOP2, CORNICE2_R, CORNICE2, WALL2 = 29.3, 2.75, 29.3, 29.9
PARAPET2_R, TERRACE2 = 2.25, 29.4

DRUM_R, DRUM_TOP = 1.37, 33.2
CAP_R, CAP_TOP = 1.76, 33.55
DOME_R, DOME_Z, DOME_RISE = 1.6, 33.6, 1.45


def corners(r):
    return [(r * math.sin(math.radians(30.0 * j)), r * math.cos(math.radians(30.0 * j))) for j in range(12)]


def faces(r):
    c = corners(r)
    return [(c[k], c[(k + 1) % 12]) for k in range(12)]


def apothem(r):
    return r * math.cos(math.radians(15.0))


def dodecagon(profile):
    kit.lathe(profile, STONE, segments=12, smooth=False)


# Square merlons with pyramid tops, `per` to each face of the dodecagon of corner radius r, their fronts flush with it.
def pointed(r, per, z, body, tip, width):
    for k, (a, b) in enumerate(faces(r)):
        for i in range(per):
            f = (i + 0.5) / per
            with kit.frame(a[0] + f * (b[0] - a[0]), a[1] + f * (b[1] - a[1]), turn=30.0 * k + 15.0):
                kit.box(-width / 2, -width, z, width / 2, 0.0, z + body, STONE)
                kit.needle(0.0, -width / 2, z + body, z + body + tip, width / math.sqrt(2.0), STONE, sides=4)


def hole(u, width, sill, spring, crown, depth, reveal=VOID, back=VOID):
    kit.hole(kit.opening(width, sill, spring, crown, u=u), depth, reveal, back)


def first_body():
    def body():
        dodecagon(
            [
                (PLINTH_R, 0.0),
                (PLINTH_R, PLINTH),
                (R1, PLINTH),
                (R1, STRING),
                (R1 + 0.16, STRING),
                (R1 + 0.16, STRING + 0.3),
                (R1, STRING + 0.3),
                (R1, CORNICE),
                (CORNICE_R, CORNICE),
                (CORNICE_R, WALL),
                (PARAPET_R, WALL),
                (PARAPET_R, TERRACE, SHADE),
                (0.0, TERRACE),
            ]
        )

    def cuts():
        for k, (a, b) in enumerate(faces(R1)):
            with kit.side(a, b) as length:
                mid = length / 2
                for u in (length / 4, 3 * length / 4):
                    hole(u, 1.3, 18.55, 19.85, 20.6, 0.3, SHADE, SHADE)
                    hole(u, 0.6, 18.85, 19.55, 19.85, 0.8)
                if k == DOOR:
                    hole(mid, 1.7, 0.0, 2.6, 3.6, 1.5)
                else:
                    hole(mid, 0.9, 4.6, 5.5, 5.95, 0.6)
                if k % 2 or k == DOOR:
                    hole(mid, 1.5, 8.9, 10.5, 11.25, 0.7)
                if k % 2 == 0:
                    hole(mid, 0.9, 15.9, 16.8, 17.25, 0.6)

    kit.carve(body, cuts)
    for k, (a, b) in enumerate(faces(R1)):
        if k % 2 or k == DOOR:
            with kit.side(a, b) as length:
                kit.box(length / 2 - 0.85, -0.05, 8.6, length / 2 + 0.85, 0.35, 9.45, VOID)
    pointed(CORNICE_R, 2, WALL, 0.85, 0.6, 0.9)


def second_body():
    def body():
        dodecagon(
            [
                (R2 + 0.17, TERRACE),
                (R2 + 0.17, 22.3),
                (R2, 22.3),
                (R2, 28.3, TILE),
                (R2 + 0.05, 28.3, TILE),
                (R2 + 0.05, 28.8),
                (R2, 28.8),
                (R2, CORNICE2),
                (CORNICE2_R, CORNICE2),
                (CORNICE2_R, WALL2),
                (PARAPET2_R, WALL2),
                (PARAPET2_R, TERRACE2, SHADE),
                (0.0, TERRACE2),
            ]
        )

    def cuts():
        for a, b in faces(R2):
            with kit.side(a, b) as length:
                hole(length / 2, 0.85, 24.1, 26.4, 27.0, 0.3, SHADE, SHADE)
                kit.hole([(length / 2 - 0.45, 27.25), (length / 2 + 0.45, 27.25), (length / 2 + 0.45, 27.7), (length / 2 - 0.45, 27.7)], 0.06, TILE, TILE)

    kit.carve(body, cuts)
    pointed(CORNICE2_R, 1, WALL2, 0.55, 0.35, 0.55)


def lantern():
    def body():
        kit.lathe(
            [
                (DRUM_R + 0.13, TERRACE2),
                (DRUM_R + 0.13, WALL2),
                (DRUM_R, WALL2),
                (DRUM_R, DRUM_TOP),
                (CAP_R, DRUM_TOP),
                (CAP_R, CAP_TOP),
                (DOME_R, CAP_TOP),
                (DOME_R, DOME_Z),
                (0.0, DOME_Z),
            ],
            STONE,
            segments=32,
        )

    def cuts():
        for bearing in (15.0, 105.0, 195.0, 285.0):
            with kit.frame(DRUM_R * math.sin(math.radians(bearing)), DRUM_R * math.cos(math.radians(bearing)), turn=bearing):
                kit.hole(kit.trace(kit.Polygon(0.34, 12, x=0.0, y=32.35)), 0.5, VOID, VOID)

    kit.carve(body, cuts)
    kit.dome(DOME_R, DOME_Z, DOME_RISE, GOLD, segments=32, steps=8)
    kit.lathe(
        [(0.42, DOME_Z + DOME_RISE - 0.05), (0.42, 35.5), (0.24, 35.72), (0.3, 35.95), (0.22, 36.15), (0.07, 36.3), (0.0, 36.75)],
        GOLD,
        segments=12,
    )


with kit.frame(*CENTRE, turn=CORNER):
    first_body()
    second_body()
    lantern()

kit.finish("torre_del_oro")
