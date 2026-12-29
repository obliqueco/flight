"""Export Resolute in metres, with the bow along -Z and Y=0 at the waterline."""

import json
from math import pi
from pathlib import Path
import struct
from tempfile import TemporaryDirectory

import bpy
import bmesh
from mathutils import Matrix
from mathutils.bvhtree import BVHTree

root = Path(__file__).resolve().parents[1]
scene = bpy.context.scene
if not scene.get("Vessel", "").startswith("CV-82"):
    raise ValueError("Open carrier.blend before exporting")

forward = Matrix.Rotation(pi / 2, 4, "Z")
points, faces = [], []
for obj in scene.objects:
    if obj.type != "MESH" or obj.parent or not obj.data.uv_layers.active:
        raise ValueError(f"Unexpected object: {obj.name}")
    obj.data.transform(forward @ obj.matrix_world)
    obj.matrix_world = Matrix.Identity(4)
    if obj.name.startswith("30 "):
        mesh = bmesh.new()
        mesh.from_mesh(obj.data)
        spans = [edge for edge in mesh.edges if edge.calc_length() > 19 and edge.verts[0].co.z > 20]
        if len(spans) != 32:
            raise ValueError("Expected four eight-sided arresting cables")
        bmesh.ops.subdivide_edges(mesh, edges=spans, cuts=1, use_grid_fill=True)
        mesh.to_mesh(obj.data)
        mesh.free()
    offset = len(points)
    points.extend(v.co.copy() for v in obj.data.vertices)
    faces.extend([offset + i for i in p.vertices] for p in obj.data.polygons)

surface = BVHTree.FromPolygons(points, faces)
width, length = 224, 704
heights = bytearray()
for row in range(length):
    for column in range(width):
        origin = ((column + 0.5 - width / 2) / 2, (length / 2 - row - 0.5) / 2, 80)
        hit = surface.ray_cast(origin, (0, 0, -1))[0]
        if hit is None or hit.z < 19.99:
            heights.append(0)
        elif hit.z < 20.4:
            heights.append(1)
        else:
            heights.append(1 + round((hit.z - 20) * 4))

for image in bpy.data.images:
    if image.packed_file and not image.name.startswith("01 Non-skid • Base Color"):
        image.scale(image.size[0] // 2, image.size[1] // 2)

with TemporaryDirectory(dir=root / "src") as folder:
    output = Path(folder) / "carrier.glb"
    bpy.ops.export_scene.gltf(
        filepath=str(output),
        use_active_scene=True,
        export_tangents=True,
        export_animations=False,
        export_image_format="JPEG",
        export_jpeg_quality=95,
    )
    with output.open("rb") as glb:
        glb.seek(12)
        size, kind = struct.unpack("<I4s", glb.read(8))
        if kind != b"JSON":
            raise ValueError("Expected binary glTF")
        asset = json.loads(glb.read(size))
    if len(asset["meshes"]) != len(scene.objects) or len(asset["materials"]) != 3:
        raise ValueError("Missing carrier meshes or materials")
    for mesh in asset["meshes"]:
        for prim in mesh["primitives"]:
            if not {"POSITION", "NORMAL", "TANGENT", "TEXCOORD_0"} <= prim["attributes"].keys():
                raise ValueError(f"Incomplete vertex data: {mesh['name']}")
    if len(asset["images"]) != 9 or any("bufferView" not in i for i in asset["images"]):
        raise ValueError("Embed the base colour, normal and ORM maps for all three materials")
    (Path(folder) / "carrier.bin").write_bytes(heights)
    (Path(folder) / "carrier.bin").replace(root / "crates/vector/assets" / "carrier.bin")
    output.replace(root / "crates/vector/assets" / "carrier.glb")
