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

export function loadCarrierMaterials(maps: Uint8Array[]) {
  const layers = maps.map(
    (data) => new Blob([data.slice()], { type: "image/jpeg" }),
  );
  return Promise.all([
    mipChains(layers.slice(0, 1), 4096, 1024),
    mipChains(layers.slice(1, 3), 4096, 1024),
    mipChains(layers.slice(3, 6), 2048, 512),
    mipChains(layers.slice(6), 1024),
  ]);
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
