import { defaults } from "./settings.ts";

export function referenceFlight(search: string) {
  const query = new URLSearchParams(search);
  const terrain = query.get("reference");
  if (terrain !== "kalalau" && terrain !== "procedural") return;
  const last = Math.min(480, Math.max(1, Number(query.get("frame")) || 480));
  const frames: number[] = [];
  const gpu: number[] = [];
  let frame = 0;
  return {
    settings: {
      ...defaults,
      sound: false,
      enemies: false,
      weather: "Clear" as const,
      time: "Day" as const,
    },
    async elevation() {
      if (terrain === "procedural") return new Uint8Array();
      const response = await fetch("./terrain/kalalau.u16");
      const data = new Uint8Array(await response.arrayBuffer());
      if (!response.ok || data.length !== 512 * 512 * 2)
        throw new Error("Cannot load Kalalau elevation");
      return data;
    },
    complete(ms: number, gpuMs: number) {
      frame++;
      if (frame > 60) {
        frames.push(ms);
        if (gpuMs > 0) gpu.push(gpuMs);
      }
      if (frame < last) return false;
      const timings = (samples: number[]) => {
        samples.sort((a, b) => a - b);
        return {
          count: samples.length,
          median: samples[Math.floor(samples.length * 0.5)],
          p95: samples[Math.floor(samples.length * 0.95)],
        };
      };
      console.info("Reference flight", {
        terrain,
        frame,
        frameMs: timings(frames),
        gpuMs: timings(gpu),
      });
      return true;
    },
  };
}
