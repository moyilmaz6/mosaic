import itertools
import math

import bmesh
import bpy
from mathutils import Vector

import kit

ARENA_A, ARENA_B = 43.2, 26.1
SEGMENTS = 96

OUTER = 50.5
WALL = 2.9
RING = 38.5
RING_IN = 35.0
WEST, EAST = -82.0, 87.0

E1, E2, E3, TOP = 10.6, 22.4, 33.9, 48.5
ENTABLATURE = 2.0
ATTIC_CORNICE = 1.6
SOUTH_TOP = 31.5
CAVEA_TOP = 26.0
COLUMN_R = 0.5
FLOOR_X = 20.0


def axes(d):
    return ARENA_A + d, ARENA_B + d


def point(d, t):
    a, b = axes(d)
    t = math.radians(t)
    return Vector((a * math.sin(t), b * math.cos(t)))


def normal(d, t):
    a, b = axes(d)
    t = math.radians(t)
    return Vector((math.sin(t) / a, math.cos(t) / b)).normalized()


def tangent(d, t):
    a, b = axes(d)
    t = math.radians(t)
    return Vector((a * math.cos(t), -b * math.sin(t), 0.0)).normalized()


def ring(d, start=0.0, end=360.0, inward=False):
    return kit.Ellipse(*axes(d), start, end, inward=inward)


def bays(d, path):
    return round(80 * path.length / ring(d).length)


def param(path, u):
    p = Vector(path.point(u))
    return math.degrees(math.atan2(p.x / path.a, p.y / path.b))


def part(path, u0, u1):
    return kit.Ellipse(path.a, path.b, param(path, u0), param(path, u1))


def grid(start, end, segments=SEGMENTS):
    step = 360.0 / segments
    inner = [step * k for k in range(math.floor(start / step) + 1, math.ceil(end / step))]
    inner = [t for t in inner if t - start > step / 4 and end - t > step / 4]
    return [start, *inner, end]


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

    def face(self, points, toward, colour, smooth=False):
        n = Vector((0.0, 0.0, 0.0))
        for a, b in zip(points, points[1:] + points[:1]):
            n += Vector(a).cross(Vector(b))
        if n.dot(Vector(toward)) < 0:
            points = points[::-1]
        if colour not in self.colours:
            self.colours.append(colour)
        f = self.bm.faces.new([self.vert(p) for p in points])
        f.material_index = self.colours.index(colour)
        f.smooth = smooth

    def finish(self, name):
        mesh = bpy.data.meshes.new(name)
        self.bm.to_mesh(mesh)
        for colour in self.colours:
            mesh.materials.append(kit.material(colour))
        bpy.context.scene.collection.objects.link(bpy.data.objects.new(name, mesh))


mesh = Mesh()


def at(d, t, z):
    p = point(d, t)
    return (p.x, p.y, z)


# Revolves (d, z, colour) points round the ellipse family from t start to end; the solid lies right of the walk.
def sweep(profile, start=0.0, end=360.0, segments=SEGMENTS):
    ts = grid(start, end, segments)
    for (d0, z0, colour), (d1, z1, _) in itertools.pairwise(profile):
        for ta, tb in itertools.pairwise(ts):
            n = normal((d0 + d1) / 2, (ta + tb) / 2)
            toward = (-(z1 - z0) * n.x, -(z1 - z0) * n.y, d1 - d0)
            mesh.face([at(d0, ta, z0), at(d0, tb, z0), at(d1, tb, z1), at(d1, ta, z1)], toward, colour, smooth=True)


# A solid band between rings d0 and d1 from t start to end, its top sloping from z_start to z_end.
def band(d0, d1, start, end, z_start, z_end, colour):
    ts = grid(start, end)

    def z(t):
        return z_start + (z_end - z_start) * (t - start) / (end - start)

    for ta, tb in itertools.pairwise(ts):
        tm = (ta + tb) / 2
        n = normal(d1, tm)
        for d, sign in ((d1, 1), (d0, -1)):
            quad = [at(d, ta, 0.0), at(d, tb, 0.0), at(d, tb, z(tb)), at(d, ta, z(ta))]
            mesh.face(quad, (sign * n.x, sign * n.y, 0.0), colour, smooth=True)
        mesh.face([at(d0, ta, z(ta)), at(d1, ta, z(ta)), at(d1, tb, z(tb)), at(d0, tb, z(tb))], (0, 0, 1), colour)
    for t, sign in ((start, -1), (end, 1)):
        quad = [at(d0, t, 0.0), at(d1, t, 0.0), at(d1, t, z(t)), at(d0, t, z(t))]
        mesh.face(quad, tangent(d1, t) * sign, colour)


def half_column(path, u, z0, z1):
    p, n = path.at(u)
    arc = [(COLUMN_R * math.cos(math.pi * i / 4), COLUMN_R * math.sin(math.pi * i / 4)) for i in range(5)]
    with kit.frame(p.x, p.y, turn=math.degrees(math.atan2(n.x, n.y))):
        kit.prism([*arc, (-COLUMN_R, -0.3), (COLUMN_R, -0.3)], z0, z1, "travertine", smooth=True)


def pilaster(path, u, z0, z1):
    p, n = path.at(u)
    with kit.frame(p.x, p.y, turn=math.degrees(math.atan2(n.x, n.y))):
        kit.box(-0.6, -0.3, z0, 0.6, 0.35, z1, "travertine")


def rib(t, d0, d1, low, high):
    p0, p1 = point(d0, t), point(d1, t)
    length = (p1 - p0).length
    with kit.frame(p0.x, p0.y, turn=math.degrees(math.atan2(p1.x - p0.x, p1.y - p0.y))):
        kit.prism([(0.0, low - 0.2), (length, low - 0.2), (length, high), (0.0, low + 1.0)], -0.6, 0.6, "brick", axis="x")


outer = ring(OUTER, WEST, EAST)
count = bays(OUTER, outer)
bay = outer.length / count
for z0, z1, sill in ((0.0, E1, 0.0), (E1, E2, E1 + 1.2), (E2, E3, E2 + 1.2)):
    head = z1 - ENTABLATURE - 0.6
    kit.openings(outer, count, z0, z1, 4.2, sill, head, "travertine", "void", depth=2.4, back=0.5, arch=True)
    for k in range(1, count):
        half_column(outer, k * bay, z0, z1 - ENTABLATURE)
    kit.wall(outer, z1 - ENTABLATURE, z1, 0.55, "travertine", offset=0.55, step=bay)

windows = math.floor((count - 0.5) / 2)
attic = (E3, TOP)
kit.wall(part(outer, 0.0, bay / 2), *attic, WALL, "travertine", step=bay / 2)
pierced = part(outer, bay / 2, (0.5 + 2 * windows) * bay)
inside = kit.Ellipse(*axes(OUTER - WALL), math.degrees(pierced.t0), math.degrees(pierced.t1), inward=True)
for side in (pierced, inside):
    kit.openings(side, windows, *attic, 2.0, E3 + 5.5, E3 + 7.7, "travertine", "void", depth=0.8, back=WALL / 2 - 0.8)
kit.wall(part(outer, (0.5 + 2 * windows) * bay, outer.length), *attic, WALL, "travertine", step=bay / 2)
for k in range(1, count):
    pilaster(outer, k * bay, E3, TOP - ATTIC_CORNICE)
kit.wall(outer, TOP - ATTIC_CORNICE, TOP, 0.9, "travertine", offset=0.9, step=bay)

inner = ring(RING_IN, WEST, EAST, inward=True)
kit.openings(
    inner,
    bays(RING_IN, inner),
    CAVEA_TOP,
    E3,
    3.0,
    CAVEA_TOP + 1.0,
    E3 - 1.5,
    "brick",
    "void",
    1.5,
    1.5,
    arch=True,
    segments=4,
)
sweep([(RING_IN + 3.0, E3, "travertine_shade"), (OUTER - WALL, E3, "travertine_shade")], WEST, EAST)

south = ring(RING, EAST, 360.0 + WEST)
arches = bays(RING, south)
for z0, z1, sill, head in ((0.0, E1, 0.0, 8.0), (E1, E2, E1 + 1.2, E2 - 2.6)):
    kit.openings(south, arches, z0, z1, 3.4, sill, head, "travertine", "void", 2.0, 1.5, arch=True, segments=4)
kit.openings(south, arches, E2, SOUTH_TOP, 1.6, E2 + 3.5, E2 + 5.5, "brick", "void", depth=1.0, back=2.5)
for z in (E1, E2):
    kit.wall(south, z - 0.8, z, 0.4, "travertine", offset=0.4, step=south.length / arches)

band(OUTER - WALL, OUTER + 0.2, WEST - 8.0, WEST, 26.0, TOP, "brick")
band(RING_IN + 3.0, OUTER - WALL, WEST - 8.0, WEST, 20.0, E3, "brick")
band(OUTER - WALL, OUTER + 0.2, EAST, EAST + 10.5, TOP, 8.0, "brick")
band(RING_IN + 3.0, OUTER - WALL, EAST, EAST + 10.5, E3, 6.0, "brick")

sweep(
    [
        (0.0, 0.0, "brick"),
        (0.0, 4.5, "travertine"),
        (2.5, 4.5, "brick"),
        (2.5, 7.0, "brick_shade"),
        (9.0, 7.0, "brick"),
        (9.0, 12.0, "travertine_shade"),
        (15.0, 12.0, "brick"),
        (15.0, 16.0, "travertine_shade"),
        (21.0, 16.0, "brick"),
        (21.0, 20.0, "travertine_shade"),
        (27.0, 20.0, "brick"),
        (27.0, CAVEA_TOP, "travertine_shade"),
        (RING_IN, CAVEA_TOP, "travertine_shade"),
    ],
    segments=72,
)
for k in range(80):
    rib(360.0 * (k + 0.5) / 80, 9.0, 26.8, 12.0, CAVEA_TOP - 0.2)

edge = [tuple(point(-0.05, 360.0 * k / SEGMENTS)) for k in range(SEGMENTS)]
kit.prism(edge, 0.0, 0.25, "brick_shade")
for d in (-4.0, -8.0):
    kit.wall(ring(d), 0.25, 3.0, 1.2, "brick", step=6.0)
a, b = axes(-8.0)
for y in (1.5, 5.0, 8.5, 12.0, 15.5):
    x = a * math.sqrt(1 - (y / b) ** 2)
    for s in (-1, 1):
        kit.box(-x, s * y - 0.5, 0.25, min(x, FLOOR_X), s * y + 0.5, 3.0, "brick")
a, b = axes(-0.05)
reach = math.degrees(math.asin(FLOOR_X / a))
floor = [tuple(point(-0.05, t)) for t in [reach + (180.0 - 2 * reach) * i / 24 for i in range(25)]]
kit.prism(floor, 3.0, 3.5, "travertine_shade")

mesh.finish("colosseum_sweeps")
kit.finish("colosseum")
