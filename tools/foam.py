from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, map_coordinates
from scipy.spatial import cKDTree


size = 1024
rng = np.random.default_rng(2459)
pixels = np.indices((size, size), dtype=float)


def noise(radius):
    n = gaussian_filter(rng.standard_normal((size, size)), radius, mode="wrap")
    return n / n.std()


def warp(points, scales):
    for radius, distance in scales:
        stream = noise(radius)
        curl = np.stack([np.roll(stream, 1, i) - np.roll(stream, -1, i) for i in (1, 0)])
        curl[0] *= -1
        field = [map_coordinates(v, points, order=1, mode="grid-wrap") for v in curl]
        points = points + np.array(field) * (distance / curl.std())
    return points % size


def cells(points, count):
    sites = cKDTree(rng.uniform(0, size, (count, 2)), boxsize=size)
    distances, _ = sites.query(points.transpose(1, 2, 0), k=2)
    near, far = distances.transpose(2, 0, 1) * (np.sqrt(count) / size)
    return np.exp(-8 * (far - near)), near


def pack(field):
    return np.clip(np.rint(31.5 + 12 * (field - field.mean()) / field.std()), 0, 63)


swirl = warp(pixels, [(12, 2.7), (32, 12), (58, 34), (84, 48)])
lace, pockets = cells(swirl, 198)
strands, _ = cells(swirl, 1160)
film, beads = cells(warp(pixels, [(5, 1.2)]), 25300)
froth = 1.6 * lace + .73 * strands - .93 * pockets + .14 * noise(8) + .083 * noise(1.3)
bubbles = 1.4 * film + np.exp(-90 * (beads - .31) ** 2) - .56 * beads + .34 * noise(.49)
mist = sum(amp * noise(radius) for radius, amp in
           [(78, .7), (37, .57), (16, .5), (7, .38), (3, .29), (1.4, .21), (.53, .14)])
channels = np.stack([pack(froth), pack(bubbles), pack(mist)], axis=-1)
out = Path(__file__).resolve().parents[1] / "public" / "materials" / "foam.webp"
Image.fromarray(np.rint(channels * (255 / 63)).astype("uint8")).save(out, lossless=True, method=6)
