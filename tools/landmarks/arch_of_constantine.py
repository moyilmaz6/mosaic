import math

import bmesh
import bpy

import kit

HALF_W = 12.8
HALF_D = 3.5

CENTRE_W, CENTRE_H = 6.5, 11.5
SIDE_W, SIDE_H = 3.4, 7.4
SIDE_X = 8.24
COLUMNS = [4.86, 11.37]
COLUMN_Y = HALF_D + 1.1

PEDESTAL = 3.8
COLUMN_R = 0.45
CAPITAL = 12.5
ABACUS = 13.35
ARCHITRAVE = 13.6
CORNICE = 14.6
ENTABLATURE = 15.1
STATUE_BASE = 16.7
ATTIC_CORNICE = 20.3
TOP = 21.0

FRIEZE = (8.3, 9.4)
ROUNDEL_Z, ROUNDEL_R, ROUNDEL_DX = 10.45, 1.1, 1.35
INSCRIPTION = (3.9, 16.2, 19.9)
PANELS = [(5.8, 7.95), (8.25, 10.4)]
PANEL_Z = (16.5, 19.6)
TRAJAN = (2.3, 17.2, 20.1)
PASSAGE_PANEL = (2.5, 2.4, 5.4)

DACIAN = [
    (0.42, 0.0),
    (0.46, 1.25),
    (0.39, 1.6),
    (0.43, 2.15),
    (0.5, 2.45),
    (0.36, 2.58),
    (0.17, 2.66),
    (0.24, 2.82),
    (0.22, 3.0),
    (0.0, 3.1),
]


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
    mod.use_self = True
    mesh = bpy.data.meshes.new_from_object(body.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    body.modifiers.clear()
    body.data = mesh
    bpy.data.objects.remove(cutter)


def arch_outline(x, w, z0, top, segments=12):
    spring = top - w / 2
    head = [(x + w / 2 * math.cos(math.pi * i / segments), spring + w / 2 * math.sin(math.pi * i / segments)) for i in range(segments + 1)]
    return [(x - w / 2, z0), (x + w / 2, z0)] + head


def disc(cx, cz, r, segments=24):
    return [(cx + r * math.cos(2 * math.pi * i / segments), cz + r * math.sin(2 * math.pi * i / segments)) for i in range(segments)]


def rect(x0, z0, x1, z1):
    return [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]


# A recess `depth` into the long faces (end=False) or the end faces, of an elevation outline (across, z); its back face in `back`.
def sunk(points, depth, back="marble_shade", end=False):
    half = HALF_W if end else HALF_D
    for s in (1, -1):
        with kit.frame(turn=90 if end else 0):
            kit.prism(points, s * (half - depth), s * (half + 0.5), "marble_shade", axis="y", base=back)


def body():
    kit.box(-HALF_W, -HALF_D, 0.0, HALF_W, HALF_D, CORNICE + 0.1, "marble")
    kit.box(-HALF_W - 0.45, -HALF_D - 0.45, CORNICE, HALF_W + 0.45, HALF_D + 0.45, ENTABLATURE, "marble")
    kit.box(-HALF_W, -HALF_D, ENTABLATURE - 0.1, HALF_W, HALF_D, ATTIC_CORNICE + 0.1, "marble")
    kit.box(-HALF_W - 0.35, -HALF_D - 0.35, ATTIC_CORNICE, HALF_W + 0.35, HALF_D + 0.35, TOP, "marble", top="marble_shade")


def cuts():
    for x, w, h in ((0.0, CENTRE_W, CENTRE_H), (-SIDE_X, SIDE_W, SIDE_H), (SIDE_X, SIDE_W, SIDE_H)):
        kit.prism(arch_outline(x, w, -1.0, h), -HALF_D - 1.0, HALF_D + 1.0, "marble_shade", axis="y")
    for s in (1, -1):
        sunk(rect(s * (COLUMNS[0] + 0.55), FRIEZE[0], s * (COLUMNS[1] - 0.55), FRIEZE[1]), 0.3)
        for dx in (-ROUNDEL_DX, ROUNDEL_DX):
            sunk(disc(s * SIDE_X + dx, ROUNDEL_Z, ROUNDEL_R), 0.4)
        for x0, x1 in PANELS:
            sunk(rect(s * x0, PANEL_Z[0], s * x1, PANEL_Z[1]), 0.35)
    w, z0, z1 = INSCRIPTION
    sunk(rect(-w, z0, w, z1), 0.25, back="marble")
    sunk(rect(-HALF_D + 0.35, FRIEZE[0], HALF_D - 0.35, FRIEZE[1]), 0.3, end=True)
    sunk(disc(0.0, ROUNDEL_Z + 0.4, ROUNDEL_R), 0.4, end=True)
    w, z0, z1 = TRAJAN
    sunk(rect(-w, z0, w, z1), 0.35, end=True)
    for s in (1, -1):
        a, b = span(s * (CENTRE_W / 2 - 0.5), s * (CENTRE_W / 2 + 0.3))
        kit.box(a, -PASSAGE_PANEL[0], PASSAGE_PANEL[1], b, PASSAGE_PANEL[0], PASSAGE_PANEL[2], "marble_shade")


# A figure revolved from (r, z) points at (x, y), its rings ellipses `squash` x as deep as wide.
def figure(profile, x, y, z0, squash=0.7, segments=12):
    rings = []
    for r, z in profile:
        if r <= 1e-6:
            rings.append([kit._vert((x, y, z0 + z))] * segments)
        else:
            angles = [2 * math.pi * j / segments for j in range(segments)]
            rings.append([kit._vert((x + r * math.cos(t), y + squash * r * math.sin(t), z0 + z)) for t in angles])
    for lo, hi in zip(rings, rings[1:]):
        for j in range(segments):
            k = (j + 1) % segments
            quad = [lo[j], lo[k], hi[k], hi[j]]
            unique = [v for n, v in enumerate(quad) if v not in quad[:n]]
            if len(unique) >= 3:
                kit._face(unique, "marble", smooth=True)
    kit._face(rings[0][::-1], "marble")


def span(y0, y1):
    return min(y0, y1), max(y0, y1)


def ybox(x0, y0, z0, x1, y1, z1, colour, s, top=None):
    a, b = span(s * y0, s * y1)
    kit.box(x0, a, z0, x1, b, z1, colour, top=top)


def bay(x, s):
    out = COLUMN_Y + 1.0
    ybox(x - 1.1, HALF_D - 0.1, 0.0, x + 1.1, out + 0.15, 0.4, "marble", s)
    ybox(x - 0.95, HALF_D - 0.1, 0.4, x + 0.95, out, 3.3, "marble", s)
    ybox(x - 0.7, out - 0.1, 0.7, x + 0.7, out + 0.1, 3.0, "marble_shade", s)
    ybox(x - 1.1, HALF_D - 0.1, 3.3, x + 1.1, out + 0.15, PEDESTAL, "marble", s)
    ybox(x - 0.55, HALF_D - 0.1, PEDESTAL, x + 0.55, HALF_D + 0.25, ARCHITRAVE, "marble", s)
    y = s * COLUMN_Y
    kit.box(x - 0.6, y - 0.6, PEDESTAL, x + 0.6, y + 0.6, PEDESTAL + 0.25, "marble")
    kit.lathe([(0.56, PEDESTAL + 0.25), (0.5, PEDESTAL + 0.45)], "marble", x, y, segments=16)
    kit.cylinder(COLUMN_R, PEDESTAL + 0.45, CAPITAL, "travertine", x, y, segments=16, top=0.88 * COLUMN_R)
    kit.lathe([(0.88 * COLUMN_R, CAPITAL), (0.5, CAPITAL + 0.4), (0.68, ABACUS)], "marble", x, y, segments=16)
    kit.box(x - 0.8, y - 0.8, ABACUS, x + 0.8, y + 0.8, ARCHITRAVE, "marble")
    ybox(x - 0.85, HALF_D - 0.1, ARCHITRAVE, x + 0.85, COLUMN_Y + 0.85, CORNICE, "marble", s)
    ybox(x - 1.1, HALF_D - 0.1, CORNICE, x + 1.1, COLUMN_Y + 1.15, ENTABLATURE, "marble", s)
    ybox(x - 0.75, HALF_D - 0.1, ENTABLATURE, x + 0.75, COLUMN_Y + 0.75, STATUE_BASE - 0.25, "marble", s)
    ybox(x - 0.85, HALF_D - 0.1, STATUE_BASE - 0.25, x + 0.85, COLUMN_Y + 0.85, STATUE_BASE, "marble", s)
    figure(DACIAN, x, y, STATUE_BASE)


core = solid("core", body)
carve(core, solid("cuts", cuts))

for s in (1, -1):
    for c in COLUMNS:
        for x in (c, -c):
            bay(x, s)

kit.finish("arch_of_constantine", cell=1.0)
