import assert from "node:assert/strict";
import test from "node:test";
import { actionFor, bindings, label, readAxes } from "../src/controls.ts";
import { flightConfig } from "../src/flight.ts";

function sample(codes, inverted = false) {
  const axes = new Float32Array(5);
  readAxes(new Set(codes), inverted, flightConfig.precisionScale, axes);
  return Array.from(axes);
}

test("each physical key has one action and gear cannot select a flight start", () => {
  const codes = Object.values(bindings).flat();
  assert.equal(new Set(codes).size, codes.length);
  assert.equal(actionFor({ code: "KeyL" }), "gear");
  assert.equal(label("gear"), "L");
  assert.equal(actionFor({ code: "KeyJ" }), "low");
  assert.equal(actionFor({ code: "KeyG" }), "settings");
  assert.equal(actionFor({ code: "KeyT", shiftKey: true }), "final");
  assert.equal(actionFor({ code: "KeyR", shiftKey: true }), "runway");
});

test("W/S pitch, Q/E roll and A/D steer independently of power and brakes", () => {
  assert.deepEqual(sample(["KeyW", "KeyQ", "KeyA"]), [-1, -1, -1, 0, 0]);
  assert.deepEqual(sample(["KeyS", "KeyE", "KeyD"]), [1, 1, 1, 0, 0]);
  assert.deepEqual(sample(["KeyW", "ArrowUp", "KeyE"], true), [1, 1, 0, 0, 0]);
  assert.deepEqual(
    sample(["KeyQ", "ArrowRight", "KeyW", "KeyS", "KeyA", "KeyD"]),
    [0, 0, 0, 0, 0],
  );
  assert.deepEqual(sample(["ShiftLeft", "KeyS"]), [1, 0, 0, 1, 0]);
  assert.deepEqual(sample(["ControlRight", "KeyX", "KeyA"]), [0, 0, -1, -1, 1]);
});

test("both power keys cancel; fine control scales only the stick and rudder", () => {
  assert.deepEqual(sample(["ShiftRight", "ControlLeft"]), [0, 0, 0, 0, 0]);
  assert.deepEqual(sample(["ShiftLeft", "ShiftRight"]), [0, 0, 0, 1, 0]);
  const fine = Math.fround(flightConfig.precisionScale);
  assert.deepEqual(
    sample(["KeyZ", "KeyW", "KeyE", "KeyA", "ControlLeft", "KeyX"]),
    [-fine, fine, -fine, -1, 1],
  );
});

test("Ctrl permits flight inputs but not reset shortcuts, Meta and Alt stay with the browser", () => {
  for (const code of [
    "ControlLeft",
    "ControlRight",
    "KeyQ",
    "KeyW",
    "KeyE",
    "KeyA",
    "KeyS",
    "KeyD",
    "KeyX",
    "KeyL",
  ]) {
    assert.ok(actionFor({ code, ctrlKey: true }));
  }
  for (const code of ["KeyR", "KeyT", "KeyO", "KeyK", "KeyJ"]) {
    assert.equal(actionFor({ code, ctrlKey: true }), undefined);
  }
  for (const modifier of ["metaKey", "altKey", "isComposing"]) {
    assert.equal(actionFor({ code: "KeyW", [modifier]: true }), undefined);
  }
});
