import math

import kit

SKIN, GAP, RIB, SEATS, STAND, WHITE, SCREEN = "steel", "anthracite", "lead", "seat_blue_deep", "concrete", "marble", "glass"

# The skin's outline in the look's frame (OpenStreetMap way 1507411898), and the pitch's centre.
OUTLINE = [
    (-119.6, 67.6), (-121.0, 35.2), (-119.4, -65.7), (-118.5, -77.0), (-115.8, -85.6), (-111.0, -92.8),
    (-109.0, -95.3), (-102.2, -100.6), (-97.9, -103.1), (-90.8, -105.8), (-71.2, -108.4), (3.8, -110.2),
    (65.8, -109.8), (69.9, -109.0), (77.4, -105.9), (80.7, -103.6), (86.1, -98.0), (88.4, -94.6), (91.0, -87.4),
    (94.5, -67.5), (95.5, -58.7), (102.3, -33.3), (105.4, -27.6), (111.2, -23.5), (114.1, -19.4), (116.9, -12.9),
    (118.9, -5.6), (121.3, 10.0), (118.9, 21.1), (94.6, 73.5), (81.4, 100.5), (75.2, 106.6), (67.4, 108.6),
    (53.6, 109.2), (-17.0, 110.4), (-64.9, 108.6), (-82.0, 106.7), (-89.2, 104.8), (-99.3, 99.8), (-104.6, 96.1),
    (-108.1, 92.5), (-111.4, 88.7), (-114.4, 83.8), (-117.6, 76.7),
]
CX, CY = -13.1, -0.6
PITCH = (36.0, 54.0, 8.0)
RAYS = 192

BASE, SKIN_LOW, SKIN_TOP, BELLY = 8.0, 8.0, 44.0, 22.0
SET_BACK, TUCK, LEAN = 6.0, 3.5, 7.5
BAND, LEDGE, SLOT = 3.0, 0.45, 0.7
EDGE_Z, OPEN_D, OPEN_Z = 48.6, 2.0, 55.0
ROLL = [(0.0, SKIN_TOP), (-2.0, 46.2), (-4.5, 47.8), (-7.5, EDGE_Z)]
SCREEN_TOP, SCREEN_LOW, SCREEN_D = 51.5, 44.0, 3.5
SOFFIT = 47.0
RIBS, RIB_R = 96, 0.45
RUNWAY = (55.0, 59.8, 2.2, 1.0)

# The stands from the top tier's back down to the pitch's edge: (fraction of the way from pitch edge to skin, z, colour).
STANDS = [
    (0.80, 44.5, SEATS),
    (0.60, 31.0, STAND),
    (0.60, 29.6, STAND),
    (0.64, 29.6, GAP),
    (0.64, 27.0, SEATS),
    (0.44, 18.2, STAND),
    (0.44, 16.8, STAND),
    (0.48, 16.8, GAP),
    (0.48, 14.2, SEATS),
    (0.26, 7.6, STAND),
    (0.26, 6.4, STAND),
    (0.29, 6.4, GAP),
    (0.29, 4.6, SEATS),
    (0.03, 1.2, STAND),
    (0.03, 0.0),
]


def directions():
    return [(math.sin(2 * math.pi * j / RAYS), math.cos(2 * math.pi * j / RAYS)) for j in range(RAYS)]


# Distance from the centre to the outline along (dx, dy).
def hit(dx, dy):
    best = math.inf
    for (ax, ay), (bx, by) in zip(OUTLINE, OUTLINE[1:] + OUTLINE[:1]):
        ax, ay, bx, by = ax - CX, ay - CY, bx - CX, by - CY
        ex, ey = bx - ax, by - ay
        det = dx * (-ey) - dy * (-ex)
        if abs(det) < 1e-12:
            continue
        t = (ax * (-ey) - ay * (-ex)) / det
        s = (dx * ay - dy * ax) / det
        if t > 0 and 0 <= s <= 1:
            best = min(best, t)
    return best


def outer():
    r = [hit(dx, dy) for dx, dy in directions()]
    return [0.25 * r[j - 1] + 0.5 * r[j] + 0.25 * r[(j + 1) % RAYS] for j in range(RAYS)]


def pitch():
    a, b, p = PITCH
    return [1.0 / ((abs(dx) / a) ** p + (abs(dy) / b) ** p) ** (1.0 / p) for dx, dy in directions()]


DIRS, R_OUT, R_IN = directions(), outer(), pitch()


def ring(f, d):
    return [(CX + dx * (ri + (ro - ri) * f + d), CY + dy * (ri + (ro - ri) * f + d)) for (dx, dy), ri, ro in zip(DIRS, R_IN, R_OUT)]


def lean(z):
    k = TUCK / (BELLY - SKIN_LOW) ** 2 if z < BELLY else LEAN / (SKIN_TOP - BELLY) ** 2
    return -k * (z - BELLY) ** 2


def edge_v():
    return lean(SKIN_TOP) + ROLL[-1][0]


# The skin's louvre bands: each a steel face, the ledge over it and the dark slot under the next band.
def skin():
    out = [(1.0, -SET_BACK, 0.0, GAP), (1.0, -SET_BACK, BASE, GAP)]
    z = SKIN_LOW
    while z + BAND <= SKIN_TOP + 1e-6:
        top = z + BAND - SLOT
        out += [(1.0, lean(z), z, SKIN), (1.0, lean(top), top, GAP), (1.0, lean(top) - LEDGE, top, GAP), (1.0, lean(top) - LEDGE, z + BAND, SKIN)]
        z += BAND
    return out + [(1.0, lean(SKIN_TOP) + rv, rz, SKIN) for rv, rz in ROLL]


def section():
    top = skin()
    v_edge = edge_v()
    field = [(1.0 - t, v_edge + (OPEN_D - v_edge) * t, EDGE_Z + (OPEN_Z - EDGE_Z) * t, SKIN) for t in (1 / 3, 2 / 3)]
    opening = [
        (0.0, OPEN_D, OPEN_Z, RIB),
        (0.0, OPEN_D, SCREEN_TOP, SCREEN),
        (0.0, OPEN_D, SCREEN_LOW, GAP),
        (0.0, SCREEN_D, SCREEN_LOW, GAP),
        (0.0, SCREEN_D, SOFFIT, GAP),
        (STANDS[0][0], 0.0, SOFFIT, GAP),
    ]
    return top + field + opening + [(f, 0.0, z, *c) for f, z, *c in STANDS]


def body():
    kit.loft([(z, ring(f, d), *colour) for f, d, z, *colour in section()], SKIN)


def roof_point(j, t, lift):
    edge = edge_v()
    d = edge + (OPEN_D - edge) * t
    r = R_IN[j] + (R_OUT[j] - R_IN[j]) * (1.0 - t) + d
    dx, dy = DIRS[j]
    return (CX + dx * r, CY + dy * r, EDGE_Z + (OPEN_Z - EDGE_Z) * t + lift)


# Radial ribs over the fixed roof ring, from its rolled edge to the opening.
def ribs():
    step = RAYS // RIBS
    for j in range(0, RAYS, step):
        kit.bar(roof_point(j, 0.04, RIB_R * 0.6), roof_point(j, 0.985, RIB_R * 0.6), RIB_R, RIB)


# The two runway trusses the retractable roof slides on, along the opening's long sides.
def runways():
    z0, z1, width, chord = RUNWAY
    half_x, half_y = PITCH[0] + OPEN_D + width / 2, PITCH[1] + OPEN_D + 2.0
    for sx in (-1, 1):
        x = CX + sx * half_x
        kit.truss((x, CY - half_y), (x, CY + half_y), z0, z1, width, chord, WHITE, panel=7.0, brace=0.9)


body()
ribs()
runways()
kit.finish("bernabeu")
