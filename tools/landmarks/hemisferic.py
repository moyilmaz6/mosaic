import math

import kit

SHELL, WHITE, WHITE_SHADE, LID, WALL, DARK = "steel", "trencadis", "marble_shade", "glass", "glass_pale", "void"

HALF = 50.0
WIDE = 24.0
HIGH = 27.0
PLAN_POWER = 2.5
RISE_POWER, MOUTH_POWER, RISE_EASE = 4.0, 2.2, 0.5
FOOT = 0.86
JOINT = 0.55
EDGE = 0.62
PUPIL = 16.5
PLINTH, PLINTH_OUT = 0.7, 0.6
STEP = 1.4
ARC = 14

MOUTH_FOOT, MOUTH = 0.48, 0.70
MOUTH_IN = 2.0

BEAM_JOINT, BEAM_EDGE, LEG = 0.6, 0.5, 0.9
FRAME_PITCH, FRAME_R = 5.0, 0.35
MULLION_PITCH, MULLION_R = 2.8, 0.3
RIB_PITCH, RIB_R = 3.0, 0.3
SPINE_R = 0.45
LOUVRES, LOUVRE_R = 6, 0.4


def half_width(t):
    return WIDE * max(0.0, 1.0 - abs(t) ** PLAN_POWER)


def height(t):
    return HIGH * max(0.0, 1.0 - abs(t) ** (MOUTH_POWER if t > 0 else RISE_POWER)) ** RISE_EASE


def edge_angle(t):
    return math.acos(EDGE) * math.sqrt(max(0.0, 1.0 - (t / MOUTH) ** 8 if t > 0 else 1.0 - t**6))


def angles(t):
    edge = edge_angle(t)
    lid = [edge * k / 4 for k in range(4)]
    shell = [edge + (math.pi / 2 - edge) * k / (ARC - 4) for k in range(ARC - 4 + 1)]
    return lid + shell


JOINT_AT, SHELL_FROM = 4, 8
LID_BANDS = range(JOINT_AT, SHELL_FROM)


def mouth(t):
    return t > MOUTH


# How far up the lower wall the open end's slanting leg is at t, from its foot to the lid's joint.
def slant(t):
    return min(1.0, max(0.0, (t - MOUTH_FOOT) / (MOUTH - MOUTH_FOOT)))


# One half section at t, base to spine: points (x, z) and the colour of the band above each; `inset` pulls the
# lower wall in (the open end under the shell's hood).
def section(t, inset=0.0):
    y = HALF * t
    sx, sz = half_width(t), height(t)
    foot, joint = FOOT * sx, JOINT * sz
    pupil = math.sqrt(max(0.0, PUPIL**2 - y * y))
    low, high = PLINTH + 0.8, joint - 0.8
    pz = min(max(pupil, low), high) if high > low else (PLINTH + joint) / 2
    opening = MOUTH_FOOT < t <= MOUTH and not inset
    if opening:
        pz = min(max(PLINTH + (joint - PLINTH) * slant(t), low), high)
    k = (pz - PLINTH) / (joint - PLINTH) if joint > PLINTH else 0.5
    wall = DARK if inset or opening else LID if pupil > low else WALL
    out = [
        (foot + PLINTH_OUT, 0.0, WHITE),
        (foot + PLINTH_OUT, PLINTH, WHITE),
        (foot - inset, PLINTH, wall),
        (foot + (sx - foot) * k - inset * (1 - k), pz, DARK if inset else WALL),
    ]
    for n, a in enumerate(angles(t)):
        out.append((sx * math.cos(a), joint + (sz - joint) * math.sin(a), LID if n < SHELL_FROM - JOINT_AT else SHELL))
    return y, out


def rows():
    n = round(2 * HALF / STEP)
    ts = [-1.0 + 2.0 * i / n for i in range(n + 1)]
    ts = sorted(set([t for t in ts if abs(t - MOUTH) > 0.3 / HALF] + [MOUTH]))
    out = []
    for t in ts:
        if abs(t - MOUTH) < 1e-9:
            out += [section(t), section(t, MOUTH_IN)]
        else:
            out.append(section(t, MOUTH_IN if mouth(t) else 0.0))
    return out


def outward(points, j, side):
    (x0, z0, _), (x1, z1, _) = points[j], points[j + 1]
    return (side * (z1 - z0), 0.0, -(x1 - x0))


def band(rows, j, side):
    for (y0, a), (y1, b) in zip(rows, rows[1:]):
        quad = [(side * a[j][0], y0, a[j][1]), (side * b[j][0], y1, b[j][1]), (side * b[j + 1][0], y1, b[j + 1][1]), (side * a[j + 1][0], y0, a[j + 1][1])]
        unique = [p for m, p in enumerate(quad) if all(math.dist(p, q) > 1e-4 for q in quad[:m])]
        if len(unique) < 3:
            continue
        if abs(y1 - y0) < 1e-9:
            kit.face(unique, (0.0, math.copysign(1.0, y0), 0.0), WHITE_SHADE)
        else:
            kit.face(unique, outward(a, j, side), a[j][2], smooth=j > 1)


def surface():
    table = rows()
    count = len(table[0][1]) - 1
    zones = [range(0, 2), range(2, 4), LID_BANDS]
    for side in (1, -1):
        for zone in zones:
            with kit.welded():
                for j in zone:
                    band(table, j, side)
    with kit.welded():
        for side in (1, -1):
            for j in range(SHELL_FROM, count):
                band(table, j, side)


def lift(points, j, r):
    x, z, _ = points[j]
    a = points[max(0, j - 1)]
    b = points[min(len(points) - 1, j + 1)]
    dx, dz = b[0] - a[0], b[1] - a[1]
    d = math.hypot(dx, dz) or 1.0
    return x + r * dz / d, z - r * dx / d


def on_wall(sec, k, r):
    (x0, z0, _), (x1, z1, _) = sec[2], sec[JOINT_AT]
    dx, dz = x1 - x0, z1 - z0
    d = math.hypot(dx, dz) or 1.0
    return x0 + dx * k + r * dz / d, z0 + dz * k - r * dx / d


def along(j, r, t0, t1, count=60):
    pts = []
    for i in range(count + 1):
        t = t0 + (t1 - t0) * i / count
        y, sec = section(t)
        x, z = lift(sec, j, r * 0.4)
        pts.append((x, y, z))
    return pts


def beams():
    for side in (1, -1):
        with kit.frame(mirror=side < 0):
            joint = along(JOINT_AT, BEAM_JOINT, -0.995, 0.995, 120)
            radii = [BEAM_JOINT + (LEG - BEAM_JOINT) * min(1.0, max(0.0, (y / HALF - MOUTH) / 0.06)) for _, y, _ in joint]
            kit.tube(joint, radii, WHITE, segments=6)
            edge = along(SHELL_FROM, BEAM_EDGE, -0.995, MOUTH, 90)
            kit.tube(edge, [BEAM_EDGE] * len(edge), WHITE, segments=6)
            transom = along(JOINT_AT + 2, FRAME_R, -0.97, MOUTH - 0.02, 80)
            kit.tube(transom, [FRAME_R] * len(transom), WHITE, segments=4)
            leg = []
            for n in range(25):
                y, sec = section(MOUTH_FOOT + (MOUTH - MOUTH_FOOT) * n / 24)
                x, z = on_wall(sec, n / 24, LEG * 0.4)
                leg.append((x, y, z))
            kit.tube(leg, [LEG] * len(leg), WHITE, segments=6)


# White louvre slats across the open end, parallel to the hood's edge, from the slanting leg to the tip.
def louvres():
    for side in (1, -1):
        with kit.frame(mirror=side < 0):
            for i in range(1, LOUVRES + 1):
                k = i / (LOUVRES + 1)
                start = MOUTH_FOOT + (MOUTH - MOUTH_FOOT) * k
                pts = []
                for n in range(25):
                    y, sec = section(start + (0.985 - start) * n / 24)
                    x, z = on_wall(sec, k, LOUVRE_R)
                    pts.append((x, y, z))
                kit.tube(pts, [LOUVRE_R] * len(pts), WHITE, segments=4)


def frames():
    count = round((MOUTH + 0.97) * HALF / FRAME_PITCH)
    for side in (1, -1):
        with kit.frame(mirror=side < 0):
            for i in range(1, count):
                t = -0.97 + (MOUTH + 0.97) * i / count
                y, sec = section(t)
                pts = [lift(sec, j, FRAME_R * 0.5) for j in range(JOINT_AT, SHELL_FROM + 1)]
                kit.tube([(x, y, z) for x, z in pts], [FRAME_R] * len(pts), WHITE, segments=4)


def mullions():
    count = round((MOUTH + 0.98) * HALF / MULLION_PITCH)
    for side in (1, -1):
        with kit.frame(mirror=side < 0):
            for i in range(1, count):
                t = -0.98 + (MOUTH + 0.98) * i / count
                y, sec = section(t)
                x0, z0 = lift(sec, 3 if t > MOUTH_FOOT else 2, MULLION_R * 1.2)
                x1, z1 = lift(sec, JOINT_AT, MULLION_R * 1.2)
                kit.bar((x0, y, z0), (x1, y, z1), MULLION_R, WHITE, sides=4)


def ribs():
    count = round(2 * HALF * 0.96 / RIB_PITCH)
    for i in range(1, count):
        t = -0.96 + 1.92 * i / count
        y, sec = section(t)
        half = [lift(sec, j, RIB_R * 0.4) for j in range(SHELL_FROM, len(sec))]
        pts = [(x, y, z) for x, z in half] + [(-x, y, z) for x, z in reversed(half[:-1])]
        kit.tube(pts, [RIB_R] * len(pts), SHELL, segments=5)
    spine = []
    for i in range(121):
        t = -0.99 + 1.98 * i / 120
        y, sec = section(t)
        spine.append((0.0, y, sec[-1][1] + SPINE_R * 0.3))
    kit.tube(spine, [SPINE_R] * len(spine), SHELL, segments=6)


surface()
beams()
frames()
mullions()
ribs()
louvres()
kit.finish("hemisferic")
