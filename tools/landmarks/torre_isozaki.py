import math

import kit

GLASS, BAND, DARK, CORE, ROOF, STRUT = "glass_light", "steel", "glass", "steel", "lead", "gilt"

HALF_W = 12.0
HALF_L = 30.5
PIER = 3.2
PIER_OUT = 0.4
BULGE = 0.5
BAYS = 12
LOBBY = 8.0
TOP = 209.2
FLOORS_PER_MODULE = 6
MODULES = 8
PITCH = (TOP - LOBBY) / (MODULES * FLOORS_PER_MODULE)
SPANDREL = 0.75
SEAM = 1.8
TECH_FLOOR = 12
PARAPET = 3.0
INSET = 2.0
SLOT = 2.6
MAST = (TOP, 259.0, 1.3, 0.45)

FOOT_Y = 34.7
STRUT_TOP_Y, STRUT_TOP_Z = 20.0, 50.0
STRUT_R = 0.9


def bulge(z):
    if z <= LOBBY or z >= TOP:
        return 0.0
    t = ((z - LOBBY) / (PITCH * FLOORS_PER_MODULE)) % 1.0
    return BULGE * math.sin(math.pi * t)


def rows():
    out = []
    for f in range(MODULES * FLOORS_PER_MODULE):
        z0 = LOBBY + f * PITCH
        z1 = z0 + PITCH
        last = f == MODULES * FLOORS_PER_MODULE - 1
        if f == TECH_FLOOR:
            out.append((z0, z1, ROOF))
        elif last:
            out += [(z0, z1 - PARAPET, GLASS), (z1 - PARAPET, z1, ROOF)]
        else:
            band = SEAM if f % FLOORS_PER_MODULE == FLOORS_PER_MODULE - 1 else SPANDREL
            out += [(z0, z1 - band, GLASS), (z1 - band, z1, BAND)]
    return out


def broad_face(sign):
    span = 2 * (HALF_L - PIER)
    ys = [-HALF_L + PIER + span * i / BAYS for i in range(BAYS + 1)]
    for z0, z1, colour in rows():
        steps = max(1, round((z1 - z0) / 1.4))
        for k in range(steps):
            za, zb = z0 + (z1 - z0) * k / steps, z0 + (z1 - z0) * (k + 1) / steps
            xa, xb = sign * (HALF_W + bulge(za)), sign * (HALF_W + bulge(zb))
            for y0, y1 in zip(ys, ys[1:]):
                kit.face([(xa, y0, za), (xa, y1, za), (xb, y1, zb), (xb, y0, zb)], (sign, 0.0, 0.0), colour, smooth=True)


def pier(sign):
    w = HALF_W + BULGE + PIER_OUT
    y_in, y_out = sign * (HALF_L - PIER), sign * HALF_L
    lo, hi = min(y_in, y_out), max(y_in, y_out)
    kit.box(-w, lo, 0.0, -SLOT / 2, hi, TOP + 0.6, CORE)
    kit.box(SLOT / 2, lo, 0.0, w, hi, TOP + 0.6, CORE)
    back = sign * (HALF_L - 1.4)
    kit.box(-SLOT / 2, min(back, y_out), 0.0, SLOT / 2, max(back, y_out), TOP, DARK)


def body():
    with kit.welded():
        broad_face(1)
        broad_face(-1)
    for sign in (1, -1):
        pier(sign)
    y0, y1 = -HALF_L + PIER, HALF_L - PIER
    kit.face([(-HALF_W, y0, TOP), (HALF_W, y0, TOP), (HALF_W, y1, TOP), (-HALF_W, y1, TOP)], (0, 0, 1), ROOF)
    kit.face([(-HALF_W, y0, LOBBY), (HALF_W, y0, LOBBY), (HALF_W, y1, LOBBY), (-HALF_W, y1, LOBBY)], (0, 0, -1), BAND)
    kit.box(-HALF_W + INSET, y0, 0.0, HALF_W - INSET, y1, LOBBY, DARK)
    kit.box(-6.0, -9.0, TOP, 6.0, 9.0, TOP + 4.5, ROOF)


# A leaning round strut from a level foot on the ground to a level head; both ends capped.
def strut(foot, head, r0, r1, segments=8):
    rings = [
        [(c[0] + r * math.cos(2 * math.pi * j / segments), c[1] + r * math.sin(2 * math.pi * j / segments), c[2]) for j in range(segments)]
        for c, r in ((foot, r0), (head, r1))
    ]
    with kit.welded():
        for j in range(segments):
            k = (j + 1) % segments
            a = 2 * math.pi * (j + 0.5) / segments
            kit.face([rings[0][j], rings[0][k], rings[1][k], rings[1][j]], (math.cos(a), math.sin(a), 0.0), STRUT, smooth=True)
        kit.face(rings[0], (0, 0, -1), STRUT)
        kit.face(rings[1], (0, 0, 1), STRUT)


def struts():
    for sx in (1, -1):
        for sy in (1, -1):
            foot = (sx * (HALF_W + 2.0), sy * FOOT_Y, 0.0)
            head = (sx * (HALF_W + 0.2), sy * STRUT_TOP_Y, STRUT_TOP_Z)
            strut(foot, head, STRUT_R, STRUT_R * 0.8)


def mast():
    z0, z1, r0, r1 = MAST
    kit.lathe([(r0, z0), (r1, z1)], CORE, segments=4, smooth=False)


body()
struts()
mast()

kit.finish("torre_isozaki")
