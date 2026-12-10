import math

import kit

SHELL, GLASS = "trencadis", "glass"

LOBES = 8
HALF = math.pi / LOBES
FOOT, TIP, HIGH, CROWN = 16.0, 23.5, 14.0, 7.5
THICK = 0.35

CHORD = FOOT * math.cos(HALF)
SPREAD = FOOT * math.sin(HALF)
A = (HIGH - CROWN) / TIP**2
B = (CROWN / FOOT**2 + A * math.cos(HALF) ** 2) / math.sin(HALF) ** 2
LEAN = (TIP - CHORD) / HIGH

ACROSS, OUT = 48, 40
BOW, PANE, PANES = 1.0, 0.3, 32


def height(r, t):
    return CROWN + A * r * r - B * t * t


def under(r, t):
    return max(0.0, height(r, t) - THICK * math.sqrt(1.0 + 4.0 * A * A * r * r + 4.0 * B * B * t * t))


def edge(theta):
    c, s = math.cos(theta), math.sin(theta)
    q, p, k = -LEAN * (A * c * c - B * s * s), c, -(CHORD + LEAN * CROWN)
    if abs(q) < 1e-12:
        return -k / p
    d = math.sqrt(p * p - 4.0 * q * k)
    return min(x for x in ((-p + d) / (2.0 * q), (-p - d) / (2.0 * q)) if x > 0.0)


def lobe(axis):
    rows = []
    for i in range(ACROSS + 1):
        theta = -HALF + 2.0 * HALF * i / ACROSS
        bearing = axis + math.degrees(theta) if 0 < i < ACROSS else axis + (-180.0 if i == 0 else 180.0) / LOBES
        b = math.radians(bearing)
        reach = edge(theta)
        row = []
        for j in range(OUT + 1):
            rho = reach * j / OUT
            r, t = rho * math.cos(theta), rho * math.sin(theta)
            x, y = rho * math.sin(b), rho * math.cos(b)
            row.append(((x, y, height(r, t)), (x, y, under(r, t))))
        rows.append(row)
    return rows


def shell(rows):
    for a, b in zip(rows, rows[1:]):
        kit.face([a[0][0], a[1][0], b[1][0]], (0.0, 0.0, 1.0), SHELL, smooth=True)
        kit.face([a[0][1], a[1][1], b[1][1]], (0.0, 0.0, -1.0), SHELL, smooth=True)
        for j in range(1, OUT):
            top = [a[j][0], a[j + 1][0], b[j + 1][0], b[j][0]]
            kit.face(top, normal(top), SHELL, smooth=True)
            bottom = [a[j][1], a[j + 1][1], b[j + 1][1], b[j][1]]
            kit.face(bottom, [-c for c in normal(top)], SHELL, smooth=True)
        rim = [a[OUT][0], b[OUT][0], b[OUT][1], a[OUT][1]]
        if len(distinct(rim)) >= 3:
            dx, dy = b[OUT][0][0] - a[OUT][0][0], b[OUT][0][1] - a[OUT][0][1]
            ox, oy = a[OUT][0][0] - a[OUT - 1][0][0], a[OUT][0][1] - a[OUT - 1][0][1]
            side = 1.0 if dy * ox - dx * oy > 0.0 else -1.0
            kit.face(distinct(rim), (side * dy, -side * dx, 0.0), SHELL)


def distinct(points):
    keys = [tuple(round(c, 4) for c in p) for p in points]
    return [p for n, p in enumerate(points) if keys[n] not in keys[:n]]


def normal(quad):
    p, q, r = quad[0], quad[1], quad[2]
    u = [q[k] - p[k] for k in range(3)]
    v = [r[k] - p[k] for k in range(3)]
    n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
    return n if n[2] >= 0.0 else [-c for c in n]


def glazing(axis):
    b = math.radians(axis)
    u, w = (math.sin(b), math.cos(b)), (math.cos(b), -math.sin(b))

    def at(r, t, z):
        return (r * u[0] + t * w[0], r * u[1] + t * w[1], z)

    cols = []
    for i in range(PANES + 1):
        t = -SPREAD + 2.0 * SPREAD * i / PANES
        r = CHORD + BOW * (1.0 - (t / SPREAD) ** 2)
        top = under(r, t) + 0.1 if 0 < i < PANES else 0.0
        cols.append((at(r, t, 0.0), at(r, t, top), at(r - PANE, t, 0.0), at(r - PANE, t, top)))
    out, inward = (u[0], u[1], 0.0), (-u[0], -u[1], 0.0)
    for (o0, o1, i0, i1), (p0, p1, j0, j1) in zip(cols, cols[1:]):
        for quad, toward in (([o0, p0, p1, o1], out), ([i0, j0, j1, i1], inward), ([o1, p1, j1, i1], (0.0, 0.0, 1.0))):
            if len(distinct(quad)) >= 3:
                kit.face(distinct(quad), toward, GLASS)


with kit.welded():
    for k in range(LOBES):
        shell(lobe(180.0 / LOBES + 360.0 * k / LOBES))
for k in range(LOBES):
    glazing(180.0 / LOBES + 360.0 * k / LOBES)

kit.finish("oceanografic")
