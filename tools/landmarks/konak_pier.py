import math

import kit

WALL, CREAM, STONE, ROOF, TEAL, GLASS, IRON = "brick_ochre", "ochre", "travertine", "brick_vermilion", "turquoise", "glass", "lead"

# The outline (OpenStreetMap way 1360403893) in the frame of turn 308: the land end at -y, the NE side at +x.
X0, X1, Y0, Y1 = -16.2, 15.2, -102.5, 101.0
XL, XH = -4.5, 1.0
HALL0, HALL1 = -92.5, 12.0
SEA = 84.0
BAYS = 12
DOORS = (1, 4, 7, 10)


def faces(x0, x1, y0, y1):
    return {
        "+x": ((x1, y1), (x1, y0), lambda p: y1 - p),
        "-x": ((x0, y0), (x0, y1), lambda p: p - y0),
        "+y": ((x0, y1), (x1, y1), lambda p: p - x0),
        "-y": ((x1, y0), (x0, y0), lambda p: x1 - p),
    }


def window(p, width, sill, spring, crown=None):
    return p, width, sill, spring, spring + width / 2 if crown is None else crown


# A walled block carved with openings: holes maps a face ("+x", "-y", ...) to (along, width, sill, spring, crown).
def block(x0, x1, y0, y1, top, colour, holes, body=None, depth=0.6):
    def walls():
        if body:
            body()
        else:
            kit.box(x0, y0, 0.0, x1, y1, top, colour)

    def cuts():
        sides = faces(x0, x1, y0, y1)
        for face, openings in holes.items():
            a, b, u = sides[face]
            with kit.side(a, b):
                for p, width, sill, spring, crown in openings:
                    kit.hole(kit.opening(width, sill, spring, crown, u=u(p)), depth, colour, GLASS)

    kit.carve(walls, cuts)


def cornice(x0, x1, y0, y1, z0, z1, colour=STONE, out=0.3):
    kit.wall(kit.Loop([(x0, y0), (x1, y0), (x1, y1), (x0, y1)]), z0, z1, 0.9, colour, offset=out)


def rows(lo, hi, count, *row):
    step = (hi - lo) / count
    return [window(lo + step * (k + 0.5), *spec) for k in range(count) for spec in row]


# The (a, z) outline of a curved Dutch gable from a0 to a1, its scrolls rising from z to a crown at top.
def dutch(a0, a1, z, top, base, steps=6):
    mid, half = (a0 + a1) / 2, (a1 - a0) / 2
    neck = 0.32 * half
    shoulder = z + 0.55 * (top - z)
    scroll = []
    for i in range(steps + 1):
        t = i / steps
        s = 0.5 - 0.5 * math.cos(math.pi * t)
        scroll.append((half - (half - neck) * t, z + 0.4 + (shoulder - z - 0.4) * s))
    crown = kit.segmental(mid - neck, mid + neck, shoulder + 0.5, top - shoulder - 0.5, steps=8)
    right = [(mid + a, h) for a, h in scroll]
    left = [(mid - a, h) for a, h in reversed(scroll)]
    return [(a0, base), (a1, base), (a1, z)] + right + crown[::-1] + left + [(a0, z)]


def disc(points, a, b, colour, axis):
    kit.prism(points, a, b, colour, axis=axis)


def oculus(axis, at, u, z, r, out):
    ring = kit.trace(kit.Polygon(r + 0.35, 20, x=u, y=z))
    glass = kit.trace(kit.Polygon(r, 20, x=u, y=z))
    disc(ring, at, at + out * 0.15, STONE, axis)
    disc(glass, at, at + out * 0.22, GLASS, axis)


def land_block():
    front = [window(2.8, 1.8, 1.2, 5.0), window(5.5, 2.2, -0.3, 5.2), window(8.1, 2.8, -0.3, 5.6),
             window(10.7, 2.2, -0.3, 5.2), window(13.4, 1.8, 1.2, 5.0)]
    side = [window(-100.0, 1.8, 1.2, 5.0), window(-95.0, 1.8, 1.2, 5.0)]
    block(XH, X1, Y0, HALL0, 10.0, CREAM, {"-y": front, "+x": side, "-x": [window(-97.5, 1.8, 1.2, 5.0)]})
    kit.box(XH, Y0, 9.95, X1, HALL0, 10.05, ROOF)
    cornice(XH, X1, Y0, HALL0, 9.4, 10.5)
    disc(kit.trace(kit.Polygon(0.9, 16, x=8.1, y=8.3)), Y0 - 0.3, Y0, STONE, "y")


def masonry_hall():
    bay = (HALL1 - HALL0) / BAYS
    openings = []
    for k in range(BAYS):
        p = HALL0 + bay * (k + 0.5)
        openings.append(window(p, 3.0, -0.3, 4.3) if k in DOORS else window(p, 2.4, 1.3, 4.4))
    block(XH, X1, HALL0, HALL1, 9.0, WALL, {"+x": openings})
    cornice(XH, X1, HALL0, HALL1, 8.7, 9.5)
    for k in range(BAYS + 1):
        y = HALL0 + bay * k
        kit.box(X1, y - 0.35, 0.0, X1 + 0.35, y + 0.35, 8.7, IRON)
        for s in (-1.0, 1.0):
            kit.bar((X1 + 0.2, y, 6.6), (X1 + 0.2, y + s * 1.8, 8.6), 0.22, IRON)
    xc, half = (XH + X1) / 2, (X1 - XH) / 2 + 0.3
    kit.gable(XH - 0.3, X1 + 0.3, HALL0, HALL1, 9.5, 2.9, STONE, ROOF, front=STONE)

    def roof_at(d):
        return 9.5 + 2.9 * (1.0 - d / half)

    lower = [(xc - 3.6, roof_at(3.6) - 0.3), (xc + 3.6, roof_at(3.6) - 0.3), (xc + 3.6, 11.9), (xc + 2.2, 12.4),
             (xc - 2.2, 12.4), (xc - 3.6, 11.9)]
    kit.prism(lower, HALL0 + 6.0, HALL1 - 6.0, ROOF, axis="y", edges=[ROOF, GLASS, ROOF, ROOF, ROOF, GLASS])
    upper = [(xc - 2.2, 12.2), (xc + 2.2, 12.2), (xc + 2.2, 13.0), (xc, 13.5), (xc - 2.2, 13.0)]
    kit.prism(upper, HALL0 + 12.0, HALL1 - 12.0, ROOF, axis="y", edges=[ROOF, GLASS, ROOF, ROOF, GLASS])
    gable = dutch(XH - 0.3, X1 + 0.3, 9.5, 14.6, 0.0)
    kit.prism(gable, HALL1, HALL1 + 0.8, STONE, axis="y")
    oculus("y", HALL1 + 0.8, xc, 11.6, 0.8, 1.0)


def link():
    kit.box(XL, Y0, 0.0, XH, HALL1, 7.4, GLASS, top=IRON)
    kit.box(XL, Y0, 7.4, XH, Y0 + 9.0, 7.6, IRON)
    kit.gable(XL, XH, Y0, Y0 + 9.0, 7.6, 1.4, GLASS, GLASS, front=GLASS)


# Iron posts, round arches and a transom on the SW glass wall from y0 to y1, top high.
def ironwork(y0, y1, top, crown, count):
    bay = (y1 - y0) / count
    x = X0 - 0.2
    for k in range(count + 1):
        y = y0 + bay * k
        kit.box(x - 0.2, y - 0.25, 0.0, X0 + 0.05, y + 0.25, top, IRON)
    kit.box(x - 0.2, y0, crown, X0 + 0.05, y1, crown + 0.35, IRON)
    kit.box(x - 0.2, y0, top - 0.35, X0 + 0.05, y1, top, IRON)
    r = bay / 2 - 0.25
    for k in range(count):
        yc = y0 + bay * (k + 0.5)
        arc = [(yc - r * math.cos(math.pi * i / 8), crown - r + r * math.sin(math.pi * i / 8)) for i in range(9)]
        for (ya, za), (yb, zb) in zip(arc, arc[1:]):
            kit.bar((x, ya, za), (x, yb, zb), 0.18, IRON, sides=4)


def glass_hall():
    yb = Y0 + 1.5
    kit.box(X0, yb, 0.0, XL, HALL1, 7.0, GLASS)
    kit.gable(X0 - 0.3, XL, yb, HALL1, 7.0, 1.9, GLASS, TEAL, front=GLASS)
    xc = (X0 - 0.3 + XL) / 2
    lantern = [(xc - 1.2, 8.3), (xc + 1.2, 8.3), (xc + 1.2, 9.2), (xc, 9.6), (xc - 1.2, 9.2)]
    kit.prism(lantern, yb + 2.0, HALL1 - 2.0, TEAL, axis="y", edges=[TEAL, GLASS, TEAL, TEAL, GLASS])
    ironwork(yb, HALL1, 7.0, 5.0, 20)
    outline = [(X0 - 0.3, 0.0), (XL, 0.0), (XL, 7.6), (xc, 10.8), (X0 - 0.3, 7.6)]

    def gable():
        kit.prism(outline, Y0, yb, STONE, axis="y")

    block(X0, XL, Y0, yb, 0.0, STONE, {"-y": [window(-14.0, 1.8, 1.0, 3.4, 3.4), window(-6.7, 1.8, 1.0, 3.4, 3.4)]},
          body=gable)
    with kit.side((XL, Y0), (X0, Y0)):
        kit.surround(kit.trace(kit.Polygon(0.85, 16, x=XL - xc, y=8.4)), 0.35, 0.2, STONE)
    disc(kit.trace(kit.Polygon(0.85, 16, x=xc, y=8.4)), Y0 - 0.1, Y0 + 0.2, GLASS, "y")
    for a, b in (((X0 - 0.2, 7.6), (xc, 10.8)), ((xc, 10.8), (XL + 0.1, 7.6))):
        kit.bar((a[0], Y0 + 0.75, a[1] + 0.2), (b[0], Y0 + 0.75, b[1] + 0.2), 0.35, STONE)


def arcade():
    kit.box(X0, HALL1, 0.0, XL, SEA, 5.5, GLASS)
    kit.gable(X0 - 0.3, XL, HALL1, SEA, 5.5, 1.9, GLASS, ROOF, front=GLASS)
    ironwork(HALL1, SEA, 5.5, 4.0, 13)


def cross_gable(y0, y1, z, rise, x0, x1, end):
    kit.prism([(y0, z), (y1, z), ((y0 + y1) / 2, z + rise)], x0, x1, WALL, axis="x", cap=end, edges=[WALL, ROOF, ROOF])


def pavilions():
    a0, a1 = HALL1 + 0.8, 38.0
    side = [window(16.0, 2.2, 1.3, 4.0), window(22.4, 2.0, 1.3, 4.0), window(26.0, 2.6, -0.3, 3.8),
            window(29.6, 2.0, 1.3, 4.0), window(35.0, 2.2, 1.3, 4.0)]
    block(XL, X1, a0, a1, 7.2, WALL, {"+x": side})
    cornice(XL, X1, a0, a1, 6.9, 7.6)
    kit.hip(XL - 0.3, X1 + 0.3, a0, a1, 7.6, 3.4, ROOF)
    cross_gable(21.0, 31.0, 7.6, 3.6, 8.0, X1 + 0.3, WALL)
    oculus("x", X1 + 0.3, 26.0, 9.0, 0.8, 1.0)

    w0, w1 = a1, 60.0
    low = rows(w0, w1, 5, (1.3, 1.8, 4.6, 4.6))
    high = rows(w0, w1, 5, (1.3, 7.8, 9.8, 9.8))
    ends = rows(XL, X1, 4, (1.3, 7.8, 9.8, 9.8))
    block(XL, X1, w0, w1, 10.6, STONE, {"+x": low + high, "-x": high, "-y": ends, "+y": ends})
    cornice(XL, X1, w0, w1, 10.3, 11.0)
    kit.hip(XL - 0.4, X1 + 0.4, w0 - 0.4, w1 + 0.4, 11.0, 3.6, ROOF)

    b0, b1 = w1, SEA
    side = [window(62.8, 2.2, 1.3, 4.0), window(68.4, 2.0, 1.3, 4.0), window(72.0, 2.6, -0.3, 3.8),
            window(75.6, 2.0, 1.3, 4.0), window(81.2, 2.2, 1.3, 4.0)]
    block(XL, X1, b0, b1, 7.2, WALL, {"+x": side})
    cornice(XL, X1, b0, b1, 6.9, 7.6)
    kit.hip(XL - 0.3, X1 + 0.3, b0, b1, 7.6, 3.4, ROOF)
    cross_gable(67.0, 77.0, 7.6, 3.4, 8.0, X1, WALL)
    kit.prism(dutch(66.4, 77.6, 7.6, 12.0, 6.9), X1, X1 + 0.6, STONE, axis="x")
    oculus("x", X1 + 0.6, 72.0, 9.4, 0.7, 1.0)


def sea_pavilion():
    low, high = (1.4, 1.4, 4.2), (1.4, 7.6, 9.3, 9.3)
    block(X0, X1, SEA, Y1, 10.0, CREAM, {
        "+y": rows(X0, X1, 8, low, high),
        "+x": rows(SEA, Y1, 3, low, high),
        "-x": rows(SEA, Y1, 3, low, high),
        "-y": rows(X0, X1, 8, high),
    })
    cornice(X0, X1, SEA, Y1, 9.7, 10.4)
    kit.box(X0 - 0.12, SEA, 0.0, X1 + 0.12, Y1 + 0.12, 0.7, STONE)
    kit.hip(X0 - 0.4, X1 + 0.4, SEA - 0.4, Y1 + 0.4, 10.4, 4.2, ROOF)


land_block()
masonry_hall()
link()
glass_hall()
arcade()
pavilions()
sea_pavilion()

kit.finish("konak_pier")
