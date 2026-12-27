from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter


rng = np.random.default_rng(713)
size = 1024
out = Path(__file__).resolve().parents[1] / "public" / "materials"


def noise(scale):
    field = gaussian_filter(rng.standard_normal((size, size)), scale, mode="wrap")
    return field / field.std()


def bake(name, height, finish):
    slopes = [(np.roll(height, 1, axis) - np.roll(height, -1, axis)) * .5
              for axis in (1, 0)]
    packed = np.stack([*slopes, finish], axis=-1)
    pixels = np.clip(np.rint(127.5 + 127.5 * packed), 0, 255).astype("uint8")
    Image.fromarray(pixels).save(out / f"{name}.webp", lossless=True, method=6)


stone = noise(1.4)
pores = np.maximum(0, noise(.85) - 1.34)
grain = noise(.42)
grooves = np.cos(np.arange(size)[:, None] * (2 * np.pi * 64 / size))
bake("pavement", .21 * stone - .53 * pores + .09 * grain + .23 * grooves,
     .17 * stone - .48 * pores + .12 * grain + .13 * noise(8) + .1 * grooves)

peel = noise(.82)
scoring = np.maximum(0, noise((.52, 18)) - 1.8)
bake("enamel", .065 * peel - .18 * scoring,
     .076 * peel + .28 * scoring + .09 * noise(12) + .055 * noise((2, 42)))

grit = noise(.63)
flakes = np.tanh(noise(1.65) * 2)
tracks = noise((24, 1.25))
bake("nonskid", .22 * grit + .24 * flakes + .065 * tracks,
     .14 * grit + .19 * flakes + .115 * tracks + .13 * noise(9))

roll = np.arange(size)[None, :] + 2.2 * noise((48, 15)) + .45 * noise(3)
ridge = np.maximum(0, np.cos(2 * np.pi * roll / 32)) ** 3
aggregate = np.tanh(noise(2.4) * 1.5)
height = .72 * ridge + .26 * aggregate + .13 * noise(1.15)
sx, sy = [(np.roll(height, 1, axis) - np.roll(height, -1, axis)) * .5
          for axis in (1, 0)]
normal = np.stack([sx, sy, np.ones_like(sx)], axis=-1)
normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
pixels = np.rint(127.5 + 127.5 * normal).astype("uint8")
Image.fromarray(pixels).save(out / "roller-normal.webp", lossless=True)
