import assert from "node:assert/strict";
import test from "node:test";
import {
  flightCamera,
  frameSubject,
  maxFighters,
  orbit,
  photoScene,
  pickJet,
  place,
  playerJet,
  position,
  project,
  setDepth,
  shift,
  spawn,
} from "../src/photo.ts";

const sky = () => -500;
const frame = Float32Array.of(0, 0, 30, 0, 0, 0, 50, -25, 7, 39);
const near = (actual, expected) =>
  assert.ok(Math.abs(actual - expected) < 1e-5, `${actual} ≠ ${expected}`);

test("my jet starts in its frozen flight pose, including on a deck", () => {
  const player = playerJet(frame, () => -2.4);
  const scene = photoScene([player], 200);
  assert.deepEqual([...scene.slice(0, 3)], [0, 0, 0]);
  for (let i = 0; i < 3; i++)
    near(scene[3 + i], (frame[7 + i] * Math.PI) / 180);
  place(player, [1, -4, 2], 200);
  assert.deepEqual(position(player, 0), [1, 0, 2]);
  place(player, [1, 8, 2], 200);
  player.bank = 10;
  assert.deepEqual(position(player, 400), [1, 8, 2]);
  assert.equal(playerJet(frame, sky).bank, 39);
});

test("moving and firing my jet keeps all four extras in their world positions", () => {
  const camera = flightCamera(frame);
  const player = playerJet(frame, sky);
  const jets = [player];
  for (let i = 0; i < maxFighters; i++) {
    jets.push(spawn(camera, jets, 1.6, player.heading, 200, sky));
  }
  const before = photoScene(jets, 200);
  place(player, [4, 5, -8], 200);
  player.heading = 90;
  player.firing = true;
  const shot = photoScene(jets, 200);
  assert.equal(shot.length, 8 + 4 * 7);
  near(shot[3], Math.PI / 2);
  assert.equal(shot[7], 1);
  for (let i = 8; i < shot.length; i += 7) {
    for (let j = 0; j < 3; j++) near(shot[j] + shot[i + j], before[i + j]);
    assert.deepEqual(shot.slice(i + 3, i + 7), before.slice(i + 3, i + 7));
  }
});

test("picking includes noses and wingtips, prioritizes the front jet and leaves sky free", () => {
  const camera = flightCamera(frame);
  const player = playerJet(frame, sky);
  player.heading = 0;
  player.bank = 65;
  player.pitch = 0;
  const pick = (point, jets = [player]) => {
    const { x, y } = project(camera, point);
    return pickJet(camera, jets, 200, x, y, 0.01);
  };
  const bank = (player.bank * Math.PI) / 180;
  assert.equal(pick([6 * Math.cos(bank), -6 * Math.sin(bank), 2]), 0);
  player.heading = 90;
  assert.equal(pick([8, 0, 0]), 0);
  assert.equal(pick([0, 12, 0]), -1);
  const other = spawn(camera, [player], 1.6, 0, 200, sky);
  place(other, [0, 0, 10], 200);
  assert.equal(pick([0, 0, 0], [player, other]), 1);
  place(other, [0, 0, 45], 200);
  assert.equal(pick([0, 0, 0], [player, other]), 0);
});

test("the tail is draggable but the space below the exhaust still orbits", () => {
  const chase = Float32Array.of(0, 7.76, 31, 0, -6.35, 0, 48.45, 0, 0, 0);
  const camera = flightCamera(chase);
  const player = playerJet(chase, sky);
  const fin = project(camera, [2.6, 3.2, 5.3]);
  assert.equal(pickJet(camera, [player], 200, fin.x, fin.y, 10 / 720), 0);
  const below = project(camera, [0, -2.1, 7]);
  assert.equal(pickJet(camera, [player], 200, below.x, below.y, 10 / 720), -1);
});

test("changing distance and orbiting preserve the dragged jet's framing", () => {
  const player = playerJet(frame, sky);
  const camera = frameSubject(player.position, player.heading, 1.8);
  camera.bank = 37;
  place(
    player,
    shift(camera, player.position, camera.distance, 0.18, -0.13),
    200,
  );
  setDepth(camera, player, 200, 47);
  const center = position(player, 200);
  orbit(camera, -0.31, 0.08, false, center);
  const p = project(camera, center);
  near(p.x, 0.18);
  near(p.y, -0.13);
  near(p.depth, 47);
});
