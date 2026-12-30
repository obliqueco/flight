import type { Simulation } from "./game";
import { looks, photoLens } from "./photo.ts";

const routes = {
  lake: { eye: [-1450, 1.8, 3200], heading: 38, pitch: -10, wind: 5 },
  river: { eye: [-484, 1.1, 0], heading: -54, pitch: -24, wind: 4 },
  ocean: { eye: [129, 2.6, -800], heading: -10, pitch: -13, wind: 15 },
  shower: { eye: [-1120, 1.05, 3100], heading: -67, pitch: -31, wind: 6 },
  skim: { eye: [0, 0, 0], heading: 0, pitch: 0, wind: 7 },
};

export function waterReference(name: string | null) {
  if (!name || !Object.hasOwn(routes, name)) return;
  const { eye, heading, pitch, wind } = routes[name as keyof typeof routes];
  const rain = name === "shower" || name === "river" ? 0.95 : 0;
  const speed = name === "skim" ? 175 : 0;
  const altitude = speed ? 5.8 : 240;
  const pose = new Float32Array(22);
  pose.set([speed, 290, 101325, 0.8], 4);
  if (speed) pose.set([114000, 140000, 0.96, 0.82], 8);
  const surfaces = new Float32Array(6);
  const actors = new Float32Array(8);
  const grade = Float32Array.of(...looks.Original, 45, 0);
  const lens = photoLens({
    eye: [eye[0], eye[1] - altitude, eye[2]],
    heading,
    pitch,
    bank: 0,
    distance: 45,
    fov: 47,
  });
  let initialized = false;
  let ticks = 0;
  return {
    name,
    rain,
    draw(sim: Simulation, advance: boolean) {
      if (!initialized) {
        const east = wind * 0.33;
        const north = -wind * 0.94;
        sim.reset(east, north);
        sim.setFront(0, rain, east, north, 0);
        sim.setWeather(rain ? 0.78 : 0, rain, rain, east, north, true);
        sim.track(0, 0, speed, altitude, pose);
        initialized = true;
      }
      if (advance) {
        for (let i = 0; i < 2; i++) {
          if (sim.track(1 / 120, 0, speed, altitude, pose))
            throw new Error(`Unexpected contact on ${name} at tick ${ticks}`);
          ticks++;
        }
      }
      if (speed) {
        sim.frame(3, surfaces, 1, false);
        return;
      }
      const x = eye[0] + 5 * Math.sin(ticks / 480);
      lens[0] = x;
      if (name === "river")
        lens[2] = 3119 + 76 * Math.sin(0.009 * x) + 28 * Math.sin(0.021 * x);
      if (!sim.photoFrame(surfaces, 1, lens, actors, grade))
        throw new Error(`Water frame not submitted on ${name}`);
    },
  };
}
