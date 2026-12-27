import assert from "node:assert/strict";
import test from "node:test";
import { clicks, renderClick } from "../src/clicks.ts";

const peak = (samples) =>
  samples.reduce((max, v) => Math.max(max, Math.abs(v)), 0);

test("every interface click is short, audible and never clips", () => {
  for (const name of Object.keys(clicks)) {
    for (let take = 0; take < 20; take++) {
      const samples = renderClick(name);
      assert.ok(samples.every(Number.isFinite), name);
      assert.ok(samples.length <= 44100 * 0.08, name);
      assert.ok(peak(samples) > 0.1 && peak(samples) < 0.95, name);
    }
  }
});

test("starting a flight is the strongest sound and a slider tick the lightest", () => {
  const loudness = (name) => peak(renderClick(name));
  for (const name of ["tap", "back", "toggle"]) {
    assert.ok(loudness("launch") > loudness(name), name);
    assert.ok(loudness("tick") < loudness(name), name);
  }
});
