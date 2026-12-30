import {
  mipChains,
  packTerrain,
  streamBc7,
  type DetailTarget,
} from "@strata/engine";

const sets = ["rock_face_03", "aerial_grass_rock", "coast_sand_rocks_02"];
const maps = ["diff", "nor_gl", "arm"];

export async function loadMaterials() {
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
    "./materials/foam.webp",
  );
  const chains = await mipChains(
    layers.map(async (path) => {
      const response = await fetch(path);
      if (!response.ok) throw new Error("Missing texture " + path);
      return response.blob();
    }),
    1024,
  );
  return packTerrain(chains, layers.length, [2.2, 3.28, 6.7]);
}

export function loadJetMaterials(maps: Uint8Array[]) {
  return mipChains(
    maps.map((data) => new Blob([data.slice()], { type: "image/png" })),
    2048,
  );
}

export function streamDetail(
  engine: DetailTarget,
  signal: AbortSignal,
  redraw: () => void,
) {
  const layers = ["livery", "normal", "orm", "terrain", "ship"].map((name) => ({
    name,
    path: `./materials/${name}.bc7`,
  }));
  return streamBc7(engine, signal, redraw, layers, 3);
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
