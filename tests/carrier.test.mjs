import assert from "node:assert/strict";
import test from "node:test";
import create from "../public/jsbsim/fdm.mjs";
import { Flight } from "../src/flight.ts";

const flight = new Flight(await create());

function carrier(approach = false) {
  flight.startCarrier(20, approach);
  let distance = approach ? -1105 : 60;
  let wire = 0;
  const world = {
    groundHeight: () => (distance >= -30 && distance <= 200 ? 20 : 0),
    track(dt, east, north, altitude) {
      const before = distance;
      distance += dt * north;
      wire = before < 18.34 && distance >= 18.34 ? 2 : 0;
      return altitude <= world.groundHeight() + 2;
    },
    caughtWire: () => wire,
  };
  return (seconds, power = 0, brake = 0) => {
    const axes = Float32Array.of(0, 0, 0, power, brake);
    for (let i = 0; i < seconds * 60; i++) flight.advance(1 / 60, axes, world);
    assert.equal(flight.crashed, false);
    return distance;
  };
}

test("catapult holds full power on the brakes, then clears the edge with the gear down", () => {
  const fly = carrier();
  const held = fly(5, 1, 1);
  assert.equal(flight.throttle, 1);
  assert.equal(flight.deck, "ready");
  assert.ok(Math.abs(held - 60) < 0.1 && flight.groundSpeed < 0.1);
  fly(1);
  assert.equal(flight.deck, "launch");
  assert.equal(flight.pose[21], 5);
  const airborne = fly(1.4);
  assert.ok(airborne < 200 && !flight.onGround && flight.gearDown);
  fly(3);
  assert.equal(flight.deck, undefined);
  assert.equal(flight.pose[21], 0);
  assert.ok(flight.climb > 0 && flight.knots > 200 && flight.altitude > 35);
});

test("neutral final catches the second wire, stops on deck and resets for relaunch", () => {
  const fly = carrier(true);
  assert.ok(flight.gearDown && !flight.onGround);
  assert.ok(Math.abs(flight.knots - 175) < 0.1);
  fly(13);
  assert.equal(flight.deck, "arrest");
  assert.equal(flight.pose[21], 2);
  const stopped = fly(4);
  assert.ok(stopped > 100 && stopped < 140);
  assert.equal(flight.wire, 2);
  assert.equal(flight.deck, "secured");
  assert.ok(flight.wheelBrake && flight.onGround && flight.groundSpeed < 0.01);
  const launch = carrier();
  assert.equal(flight.wire, 0);
  assert.equal(flight.pose[21], 0);
  launch(7, 1);
  assert.ok(!flight.onGround && flight.climb > 0 && flight.altitude > 35);
});

test("a flyover cannot catch a cable or carry catapult state into a runway start", () => {
  carrier();
  flight.reset();
  const world = { track: () => false, caughtWire: () => 1 };
  flight.advance(0.1, new Float32Array(5), world);
  assert.equal(flight.deck, undefined);
  assert.equal(flight.wire, 0);
  flight.startRunway(8);
  assert.equal(flight.deck, undefined);
  assert.equal(flight.pose[21], 0);
});
