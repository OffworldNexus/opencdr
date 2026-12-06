// #197 probe (scratch, not committed): can V8 stop a blocked memory.atomic.wait32?
// usage: node wait_v8.mjs worker <wasm> <wait_forever|wait_1ms|spin> <deadline_ms>
//        node wait_v8.mjs main   <wasm> <wait_forever|wait_1ms|spin> <vm_timeout_ms>
// Run every line under `timeout 20`: a line that prints nothing and exits 124 means "not interrupted".
import fs from 'node:fs';
import vm from 'node:vm';
import { Worker, isMainThread, workerData, parentPort } from 'node:worker_threads';
import { fileURLToPath } from 'node:url';

const self = fileURLToPath(import.meta.url);
// A module that imports env.memory gets a host-built 1..16 shared memory (the import case); others define their own.
const load = (wasm) => {
  const mod = new WebAssembly.Module(fs.readFileSync(wasm));
  const imports = WebAssembly.Module.imports(mod).length
    ? { env: { memory: new WebAssembly.Memory({ initial: 1, maximum: 16, shared: true }) } }
    : {};
  return new WebAssembly.Instance(mod, imports).exports;
};

if (!isMainThread) {
  const ex = load(workerData.wasm);
  parentPort.postMessage({ started: true });
  const ret = ex[workerData.fn](); // blocks here for wait_forever
  parentPort.postMessage({ done: ret });
} else {
  const [, , mode, wasm, fn, arg] = process.argv;
  if (mode === 'worker') {
    let ticks = 0;
    const beat = setInterval(() => { ticks++; }, 50); // main-thread liveness: 50 ms timer
    const alive = setInterval(() => console.log(`RESULT v8 main alive t=${(ticks * 0.05).toFixed(1)}s`), 2000);
    const w = new Worker(self, { workerData: { wasm, fn } });
    w.on('message', (m) => {
      if (m.done !== undefined) {
        console.log(`RESULT v8 worker returned ret=${m.done} (not interrupted)`);
        clearInterval(beat); clearInterval(alive);
      } else if (m.started) {
        setTimeout(() => {
          const t0 = performance.now();
          console.log('RESULT v8 worker terminate() called');
          w.terminate().then((code) => {
            console.log(`RESULT v8 worker terminate resolved code=${code} latency_ms=${(performance.now() - t0).toFixed(0)} main_ticks=${ticks}`);
            clearInterval(beat); clearInterval(alive);
          });
        }, Number(arg));
      }
    });
  } else if (mode === 'main') {
    const ex = load(wasm);
    const ctx = vm.createContext({ [fn]: ex[fn] });
    const t0 = performance.now();
    try {
      const ret = new vm.Script(`${fn}()`).runInContext(ctx, { timeout: Number(arg) });
      console.log(`RESULT v8 main vm returned ret=${ret}`);
    } catch (e) {
      console.log(`RESULT v8 main vm threw "${e.message}" after ${(performance.now() - t0).toFixed(0)} ms`);
    }
  }
}
