import assert from "node:assert/strict";
import test from "node:test";
import create from "../public/jsbsim/fdm.mjs";
import { thunderMix } from "../src/audio.ts";
import { Flight } from "../src/flight.ts";
import {
  Gusts,
  Sky,
  rainAt,
  windAt,
  weatherConfig,
  weatherModes,
} from "../src/weather.ts";

// A small repeatable generator, so gusts and lightning never make this flaky.
function dice(seed = 7) {
  return () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 2 ** 32;
  };
}

test("the cycle passes through every sky without a jump and returns to clear", () => {
  const sky = new Sky(dice());
  const total = weatherConfig.cycle.reduce((sum, [, s]) => sum + s, 0);
  const seen = new Set();
  let strikes = 0;
  let last = { ...sky };
  for (let i = 0; i < total * 60; i++) {
    const strike = sky.step(1 / 60);
    for (const key of ["cover", "rain", "wet"]) {
      assert.ok(sky[key] >= 0 && sky[key] <= 1);
      assert.ok(Math.abs(sky[key] - last[key]) < 0.005);
    }
    assert.ok(Math.hypot(sky.north - last.north, sky.east - last.east) < 0.05);
    if (strike) {
      strikes++;
      assert.ok(sky.cover > 0.86);
      assert.ok(strike.distance >= weatherConfig.strikes.near);
      assert.ok(Math.abs(strike.offset) <= Math.PI);
    }
    seen.add(sky.name);
    last = { ...sky };
  }
  assert.deepEqual([...seen].sort(), ["clear", "overcast", "rain", "storm"]);
  assert.ok(strikes > 5 && strikes < 40);
  assert.equal(sky.cover, 0);
});

test("a chosen sky applies at once, and surfaces dry only after the rain stops", () => {
  const sky = new Sky(dice());
  const wind = weatherModes.slice(1).map((mode) => {
    sky.choose(mode);
    const { cover } = weatherConfig.skies[mode.toLowerCase()];
    assert.equal(sky.cover, cover);
    return Math.hypot(sky.north, sky.east);
  });
  assert.deepEqual(
    wind,
    [...wind].sort((a, b) => a - b),
  );
  assert.ok(wind[3] > 20);
  assert.equal(sky.wet, 1);
  sky.step(60);
  assert.equal(sky.cover, 1);
  sky.choose("Clear");
  assert.equal(sky.wet, 0);
});

test("gusts keep unit strength at any time scale", () => {
  for (const seconds of [1, 4]) {
    const gusts = new Gusts(dice());
    let square = 0;
    const n = 400000;
    for (let i = 0; i < n; i++) square += gusts.step(1 / 120, seconds)[0] ** 2;
    const deviation = Math.sqrt(square / n);
    assert.ok(deviation > 0.8 && deviation < 1.2, `${deviation}`);
  }
});

test("a storm shakes a trimmed jet far more than clear air but leaves it flyable", async () => {
  const module = await create();
  const fly = (mode, feet = 3000, knots = 408) => {
    const flight = new Flight(module);
    const sky = new Sky(dice());
    sky.choose(mode);
    flight.sky = sky;
    flight.startAt(feet, knots);
    flight.aim = Float32Array.of(flight.heading, flight.pitch);
    let rough = 0;
    let peak = 0;
    for (let i = 0; i < 40 * 120; i++) {
      flight.advance(1 / 120, new Float32Array(5), { track: () => false });
      rough += (flight.load - 1) ** 2;
      peak = Math.max(peak, Math.abs(flight.load - 1));
      assert.ok(Math.abs(flight.bank) < 0.6);
    }
    assert.ok(Math.abs(flight.altitude - feet * 0.3048) < 350);
    return { rough, peak };
  };
  const calm = fly("Clear");
  const storm = fly("Storm");
  const above = fly("Storm", 12000, 520);
  assert.ok(above.peak < 0.15 && above.rough < storm.rough / 50);
  const sky = new Sky(dice());
  sky.choose("Storm");
  const speed = (altitude) => {
    const { north, east } = windAt(sky, altitude);
    return Math.hypot(north, east);
  };
  assert.ok(speed(500) > 20 && Math.abs(speed(3600) - 5) < 0.01);
  assert.ok(storm.rough > 4 * calm.rough);
  assert.ok(storm.peak > 0.3 && storm.peak < 4);
});

test("wind builds up gently over a parked jet and holds it on the deck", async () => {
  const flight = new Flight(await create());
  flight.sky = new Sky(dice());
  flight.sky.choose("Storm");
  flight.startCarrier(20);
  assert.equal(flight.windNorth, 0);
  for (let i = 0; i < 20 * 120; i++)
    flight.advance(1 / 120, new Float32Array(5), {
      groundHeight: () => 20,
      track: () => false,
    });
  assert.ok(Math.hypot(flight.windNorth, flight.windEast) > 5);
  assert.equal(flight.deck, "ready");
  assert.ok(flight.groundSpeed < 1);
  assert.ok(Math.abs(flight.bank) < 0.1);
});

test("thunder arrives later, quieter and duller with distance, and rain stops above the clouds", () => {
  const near = thunderMix(1400);
  const far = thunderMix(7000);
  assert.ok(near.delay > 4 && near.delay < 4.3);
  assert.ok(far.delay > 20 && far.gain < near.gain);
  assert.ok(far.cutoff < near.cutoff && far.crack < 0.01);
  const high = thunderMix(1400, 9000);
  assert.ok(near.gain < 0.25 && high.gain < near.gain / 10);
  assert.ok(high.crack < 0.01);
  assert.equal(rainAt(1, 100), 1);
  assert.ok(rainAt(1, 1200) > 0 && rainAt(1, 1200) < 1);
  assert.equal(rainAt(1, 3000), 0);
});

test("held climbs settle at every height instead of swinging the nose", async () => {
  const module = await create();
  for (const [feet, knots] of [
    [3000, 408],
    [10000, 520],
    [20000, 520],
    [30000, 520],
  ])
    for (const climb of [0.1, 0.2, 0.25, 0.3, 0.45]) {
      const flight = new Flight(module);
      flight.sky = { north: -5, east: 0, gust: 0 };
      flight.startAt(feet, knots);
      const target = flight.pitch + climb;
      flight.aim = Float32Array.of(flight.heading, target);
      const axes = Float32Array.of(0, 0, 0, 1, 0);
      let last = flight.pitch;
      let swing = 0;
      for (let i = 0; i < 14 * 120; i++) {
        flight.advance(1 / 120, axes, { track: () => false });
        const rate = Math.abs(flight.pitch - last) * 120;
        if (i > 9 * 120) swing = Math.max(swing, rate);
        last = flight.pitch;
        assert.ok(flight.pitch < target + 0.05);
      }
      assert.ok(swing < 0.05, `${feet} ft, ${climb} rad: ${swing} rad/s`);
    }
});

test("supersonic turns settle instead of tumbling, even in a storm", async () => {
  const module = await create();
  const axes = Float32Array.of(0, 0, 0, 1, 0);
  const world = { track: () => false };
  for (const [feet, knots, turn, climb, mode] of [
    [17600, 820, -0.26, 0.12, "Clear"],
    [17600, 920, -0.26, 0.12, "Clear"],
    [17600, 920, 0.5, -0.3, "Clear"],
    [25000, 960, -0.26, 0.12, "Clear"],
    [10000, 820, -0.26, 0, "Clear"],
    [10000, 820, 0.7, 0.15, "Clear"],
    [5000, 750, -0.26, 0.12, "Storm"],
  ]) {
    const flight = new Flight(module);
    flight.sky = new Sky(dice());
    flight.sky.choose(mode);
    flight.gusts = new Gusts(dice());
    flight.startAt(feet, 520);
    flight.aim = Float32Array.of(flight.heading, 0);
    for (let i = 0; i < 120 * 120 && flight.knots < knots; i++) {
      const low = (feet * 0.3048 - flight.altitude) / 1500;
      flight.aim[1] = Math.max(-0.2, Math.min(0.2, low));
      flight.advance(1 / 120, axes, world);
    }
    assert.ok(flight.knots >= knots);
    flight.aim[0] = flight.heading + turn;
    flight.aim[1] = flight.pitch + climb;
    let reversals = 0;
    let side = 0;
    for (let i = 0; i < 9 * 120; i++) {
      flight.advance(1 / 120, axes, world);
      assert.ok(Math.abs(flight.beta) < 0.05, `${feet} ft ${knots} kt slip`);
      assert.ok(flight.load > -3 && flight.load < 10.5, `${flight.load} g`);
      if (Math.abs(flight.rollRate) > 0.2) {
        if (flight.rollRate * side < 0) reversals++;
        side = flight.rollRate;
      }
    }
    assert.ok(reversals < 6, `${feet} ft ${knots} kt: ${reversals} reversals`);
    const left = Math.sin(flight.aim[0] - flight.heading);
    assert.ok(
      Math.abs(left) < 0.12,
      `${feet} ft ${knots} kt: ${left} rad left`,
    );
  }
});
