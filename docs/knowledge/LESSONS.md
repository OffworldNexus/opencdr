# Lessons

Non-obvious traps and their fixes, appended by `expert` and `researcher`. Read before touching the area. Newest last.

## Seeded at bootstrap

- **First crate:** Cargo rejects `members = ["crates/*"]` while `crates/` is empty, so the workspace starts with `members = []`. The epic that creates the first crate switches it to `["crates/*"]`, commits `Cargo.lock` (the Makefile uses `--locked`) and adds `[lints] workspace = true` to each crate. Each crate also inherits every `[workspace.package]` field (`version`, `edition`, `rust-version`, `license`, `repository`, `publish`), otherwise Cargo warns about unused fields.
- **Gates that are not wired:** `make cve`, `budgets`, `e2e-hosts`, `fuzz` and `wasm` print `NOT WIRED` until `scripts/<name>.sh` exists; `make wiring` fails while any is missing. A wired gate must fail when it ran zero tests.
- **Corpus files are never opened by hand:** only `make cve` and the fuzz targets touch them (AGENTS.md rule 9).
- **No `python`/`python3`/`pip`:** use `uv run --no-project` and `uvx --offline`.
- **wasmtime 51 flags for memory types (#99):** `wasm_threads` defaults on but `Config::shared_memory` defaults off, so a shared import compiles yet the host cannot create its `SharedMemory`; `wasm_memory64` defaults off. In wasmtime-py 51.0.0 these are setter properties (`cfg.wasm_threads = True`) and `MemoryType.is_64` / `is_shared` are properties, not methods; `SharedMemory` fails to link (`TypeError` from the ctypes pointer type), so shared memory cannot be run from Python yet.
- **V8 accepts shared, i64 and module-defined memory with no flag (#99):** `WebAssembly.Module.imports` never lists a memory the module defines, so the host's own i32 memory only refuses imports; a section scan before instantiation is the only guard for a defined memory. A host that builds memory from the guest's declared type is exposed.
- **wasmtime 51 public check for defined memory (#99):** `Module::resources_required().num_memories` counts memories the module defines (imports excluded), so a Rust host needs no binary scan for that case.
