import math

import kit

MARBLE, SHADE, VOID, LEAD, LEAD_SHADE, PALE, COPPER = "marble", "marble_shade", "void", "lead", "lead_shade", "lead_pale", "copper"

OY = 12.2
COS = math.cos(math.radians(22.5))

FLOOR = 2.2
STEPS, TREAD = 15, 0.42
LANDING = 24.2
APO = 20.0
FRONT = 22.3
FRONT_W = 10.2
MAIN, MAIN_W = 22.5, 19.2
CORNICE = 19.5
CHAPELS = (45, 90, 135, 225, 270, 315)

DRUM_R, DRUM_BASE, DRUM_TOP = 12.6, 22.5, 31.0
ATTIC, GALLERY, SHELL_BASE = 34.6, 35.6, 36.0
SHELL_R, CROWN, EYE = 12.4, 49.2, 3.9
LANTERN_R, LANTERN_TOP = 3.2, 56.4

VOLUTE_SPREAD = 4.5
ROLL_S, ROLL_Z, ROLL_R = 17.3, 22.6, 2.3
VOLUTE_TOP = 29.0

PY = -25.8
APSE_X, APSE_R, APSE_TOP = 9.3, 7.1, 21.2
BLOCK_TOP = 21.5
DRUM2_R, DRUM2_TOP = 7.6, 31.6
SHELL2_R, SHELL2_BASE, CROWN2, EYE2 = 7.3, 32.4, 41.2, 1.6

TOWER_X, TOWER_Y, TOWER_HALF = 9.4, -36.6, 2.5
SHAFT_TOP, BELFRY_TOP = 34.3, 39.6


def octagon(apothem):
    return kit.Polygon(apothem / COS, 8, start=22.5)


def face(bearing, apothem, half):
    b = math.radians(bearing)
    c = (apothem * math.sin(b), apothem * math.cos(b))
    t = (math.cos(b), -math.sin(b))
    return (c[0] - t[0] * half, c[1] - t[1] * half), (c[0] + t[0] * half, c[1] + t[1] * half)


def above(points, y0):
    out = []
    for p, q in zip(points, points[1:] + points[:1]):
        if p[1] >= y0:
            out.append(p)
        if (p[1] - y0) * (q[1] - y0) < 0:
            f = (y0 - p[1]) / (q[1] - p[1])
            out.append((p[0] + f * (q[0] - p[0]), y0))
    return out


def circle(cy, cz, r, n=20, a0=0.0, a1=360.0):
    return [(cy + r * math.cos(math.radians(a0 + (a1 - a0) * i / n)), cz + r * math.sin(math.radians(a0 + (a1 - a0) * i / n))) for i in range(n)]


def arch(width, sill, crown, u, steps=6):
    return kit.opening(width, sill, crown - width / 2, crown, u=u, steps=steps)


def shell_profile(r, base, crown, eye, steps=16):
    top = math.acos(eye / r)
    rise = (crown - base) / math.sin(top)
    return [(r * math.cos(top * i / steps), base + rise * math.sin(top * i / steps)) for i in range(steps + 1)]


SHELL = shell_profile(SHELL_R, SHELL_BASE, CROWN, EYE)


def shell_radius(z):
    for (r0, z0), (r1, z1) in zip(SHELL, SHELL[1:]):
        if z0 <= z <= z1:
            return r0 + (r1 - r0) * (z - z0) / (z1 - z0)
    return SHELL[-1][0]


def podium():
    kit.prism(kit.trace(octagon(23.0)), 0.0, FLOOR, MARBLE)
    for k in range(STEPS):
        apothem = LANDING + TREAD * (STEPS - 1 - k)
        kit.prism(above(kit.trace(octagon(apothem)), apothem * math.tan(math.radians(22.5))), 0.0, FLOOR * (k + 1) / STEPS, MARBLE)


def core():
    kit.prism(kit.trace(octagon(APO)), 0.0, CORNICE, MARBLE)


def core_cuts():
    for bearing in CHAPELS:
        a, b = face(bearing, APO, APO * math.tan(math.radians(22.5)))
        with kit.side(a, b) as length:
            for u in (1.55, length - 1.55):
                kit.hole(arch(1.3, 4.6, 9.2, u), 0.8, SHADE, VOID)


def core_trim():
    kit.sweep(octagon(APO), [(-0.5, 18.2), (0.3, 18.2), (0.3, 18.8), (0.75, 19.0), (0.75, CORNICE), (-0.5, CORNICE)], MARBLE, closed=True, smooth=False)
    for k in range(8):
        corner = 22.5 + 45 * k
        with kit.frame(turn=corner):
            r = APO / COS
            kit.box(-0.9, r - 0.8, FLOOR, 0.9, r + 0.35, 18.2, MARBLE)
            kit.box(-1.0, r - 1.2, CORNICE, 1.0, r + 0.5, 21.0, MARBLE)
            kit.statue(0.0, r - 0.35, 21.0, 2.8, MARBLE)


def chapel_bodies():
    for bearing in CHAPELS:
        with kit.side(*face(bearing, FRONT, FRONT_W / 2)) as length:
            kit.box(0.0, -2.9, FLOOR, length, 0.0, 17.0, MARBLE)


def chapel_cuts():
    for bearing in CHAPELS:
        with kit.side(*face(bearing, FRONT, FRONT_W / 2)) as length:
            mid = length / 2
            for u in (mid - 2.5, mid + 2.5):
                kit.hole(arch(1.7, 4.0, 9.4, u), 0.9, SHADE, VOID)
            kit.hole(arch(6.0, 12.45, 15.6, mid, steps=8), 0.9, SHADE, VOID)


def chapel_trim():
    for bearing in CHAPELS:
        with kit.side(*face(bearing, FRONT, FRONT_W / 2)) as length:
            mid = length / 2
            for u in (0.0, length - 1.0):
                kit.box(u, -0.1, FLOOR, u + 1.0, 0.45, 11.0, MARBLE)
                kit.box(u + 0.1, -0.1, 12.4, u + 0.9, 0.35, 16.4, MARBLE)
            kit.box(-0.3, -0.1, 11.0, length + 0.3, 0.6, 12.4, MARBLE)
            for u in (mid - 2.5, mid + 2.5):
                kit.surround(arch(1.7, 4.0, 9.4, u), 0.3, 0.15, MARBLE)
            kit.surround(arch(6.0, 12.45, 15.6, mid, steps=8), 0.4, 0.2, MARBLE)
            for u in (mid - 1.0, mid + 1.0):
                kit.box(u - 0.18, -0.85, 12.6, u + 0.18, -0.35, 15.3, MARBLE)
            kit.box(-0.4, -0.1, 16.4, length + 0.4, 0.7, 17.0, MARBLE)
            kit.pediment(-0.4, length + 0.4, -1.4, 0.7, 17.0, 3.5, MARBLE, MARBLE, SHADE, depth=0.5, frame=0.6)
            kit.gable(-0.4, length + 0.4, -9.2, -1.4, 17.0, 3.5, MARBLE, LEAD)
            kit.surround(kit.trace(kit.Polygon(0.6, 16, x=mid, y=18.5)), 0.25, 0.4, MARBLE, back=0.1)
            kit.statue(mid, 0.0, 20.5, 2.6, MARBLE)


def main_body():
    with kit.side(*face(0, MAIN, MAIN_W / 2)) as length:
        kit.box(0.0, -4.5, FLOOR, length, 0.0, 17.3, MARBLE)


def main_cuts():
    with kit.side(*face(0, MAIN, MAIN_W / 2)) as length:
        mid = length / 2
        kit.hole(arch(6.2, FLOOR - 0.3, 13.7, mid, steps=8), 2.0, SHADE, VOID)
        for u in (mid - 6.1, mid + 6.1):
            kit.hole(arch(1.6, 5.4, 9.4, u), 0.7, SHADE, SHADE)
            kit.hole(arch(1.6, 10.6, 14.4, u), 0.7, SHADE, SHADE)


def main_trim():
    with kit.side(*face(0, MAIN, MAIN_W / 2)) as length:
        mid = length / 2
        kit.surround(arch(6.2, FLOOR, 13.7, mid, steps=8), 0.55, 0.3, MARBLE)
        for d in (-8.1, -4.1, 4.1, 8.1):
            kit.box(mid + d - 1.0, -0.1, FLOOR, mid + d + 1.0, 1.2, 5.2, MARBLE)
            kit.column(mid + d, 0.55, 5.2, 10.2, 0.72, MARBLE, segments=12)
        for u in (mid - 6.1, mid + 6.1):
            kit.statue(u, -0.4, 5.4, 2.4, MARBLE)
            kit.statue(u, -0.4, 10.6, 2.4, MARBLE)
            kit.box(u - 1.1, -0.1, 9.8, u + 1.1, 0.3, 10.4, MARBLE)
        kit.box(-0.3, -0.2, 15.4, length + 0.3, 1.5, 17.3, MARBLE)
        kit.box(-0.3, -0.2, 16.9, length + 0.3, 1.8, 17.3, MARBLE)
        for u0, u1 in ((-0.2, mid - 5.0), (mid + 5.0, length + 0.2)):
            kit.box(u0, -2.5, 17.3, u1, 0.9, 19.6, MARBLE)
            kit.box(u0 - 0.1, -2.5, 19.6, u1 + 0.1, 1.1, 20.0, MARBLE)
        kit.pediment(mid - 5.3, mid + 5.3, -4.0, 1.8, 17.3, 3.8, MARBLE, MARBLE, SHADE, depth=0.6, frame=0.7)
        kit.statue(mid, 0.9, 21.0, 3.2, MARBLE)
        for d in (-4.6, 4.6):
            kit.statue(mid + d, 1.2, 17.3, 2.8, MARBLE)
        for d in (-8.1, -6.6, 6.6, 8.1):
            kit.statue(mid + d, 0.3, 20.0, 2.8, MARBLE)


def roof():
    kit.loft([(CORNICE - 0.2, kit.trace(octagon(APO + 0.2))), (23.2, kit.trace(octagon(13.4)))], LEAD, cap=LEAD, smooth=False)


def drum():
    kit.cylinder(11.0, 21.0, DRUM_TOP, MARBLE, segments=48)
    for k in range(8):
        b = 45 * k
        kit.openings(kit.Arc(DRUM_R, start=b - 15.0, end=b + 15.0), 2, DRUM_BASE, DRUM_TOP, 2.0, 24.4, 29.6, MARBLE, VOID, depth=0.8, back=0.9, arch=True)
        kit.wall(kit.Arc(DRUM_R, start=b + 15.0, end=b + 30.0), 21.0, DRUM_TOP, 1.7, MARBLE)
        with kit.frame(turn=b):
            kit.box(-0.5, DRUM_R - 0.3, DRUM_BASE, 0.5, DRUM_R + 0.45, DRUM_TOP, MARBLE)
        with kit.frame(turn=b + 22.5):
            kit.box(-1.3, DRUM_R - 0.3, DRUM_BASE, 1.3, DRUM_R + 0.5, DRUM_TOP, MARBLE)
    kit.cylinder(13.3, DRUM_TOP, DRUM_TOP + 0.9, MARBLE, segments=48)
    kit.cylinder(12.5, DRUM_TOP + 0.9, ATTIC, MARBLE, segments=48)
    kit.cylinder(12.95, ATTIC, GALLERY, MARBLE, segments=48)
    kit.cylinder(13.15, GALLERY, SHELL_BASE, MARBLE, segments=48)


def dome():
    kit.lathe(SHELL + [(0.0, CROWN)], PALE, segments=64)
    kit.ribs(SHELL[:-1], 32, 0.45, 0.2, PALE, start=5.625)
    for k in range(8):
        with kit.frame(turn=45 * k):
            r = shell_radius(43.2)
            kit.openings(kit.Line((-0.75, r + 0.5), (0.75, r + 0.5)), 1, 42.0, 44.4, 0.8, 42.3, 44.0, PALE, VOID, depth=0.35, back=1.2, arch=True)
            kit.box(-0.9, r - 1.0, 44.4, 0.9, r + 0.7, 44.8, PALE)


def lantern():
    kit.cylinder(4.4, CROWN - 0.4, CROWN + 0.9, MARBLE, segments=32)
    base = CROWN + 0.9
    kit.cylinder(2.1, base, LANTERN_TOP, VOID, segments=16)
    kit.openings(kit.Arc(LANTERN_R), 8, base, LANTERN_TOP, 1.4, base + 0.6, 55.0, MARBLE, VOID, depth=0.5, back=0.5, arch=True)
    for k in range(8):
        with kit.frame(turn=45 * k):
            kit.box(-0.45, LANTERN_R - 0.2, base, 0.45, LANTERN_R + 0.6, LANTERN_TOP, MARBLE)
        with kit.frame(turn=22.5 + 45 * k):
            kit.box(-0.3, 3.75, base, 0.3, 4.35, base + 0.8, MARBLE)
            kit.needle(0.0, 4.05, base + 0.8, base + 3.4, 0.3, MARBLE, sides=4)
    kit.cylinder(4.0, LANTERN_TOP, LANTERN_TOP + 0.8, MARBLE, segments=32)
    kit.lathe([(3.5, LANTERN_TOP + 0.8), (3.4, 57.8), (2.8, 59.0), (1.8, 59.8), (0.8, 60.2), (0.5, 60.3)], PALE, segments=24)
    kit.lathe([(0.55, 60.2), (0.7, 60.5), (0.5, 60.9), (0.0, 61.0)], MARBLE, segments=12)
    kit.statue(0.0, 0.0, 60.9, 3.4, COPPER, segments=10)


def spiral(x):
    points = []
    for i in range(29):
        t = i / 28
        a = math.radians(90.0 - 630.0 * t)
        r = ROLL_R - 0.3 - (ROLL_R - 0.75) * t
        points.append((x, ROLL_S + r * math.cos(a), ROLL_Z + r * math.sin(a)))
    return points


def volute(bearing):
    with kit.frame(turn=bearing):
        start = (ROLL_S - 0.5 * ROLL_R, ROLL_Z + 0.866 * ROLL_R)
        top = (13.6, VOLUTE_TOP)
        bend = (14.4, 25.4)
        upper = [
            ((1 - t) ** 2 * start[0] + 2 * (1 - t) * t * bend[0] + t * t * top[0], (1 - t) ** 2 * start[1] + 2 * (1 - t) * t * bend[1] + t * t * top[1])
            for t in (i / 8 for i in range(1, 9))
        ]
        roll = [(ROLL_S + ROLL_R * math.cos(math.radians(a)), ROLL_Z + ROLL_R * math.sin(math.radians(a))) for a in range(-90, 121, 15)]
        slab = [(DRUM_R - 0.2, ROLL_Z - ROLL_R)] + roll + upper + [(DRUM_R - 0.2, VOLUTE_TOP)]
        kit.prism(slab, -0.5, 0.5, MARBLE, axis="x")
        kit.prism(circle(ROLL_S, ROLL_Z, ROLL_R + 0.05, 24), -0.65, 0.65, MARBLE, axis="x", smooth=True)
        kit.prism(circle(ROLL_S, ROLL_Z, 0.45, 10), -0.9, 0.9, MARBLE, axis="x", smooth=True)
        for x in (-0.72, 0.72):
            kit.tube(spiral(x)[::-1], [0.22] * 29, MARBLE, segments=5, cap=True)
        kit.prism(circle(13.9, 28.2, 0.75, 12), -0.6, 0.6, MARBLE, axis="x", smooth=True)
        kit.box(-0.6, DRUM_R - 0.2, VOLUTE_TOP, 0.6, 14.1, VOLUTE_TOP + 0.8, MARBLE)
        kit.statue(0.0, 13.3, VOLUTE_TOP + 0.8, 2.8, MARBLE)


def volutes():
    for k in range(8):
        corner = 22.5 + 45 * k
        with kit.frame(turn=corner):
            kit.prism([(DRUM_R - 0.2, CORNICE - 0.5), (APO / COS - 0.6, CORNICE - 0.5), (APO / COS - 0.6, ROLL_Z - ROLL_R + 0.1), (DRUM_R - 0.2, 23.7)], -2.4, 2.4, MARBLE, axis="x")
        for s in (-1, 1):
            volute(corner + s * VOLUTE_SPREAD)


def presbytery():
    kit.box(-APSE_X, -36.0, 0.0, APSE_X, -18.0, BLOCK_TOP, MARBLE, top=LEAD)
    for s in (-1, 1):
        x = s * APSE_X
        start = 10.0 if s > 0 else 190.0
        kit.cylinder(APSE_R - 1.1, 0.0, APSE_TOP, MARBLE, x=x, y=PY, segments=32)
        kit.openings(kit.Arc(APSE_R, start=start, end=start + 160.0, x=x, y=PY), 5, 0.0, 11.5, 1.5, 4.0, 8.8, MARBLE, VOID, depth=0.6, back=0.5, arch=True)
        kit.openings(kit.Arc(APSE_R, start=start, end=start + 160.0, x=x, y=PY), 5, 11.5, APSE_TOP - 0.8, 1.3, 14.0, 16.6, MARBLE, VOID, depth=0.5, back=0.6)
        kit.cylinder(APSE_R + 0.35, 11.0, 11.6, MARBLE, x=x, y=PY, segments=32)
        kit.cylinder(APSE_R + 0.45, APSE_TOP - 0.8, APSE_TOP, MARBLE, x=x, y=PY, segments=32)
        kit.cap(APSE_R + 0.2, APSE_TOP, 2.8, LEAD, x=x, y=PY, segments=32, steps=4)


def dome2():
    kit.cylinder(6.2, BLOCK_TOP - 0.5, DRUM2_TOP, MARBLE, y=PY, segments=32)
    kit.openings(kit.Arc(DRUM2_R, start=22.5, end=382.5, y=PY), 8, BLOCK_TOP, DRUM2_TOP, 1.5, 26.4, 29.2, MARBLE, VOID, depth=0.6, back=0.8)
    for k in range(8):
        with kit.frame(0.0, PY, turn=22.5 + 45 * k):
            kit.box(-0.5, DRUM2_R - 0.3, BLOCK_TOP, 0.5, DRUM2_R + 0.35, DRUM2_TOP, MARBLE)
    kit.cylinder(8.1, DRUM2_TOP, SHELL2_BASE, MARBLE, y=PY, segments=48)
    shell = shell_profile(SHELL2_R, SHELL2_BASE, CROWN2, EYE2, steps=12)
    kit.lathe(shell + [(0.0, CROWN2)], LEAD, y=PY, segments=48)
    kit.ribs(shell[:-1], 16, 0.5, 0.25, LEAD_SHADE, y=PY, start=11.25)
    kit.cylinder(2.0, CROWN2 - 0.3, CROWN2 + 0.5, MARBLE, y=PY, segments=24)
    base = CROWN2 + 0.5
    kit.cylinder(1.0, base, 44.4, VOID, y=PY, segments=12)
    kit.openings(kit.Arc(1.6, y=PY), 8, base, 44.4, 0.7, base + 0.4, 43.9, MARBLE, VOID, depth=0.3, back=0.3, arch=True)
    kit.cylinder(1.9, 44.4, 44.9, MARBLE, y=PY, segments=24)
    kit.lathe([(1.7, 44.9), (1.6, 45.5), (1.2, 46.1), (0.6, 46.5), (0.0, 46.6)], LEAD, y=PY, segments=24)
    kit.statue(0.0, PY, 46.4, 3.0, COPPER, segments=10)


def tower(s):
    x, y, h = s * TOWER_X, TOWER_Y, TOWER_HALF
    kit.box(x - h, y - h, 0.0, x + h, y + h, SHAFT_TOP, MARBLE)
    for dx in (-1, 1):
        for dy in (-1, 1):
            cx, cy = x + dx * (h - 0.3), y + dy * (h - 0.3)
            kit.box(cx - 0.55, cy - 0.55, BLOCK_TOP, cx + 0.55, cy + 0.55, BELFRY_TOP, MARBLE)
    for z0, z1 in ((BLOCK_TOP - 0.6, BLOCK_TOP), (SHAFT_TOP - 0.6, SHAFT_TOP)):
        kit.box(x - h - 0.4, y - h - 0.4, z0, x + h + 0.4, y + h + 0.4, z1, MARBLE)
    kit.box(x - h + 0.8, y - h + 0.8, SHAFT_TOP, x + h - 0.8, y + h - 0.8, BELFRY_TOP, VOID)
    corners = [(x - h, y - h), (x + h, y - h), (x + h, y + h), (x - h, y + h)]
    for a, b in zip(corners, corners[1:] + corners[:1]):
        kit.openings(kit.Line(b, a), 2, SHAFT_TOP, BELFRY_TOP, 1.1, 35.0, 38.8, MARBLE, VOID, depth=0.5, back=0.4, arch=True)
    kit.box(x - h - 0.45, y - h - 0.45, BELFRY_TOP, x + h + 0.45, y + h + 0.45, BELFRY_TOP + 0.7, MARBLE)
    top = BELFRY_TOP + 0.7
    with kit.frame(x, y, turn=22.5):
        kit.lathe([(2.4 / COS, top), (2.4 / COS, top + 1.6), (2.2 / COS, top + 1.6), (2.2 / COS, top + 1.9)], MARBLE, segments=8, smooth=False)
    kit.lathe([(2.1, top + 1.9), (2.05, top + 2.7), (1.7, top + 3.8), (1.1, top + 4.6), (0.45, top + 5.0), (0.4, top + 5.1)], LEAD, x=x, y=y, segments=24)
    kit.cylinder(0.45, top + 5.0, top + 5.9, MARBLE, x=x, y=y, segments=8)
    kit.lathe([(0.55, top + 5.9), (0.4, top + 6.3), (0.0, top + 6.6)], LEAD, x=x, y=y, segments=8)
    kit.box(x - 0.12, y - 0.12, top + 6.5, x + 0.12, y + 0.12, top + 8.6, MARBLE)
    kit.box(x - 0.12, y - 0.6, top + 7.7, x + 0.12, y + 0.6, top + 7.95, MARBLE)


def rear():
    kit.box(-15.0, -43.8, 0.0, 6.4, -33.0, 17.0, MARBLE)
    kit.hip(-15.0, 6.4, -43.8, -33.0, 17.0, 3.2, LEAD)
    kit.box(-4.3, -48.6, 0.0, 6.6, -43.0, 15.0, MARBLE)
    kit.hip(-4.3, 6.6, -48.6, -43.0, 15.0, 2.4, LEAD)


with kit.frame(0.0, OY):
    podium()
    kit.carve(core, core_cuts)
    core_trim()
    kit.carve(chapel_bodies, chapel_cuts)
    chapel_trim()
    kit.carve(main_body, main_cuts)
    main_trim()
    roof()
    drum()
    dome()
    lantern()
    volutes()
    presbytery()
    dome2()
    for s in (-1, 1):
        tower(s)
    rear()

kit.finish("santa_maria_della_salute")
