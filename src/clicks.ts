// Synthesized interface clicks. The helpers and recipes come from
// https://github.com/TheoSlater/click-generator (src/core/helpers.ts and
// src/presets.ts), called directly instead of compiled from text.
import { listeningSpace } from "./listening-space.ts";

const sampleRate = 44100;

const noise = () => Math.random() * 2 - 1;
const sine = (freq: number, t: number) => Math.sin(2 * Math.PI * freq * t);
const expDecay = (i: number, k: number) => Math.exp(-i / k);

function bandpass(data: Float32Array<ArrayBuffer>, freq: number, q: number) {
  const w0 = (2 * Math.PI * freq) / sampleRate;
  const alpha = Math.sin(w0) / (2 * q);
  const a0 = 1 + alpha;
  let x1 = 0;
  let x2 = 0;
  let y1 = 0;
  let y2 = 0;
  for (let i = 0; i < data.length; i++) {
    const x = data[i];
    const y =
      (alpha * (x - x2) + 2 * Math.cos(w0) * y1 - (1 - alpha) * y2) / a0;
    x2 = x1;
    x1 = x;
    y2 = y1;
    y1 = y;
    data[i] = y;
  }
  return data;
}

function shape(seconds: number, sample: (i: number, length: number) => number) {
  const length = Math.floor(sampleRate * seconds);
  return Float32Array.from({ length }, (_, i) => sample(i, length));
}

const recipes = {
  classicHaptic: (intensity: number) =>
    bandpass(
      shape(0.004, (i) => noise() * expDecay(i, 25)),
      2000 + intensity * 2000,
      8,
    ),
  softTap: (intensity: number) =>
    bandpass(
      shape(0.03, (i, length) => noise() * expDecay(i, 40) * (1 - i / length)),
      600 + intensity * 400,
      1.2,
    ),
  sharpSnap: (intensity: number) =>
    bandpass(
      shape(0.002, (i) => noise() * expDecay(i, 8)),
      3000 + intensity * 3000,
      10,
    ),
  mechanical: (intensity: number) =>
    bandpass(
      shape(
        0.015,
        (i, length) => noise() * expDecay(i, 10) * (i < length * 0.2 ? 1 : 0.4),
      ),
      1200 + intensity * 1800,
      2,
    ),
  subThump: (intensity: number) =>
    bandpass(
      shape(
        0.08,
        (i) =>
          sine(120 + intensity * 60, i / sampleRate) *
          expDecay(i, 800) *
          intensity,
      ),
      100 + intensity * 200,
      1,
    ),
};

type Layer = { recipe: keyof typeof recipes; intensity: number; gain: number };

// Recipes differ widely in level, so each layer is normalized before its gain.
export const clicks = {
  tap: [{ recipe: "mechanical", intensity: 0.5, gain: 0.32 }],
  back: [{ recipe: "softTap", intensity: 0.4, gain: 0.32 }],
  toggle: [{ recipe: "classicHaptic", intensity: 0.8, gain: 0.26 }],
  tick: [{ recipe: "sharpSnap", intensity: 0.3, gain: 0.14 }],
  launch: [
    { recipe: "subThump", intensity: 1, gain: 0.6 },
    { recipe: "mechanical", intensity: 0.8, gain: 0.3 },
  ],
} as const satisfies Record<string, readonly Layer[]>;
export type Click = keyof typeof clicks;

// Each take has its own noise, so repeated clicks do not sound identical.
const takes = 4;
const minGapSeconds = 0.035;

export function renderClick(name: Click) {
  const layers = clicks[name].map(({ recipe, intensity, gain }) => {
    const data = recipes[recipe](intensity);
    const peak = data.reduce((max, v) => Math.max(max, Math.abs(v)), 0);
    return data.map((v) => (v * gain) / (peak || 1));
  });
  const length = Math.max(...layers.map((layer) => layer.length));
  return Float32Array.from({ length }, (_, i) =>
    layers.reduce((sum, layer) => sum + (layer[i] ?? 0), 0),
  );
}

/** The sound for a clicked element, if it is a control. */
export function clickFor(target: EventTarget | null): Click | undefined {
  const control =
    target instanceof Element && target.closest("button, input, a");
  // Sliders tick as they move instead.
  if (!control || control.matches("[type=range]")) return;
  if (control.matches("input, [aria-pressed]")) return "toggle";
  return control.matches(".back, .close") ? "back" : "tap";
}

/** Plays clicks on its own context: the flight mix is suspended in menus. */
export class ClickPlayer {
  private context?: AudioContext;
  private speakers?: GainNode;
  private buffers = new Map<Click, AudioBuffer[]>();
  private last = -Infinity;

  play(name: Click, volume: number) {
    const now = performance.now() / 1000;
    if (!volume || now - this.last < minGapSeconds) return;
    this.last = now;
    const ctx = (this.context ??= new AudioContext({
      latencyHint: "interactive",
    }));
    let buffers = this.buffers.get(name);
    if (!buffers) {
      buffers = Array.from({ length: takes }, () => {
        const samples = renderClick(name);
        const buffer = ctx.createBuffer(1, samples.length, sampleRate);
        buffer.copyToChannel(samples, 0);
        return buffer;
      });
      this.buffers.set(name, buffers);
    }
    // Rejects only if the browser still wants a gesture or the page is closing.
    if (ctx.state !== "running") void ctx.resume().catch(() => {});
    const source = new AudioBufferSourceNode(ctx, {
      buffer: buffers[Math.floor(Math.random() * takes)],
    });
    this.speakers ??= listeningSpace(ctx, ctx.destination, "interface");
    source.connect(new GainNode(ctx, { gain: volume })).connect(this.speakers);
    source.start();
  }

  close() {
    void this.context?.close();
    this.context = undefined;
    this.speakers = undefined;
    this.buffers.clear();
  }
}
