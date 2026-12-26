import assert from "node:assert/strict";
import test from "node:test";
import create from "../public/jsbsim/fdm.mjs";
import { Flight } from "../src/flight.ts";

const flight = new Flight(await create());
const runway = { track: () => false, groundHeight: () => 8 };

function fly(seconds, controls = [0, 0, 0, 0, 0]) {
  const input = Float32Array.from(controls);
  for (let i = 0; i < seconds * 60; i++) flight.advance(1 / 60, input, runway);
}

test("parked struts carry weight, lock the gear and release the brakes on power", () => {
  flight.startRunway(8);
  flight.gearDown = false;
  fly(3);
  assert.ok(flight.onGround && flight.wheelBrake && flight.gearDown);
  assert.equal(flight.gearPosition, 1);
  assert.ok(flight.groundSpeed < 0.01);
  assert.ok(flight.pose.slice(14, 17).every((v) => v > 0.06 && v < 0.14));
  assert.ok(flight.pose.slice(18).every((v) => Math.abs(v) < 0.01));
  fly(0.35, [0, 0, 0, 1, 0]);
  fly(4);
  assert.ok(!flight.wheelBrake && flight.groundSpeed > 4);
  const before = flight.pose.slice(18);
  fly(1 / 60);
  for (const [i, radius] of [0.306, 0.418, 0.418].entries()) {
    const roll = before[i] - flight.pose[18 + i];
    const distance = Math.atan2(Math.sin(roll), Math.cos(roll)) * radius;
    assert.ok(Math.abs(distance - flight.north / 60) < 0.001);
  }
  fly(1, [0, 0, 1, 0, 0]);
  assert.ok(flight.heading > 0.1 && flight.heading < 1 && flight.east > 0);
  assert.ok(flight.pose[17] > 0.2 && flight.pose[15] > flight.pose[16]);
  assert.notEqual(flight.pose[19], flight.pose[20]);
  fly(4, [0, 0, 0, -1, 1]);
  assert.ok(flight.groundSpeed < 0.01 && flight.onGround);
});

test("rotation unloads the wheels, which coast after liftoff and reset on respawn", () => {
  flight.startRunway(8);
  fly(60);
  assert.ok(flight.onGround && flight.groundSpeed < 0.01);
  fly(8, [0, 0, 0, 1, 0]);
  assert.ok(flight.onGround && flight.knots > 150);
  fly(1.7, [1, 0, 0, 0, 0]);
  assert.ok(!flight.onGround && flight.climb > 0);
  assert.deepEqual(Array.from(flight.pose.slice(14, 17)), [0, 0, 0]);
  const spin = flight.pose[19];
  flight.gearDown = false;
  fly(0.5);
  assert.notEqual(flight.pose[19], spin);
  assert.ok(flight.gearPosition < 1);
  fly(20);
  assert.ok(flight.gearPosition === 0 && flight.altitude > 200);
  assert.ok(flight.climb > 0 && flight.pitch < 0.3);
  flight.reset();
  assert.ok(!flight.onGround && !flight.wheelBrake);
  assert.ok(flight.pose.slice(14).every((v) => v === 0));
});

test("short final loads the mains before the nose and rolls to a stop", () => {
  flight.startRunway(8, true);
  assert.ok(flight.gearDown && !flight.onGround && flight.climb < 0);
  let distance = 0;
  let peak = 0;
  let first = true;
  for (let i = 0; i < 40 * 60; i++) {
    fly(1 / 60, first ? undefined : [0, 0, 0, -1, 1]);
    distance += flight.north / 60;
    if (flight.onGround && first) {
      assert.ok(distance > 800 && distance < 1500);
      assert.ok(flight.pose[15] > 0 && flight.pose[14] === 0);
      first = false;
    }
    peak = Math.max(peak, flight.pose[15]);
  }
  assert.ok(peak > 0.14 && peak < 0.35);
  assert.ok(flight.onGround && flight.groundSpeed < 0.01);
  assert.ok(distance > 1800 && distance < 2600);
  assert.ok(Math.abs(flight.altitude - 10.5) < 0.02);
});
