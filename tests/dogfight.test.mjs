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

function damagedFlight(damage, altitudeFt = 1600) {
  flight.startAt(altitudeFt, 408);
  flight.aim = Float32Array.of(flight.heading, flight.pitch);
  return {
    damage: () => damage,
    integrity: () => 0,
    track: (_, east, north, altitude) => altitude <= 2,
  };
}

test("zero integrity never overrides controls or forces a crash", () => {
  const world = damagedFlight(0);
  const turn = Float32Array.of(0, 0, 1, 0, 0);
  for (let i = 0; i < 120; i++) flight.advance(1 / 120, turn, world);
  assert.ok(flight.bank > 0.5 && flight.thrust > 0);
  assert.equal(flight.crashed, false);
  assert.equal(flight.health, 0);
});

test("a cut engine stays off under power while the jet glides and steers", () => {
  const world = damagedFlight(3 << 16);
  const power = Float32Array.of(0, 0, 0, 1, 0);
  const start = flight.altitude;
  flight.aim[0] += 0.08;
  for (let i = 0; i < 2400; i++) flight.advance(1 / 120, power, world);
  assert.equal(flight.thrust, 0);
  assert.ok(flight.heading > 0.04 && flight.heading < 0.15);
  assert.ok(flight.altitude < start && flight.altitude > start * 0.65);
  assert.ok(flight.knots > 250 && !flight.crashed);
  flight.reset();
  assert.equal(flight.engineDamage, 0);
  assert.equal(flight.health, 100);
  assert.equal(flight.aim, undefined);
});

test("a missing panel rolls toward the damaged side and leaves recovery authority", () => {
  for (const side of [-1, 1]) {
    const world = damagedFlight(side < 0 ? 4 : 4 << 8);
    for (let i = 0; i < 600; i++) flight.advance(1 / 120, axes, world);
    assert.ok(flight.bank * side > 0.1);
    const counter = Float32Array.of(0, -side, 0, 1, 0);
    for (let i = 0; i < 120; i++) flight.advance(1 / 120, counter, world);
    assert.ok(flight.bank * side < 0);
    assert.ok(!flight.crashed && flight.altitude > 350);
  }
});

test("losing both wings descends to actual contact, with more time from higher up", () => {
  function untilContact(feet) {
    const world = damagedFlight(4 | (4 << 8), feet);
    let steps = 0;
    while (!flight.crashed && steps < 3600) {
      flight.advance(1 / 120, axes, world);
      steps++;
    }
    assert.ok(flight.crashed && flight.altitude <= 2 && flight.climb < -20);
    return steps;
  }
  const low = untilContact(1600);
  assert.ok(low > 600 && untilContact(3200) > low);
  flight.reset();
  assert.equal(flight.leftWing + flight.rightWing, 0);
  assert.equal(flight.crashed, false);
});

test("a jet with no wings has too little roll control to stay level", () => {
  function rock(damage) {
    const world = damagedFlight(damage, 6000);
    // A small knock, as a gust would give.
    const knock = Float32Array.of(0, 1, 0, 1, 0);
    for (let i = 0; i < 240; i++) flight.advance(1 / 120, knock, world);
    const power = Float32Array.of(0, 0, 0, 1, 0);
    let bank = 0;
    for (let i = 0; i < 2400 && !flight.crashed; i++) {
      flight.advance(1 / 120, power, world);
      if (i > 600) bank = Math.max(bank, Math.abs(flight.bank));
    }
    return { bank, altitude: flight.altitude };
  }
  const whole = rock(0);
  const torn = rock(4 | (4 << 8));
  assert.ok(whole.bank < 0.05, `${whole.bank}`);
  assert.ok(torn.bank > 0.25, `${torn.bank}`);
  assert.ok(torn.altitude < whole.altitude - 800);
});

test("one wing flies fast but rolls away near normal landing speeds", () => {
  function slowest(damage) {
    const world = damagedFlight(damage, 6000);
    const start = flight.altitude;
    for (let i = 0; i < 600; i++) flight.advance(1 / 120, axes, world);
    assert.ok(Math.abs(flight.bank) < 0.6, "holds at speed");
    const idle = Float32Array.of(0, 0, 0, -1, 0);
    for (let i = 0; i < 9600 && flight.knots > 190; i++) {
      const climb = (start - flight.altitude) / 800 + flight.alpha;
      flight.aim[1] = Math.max(-0.1, Math.min(0.25, climb));
      flight.advance(1 / 120, idle, world);
      if (Math.abs(flight.bank) > 1.3) break;
    }
    return flight.knots;
  }
  assert.ok(slowest(0) <= 190);
  for (const damage of [4, 4 << 8]) {
    const knots = slowest(damage);
    assert.ok(knots > 240 && knots < 310, `${knots} kt`);
  }
});

test("combat cues retain callsigns and missile feedback with or without audio data", () => {
  assert.equal(actionFor({ code: "Digit4" }), "dogfight");
  assert.equal(actionFor({ code: "Digit5", ctrlKey: true }), "cannon");
  for (const prefix of [5, 80]) {
    const frame = new Float32Array(prefix + weaponFields);
    const combat = prefix + 8;
    frame.set([5, 8, 0, 2, 0.5, 1, 2], prefix);
    frame.set([88, 435, 0, 6, 0, 0, 0, 3, 1, 0.3, 0.7, 0, 0], combat);
    frame.set([0.4, 0.5, 700, 52, 0.38, 0.4, 1, 0], combat + 13 + 8);
    frame.set([1, 1, 5, 1, 0, 0.4, 0.5, 700, 1, 1, 5], frame.length - 22);
    const state = readWeapons(frame);
    assert.deepEqual([state.flares, state.chaff], [5, 8]);
    assert.equal(state.job, "Loading missiles");
    assert.equal(state.health, 88);
    assert.equal(state.ammo, 435);
    assert.equal(state.contacts.length, 1);
    assert.ok(state.contacts[0].aligned && state.ready && state.airTarget);
    assert.equal(state.target, state.contacts[0].name);
    assert.equal(state.hitName, "Talon 1");
  }
});

test("a torn wing removes its own rails without counting a missile launch", () => {
  const frame = new Float32Array(weaponFields);
  const leftLost = readWeapons(frame, 4, 1);
  assert.equal(leftLost.fired, 0);
  assert.deepEqual(leftLost.rack, [false, true, false, true]);
  assert.equal(leftLost.loaded, 2);
  frame[frame.length - 22] = 1;
  assert.deepEqual(readWeapons(frame, 4, 3).rack, [false, false, false, true]);
  assert.equal(readWeapons(frame, 1028, 4).loaded, 0);
});

test("threat cues distinguish lock and launch independently of our own seeker", () => {
  const frame = new Float32Array(80 + weaponFields);
  for (const [phase, label] of [
    [1, "Enemy locking on"],
    [2, "Enemy lock"],
    [3, "Missile inbound"],
  ]) {
    frame.set([phase, 1, -Math.PI / 2, 780], frame.length - 26);
    const state = readWeapons(frame);
    assert.equal(state.threat.label, label);
    assert.equal(state.threat.source, "Talon 2");
    assert.equal(state.threat.counter, "flares");
    assert.equal(state.threat.clock, 9);
    assert.equal(state.threat.distance, "780 m");
    assert.equal(state.locked, false);
  }
  frame.set([2, 3, 0, 3100], frame.length - 26);
  assert.equal(readWeapons(frame).threat.source, "Corvus");
  assert.equal(readWeapons(frame).threat.counter, "chaff");
  frame.fill(0);
  assert.equal(readWeapons(frame).threat, undefined);
});

test("a jet repaired on deck relights and launches again in the same flight", () => {
  let damage = 4 | (3 << 16);
  const world = {
    damage: () => damage,
    integrity: () => (damage ? 20 : 100),
    groundHeight: () => 20,
    track: () => false,
  };
  const idle = new Float32Array(5);
  flight.startCarrier(20);
  for (let i = 0; i < 1200; i++) flight.advance(1 / 120, idle, world);
  assert.equal(flight.engineDamage, 3);
  assert.equal(flight.thrust, 0);
  damage = 0;
  for (let i = 0; i < 3600; i++) flight.advance(1 / 120, idle, world);
  assert.equal(flight.ignition, "normal");
  assert.equal(flight.leftWing + flight.engineDamage, 0);
  assert.ok(flight.thrust > 0);
  // Lining up again keeps damage the crew has not reached yet.
  damage = 2;
  flight.startCarrier(20);
  flight.advance(1 / 120, idle, world);
  assert.equal(flight.leftWing, 2);
  assert.equal(flight.health, 20);
  assert.equal(flight.deck, "ready");
});
