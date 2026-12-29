import assert from "node:assert/strict";
import test from "node:test";
import { referenceFlight } from "../src/reference.ts";

function measure(t, query, samples) {
  const run = referenceFlight(
    `?reference=procedural&frame=${60 + samples.length}&${query}`,
  );
  const renderer = {
    counts: Uint32Array.of(3, 3, 0),
    frameCounts() {
      return this.counts.slice();
    },
  };
  const info = t.mock.method(console, "info", () => {});
  for (let frame = 0; frame < 60; frame++) {
    renderer.counts[0]++;
    renderer.counts[1]++;
    assert.equal(run.complete(120, 110, 0.6, renderer), false);
  }
  for (const [i, { ms, gpu, scale, rays, wet }] of samples.entries()) {
    renderer.counts[0]++;
    renderer.counts[1] += Number(rays);
    renderer.counts[2] += Number(wet);
    assert.equal(
      run.complete(ms, gpu, scale, renderer),
      i === samples.length - 1,
    );
  }
  assert.equal(info.mock.callCount(), 1);
  const [label, stats] = info.mock.calls[0].arguments;
  assert.equal(label, "Reference flight");
  return stats;
}

test("measurement excludes warm-up and counts submissions, not nominal ticks", (t) => {
  const stats = measure(t, "scene=runway&weather=Rain&adaptive=1", [
    { ms: 16, gpu: 13, scale: 1, rays: true, wet: true },
    { ms: 34, gpu: 0, scale: 0.8, rays: false, wet: false },
  ]);
  assert.equal(stats.start, "runway");
  assert.equal(stats.weather, "Rain");
  assert.equal(stats.adaptive, true);
  assert.equal(stats.rayTracing, true);
  assert.equal(stats.fps, 40);
  assert.equal(stats.submitted, 2);
  assert.equal(stats.tracingEnabled, 1);
  assert.equal(stats.tracedPlanes, 1);
  assert.equal(stats.missed60, 1);
  assert.equal(stats.frameMs.p95, 34);
  assert.equal(stats.scale.mean, 0.9);
  assert.equal(stats.gpuMs.count, 1);
  assert.equal(stats.gpuMs.median, 13);
});

for (const query of ["rays=0", "quality=Low"]) {
  test(`reference respects ${query} without GPU timestamps`, (t) => {
    const stats = measure(t, query, [
      { ms: 16, gpu: 0, scale: 1, rays: false, wet: false },
    ]);
    assert.equal(stats.adaptive, false);
    assert.equal(stats.rayTracing, false);
    assert.equal(stats.tracingEnabled, 0);
    assert.equal(stats.tracedPlanes, 0);
    assert.deepEqual(stats.gpuMs, { count: 0 });
  });
}
