import assert from "node:assert/strict";
import test from "node:test";
import { Pacing } from "../src/pacing.ts";

test("165 Hz distinguishes GPU costs that would fit at 120 Hz", () => {
  for (const hz of [120, 165]) {
    const pacing = new Pacing();
    const interval = 1000 / hz;
    pacing.calibrate(Array(20).fill(interval));
    for (let i = 0; i < 8; i++) pacing.update(interval, 7);
    assert.equal(pacing.scale, hz === 165 ? 0.87 : 1);
  }
});

test("a faster display overrides a slow startup without penalizing a light scene", () => {
  const pacing = new Pacing();
  pacing.calibrate(Array(20).fill(1000 / 60));
  for (let i = 0; i < 90; i++) pacing.update(1000 / 165, 5.8);
  assert.equal(pacing.highRefresh, true);
  assert.equal(pacing.scale, 1);
  for (let i = 0; i < 5; i++) pacing.update(2000 / 165, 0);
  assert.equal(pacing.scale, 0.87);
});
