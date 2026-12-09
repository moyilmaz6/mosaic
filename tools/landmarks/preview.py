import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

ROOT = Path(__file__).resolve().parents[2]
BEARINGS = range(0, 360, 45)
ELEVATION = 30.0
SUN_AZIMUTH, SUN_ELEVATION = 315.0, 40.0
FILL = 0.92
GROUND = "#e9e6df"


def linear(hex_colour):
    srgb = [int(hex_colour[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    return [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in srgb]


def aim(obj, direction):
    obj.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()


def compass(bearing, elevation):
    b, e = math.radians(bearing), math.radians(elevation)
    return Vector((math.sin(b) * math.cos(e), math.cos(b) * math.cos(e), math.sin(e)))


# preview.py -- <name> [out folder, default work/landmarks-pilot/<name>]
args = sys.argv[sys.argv.index("--") + 1 :]
name = args[0]
model = ROOT / "examples/look/models" / f"{name}.glb"
out = Path(args[1]).resolve() if len(args) > 1 else ROOT / "work/landmarks-pilot" / name
out.mkdir(parents=True, exist_ok=True)

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(model))
for m in bpy.data.materials:
    m.use_backface_culling = True
corners = [o.matrix_world @ Vector(c) for o in bpy.context.scene.objects if o.type == "MESH" for c in o.bound_box]
lo = Vector([min(c[i] for c in corners) for i in range(3)])
hi = Vector([max(c[i] for c in corners) for i in range(3)])
centre, radius = (lo + hi) / 2, (hi - lo).length / 2

scene = bpy.context.scene
scene.render.engine = "BLENDER_EEVEE"
scene.render.resolution_x, scene.render.resolution_y = 1200, 900
scene.render.film_transparent = False
scene.view_settings.view_transform = "Standard"
scene.world = bpy.data.worlds.new("sky")
background = scene.world.node_tree.nodes["Background"]
background.inputs["Color"].default_value = (*linear("#dfe6ec"), 1.0)
background.inputs["Strength"].default_value = 0.32

ground_material = bpy.data.materials.new("ground")
ground_material.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*linear(GROUND), 1.0)
ground_material.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 1.0
size = radius * 8
mesh = bpy.data.meshes.new("ground")
mesh.from_pydata(
    [
        (centre.x - size, centre.y - size, -0.02),
        (centre.x + size, centre.y - size, -0.02),
        (centre.x + size, centre.y + size, -0.02),
        (centre.x - size, centre.y + size, -0.02),
    ],
    [],
    [(0, 1, 2, 3)],
)
mesh.materials.append(ground_material)
scene.collection.objects.link(bpy.data.objects.new("ground", mesh))

sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy = 2.8
sun.data.angle = math.radians(1.0)
aim(sun, -compass(SUN_AZIMUTH, SUN_ELEVATION))
scene.collection.objects.link(sun)

camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
scene.collection.objects.link(camera)
scene.camera = camera
camera.data.lens = 50
camera.data.clip_end = radius * 40
wide = math.tan(camera.data.angle / 2) * FILL
high = wide * scene.render.resolution_y / scene.render.resolution_x
box = [Vector((x, y, z)) - centre for x in (lo.x, hi.x) for y in (lo.y, hi.y) for z in (lo.z, hi.z)]


def fit(bearing):
    back = compass(bearing, ELEVATION)
    right = Vector((0.0, 0.0, 1.0)).cross(back).normalized()
    up = back.cross(right)
    return max(max(c.dot(back) + abs(c.dot(right)) / wide, c.dot(back) + abs(c.dot(up)) / high) for c in box)


distance = max(fit(bearing) for bearing in BEARINGS)

for bearing in BEARINGS:
    camera.location = centre + compass(bearing, ELEVATION) * distance
    aim(camera, -compass(bearing, ELEVATION))
    scene.render.filepath = str(out / f"turn_{bearing:03d}.png")
    bpy.ops.render.render(write_still=True)

camera.data.type = "ORTHO"
camera.data.ortho_scale = max(hi.x - lo.x, (hi.y - lo.y) * scene.render.resolution_x / scene.render.resolution_y) * 1.08
camera.location = Vector((centre.x, centre.y, hi.z + radius * 2))
aim(camera, Vector((0.0, 0.0, -1.0)))
scene.render.filepath = str(out / "turn_top.png")
bpy.ops.render.render(write_still=True)
print(f"preview: {out}/turn_*.png, {len(BEARINGS)} bearings at {ELEVATION:.0f} degrees and the top")
