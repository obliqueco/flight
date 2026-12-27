import assert from "node:assert/strict";
import test from "node:test";
import create from "../public/jsbsim/fdm.mjs";
import { flightMix } from "../src/audio.ts";
import { Flight } from "../src/flight.ts";

const flight = new Flight(await create());
test.beforeEach(() => flight.reset());

function fly(throttle, seconds) {
  const controls = Float32Array.of(0, 0, 0, throttle);
  for (let i = 0; i < seconds * 60; i++)
    flight.advance(1 / 60, controls, { track: () => false });
  return flightMix(flight, 0).layers;
}

test("idle keeps the turbine turning and augmentation waits for thrust", () => {
  const trim = flightMix(flight, 0).layers;
  const idle = fly(-1, 1);
  assert.equal(flight.enginePower, 0);
  assert.ok(idle.turbine.gain > 0 && idle.turbine.rate < trim.turbine.rate);
  assert.ok(idle.exhaust.gain < trim.exhaust.gain);
  assert.equal(idle.afterburner.gain, 0);
  const dry = fly(1, 1.2);
  assert.equal(dry.afterburner.gain, 0);
  const full = fly(1, 2);
  assert.ok(full.afterburner.gain > 0);
  assert.ok(full.exhaust.gain > trim.exhaust.gain);
  assert.ok(full.turbine.rate > trim.turbine.rate);
  flight.thrust = 0;
  assert.equal(flightMix(flight, 0).layers.afterburner.gain, 0);
});

test("airflow depends on dynamic pressure, brake travel and incidence", () => {
  const clean = flightMix(flight, 0).layers;
  flight.brake = true;
  assert.equal(flightMix(flight, 0).layers.buffet.gain, clean.buffet.gain);
  const braking = fly(0, 1);
  assert.ok(braking.buffet.gain > clean.buffet.gain);
  flight.reset();
  flight.alpha = 0.35;
  assert.ok(flightMix(flight, 0).layers.buffet.gain > clean.buffet.gain);
  flight.pressure = 0;
  const still = flightMix(flight, 0).layers;
  assert.equal(still.wind.gain, 0);
  assert.equal(still.buffet.gain, 0);
  assert.ok(still.wind.rate < clean.wind.rate);
});

test("the nose view muffles the exhaust and sideslip moves the wind", () => {
  const chase = flightMix(flight, 0);
  const nose = flightMix(flight, 1);
  assert.ok(nose.cutoff < chase.cutoff);
  assert.ok(nose.layers.exhaust.gain < chase.layers.exhaust.gain);
  assert.ok(nose.layers.wind.gain > chase.layers.wind.gain);
  flight.beta = 0.1;
  const right = flightMix(flight, 0);
  flight.beta = -0.1;
  const left = flightMix(flight, 0);
  assert.ok(right.pan > 0 && right.pan === -left.pan);
  assert.deepEqual(left.layers, right.layers);
});

test("ground alerts escalate immediately, respect cooldown and stop on reset", async (t) => {
  const { proximitySounds } = await import("../src/audio.ts");
  const calls = [];
  class Node {
    constructor(_, options) {
      Object.assign(this, options);
    }
    connect(target) {
      return target;
    }
    start() {
      calls.push(this.buffer.name);
    }
    stop() {
      calls.push("stop");
    }
  }
  globalThis.AudioBufferSourceNode = Node;
  globalThis.GainNode = Node;
  t.after(() => {
    delete globalThis.AudioBufferSourceNode;
    delete globalThis.GainNode;
  });
  const ctx = { currentTime: 0 };
  const warnings = proximitySounds(
    ctx,
    {},
    { name: "terrain", duration: 1.26 },
    { name: "pull", duration: 1.52 },
  );
  warnings.update(1);
  ctx.currentTime = 0.25;
  warnings.update(1);
  warnings.update(2);
  assert.deepEqual(calls, ["terrain", "stop", "pull"]);
  ctx.currentTime = 1;
  warnings.update(0);
  ctx.currentTime = 1.1;
  warnings.update(2);
  assert.equal(calls.length, 3);
  ctx.currentTime = 2;
  warnings.update(2);
  warnings.reset();
  warnings.update(1);
  assert.deepEqual(calls.slice(3), ["stop", "pull", "stop", "terrain"]);
});
