import math

import kit

STONE, SHADE, VOID, TILE, LEAD, WHITE = "travertine", "travertine_shade", "void", "brick_red", "lead", "marble"

THICK, WALK, PARAPET, LIP = 3.0, 8.0, 1.0, 0.9
MERLON_H, MERLON_W, MERLON_D, MERLON_PITCH, MERLON_CAP = 1.3, 1.4, 0.9, 2.5, 0.3

# (x, y, radius, walk, parapet inset): the round towers' centres from OpenStreetMap, their girths and heights from Wikipedia.
SARICA = (-48.2, 113.1, 11.65, 25.4, 1.3)
ZAGANOS = (-45.4, -112.0, 13.35, 18.4, 1.8)
HALIL = (41.75, 3.3, 11.65)
HALIL_LOW, HALIL_DRUM, HALIL_TOP = 15.0, 7.9, 19.4

SMALL_R = 5.7
# (x, y, walk, sides): sides 0 is round.
SMALL = [
    (24.7, 19.3, 11.0, 0),
    (1.5, 98.2, 11.5, 8),
    (-40.8, 67.3, 10.5, 0),
    (-41.9, 33.2, 10.5, 8),
    (-40.1, 1.2, 10.5, 0),
    (-39.5, -24.6, 10.5, 8),
    (-33.7, -62.8, 10.5, 0),
    (49.1, -71.6, 10.5, 0),
    (45.9, -36.2, 10.5, 8),
]
CORNER = (54.0, -104.9, 16.5)

# The curtain walls' outer faces from OpenStreetMap, each walked with the courtyard on its left, tower to tower.
WALLS = [
    [(37.3, 10.1), (28.7, 15.2)],
    [(18.5, 21.3), (6.5, 37.4), (7.5, 84.8), (7.0, 99.1)],
    [(-0.9, 103.4), (-3.4, 102.2), (-5.5, 100.3), (-6.7, 97.7), (-13.2, 105.4), (-18.0, 110.4), (-23.6, 111.3),
     (-29.4, 111.3), (-35.0, 110.3)],
    [(-50.7, 101.4), (-42.0, 73.7)],
    [(-41.5, 61.6), (-41.2, 57.0), (-40.9, 40.4)],
    [(-41.1, 27.5), (-41.1, 23.5), (-41.8, 6.6)],
    [(-41.9, -4.2), (-41.3, -14.3), (-40.7, -19.1)],
    [(-38.9, -30.2), (-38.2, -34.3), (-35.8, -43.7), (-32.9, -53.1), (-33.3, -57.2)],
    [(-35.8, -68.1), (-43.6, -89.5), (-47.2, -99.6)],
    [(-32.1, -110.0), (-30.6, -107.6), (-28.7, -105.1), (-26.4, -103.2), (-23.6, -101.7), (-19.7, -100.9),
     (-15.8, -100.4), (-10.4, -100.3), (-5.1, -100.9), (0.1, -103.4), (5.7, -105.1), (11.5, -106.0), (16.4, -106.2),
     (21.3, -105.7), (31.2, -106.2), (40.9, -107.4), (49.7, -108.6)],
    [(51.9, -99.6), (50.1, -77.2)],
    [(49.1, -66.0), (47.1, -41.8)],
    [(44.8, -30.7), (39.8, -17.6), (40.2, -5.4)],
]

MOSQUE = (-10.1, -0.65)
MOSQUE_TURN = 152.3
MOSQUE_L, MOSQUE_W, EAVES, RIDGE = 13.2, 9.7, 5.4, 2.6


# One merlon on z, its outer face on y = 0 facing +y, under a tile cap.
def merlon(u, z):
    w = MERLON_W / 2
    kit.box(u - w, -MERLON_D, z, u + w, 0.0, z + MERLON_H, STONE)
    kit.box(u - w - 0.06, -MERLON_D - 0.06, z + MERLON_H, u + w + 0.06, 0.06, z + MERLON_H + MERLON_CAP, TILE)


def straight(a, b, z):
    with kit.side(a, b) as length:
        count = max(1, round(length / MERLON_PITCH))
        for k in range(count):
            merlon((k + 0.5) * length / count, z)


def circle(x, y, r, z):
    count = max(4, round(2 * math.pi * r / MERLON_PITCH))
    for k in range(count):
        b = 360.0 * k / count
        with kit.frame(x + r * math.sin(math.radians(b)), y + r * math.cos(math.radians(b)), turn=b):
            merlon(0.0, z)


def curtain(points):
    kit.strip(points, 0.0, THICK, 0.0, WALK, STONE)
    kit.strip(points, 0.0, LIP, WALK, WALK + PARAPET, STONE)
    for a, b in zip(points, points[1:]):
        if math.dist(a, b) > MERLON_PITCH:
            straight(b, a, WALK + PARAPET)


# Slits (bearing, z) in a round drum of radius r round (x, y), inside carve's cuts.
def slits(x, y, r, rows, count, start=0.0, width=0.9, height=1.6):
    for z in rows:
        for k in range(count):
            b = start + 360.0 * k / count + (180.0 / count if rows.index(z) % 2 else 0.0)
            with kit.frame(x + r * math.sin(math.radians(b)), y + r * math.cos(math.radians(b)), turn=b):
                kit.hole(kit.opening(width, z, z + height, z + height), 1.2, SHADE, VOID, proud=0.6)


# A round tower of radius r from z0, its parapet `inset` in from the face at walk, crenellated, open on top.
def drum(x, y, r, z0, walk, rows=(), count=8, segments=48, start=0.0, inset=0.0):
    floor = walk - 0.4
    crown = r - inset
    rim = [(r, walk), (crown, walk)] if inset else []

    def body():
        profile = [(r, z0)] + rim + [(crown, walk + PARAPET), (crown - LIP, walk + PARAPET), (crown - LIP, floor), (0.0, floor)]
        kit.lathe(profile, STONE, x, y, segments)

    def cuts():
        slits(x, y, r, list(rows), count, start)

    if rows:
        kit.carve(body, cuts)
    else:
        body()
    circle(x, y, crown, walk + PARAPET)


def faceted(x, y, r, walk, sides, merlons=True):
    path = kit.Polygon(r, sides, start=180.0 / sides, x=x, y=y)
    outer, inner = kit.trace(path), kit.trace(path, -LIP)
    kit.prism(outer, 0.0, walk, STONE)
    if merlons:
        kit.loft([(walk, outer), (walk + PARAPET, outer), (walk + PARAPET, inner), (walk, inner)], STONE, smooth=False)
        for a, b in zip(outer, outer[1:] + outer[:1]):
            straight(a, b, walk + PARAPET)
    else:
        kit.loft([(walk, outer), (walk + 0.6, outer), (walk + 0.6, inner), (walk - 0.4, inner)], STONE, smooth=False)


def halil():
    x, y, apothem = HALIL
    r = apothem / math.cos(math.pi / 12)
    path = kit.Polygon(r, 12, start=15.0, x=x, y=y)
    outer, inner = kit.trace(path), kit.trace(path, -LIP)

    def body():
        kit.prism(outer, 0.0, HALIL_LOW, STONE)

    def cuts():
        for a, b in zip(outer, outer[1:] + outer[:1]):
            with kit.side(a, b) as length:
                for z in (5.0, 10.5):
                    kit.hole(kit.opening(0.9, z, z + 1.6, z + 1.6, u=length / 2), 1.2, SHADE, VOID, proud=0.6)

    kit.carve(body, cuts)
    kit.loft([(HALIL_LOW, outer), (HALIL_LOW + PARAPET, outer), (HALIL_LOW + PARAPET, inner), (HALIL_LOW, inner)], STONE, smooth=False)
    for a, b in zip(outer, outer[1:] + outer[:1]):
        straight(a, b, HALIL_LOW + PARAPET)
    drum(x, y, HALIL_DRUM, HALIL_LOW, HALIL_TOP, rows=(HALIL_TOP - 3.0,), count=6, segments=40)


def mosque():
    w, l = MOSQUE_W / 2, MOSQUE_L / 2
    with kit.frame(*MOSQUE, turn=MOSQUE_TURN):
        corners = [(-w, -l), (w, -l), (w, l), (-w, l)]

        def body():
            kit.box(-w, -l, 0.0, w, l, EAVES, WHITE)

        def cuts():
            for a, b, n in ((corners[2], corners[1], 4), (corners[0], corners[3], 4), (corners[1], corners[0], 2), (corners[3], corners[2], 2)):
                with kit.side(a, b) as length:
                    for k in range(n):
                        kit.hole(kit.opening(1.2, 1.2, 3.4, 4.0, u=(k + 0.5) * length / n), 0.4, WHITE, VOID, proud=0.4)
            with kit.side(corners[2], corners[1]) as length:
                kit.hole(kit.opening(1.4, 0.0, 2.6, 2.6, u=length / 2), 0.4, WHITE, VOID, proud=0.4)

        kit.carve(body, cuts)
        for z in (0.8, 4.5):
            kit.prism(kit.offset(corners, 0.04), z, z + 0.25, TILE)
        kit.hip(-w - 0.5, w + 0.5, -l - 0.5, l + 0.5, EAVES, RIDGE, TILE)
        kit.minaret(1.0 - w, l + 1.6, TILE, LEAD, (1.3, 4.8), (0.95, 0.85), [(10.6, 1.35)], (12.8, 16.5), finial=0.8)
        kit.prism(kit.trace(kit.Polygon(1.5, 8, start=22.5, x=1.0 - w, y=l + 1.6)), 0.0, 4.9, WHITE)


for wall in WALLS:
    curtain(wall)
for x, y, walk, sides in SMALL:
    if sides:
        faceted(x, y, SMALL_R, walk, sides)
    else:
        drum(x, y, SMALL_R, 0.0, walk, segments=32)
faceted(*CORNER[:2], SMALL_R, CORNER[2], 8, merlons=False)
drum(*SARICA[:3], 0.0, SARICA[3], rows=(6.0, 12.0, 18.0, 23.0), count=8, inset=SARICA[4])
drum(*ZAGANOS[:3], 0.0, ZAGANOS[3], rows=(6.0, 11.5, 16.0), count=8, inset=ZAGANOS[4])
halil()
mosque()

kit.finish("rumeli_fortress")
