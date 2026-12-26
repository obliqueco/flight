import assert from "node:assert/strict";
import test from "node:test";
import create from "../public/jsbsim/fdm.mjs";
import { Flight } from "../src/flight.ts";

const flight = new Flight(await create(), {
  north: 0,
  east: 0,
  wind20: 0,
  severity: 0,
});
const world = { track: () => false };
const axes = new Float32Array(4);

function fly(seconds) {
  for (let i = 0; i < seconds * 60; i++) flight.advance(1 / 60, axes, world);
}

test("gear takes five seconds, reverses in transit and resets stowed", () => {
  flight.reset();
  assert.equal(flight.gearPosition, 0);
  flight.gearDown = true;
  fly(2.5);
  assert.equal(flight.gearPosition, 0.5);
  flight.gearDown = false;
  fly(1.25);
  assert.equal(flight.gearPosition, 0.25);
  flight.gearDown = true;
  fly(3.75);
  assert.equal(flight.gearPosition, 1);
  flight.reset(true);
  assert.equal(flight.gearPosition, 0);
  assert.equal(flight.gearDown, false);
});

test("extended gear sustains drag and costs speed at unchanged throttle", () => {
  flight.reset();
  fly(10);
  const { drag, throttle, knots } = flight;
  flight.reset();
  flight.gearDown = true;
  fly(2.5);
  const partial = flight.drag;
  assert.ok(partial > drag * 1.3);
  fly(7.5);
  assert.equal(flight.throttle, throttle);
  assert.ok(flight.drag > partial && flight.knots < knots - 20);
  flight.gearDown = false;
  fly(5);
  assert.equal(flight.gearPosition, 0);
  assert.ok(flight.drag < drag && flight.speedTrend > 0);
});
