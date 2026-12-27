import assert from "node:assert/strict";
import test from "node:test";
import { Sky, rainAt, windAt } from "../src/weather.ts";

const cell = (east, north) => Float32Array.of(east, north, 4000, 5700);

test("a visible storm leaves clear air outside and a smooth band of rain and gusts inside", () => {
  const sky = new Sky();
  sky.choose("Storm", cell(0, 12000));
  assert.equal(sky.storm, 1);
  assert.equal(sky.rain, 0);
  assert.ok(Math.hypot(sky.north, sky.east) < 6);
  const drift = [sky.driftEast, sky.driftNorth];
  let previous = 0;
  for (let x = -6000; x <= 6000; x += 10) {
    sky.sample(cell(x, 0));
    assert.ok(Math.abs(sky.rain - previous) < 0.01);
    assert.deepEqual([sky.driftEast, sky.driftNorth], drift);
    if (x === 0) {
      assert.equal(sky.rain, 1);
      assert.equal(rainAt(sky.rain, 3000), 0);
      assert.ok(windAt(sky, 3000).gust > 5);
      assert.ok(windAt(sky, 6000).gust < 0.4);
    }
    previous = sky.rain;
  }
  assert.equal(sky.rain, 0);
  assert.equal(sky.gust, 0.3);
});

test("turning changes the bearing to a distant strike, not where it lands", () => {
  for (const heading of [0, 1, -2, 4]) {
    const sky = new Sky(() => 0.1);
    const target = cell(6800, -5700);
    sky.choose("Storm", target);
    const { offset, distance } = sky.step(3, target, heading);
    const x = Math.sin(heading + offset) * distance;
    const y = Math.cos(heading + offset) * distance;
    assert.ok(Math.hypot(x - target[0], y - target[1]) < 2400);
    assert.equal(sky.rain, 0);
  }
});

test("Rain remains available on the deck without waiting for a storm", () => {
  const sky = new Sky();
  sky.choose("Rain", cell(0, 12000));
  assert.equal(sky.rain, 0.5);
  assert.equal(sky.storm, 0);
  assert.equal(sky.step(10, cell(0, 0)), undefined);
  assert.equal(sky.rain, 0.5);
});
