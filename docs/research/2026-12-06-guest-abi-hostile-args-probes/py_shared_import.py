# /// script
# requires-python = ">=3.12"
# dependencies = ["wasmtime==51.0.0"]
# ///
# #197 item 3 (scratch): does wasmtime-py 51.0.0 link a host-created SharedMemory into a shared import?
# usage (from the t197 dir): uv run --no-project py_shared_import.py guests/shared.wasm
import sys
import traceback
from importlib.metadata import version

from wasmtime import (
    Config,
    Engine,
    Instance,
    Linker,
    Memory,
    MemoryType,
    Module,
    SharedMemory,
    Store,
)

print("wasmtime-py", version("wasmtime"))
cfg = Config()
cfg.wasm_threads = True
cfg.shared_memory = True
engine = Engine(cfg)
store = Store(engine)
module = Module.from_file(engine, sys.argv[1])
imp = module.imports[0]
print(
    "import",
    imp.module,
    imp.name,
    type(imp.type).__name__,
    "is_shared=",
    imp.type.is_shared,
    "is_64=",
    imp.type.is_64,
)
ty = imp.type
sm = SharedMemory(engine, ty)
print("SharedMemory created:", type(sm).__name__)
for label, step in [
    (
        "Linker.define(SharedMemory)",
        lambda: Linker(engine).define(store, "env", "memory", sm),
    ),
    ("Instance(store, module, [SharedMemory])", lambda: Instance(store, module, [sm])),
]:
    try:
        step()
        print("OK", label)
    except Exception as e:
        print(
            "FAIL",
            label,
            "->",
            type(e).__module__ + "." + type(e).__name__ + ":",
            str(e).splitlines()[0] if str(e) else "",
        )
        print(
            "   last traceback line:", traceback.format_exc().strip().splitlines()[-1]
        )
# Binding evidence: does the defined-memory object expose anything for a module-defined memory?
print("Memory attributes:", sorted(a for a in dir(Memory) if not a.startswith("_")))
print(
    "SharedMemory attributes:",
    sorted(a for a in dir(SharedMemory) if not a.startswith("_")),
)
