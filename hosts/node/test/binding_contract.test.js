// The Node binding's contract: result objects with `status`, the one thrown error (UsageError), camelCase keys and
// spelling, the input types it accepts, and the caps (SEC 2, SEC 3). Story expectations of the refusals live in the e2e
// table and the Rust tests; these tests are about the binding.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { Engine, UsageError, disarm } from "../index.js";

const fixtures = new URL("../../../dist/fixtures/", import.meta.url);
const read = (name) => readFileSync(new URL(name, fixtures));
const PNG_SIGNATURE = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
const engine = new Engine();

const isWebp = (bytes) => bytes.subarray(0, 4).toString("latin1") === "RIFF" && bytes.subarray(8, 12).toString("latin1") === "WEBP";

test("HOST-2 the quickstart resolves a disarmed object with its bytes", async () => {
  const result = await engine.disarm(read("gray8.png"), {
    kind: "image",
    maxDimensions: [2048, 2048],
  });
  assert.equal(result.status, "disarmed");
  assert.equal(result.format, "webp");
  assert.ok(isWebp(result.bytes));
});

test("DX-1 a policy with no outputFormat resolves a WebP, the default this build offers", async () => {
  const result = await engine.disarm(read("gray8.png"), { kind: "image" });
  assert.equal(result.status, "disarmed");
  assert.equal(result.format, "webp");
  assert.ok(isWebp(result.bytes));
});

test("HOST-1 a refusal resolves a rejected object with camelCase keys, not an error", async () => {
  const result = await engine.disarm(read("gray8.png"), {
    kind: "image",
    outputFormat: "png",
    maxDimensions: [8, 8],
    oversize: "reject",
  });
  assert.equal(result.status, "rejected");
  assert.equal(result.code, "dimensions-exceeded");
  assert.equal(result.key, "maxDimensions");
  assert.deepEqual(result.limit, [8, 8]);
  assert.match(result.message, /change:/);
});

test("HOST-1 a snake_case key is a usage error with a camelCase hint and camelCase valid keys", async () => {
  await assert.rejects(engine.disarm(read("gray8.png"), { kind: "image", max_dimensions: [16, 16] }), (error) => {
    assert.ok(error instanceof UsageError);
    assert.match(error.message, /did you mean maxDimensions/);
    assert.ok(error.valid.includes("maxDimensions"));
    assert.ok(!error.valid.includes("max_dimensions"));
    return true;
  });
});

test("HOST-1 a usage error reports the key in camelCase", async () => {
  await assert.rejects(engine.disarm(read("gray8.png"), { kind: "image", outputFormat: "png", quality: 80 }), (error) => {
    assert.ok(error instanceof UsageError);
    assert.equal(error.key, "quality");
    return true;
  });
});

test("HOST-1 a non-text name is a usage error", async () => {
  await assert.rejects(engine.disarm(read("gray8.png"), { kind: "image", name: 5 }), UsageError);
});

test("HOST-1 an undefined top-level key is absent, a null nested value is refused by its key", async () => {
  const absent = await engine.disarm(read("gray8.png"), { kind: "image", outputFormat: "png", maxDimensions: undefined });
  assert.equal(absent.status, "disarmed");
  await assert.rejects(engine.disarm(read("gray8.png"), { kind: "image", inputFormats: ["png", null] }), (error) => {
    assert.ok(error instanceof UsageError);
    assert.equal(error.key, "inputFormats");
    return true;
  });
});

test("SEC-2 a value nested twenty thousand deep is a usage error, not a crash", async () => {
  let nested = [];
  for (let depth = 0; depth < 20_000; depth++) nested = [nested];
  await assert.rejects(engine.disarm(read("gray8.png"), { kind: "image", inputFormats: nested }), (error) => {
    assert.ok(error instanceof UsageError);
    assert.match(error.message, /nested, long or large/);
    return true;
  });
});

test("SEC-2 a list of five million items is refused", async () => {
  const items = new Array(5_000_000).fill(0);
  await assert.rejects(engine.disarm(read("gray8.png"), { kind: "image", inputFormats: items }), (error) => {
    assert.ok(error instanceof UsageError);
    return true;
  });
});

test("SEC-3 input that is not a Buffer or Uint8Array is a TypeError that names the type", async () => {
  await assert.rejects(engine.disarm("not bytes", { kind: "image" }), (error) => {
    assert.ok(error instanceof TypeError);
    assert.match(error.message, /got string/);
    return true;
  });
});

test("SEC-3 a view over a SharedArrayBuffer is refused", async () => {
  const shared = new Uint8Array(new SharedArrayBuffer(16));
  await assert.rejects(engine.disarm(shared, { kind: "image" }), TypeError);
});

test("SEC-3 an oversized input is refused before any copy", async () => {
  const result = await engine.disarm(read("big.png"), { kind: "image", outputFormat: "png", maxInputBytes: "1KiB" });
  assert.equal(result.status, "rejected");
  assert.equal(result.code, "input-bytes-exceeded");
});

test("HOST-1 a Buffer and a Uint8Array of the same bytes give the same bytes", async () => {
  const buffer = read("gray8.png");
  const view = new Uint8Array(buffer);
  const first = await engine.disarm(buffer, { kind: "image", outputFormat: "png" });
  const second = await engine.disarm(view, { kind: "image", outputFormat: "png" });
  assert.ok(first.bytes.equals(second.bytes));
});

test("HOST-1 the convenience disarm gives the engine's bytes", async () => {
  const buffer = read("gray8.png");
  const policy = { kind: "image", outputFormat: "png" };
  assert.ok((await disarm(buffer, policy)).bytes.equals((await engine.disarm(buffer, policy)).bytes));
});
