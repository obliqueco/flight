import assert from "node:assert/strict";
import test from "node:test";
import create from "../public/jsbsim/fdm.mjs";
import { Flight } from "../src/flight.ts";
import { blendWrap, flightCues, flightMix } from "../src/audio.ts";

test("the loop continues into the matching guard without doubling or skipping samples", () => {
  for (const rate of [44100, 48000]) {
    const start = Math.round(rate * 0.15);
    const end = start + rate;
    const pcm = Float32Array.from({ length: end + start }, (_, i) =>
      Math.sin((((i + rate - start) % rate) * 2 * Math.PI * 317) / rate),
    );
    const original = pcm.slice();
    blendWrap(pcm, start, end);
    assert.deepEqual(pcm, original);
    pcm[start] += 0.05;
    blendWrap(pcm, start, end);
    assert.equal(pcm[start], pcm[end]);
    assert.deepEqual(pcm.subarray(start + 1), original.subarray(start + 1));
  }
});

test("a deck landing sounds different before the hook catches, and each deck event plays once", async () => {
  const flight = new Flight(await create());
  flight.startCarrier(20);
  const ready = flightMix(flight, 0);
  const axes = Float32Array.of(0, 0, 0, 1, 0);
  const world = { groundHeight: () => 20, track: () => false };
  for (let i = 0; i < 180; i++) flight.advance(1 / 60, axes, world);
  const launching = flightMix(flight, 0);
  const cues = flightCues(ready, launching);
  assert.equal(cues.filter((cue) => cue.name === "catapult").length, 1);
  assert.deepEqual(flightCues(launching, launching), []);
  assert.ok(launching.layers.compressor.gain > ready.layers.compressor.gain);
  assert.equal(launching.layers.canopy.gain, 0);
  assert.ok(flightMix(flight, 1).layers.canopy.gain > 0);
  flight.deck = undefined;
  const rolling = flightMix(flight, 0, true);
  const runway = flightMix(flight, 0, false);
  assert.ok(rolling.contact.roll > 0 && rolling.contact.onDeck);
  assert.ok(rolling.layers.runway.rate > runway.layers.runway.rate);
  flight.deck = "arrest";
  const caught = flightMix(flight, 0, true);
  assert.deepEqual(
    flightCues(rolling, caught).map((cue) => cue.name),
    ["wire"],
  );
  assert.deepEqual(flightCues(caught, caught), []);
});
