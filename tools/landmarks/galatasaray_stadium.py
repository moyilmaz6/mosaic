import math

from mathutils import Vector

import kit

STEEL, CONCRETE, GLASS, DARK, RED, YELLOW = "steel", "concrete", "glass", "anthracite", "garnet", "seat_yellow"

# The roof's outline (OpenStreetMap relation 4865967), its opening, and the pitch, in the look's frame.
ROOF_EDGE = [
    (103.6, 58.0), (99.5, 69.9), (93.5, 81.3), (86.2, 91.9), (76.2, 101.1), (64.9, 108.6), (52.9, 114.5),
    (40.0, 118.0), (20.3, 121.0), (0.8, 121.9), (-19.0, 121.9), (-38.3, 120.7), (-50.6, 117.2), (-61.3, 112.3),
    (-72.4, 106.6), (-82.1, 98.7), (-90.3, 89.0), (-96.6, 77.8), (-100.9, 66.1), (-103.2, 53.3), (-106.6, 27.6),
    (-108.7, 1.8), (-108.6, -24.1), (-107.2, -50.2), (-104.0, -61.8), (-99.7, -72.9), (-94.4, -83.9), (-87.1, -94.2),
    (-78.6, -102.4), (-68.8, -109.3), (-58.7, -114.3), (-47.7, -118.1), (-28.4, -121.1), (-8.8, -122.5),
    (10.9, -122.6), (30.7, -121.3), (43.2, -119.5), (55.3, -116.5), (66.7, -110.6), (77.6, -103.2), (86.5, -94.1),
    (94.6, -83.3), (99.9, -71.3), (103.4, -58.4), (107.1, -33.6), (108.4, -7.9), (105.2, 36.1),
]
OPENING = [(-39.8, -52.0), (-35.7, 51.5), (42.8, 48.4), (38.8, -55.1)]
CX, CY = 1.6, -2.2

# The playing level (120 x 83 m, Wikipedia) as a rounded rectangle on the opening's centre and axis: centre, half
# sizes, its turn from the frame's axis, the squareness.
PITCH = ((1.5, -1.8), 41.5, 60.0, 2.27, 10.0)
RAYS = 256

# The bowl's section from the façade's foot to the pitch's edge: (metres out from the pitch's edge, z, colour),
# metres measured on a nominal SPAN from the pitch's edge to the roof's edge.
SPAN = 64.5
BOWL = [
    (48.5, 0.0, DARK),
    (48.5, 4.0, GLASS),
    (49.5, 4.0, GLASS),
    (49.5, 7.0, STEEL),
    (49.8, 7.0, STEEL),
    (49.8, 7.8, GLASS),
    (49.5, 7.8, GLASS),
    (49.5, 10.6, STEEL),
    (49.8, 10.6, STEEL),
    (49.8, 11.4, GLASS),
    (49.5, 11.4, GLASS),
    (49.5, 13.5, CONCRETE),
    (47.0, 13.5, DARK),
    (47.0, 16.5, CONCRETE),
    (57.5, 21.5, CONCRETE),
    (57.5, 27.0, CONCRETE),
    (54.0, 27.0, GLASS),
    (54.0, 32.0, CONCRETE),
    (52.5, 32.0, RED),
    (28.0, 17.5, CONCRETE),
    (28.0, 16.0, DARK),
    (31.0, 16.0, GLASS),
    (31.0, 13.6, CONCRETE),
    (31.0, 13.0, GLASS),
    (31.0, 10.5, CONCRETE),
    (26.5, 10.5, RED),
    (1.5, 1.5, CONCRETE),
    (0.0, 1.5, CONCRETE),
    (0.0, 0.0),
]
UPPER_TIER = ((52.5, 32.0), (28.0, 17.5))
LOWER_TIER = ((26.5, 10.5), (1.5, 1.5))
FACADE_TOP, RING_LOW, RING_TOP = 13.5, 21.5, 27.0

# The roof from its rim to the opening: top and underside heights at the rim and at the opening's edge; the top
# curves down into the rim (SHOULDER), the underside runs straight.
RIM_LOW, RIM_TOP, EDGE_TOP, EDGE_LOW = 33.8, 36.3, 47.5, 44.5
SHOULDER = 2.4
ROOF_RINGS = 10
RIM_BAND, EDGE_BAND = 0.1, 0.05

COLUMN_M, COLUMN_R, COLUMN_STEP = 55.5, 0.45, 9.0
STRUT_R, STRUT_STEP = 0.4, 13.0
SEAM_EVERY, SEAM_DEG = 4, 0.6
AISLE_W, AISLES_LOW, AISLES_HIGH = 1.6, 30, 44

# The concrete stair and lift cores that carry the roof, aimed at from the centre; each with its white girder band
# over the roof.
CORES = [(104.0, 55.0), (104.0, -58.0), (-106.0, 55.0), (-106.0, -58.0), (42.0, 118.0), (-40.0, 118.0), (42.0, -120.0), (-40.0, -120.0)]
CORE_W, CORE_M, BAND_DEG = 9.0, (46.0, 58.5), 1.4


# Ray bearings round the bowl: even ones, the opening's corners, a narrow sector after every SEAM_EVERY-th for a roof
# seam and a sector over each core for its girder band; the second list holds the sectors' first rays.
def directions():
    seams = [2 * math.pi * j / RAYS for j in range(0, RAYS, SEAM_EVERY)]
    out = [2 * math.pi * j / RAYS for j in range(RAYS)] + [a + math.radians(SEAM_DEG) for a in seams]
    out += [math.atan2(x - CX, y - CY) % (2 * math.pi) for x, y in OPENING]
    bands = [(math.atan2(x - CX, y - CY) - math.radians(BAND_DEG) / 2) % (2 * math.pi) for x, y in CORES]
    out += bands + [a + math.radians(BAND_DEG) for a in bands]
    out = sorted(out)
    return [(math.sin(a), math.cos(a)) for a in out], [out.index(a) for a in seams + bands]


DIRS, SEAMS = directions()


# Distance from (CX, CY) along (dx, dy) to a closed outline.
def hit(outline, dx, dy, ox=CX, oy=CY):
    best = math.inf
    for (ax, ay), (bx, by) in zip(outline, outline[1:] + outline[:1]):
        ax, ay, bx, by = ax - ox, ay - oy, bx - ox, by - oy
        ex, ey = bx - ax, by - ay
        det = -dx * ey + dy * ex
        if abs(det) < 1e-12:
            continue
        t = (-ax * ey + ay * ex) / det
        s = (dx * ay - dy * ax) / det
        if t > 0 and -1e-9 <= s <= 1 + 1e-9:
            best = min(best, t)
    return best


# Distance from (CX, CY) along (dx, dy) to the pitch's rounded rectangle.
def pitch(dx, dy):
    (px, py), a, b, turn, power = PITCH
    c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))

    def inside(t):
        x, y = CX + dx * t - px, CY + dy * t - py
        u, v = x * c - y * s, x * s + y * c
        return (abs(u) / a) ** power + (abs(v) / b) ** power < 1.0

    lo, hi = 0.0, 200.0
    for _ in range(50):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if inside(mid) else (lo, mid)
    return lo


def smoothed(r):
    n = len(r)
    return [0.25 * r[j - 1] + 0.5 * r[j] + 0.25 * r[(j + 1) % n] for j in range(n)]


R_ROOF = smoothed([hit(ROOF_EDGE, dx, dy) for dx, dy in DIRS])
R_OPEN = [hit(OPENING, dx, dy) for dx, dy in DIRS]
R_PITCH = [pitch(dx, dy) for dx, dy in DIRS]


def radius(j, m):
    return R_PITCH[j] + (R_ROOF[j] - R_PITCH[j]) * m / SPAN


def point(j, m):
    dx, dy = DIRS[j]
    r = radius(j, m)
    return (CX + dx * r, CY + dy * r)


def ring(m):
    return [point(j, m) for j in range(len(DIRS))]


def bowl():
    kit.loft([(z, ring(m), *colour) for m, z, *colour in BOWL], CONCRETE)


def roof_z(t):
    return EDGE_TOP - (EDGE_TOP - RIM_TOP) * t**SHOULDER, EDGE_LOW - (EDGE_LOW - RIM_LOW) * t


def roof_point(j, t):
    dx, dy = DIRS[j]
    r = R_OPEN[j] + (R_ROOF[j] - R_OPEN[j]) * t
    return (CX + dx * r, CY + dy * r)


def roof_ring(t):
    return [roof_point(j, t) for j in range(len(DIRS))]


# The roof as one closed section: up the rim, over the solar panels and their radial seams to the opening, down its edge and back under.
def roof():
    ts = [1.0 - RIM_BAND] + [1.0 - RIM_BAND - (1.0 - RIM_BAND - EDGE_BAND) * k / ROOF_RINGS for k in range(1, ROOF_RINGS)]
    top = [(RIM_TOP, roof_ring(1.0), STEEL)]
    top += [(roof_z(t)[0], roof_ring(t), GLASS) for t in ts]
    top += [(roof_z(EDGE_BAND)[0], roof_ring(EDGE_BAND), STEEL), (EDGE_TOP, roof_ring(0.0), STEEL)]
    under = [(EDGE_LOW, roof_ring(0.0), STEEL)]
    under += [(roof_z(t)[1], roof_ring(t), STEEL) for t in (0.25, 0.5, 0.75)]
    under += [(RIM_LOW, roof_ring(1.0), STEEL)]
    seams = [STEEL if j in SEAMS else None for j in range(len(DIRS))]
    kit.loft([(RIM_LOW, roof_ring(1.0), STEEL)] + top + under, STEEL, edges=seams)


def roof_under(x, y):
    d = Vector((x - CX, y - CY))
    a = math.atan2(d.x, d.y) % (2 * math.pi)
    j = min(range(len(DIRS)), key=lambda k: abs((math.atan2(*DIRS[k]) % (2 * math.pi)) - a))
    t = (d.length - R_OPEN[j]) / (R_ROOF[j] - R_OPEN[j])
    return roof_z(t)[1]


# Points every `step` metres round the ring at m, each with its outward normal.
def stations(m, count, phase=0.5):
    pts = [Vector(p) for p in ring(m)]
    lengths = [0.0]
    for a, b in zip(pts, pts[1:] + pts[:1]):
        lengths.append(lengths[-1] + (b - a).length)
    total = lengths[-1]
    out, i = [], 0
    for k in range(count):
        u = total * (k + phase) / count
        while lengths[i + 1] < u:
            i += 1
        a, b = pts[i], pts[(i + 1) % len(pts)]
        f = (u - lengths[i]) / (lengths[i + 1] - lengths[i])
        tangent = (b - a).normalized()
        out.append((a.lerp(b, f), Vector((-tangent.y, tangent.x)), tangent))
    return out


def perimeter(m):
    pts = ring(m)
    return sum((Vector(b) - Vector(a)).length for a, b in zip(pts, pts[1:] + pts[:1]))


def columns():
    count = round(perimeter(COLUMN_M) / COLUMN_STEP)
    for p, _, _ in stations(COLUMN_M, count):
        kit.cylinder(COLUMN_R, RING_TOP, roof_under(p.x, p.y) + 0.3, STEEL, p.x, p.y, segments=8)


# The white struts zig-zagging from the façade's top out to the ring beam under the upper tier.
def struts():
    count = round(perimeter(49.5) / STRUT_STEP)
    feet = [(p.x, p.y, FACADE_TOP) for p, _, _ in stations(49.5, count)]
    m = 47.0 + (57.5 - 47.0) * 0.9
    z = 16.5 + (RING_LOW - 16.5) * 0.9
    heads = [(p.x, p.y, z) for p, _, _ in stations(m, count, 0.0)]
    for k, foot in enumerate(feet):
        for head in (heads[k], heads[(k + 1) % count]):
            kit.bar(foot, head, STRUT_R, STEEL, sides=6, capped=False)


def cores():
    for x, y in CORES:
        d = Vector((x - CX, y - CY)).normalized()
        j = max(range(len(DIRS)), key=lambda k: d.dot(Vector(DIRS[k])))
        mid = Vector(point(j, sum(CORE_M) / 2))
        tangent = (Vector(point((j + 1) % len(DIRS), 30.0)) - Vector(point(j - 1, 30.0))).normalized()
        normal = Vector((-tangent.y, tangent.x))
        half = (CORE_M[1] - CORE_M[0]) / 2 * (R_ROOF[j] - R_PITCH[j]) / SPAN
        top = roof_under(*(mid + normal * half)) + 0.3
        with kit.frame(mid.x, mid.y, turn=math.degrees(math.atan2(normal.x, normal.y))):
            kit.box(-CORE_W / 2, -half, 0.0, CORE_W / 2, half, top, CONCRETE)


# The yellow stair aisles down a tier, square to its front edge.
def aisles(tier, count):
    (m_hi, z_hi), (m_lo, z_lo) = tier
    back = ring(m_hi)
    for p, n, _ in stations(m_lo, count):
        d = hit(back, n.x, n.y, p.x, p.y)
        if not math.isfinite(d):
            continue
        q = p + n * d
        length = d
        bearing = math.degrees(math.atan2(n.x, n.y))
        with kit.frame(p.x, p.y, turn=bearing):
            kit.prism(
                [(0.0, z_lo + 0.12), (length, z_hi + 0.12), (length, z_hi - 0.4), (0.0, z_lo - 0.4)],
                -AISLE_W / 2,
                AISLE_W / 2,
                YELLOW,
                axis="x",
            )


# The trusses that frame the opening, hung from the roof's inner edge just outside it.
def frame():
    pts = OPENING
    centre = Vector((sum(x for x, _ in pts) / 4, sum(y for _, y in pts) / 4))
    for a, b in zip(pts, pts[1:] + pts[:1]):
        a, b = Vector(a), Vector(b)
        mid = (a + b) / 2
        out = (mid - centre).normalized()
        n = Vector(((b - a).y, -(b - a).x)).normalized()
        n = n if n.dot(out) > 0 else -n
        a2, b2 = a + n * 2.0, b + n * 2.0
        kit.truss(tuple(a2), tuple(b2), EDGE_TOP - 6.0, EDGE_TOP + 1.0, 3.0, 1.2, STEEL, panel=8.0, brace=0.9)


bowl()
roof()
columns()
struts()
cores()
aisles(LOWER_TIER, AISLES_LOW)
aisles(UPPER_TIER, AISLES_HIGH)
frame()
kit.finish("galatasaray_stadium")
