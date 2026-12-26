export const presets = {
  "Ultra Low": { scale: 0.5, cloudWidth: 256, reflectionSteps: 0, probeHz: 4 },
  Low: { scale: 0.65, cloudWidth: 384, reflectionSteps: 8, probeHz: 8 },
  Medium: { scale: 0.8, cloudWidth: 512, reflectionSteps: 16, probeHz: 12 },
  High: { scale: 1, cloudWidth: 640, reflectionSteps: 28, probeHz: 20 },
  Ultra: { scale: 4 / 3, cloudWidth: 960, reflectionSteps: 40, probeHz: 30 },
};

export type Quality = keyof typeof presets;
export const defaults = {
  quality: "High" as Quality,
  sound: true,
  volume: 100,
  markers: true,
  invertPitch: false,
  showFps: false,
  armed: true,
};

const storageKey = "vector.settings";

export function loadSettings() {
  const settings = { ...defaults };
  try {
    const saved = JSON.parse(localStorage.getItem(storageKey) ?? "null");
    if (!saved) return settings;
    if (
      typeof saved.quality === "string" &&
      Object.hasOwn(presets, saved.quality)
    )
      settings.quality = saved.quality;
    if (
      Number.isInteger(saved.volume) &&
      saved.volume > 0 &&
      saved.volume <= 100
    )
      settings.volume = saved.volume;
    for (const key of ["sound", "markers", "invertPitch", "showFps", "armed"] as const) {
      if (typeof saved[key] === "boolean") settings[key] = saved[key];
    }
  } catch {
    return settings;
  }
  return settings;
}

export function saveSettings(settings: typeof defaults) {
  try {
    localStorage.setItem(storageKey, JSON.stringify(settings));
    return true;
  } catch {
    return false;
  }
}

export function renderSize(
  width: number,
  height: number,
  pixelRatio: number,
  quality: Quality,
) {
  const native = Math.min(pixelRatio, Math.sqrt(2_100_000 / (width * height)));
  const scale = Math.min(
    native * presets[quality].scale,
    8192 / Math.max(width, height),
  );
  return {
    width: Math.max(1, Math.round(width * scale)),
    height: Math.max(1, Math.round(height * scale)),
  };
}
