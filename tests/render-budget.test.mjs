import assert from "node:assert/strict";
import test from "node:test";
import { Pacing } from "../src/pacing.ts";

test("sustained GPU overruns react before a full sampling window", () => {
  for (const hz of [60, 120]) {
    const pacing = new Pacing();
    const budget = 1000 / hz;
    pacing.calibrate(Array(16).fill(budget));
    for (let i = 0; i < 8; i++) pacing.update(budget, budget * 1.2);
    assert.equal(pacing.scale, 0.87);
  }
});

test("missed refreshes work without timestamps but suspension and isolated spikes do not count", () => {
  const pacing = new Pacing();
  for (let i = 0; i < 10; i++) {
    pacing.update(500, 0);
    pacing.update(34, 24);
    pacing.update(17, 7);
  }
  assert.equal(pacing.scale, 1);
  pacing.restart();
  for (let i = 0; i < 8; i++) pacing.update(i % 2 ? 17 : 34, 0);
  assert.ok(pacing.scale < 1);
});
