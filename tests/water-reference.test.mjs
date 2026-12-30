import assert from "node:assert/strict";
import test from "node:test";
import { referenceFlight } from "../src/reference.ts";

test("water cameras are confined to explicit procedural reference routes", () => {
  assert.equal(referenceFlight("?water=river"), undefined);
  for (const params of [
    "reference=kalalau&water=lake",
    "reference=procedural&water=unknown",
    "reference=procedural&scene=low&water=skim",
  ])
    assert.equal(referenceFlight(`?${params}`).water, undefined);
});

for (const name of ["lake", "shower", "river", "ocean", "skim"]) {
  test(`${name} advances two flight ticks per frame and submits one view`, () => {
    const { water, settings } = referenceFlight(
      `?reference=procedural&water=${name}`,
    );
    const rain = ["shower", "river"].includes(name);
    assert.equal(settings.weather, rain ? "Rain" : "Clear");
    let resets = 0;
    const ticks = [];
    const views = [];
    const engine = {
      reset() {
        resets++;
      },
      setFront(_, peak) {
        assert.equal(peak > 0, rain);
      },
      setWeather(_, precipitation) {
        assert.equal(precipitation > 0, rain);
      },
      track(dt, _, speed, altitude, pose) {
        ticks.push(dt);
        assert.equal(pose.length, 22);
        assert.equal(altitude < 10 && speed > 150, name === "skim");
      },
      frame(view) {
        assert.equal(view, 3);
        views.push("wake");
      },
      photoFrame(_, fraction, lens) {
        assert.equal(fraction, 1);
        assert.equal(lens.length, 13);
        assert.ok(lens.every(Number.isFinite));
        views.push(lens.slice());
        return true;
      },
    };
    water.draw(engine, false);
    water.draw(engine, true);
    water.draw(engine, true);
    assert.equal(resets, 1);
    assert.deepEqual(ticks, [0, 1 / 120, 1 / 120, 1 / 120, 1 / 120]);
    assert.equal(views.length, 3);
    if (name === "skim") {
      assert.deepEqual(views, ["wake", "wake", "wake"]);
      engine.track = () => true;
      assert.throws(() => water.draw(engine, true), /Unexpected contact/);
    } else {
      assert.notEqual(views[0][0], views[1][0]);
      engine.photoFrame = () => false;
      assert.throws(() => water.draw(engine, true), /not submitted/);
    }
  });
}
