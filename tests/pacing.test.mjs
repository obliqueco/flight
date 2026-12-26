import assert from "node:assert/strict";
import test from "node:test";
import { Pacing } from "../src/pacing.ts";

const run = (pacing, cost, refresh = 1000 / 60, frames = 4000) => {
  for (let i = 0; i < frames; i++) {
    const gpu = cost(pacing.scale);
    pacing.update(Math.ceil(gpu / refresh) * refresh, gpu);
  }
};

test("missed frames lower the render scale and clear skies restore it", () => {
  const pacing = new Pacing();
  const heavy = (scale) => 5 + 14 * scale * scale;
  run(pacing, heavy, undefined, 300);
  assert.ok(pacing.scale >= 0.6 && pacing.scale < 1);
  assert.ok(heavy(pacing.scale) <= 1000 / 60);
  run(pacing, () => 4);
  assert.equal(pacing.scale, 1);
});

test("a busy GPU that meets the refresh keeps full resolution", () => {
  const pacing = new Pacing();
  run(pacing, () => 15.5);
  assert.equal(pacing.scale, 1);
});

test("slow scripts do not lower resolution", () => {
  const pacing = new Pacing();
  for (let i = 0; i < 1000; i++) pacing.update(33, 3);
  assert.equal(pacing.scale, 1);
});

test("a 120 Hz display tightens the budget", () => {
  const pacing = new Pacing();
  pacing.calibrate(Array(20).fill(1000 / 120));
  run(pacing, (scale) => 10 * scale * scale, 1000 / 120, 300);
  assert.ok(pacing.scale < 1);
});
