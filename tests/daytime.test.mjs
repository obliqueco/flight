import assert from "node:assert/strict";
import test from "node:test";
import { Clock, daytimeConfig, timeModes } from "../src/daytime.ts";

test("a day passes at the configured pace and wraps at sunrise", () => {
  const clock = new Clock();
  const { day, night, start } = daytimeConfig;
  let dark = 0;
  const steps = (day + night) * 60;
  for (let i = 0; i < steps; i++) {
    const before = clock.phase;
    clock.step(1 / 60);
    const moved = (clock.phase - before + 1) % 1;
    assert.ok(moved > 0 && moved < 0.0001);
    if (clock.phase >= 0.5) dark += 1 / 60;
  }
  assert.ok(Math.abs(dark - night) < 0.1);
  assert.ok(Math.abs(clock.phase - start) < 0.001);
});

test("a chosen time holds still until the cycle resumes", () => {
  const clock = new Clock();
  const phases = timeModes.slice(1).map((mode) => {
    clock.choose(mode);
    const { phase } = clock;
    clock.step(500);
    assert.equal(clock.phase, phase);
    return phase;
  });
  const lit = timeModes.filter((mode) => (clock.choose(mode), clock.dark));
  assert.deepEqual(lit, ["Night"]);
  assert.deepEqual(
    phases,
    [...phases].sort((a, b) => a - b),
  );
  clock.choose("Changing");
  clock.step(10);
  assert.ok(clock.phase > daytimeConfig.start);
});
