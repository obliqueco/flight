import { defaults, presets, supportsRays, type Quality } from "./settings.ts";
import { timeModes } from "./daytime.ts";
import { weatherModes } from "./weather.ts";
import { isStart, type Action } from "./controls.ts";
import { waterReference } from "./water-reference.ts";

function timings(samples: number[]) {
  if (!samples.length) return { count: 0 };
  const sorted = [...samples].sort((a, b) => a - b);
  const percentile = (p: number) => sorted[Math.ceil(p * sorted.length) - 1];
  const mean = samples.reduce((a, b) => a + b, 0) / samples.length;
  return {
    count: samples.length,
    mean,
    min: sorted[0],
    median: percentile(0.5),
    p95: percentile(0.95),
    p99: percentile(0.99),
    max: sorted.at(-1),
  };
}

export function referenceFlight(search: string) {
  const query = new URLSearchParams(search);
  const terrain = query.get("reference");
  if (terrain !== "kalalau" && terrain !== "procedural") return;
  const last = Math.min(
    7200,
    Math.max(1, Math.floor(Number(query.get("frame")) || 480)),
  );
  const scene = query.get("scene") as Action;
  const water =
    terrain === "procedural" && !scene
      ? waterReference(query.get("water"))
      : undefined;
  const start = isStart(scene) ? scene : "coast";
  const quality = query.get("quality") as Quality;
  const adaptive = query.get("adaptive") === "1";
  const settings = {
    ...defaults,
    sound: false,
    enemies: false,
    rayTracing: query.get("rays") !== "0",
    quality: Object.hasOwn(presets, quality) ? quality : defaults.quality,
    weather:
      weatherModes.find((mode) => mode === query.get("weather")) ?? "Clear",
    time: timeModes.find((mode) => mode === query.get("time")) ?? "Day",
  };
  if (water) settings.weather = water.rain ? "Rain" : "Clear";
  const frames: number[] = [];
  const gpu: number[] = [];
  const scales: number[] = [];
  let warmup: Uint32Array;
  let frame = 0;
  let state = 0x7290b15;
  return {
    settings,
    start,
    adaptive,
    water,
    launch: start === "carrier" && query.get("launch") === "1",
    random() {
      state = (Math.imul(1664525, state) + 1013904223) >>> 0;
      return state / 4294967296;
    },
    async elevation() {
      if (terrain === "procedural") return new Uint8Array();
      const response = await fetch("./terrain/kalalau.u16");
      const data = new Uint8Array(await response.arrayBuffer());
      if (!response.ok || data.length !== 512 * 512 * 2)
        throw new Error("Cannot load Kalalau elevation");
      return data;
    },
    complete(
      ms: number,
      gpuMs: number,
      scale: number,
      renderer: { frameCounts(): Uint32Array },
    ) {
      frame++;
      if (frame === Math.min(60, last)) warmup = renderer.frameCounts();
      if (frame > 60) {
        frames.push(ms);
        scales.push(scale);
        if (gpuMs > 0) gpu.push(gpuMs);
      }
      if (frame < last) return false;
      const frameMs = timings(frames);
      const [submitted, tracingEnabled, tracedPlanes] = renderer
        .frameCounts()
        .map((count, index) => count - warmup[index]);
      console.info("Reference flight", {
        terrain,
        frame,
        start,
        water: water?.name,
        quality: settings.quality,
        rayTracing: settings.rayTracing && supportsRays(settings.quality),
        submitted,
        tracingEnabled,
        tracedPlanes,
        weather: settings.weather,
        time: settings.time,
        adaptive,
        fps: frameMs.mean ? 1000 / frameMs.mean : undefined,
        missed60: frames.filter((t) => t > 25).length,
        scale: timings(scales),
        frameMs,
        gpuMs: timings(gpu),
        gpuOverBudget: gpu.filter((t) => t > 1000 / 60).length,
      });
      return true;
    },
  };
}
