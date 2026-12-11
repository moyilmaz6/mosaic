import math

import kit

STONE, SHADE, GILT, BRONZE, GRANITE, GLASS = "marble", "marble_shade", "gold", "bronze_dark", "anthracite", "glass_pale"

FACES = (0.0, 90.0, 180.0, 270.0)

PODIUM, PODIUM_R, STEPS, TREAD = 1.0, 7.4, 7, 0.45
SKYLIGHT_HALF, SKYLIGHT_TOP, SKYLIGHT_FOOT = 17.0, 1.02, 0.25

CORE, CORE_CUT = 4.4, 0.6
COLUMNS_U, COLUMN_V, COLUMN_R = (2.35, 3.75), 5.05, 0.38
PLINTH_TOP, CAPITAL, ABACUS = 2.0, 7.25, 8.0
ENTABLATURE, LEDGE = 8.35, 8.6
ARCH_WIDTH, ARCH_SPRING = 2.9, 5.8

ATTIC, ATTIC_TOP, GABLE_HALF, GABLE_RISE = 4.0, 12.0, 2.9, 2.5
PEDIMENT, ROUNDEL, CARTOUCHE = 9.4, 10.1, 12.0
TURRET = 3.9
DIE, DIE_TOP = 2.3, 14.8

SHAFT_FOOT, SHAFT_TOP = 15.9, 46.4
SHAFT = [(SHAFT_FOOT, 1.55), (27.0, 1.52), (SHAFT_TOP, 1.3)]
FLUTES, FLUTE_DEPTH = 20, 0.1
BELL = [(1.33, 46.85), (1.38, 47.9), (1.6, 49.2), (1.95, 50.1), (2.15, 50.4)]
ABACUS_TOP = 51.0
ORB_R, ORB_Z = 1.0, 52.3
FEET = 52.75


def chamfered(h, c):
    return [(h - c, -h), (h, -h + c), (h, h - c), (h - c, h), (-h + c, h), (-h, h - c), (-h, -h + c), (-h + c, -h)]


def square(h, x=0.0, y=0.0):
    return [(x - h, y - h), (x + h, y - h), (x + h, y + h), (x - h, y + h)]


def ellipse(a, b, u, z, n=20):
    return [(u + a * math.cos(2 * math.pi * i / n), z + b * math.sin(2 * math.pi * i / n)) for i in range(n)]


def interpolate(table, z):
    for (r0, z0), (r1, z1) in zip(table, table[1:]):
        if z0 <= z <= z1:
            return r0 + (r1 - r0) * (z - z0) / (z1 - z0)
    return table[0][0] if z < table[0][1] else table[-1][0]


# A wedge of glass sloping down the steps between bearings centre +- half: a stone kerb under a glass top.
def skylight(centre, half, steps=6):
    r0, r1 = PODIUM_R, PODIUM_R + (STEPS - 1) * TREAD
    angles = [math.radians(centre - half + 2 * half * i / steps) for i in range(steps + 1)]

    def at(r, a, z):
        return (r * math.sin(a), r * math.cos(a), z)

    for a, b in zip(angles, angles[1:]):
        mid = (a + b) / 2
        kit.face([at(r0, a, SKYLIGHT_TOP), at(r0, b, SKYLIGHT_TOP), at(r1, b, SKYLIGHT_FOOT), at(r1, a, SKYLIGHT_FOOT)], (0, 0, 1), GLASS)
        kit.face([at(r1, a, 0.0), at(r1, b, 0.0), at(r1, b, SKYLIGHT_FOOT), at(r1, a, SKYLIGHT_FOOT)], (math.sin(mid), math.cos(mid), 0), SHADE)
    for a, sign in ((angles[0], -1), (angles[-1], 1)):
        out = (sign * math.cos(a), -sign * math.sin(a), 0)
        kit.face([at(r0, a, 0.0), at(r1, a, 0.0), at(r1, a, SKYLIGHT_FOOT), at(r0, a, SKYLIGHT_TOP)], out, SHADE)


def podium():
    rise = PODIUM / STEPS
    profile = []
    for j in range(STEPS - 1, -1, -1):
        r = PODIUM_R + j * TREAD
        profile += [(r, (STEPS - 1 - j) * rise), (r, (STEPS - j) * rise)]
    kit.lathe(profile + [(0.0, PODIUM)], SHADE, segments=72)
    for k in range(4):
        skylight(45.0 + 90.0 * k, SKYLIGHT_HALF)


def core():
    kit.prism(chamfered(CORE, CORE_CUT), PODIUM, LEDGE, STONE)
    kit.prism(chamfered(5.6, 1.25), ABACUS, ENTABLATURE, STONE)
    kit.prism(chamfered(5.8, 1.3), ENTABLATURE, LEDGE, STONE)


def passages():
    for turn in (0.0, 90.0):
        with kit.frame(turn=turn):
            kit.prism(kit.opening(ARCH_WIDTH, PODIUM - 0.1, ARCH_SPRING, ARCH_SPRING + ARCH_WIDTH / 2, steps=8), -7.0, 7.0, SHADE, axis="y")


def column(u):
    kit.lathe(
        [
            (0.5, PLINTH_TOP, STONE),
            (0.5, PLINTH_TOP + 0.12, STONE),
            (0.43, PLINTH_TOP + 0.3, STONE),
            (COLUMN_R, PLINTH_TOP + 0.36, STONE),
            (0.33, CAPITAL, GILT),
            (0.37, CAPITAL + 0.12, GILT),
            (0.44, CAPITAL + 0.4, GILT),
            (0.54, ABACUS - 0.1, GILT),
            (0.0, ABACUS - 0.1),
        ],
        STONE,
        u,
        COLUMN_V,
        segments=12,
    )
    kit.box(u - 0.56, COLUMN_V - 0.56, ABACUS - 0.1, u + 0.56, COLUMN_V + 0.56, ABACUS, GILT)


# One face of the pavilion, built facing +y: the column pairs on their granite plinths, the broken segmental pediment over the arch with its gilt roundel, the cartouche with the trident on the attic.
def face():
    for s in (1, -1):
        x0, x1 = sorted((s * 1.8, s * 4.3))
        kit.box(x0, COLUMN_V - 0.6, PODIUM, x1, COLUMN_V + 0.6, PLINTH_TOP, GRANITE)
        for u in COLUMNS_U:
            column(s * u)
    with kit.frame(y=ATTIC):
        half, rise, z, thick = 2.4, 1.2, PEDIMENT, 0.4
        radius = (half * half + rise * rise) / (2 * rise)
        low = z + rise - radius
        for s in (1, -1):
            us = [s * (0.65 + (half - 0.65) * i / 8) for i in range(9)]
            top = [(u, low + math.sqrt(radius * radius - u * u)) for u in us]
            bottom = [(u, h - thick) for u, h in reversed(top)]
            kit.prism(top + bottom, 0.0, 0.6, STONE, axis="y")
        kit.box(-half, 0.0, LEDGE, half, 0.25, LEDGE + 0.3, STONE)
        kit.prism(kit.trace(kit.Polygon(0.45, 16, y=ROUNDEL)), -0.05, 0.3, GILT, axis="y")
        c = CARTOUCHE
        kit.surround(ellipse(1.15, 0.8, 0.0, c), 0.22, 0.22, GILT)
        kit.box(-0.1, -0.05, c - 0.6, 0.1, 0.2, c + 0.6, GILT)
        kit.box(-0.4, -0.05, c - 0.72, 0.4, 0.2, c - 0.55, GILT)
        for s in (1, -1):
            kit.tube([(s * 0.5, 0.08, c + 0.5), (s * 0.47, 0.08, c - 0.05), (s * 0.28, 0.08, c - 0.42), (0.0, 0.08, c - 0.58)], [0.09, 0.09, 0.09, 0.09], GILT, segments=4)
            kit.tube([(s * 1.3, 0.08, c + 0.1), (s * 1.7, 0.08, c + 0.05), (s * 1.95, 0.08, c - 0.35), (s * 1.78, 0.08, c - 0.62), (s * 1.58, 0.08, c - 0.45)], [0.15, 0.15, 0.13, 0.1, 0.06], GILT, segments=5)
            kit.tube([(s * 1.0, 0.08, c - 0.75), (s * 1.5, 0.08, c - 0.95), (s * 2.0, 0.08, c - 0.8)], [0.12, 0.11, 0.05], GILT, segments=5)
            kit.tube([(s * 2.85, 0.15, ATTIC_TOP + 0.05), (s * 2.55, 0.15, ATTIC_TOP - 0.35), (s * 2.25, 0.15, ATTIC_TOP - 0.1), (s * 2.35, 0.15, ATTIC_TOP + 0.15)], [0.3, 0.28, 0.24, 0.18], STONE, segments=8)


def attic():
    kit.prism(chamfered(ATTIC, 0.9), LEDGE, ATTIC_TOP, STONE)
    arc = kit.segmental(-GABLE_HALF, GABLE_HALF, ATTIC_TOP, GABLE_RISE, steps=14)
    cornice = kit.segmental(-GABLE_HALF - 0.2, GABLE_HALF + 0.2, ATTIC_TOP - 0.05, GABLE_RISE + 0.25, steps=14)
    for turn in (0.0, 90.0):
        with kit.frame(turn=turn):
            kit.prism(arc, -ATTIC, ATTIC, STONE, axis="y")
            lip = cornice + [(a, z - 0.3) for a, z in reversed(cornice)]
            for y0, y1 in ((ATTIC - 0.05, ATTIC + 0.25), (-ATTIC - 0.25, -ATTIC + 0.05)):
                kit.prism(lip, y0, y1, STONE, axis="y")
    kit.box(-DIE, -DIE, ATTIC_TOP, DIE, DIE, DIE_TOP - 0.3, STONE)
    kit.prism(chamfered(DIE + 0.2, 0.3), DIE_TOP - 0.3, DIE_TOP, STONE)


# A corner turret: a block with sunk panels, a narrower block, cornices, a tapering pinnacle and a gilt sun on a stem.
def turret(x, y):
    kit.prism(square(0.7, x, y), LEDGE, LEDGE + 0.6, STONE)
    kit.prism(square(0.58, x, y), LEDGE + 0.6, 10.4, SHADE)
    for dx in (-0.55, 0.55):
        for dy in (-0.55, 0.55):
            kit.prism(square(0.15, x + dx, y + dy), LEDGE + 0.6, 10.4, STONE)
    kit.prism(square(0.7, x, y), 10.4, 11.0, STONE)
    kit.prism(square(0.8, x, y), 11.0, 11.2, STONE)
    kit.prism(square(0.55, x, y), 11.2, 12.8, STONE)
    kit.prism(square(0.65, x, y), 12.8, 13.0, STONE)
    kit.loft([(13.0, square(0.45, x, y)), (14.6, square(0.32, x, y))], STONE, smooth=False)
    kit.needle(x, y, 14.6, 15.25, 0.32 * math.sqrt(2), STONE, sides=4)
    kit.cylinder(0.13, 15.1, 15.65, GILT, x, y, segments=6)
    with kit.frame(x, y, turn=math.degrees(math.atan2(x, y))):
        kit.lathe([(0.45 * math.sin(math.pi * i / 8), 15.55 + 0.45 * (1 - math.cos(math.pi * i / 8))) for i in range(9)], GILT, segments=12, squash=0.35)
    kit.needle(x, y, 16.38, 16.8, 0.1, GILT, sides=4)


def crown():
    kit.lathe([(2.15, DIE_TOP), (2.22, DIE_TOP + 0.2), (2.35, DIE_TOP + 0.5), (2.22, DIE_TOP + 0.8), (2.0, DIE_TOP + 0.95), (1.95, SHAFT_FOOT), (0.0, SHAFT_FOOT)], GILT, segments=32)
    leaf = [(-0.45, SHAFT_FOOT - 0.1), (0.45, SHAFT_FOOT - 0.1), (0.56, SHAFT_FOOT + 0.6), (0.42, SHAFT_FOOT + 1.1), (0.0, SHAFT_FOOT + 1.4), (-0.42, SHAFT_FOOT + 1.1), (-0.56, SHAFT_FOOT + 0.6)]
    for k in range(12):
        with kit.frame(turn=15.0 + 30.0 * k):
            kit.prism(leaf, 1.6, 1.9, GILT, axis="y")


def shaft():
    def ring(r):
        return [((r - FLUTE_DEPTH * (i % 2)) * math.sin(math.pi * i / FLUTES), (r - FLUTE_DEPTH * (i % 2)) * math.cos(math.pi * i / FLUTES)) for i in range(2 * FLUTES)]

    kit.loft([(z, ring(r)) for z, r in SHAFT], STONE, smooth=False)


# The gilt Corinthian capital: astragal, bell, two rows of acanthus curling out, corner volutes, the abacus.
def capital():
    kit.lathe([(1.3, SHAFT_TOP), (1.45, SHAFT_TOP + 0.1), (1.45, SHAFT_TOP + 0.35)] + BELL + [(0.0, BELL[-1][1])], GILT, segments=32)
    for start, z0, h in ((0.0, 46.85, 1.75), (22.5, 47.65, 1.95)):
        for k in range(8):
            rb = interpolate(BELL, z0)
            rt = interpolate(BELL, z0 + 0.6 * h)
            with kit.frame(turn=start + 45.0 * k):
                kit.tube([(0.0, rb - 0.05, z0), (0.0, rt + 0.12, z0 + 0.6 * h), (0.0, rt + 0.4, z0 + 0.95 * h), (0.0, rt + 0.62, z0 + 0.78 * h)], [0.4, 0.36, 0.25, 0.05], GILT, segments=6)
    for k in range(4):
        with kit.frame(turn=45.0 + 90.0 * k):
            kit.tube([(0.0, 1.7, 49.1), (0.0, 2.3, 49.85), (0.0, 2.8, 50.2), (0.0, 3.0, 49.9), (0.0, 2.8, 49.65)], [0.32, 0.3, 0.28, 0.22, 0.12], GILT, segments=8, cap=True)
    kit.prism(chamfered(2.55, 0.55), BELL[-1][1], ABACUS_TOP, GILT)
    kit.cylinder(0.95, ABACUS_TOP, ABACUS_TOP + 0.4, BRONZE, segments=20)
    kit.blob(ORB_R, ORB_R, GILT, 0.0, 0.0, ORB_Z, segments=24, steps=12)


SKIRT = [(1.0, 0.0), (0.95, 0.5), (0.82, 1.5), (0.65, 2.6), (0.52, 3.3)]
BODICE = [(0.56, 3.9), (0.62, 4.5), (0.56, 4.9), (0.26, 5.15), (0.21, 5.4)]
DEPTH = 0.78
LEAN, LEAN_FROM = 0.2, 4.0
SHOULDER, ELBOW, WRIST, HAND = (0.5, 4.85), (1.65, 6.15), (2.95, 7.85), (3.17, 8.15)
SLEEVE = [(0.45, 4.95), (1.6, 6.2), (2.8, 7.75), (2.62, 7.05), (2.3, 6.0), (1.85, 4.9), (1.2, 4.1), (0.6, 3.85)]
BRANCH_A, BRANCH_B, BRANCH_Z = 3.5, 1.1, 7.6


def forward(x, z):
    return (x, LEAN * max(0.0, z - LEAN_FROM), z)


# A plate `half` thick each side of an outline (x, z) leaning forward with the arms: a sleeve hanging from a raised arm.
def slab(outline, half, colour):
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(outline, outline[1:] + outline[:1]))
    pts = [forward(x, z) for x, z in outline]
    front = [(x, y + half, z) for x, y, z in pts]
    back = [(x, y - half, z) for x, y, z in pts]
    kit.face(front, (0.0, 1.0, -LEAN), colour)
    kit.face(back, (0.0, -1.0, LEAN), colour)
    n = len(pts)
    for i in range(n):
        j = (i + 1) % n
        dx, dz = outline[j][0] - outline[i][0], outline[j][1] - outline[i][1]
        out = (dz, 0.0, -dx) if area > 0 else (-dz, 0.0, dx)
        kit.face([back[i], back[j], front[j], front[i]], out, colour)


# Berehynia facing +y on her orb, feet at 0: the long dress, arms raised wide and a little forward in hanging sleeves, the gilt guelder-rose branch arched over her head.
def figure():
    kit.lathe(SKIRT + BODICE, BRONZE, segments=16, squash=DEPTH)
    kit.blob(0.32, 0.42, BRONZE, 0.0, 0.03, 5.8, segments=12, steps=6)
    kit.lathe([(0.32, 6.0), (0.41, 6.06), (0.42, 6.27), (0.25, 6.42), (0.0, 6.45)], GILT, segments=12)
    kit.lathe([(0.55, 3.18), (0.55, 3.45), (0.0, 3.45)], GILT, segments=16, squash=DEPTH)
    kit.lathe([(1.04, 0.0), (0.99, 0.35), (0.0, 0.35)], GILT, segments=16, squash=DEPTH)
    apron = [(0.0, DEPTH * interpolate(SKIRT, z) + 0.02, z) for z in (0.35, 1.0, 1.8, 2.6, 3.18)]
    kit.tube(apron, [0.13] * len(apron), GILT, segments=4)
    for s in (1, -1):
        kit.tube([(s * 0.1, -0.26, 6.0), (s * 0.13, -0.5, 4.6), (s * 0.16, -0.43, 3.4), (s * 0.2, -0.56, 2.2)], [0.09, 0.09, 0.09, 0.07], GILT, segments=4)
    for mirror in (False, True):
        with kit.frame(mirror=mirror):
            kit.tube([forward(*SHOULDER), forward(*ELBOW), forward(*WRIST)], [0.22, 0.18, 0.15], BRONZE, segments=8)
            kit.blob(0.2, 0.22, BRONZE, *forward(*HAND), segments=8, steps=4)
            slab(SLEEVE, 0.2, BRONZE)
            kit.tube([forward(2.6, 7.38), forward(2.86, 7.78)], [0.27, 0.27], GILT, segments=8, cap=True)
    arc = [math.pi * i / 24 for i in range(25)]
    kit.tube([forward(BRANCH_A * math.cos(t), BRANCH_Z + BRANCH_B * math.sin(t)) for t in arc], [0.18] * len(arc), GILT, segments=6)
    for i, t in enumerate(math.pi * j / 12 for j in range(13)):
        x, y, z = forward((BRANCH_A + 0.05) * math.cos(t), BRANCH_Z + (BRANCH_B + 0.08) * math.sin(t))
        kit.blob(0.36, 0.3, GILT, x, y + (0.16 if i % 2 else -0.16), z, segments=8, steps=4)


podium()
kit.carve(core, passages)
for turn in FACES:
    with kit.frame(turn=turn):
        face()
attic()
for x in (TURRET, -TURRET):
    for y in (TURRET, -TURRET):
        turret(x, y)
crown()
shaft()
capital()
with kit.frame(z=FEET):
    figure()

kit.finish("independence_monument", cell=2.0)
