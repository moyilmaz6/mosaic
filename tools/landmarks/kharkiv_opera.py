import kit

CLAD, SOFFIT, GLASS, LANTERN, PAVE, ROOF = "travertine", "void", "glass", "glass_pale", "granite", "concrete"

XN, XS, YB, YF = -36.8, 42.4, -64.6, 64.4

PODIUM = 1.5
HEAD = 5.5
MID_FOOT, MID_TOP = 8.3, 13.0
SLAB_TOP = 23.7
FASCIA = 0.4

MID_IN = 3.0
FOYER_IN = 9.0
BACK_IN = 1.6

SLOT_W, SLOT_SILL, SLOT_HEAD, SLOT_TOP = 1.3, 13.4, 18.4, 18.8
SLOT_DEPTH, SLOT_BACK = 1.0, 0.6
SLOT_T = SLOT_DEPTH + SLOT_BACK

WIN_W, WIN_SILL, WIN_HEAD, WIN_DEPTH, WIN_BACK = 2.3, 9.0, 12.3, 0.8, 0.6
WIN_T = WIN_DEPTH + WIN_BACK

STAGE = (-18.0, 26.0, -45.0, -21.0, 38.0)
WINCH = (0.0, 12.0, -42.0, -32.0, 40.0)

PIERS = [(21.5, 27.5), (-23.5, -17.5)]
PIER_DEPTH = 3.0

STEPS, RISER = 5, PODIUM / 5
STAIR_FOOT = 58.0

LANTERN_X = [9.2, 4.2, -0.8, -5.8]
LANTERN_Y = [50.0, 41.5, 33.0, 24.5, 16.0, 7.5, -1.0, -9.5]
LANTERN_W, LANTERN_L, LANTERN_H, LANTERN_RIM = 4.4, 7.5, 2.2, 0.4

WING = [(42.4, 49.3), (57.1, 49.4), (57.2, 28.5), (59.9, 28.5), (60.0, 9.2), (55.1, 9.2), (55.2, -13.0), (69.1, -12.9), (69.5, -36.4), (69.3, -39.9), (42.4, -40.1)]
WING_TERRACE, WING_UPPER = 3.5, 7.5
WING_INNER = (42.4, 51.5, -37.5, 46.5)
PYRAMID = (49.5, 37.0, 3.6, 3.4)

TOWER = (-42.7, XN, -19.4, -11.0)

BACK_BLOCKS = [(18.0, 40.0, 7.0), (-6.0, 14.0, 4.5), (-32.0, -10.0, 7.0)]
BACK_DEEP = 9.0


# The four faces of a rectangle as paths facing out: front (+y), south (+x), back (-y), north (-x); the long sides stop `trim` short of the ends.
def faces(x0, x1, y0, y1, trim=0.0):
    return {
        "front": kit.Line((x0, y1), (x1, y1)),
        "south": kit.Line((x1, y1 - trim), (x1, y0 + trim)),
        "back": kit.Line((x1, y0), (x0, y0)),
        "north": kit.Line((x0, y0 + trim), (x0, y1 - trim)),
    }


def rect(x0, x1, y0, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def podium():
    kit.prism(rect(XN, XS, YB, STAIR_FOOT), 0.0, PODIUM, CLAD, cap=PAVE)
    run = (YF - STAIR_FOOT) / STEPS
    for k in range(STEPS):
        kit.prism(rect(XN, XS, STAIR_FOOT, YF - k * run), 0.0, (k + 1) * RISER, PAVE)


def ground():
    x0, x1, y0, y1 = XN + MID_IN, XS - FOYER_IN, YB + BACK_IN, YF - FOYER_IN
    kit.prism(rect(x0, x1, y0, y1), PODIUM, HEAD, CLAD, edges=[CLAD, GLASS, GLASS, CLAD])
    for x in range(int(x0) + 3, int(x1), 6):
        kit.box(x - 0.3, y1, PODIUM, x + 0.3, y1 + 0.5, HEAD, CLAD)
    for y in range(int(y0) + 14, int(y1), 6):
        kit.box(x1, y - 0.3, PODIUM, x1 + 0.5, y + 0.3, HEAD, CLAD)


def middle():
    foyer = rect(XN + MID_IN, XS - FOYER_IN, YB + BACK_IN, YF - FOYER_IN)
    face = rect(XN + MID_IN, XS - MID_IN, YB + BACK_IN, YF - MID_IN)
    core = rect(XN + MID_IN + WIN_T, XS - MID_IN - WIN_T, YB + BACK_IN + WIN_T, YF - MID_IN - WIN_T)
    kit.loft([(HEAD, foyer, SOFFIT), (MID_FOOT, face)], SOFFIT, edges=[CLAD, None, None, CLAD], smooth=False)
    kit.prism(core, MID_FOOT, MID_TOP, GLASS, base=SOFFIT)
    sides = faces(XN + MID_IN, XS - MID_IN, YB + BACK_IN, YF - MID_IN, trim=WIN_T)
    for path in sides.values():
        count = max(1, round(path.length / 3.2))
        kit.openings(path, count, MID_FOOT, MID_TOP, WIN_W, WIN_SILL, WIN_HEAD, CLAD, GLASS, depth=WIN_DEPTH, back=WIN_BACK)
    corbels(sides["south"], 1.0)
    corbels(sides["north"], 1.0)


# Slanted brackets under the slab's overhang on a long side: wedges from the band's face up to the slab's soffit.
def corbels(path, width):
    count = max(1, round(path.length / 9.3))
    reach = MID_IN - 0.4
    for k in range(1, count):
        u = path.length * k / count
        a, b = path.point(u - width / 2), path.point(u + width / 2)
        n = path.at(u)[1]
        low = [(a[0], a[1], MID_TOP - 2.6), (b[0], b[1], MID_TOP - 2.6)]
        top = [(a[0], a[1], MID_TOP), (b[0], b[1], MID_TOP)]
        out = [(p[0] + n.x * reach, p[1] + n.y * reach, MID_TOP) for p in (a, b)]
        kit.face([low[0], low[1], out[1], out[0]], (n.x, n.y, -1.0), CLAD)
        kit.face([low[0], top[0], out[0]], (a[0] - b[0], a[1] - b[1], 0.0), CLAD)
        kit.face([low[1], out[1], top[1]], (b[0] - a[0], b[1] - a[1], 0.0), CLAD)


def piers():
    for x0, x1 in PIERS:
        kit.box(x0, YF - MID_IN - PIER_DEPTH, PODIUM, x1, YF - MID_IN, MID_TOP, CLAD)


def slab():
    kit.prism(rect(XN, XS, YB, YF), MID_TOP - FASCIA, MID_TOP, CLAD, base=SOFFIT)
    kit.prism(rect(XN + SLOT_T, XS - SLOT_T, YB + SLOT_T, YF - SLOT_T), MID_TOP, SLAB_TOP, CLAD, cap=ROOF)
    for name, path in faces(XN, XS, YB, YF, trim=SLOT_T).items():
        count = round(path.length / (6.6 if name in ("front", "back") else 9.3))
        kit.openings(path, count, MID_TOP, SLOT_TOP, SLOT_W, SLOT_SILL, SLOT_HEAD, CLAD, GLASS, depth=SLOT_DEPTH, back=SLOT_BACK)
        kit.wall(path, SLOT_TOP, SLAB_TOP, SLOT_T, CLAD)
    for x, sx in ((XS, -1.0), (XN, 1.0)):
        kit.box(min(x, x + sx * 1.6), YF - 1.6, MID_FOOT + 2.5, max(x, x + sx * 1.6), YF + 0.2, SLOT_TOP, GLASS)
    ring = rect(XN, XS, YB, YF)
    inner = rect(XN + 0.6, XS - 0.6, YB + 0.6, YF - 0.6)
    kit.loft([(SLAB_TOP, ring, CLAD), (SLAB_TOP + 0.6, ring, CLAD), (SLAB_TOP + 0.6, inner, CLAD), (SLAB_TOP, inner)], CLAD, smooth=False)


def roof():
    x0, x1, y0, y1, top = STAGE
    kit.box(x0, y0, SLAB_TOP, x1, y1, top, CLAD, top=ROOF)
    x0, x1, y0, y1, top = WINCH
    kit.box(x0, y0, STAGE[4], x1, y1, top, CLAD, top=ROOF)
    for x in LANTERN_X:
        for y in LANTERN_Y:
            hx, hy = LANTERN_W / 2, LANTERN_L / 2
            kit.box(x - hx, y - hy, SLAB_TOP, x + hx, y + hy, SLAB_TOP + LANTERN_H - LANTERN_RIM, LANTERN)
            kit.box(x - hx - 0.1, y - hy - 0.1, SLAB_TOP + LANTERN_H - LANTERN_RIM, x + hx + 0.1, y + hy + 0.1, SLAB_TOP + LANTERN_H, CLAD, top=ROOF)


def wing():
    kit.prism(WING, 0.0, WING_TERRACE, CLAD, cap=PAVE)
    x0, x1, y0, y1 = WING_INNER
    kit.box(x0, y0, WING_TERRACE, x1, y1, WING_UPPER, CLAD, top=PAVE)
    x, y, r, rise = PYRAMID
    with kit.frame(x, y, turn=45.0):
        kit.needle(0.0, 0.0, WING_UPPER, WING_UPPER + rise, r, LANTERN, sides=4)


def tower():
    x0, x1, y0, y1 = TOWER
    kit.box(x0, y0, 0.0, x1, y1, SLAB_TOP, CLAD, top=ROOF)
    kit.box(x0 - 0.3, (y0 + y1) / 2 - 1.2, 3.0, x0 + 0.5, (y0 + y1) / 2 + 1.2, 20.0, GLASS)


def back():
    for x0, x1, top in BACK_BLOCKS:
        kit.box(x0, YB, PODIUM, x1, YB + BACK_DEEP, top, CLAD, top=PAVE)
        mid, half = (x0 + x1) / 2, min(4.5, (x1 - x0) / 2 - 1.5, (top - 2.8 - PODIUM) / 1.2)
        tri = [(mid - half, top - 0.8), (mid + half, top - 0.8), (mid, top - 0.8 - 1.2 * half)]
        kit.prism(tri, YB - 0.3, YB + 0.2, LANTERN, axis="y")


podium()
ground()
middle()
piers()
slab()
roof()
wing()
tower()
back()

kit.finish("kharkiv_opera")
