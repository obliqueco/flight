import assert from "node:assert/strict";
import test from "node:test";
import { Sky, weatherConfig } from "../src/weather.ts";

const outside = Float32Array.of(12000, 0, 4000, 6200, 0.8, 0);
const inside = Float32Array.of(500, 300, 4000, 6200, 0.6, 1);

function conditions(sky) {
  return [
    sky.cover,
    sky.peakRain,
    sky.storm,
    sky.rain,
    sky.gust,
    sky.driftNorth,
    sky.driftEast,
    sky.north,
    sky.east,
    sky.summit,
    sky.wet,
  ];
}

test("a growing isolated storm never creates widespread rain between cells", () => {
  const sky = new Sky(() => 1);
  sky.transitionTo("Storm");
  for (let i = 0; i < weatherConfig.presetBlend; i++) {
    sky.step(1, outside);
    assert.equal(sky.rain, 0);
    sky.sample(inside);
    assert.equal(sky.rain, sky.storm);
  }
});

test("retargeting a moving front preserves the air mass, even outside the storm", () => {
  const sky = new Sky(() => 1);
  sky.choose("Rain", outside);
  sky.transitionTo("Storm");
  sky.step(weatherConfig.presetBlend / 2, outside);
  assert.equal(sky.storm, 0.5);
  const before = conditions(sky);
  sky.transitionTo("Clear");
  sky.sample(outside);
  conditions(sky).forEach((v, i) => assert.ok(Math.abs(v - before[i]) < 1e-9));
  sky.step(weatherConfig.presetBlend, outside);
  assert.equal(sky.cover, 0);
  assert.equal(sky.storm, 0);
  assert.ok(sky.wet > 0);
});

test("in-flight choices use simulation time and rejoin the changing cycle smoothly", () => {
  for (const hz of [24, 60, 144]) {
    const sky = new Sky(() => 1);
    for (const mode of ["Storm", "Changing"]) {
      sky.transitionTo(mode);
      for (let i = 0; i <= weatherConfig.presetBlend * hz; i++) {
        const before = sky.cover;
        sky.step(1 / hz, inside);
        assert.ok(
          Math.abs(sky.cover - before) <= 1.5 / weatherConfig.presetBlend / hz,
        );
      }
      assert.equal(sky.cover, mode === "Storm" ? 1 : 0);
    }
    sky.step(weatherConfig.cycle[0][1] - weatherConfig.blend, inside);
    assert.ok(sky.cover < 0.001);
    sky.step(weatherConfig.blend, inside);
    assert.equal(sky.cover, weatherConfig.skies.overcast.cover);
  }
});
