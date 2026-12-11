import bisect
import itertools
import json
import math
import struct
import tomllib
from contextlib import contextmanager
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

ROOT = Path(__file__).resolve().parents[2]
MODELS = ROOT / "examples/look/models"
LOOK = ROOT / "examples/look/style.toml"

MAX_VERTICES = 65_535
MAX_COLOURS = 7
SMOOTH_ANGLE = 50.0
EARTH = 6378137.0
SHADING = 0.3
REACH = 4.0
RAYS = 48
GROUND = 0.4
GROUND_M = 8.0
CELL = 8.0
EVEN = 0.03

PALETTE = {
    "travertine": "#e3dccf",
    "travertine_shade": "#c3baab",
    "void": "#786f66",
    "brick": "#c2b1a1",
    "brick_shade": "#a09082",
    "ochre": "#ddc59c",
    "ochre_shade": "#bea783",
    "limestone": "#cfbb9e",
    "limestone_shade": "#af9b82",
    "honey": "#e6d6b6",
    "honey_shade": "#c6b596",
    "turquoise": "#3a9497",
    "azure": "#a8c4e2",
    "azure_shade": "#86a2c2",
    "aqua": "#a9d4d0",
    "aqua_shade": "#88b3af",
    "glass": "#5f6b78",
    "glass_pale": "#9db3c6",
    "steel": "#d8dcdf",
    "anthracite": "#6b6f75",
    "concrete": "#cbc6be",
    "brick_red": "#b58a74",
    "brick_red_shade": "#96705d",
    "brick_orange": "#c8865a",
    "tile": "#c98f6e",
    "copper": "#9cb8a4",
    "copper_dark": "#6f8a80",
    "glass_light": "#b4c6d6",
    "porphyry": "#d2b8a6",
    "girder_red": "#c4574c",
    "seat_blue": "#7d9ccf",
    "verde": "#7f9a8a",
    "rose": "#e2c4b8",
    "piperno": "#9a958f",
    "verde_dark": "#566f62",
    "seat_violet": "#8f76c0",
    "brick_vermilion": "#b8604a",
    "brick_vermilion_shade": "#954d3c",
    "garnet": "#9a3a4c",
    "seat_blue_deep": "#4f6fa8",
    "seat_navy": "#3b4f7d",
    "seat_yellow": "#f2b632",
    "salmon": "#e0a886",
    "granite": "#bfc3c5",
    "brick_ochre": "#dcb088",
    "albero": "#d8a64e",
    "trencadis": "#f3f5f6",
    "trencadis_blue": "#4853ae",
    "marble": "#f1eee6",
    "marble_shade": "#c8c3b7",
    "lead": "#a0a6ab",
    "lead_shade": "#81878d",
    "lead_pale": "#c8d6e3",
    "terracotta": "#b09888",
    "bronze": "#5a6a60",
    "bronze_dark": "#4f4a42",
    "gilt": "#ccb078",
    "gold": "#ecc04a",
    "gold_shade": "#c99a2e",
    "emerald": "#4f9a63",
    "sky": "#8ebcea",
    "sky_shade": "#6c9acb",
    "aqua_deep": "#79c7bd",
    "aqua_deep_shade": "#5ba69c",
    "stucco_yellow": "#eccd5c",
    "brick_salmon": "#d08c78",
    "brick_salmon_shade": "#ad6f5d",
    "timber": "#9a774c",
    "crimson": "#c23a3c",
    "stucco_pale": "#ecdba0",
    "stucco_pale_shade": "#c9b981",
    "stucco_lime": "#dcd69c",
    "stucco_lime_shade": "#b8b27c",
    "azure_pale": "#bed4e4",
    "rose_deep": "#d8a294",
    "brick_brown": "#8a4636",
    "stone_dark": "#786f66",
    "khaki": "#8f9174",
    "bark": "#8c7b6c",
    "bark_pale": "#ddd8cb",
    "bark_plane": "#b5aa91",
    "plane_patch": "#a19f89",
    "bark_pine": "#a08270",
    "bark_palm": "#a39683",
    "palm_skirt": "#b4a68a",
    "leaf": "#84b876",
    "leaf_young": "#a0c885",
    "stone_pine": "#76a078",
    "cypress": "#5f8f6b",
    "oak": "#74a96b",
    "linden": "#88ba72",
    "plane": "#98c47f",
    "poplar": "#9cc684",
    "birch": "#a8c981",
    "spruce": "#5a8466",
    "scots_pine": "#6e9877",
    "olive": "#a4b799",
    "date_palm": "#90ae85",
    "fan_palm": "#88b27b",
    "coconut_palm": "#94bd7a",
    "acacia": "#95ad76",
    "rain_tree": "#79ae6e",
    "eucalyptus": "#9eb59c",
}


def _linear(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def linear(hex_colour):
    return [_linear(int(hex_colour[i : i + 2], 16) / 255) for i in (1, 3, 5)]


bpy.ops.wm.read_factory_settings(use_empty=True)
_bm = bmesh.new()
_slots: list[str] = []
_stack = [Matrix.Identity(4)]


def material(colour):
    if colour not in PALETTE:
        raise ValueError(f"colour {colour!r} is not in the kit palette")
    m = bpy.data.materials.get(colour)
    if m is None:
        m = bpy.data.materials.new(colour)
        rgba = (*linear(PALETTE[colour]), 1.0)
        bsdf = m.node_tree.nodes["Principled BSDF"]
        bsdf.inputs["Base Color"].default_value = rgba
        bsdf.inputs["Metallic"].default_value = 0.0
        bsdf.inputs["Roughness"].default_value = 1.0
        m.diffuse_color = rgba
        m.use_backface_culling = True
    return m


def _slot(colour):
    material(colour)
    if colour not in _slots:
        _slots.append(colour)
    return _slots.index(colour)


# Everything built inside is moved by (x, y, z), turned `turn` degrees clockwise and, with mirror, flipped east-west first.
@contextmanager
def frame(x=0.0, y=0.0, z=0.0, turn=0.0, mirror=False):
    m = Matrix.Translation((x, y, z)) @ Matrix.Rotation(math.radians(-turn), 4, "Z")
    if mirror:
        m = m @ Matrix.Scale(-1, 4, (1, 0, 0))
    _stack.append(_stack[-1] @ m)
    try:
        yield
    finally:
        _stack.pop()


def _vert(p):
    return _bm.verts.new(_stack[-1] @ Vector(p))


def _face(verts, colour, smooth=False):
    if _stack[-1].determinant() < 0:
        verts = verts[::-1]
    f = _bm.faces.new(verts)
    f.material_index = _slot(colour)
    f.smooth = smooth
    return f


def _normal(points):
    n = Vector((0.0, 0.0, 0.0))
    for a, b in zip(points, points[1:] + points[:1]):
        n += Vector(a).cross(Vector(b))
    return n


class _Verts:
    def __init__(self):
        self.cache = {}

    def __call__(self, p):
        key = tuple(round(c, 4) for c in p)
        if key not in self.cache:
            self.cache[key] = _vert(p)
        return self.cache[key]


def _facing(points, toward, colour, verts=None, smooth=False):
    points = [tuple(p) for p in points]
    if _normal(points).dot(Vector(toward)) < 0:
        points = points[::-1]
    vs = [verts(p) for p in points] if verts else [_vert(p) for p in points]
    vs = [v for i, v in enumerate(vs) if v is not vs[i - 1]]
    if len(vs) >= 3:
        _face(vs, colour, smooth)


class _Welded:
    def __init__(self):
        self.cache = {}

    def __call__(self, p):
        at = _stack[-1] @ Vector(p)
        key = tuple(round(c, 4) for c in at)
        if key not in self.cache:
            self.cache[key] = _bm.verts.new(at)
        return self.cache[key]


_welds: list[_Welded] = []


# Faces drawn inside share the corners they meet at, so shading runs across their edges.
@contextmanager
def welded():
    _welds.append(_Welded())
    try:
        yield
    finally:
        _welds.pop()


# One flat face through points, wound so its front looks along `toward`; welded, a corner repeated next to itself counts once.
def face(points, toward, colour, smooth=False):
    _facing(points, toward, colour, _welds[-1] if _welds else None, smooth)


def _area(points):
    points = list(points)
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))


def _ccw(points):
    return list(points) if _area(points) > 0 else list(points)[::-1]


_AXES = {
    "z": (lambda p, q, w: (p, q, w), False),
    "x": (lambda p, q, w: (w, p, q), False),
    "y": (lambda p, q, w: (p, w, q), True),
}


# Points extruded a to b along axis: "z" plan (x, y), "y" elevation (x, z), "x" (y, z); cap/base/edges[i] colour end b, end a, side i.
def prism(points, a, b, colour, axis="z", cap=None, base=None, edges=None, smooth=False):
    flip = (a > b) != _AXES[axis][1]
    if edges is not None and _ccw(points) != list(points):
        edges = [edges[(-i - 2) % len(points)] for i in range(len(points))]
    points = _ccw(points)
    put, _ = _AXES[axis]
    low = [_vert(put(p, q, a)) for p, q in points]
    high = [_vert(put(p, q, b)) for p, q in points]

    def face(verts, c, s=False):
        _face(verts[::-1] if flip else verts, c, s)

    face(low[::-1], base or colour)
    face(high, cap or colour)
    n = len(points)
    for i in range(n):
        j = (i + 1) % n
        face([low[i], low[j], high[j], high[i]], edges[i] if edges else colour, smooth)


def box(x0, y0, z0, x1, y1, z1, colour, top=None):
    prism([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], z0, z1, colour, cap=top)


# Revolves (r, z[, colour]) points walked up the outside (solid on the left), its rings `squash` x as deep as wide; open ends off the axis get flat caps.
def lathe(profile, colour, x=0.0, y=0.0, segments=48, smooth=True, closed=False, squash=1.0):
    pts = [(p[0], p[1], p[2] if len(p) > 2 else colour) for p in profile]
    angles = [2 * math.pi * j / segments for j in range(segments)]
    rings = []
    for r, z, _ in pts:
        if r <= 1e-6:
            rings.append([_vert((x, y, z))] * segments)
        else:
            rings.append([_vert((x + r * math.cos(t), y + squash * r * math.sin(t), z)) for t in angles])
    bands = len(pts) if closed else len(pts) - 1
    for i in range(bands):
        lo, hi = rings[i], rings[(i + 1) % len(pts)]
        for j in range(segments):
            k = (j + 1) % segments
            quad = [lo[j], lo[k], hi[k], hi[j]]
            unique = [v for n, v in enumerate(quad) if v not in quad[:n]]
            if len(unique) >= 3:
                _face(unique, pts[i][2], smooth)
    if not closed:
        if pts[0][0] > 1e-6:
            _face(rings[0][::-1], pts[0][2])
        if pts[-1][0] > 1e-6:
            _face(rings[-1], pts[-1][2])


def cylinder(r, z0, z1, colour, x=0.0, y=0.0, segments=12, top=None, smooth=True):
    lathe([(r, z0), (r if top is None else top, z1)], colour, x, y, segments, smooth)


# An ellipsoid centred at (x, y, z), radius r across and rise up and down; a low-poly crown.
def blob(r, rise, colour, x=0.0, y=0.0, z=0.0, segments=8, steps=4, smooth=True):
    profile = [(r * math.sin(math.pi * i / steps), z - rise * math.cos(math.pi * i / steps)) for i in range(steps + 1)]
    lathe(profile, colour, x, y, segments, smooth)


def _icosahedron():
    phi = (1 + math.sqrt(5)) / 2
    points = [
        Vector(p).normalized()
        for a, b in itertools.product((-1, 1), repeat=2)
        for p in ((0, a, b * phi), (a, b * phi, 0), (b * phi, 0, a))
    ]
    edge = min((p - q).length for p, q in itertools.combinations(points, 2))
    faces = []
    for tri in itertools.combinations(range(12), 3):
        a, b, c = (points[i] for i in tri)
        if all(abs((p - q).length - edge) < 1e-6 for p, q in ((a, b), (b, c), (c, a))):
            faces.append(tri if (b - a).cross(c - a).dot(a + b + c) > 0 else tri[::-1])
    return points, faces


def _geodesic(frequency):
    points, faces = _icosahedron()
    out = []
    for ia, ib, ic in faces:
        a, b, c = points[ia], points[ib], points[ic]

        def p(i, j):
            return (a + (b - a) * (i / frequency) + (c - a) * (j / frequency)).normalized()

        for i in range(frequency):
            for j in range(frequency - i):
                out.append((p(i, j), p(i + 1, j), p(i, j + 1)))
                if i + j < frequency - 1:
                    out.append((p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)))
    return out


def _reach(d, lobe):
    cx, cy, cz, rx, ry, rz = lobe
    q = [d.x / rx, d.y / ry, d.z / rz]
    c = [cx / rx, cy / ry, cz / rz]
    a = sum(v * v for v in q)
    b = sum(u * v for u, v in zip(q, c))
    disc = b * b - a * (sum(v * v for v in c) - 1.0)
    return (b + math.sqrt(disc)) / a if disc >= 0 else 0.0


def _wobble(d, seed):
    return math.sin(5.1 * d.x + seed) * math.sin(4.3 * d.y + 1.7 * seed) * math.sin(4.7 * d.z + 2.3 * seed)


# One soft crown round (x, y, z): lobes (cx, cy, cz, rx, ry, rz) as seen from the centre, sampled `stretch` x denser at the poles.
def crown(lobes, colour, x=0.0, y=0.0, z=0.0, frequency=3, stretch=1.0, wobble=0.0, seed=0.0, smooth=True):
    verts = _Verts()

    def place(u):
        d = Vector((u.x, u.y, u.z * stretch)).normalized()
        t = max(_reach(d, lobe) for lobe in lobes)
        t *= 1.0 + wobble * _wobble(d, seed)
        return (x + d.x * t, y + d.y * t, z + d.z * t)

    for tri in _geodesic(frequency):
        _face([verts(place(d)) for d in tri], colour, smooth)


def _inside(p, lobe, margin, sag=1.0):
    cx, cy, cz, rx, ry, rz = lobe[:6]
    rz = rz if p.z >= cz else rz * sag
    return ((p.x - cx) / rx) ** 2 + ((p.y - cy) / ry) ** 2 + ((p.z - cz) / rz) ** 2 < (1.0 - margin) ** 2


# Overlapping soft clumps (cx, cy, cz, rx, ry, rz[, frequency]) round (x, y, z), each a geodesic sphere, its lower half squashed to `sag` x rz; faces buried in another are left out.
def clumps(lobes, colour, x=0.0, y=0.0, z=0.0, frequency=2, wobble=0.0, seed=0.0, margin=0.02, smooth=True, sag=1.0):
    verts = _Verts()
    spheres = {}
    for n, lobe in enumerate(lobes):
        cx, cy, cz, rx, ry, rz = lobe[:6]
        f = lobe[6] if len(lobe) > 6 else frequency
        if f not in spheres:
            spheres[f] = _geodesic(f)
        others = lobes[:n] + lobes[n + 1 :]
        for tri in spheres[f]:
            points = []
            for d in tri:
                w = 1.0 + wobble * _wobble(d, seed + n)
                points.append(
                    Vector((cx + d.x * rx * w, cy + d.y * ry * w, cz + d.z * (rz if d.z >= 0 else rz * sag) * w))
                )
            if not all(any(_inside(p, o, margin, sag) for o in others) for p in points):
                _face([verts((x + p.x, y + p.y, z + p.z)) for p in points], colour, smooth)


# Points along a curve from origin, leaving at `bearing` degrees from north and `rise` degrees up, bent `bend` down by its end.
def arch(origin, bearing, rise, length, bend, steps=3):
    b = math.radians(bearing)
    points = [Vector(origin)]
    for i in range(steps):
        e = math.radians(rise - bend * (i + 0.5) / steps)
        points.append(
            points[-1] + Vector((math.sin(b) * math.cos(e), math.cos(b) * math.cos(e), math.sin(e))) * (length / steps)
        )
    return [tuple(p) for p in points]


def _frames(points):
    pts = [Vector(p) for p in points]
    dirs = [(b - a).normalized() for a, b in itertools.pairwise(pts)]
    tangents = [dirs[0]] + [(u + v).normalized() for u, v in itertools.pairwise(dirs)] + [dirs[-1]]
    side = Vector((0.0, 0.0, 1.0)).cross(tangents[0])
    if side.length < 1e-6:
        side = Vector((1.0, 0.0, 0.0)).cross(tangents[0])
    out = []
    for t in tangents:
        side = (side - t * side.dot(t)).normalized()
        out.append((t, side, t.cross(side)))
    return pts, out


# A round tube through points, radius radii[i] at each; open ends, a cap on the last end with cap; paint(i, j) gives the colours of the two triangles of the quad from ring i, side j.
def tube(points, radii, colour, segments=5, cap=False, smooth=True, paint=None):
    pts, frames = _frames(points)
    rings = []
    for p, r, (_, side, up) in zip(pts, radii, frames):
        if r <= 1e-6:
            rings.append([_vert(p)] * segments)
            continue
        angles = [2 * math.pi * j / segments for j in range(segments)]
        rings.append([_vert(p + (side * math.cos(a) + up * math.sin(a)) * r) for a in angles])
    for i, (lo, hi) in enumerate(itertools.pairwise(rings)):
        for j in range(segments):
            k = (j + 1) % segments
            quad = [lo[j], lo[k], hi[k], hi[j]]
            unique = [v for n, v in enumerate(quad) if v not in quad[:n]]
            halves = paint(i, j) if paint else (colour, colour)
            if halves[0] != halves[1] and len(unique) == 4:
                _face(quad[:3], halves[0], smooth)
                _face([quad[0], quad[2], quad[3]], halves[1], smooth)
            elif len(unique) >= 3:
                _face(unique, halves[0], smooth)
    if cap and radii[-1] > 1e-6:
        _face(rings[-1], colour)


# A blade through points, half-width widths[i] at each, its edges `fold` x half-width below a midrib `rib` thick.
def blade(points, widths, colour, fold=0.3, rib=0.08, smooth=True):
    pts, frames = _frames(points)
    rows = []
    for p, w, (_, side, up) in zip(pts, widths, frames):
        if w <= 1e-6:
            rows.append([_vert(p)] * 3)
        else:
            rows.append([_vert(p - side * w - up * w * fold), _vert(p + up * rib), _vert(p + side * w - up * w * fold)])
    for lo, hi in itertools.pairwise(rows):
        for j in range(3):
            k = (j + 1) % 3
            quad = [lo[j], hi[j], hi[k], lo[k]]
            unique = [v for n, v in enumerate(quad) if v not in quad[:n]]
            if len(unique) >= 3:
                _face(unique, colour, smooth)
    for row, flip in ((rows[0], False), (rows[-1], True)):
        if len(set(row)) == 3:
            _face(row[::-1] if flip else row, colour)


# A stiff fan leaf from hub along `toward`, `radius` long, opening `spread` degrees: its ribs rise `fold` x their length toward the midrib, run straight to `bend` of it, then droop `droop` degrees to a rim that dips `scallop` between ribs.
def fan(hub, toward, radius, spread, colour, rays=5, fold=0.12, bend=0.45, droop=35.0, scallop=0.05, steps=2):
    hub, d = Vector(hub), Vector(toward).normalized()
    side = Vector((0.0, 0.0, 1.0)).cross(d)
    side = side.normalized() if side.length > 1e-6 else Vector((1.0, 0.0, 0.0))
    up = d.cross(side)
    ribs = []
    for i in range(rays):
        u = 2 * i / (rays - 1) - 1
        a = math.radians(spread * u / 2)
        ray = d * math.cos(a) + side * math.sin(a)
        reach = radius * (1 - 0.06 * u * u) * (1 - scallop * (i % 2))
        lift = fold * (1 - u * u)
        p = hub + ray * (bend * reach)
        rib = [(p + up * (bend * reach * lift), up)]
        for k in range(1, steps + 1):
            t = math.radians(droop) * (k - 0.5) / steps
            p = p + (ray * math.cos(t) - up * math.sin(t)) * ((1 - bend) * reach / steps)
            t = math.radians(droop) * k / steps
            n = up * math.cos(t) + ray * math.sin(t)
            rib.append((p + n * ((bend + (1 - bend) * k / steps) * reach * lift), n))
        ribs.append(rib)
    verts = _Verts()
    for sign in (1, -1):

        def at(p, n):
            return p + n * (0.03 * sign)

        h = at(hub, up)
        for left, right in itertools.pairwise(ribs):
            _facing([h, at(*left[0]), at(*right[0])], up * sign, colour, verts, True)
            for k in range(steps):
                quad = [at(*left[k]), at(*left[k + 1]), at(*right[k + 1]), at(*right[k])]
                _facing(quad, left[k + 1][1] * sign, colour, verts, True)


# A hanging clump from its round top at (x, y, z), `length` long, widest (radius r) `waist` of the way down and pointed below; it swings by lean (dx, dy).
def drop(x, y, z, r, length, colour, turn=0.0, lean=(0.0, 0.0), waist=0.42, segments=8, rings=5):
    verts = _Verts()

    def axis(f):
        return Vector((x + lean[0] * f, y + lean[1] * f, z - f * length))

    def width(f):
        if f <= waist:
            return r * math.sin(math.pi / 2 * f / waist) ** 0.6
        return r * math.cos(math.pi / 2 * (f - waist) / (1 - waist)) ** 0.9

    def circle(f):
        c, w = axis(f), width(f)
        angles = [math.radians(turn) + 2 * math.pi * j / segments for j in range(segments)]
        return [c + Vector((w * math.sin(a), w * math.cos(a), 0.0)) for a in angles]

    rows = [[axis(0.0)] * segments] + [circle((k + 0.5) / rings) for k in range(rings)] + [[axis(1.0)] * segments]
    for lo, hi in itertools.pairwise(rows):
        for j in range(segments):
            k = (j + 1) % segments
            quad = [lo[j], lo[k], hi[k], hi[j]]
            face = [p for n, p in enumerate(quad) if p not in quad[:n]]
            centre = sum(face, Vector()) / len(face)
            _facing(face, centre - axis((z - centre.z) / length), colour, verts, True)


# A bell of `count` pointed fronds hanging from radius r0 at z1 to tips at radius r1 and z0, cut `notch` of the way up between tips, each creased `crease` outward along its midrib.
def skirt(x, y, z0, z1, r0, r1, count, colour, notch=0.4, turn=0.0, crease=0.0):
    verts = _Verts()

    def at(radius, z, angle):
        return (x + radius * math.sin(angle), y + radius * math.cos(angle), z)

    zn, rn = z0 + notch * (z1 - z0), r1 + notch * (r0 - r1)
    angles = [math.radians(turn) + 2 * math.pi * i / count for i in range(count + 1)]
    for a, b in itertools.pairwise(angles):
        m = (a + b) / 2
        out = (math.sin(m), math.cos(m), 0.0)
        frond = [at(r0, z1, a), at(rn, zn, a), at(r1, z0, m), at(rn, zn, b), at(r0, z1, b)]
        ridge = at(rn + crease, zn, m)
        for p, q in itertools.pairwise(frond + frond[:1]):
            _facing([ridge, p, q], out, colour, verts)
    _facing([at(r0, z1, a) for a in angles[:-1]], (0.0, 0.0, 1.0), colour, verts)


def ring(r_in, r_out, z0, z1, colour, x=0.0, y=0.0, segments=48, smooth=True):
    lathe([(r_in, z0), (r_out, z0), (r_out, z1), (r_in, z1)], colour, x, y, segments, smooth, closed=True)


def _vault(curve, colour, x, y, segments, steps, oculus, depth, void):
    profile = [curve(i / steps) for i in range(steps + 1)]
    if oculus:
        zo = profile[-1][1]
        profile[-1] = (oculus, zo, void)
        profile += [(oculus, zo - depth, void), (0.0, zo - depth, void)]
    else:
        profile[-1] = (0.0, profile[-1][1])
    lathe(profile, colour, x, y, segments)


# A quarter ellipse from radius r at height z, rising vertically, to z + rise; an oculus opens a well `depth` deep.
def dome(r, z, rise, colour, x=0.0, y=0.0, segments=48, steps=12, oculus=0.0, depth=1.5, void="void"):
    top = math.acos(oculus / r) if oculus else math.pi / 2

    def curve(f):
        return r * math.cos(top * f), z + rise * math.sin(top * f)

    _vault(curve, colour, x, y, segments, steps, oculus, depth, void)


# A spherical cap from radius r at height z to its crown at z + rise; an oculus opens a well `depth` deep.
def cap(r, z, rise, colour, x=0.0, y=0.0, segments=48, steps=10, oculus=0.0, depth=1.5, void="void"):
    radius = (r * r + rise * rise) / (2 * rise)
    centre = z + rise - radius
    start, end = math.asin(r / radius), math.asin(oculus / radius)
    if rise > r:
        start = math.pi - start

    def curve(f):
        t = start + (end - start) * f
        return radius * math.sin(t), centre + radius * math.cos(t)

    _vault(curve, colour, x, y, segments, steps, oculus, depth, void)


def offset(points, d):
    points = _ccw(points)
    out = []
    n = len(points)
    for i in range(n):
        p0, p1, p2 = (Vector(points[(i + k) % n]) for k in (-1, 0, 1))
        e0, e1 = (p1 - p0).normalized(), (p2 - p1).normalized()
        n0, n1 = Vector((e0.y, -e0.x)), Vector((e1.y, -e1.x))
        mid = (n0 + n1).normalized()
        out.append(tuple(p1 + mid * (d / max(0.2, mid.dot(n0)))))
    return out


# The stretches of u0..u1 left between gaps (u, u'), in any order, overlapping or reaching outside; only those longer than `least`.
def spans(u0, u1, gaps, least=0.05):
    out, at = [], u0
    for lo, hi in sorted(gaps):
        if hi <= at or lo >= u1:
            continue
        if lo > at:
            out.append((at, lo))
        at = max(at, hi)
    if at < u1:
        out.append((at, u1))
    return [(p, q) for p, q in out if q - p > least]


# The part of a plan polygon left of the line through a toward b, cut where it crosses; [] when fewer than three points are left.
def clip(points, a, b):
    def side(p):
        return (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])

    out = []
    for p, q in zip(points, points[1:] + points[:1]):
        sp, sq = side(p), side(q)
        if sp >= 0:
            out.append(p)
        if (sp >= 0) != (sq >= 0):
            t = sp / (sp - sq)
            out.append((p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])))
    return out if len(out) >= 3 else []


def _shifted(points, d):
    out = []
    for i, p in enumerate(points):
        ns = []
        for a, b in itertools.pairwise(points[max(0, i - 1) : i + 2]):
            e = (Vector(b) - Vector(a)).normalized()
            ns.append(Vector((-e.y, e.x)))
        mid = sum(ns, Vector((0.0, 0.0))).normalized()
        out.append(tuple(Vector(p) + mid * (d / mid.dot(ns[0]))))
    return out


# A solid band along an open line of plan points, v0 to v1 to its left, z0 to z1, its corners mitred; base and cap colour its bottom and top.
def strip(points, v0, v1, z0, z1, colour, base=None, cap=None):
    prism(_shifted(points, v1) + _shifted(points, v0)[::-1], z0, z1, colour, base=base, cap=cap)


# Terraces: steps of (height, inset), each level the outline drawn in by the insets so far.
def stepped(points, z0, steps, colour, top=None):
    z, inset = z0, 0.0
    for height, step_in in steps:
        inset += step_in
        prism(offset(points, -inset), z, z + height, colour, cap=top)
        z += height


# A path round an ellipse (semi-axes a east, b north) from parametric bearing start clockwise to end; it faces outward.
class Ellipse:
    def __init__(self, a, b, start=0.0, end=360.0, x=0.0, y=0.0, inward=False):
        self.a, self.b, self.x, self.y, self.inward = a, b, x, y, inward
        self.t0, self.t1 = math.radians(start), math.radians(end)
        self.closed = abs(abs(end - start) - 360.0) < 1e-9
        n = 2048
        self.table = [0.0]
        for i in range(n):
            self.table.append(self.table[-1] + (self._p(self._t(i + 1, n)) - self._p(self._t(i, n))).length)
        self.length = self.table[-1]

    def _t(self, i, n):
        return self.t0 + (self.t1 - self.t0) * i / n

    def _p(self, t):
        return Vector((self.x + self.a * math.sin(t), self.y + self.b * math.cos(t)))

    def _n(self, t):
        return Vector((math.sin(t) / self.a, math.cos(t) / self.b)).normalized()

    def at(self, u):
        n = len(self.table) - 1
        u = min(max(u, 0.0), self.length)
        lo, hi = 0, n
        while hi - lo > 1:
            mid = (lo + hi) // 2
            lo, hi = (mid, hi) if self.table[mid] <= u else (lo, mid)
        span = self.table[hi] - self.table[lo]
        t = self._t(lo + ((u - self.table[lo]) / span if span else 0.0), n)
        normal = self._n(t)
        return self._p(t), -normal if self.inward else normal

    def point(self, u, v=0.0):
        p, n = self.at(u)
        return tuple(p + n * v)


def Arc(r, start=0.0, end=360.0, x=0.0, y=0.0, inward=False):
    return Ellipse(r, r, start, end, x, y, inward)


def _signed(s, e):
    return math.copysign(abs(s) ** e, s)


# A path round the superellipse |x/a|^power + |y/b|^power = 1 (2: an ellipse, higher: squarer), as Ellipse.
class Superellipse(Ellipse):
    def __init__(self, a, b, power, start=0.0, end=360.0, x=0.0, y=0.0, inward=False):
        self.power = power
        super().__init__(a, b, start, end, x, y, inward)

    def _p(self, t):
        e = 2 / self.power
        return Vector((self.x + self.a * _signed(math.sin(t), e), self.y + self.b * _signed(math.cos(t), e)))

    def _n(self, t):
        p = self._p(t) - Vector((self.x, self.y))
        e = self.power - 1
        g = Vector((_signed(p.x / self.a, e) / self.a, _signed(p.y / self.b, e) / self.b))
        return g.normalized() if g.length > 1e-12 else Vector((math.sin(t), math.cos(t)))


# A straight path from a to b; it faces left, looking from a to b.
class Line:
    closed = False

    def __init__(self, a, b):
        self.a, self.b = Vector(a), Vector(b)
        self.length = (self.b - self.a).length
        d = (self.b - self.a).normalized()
        self.normal = Vector((-d.y, d.x))

    def at(self, u):
        return self.a + (self.b - self.a) * (u / self.length), self.normal

    def point(self, u, v=0.0):
        p, n = self.at(u)
        return tuple(p + n * v)


# A closed path round plan points from the first, walked clockwise so it faces out; at a corner it faces the mitre, so offsets meet.
class Loop:
    closed = True

    def __init__(self, points):
        points = list(points)
        if _area(points) > 0:
            points = points[:1] + points[1:][::-1]
        self.points = [Vector(p) for p in points]
        n = len(self.points)
        self.bends = [0.0]
        for i in range(n):
            self.bends.append(self.bends[-1] + (self.points[(i + 1) % n] - self.points[i]).length)
        self.length = self.bends[-1]

    def _side(self, i):
        n = len(self.points)
        d = (self.points[(i + 1) % n] - self.points[i % n]).normalized()
        return Vector((-d.y, d.x))

    def at(self, u):
        n = len(self.points)
        u = min(max(u, 0.0), self.length)
        i = min(bisect.bisect_right(self.bends, u) - 1, n - 1)
        corner = i if u - self.bends[i] < 1e-6 else i + 1 if self.bends[i + 1] - u < 1e-6 else None
        if corner is not None:
            n0, n1 = self._side(corner - 1), self._side(corner)
            mid = (n0 + n1).normalized()
            return self.points[corner % n].copy(), mid / max(0.2, mid.dot(n0))
        f = (u - self.bends[i]) / (self.bends[i + 1] - self.bends[i])
        return self.points[i].lerp(self.points[(i + 1) % n], f), self._side(i)

    def point(self, u, v=0.0):
        p, n = self.at(u)
        return tuple(p + n * v)


# A regular polygon path of `sides` corners on radius r round (x, y), its first corner at bearing `start`.
def Polygon(r, sides, start=0.0, x=0.0, y=0.0):
    bearings = [math.radians(start + 360.0 * k / sides) for k in range(sides)]
    return Loop([(x + r * math.sin(b), y + r * math.cos(b)) for b in bearings])


def _curved(path):
    return not isinstance(path, (Line, Loop))


def _samples(path, cuts, step):
    if isinstance(path, Loop):
        return sorted({*cuts, *path.bends})
    if _curved(path):
        dense = [
            path.length * i / max(1, math.ceil(path.length / step)) for i in range(math.ceil(path.length / step) + 1)
        ]
        cuts = sorted({round(u, 4) for u in list(cuts) + dense})
    return cuts


def _at3(path, u, v, z):
    p, n = path.at(u)
    return (p.x + n.x * v, p.y + n.y * v, z)


def _tangent(path, u):
    _, n = path.at(u)
    t = Vector((n.y, -n.x, 0.0))
    probe = Vector(path.point(min(path.length, u + 0.01))) - Vector(path.point(max(0.0, u - 0.01)))
    return t if t.xy.dot(probe) > 0 else -t


def _ends(path, us, v0, v1, z0, z1, colour, verts):
    if path.closed:
        return
    for u, sign in ((us[0], -1), (us[-1], 1)):
        quad = [_at3(path, u, v, z) for v, z in ((v0, z0), (v1, z0), (v1, z1), (v0, z1))]
        _facing(quad, _tangent(path, u) * sign, colour, verts)


def _strips(path, us, v0, v1, z0, z1, colour, verts, smooth, sides=("front", "back", "top", "bottom")):
    for u, w in itertools.pairwise(us):
        _, n = path.at((u + w) / 2)
        n3 = Vector((n.x, n.y, 0.0))
        if "front" in sides:
            _facing([_at3(path, s, v1, z) for s, z in ((u, z0), (w, z0), (w, z1), (u, z1))], n3, colour, verts, smooth)
        if "back" in sides:
            _facing([_at3(path, s, v0, z) for s, z in ((u, z0), (w, z0), (w, z1), (u, z1))], -n3, colour, verts, smooth)
        if "top" in sides:
            _facing([_at3(path, s, v, z1) for s, v in ((u, v0), (w, v0), (w, v1), (u, v1))], (0, 0, 1), colour, verts)
        if "bottom" in sides:
            _facing([_at3(path, s, v, z0) for s, v in ((u, v0), (w, v0), (w, v1), (u, v1))], (0, 0, -1), colour, verts)


# A solid band along a path from z0 to z1: its face at v = offset, its back `thickness` behind.
def wall(path, z0, z1, thickness, colour, offset=0.0, step=3.0):
    us = _samples(path, [0.0, path.length], step)
    verts = _Verts()
    _strips(path, us, offset - thickness, offset, z0, z1, colour, verts, _curved(path))
    _ends(path, us, offset - thickness, offset, z0, z1, colour, verts)


# Plan points along a path, v out from it: at its corners, and every `step` metres along a curve.
def trace(path, v=0.0, step=3.0):
    us = _samples(path, [0.0, path.length], step)
    return [path.point(u, v) for u in (us[:-1] if path.closed else us)]


# A section of (v, z[, colour]) points, v out from the path, swept along it, walked up the outside (solid on the left); colour i paints the band from point i, closed joins the last point to the first, cap fills the last point's ring facing up.
def sweep(path, section, colour, closed=False, cap=None, step=3.0, smooth=True):
    pts = [(p[0], p[1], p[2] if len(p) > 2 else colour) for p in section]
    us = _samples(path, [0.0, path.length], step)
    rows = [[_at3(path, u, v, z) for u in us] for v, z, _ in pts]
    if path.closed:
        for row in rows:
            row[-1] = row[0]
    verts = _Verts()
    for i in range(len(pts) if closed else len(pts) - 1):
        (v0, z0, c), (v1, z1, _) = pts[i], pts[(i + 1) % len(pts)]
        lo, hi = rows[i], rows[(i + 1) % len(pts)]
        for j in range(len(us) - 1):
            _, n = path.at((us[j] + us[j + 1]) / 2)
            toward = (n.x * (z1 - z0), n.y * (z1 - z0), -(v1 - v0))
            _facing([lo[j], lo[j + 1], hi[j + 1], hi[j]], toward, c, verts, smooth)
    if cap:
        _facing(rows[-1][:-1] if path.closed else rows[-1], (0, 0, 1), cap, verts)


# Faces between plan rings (z, points[, colour]) walked up the outside (solid on the left); ring i's colour paints the band above it, edges[j] (unless None) side j; cap fills the last ring; base closes the first with a fan from its middle, so a boolean can cut it.
def loft(rings, colour, edges=None, cap=None, smooth=True, base=None):
    rings = [(r[0], [tuple(p) for p in r[1]], r[2] if len(r) > 2 else colour) for r in rings]
    n = len(rings[0][1])
    if base:
        z, points, _ = rings[0]
        middle = (sum(x for x, _ in points) / n, sum(y for _, y in points) / n)
        rings = [(z, [middle] * n, base)] + rings
    if _area(next(p for _, p, _ in rings if abs(_area(p)) > 1e-9)) < 0:
        rings = [(z, p[::-1], c) for z, p, c in rings]
        edges = edges and [edges[(-j - 2) % n] for j in range(n)]
    verts = _Verts()
    grid = [[verts((x, y, z)) for x, y in points] for z, points, _ in rings]
    for (lo, hi), (_, _, c) in zip(itertools.pairwise(grid), rings):
        for j in range(n):
            k = (j + 1) % n
            quad = [lo[j], lo[k], hi[k], hi[j]]
            unique = [v for m, v in enumerate(quad) if v not in quad[:m]]
            if len(unique) >= 3:
                _face(unique, edges[j] if edges and edges[j] else c, smooth)
    if cap:
        _face(grid[-1], cap)


# A band z0..z1 of `count` bays, each opening `width` wide from sill to head (arch crown), `depth` deep in shade, `back` behind; arch rounds the head, pointed (its rise over the half-width, above 1) points it.
def openings(path, count, z0, z1, width, sill, head, colour, shade, depth=1.0, back=1.0, arch=False, segments=6, pointed=0.0):
    verts = _Verts()
    bay = path.length / count
    v0, smooth = -(depth + back), _curved(path)
    all_us = [0.0]
    for k in range(count):
        u0, u1 = k * bay, (k + 1) * bay
        uc = (u0 + u1) / 2
        ua, ub = uc - width / 2, uc + width / 2
        if pointed:
            spring = head - pointed * width / 2
            outline = opening(width, sill, spring, head, uc, max(1, segments // 2))[:1:-1]
        elif arch:
            spring = head - width / 2
            outline = [
                (
                    uc - width / 2 * math.cos(math.pi * i / segments),
                    spring + width / 2 * math.sin(math.pi * i / segments),
                )
                for i in range(segments + 1)
            ]
        else:
            spring = head
            outline = [(ua, head), (ub, head)]
        us = [u0, ua, ub, u1]
        all_us += us[1:]
        _, n = path.at(uc)
        n3 = Vector((n.x, n.y, 0.0))
        t3 = _tangent(path, uc)

        def lift(points, v):
            return [_at3(path, u, v, z) for u, z in points]

        _facing(lift([(u0, z0), (ua, z0), (ua, z1), (u0, z1)], 0.0), n3, colour, verts, smooth)
        _facing(lift([(ub, z0), (u1, z0), (u1, z1), (ub, z1)], 0.0), n3, colour, verts, smooth)
        if spring < z1 - 1e-3:
            _facing(
                lift([(ua, z1), (ua, spring)] + outline[1:-1] + [(ub, spring), (ub, z1)], 0.0),
                n3,
                colour,
                verts,
                smooth,
            )
        if sill > z0:
            _facing(lift([(ua, z0), (ub, z0), (ub, sill), (ua, sill)], 0.0), n3, colour, verts, smooth)
        hole = [(ua, sill), (ua, spring)] + outline[1:-1] + [(ub, spring), (ub, sill)]
        centre = Vector(((ua + ub) / 2, (sill + spring) / 2))
        for (pu, pz), (qu, qz) in zip(hole, hole[1:] + hole[:1]):
            if sill <= z0 and pz == qz == sill:
                continue
            inward = centre - Vector(((pu + qu) / 2, (pz + qz) / 2))
            toward = t3 * inward.x + Vector((0, 0, inward.y))
            _facing(lift([(pu, pz), (qu, qz)], 0.0) + lift([(qu, qz), (pu, pz)], -depth), toward, shade, verts)
        _facing(lift(hole, -depth), n3, shade, verts)
        _strips(path, us, v0, 0.0, z0, z1, colour, verts, smooth, ("back", "top"))
        _strips(path, [u0, ua], v0, 0.0, z0, z1, colour, verts, smooth, ("bottom",))
        _strips(path, [ub, u1], v0, 0.0, z0, z1, colour, verts, smooth, ("bottom",))
        under = -depth if sill <= z0 else 0.0
        if under > v0:
            _strips(path, [ua, ub], v0, under, z0, z1, colour, verts, smooth, ("bottom",))
    _ends(path, all_us, v0, 0.0, z0, z1, colour, verts)


# A column `height` tall overall at (x, y) from z0, of radius r: a square plinth, a tapering shaft, a flared capital.
def column(x, y, z0, height, r, colour, segments=10, base=True, capital=True, square=False):
    zb = z0 + (0.9 * r if base else 0.0)
    zc = z0 + height - (2.3 * r if capital else 0.0)
    if base:
        box(x - 1.25 * r, y - 1.25 * r, z0, x + 1.25 * r, y + 1.25 * r, zb, colour)
    if square:
        box(x - r, y - r, zb, x + r, y + r, zc, colour)
    else:
        cylinder(r, zb, zc, colour, x, y, segments, top=0.87 * r)
    if capital:
        za = z0 + height - 0.5 * r
        if square:
            box(x - 1.1 * r, y - 1.1 * r, zc, x + 1.1 * r, y + 1.1 * r, za, colour)
        else:
            cylinder(0.87 * r, zc, za, colour, x, y, segments, top=1.3 * r)
        box(x - 1.4 * r, y - 1.4 * r, za, x + 1.4 * r, y + 1.4 * r, z0 + height, colour)


FIGURE = [(0.55, 0.0), (0.5, 0.25), (0.42, 0.5), (0.5, 1.6), (0.55, 2.5), (0.4, 2.85), (0.18, 2.95), (0.26, 3.15), (0.2, 3.45), (0.0, 3.6)]


# A standing figure `height` tall on (x, y, z): `profile` (r, z) scaled to that height, `width` x as wide, `squash` x as deep.
def statue(x, y, z, height, colour, squash=1.0, width=1.0, segments=8, profile=FIGURE):
    s = height / profile[-1][1]
    lathe([(width * r * s, z + h * s) for r, h in profile], colour, x, y, segments, squash=squash)


# Columns along a path, the first and last at its ends (evenly round a closed path), standing `offset` in front of it.
def colonnade(path, count, z0, height, r, colour, offset=0.0, **column_args):
    span = path.length / (count if path.closed else max(1, count - 1))
    for i in range(count):
        x, y = path.point(i * span, offset)
        _, n = path.at(i * span)
        with frame(x, y, turn=math.degrees(math.atan2(n.x, n.y))):
            column(0.0, 0.0, z0, height, r, colour, **column_args)


# Merlons along a path, one centred in each of max(1, round(length / pitch)) equal bays: `width` wide, `height` tall from z, faces at v = offset and `depth` behind; notch cuts a V that deep into each top (a swallowtail).
def merlons(path, pitch, z, height, width, depth, colour, offset=0.0, notch=0.0):
    count = max(1, round(path.length / pitch))
    w = width / 2
    top = [(w, z + height), (0.0, z + height - notch), (-w, z + height)] if notch else [(w, z + height), (-w, z + height)]
    outline = [(-w, z), (w, z)] + top
    for k in range(count):
        u = (k + 0.5) * path.length / count
        x, y = path.point(u, offset)
        _, n = path.at(u)
        with frame(x, y, turn=math.degrees(math.atan2(n.x, n.y))):
            prism(outline, -depth, 0.0, colour, axis="y")


# A gabled block x0..x1, its ridge along y0..y1, eaves at z; roof colours the slopes, front the end at y1.
def gable(x0, x1, y0, y1, z, rise, colour, roof, front=None):
    xm = (x0 + x1) / 2
    prism([(x0, z), (x1, z), (xm, z + rise)], y0, y1, colour, axis="y", cap=front, edges=[colour, roof, roof])


# A lean-to over x0..x1, y0..y1 from eaves at z, rising `rise` to the side opposite `toward` ("+x", "-x", "+y", "-y", the way its slope faces); roof colours the slope.
def lean_to(x0, x1, y0, y1, z, rise, colour, roof, toward):
    if toward in ("+x", "-x"):
        hi, lo = (x0, x1) if toward == "+x" else (x1, x0)
        prism([(hi, z), (lo, z), (hi, z + rise)], y0, y1, colour, axis="y", edges=[colour, roof, colour])
    else:
        hi, lo = (y0, y1) if toward == "+y" else (y1, y0)
        prism([(hi, z), (lo, z), (hi, z + rise)], x0, x1, colour, axis="x", edges=[colour, roof, colour])


# A hipped roof over x0..x1, y0..y1 from eaves at z, its ridge `rise` up along the longer side; a pyramid when the plan is square.
def hip(x0, x1, y0, y1, z, rise, roof):
    along = x1 - x0 >= y1 - y0
    h = min(x1 - x0, y1 - y0) / 2
    if along:
        ym = (y0 + y1) / 2
        r0, r1 = (x0 + h, ym, z + rise), (x1 - h, ym, z + rise)
    else:
        xm = (x0 + x1) / 2
        r0, r1 = (xm, y0 + h, z + rise), (xm, y1 - h, z + rise)
    if abs((x1 - x0) - (y1 - y0)) < 1e-3:
        r1 = r0
    a, b, c, d = (x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)
    verts = _Verts()
    if along:
        faces = [([a, b, r1, r0], (0, -1, 1)), ([c, d, r0, r1], (0, 1, 1)), ([d, a, r0], (-1, 0, 1)), ([b, c, r1], (1, 0, 1))]
    else:
        faces = [([b, c, r1, r0], (1, 0, 1)), ([d, a, r0, r1], (-1, 0, 1)), ([a, b, r0], (0, -1, 1)), ([c, d, r1], (0, 1, 1))]
    for points, toward in faces:
        unique = [p for n, p in enumerate(points) if p not in points[:n]]
        _facing(unique, toward, roof, verts)
    _facing([a, d, c, b], (0, 0, -1), roof, verts)


# A pediment at y1: a gable whose tympanum sits `depth` back in shade, framed by cornices `frame` deep.
def pediment(x0, x1, y0, y1, z, rise, colour, roof, shade, depth=0.8, frame=1.0):
    xm = (x0 + x1) / 2
    gable(x0, x1, y0, y1 - depth, z, rise, colour, roof, front=shade)
    slope = math.atan2(rise, (x1 - x0) / 2)
    inner_x0, inner_x1 = (
        x0 + frame / math.sin(slope) + frame / math.tan(slope),
        x1 - frame / math.sin(slope) - frame / math.tan(slope),
    )
    inner_top = z + rise - frame / math.cos(slope)
    zi = z + frame
    pieces = [
        ([(x0, z), (x1, z), (inner_x1, zi), (inner_x0, zi)], [colour, colour, colour, colour]),
        ([(x0, z), (inner_x0, zi), (xm, inner_top), (xm, z + rise)], [colour, colour, colour, roof]),
        ([(x1, z), (xm, z + rise), (xm, inner_top), (inner_x1, zi)], [roof, colour, colour, colour]),
    ]
    for points, edges in pieces:
        prism(points, y1 - depth, y1, colour, axis="y", edges=edges)


# Ribs laid on a revolved profile of (r, z) points: `count` ribs `width` wide standing `height` proud of it.
def ribs(profile, count, width, height, colour, x=0.0, y=0.0, start=0.0):
    for k in range(count):
        t = math.radians(start) + 2 * math.pi * k / count
        radial, side = Vector((math.cos(t), math.sin(t), 0.0)), Vector((-math.sin(t), math.cos(t), 0.0))
        rows, outs, along = [], [], []
        for i, (r, z) in enumerate(profile):
            a, b = profile[max(0, i - 1)], profile[min(len(profile) - 1, i + 1)]
            tangent = Vector((b[0] - a[0], b[1] - a[1])).normalized()
            n = Vector((tangent.y, -tangent.x))
            centre = Vector((x, y, z)) + radial * r
            out = radial * n.x + Vector((0, 0, n.y))
            rows.append(
                [
                    centre + out * h + side * s
                    for h, s in ((-0.2, -width / 2), (height, -width / 2), (height, width / 2), (-0.2, width / 2))
                ]
            )
            outs.append(out)
            along.append(radial * tangent.x + Vector((0, 0, tangent.y)))
        for i, (lo, hi) in enumerate(itertools.pairwise(rows)):
            for j, toward in ((0, -side), (1, outs[i]), (2, side)):
                _facing([lo[j], lo[j + 1], hi[j + 1], hi[j]], toward, colour)
        _facing(rows[0], -along[0], colour)
        _facing(rows[-1], along[-1], colour)


# Inside, x runs along a wall face from a to b, y out of it (the outside is left of a to b), z up; yields the face's length.
@contextmanager
def side(a, b):
    dx, dy = b[0] - a[0], b[1] - a[1]
    with frame(a[0], a[1], turn=math.degrees(math.atan2(dx, dy)) - 90.0):
        yield math.hypot(dx, dy)


# An opening's outline in (u, z), `width` wide round u from its sill: flat-headed at spring when crown <= spring, round when crown = spring + width / 2, pointed when higher.
def opening(width, sill, spring, crown, u=0.0, steps=4):
    b, h = width / 2, crown - spring
    if h <= 1e-3:
        return [(u - b, sill), (u + b, sill), (u + b, spring), (u - b, spring)]
    c = (b * b - h * h) / (2 * b)
    r, top = b - c, math.atan2(h, -c)
    right = [(c + r * math.cos(top * i / steps), spring + r * math.sin(top * i / steps)) for i in range(steps)]
    arc = right + [(0.0, crown)] + [(-p, q) for p, q in reversed(right)]
    return [(u - b, sill), (u + b, sill)] + [(u + p, q) for p, q in arc]


# For carve's cuts, inside a side frame: an outline (u, z) pushed `depth` into the wall face, its reveals `reveal` and its back `back`.
def hole(outline, depth, reveal, back, proud=0.8):
    prism(outline, -depth, proud, reveal, axis="y", base=back)


# Inside a side frame: a flat band `band` wide round an outline (u, z) on the wall, from y = back out to `proud`; a ring round a round outline; corners repeated next to each other count once (an arch on its springing line).
def surround(outline, band, proud, colour, back=-0.05):
    inner = _ccw([p for i, p in enumerate(outline) if math.dist(p, outline[i - 1]) > 1e-6])
    outer = offset(inner, band)
    verts = _Verts()
    for i in range(len(inner)):
        j = (i + 1) % len(inner)
        quad = [inner[i], outer[i], outer[j], inner[j]]
        _facing([(p, proud, q) for p, q in quad], (0, 1, 0), colour, verts)
        _facing([(p, back, q) for p, q in quad], (0, -1, 0), colour, verts)
        for (a, b), (c, d) in (((outer[i], outer[j]), (inner[i], inner[j])), ((inner[i], inner[j]), (outer[i], outer[j]))):
            away = ((a[0] + b[0] - c[0] - d[0]) / 2, 0.0, (a[1] + b[1] - c[1] - d[1]) / 2)
            rim = [(a[0], back, a[1]), (b[0], back, b[1]), (b[0], proud, b[1]), (a[0], proud, a[1])]
            _facing(rim, away, colour, verts, smooth=True)


# Inside a side frame: a block u0..u1, z0..z1 standing `out` proud of the wall face, without the back it would hide; bottom closes its underside.
def relief(u0, u1, z0, z1, out, colour, bottom=False):
    face([(u0, out, z0), (u1, out, z0), (u1, out, z1), (u0, out, z1)], (0, 1, 0), colour)
    face([(u0, -0.05, z1), (u1, -0.05, z1), (u1, out, z1), (u0, out, z1)], (0, 0, 1), colour)
    face([(u0, -0.05, z0), (u0, out, z0), (u0, out, z1), (u0, -0.05, z1)], (-1, 0, 0), colour)
    face([(u1, -0.05, z0), (u1, out, z0), (u1, out, z1), (u1, -0.05, z1)], (1, 0, 0), colour)
    if bottom:
        face([(u0, -0.05, z0), (u1, -0.05, z0), (u1, out, z0), (u0, out, z0)], (0, 0, -1), colour)


# Points (a, z) of the circular arc from (a0, z) to (a1, z) rising `rise` at its middle: a segmental arch (rise at most half the span).
def segmental(a0, a1, z, rise, steps=12):
    half = (a1 - a0) / 2
    radius = (half * half + rise * rise) / (2 * rise)
    middle, low = (a0 + a1) / 2, z + rise - radius
    spread = math.asin(half / radius)
    return [
        (middle + radius * math.sin(spread * (2 * i / steps - 1)), low + radius * math.cos(spread * (2 * i / steps - 1)))
        for i in range(steps + 1)
    ]


def _half_ellipse(mid, half, z, rise, steps):
    return [(mid + half * math.cos(math.pi * i / steps), z + rise * math.sin(math.pi * i / steps)) for i in range(steps + 1)]


# A barrel over x0..x1, y0..y1 from z, its axis along "x" or "y": a half ellipse across, `rise` high (half the span: round); end colours its two end faces.
def vault(x0, x1, y0, y1, z, rise, colour, along="y", end=None, steps=12):
    a0, a1, e0, e1 = (y0, y1, x0, x1) if along == "x" else (x0, x1, y0, y1)
    arc = _half_ellipse((a0 + a1) / 2, (a1 - a0) / 2, z, rise, steps)
    prism(arc, e0, e1, colour, axis=along, cap=end, base=end, smooth=True)


# A half dome closing a vault along "y" (or "x") at `at`: the vault's half ellipse a0..a1 across and `rise` high from z, reaching `depth` beyond (negative: back).
def hood(a0, a1, at, z, rise, depth, colour, along="y", steps=12, rings=6):
    mid, half = (a0 + a1) / 2, (a1 - a0) / 2

    def put(c, a, h):
        return Vector((c, a, h) if along == "y" else (a, c, h))

    def point(u, phi):
        return put(mid + half * math.cos(phi) * math.cos(u), at + depth * math.sin(u), z + rise * math.sin(phi) * math.cos(u))

    us = [math.pi / 2 * i / rings for i in range(rings + 1)]
    phis = [math.pi * j / steps for j in range(steps + 1)]
    centre = put(mid, at, z)
    verts = _Verts()
    for u0, u1 in itertools.pairwise(us):
        for p0, p1 in itertools.pairwise(phis):
            quad = [point(u0, p0), point(u0, p1), point(u1, p1), point(u1, p0)]
            unique = [q for n, q in enumerate(quad) if all((q - r).length > 1e-6 for r in quad[:n])]
            _facing(unique, sum(unique, Vector()) / len(unique) - centre, colour, verts, smooth=True)
    _facing([point(u, 0.0) for u in us] + [point(u, math.pi) for u in us[::-1][1:]], (0, 0, -1), colour, verts)
    _facing([point(0.0, p) for p in phis], put(0.0, -depth, 0.0), colour, verts)


# A straight round bar from p to q, radius r, of `sides` faces; capped at both ends unless capped=False (ends buried in what it joins).
def bar(p, q, r, colour, sides=4, capped=True):
    p, q = Vector(p), Vector(q)
    d = (q - p).normalized()
    across = Vector((0.0, 0.0, 1.0)).cross(d)
    across = across.normalized() if across.length > 1e-6 else Vector((1.0, 0.0, 0.0))
    up = d.cross(across).normalized()
    angles = [2 * math.pi * (i + 0.5) / sides for i in range(sides)]
    ends = [[c + (across * math.cos(a) + up * math.sin(a)) * r for a in angles] for c in (p, q)]
    verts = _Verts()
    for i in range(sides):
        j = (i + 1) % sides
        quad = [ends[0][i], ends[0][j], ends[1][j], ends[1][i]]
        _facing(quad, sum(quad, Vector()) / 4 - (p + q) / 2, colour, verts, smooth=True)
    if capped:
        _facing(ends[0], -d, colour, verts)
        _facing(ends[1], d, colour, verts)


# A Warren truss in plan from a to b: chords `chord` deep, the bottom from z0 and the top up to z1, climbing rise0 and rise1 by b; diagonals `brace` wide about `panel` apart in each web (x0, x1) across its width.
def truss(a, b, z0, z1, width, chord, colour, panel=9.0, brace=1.0, webs=None, rise0=0.0, rise1=0.0):
    length = math.dist(a, b)
    w = width / 2

    def low(y):
        return z0 + rise0 * y / length

    def high(y):
        return z1 + rise1 * y / length

    with frame(a[0], a[1], turn=math.degrees(math.atan2(b[0] - a[0], b[1] - a[1]))):
        prism([(0.0, z0), (length, low(length)), (length, low(length) + chord), (0.0, z0 + chord)], -w, w, colour, axis="x")
        prism([(0.0, z1 - chord), (length, high(length) - chord), (length, high(length)), (0.0, z1)], -w, w, colour, axis="x")
        n = max(1, round(length / panel))
        for i in range(n):
            y0, y1 = i * length / n, (i + 1) * length / n
            if i % 2:
                y0, y1 = y1, y0
            zb, zt = low(y0) + chord / 2, high(y1) - chord / 2
            diagonal = [(y0 - brace / 2, zb), (y0 + brace / 2, zb), (y1 + brace / 2, zt), (y1 - brace / 2, zt)]
            for xa, xb in webs or [(-w, w)]:
                prism(diagonal, xa, xb, colour, axis="x")


# A pointed pyramid of `sides` faces on (x, y): base radius r at z0, its point at z1; no base face.
def needle(x, y, z0, z1, r, colour, sides=8):
    ring = [(x + r * math.cos(2 * math.pi * (k + 0.5) / sides), y + r * math.sin(2 * math.pi * (k + 0.5) / sides), z0) for k in range(sides)]
    for a, b in zip(ring, ring[1:] + ring[:1]):
        _facing([a, b, (x, y, z1)], ((a[0] + b[0]) / 2 - x, (a[1] + b[1]) / 2 - y, 0.3), colour)


_FINIAL = [(0.42, 0.0), (0.46, 1.4), (0.55, 2.3), (0.22, 2.6), (0.28, 2.9), (0.0, 3.3)]


# A pinnacle on (x, y) from z0: a square shaft `width` wide to z1, four corner spikes unless spikes=False, a needle to tip, topped by a figure `figure` tall.
def pinnacle(x, y, z0, z1, tip, width, colour, spikes=True, figure=0.0):
    h = width / 2
    box(x - h, y - h, z0, x + h, y + h, z1, colour)
    top = tip - 0.9 * figure
    if spikes:
        for dx in (-1, 1):
            for dy in (-1, 1):
                needle(x + dx * 0.8 * h, y + dy * 0.8 * h, z1, z1 + 0.3 * (top - z1), 0.2 * 1.41 * h, colour, sides=4)
    needle(x, y, z1, top, 0.5 * h, colour)
    if figure:
        statue(x, y, top - 0.1 * figure, figure, colour, segments=6, profile=_FINIAL)


_ALEM = [(0.16, 0.0), (0.16, 0.16), (0.42, 0.24), (0.45, 0.33), (0.2, 0.42), (0.16, 0.5), (0.34, 0.58), (0.35, 0.66), (0.14, 0.74), (0.08, 0.86), (0.0, 1.0)]
_CONE = [(2.15, 0.0), (1.62, 3.1), (1.07, 6.2), (0.52, 9.0), (0.0, 10.8)]


def _faced(apothem, sides, x, y):
    half = 180.0 / sides
    return Polygon(apothem / math.cos(math.radians(half)), sides, start=half, x=x, y=y)


# An alem (a finial of stacked bulbs) `height` tall standing on (x, y, z).
def alem(x, y, z, height, colour="gilt"):
    s = height / 3.0
    lathe([(r * s, z + f * height) for r, f in _ALEM], colour, x, y, segments=10)


# A dome of radius r on a drum of `sides` flat faces from z: the drum `drum` tall (windows (width, sill, head) or blind), a cornice, the dome `rise` high in cap, an alem `finial` tall.
def domed(x, y, z, r, rise, drum, colour, cap, windows=None, finial=0.0, segments=32, sides=8):
    top = z + drum
    if windows:
        width, sill, head = windows
        openings(_faced(r, sides, x, y), sides, z, top, width, sill, head, colour, "void", depth=0.4, back=0.5, arch=True)
    elif drum > 0:
        prism(trace(_faced(r, sides, x, y)), z, top, colour)
    prism(trace(_faced(r + 0.3, sides, x, y)), top, top + 0.35, colour)
    dome(0.98 * r, top + 0.35, rise, cap, x, y, segments=segments, steps=8)
    if finial:
        alem(x, y, top + 0.3 + rise, finial)


# A minaret on (x, y): a foot of `foot_sides` faces (half-width, top) under a cornice, a shaft of `sides` faces tapering (radius at its foot, at its top) to 0.5 below the cone, a balcony on a flared corbel at each of balconies (height, or (height, radius); the foot's half-width by default), a cone (base, tip) in cap and an alem `finial` tall.
def minaret(x, y, colour, cap, foot, shaft, balconies, cone, finial=0.0, sides=16, foot_sides=8):
    half, top = foot
    r0, r1 = shaft
    base, tip = cone
    prism(trace(_faced(half, foot_sides, x, y)), 0.0, top, colour)
    prism(trace(_faced(half + 0.25, foot_sides, x, y)), top, top + 0.6, colour)
    z0, petek, face = top + 0.6, base - 0.5, 2 * math.pi / foot_sides
    angles = [2 * math.pi * k / sides for k in range(sides)]
    off = [(t - math.pi / 2) % face for t in angles]
    under = [half / math.cos(min(d, face - d)) for d in off]
    rings = [(z0, under), (z0 + 3.0, [r0] * sides)]
    loft([(z, [(x + r * math.cos(t), y + r * math.sin(t)) for r, t in zip(rs, angles)]) for z, rs in rings], colour, smooth=False)
    lathe([(r0, z0 + 3.0), (r1, petek)], colour, x, y, segments=sides)
    for b in balconies:
        zb, rb = b if isinstance(b, tuple | list) else (b, half)
        r = r0 - (r0 - r1) * (zb - z0) / (petek - z0)
        corbel = [(r - 0.05, zb - 2.5), (r + 0.15, zb - 1.9), (r + 0.5, zb - 1.3), (rb - 0.35, zb - 0.75), (rb, zb - 0.35), (rb, zb)]
        lathe(corbel, colour, x, y, segments=24)
        ring(rb - 0.35, rb, zb, zb + 1.2, colour, x, y, segments=24)
    lathe([(r1 - 0.05, petek - 0.6), (r1 + 0.45, petek), (r1 + 0.45, base), (0.0, base)], colour, x, y, segments=24)
    rc, h = r1 + 0.3, tip - base
    lathe([(r * rc / 2.15, base + z * h / 10.8) for r, z in _CONE], cap, x, y, segments=24)
    if finial:
        alem(x, y, tip - 0.3, finial)


# A half dome on the side of the square round (x, y) at bearing `turn`: its band z..spring on a half ellipse `span` across (half-width, and its distance from (x, y)) and `depth` out, windows (count, width, sill, head) or blind; a cornice; the shell in cap rising to crown.
def half_dome(x, y, turn, span, depth, z, spring, crown, colour, cap, windows=None):
    with frame(x, y, turn=turn):
        band = Ellipse(span, depth, start=-90.0, end=90.0, y=span)
        if windows:
            count, width, sill, head = windows
            openings(band, count, z, spring, width, sill, head, colour, "void", depth=0.6, back=0.8, arch=True)
        else:
            wall(band, z, spring, 1.4, colour)
        sweep(band, [(-1.4, spring - 0.1), (0.45, spring - 0.1), (0.45, spring + 0.4), (-1.4, spring + 0.4)], colour, closed=True)
        hood(-span, span, span, spring + 0.4, crown - spring - 0.4, depth, cap, steps=16, rings=8)


def _solid(name, build):
    global _bm
    saved, _bm = _bm, bmesh.new()
    try:
        build()
    finally:
        bm, _bm = _bm, saved
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    for colour in _slots:
        mesh.materials.append(material(colour))
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


# What body() builds less what cuts() builds, an exact boolean difference; cut faces take the cutter's colours.
def carve(body, cuts):
    obj, cutter = _solid(body.__name__, body), _solid(cuts.__name__, cuts)
    mod = obj.modifiers.new("carve", "BOOLEAN")
    mod.operation, mod.solver, mod.material_mode, mod.object = "DIFFERENCE", "EXACT", "TRANSFER", cutter
    mod.use_self = True
    mesh = bpy.data.meshes.new_from_object(obj.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    obj.modifiers.clear()
    obj.data = mesh
    bpy.data.objects.remove(cutter)


def placement(name):
    for entry in tomllib.loads(LOOK.read_text()).get("landmark", []):
        if entry["file"] == f"{name}.glb":
            return entry
    raise KeyError(f"no [[landmark]] with file {name}.glb in {LOOK}")


def at(name):
    return tuple(placement(name)["at"])


# Model-frame metres (x east, y north once turned) of a point given in degrees, for the model placed as `name`.
def local(name, lon, lat):
    entry = placement(name)
    lon0, lat0 = entry["at"]
    turn = math.radians(entry.get("turn", 0.0))
    e = math.radians(lon - lon0) * EARTH * math.cos(math.radians(lat0))
    n = math.radians(lat - lat0) * EARTH
    return (e * math.cos(turn) - n * math.sin(turn), e * math.sin(turn) + n * math.cos(turn))


def _object(name):
    mesh = bpy.data.meshes.new(name)
    _bm.to_mesh(mesh)
    for colour in _slots:
        mesh.materials.append(material(colour))
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def _join(name):
    obj = _object(name)
    depsgraph = bpy.context.evaluated_depsgraph_get()
    for other in [o for o in bpy.context.scene.objects if o.type == "MESH" and o is not obj]:
        mesh = bpy.data.meshes.new_from_object(other.evaluated_get(depsgraph))
        mesh.transform(other.matrix_world)
        bm = bmesh.new()
        bm.from_mesh(mesh)
        for f in bm.faces:
            source = mesh.materials[f.material_index] if f.material_index < len(mesh.materials) else None
            if source is None or source.name not in PALETTE:
                raise ValueError(f"object {other.name!r} has a face without a kit palette material")
            f.material_index = _slot(source.name)
        part = bpy.data.meshes.new("part")
        bm.to_mesh(part)
        bm.free()
        _merge(obj, part)
        bpy.data.objects.remove(other)
    return obj


def _merge(obj, part):
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bm.from_mesh(part)
    for colour in _slots[len(obj.data.materials) :]:
        obj.data.materials.append(material(colour))
    bm.to_mesh(obj.data)
    bm.free()


def _clean(obj):
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    ground = [f for f in bm.faces if f.normal.z < -0.999 and all(v.co.z < 0.01 for v in f.verts)]
    bmesh.ops.delete(bm, geom=ground, context="FACES_ONLY")
    seen = {}
    for f in bm.faces:
        key = frozenset(tuple(round(c, 3) for c in v.co) for v in f.verts)
        seen.setdefault(key, []).append(f)
    twins = [
        f for faces in seen.values() if len(faces) == 2 for f in faces if faces[0].normal.dot(faces[1].normal) < -0.99
    ]
    bmesh.ops.delete(bm, geom=twins, context="FACES_ONLY")
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
    bmesh.ops.triangulate(bm, faces=bm.faces, quad_method="BEAUTY", ngon_method="BEAUTY")
    bm.to_mesh(obj.data)
    bm.free()
    mesh = obj.data
    while mesh.uv_layers:
        mesh.uv_layers.remove(mesh.uv_layers[0])
    while mesh.color_attributes:
        mesh.color_attributes.remove(mesh.color_attributes[0])


def _rays():
    out = []
    for i in range(RAYS):
        r, t = (i + 0.5) / RAYS, i * math.pi * (3.0 - math.sqrt(5.0))
        out.append(Vector((math.sqrt(r) * math.cos(t), math.sqrt(r) * math.sin(t), math.sqrt(1.0 - r))))
    return out


def _shade(obj, cell):
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bm.normal_update()
    tree = BVHTree.FromBMesh(bm)
    rays = _rays()

    def shade(co, n):
        n = n.normalized() if n.length > 1e-6 else Vector((0.0, 0.0, 1.0))
        turn = n.to_track_quat("Z", "Y").to_matrix()
        origin = co + n * 0.05
        hidden = 0.0
        for ray in rays:
            d = turn @ ray
            hit, normal, _, distance = tree.ray_cast(origin, d, REACH)
            if hit is not None and normal.dot(d) < 0.0:
                hidden += 1.0 - distance / REACH
        near = GROUND * max(0.0, 1.0 - co.z / GROUND_M) * (1.0 - max(0.0, n.z))
        dark = 1.0 - (1.0 - min(1.0, 1.5 * hidden / RAYS)) * (1.0 - near)
        return 1.0 - SHADING * dark

    shades, spans = {}, {}

    def at(v):
        key = v.co.to_tuple(4)
        if key not in shades:
            shades[key] = shade(v.co, v.normal)
        return shades[key]

    def varies(e):
        a, b = e.verts
        key = frozenset((a.co.to_tuple(4), b.co.to_tuple(4)))
        if key not in spans:
            mid = shade((a.co + b.co) / 2, sum((f.normal for f in e.link_faces), Vector()))
            spans[key] = abs(mid - (at(a) + at(b)) / 2) > EVEN
        return spans[key]

    def coarse(f):
        return f.calc_area() > cell * cell / 4 and any(e.calc_length() > cell and varies(e) for e in f.edges)

    while cut := {max(f.edges, key=lambda e: e.calc_length()) for f in bm.faces if coarse(f)}:
        bmesh.ops.subdivide_edges(bm, edges=list(cut), cuts=1, use_grid_fill=True, use_single_edge=True)
        bmesh.ops.triangulate(
            bm, faces=[f for f in bm.faces if len(f.verts) > 3], quad_method="BEAUTY", ngon_method="BEAUTY"
        )
        bm.normal_update()
    limit = math.radians(SMOOTH_ANGLE)
    for e in bm.edges:
        if len(e.link_faces) == 2:
            e.smooth = e.calc_face_angle(0.0) <= limit
    values = [at(v) for v in bm.verts]
    bm.to_mesh(obj.data)
    bm.free()
    colour = obj.data.color_attributes.new("shade", "FLOAT_COLOR", "POINT")
    colour.data.foreach_set("color", [c for s in values for c in (_linear(s),) * 3 + (1.0,)])
    obj.data.color_attributes.active_color = colour
    return min(values), sum(values) / len(values)


def _glb(path):
    data = path.read_bytes()
    magic, version, length = struct.unpack_from("<III", data, 0)
    if magic != 0x46546C67 or version != 2 or length != len(data):
        raise RuntimeError(f"{path}: not a binary glTF 2 file")
    json_length, kind = struct.unpack_from("<II", data, 12)
    if kind != 0x4E4F534A:
        raise RuntimeError(f"{path}: the first chunk is not JSON")
    root = json.loads(data[20 : 20 + json_length])
    bin_at = 20 + json_length
    bin_length, kind = struct.unpack_from("<II", data, bin_at)
    if kind != 0x004E4942 or bin_at + 8 + bin_length != len(data):
        raise RuntimeError(f"{path}: a JSON chunk then a BIN chunk is required, nothing else")
    return root, len(data)


def _check(path):
    root, size = _glb(path)
    errors = []
    if root.get("asset", {}).get("version") != "2.0":
        errors.append("asset.version is not 2.0")
    if root.get("extensionsRequired"):
        errors.append(f"extensions required: {root['extensionsRequired']}")
    for key in ("textures", "images", "samplers", "animations", "skins", "cameras"):
        if root.get(key):
            errors.append(f"{key} present")
    if len(root.get("buffers", [])) != 1 or "uri" in root["buffers"][0]:
        errors.append("exactly one buffer without a uri is required")
    nodes, meshes = root.get("nodes", []), root.get("meshes", [])
    if len(nodes) != 1 or nodes[0].get("mesh") != 0 or nodes[0].get("children"):
        errors.append(f"exactly one node with mesh 0 and no children is required, found {nodes}")
    if len(meshes) != 1:
        errors.append(f"exactly one mesh is required, found {len(meshes)}")
    accessors, materials = root.get("accessors", []), root.get("materials", [])
    vertices = triangles = 0
    colours = set()
    for prim in meshes[0].get("primitives", []) if meshes else []:
        attributes = prim.get("attributes", {})
        if sorted(attributes) != ["COLOR_0", "NORMAL", "POSITION"]:
            errors.append(f"attributes {sorted(attributes)}, only POSITION, NORMAL and COLOR_0 wanted")
        if prim.get("mode", 4) != 4 or "indices" not in prim or prim.get("targets"):
            errors.append("a primitive is not indexed triangles")
        for key in ("POSITION", "NORMAL"):
            acc = accessors[attributes[key]] if key in attributes else {}
            if acc.get("componentType") != 5126 or acc.get("type") != "VEC3" or "sparse" in acc:
                errors.append(f"{key} is not a dense float32 VEC3")
        vertices += accessors[attributes["POSITION"]]["count"] if "POSITION" in attributes else 0
        triangles += accessors[prim["indices"]]["count"] // 3 if "indices" in prim else 0
        mat = materials[prim["material"]] if "material" in prim else {}
        pbr = mat.get("pbrMetallicRoughness", {})
        if any(k in mat for k in ("normalTexture", "occlusionTexture", "emissiveTexture")) or any(
            k in pbr for k in ("baseColorTexture", "metallicRoughnessTexture")
        ):
            errors.append(f"material {mat.get('name')} has a texture")
        if mat.get("alphaMode", "OPAQUE") != "OPAQUE" or "baseColorFactor" not in pbr:
            errors.append(f"material {mat.get('name')} is not an opaque base colour")
        colours.add(mat.get("name"))
    if vertices > MAX_VERTICES:
        errors.append(f"{vertices} vertices, the format holds {MAX_VERTICES}")
    if not colours <= PALETTE.keys():
        errors.append(f"colours outside the palette: {sorted(colours - PALETTE.keys())}")
    if len(colours) > MAX_COLOURS:
        errors.append(f"{len(colours)} colours, at most {MAX_COLOURS}")
    if errors:
        path.unlink()
        raise RuntimeError(f"{path}: refused and removed\n  " + "\n  ".join(errors))
    return vertices, triangles, size, sorted(colours)


# cell: in metres; larger faces are cut where the baked shading would smear across them.
def finish(name, cell=CELL):
    obj = _join(name)
    _clean(obj)
    darkest, mean = _shade(obj, cell)
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    MODELS.mkdir(parents=True, exist_ok=True)
    out = MODELS / f"{name}.glb"
    bpy.ops.export_scene.gltf(
        filepath=str(out),
        export_format="GLB",
        use_selection=True,
        export_yup=True,
        export_apply=True,
        export_texcoords=False,
        export_normals=True,
        export_tangents=False,
        export_materials="EXPORT",
        export_vertex_color="ACTIVE",
        export_all_vertex_colors=False,
        export_attributes=False,
        export_image_format="NONE",
        export_cameras=False,
        export_lights=False,
        export_animations=False,
        export_skins=False,
        export_morph=False,
        export_extras=False,
        export_draco_mesh_compression_enable=False,
        export_meshopt_compression_enable=False,
    )
    vertices, triangles, size, colours = _check(out)
    lo = [min(v.co[i] for v in obj.data.vertices) for i in range(3)]
    hi = [max(v.co[i] for v in obj.data.vertices) for i in range(3)]
    print(
        f"kit: {out.relative_to(ROOT)}: {vertices} vertices, {triangles} triangles, {size / 1024:.0f} KiB, colours {', '.join(colours)}"
    )
    print(f"kit: shading {SHADING}: darkest {darkest:.2f}, mean {mean:.2f}")
    print(f"kit: bounds x {lo[0]:.1f}..{hi[0]:.1f}  y {lo[1]:.1f}..{hi[1]:.1f}  z {lo[2]:.1f}..{hi[2]:.1f} m")
