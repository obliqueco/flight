import assert from "node:assert/strict";
import test from "node:test";
import { jetMix, shockPressure } from "../src/audio.ts";

test("the shock is a bipolar N-wave that spreads and weakens with distance", () => {
  const wave = (mach, distance) => shockPressure(48000, 340, mach, distance);
  assert.equal(wave(1, 70).length, 0);
  const close = wave(1.2, 70);
  const far = wave(1.2, 1500);
  assert.ok(close.length < far.length && far.length < 4800);
  assert.ok(Math.max(...close) > 3 * Math.max(...far));
  assert.ok(close[40] > 0 && close.at(-41) < 0);
  assert.ok(Math.abs(close.reduce((sum, x) => sum + x, 0)) < 1e-6);
  assert.ok(close.every((x) => Math.abs(x) < 1));
});

test("distant jets keep a low rumble while the sharp exhaust fades faster", () => {
  const close = jetMix(65, 0.85, 0.8);
  const mid = jetMix(450, 0.85, 0.8);
  const far = jetMix(3000, 0.85, 0.8);
  assert.ok(close.roll > mid.roll && mid.roll > far.roll && far.roll > 0.02);
  assert.ok(far.rip / far.roll < 0.05 * (close.rip / close.roll));
  assert.ok(jetMix(7900, 0.85, 0).roll < 0.001);
  assert.equal(jetMix(8000, 1, 1).roll, 0);
});

test("the inlet leads the pass and loaded exhaust dominates the departure", () => {
  const front = jetMix(120, 1, -1);
  const back = jetMix(120, 1, 1);
  assert.ok(front.inlet > front.plume && front.inlet > back.inlet);
  assert.ok(back.plume > 3 * front.plume && back.rip > 3 * front.rip);
  assert.ok(back.rip > 4 * jetMix(120, 0.25, 1).rip);
  assert.ok(Object.values(jetMix(120, 0, 1)).every((v) => v === 0));
});
