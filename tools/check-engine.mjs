import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { FixedStep } from "@strata/engine";

const metadata = JSON.parse(
  execFileSync("cargo", [
    "metadata",
    "--locked",
    "--no-deps",
    "--format-version=1",
  ]),
);
const game = metadata.packages.find((p) => p.name === "vector-game");
assert.deepEqual(
  [...new Set(game.dependencies.map((d) => d.name))],
  ["strata-engine"],
  "Vector must use the engine facade, including in its build script",
);

const read = (path) => JSON.parse(readFileSync(path, "utf8"));
const archive = read("package.json").dependencies["@strata/engine"];
const commit = archive.split("/").at(-1);
assert.match(commit, /^[a-f0-9]{40}$/);
assert.equal(
  archive,
  `https://codeload.github.com/obliqueco/strata/tar.gz/${commit}`,
);
const installed =
  read("package-lock.json").packages["node_modules/@strata/engine"];
assert.equal(installed.resolved, archive);
assert.ok(
  installed.integrity,
  "The engine archive must have a locked checksum",
);
for (const pkg of metadata.packages) {
  for (const dep of pkg.dependencies.filter((d) =>
    d.name.startsWith("strata-"),
  )) {
    assert.equal(dep.name, "strata-engine");
    assert.equal(
      dep.source,
      `git+https://github.com/obliqueco/strata.git?rev=${commit}`,
      `${pkg.name} must use the same engine revision as the browser`,
    );
  }
}
assert.equal(new FixedStep(120).advance(1 / 60), 2);
console.log(`Rust and browser use obliqueco/strata at ${commit}`);
