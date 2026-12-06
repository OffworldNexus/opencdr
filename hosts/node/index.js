// OpenCDR for Node: disarm a file into a fresh one that fits a policy.
//
//   import { readFile, writeFile } from "node:fs/promises";
//   import { disarm } from "opencdr";
//   const result = await disarm(await readFile("upload.png"), { kind: "image", maxDimensions: [2048, 2048], outputFormat: "png" });
//   if (result.status === "disarmed") await writeFile("clean.png", result.bytes);
//
// A policy is a plain object with the keys in camelCase (`maxDimensions`); snake_case is a usage error with a hint. A list
// of policies is tried in order and the first that disarms wins. A wrong policy throws UsageError before any input is read;
// a refused document resolves `{ status: "rejected", code, key, limit, change, message, reasons }`.
//
// Threads: `disarm` runs on the libuv thread pool, so the JavaScript thread does not wait. The first disarm of an Engine
// compiles the modules, on the pool; keep one Engine for many documents. The convenience `disarm()` builds an Engine per
// call, so it compiles the modules every time: use `new Engine()` in a loop.
import { NativeEngine } from "./native.js";
import { OpencdrError, UsageError } from "./errors.js";
import { resultOf } from "./results.js";

export { OpencdrError, UsageError } from "./errors.js";

/** One engine, reused for every document. Create it once; the modules compile on its first disarm, on the thread pool. */
export class Engine {
  #host;

  constructor() {
    this.#host = new NativeEngine();
  }

  /** Disarms `input` (a Buffer or Uint8Array) under `policy` (an object, or an array of objects, tried in order). */
  async disarm(input, policy) {
    assertInput(input);
    return resultOf(await this.#host.disarm(input, settingsJson(policy)));
  }

  /** As disarm(), on the calling thread. Blocks until the document is done. */
  disarmSync(input, policy) {
    assertInput(input);
    return resultOf(this.#host.disarmSync(input, settingsJson(policy)));
  }
}

/** Disarms `input` under `policy`, on an Engine built for this one call (the modules compile again; see Engine). */
export async function disarm(input, policy) {
  return new Engine().disarm(input, policy);
}

/** Refuses any input but a Buffer or Uint8Array, and a view over shared memory, which another thread may change. */
function assertInput(input) {
  if (!(input instanceof Uint8Array)) {
    const got = input === null ? "null" : typeof input === "object" ? input.constructor?.name ?? "object" : typeof input;
    throw new TypeError(`input must be a Buffer or Uint8Array, got ${got}`);
  }
  if (input.buffer instanceof SharedArrayBuffer) {
    throw new TypeError("input must not be a view over a SharedArrayBuffer: copy it into a Buffer first");
  }
}

/**
 * The policy as the native host reads it: JSON text, one object per alternative. A value nested or sized beyond the caps
 * fails the JSON encoding (a RangeError in V8, or a native refusal) and is reported with the same usage text the Rust and
 * Python hosts print.
 */
function settingsJson(policy) {
  const list = settingsOf(policy);
  try {
    return JSON.stringify(list);
  } catch (error) {
    if (error instanceof RangeError) {
      throw new UsageError(
        "error[usage]: a value is nested, long or large beyond its cap; valid: lists nested up to 3 deep, lists of up to 64 items, text of up to 4096 bytes",
        { key: null, valid: [] },
      );
    }
    throw error;
  }
}

/** The policy objects as the native host reads them: one object per alternative, `undefined` and `null` keys dropped. */
function settingsOf(policy) {
  const list = Array.isArray(policy) ? policy : [policy];
  return list.map((entry) => {
    if (entry === null || typeof entry !== "object" || Array.isArray(entry)) {
      throw new UsageError("error[usage]: a policy is an object of keys and values", { key: null, valid: [] });
    }
    return Object.fromEntries(
      Object.entries(entry).filter(([, value]) => value !== undefined && value !== null),
    );
  });
}
