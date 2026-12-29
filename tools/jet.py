"""Export the Kestrel collection from Blender 5.3 for Vector's embedded renderer."""

import json
from pathlib import Path
import struct
from tempfile import TemporaryDirectory

import bpy

root = Path(__file__).resolve().parents[1]
craft = bpy.data.collections["Kestrel"]
bpy.context.scene.frame_set(121)
for obj in craft.objects:
    hinged = obj.get("gear_hinge") and obj.animation_data and obj.animation_data.action
    if obj.parent or (not obj.matrix_world.is_identity and not hinged) or not obj.data.uv_layers.active:
        raise ValueError(f"{obj.name}: apply transforms and unwrap before export")
    if hinged and tuple(obj.scale) != (1, 1, 1):
        raise ValueError(f"{obj.name}: apply scale without moving the gear hinge")
    if any(len(p.vertices) > 4 for p in obj.data.polygons):
        obj.modifiers.new("Triangulate caps for tangents", "TRIANGULATE").min_vertices = 5

with TemporaryDirectory(dir=root / "src") as folder:
    output = Path(folder) / "jet.glb"
    bpy.ops.export_scene.gltf(
        filepath=str(output),
        collection=craft.name,
        use_active_scene=True,
        export_apply=True,
        export_tangents=True,
        export_current_frame=True,
        export_animations=False,
    )
    with output.open("rb") as glb:
        glb.seek(12)
        length, kind = struct.unpack("<I4s", glb.read(8))
        if kind != b"JSON":
            raise ValueError("Expected a binary glTF file")
        asset = json.loads(glb.read(length))

    names = {mesh["name"] for mesh in asset["meshes"]}
    if names != {obj.data.name for obj in craft.objects}:
        raise ValueError("Export must contain only the Kestrel meshes")
    if not {"NoseGear", "NoseBay", "NoseWheel"} <= names:
        raise ValueError("Missing nose gear or bay")
    for part in ("Flap", "Aileron", "Stabilator", "Rudder", "UpperBrake", "LowerBrake", "Slat", "Nozzle",
                 "NoseDoor", "InnerDoor", "MainDoor", "MainGear", "MainWheel", "MainBay"):
        if not {part + ".L", part + ".R"} <= names:
            raise ValueError(f"Missing control pair: {part}")
    for mesh in asset["meshes"]:
        for prim in mesh["primitives"]:
            if not {"POSITION", "NORMAL", "TANGENT", "TEXCOORD_0"} <= prim["attributes"].keys():
                raise ValueError(f"Incomplete vertex data: {mesh['name']}")
    skin = next(m for m in asset["materials"] if m["name"] == "Airframe")
    pbr = skin["pbrMetallicRoughness"]
    if skin["occlusionTexture"]["index"] != pbr["metallicRoughnessTexture"]["index"]:
        raise ValueError("Pack occlusion, roughness and metallic into RGB")
    for slot in (pbr["baseColorTexture"], skin["normalTexture"], skin["occlusionTexture"]):
        image = asset["images"][asset["textures"][slot["index"]]["source"]]
        if image["mimeType"] != "image/png" or "bufferView" not in image:
            raise ValueError("Embed all three airframe PNGs")
    output.replace(root / "crates/vector/assets" / "jet.glb")
