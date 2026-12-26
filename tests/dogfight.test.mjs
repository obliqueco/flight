import assert from "node:assert/strict";
import test from "node:test";
import create from "../public/jsbsim/fdm.mjs";
import { Flight } from "../src/flight.ts";
import { actionFor } from "../src/controls.ts";
import { readWeapons, weaponFields } from "../src/weapons.ts";

const flight = new Flight(await create(), {
  north: 0,
  east: 0,
  wind20: 0,
  severity: 0,
});
const axes = new Float32Array(5);
const sky = { track: () => false };

test("the mouse flies the actual airframe through a bank without changing throttle", () => {
  flight.startAt(1600, 408);
  const throttle = flight.throttle;
  flight.aim = Float32Array.of(0.23, 0.06);
  for (let i = 0; i < 60; i++) flight.advance(1 / 60, axes, sky);
  assert.ok(flight.bank > 0.4 && flight.heading > 0.05 && flight.pitch > 0.02);
  for (let i = 0; i < 300; i++) flight.advance(1 / 60, axes, sky);
  assert.ok(Math.abs(flight.heading - 0.23) < 0.01);
  assert.ok(Math.abs(flight.pitch - 0.06) < 0.01);
  assert.equal(flight.throttle, throttle);
});

test("loss of integrity degrades control, then spins to impact until reset", () => {
  flight.startAt(1600, 408);
  let health = 30;
  const world = {
    integrity: () => health,
    track: (_, east, north, altitude) => altitude < 2,
  };
  const lever = Float32Array.of(0, 0, 0, 1, 0);
  for (let i = 0; i < 100; i++) flight.advance(1 / 60, lever, world);
  assert.ok(flight.throttle < 0.7 && flight.bank > 0.03);
  health = 0;
  const bank = flight.bank;
  for (let i = 0; i < 30; i++) flight.advance(1 / 60, lever, world);
  assert.ok(Math.abs(flight.bank - bank) > 1 && flight.climb < 0);
  assert.equal(flight.thrust, 0);
  for (let i = 0; i < 1200 && !flight.crashed; i++)
    flight.advance(1 / 60, lever, world);
  assert.ok(flight.crashed && flight.altitude < 2);
  flight.reset();
  assert.equal(flight.health, 100);
  assert.equal(flight.aim, undefined);
  assert.equal(flight.crashed, false);
});

test("combat cues retain callsigns and missile feedback with or without audio data", () => {
  assert.equal(actionFor({ code: "Digit4" }), "dogfight");
  assert.equal(actionFor({ code: "Digit5", ctrlKey: true }), "cannon");
  for (const prefix of [5, 80]) {
    const frame = new Float32Array(prefix + weaponFields);
    frame.set([88, 435, 0, 6, 0, 0, 0, 3, 1, 0.3, 0.7, 0, 0], prefix);
    frame.set([0.4, 0.5, 700, 52, 0.38, 0.4, 1, 0], prefix + 13 + 8);
    frame.set([1, 1, 3, 1, 0, 0.4, 0.5, 700, 1, 1, 3], frame.length - 22);
    const state = readWeapons(frame);
    assert.equal(state.health, 88);
    assert.equal(state.ammo, 435);
    assert.equal(state.contacts.length, 1);
    assert.ok(state.contacts[0].aligned && state.ready && state.airTarget);
    assert.equal(state.target, state.contacts[0].name);
    assert.equal(state.hitName, "Talon 1");
  }
});
