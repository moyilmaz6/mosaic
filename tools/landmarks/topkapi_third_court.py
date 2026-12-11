import kit

WALL, SHADE, VOID, LEAD, MARBLE, GILT, BRICK = "travertine", "travertine_shade", "void", "granite", "marble", "gilt", "brick"

OVER = 0.7


def rect(box):
    x0, x1, y0, y1 = box
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


# The faces of a box (x0, x1, y0, y1) as plan segments, each with its outside on the left: n, e, s, w.
def faces(box):
    x0, x1, y0, y1 = box
    c = [(x0, y1), (x1, y1), (x1, y0), (x0, y0)]
    return dict(zip("nesw", zip(c, c[1:] + c[:1])))


def hip(box, z, rise, over=OVER):
    x0, x1, y0, y1 = box
    kit.hip(x0 - over, x1 + over, y0 - over, y1 + over, z, rise, LEAD)


# A low lead skirt from the eaves of `box` (out by `over`) rising `rise` to a flat top drawn in by `inset`: a kiosk's wide eaves.
def skirt(box, z, rise, over, inset, thick=0.35):
    x0, x1, y0, y1 = box
    outer = rect((x0 - over, x1 + over, y0 - over, y1 + over))
    inner = rect((x0 + inset, x1 - inset, y0 + inset, y1 - inset))
    kit.loft([(z - thick, outer), (z, outer), (z + rise, inner)], LEAD, cap=LEAD, base=LEAD, smooth=False)


def window(u, width, sill, head, depth, arch=True, reveal=SHADE, back=VOID):
    crown = head
    spring = head - width / 2 if arch else head
    kit.hole(kit.opening(width, sill, spring, crown, u=u), depth, reveal, back)


def bays(a, b, count):
    step = (b - a) / count
    return [a + (k + 0.5) * step for k in range(count)]


# A walled block under a hipped lead roof; windows are (faces, count, width, sill, head, depth) rows cut into it.
def block(box, eave, rise, windows=(), over=OVER, colour=WALL):
    def body():
        kit.box(box[0], box[2], 0.0, box[1], box[3], eave, colour)

    def cuts():
        sides = faces(box)
        for which, count, width, sill, head, depth in windows:
            for f in which:
                with kit.side(*sides[f]) as length:
                    for u in bays(0.0, length, count):
                        window(u, width, sill, head, depth)

    if windows:
        kit.carve(body, cuts)
    else:
        body()
    if rise:
        hip(box, eave, rise, over)


# A court portico along a to b (the court on its left): `count` arches `depth` deep under the range's roof.
def portico(a, b, count, top, depth, width, head, colour=WALL, shade=SHADE, z0=0.0, pointed=0.0):
    kit.openings(kit.Line(a, b), count, z0, top, width, z0, head, colour, shade, depth=depth - 0.4, back=0.4, arch=True, pointed=pointed)


def lead_dome(x, y, z, r, rise, drum=1.2, finial=1.2, colour=WALL, segments=32):
    kit.domed(x, y, z, r, rise, drum, colour, LEAD, finial=finial, segments=segments)


RANGE = (-44.5, 52.3, -82.3, -74.0)
RANGE_EAVE, RANGE_RISE = 7.6, 2.2
COURT2_Y, COURT3_Y = -85.2, -70.2
ARCADE_TOP = 6.0
PORCH = (-1.5, 15.6, -92.2, -84.6)
GATE = (2.0, 12.6, -86.0, -74.0)
GATE_TOP, DRUM_TOP = 9.0, 10.8
DOME_AT = (7.3, -80.5)


def gate():
    x0, x1, y0, y1 = RANGE
    block((x0, 46.2, y0, y1), RANGE_EAVE, 0.0)
    block((46.2, x1, -79.9, y1), RANGE_EAVE, 0.0)
    kit.hip(x0 - OVER, x1 + OVER, COURT2_Y + 2.9 - OVER, COURT3_Y + OVER, RANGE_EAVE, RANGE_RISE, LEAD)
    for a, b, n in ((-20.3, -1.5, 6), (15.6, 39.4, 7)):
        portico((b, COURT2_Y), (a, COURT2_Y), n, ARCADE_TOP, 2.9, 2.5, 5.0, shade=BRICK)
        kit.lean_to(a, b, COURT2_Y - 0.5, y0, ARCADE_TOP, 1.0, WALL, LEAD, "-y")
    kit.box(39.4, -85.3, 0.0, 46.2, y0, ARCADE_TOP, WALL)
    kit.lean_to(39.4, 46.2, -85.8, y0, ARCADE_TOP, 1.0, WALL, LEAD, "-y")
    for a, b, n in ((-44.4, -8.0, 11), (23.4, 52.3, 9)):
        portico((a, COURT3_Y), (b, COURT3_Y), n, RANGE_EAVE, 3.8, 2.4, 4.9)

    gx0, gx1, gy0, gy1 = GATE

    def gate_body():
        kit.box(gx0, gy0, 0.0, gx1, gy1, GATE_TOP, WALL)

    def gate_cuts():
        with kit.side(*faces(GATE)["s"]) as length:
            window(length / 2, 3.2, -0.5, 5.2, 1.2)

    kit.carve(gate_body, gate_cuts)
    px0, px1, py0, py1 = PORCH
    for x in (px0 + 1.6, px1 - 1.6):
        for y in (py0 + 1.0, py0 + 4.2):
            kit.column(x, y, 0.0, 6.0, 0.32, MARBLE)
    kit.box(px0, py0, 6.0, px1, py1, 7.3, WALL)
    kit.hip(px0, px1, py0, py1, 7.3, 1.1, LEAD)
    dx, dy = DOME_AT
    kit.prism(kit.trace(kit.Polygon(3.4, 8, start=22.5, x=dx, y=dy)), GATE_TOP, DRUM_TOP, LEAD)
    kit.dome(3.1, DRUM_TOP, 2.9, LEAD, dx, dy, segments=32, steps=8)
    kit.alem(dx, dy, DRUM_TOP + 2.8, 1.9)
    for gx, gy in kit.trace(kit.Polygon(3.2, 4, start=45.0, x=dx, y=dy)):
        kit.alem(gx, gy, DRUM_TOP, 1.1)


ARZ = (-8.0, 23.6, -70.4, -40.9)
ARZ_PODIUM, ARZ_EAVE, ARZ_RISE = 2.3, 7.4, 3.2


def audience():
    x0, x1, y0, y1 = ARZ
    kit.box(x0 + 1.0, y0 + 1.0, 0.0, x1 - 1.0, y1 - 1.0, ARZ_PODIUM, WALL)
    arcade = kit.Loop(rect((x0 + 1.6, x1 - 1.6, y0 + 1.6, y1 - 1.6)))
    kit.openings(arcade, 24, ARZ_PODIUM, ARZ_EAVE - 0.3, 3.7, ARZ_PODIUM, 6.6, MARBLE, SHADE, depth=3.8, back=0.3, pointed=1.3)
    kit.box(x0 + 5.8, y0 + 5.8, ARZ_PODIUM, x1 - 5.8, y1 - 5.8, ARZ_EAVE - 0.3, MARBLE)
    for sx in (-1.0, 1.0):
        xs = (x0 + x1) / 2 + sx * 4.0
        kit.loft([(0.0, rect((xs - 1.3, xs + 1.3, y1 - 1.0, y1 + 2.6))), (ARZ_PODIUM, rect((xs - 1.3, xs + 1.3, y1 - 1.0, y1 - 0.8)))], WALL, cap=WALL, smooth=False)
    kit.box(x0, y0, ARZ_EAVE - 0.4, x1, y1, ARZ_EAVE, MARBLE)
    hip(ARZ, ARZ_EAVE, ARZ_RISE, 0.3)


LIB_CORE = (-7.6, 1.4, -34.4, -24.2)
LIB_ARMS = [(-7.8, 1.2, -37.5, -34.4), (1.4, 6.0, -34.7, -24.4), (-7.5, 1.6, -24.2, -21.2), (-13.0, -7.6, -34.1, -24.0)]
LIB_BASE, LIB_EAVE, LIB_DRUM = 1.4, 10.0, 11.8


def library():
    x0, x1, y0, y1 = LIB_CORE
    plan = [(-7.8, -37.5), (1.2, -37.5), (1.2, -34.7), (6.0, -34.7), (6.0, -24.4), (1.6, -24.4), (1.6, -21.2), (-7.5, -21.2), (-7.5, -24.0), (-13.0, -24.0), (-13.0, -34.1), (-7.8, -34.1)]
    kit.prism(plan, 0.0, LIB_BASE, MARBLE)
    for arm, f in zip(LIB_ARMS[:2] + LIB_ARMS[3:], "sew"):
        block(arm, LIB_EAVE - 1.0, 1.0, windows=[(f, 3, 0.9, 2.2, 4.6, 0.4), (f, 3, 0.9, 5.6, 8.0, 0.4)], over=0.5, colour=MARBLE)
    block(LIB_CORE, LIB_EAVE, 0.0, colour=MARBLE)
    kit.box(x0 - 0.4, y0 - 0.4, LIB_EAVE - 0.4, x1 + 0.4, y1 + 0.4, LIB_EAVE, MARBLE)
    lead_dome((x0 + x1) / 2, (y0 + y1) / 2, LIB_EAVE, 4.2, 3.6, drum=LIB_DRUM - LIB_EAVE, finial=1.4, colour=MARBLE)
    px0, px1, py0, py1 = LIB_ARMS[2]
    for x in (px0 + 0.6, px1 - 0.6):
        kit.column(x, py1 - 0.6, LIB_BASE, LIB_EAVE - 1.0 - LIB_BASE, 0.3, MARBLE)
    kit.box(px0, py0, LIB_EAVE - 1.4, px1, py1, LIB_EAVE - 1.0, MARBLE)
    hip(LIB_ARMS[2], LIB_EAVE - 1.0, 0.9, 0.4)
    for sx in (-1.0, 1.0):
        xs = (px0 + px1) / 2 + sx * 2.6
        kit.loft([(0.0, rect((xs - 1.2, xs + 1.2, py1, py1 + 3.0))), (LIB_BASE, rect((xs - 1.2, xs + 1.2, py1, py1 + 0.2)))], MARBLE, cap=MARBLE, smooth=False)


PRIVY = (-66.2, -30.6, 10.6, 46.5)
PRIVY_EAVE = 10.5
PRIVY_DOMES = [(-57.0, 19.8, 6.2), (-39.8, 19.8, 6.2), (-57.0, 37.4, 6.2), (-39.8, 37.4, 5.6)]
SOFA_PORTICO = (-30.6, -16.5, 16.8, 36.6)


def privy():
    block(PRIVY, PRIVY_EAVE, 0.0, windows=[("w", 6, 1.2, 2.0, 4.8, 0.6), ("w", 6, 1.0, 6.4, 8.8, 0.5)])
    x0, x1, y0, y1 = PRIVY
    kit.box(x0 - 0.5, y0 - 0.5, PRIVY_EAVE - 0.5, x1 + 0.5, y1 + 0.5, PRIVY_EAVE, WALL, top=LEAD)
    for x, y, r in PRIVY_DOMES:
        lead_dome(x, y, PRIVY_EAVE, r, 0.62 * r, drum=1.4)
    sx0, sx1, sy0, sy1 = SOFA_PORTICO
    kit.box(sx0, sy0 + 3.6, 0.0, sx1 - 3.6, sy1, 7.5, WALL)
    portico((sx1, sy0), (sx0, sy0), 5, 7.5, 3.6, 2.2, 5.0)
    portico((sx1, sy1), (sx1, sy0 + 3.6), 5, 7.5, 3.6, 2.2, 5.0)
    hip(SOFA_PORTICO, 7.5, 1.8, 0.8)


# The Privy Chamber's dormitory along the court's north-west side, its portico on the court.
def dormitory_west():
    north, south = (-57.9, -34.9, -14.6, 10.2), (-57.9, -37.6, -28.0, -14.6)
    block(north, 8.5, 0.0, windows=[("w", 8, 1.0, 2.2, 5.2, 0.5)])
    block(south, 8.5, 0.0)
    portico((-31.1, 9.8), (-31.3, -14.2), 8, 8.5, 3.7, 2.2, 5.6)
    portico((-34.0, -15.3), (-33.9, -28.1), 4, 8.5, 3.7, 2.2, 5.6)
    kit.hip(-58.5, -30.4, -15.0, 10.8, 8.5, 2.0, LEAD)
    kit.hip(-58.5, -33.2, -28.5, -14.6, 8.5, 2.0, LEAD)
    kit.prism([(-58.2, -46.7), (-50.7, -47.1), (-42.3, -28.0), (-57.9, -28.0)], 0.0, 8.5, WALL, cap=LEAD)


AGALAR = (-40.25, -40.2, 23.8)
AGALAR_HALF = (6.8, 13.6)


def agalar():
    x, y, turn = AGALAR
    hx, hy = AGALAR_HALF
    with kit.frame(x, y, turn=turn):
        hall = (-hx, hx, -hy, -hy + 2 * hx)
        block(hall, 11.0, 0.0, windows=[("sew", 3, 1.2, 1.8, 4.6, 0.6), ("sew", 3, 1.0, 6.2, 9.0, 0.5)], colour=BRICK)
        kit.box(-hx - 0.3, -hy - 0.3, 10.6, hx + 0.3, -hy + 2 * hx + 0.3, 11.0, WALL, top=LEAD)
        lead_dome(0.0, -hy + hx, 11.0, 6.2, 4.6, drum=0.8, finial=1.4, colour=BRICK)
        block((-hx, hx, -hy + 2 * hx, hy), 7.5, 2.4, windows=[("new", 3, 1.2, 1.8, 4.6, 0.6)], colour=BRICK)
        kit.minaret(hx - 1.6, -hy + 2 * hx + 1.6, WALL, LEAD, (1.4, 8.0), (1.05, 0.95), [17.5], (19.0, 24.5), finial=1.2)


NORTH_RANGES = [(-14.1, 19.6, 16.3, 37.3), (22.5, 48.3, 15.9, 39.0)]


def dormitories_north():
    for box in NORTH_RANGES:
        x0, x1, y0, y1 = box
        block((x0, x1, y0 + 3.6, y1), 9.5, 0.0, windows=[("n", round((x1 - x0) / 3.4), 1.1, 1.8, 4.2, 0.5), ("n", round((x1 - x0) / 3.4), 1.0, 5.6, 8.2, 0.5)])
        portico((x1, y0), (x0, y0), round((x1 - x0) / 3.2), 9.5, 3.6, 2.2, 5.6)
        hip(box, 9.5, 2.4)
    block((6.6, 19.6, 37.3, 39.8), 9.5, 0.0)


TREASURY = (54.5, 77.6, -27.0, 32.1)
TREASURY_EAVE = 10.5
TREASURY_DOMES = (-19.6, -4.8, 10.0, 24.8)


def treasury():
    x0, x1, y0, y1 = TREASURY
    block((x0, x1 - 3.0, y0, y1), TREASURY_EAVE, 0.0)
    portico((x1, y1), (x1, y0), 14, TREASURY_EAVE, 3.0, 2.4, 6.2)
    kit.box(x0 - 0.4, y0 - 0.4, TREASURY_EAVE - 0.5, x1 + 0.4, y1 + 0.4, TREASURY_EAVE, WALL, top=LEAD)
    for y in TREASURY_DOMES:
        lead_dome((x0 + x1) / 2, y, TREASURY_EAVE, 6.0, 4.4, drum=1.4)
    portico((50.8, -23.0), (50.8, 15.2), 11, 7.0, 3.7, 2.6, 5.6)
    kit.box(50.4, -23.0, 6.6, x0, 15.2, 7.0, WALL, top=LEAD)
    for y in bays(-23.0, 15.2, 11):
        kit.dome(1.55, 7.0, 1.3, LEAD, (50.8 + x0) / 2, y, segments=20, steps=5)
    block((48.2, x0, 15.2, 32.1), 8.0, 0.0)
    kit.lean_to(47.7, x0, 15.2, 32.6, 8.0, 1.0, WALL, LEAD, "-x")


SEFERLI = (54.5, 77.4, -57.0, -27.0)


def seferli():
    x0, x1, y0, y1 = SEFERLI
    block(SEFERLI, 9.5, 0.0, windows=[("e", 8, 1.1, 2.2, 6.0, 0.5)])
    portico((50.8, y0), (50.8, y1), 9, 9.5, 3.7, 2.4, 5.6)
    kit.hip(50.1, x1 + OVER, y0 - OVER, y1, 9.5, 2.4, LEAD)
    block((52.2, 77.0, -79.9, -67.2), 8.0, 2.0)
    block((65.6, 77.0, -67.2, -57.0), 8.0, 1.8)


KIOSK_EAVE = 6.0


# A kiosk's drum and lead dome over its eaves skirt, with its alem.
def kiosk_dome(x, y, z, r, rise, drum, finial, sides=8):
    kit.prism(kit.trace(kit.Polygon(r + 0.3, sides, start=180.0 / sides, x=x, y=y)), z, z + drum, WALL)
    kit.prism(kit.trace(kit.Polygon(r + 0.6, sides, start=180.0 / sides, x=x, y=y)), z + drum, z + drum + 0.4, WALL)
    kit.dome(r, z + drum + 0.4, rise, LEAD, x, y, segments=32, steps=8)
    kit.alem(x, y, z + drum + 0.3 + rise, finial)


def revan():
    with kit.frame(-39.75, 51.8, turn=2.0):
        core = (-2.4, 9.9, -6.0, 6.0)
        block(core, KIOSK_EAVE, 0.0, windows=[("nes", 2, 1.3, 1.4, 4.4, 0.5)], colour=MARBLE)
        portico((-9.9, -6.0), (-9.9, 6.0), 4, KIOSK_EAVE, 7.5, 2.4, 4.8, colour=MARBLE)
        skirt((-9.9, 9.9, -6.0, 6.0), KIOSK_EAVE, 1.0, 0.6, 2.6)
        kiosk_dome(3.75, 0.0, KIOSK_EAVE + 1.0, 4.0, 3.2, 1.4, 1.5)


def circumcision():
    with kit.frame(-70.85, 39.85, turn=4.5):
        block((-6.1, 6.1, -7.6, 7.6), KIOSK_EAVE, 0.0, windows=[("ns", 2, 1.3, 1.4, 4.4, 0.5), ("ew", 3, 1.3, 1.4, 4.4, 0.5)], colour=MARBLE)
        skirt((-6.1, 6.1, -7.6, 7.6), KIOSK_EAVE, 1.0, 0.9, 2.2)
        kiosk_dome(0.0, 0.0, KIOSK_EAVE + 1.0, 3.8, 3.0, 1.2, 1.3)


BAGHDAD = (-62.55, 82.2, 10.2)
BAGHDAD_BOX = (-7.9, 12.1, -12.9, 13.6)
BAGHDAD_WING = (-13.1, -7.9, -8.3, 9.0)


def baghdad():
    x, y, turn = BAGHDAD
    bx0, bx1, by0, by1 = BAGHDAD_BOX
    cx, cy = (bx0 + bx1) / 2, (by0 + by1) / 2
    with kit.frame(x, y, turn=turn):
        kit.box(bx0 + 0.4, by0 + 0.4, 0.0, bx1 - 0.4, by1 - 0.4, 0.6, MARBLE)
        arms = [(cx - 3.6, cx + 3.6, by0 + 3.0, by1 - 3.0), (bx0 + 3.0, bx1 - 3.0, cy - 3.6, cy + 3.6), (cx - 6.4, cx + 6.4, cy - 6.4, cy + 6.4)]
        for arm in arms:
            block(arm, 7.0, 0.0, windows=[("nesw", 1, 1.6, 1.6, 5.0, 0.6)], colour=MARBLE)
        kit.colonnade(kit.Loop(rect((bx0 + 1.0, bx1 - 1.0, by0 + 1.0, by1 - 1.0))), 24, 0.6, 6.4, 0.3, MARBLE)
        skirt(BAGHDAD_BOX, 7.0, 1.2, 0.6, 3.6)
        kiosk_dome(cx, cy, 8.2, 5.2, 3.4, 1.3, 1.8)
        block(BAGHDAD_WING, 5.5, 1.4, over=0.5)


def iftar():
    with kit.frame(-75.0, 61.05, turn=10.0):
        for px in (-0.7, 0.7):
            for py in (-1.8, 1.8):
                kit.box(px - 0.12, py - 0.12, 0.0, px + 0.12, py + 0.12, 2.7, GILT)
        kit.lathe([(1.0, 2.7), (1.05, 2.95), (0.85, 3.45), (0.45, 3.95), (0.0, 4.35)], GILT, segments=24, squash=2.15)
        kit.alem(0.0, 0.0, 4.25, 0.7)


def sofa_kiosk():
    plan = [(-28.0, 80.5), (-24.4, 80.2), (-24.0, 84.9), (-15.1, 84.3), (-15.8, 74.5), (-15.9, 72.5), (-16.5, 66.6), (-25.4, 67.3), (-24.9, 74.1), (-28.5, 74.4), (-28.6, 71.9), (-36.8, 72.5), (-35.8, 85.8), (-27.7, 85.2)]
    kit.prism(plan, 0.0, 5.6, WALL, cap=LEAD)
    kit.hip(-37.2, -27.4, 71.9, 86.2, 5.6, 1.6, LEAD)
    kit.hip(-25.6, -14.9, 66.2, 85.0, 5.6, 1.6, LEAD)


def mecidiye():
    block((39.9, 54.7, 66.4, 106.1), 11.0, 0.0, windows=[("ew", 10, 1.3, 1.6, 4.4, 0.5), ("ew", 10, 1.3, 6.2, 9.2, 0.5), ("ns", 4, 1.3, 6.2, 9.2, 0.5)])
    for y0, y1 in ((72.4, 78.5), (95.2, 101.5)):
        kit.box(54.5, y0, 0.0, 56.2, y1, 11.0, WALL)
    hip((39.9, 56.2, 66.4, 106.1), 11.0, 2.2, 0.8)


def sofa_mosque():
    with kit.frame(56.9, 45.85, turn=5.7):
        block((-5.6, 5.6, -3.5, 3.5), 7.5, 2.2, windows=[("ns", 3, 1.1, 1.6, 4.6, 0.5)])
        kit.minaret(-4.6, -2.5, WALL, LEAD, (1.0, 7.0), (0.8, 0.72), [13.8], (15.2, 19.5), finial=0.9)


def small_pieces():
    with kit.frame(35.0, 57.1, turn=4.5):
        block((-3.3, 3.3, -3.1, 3.1), 5.0, 1.6, over=0.5)
    for box, eave in (((5.5, 9.7, 111.7, 116.0), 5.0), ((13.2, 19.2, 111.1, 114.6), 6.5), ((23.5, 27.5, 111.4, 114.8), 5.0)):
        block(box, eave, 1.2, over=0.3)


OUTER = [(-61.3, -44.5, -109.8, -94.2), (-57.2, -44.5, -94.2, -77.4)]


def outer_treasury():
    for box in OUTER:
        block(box, 8.0, 0.0, windows=[("e", round((box[3] - box[2]) / 4.0), 1.2, 1.6, 5.0, 0.5)])
        kit.box(box[0] - 0.3, box[2] - 0.3, 7.6, box[1] + 0.3, box[3] + 0.3, 8.0, WALL, top=LEAD)
    for y in (-105.8, -97.9, -89.9, -81.6):
        for x in ((-55.0, -48.8) if y < -94.2 else (-50.85,)):
            lead_dome(x, y, 8.0, 3.0, 2.2, drum=0.6, finial=0.8, segments=24)


gate()
audience()
library()
privy()
dormitory_west()
agalar()
dormitories_north()
treasury()
seferli()
revan()
circumcision()
baghdad()
iftar()
sofa_kiosk()
mecidiye()
sofa_mosque()
small_pieces()
outer_treasury()

kit.finish("topkapi_third_court")
