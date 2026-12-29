import io
import json
import struct
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter


root = Path(__file__).resolve().parents[1]
with (root / "crates/vector/assets/carrier.glb").open("rb") as glb:
    glb.seek(12)
    length, = struct.unpack("<I", glb.read(4))
    glb.seek(20)
    asset = json.loads(glb.read(length))
    deck = next(m for m in asset["materials"] if m["name"].endswith("Non-skid"))
    index = deck["pbrMetallicRoughness"]["baseColorTexture"]["index"]
    image = asset["images"][asset["textures"][index]["source"]]
    view = asset["bufferViews"][image["bufferView"]]
    glb.seek(28 + length + view.get("byteOffset", 0))
    source = Image.open(io.BytesIO(glb.read(view["byteLength"]))).convert("RGB")
    normal = asset["textures"][deck["normalTexture"]["index"]]["source"]
    view = asset["bufferViews"][asset["images"][normal]["bufferView"]]
    glb.seek(28 + length + view.get("byteOffset", 0))
    relief = Image.open(io.BytesIO(glb.read(view["byteLength"]))).convert("RGB")


def distance(mask):
    inside = gaussian_filter(mask.astype("f"), .7) > .45
    field = distance_transform_edt(inside) - distance_transform_edt(~inside)
    smooth = gaussian_filter(field.astype("f"), 1.05)
    samples = smooth.reshape(1024, 2, -1, 2).mean(axis=(1, 3))
    return np.clip(128 + samples * 20, 0, 255).astype("uint8")


assert source.size == (8192, 2048)
atlas = np.empty((1024, 4096, 3), dtype="uint8")
for x in range(0, 8192, 512):
    tile = source.crop((x - 16, 0, x + 528, 2048))
    r, g, b = np.asarray(tile, dtype="int16").transpose(2, 0, 1)
    white = (g > 125) & (b > g - 38) & (r < g + 24)
    yellow = (r > 100) & (r > b + 47) & (g > b + 23) & (g * 10 > r * 5)
    red = (r > 102) & (r > g + 47) & ~yellow
    for channel, mask in enumerate((white, yellow, red)):
        atlas[:, x // 2:x // 2 + 256, channel] = distance(mask)[:, 8:-8]
Image.fromarray(atlas).save(root / "public/materials/deck-edges.webp", lossless=True)

assert relief.size == (4096, 1024)
normals = np.asarray(relief, dtype="f") / 127.5 - 1
paint = np.clip((atlas.astype("f") - 94) / 68, 0, 1)
height = paint.max(axis=2) * .21 + paint[:, :, 0] * .06
dy, dx = np.gradient(gaussian_filter(height, .55))
normals[:, :, 0] -= dx
normals[:, :, 1] += dy
normals /= np.maximum(np.linalg.norm(normals, axis=2, keepdims=True), .001)
pixels = np.rint(127.5 + 127.5 * normals).astype("uint8")
Image.fromarray(pixels).save(root / "public/materials/deck-normal.webp", lossless=True)
