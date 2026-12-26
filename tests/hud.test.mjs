import assert from "node:assert/strict";
import test from "node:test";
import { ballRadius, groundPath, project, ticks } from "../src/hud.ts";

test("the attitude ball keeps the nose direction at its centre", () => {
  const nose = project(90, 15, 90, 15);
  assert.ok(Math.hypot(nose.x, nose.y) < 1e-9);
  assert.ok(Math.abs(nose.depth - 1) < 1e-9);
  assert.ok(project(0, 0, 0, 20).y > 0, "nose up drops the horizon");
  assert.ok(project(0, 0, 0, -20).y < 0, "nose down raises the horizon");
  assert.ok(project(10, 0, 350, 0).x > 0, "bearings increase to the right");
  assert.ok(project(180, 0, 0, 0).depth < 0, "the far side stays hidden");
});

test("the ground fill meets the projected horizon", () => {
  for (const pitch of [-60, -20, 25, 70]) {
    const [, height, sweep] = groundPath(pitch).match(/A\S+ (\S+) 0 0 (\d)/);
    const y = Number(height) * (Number(sweep) ? -1 : 1);
    assert.ok(Math.abs(y - project(0, 0, 0, pitch).y) < 0.01);
    assert.ok(Math.abs(y) < ballRadius);
  }
});

test("tape ticks stay on round values within the visible span", () => {
  assert.deepEqual(ticks(407.3, 20, 10), [390, 400, 410, 420]);
  assert.deepEqual(ticks(2, 10, 5), [-5, 0, 5, 10]);
});
