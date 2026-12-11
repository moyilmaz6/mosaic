import math

import kit

STONE, SHADE, GLASS, VOID, ROOF, GILT = "travertine", "travertine_shade", "glass", "void", "granite", "gilt"

BASEMENT, FLOOR, FLOOR_TOP, ENT, CORNICE, PARAPET = 4.3, 12.0, 13.3, 20.0, 23.0, 25.4

# The palace's plan (OpenStreetMap, cleaned), walked clockwise from the sea front's west corner.
OUTLINE = [
    (-32.1, 20.4), (-18.2, 20.4), (-18.2, 23.5), (-6.3, 23.5), (-6.3, 20.4), (5.9, 20.4), (5.9, 23.5), (17.7, 23.5),
    (17.7, 20.4), (31.4, 20.4), (31.4, 9.4), (36.7, 9.4), (36.7, -11.8), (31.4, -11.8), (31.4, -20.2), (14.0, -20.2),
    (14.0, -22.9), (5.6, -22.9), (5.6, -20.2), (-6.6, -20.2), (-6.6, -22.9), (-15.0, -22.9), (-15.0, -20.2),
    (-32.1, -20.2), (-32.1, -11.8), (-37.5, -11.8), (-37.5, 9.4), (-32.1, 9.4),
]

KINDS = [
    "end", "return", "proj", "return", "centre", "return", "proj", "return", "end", "flank", "return", "side", "return",
    "flank", "end", "return", "proj", "return", "back", "return", "proj", "return", "end", "flank", "return", "side",
    "return", "flank",
]

FACES = [(OUTLINE[i], OUTLINE[(i + 1) % len(OUTLINE)], kind) for i, kind in enumerate(KINDS)]
DRESSED = {"end", "proj", "centre", "side", "flank", "back"}


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def arched(u, width, sill, crown):
    return kit.opening(width, sill, crown - width / 2, crown, u=u)


def square(u, width, sill, head):
    return kit.opening(width, sill, head, head, u=u)


# One bay group round u: an arched window between two square ones above, a lunette window between two below, a basement window.
def group(u, flanks=True):
    out = [(arched(u, 2.4, 13.9, 19.6), "arch"), (square(u, 2.4, 4.8, 9.0), "lunette"), (square(u, 1.6, 1.3, 3.1), "base")]
    if flanks:
        for s in (-3.0, 3.0):
            out += [(square(u + s, 1.4, 14.2, 18.4), "plain"), (square(u + s, 1.4, 5.0, 8.8), "plain")]
    return out


def windows(kind, length):
    mid = length / 2
    if kind in ("end", "proj"):
        return group(mid, flanks=length > 7.5)
    if kind == "flank":
        return group(mid, flanks=length > 9.0)
    if kind == "side":
        return group(mid) + group(mid - 7.0, flanks=False) + group(mid + 7.0, flanks=False)
    if kind == "centre":
        return [(arched(mid + s, 2.0, 13.9, 19.4), "arch") for s in (-3.7, 0.0, 3.7)] + [
            (arched(mid + s, 2.2, BASEMENT, 9.6), "door") for s in (-3.7, 0.0, 3.7)
        ]
    if kind == "back":
        return [(arched(mid + s, 2.0, 13.9, 19.4), "arch") for s in (-3.7, 0.0, 3.7)] + [
            (arched(mid, 2.6, 0.0, 6.0), "door")
        ] + [(square(mid + s, 1.4, 5.1, 8.7), "plain") for s in (-3.7, 3.7)]
    return []


def body():
    kit.prism(OUTLINE, 0.0, CORNICE + 0.1, STONE, cap=ROOF)
    kit.prism(kit.offset(OUTLINE, 0.3), 0.0, BASEMENT, STONE)
    pavilion_body()


def cuts():
    for a, b, kind in FACES:
        with kit.side(a, b) as length:
            for outline, role in windows(kind, length):
                if role == "door":
                    kit.hole(outline, 1.6, SHADE, VOID)
                elif role == "base":
                    kit.hole(outline, 0.9, SHADE, VOID)
                else:
                    kit.hole(outline, 0.6, SHADE, GLASS)
    pavilion_cuts()


def column(u, z0, z1, r=0.36):
    kit.relief(u - 0.5, u + 0.5, z0, z0 + 0.5, 0.95, STONE)
    kit.cylinder(r, z0 + 0.5, z1 - 0.6, STONE, x=u, y=0.25, segments=10)
    kit.relief(u - 0.55, u + 0.55, z1 - 0.6, z1, 1.0, STONE, bottom=True)


def dressing():
    for a, b, kind in FACES:
        if kind not in DRESSED:
            continue
        with kit.side(a, b) as length:
            for u in (0.55, 1.45, length - 1.45, length - 0.55):
                column(u, BASEMENT + 0.4, FLOOR)
                column(u, FLOOR_TOP, ENT)
            for outline, role in windows(kind, length):
                if role in ("base", "door"):
                    continue
                kit.surround(outline, 0.28, 0.18, STONE)
                if role == "lunette":
                    u = (outline[0][0] + outline[1][0]) / 2
                    kit.relief(u - 1.6, u + 1.6, 9.0, 9.3, 0.45, STONE, bottom=True)
                    kit.prism(kit.segmental(u - 1.3, u + 1.3, 9.3, 1.3, steps=8), -0.05, 0.3, SHADE, axis="y")
                    kit.prism(
                        kit.segmental(u - 1.5, u + 1.5, 9.3, 1.5, steps=8)[::-1] + kit.segmental(u - 1.3, u + 1.3, 9.3, 1.3, steps=8),
                        -0.05, 0.45, STONE, axis="y",
                    )
                if role == "arch":
                    u = (outline[0][0] + outline[1][0]) / 2
                    kit.relief(u - 0.35, u + 0.35, 19.1, 20.0, 0.4, STONE, bottom=True)


def courses():
    kit.prism(kit.offset(OUTLINE, 0.5), BASEMENT, BASEMENT + 0.4, STONE)
    kit.prism(kit.offset(OUTLINE, 0.55), FLOOR, FLOOR_TOP, STONE)
    kit.prism(kit.offset(OUTLINE, 0.3), ENT, CORNICE - 0.6, STONE)
    kit.prism(kit.offset(OUTLINE, 0.95), CORNICE - 0.6, CORNICE, STONE)


def parapet():
    loop = kit.Loop(OUTLINE)
    kit.wall(loop, CORNICE, CORNICE + 0.45, 0.7, STONE, offset=0.2)
    kit.wall(loop, CORNICE + 0.45, PARAPET - 0.3, 0.3, SHADE, offset=-0.05)
    kit.wall(loop, PARAPET - 0.3, PARAPET, 0.75, STONE, offset=0.25)
    for a, b, kind in FACES:
        if kind not in DRESSED:
            continue
        with kit.side(a, b) as length:
            for u0, u1 in ((-0.4, 0.6), (length - 0.6, length + 0.4)):
                kit.box(u0, -0.5, CORNICE + 0.45, u1, 0.3, PARAPET + 0.35, STONE)
            if kind in ("end", "side"):
                mid = length / 2
                crest = kit.segmental(mid - 1.6, mid + 1.6, PARAPET, 1.1, steps=8)
                kit.prism(crest, -0.45, 0.25, STONE, axis="y")


# The quay wall, its two water gates and the two sea pavilions, symmetric about the palace as photographed from the water.
CX = -0.3
QUAY = ((CX - 91.0, 31.5), (CX + 91.0, 30.9))
GATES = (CX - 54.0, CX + 54.0)
KIOSK, WING, KIOSK_DEPTH, WING_DEPTH = 3.8, 3.2, 9.0, 7.0
WALL, KIOSK_TOP, WING_TOP = 2.3, 5.4, 4.6


def quay_y(x):
    (x0, y0), (x1, y1) = QUAY
    return y0 + (y1 - y0) * (x - x0) / (x1 - x0)


def pavilion_frames():
    for x, _ in QUAY:
        yield kit.frame(x, quay_y(x))


def pavilion_body():
    for place in pavilion_frames():
        with place:
            kit.box(-KIOSK, -KIOSK_DEPTH, 0.0, KIOSK, 0.0, KIOSK_TOP, STONE)
            for s in (-1, 1):
                kit.box(min(s * KIOSK, s * (KIOSK + WING)), -WING_DEPTH, 0.0, max(s * KIOSK, s * (KIOSK + WING)), 0.0, WING_TOP, STONE, top=ROOF)


# The kiosk's windows and the wings' arches, each face as (a, b, openings, back) in the pavilion's frame.
def pavilion_faces():
    k, w, d, e = KIOSK, KIOSK + WING, KIOSK_DEPTH, WING_DEPTH
    windows = lambda n: [arched(n / 2, 1.8, 0.9, 4.4)] + [arched(n / 2 + s, 1.0, 1.4, 3.9) for s in (-2.0, 2.0)]
    arch = lambda n: [arched(n / 2, 2.2, 0.0, 3.7)]
    return [
        ((-k, 0.0), (k, 0.0), windows, GLASS),
        ((k, -d), (-k, -d), windows, GLASS),
        ((k, -e), (k, -d), lambda n: [arched(n / 2, 1.0, 1.4, 3.9)], GLASS),
        ((-k, -d), (-k, -e), lambda n: [arched(n / 2, 1.0, 1.4, 3.9)], GLASS),
        ((-w, 0.0), (-k, 0.0), arch, VOID),
        ((k, 0.0), (w, 0.0), arch, VOID),
        ((w, 0.0), (w, -e), lambda n: [arched(n / 2 + s, 2.2, 0.0, 3.7) for s in (-1.7, 1.7)], VOID),
        ((-w, -e), (-w, 0.0), lambda n: [arched(n / 2 + s, 2.2, 0.0, 3.7) for s in (-1.7, 1.7)], VOID),
        ((w, -e), (k, -e), arch, VOID),
        ((-k, -e), (-w, -e), arch, VOID),
    ]


def pavilion_cuts():
    for place in pavilion_frames():
        with place:
            for a, b, openings, back in pavilion_faces():
                with kit.side(a, b) as length:
                    for outline in openings(length):
                        kit.hole(outline, 0.6 if back == GLASS else 1.8, SHADE, back)


def ogee(u, z, half, rise):
    right = [(u + half, z), (u + half, z + 0.25 * rise), (u + 0.8 * half, z + 0.5 * rise), (u + 0.4 * half, z + 0.68 * rise),
             (u + 0.15 * half, z + 0.82 * rise), (u, z + rise)]
    return right + [(2 * u - p, q) for p, q in reversed(right[:-1])]


def pavilion_dress():
    k, w, d, e = KIOSK, KIOSK + WING, KIOSK_DEPTH, WING_DEPTH
    for place in pavilion_frames():
        with place:
            kit.prism(kit.offset(rect(-k, -d, k, 0.0), 0.4), KIOSK_TOP, KIOSK_TOP + 0.5, STONE)
            for a, b in (((-k, 0.0), (k, 0.0)), ((k, -d), (-k, -d)), ((k, 0.0), (k, -d)), ((-k, -d), (-k, 0.0))):
                with kit.side(a, b) as length:
                    kit.prism(ogee(length / 2, KIOSK_TOP, 1.9, 2.1), -0.6, 0.55, STONE, axis="y")
                    kit.prism([(length / 2 + 0.55 * math.cos(t), KIOSK_TOP + 1.0 + 0.55 * math.sin(t)) for t in
                               (2 * math.pi * i / 12 for i in range(12))], 0.5, 0.65, SHADE, axis="y")
            for s in (-1, 1):
                for a, b in (((s * k, 0.0), (s * w, 0.0)), ((s * w, 0.0), (s * w, -e))):
                    a, b = (a, b) if s > 0 else (b, a)
                    with kit.side(a, b) as length:
                        for u in ([length / 2] if abs(length - WING) < 0.1 else [length / 2 - 1.7, length / 2 + 1.7]):
                            kit.prism(kit.segmental(u - 1.55, u + 1.55, WING_TOP, 1.4, steps=8), -0.4, 0.3, STONE, axis="y")
            rings = []
            for i in range(11):
                t = i / 10
                s = (1.0 - t) ** 2.6
                half = (k + 0.6) * s + 0.25, (d / 2 + 0.6) * s + 0.25
                rings.append((KIOSK_TOP + 0.5 + 4.6 * t, rect(-half[0], -d / 2 - half[1], half[0], -d / 2 + half[1])))
            kit.loft(rings, ROOF, smooth=False, cap=ROOF)
            kit.needle(0.0, -d / 2, KIOSK_TOP + 5.1, KIOSK_TOP + 6.4, 0.3, ROOF, sides=8)
            kit.alem(0.0, -d / 2, KIOSK_TOP + 6.2, 0.9, GILT)


def quay():
    a, b = QUAY[0][0] + KIOSK + WING, QUAY[1][0] - KIOSK - WING
    for x0, x1 in kit.spans(a, b, [(g - 2.5, g + 2.5) for g in GATES]):
        with kit.side((x0, quay_y(x0)), (x1, quay_y(x1))) as length:
            kit.box(0.0, -0.8, 0.0, length, 0.0, 0.7, STONE)
            kit.box(0.0, -0.65, 0.7, length, -0.15, WALL - 0.35, SHADE)
            kit.box(0.0, -0.85, WALL - 0.35, length, 0.05, WALL, STONE)
            n = max(1, round(length / 6.0))
            for k in range(n + 1):
                u = min(max(length * k / n, 0.45), length - 0.45)
                kit.box(u - 0.45, -0.9, 0.0, u + 0.45, 0.1, WALL + 0.6, STONE)
    for g in GATES:
        with kit.side((g - 2.5, quay_y(g - 2.5)), (g + 2.5, quay_y(g + 2.5))):
            for u0, u1 in ((0.0, 1.3), (3.7, 5.0)):
                kit.box(u0, -1.7, 0.0, u1, 0.3, 4.4, STONE)
                for u in (u0 + 0.35, u1 - 0.35):
                    kit.cylinder(0.3, 0.4, 4.2, STONE, x=u, y=0.35, segments=8)
            kit.box(1.3, -0.8, 0.0, 3.7, -0.6, 4.0, VOID)
            kit.box(-0.1, -1.8, 4.4, 5.1, 0.6, 5.1, STONE)
            kit.box(-0.3, -2.0, 5.1, 5.3, 0.8, 5.4, STONE)
            kit.prism(ogee(2.5, 5.4, 1.0, 1.3), -0.8, -0.4, GILT, axis="y")
            for u in (0.0, 5.0):
                kit.needle(u, -0.7, 5.4, 6.3, 0.35, STONE, sides=6)


# A flight of n steps falling from z_top at a to z_bottom along the unit plan vector `toward`, `width` across.
def flight(a, toward, n, z_top, tread, width, z_bottom=0.0):
    dx, dy = toward
    px, py = -dy * width / 2, dx * width / 2
    for j in range(1, n):
        s0, s1 = (j - 1) * tread, j * tread
        corners = [(a[0] + dx * s + px * w, a[1] + dy * s + py * w) for s, w in ((s0, -1), (s1, -1), (s1, 1), (s0, 1))]
        kit.prism(corners, 0.0, z_top - j * (z_top - z_bottom) / n, STONE)


# The sea porch's paired columns and balcony, and the double stair: one wide flight to a landing that branches both ways.
def porch():
    x0, x1, wall, front = -6.3, 5.9, 20.4, 23.5
    mid = (x0 + x1) / 2
    half = (x1 - x0) / 2 - 0.7
    landing, middle, rise, tread = front + 0.8, BASEMENT / 2, 0.215, 0.3
    n = round(middle / rise)
    lower = landing + (n - 1) * tread
    kit.box(x0, wall, 0.0, x1, landing, BASEMENT, STONE)
    flight((mid, landing), (0.0, 1.0), n, BASEMENT, tread, 2 * half, middle)
    kit.box(mid - half, lower, 0.0, mid + half, lower + 2.2, middle, STONE)
    for s in (-1, 1):
        flight((mid + s * half, lower + 1.1), (s, 0.0), n, middle, tread, 2.2)
        a, b = (mid + s * half, mid + s * (half + 0.7))
        kit.prism([(landing, 0.0), (lower, 0.0), (lower, middle + 0.8), (landing, BASEMENT + 0.8)], min(a, b), max(a, b), STONE, axis="x")
        kit.box(min(a, b) - 0.3, landing - 1.6, BASEMENT, max(a, b) + 0.3, landing, BASEMENT + 1.4, STONE)
    for s in (-2.3, -1.4, 1.4, 2.3):
        kit.box(mid + s - 0.55, 22.15, BASEMENT, mid + s + 0.55, 23.25, BASEMENT + 0.5, STONE)
        kit.cylinder(0.42, BASEMENT + 0.5, 10.4, STONE, x=mid + s, y=22.7, segments=12)
        kit.box(mid + s - 0.6, 22.1, 10.4, mid + s + 0.6, 23.3, 11.0, STONE)
    kit.box(x0, 21.6, 11.0, x1, front, FLOOR, STONE)
    kit.box(x0, wall, FLOOR, x1, front + 0.55, FLOOR_TOP, STONE)
    with kit.side((x0, front + 0.55), (x1, front + 0.55)) as length:
        kit.box(0.0, -0.5, FLOOR_TOP, length, 0.0, FLOOR_TOP + 0.25, STONE)
        kit.box(0.0, -0.4, FLOOR_TOP + 0.25, length, -0.1, FLOOR_TOP + 0.9, SHADE)
        kit.box(0.0, -0.55, FLOOR_TOP + 0.9, length, 0.05, FLOOR_TOP + 1.15, STONE)


# A low hip behind the parapet crossed by three gables whose stone ends show above it on both fronts.
def roof():
    kit.hip(-30.6, 29.9, -18.7, 18.9, CORNICE + 0.1, 3.2, ROOF)
    for x in (-19.2, -0.2, 18.8):
        kit.gable(x - 5.6, x + 5.6, -16.6, 0.0, CORNICE + 0.1, 4.6, STONE, ROOF)
        kit.gable(x - 5.6, x + 5.6, 0.0, 17.0, CORNICE + 0.1, 4.6, STONE, ROOF, front=STONE)


kit.carve(body, cuts)
dressing()
courses()
parapet()
roof()
porch()
quay()
pavilion_dress()

kit.finish("beylerbeyi_palace")
