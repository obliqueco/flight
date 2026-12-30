import assert from "node:assert/strict";
import test from "node:test";
import create from "../public/jsbsim/fdm.mjs";
import { Flight } from "../src/flight.ts";
import { bench, simulateBench } from "../src/sandbox.ts";

const flight = new Flight(await create());

test("either engine can fail independently in the sandbox and in flight", () => {
  for (const side of ["left", "right"]) {
    const other = side === "left" ? "right" : "left";
    const settings = { ...bench(), throttle: 100, [`${side}Engine`]: 3 };
    let damage;
    const world = {
      sandbox: (yaw, pitch, distance, stages) => (damage = stages),
      damage: () => damage,
      track: () => false,
    };
    flight.reset();
    simulateBench(settings, flight, world, 1 / 60);
    assert.equal(flight[`${side}Thrust`], 0);
    assert.equal(flight[`${other}Thrust`], 14500);
    assert.equal(flight.pose[11], 1);

    flight.startAt(6000, 408);
    const power = Float32Array.of(0, 0, 0, 1, 0);
    for (let i = 0; i < 600; i++) flight.advance(1 / 120, power, world);
    assert.equal(flight[`${side}Thrust`], 0);
    assert.ok(flight[`${other}Thrust`] > 10000);
    assert.equal(flight.ignition, "normal");
    assert.equal(flight.thrust, flight[`${other}Thrust`]);
    damage = 0;
    for (let i = 0; i < 3600; i++) flight.advance(1 / 120, power, world);
    assert.ok(flight.leftThrust > 0 && flight.rightThrust > 0);
  }
});
