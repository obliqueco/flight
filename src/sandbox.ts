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

export function simulateBench(
  b: ReturnType<typeof bench> & { engine?: number },
  flight: Flight,
  sim: Pick<Simulation, "sandbox" | "track">,
  dt: number,
) {
  const left = b.engine ?? b.leftEngine;
  const right = b.engine ?? b.rightEngine;
  const l = flightConfig.enginePower[left];
  const r = flightConfig.enginePower[right];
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
  sim.sandbox(
    b.yaw,
    b.pitch,
    b.distance,
    b.left |
      (b.right << 8) |
      (left === right ? left << 16 : (left << 18) | (right << 20)),
  );
  sim.track(dt, 0, 0, flight.altitude, flight.pose);
}
