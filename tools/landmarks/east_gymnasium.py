import kit

RUBBLE, RUBBLE_SHADE = "travertine", "travertine_shade"
BRICK, VOID = "brick_ochre", "void"

SLAB = 0.2

# The frame: +y along 11 degrees, OpenStreetMap ways 183304740 (the gymnasium) and 244582411 (the gate) turned into it.
GYMNASIUM = [(49.1, 68.8), (57.3, 26.7), (53.9, -37.1), (-5.9, -74.0), (-56.5, -71.2), (-57.4, 52.4), (-14.0, 73.5)]
GATE = [(5.8, -91.1), (56.3, -59.9), (49.2, -114.7), (29.7, -111.7), (27.5, -102.4), (9.6, -99.8)]

# The bath block standing today: its long face to the south (-y), placed by triangulating three photographs.
HALL_X, HALL_Y = -33.0, -11.5
HALL_LENGTH, HALL_DEPTH = 26.0, 7.0
ASHLAR = 4.0
HALL_TOP = [(26.0, 7.8), (24.6, 8.1), (23.2, 9.3), (19.0, 9.5), (17.9, 9.4), (17.6, 8.9), (17.2, 9.5), (13.0, 9.8), (6.0, 9.9), (2.5, 9.7), (0.0, 9.2)]
LEFT_PIER = (-1.8, 0.0, 3.9)
STRING = (5.6, 5.9, 0.25)
# Openings along the face from its west end (u, width, spring, crown, through).
ARCHES = [(5.7, 3.6, 3.4, 5.2, True), (13.4, 5.8, 2.6, 3.9, False), (20.2, 4.6, 3.2, 5.5, True)]
RECESS = 4.0

# Free-standing piers seen in the photographs (x, y, width, depth, ashlar top, brick top).
PIERS = [
    (-44.0, -8.0, 3.5, 3.0, 4.0, 0.0),
    (-12.0, -44.0, 3.0, 3.0, 4.3, 5.0),
    (2.0, -13.0, 4.0, 3.0, 3.8, 0.0),
    (17.0, -5.0, 3.0, 3.0, 5.3, 0.0),
    (-32.0, -49.0, 2.2, 2.2, 2.4, 0.0),
    (-17.0, -56.0, 2.4, 2.0, 2.0, 0.0),
]

# The gate's two tower bases, low, read from the published plan: no photograph shows them.
TOWERS = [(47.0, -74.0), (42.0, -104.0)]
TOWER_SIDE, TOWER_TOP = 8.0, 1.2


# An opening from below the ground: round-headed, or segmental where the crown is lower than a round head.
def head(u, width, spring, crown):
    b = width / 2
    if crown >= spring + b - 1e-6:
        return kit.opening(width, -1.0, spring, crown, u=u, steps=8)
    return [(u - b, -1.0), (u + b, -1.0)] + kit.segmental(u + b, u - b, spring, crown - spring, steps=10)


def hall():
    x0, y0 = HALL_X, HALL_Y
    y1 = y0 + HALL_DEPTH

    def body():
        kit.box(x0, y0, 0.0, x0 + HALL_LENGTH, y1, ASHLAR, RUBBLE)
        kit.prism([(x0, ASHLAR), (x0 + HALL_LENGTH, ASHLAR)] + [(x0 + u, z) for u, z in HALL_TOP], y0, y1, BRICK, axis="y")
        u0, u1, top = LEFT_PIER
        kit.box(x0 + u0, y0, 0.0, x0 + u1 + 0.1, y1 - 1.5, top, RUBBLE)

    def cuts():
        for u, width, spring, crown, through in ARCHES:
            outline = head(x0 + u, width, spring, crown)
            if through:
                kit.prism(outline, y0 - 1.0, y1 + 1.0, RUBBLE_SHADE, axis="y")
            else:
                kit.prism(outline, y0 - 1.0, y0 + RECESS, RUBBLE_SHADE, axis="y", cap=VOID)

    kit.carve(body, cuts)
    z0, z1, out = STRING
    for a, b in kit.spans(0.0, HALL_LENGTH, [(u - w / 2, u + w / 2) for u, w, _, crown, _ in ARCHES if crown > z0]):
        kit.box(x0 + a, y0 - out, z0, x0 + b, y0 + 0.05, z1, RUBBLE)


def pier(x, y, width, depth, ashlar, brick):
    kit.box(x - width / 2, y - depth / 2, SLAB, x + width / 2, y + depth / 2, ashlar, RUBBLE)
    if brick > ashlar:
        kit.box(x - width / 2 + 0.2, y - depth / 2 + 0.2, ashlar, x + width / 2 - 0.2, y + depth / 2 - 0.2, brick, BRICK)


def gate():
    for x, y in TOWERS:
        h = TOWER_SIDE / 2
        kit.box(x - h, y - h, SLAB, x + h, y + h, TOWER_TOP, RUBBLE, top=RUBBLE_SHADE)


kit.prism(GYMNASIUM, 0.0, SLAB, RUBBLE_SHADE)
kit.prism(GATE, 0.0, SLAB, RUBBLE_SHADE)
hall()
for p in PIERS:
    pier(*p)
gate()

kit.finish("east_gymnasium")
