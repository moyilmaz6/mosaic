import math

import bmesh
import bpy

import kit

AXIS = -4.6
DOME_Y = -1.1

FRONT = 18.4
BAY = 15.1
BAY_HALF = 7.5
TOWER_IN, TOWER_OUT = 14.8, 25.1
TOWER_C = (TOWER_IN + TOWER_OUT) / 2
TOWER_Y = 14.2
FACADE_BACK = 9.0
BACK = -18.0
NORTH = -19.9
SOUTH = 25.1
STRIP = 34.3

ARC_Y, ARC_R = 52.7, 38.8

LANDING = 2.0
CAPITAL = 13.6
ARCHITRAVE = 16.3
CORNICE = 17.1
ATTIC = 21.0
PARAPET = 21.9
STAGE1 = 22.2
STAGE1_TOP = 22.9
STAGE2 = 32.2
STAGE2_TOP = 33.0
STAGE3 = 41.6
STAGE3_TOP = 42.4
SPIRE = 47.0

BODY = 18.0
DRUM_BASE = 23.0
DRUM_R = 11.0
DRUM_TOP = 33.0
DRUM_CORNICE = 34.6
SHELL_BASE = 37.0
SHELL_R = 10.6
CROWN = 50.2
EYE = 3.4
LANTERN_R = 2.6
LANTERN_TOP = 55.4

COLUMN_R = 0.65


def curve(u):
    return ARC_Y - math.sqrt(ARC_R * ARC_R - u * u)


def facing(u):
    return math.degrees(math.atan2(-u, ARC_Y - curve(u)))


def wing(u0, u1, inset=0.0, n=6):
    return [(u, curve(u) - inset) for u in (u0 + (u1 - u0) * i / n for i in range(n + 1))]


def front_line(inset=0.0):
    right = wing(TOWER_IN, BAY_HALF, inset)
    left = [(-u, y) for u, y in reversed(right)]
    return right + [(BAY_HALF, BAY - inset), (-BAY_HALF, BAY - inset)] + left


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


def hole(width, z0, z1, depth, back="void", arch=False):
    w = width / 2
    if arch:
        spring = z1 - w
        points = [(-w, z0), (w, z0)] + [(w * math.cos(math.pi * i / 6), spring + w * math.sin(math.pi * i / 6)) for i in range(7)]
    else:
        points = [(-w, z0), (w, z0), (w, z1), (-w, z1)]
    kit.prism(points, -depth, 0.6, "travertine_shade", axis="y", base=back)


def facade():
    kit.prism([(-TOWER_OUT, FACADE_BACK), (TOWER_OUT, FACADE_BACK), (TOWER_OUT, FRONT), (TOWER_IN, FRONT)] + front_line() + [(-TOWER_IN, FRONT), (-TOWER_OUT, FRONT)], 0.0, CORNICE, "travertine")
    for s in (1, -1):
        kit.box(min(s * TOWER_IN, s * TOWER_OUT), FACADE_BACK, CORNICE, max(s * TOWER_IN, s * TOWER_OUT), 18.0, STAGE1, "travertine")
        y0, y1 = TOWER_Y - 3.7, TOWER_Y + 3.7
        kit.box(min(s * 15.6, s * 24.4), y0, STAGE1_TOP, max(s * 15.6, s * 24.4), y1, STAGE2, "travertine")


def facade_cuts():
    with kit.frame(0.0, BAY):
        hole(3.2, LANDING - 0.4, 8.6, 1.4)
        hole(3.0, 9.8, 12.6, 0.4, back="travertine_shade")
    for s in (1, -1):
        u = s * 10.3
        with kit.frame(u, curve(u), turn=facing(u)):
            hole(2.3, LANDING - 0.4, 6.9, 1.2)
            hole(1.4, 7.6, 9.0, 0.7)
            hole(2.4, 9.8, 12.6, 0.4, back="travertine_shade")
        with kit.frame(s * TOWER_C, FRONT):
            hole(2.6, 7.4, 12.0, 1.0)
            hole(2.2, 2.6, 6.5, 0.8, back="travertine_shade", arch=True)
        with kit.frame(s * TOWER_C, 18.0):
            hole(1.9, 18.6, 20.6, 0.5, back="travertine_shade", arch=False)
        y0, y1 = TOWER_Y - 3.7, TOWER_Y + 3.7
        for x, y, turn in ((s * TOWER_C, y1, 0.0), (s * TOWER_C, y0, 180.0), (s * 24.4, TOWER_Y, 90.0 * s), (s * 15.6, TOWER_Y, -90.0 * s)):
            with kit.frame(x, y, turn=turn):
                hole(3.0, 24.6, 30.2, 2.2, arch=True)


def steps():
    for k in range(5):
        y = FRONT - 0.6 * k
        kit.box(-TOWER_IN, 9.5, 0.0, TOWER_IN, y, LANDING * (k + 1) / 5, "travertine")
    for s in (1, -1):
        kit.box(min(s * TOWER_IN, s * TOWER_OUT), FRONT - 0.2, 0.0, max(s * TOWER_IN, s * TOWER_OUT), FRONT + 0.3, LANDING, "travertine")


def order():
    for u in (3.8, 6.7):
        for s in (1, -1):
            kit.box(s * u - 0.95, BAY, 0.0, s * u + 0.95, BAY + 1.7, LANDING + 0.9, "travertine")
            kit.column(s * u, BAY + 0.75, LANDING + 0.9, CAPITAL - LANDING - 0.9, COLUMN_R, "travertine", segments=10)
            kit.box(s * u - 1.0, BAY, CAPITAL, s * u + 1.0, BAY + 1.75, ARCHITRAVE, "travertine")
    for s in (1, -1):
        for u, column in ((12.8, True), (8.4, False)):
            u *= s
            with kit.frame(u, curve(u), turn=facing(u)):
                kit.box(-0.95, -0.3, 0.0, 0.95, 1.7 if column else 0.6, LANDING + 0.9, "travertine")
                if column:
                    kit.column(0.0, 0.75, LANDING + 0.9, CAPITAL - LANDING - 0.9, COLUMN_R, "travertine", segments=10)
                    kit.box(-1.0, -0.3, CAPITAL, 1.0, 1.75, ARCHITRAVE, "travertine")
                else:
                    kit.box(-0.75, -0.3, LANDING + 0.9, 0.75, 0.5, CAPITAL, "travertine")
        for u in (TOWER_IN + 0.8, TOWER_OUT - 0.8):
            kit.box(s * u - 0.75, FRONT - 0.2, LANDING, s * u + 0.75, FRONT + 0.45, CAPITAL, "travertine")
    side = TOWER_OUT - 0.9
    entablature = [(-side, FACADE_BACK + 1.0), (side, FACADE_BACK + 1.0), (side, FRONT), (TOWER_IN, FRONT)] + front_line() + [(-TOWER_IN, FRONT), (-side, FRONT)]
    kit.prism(kit.offset(entablature, 0.5), CAPITAL, ARCHITRAVE, "travertine")
    kit.prism(kit.offset(entablature, 0.9), ARCHITRAVE, CORNICE, "travertine")


def attic():
    line = [(TOWER_IN, FACADE_BACK + 1.0)] + front_line(0.4) + [(-TOWER_IN, FACADE_BACK + 1.0)]
    kit.prism(line, CORNICE, ATTIC, "travertine")
    kit.prism(kit.offset(line, 0.3), ATTIC - 0.4, ATTIC, "travertine")
    kit.prism(kit.offset(line, -0.3), ATTIC, PARAPET, "travertine")
    kit.pediment(-BAY_HALF - 0.2, BAY_HALF + 0.2, 12.0, BAY + 1.0, CORNICE, 3.3, "travertine", "travertine", "travertine_shade", depth=0.6, frame=0.8)
    kit.box(-2.0, 12.0, PARAPET, 2.0, 14.4, PARAPET + 0.9, "travertine")
    kit.box(-1.1, 12.6, PARAPET + 0.9, 1.1, 14.0, PARAPET + 3.2, "travertine")


def tower(s):
    c = s * TOWER_C
    y0, y1 = TOWER_Y - 3.7, TOWER_Y + 3.7
    kit.box(c - 5.2, FACADE_BACK - 0.2, STAGE1, c + 5.2, 18.3, STAGE1_TOP, "travertine")
    for dx in (-4.15, 4.15):
        for y in (y1 + 0.45,):
            kit.column(c + dx, y, STAGE1_TOP, STAGE2 - STAGE1_TOP, 0.45, "travertine", segments=8)
        kit.column(c + dx, y0 - 0.45, STAGE1_TOP, STAGE2 - STAGE1_TOP, 0.45, "travertine", segments=8)
    for dy in (-2.9, 2.9):
        for dx in (-4.6, 4.6):
            kit.column(c + dx, TOWER_Y + dy, STAGE1_TOP, STAGE2 - STAGE1_TOP, 0.45, "travertine", segments=8)
    kit.box(c - 5.1, y0 - 0.9, STAGE2, c + 5.1, y1 + 0.9, STAGE2_TOP, "travertine")
    for side in (-1, 1):
        kit.box(c - 4.9, TOWER_Y + side * 4.1 - 0.2, STAGE2_TOP, c + 4.9, TOWER_Y + side * 4.1 + 0.2, STAGE2_TOP + 0.9, "travertine")
        kit.box(c + side * 4.9 - 0.2, y0 - 0.6, STAGE2_TOP, c + side * 4.9 + 0.2, y1 + 0.6, STAGE2_TOP + 0.9, "travertine")
    with kit.frame(c, TOWER_Y):
        octagon = [(3.2 * math.cos(math.radians(22.5 + 45 * k)) / math.cos(math.radians(22.5)), 3.2 * math.sin(math.radians(22.5 + 45 * k)) / math.cos(math.radians(22.5))) for k in range(8)]
        for k in range(8):
            a, b = octagon[k], octagon[(k + 1) % 8]
            path = kit.Line(b, a)
            if k % 2 == 1:
                kit.openings(path, 1, STAGE2_TOP, STAGE3, 1.7, 34.6, 39.8, "travertine", "void", depth=0.6, back=0.6, arch=True)
            else:
                kit.wall(path, STAGE2_TOP, STAGE3, 1.2, "travertine")
        kit.prism(kit.offset(octagon, -1.0), STAGE2_TOP, STAGE3, "travertine")
        for k in range(4):
            t = math.radians(45 + 90 * k)
            kit.column(3.75 * math.cos(t), 3.75 * math.sin(t), STAGE2_TOP, STAGE3 - STAGE2_TOP, 0.42, "travertine", segments=8)
        kit.prism(kit.offset(octagon, 0.9), STAGE3, STAGE3_TOP, "travertine")
        with kit.frame(turn=22.5):
            kit.lathe([(3.4, STAGE3_TOP), (3.4, STAGE3_TOP + 0.9), (2.6, 43.6), (1.7, 44.4), (1.05, 45.3), (0.7, 46.2), (0.45, SPIRE)], "lead", segments=8, smooth=False)
        for k in range(4):
            t = math.radians(45 + 90 * k)
            kit.box(3.3 * math.cos(t) - 0.45, 3.3 * math.sin(t) - 0.45, STAGE3_TOP, 3.3 * math.cos(t) + 0.45, 3.3 * math.sin(t) + 0.45, STAGE3_TOP + 1.6, "travertine")
        kit.lathe([(0.0, SPIRE), (0.45, SPIRE + 0.2), (0.55, SPIRE + 0.6), (0.4, SPIRE + 1.0), (0.0, SPIRE + 1.1)], "gilt", segments=10)
        kit.box(-0.2, -0.2, SPIRE + 1.0, 0.2, 0.2, SPIRE + 3.7, "gilt")
        kit.box(-0.2, -0.75, SPIRE + 2.6, 0.2, 0.75, SPIRE + 3.0, "gilt")


def body():
    kit.box(NORTH, BACK, 0.0, SOUTH, FACADE_BACK + 0.5, BODY, "travertine", top="terracotta")
    kit.box(SOUTH, -18.4, 0.0, STRIP, FRONT + 0.1, 26.2, "travertine", top="terracotta")


def body_cuts():
    for k in range(9):
        u = NORTH + 2.5 + k * (SOUTH - NORTH - 5.0) / 8
        with kit.frame(u, BACK, turn=180.0):
            hole(1.6, 4.0, 7.2, 0.6)
            hole(1.4, 11.0, 13.6, 0.6)
    for u in (SOUTH + 2.6, STRIP - 2.6):
        for z in (2.4, 8.4, 13.4, 18.0, 22.4):
            with kit.frame(u, FRONT + 0.1):
                hole(1.7, z, z + (3.6 if z < 3 else 2.8), 0.7, arch=z < 3)
            with kit.frame(u, -18.4, turn=180.0):
                hole(1.5, z + 0.4, z + 2.8, 0.6)


def roofs():
    kit.box(-TOWER_OUT, 4.7, 0.0, NORTH, FACADE_BACK + 0.5, CORNICE, "travertine", top="terracotta")
    kit.gable(-7.5, 7.5, BACK, FACADE_BACK + 0.5, BODY, 4.2, "travertine", "terracotta")
    with kit.frame(turn=90.0):
        kit.gable(-DOME_Y - 7.5, -DOME_Y + 7.5, NORTH, SOUTH, BODY, 4.2, "travertine", "terracotta")


def strip():
    kit.box(SOUTH, -18.4, 25.8, STRIP, FRONT + 0.5, 26.6, "travertine")
    kit.box(SOUTH, -18.0, 26.6, STRIP - 0.4, FRONT, 27.4, "travertine", top="terracotta")


def dome():
    kit.lathe([(12.8, BODY), (12.8, 22.4), (12.2, 22.4), (12.2, DRUM_BASE), (11.0, DRUM_BASE)], "travertine", y=DOME_Y, segments=48, smooth=False)
    kit.openings(kit.Arc(DRUM_R, start=-22.5, end=337.5, y=DOME_Y), 8, DRUM_BASE, DRUM_TOP, 2.6, 25.4, 31.2, "travertine", "void", depth=1.0, back=1.2)
    for k in range(8):
        with kit.frame(0.0, DOME_Y, turn=22.5 + 45 * k):
            kit.box(-1.9, DRUM_R - 0.8, DRUM_BASE, 1.9, 12.5, DRUM_TOP, "travertine")
            for x in (-1.2, 1.2):
                kit.column(x, 13.1, DRUM_BASE, DRUM_TOP - DRUM_BASE, 0.55, "travertine", segments=8)
            kit.box(-2.3, DRUM_R - 0.8, DRUM_TOP, 2.3, 13.9, DRUM_CORNICE + 0.2, "travertine")
        with kit.frame(0.0, DOME_Y, turn=45 * k):
            kit.box(-1.7, DRUM_R - 0.3, 31.2, 1.7, DRUM_R + 0.45, 32.2, "travertine")
    kit.cylinder(11.7, DRUM_TOP, DRUM_CORNICE, "travertine", y=DOME_Y, segments=48)
    kit.lathe([(11.1, DRUM_CORNICE), (11.1, SHELL_BASE - 0.5), (11.4, SHELL_BASE - 0.5), (11.4, SHELL_BASE)], "travertine", y=DOME_Y, segments=48, smooth=False)
    steps = 14
    top = math.acos(EYE / SHELL_R)
    rise = (CROWN - SHELL_BASE) / math.sin(top)
    shell = [(SHELL_R * math.cos(top * i / steps), SHELL_BASE + rise * math.sin(top * i / steps)) for i in range(steps + 1)]
    kit.lathe(shell + [(0.0, CROWN)], "lead", y=DOME_Y, segments=64)
    for start in (22.5 - 4.0, 22.5 + 4.0):
        kit.ribs(shell, 8, 0.75, 0.35, "travertine", y=DOME_Y, start=start)
    kit.lathe([(3.9, CROWN - 0.3), (3.9, CROWN + 0.6), (3.0, CROWN + 0.6), (3.0, CROWN + 1.0)], "travertine", y=DOME_Y, segments=32, smooth=False)
    kit.openings(kit.Arc(LANTERN_R, start=0.0, end=360.0, y=DOME_Y), 8, CROWN + 1.0, LANTERN_TOP, 1.0, CROWN + 1.6, 54.8, "travertine", "void", depth=0.4, back=0.8, arch=True)
    for k in range(8):
        with kit.frame(0.0, DOME_Y, turn=45 * k):
            kit.box(-0.45, LANTERN_R - 0.3, CROWN + 1.0, 0.45, 3.35, LANTERN_TOP, "travertine")
    kit.cylinder(3.6, LANTERN_TOP, LANTERN_TOP + 0.9, "travertine", y=DOME_Y, segments=32)
    kit.lathe([(3.0, LANTERN_TOP + 0.9), (3.0, 57.0), (2.6, 57.9), (1.9, 58.6), (1.1, 59.2), (0.6, 59.8), (0.45, 61.2), (0.6, 61.8), (0.4, 62.4)], "lead", y=DOME_Y, segments=24)
    for k in range(8):
        with kit.frame(0.0, DOME_Y, turn=45 * k):
            kit.box(-0.3, 2.8, LANTERN_TOP + 0.9, 0.3, 3.4, 57.6, "travertine")
    kit.lathe([(0.0, 62.3), (0.5, 62.4), (0.7, 62.9), (0.5, 63.5), (0.0, 63.7)], "gilt", y=DOME_Y, segments=12)
    with kit.frame(0.0, DOME_Y):
        kit.box(-0.25, -0.25, 63.6, 0.25, 0.25, 66.6, "gilt")
        kit.box(-0.25, -0.9, 65.2, 0.25, 0.9, 65.7, "gilt")


with kit.frame(x=AXIS):
    front = solid("facade", facade)
    carve(front, solid("cuts", facade_cuts))
    back = solid("body", body)
    carve(back, solid("body_cuts", body_cuts))
    roofs()
    steps()
    order()
    attic()
    for s in (1, -1):
        tower(s)
    strip()
    dome()

kit.finish("sant_agnese")
