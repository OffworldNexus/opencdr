# Guest ABI feasibility: core WASM, WASI and the component model on wasmtime and V8
- Node: #18 - Author: researcher - Date: 2026-12-05

## TL;DR
- **A (bare core WASM)**: one host-owned memory plus two host imports (`read`, `write`) and one export (`process`). The same guest gave byte-identical IR output on wasmtime 51.0.1 (Rust), wasmtime-py 51.0.0 and V8 (Node v26.14.0) for streaming, memory growth and a trap (sha256 equal; Probe record).
- **B (WASI)**: a std-using Rust guest imports 6 `wasi_snapshot_preview1` functions (wasip1 reactor, including `environ_get` and `clock_time_get`) or 15 `wasi:*@0.2.12` interfaces (wasip2 component). Probed: wasip1 is refused when absent on wasmtime-py and on V8, and V8 accepted ENOSYS stubs. wasip2 was not probed on any runtime, and the wasmtime Rust host was not run for WASI.
- **C (component model, WIT)**: wasmtime 51.0.1 ran the component with output identical to A. V8 v26.14.0 has no `WebAssembly.Component` (`undefined`), so the Node run used a jco 1.43.0 transpile, which gave identical output. wasmtime-py component support was not probed.
- **Memory caps and traps (probed for A only)**: wasmtime (Rust and Python) and V8 refuse growth past the limit by returning -1 to `memory.grow`, and all three keep output written before a trap. Caps for B and C are unverified. V8 exposes no fuel; the Node infinite-loop case was stopped only by `worker.terminate()`.
- **Licence (audited: Rust host tree and lean tree, Linux x86_64; guest trees; npm and PyPI metadata)**: wasmtime's default features pull `ittapi` (GPL-2.0-only OR BSD-3-Clause) and `option-ext` (MPL-2.0). `default-features = false` removes both. The election rule for dual licences is in F8 and needs owner confirmation. **UNVERIFIED**: the wasmtime-py wheel's bundled `libwasmtime` dependencies (its symbols include `iJIT_*` strings), the `wasmtime-wasi` tree, the GPL text attached to ICU's build macro in Node's LICENSE, and the licence header of wit-bindgen generated code. SpiderMonkey (MPL-2.0) is embedded only by componentize-js.
- **Not probed**: feature parity, NaN determinism, host re-entrancy, hostile-guest bounds on host calls, and resource numbers on hostile sizes (Unverified section).

## Developer Experience Implications
- **Target (not a finding)**: the ABI should disappear from the developer's view. A Rust guest author writes `process(mode)` plus two thin wrappers around `read`/`write` (option A); the host author writes `disarm(input, policy)`. Option B lets a guest use `std::io` directly, but the author then depends on which WASI imports the host grants or denies. Option C gives typed `list<u8>` frames, at the cost of a copy per call and a JS transpile on Node.
- **Per-option host cost (what was run and what was not)**:
  - **A**: Rust (`Linker::func_wrap`), Python (`define_func` closures) and Node (plain functions over `WebAssembly.Memory`) all ran the same contract. Verified on all three. A missing `opencdr.read` import was not run (unverified).
  - **B**: Node needs six stubs (or ENOSYS) for wasip1, and the wasip2 component needs the `@bytecodealliance/preview2-shim` modules or replacement stubs (not run). Python needs WASI linked or refuses with `unknown import` (probed: refusal). Rust was not run for WASI.
  - **C**: Node needs a jco transpile and a Promise-based `instantiate` (probed). Rust needs a `bindgen!` host (probed). Python was not run for components (unverified).
- **Safest default observed**: a guest whose imports the host does not provide is refused at instantiation. Observed for WASI imports on wasmtime-py (`unknown import ... has not been defined`) and on V8 (`TypeError: ... module is not an object or function`). The same import-matching rule applies to any import (JS API spec, cited).
- **Budgets follow from the host, not the guest, for option A only**: the probe guest imports its memory, so the host's `maximum` (or a store limit) is the cap, and the policy's memory budget maps to one number the host sets. Verified on wasmtime (Rust and Python) and V8. For B (guest-exported memory) and C (component memory created by the component or jco output) the host-side cap was not probed, so no claim is made for them.
- **One output shape across hosts, option A only**: the same guest and input gave the same IR bytes on Rust, Python and Node, so the cross-host check can compare bytes for A. Option C matched A on wasmtime and Node (jco). Option B was not compared across hosts.
- **CLI users**: no ABI-visible difference is expected, but this was not separately assessed.

## Technical Findings

### F0. Probe record and how to rerun
The probe code is not committed, by design. It lives in the researcher's scratch directory, **`/tmp/claude-1000/-home-remy-offworld-nexus-opencdr/5178ac2c-0ead-4c7f-a982-4e44fe2a85df/scratchpad/abi`**. Each result below comes from one batch run of that directory's `run-all.sh`; the one-off builds and transpiles are listed separately. Nothing here was run in a second session, so treat the numbers as single-run transcripts.

| Item | Version used | Source of version |
|---|---|---|
| rustc / cargo | 1.100.1 (20ddd0171 2026-11-25), stable | `rustc --version` |
| targets | `wasm32-unknown-unknown`, `wasm32-wasip1` (added with `rustup target add`), `wasm32-wasip2` (already installed) | `rustup target list --installed` |
| wasmtime crate (Rust host) | `=51.0.1` (latest stable; 52.0.0-rc.1 is a pre-release) | crates.io index (`cargo info`) |
| wasmtime-py | `wasmtime==51.0.0` (the latest version on PyPI when run) | PEP 723 pin in `host-py.py`; `https://pypi.org/pypi/wasmtime/json` |
| V8 / Node | Node v26.14.0, V8 14.6.202.34-node.58 | `node -p 'process.version + process.versions.v8'` |
| jco / preview2-shim | `@bytecodealliance/jco` 1.43.0 | `npm install @bytecodealliance/jco@latest` in `jco/` |
| wasm-tools | 1.264.0 | `cargo install wasm-tools --locked --root tools` |

**Directories** (all under the scratch path above):
- `guest-a/`: option A guest (`Cargo.toml`, `src/lib.rs`, `.cargo/config.toml` with `--import-memory`, `--initial-memory=262144`, `--max-memory=16777216`, `-zstack-size=65536`).
- `guest-b/`: option B guest (std, `cdylib`), built for `wasm32-wasip1` into `target-b/` and for `wasm32-wasip2` into `target-b/`.
- `guest-c/`: option C guest (`wit/world.wit`, `src/lib.rs`, `wit-bindgen 0.64.0`), core build into `target-c/`.
- `host-rs/`: Rust host (`src/main.rs` for option A, `src/bin/host_c.rs` for option C), `wasmtime =51.0.1`, built into `target-host/`.
- `lean-host/`: a metadata-only project for the reduced feature set (F8); not compiled.
- `jco/`: `npm install` of jco 1.43.0; `jco-out-c2/` is the `--instantiation async` transpile output with `package.json` `{"type":"module"}`.
- Scripts: `dump.mjs`, `host-node.mjs`, `host-node-loop.mjs`, `wasi-deny-node.mjs`, `host-py.py`, `wasi-deny-py.py`, `jco-run-c.mjs`, `licence-audit.mjs`.
- Inputs and outputs: `input.bin` (10,000 bytes, `seq 1 4000 | head -c 10000`); `out-*.bin`.
- Transcript: `transcript.txt` in the same directory (from `bash run-all.sh`).

**Build commands**. Run each one inside the named directory with `CARGO_TARGET_DIR` set as shown (all paths are inside the scratch path):
- guest A: `CARGO_TARGET_DIR=<scratch>/target`
- guest B: `CARGO_TARGET_DIR=<scratch>/target-b`
- guest C: `CARGO_TARGET_DIR=<scratch>/target-c`
- host-rs: `CARGO_TARGET_DIR=<scratch>/target-host`
- lean-host (metadata only): `CARGO_TARGET_DIR=<scratch>/target-lean`
- wasm-tools: `CARGO_TARGET_DIR=<scratch>/target-tools cargo install wasm-tools --locked --root <scratch>/tools`

```text
rustup target add wasm32-unknown-unknown wasm32-wasip1
guest-a:  cargo build --release --target wasm32-unknown-unknown
guest-b:  cargo build --release --target wasm32-wasip1
guest-b:  cargo build --release --target wasm32-wasip2
guest-c:  cargo build --release --target wasm32-unknown-unknown
          <scratch>/tools/bin/wasm-tools component new <scratch>/target-c/wasm32-unknown-unknown/release/guest_c.wasm -o guest_c.component.wasm
host-rs:  cargo build --release                      # produces target-host/release/host_rs
host-rs:  cargo build --release --bin host_c         # produces target-host/release/host_c
jco:      npm install @bytecodealliance/jco@latest  # in <scratch>/jco
          ./jco/node_modules/.bin/jco transpile guest_c.component.wasm --instantiation async -o jco-out-c2 --name guest_c
```

**Run commands** (what `run-all.sh` executes, in order). `W` = `<scratch>/target/wasm32-unknown-unknown/release/guest_a.wasm`; `host_rs` = `<scratch>/target-host/release/host_rs`; `host_c` = `<scratch>/target-host/release/host_c`; `out-*` files are written to the scratch directory:
```text
node dump.mjs W                                                    # V8 imports/exports
tools/bin/wasm-tools print W | grep -E '^\s*\((import|export)'
node host-node.mjs W <mode> input.bin out-node-<mode>.bin [max]    # modes 0,2,3; max = host memory maximum
uv run --no-project host-py.py W <mode> input.bin out-py-<mode>.bin [max]
host-rs/target-host/release/host_rs W <mode> input.bin out-rs-<mode>.bin [store_limit_pages]
timeout 30 node host-node-loop.mjs W                               # mode 1: worker, terminate after 2 s
uv run --no-project host-py.py W 1 input.bin /dev/null             # mode 1 fuel
host_rs W 1 input.bin /dev/null                                    # mode 1 fuel (Rust)
node dump.mjs target-b/wasm32-wasip1/release/guest_b.wasm
node wasi-deny-node.mjs target-b/wasm32-wasip1/release/guest_b.wasm      # no WASI -> refusal; ENOSYS stubs
uv run --no-project wasi-deny-py.py target-b/wasm32-wasip1/release/guest_b.wasm W   # refusal; Store.set_limits 8 pages
tools/bin/wasm-tools component wit target-b/wasm32-wasip2/release/guest_b.wasm
tools/bin/wasm-tools component wit guest_c.component.wasm
host_c guest_c.component.wasm 0 input.bin out-rs-c-0.bin
node jco-run-c.mjs input.bin out-jco-0.bin 0
sha256sum out-*.bin
node licence-audit.mjs < (cargo metadata --format-version 1 --manifest-path host-rs/Cargo.toml)
node licence-audit.mjs < (cargo metadata --format-version 1 --manifest-path lean-host/Cargo.toml)
cargo tree --manifest-path host-rs/Cargo.toml -e normal,build -i ittapi
cargo tree --manifest-path host-rs/Cargo.toml -e normal,build -i option-ext
```
The worker run (F4), the ENOSYS run (F5) and the store-limit runs (F3) are the `host-node-loop.mjs`, `wasi-deny-node.mjs` and `wasi-deny-py.py` lines above, plus the `host_rs ... 8` store-limit line. The `host-node.mjs` and `host-py.py` runs with a trailing `8` are the host-maximum rows in F3. `run-all.sh` also prints the licence audits and the `cargo tree` lines. The single batch run that produced the transcript is `bash run-all.sh > transcript.txt`.

### F1. Option A: capabilities and exact import list
The guest is a `cdylib` for `wasm32-unknown-unknown` (release, `opt-level = "s"`, 18,302 bytes). It imports its memory and two functions, and exports one function:

```text
(import "env" "memory" (memory (;0;) 4 256))          # min 4, module-declared max 256 pages
(import "opencdr" "write" (func (param i32 i32) (result i32)))   # push IR: (ptr, len) -> status
(import "opencdr" "read"  (func (param i32 i32) (result i32)))   # pull input: (ptr, cap) -> bytes read, 0 = EOF
(export "process" (func))                              # process(mode: i32) -> i32
```
V8 reflection (`WebAssembly.Module.imports/exports`) reports the same three imports and one export. Granted capabilities: linear memory (created by the host, `maximum` chosen by the host) and the two host functions. No WASI, filesystem, clock, environment or randomness import exists in the module. The host-side memory maximum is 16 pages, below the module's declared 256, and both runtimes accepted that import (import subtyping; V8 and wasmtime both linked it).

### F2. Option A: same guest, three hosts
| Test | wasmtime 51.0.1 (Rust) | wasmtime-py 51.0.0 | V8 (Node v26.14.0) |
|---|---|---|---|
| mode 0: stream 10,000 B | `Ok(3)`, 10,015 IR bytes | `{'ok': 3}`, 10,015 | `{"ok":3}`, 10,015 |
| mode 0 IR sha256 | `a65abccac069...b914` | same | same |
| mode 2: grow until refused | `Ok(12)`, 16 pages | `{'ok': 12}`, 16 pages | `{"ok":12}`, 16 pages |
| mode 2 IR sha256 (5 bytes) | `2b2c5d9a8539...080beb` | same | same |
| mode 3: frame then `unreachable` | `Err(Trap::UnreachableCodeReached)`, 5 IR bytes kept | `wasmtime.Trap`, "wasm `unreachable` instruction executed", 5 IR bytes kept | `WebAssembly.RuntimeError: unreachable`, 5 IR bytes kept |

Mode 0 emits 3 frames for 10,000 bytes (chunks of 4,096, 4,096 and 1,808), each with a 5-byte header: 10,015 bytes in total. The output is byte-identical across the three runtimes and equal to the option-C outputs below. Fuel was tested on wasmtime only (F4), so it is not part of the cross-host identity claim.

### F3. Memory caps (growth is refused, not trapped; option A only)
Guest starts at 4 pages and grows by 1 until `memory.grow` returns -1.

| Runtime | Limit set by the host | Grows achieved | Final pages |
|---|---|---|---|
| wasmtime 51.0.1 | `Memory::new(MemoryType::new(4, Some(16)))` | 12 | 16 |
| wasmtime 51.0.1 | same, plus `StoreLimitsBuilder::memory_size(8 * 65536)` | 4 | 8 |
| wasmtime-py 51.0.0 | `wt.Memory(store, MemoryType(Limits(4, 16)))` | 12 | 16 |
| wasmtime-py 51.0.0 | same, plus `store.set_limits(memory_size=8*65536)` | 4 | 8 |
| V8 (Node 26.14.0) | `new WebAssembly.Memory({initial: 4, maximum: 16})` | 12 | 16 |
| V8 (Node 26.14.0) | `new WebAssembly.Memory({initial: 4, maximum: 8})` | 4 | 8 |

Documented behaviour: wasmtime's `ResourceLimiter::memory_growing` returning `Ok(false)` makes `memory.grow` return -1, and an `Err` makes it behave as a trap; the limiter is store-level and covers all memories created in the store ([docs.rs ResourceLimiter, 51.0.1](https://docs.rs/wasmtime/51.0.1/wasmtime/trait.ResourceLimiter.html)). The JS API makes a failed `grow` throw a RangeError on the JS side, while `memory.grow` inside wasm returns -1 ([JS API spec, §5.3](https://webassembly.github.io/spec/js-api/index.html)). MDN describes `maximum` as "a hint to the engine to reserve memory up front" that "the engine may ignore or clamp" ([MDN WebAssembly.Memory()](https://developer.mozilla.org/en-US/docs/WebAssembly/Reference/JavaScript_interface/Memory/Memory)). The probe confirmed the growth limit is enforced for option A; it did **not** measure whether V8 reserves address space or RSS up front (unverified). Caps for options B and C were not probed.

### F4. Infinite loops and metering (option A)
- **wasmtime**: `Config::consume_fuel(true)` plus `Store::set_fuel(2_000_000_000)`. Mode 1 (loop forever after one frame) returned `Err(OutOfFuel)` ("all fuel consumed by WebAssembly") in Rust and as `wasmtime.Trap` in Python. Wall-clock for the Python run, including uv startup and fuel burn: 11.2 s (single run, not a benchmark).
- **V8**: the JS API spec defines no metering or interrupt hook, and the jco transpile options checked in F6 expose none either. Whether V8 has an internal interrupt mechanism is unverified. A worker thread running mode 1 emitted 1 frame, was stopped by the host after 2 s with `worker.terminate()`, and exited with code 1. A synchronous loop on the main thread cannot be interrupted from JS; that case was not run, and the worker run was the only mode-1 test on Node.

### F5. Option B: WASI reactor and std imports
Same contract, but the guest is a std-using `cdylib` that reads stdin and writes stdout (`process(mode)` exported, `_initialize` present).

**wasip1 (`wasm32-wasip1`, 50,594 bytes)**: imports
- `wasi_snapshot_preview1`: `environ_get`, `environ_sizes_get`, `clock_time_get`, `fd_read`, `fd_write`, `proc_exit` (6 functions);
- exports: `memory`, `_initialize`, `process`.

The import section includes environment and clock functions even though the probe never calls them on purpose. Whether `_initialize` calls them at run time was not traced (unverified).

**Deny and stub results**:
- V8, no WASI object: `TypeError: WebAssembly.Instance(): Import #0 "wasi_snapshot_preview1": module is not an object or function`. **Probed.**
- wasmtime-py, no WASI linked: `WasmtimeError: unknown import: wasi_snapshot_preview1::environ_get has not been defined`. **Probed.**
- V8, all six stubbed to return ENOSYS (52): `_initialize` succeeded, `process(0)` returned -1 (stdin read failed). So libc start-up tolerated ENOSYS on this path; no WASI behaviour was granted. **Probed on V8 only.**
- The wasmtime Rust host was not run with WASI (neither refusal nor stubs). Rust behaviour is unverified.

**wasip2 (`wasm32-wasip2`, 67,563 bytes)** is a component. `wasm-tools component wit` lists 15 imports, all from WASI 0.2.12: `wasi:io/poll`, `wasi:io/error`, `wasi:io/streams`, `wasi:clocks/monotonic-clock`, `wasi:clocks/wall-clock`, `wasi:cli/stdin`, `stdout`, `stderr`, `environment`, `exit`, `terminal-input`, `terminal-output`, `terminal-stdin`, `terminal-stdout`, `terminal-stderr`. On Node, `jco transpile` turns these into imports from `@bytecodealliance/preview2-shim/{cli,clocks,io}` (verified output), so denying them means supplying replacement modules. **wasip2 was not run on any runtime**: its refusal, stub and shim behaviour are unverified.

### F6. Option C: component model with WIT
WIT used (`guest-c/wit/world.wit`): `import read: func(cap: u32) -> list<u8>`, `import write: func(frame: list<u8>) -> s32`, `export process: func(mode: s32) -> s32`. Built as a core module with `wit-bindgen 0.64.0`, then wrapped with `wasm-tools component new` (no WASI adapter needed, since the core module has no WASI imports). `wasm-tools component wit` prints the world as `root` (the name from the wit-bindgen world was not carried through; cause unverified; no effect on the probe). The component is 17,650 bytes.

Data crosses as copied lists, not shared memory: each `read` call returns a fresh `list<u8>` and each `write` copies its frame. The core view of the component imports `read`/`write` through a `$root` module and exports `memory`, `process` and `cabi_realloc` (plus a versioned `cabi_realloc_wit_bindgen_0_64_0` alias). Because the canonical ABI lifts `list<u8>` results through the guest's `cabi_realloc`, the host calls into guest code to obtain the buffer address it then writes to. Whether the host bounds-checks that guest-chosen pointer and length on a hostile guest was not probed (unverified).

**wasmtime 51.0.1 component**: `Guest::instantiate` with the component model enabled (`Config::consume_fuel(true)` and `set_fuel`): `Ok(3)`, 10,015 bytes, identical bytes to the core-module run (sha256 `a65abccac069...`).

**V8 (Node v26.14.0)**: `typeof WebAssembly.Component` is `undefined`. The component runs only through `jco transpile` (jco 1.43.0). Without a flag, the generated JS imports `read` and `write` as bare ES module specifiers that the host must map; with `--instantiation async` the transpiler exports `instantiate(getCoreModule, imports)`, which returns a Promise (`await` needed). With that output, mode 0 returned `{"ok":3}` and the same 10,015 IR bytes (sha256 `a65abccac069...`). Mode 3 returns -3 (the guest implements only mode 0). The memory of the jco-produced core module was not capped by the host in this probe.

**wasmtime-py**: the component API is documented as present (sub-researcher reading of the wasmtime-py README and `wasmtime/component/__init__.py`), but no component probe was run (unverified).

### F7. Known gaps (only where sourced; otherwise unverified)
- Component-model in V8: not native in v26.14.0 (verified). jco is the path; its transpile options and WASI shim behaviour: [jco transpiling guide](https://bytecodealliance.github.io/jco/transpiling.html) (sub-researcher citation, not re-opened).
- Component model in wasmtime: enabled by default in 51.0.1 (the default feature list was also read from `cargo tree -e features`). The stability matrix lists `component-model` as not yet Phase 4 but "still enabled-by-default"; component `memory64` is not finished ([wasmtime stability matrix](https://docs.wasmtime.dev/stability-wasm-proposals.html), sub-researcher citation, not re-opened).
- WASI status: 0.2 is "stable, superseded by 0.3"; 0.3 is "stable, current" with 0.3.1 adopted 2026-08-06 ([wasi.dev/releases](https://wasi.dev/releases), sub-researcher citation). The probes used WASI 0.2.12 (from the `wasm32-wasip2` std import list).
- Core feature parity (memory64, multi-memory, threads, exception handling, SIMD, bulk memory): **unverified**; no probe exercised any of them. The wasmtime matrix (above) marks several as Tier 1 for core and threads as not well integrated with store limits (sub-researcher citation, unverified here).
- NaN and float determinism: **unverified**; not probed.
- Host re-entrancy (a host import calling back into the guest): **unverified**; not probed.
- Memory64 in the JS API: `address: "i64"` exists (MDN, cited above) but not probed.

### F8. Licence audit (owner update on #18: every runtime and tool on the A/B/C paths)
**Scope.** Audited: the Rust host dependency tree (165 packages) and the reduced `lean` tree (125 packages), both for the Linux x86_64 target, with `cargo metadata`; the guest trees (guest A: std only; guest C: wit-bindgen family); the npm and PyPI licence metadata; and the shipped LICENSE files listed below. **Not audited**: other target triples, the wasmtime-wasi tree, the wasmtime-py wheel's bundled dependencies beyond the symbol scan below, and generated code.

**Election rule (proposed by the researcher; the owner must confirm it).** When a crate's licence is an OR-expression that offers a permissive licence (Apache-2.0, MIT, BSD-*, ISC, Zlib, Unicode-3.0, unmodified MPL-2.0), we elect the permissive option and treat the copyleft option as not taken. Applied consistently: `ittapi` → BSD-3-Clause; `r-efi` → MIT. A licence with no permissive option (for example `option-ext`, MPL-2.0 only) is flagged rather than elected. Excluding a dependency with a feature flag needs no election and was verified for wasmtime's `profiling` and `cache` features. Under the owner's copyleft rule, the election is what makes `ittapi` and `r-efi` usable; without owner confirmation of the rule, both stay UNAVAILABLE.

**Feature set of the reduced `lean-host` tree** (`lean-host/Cargo.toml`): `wasmtime = { version = "=51.0.1", default-features = false, features = ["runtime", "cranelift", "component-model", "std", "wat"] }`. The default feature list is `addr2line, anyhow, async, backtrace, cache, compile-time-builtins, component-model, component-model-async, coredump, cranelift, debug, debug-builtins, default, demangle, gc, gc-copying, gc-drc, gc-null, once_cell, parallel-compilation, pooling-allocator, profiling, runtime, stack-switching, std, threads, wasmtime-jit-debug, wasmtime-jit-icache-coherence, wat, wit-parser` (from `cargo tree -e features`). Of these, `profiling` pulls `ittapi`, and `cache` pulls `directories` → `option-ext`.

**What the Rust host needs** (read from the API the probes call, not verified by building with the lean set): `runtime` (`Engine`, `Store`, `Linker`, `Memory`, `StoreLimits`, fuel); `cranelift` (`Module::from_file` compiles the `.wasm`; no precompiled artifacts were used); `component-model` (`bindgen!` host and `Component`, for option C); `std`. `wat` was carried over from the first feature list. No probe loads WAT text, so it is not needed by the probes, but the lean build was not run without it. **Unverified**: that the Rust host builds and runs with the lean set (only `cargo metadata` was run on `lean-host`).

| Component | Version | SPDX (how verified) | Shipped in | Status |
|---|---|---|---|---|
| wasmtime (crate, default features) | 51.0.1 | Apache-2.0 WITH LLVM-exception (`cargo info`, crates.io) | Rust host binary | Available |
| `ittapi`, `ittapi-sys` (pulled by wasmtime default feature `profiling`) | 0.4.0 | `license = "GPL-2.0-only OR BSD-3-Clause"` (crate `Cargo.toml`, line 40). The crate tarball (`static.crates.io/crates/ittapi-sys/ittapi-sys-0.4.0.crate`) ships both `LICENSES/GPL-2.0-only.txt` and `LICENSES/BSD-3-Clause.txt`, a `build.rs`, and C sources under `c-library/src/` (`ittnotify_static.c`, `jitprofiling.c`, `itt_refcol_impl.c`) | Rust host binary | Copyleft option present: UNAVAILABLE unless the election rule is confirmed; under it, elect BSD-3-Clause. Excluded with `default-features = false` (verified: absent from the lean tree). Note: `ittapi-sys` carries C code and a build script |
| `option-ext` (pulled by wasmtime default feature `cache` via `directories`) | 0.2.0 | MPL-2.0 (`cargo metadata`) | Rust host binary | Flag: MPL-2.0, unmodified only. Excluded with `default-features = false` (verified). No permissive option, so not elected |
| `r-efi` | 6.0.0 | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` (`cargo metadata`) | Not in the Linux x86_64 host tree (`cargo tree` shows no path); other targets unverified | Under the election rule, elect MIT (owner confirms). Owner review needed for non-Linux targets |
| wasmtime-wasi (only if B hosts link WASI) | 51.0.1 | Apache-2.0 WITH LLVM-exception (`cargo info`) | Rust host binary | Available; its dependency tree not audited (**UNVERIFIED**) |
| wasmtime-py (PyPI wheel, bundles `_libwasmtime.so`) | 51.0.0 | `License-Expression: Apache-2.0 WITH LLVM-exception` (wheel METADATA, read from the installed wheel) | Python wheel | Wheel-level licence verified. Symbol scan of the bundled 29.6 MB `_libwasmtime.so` (linux-x86_64) found 4 `iJIT_*`/`__itt_` strings (`loadiJIT_Funcs`, `iJIT_DLL_is_missing`, `iJIT_NotifyEvent`) and 0 `option-ext`/`directories` strings. Whether ittapi C code is linked, or these strings come from wasmtime's own loader, is **UNVERIFIED**; the wheel does not record its build features. Bundled dependency licences: **UNVERIFIED** |
| V8 (inside Node) | 14.6.202.34-node.58 | BSD-style; Node's LICENSE carries V8's block (lines 1709–1773, "Redistribution and use" at 1747) | Node binary (a runtime we do not ship) | Available |
| Node.js | v26.14.0 | MIT (Node's LICENSE lines 6 and 30, "Permission is hereby granted") | Node binary (runtime) | Available. **UNVERIFIED**: the same LICENSE file attaches GNU GPL text to ICU4C's build macro `aclocal.m4` (around lines 830–890). It is a build-time file; whether any GPL object is linked into the shipped binary is unverified |
| jco / jco-transpile | 1.43.0 | Apache-2.0 WITH LLVM-exception (npm `license`) | Build time (transpile) | Available |
| @bytecodealliance/preview2-shim | as installed with jco 1.43.0 (sub-researcher reported 0.32.0; not re-checked) | Apache-2.0 WITH LLVM-exception (installed `package.json`) | Shipped with transpiled output that imports WASI p2 (option B-p2 on Node) | Available |
| componentize-js (JS → component) | as installed with jco 1.43.0 (directory `componentize-js-0-19-3`) | Package LICENSE is Apache-2.0 (verified file). It embeds SpiderMonkey (package README) | Output component embeds the JS engine | Not needed for Rust guests. If used, SpiderMonkey is MPL-2.0 (verified header of `js/src/jsapi.h`): **flag, unmodified only** |
| StarlingMonkey (engine behind componentize-js) | n/a | Apache-2.0 (LICENSE fetched) | Inside JS-authored components | Available |
| wasm-tools, wasmparser, wasm-encoder, wasm-metadata, wit-parser, wit-component | 1.264.0 / 0.264.0 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT (`cargo metadata`) | Build time. `wasmparser` would ship if the host or the verifier links it | Available |
| wit-bindgen, wit-bindgen-core, wit-bindgen-rust, wit-bindgen-rust-macro | 0.64.0 | Same triple (`cargo metadata`); the guest tree has no separate runtime crate | Build time | Available. **UNVERIFIED**: licence header of generated bindings (not located in the target directory; grep for `Apache`, `SPDX` and `license` in the build outputs found nothing, but the search was not exhaustive) |
| Rust std / core / alloc | rustc 1.100.1 | MIT OR Apache-2.0 (toolchain `share/doc/rust/COPYRIGHT.html`) | Inside every std-using guest `.wasm` (A and B) | Available |
| compiler_builtins | (as built) | MIT AND Apache-2.0 WITH LLVM-exception AND (MIT OR Apache-2.0) (`cargo info`) | Inside every Rust guest `.wasm` | Available |
| dlmalloc | (as built) | MIT/Apache-2.0 (`cargo info`) | Inside guest A `.wasm` (wasm32-unknown-unknown allocator) | Available |
| wasi-libc | (via wasip1/wasip2 target) | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT; parts: CC0 (dlmalloc), MIT (emmalloc, musl), BSD-2-Clause (cloudlibc), BSD-3-Clause (musl-fts) (LICENSE fetched from the repo) | Inside B `.wasm` (linking by the target crt assumed; symbol scan unverified) | Available, **except the CC0 part (dlmalloc), which is not on the owner's permissive list: owner to confirm** |
| wasi crate | n/a (not used) | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | not used by the probes | n/a |

Copyleft and MPL scan: in the host tree and the lean tree (Linux x86_64), `grep` of the licence strings for GPL, AGPL, LGPL, CDDL and SSPL found only the items above (`ittapi`, `ittapi-sys`, `r-efi`, `option-ext`). The guest trees (guest A: std only; guest C: wit-bindgen family) contain no copyleft licence.

Per option, what the shipped artifact contains: **A** = guest `.wasm` (Rust std, compiler_builtins, dlmalloc) + wasmtime (default features off) or V8. **B** = A's list + wasi-libc + WASI host (`wasmtime-wasi`, or the preview2-shim on Node). **C** = component `.wasm` (wit-bindgen output, no WASI) + wasmtime (component-model feature) or, on Node, the jco output with its preview2-shim only if it imports WASI.

### F9. Other findings
- Store and instance limits in wasmtime: documented as store-level, so all instances, tables and memories created in one `Store` are limited ([docs.rs ResourceLimiter](https://docs.rs/wasmtime/51.0.1/wasmtime/trait.ResourceLimiter.html)). Component instances live in the same `Store` type (sub-researcher citation of `Store` docs; component-specific limiting not probed).
- Guest artifact sizes (release, stripped): A 18,302 bytes; B wasip1 50,594; B wasip2 67,563; C component 17,650. These are the first datapoints for the resource model, not a measurement of resident memory.

## Comparison Table
| Option | Capabilities granted | Exact imports (guest) | Exports | wasmtime 51.0.1 (Rust) | wasmtime-py 51.0.0 | V8 / Node v26.14.0 | Licence (shipped) | Gaps / probe status |
|---|---|---|---|---|---|---|---|---|
| A: bare core WASM | Host memory + two host functions | `env.memory` (4–256 pages), `opencdr.read`, `opencdr.write` | `process` | Runs; output identical; caps and trap verified; fuel verified (not compared across hosts) | Runs; identical output; caps, trap and fuel verified | Runs; identical output; caps and trap verified; no fuel (worker kill only) | Apache-2.0 WITH LLVM-exception (wasmtime, default features off) or V8 BSD; guest Rust std/dlmalloc permissive; ittapi/option-ext excluded with `default-features = false` | Feature parity (memory64, threads, EH, NaN) unverified; missing-import refusal not run; host-call bounds on hostile pointers unverified |
| B1: WASI reactor, wasip1 core | Everything the host provides for `wasi_snapshot_preview1`; std imports include env and clock | 6 functions: `environ_get`, `environ_sizes_get`, `clock_time_get`, `fd_read`, `fd_write`, `proc_exit`; exports `memory`, `_initialize`, `process` | as listed | Not run (WASI not linked; no refusal or stub result) | Refused without WASI (`unknown import`, probed); not run with WASI | Refused without WASI (`TypeError`, probed); ENOSYS stubs accepted; `process(0)` ran | wasi-libc (incl. CC0 part, owner to confirm); wasmtime-wasi Apache-2.0 WITH LLVM-exception (deps unaudited) | Caps not probed; WASI stub semantics beyond ENOSYS not probed; Rust refusal not run |
| B2: WASI 0.2 component, wasip2 | 15 `wasi:*@0.2.12` interfaces (stdio, env, clocks, exit, terminal) | as listed in F5 | component export (not probed) | Not run | Not run | Needs `jco` shim (`@bytecodealliance/preview2-shim`) or stubs; not run | Apache-2.0 WITH LLVM-exception (preview2-shim, jco) | Refusal, stub and shim behaviour not probed on any runtime |
| C: component model (WIT) | Two copied-list functions (`read`, `write`) | `read(cap: u32) -> list<u8>`, `write(frame: list<u8>) -> s32` | `process(mode: s32) -> s32` | Runs (component-model feature); output identical | Documented, not run | Not native (`WebAssembly.Component` undefined); jco 1.43.0 transpile runs; output identical; jco memory not host-capped | Apache-2.0 WITH LLVM-exception (jco, preview2-shim); triple-licensed wit-bindgen/wasm-tools (build time) | Component memory64, async, wasmtime-py component run unverified; cabi_realloc / pointer trust on hostile guests unprobed |

## Evidence Summary (no recommendation)
On the same bare core-WASM guest (option A: one imported memory, `read`, `write`, `process`), wasmtime 51.0.1 (Rust), wasmtime-py 51.0.0 and V8 in Node v26.14.0 produced byte-identical IR for streaming (10,015 bytes) and for a trap after partial output (5 bytes kept on all three). For growth, the Rust and Python hosts and V8 each refused further growth with -1 at the host limit (16 pages with a 16-page maximum, 8 with a store limit or an 8-page maximum); wasmtime enforces this with a store-level limiter and V8 with the declared maximum. Only wasmtime has fuel in these probes, so the Node infinite-loop case was bounded only by terminating a worker. For option B, a std-using Rust guest targeting wasip1 imports six preview1 functions (including environment and clock). Both wasmtime-py and V8 refused it when those imports were absent, and V8 accepted ENOSYS stubs; the wasip2 component and the wasmtime Rust host were not run. The component-model guest ran identically on wasmtime 51.0.1 and, through a jco 1.43.0 transpile, on V8, because V8 v26.14.0 has no native `WebAssembly.Component`; wasmtime-py component support was not run, and no caps were probed for B or C. Licence-wise, on the audited Linux x86_64 trees, every component on the three paths carries an Apache-2.0, MIT, BSD, CC0, MPL-2.0 or GPL-2.0-only OR BSD-3-Clause expression (the CC0 part is in wasi-libc, not on the owner's list), and the copyleft or MPL items are wasmtime's default-feature `ittapi` (dual GPL-2.0-only OR BSD-3-Clause), `option-ext` (MPL-2.0), and `r-efi` (LGPL option, non-Linux targets); `default-features = false` removes the first two from the Linux tree, and the election rule for dual licences needs owner confirmation. SpiderMonkey (MPL-2.0) is embedded only by componentize-js.

## Unverified / Open Questions
- wasmtime-py component model: not probed; its presence and API are from the sub-researcher's reading of the package source.
- V8 native component model in later Node versions: only v26.14.0 checked (`undefined`).
- Core feature parity (memory64, multi-memory, threads, exception handling, SIMD, GC) in each runtime: not probed; the feature matrix cited is a sub-researcher citation.
- NaN and float determinism across wasmtime and V8 for the same module: not probed.
- Host re-entrancy (host import calling the guest): not probed.
- Host-side bounds on guest-supplied pointers and lengths: option A calls `read(ptr, cap)` and `write(ptr, len)` with guest-chosen values; out-of-range `ptr`/`len` and huge `cap` were not passed to any host, so whether each host refuses them without a trap or a crash is unverified on wasmtime, wasmtime-py and V8.
- Option C: `read -> list<u8>` makes the host call the guest's `cabi_realloc` and trust the pointer it returns; whether the host bounds-checks that pointer and length on a hostile guest is unprobed.
- Whether fuel bounds the time spent inside host imports and bulk memory operations (`memory.fill`, `memory.copy`, large `list` copies) on wasmtime: not probed.
- Whether V8 reserves address space or RSS at `maximum`: MDN says it may; not measured.
- Caps for B and C: not probed. For B the memory is guest-exported; for C the component's memory is created by the component or the jco output.
- Whether `_initialize` (B1) calls `environ_*` or `clock_time_get` at run time: not traced.
- Refusal, stub and shim behaviour for the wasip2 component on any runtime: not probed.
- Missing-import refusal for option A (a guest importing a function the host does not give): follows the JS API import rule (cited) and the wasmtime analogue; not run.
- Why `wasm-tools component wit` names the world `root` for the option-C component (expected `guest`): not investigated.
- Licence: generated-code licence header of wit-bindgen output; wasmtime-py bundled `libwasmtime` dependencies (the 4 `iJIT_*` strings are a symbol scan, not a licence audit; the wheel does not record build features); wasmtime-wasi's dependency tree; r-efi on non-Linux targets; whether any GPL object is linked into the Node binary (Node LICENSE's ICU build macro); whether the componentize-js SpiderMonkey copy is unmodified; whether the lean feature set builds the Rust host (not compiled); whether the owner accepts the election rule and the CC0 part of wasi-libc.
- Resource numbers (peak RSS, time per MB) on hostile dimensions are not in this note; the probes used small inputs only.

## Sources
- Repository: `docs/VISION.md` §7 Q1 (guest ABI options A/B/C); `ARCHITECTURE.md` §2 (trust zones), §3 (security argument), §8 (hosts); `.opencode/skills/ir-contract/SKILL.md` (IR rules, hostile guest); owner licence list in `AGENTS.md` §8 (permissive set: Apache-2.0, MIT, BSD-*, ISC, Zlib, Unicode-3.0, unmodified MPL-2.0).
- wasmtime `ResourceLimiter` 51.0.1: https://docs.rs/wasmtime/51.0.1/wasmtime/trait.ResourceLimiter.html (fetched).
- wasmtime crate versions and features: https://crates.io/api/v1/crates/wasmtime (sub-researcher, not re-opened); `cargo info wasmtime` and `cargo metadata` run on the probe trees (output in F8); default features from `cargo tree -e features`.
- wasmtime stability matrix: https://docs.wasmtime.dev/stability-wasm-proposals.html (sub-researcher, not re-opened).
- wasmtime-py 51.0.0: https://pypi.org/pypi/wasmtime/json (`license_expression`, `version`; fetched); installed wheel METADATA and `_libwasmtime.so` (local; F8); README and `wasmtime/component/__init__.py`: https://github.com/bytecodealliance/wasmtime-py (sub-researcher, not re-opened).
- ittapi-sys 0.4.0 crate tarball: https://static.crates.io/crates/ittapi-sys/ittapi-sys-0.4.0.crate (downloaded and listed locally; `Cargo.toml` line 40 licence, `LICENSES/` directory, `c-library/src/`).
- MDN, `WebAssembly.Memory()` constructor: https://developer.mozilla.org/en-US/docs/WebAssembly/Reference/JavaScript_interface/Memory/Memory (fetched).
- WebAssembly JavaScript Interface (editor's draft): https://webassembly.github.io/spec/js-api/index.html (fetched; §5.3 memories, §5.2 instances, import reading).
- Component model explainer: https://github.com/WebAssembly/component-model/blob/main/design/mvp/Explainer.md (sub-researcher, not re-opened).
- jco transpile guide: https://bytecodealliance.github.io/jco/transpiling.html (sub-researcher, not re-opened); jco npm metadata: `npm view @bytecodealliance/jco` (Apache-2.0 WITH LLVM-exception) and the installed package set (1.43.0).
- WASI releases: https://wasi.dev/releases (sub-researcher, not re-opened).
- Rust wasm32-wasip2 platform page: https://doc.rust-lang.org/rustc/platform-support/wasm32-wasip2.html (sub-researcher; dated 2024, unverified for current rustc).
- wasi-libc LICENSE: https://raw.githubusercontent.com/WebAssembly/wasi-libc/main/LICENSE (fetched).
- SpiderMonkey MPL header: https://raw.githubusercontent.com/mozilla-firefox/firefox/main/js/src/jsapi.h (fetched).
- StarlingMonkey LICENSE: https://raw.githubusercontent.com/bytecodealliance/StarlingMonkey/main/LICENSE (fetched; Apache-2.0).
- Node.js v26.14.0 installed LICENSE and `process.versions` (local install; lines cited in F8).
- Rust toolchain licence: `~/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/share/doc/rust/COPYRIGHT.html` (local; "MIT OR Apache-2.0").
- Crate licence metadata: `cargo info` and `cargo metadata` against the crates.io index (ittapi 0.4.0, option-ext 0.2.0, r-efi 6.0.0, wit-bindgen 0.64.0, wasm-tools/wasmparser/wasm-encoder/wit-* 0.264.0, dlmalloc, compiler_builtins, wasmtime-wasi 51.0.1).
