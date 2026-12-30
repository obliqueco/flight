import assert from "node:assert/strict";
import test from "node:test";
import create from "../public/jsbsim/fdm.mjs";
import { Flight } from "../src/flight.ts";
import { bench, simulateBench } from "../src/sandbox.ts";

test("sandbox applies independent damage and airflow without moving the jet", async () => {
  const flight = new Flight(await create());
  flight.reset();
  let damage;
  const sim = {
    sandbox: (yaw, pitch, distance, packed) => (damage = packed),
    track(dt, east, north, altitude, pose) {
      assert.deepEqual([east, north, altitude, pose[3]], [0, 0, 1500, 0]);
    },
  };
  const settings = { ...bench(), left: 4, right: 2, engine: 3, throttle: 100 };
  simulateBench(settings, flight, sim, 0.016);
  assert.equal(damage, 0x030204);
  assert.equal(flight.thrust, 0);
  assert.equal(flight.pose[11], 0);
  assert.ok(flight.pressure > 0);
  simulateBench({ ...bench(), throttle: 100, gear: 100 }, flight, sim, 0.016);
  assert.equal(damage, 0);
  assert.equal(flight.pose[11], 1);
  assert.equal(flight.gearPosition, 1);
});
