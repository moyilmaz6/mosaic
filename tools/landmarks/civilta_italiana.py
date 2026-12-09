import math

import bmesh
import bpy
from mathutils import Vector

import kit

STONE, SHADE, STATUE = "marble", "marble_shade", "marble"

HALF = 25.8
PLINTH = 3.0
PROUD = 0.4
TOP = 57.75
PARAPET, SUNK = 1.0, 0.8
WELL_X, WELL_Y, WELL_DEPTH = 8.1, 4.8, 10.0

MARGIN = 1.85
ARCH = 4.05
PIER = (2 * HALF - 2 * MARGIN - 9 * ARCH) / 8
DEPTH = 2.0
SEGMENTS = 8
GROUND_CROWN = 7.2
ROW = 9.06
PITCH = 8.1
UPPER = 6.07

BOTTOMS = [0.0] + [ROW + i * PITCH for i in range(5)]
CROWNS = [GROUND_CROWN] + [b + UPPER for b in BOTTOMS[1:]]
TOPS = BOTTOMS[1:] + [BOTTOMS[-1] + PITCH]
CENTRES = [-HALF + MARGIN + ARCH / 2 + j * (ARCH + PIER) for j in range(9)]

LINES = [
    (52.8, "VN POPOLO DI POETI DI ARTISTI DI EROI"),
    (51.6, "DI SANTI DI PENSATORI DI SCIENZIATI"),
    (50.3, "DI NAVIGATORI DI TRASMIGRATORI"),
]
LETTER = 0.85
TEXT_WIDTH = 28.5
CUT = 0.15

STEPS, RISE, TREAD = 10, 0.3, 0.45
STAIR = HALF - MARGIN

STATUES = {0: (0, 1, 2, 6, 7, 8), 1: (0, 1, 2, 3, 5, 6, 7, 8), 2: (0, 1, 2, 6, 7, 8), 3: (0, 1, 2, 3, 5, 6, 7, 8)}
FIGURE = [
    (0.34, 1.0, STATUE),
    (0.38, 2.0, STATUE),
    (0.36, 2.6, STATUE),
    (0.46, 3.55, STATUE),
    (0.2, 3.75, STATUE),
    (0.25, 4.05, STATUE),
    (0.0, 4.4, STATUE),
]

DIOSCURI = [(39.2, 53.5), (-39.4, 53.3), (-39.0, -44.8), (38.6, -44.3)]
PEDESTAL = 4.0
RIDER = [(0.35, 0.0), (0.42, 1.4), (0.4, 2.2), (0.55, 3.4), (0.22, 3.7), (0.3, 4.0), (0.0, 4.5)]

NORMALS = [Vector((0.0, 1.0)), Vector((1.0, 0.0)), Vector((0.0, -1.0)), Vector((-1.0, 0.0))]


class Mesh:
    def __init__(self):
        self.bm = bmesh.new()
        self.verts = {}
        self.colours = []

    def vert(self, p):
        key = tuple(round(c, 4) for c in p)
        if key not in self.verts:
            self.verts[key] = self.bm.verts.new(key)
        return self.verts[key]

    def face(self, points, toward, colour):
        n = Vector((0.0, 0.0, 0.0))
        for a, b in zip(points, points[1:] + points[:1]):
            n += Vector(a).cross(Vector(b))
        if n.dot(Vector(toward)) < 0:
            points = points[::-1]
        if colour not in self.colours:
            self.colours.append(colour)
        f = self.bm.faces.new([self.vert(p) for p in points])
        f.material_index = self.colours.index(colour)

    def finish(self, name):
        mesh = bpy.data.meshes.new(name)
        self.bm.to_mesh(mesh)
        for colour in self.colours:
            mesh.materials.append(kit.material(colour))
        bpy.context.scene.collection.objects.link(bpy.data.objects.new(name, mesh))


mesh = Mesh()


# Face k: u runs along the face (toward face k + 1's side), v outward from the facade line, z up.
class Face:
    def __init__(self, k):
        self.k = k
        self.n = NORMALS[k]
        self.t = NORMALS[(k + 1) % 4]
        self.out = (self.n.x, self.n.y, 0.0)

    def at(self, u, v, z):
        p = self.n * (HALF + v) + self.t * u
        return (p.x, p.y, z)

    def along(self, du, dz):
        return (self.t.x * du, self.t.y * du, dz)

    def rect(self, u0, u1, z0, z1, colour, v=0.0):
        mesh.face([self.at(u0, v, z0), self.at(u1, v, z0), self.at(u1, v, z1), self.at(u0, v, z1)], self.out, colour)

    def pocket(self, outline, depth, wall, back):
        centre = Vector((sum(p[0] for p in outline) / len(outline), sum(p[1] for p in outline) / len(outline)))
        n = len(outline)
        for i in range(n):
            (pu, pz), (qu, qz) = outline[i], outline[(i + 1) % n]
            inward = centre - Vector(((pu + qu) / 2, (pz + qz) / 2))
            quad = [self.at(pu, 0.0, pz), self.at(qu, 0.0, qz), self.at(qu, -depth, qz), self.at(pu, -depth, pz)]
            mesh.face(quad, self.along(inward.x, inward.y), wall)
        mesh.face([self.at(u, -depth, z) for u, z in outline], self.out, back)


def arch_outline(uc, z0, crown):
    r = ARCH / 2
    spring = crown - r
    arc = [(uc - r * math.cos(math.pi * i / SEGMENTS), spring + r * math.sin(math.pi * i / SEGMENTS)) for i in range(1, SEGMENTS)]
    return [(uc - r, z0), (uc - r, spring), *arc, (uc + r, spring), (uc + r, z0)]


def arcade(face):
    for z0, crown, z1 in zip(BOTTOMS, CROWNS, TOPS):
        z0, crown, z1 = z0 + PLINTH, crown + PLINTH, z1 + PLINTH
        edges = [-HALF] + [e for uc in CENTRES for e in (uc - ARCH / 2, uc + ARCH / 2)] + [HALF]
        for u0, u1 in zip(edges[::2], edges[1::2]):
            face.rect(u0, u1, z0, z1, STONE)
        for uc in CENTRES:
            outline = arch_outline(uc, z0, crown)
            mesh.face([face.at(uc - ARCH / 2, 0.0, z1), *[face.at(u, 0.0, z) for u, z in outline[1:-1]], face.at(uc + ARCH / 2, 0.0, z1)], face.out, STONE)
            face.pocket(outline, DEPTH, SHADE, "void")


def words(line):
    width = TEXT_WIDTH / len(line)
    start = 0
    for word in line.split(" "):
        yield -TEXT_WIDTH / 2 + start * width, -TEXT_WIDTH / 2 + (start + len(word)) * width
        start += len(word) + 1


def attic(face):
    z = PLINTH + TOPS[-1]
    for centre, line in sorted(LINES):
        z0, z1 = PLINTH + centre - LETTER / 2, PLINTH + centre + LETTER / 2
        face.rect(-HALF, HALF, z, z0, STONE)
        blocks = sorted((-s1, -s0) for s0, s1 in words(line))
        edges = [-HALF] + [e for block in blocks for e in block] + [HALF]
        for u0, u1 in zip(edges[::2], edges[1::2]):
            face.rect(u0, u1, z0, z1, STONE)
        for u0, u1 in blocks:
            face.pocket([(u0, z0), (u1, z0), (u1, z1), (u0, z1)], CUT, SHADE, SHADE)
        z = z1
    face.rect(-HALF, HALF, z, TOP, STONE)


def plinth(face):
    s = PROUD
    mesh.face([face.at(-HALF, 0.0, PLINTH), face.at(HALF, 0.0, PLINTH), face.at(HALF + s, s, PLINTH), face.at(-HALF - s, s, PLINTH)], (0, 0, 1), SHADE)
    if face.k % 2:
        face.rect(-HALF - s, HALF + s, 0.0, PLINTH, SHADE, v=s)
        return
    face.rect(-HALF - s, -STAIR, 0.0, PLINTH, SHADE, v=s)
    face.rect(STAIR, HALF + s, 0.0, PLINTH, SHADE, v=s)
    profile = []
    for k in range(STEPS):
        v = s + k * TREAD
        z = PLINTH - (k + 1) * RISE
        face.rect(-STAIR, STAIR, z, z + RISE, STONE, v=v)
        if z > 0.0:
            mesh.face([face.at(-STAIR, v, z), face.at(STAIR, v, z), face.at(STAIR, v + TREAD, z), face.at(-STAIR, v + TREAD, z)], (0, 0, 1), STONE)
        profile += [(v, z), (v + TREAD, z)] if z > 0.0 else [(v, 0.0)]
    profile.append((s, 0.0))
    for u, sign in ((-STAIR, -1), (STAIR, 1)):
        mesh.face([face.at(u, v, z) for v, z in profile], face.along(sign, 0.0), STONE)


def statues(face):
    for j in STATUES[face.k]:
        x, y, _ = face.at(CENTRES[j], -DEPTH / 2, 0.0)
        kit.box(x - 0.55, y - 0.55, PLINTH, x + 0.55, y + 0.55, PLINTH + 1.0, STONE)
        kit.lathe([(r, PLINTH + z, c) for r, z, c in FIGURE], STATUE, x, y, segments=8)


def roof():
    inner = HALF - PARAPET
    low = TOP - SUNK
    for k in range(4):
        face = Face(k)
        mesh.face([face.at(-HALF, 0.0, TOP), face.at(HALF, 0.0, TOP), face.at(inner, -PARAPET, TOP), face.at(-inner, -PARAPET, TOP)], (0, 0, 1), STONE)
        mesh.face([face.at(-inner, -PARAPET, low), face.at(inner, -PARAPET, low), face.at(inner, -PARAPET, TOP), face.at(-inner, -PARAPET, TOP)], (-face.n.x, -face.n.y, 0.0), SHADE)
    roof_slabs = [
        [(-inner, WELL_Y), (inner, WELL_Y), (inner, inner), (-inner, inner)],
        [(-inner, -inner), (inner, -inner), (inner, -WELL_Y), (-inner, -WELL_Y)],
        [(WELL_X, -WELL_Y), (inner, -WELL_Y), (inner, WELL_Y), (WELL_X, WELL_Y)],
        [(-inner, -WELL_Y), (-WELL_X, -WELL_Y), (-WELL_X, WELL_Y), (-inner, WELL_Y)],
    ]
    for slab in roof_slabs:
        mesh.face([(x, y, low) for x, y in slab], (0, 0, 1), SHADE)
    floor = low - WELL_DEPTH
    corners = [(-WELL_X, -WELL_Y), (WELL_X, -WELL_Y), (WELL_X, WELL_Y), (-WELL_X, WELL_Y)]
    for (ax, ay), (bx, by) in zip(corners, corners[1:] + corners[:1]):
        mesh.face([(ax, ay, floor), (bx, by, floor), (bx, by, low), (ax, ay, low)], (-(ax + bx), -(ay + by), 0.0), SHADE)
    mesh.face([(x, y, floor) for x, y in corners], (0, 0, 1), SHADE)


def dioscuro(x, y):
    turn = 0.0 if y > 0 else 180.0
    with kit.frame(x, y, turn=turn, mirror=(x > 0) != (y < 0)):
        kit.prism([(-2.4, 0.0), (2.4, 0.0), (2.1, PEDESTAL), (-2.1, PEDESTAL)], -1.4, 1.4, SHADE, axis="y")
        z = PEDESTAL
        kit.tube([(0.5, 0.0, z), (0.6, 0.0, z + 1.9)], [0.4, 0.45], STATUE, segments=6)
        kit.tube([(1.2, 0.0, z + 1.6), (0.8, 0.0, z + 2.0), (-0.6, 0.0, z + 3.5), (-0.9, 0.0, z + 3.9)], [0.0, 0.75, 0.8, 0.0], STATUE, segments=8)
        kit.tube([(-0.5, 0.0, z + 3.6), (-1.0, 0.0, z + 4.7), (-1.5, 0.0, z + 5.1), (-1.9, 0.0, z + 4.8)], [0.45, 0.35, 0.3, 0.0], STATUE, segments=6)
        kit.tube([(-0.7, 0.0, z + 3.1), (-1.4, 0.0, z + 2.9), (-1.6, 0.0, z + 2.2)], [0.25, 0.2, 0.0], STATUE, segments=6)
        kit.lathe([(r, z + h) for r, h in RIDER], STATUE, 1.4, 0.3, segments=8)


for k in range(4):
    face = Face(k)
    plinth(face)
    arcade(face)
    attic(face)
    statues(face)
roof()
for x, y in DIOSCURI:
    dioscuro(x, y)

mesh.finish("civilta_italiana_body")
kit.finish("civilta_italiana")
