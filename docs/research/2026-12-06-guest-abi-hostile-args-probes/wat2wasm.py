# /// script
# requires-python = ">=3.12"
# dependencies = ["wasmtime==51.0.0"]
# ///
# Converts each .wat given on the command line to a .wasm next to it (probe helper, scratch only).
import pathlib
import sys

import wasmtime

for arg in sys.argv[1:]:
    src = pathlib.Path(arg)
    src.with_suffix(".wasm").write_bytes(wasmtime.wat2wasm(src.read_text()))
    print("wrote", src.with_suffix(".wasm"))
