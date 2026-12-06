// Differential test: the shipped wasm module (V8, fresh instance per document) vs the native Lean binary.
//
// Usage: node cases.mjs <shipped.wasm> <native-verify> [test.wasm] [measure.wasm]
//   test.wasm    built with -DOPENCDR_TEST: allocator requests that must trap (kinds 0-2) or succeed (kind 3)
//   measure.wasm built with -DOPENCDR_MEASURE: prints the arena bytes bumped by each document
//
// Limits of this check (see the note): the native binary comes from the SAME Lean emitter and lean.h, so it
// catches target-dependent divergence only. The independent oracle is the kernel-evaluated examples in
// Verify/KernelCases.lean, which run in the run-wasm.sh gate.
import fs from "node:fs";
import { spawnSync } from "node:child_process";

const [shippedPath, nativePath, testPath, measurePath] = process.argv.slice(2);
const shippedModule = await WebAssembly.compile(fs.readFileSync(shippedPath));
const INBUF = 64 * 1024;

const frames = (n) => Array.from({ length: n }, (_, i) => [1 + (i % 2), i % 128]).flat();
const u32 = (n) => [n & 255, (n >>> 8) & 255, (n >>> 16) & 255, n >>> 24];
const cases = {
  valid2: [...u32(2), 1, 5, 2, 7],
  badTag: [...u32(1), 9, 128],
  nonCanonical: [...u32(1), 1, 128],
  truncatedHeader: [1, 0],
  truncatedFrame: [...u32(1)],
  trailing: [...u32(0), 7],
  tooMany: [...u32(2049)],
  empty: [],
  headerFF: [255, 255, 255, 255],
  headerBit31: [0, 0, 0, 128],
  headerBit24: [0, 0, 0, 1],
  headerLow16: [255, 255, 0, 0],
  max1024: [...u32(1024), ...frames(1024)],
  zeroFrames: [...u32(0)],
  big64k: [...u32(1024), ...frames(1024), ...new Array(INBUF - 4 - 2048).fill(0)],
  oversize: new Array(INBUF + 1).fill(0), // host-level outcome, the verifier never runs
};
const OUT_INPUT_TOO_LARGE = -1000;

async function fresh(module) {
  return (await WebAssembly.instantiate(module, {})).exports; // one instance per document
}

let agree = 0, total = 0, maxHeap = 0;
for (const [name, bytes] of Object.entries(cases)) {
  total++;
  let w, expect;
  if (bytes.length > INBUF) {
    w = OUT_INPUT_TOO_LARGE; expect = OUT_INPUT_TOO_LARGE;
  } else {
    const ex = await fresh(shippedModule);
    new Uint8Array(ex.memory.buffer, ex.opencdr_input(), bytes.length).set(bytes);
    w = ex.opencdr_verify(bytes.length);
    const nat = spawnSync(nativePath, { input: Buffer.from(bytes) });
    const out = nat.stdout.toString().trim();
    const m = out.match(/^ok (\d+)$/);
    expect = m ? Number(m[1]) : -1 - Number(out.replace("rejected ", ""));
    if (measurePath) {
      const mx = await fresh(await WebAssembly.compile(fs.readFileSync(measurePath)));
      new Uint8Array(mx.memory.buffer, mx.opencdr_input(), bytes.length).set(bytes);
      mx.opencdr_verify(bytes.length);
      const used = mx.opencdr_heap_used();
      maxHeap = Math.max(maxHeap, used);
    }
  }
  if (w === expect) agree++;
  console.log(`${name.padEnd(16)} wasm=${String(w).padStart(6)} expected=${String(expect).padStart(6)} ${w === expect ? "OK" : "MISMATCH"}`);
}
console.log(`agree ${agree}/${total}`);
if (measurePath) console.log(`arena bytes bumped, max over the cases (fresh instance per document): ${maxHeap}`);

if (testPath) {
  const tm = await WebAssembly.compile(fs.readFileSync(testPath));
  let pass = 0;
  for (const [kind, want] of [[0, "trap"], [1, "trap"], [2, "trap"], [3, 1], [4, "trap"], [5, "trap"]]) {
    const ex = await fresh(tm);
    let got;
    try { got = ex.opencdr_test_alloc(kind); } catch (e) { got = "trap"; }
    const ok = got === want;
    if (ok) pass++;
    console.log(`alloc kind ${kind}: ${String(got).padEnd(5)} expected ${String(want).padEnd(5)} ${ok ? "OK" : "MISMATCH"}`);
  }
  console.log(`alloc tests ${pass}/6`);
}
