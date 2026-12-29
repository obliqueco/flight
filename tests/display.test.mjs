import assert from "node:assert/strict";
import test from "node:test";
import { extendRange } from "../src/display.js";

test("extended presentation preserves the WebGPU device and canvas options", () => {
  const original = {
    device: {},
    format: "rgba16float",
    usage: 16,
    alphaMode: "opaque",
    toneMapping: { mode: "standard" },
  };
  let config = original;
  const canvas = {
    getContext: () => ({
      getConfiguration: () => config,
      configure: (next) => (config = next),
    }),
  };
  assert.equal(extendRange(canvas), true);
  assert.deepEqual(config, { ...original, toneMapping: { mode: "extended" } });
  assert.equal(config.device, original.device);
});

test("missing, ignored or rejected extended tone mapping requests fall back to SDR", () => {
  const getConfiguration = () => ({
    format: "rgba16float",
    toneMapping: { mode: "standard" },
  });
  for (const context of [
    {},
    { getConfiguration, configure() {} },
    {
      getConfiguration,
      configure() {
        throw new TypeError("Unsupported tone mapping");
      },
    },
  ]) {
    assert.equal(extendRange({ getContext: () => context }), false);
  }
});
