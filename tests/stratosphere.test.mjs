import assert from "node:assert/strict";
import test from "node:test";
import create from "../public/jsbsim/fdm.mjs";
import { Flight } from "../src/flight.ts";
import { flightMix } from "../src/audio.ts";

test("a zoom climb cuts fuel, windmills, then relights on descent", async () => {
  const jet = new Flight(await create(), { north: 0, east: 0, wind20: 0, severity: 0 });
  const sky = { track: () => false };
  jet.reset(true);
  const wind = () => flightMix(jet, 1).layers.wind.gain;
  const cruiseWind = wind();
  const states = new Set();
  for (let i = 0; i < 171 * 60; i++) {
    const target = i < 97 * 60 ? 0.65 : -0.6;
    const pitch = i < 45 * 60 ? 0 : Math.max(-0.2, Math.min(0.45, target - jet.pitch));
    jet.advance(1 / 60, [pitch, 0, 0, 1], sky);
    states.add(jet.ignition);
    if (i === 105 * 60) {
      assert.equal(jet.ignition, "flameout");
      assert.equal(jet.thrust, 0);
      assert.equal(jet.pose[7], 0);
      assert.equal(jet.pose[11], 0);
      assert.ok(jet.coreRpm > 0 && jet.coreRpm < 15);
      assert.ok(wind() < cruiseWind / 2);
    }
    if (i === 130 * 60) {
      assert.ok(jet.altitude < 18000);
      assert.equal(jet.ignition, "flameout");
    }
  }
  assert.deepEqual([...states], ["normal", "flameout", "relighting"]);
  assert.equal(jet.ignition, "normal");
  assert.ok(jet.thrust > 10000 && jet.coreRpm > 90);
});
