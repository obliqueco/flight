import assert from "node:assert/strict";
import test from "node:test";
import { loopMotion } from "../src/audio.ts";

test("loop blends redistribute power smoothly without repeating on the sample period", () => {
  let seed = 173;
  const motion = loopMotion(
    () => (seed = (seed * 16807) % 2147483647) / 2147483647,
  );
  let prior = motion(0);
  const wraps = new Set();
  for (let i = 1; i <= 30 * 70; i++) {
    const mix = motion(i / 30);
    assert.ok(Math.abs(mix.main ** 2 + mix.alternate ** 2 - 1) < 1e-6);
    assert.ok(mix.gain >= 0.91 && mix.gain <= 1.09);
    assert.ok(Math.abs(mix.tone) <= 1);
    assert.ok(Math.abs(mix.alternate - prior.alternate) < 0.02);
    assert.ok(Math.abs(mix.tone - prior.tone) < 0.061);
    if (i % 210 === 0) wraps.add(mix.alternate.toFixed(3));
    prior = mix;
  }
  assert.ok(wraps.size >= 8);
});
