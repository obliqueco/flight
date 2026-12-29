import { timeModes, type TimeMode } from "./daytime.ts";
import { weatherModes, type WeatherMode } from "./weather.ts";

export const presets = {
  "Ultra Low": {
    scale: 0.5,
    cloudWidth: 256,
    reflectionSteps: 0,
    probeHz: 4,
    raindrops: 2000,
  },
  Low: {
    scale: 0.65,
    cloudWidth: 384,
    reflectionSteps: 8,
    probeHz: 8,
    raindrops: 4000,
  },
  Medium: {
    scale: 0.8,
    cloudWidth: 512,
    reflectionSteps: 16,
    probeHz: 12,
    raindrops: 9000,
  },
  High: {
    scale: 1,
    cloudWidth: 640,
    reflectionSteps: 28,
    probeHz: 20,
    raindrops: 16000,
  },
  Ultra: {
    scale: 4 / 3,
    cloudWidth: 960,
    reflectionSteps: 40,
    probeHz: 30,
    raindrops: 24000,
  },
  Epic: {
    scale: 1.5,
    cloudWidth: 1152,
    reflectionSteps: 56,
    probeHz: 45,
    raindrops: 36000,
  },
};

export type Quality = keyof typeof presets;
export function supportsRays(quality: Quality) {
  return presets[quality].reflectionSteps >= 16;
}

export const defaults = {
  quality: "High" as Quality,
  rayTracing: true,
  sound: true,
  volume: 100,
  markers: true,
  invertPitch: false,
  showFps: false,
  armed: true,
  enemies: true,
  weather: "Changing" as WeatherMode,
  time: "Changing" as TimeMode,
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
    if (timeModes.includes(saved.time)) settings.time = saved.time;
    if (weatherModes.includes(saved.weather)) settings.weather = saved.weather;
    for (const key of [
      "rayTracing",
      "sound",
      "markers",
      "invertPitch",
      "showFps",
      "armed",
      "enemies",
    ] as const) {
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
  const presetScale = native * presets[quality].scale;
  const target =
    quality === "Ultra" || quality === "Epic"
      ? Math.max(
          presetScale,
          Math.min(pixelRatio, Math.sqrt(8_294_400 / (width * height))),
        )
      : presetScale;
  const scale = Math.min(target, 8192 / Math.max(width, height));
  return {
    width: Math.max(1, Math.round(width * scale)),
    height: Math.max(1, Math.round(height * scale)),
  };
}
