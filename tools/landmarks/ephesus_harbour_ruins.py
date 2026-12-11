import math

import kit

MARBLE, MARBLE_SHADE = "marble", "marble_shade"
RUBBLE, RUBBLE_SHADE = "travertine", "travertine_shade"
FLOOR = "travertine_shade"
BRICK = "brick_ochre"
SLAB = 0.2
FOOTING = 1.0

SERAPEION_AT = (62.1, -222.1, 17.5)
SERAPEION_HALF = (20.5, 24.5)
PODIUM = (15.5, -23.5, 9.0, 1.4)
STEPS = 4
TREAD = 0.9
CELLA = (14.5, -22.5, 4.5)
CELLA_WALL = 2.0
DOOR_HALF = 3.0
PORCH_Y = 6.5
PORCH_XS = (-13.65, -9.75, -5.85, -1.95, 1.95, 5.85, 9.75, 13.65)
SHAFT_R = 0.75
STUMPS = {2: 2.4, 6: 1.6}
SHAFTS = [(-8.0, 16.5, 70.0, 7.0), (4.5, 18.5, 20.0, 6.0), (12.0, 15.0, 100.0, 5.0), (-14.5, 19.5, 35.0, 4.0), (-1.5, 21.5, 85.0, 3.5)]
CAPITALS = [(9.0, 21.0, 15.0), (-4.0, 13.8, 40.0)]

BACK_TOPS = [(0.0, 4.2), (0.15, 5.6), (0.4, 6.2), (0.55, 5.0), (0.7, 6.0), (1.0, 4.6)]
SIDE_TOPS = [(0.0, 5.8), (0.3, 6.4), (0.5, 4.8), (0.75, 4.0), (1.0, 3.2)]
FRONT_TOPS = [(0.0, 3.4), (0.45, 5.2), (1.0, 6.6)]

# Standing masses: (name, centre x, y, turn, across, along, top profile, arch (u, width, spring, crown) or None, brick band z).
MASSES = [
    ("harbour_baths_16068653", -77.8, 218.1, 106.0, 4.6, 9.4, [(0.0, 8.0), (0.3, 10.5), (0.65, 9.6), (1.0, 7.2)], (0.0, 3.6, 4.6, 6.4), 3.4),
    ("harbour_baths_512b30dd", -82.8, 171.0, 15.0, 4.2, 7.5, [(0.0, 6.4), (0.5, 8.2), (1.0, 7.0)], (0.2, 3.2, 3.8, 5.4), 2.8),
    ("harbour_baths_70c22615", -67.0, 278.6, 5.0, 3.8, 3.5, [(0.0, 6.2), (0.6, 6.8), (1.0, 5.6)], None, 2.6),
    ("harbour_baths_9c26e65d", -82.0, 262.6, 110.0, 6.3, 11.0, [(0.0, 7.4), (0.25, 9.8), (0.5, 11.2), (0.8, 9.0), (1.0, 6.6)], (-1.0, 4.0, 5.0, 7.0), 3.6),
    ("harbour_baths_f42f4bfd", -90.5, 223.7, 87.0, 4.6, 6.7, [(0.0, 5.2), (0.5, 7.6), (1.0, 6.8)], None, 3.0),
    ("agora_west_175cf3bb", -43.8, -39.9, 103.0, 7.8, 10.4, [(0.0, 3.0), (0.35, 4.4), (0.7, 3.8), (1.0, 2.6)], (0.5, 3.0, 2.0, 3.0), 1.8),
    ("agora_west_a009658a", -45.7, -19.2, 16.0, 5.3, 11.0, [(0.0, 2.8), (0.4, 4.2), (1.0, 3.4)], None, 1.8),
    ("agora_corner_52873225", 139.5, -82.5, 105.0, 3.1, 4.9, [(0.0, 2.2), (0.5, 2.6), (1.0, 2.0)], None, None),
]


def floor(x0, y0, x1, y1):
    kit.box(x0, y0, 0.0, x1, y1, SLAB, FLOOR)


# A wall from a to b in plan, `thick` across its line, its top (fraction along, height) rising from z0.
def ragged(a, b, thick, tops, z0, colour=RUBBLE):
    with kit.side(a, b) as length:
        profile = [(0.0, z0), (length, z0)] + [(f * length, h) for f, h in reversed(tops)]
        kit.prism(profile, -thick / 2, thick / 2, colour, axis="y", cap=colour, base=colour)


def lying(x, y, turn, length, r=SHAFT_R, z=SLAB):
    ring = [(r * math.cos(2 * math.pi * i / 12), z + r + r * math.sin(2 * math.pi * i / 12)) for i in range(12)]
    with kit.frame(x, y, turn=turn):
        kit.prism(ring, -length / 2, length / 2, MARBLE, axis="x", cap=MARBLE_SHADE, base=MARBLE_SHADE)


def serapeion():
    hx, hy = SERAPEION_HALF
    px, py0, py1, pz = PODIUM
    cx, cy0, cy1 = CELLA
    t = CELLA_WALL
    with kit.frame(*SERAPEION_AT[:2], turn=SERAPEION_AT[2]):
        floor(-hx, -hy, hx, hy)
        kit.box(-px, py0, SLAB, px, py1, pz, RUBBLE, top=RUBBLE_SHADE)
        for k in range(STEPS):
            kit.box(-px, py1, SLAB, px, py1 + TREAD * (STEPS - k), SLAB + (pz - SLAB) * (k + 1) / STEPS, MARBLE)
        ragged((-cx, cy0 + t / 2), (cx, cy0 + t / 2), t, BACK_TOPS, pz)
        for s in (-1, 1):
            x = s * (cx - t / 2)
            ragged((x, cy0 + t), (x, cy1 - t), t, SIDE_TOPS, pz)
            ragged((s * cx, cy1 - t / 2), (s * DOOR_HALF, cy1 - t / 2), t, FRONT_TOPS, pz)
            kit.box(s * DOOR_HALF - 0.8, cy1 - t - 0.1, pz, s * DOOR_HALF + 0.8, cy1 + 0.2, 6.9, MARBLE)
        kit.box(-DOOR_HALF, cy1 - t, pz, DOOR_HALF, cy1, pz + 0.3, MARBLE_SHADE)
        for i, x in enumerate(PORCH_XS):
            kit.box(x - 1.1, PORCH_Y - 1.1, pz, x + 1.1, PORCH_Y + 1.1, pz + 0.6, MARBLE)
            if i in STUMPS:
                kit.cylinder(SHAFT_R, pz + 0.6, pz + 0.6 + STUMPS[i], MARBLE, x=x, y=PORCH_Y, segments=12)
        for x, y, turn, length in SHAFTS:
            lying(x, y, turn, length)
        for x, y, turn in CAPITALS:
            with kit.frame(x, y, turn=turn):
                kit.box(-1.0, -1.0, SLAB, 1.0, 1.0, 1.9, MARBLE, top=MARBLE_SHADE)


def mass(cx, cy, turn, across, along, tops, arch, band):
    with kit.frame(cx, cy, turn=turn):
        floor(-across / 2 - FOOTING, -along / 2 - FOOTING, across / 2 + FOOTING, along / 2 + FOOTING)

        def body():
            profile = [(-along / 2, SLAB), (along / 2, SLAB)] + [(-along / 2 + f * along, h) for f, h in reversed(tops)]
            with kit.frame(turn=90.0):
                kit.prism(profile, -across / 2, across / 2, RUBBLE, axis="y")

        def cuts():
            if arch:
                u, width, spring, crown = arch
                with kit.frame(turn=90.0):
                    kit.prism(kit.opening(width, -1.0, spring, crown, u=u * along / 2, steps=8), -across / 2 - 1.0, across / 2 + 1.0, BRICK, axis="y")

        kit.carve(body, cuts)
        if band:
            low = min(h for _, h in tops)
            if band + 0.6 < low:
                for s in (-1, 1):
                    kit.box(s * across / 2 - 0.12, -along / 2 + 0.3, band, s * across / 2 + 0.12, along / 2 - 0.3, band + 0.6, BRICK)


serapeion()
for _, *args in MASSES:
    mass(*args)

kit.finish("ephesus_harbour_ruins", cell=1.0)
