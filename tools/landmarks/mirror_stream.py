import math

import kit

WHITE, WHITE_SHADE, GRANITE, PAVING, WATER, LEAD, SPIRE = "marble", "marble_shade", "piperno", "granite", "seat_blue", "lead", "steel"

TERRACE = 1.0
CENTRE = (1.88, -0.52)
HALF, PIER, HOOD = 1.88, 0.94, 0.7
IMPOST, IMPOST_BAND, PLINTH = 3.72, 0.33, 0.35
TIER_2 = (1.12, 0.42, 0.62, 5.45, 0.15)
TIER_3 = (0.92, 0.32, 0.36, 6.4, 0.32)
CORNICE, CORNICE_R, DOME_RISE = 7.22, 1.0, 0.36
FINIAL = [(0.13, 0.0), (0.13, 0.12), (0.2, 0.24), (0.24, 0.4), (0.2, 0.56), (0.1, 0.68), (0.1, 0.76), (0.16, 0.82), (0.0, 2.4)]

PLATFORM = [
    (0.0, -2.37), (-0.83, -3.66), (-3.73, -6.56), (-1.66, -8.69), (-0.73, -8.76), (-0.73, -6.7), (1.82, -6.7),
    (1.82, -8.88), (3.74, -8.97), (3.76, -2.37), (3.78, 1.33), (3.78, 7.96), (1.86, 7.84), (1.86, 7.3), (-0.68, 7.3),
    (-0.68, 7.68), (-1.61, 7.61), (-3.67, 5.47), (-0.73, 2.59), (0.0, 1.33), (0.0, 0.18), (0.5, 0.18), (0.5, -1.22),
    (0.0, -1.22),
]
FLIGHTS = [(-0.73, 1.82, -6.7, -9.7), (-0.68, 1.86, 7.3, 10.3)]
RISERS = 6
RAILS = [
    [(0.0, -2.37), (-0.83, -3.66), (-3.73, -6.56), (-1.66, -8.69), (-0.73, -8.76)],
    [(0.0, 1.33), (-0.73, 2.59), (-3.67, 5.47), (-1.61, 7.61), (-0.68, 7.68)],
    [(3.76, -2.37), (3.74, -8.97), (1.82, -8.88)],
    [(3.78, 1.33), (3.78, 7.96), (1.86, 7.84)],
]
NICHE = (0.0, 0.5, -1.22, 0.18)
BASIN = ((0.0, -0.52), 1.08)

POOL_EDGE = [
    (3.78, 7.96), (4.99, 8.62), (5.44, 9.19), (5.87, 9.69), (6.39, 10.15), (6.95, 10.52), (8.08, 11.14), (9.32, 11.55),
    (10.65, 11.82), (11.7, 11.73), (12.64, 11.49), (12.94, 11.35), (13.13, 11.15), (13.32, 10.91), (13.43, 10.59),
    (13.45, 10.35), (13.43, 10.11), (13.24, 9.47), (13.13, 8.87), (13.16, 8.3), (13.32, 7.76), (13.63, 7.11),
    (13.91, 6.78), (14.37, 6.47), (15.02, 6.2), (15.5, 6.05), (16.16, 6.03), (18.06, 6.51), (20.24, 6.98),
    (21.41, 7.07), (22.49, 7.02), (23.69, 6.7), (24.62, 6.32), (25.72, 6.03), (27.06, 5.91), (28.37, 5.9), (29.46, 6.0),
    (30.15, 6.18), (30.74, 6.42), (31.36, 6.57), (31.9, 6.68), (32.98, 6.7), (34.01, 6.68), (34.82, 6.46),
    (35.76, 6.11), (36.29, 5.87), (36.83, 5.52), (37.28, 5.2), (37.72, 4.86), (38.15, 4.49), (38.64, 3.94),
    (39.02, 3.37), (39.4, 2.73), (39.67, 2.09), (39.96, 1.27), (40.07, 0.41), (40.04, -0.57), (39.99, -1.18),
    (39.73, -1.99), (39.56, -2.48), (39.32, -2.96), (38.96, -3.51), (38.57, -4.05), (38.13, -4.51), (37.63, -4.87),
    (37.11, -5.15), (36.67, -5.36), (35.76, -5.59), (35.24, -5.68), (34.68, -5.71), (34.12, -5.79), (33.51, -5.74),
    (33.14, -5.67), (32.84, -5.52), (32.55, -5.35), (32.29, -5.12), (31.99, -4.88), (31.48, -4.6), (30.66, -4.31),
    (29.63, -4.0), (28.03, -3.68), (25.0, -3.76), (22.43, -4.43), (21.36, -5.04), (20.32, -5.83), (19.56, -6.63),
    (18.93, -7.69), (18.06, -8.74), (17.59, -9.17), (17.0, -9.49), (16.45, -9.79), (15.88, -9.99), (15.09, -10.18),
    (14.23, -10.26), (13.06, -10.36), (10.81, -10.14), (8.57, -9.61), (5.26, -8.66), (3.74, -8.97),
]
POOL_RIM = (0.35, 0.45)


def half_disc(r, z, steps=20):
    return [(-r, z - 0.02)] + [(-r * math.cos(math.pi * i / steps), z + r * math.sin(math.pi * i / steps)) for i in range(steps + 1)] + [(r, z - 0.02)]


def faces(half):
    return [((-half, -half), (-half, half)), ((-half, half), (half, half)), ((half, half), (half, -half)), ((half, -half), (-half, -half))]


def tunnels(half, width, sill, spring):
    outline = kit.opening(width, sill, spring, spring + width / 2, steps=8)
    kit.prism(outline, -half - 0.5, half + 0.5, WHITE_SHADE, axis="x")
    kit.prism(outline, -half - 0.5, half + 0.5, WHITE_SHADE, axis="y")


# Inside a side frame: a moulded band round an arch centred on u, springing at z, from radius r0 to r1, standing `proud` off the face.
def arch_band(u, z, r0, r1, proud, colour, steps=12):
    ring = [(math.pi * i / steps) for i in range(steps + 1)]

    def at(r, t, y):
        return (u - r * math.cos(t), y, z + r * math.sin(t))

    with kit.welded():
        for t0, t1 in zip(ring, ring[1:]):
            kit.face([at(r0, t0, proud), at(r1, t0, proud), at(r1, t1, proud), at(r0, t1, proud)], (0, 1, 0), colour)
            mid = (t0 + t1) / 2
            out = (-math.cos(mid), 0.0, math.sin(mid))
            kit.face([at(r1, t0, -0.02), at(r1, t1, -0.02), at(r1, t1, proud), at(r1, t0, proud)], out, colour, smooth=True)
            kit.face([at(r0, t0, -0.02), at(r0, t1, -0.02), at(r0, t1, proud), at(r0, t0, proud)], tuple(-c for c in out), colour, smooth=True)
        for t in (0.0, math.pi):
            kit.face([at(r0, t, -0.02), at(r1, t, -0.02), at(r1, t, proud), at(r0, t, proud)], (0, 0, -1), colour)


def main_body():
    kit.box(-HALF, -HALF, TERRACE, HALF, HALF, TERRACE + IMPOST, WHITE)
    ring_body(HALF, HOOD, TERRACE + IMPOST)


def main_cuts():
    tunnels(HALF, 2 * (HALF - PIER), TERRACE - 0.2, TERRACE + IMPOST)


def ring_body(half, depth, z):
    for a, b in ((-half, -half + depth), (half - depth, half)):
        kit.prism(half_disc(half, z), a, b, WHITE, axis="x")
        kit.prism(half_disc(half, z), a, b, WHITE, axis="y")


def tier(half, depth, r, z, lift):
    def body():
        ring_body(half, depth, z)

    def cuts():
        tunnels(half, 2 * r, z - 0.3, z + lift)

    body.__name__, cuts.__name__ = f"tier_{z}", f"tier_cuts_{z}"
    kit.carve(body, cuts)


# The piers' bases and capitals, the archivolt and keystone on each face of the main arches.
def dress():
    top = TERRACE + IMPOST
    r = HALF - PIER
    for sx in (-1, 1):
        for sy in (-1, 1):
            x0, x1 = sorted((sx * HALF, sx * (HALF - PIER)))
            y0, y1 = sorted((sy * HALF, sy * (HALF - PIER)))
            kit.box(x0 - 0.06, y0 - 0.06, TERRACE, x1 + 0.06, y1 + 0.06, TERRACE + PLINTH, WHITE)
            kit.box(x0 - 0.09, y0 - 0.09, top - IMPOST_BAND, x1 + 0.09, y1 + 0.09, top, WHITE)
    for a, b in faces(HALF):
        with kit.side(a, b) as length:
            u = length / 2
            arch_band(u, top, r, r + 0.16, 0.07, WHITE)
            kit.box(u - 0.2, -0.05, top + r - 0.05, u + 0.2, 0.12, top + r + 0.5, WHITE)


def crown():
    kit.cylinder(CORNICE_R - 0.12, CORNICE - 0.12, CORNICE, LEAD, segments=32)
    kit.cylinder(CORNICE_R, CORNICE, CORNICE + 0.2, LEAD, segments=32)
    kit.dome(CORNICE_R - 0.08, CORNICE + 0.2, DOME_RISE, LEAD, segments=32, steps=6)
    for k in range(8):
        t = 2 * math.pi * (k + 0.5) / 8
        kit.needle((CORNICE_R - 0.05) * math.cos(t), (CORNICE_R - 0.05) * math.sin(t), CORNICE + 0.2, CORNICE + 0.5, 0.07, WHITE, sides=4)
    base = CORNICE + 0.2 + DOME_RISE - 0.05
    kit.lathe([(r, base + z) for r, z in FINIAL[:-1]], LEAD, segments=12)
    kit.lathe([(r, base + z) for r, z in FINIAL[-2:]], SPIRE, segments=8)


def pavilion():
    with kit.frame(*CENTRE):
        kit.carve(main_body, main_cuts)
        dress()
        half, depth, r, z, lift = TIER_2
        with kit.frame(turn=45.0):
            tier(half, depth, r, TERRACE + z, lift)
        half, depth, r, z, lift = TIER_3
        tier(half, depth, r, TERRACE + z, lift)
        with kit.frame(z=TERRACE):
            crown()


def inside(p, poly):
    x, y = p
    hit = False
    for (ax, ay), (bx, by) in zip(poly, poly[1:] + poly[:1]):
        if (ay > y) != (by > y) and x < ax + (y - ay) * (bx - ax) / (by - ay):
            hit = not hit
    return hit


# A balustrade along the platform's edge: plinth, square balusters, rail, and pedestals at the ends and every 2.4 m.
def balustrade(run):
    a, b = run[0], run[1]
    d = (b[0] - a[0], b[1] - a[1])
    n = math.hypot(*d)
    probe = ((a[0] + b[0]) / 2 - d[1] / n * 0.5, (a[1] + b[1]) / 2 + d[0] / n * 0.5)
    if not inside(probe, PLATFORM):
        run = run[::-1]
    z = TERRACE
    kit.strip(run, 0.02, 0.46, z, z + 0.18, WHITE)
    kit.strip(run, -0.02, 0.5, z + 0.84, z + 1.0, WHITE)
    for p, q in zip(run, run[1:]):
        length = math.dist(p, q)
        bearing = math.degrees(math.atan2(q[0] - p[0], q[1] - p[1]))
        count = max(1, round(length / 2.4))
        with kit.frame(p[0], p[1], turn=bearing):
            for k in range(count + 1):
                u = length * k / count
                kit.box(-0.53, u - 0.27, z, 0.01, u + 0.27, z + 1.12, WHITE)
            balusters = max(1, round(length / 0.3))
            for k in range(balusters):
                u = length * (k + 0.5) / balusters
                kit.box(-0.31, u - 0.07, z + 0.18, -0.17, u + 0.07, z + 0.84, WHITE)


def flight(x0, x1, top, bottom):
    sign = 1.0 if bottom > top else -1.0
    tread = abs(bottom - top) / RISERS
    profile = [(top, 0.0)]
    for k in range(RISERS):
        z = TERRACE * (RISERS - k) / RISERS
        profile += [(top + sign * tread * k, z), (top + sign * tread * (k + 1), z)]
    profile.append((bottom, 0.0))
    kit.prism(profile, x0, x1, GRANITE, axis="x")


# The cascade: the slot under the pavilion's west arch, the water stepping down through the wall into the half-round basin.
def cascade():
    x0, x1, y0, y1 = NICHE
    kit.box(x0, y0, 0.0, x1, y1, 0.3, GRANITE)
    steps = [(x1, TERRACE - 0.06), (0.32, 0.72), (0.15, 0.5), (x0 - 0.02, 0.36)]
    for (xa, za), (xb, _) in zip(steps, steps[1:]):
        kit.box(xb, y0 + 0.06, 0.3, xa, y1 - 0.06, za, WATER)
    (cx, cy), r = BASIN
    rim = [(cx - r * math.sin(math.pi * i / 16), cy - r * math.cos(math.pi * i / 16)) for i in range(17)]
    kit.prism(rim + [(cx + 0.05, cy + r), (cx + 0.05, cy - r)], 0.0, 0.3, WATER)
    kit.strip(rim, -0.22, 0.0, 0.0, 0.46, GRANITE)


def platform():
    kit.prism(PLATFORM, 0.0, TERRACE, GRANITE, cap=PAVING)
    for x0, x1, top, bottom in FLIGHTS:
        flight(x0, x1, top, bottom)
    for run in RAILS:
        balustrade(run)
    cascade()


def pool():
    kit.strip(POOL_EDGE, -POOL_RIM[0] / 2, POOL_RIM[0] / 2, 0.0, POOL_RIM[1], GRANITE)


platform()
pavilion()
pool()

kit.finish("mirror_stream", cell=1.0)
