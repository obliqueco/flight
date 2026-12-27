import assert from "node:assert/strict";
import test from "node:test";
import create from "../public/jsbsim/fdm.mjs";
import { Flight } from "../src/flight.ts";

const flight = new Flight(await create());
const sky = { track: () => false };
const neutral = new Float32Array(5);
const radians = Math.PI / 180;

test("a held sight and small mouse tremors do not rock the wings in live wind", () => {
  for (const tremor of [0, 0.004]) {
    flight.startAt(1600, 408);
    flight.aim = Float32Array.of(0.005, 0.01);
    let peakBank = 0;
    let peakRollRate = 0;
    for (let i = 0; i < 1200; i++) {
      flight.aim[0] = 0.005 + tremor * Math.sin((i * 38) / 120);
      const bank = flight.bank;
      flight.advance(1 / 120, neutral, sky);
      peakBank = Math.max(peakBank, Math.abs(flight.bank));
      peakRollRate = Math.max(peakRollRate, Math.abs(flight.bank - bank) * 120);
    }
    assert.ok(peakBank < 3 * radians);
    assert.ok(peakRollRate < 6 * radians);
    assert.ok(Math.abs(flight.heading - 0.005) < radians);
  }
});

test("keyboard nudges move the sight across north and stay put on release at any frame rate", () => {
  function fly(fps) {
    flight.startAt(1600, 408, 359);
    flight.aim = Float32Array.of(flight.heading, flight.pitch);
    const nudge = Float32Array.of(1, 0, 1, 0, 0);
    let sight;
    const world = {
      ...sky,
      setAim: (x, y) => (sight = [x, y]),
    };
    for (let i = 0; i < fps / 3; i++) flight.advance(1 / fps, nudge, world);
    assert.ok(sight[0] > 0.06 && sight[1] > 0.08);
    for (let i = 0; i < 5 * fps; i++) flight.advance(1 / fps, neutral, world);
    assert.deepEqual([...flight.aim], sight);
    assert.ok(Math.abs(flight.heading - sight[0]) < radians);
    assert.ok(Math.abs(flight.pitch - sight[1]) < radians);
    assert.ok(Math.abs(flight.bank) < 3 * radians);
    return [flight.heading, flight.pitch, flight.bank, ...sight];
  }
  assert.deepEqual(fly(30), fly(120));
});

test("full throttle does not excite rapid roll and yaw oscillations with the sight held", () => {
  flight.startAt(1600, 408);
  flight.aim = Float32Array.of(0.05, 0.01);
  const power = Float32Array.of(0, 0, 0, 1, 0);
  let peak = 0;
  for (let i = 0; i < 40 * 60; i++) {
    flight.advance(1 / 60, power, sky);
    if (i < 24 * 60) continue;
    const [roll, , yaw] = flight.telemetry().rateDegS;
    peak = Math.max(peak, Math.abs(roll), Math.abs(yaw));
  }
  assert.ok(flight.knots > 700);
  assert.ok(peak < 15);
});

test("wide sweeps and held A/D turn through 90 degrees in under five seconds on either side", () => {
  for (const side of [-1, 1]) {
    for (const mouse of [true, false]) {
      flight.startAt(1600, 408);
      flight.aim = Float32Array.of(mouse ? side * 1.85 : 0, flight.pitch);
      const axes = Float32Array.of(0, 0, mouse ? 0 : side, 0, 0);
      const turned = () =>
        side * Math.atan2(Math.sin(flight.heading), Math.cos(flight.heading));
      for (let i = 1; i <= 600; i++) {
        flight.advance(1 / 120, axes, sky);
        if (i === 120) assert.ok(turned() > 8 * radians);
        assert.ok(Math.abs(flight.bank) < 90 * radians);
      }
      assert.ok(turned() > 90 * radians);
      assert.ok(flight.knots > 350);
      for (let i = 0; i < 480; i++) flight.advance(1 / 120, neutral, sky);
      assert.ok(Math.abs(turned() - side * flight.aim[0]) < 1.5 * radians);
      assert.ok(Math.abs(flight.bank) < 4 * radians);
    }
  }
});

test("reversing A/D through a hard bank turns the jet back across north", () => {
  flight.startAt(1600, 408);
  flight.aim = Float32Array.of(0, flight.pitch);
  const axes = Float32Array.of(0, 0, 1, 0, 0);
  for (let i = 0; i < 360; i++) flight.advance(1 / 120, axes, sky);
  assert.ok(flight.bank > 70 * radians);
  axes[2] = -1;
  for (let i = 0; i < 480; i++) flight.advance(1 / 120, axes, sky);
  assert.ok(flight.bank < -70 * radians);
  assert.ok(Math.sin(flight.heading) < 0);
});

test("alternating one-degree corrections keep the wings nearly level", () => {
  flight.startAt(1600, 408);
  flight.aim = Float32Array.of(0, flight.pitch);
  let peak = 0;
  for (let i = 0; i < 1200; i++) {
    flight.aim[0] = radians * Math.sin((i * Math.PI) / 120);
    flight.advance(1 / 120, neutral, sky);
    peak = Math.max(peak, Math.abs(flight.bank) / radians);
  }
  assert.ok(peak < 4, `peak bank was ${peak} degrees`);
});

test("four-degree mouse adjustments stay in a shallow bank", () => {
  for (const side of [-1, 1]) {
    flight.startAt(1600, 408);
    flight.aim = Float32Array.of(side * 4 * radians, flight.pitch);
    for (let i = 0; i < 720; i++) {
      flight.advance(1 / 120, neutral, sky);
      assert.ok(Math.abs(flight.bank) < 12 * radians);
    }
    assert.ok(Math.acos(Math.cos(flight.heading - flight.aim[0])) < radians);
  }
});

test("WASD can immediately counter a distant mouse target on either axis", () => {
  for (const side of [-1, 1]) {
    for (const axis of [0, 2]) {
      flight.startAt(1600, 408);
      flight.aim = Float32Array.of(-side, flight.pitch - side * 0.5);
      const other = axis === 2 ? 1 : 0;
      const held = flight.aim[other];
      const input = new Float32Array(5);
      input[axis] = side;
      flight.advance(1 / 120, input, sky);
      assert.equal(flight.aim[other], held);
      const error =
        axis === 2
          ? Math.sin(flight.aim[0] - flight.heading)
          : flight.aim[1] - flight.pitch;
      assert.ok(side * error > 0);
    }
  }
});
