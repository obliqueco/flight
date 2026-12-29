import assert from "node:assert/strict";
import test from "node:test";
import {
  adjustSpeed,
  defaultSpeed,
  flightCamera,
  fly,
  orbit,
  photoLens,
  project,
} from "../src/photo.ts";

test("wheel speed scales both ways and stays usable at either limit", () => {
  const faster = adjustSpeed(defaultSpeed, -200);
  assert.ok(faster > defaultSpeed);
  assert.equal(adjustSpeed(faster, 200), defaultSpeed);
  assert.equal(adjustSpeed(defaultSpeed, 1e6), 0.5);
  assert.equal(adjustSpeed(defaultSpeed, -1e6), 2000);
});

test("either Shift doubles the chosen speed even on a pitched diagonal", () => {
  const camera = flightCamera(Float32Array.of(0, 0, 0, 40, 35, 20, 50));
  const keys = new Set(["KeyW", "KeyD", "KeyE"]);
  for (const shift of [null, "ShiftLeft", "ShiftRight", null]) {
    const eye = camera.eye;
    if (shift) keys.add(shift);
    fly(camera, keys, 0.25, 100);
    const distance = Math.hypot(...camera.eye.map((v, i) => v - eye[i]));
    assert.ok(Math.abs(distance - (shift ? 50 : 25)) < 1e-6);
    if (shift) keys.delete(shift);
  }
});

test("free look turns in place and the export lens can leave the jet behind", () => {
  const camera = flightCamera(Float32Array.of(0, 0, 30, 0, 0, 0, 50));
  orbit(camera, 0.6, 0, true);
  assert.deepEqual(camera.eye, [0, 0, 30]);
  const keys = new Set(["KeyW"]);
  for (let i = 0; i < 100; i++) fly(camera, keys, 0.1, 1000);
  assert.ok(project(camera, [0, 0, 0]).depth < 0);
  const lens = photoLens(camera);
  assert.deepEqual([...lens.slice(0, 4)], [10000, 0, 30, 1]);
});
