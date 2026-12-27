import assert from "node:assert/strict";
import test from "node:test";
import { actionFor } from "../src/controls.ts";
import {
  flightCamera,
  fly,
  frameSubject,
  maxFighters,
  orbit,
  photoActors,
  photoLens,
  photoSize,
  place,
  position,
  project,
  setDepth,
  shift,
  spawn,
} from "../src/photo.ts";

const sky = () => -500;
const near = (actual, expected) =>
  assert.ok(Math.abs(actual - expected) < 1e-5);
const origin = [0, 0, 0];

test("photo shortcuts leave pause, throttle and browser shortcuts intact", () => {
  assert.equal(actionFor({ code: "F8" }), "photo");
  assert.equal(actionFor({ code: "KeyP", shiftKey: true }), "photo");
  assert.equal(actionFor({ code: "KeyP" }), "pause");
  assert.equal(actionFor({ code: "ShiftLeft" }), "morePower");
  assert.equal(
    actionFor({ code: "KeyP", shiftKey: true, metaKey: true }),
    undefined,
  );
});

test("orbit holds the subject, free look holds the eye, and movement follows the lens", () => {
  const camera = frameSubject(origin, 177, 1.6);
  camera.bank = 37;
  orbit(camera, 0.4, -0.12);
  const p = project(camera, origin);
  near(p.x, 0);
  near(p.y, 0);
  near(p.depth, camera.distance);
  const eye = [...camera.eye];
  orbit(camera, -0.2, 0.12, true);
  assert.deepEqual(camera.eye, eye);
  const normal = flightCamera(Float32Array.of(0, 0, 30, 0, 0, 0, 50));
  assert.equal(fly(normal, new Set(["KeyW", "KeyS"]), 1), false);
  fly(normal, new Set(["KeyW", "KeyE", "KeyD"]), 1);
  const [x, y, z] = normal.eye;
  assert.ok(x > 0 && y > 0 && z < 30);
  near(Math.hypot(x, y, z - 30), 12);
  const lens = photoLens(normal);
  assert.deepEqual(
    [...lens.slice(3, 12)].map((n) => n || 0),
    [0, 0, -1, 1, 0, 0, 0, 1, 0],
  );
  near(lens[12], Math.tan((25 * Math.PI) / 180));
});

test("fighter placement stays under the pointer at any roll, zoom and distance", () => {
  const camera = frameSubject(origin, -123, 1.6);
  camera.bank = 58;
  camera.fov = 23;
  const jet = spawn(camera, [], 1.6, 30, 200, sky);
  const start = project(camera, position(jet, 200));
  place(jet, shift(camera, jet.position, start.depth, 0.14, -0.08), 200);
  setDepth(camera, jet, 200, 28);
  const end = project(camera, position(jet, 200));
  near(end.depth, 28);
  near(end.x, start.x + 0.14);
  near(end.y, start.y - 0.08);
});

test("scrubbing and firing are repeatable, deleting a jet frees its formation slot", () => {
  const camera = frameSubject(origin, 0, 16 / 9);
  const jets = [];
  const add = () => jets.push(spawn(camera, jets, 16 / 9, 0, 200, sky));
  for (let i = 0; i < maxFighters; i++) add();
  const [removed] = jets.splice(1, 1);
  add();
  assert.deepEqual(jets.at(-1).position, removed.position);
  jets[0].firing = true;
  const snapshot = photoActors(jets, 200, false);
  assert.equal(snapshot[1], 0);
  assert.equal(snapshot[8], 1);
  assert.notDeepEqual(snapshot, photoActors(jets, 220, false));
  assert.deepEqual(snapshot, photoActors(jets, 200, false));
  jets[0].floor = () => 40;
  assert.equal(position(jets[0], 200)[1], 43);
});

test("exports keep framing at a 4K pixel budget regardless of preview resolution", () => {
  assert.deepEqual(photoSize(640, 360), { width: 3840, height: 2160 });
  for (const [w, h] of [
    [1440, 900],
    [390, 844],
    [5120, 1440],
    [1024, 1024],
  ]) {
    const { width, height } = photoSize(w, h);
    assert.ok(Math.abs(width / height - w / h) < 0.002);
    assert.ok(Math.max(width, height) <= 4096);
    assert.ok(width * height <= 8_300_000);
  }
});
