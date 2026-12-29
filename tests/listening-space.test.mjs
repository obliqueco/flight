import assert from "node:assert/strict";
import test from "node:test";
import { localPaths } from "../src/listening-space.ts";

for (const space of ["cockpit", "interface"]) {
  test(`${space} reflections arrive after the direct sound and retain stereo direction`, () => {
    const left = localPaths(space, -1);
    const right = localPaths(space, 1);
    assert.equal(left.length, 4);
    assert.ok(left[0].position[0] < 0);
    for (let i = 0; i < left.length; i++) {
      const path = left[i];
      assert.equal(path.position[0], -right[i].position[0]);
      assert.equal(path.delay, right[i].delay);
      assert.equal(path.delay, Math.hypot(...path.position) / 343);
      if (!i) continue;
      assert.ok(path.gain > 0 && path.gain < left[0].gain);
      assert.ok(path.delay > left[0].delay && path.delay < 0.05);
      assert.ok(path.cutoff < left[0].cutoff);
    }
    assert.ok(left[3].delay > left[1].delay);
    assert.ok(left[3].gain < left[1].gain);
  });
}
