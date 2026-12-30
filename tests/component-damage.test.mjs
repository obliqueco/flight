import assert from "node:assert/strict";
import test from "node:test";
import create from "../public/jsbsim/fdm.mjs";
import { Flight } from "../src/flight.ts";
import { bench, benchDamage } from "../src/sandbox.ts";

const flight = new Flight(await create(), {
  north: 0,
  east: 0,
  wind20: 0,
  severity: 0,
});

function run(faults, frames, roll = 0) {
  const axes = Float32Array.of(0, roll, 0, 0, 0);
  const world = { damage: () => benchDamage(faults), track: () => false };
  for (let i = 0; i < frames; i++) flight.advance(1 / 120, axes, world);
}

test("a tank puncture drains actual fuel until repaired", () => {
  flight.startAt(6000, 408);
  const initial = flight.fuelKg;
  run({ ...bench(), leak: 1 }, 240);
  const fuel = flight.fuelKg;
  assert.ok(initial - fuel > 16);
  run(bench(), 240);
  assert.ok(fuel - flight.fuelKg < 2);
  assert.equal(flight.faults, 0);
});

test("each jammed aileron reduces roll authority without killing an engine", () => {
  function bank(leftJam, rightJam) {
    flight.startAt(6000, 408);
    run({ ...bench(), leftJam, rightJam }, 90, 1);
    assert.equal(flight.engineDamage, 0);
    return flight.bank;
  }
  const normal = bank(0, 0);
  const both = bank(1, 1);
  for (const one of [bank(1, 0), bank(0, 1)]) {
    assert.ok(both < one && one < normal);
  }
});

test("failed nose gear removes support without retracting the mains", () => {
  flight.startRunway(10);
  run({ ...bench(), nose: 1 }, 240);
  assert.equal(flight.gearPosition, 1);
  assert.ok(flight.pitch < -0.1);
  flight.startRunway(10);
  run(bench(), 240);
  assert.ok(Math.abs(flight.pitch) < 0.02);
});
