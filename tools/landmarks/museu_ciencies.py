import math

import kit

WHITE, ROOF, DARK, GLAZE = "trencadis", "steel", "glass_pale", "glass_pale"

# The look's frame: +y runs east along the building, +x south toward L'Umbracle, so the north side is at -x.
PITCH, END = 10.05, 100.0
FRAMES = sorted([PITCH * k for k in range(-9, 10)] + [-END + 0.75, END - 0.75])
BAYS = list(zip(FRAMES, FRAMES[1:]))
RIB_W, RIB_D, RIB_OUT = 1.8, 2.0, 0.7


def bezier(a, b, c, n):
    return [
        tuple((1 - t) ** 2 * a[k] + 2 * t * (1 - t) * b[k] + t * t * c[k] for k in range(2))
        for t in (i / n for i in range(n + 1))
    ]


# The section in (x, z), from the end photographs scaled to the data's 96 m from the south feet to the north glass.
EAVE, CREST, FOOT = (4.5, 35.0), (-41.0, 52.0), (-69.5, 9.5)
ROOF_LINE = bezier(EAVE, (-20.0, 47.0), CREST, 12)
NORTH_LINE = bezier(CREST, (-57.0, 37.0), FOOT, 10)
SKIN = ROOF_LINE + NORTH_LINE[1:]
GROUND_GLASS, GALLERY_LOW, GALLERY_TOP, GALLERY_IN, GALLERY_EDGE = 8.0, 14.6, 16.4, 22.0, 30.0
UPPER_GLASS = (9.5, GALLERY_TOP)
NORTH_WALL, TERRACE_LOW, TERRACE_TOP = -67.0, 8.3, 9.5

# The south buttress leaning from the gallery to the eave; the pier below it stands under the gallery.
UPPER_RIB = [(23.0, GALLERY_TOP), (17.5, 24.5), (12.0, 31.2), (7.6, 35.0)]
PIER = [(27.0, 0.0), (25.4, 7.0), (23.6, GALLERY_LOW)]

# OpenStreetMap ways 724811272 and 1103649055 (the raised gallery, its ties and stairs) and 1103800106 (the north terrace).
TIES = [-80.4 + 20.1 * k for k in range(9)]
TIE_W = 3.4
STAIRS = [(92.1, 101.1), (-99.8, -90.5)]
STAIR_FOOT, STAIR_LAND = 66.0, 69.0
TERRACE = [
    (-48.6, -101.5), (-49.1, -122.3), (-85.2, -122.3), (-86.7, 121.3), (-50.6, 121.5), (-47.7, 100.6),
    (-70.0, 100.3), (-75.3, 100.3), (-75.0, 44.5), (-69.6, 44.5), (-69.5, 34.1), (-74.9, 34.1),
    (-74.6, -35.8), (-69.1, -35.8), (-69.0, -45.8), (-74.5, -45.8), (-74.2, -102.1), (-68.6, -102.1),
]
TERRACE_PIER = [
    (-80.3, 0.0), (-81.7, 0.0), (-81.7, 4.0), (-86.3, TERRACE_LOW + 0.1), (-84.0, TERRACE_LOW + 0.1), (-81.0, 5.6),
    (-78.0, TERRACE_LOW + 0.1), (-75.6, TERRACE_LOW + 0.1), (-80.3, 4.0),
]


def normals(points):
    out = []
    for i in range(len(points)):
        a, b = points[max(i - 1, 0)], points[min(i + 1, len(points) - 1)]
        tx, tz = b[0] - a[0], b[1] - a[1]
        length = math.hypot(tx, tz)
        out.append((tz / length, -tx / length))
    return out


def shifted(points, d):
    return [(x + nx * d, z + nz * d) for (x, z), (nx, nz) in zip(points, normals(points))]


def top(x):
    for (x0, z0), (x1, z1) in zip(SKIN, SKIN[1:]):
        if x1 <= x <= x0:
            return z0 + (z1 - z0) * (x0 - x) / (x0 - x1)
    raise ValueError(f"x {x} is off the roof")


# A tube of rectangular section along points (x, z) in the plane at y: widths across y, depths in the plane; both ends capped.
def member(points, y, width, depth, colour):
    n = len(points)
    widths = width if isinstance(width, list) else [width] * n
    depths = depth if isinstance(depth, list) else [depth] * n
    rings = []
    for (x, z), (nx, nz), w, d in zip(points, normals(points), widths, depths):
        out = [(x + nx * d / 2, y + s * w / 2, z + nz * d / 2) for s in (-1, 1)]
        back = [(x - nx * d / 2, y + s * w / 2, z - nz * d / 2) for s in (1, -1)]
        rings.append(out + back)
    with kit.welded():
        for i in range(n - 1):
            r0, r1 = rings[i], rings[i + 1]
            axis = ((points[i][0] + points[i + 1][0]) / 2, y, (points[i][1] + points[i + 1][1]) / 2)
            for j in range(4):
                quad = [r0[j], r0[(j + 1) % 4], r1[(j + 1) % 4], r1[j]]
                mid = [sum(p[k] for p in quad) / 4 for k in range(3)]
                kit.face(quad, [mid[k] - axis[k] for k in range(3)], colour, smooth=True)
        for ring, (a, b) in ((rings[0], (1, 0)), (rings[-1], (n - 2, n - 1))):
            kit.face(ring, (points[b][0] - points[a][0], 0.0, points[b][1] - points[a][1]), colour)


# A sheared prism from p to q with level ends: `section` (dx, dy) round each end's centre; the top end capped.
def leg(p, q, section, colour):
    kit.loft([(c[2], [(c[0] + dx, c[1] + dy) for dx, dy in section]) for c in (p, q)], colour, cap=colour)


def ring(r, sides=8):
    return [(r * math.cos(2 * math.pi * i / sides), r * math.sin(2 * math.pi * i / sides)) for i in range(sides)]


def square(w, d):
    return [(-d / 2, -w / 2), (d / 2, -w / 2), (d / 2, w / 2), (-d / 2, w / 2)]


# A skin over `line` (x, z) from y0 to y1, lifted along its normals by up to `rise` mid-bay and laid flat at both ends.
def panel(line, y0, y1, rise, colour, across=6):
    m = len(line)
    grid = []
    for i, ((x, z), (nx, nz)) in enumerate(zip(line, normals(line))):
        t = i / (m - 1)
        lift = rise * min(1.0, 6.0 * t * (1.0 - t))
        row = []
        for j in range(across + 1):
            s = lift * math.sin(math.pi * j / across)
            row.append((x + nx * s, y0 + (y1 - y0) * j / across, z + nz * s))
        grid.append((row, (nx, 0.0, nz)))
    with kit.welded():
        for (r0, n0), (r1, _) in zip(grid, grid[1:]):
            for j in range(across):
                kit.face([r0[j], r0[j + 1], r1[j + 1], r1[j]], n0, colour, smooth=True)


# A sawtooth light: a tetrahedron on the base a-b, its dark glazed face from the base to the tip, its white back to `back`.
def tooth(a, b, tip, back):
    for face, other, colour in (((a, b, tip), back, DARK), ((a, tip, back), b, WHITE), ((b, back, tip), a, WHITE), ((a, back, b), tip, WHITE)):
        kit.face(face, [sum(p[k] for p in face) / 3 - other[k] for k in range(3)], colour)


def envelope():
    outline = [(GROUND_GLASS, 0.0), (GROUND_GLASS, GALLERY_LOW), UPPER_GLASS] + SKIN + [
        (NORTH_WALL, TERRACE_TOP), (NORTH_WALL, 0.0),
    ]
    edges = [DARK, WHITE, DARK] + [ROOF] * (len(ROOF_LINE) - 1) + [GLAZE] * (len(NORTH_LINE) - 1) + [WHITE, DARK, WHITE]
    kit.prism(outline, -END, END, DARK, axis="y", cap=DARK, base=DARK, edges=edges)


def frame(y, bays):
    member(UPPER_RIB + shifted(SKIN, RIB_OUT)[1:-1] + [(FOOT[0] - 0.8, TERRACE_TOP - 0.3)], y, RIB_W, RIB_D, WHITE)
    knot = (PIER[1][0], y, PIER[1][1])
    leg((PIER[0][0], y, PIER[0][1]), knot, square(1.8, 1.8), WHITE)
    leg(knot, (PIER[2][0], y, PIER[2][1]), square(1.8, 1.8), WHITE)
    for y0, y1 in bays:
        kit.bar(knot, (25.5, (y0 + y1) / 2, GALLERY_LOW + 0.2), 0.6, WHITE)
    kit.prism(TERRACE_PIER, y - 0.7, y + 0.7, WHITE, axis="y")
    base = (EAVE[0] + 0.3, EAVE[1] + 0.2)
    tooth((base[0], y - 2.8, base[1]), (base[0], y + 2.8, base[1]), (15.0, y, 41.5), (-4.0, y, top(-4.0) + 2.6))


def bay(y0, y1):
    ym = (y0 + y1) / 2
    panel(ROOF_LINE, y0, y1, 1.0, ROOF)
    panel(NORTH_LINE, y0, y1, 1.3, GLAZE)
    for y in (y0 + 0.9, y1 - 0.9):
        kit.bar((24.0, ym, GALLERY_TOP - 0.3), (16.3, y, 26.0), 0.65, WHITE)
        kit.bar((19.6, y, 20.0), (9.8, ym, 33.6), 0.55, WHITE)
    c = (CREST[0], CREST[1] + 0.2)
    tooth((c[0], y0 + 0.9, c[1]), (c[0], y1 - 0.9, c[1]), (-50.0, ym, 55.5), (-32.0, ym, top(-32.0) + 2.6))


def gallery():
    kit.box(GALLERY_IN, STAIRS[1][0], GALLERY_LOW, GALLERY_EDGE, STAIRS[0][1], GALLERY_TOP, WHITE)
    for y in TIES:
        kit.box(GROUND_GLASS, y - TIE_W / 2, GALLERY_LOW, GALLERY_IN, y + TIE_W / 2, GALLERY_TOP, WHITE)
    kit.box(GALLERY_EDGE - 0.5, STAIRS[1][1], GALLERY_TOP, GALLERY_EDGE, STAIRS[0][0], GALLERY_TOP + 1.1, WHITE)
    for y0, y1 in STAIRS:
        kit.prism(
            [(GALLERY_EDGE, GALLERY_LOW + 0.4), (STAIR_FOOT, 0.0), (STAIR_LAND, 0.0), (STAIR_LAND, 0.3), (GALLERY_EDGE, GALLERY_TOP)],
            y0, y1, WHITE, axis="y",
        )
        rail = [(GALLERY_EDGE, GALLERY_TOP), (STAIR_LAND, 0.3), (STAIR_LAND, 1.4), (GALLERY_EDGE, GALLERY_TOP + 1.1)]
        kit.prism(rail, y0, y0 + 0.5, WHITE, axis="y")
        kit.prism(rail, y1 - 0.5, y1, WHITE, axis="y")
        for x in (42.0, 54.0):
            under = (GALLERY_LOW + 0.4) * (STAIR_FOOT - x) / (STAIR_FOOT - GALLERY_EDGE)
            kit.box(x - 0.6, y0 + 1.5, 0.0, x + 0.6, y1 - 1.5, under + 0.2, WHITE)


def terrace():
    kit.prism(TERRACE, TERRACE_LOW, TERRACE_TOP, WHITE)
    for a, b in zip(TERRACE[1:4], TERRACE[2:5]):
        with kit.side(a, b) as length:
            kit.box(0.0, -0.5, TERRACE_TOP, length, 0.0, TERRACE_TOP + 1.1, WHITE)


# The east end at y = END; the west end is the same turned about the x axis.
def end():
    sail = ROOF_LINE + [(-37.0, 39.5), (-25.0, 32.5), (-10.0, 27.0), (0.0, 21.5), (8.8, GALLERY_TOP + 1.0)]
    kit.prism(sail, END - 0.3, END + 0.4, WHITE, axis="y")
    kit.prism(NORTH_LINE + [(-38.0, TERRACE_TOP)], END - 0.3, END + 0.1, GLAZE, axis="y")
    outer = kit.segmental(-46.0, 16.0, 0.0, 14.0)
    inner = kit.segmental(-41.0, 11.0, 0.0, 9.5)
    kit.prism(outer + inner[::-1], END - 0.3, END + 1.8, WHITE, axis="y")
    for foot, head in ((12.0, 4.5), (12.0, -4.0), (-8.0, -4.0), (-8.0, -17.0), (-28.0, -17.0), (-28.0, -30.0),
                       (-48.0, -30.0), (-48.0, -41.0), (-63.0, -41.0), (-63.0, -56.0)):
        leg((foot, END + 3.5, 0.0), (head, END + 0.3, top(head) - 0.6), ring(0.8), WHITE)


envelope()
for y in FRAMES:
    frame(y, [b for b in BAYS if y in b])
for y0, y1 in BAYS:
    bay(y0, y1)
gallery()
terrace()
end()
with kit.frame(turn=180.0, mirror=True):
    end()
kit.finish("museu_ciencies")
