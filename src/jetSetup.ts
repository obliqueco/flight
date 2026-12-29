import type { flightConfig } from "./flight.ts";

export const groups = {
  Propulsion: [
    ["milthrust", "Dry thrust · lbf", 17800, 5000, 50000],
    ["maxthrust", "Max thrust · lbf", 29000, 5000, 80000],
    ["tsfc", "Dry fuel rate · lb/lbf/h", 0.74, 0.1, 4],
    ["atsfc", "Burner fuel rate · lb/lbf/h", 2.05, 0.1, 6],
  ],
  Airframe: [
    ["emptywt", "Empty weight · lb", 17400, 9000, 35000],
    ["wingarea", "Wing area · ft²", 300, 150, 600],
    ["ixx", "Roll inertia · slug ft²", 9496, 5000, 20000],
    ["iyy", "Pitch inertia · slug ft²", 55814, 28000, 120000],
    ["izz", "Yaw inertia · slug ft²", 63100, 32000, 130000],
  ],
  Controls: [
    ["speedLimitKts", "Speed limit · KTAS", 0, 0, 1800],
    ["throttlePerSecond", "Throttle travel / s", 0.4, 0.05, 5],
    ["pitch", "Pitch authority", 1, 0, 1],
    ["roll", "Roll authority", 0.65, 0, 1],
    ["rudder", "Rudder authority", 0.65, 0, 1],
    ["centerSensitivity", "Stick sensitivity", 0.55, 0, 1],
    ["stickTravelSeconds", "Stick travel · s", 0.1, 0.01, 2],
    ["stickReleaseSeconds", "Stick return · s", 0.075, 0.01, 2],
  ],
} as const;

const fields = Object.values(groups).flat();
export const defaults = Object.fromEntries(
  fields.map(([key, , value]) => [key, value]),
);
const storageKey = "vector.dev.jet.v1";

export function restore() {
  try {
    const saved = JSON.parse(sessionStorage.getItem(storageKey) ?? "null");
    if (
      saved &&
      fields.every(
        ([key, , , min, max]) =>
          Number.isFinite(saved[key]) && saved[key] >= min && saved[key] <= max,
      ) &&
      saved.maxthrust >= saved.milthrust
    )
      return saved;
  } catch {}
}

export function applySetup(
  values: Record<string, number>,
  config: typeof flightConfig,
) {
  for (const [key] of groups.Controls) config[key] = values[key];
  config.ratedThrustLbf = values.maxthrust;
  try {
    sessionStorage.setItem(storageKey, JSON.stringify(values));
  } catch {}
}

interface ModelFS {
  FS_unlink(path: string): void;
  FS_createDataFile(
    dir: string,
    name: string,
    data: Uint8Array,
    read: boolean,
    write: boolean,
  ): void;
}

export async function configureModel(
  module: ModelFS,
  active: Record<string, number>,
) {
  for (const [dir, name, params] of [
    ["/engine", "F100-PW-229.xml", groups.Propulsion],
    ["/aircraft/f16", "f16.xml", groups.Airframe],
  ] as const) {
    if (!params.some(([key]) => active[key] !== defaults[key])) continue;
    const path = `${dir}/${name}`;
    const response = await fetch(`./jsbsim${path}`);
    if (!response.ok) throw new Error(`Cannot load ${path}`);
    let xml = await response.text();
    for (const [key] of params) {
      const tag = new RegExp(`(<${key}\\b[^>]*>)[^<]*(</${key}>)`);
      if (!tag.test(xml)) throw new Error(`Missing ${key} in ${path}`);
      xml = xml.replace(tag, (_, open, close) => open + active[key] + close);
    }
    module.FS_unlink(path);
    module.FS_createDataFile(
      dir,
      name,
      new TextEncoder().encode(xml),
      true,
      true,
    );
  }
}
