import math

import kit

STEEL, INNER, STONE, CRACK, PLAQUE = "steel", "concrete", "granite", "bronze_dark", "anthracite"

OUTER = 25.33
CENTRE = 4.07
RINGS = 5
RING = 0.8
DEPTH = 4.5
STEP = 0.6
RIDGE = 0.6
SEGMENTS = 120

CRACK_AT = 9.0
CRACK_WIDTH = 0.9
CRACK_PATH = [(0.0, 0.0), (0.18, 0.3), (0.36, -0.7), (0.55, 0.5), (0.74, -0.4), (1.0, 0.4)]

PLATFORM_BACK, PLATFORM_FRONT, PLATFORM_SAG, PLATFORM_END = -6.0, 4.0, 6.0, 26.0
PLATFORM_STEPS = [(0.15, 0.0), (0.15, 0.4), (0.15, 0.4)]

FOOT_X, FOOT_Y, FOOT_TOP = 5.2, 20.0, 1.5
FOOT_SHELF, FOOT_TREAD, FOOT_RISER = 26.5, 1.0, 0.3


def section():
    radii = [OUTER - RING * (RINGS - k) for k in range(RINGS + 1)]
    depths = [DEPTH - STEP * (RINGS - 1 - k) for k in range(RINGS)]
    front = [(depths[0], radii[0])]
    for k in range(RINGS):
        front += [(depths[k], radii[k + 1])]
        if k + 1 < RINGS:
            front += [(depths[k + 1], radii[k + 1])]
    back = [(-x, r) for x, r in reversed(front)]
    return [(-depths[0], radii[0])] + front + [(0.0, OUTER + RIDGE)] + back[:-1]


def end_angle(r):
    return math.acos(-CENTRE / r)


def at(x, r, phi):
    return (x, r * math.sin(phi), CENTRE + r * math.cos(phi))


# The arch: the closed section (x, r) swept round the circle about (0, 0, CENTRE) in the y-z plane, each point's ends on the ground.
def rainbow():
    pts = section()
    colours = [INNER] + [STEEL] * (len(pts) - 1)
    for i, (p, q) in enumerate(zip(pts, pts[1:] + pts[:1])):
        nx, nr = q[1] - p[1], -(q[0] - p[0])
        with kit.welded():
            for j in range(SEGMENTS):
                t0, t1 = -1.0 + 2.0 * j / SEGMENTS, -1.0 + 2.0 * (j + 1) / SEGMENTS
                quad = [
                    at(p[0], p[1], t0 * end_angle(p[1])),
                    at(q[0], q[1], t0 * end_angle(q[1])),
                    at(q[0], q[1], t1 * end_angle(q[1])),
                    at(p[0], p[1], t1 * end_angle(p[1])),
                ]
                mid = (t0 + t1) / 2 * end_angle((p[1] + q[1]) / 2)
                kit.face(quad, (nx, nr * math.sin(mid), nr * math.cos(mid)), colours[i], smooth=True)


# The painted crack on the park face, across the five rings a little south-east of the crown.
def crack():
    radii = [OUTER - RING * (RINGS - k) for k in range(RINGS + 1)]
    depths = [DEPTH - STEP * (RINGS - 1 - k) for k in range(RINGS)]
    span = radii[-1] - radii[0]
    line = [(radii[-1] - s * span, math.radians(CRACK_AT) + w / OUTER) for s, w in CRACK_PATH]
    for (ra, pa), (rb, pb) in zip(line, line[1:]):
        for k in range(RINGS):
            lo, hi = radii[k] + 0.02, radii[k + 1] - 0.02
            top, bottom = min(max(ra, lo), hi), min(max(rb, lo), hi)
            if top - bottom < 0.05:
                continue
            ft, fb = (ra - top) / (ra - rb), (ra - bottom) / (ra - rb)
            phi_t, phi_b = pa + (pb - pa) * ft, pa + (pb - pa) * fb
            half = CRACK_WIDTH / 2 / OUTER
            quad = [(r * math.sin(f), CENTRE + r * math.cos(f)) for r, f in ((top, phi_t - half), (top, phi_t + half), (bottom, phi_b + half), (bottom, phi_b - half))]
            kit.prism(quad, depths[k] - 0.02, depths[k] + 0.06, CRACK, axis="x")


def platform():
    rho = (PLATFORM_END**2 + PLATFORM_SAG**2) / (2 * PLATFORM_SAG)
    front = [(PLATFORM_FRONT + math.sqrt(rho**2 - y**2) - (rho - PLATFORM_SAG), y) for y in (PLATFORM_END * (k / 12 - 1) for k in range(25))]
    outline = [(PLATFORM_BACK, -PLATFORM_END)] + front + [(PLATFORM_BACK, PLATFORM_END)]
    kit.stepped(outline, 0.0, PLATFORM_STEPS, STONE)


def feet():
    for sy in (1.0, -1.0):
        with kit.frame(turn=0.0 if sy > 0 else 180.0):
            kit.box(-FOOT_X, FOOT_Y, 0.0, FOOT_X, FOOT_SHELF, FOOT_TOP, STONE)
            for k in range(round(FOOT_TOP / FOOT_RISER) - 1):
                y0 = FOOT_SHELF + FOOT_TREAD * k
                kit.box(-FOOT_X, y0, 0.0, FOOT_X, y0 + FOOT_TREAD, FOOT_TOP - FOOT_RISER * (k + 1), STONE)
    kit.box(FOOT_X - 0.05, 22.6, 0.45, FOOT_X + 0.12, 26.2, 1.25, PLAQUE)


rainbow()
crack()
platform()
feet()
kit.finish("friendship_arch")
