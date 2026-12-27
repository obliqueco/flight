import assert from "node:assert/strict";
import test from "node:test";
import create from "../public/jsbsim/fdm.mjs";
import { Flight } from "../src/flight.ts";
import { readHud } from "../src/hud.ts";

const calm = { north: 0, east: 0, wind20: 0, severity: 0 };
const neutral = new Float32Array(5);

test("408 kt covers the same distance per real second across slow and uneven frames", async () => {
  const flight = new Flight(await create(), calm);
  const second = (fps) => Array(fps).fill(1 / fps);
  for (const frames of [
    second(5),
    second(60),
    second(144),
    [0.011, 0.229, 0.016, 0.744],
  ]) {
    flight.reset();
    let metres = 0;
    let ticks = 0;
    const world = {
      track(dt, east, north) {
        metres += Math.hypot(east * dt, north * dt);
        ticks++;
        return false;
      },
    };
    for (const seconds of frames) flight.advance(seconds, neutral, world);
    assert.equal(ticks, 120);
    assert.ok(Math.abs(metres - (408 * 1852) / 3600) < 0.01);
    assert.equal(Math.round(readHud(flight, 0).groundSpeed), 408);
  }
});

test("wind and climb separate airspeed, map speed and 3D impact speed", async () => {
  const flight = new Flight(await create(), { ...calm, north: -10, east: 5 });
  const start = flight.worldSpeed;
  const ticks = flight.advance(1.5, Float32Array.of(1, 0, 0, 0, 0), {
    track: () => flight.climb > 30,
  });
  assert.ok(flight.crashed && ticks > 0 && ticks < 180);
  const hud = readHud(flight, 0);
  const { north, east, climb } = flight;
  const knots = 3600 / 1852;
  assert.ok(
    Math.abs(hud.airspeed - Math.hypot(north + 10, east - 5, climb) * knots) <
      0.01,
  );
  assert.equal(hud.speed, hud.airspeed);
  assert.equal(hud.groundSpeed, Math.hypot(east, north) * knots);
  assert.equal(flight.worldSpeed, Math.hypot(east, north, climb) * knots);
  assert.ok(
    hud.groundSpeed < flight.worldSpeed && flight.worldSpeed < hud.airspeed,
  );
  assert.ok(flight.peakSpeed >= start && flight.peakSpeed > flight.worldSpeed);
  assert.equal(flight.advance(1, neutral, { track: () => false }), 0);
  flight.startRunway(0);
  assert.equal(flight.peakSpeed, flight.worldSpeed);
  const parked = readHud(flight, 0);
  assert.equal(parked.speed, parked.groundSpeed);
});
