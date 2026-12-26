import assert from "node:assert/strict";
import test from "node:test";
import create from "../public/jsbsim/fdm.mjs";
import { flightCues, flightMix } from "../src/audio.ts";
import { Flight } from "../src/flight.ts";

const flight = new Flight(await create());
const runway = { track: () => false, groundHeight: () => 8 };

function advance(seconds, controls = []) {
  const axes = new Float32Array(5);
  axes.set(controls);
  for (let i = 0; i < seconds * 30; i++) flight.advance(1 / 30, axes, runway);
  return flightMix(flight, 0);
}

test("taxi gives way to faster pavement noise, then unloads on rotation", () => {
  flight.startRunway(8);
  const idle = advance(1).layers;
  assert.ok(idle.airfield.gain > 0 && idle.airfield.gain < idle.turbine.gain);
  assert.equal(idle.taxi.gain + idle.runway.gain + idle.scrub.gain, 0);
  const power = [0, 0, 0, 1];
  const taxi = advance(1.8, power).layers;
  assert.ok(taxi.taxi.gain > 0 && taxi.runway.gain === 0);
  const roll = advance(1.2, power).layers;
  assert.ok(roll.taxi.rate > taxi.taxi.rate);
  assert.ok(roll.taxi.gain > 0 && roll.runway.gain > 0);
  const fast = advance(5, power).layers;
  assert.equal(fast.taxi.gain + fast.airfield.gain, 0);
  assert.ok(
    fast.runway.gain > roll.runway.gain && fast.runway.rate > roll.runway.rate,
  );
  assert.ok(flightMix(flight, 4).layers.runway.gain > fast.runway.gain);
  const airborne = advance(1.7, [1]).layers;
  assert.ok(!flight.onGround && flight.gearPosition === 1);
  assert.equal(
    airborne.runway.gain + airborne.scrub.gain + airborne.taxi.gain,
    0,
  );
});

test("steering and actual brake pressure scrub moving tires, not parked ones", () => {
  flight.startRunway(8);
  advance(0.35, [0, 0, 0, 1]);
  const straight = advance(4).layers.scrub;
  const turn = advance(1, [0, 0, 1]).layers.scrub;
  assert.ok(turn.gain > straight.gain + 0.05);
  advance(1);
  const brakes = [0, 0, 0, -1, 1];
  assert.ok(advance(0.5, brakes).layers.scrub.gain > 0.05);
  assert.equal(advance(4, brakes).layers.scrub.gain, 0);
});

test("touchdown plays a single tire chirp and separate main and nose thumps", () => {
  flight.startRunway(8, true);
  let mix = advance(12);
  const cues = [];
  for (let i = 0; i < 120; i++) {
    const previous = mix;
    mix = advance(1 / 30);
    cues.push(...flightCues(previous, mix));
  }
  assert.deepEqual(
    cues.map((cue) => cue.name),
    ["strut", "chirp", "strut"],
  );
  assert.ok(cues[0].gain > cues[2].gain);
  assert.deepEqual(flightCues(mix, flightMix(flight, 4)), []);
});

test("burner ignition and gear latches trigger on transitions, not sustained states", () => {
  flight.reset();
  const dry = flightMix(flight, 0);
  const full = advance(2, [0, 0, 0, 1]);
  assert.ok(full.layers.intake.rate > dry.layers.intake.rate);
  assert.ok(full.layers.crackle.gain > 0);
  assert.equal(flightCues(dry, full)[0].name, "lightoff");
  assert.deepEqual(flightCues(full, advance(1)), []);
  flight.gearDown = true;
  const moving = advance(1);
  assert.ok(moving.layers.hydraulics.gain > 0);
  assert.equal(flightCues(full, moving)[0].name, "latch");
  const locked = advance(4.1);
  assert.equal(locked.layers.hydraulics.gain, 0);
  assert.equal(flightCues(moving, locked)[0].name, "latch");
});
