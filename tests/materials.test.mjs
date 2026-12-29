import assert from "node:assert/strict";
import { createReadStream } from "node:fs";
import { Readable } from "node:stream";
import test from "node:test";
import { streamDetail } from "../src/materials.ts";

test("8K materials stream complete, block-aligned mip chains before becoming visible", async (t) => {
  t.mock.method(globalThis, "fetch", async (path) => {
    const file = new URL(`../public/${path}`, import.meta.url);
    return new Response(Readable.toWeb(createReadStream(file)));
  });
  globalThis.requestAnimationFrame = setImmediate;
  t.after(() => delete globalThis.requestAnimationFrame);
  let layer = 0;
  let mip = 0;
  let row = 0;
  const visible = [];
  const engine = {
    supportsDetail: () => true,
    uploadDetail(index, level, start, data) {
      assert.deepEqual([index, level, start], [layer, mip, row]);
      const width = 8192 >> mip;
      assert.equal(data.length % (width * 4), 0);
      row += data.length / width;
      assert.ok(row <= width);
      if (row === width) {
        row = 0;
        if (++mip === 12) {
          mip = 0;
          layer++;
        }
      }
    },
    activateDetail(count) {
      assert.equal(count, layer);
      visible.push(count);
    },
  };
  let redraws = 0;
  await streamDetail(engine, new AbortController().signal, () => redraws++);
  assert.deepEqual(visible, [3, 4, 5]);
  assert.equal(redraws, 3);
});

test("unsupported devices and missing maps keep the initial materials", async (t) => {
  const fetch = t.mock.method(
    globalThis,
    "fetch",
    async () => new Response(null, { status: 404 }),
  );
  const engine = { supportsDetail: () => false };
  const signal = new AbortController().signal;
  await streamDetail(engine, signal, assert.fail);
  assert.equal(fetch.mock.callCount(), 0);
  engine.supportsDetail = () => true;
  await assert.rejects(
    streamDetail(engine, signal, assert.fail),
    /Missing livery/,
  );
});
