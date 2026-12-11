import math

import kit

STONE, SHADE, LEAD, VOID = "marble", "marble_shade", "lead", "void"

MEDRESE, MEDRESE_PORTICO = 6.5, 5.0
HOSPICE, HOSPICE_PORTICO = 7.5, 5.5
WINDOW = ((1.0, 1.7, 3.1),)
HIGH_WINDOW = ((0.9, 3.6, 4.9),)
SIDES = ("y0", "x1", "y1", "x0")


def clockwise(points):
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))
    return list(points) if area < 0 else list(points)[::-1]


def corners(court):
    x0, x1, y0, y1 = court
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def edges(points):
    points = clockwise(points)
    return zip(points, points[1:] + points[:1])


def windows(outline, rows, pitch, street=None, shop=3.8):
    for a, b in edges(outline):
        mid = ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)
        with kit.side(a, b) as length:
            if street and street(mid):
                count = int(length / shop)
                for k in range(count):
                    kit.hole(kit.opening(2.4, -0.5, 3.0, 3.0, u=length * (k + 0.5) / count), 0.9, SHADE, VOID)
                continue
            count = int((length - 2.0) / pitch)
            for k in range(count):
                for width, sill, head in rows:
                    kit.hole(kit.opening(width, sill, head, head, u=length * (k + 0.5) / count), 0.6, SHADE, VOID)


# The domed portico round a court: the ranges on `sides` lowered to `low` for `depth`, an open gallery behind pointed arches about `bay` apart.
def portico(court, depth, sides, low, top, bay=4.2):
    ring = corners(court)
    for i, name in enumerate(SIDES):
        if name not in sides:
            continue
        before, after = SIDES[i - 1] in sides, SIDES[(i + 1) % 4] in sides
        with kit.side(ring[i], ring[(i + 1) % 4]) as length:
            kit.box(-depth if before else 0.0, -depth, low, length + (depth if after else 0.0), 0.5, top + 1.0, STONE)
            back = depth - 0.7
            kit.box(-back if before else 0.9, -back, -1.0, length + back if after else length - 0.9, -0.9, low - 1.1, SHADE)
            count = max(1, round(length / bay))
            width = length / count - 0.9
            crown = low - 1.4
            for k in range(count):
                kit.hole(kit.opening(width, -1.0, crown - 0.62 * width, crown, u=length * (k + 0.5) / count), 1.3, SHADE, SHADE)


def portico_domes(court, depth, sides, low, bay=4.2):
    x0, x1, y0, y1 = court
    h = depth / 2
    lines = {"y0": ((x0, y0 - h), (x1, y0 - h)), "x1": ((x1 + h, y0), (x1 + h, y1)), "y1": ((x0, y1 + h), (x1, y1 + h)), "x0": ((x0 - h, y0), (x0 - h, y1))}
    for name in sides:
        (ax, ay), (bx, by) = lines[name]
        length = math.hypot(bx - ax, by - ay)
        count = max(1, round(length / bay))
        r = min(length / count, depth) / 2 - 0.3
        for k in range(count):
            f = (k + 0.5) / count
            cupola(ax + (bx - ax) * f, ay + (by - ay) * f, low, r, segments=10, drum=0.35)
    for i, name in enumerate(SIDES):
        if name in sides and SIDES[(i + 1) % 4] in sides:
            cx, cy = corners(court)[(i + 1) % 4]
            sx, sy = (1 if cx == x1 else -1), (1 if cy == y1 else -1)
            cupola(cx + sx * h, cy + sy * h, low, h - 0.3, segments=10, drum=0.35)


def cupola(x, y, z, r, segments=12, drum=0.5):
    rise, base = 0.85 * r, z + drum
    profile = [(r, z - 0.05, STONE), (r, base, LEAD), (0.866 * r, base + 0.5 * rise), (0.5 * r, base + 0.866 * rise), (0.0, base + rise)]
    kit.lathe(profile, LEAD, x, y, segments=segments)


def chimney(x, y, z, size=0.8, height=2.4):
    h = size / 2
    kit.box(x - h, y - h, z - 0.2, x + h, y + h, z + height, STONE)
    kit.needle(x, y, z + height, z + height + 0.8 * size, h * math.sqrt(2.0), STONE, sides=4)


# A row of domed cells over x0..x1, y0..y1 along its longer side, roofs at z; chimneys between the cells on the `out` side ("-x", "+x", "-y", "+y").
def cells(x0, x1, y0, y1, count, z, out=None):
    along_x = x1 - x0 >= y1 - y0
    length, width = (x1 - x0, y1 - y0) if along_x else (y1 - y0, x1 - x0)
    pitch = length / count
    r = min(pitch, width) / 2 - 0.55
    for k in range(count):
        t = (k + 0.5) / count
        if along_x:
            cupola(x0 + (x1 - x0) * t, (y0 + y1) / 2, z, r)
        else:
            cupola((x0 + x1) / 2, y0 + (y1 - y0) * t, z, r)
    if out:
        edge = {"-x": x0 + 0.7, "+x": x1 - 0.7, "-y": y0 + 0.7, "+y": y1 - 0.7}[out]
        for k in range(1, count):
            t = k / count
            if along_x:
                chimney(x0 + (x1 - x0) * t, edge, z)
            else:
                chimney(edge, y0 + (y1 - y0) * t, z)


# A classroom: a block to `top` over x0..x1, y0..y1 with a row of arched windows above `sill` and its dome of radius r on a low drum.
def classroom(x0, x1, y0, y1, top, r, sill):
    def body():
        kit.box(x0, y0, 0.0, x1, y1, top, STONE)

    def cuts():
        for a, b in edges(corners((x0, x1, y0, y1))):
            with kit.side(a, b) as length:
                for k in range(2):
                    kit.hole(kit.opening(1.0, sill, top - 1.2, top - 0.6, u=length * (k + 1) / 3), 0.5, SHADE, VOID)

    kit.carve(body, cuts)
    kit.domed((x0 + x1) / 2, (y0 + y1) / 2, top, r, 0.85 * r, 0.9, STONE, LEAD, segments=24)


# A range building: the outline (with any extra blocks) to `top`, its courts cut through, porticoes round them, windows in the outside walls.
def building(outline, top, courts=(), blocks=(), rows=WINDOW, pitch=6.5, street=None):
    def body():
        kit.prism(outline, 0.0, top, STONE)
        for x0, x1, y0, y1, z in blocks:
            kit.box(x0, y0, 0.0, x1, y1, z, STONE)

    def cuts():
        for court, depth, sides, low in courts:
            kit.prism(corners(court), -1.0, top + 1.0, STONE)
            portico(court, depth, sides, low, top)
        windows(outline, rows, pitch, street)

    kit.carve(body, cuts)
    kit.wall(kit.Loop(outline), top - 0.45, top + 0.05, 0.5, STONE, offset=0.25)
    for court, depth, sides, low in courts:
        portico_domes(court, depth, sides, low)


def tabhane():
    court = (-28.3, -3.3, -140.0, -124.1)
    building([(-42.5, -154.6), (-42.9, -109.2), (9.8, -108.6), (10.3, -154.1)], HOSPICE, [(court, 4.5, SIDES, HOSPICE_PORTICO)], rows=HIGH_WINDOW, pitch=7.5)
    cells(-42.6, 10.0, -154.3, -144.5, 7, HOSPICE, "-y")
    cells(-42.8, 9.9, -119.6, -108.9, 7, HOSPICE, "+y")
    cells(-42.7, -32.8, -144.5, -119.6, 3, HOSPICE, "-x")
    cells(1.2, 10.0, -144.5, -119.6, 3, HOSPICE, "+x")


def imaret():
    court = (38.0, 58.0, -141.4, -118.5)
    outline = [(22.0, -156.0), (21.6, -144.9), (20.5, -105.9), (73.3, -104.3), (74.1, -128.8), (89.6, -128.3), (90.4, -154.0), (62.2, -154.8), (30.0, -155.8)]
    building(outline, HOSPICE, [(court, 4.5, SIDES, HOSPICE_PORTICO)], rows=HIGH_WINDOW, pitch=7.5)
    cells(21.4, 33.5, -145.9, -114.0, 4, HOSPICE, "-x")
    cells(62.5, 73.8, -145.9, -114.0, 4, HOSPICE, None)
    cells(21.8, 74.0, -155.6, -145.9, 7, HOSPICE, "-y")
    cells(20.8, 73.4, -114.0, -105.2, 7, HOSPICE, "+y")
    for y in (-147.8, -135.0):
        cupola(82.0, y, HOSPICE, 5.4, segments=20)
    for y in (-152.0, -141.4, -130.8):
        chimney(88.6, y, HOSPICE, size=1.2, height=3.6)


def darussifa():
    court = (112.5, 135.8, -134.85, -120.05)
    outline = [(93.2, -148.6), (93.0, -134.0), (98.6, -133.8), (98.4, -105.8), (92.5, -105.6), (92.4, -94.6), (141.4, -95.6), (143.0, -107.1), (149.4, -107.1), (149.9, -146.9), (132.3, -147.5)]
    building(outline, HOSPICE, [(court, 4.5, SIDES, HOSPICE_PORTICO)], rows=HIGH_WINDOW, pitch=7.0)
    cells(93.3, 149.7, -147.3, -139.35, 8, HOSPICE, "-y")
    cells(98.6, 149.3, -115.55, -106.9, 7, HOSPICE)
    cells(92.6, 141.3, -106.3, -95.9, 7, HOSPICE, "+y")
    cells(98.6, 108.0, -139.35, -115.55, 3, HOSPICE, "-x")
    cells(140.3, 149.6, -139.35, -115.55, 3, HOSPICE, "+x")


def evvel():
    court = (98.2, 121.2, 20.9, 40.9)
    outline = [(93.2, 6.8), (92.2, 68.3), (115.6, 68.7), (127.4, 68.8), (127.7, 54.2), (99.2, 53.7), (99.3, 51.1), (123.9, 51.5), (124.1, 39.1), (134.4, 39.3), (134.6, 27.7), (132.2, 27.7), (132.3, 18.4), (141.2, 18.6), (141.3, 7.6)]
    school = (99.4, 127.5, 54.0, 68.6, 8.5)
    building(outline, MEDRESE, [(court, 3.6, ("y0", "x1", "y1"), MEDRESE_PORTICO)], blocks=[school], street=lambda m: m[0] < 95.0)
    cells(99.3, 141.2, 7.2, 17.3, 6, MEDRESE, "-y")
    cells(99.3, 123.9, 44.5, 51.2, 4, MEDRESE, "+y")
    cells(124.8, 132.2, 17.3, 27.7, 1, MEDRESE, "+x")
    cells(92.5, 98.2, 7.0, 68.0, 11, MEDRESE, "-x")
    classroom(124.8, 134.5, 27.8, 39.2, 9.0, 4.3, 6.9)
    cells(111.2, 127.5, 54.0, 68.6, 2, 8.5, "+y")


def sani():
    court = (99.9, 123.0, -29.0, -8.9)
    outline = [(105.3, -38.8), (130.2, -38.3), (130.1, -31.7), (141.1, -31.5), (141.0, -23.2), (135.6, -23.3), (135.4, -13.5), (133.0, -13.5), (132.9, -6.4), (141.7, -6.2), (141.5, 5.1), (122.5, 4.7), (122.5, 0.6), (99.9, 0.1), (99.8, 4.5), (93.6, 4.4), (93.6, 3.8), (95.4, -89.3), (106.3, -89.1)]
    building(outline, MEDRESE, [(court, 3.6, ("y0", "x1", "y1"), MEDRESE_PORTICO)], street=lambda m: m[0] < 97.0)
    cells(105.4, 130.1, -38.6, -32.6, 4, MEDRESE, "-y")
    cells(100.0, 122.5, -5.3, 0.4, 4, MEDRESE, "+y")
    cells(122.5, 141.6, -5.3, 4.9, 3, MEDRESE, "+y")
    cells(126.6, 141.0, -31.5, -23.3, 2, MEDRESE, "+x")
    cells(126.6, 132.9, -13.5, -6.3, 1, MEDRESE, None)
    cells(93.8, 99.9, -38.6, 4.2, 7, MEDRESE, "-x")
    cells(94.8, 100.5, -88.9, -38.8, 9, MEDRESE, "-x")
    cells(100.5, 106.0, -88.9, -38.8, 9, MEDRESE, None)
    classroom(126.6, 135.5, -23.3, -13.5, 9.0, 4.0, 6.9)


def salis_rabi():
    salis, passage, rabi = (-112.0, -90.1, 24.8, 42.9), (-113.8, -90.9, 51.6, 60.9), (-111.0, -97.1, 73.7, 89.7)
    building(
        [(-123.3, 12.9), (-83.0, 12.9), (-82.9, 100.6), (-123.2, 100.6)],
        MEDRESE,
        [(salis, 3.5, ("y0", "y1", "x0"), MEDRESE_PORTICO), (passage, 0.0, (), 0.0), (rabi, 3.5, ("y0", "y1", "x0"), MEDRESE_PORTICO)],
    )
    cells(-123.3, -83.0, 12.9, 21.3, 6, MEDRESE, "-y")
    cells(-123.3, -83.0, 46.4, 51.6, 7, MEDRESE, "+y")
    cells(-123.3, -115.5, 21.3, 46.4, 4, MEDRESE, "-x")
    cells(-90.1, -83.0, 21.3, 28.8, 1, MEDRESE)
    cells(-90.1, -83.0, 38.8, 46.4, 1, MEDRESE)
    classroom(-92.0, -82.8, 28.8, 38.8, 9.0, 4.2, 6.9)
    cells(-123.2, -113.8, 51.6, 60.9, 1, MEDRESE)
    cells(-90.9, -82.9, 51.6, 60.9, 1, MEDRESE)
    cells(-123.3, -83.0, 60.9, 70.2, 6, MEDRESE, "-y")
    cells(-123.2, -82.9, 93.2, 100.6, 6, MEDRESE, "+y")
    cells(-123.3, -114.5, 70.2, 93.2, 3, MEDRESE, "-x")
    cells(-97.1, -83.0, 70.2, 75.7, 1, MEDRESE)
    cells(-97.1, -83.0, 87.7, 93.2, 1, MEDRESE)
    classroom(-97.5, -82.8, 75.7, 87.7, 9.5, 5.0, 6.9)


def darulhadis():
    outline = [(-64.0, 129.9), (-63.95, 127.5), (-63.85, 124.7), (-45.4, 124.6), (-45.4, 114.2), (-75.2, 114.3), (-75.6, 131.0), (-72.9, 133.5), (-10.8, 195.4), (-4.4, 188.2)]
    building(outline, 5.5, pitch=6.0)
    cells(-75.4, -45.4, 114.4, 124.6, 5, 5.5, "+y")
    with kit.frame(-68.45, 131.7, turn=-44.87):
        cells(8.0, 85.0, -4.4, 4.4, 12, 5.5, "+y")


def hamam():
    building([(-93.65, 151.45), (-80.33, 137.62), (-91.58, 127.15), (-108.75, 116.83), (-117.68, 125.89)], 7.5, rows=WINDOW + ((1.0, 4.2, 5.8),), pitch=4.5)
    kit.domed(-98.4, 135.5, 7.5, 5.6, 4.6, 1.4, STONE, LEAD, segments=32)
    for x, y in ((-87.5, 136.5), (-91.0, 141.5), (-91.5, 130.5)):
        cupola(x, y, 7.5, 1.9)


def cemetery_house():
    building([(-9.1, 116.6), (2.4, 116.6), (2.3, 126.4), (-9.15, 126.4)], 8.0, rows=WINDOW + ((1.0, 4.4, 6.0),), pitch=4.0)
    kit.domed(-3.35, 121.5, 8.0, 4.3, 3.5, 0.9, STONE, LEAD, segments=24)


def street_shops():
    building([(-68.9, -54.7), (-73.7, -54.75), (-74.1, -25.35), (-69.4, -25.3)], 4.5, rows=(), street=lambda m: m[0] < -73.0)


def sinan_tomb():
    plot = [(-92.0, -73.4), (-83.1, -87.3), (-80.6, -89.6), (-78.7, -71.4)]
    kit.wall(kit.Loop(plot), 0.0, 1.6, 0.5, STONE)
    for dx in (-1.6, 1.6):
        for dy in (-1.6, 1.6):
            kit.box(-84.2 + dx - 0.35, -77.0 + dy - 0.35, 0.0, -84.2 + dx + 0.35, -77.0 + dy + 0.35, 3.6, STONE)
    kit.box(-86.2, -79.0, 3.6, -82.2, -75.0, 4.6, STONE)
    cupola(-84.2, -77.0, 4.6, 1.9, segments=12)
    kit.openings(kit.Polygon(2.3, 8, start=22.5, x=-80.9, y=-86.6), 8, 0.0, 4.0, 1.1, 1.0, 3.2, STONE, VOID, depth=0.3, back=0.5, arch=True)
    cupola(-80.9, -86.6, 4.0, 2.0, segments=12)


tabhane()
imaret()
darussifa()
evvel()
sani()
salis_rabi()
darulhadis()
hamam()
cemetery_house()
street_shops()
sinan_tomb()

kit.finish("suleymaniye_complex")
