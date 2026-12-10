import random

import kit

WALL, GLAZING, WHITE = "anthracite", "glass", "steel"
EVERGREEN, BED_GREEN, LIGHT = "cypress", "oak", "plane"

JUT = 3.25
LOBBY = 6.0
PITCH = 3.9
PLANT_ROOM = (0.55, 0.45)

SLAB, PROUD = 0.6, 0.15
PLANTER, BED = 0.9, 0.9
LIP = 1.0
SPAN, GAP = (3.5, 8.0), (2.5, 5.5)
SHIFT, SNAP, SKIP = 1.2, 1.5, 0.15
WINDOW, HEAD, REVEAL = 1.6, 2.6, 0.3

NORMALS = [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)]


def level(f):
    return LOBBY + f * PITCH


def snap(face, a, b):
    a, b = max(a, -face.reach), min(b, face.reach)
    if a < -face.reach + SNAP:
        a = -face.reach
    if b > face.reach - SNAP:
        b = face.reach
    return a, b


def walk(face, rnd):
    out, u, on = [], -face.reach - rnd.uniform(0.0, SPAN[1]), rnd.random() < 0.5
    while u < face.reach:
        length = rnd.uniform(*(SPAN if on else GAP))
        a, b = snap(face, u, u + length)
        if on and b - a >= SPAN[0] * 0.75:
            out.append((a, b))
        u, on = u + length, not on
    return out


def covered(floors, f, u):
    return f + 1 < len(floors) and any(a - 0.5 <= u <= b + 0.5 for a, b in floors[f + 1])


def hedge(face, u0, u1, v, z, rnd, colour, size=(0.9, 1.3)):
    lobes = []
    u = u0 + 0.5
    while u < u1 - 0.5:
        r = rnd.uniform(*size)
        x, y, _ = face.at(u, v + rnd.uniform(-0.3, 0.3))
        lobes.append((x, y, z + 0.45 * r, r, r, r * rnd.uniform(0.75, 1.0), 1))
        u += r * rnd.uniform(1.3, 1.7)
    if lobes:
        kit.clumps(lobes, colour, frequency=1)


def tree(x, y, z, height, r, lean, rnd, colour):
    side = (-lean[1], lean[0])
    s = rnd.uniform(-1.0, 1.0)
    lobes = [
        (lean[0] * 0.6, lean[1] * 0.6, height - r * 0.85, r, r, r * 0.85),
        (lean[0] + side[0] * s, lean[1] + side[1] * s, height - r * 1.6, r * 0.85, r * 0.85, r * 0.7),
        (-side[0] * s * 1.2, -side[1] * s * 1.2, height - r * 1.3, r * 0.75, r * 0.75, r * 0.7),
    ]
    kit.clumps([(*lobe, 1) for lobe in lobes], colour, x=x, y=y, z=z)


def spill(face, u, z, rnd, colour):
    x, y, _ = face.at(u, JUT + 0.15)
    ox, oy, _ = face.at(u, JUT + 0.75)
    kit.drop(x, y, z, rnd.uniform(0.55, 0.8), rnd.uniform(1.8, 3.0), colour, lean=(ox - x, oy - y), segments=5, rings=3)


# One Bosco Verticale tower, `half_x` by `half_y` to its balcony edges, `floors` storeys, its plant room up to `top`; faces in `south_west` lean evergreen, `bays` windows on the short and long faces.
def tower(name, half_x, half_y, floors, top, south_west, bays):
    body_x, body_y = half_x - JUT, half_y - JUT
    roof_level = LOBBY + floors * PITCH

    # Face k: u along the wall (toward face k + 1), v outward from the body, z up; long faces carry their balconies round the corners.
    class Face:
        def __init__(self, k):
            self.k = k
            self.n = NORMALS[k]
            self.t = NORMALS[(k + 1) % 4]
            self.long = k % 2 == 1
            self.half = body_y if self.long else body_x
            self.reach = half_y if self.long else body_x
            self.depth = body_x if self.long else body_y
            self.out = (*self.n, 0.0)

        def at(self, u, v, z=0.0):
            return (self.n[0] * (self.depth + v) + self.t[0] * u, self.n[1] * (self.depth + v) + self.t[1] * u, z)

        def box(self, u0, u1, v0, v1, z0, z1, colour, top=None):
            a, b = self.at(u0, v0), self.at(u1, v1)
            kit.box(min(a[0], b[0]), min(a[1], b[1]), z0, max(a[0], b[0]), max(a[1], b[1]), z1, colour, top=top)

        def rect(self, u0, u1, z0, z1, colour, v=0.0):
            kit.face([self.at(u0, v, z0), self.at(u1, v, z0), self.at(u1, v, z1), self.at(u0, v, z1)], self.out, colour)

        def window(self, u0, u1, z0, z1):
            corners = [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]
            for i, (du, dz) in enumerate([(0.0, 1.0), (-1.0, 0.0), (0.0, -1.0), (1.0, 0.0)]):
                (pu, pz), (qu, qz) = corners[i], corners[(i + 1) % 4]
                quad = [self.at(pu, 0.0, pz), self.at(qu, 0.0, qz), self.at(qu, -REVEAL, qz), self.at(pu, -REVEAL, pz)]
                kit.face(quad, (self.t[0] * du, self.t[1] * du, dz), WALL)
            kit.face([self.at(u, -REVEAL, z) for u, z in corners], self.out, GLAZING)

    # Each floor's balconies sit mostly over the gaps of the floor below, their ends shifted, so trees get two storeys.
    def layout(face):
        rnd = random.Random(f"{name}-layout-{face.k}")
        floors_out = [walk(face, rnd)]
        for _ in range(1, floors):
            edges = [-face.reach] + [e for seg in floors_out[-1] for e in seg] + [face.reach]
            out = []
            for a, b in zip(edges[::2], edges[1::2]):
                if rnd.random() < SKIP:
                    continue
                a, b = snap(face, a + rnd.uniform(-SHIFT, SHIFT), b + rnd.uniform(-SHIFT, SHIFT))
                if b - a > 2 * SPAN[0] + GAP[0] and rnd.random() < 0.5:
                    cut = rnd.uniform(a + SPAN[0], b - SPAN[0] - GAP[0])
                    out += [(a, cut), (cut + GAP[0], b)]
                elif b - a >= SPAN[0] * 0.75:
                    out.append((a, b))
            if not out:
                out = walk(face, rnd)
            floors_out.append(out)
        return floors_out

    def storey(face, z0, z1):
        count = bays[face.long]
        bay = 2 * face.half / count
        edges = [-face.half]
        for b in range(count):
            uc = -face.half + bay * (b + 0.5)
            edges += [uc - WINDOW / 2, uc + WINDOW / 2]
            face.window(uc - WINDOW / 2, uc + WINDOW / 2, z0, z0 + HEAD)
            face.rect(uc - WINDOW / 2, uc + WINDOW / 2, z0 + HEAD, z1, WALL)
        edges.append(face.half)
        for u0, u1 in zip(edges[::2], edges[1::2]):
            face.rect(u0, u1, z0, z1, WALL)

    def slab(z):
        outer = [(-body_x - PROUD, -body_y - PROUD), (body_x + PROUD, -body_y - PROUD), (body_x + PROUD, body_y + PROUD), (-body_x - PROUD, body_y + PROUD)]
        inner = [(-body_x, -body_y), (body_x, -body_y), (body_x, body_y), (-body_x, body_y)]
        for i in range(4):
            j = (i + 1) % 4
            mid = ((outer[i][0] + outer[j][0]) / 2, (outer[i][1] + outer[j][1]) / 2, 0.0)
            kit.face([(*outer[i], z - SLAB), (*outer[j], z - SLAB), (*outer[j], z), (*outer[i], z)], mid, WALL)
            for zz, up in ((z, 1.0), (z - SLAB, -1.0)):
                kit.face([(*outer[i], zz), (*outer[j], zz), (*inner[j], zz), (*inner[i], zz)], (0.0, 0.0, up), WALL)

    def leaf(face, rnd):
        roll = rnd.random()
        if face.k in south_west:
            return EVERGREEN if roll < 0.55 else BED_GREEN if roll < 0.85 else LIGHT
        return LIGHT if roll < 0.45 else BED_GREEN if roll < 0.85 else EVERGREEN

    def balconies(face):
        lean = tuple(0.6 * c for c in face.n)
        plan = layout(face)
        for f, segments in enumerate(plan):
            z = level(f)
            for u0, u1 in segments:
                rnd = random.Random(f"{name}-plants-{face.k}-{f}-{u0:.2f}")
                face.box(u0, u1, 0.0, JUT, z - SLAB, z, WHITE, top=BED_GREEN)
                face.box(u0, u1, JUT - LIP, JUT, z, z + LIP, WHITE)
                hedge(face, u0, u1, JUT - 0.6, z, rnd, leaf(face, rnd))
                count = max(1, round((u1 - u0) / rnd.uniform(6.0, 7.5)))
                for i in range(count):
                    u = u0 + (u1 - u0) * (i + rnd.uniform(0.3, 0.7)) / count
                    x, y, _ = face.at(u, JUT - rnd.uniform(1.0, 1.4))
                    if covered(plan, f, u):
                        tree(x, y, z, PITCH - SLAB - 0.3, rnd.uniform(1.1, 1.35), lean, rnd, leaf(face, rnd))
                    else:
                        height = rnd.uniform(5.2, 2 * PITCH - SLAB - 0.4)
                        tree(x, y, z, height, min(rnd.uniform(1.5, 1.9), height / 2.6), lean, rnd, leaf(face, rnd))
                u = u0 + rnd.uniform(0.5, 2.5)
                while u < u1 - 0.5:
                    spill(face, u, z + 0.3, rnd, leaf(face, rnd))
                    u += rnd.uniform(2.5, 5.0)

    def lobby():
        inset = 1.2
        kit.box(-body_x + inset, -body_y + inset, 0.0, body_x - inset, body_y - inset, LOBBY - SLAB, GLAZING)
        corners = [(-body_x, -body_y), (body_x, -body_y), (body_x, body_y), (-body_x, body_y)]
        kit.face([(x, y, LOBBY - SLAB) for x, y in corners], (0.0, 0.0, -1.0), WALL)
        for sx in (-1, 1):
            for sy in (-1, 1):
                x, y = sx * (body_x - 0.6), sy * (body_y - 0.6)
                kit.box(x - 0.6, y - 0.6, 0.0, x + 0.6, y + 0.6, LOBBY - SLAB, WALL)

    def roof(faces):
        corners = [(-body_x, -body_y), (body_x, -body_y), (body_x, body_y), (-body_x, body_y)]
        kit.face([(x, y, roof_level) for x, y in corners], (0.0, 0.0, 1.0), WALL)
        px, py = PLANT_ROOM[0] * body_x, PLANT_ROOM[1] * body_y
        kit.box(-px, -py, roof_level, px, py, top, WALL)
        for face in faces:
            rnd = random.Random(f"{name}-roof-{face.k}")
            face.box(-face.half, face.half, -BED, 0.0, roof_level, roof_level + PLANTER, WHITE, top=BED_GREEN)
            hedge(face, -face.half, face.half, -BED / 2, roof_level + PLANTER, rnd, BED_GREEN)
            u = -face.half + rnd.uniform(1.5, 2.5)
            while u < face.half - 1.0:
                x, y, _ = face.at(u, -BED / 2)
                height = top + 0.5 - roof_level - PLANTER
                tree(x, y, roof_level + PLANTER, height, min(rnd.uniform(1.6, 2.0), height / 2.4), (0.0, 0.0), rnd, leaf(face, rnd))
                u += rnd.uniform(3.5, 5.0)

    faces = [Face(k) for k in range(4)]
    lobby()
    for f in range(floors + 1):
        slab(level(f))
    for f in range(floors):
        for face in faces:
            storey(face, level(f), level(f + 1) - SLAB)
    for face in faces:
        balconies(face)
    roof(faces)

    kit.finish(name)
