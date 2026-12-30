import assert from "node:assert/strict";
import test from "node:test";
import create from "../public/jsbsim/fdm.mjs";
import { flightCues, flightMix, weatherLevels } from "../src/audio.ts";
import { Flight } from "../src/flight.ts";

test("damage strikes once on worsening, not while steady or repaired", async () => {
  const flight = new Flight(await create());
  flight.reset();
  const clean = flightMix(flight, 0);
  for (const field of ["health", "engineDamage", "leftWing"]) {
    flight.reset();
    flight[field] = field === "health" ? 70 : 2;
    const hit = flightMix(flight, 0);
    const strikes = (a, b) =>
      flightCues(a, b).filter((c) => c.name === "strike").length;
    assert.equal(strikes(clean, hit), 1, field);
    assert.equal(strikes(hit, hit), 0);
    assert.equal(strikes(hit, clean), 0);
  }
});

test("weather follows exposure, altitude and water beneath the listener", () => {
  const calm = weatherLevels(0, 0, 0, 0, false, false);
  assert.deepEqual(calm, { rain: 0, gust: 0, swell: 0, spray: 0 });
  const sea = weatherLevels(22, 1, 5, 150, false, true);
  const cabin = weatherLevels(22, 1, 5, 150, true, true);
  const high = weatherLevels(22, 1, 16000, 150, false, true);
  const land = weatherLevels(22, 1, 5, 150, false, false);
  for (const key of Object.keys(sea)) assert.ok(sea[key] > cabin[key]);
  assert.equal(high.rain, 0);
  assert.ok(high.swell < sea.swell / 1000);
  assert.equal(land.spray, 0);
  assert.equal(land.swell, 0);
});
