import kit

DRUM = 28.7
CORNICE = 29.05
TOP = 28.5
ATTIC, ATTIC_TOP = 24.6, 31.0
RINGS = [(23.4, 32.0), (22.1, 33.0), (20.8, 34.0), (19.5, 35.0), (18.1, 36.0)]
CROWN = 44.75
OCULUS = 4.4

PORTICO_X = 18.3
BLOCK_X = 18.05
BLOCK_FRONT = 32.6
FRONT = 49.6
PODIUM = 0.45
COLUMN_R = 0.74
COLUMN = 11.8 + 3.2 * COLUMN_R
ENTABLATURE = PODIUM + COLUMN
CORNICE_LOW = ENTABLATURE + 1.8
PORTICO_TOP = CORNICE_LOW + 1.0
GHOST = 20.9
REAR = 17.0


def raking(x0, x1, z, rise, y0, y1, thickness, colour, roof):
    xm = (x0 + x1) / 2
    left = [(x0, z), (xm, z + rise), (xm, z + rise + thickness), (x0, z + thickness)]
    right = [(xm, z + rise), (x1, z), (x1, z + thickness), (xm, z + rise + thickness)]
    kit.prism(left, y0, y1, colour, axis="y", edges=[colour, colour, roof, colour])
    kit.prism(right, y0, y1, colour, axis="y", edges=[colour, colour, roof, colour])


profile = [
    (DRUM, 0.0, "brick"),
    (DRUM, 10.2, "travertine"),
    (CORNICE, 10.2, "travertine"),
    (CORNICE, 11.0, "travertine"),
    (DRUM, 11.0, "brick"),
    (DRUM, 20.1, "travertine"),
    (CORNICE, 20.1, "travertine"),
    (CORNICE, GHOST, "travertine"),
    (DRUM - 0.3, GHOST, "brick"),
    (DRUM - 0.3, 27.6, "travertine"),
    (CORNICE, 27.6, "travertine"),
    (CORNICE, TOP, "lead"),
    (ATTIC, TOP, "brick"),
    (ATTIC, ATTIC_TOP, "lead"),
]
z = ATTIC_TOP
for r, top in RINGS:
    profile += [(r, z, "lead"), (r, top, "lead")]
    z = top
r = RINGS[-1][0]
kit.lathe(profile, "brick", segments=72)
kit.cap(r, z, CROWN - z, "lead", segments=72, oculus=OCULUS, depth=2.0)

kit.box(-BLOCK_X, 14.0, 0.0, BLOCK_X, BLOCK_FRONT - 2.0, 27.6, "brick")
kit.box(-BLOCK_X, BLOCK_FRONT - 2.0, ENTABLATURE, BLOCK_X, BLOCK_FRONT, 27.6, "brick")
kit.box(-BLOCK_X - 0.35, 14.0, 20.1, BLOCK_X + 0.35, BLOCK_FRONT + 0.35, GHOST, "travertine")
kit.box(-BLOCK_X - 0.35, 14.0, 27.6, BLOCK_X + 0.35, BLOCK_FRONT + 0.35, TOP - 0.05, "travertine", top="lead")
raking(-BLOCK_X, BLOCK_X, GHOST, 6.3, BLOCK_FRONT - 0.3, BLOCK_FRONT + 0.8, 1.0, "travertine", "lead_shade")

bays = [
    (-BLOCK_X, -6.0, "marble_shade", True, 5.0),
    (-6.0, 6.0, "void", False, 6.0),
    (6.0, BLOCK_X, "marble_shade", True, 5.0),
]
for x0, x1, shade, arch, width in bays:
    kit.openings(
        kit.Line((x0, BLOCK_FRONT), (x1, BLOCK_FRONT)),
        1,
        PODIUM,
        ENTABLATURE,
        width,
        PODIUM,
        11.5,
        "brick",
        shade,
        depth=1.5,
        back=0.5,
        arch=arch,
    )

kit.box(-PORTICO_X, BLOCK_FRONT, 0.0, PORTICO_X, FRONT, PODIUM, "travertine")
front = [-16.9, -12.1, -7.25, -2.4, 2.4, 7.25, 12.1, 16.9]
for x in front:
    kit.column(x, 48.28, PODIUM, COLUMN, COLUMN_R, "lead", segments=12)
for y in (43.6, 39.0):
    for x in (-16.9, -7.2, 7.2, 16.9):
        kit.column(x, y, PODIUM, COLUMN, COLUMN_R, "lead", segments=12)
kit.box(-PORTICO_X + 0.4, BLOCK_FRONT, ENTABLATURE, PORTICO_X - 0.4, FRONT - 0.4, CORNICE_LOW, "travertine")
kit.box(-PORTICO_X, BLOCK_FRONT, CORNICE_LOW, PORTICO_X, FRONT, PORTICO_TOP, "travertine")
kit.pediment(-PORTICO_X, PORTICO_X, BLOCK_FRONT, FRONT, PORTICO_TOP, 6.7, "travertine", "lead_shade", "marble_shade")

kit.box(-24.4, -33.2, 0.0, 24.4, -12.0, REAR, "brick")

kit.finish("pantheon")
