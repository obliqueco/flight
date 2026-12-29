import type { Engine } from "./pkg/vector";

const sets = ["rock_face_03", "aerial_grass_rock", "coast_sand_rocks_02"];
const maps = ["diff", "nor_gl", "arm"];

export function loadMaterials() {
  const layers = sets.flatMap((name) =>
    maps.map((map) => "./materials/" + name + "_" + map + ".jpg"),
  );
  layers.push(
    "./materials/fireball.webp",
    "./materials/eruption.webp",
    "./materials/burn.webp",
    "./materials/pavement.webp",
    "./materials/enamel.webp",
    "./materials/nonskid.webp",
    "./materials/roller-normal.webp",
    "./materials/strata.webp",
    "./materials/outcrop.webp",
    "./materials/meadow.webp",
    "./materials/tidal.webp",
    "./materials/woodland.webp",
    "./materials/tufts.webp",
  );
  return mipChains(
    layers.map(async (path) => {
      const response = await fetch(path);
      if (!response.ok) throw new Error("Missing texture " + path);
      return response.blob();
    }),
    1024,
  );
}

export function loadJetMaterials(maps: Uint8Array[]) {
  return mipChains(
    maps.map((data) => new Blob([data.slice()], { type: "image/png" })),
    2048,
  );
}

export async function streamDetail(
  engine: Engine,
  signal: AbortSignal,
  redraw: () => void,
) {
  if (!engine.supportsDetail() || typeof DecompressionStream === "undefined")
    return;
  const names = ["livery", "normal", "orm", "terrain", "ship"];
  const block = new Uint8Array(2 ** 21);
  for (const [layer, name] of names.entries()) {
    const response = await fetch(`./materials/${name}.bc7`, { signal });
    if (!response.ok || !response.body) throw new Error(`Missing ${name}`);
    const reader = response.body
      .pipeThrough(new DecompressionStream("gzip"))
      .getReader();
    let mip = 0;
    let row = 0;
    let used = 0;
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      for (let i = 0; i < value.length; ) {
        const width = 8192 >> mip;
        if (width < 4) throw new Error(`Oversized ${name}`);
        const size = Math.min(block.length, width * width);
        const n = Math.min(size - used, value.length - i);
        block.set(value.subarray(i, i + n), used);
        i += n;
        used += n;
        if (used !== size) continue;
        if (size === block.length) await new Promise(requestAnimationFrame);
        signal.throwIfAborted();
        engine.uploadDetail(layer, mip, row, block.subarray(0, used));
        row += used / width;
        used = 0;
        if (row === width) {
          mip++;
          row = 0;
        }
      }
    }
    if (mip !== 12) throw new Error(`Incomplete ${name}`);
    signal.throwIfAborted();
    if (layer >= 2) {
      engine.activateDetail(layer + 1);
      redraw();
    }
  }
}

export async function loadCarrierMaterials(maps: Uint8Array[]) {
  const layers = maps.map(
    (data) => new Blob([data.slice()], { type: "image/jpeg" }),
  );
  const [paint, deck, hull, fittings, edges] = await Promise.all([
    mipChains(layers.slice(0, 1), 4096, 1024),
    mipChains(
      [
        fetch("./materials/deck-normal.webp").then((r) =>
          r.ok ? r.blob() : layers[1],
        ),
        layers[2],
      ],
      4096,
      1024,
    ),
    mipChains(layers.slice(3, 6), 2048, 512),
    mipChains(layers.slice(6), 1024),
    mipChains(
      [fetch("./materials/deck-edges.webp").then((r) => r.blob())],
      4096,
      1024,
    ),
  ]);
  for (let i = 0; i < paint.length; i += 4) {
    paint[i + 3] = edges[i];
    deck[i + 3] = edges[i + 1];
    deck[paint.length + i + 3] = edges[i + 2];
  }
  return [paint, deck, hull, fittings] as const;
}

async function mipChains(
  layers: (Blob | Promise<Blob>)[],
  width: number,
  height = width,
) {
  let pixels = 0;
  for (let w = width, h = height; h >= 1; w /= 2, h /= 2) pixels += w * h;
  const bytes = new Uint8Array(layers.length * 4 * pixels);
  await Promise.all(
    layers.map(async (source, i) => {
      const bitmap = await createImageBitmap(await source, {
        colorSpaceConversion: "none",
      });
      const ctx = new OffscreenCanvas(width, height).getContext("2d", {
        willReadFrequently: true,
      })!;
      let offset = (i * bytes.length) / layers.length;
      ctx.globalCompositeOperation = "copy";
      ctx.drawImage(bitmap, 0, 0, width, height);
      bitmap.close();
      for (let w = width, h = height; h >= 1; w /= 2, h /= 2) {
        if (w < width)
          ctx.drawImage(ctx.canvas, 0, 0, w * 2, h * 2, 0, 0, w, h);
        const level = ctx.getImageData(0, 0, w, h).data;
        bytes.set(level, offset);
        offset += level.length;
      }
    }),
  );
  return bytes;
}
