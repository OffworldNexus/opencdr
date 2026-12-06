# /// script
# requires-python = ">=3.12"
# dependencies = ["wasmtime==51.0.0"]
# ///
# #197 probe (scratch, not committed): wasmtime-py 51.0.0 epoch or fuel against a blocked wait32
# on a module-defined shared memory. usage: wait_py.py <wasm> <none|epoch|fuel> <wait_forever|wait_1ms|spin>
import sys
import threading
import time

from wasmtime import Config, Engine, Instance, Module, Store

wasm, mode, fn = sys.argv[1:4]
cfg = Config()
cfg.wasm_threads = True
cfg.shared_memory = True
cfg.epoch_interruption = mode == "epoch"
cfg.consume_fuel = mode == "fuel"
engine = Engine(cfg)
store = Store(engine)
if mode == "epoch":
    store.set_epoch_deadline(1)

    def tick():
        while True:
            time.sleep(0.01)
            engine.increment_epoch()

    threading.Thread(target=tick, daemon=True).start()
if mode == "fuel":
    store.set_fuel(100_000_000)
module = Module.from_file(engine, wasm)
inst = Instance(store, module, [])
t0 = time.perf_counter()
try:
    ret = inst.exports(store)[fn](store)
    print(
        f"RESULT py wasmtime-51.0.0 mode={mode} export={fn} ret={ret} ms={(time.perf_counter() - t0) * 1000:.0f}"
    )
except Exception as e:
    msg = " | ".join(line.strip() for line in str(e).splitlines() if line.strip())[:300]
    print(
        f"RESULT py wasmtime-51.0.0 mode={mode} export={fn} trap={type(e).__name__}: {msg} ms={(time.perf_counter() - t0) * 1000:.0f}"
    )
