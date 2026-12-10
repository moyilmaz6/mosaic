import math

import kit

GLASS, BAND, DARK, LIP, CROWN, ROOF = "glass_pale", "steel", "glass", "steel", "steel", "concrete"

TOP = 177.0
FLOORS = 44
PITCH = TOP / FLOORS
SPANDREL = 0.8

TOP_CENTRE = (-2.0, 2.6)
TOP_CORNERS = [(41.0, 23.0), (98.0, 23.1), (169.0, 22.9), (229.0, 22.9), (302.0, 21.6), (341.0, 20.6)]
TWIST = 34.0
FLARE = 0.06
SAG = 0.035
SIDE_STEPS = 6

GAP, LIP_OUT, GROOVE_W, GROOVE_D = 4.2, 0.7, 1.1, 2.4

CROWN_TOP, CROWN_WALL, CROWN_IN = 185.0, 0.8, 1.2
SPOKE_TOP, SPOKE_W = 190.0, 0.9


def plan_corners():
    cx, cy = TOP_CENTRE
    return [(cx + r * math.sin(math.radians(b)), cy + r * math.cos(math.radians(b))) for b, r in TOP_CORNERS][::-1]


def _side(c0, c1, t):
    dx, dy = c1[0] - c0[0], c1[1] - c0[1]
    n = (dy, -dx)
    s = SAG * 4 * t * (1 - t)
    return (c0[0] + dx * t + n[0] * s, c0[1] + dy * t + n[1] * s)


def _unit(v):
    d = math.hypot(*v)
    return (v[0] / d, v[1] / d)


def outline():
    corners = plan_corners()
    n = len(corners)
    pts = []
    for k in range(n):
        prev, c, nxt = corners[k - 1], corners[k], corners[(k + 1) % n]
        la, lb = math.dist(prev, c), math.dist(c, nxt)
        ua, ub = _unit((prev[0] - c[0], prev[1] - c[1])), _unit((nxt[0] - c[0], nxt[1] - c[1]))
        oa, ob = (-ua[1], ua[0]), (ub[1], -ub[0])
        inward = _unit((TOP_CENTRE[0] - c[0], TOP_CENTRE[1] - c[1]))
        a_g = _side(prev, c, 1 - GAP / la)
        b_g = _side(c, nxt, GAP / lb)
        a_lip = (c[0] + ua[0] * GAP * 0.45 + oa[0] * LIP_OUT, c[1] + ua[1] * GAP * 0.45 + oa[1] * LIP_OUT)
        b_lip = (c[0] + ub[0] * GAP * 0.45 + ob[0] * LIP_OUT, c[1] + ub[1] * GAP * 0.45 + ob[1] * LIP_OUT)
        q_a = (c[0] + ua[0] * GROOVE_W + inward[0] * GROOVE_D, c[1] + ua[1] * GROOVE_W + inward[1] * GROOVE_D)
        q_b = (c[0] + ub[0] * GROOVE_W + inward[0] * GROOVE_D, c[1] + ub[1] * GROOVE_W + inward[1] * GROOVE_D)
        pts += [(*a_g, "lip"), (*a_lip, "lip"), (*q_a, "groove"), (*q_b, "lip"), (*b_lip, "lip")]
        for i in range(SIDE_STEPS):
            t = GAP / lb + (1 - 2 * GAP / lb) * i / SIDE_STEPS
            pts.append((*_side(c, nxt, t), "face"))
    return pts


def place(z, plan):
    t = z / TOP
    turn = math.radians(TWIST * (1 - t) ** 2)
    scale = 1 + FLARE * (1 - t) ** 2
    cx, cy = TOP_CENTRE[0] * t, TOP_CENTRE[1] * t
    c, s = math.cos(turn), math.sin(turn)
    out = []
    for x, y, kind in plan:
        x, y = (x - TOP_CENTRE[0]) * scale, (y - TOP_CENTRE[1]) * scale
        out.append((cx + x * c - y * s, cy + x * s + y * c, z, kind))
    return out


def levels():
    out = []
    for f in range(FLOORS):
        z0 = f * PITCH
        out += [(z0, GLASS), (z0 + PITCH - SPANDREL, BAND)]
    out.append((TOP, None))
    return out


def skin(plan):
    rows = levels()
    rings = [place(z, plan) for z, _ in rows]
    n = len(plan)
    with kit.welded():
        for (lo, hi), (_, colour) in zip(zip(rings, rings[1:]), rows):
            for j in range(n):
                k = (j + 1) % n
                a, b = lo[j], lo[k]
                kind = a[3]
                c = colour if kind == "face" else LIP if kind == "lip" else DARK
                toward = (b[1] - a[1], -(b[0] - a[0]), 0.0)
                kit.face([a[:3], b[:3], hi[k][:3], hi[j][:3]], toward, c, smooth=True)
    kit.face([p[:3] for p in rings[-1]], (0, 0, 1), ROOF)


def crown():
    outer = plan_corners()
    inner = kit.offset(outer, -CROWN_WALL)
    outer = kit.offset(outer, -CROWN_IN)
    inner = kit.offset(inner, -CROWN_IN)
    n = len(outer)
    for i in range(n):
        j = (i + 1) % n
        a, b, c, d = outer[i], outer[j], inner[j], inner[i]
        kit.prism([a, b, c, d], TOP, CROWN_TOP, CROWN)
    cx, cy = TOP_CENTRE
    for x, y in outer:
        dx, dy = x - cx, y - cy
        d = math.hypot(dx, dy)
        nx, ny = -dy / d * SPOKE_W / 2, dx / d * SPOKE_W / 2
        kit.prism([(cx - nx, cy - ny), (x - nx, y - ny), (x + nx, y + ny), (cx + nx, cy + ny)], TOP, SPOKE_TOP, CROWN)


plan = outline()
skin(plan)
crown()

kit.finish("torre_hadid")
