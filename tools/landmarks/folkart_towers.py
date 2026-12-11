import kit

GLASS, DARK, WHITE, ROOF = "seat_blue", "glass", "steel", "concrete"
CLAD = "steel"

TOWERS = [(-0.3, 0.25), (-4.3, -110.7)]
PODIUMS = [
    [(69.6, -28.3), (69.8, 28.3), (-28.8, 28.7), (-29.0, -28.0)],
    [(65.4, -138.3), (65.9, -83.0), (-36.0, -81.9), (-36.3, -139.4)],
]
LOBBY, STOREY, STOREYS, SPANDREL, PODIUM_TOP = 4.5, 4.4, 4, 2.4, 22.1
RECESS, RIM = 1.0, 0.8
HX, HY = 13.75, 28.5

FLOOR, FLOORS, SLAB = 3.5, 11, 1.4
WAIST_TO, WAIST_STEP = 94.0, 2.0
BANDS = [(86.0, 87.2), (88.6, 90.0)]
SIGN, TOP_FLOORS, ROOF_Z, LOW, CROWN = 172.0, 176.0, 181.0, 182.0, 200.0

SWELL_X = [(0.0, 1.2), (PODIUM_TOP, 1.2), (45.0, -0.8), (63.0, 3.5), (WAIST_TO, 0.0)]
SWELL_Y = [(0.0, 1.5), (PODIUM_TOP, 1.5), (45.0, -1.5), (63.0, 7.0), (WAIST_TO, 0.0)]

CORNER_IN, CORNER_OUT = 2.0, 0.5
FIN_FROM, FIN_TO, FIN_W, FIN_OUT, FIN_IN = 42.0, 92.0, 1.0, 0.7, 0.2
RIB_W = 1.4
LONG_FINS = [-1.0 + 2.0 * k / 7 for k in range(1, 7)]
END_FINS = [-0.5, 0.0, 0.5]

SCREEN_IN, SCREEN_OUT, RAIL, POST = 0.8, 0.3, 0.6, 0.8
SCREEN_POSTS = 4


def swell(z, keys):
    if z <= keys[0][0]:
        return keys[0][1]
    for (z0, a), (z1, b) in zip(keys, keys[1:]):
        if z <= z1:
            t = (z - z0) / (z1 - z0)
            return a + (b - a) * t * t * (3 - 2 * t)
    return keys[-1][1]


def hx(z):
    return HX + swell(z, SWELL_X)


def hy(z):
    return HY + swell(z, SWELL_Y)


# The crown's top falls across the width from CROWN on the -x side to LOW on the +x side.
def top(x):
    return CROWN + (LOW - CROWN) * (x + HX) / (2 * HX)


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def waist_levels(z0, z1):
    n = max(1, round((z1 - z0) / WAIST_STEP))
    return [z0 + (z1 - z0) * i / n for i in range(n + 1)]


def body():
    rows = []
    for f in range(FLOORS):
        z = f * FLOOR
        rows += [(z, DARK), (z + FLOOR - SLAB, WHITE)]
    base_top = FLOORS * FLOOR
    for z in waist_levels(base_top, WAIST_TO)[:-1]:
        rows.append((z, GLASS))
    for z0, z1 in BANDS:
        rows = [r for r in rows if not z0 <= r[0] <= z1]
        rows += [(z0, WHITE), (z1, GLASS)]
    rows += [(WAIST_TO, GLASS), (SIGN, WHITE), (TOP_FLOORS, DARK), (ROOF_Z, None)]
    rows.sort()
    rings = [(z, rect(-hx(z), -hy(z), hx(z), hy(z)), c) if c else (z, rect(-hx(z), -hy(z), hx(z), hy(z))) for z, c in rows]
    kit.loft(rings, GLASS, cap=ROOF)


def body_levels():
    zs = [f * FLOOR for f in range(FLOORS + 1)]
    zs += waist_levels(FLOORS * FLOOR, WAIST_TO)
    return sorted(set(zs))


def corners():
    for sx in (-1, 1):
        for sy in (-1, 1):
            rings = []
            for z in body_levels() + [top(sx * HX)]:
                x, y = sx * hx(z), sy * hy(z)
                rings.append((z, rect(x - sx * CORNER_IN, y - sy * CORNER_IN, x + sx * CORNER_OUT, y + sy * CORNER_OUT)))
            kit.loft(rings, WHITE, cap=WHITE)


def fins():
    zs = waist_levels(FIN_FROM, FIN_TO)
    for sx in (-1, 1):
        for f in LONG_FINS:
            rings = []
            for z in zs:
                x, y = sx * hx(z), f * hy(z)
                rings.append((z, rect(x - sx * FIN_IN, y - FIN_W / 2, x + sx * FIN_OUT, y + FIN_W / 2)))
            kit.loft(rings, WHITE, cap=WHITE, base=WHITE)
    for sy in (-1, 1):
        for f in END_FINS:
            rings = []
            for z in body_levels() + [TOP_FLOORS]:
                x, y = f * hx(z), sy * hy(z)
                rings.append((z, rect(x - RIB_W / 2, y - sy * FIN_IN, x + RIB_W / 2, y + sy * FIN_OUT)))
            kit.loft(rings, WHITE, cap=WHITE, base=WHITE)


def mid(x):
    return (TOP_FLOORS + top(x)) / 2


def band(xa, xb, below, above, y0, y1, colour):
    kit.prism([(xa, below(xa)), (xb, below(xb)), (xb, above(xb)), (xa, above(xa))], y0, y1, colour, axis="y")


def crown():
    reach = HY - CORNER_IN
    for sx in (-1, 1):
        inner, outer = sx * (HX - SCREEN_IN), sx * (HX + SCREEN_OUT)
        x0, x1 = min(inner, outer), max(inner, outer)
        z1, zm = top(sx * HX), mid(sx * HX)
        kit.box(x0, -reach, TOP_FLOORS, x1, reach, z1 - RAIL, DARK, top=WHITE)
        kit.box(x0 - 0.1, -reach, z1 - RAIL, x1 + 0.1, reach, z1, WHITE)
        kit.box(x0 - 0.1, -reach, zm - RAIL / 2, x1 + 0.1, reach, zm + RAIL / 2, WHITE)
        for k in range(1, SCREEN_POSTS + 1):
            y = -reach + 2 * reach * k / (SCREEN_POSTS + 1)
            kit.box(x0 - 0.1, y - POST / 2, TOP_FLOORS, x1 + 0.1, y + POST / 2, z1 - RAIL, WHITE)
    reach = HX - CORNER_IN
    for sy in (-1, 1):
        inner, outer = sy * (HY - SCREEN_IN), sy * (HY + SCREEN_OUT)
        y0, y1 = min(inner, outer), max(inner, outer)
        band(-reach, reach, lambda x: TOP_FLOORS, lambda x: top(x) - RAIL, y0, y1, DARK)
        band(-reach, reach, lambda x: top(x) - RAIL, top, y0 - 0.1, y1 + 0.1, WHITE)
        band(-reach, reach, lambda x: mid(x) - RAIL / 2, lambda x: mid(x) + RAIL / 2, y0 - 0.1, y1 + 0.1, WHITE)
        for f in END_FINS:
            u = f * HX
            band(u - POST / 2, u + POST / 2, lambda x: TOP_FLOORS, lambda x: top(x) - RAIL, y0 - 0.1, y1 + 0.1, WHITE)


def tower():
    body()
    corners()
    fins()
    crown()


def podium(outline):
    last = LOBBY + (STOREYS - 1) * STOREY
    kit.prism(kit.offset(outline, -RECESS), 0.0, last, DARK)
    for k in range(STOREYS - 1):
        z = LOBBY + k * STOREY
        kit.prism(outline, z, z + SPANDREL, CLAD)
    kit.prism(outline, last, PODIUM_TOP, CLAD)
    kit.prism(kit.offset(outline, -RIM), PODIUM_TOP, PODIUM_TOP + 0.05, ROOF)


for outline in PODIUMS:
    podium(outline)

for cx, cy in TOWERS:
    with kit.frame(cx, cy):
        tower()

kit.finish("folkart_towers")
