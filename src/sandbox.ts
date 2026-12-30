import { flightConfig, type Flight } from "./flight.ts";
import type { Simulation } from "./game";

export function bench() {
  return {
    yaw: 0.92,
    pitch: 0.43,
    distance: 26,
    left: 0,
    right: 0,
    leftEngine: 0,
    rightEngine: 0,
    leftJam: 0,
    rightJam: 0,
    leak: 0,
    nose: 0,
    fuelKg: 1360.78,
    throttle: 48,
    airspeed: 220,
    gear: 0,
    brakes: 0,
    flaps: 0,
    roll: 0,
    elevator: 0,
    rudder: 0,
  };
}

export type Bench = ReturnType<typeof bench> & { engine?: number };

export function benchDamage(b: Bench) {
  const left = b.engine ?? b.leftEngine;
  const right = b.engine ?? b.rightEngine;
  const faults = b.leftJam | (b.rightJam << 1) | (b.leak << 2) | (b.nose << 3);
  return (
    b.left |
    (b.right << 8) |
    (left === right ? left << 16 : (left << 18) | (right << 20)) |
    (faults << 24)
  );
}

export function simulateBench(
  b: Bench,
  flight: Flight,
  sim: Pick<Simulation, "sandbox" | "track">,
  dt: number,
) {
  const left = b.engine ?? b.leftEngine;
  const right = b.engine ?? b.rightEngine;
  if (b.leak)
    b.fuelKg = Math.max(0, b.fuelKg - dt * flightConfig.leakKgPerSecond);
  flight.fuelKg = b.fuelKg;
  const damage = benchDamage(b);
  flight.faults = damage >>> 24;
  const l = b.fuelKg ? flightConfig.enginePower[left] : 0;
  const r = b.fuelKg ? flightConfig.enginePower[right] : 0;
  const power = Math.max(l, r);
  flight.leftWing = b.left;
  flight.rightWing = b.right;
  flight.leftEngine = left;
  flight.rightEngine = right;
  flight.knots = b.airspeed;
  flight.throttle = b.throttle / 100;
  const rated = (flightConfig.ratedThrustLbf * flight.throttle) / 2;
  flight.leftThrust = rated * l;
  flight.rightThrust = rated * r;
  flight.thrust = flight.leftThrust + flight.rightThrust;
  flight.coreRpm = (53 + 47 * flight.throttle) * Math.sqrt(power);
  flight.altitude = 1500;
  flight.east = flight.north = flight.climb = 0;
  const speed = (b.airspeed * 1852) / 3600;
  flight.pressure = 0.53 * speed ** 2;
  flight.pose.fill(0);
  flight.pose.set(
    [
      speed,
      278,
      84500,
      flight.throttle * power,
      flight.thrustKN * 1000,
      0,
      flight.coreRpm / 100,
      Math.max(0, 2 * flight.throttle - 1) * power,
      0,
      b.gear / 100,
    ],
    4,
  );
  const rad = Math.PI / 180;
  flight.surfaces.set(
    [b.flaps, b.roll, b.elevator, b.rudder, b.brakes, b.flaps / 2].map(
      (x) => x * rad,
    ),
  );
  sim.sandbox(b.yaw, b.pitch, b.distance, damage);
  sim.track(dt, 0, 0, flight.altitude, flight.pose);
}
