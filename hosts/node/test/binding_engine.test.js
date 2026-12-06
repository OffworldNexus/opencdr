// The engine shared by calls (HOST-1): many documents on one engine, the thread pool, the synchronous call, and a policy list
// tried in order. No timing assertions: the checks are about results.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { Engine } from "../index.js";

const fixtures = new URL("../../../dist/fixtures/", import.meta.url);
const read = (name) => readFileSync(new URL(name, fixtures));
const engine = new Engine();
const PNG = { kind: "image", outputFormat: "png" };

test("WALL-4 eight concurrent disarms on one engine agree", async () => {
  const source = read("rgba16.png");
  const expected = (await engine.disarm(source, PNG)).bytes;
  const results = await Promise.all(Array.from({ length: 8 }, () => engine.disarm(source, PNG)));
  for (const result of results) assert.ok(result.bytes.equals(expected));
});

test("HOST-1 disarmSync gives the same bytes as the asynchronous call", async () => {
  const source = read("gray8.png");
  const asynchronous = await engine.disarm(source, PNG);
  assert.ok(engine.disarmSync(source, PNG).bytes.equals(asynchronous.bytes));
});

test("HOST-1 a list of policies is tried in order and names the winner", async () => {
  const tiny = { name: "tiny", kind: "image", outputFormat: "png", maxDimensions: [4, 4], oversize: "reject" };
  const wide = { name: "wide", kind: "image", outputFormat: "png" };
  const result = await engine.disarm(read("gray8.png"), [tiny, wide]);
  assert.equal(result.status, "disarmed");
  assert.equal(result.matched.position, 2);
  assert.equal(result.matched.name, "wide");
});

test("HOST-1 a policy that is not an object is a usage error", async () => {
  await assert.rejects(engine.disarm(read("gray8.png"), ["image"]), (error) => error.code === "usage");
});
