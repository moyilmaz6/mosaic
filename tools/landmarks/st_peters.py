import math

import bmesh
import bpy

import kit

ORDER = 27.8
ENTABLATURE = 33.6
CORE = 43.4
ROOF = 44.6
CORE_INSET = 0.7
FRONT = 134.3
FACADE = 136.6
WALL = FRONT - CORE_INSET
HALF = 57.0

DRUM_BASE = 60.0
DRUM_TOP = 74.7
DRUM_R = 26.2
DOME_BASE = 81.5
DOME_R = 26.0
LANTERN_BASE = 109.6
LANTERN_R = 7.4
DOME_SHAPE = [(0.0, 1.0), (0.1, 0.993), (0.2, 0.975), (0.3, 0.948), (0.4, 0.912), (0.5, 0.865), (0.6, 0.81), (0.7, 0.74), (0.8, 0.64), (0.9, 0.49), (1.0, LANTERN_R / DOME_R)]

BUTTRESSES = [-11.25 + 22.5 * k for k in range(16)]
WINDOWS = [22.5 * k for k in range(16)]


def arc(cx, cy, r, a0, a1, n):
    return [
        (cx + r * math.cos(math.radians(a0 + (a1 - a0) * i / n)), cy + r * math.sin(math.radians(a0 + (a1 - a0) * i / n)))
        for i in range(n + 1)
    ]


NORTH = (
    [(FRONT, HALF), (119.5, HALF), (119.5, 38.2), (78.0, 38.2), (78.0, 49.5), (52.5, 49.5), (52.5, 52.5)]
    + [(33.0, 52.5), (31.0, 55.3), (21.0, 62.2)]
    + arc(0.0, 60.5, 18.1, 4.0, 176.0, 8)
    + [(-22.0, 63.0), (-30.0, 58.0), (-33.5, 54.0), (-41.7, 54.0), (-41.7, 55.2), (-58.2, 55.2), (-58.2, 42.0)]
    + [(-55.2, 42.0), (-55.2, 33.5), (-60.0, 31.8), (-66.4, 22.4)]
    + arc(-62.0, 0.0, 18.5, 100.0, 180.0, 4)
)
OUTLINE = NORTH + [(x, -y) for x, y in reversed(NORTH[:-1])]


def bearing(nx, ny):
    return math.degrees(math.atan2(nx, ny))


def edges(points):
    n = len(points)
    for i in range(n):
        a, b = points[i], points[(i + 1) % n]
        dx, dy = b[0] - a[0], b[1] - a[1]
        length = math.hypot(dx, dy)
        yield i, a, b, length, (dx / length, dy / length)


def turns(points):
    n = len(points)
    out = []
    for i in range(n):
        p0, p1, p2 = points[i - 1], points[i], points[(i + 1) % n]
        d0 = (p1[0] - p0[0], p1[1] - p0[1])
        d1 = (p2[0] - p1[0], p2[1] - p1[1])
        out.append(math.degrees(math.atan2(d0[0] * d1[1] - d0[1] * d1[0], d0[0] * d1[0] + d0[1] * d1[1])))
    return out


def solid(name, build):
    saved, kit._bm = kit._bm, bmesh.new()
    try:
        build()
    finally:
        bm, kit._bm = kit._bm, saved
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    for colour in kit._slots:
        mesh.materials.append(kit.material(colour))
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def carve(body, cutter):
    mod = body.modifiers.new("carve", "BOOLEAN")
    mod.operation, mod.solver, mod.material_mode, mod.object = "DIFFERENCE", "EXACT", "TRANSFER", cutter
    mesh = bpy.data.meshes.new_from_object(body.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    body.modifiers.clear()
    body.data = mesh
    bpy.data.objects.remove(cutter)


def hole(width, z0, z1, depth, back="void", arch=False):
    w = width / 2
    if arch:
        spring = z1 - w
        head = [(w * math.cos(math.pi * i / 4), spring + w * math.sin(math.pi * i / 4)) for i in range(5)]
        points = [(-w, z0), (w, z0)] + head
    else:
        points = [(-w, z0), (w, z0), (w, z1), (-w, z1)]
    kit.prism(points, -CORE_INSET - depth, 0.5, "travertine_shade", axis="y", base=back)


def rhythm(points):
    t = turns(points)
    piers, bays = [], []
    for i, a, b, length, (dx, dy) in edges(points):
        if a[0] > FRONT - 1 and b[0] > FRONT - 1:
            continue
        nx, ny = dy, -dx
        start = 1.6 if t[i] >= 35 else 0.0
        end = length - (1.6 if t[(i + 1) % len(points)] >= 35 else 0.0)
        if t[i] >= 35 and length > 4:
            piers.append((a[0] + dx * 1.6, a[1] + dy * 1.6, bearing(nx, ny)))
        if t[(i + 1) % len(points)] >= 35 and length > 4:
            piers.append((b[0] - dx * 1.6, b[1] - dy * 1.6, bearing(nx, ny)))
        if 0 < t[i] < 35:
            p0 = points[i - 1]
            ex, ey = a[0] - p0[0], a[1] - p0[1]
            el = math.hypot(ex, ey)
            piers.append((a[0], a[1], bearing(ey / el + nx, -ex / el + ny)))
        span = end - start
        if span < 6.4:
            continue
        count = max(1, round(span / 9.5))
        step = span / count
        for k in range(count):
            u = start + step * (k + 0.5)
            bays.append((a[0] + dx * u, a[1] + dy * u, bearing(nx, ny), step - 3.2))
            if k:
                u = start + step * k
                piers.append((a[0] + dx * u, a[1] + dy * u, bearing(nx, ny)))
    return piers, bays


PIERS, BAYS = rhythm(OUTLINE)


def body():
    inner = kit.offset(OUTLINE, -CORE_INSET)
    n = len(inner)
    front = [p[0] > WALL - 0.5 for p in inner]
    low = [kit._vert((x, y, 0.0)) for x, y in inner]
    high = [kit._vert((x, y, CORE)) for x, y in inner]
    mid = [kit._vert((x, y, ORDER)) if f else None for (x, y), f in zip(inner, front)]
    kit._face(low[::-1], "travertine")
    kit._face(high, "travertine")
    for i in range(n):
        j = (i + 1) % n
        if front[i] and front[j]:
            kit._face([low[i], low[j], mid[j], mid[i]], "travertine_shade")
            kit._face([mid[i], mid[j], high[j], high[i]], "travertine")
        else:
            ring = [low[i], low[j], mid[j], high[j], high[i], mid[i]]
            kit._face([v for v in ring if v is not None], "travertine")


def body_cuts():
    for x, y, b, clear in BAYS:
        with kit.frame(x, y, turn=b):
            hole(min(3.4, clear - 1.0), 10.0, 20.5, 1.2)
            hole(min(2.6, clear - 1.4), 36.0, 40.5, 1.0)
    with kit.frame(FRONT, 0.0, turn=90):
        for u, door in ((0.0, 5.0), (9.0, 3.6), (-9.0, 3.6), (22.0, 4.4), (-22.0, 4.4)):
            with kit.frame(-u):
                hole(door, 1.0, 12.0, 1.6)
                hole(3.0, 14.5, 17.0, 1.0)
        for u, w in ((0.0, 4.0), (9.0, 3.2), (22.0, 4.0), (33.3, 3.4), (47.1, 3.4)):
            for s in ((1, -1) if u else (1,)):
                with kit.frame(s * u):
                    hole(w, 18.5, 25.0, 1.2, arch=True)
                    if u >= 9.0:
                        hole(3.0 if u < 40 else 3.6, 36.8, 40.6, 1.0)
        for s in (1, -1):
            with kit.frame(s * 33.3):
                hole(3.0, 3.5, 13.0, 1.2, back="travertine_shade", arch=True)
            with kit.frame(s * 47.1):
                hole(7.6, 1.0, 16.5, 3.0, arch=True)


core = solid("core", body)
carve(core, solid("cuts", body_cuts))

for x, y, b in PIERS:
    with kit.frame(x, y, turn=b):
        kit.box(-1.6, -1.3, 0.0, 1.6, 0.0, ORDER, "travertine")
kit.prism(OUTLINE, ORDER, ENTABLATURE, "travertine")
kit.prism(kit.offset(OUTLINE, 0.3), CORE, ROOF, "travertine")

kit.box(WALL, -HALF, 0.0, FACADE, HALF, 1.0, "travertine")
for y in (5.4, 12.6, 16.9, 27.2):
    for s in (1, -1):
        kit.column(134.95, s * y, 1.0, ORDER - 1.0, 1.3, "travertine", segments=10)
for y in (39.4, 54.8):
    for s in (1, -1):
        kit.box(WALL, s * y - 1.5, 1.0, FRONT + 0.6, s * y + 1.5, ORDER, "travertine")
kit.box(WALL, -HALF, ORDER, FACADE, HALF, ENTABLATURE, "travertine")
with kit.frame(turn=90):
    kit.pediment(-15.0, 15.0, 129.5, FACADE, ENTABLATURE, 7.0, "travertine", "travertine", "travertine_shade")
kit.box(WALL - 0.6, -HALF, ROOF, FRONT + 0.3, HALF, 46.0, "travertine")
for y in (0.0, 5.4, 12.6, 16.9, 27.2, 33.3, 39.4):
    for s in ((1, -1) if y else (1,)):
        kit.box(WALL - 0.5, s * y - 0.75, 46.0, WALL + 1.0, s * y + 0.75, 51.4, "travertine")
for s in (1, -1):
    kit.box(WALL - 6.0, s * 47.1 - 4.5, ROOF, FRONT + 0.3, s * 47.1 + 4.5, 50.0, "travertine")

with kit.frame(turn=90):
    kit.gable(-14.2, 14.2, -62.0, 119.5, ROOF, 7.4, "travertine", "lead")
kit.gable(-14.2, 14.2, -60.5, 60.5, ROOF, 7.4, "travertine", "lead")
for x, y in ((-62.0, 0.0), (0.0, 60.5), (0.0, -60.5)):
    kit.lathe([(14.2, ROOF), (0.0, ROOF + 7.4)], "lead", x, y, segments=16)

kit.prism([(32.0, 15.5), (15.5, 32.0), (-15.5, 32.0), (-32.0, 15.5), (-32.0, -15.5), (-15.5, -32.0), (15.5, -32.0), (32.0, -15.5)], ROOF, 49.0, "travertine")
kit.lathe([(31.0, 49.0), (31.0, 50.2), (29.6, 50.2), (29.6, 58.9), (30.4, 58.9), (30.4, DRUM_BASE)], "travertine", segments=48)
kit.openings(
    kit.Arc(DRUM_R, start=BUTTRESSES[0], end=BUTTRESSES[0] + 360.0),
    16,
    DRUM_BASE,
    DRUM_TOP,
    3.4,
    63.0,
    71.0,
    "travertine",
    "void",
    depth=1.2,
    back=1.0,
)
for b in BUTTRESSES:
    with kit.frame(turn=b):
        kit.box(-2.9, DRUM_R - 1.0, DRUM_BASE, 2.9, 28.4, DRUM_TOP, "travertine")
        for x in (-1.95, 1.95):
            kit.column(x, 29.1, DRUM_BASE, DRUM_TOP - DRUM_BASE, 0.82, "travertine", segments=8, base=False, capital=False)
        kit.box(-3.2, DRUM_R - 0.5, DRUM_TOP, 3.2, 30.1, 77.0, "travertine")
        kit.box(-2.1, DRUM_R - 0.5, 77.0, 2.1, 27.6, 80.8, "travertine")
kit.cylinder(27.1, DRUM_TOP, 77.0, "travertine", segments=48)
kit.cylinder(26.7, 77.0, 80.8, "travertine", segments=48)
kit.cylinder(27.4, 80.8, DOME_BASE, "travertine", segments=64)


DOME = [(DOME_R * r, DOME_BASE + (LANTERN_BASE - DOME_BASE) * f) for f, r in DOME_SHAPE]


def dome_radius(z):
    for (r0, z0), (r1, z1) in zip(DOME, DOME[1:]):
        if z0 <= z <= z1:
            return r0 + (r1 - r0) * (z - z0) / (z1 - z0)
    return DOME[-1][0]


kit.lathe(DOME, "lead_pale", segments=64)
kit.ribs(DOME, 16, 2.5, 0.7, "travertine_shade", start=90.0 - BUTTRESSES[0])
for b in WINDOWS:
    with kit.frame(turn=b):
        r = dome_radius(91.5)
        kit.openings(kit.Line((-1.4, r + 0.9), (1.4, r + 0.9)), 1, 89.7, 93.3, 1.4, 90.4, 92.5, "travertine_shade", "void", depth=0.5, back=1.9)
        r = dome_radius(100.5)
        kit.openings(kit.Line((-1.5, r + 0.8), (1.5, r + 0.8)), 1, 99.0, 102.0, 1.4, 99.7, 101.3, "travertine_shade", "void", depth=0.5, back=1.6)

kit.cylinder(7.9, LANTERN_BASE - 0.4, 112.0, "travertine", segments=48)
kit.cylinder(4.6, 112.0, 118.0, "travertine_shade", segments=32)
for b in BUTTRESSES:
    with kit.frame(turn=b):
        kit.box(-0.7, 4.2, 112.0, 0.7, 6.0, 118.0, "travertine")
kit.cylinder(6.4, 118.0, 119.4, "travertine", segments=32)
kit.cylinder(5.3, 119.4, 121.3, "travertine", segments=32)
kit.lathe([(4.2, 121.3), (2.5, 123.4), (1.4, 126.0), (0.7, 129.8)], "lead_pale", segments=32)
kit.lathe([(0.0, 129.7), (0.8, 130.2), (1.15, 131.0), (0.8, 131.8), (0.0, 132.3)], "gilt", segments=12)
kit.box(-0.35, -0.35, 132.2, 0.35, 0.35, 136.6, "gilt")
kit.box(-0.35, -1.0, 134.6, 0.35, 1.0, 135.3, "gilt")

for cx in (37.0, -37.0):
    for cy in (37.3, -37.3):
        corner = 9.6 / math.cos(math.radians(22.5))
        kit.prism(
            [(cx + corner * math.cos(math.radians(22.5 + 45 * k)), cy + corner * math.sin(math.radians(22.5 + 45 * k))) for k in range(8)],
            ROOF,
            47.5,
            "travertine",
        )
        kit.cylinder(7.3, 47.5, 60.6, "travertine_shade", cx, cy, segments=32)
        for k in range(8):
            with kit.frame(cx, cy, turn=22.5 + 45 * k):
                kit.box(-0.8, 7.0, 47.5, 0.8, 8.4, 60.6, "travertine")
        kit.cylinder(8.3, 60.6, 61.6, "travertine", cx, cy, segments=32)
        kit.dome(7.5, 61.6, 8.4, "lead_pale", cx, cy, segments=32, steps=5)
        minor = [(7.5 * math.cos(math.radians(a)), 61.6 + 8.4 * math.sin(math.radians(a))) for a in (0, 24, 48, 66, 74)]
        kit.ribs(minor, 8, 1.0, 0.35, "travertine_shade", cx, cy, start=67.5)
        kit.cylinder(1.7, 69.5, 74.4, "travertine", cx, cy, segments=12)
        kit.lathe([(1.9, 74.4), (0.2, 78.4)], "lead_pale", cx, cy, segments=12)

for x in (64.0, 82.0, 100.0):
    for y in (25.0, -25.0):
        kit.cap(4.6, ROOF, 3.4, "lead_pale", x, y, segments=32, steps=2)

kit.finish("st_peters", cell=10.0)
