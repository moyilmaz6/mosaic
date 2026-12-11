import math

import kit

MARBLE, MARBLE_SHADE = "marble", "marble_shade"
RUBBLE, RUBBLE_SHADE = "travertine", "travertine_shade"
BRICK, VOID = "brick_ochre", "void"

SLAB = 0.2
COLUMN_R = 0.5

# The frame: +y along 104.3 degrees, the hall's axis (OpenStreetMap way 58942085); the east apse at +y, the baptistery at -x.
# The ÖAI phase plan in its pixels (8.75 to the metre, north up, east right), placed by the baptistery (OSM's bump) and the site's paths.
PLAN_M, PLAN_X, PLAN_Y, AXIS = 8.75, 812.9, 411.0, -0.7

# The outline: the hall from the west exedra to the east apse, the baptistery and its west annex on the north.
FLOOR = [(7, 293), (145, 293), (145, 116), (379, 116), (379, 277), (1256, 277), (1256, 545), (7, 545)]

# The domed church's four great piers (px0, px1) by bay and (py0, py1) by side, with their standing heights.
PIER_BAYS = [(658, 691, 7.4), (799, 830, 9.0)]
PIER_SIDES = [(322, 351, 291), (467, 497, 529)]

# The pier church's piers along both rows.
PIER_ROW = [(988, 1012), (1041, 1054), (1081, 1095), (1122, 1135), (1163, 1181)]


def plan(px, py):
    return ((py - PLAN_Y) / PLAN_M + AXIS, (px - PLAN_X) / PLAN_M)


def block(px0, py0, px1, py1, z0, z1, colour, top=None):
    (xa, ya), (xb, yb) = plan(px0, py0), plan(px1, py1)
    kit.box(min(xa, xb), min(ya, yb), z0, max(xa, xb), max(ya, yb), z1, colour, top=top)


def noise(k):
    return math.sin(k * 12.9898 + 78.233) * 43758.5453 % 1.0


# A wall broken along its length into stretches about 4 m long, their tops between low and high.
def ragged(px0, py0, px1, py1, low, high, colour=RUBBLE, seed=0, gaps=()):
    along_x = px1 - px0 >= py1 - py0
    a0, a1 = (px0, px1) if along_x else (py0, py1)
    for s0, s1 in kit.spans(a0, a1, gaps):
        count = max(1, round((s1 - s0) / PLAN_M / 4.0))
        step = (s1 - s0) / count
        for k in range(count):
            top = low + (high - low) * noise(seed * 31 + k + s0)
            b0, b1 = s0 + step * k, s0 + step * (k + 1)
            if along_x:
                block(b0, py0, b1, py1, SLAB, top, colour)
            else:
                block(px0, b0, px1, b1, SLAB, top, colour)


def column(px, py, height, capital=True):
    x, y = plan(px, py)
    kit.column(x, y, SLAB, height, COLUMN_R, MARBLE, segments=10, capital=capital)


def floor():
    kit.prism([plan(px, py) for px, py in FLOOR], 0.0, SLAB, RUBBLE, cap=RUBBLE_SHADE)


# A half ring round (px, py) in plan pixels, open toward -y when `west`, else toward +y; its crown in `tops`, one per segment.
def half_ring(px, py, r0, r1, tops, colour, west=False):
    count = len(tops)
    for k in range(count):
        a, b = (math.pi * (k / count - 0.5), math.pi * ((k + 1) / count - 0.5))
        sign = -1.0 if west else 1.0
        pts = [(px + sign * r * math.cos(t), py + r * math.sin(t)) for r, t in ((r0, a), (r1, a), (r1, b), (r0, b))]
        kit.prism([plan(*p) for p in pts], SLAB, tops[k], colour)


def atrium():
    ragged(16, 293, 430, 309, 1.3, 2.3, seed=1, gaps=[(272, 322)])
    ragged(16, 530, 430, 545, 1.2, 2.0, seed=2)
    ragged(16, 309, 30, 350, 1.4, 1.9, seed=3)
    ragged(16, 470, 30, 530, 1.4, 1.9, seed=4)
    half_ring(62, 411, 44, 56, [1.7, 2.1, 1.6, 1.9, 1.5, 2.0], RUBBLE, west=True)
    block(100, 345, 395, 490, SLAB, SLAB + 0.15, MARBLE_SHADE, top=MARBLE)
    k = 0
    for px in range(100, 396, 37):
        for py in (343, 492):
            height = 1.4 + 1.2 * noise(k + 7) if noise(k) > 0.4 else 0.0
            if height:
                column(px, py, height, capital=False)
            k += 1
    for py, height in ((352, 6.6), (392, 6.0), (430, 5.2), (470, 6.6)):
        column(400, py, height)


def narthex():
    ragged(431, 293, 439, 532, 2.2, 3.0, seed=5, gaps=[(317, 333), (395, 427)])
    for py0, py1 in ((395, 402), (420, 427)):
        block(428, py0, 442, py1, SLAB, 5.4, MARBLE)
    block(428, 393, 442, 429, 5.4, 6.1, MARBLE)
    for py in (340, 482):
        block(426, py - 8, 444, py + 8, SLAB, 1.1, MARBLE)
        block(427, py - 7, 443, py + 7, 1.1, 6.2, BRICK)
        block(425, py - 9, 445, py + 9, 6.2, 6.7, MARBLE)
    ragged(519, 285, 536, 532, 2.4, 3.4, seed=6, gaps=[(309, 325), (398, 438), (485, 500)])
    ragged(439, 277, 519, 290, 2.2, 2.8, seed=7)
    ragged(439, 532, 519, 545, 2.2, 2.8, seed=8)
    ragged(536, 277, 594, 288, 1.5, 2.5, seed=9)
    ragged(536, 532, 594, 545, 1.5, 2.5, seed=10)


# A great pier of the domed church and the arch over the aisle that ties it to the side wall at `wall`.
def great_pier(px0, px1, height, p0, p1, wall):
    lo, hi = min(p0, wall), max(p1, wall)
    a0, a1 = (wall, p0) if wall < p0 else (p1, wall)
    (xa, _), (xb, _) = plan(px0, a0), plan(px0, a1)
    _, y0 = plan(px0 - 20, 0)
    _, y1 = plan(px1 + 20, 0)

    def body():
        block(px0, lo, px1, hi, SLAB, height, BRICK)
        block(px0 - 1, lo - 1, px1 + 1, hi + 1, SLAB, 1.4, RUBBLE)

    def cuts():
        width = xb - xa - 0.4
        kit.prism(kit.opening(width, -1.0, 4.2, 4.2 + width / 2, u=(xa + xb) / 2, steps=6), y0, y1, BRICK, axis="y")

    kit.carve(body, cuts)


def domed_church():
    ragged(594, 288, 623, 532, 2.6, 4.0, BRICK, seed=11, gaps=[(298, 314), (358, 387), (395, 424), (434, 462), (503, 523)])
    for py0, py1 in ((277, 291), (529, 545)):
        block(623, py0 - 1, 941, py1 + 1, SLAB, 1.6, RUBBLE)
        ragged(623, py0, 941, py1, 5.0, 7.8, BRICK, seed=py0)
    for px0, px1, height in PIER_BAYS:
        for p0, p1, wall in PIER_SIDES:
            great_pier(px0, px1, height, p0, p1, wall)
    apse = [(858 + 85 * math.cos(t), 411 + 58 * math.sin(t)) for t in (math.pi * (0.5 - k / 16) for k in range(17))]
    east = [(858, 321), (941, 321), (941, 277), (954, 277), (954, 545), (941, 545), (941, 497), (858, 497)] + apse
    kit.prism([plan(px, py) for px, py in east], SLAB, 8.2, BRICK)
    for px0, py0, px1, py1, top in ((870, 323, 941, 350, 9.8), (941, 290, 954, 400, 10.4), (870, 471, 941, 495, 9.0), (941, 430, 954, 520, 8.9)):
        block(px0, py0, px1, py1, 8.2, top, BRICK)
    x, y = plan(845, 411)
    kit.cylinder(0.45, SLAB, 1.0, MARBLE, x, y, segments=10)
    kit.lathe([(0.45, 1.0), (1.1, 1.25), (1.1, 1.45), (0.0, 1.45)], MARBLE, x, y, segments=16)


def pier_church():
    ragged(990, 288, 999, 532, 1.6, 2.4, seed=12, gaps=[(395, 428)])
    for py0, py1 in ((277, 288), (532, 545)):
        ragged(954, py0, 1180, py1, 1.6, 2.8, seed=py0 + 1)
    for p0, p1 in ((343, 358), (463, 478)):
        for k, (px0, px1) in enumerate(PIER_ROW):
            block(px0, p0, max(px1, px0 + 13), p1, SLAB, 2.2 + 0.8 * noise(k + p0), BRICK, top=BRICK)
    for py in (351, 375, 399, 423, 447, 471):
        column(1183, py, 5.4)
    (xa, ya), (xb, yb) = plan(1183, 371), plan(1183, 451)
    kit.box(xa, ya - 0.45, SLAB + 5.4, xb, ya + 0.45, SLAB + 6.0, MARBLE)
    block(1189, 401, 1199, 421, SLAB, 1.3, MARBLE)
    for px, py, half, height in ((1182, 488, 7, 9.6), (1182, 334, 6, 6.2)):
        block(px - half, py - half, px + half, py + half, SLAB, height - 0.6, MARBLE)
        block(px - half - 1, py - half - 1, px + half + 1, py + half + 1, height - 0.6, height, MARBLE)


def east_apse():
    half_ring(1187, 411, 48, 69, [10.6, 10.0, 9.4, 9.0, 9.4, 8.8, 9.2, 8.6, 8.2, 8.8], RUBBLE)
    ragged(1180, 277, 1256, 288, 7.0, 9.6, seed=13)
    ragged(1245, 288, 1256, 350, 6.0, 8.4, seed=14)
    ragged(1181, 288, 1190, 345, 3.0, 4.2, seed=15, gaps=[(305, 322)])
    ragged(1180, 532, 1256, 545, 3.0, 4.0, seed=16)
    ragged(1245, 471, 1256, 532, 3.4, 4.4, seed=17)
    ragged(1181, 471, 1190, 532, 2.6, 3.6, seed=18, gaps=[(495, 512)])


# The octagonal baptistery: the square shell, the marble-lined round room with four niches and four passages, the piscina.
def baptistery():
    ragged(229, 116, 379, 126, 3.0, 4.4, seed=19)
    ragged(227, 126, 238, 293, 3.2, 4.6, seed=20)
    ragged(370, 126, 381, 293, 3.0, 4.2, seed=21)
    block(229, 116, 250, 140, 4.4, 5.8, RUBBLE)
    cx, cy = plan(304, 212)

    def body():
        block(249, 145, 359, 280, SLAB, 3.4, BRICK)

    def cuts():
        kit.cylinder(4.1, 0.0, 4.0, MARBLE, cx, cy, segments=24, smooth=False)
        for t in range(4):
            a = math.radians(45 + 90 * t)
            kit.cylinder(1.8, 0.0, 4.0, MARBLE, cx + 4.6 * math.cos(a), cy + 4.6 * math.sin(a), segments=12, smooth=False)
        kit.box(cx - 1.2, cy - 9.0, 0.0, cx + 1.2, cy + 9.0, 4.0, MARBLE)
        kit.box(cx - 9.0, cy - 1.2, 0.0, cx + 9.0, cy + 1.2, 4.0, MARBLE)

    kit.carve(body, cuts)
    kit.ring(1.0, 1.7, SLAB, 0.55, MARBLE, cx, cy, segments=16, smooth=False)
    kit.cylinder(1.0, SLAB, 0.3, VOID, cx, cy, segments=16, smooth=False)
    ragged(161, 116, 173, 293, 3.0, 3.8, seed=22)
    ragged(173, 116, 229, 126, 1.6, 2.2, seed=23)
    ragged(173, 185, 229, 195, 1.5, 1.9, seed=24)


floor()
atrium()
narthex()
domed_church()
pier_church()
east_apse()
baptistery()

kit.finish("church_of_mary")
