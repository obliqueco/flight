import assert from "node:assert/strict";
import test from "node:test";
import {
  defaults,
  loadSettings,
  presets,
  renderSize,
  saveSettings,
} from "../src/settings.ts";

test("quality presets increase resolution, cloud detail and reflection work", () => {
  const levels = Object.keys(presets);
  assert.deepEqual(levels, [
    "Ultra Low",
    "Low",
    "Medium",
    "High",
    "Ultra",
    "Epic",
  ]);
  assert.equal(presets["Ultra Low"].reflectionSteps, 0);
  for (let i = 1; i < levels.length; i++) {
    const lower = presets[levels[i - 1]];
    const higher = presets[levels[i]];
    for (const key of Object.keys(lower)) assert.ok(higher[key] > lower[key]);
  }
  assert.deepEqual(
    levels.map((level) => renderSize(1920, 1080, 1, level).width),
    [960, 1248, 1536, 1920, 2560, 2880],
  );
});

test("High keeps the original pixel budget on high-DPI displays", () => {
  assert.equal(defaults.quality, "High");
  const { width, height } = renderSize(1440, 900, 2, defaults.quality);
  assert.ok(Math.abs(width * height - 2_100_000) < 2000);
  assert.ok(Math.abs(width / height - 1.6) < 0.001);
  assert.deepEqual(renderSize(0, 0, 1, "Ultra Low"), { width: 1, height: 1 });
  assert.equal(renderSize(12000, 100, 2, "Ultra").width, 8192);
  assert.deepEqual(renderSize(1920, 1080, 2, "Epic"), {
    width: 3840,
    height: 2160,
  });
});

test("preferences round-trip and invalid fields fall back independently", (t) => {
  const previous = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
  const store = new Map();
  Object.defineProperty(globalThis, "localStorage", {
    configurable: true,
    value: {
      getItem: (key) => store.get(key),
      setItem: (key, value) => store.set(key, value),
    },
  });
  t.after(() => {
    if (previous) Object.defineProperty(globalThis, "localStorage", previous);
    else delete globalThis.localStorage;
  });
  const settings = { ...defaults, quality: "Low", volume: 47, sound: true };
  assert.equal(saveSettings(settings), true);
  assert.deepEqual(loadSettings(), settings);
  const epic = { ...settings, quality: "Epic" };
  assert.equal(saveSettings(epic), true);
  assert.deepEqual(loadSettings(), epic);
  const [key] = store.keys();
  store.set(
    key,
    '{"quality":"constructor","volume":101,"markers":"no","showFps":true}',
  );
  assert.deepEqual(loadSettings(), { ...defaults, showFps: true });
  store.set(key, "{");
  assert.deepEqual(loadSettings(), defaults);
  delete globalThis.localStorage;
  assert.equal(saveSettings(settings), false);
  assert.deepEqual(loadSettings(), defaults);
});
