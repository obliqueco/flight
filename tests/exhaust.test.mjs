import assert from "node:assert/strict";
import test from "node:test";
import create from "../public/jsbsim/fdm.mjs";
import { Flight } from "../src/flight.ts";

test("coastal and cruise trim feed the wake with static air and fuel in SI units", async () => {
  const flight = new Flight(await create());
  const coast = flight.pose.slice();
  assert.ok(coast[5] > 285 && coast[5] < 288);
  assert.ok(coast[6] > 98000 && coast[6] < 99000);
  assert.ok(coast[7] > 0.3 && coast[7] < 0.6);
  flight.reset(true);
  const [speed, temperature, pressure, fuel, thrust, lift, rpm, burn] =
    flight.pose.slice(4);
  assert.ok(Math.abs(flight.altitude - 10972.8) < 0.01);
  assert.ok(Math.abs(flight.knots - 520) < 0.01);
  assert.ok(temperature > 216 && temperature < 218);
  assert.ok(pressure > 22000 && pressure < 23000);
  assert.ok(lift > 89000 && lift < 93000);
  const efficiency = (speed * thrust) / (43e6 * fuel);
  assert.ok(efficiency > 0.25 && efficiency < 0.35);
  assert.ok(rpm > 0.8 && rpm < 1);
  assert.equal(burn, 0);
  const world = { track: () => false };
  for (let i = 0; i < 300; i++)
    flight.advance(1 / 120, [0, 0, 0, 1], world);
  assert.equal(flight.pose[11], 1);
  assert.ok(flight.pose[7] > fuel && flight.pose[8] > thrust);
  flight.reset();
  assert.deepEqual(flight.pose, coast);
});
