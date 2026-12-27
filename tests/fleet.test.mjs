import assert from "node:assert/strict";
import test from "node:test";
import { actionFor, bindings, isStart } from "../src/controls.ts";
import { readWeapons, weaponFields } from "../src/weapons.ts";

// The fleet block sits before the four threat and 22 missile fields.
const fleetStart = weaponFields - 26 - 36;

function sample(header, ships) {
  const frame = new Float32Array(80 + weaponFields);
  frame.set(header, 80 + fleetStart);
  ships.forEach((ship, i) => frame.set(ship, 80 + fleetStart + 4 + i * 8));
  return readWeapons(frame).fleet;
}

const resolute = [1, 0.25, 0.5, 4000, 0, 0, 4000, 0];
const corvus = [2, -2, -2, 6000, 1.5, 0, -6000, 5];
const vulture = [3, -2, -2, 18000, 0.5, 16000, -8000, 6];

test("scenarios carry no fleet designations", () => {
  assert.equal(readWeapons(new Float32Array(weaponFields)).fleet, undefined);
});

test("each carrier is designated friendly, hostile or disabled", () => {
  const fleet = sample([2, 2, 6500, 1], [resolute, resolute, corvus, vulture]);
  assert.deepEqual(
    fleet.ships.map(({ name, status }) => [name, status]),
    [
      ["Resolute", "friendly"],
      ["Dauntless", "friendly"],
      ["Corvus", "hostile"],
      ["Vulture", "disabled"],
    ],
  );
  assert.equal(fleet.zone, "Corvus");
  assert.equal(fleet.ships[2].aircraft, 5);
  assert.ok(fleet.war && fleet.watching && !fleet.won);
});

test("peaceful roam lists our ships only and never reports a victory", () => {
  const absent = Array(8).fill(0);
  const fleet = sample([1, -1, 6500, 0], [resolute, resolute, absent, absent]);
  assert.equal(fleet.ships.length, 2);
  assert.equal(fleet.zone, undefined);
  assert.ok(!fleet.war && !fleet.won);
  const won = sample([2, -1, 6500, 0], [resolute, resolute, vulture, vulture]);
  assert.ok(won.won);
});

test("only the nine flight starts are treated as scenarios", () => {
  const starts = Object.keys(bindings).filter(isStart);
  assert.equal(starts.length, 9);
  assert.ok(isStart(actionFor({ code: "Digit4" })));
  assert.ok(!isStart(actionFor({ code: "Escape" })));
});
