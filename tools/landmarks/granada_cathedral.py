import math

import kit

STONE, SHADE, VOID, GLASS, TILE, GLAZE = "ochre", "ochre_shade", "void", "glass", "brick_red", "bronze"

NAVE_S, NAVE_N = -11.4, 5.8
AISLE_S, AISLE_N = -33.1, 27.2
CHAPEL_N, CHAPEL_S = 35.4, -37.0
TR_FRONT, TR_BACK, TR_N = 0.95, -15.2, 35.2
TR2_FRONT, TR2_BACK, TR2_S, TR2_N = 34.8, 21.8, -22.0, 17.2
BACK_END, BODY_FRONT = -20.0, 55.4
BAY_LINES = [TR_FRONT, 11.35, TR2_BACK, TR2_FRONT, 45.1, BODY_FRONT]
NAVE_TOP, NAVE_RISE, AISLE_TOP, AISLE_RIDGE, CHAPEL_TOP = 36.0, 4.5, 27.5, 31.2, 17.0

FX, FY, FRONT_BACK = -2.6, 62.4, 55.3
PIER, MID_BAY, SIDE_BAY = 4.4, 10.0, 5.7
ENTABLATURE, SIDE_TOP, CENTRE_TOP = 17.0, 30.0, 32.0
SILL = ENTABLATURE + 2.4
RECESS = 2.0

TX, TY = 35.25, 53.25
STAGES = [(9.25, 0.0, 22.0), (8.75, 21.9, 37.0), (8.3, 36.9, 51.5), (8.0, 51.4, 55.0)]

CX, CY = -2.5, -27.0
DRUM_R, DRUM_TOP = 11.4, 44.5
AMB_R, AMB_TOP = 28.8, 27.6
TURRET = (7.9, -17.5)

HEAD = [
    (35.3, -15.3), (35.7, -16.8), (35.9, -18.8), (36.0, -21.8), (36.0, -23.3), (35.8, -25.3), (35.3, -28.2),
    (34.7, -31.2), (34.3, -33.1), (33.1, -37.0), (31.4, -41.7), (30.2, -44.4), (28.7, -47.0), (26.6, -49.8),
    (24.3, -52.5), (21.8, -54.9), (19.5, -56.8), (17.0, -58.5), (13.9, -60.2), (11.2, -61.4), (8.3, -62.4),
    (4.9, -63.2), (1.5, -63.7), (-2.0, -63.8), (-5.6, -63.7), (-9.0, -63.3), (-12.0, -62.6), (-14.8, -61.7),
    (-18.5, -60.1), (-21.6, -58.4), (-24.1, -56.8), (-26.5, -55.0), (-29.1, -52.5), (-31.7, -49.5),
    (-33.5, -47.1), (-35.3, -44.1), (-36.9, -36.5), (-35.4, -34.4), (-35.6, -27.1), (-33.8, -27.2),
    (-33.0, -26.1), (-33.1, -15.2),
]
AMB_BUTTRESSES = [89.6, 97.3, 118.7, 132.7, 154.7, 170.0, 192.0, 206.0, 228.0, 242.0]
DRUM_BUTTRESSES = [90.0, 126.0, 162.0, 198.0, 234.0, 270.0, 306.0]

RC_W, RC_E, RC_BACK, RC_FRONT, RC_TOP = -51.8, -37.0, -37.2, 12.7, 21.5
RC_SIDE, RC_SIDE_BACK, RC_LOW = -59.2, -13.6, 13.5
SACRISTY = (-71.4, -37.6, -51.7, -13.5)
LONJA = (-73.4, 6.1, -56.0, 14.7)
LONJA_TOP = 11.0
SAGRARIO = [(-73.6, 20.8), (-74.3, 54.9), (-72.4, 57.0), (-67.3, 56.9), (-37.4, 56.1), (-37.4, 43.4), (-37.0, 20.9)]
SAG_TOP, SG = 20.5, (-54.85, 38.45)


def around(r, bearing, x=CX, y=CY):
    t = math.radians(bearing)
    return x + r * math.sin(t), y + r * math.cos(t)


def hole(x, y, turn, w, sill, spring, crown, depth=0.9, back=GLASS, reveal=SHADE, steps=3):
    with kit.frame(x, y, turn=turn):
        kit.hole(kit.opening(w, sill, spring, crown, steps=steps), depth, reveal, back)


def disc(x, y, turn, z, r, depth=0.6, back=GLASS, reveal=SHADE):
    with kit.frame(x, y, turn=turn):
        kit.hole(kit.trace(kit.Polygon(r, 16, y=z)), depth, reveal, back)


# Openings on the wall face from a to b (outside on the left): (u, width, sill, spring, crown, depth, back).
def face_holes(a, b, items, reveal=SHADE):
    with kit.side(a, b):
        for u, w, sill, spring, crown, depth, back in items:
            kit.hole(kit.opening(w, sill, spring, crown, u=u, steps=3), depth, reveal, back)


# Where a ray from the drum's centre at `bearing` leaves the chapel ring's outline.
def ring_edge(bearing):
    dx, dy = math.sin(math.radians(bearing)), math.cos(math.radians(bearing))
    best = 0.0
    for (px, py), (qx, qy) in zip(HEAD, HEAD[1:] + HEAD[:1]):
        ex, ey = qx - px, qy - py
        det = ex * dy - ey * dx
        if abs(det) < 1e-9:
            continue
        t = (ex * (py - CY) - ey * (px - CX)) / det
        s = (dx * (py - CY) - dy * (px - CX)) / det
        if t > 0 and 0.0 <= s <= 1.0:
            best = max(best, t)
    return best


def ambulatory_plan():
    arc = [around(AMB_R, 90.0 + 180.0 * k / 30) for k in range(31)]
    return [(26.3, -15.1)] + arc + [(-31.3, -15.1)]


def facade_outline():
    x0, x1 = FX - 19.5, FX + 19.5
    arch = kit.segmental(FX - 6.6, FX + 6.6, CENTRE_TOP, 4.0, steps=10)[1:-1][::-1]
    return (
        [(x0, 0.0), (x1, 0.0), (x1, SIDE_TOP), (FX + 9.4, SIDE_TOP), (FX + 9.4, CENTRE_TOP), (FX + 6.6, CENTRE_TOP)]
        + arch
        + [(FX - 6.6, CENTRE_TOP), (FX - 9.4, CENTRE_TOP), (FX - 9.4, SIDE_TOP), (x0, SIDE_TOP)]
    )


PIERS = [FX - 17.3, FX - 7.2, FX + 7.2, FX + 17.3]
SIDE_BAYS = [FX - 12.25, FX + 12.25]


def church():
    kit.box(NAVE_S, BACK_END, 0.0, NAVE_N, BODY_FRONT + 0.1, NAVE_TOP, STONE)
    kit.box(AISLE_S, TR_BACK, 0.0, TR_N, TR_FRONT, NAVE_TOP, STONE)
    kit.box(TR2_S, TR2_BACK, 0.0, TR2_N, TR2_FRONT, NAVE_TOP, STONE)
    kit.box(AISLE_S, TR_FRONT - 0.1, 0.0, NAVE_S + 0.1, BODY_FRONT + 0.1, AISLE_TOP, STONE)
    kit.box(NAVE_N - 0.1, TR_FRONT - 0.1, 0.0, AISLE_N, BODY_FRONT + 0.1, AISLE_TOP, STONE)
    kit.box(AISLE_N - 0.1, TR_FRONT - 0.1, 0.0, CHAPEL_N, 44.1, CHAPEL_TOP, STONE, top=TILE)
    kit.box(CHAPEL_S, TR_BACK, 0.0, AISLE_S + 0.1, 43.5, CHAPEL_TOP, STONE, top=TILE)
    kit.box(-37.4, 43.4, 0.0, AISLE_S + 0.1, 62.6, 26.5, STONE)
    kit.box(AISLE_S, BODY_FRONT, 0.0, FX - 19.4, 62.3, 23.0, STONE)
    kit.box(FX + 19.4, BODY_FRONT, 0.0, 26.1, 62.3, 23.0, STONE)
    for y0, y1 in ((-15.4, -13.1), (-1.3, 0.4)):
        kit.box(TR_N - 0.1, y0, 0.0, 37.1, y1, 33.0, STONE)
    kit.prism(HEAD, 0.0, CHAPEL_TOP, STONE, cap=TILE)
    kit.prism(ambulatory_plan(), 0.0, 18.0, STONE)
    kit.prism(facade_outline(), FRONT_BACK, FY, STONE, axis="y")


def church_cuts():
    mids = [(a + b) / 2 for a, b in zip(BAY_LINES, BAY_LINES[1:])]
    for y in mids:
        if not TR2_BACK < y < TR2_FRONT:
            hole(NAVE_N, y, 90.0, 3.4, 31.7, 33.6, 35.3)
            hole(NAVE_S, y, 270.0, 3.4, 31.7, 33.6, 35.3)
        hole(AISLE_S, y, 270.0, 3.6, 18.8, 23.6, 25.4)
        if y < 44.0:
            hole(AISLE_N, y, 90.0, 3.6, 18.8, 23.6, 25.4)
    for y in (6.1, 16.6, 28.3, 39.4):
        hole(CHAPEL_N, y, 90.0, 2.4, 6.5, 11.0, 12.2, depth=0.8)
    for x in (-27.2, -16.7, 11.5, 21.5):
        hole(x, TR_FRONT, 0.0, 3.2, 31.7, 33.7, 35.3)
    for x in (-27.0, -19.5, 16.5, 26.5):
        hole(x, TR_BACK, 180.0, 3.2, 31.7, 33.7, 35.3)
    hole(31.3, TR_FRONT, 0.0, 2.8, 21.0, 24.5, 25.9)
    for x in (-16.7, 11.5):
        hole(x, TR2_FRONT, 0.0, 3.2, 31.7, 33.7, 35.3)
        hole(x, TR2_BACK, 180.0, 3.2, 31.7, 33.7, 35.3)
    disc(TR2_N, 28.3, 90.0, 33.4, 1.8)
    disc(TR2_S, 28.3, 270.0, 33.4, 1.8)
    disc(AISLE_S, -7.1, 270.0, 31.0, 2.4)
    y = (TR_BACK + TR_FRONT) / 2
    hole(TR_N, y, 90.0, 9.4, 0.0, 15.0, 19.7, depth=1.0, back=SHADE)
    hole(TR_N, y, 90.0, 5.6, 0.0, 10.5, 13.3, depth=2.6, back=VOID)
    disc(TR_N, y, 90.0, 26.5, 2.6)
    for x in (FX + 21.6, FX - 25.0):
        hole(x, 62.3, 0.0, 3.0, 0.0, 6.0, 7.5, depth=1.3, back=VOID)
        disc(x, 62.3, 0.0, 12.5, 1.5)
    for b in (105.0, 141.0, 180.0, 216.0, 252.0):
        disc(*around(ring_edge(b), b), b, 8.0, 1.5, depth=0.9)
    front_cuts()


def front_cuts():
    hole(FX, FY, 0.0, MID_BAY, 0.0, ENTABLATURE, ENTABLATURE, depth=RECESS, back=SHADE)
    hole(FX, FY, 0.0, MID_BAY, SILL, 29.0, 34.0, depth=4.6, back=SHADE, steps=6)
    hole(FX, FY - RECESS, 0.0, 4.6, 0.0, 8.0, 10.3, depth=1.6, back=VOID)
    disc(FX, FY - RECESS, 0.0, 13.8, 2.0, depth=0.3, back=STONE)
    disc(FX, FY - 4.6, 0.0, 24.8, 2.0, depth=0.5)
    for x in SIDE_BAYS:
        hole(x, FY, 0.0, SIDE_BAY, 0.0, ENTABLATURE, ENTABLATURE, depth=RECESS, back=SHADE)
        hole(x, FY, 0.0, SIDE_BAY, SILL, 24.4, 27.25, depth=3.8, back=SHADE, steps=5)
        hole(x, FY - RECESS, 0.0, 3.2, 0.0, 6.2, 7.8, depth=1.4, back=VOID)
        disc(x, FY - RECESS, 0.0, 12.2, 1.25)
        disc(x, FY - 3.8, 0.0, 22.6, 1.2, depth=0.5)
    for i, x in enumerate(PIERS):
        hole(x, FY, 0.0, 1.8, 2.0, ENTABLATURE - 1.5, ENTABLATURE - 1.5, depth=0.35, back=SHADE)
        top = SIDE_TOP - 2.0 if i in (0, 3) else CENTRE_TOP - 1.5
        hole(x, FY, 0.0, 1.8, SILL + 1.0, top, top, depth=0.35, back=SHADE)


def tower():
    for half, z0, z1 in STAGES:
        kit.box(TX - half, TY - half, z0, TX + half, TY + half, z1, STONE)


def tower_face(t, half):
    r = math.radians(t)
    return TX + half * math.sin(r), TY + half * math.cos(r)


def tower_cuts():
    for t in (0.0, 90.0, 180.0, 270.0):
        r = math.radians(t)
        along = (math.cos(r), -math.sin(r))
        if t in (0.0, 90.0):
            hole(*tower_face(t, 9.25), t, 7.0, 3.5, 13.5, 17.0, depth=0.8, back=SHADE)
            hole(*tower_face(t, 8.45), t, 2.2, 6.0, 10.5, 11.6, depth=1.0, back=VOID)
        hole(*tower_face(t, 8.75), t, 5.6, 24.5, 31.0, 33.8, depth=0.9, back=SHADE)
        hole(*tower_face(t, 7.85), t, 2.4, 25.5, 29.5, 30.7, depth=1.2, back=VOID)
        hole(*tower_face(t, 8.3), t, 9.4, 38.6, 45.3, 50.0, depth=0.8, back=SHADE, steps=5)
        fx, fy = tower_face(t, 7.5)
        for du in (-2.9, 0.0, 2.9):
            hole(fx + du * along[0], fy + du * along[1], t, 2.0, 39.5, 43.6, 44.6, depth=2.5, back=VOID)
        disc(fx, fy, t, 47.4, 1.0, depth=1.5, back=VOID)


def royal():
    kit.box(RC_W, RC_BACK, 0.0, RC_E, RC_FRONT, RC_TOP, STONE)
    kit.box(RC_SIDE, RC_SIDE_BACK, 0.0, RC_W + 0.1, RC_FRONT, RC_LOW, STONE, top=TILE)
    x0, y0, x1, y1 = SACRISTY
    kit.box(x0, y0, 0.0, x1, y1, RC_LOW, STONE, top=TILE)
    kit.box(RC_E - 0.1, -36.5, 0.0, -33.0, TR_BACK, CHAPEL_TOP, STONE, top=TILE)
    x0, y0, x1, y1 = LONJA
    kit.box(x0, y0, 0.0, x1, y1, LONJA_TOP, STONE)
    kit.box(-73.6, y1 - 0.1, 0.0, CHAPEL_S + 0.1, 20.9, 8.0, STONE, top=TILE)
    kit.prism(SAGRARIO, 0.0, SAG_TOP, STONE)


def royal_cuts():
    bays = [RC_BACK + (RC_FRONT - RC_BACK) * (k + 0.5) / 6 for k in range(6)]
    face_holes((RC_W, RC_BACK), (RC_W, RC_FRONT), [(y - RC_BACK, 2.4, 15.0, 18.4, 20.2, 0.8, GLASS) for y in bays])
    face_holes((RC_E, RC_FRONT), (RC_E, RC_BACK), [(RC_FRONT - y, 2.4, 17.6, 19.0, 20.4, 0.8, GLASS) for y in bays])
    face_holes((RC_W, RC_FRONT), (RC_E, RC_FRONT), [(7.4, 3.4, 12.5, 17.0, 19.8, 0.9, GLASS)])
    face_holes((RC_E, RC_BACK), (RC_W, RC_BACK), [(7.4, 3.4, 14.5, 17.0, 19.8, 0.9, GLASS)])
    side = [(u, 1.8, 5.5, 9.0, 10.4, 0.7, GLASS) for u in (2.5, 21.0, 24.0)]
    side += [(8.6, 7.0, 0.0, 11.0, 11.0, 0.5, SHADE), (8.6, 4.2, 0.0, 7.0, 9.1, 1.8, VOID)]
    face_holes((RC_SIDE, RC_SIDE_BACK), (RC_SIDE, RC_FRONT), side)
    x0, y0, x1, y1 = SACRISTY
    face_holes((x0, y0), (x0, y1), [(u, 1.6, 6.0, 9.0, 9.0, 0.6, GLASS) for u in (4.0, 10.0, 16.0, 21.0)])
    x0, y0, x1, y1 = LONJA
    arcade = [(u, 4.0, 0.0, 4.0, 6.0, 2.0, VOID) for u in (2.9, 8.7, 14.5)]
    arcade += [(u, 2.0, 7.2, 9.0, 10.0, 1.2, VOID) for u in (2.9, 8.7, 14.5)]
    face_holes((x1, y0), (x0, y0), arcade)
    face_holes((x0, y0), (x0, y1), [(4.3, 3.0, 0.0, 3.6, 5.1, 1.5, VOID), (4.3, 1.6, 7.2, 9.0, 9.8, 0.8, GLASS)])
    front = [(12.4, 3.6, 0.0, 7.0, 8.8, 1.6, VOID), (12.4, 6.0, 0.0, 11.0, 11.0, 0.5, SHADE)]
    front += [(u, 2.0, 12.0, 15.8, 16.8, 0.8, GLASS) for u in (3.6, 21.2, 26.6)]
    front += [(u, 2.0, 4.0, 8.0, 9.0, 0.8, GLASS) for u in (3.6, 21.2, 26.6)]
    face_holes(SAGRARIO[3], SAGRARIO[4], front)
    side = [(17.7, 3.6, 0.0, 7.0, 8.8, 1.6, VOID), (17.7, 6.0, 0.0, 11.0, 11.0, 0.5, SHADE)]
    side += [(u, 2.0, 12.0, 15.8, 16.8, 0.8, GLASS) for u in (6.0, 11.0, 24.4, 29.4)]
    side += [(u, 2.0, 4.0, 8.0, 9.0, 0.8, GLASS) for u in (6.0, 29.4)]
    face_holes(SAGRARIO[0], SAGRARIO[1], side)


def roofs():
    kit.gable(NAVE_S, NAVE_N, BACK_END, BODY_FRONT - 8.65, NAVE_TOP, NAVE_RISE, STONE, TILE)
    kit.hip(NAVE_S, NAVE_N, BODY_FRONT - 17.15, BODY_FRONT + 0.1, NAVE_TOP, NAVE_RISE, TILE)
    kit.hip(AISLE_S, TR_N, TR_BACK, TR_FRONT, NAVE_TOP, NAVE_RISE, TILE)
    kit.hip(TR2_S, TR2_N, TR2_BACK, TR2_FRONT, NAVE_TOP, 3.6, TILE)
    edges = [STONE, STONE, TILE, STONE]
    kit.prism([(NAVE_N, AISLE_TOP), (AISLE_N + 0.4, AISLE_TOP), (AISLE_N + 0.4, AISLE_TOP + 0.2), (NAVE_N, AISLE_RIDGE)], TR_FRONT, BODY_FRONT + 0.1, STONE, axis="y", edges=edges)
    kit.prism([(AISLE_S - 0.4, AISLE_TOP + 0.2), (AISLE_S - 0.4, AISLE_TOP), (NAVE_S, AISLE_TOP), (NAVE_S, AISLE_RIDGE)], TR_FRONT, BODY_FRONT + 0.1, STONE, axis="y", edges=[STONE, STONE, STONE, TILE])
    kit.wall(kit.Loop(HEAD), CHAPEL_TOP, CHAPEL_TOP + 0.9, 0.4, STONE)
    kit.wall(kit.Line((CHAPEL_N, 44.0), (CHAPEL_N, TR_FRONT)), CHAPEL_TOP, CHAPEL_TOP + 0.9, 0.4, STONE)
    kit.wall(kit.Line((FX + 19.4, 62.3), (26.1, 62.3)), 23.0, 23.9, 0.4, STONE)
    kit.wall(kit.Line((AISLE_S, 62.3), (FX - 19.4, 62.3)), 23.0, 23.9, 0.4, STONE)


def facade():
    x0, x1 = FX - 19.5, FX + 19.5
    kit.box(x0 - 0.3, FY - 0.1, ENTABLATURE, x1 + 0.3, FY + 0.5, SILL, STONE)
    for i, x in enumerate(PIERS):
        kit.box(x - 2.5, FY - 0.1, ENTABLATURE, x + 2.5, FY + 1.0, SILL, STONE)
        top = SIDE_TOP if i in (0, 3) else CENTRE_TOP
        kit.box(x - 1.5, FY - 2.6, top, x + 1.5, FY - 0.2, top + 1.5, STONE)
        kit.pinnacle(x, FY - 1.4, top + 1.5, top + 2.3, top + 5.0, 1.5, STONE, spikes=False)
    for a, b in ((x0 - 0.2, FX - 5.0), (FX + 5.0, x1 + 0.2)):
        kit.box(a, FY - 0.2, SIDE_TOP - 0.7, b, FY + 0.5, SIDE_TOP, STONE)
    with kit.frame(FX, FY):
        kit.surround(kit.opening(MID_BAY, SILL, 29.0, 34.0, steps=6), 0.7, 0.35, STONE)
    for x in SIDE_BAYS:
        with kit.frame(x, FY):
            kit.surround(kit.opening(SIDE_BAY, SILL, 24.4, 27.25, steps=5), 0.5, 0.3, STONE)
    kit.box(FX - 0.9, FY - 2.4, CENTRE_TOP + 3.8, FX + 0.9, FY - 0.6, CENTRE_TOP + 4.8, STONE)
    kit.needle(FX, FY - 1.5, CENTRE_TOP + 4.8, CENTRE_TOP + 6.8, 0.6, STONE, sides=6)


def tower_dress():
    for (half, z0, z1), lip in zip(STAGES[:3], (0.45, 0.45, 0.5)):
        h = half + lip
        kit.box(TX - h, TY - h, z1 - 1.1, TX + h, TY + h, z1, STONE)
        for t in (0.0, 90.0, 180.0, 270.0):
            r = math.radians(t)
            for s in (-1, 1):
                u = s * (half - 1.0)
                x = TX + half * math.sin(r) + u * math.cos(r)
                y = TY + half * math.cos(r) - u * math.sin(r)
                with kit.frame(x, y, turn=t):
                    kit.box(-0.6, -0.2, z0 + 0.6, 0.6, 0.35, z1 - 1.1, STONE)
    kit.wall(kit.Loop([(TX - 8.0, TY - 8.0), (TX + 8.0, TY - 8.0), (TX + 8.0, TY + 8.0), (TX - 8.0, TY + 8.0)]), 55.0, 55.9, 0.4, STONE)
    kit.prism(kit.trace(kit.Polygon(5.6, 8, start=22.5, x=TX, y=TY)), 54.9, 57.0, STONE)
    kit.wall(kit.Polygon(5.6, 8, start=22.5, x=TX, y=TY), 57.0, 57.6, 0.3, STONE)


def buttresses():
    for y in BAY_LINES[:-1]:
        if y < 44.0:
            kit.box(AISLE_N - 0.6, y - 1.0, CHAPEL_TOP, AISLE_N + 2.0, y + 1.0, 29.5, STONE)
            kit.pinnacle(AISLE_N + 0.7, y, 29.5, 30.6, 33.6, 1.5, STONE, spikes=False)
        kit.box(AISLE_S - 2.0, y - 1.0, CHAPEL_TOP, AISLE_S + 0.6, y + 1.0, 29.5, STONE)
        kit.pinnacle(AISLE_S - 0.7, y, 29.5, 30.6, 33.6, 1.5, STONE, spikes=False)
    for y in BAY_LINES[1:]:
        for x, s in ((NAVE_N, 1), (NAVE_S, -1)):
            if y not in (TR2_BACK, TR2_FRONT):
                lo, hi = sorted((x - s * 0.2, x + s * 1.3))
                kit.box(lo, y - 0.8, AISLE_RIDGE - 1.0, hi, y + 0.8, NAVE_TOP, STONE)
            kit.pinnacle(x + s * 0.4, y - (0.5 if y == BODY_FRONT else 0.0), NAVE_TOP, NAVE_TOP + 1.2, NAVE_TOP + 4.0, 1.3, STONE, spikes=False)
    for x in (AISLE_S + 0.6, TR_N - 0.6):
        for y in (TR_BACK + 0.6, TR_FRONT - 0.6):
            kit.pinnacle(x, y, NAVE_TOP, NAVE_TOP + 1.2, NAVE_TOP + 4.2, 1.4, STONE, spikes=False)
    for y in ((-15.4 - 13.1) / 2, (-1.3 + 0.4) / 2):
        kit.pinnacle(36.1, y, 33.0, 34.2, 37.0, 1.6, STONE, spikes=False)
    for b in AMB_BUTTRESSES:
        with kit.frame(CX, CY, turn=b):
            kit.box(-1.1, AMB_R - 0.6, 0.0, 1.1, AMB_R + 2.6, AMB_TOP - 0.6, STONE)
            kit.pinnacle(0.0, AMB_R + 1.0, AMB_TOP - 0.6, AMB_TOP + 0.6, AMB_TOP + 3.6, 1.5, STONE, spikes=False)


def head():
    with kit.frame(CX, CY):
        kit.openings(kit.Arc(AMB_R, 90.0, 270.0), 18, 18.0, AMB_TOP, 2.4, 19.6, 25.0, STONE, GLASS, depth=0.8, back=1.2, arch=True)
    kit.box(24.3, CY, 18.0, 26.3, -15.1, AMB_TOP, STONE)
    kit.box(-31.3, CY, 18.0, -29.3, -15.1, AMB_TOP, STONE)
    kit.lathe([(AMB_R + 0.6, 27.3), (20.0, 29.7), (DRUM_R, 32.2)], TILE, CX, CY, segments=48)
    kit.lathe([(DRUM_R, 17.0), (DRUM_R, 33.0)], STONE, CX, CY, segments=40)
    with kit.frame(CX, CY):
        kit.openings(kit.Arc(DRUM_R, start=54.0), 10, 33.0, 37.0, 2.6, 33.4, 36.6, STONE, GLASS, depth=0.8, back=0.9, arch=True)
        kit.openings(kit.Arc(DRUM_R, start=54.0), 10, 37.8, 43.5, 3.4, 38.3, 43.0, STONE, GLASS, depth=0.8, back=0.9, arch=True)
    kit.ring(DRUM_R - 1.7, DRUM_R + 0.4, 37.0, 37.8, STONE, CX, CY, segments=40)
    kit.ring(DRUM_R - 1.7, DRUM_R + 0.9, 43.5, DRUM_TOP, STONE, CX, CY, segments=40)
    cone = [(12.3, DRUM_TOP), (9.0, 46.7), (6.0, 48.2), (3.5, 49.1)]
    kit.lathe(cone, GLAZE, CX, CY, segments=40)
    kit.ribs(cone, 10, 0.5, 0.3, STONE, CX, CY)
    with kit.frame(CX, CY):
        kit.openings(kit.Arc(3.2), 8, 48.9, 51.9, 1.0, 49.4, 51.4, STONE, GLASS, depth=0.4, back=0.6, arch=True)
    kit.lathe([(3.8, 51.9), (2.3, 52.8)], GLAZE, CX, CY, segments=16)
    kit.cylinder(1.7, 52.7, 54.1, STONE, CX, CY, segments=12)
    kit.cap(1.9, 54.1, 1.3, GLAZE, CX, CY, segments=12, steps=4)
    kit.needle(CX, CY, 55.3, 57.0, 0.35, STONE)
    for b in DRUM_BUTTRESSES:
        with kit.frame(CX, CY, turn=b):
            kit.box(-1.3, DRUM_R - 0.6, 28.0, 1.3, DRUM_R + 3.5, 42.5, STONE)
            kit.box(-1.1, DRUM_R - 0.6, 42.5, 1.1, DRUM_R + 2.6, 44.7, STONE)
            kit.pinnacle(0.0, DRUM_R + 1.2, 44.7, 45.9, 49.0, 1.6, STONE, spikes=False)
    tx, ty = TURRET
    kit.box(4.6, -21.6, 20.0, 10.6, -15.0, 41.0, STONE)
    kit.box(tx - 2.3, ty - 2.3, 40.5, tx + 2.3, ty + 2.3, 46.0, STONE)
    square = kit.Loop([(tx - 2.3, ty - 2.3), (tx + 2.3, ty - 2.3), (tx + 2.3, ty + 2.3), (tx - 2.3, ty + 2.3)])
    kit.openings(square, 4, 46.0, 49.3, 1.5, 46.4, 48.7, STONE, VOID, depth=0.5, back=0.6, arch=True)
    kit.box(tx - 2.6, ty - 2.6, 49.3, tx + 2.6, ty + 2.6, 49.9, STONE)
    kit.needle(tx, ty, 49.9, 52.6, 2.6 * math.sqrt(2.0), GLAZE, sides=4)


def royal_dress():
    kit.hip(RC_W, RC_E, RC_BACK, RC_FRONT, RC_TOP, 3.5, TILE)
    x0, y0, x1, y1 = SACRISTY
    kit.hip(x0, -56.5, y0, y1, RC_LOW, 3.0, TILE)
    x0, y0, x1, y1 = LONJA
    kit.hip(x0, x1, y0, y1, LONJA_TOP, 2.4, TILE)
    nave = kit.Loop([(RC_W, RC_BACK), (RC_E, RC_BACK), (RC_E, RC_FRONT), (RC_W, RC_FRONT)])
    kit.wall(nave, RC_TOP - 0.5, RC_TOP, 0.6, STONE, offset=0.2)
    kit.merlons(nave, 1.1, RC_TOP, 1.5, 0.6, 0.35, STONE, notch=0.5)
    sides = [((RC_SIDE, RC_FRONT), (RC_W, RC_FRONT)), ((RC_W, RC_SIDE_BACK), (RC_SIDE, RC_SIDE_BACK)), ((RC_SIDE, RC_SIDE_BACK), (RC_SIDE, RC_FRONT))]
    for a, b in sides:
        kit.wall(kit.Line(a, b), RC_LOW - 0.5, RC_LOW, 0.6, STONE, offset=0.2)
        kit.merlons(kit.Line(a, b), 1.1, RC_LOW, 1.3, 0.55, 0.35, STONE, notch=0.45)
    for k in range(7):
        y = RC_BACK + (RC_FRONT - RC_BACK) * k / 6
        y = min(max(y, RC_BACK + 0.7), RC_FRONT - 0.7)
        kit.box(RC_W - 1.2, y - 0.7, RC_LOW, RC_W + 0.1, y + 0.7, RC_TOP - 0.5, STONE)
        kit.pinnacle(RC_W - 0.4, y, RC_TOP - 1.0, RC_TOP + 1.2, RC_TOP + 5.0, 1.3, STONE)
        kit.box(RC_E - 0.1, y - 0.7, CHAPEL_TOP, RC_E + 1.1, y + 0.7, RC_TOP - 0.5, STONE)
        kit.pinnacle(RC_E + 0.4, y, RC_TOP - 1.0, RC_TOP + 1.2, RC_TOP + 5.0, 1.3, STONE)
    for y in (RC_SIDE_BACK + 0.6, -4.4, 4.2, RC_FRONT - 0.6):
        kit.pinnacle(RC_SIDE + 0.4, y, RC_LOW - 0.6, RC_LOW + 1.0, RC_LOW + 3.8, 1.1, STONE)
    sag = kit.Loop(SAGRARIO)
    kit.wall(sag, SAG_TOP - 0.8, SAG_TOP, 0.6, STONE, offset=0.35)
    kit.wall(sag, SAG_TOP, SAG_TOP + 1.1, 0.4, STONE)
    kit.hip(-74.0, -37.3, 20.85, 56.4, SAG_TOP, 3.2, TILE)
    x, y = SG
    kit.cylinder(7.0, 20.0, 22.0, STONE, x, y, segments=32)
    with kit.frame(x, y):
        kit.openings(kit.Arc(7.0, start=22.5), 8, 22.0, 25.4, 1.6, 22.5, 24.9, STONE, GLASS, depth=0.5, back=0.7, arch=True)
    kit.ring(5.6, 7.5, 25.4, 26.0, STONE, x, y, segments=32)
    dome = [(7.2 * math.cos(math.pi / 2 * i / 8), 26.0 + 4.2 * math.sin(math.pi / 2 * i / 8)) for i in range(9)]
    kit.dome(7.2, 26.0, 4.2, GLAZE, x, y, segments=32, steps=8)
    kit.ribs(dome[:-2], 8, 0.45, 0.3, STONE, x, y, start=22.5)
    kit.cylinder(1.4, 29.8, 31.9, STONE, x, y, segments=10)
    kit.cap(1.6, 31.9, 0.9, GLAZE, x, y, segments=10, steps=3)
    kit.needle(x, y, 32.7, 34.2, 0.3, STONE)


kit.carve(church, church_cuts)
kit.carve(tower, tower_cuts)
kit.carve(royal, royal_cuts)
facade()
roofs()
tower_dress()
buttresses()
head()
royal_dress()

kit.finish("granada_cathedral")
