import math

import kit

WALL, SHADE, VOID, DOME, GREEN, GOLD, ROOF = "honey", "honey_shade", "void", "anthracite", "copper", "gold", "lead"

AX = 0.5
X0, X1, FRONT, REAR = -14.1, 15.1, -21.0, 24.9
PLINTH, EAVES, PARAPET = 1.0, 12.6, 13.6
ROOF_RISE = 3.2
CHOIR_HALF, CHOIR_FROM, CHOIR_RISE = 6.5, 10.5, 4.5

DY, DA, DB = 1.5, 10.2, 12.2
BAYS = 10
DRUM_ORDER, DRUM_ENT, DRUM_TOP, ATTIC_TOP = 17.0, 28.4, 30.2, 31.4
DOME_BASE, DOME_TOP = 31.4, 43.0
LANTERN_R, LANTERN_TOP = 2.0, 46.2

PLATFORM, PEDESTAL, CAPITAL, ENTABLATURE = 0.8, 3.6, 15.2, 17.4
COLUMNS, COLUMN_R, COLUMN_Y = (3.0, 5.5), 0.62, -24.6
BAY_HALF, BAY_FRONT = 6.7, -23.4
ATTIC_HALF, ATTIC_TOP_Z, ATTIC_RISE = 5.4, 20.4, 1.8
BULGE_U, BULGE_R, BULGE_EAVES, BULGE_TOP = 9.4, 3.2, 10.0, 12.0

TOWER = (-24.3, -28.7, -14.2, -20.9)
TOWER_EAVES, TOWER_RAIL = 12.6, 14.0
UPPER_HALF, UPPER_TOP = 3.6, 24.0
CUPOLA = [(3.9, 25.0), (3.8, 25.6), (3.4, 26.4), (2.6, 27.2), (1.6, 27.9), (0.9, 28.3), (0.9, 28.5)]
TOWER_LANTERN = [(0.9, 28.5), (0.9, 30.0), (1.15, 30.2), (0.8, 30.8), (0.25, 31.3), (0.0, 31.4)]


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def half_disc(u, r, steps=16):
    return [(AX + u + r * math.cos(math.pi * i / steps), FRONT - r * math.sin(math.pi * i / steps)) for i in range(steps + 1)]


def arched(width, sill, head, u):
    return kit.opening(width, sill, head - width / 2, head, u=u)


def cross(x, y, z, height):
    w = 0.13 + 0.02 * height
    kit.box(x - w, y - w, z, x + w, y + w, z + height, GOLD)
    zc = z + 0.68 * height
    kit.box(x - 0.3 * height, y - w, zc - w, x + 0.3 * height, y + w, zc + w, GOLD)


def statue(x, y, z, height=2.6):
    kit.box(x - 0.55, y - 0.55, z, x + 0.55, y + 0.55, z + 0.7, WALL)
    kit.statue(x, y, z + 0.7, height, WALL, squash=0.8, segments=8)


# --- the church body, its front and the bell tower, carved

SOUTH = ((X1, FRONT), (X1, REAR))
EAST = ((X1, REAR), (X0, REAR))
LINKS = [((AX - BULGE_U - BULGE_R, FRONT), (X0, FRONT)), ((X1, FRONT), (AX + BULGE_U + BULGE_R, FRONT))]


def body():
    kit.prism(rect(X0, FRONT, X1, REAR), 0.0, EAVES, WALL)
    kit.prism(rect(AX - BAY_HALF, BAY_FRONT, AX + BAY_HALF, FRONT + 0.5), 0.0, ENTABLATURE, WALL)
    for s in (-1, 1):
        kit.prism(half_disc(s * BULGE_U, BULGE_R), 0.0, BULGE_EAVES, WALL)
    x0, y0, x1, y1 = TOWER
    kit.prism(rect(x0, y0, x1, y1 + 0.3), 0.0, TOWER_EAVES, WALL)


def body_cuts():
    a, b = SOUTH
    with kit.side(a, b) as length:
        for k in range(6):
            kit.hole(arched(2.2, 3.6, 10.0, length * (k + 0.5) / 6), 0.8, SHADE, VOID)
    a, b = EAST
    with kit.side(a, b) as length:
        for k in range(4):
            kit.hole(arched(2.2, 3.6, 10.0, length * (k + 0.5) / 4), 0.8, SHADE, VOID)
    for a, b in LINKS:
        with kit.side(a, b) as length:
            kit.hole(arched(1.8, 4.2, 8.6, 1.2 if b[0] == X0 else length - 1.2), 0.6, SHADE, VOID)
    with kit.side((AX + BAY_HALF, BAY_FRONT), (AX - BAY_HALF, BAY_FRONT)) as length:
        kit.hole(arched(3.0, PLATFORM, 6.4, length / 2), 1.0, SHADE, VOID)
        kit.hole(arched(3.0, 8.0, 12.6, length / 2), 0.8, SHADE, VOID)
        kit.hole(kit.trace(kit.Polygon(0.9, 16, x=length / 2, y=13.9)), 0.6, SHADE, VOID)
    for s in (-1, 1):
        u = AX + s * BULGE_U
        with kit.side((u + 1.6, FRONT - BULGE_R), (u - 1.6, FRONT - BULGE_R)):
            kit.hole(arched(1.6, 0.6, 3.6, 1.6), 1.4, SHADE, VOID)
            kit.hole(arched(1.7, 4.8, 8.4, 1.6), 1.4, SHADE, VOID)
    x0, y0, x1, y1 = TOWER
    with kit.side((x1, y0), (x0, y0)) as length:
        kit.hole(kit.opening(1.8, 0.0, 3.4, 3.4, u=length / 2), 0.6, SHADE, VOID)
        kit.hole(arched(1.6, 5.4, 9.4, length / 2), 0.6, SHADE, VOID)


def body_dress():
    outline = rect(X0, FRONT, X1, REAR)
    kit.prism(kit.offset(outline, 0.25), 0.0, PLINTH, SHADE)
    kit.prism(kit.offset(outline, 0.55), EAVES - 0.8, EAVES, WALL)
    kit.prism(kit.offset(outline, 0.1), EAVES, PARAPET, WALL)
    kit.hip(X0, X1, FRONT, REAR, PARAPET, ROOF_RISE, ROOF)
    for a, b in (SOUTH, EAST):
        with kit.side(a, b) as length:
            n = 6 if (a, b) == SOUTH else 4
            for k in range(n + 1):
                u = length * k / n
                kit.relief(u - 0.6, u + 0.6, PLINTH, EAVES - 0.8, 0.3, WALL)
            for k in range(n):
                kit.surround(arched(2.2, 3.6, 10.0, length * (k + 0.5) / n), 0.3, 0.15, WALL)
    for a, b in LINKS:
        with kit.side(a, b) as length:
            kit.surround(arched(1.8, 4.2, 8.6, 1.2 if b[0] == X0 else length - 1.2), 0.3, 0.15, WALL)


def bulge(s):
    u = AX + s * BULGE_U
    with kit.frame(u, FRONT):
        kit.lathe([(BULGE_R + 0.6, BULGE_EAVES - 0.8), (BULGE_R + 0.7, BULGE_EAVES), (BULGE_R + 0.2, BULGE_EAVES)], WALL, segments=24)
        kit.lathe([(BULGE_R + 0.2, BULGE_EAVES), (BULGE_R + 0.2, BULGE_TOP - 0.3), (BULGE_R + 0.5, BULGE_TOP), (0.0, BULGE_TOP)], WALL, segments=24)
        kit.lathe([(BULGE_R + 0.3, 0.0), (BULGE_R + 0.3, PLINTH), (0.0, PLINTH)], SHADE, segments=24)
    with kit.side((u + 1.6, FRONT - BULGE_R), (u - 1.6, FRONT - BULGE_R)):
        kit.surround(arched(1.7, 4.8, 8.4, 1.6), 0.3, 0.25, WALL)
    statue(u + s * 1.0, FRONT - BULGE_R + 0.8, BULGE_TOP)


def frontispiece():
    kit.box(AX - BAY_HALF - 0.4, -26.2, 0.0, AX + BAY_HALF + 0.4, FRONT, PLATFORM, SHADE)
    kit.box(AX - 2.2, -27.2, 0.0, AX + 2.2, -26.2, PLATFORM / 2, SHADE)
    for s in (-1, 1):
        for c in COLUMNS:
            x = AX + s * c
            kit.box(x - 0.95, COLUMN_Y - 0.95, PLATFORM, x + 0.95, COLUMN_Y + 0.95, PEDESTAL, WALL)
            kit.box(x - 1.05, COLUMN_Y - 1.05, PEDESTAL - 0.35, x + 1.05, COLUMN_Y + 1.05, PEDESTAL, WALL)
            kit.column(x, COLUMN_Y, PEDESTAL, CAPITAL - PEDESTAL, COLUMN_R, WALL, segments=12)
        x0, x1 = sorted((AX + s * 2.1, AX + s * 6.5))
        kit.box(x0, COLUMN_Y - 1.0, CAPITAL, x1, BAY_FRONT, ENTABLATURE - 0.5, WALL)
        kit.box(x0 - 0.2, COLUMN_Y - 1.3, ENTABLATURE - 0.5, x1 + 0.2, BAY_FRONT, ENTABLATURE, WALL)
        kit.box(x0 + 0.4, COLUMN_Y - 0.7, ENTABLATURE, x1 - 0.4, BAY_FRONT + 0.6, ENTABLATURE + 0.9, WALL)
        statue(AX + s * 5.5, COLUMN_Y - 0.1, ENTABLATURE + 0.9, 2.8)
    kit.box(AX - 2.2, BAY_FRONT - 0.6, CAPITAL, AX + 2.2, BAY_FRONT, ENTABLATURE - 0.5, WALL)
    kit.box(AX - 2.4, BAY_FRONT - 0.9, ENTABLATURE - 0.5, AX + 2.4, BAY_FRONT, ENTABLATURE, WALL)
    with kit.side((AX + BAY_HALF, BAY_FRONT), (AX - BAY_HALF, BAY_FRONT)) as length:
        m = length / 2
        kit.surround(arched(3.0, PLATFORM, 6.4, m), 0.4, 0.3, WALL)
        kit.surround(arched(3.0, 8.0, 12.6, m), 0.35, 0.25, WALL)
        kit.surround(kit.trace(kit.Polygon(0.9, 16, x=m, y=13.9)), 0.4, 0.3, WALL)
        kit.relief(m - 2.0, m + 2.0, 7.3, 7.6, 1.2, WALL, bottom=True)
        attic(m)


def attic(m):
    z0 = ENTABLATURE
    outer = [(m - ATTIC_HALF, z0), (m + ATTIC_HALF, z0)] + kit.segmental(m - ATTIC_HALF, m + ATTIC_HALF, ATTIC_TOP_Z, ATTIC_RISE)[::-1]
    kit.prism(outer, -2.6, 0.2, WALL, axis="y")
    cornice = kit.segmental(m - ATTIC_HALF - 0.4, m + ATTIC_HALF + 0.4, ATTIC_TOP_Z, ATTIC_RISE + 0.1)
    inner = kit.segmental(m - ATTIC_HALF + 0.1, m + ATTIC_HALF - 0.1, ATTIC_TOP_Z - 0.6, ATTIC_RISE - 0.1)
    kit.prism(cornice + inner[::-1], -2.6, 0.7, WALL, axis="y")
    kit.prism(rect(m - 3.2, z0 + 0.8, m + 3.2, ATTIC_TOP_Z - 0.4), 0.2, 0.35, SHADE, axis="y")
    for s in (-1, 1):
        u = m + s * (ATTIC_HALF + 0.2)
        kit.prism([(u, z0), (u + s * 1.4, z0), (u, z0 + 2.2)][:: s], -2.0, 0.0, WALL, axis="y")
    top = ATTIC_TOP_Z + ATTIC_RISE
    kit.box(m - 0.6, -1.4, top, m + 0.6, -0.2, top + 1.0, WALL)
    kit.cylinder(0.15, top + 1.0, top + 2.4, GOLD, m, -0.8, segments=6)
    rays = []
    for k in range(24):
        t = 2 * math.pi * k / 24
        r = 1.6 if k % 2 == 0 else 0.7
        rays.append((m + r * math.sin(t), top + 3.6 + r * math.cos(t)))
    kit.prism(rays, -0.95, -0.65, GOLD, axis="y")
    for s in (-1, 1):
        statue(m + s * 3.6, -1.6, ATTIC_TOP_Z + 0.9, 2.4)


def tower_cuts_dress():
    x0, y0, x1, y1 = TOWER
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    kit.prism(kit.offset(rect(x0, y0, x1, y1), 0.3), 0.0, PLINTH, SHADE)
    kit.prism(kit.offset(rect(x0, y0, x1, y1), 0.5), TOWER_EAVES - 0.7, TOWER_EAVES, WALL)
    with kit.side((x1, y0), (x0, y0)) as length:
        for u in (0.0, length):
            kit.relief(u - 0.7, u + 0.7, PLINTH, TOWER_EAVES - 0.7, 0.35, WALL)
        kit.surround(arched(1.6, 5.4, 9.4, length / 2), 0.3, 0.2, WALL)
        kit.relief(length / 2 - 1.4, length / 2 + 1.4, 5.0, 5.3, 0.8, WALL, bottom=True)
    plan = rect(x0 + 0.1, y0 + 0.1, x1 - 0.1, y1 - 0.1)
    kit.prism(plan, TOWER_EAVES, TOWER_EAVES + 0.3, WALL)
    kit.prism(kit.offset(plan, -0.35), TOWER_EAVES + 0.3, TOWER_RAIL - 0.25, SHADE)
    kit.prism(kit.offset(plan, 0.1), TOWER_RAIL - 0.25, TOWER_RAIL, WALL)
    for x, y in plan:
        kit.box(x - 0.45, y - 0.45, TOWER_EAVES, x + 0.45, y + 0.45, TOWER_RAIL + 0.2, WALL)
        kit.lathe([(0.3, TOWER_RAIL + 0.2), (0.45, TOWER_RAIL + 0.6), (0.35, TOWER_RAIL + 1.1), (0.0, TOWER_RAIL + 1.5)], WALL, x, y, segments=8)
    return cx, cy


def upper(cx, cy):
    h = UPPER_HALF
    c = 0.9
    octagon = [(cx - h + c, cy - h), (cx + h - c, cy - h), (cx + h, cy - h + c), (cx + h, cy + h - c), (cx + h - c, cy + h), (cx - h + c, cy + h), (cx - h, cy + h - c), (cx - h, cy - h + c)]
    kit.prism(octagon, TOWER_EAVES, UPPER_TOP, WALL)
    return octagon


def upper_cuts(cx, cy):
    h = UPPER_HALF
    for a, b in (((cx + h, cy - h), (cx - h, cy - h)), ((cx - h, cy - h), (cx - h, cy + h)), ((cx - h, cy + h), (cx + h, cy + h)), ((cx + h, cy + h), (cx + h, cy - h))):
        with kit.side(a, b) as length:
            kit.hole(arched(2.2, 18.0, 22.8, length / 2), 0.9, SHADE, VOID)
            kit.hole(kit.trace(kit.Polygon(0.7, 16, x=length / 2, y=16.0)), 0.5, SHADE, VOID)


def tower():
    x0, y0, x1, y1 = TOWER
    cx, cy = tower_cuts_dress()
    kit.carve(lambda: upper(cx, cy), lambda: upper_cuts(cx, cy))
    h = UPPER_HALF
    for a, b in (((cx + h, cy - h), (cx - h, cy - h)), ((cx - h, cy - h), (cx - h, cy + h)), ((cx - h, cy + h), (cx + h, cy + h)), ((cx + h, cy + h), (cx + h, cy - h))):
        with kit.side(a, b) as length:
            kit.surround(arched(2.2, 18.0, 22.8, length / 2), 0.3, 0.2, WALL)
            kit.surround(kit.trace(kit.Polygon(0.7, 16, x=length / 2, y=16.0)), 0.25, 0.2, WALL)
            for u in (0.25, length - 0.25):
                kit.relief(u - 0.25, u + 0.25, TOWER_RAIL, UPPER_TOP - 0.6, 0.25, WALL)
    kit.prism(kit.offset(rect(cx - h, cy - h, cx + h, cy + h), 0.4), UPPER_TOP - 0.6, UPPER_TOP, WALL)
    kit.lathe([(h + 0.2, UPPER_TOP), (h + 0.2, CUPOLA[0][1]), (0.0, CUPOLA[0][1])], WALL, cx, cy, segments=8)
    kit.lathe(CUPOLA + [(0.0, CUPOLA[-1][1])], GREEN, cx, cy, segments=32)
    kit.lathe(TOWER_LANTERN, GREEN, cx, cy, segments=16)
    cross(cx, cy, TOWER_LANTERN[-1][1] - 0.1, 2.4)


# The choir's gable over the east end: a pediment with its carved tympanum and an urn (x01, x03).
def choir_gable():
    kit.pediment(AX - CHOIR_HALF, AX + CHOIR_HALF, CHOIR_FROM, REAR + 0.3, PARAPET, CHOIR_RISE, WALL, ROOF, SHADE)
    z = PARAPET + CHOIR_RISE
    kit.lathe([(0.45, z - 0.2), (0.4, z + 0.3), (0.6, z + 0.8), (0.45, z + 1.3), (0.2, z + 1.5), (0.3, z + 1.8), (0.0, z + 2.1)], WALL, AX, REAR - 0.2, segments=12)


# --- the drum, the dome and the lantern

def drum_path(v=0.0):
    return kit.Ellipse(DA + v, DB + v, x=AX, y=DY)


def ring(a, b, z0, z1, colour, steps=64):
    pts = [(AX + a * math.sin(2 * math.pi * k / steps), DY + b * math.cos(2 * math.pi * k / steps)) for k in range(steps)]
    kit.prism(pts, z0, z1, colour, smooth=True)


def drum():
    ring(DA - 0.4, DB - 0.4, PARAPET, DRUM_ORDER, WALL)
    ring(DA + 0.3, DB + 0.3, DRUM_ORDER - 0.6, DRUM_ORDER, WALL)
    path = drum_path()
    kit.openings(path, BAYS, DRUM_ORDER, DRUM_ENT, 1.9, 19.6, 26.0, WALL, VOID, depth=0.6, back=0.5, arch=True)
    bay = path.length / BAYS
    for k in range(BAYS):
        for d in (-0.75, 0.75):
            x, y = path.point((k * bay + d) % path.length, 0.5)
            kit.column(x, y, DRUM_ORDER, DRUM_ENT - DRUM_ORDER, 0.38, WALL, segments=8)
    ring(DA + 0.4, DB + 0.4, DRUM_ENT, DRUM_TOP - 0.5, WALL)
    ring(DA + 1.0, DB + 1.0, DRUM_TOP - 0.5, DRUM_TOP, WALL)
    ring(DA + 0.1, DB + 0.1, DRUM_TOP, ATTIC_TOP, WALL)
    for k in range(BAYS):
        x, y = path.point(k * bay, 0.5)
        statue(x, y, DRUM_TOP, 2.4)


def dome_profile(steps=18):
    r0, rise = DA + 0.1, DOME_TOP - DOME_BASE
    return [(r0 * math.cos(math.pi / 2 * i / steps) ** 0.9, DOME_BASE + rise * math.sin(math.pi / 2 * i / steps)) for i in range(steps + 1)]


def dome_ribs(profile, count, width, height, squash):
    for k in range(count):
        px, py = drum_path().point(k * drum_path().length / count)
        t = math.atan2((py - DY) / DB, (px - AX) / DA)
        c, s = math.cos(t), math.sin(t)
        rows = []
        for i, (r, z) in enumerate(profile):
            a, b = profile[max(0, i - 1)], profile[min(len(profile) - 1, i + 1)]
            tr, tz = b[0] - a[0], b[1] - a[1]
            n = math.hypot(tr, tz)
            nr, nz = tz / n, -tr / n
            centre = (AX + r * c, DY + squash * r * s, z)
            out = (nr * c, nr * s * squash, nz)
            side = (-s * squash, c, 0.0)
            ln = math.hypot(side[0], side[1])
            side = (side[0] / ln, side[1] / ln, 0.0)
            rows.append([tuple(centre[j] + out[j] * h + side[j] * w for j in range(3)) for h, w in ((-0.1, -width / 2), (height, -width / 2), (height, width / 2), (-0.1, width / 2))])
        for lo, hi in zip(rows, rows[1:]):
            sv = [lo[2][j] - lo[1][j] for j in range(3)]
            mid = [(lo[1][j] + lo[2][j]) / 2 - (lo[0][j] + lo[3][j]) / 2 for j in range(3)]
            kit.face([lo[0], lo[1], hi[1], hi[0]], [-v for v in sv], ROOF)
            kit.face([lo[1], lo[2], hi[2], hi[1]], mid, ROOF)
            kit.face([lo[2], lo[3], hi[3], hi[2]], sv, ROOF)
        kit.face(rows[0], [rows[0][1][j] - rows[1][1][j] for j in range(3)], ROOF)
        kit.face(rows[-1], [rows[-1][1][j] - rows[-2][1][j] for j in range(3)], ROOF)


def dormer(t, z, size):
    profile = dome_profile()
    r = next(r0 + (r1 - r0) * (z - z0) / (z1 - z0) for (r0, z0), (r1, z1) in zip(profile, profile[1:]) if z0 <= z <= z1)
    squash = DB / DA
    x, y = AX + r * math.cos(t), DY + squash * r * math.sin(t)
    bearing = math.degrees(math.atan2(math.cos(t) / DA, math.sin(t) / DB))
    with kit.frame(x, y, turn=bearing):
        kit.box(-size, -1.6, z - size * 0.9, size, 0.5, z + size, DOME)
        kit.lathe([(size * 1.15, z + size), (size * 0.6, z + size * 1.5), (0.0, z + size * 1.6)], DOME, 0.0, -0.5, segments=12, squash=1.4)
        kit.prism(kit.trace(kit.Polygon(size * 0.6, 16, y=z + 0.05)), 0.4, 0.62, VOID, axis="y")
        kit.surround(kit.trace(kit.Polygon(size * 0.6, 16, y=z + 0.05)), 0.2, 0.75, ROOF, back=0.45)


def dome():
    profile = dome_profile()
    top = [p for p in profile if p[0] > LANTERN_R + 0.2]
    kit.lathe(top + [(LANTERN_R - 0.1, top[-1][1] + 0.1), (0.0, top[-1][1] + 0.1)], DOME, AX, DY, segments=72, squash=DB / DA)
    dome_ribs([p for p in profile if p[0] > LANTERN_R + 0.4], BAYS, 0.26, 0.1, DB / DA)
    for t in (math.pi / 2, -math.pi / 2, 0.0, math.pi):
        dormer(t, 39.6, 0.75)


def lantern():
    z = DOME_TOP - 0.4
    kit.lathe([(LANTERN_R + 0.3, z), (LANTERN_R + 0.3, z + 0.5), (0.0, z + 0.5)], GREEN, AX, DY, segments=24)
    kit.openings(kit.Arc(LANTERN_R, x=AX, y=DY), 8, z + 0.5, LANTERN_TOP - 0.6, 0.8, z + 1.0, LANTERN_TOP - 1.0, GREEN, VOID, depth=0.3, back=0.6, arch=True)
    kit.lathe([(LANTERN_R + 0.35, LANTERN_TOP - 0.6), (LANTERN_R + 0.35, LANTERN_TOP), (LANTERN_R - 0.1, LANTERN_TOP + 0.5), (1.2, LANTERN_TOP + 1.3), (0.5, LANTERN_TOP + 1.9), (0.35, LANTERN_TOP + 2.3), (0.55, LANTERN_TOP + 2.6), (0.0, LANTERN_TOP + 3.0)], GREEN, AX, DY, segments=24)
    cross(AX, DY, LANTERN_TOP + 2.9, 2.6)


kit.carve(body, body_cuts)
body_dress()
choir_gable()
for side in (-1, 1):
    bulge(side)
frontispiece()
tower()
drum()
dome()
lantern()

kit.finish("dominican_church")
