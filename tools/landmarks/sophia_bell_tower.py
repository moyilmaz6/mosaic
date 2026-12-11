import math
from contextlib import contextmanager

import kit

FIELD, NICHE, STUCCO, SHADE, GOLD, VOID, PLINTH = "aqua", "aqua_shade", "marble", "marble_shade", "gold", "void", "anthracite"

# Tiers bottom up: (half-width along x, the passage axis; half-width along y; chamfer; foot; wall top; cornice top).
T1 = (9.4, 10.7, 0.0, 0.0, 12.2, 13.3)
T2 = (8.95, 10.3, 0.0, 13.3, 27.0, 28.6)
T3 = (8.15, 9.25, 2.0, 28.6, 38.4, 39.8)
T4 = (7.05, 8.1, 2.0, 39.8, 50.0, 51.4)

RECESS = 0.12
BACK = -0.16
PLINTH_TOP = 0.8
GATE = (4.2, 3.9, 6.0)
BELL2 = (3.4, 15.6, 21.9)
OCULUS = (1.2, 33.8)
BELL4 = (2.6, 42.4, 46.3)

DOME = [
    (0.9, 51.4), (0.93, 52.4), (0.95, 53.4), (0.952, 54.4), (0.93, 55.5), (0.88, 56.5), (0.79, 57.4),
    (0.67, 58.3), (0.56, 59.2), (0.47, 60.1), (0.39, 61.0), (0.32, 61.9), (0.26, 62.8), (0.235, 63.3),
]
CUP = [(2.0, 63.25), (2.15, 63.45), (2.15, 63.65), (0.0, 63.65)]
LANTERN = (1.9, 63.65, 67.0)
BULB = [
    (1.2, 67.35), (1.6, 67.8), (1.85, 68.5), (1.8, 69.2), (1.45, 69.9), (0.95, 70.6), (0.5, 71.2),
    (0.28, 71.7), (0.22, 72.3), (0.0, 72.45),
]
CROSS = (72.2, 76.0, 0.22)


def plan(hx, hy, c=0.0):
    if c <= 0.0:
        return [(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)]
    return [(-hx + c, -hy), (hx - c, -hy), (hx, -hy + c), (hx, hy - c), (hx - c, hy), (-hx + c, hy), (-hx, hy - c), (-hx, -hy + c)]


def rect(u0, u1, z0, z1):
    return [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]


def circle(r, z, sides=24, u=0.0):
    return [(u + r * math.cos(2 * math.pi * i / sides), z + r * math.sin(2 * math.pi * i / sides)) for i in range(sides)]


# Inside: u along the face from its middle, y out of it, z up; n is the outward normal, d the face's distance, half its half-length.
@contextmanager
def face(n, d, half):
    t = (n[1], -n[0])
    a = (n[0] * d - half * t[0], n[1] * d - half * t[1])
    b = (n[0] * d + half * t[0], n[1] * d + half * t[1])
    with kit.side(a, b), kit.frame(x=half):
        yield


# The main faces of a tier: (gate front, outward normal, distance, half-length); the gate fronts face along x.
def mains(tier):
    hx, hy, c = tier[:3]
    return [(True, (1, 0), hx, hy - c), (True, (-1, 0), hx, hy - c), (False, (0, 1), hy, hx - c), (False, (0, -1), hy, hx - c)]


def chamfers(tier):
    hx, hy, c = tier[:3]
    s = math.sqrt(0.5)
    out = []
    for sx in (-1, 1):
        for sy in (-1, 1):
            mid = (sx * (hx - c / 2), sy * (hy - c / 2))
            out.append(((sx * s, sy * s), mid[0] * sx * s + mid[1] * sy * s, c * s))
    return out


def body(tier):
    hx, hy, c, foot, top = tier[:5]
    kit.prism(plan(hx, hy, c), foot - 0.05 if foot else 0.0, top, STUCCO)


# A through cut along the face's normal, the arch outline in the face: a passage or a bell opening seen through the tier.
def through(tier, along_x, width, sill, spring):
    hx, hy = tier[:2]
    n, d, half = ((1, 0), hx, hy) if along_x else ((0, 1), hy, hx)
    with face(n, d, half):
        kit.prism(kit.opening(width, sill, spring, spring + width / 2, steps=8), -(2 * d + 0.5), 0.8, SHADE, axis="y")


def field(u0, u1, z0, z1):
    kit.hole(rect(u0, u1, z0, z1), RECESS, STUCCO, FIELD)


def niche(u, w, z0, z1, depth=0.4, back=NICHE):
    kit.hole(rect(u - w / 2, u + w / 2, z0, z1), depth, SHADE, back)


def base_course(tier, height=0.6, out=0.15):
    foot = tier[3]
    kit.prism(kit.offset(plan(*tier[:3]), out), foot - 0.01, foot + height, STUCCO)


def frieze(tier, z0, z1, out=0.08):
    kit.prism(kit.offset(plan(*tier[:3]), out), z0, z1, STUCCO)


def cornice(tier, z, steps):
    points = plan(*tier[:3])
    for i, (z1, out) in enumerate(steps):
        kit.prism(kit.offset(points, out), z - 0.01, z1, STUCCO, cap=SHADE if i == len(steps) - 1 else None)
        z = z1


def pilaster(u, w, z0, z1, out=0.3):
    kit.relief(u - w / 2, u + w / 2, z0, z1, out, STUCCO)


# An arch's band in a face: jambs from z0 and the archivolt round an opening `width` wide springing at `spring`.
def archivolt(width, z0, spring, band, proud):
    b, crown = width / 2, spring + width / 2
    inner = kit.opening(width, z0, spring, crown, steps=8)[2:]
    outer = kit.opening(width + 2 * band, z0, spring, crown + band, steps=8)[2:]
    points = [(-b - band, z0), (-b, z0)] + inner[::-1] + [(b, z0), (b + band, z0)] + outer
    kit.prism(points, BACK, proud, STUCCO, axis="y")


def hood(u, w, z, rise=0.7, proud=0.4):
    kit.prism([(u - w / 2, z), (u + w / 2, z), (u, z + rise)], BACK, proud, STUCCO, axis="y")


def framed(u, w, z0, z1, band=0.3, proud=0.15):
    kit.surround(rect(u - w / 2, u + w / 2, z0, z1), band, proud, STUCCO, back=BACK)


def ring(r, z, band, proud, u=0.0):
    kit.surround(circle(r, z, 24, u), band, proud, STUCCO, back=BACK)


# A chain of stucco lozenges down a field: the white scrollwork that fills the turquoise.
def lozenges(u, w, z0, z1, proud=0.1):
    lw, lh = min(0.6 * w, 1.1), min(1.1, 1.8 * w)
    count = max(1, round((z1 - z0) / (lh + 0.4)))
    pitch = (z1 - z0) / count
    for i in range(count):
        zc = z0 + pitch * (i + 0.5)
        kit.prism([(u, zc - lh / 2), (u + lw / 2, zc), (u, zc + lh / 2), (u - lw / 2, zc)], BACK, proud, STUCCO, axis="y")


def first_cuts():
    width, spring, _ = GATE
    through(T1, True, width, -0.5, spring)
    for gate, n, d, half in mains(T1):
        bay = (3.9 + half - 2.7) / 2
        with face(n, d, half):
            for s in (-1, 1):
                field(s * 3.9, s * (half - 2.7), 1.2, 11.0)
                niche(s * bay, 1.3, 2.4, 5.6)
                niche(s * bay, 1.0, 8.6, 10.0, 0.5, VOID)
            if gate:
                field(-2.7, 2.7, 6.7, 11.0)
                kit.hole(circle(0.5, 10.4, 16), 0.5, SHADE, VOID)
                niche(0.0, 1.4, 7.4, 9.0, 0.3)
            else:
                field(-2.7, 2.7, 1.2, 11.0)
                niche(0.0, 1.6, 2.4, 6.2)
                niche(0.0, 1.2, 8.4, 10.2, 0.5, VOID)


def first():
    kit.carve(lambda: body(T1), first_cuts)
    kit.prism(kit.offset(plan(*T1[:3]), 0.12), 0.0, PLINTH_TOP, PLINTH)
    width, spring, crown = GATE
    top = T1[4]
    for gate, n, d, half in mains(T1):
        bay = (3.9 + half - 2.7) / 2
        with face(n, d, half):
            for s in (-1, 1):
                pilaster(s * (half - 0.75), 1.5, PLINTH_TOP, top)
                pilaster(s * (half - 2.2), 1.0, PLINTH_TOP, top)
                pilaster(s * 3.3, 1.2, PLINTH_TOP, top)
                framed(s * bay, 1.3, 2.4, 5.6)
                hood(s * bay, 2.4, 5.9)
                framed(s * bay, 1.0, 8.6, 10.0, 0.25)
                kit.relief(s * bay - 0.9, s * bay + 0.9, 10.3, 10.6, 0.3, STUCCO, bottom=True)
                lozenges(s * bay, 0.9, 6.7, 8.3)
            if gate:
                archivolt(width, 0.0, spring, 0.5, 0.25)
                for s in (-1, 1):
                    kit.prism([(s * 2.6, 6.6), (s * 0.95, 7.7), (s * 0.95, 8.2), (s * 2.6, 7.1)], BACK, 0.45, STUCCO, axis="y")
                    lozenges(s * 1.9, 0.8, 8.4, 10.8)
                framed(0.0, 1.4, 7.4, 9.0, 0.3, 0.2)
                hood(0.0, 2.2, 9.2, 0.35)
                ring(0.5, 10.4, 0.3, 0.2)
                kit.relief(-0.4, 0.4, crown + 0.1, 6.7, 0.35, STUCCO)
            else:
                framed(0.0, 1.6, 2.4, 6.2, 0.35, 0.2)
                hood(0.0, 2.8, 6.5, 0.8)
                framed(0.0, 1.2, 8.4, 10.2, 0.3, 0.2)
                kit.relief(-1.0, 1.0, 10.5, 10.8, 0.3, STUCCO, bottom=True)
                for s in (-1, 1):
                    lozenges(s * 1.75, 0.8, 1.6, 10.6)
    frieze(T1, 11.3, top)
    cornice(T1, top, [(12.6, 0.25), (13.0, 0.55), (13.3, 0.75)])


def second_cuts():
    width, sill, spring = BELL2
    through(T2, True, width, sill, spring)
    through(T2, False, width, sill, spring)
    for gate, n, d, half in mains(T2):
        bay = (3.3 + half - 2.7) / 2
        with face(n, d, half):
            field(-2.2, 2.2, 21.9, 26.0)
            for s in (-1, 1):
                field(s * 3.3, s * (half - 2.7), 14.4, 26.0)
                niche(s * bay, 1.5, 17.6, 20.8)


def second():
    kit.carve(lambda: body(T2), second_cuts)
    base_course(T2, 0.8)
    width, sill, spring = BELL2
    crown = spring + width / 2
    foot, top = T2[3] + 0.8, T2[4]
    for gate, n, d, half in mains(T2):
        bay = (3.3 + half - 2.7) / 2
        with face(n, d, half):
            for s in (-1, 1):
                pilaster(s * (half - 0.75), 1.5, foot, top)
                pilaster(s * (half - 2.2), 1.0, foot, top)
                pilaster(s * 2.75, 1.1, foot, top, 0.35)
                framed(s * bay, 1.5, 17.6, 20.8)
                kit.prism(kit.segmental(s * bay - 1.25, s * bay + 1.25, 21.1, 0.6), BACK, 0.4, STUCCO, axis="y")
                framed(s * bay, 1.6, 15.1, 16.3, 0.25)
                framed(s * bay, 1.2, 23.0, 25.6, 0.25)
                for a, b in ((3.3, bay - 1.05), (bay + 1.05, half - 2.7)):
                    if b - a >= 0.7:
                        lozenges(s * (a + b) / 2, b - a - 0.2, 14.8, 25.6)
            archivolt(width, sill, spring, 0.5, 0.25)
            kit.relief(-0.5, 0.5, crown + 0.2, top, 0.3, STUCCO)
            kit.box(-width / 2, -0.35, sill, width / 2, -0.15, sill + 1.3, PLINTH)
            kit.relief(-width / 2 - 0.6, width / 2 + 0.6, sill - 0.35, sill, 0.3, STUCCO, bottom=True)
    frieze(T2, 26.2, 27.8, 0.1)
    cornice(T2, 27.8, [(28.1, 0.4), (28.6, 0.8)])


def third_cuts():
    r, z = OCULUS
    for gate, n, d, half in mains(T3):
        with face(n, d, half):
            field(-2.35, 2.35, 29.4, 37.4)
            kit.hole(circle(r, z), 1.2, SHADE, VOID)
            for s in (-1, 1):
                field(s * 3.15, s * (half - 1.1), 29.4, 37.4)
    for n, d, half in chamfers(T3):
        with face(n, d, half):
            field(-1.0, 1.0, 29.4, 37.4)


def third():
    kit.carve(lambda: body(T3), third_cuts)
    base_course(T3)
    r, z = OCULUS
    foot, top = T3[3] + 0.6, T3[4]
    for gate, n, d, half in mains(T3):
        bay = (3.15 + half - 1.1) / 2
        with face(n, d, half):
            ring(r, z, 0.45, 0.25)
            kit.relief(-0.6, 0.6, z + r + 0.45, z + r + 1.4, 0.3, STUCCO)
            kit.relief(-0.6, 0.6, z - r - 1.4, z - r - 0.45, 0.3, STUCCO)
            for s in (-1, 1):
                pilaster(s * (half - 0.55), 1.1, foot, top)
                pilaster(s * 2.75, 0.8, foot, top)
                lozenges(s * bay, half - 4.45, 29.8, 37.0)
                lozenges(s * 1.75, 0.8, 29.8, 37.0)
    for n, d, half in chamfers(T3):
        with face(n, d, half):
            lozenges(0.0, 1.4, 29.8, 37.0)
    frieze(T3, 37.6, top)
    cornice(T3, top, [(38.8, 0.15), (39.3, 0.45), (39.8, 0.75)])


def fourth_cuts():
    width, sill, spring = BELL4
    through(T4, True, width, sill, spring)
    through(T4, False, width, sill, spring)
    for gate, n, d, half in mains(T4):
        with face(n, d, half):
            field(-1.95, 1.95, 41.0, 49.0)
            for s in (-1, 1):
                field(s * 2.65, s * (half - 0.8), 41.0, 49.0)
    for n, d, half in chamfers(T4):
        with face(n, d, half):
            field(-1.0, 1.0, 41.0, 49.0)


def fourth():
    kit.carve(lambda: body(T4), fourth_cuts)
    base_course(T4)
    width, sill, spring = BELL4
    crown = spring + width / 2
    foot, top = T4[3] + 0.6, T4[4]
    for gate, n, d, half in mains(T4):
        bay = (2.65 + half - 0.8) / 2
        with face(n, d, half):
            archivolt(width, sill, spring, 0.4, 0.25)
            kit.relief(-width / 2 - 0.5, width / 2 + 0.5, sill - 0.35, sill, 0.3, STUCCO, bottom=True)
            kit.relief(-0.4, 0.4, crown + 0.15, top, 0.3, STUCCO)
            for s in (-1, 1):
                pilaster(s * (half - 0.4), 0.8, foot, top)
                pilaster(s * 2.3, 0.7, foot, top)
                lozenges(s * bay, half - 3.65, 41.4, 48.6)
    for n, d, half in chamfers(T4):
        with face(n, d, half):
            lozenges(0.0, 1.4, 41.4, 48.6)
    frieze(T4, 49.2, top)
    cornice(T4, top, [(50.4, 0.15), (50.9, 0.5), (51.4, 0.85)])


def dome():
    hx, hy, c = T4[:3]
    kit.lathe([(f * (hx + hy) / 2, z) for f, z in DOME] + [(0.0, DOME[-1][1])], GOLD, segments=48)
    kit.lathe(CUP, GOLD, segments=24)
    r, z0, z1 = LANTERN
    lantern = kit.Polygon(r / math.cos(math.radians(22.5)), 8, start=22.5)
    kit.openings(lantern, 8, z0, z1, 0.8, z0 + 0.3, z1 - 0.3, GOLD, VOID, depth=0.3, back=0.6, arch=True)
    kit.prism(kit.trace(kit.Polygon((r + 0.3) / math.cos(math.radians(22.5)), 8, start=22.5)), z1 - 0.01, BULB[0][1], GOLD)
    kit.lathe(BULB, GOLD, segments=24)
    z0, z1, h = CROSS
    kit.box(-h, -h, z0, h, h, z1, GOLD)
    kit.box(-h, -1.1, 74.7, h, 1.1, 75.15, GOLD)
    kit.box(-h, -0.55, 75.5, h, 0.55, 75.85, GOLD)
    kit.prism([(-0.75, 73.45), (0.75, 73.95), (0.75, 74.35), (-0.75, 73.85)], -h, h, GOLD, axis="x")


first()
second()
third()
fourth()
dome()

kit.finish("sophia_bell_tower", cell=3.0)
