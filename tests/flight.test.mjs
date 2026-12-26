import assert from "node:assert/strict";
import test from "node:test";
import create from "../public/jsbsim/fdm.mjs";
import { Flight } from "../src/flight.ts";

// Isolate control inputs in still air. Test the live weather separately.
const calm = { north: 0, east: 0, wind20: 0, severity: 0 };
const flight = new Flight(await create(), calm);
const openSky = { track: () => false };
const neutral = [0, 0, 0, 0];

function fly(seconds, controls = neutral, fps = 60) {
  const axes = Float32Array.from(controls);
  for (let i = 0; i < seconds * fps; i++)
    flight.advance(1 / fps, axes, openSky);
}

test.beforeEach(() => flight.reset());

test("trim holds near level through a full map crossing", () => {
  assert.ok(Math.abs(flight.altitude - 243.84) < 0.001);
  assert.ok(Math.abs(flight.knots - 408) < 0.001);
  assert.ok(flight.north > 209 && flight.north < 211);
  fly(90);
  assert.ok(Math.abs(flight.altitude - 243.84) < 8);
  assert.ok(Math.abs(flight.knots - 408) < 1);
  assert.ok(Math.abs(flight.load - 1) < 0.02);
});

test("pulling changes angle of attack and load and trades speed for height", () => {
  fly(0.5, [1, 0, 0, 0]);
  assert.ok(flight.alpha > 0.08 && flight.pitch > flight.alpha);
  assert.ok(flight.load > 3 && flight.knots < 407);
  fly(0.5);
  assert.ok(flight.altitude > 250 && flight.knots < 405);
  flight.reset();
  fly(0.5, [-1, 0, 0, 0]);
  assert.ok(flight.load < 0 && flight.altitude < 243);
});

test("opposite rolls have symmetric speed and lift, then pulling turns into the bank", () => {
  fly(0.5, [0, -1, 0, 0]);
  const { bank, knots, load } = flight;
  assert.ok(bank < -0.4);
  flight.reset();
  fly(0.5, [0, 1, 0, 0]);
  assert.ok(Math.abs(flight.bank + bank) < 0.01);
  assert.ok(Math.abs(flight.knots - knots) < 0.05);
  assert.ok(Math.abs(flight.load - load) < 0.01);
  fly(1.5, [1, 0, 0, 0]);
  assert.ok(flight.heading > 0.2 && flight.heading < 0.6);
  assert.ok(flight.east > 30 && flight.bank > 0.5);
});

test("rudder generates sideslip, so track and heading differ", () => {
  fly(0.5, [0, 0, 1, 0]);
  assert.ok(flight.beta < -0.001);
  assert.ok(flight.heading - Math.atan2(flight.east, flight.north) > 0.001);
});

test("turbine spools after lever release and responds to idle and augmentation", () => {
  fly(0.5, [0, 0, 0, 1]);
  const { throttle, thrust } = flight;
  fly(0.5);
  assert.equal(flight.throttle, throttle);
  assert.ok(flight.thrust > thrust + 1000);
  fly(2, [0, 0, 0, 1]);
  assert.equal(flight.throttle, 1);
  assert.ok(flight.thrust > 20000 && flight.knots > 430);
  flight.reset();
  fly(3, [0, 0, 0, -1]);
  assert.equal(flight.throttle, 0);
  assert.ok(flight.knots < 400);
});

test("reset clears control history and 30 and 120 fps produce the same trajectory", () => {
  const command = [1, 1, -1, 1];
  fly(1, command, 30);
  const { bank, pitch, knots, altitude } = flight;
  flight.reset();
  fly(1, command, 120);
  assert.deepEqual(
    [flight.bank, flight.pitch, flight.knots, flight.altitude],
    [bank, pitch, knots, altitude],
  );
});

test("zero elapsed time and impact both stop integration", () => {
  let count = 0;
  const world = { track: () => ++count === 3 };
  const axes = Float32Array.of(1, 0, 0, 0);
  flight.advance(0, axes, world);
  assert.equal(count, 0);
  flight.advance(0.1, axes, world);
  assert.ok(flight.crashed);
  flight.advance(0.1, axes, world);
  assert.equal(count, 3);
});

test("an idle pull loses lift as speed decays and eventually descends", () => {
  const pull = [1, 0, 0, -1];
  fly(1, pull);
  assert.ok(flight.load > 4);
  fly(13, pull);
  assert.ok(flight.knots < 150 && flight.load < 1);
  const top = flight.altitude;
  fly(3, pull);
  assert.ok(flight.altitude < top - 30);
});

test("flap actuator changes lift, drag and trajectory at unchanged throttle", () => {
  const { lift, drag, throttle } = flight;
  flight.flapCommand = 1;
  fly(0.5);
  assert.ok(flight.surfaces[0] > 0.05 && flight.surfaces[0] < 0.07);
  assert.ok(flight.lift > lift * 1.08 && flight.drag > drag * 1.1);
  fly(2.5);
  assert.ok(Math.abs(flight.surfaces[0] - Math.PI / 9) < 0.001);
  assert.equal(flight.throttle, throttle);
  assert.ok(flight.climb > 4 && flight.knots < 404);
  flight.flapCommand = 0;
  fly(3);
  assert.ok(Math.abs(flight.surfaces[0]) < 0.001);
});

test("split speed brakes increase drag without a large lift impulse", () => {
  const { drag } = flight;
  flight.brake = true;
  fly(1);
  assert.ok(Math.abs(flight.surfaces[4] - Math.PI / 3) < 0.001);
  assert.ok(flight.drag > 2 * drag && Math.abs(flight.load - 1) < 0.1);
  fly(2);
  assert.ok(flight.knots < 398);
  flight.reset();
  assert.equal(flight.surfaces[4], 0);
  assert.equal(flight.brake, false);
  assert.equal(flight.flapCommand, -1);
});

test("modeled actuators move with the applied controls and angle of attack", () => {
  fly(0.5, [1, 1, 0, 0]);
  assert.ok(flight.surfaces[1] > 0.1 && flight.surfaces[2] < 0);
  assert.ok(flight.surfaces[5] > 0 && flight.surfaces[5] < 0.262);
  flight.reset();
  fly(0.5, [0, 0, 1, 0]);
  assert.ok(flight.surfaces[3] < 0 && flight.beta < 0);
});

test("live wind changes relative airspeed, sideslip, load and ground track", async () => {
  const live = new Flight(await create());
  function sample(fps) {
    let peakGust = 0,
      loadChange = 0,
      slip = 0;
    for (let i = 0; i < 8 * fps; i++) {
      live.advance(1 / fps, neutral, openSky);
      peakGust = Math.max(peakGust, Math.abs(live.windUp));
      loadChange = Math.max(loadChange, Math.abs(live.load - 1));
      slip = Math.max(slip, Math.abs(live.beta));
    }
    assert.ok(peakGust > 0.3 && loadChange > 0.1 && slip > 0.005);
    assert.ok(live.east > 1 && live.windEast > 5);
    const relative = Math.hypot(
      live.north - live.windNorth,
      live.east - live.windEast,
      live.climb - live.windUp,
    );
    assert.ok(Math.abs(relative - (live.knots * 1852) / 3600) < 0.01);
    return [live.altitude, live.knots, live.bank, live.windUp];
  }
  const reference = sample(30);
  live.reset();
  assert.deepEqual(sample(120), reference);
});

test("idle descent reaches sea level without a pitch command", () => {
  const idle = Float32Array.of(0, 0, 0, -1);
  const sea = { track: (_dt, _east, _north, altitude) => altitude <= 2 };
  for (let i = 0; i < 60 * 60 && !flight.crashed; i++)
    flight.advance(1 / 60, idle, sea);
  assert.ok(flight.crashed && flight.climb < -5);
});

test("a held pedal causes drag and lateral motion, then the slip damps out", () => {
  for (const sign of [-1, 1]) {
    flight.reset();
    const { drag, throttle } = flight;
    fly(1, [0, 0, sign, 0]);
    const yaw = Math.atan2(Math.sin(flight.heading), Math.cos(flight.heading));
    assert.ok(sign * yaw > 0.06 && sign * yaw < 0.25);
    assert.ok(sign * flight.beta < -0.05 && sign * flight.east > 1);
    assert.ok(flight.drag > 1.25 * drag && flight.knots < 407.7);
    assert.equal(flight.throttle, throttle);
    fly(3);
    assert.ok(Math.abs(flight.beta) < 0.01);
  }
});

test("surface rates stay bounded even during a full stick and pedal reversal", () => {
  // Aileron, stabilator, rudder and leading edge actuator limits in deg/s.
  const limits = [
    [1, 80],
    [2, 60],
    [3, 120],
    [5, 25],
  ];
  const peaks = new Float64Array(flight.surfaces.length);
  for (let i = 0; i < 120; i++) {
    const prev = flight.surfaces.slice();
    const command = i < 60 ? 1 : -1;
    fly(1 / 120, [command, command, command, 0], 120);
    for (const [index, limit] of limits) {
      const rate =
        (Math.abs(flight.surfaces[index] - prev[index]) * 120 * 180) / Math.PI;
      assert.ok(rate < limit + 0.01, "excess rate on surface " + index);
      peaks[index] = Math.max(rate, peaks[index]);
    }
  }
  for (const [index, limit] of limits) assert.ok(peaks[index] > 0.9 * limit);
});

test("high dynamic pressure reduces stabilator travel while retaining pull authority", () => {
  const { pressure, coreRpm } = flight;
  fly(8, [0, 0, 0, 1]);
  assert.ok(flight.pressure > pressure * 1.7 && flight.coreRpm > coreRpm);
  let peakG = 0,
    travel = 0;
  for (let i = 0; i < 240; i++) {
    fly(1 / 120, [1, 0, 0, 0], 120);
    peakG = Math.max(peakG, flight.load);
    travel = Math.max(travel, Math.abs(flight.surfaces[2]));
  }
  assert.ok(peakG > 5 && peakG < 9);
  assert.ok(travel < 0.2);
});

test("steady wind translates trimmed ground velocity without an initial sideslip", async () => {
  const moving = new Flight(await create(), { ...calm, north: -4, east: 9 });
  assert.ok(Math.abs(moving.east - flight.east - 9) < 1e-6);
  assert.ok(Math.abs(moving.north - flight.north + 4) < 1e-6);
  assert.ok(Math.abs(moving.knots - flight.knots) < 1e-6);
  assert.ok(Math.abs(moving.beta) < 1e-6);
});

test("ridge updrafts and downdrafts change relative incidence, lift and climb", () => {
  for (const sign of [-1, 1]) {
    flight.reset();
    const { lift, alpha } = flight;
    const world = { ...openSky, ridgeWind: () => 3 * sign };
    flight.advance(1 / 30, neutral, world);
    assert.ok(Math.abs(flight.windUp - 3 * sign) < 1e-5);
    assert.ok(
      sign * (flight.load - 1) > 0.3 && sign * (flight.alpha - alpha) > 0.01,
    );
    assert.ok(sign * (flight.lift - lift) > 6000);
    flight.advance(0.1, neutral, world);
    assert.ok(sign * flight.climb > 0.3);
  }
});

test("ground effect depends on clearance over the local terrain", () => {
  const { lift, drag, altitude } = flight;
  flight.advance(0.1, neutral, {
    ...openSky,
    groundHeight: () => altitude - 3.8,
  });
  assert.ok(flight.lift > 1.02 * lift && flight.drag < drag);
});
