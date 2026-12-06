# Guest ABI feasibility: core WASM, WASI and the component model on wasmtime and V8
- Node: #18 (probe gaps: #53) - Author: researcher - Date: 2026-12-05

## TL;DR
- **A (bare core WASM)**: one host-owned memory, `read`, `write`, one export `process`. Same IR bytes on wasmtime 51.0.1 (Rust), wasmtime-py 51.0.0 and V8 (Node v26.14.0) for streaming, growth and trap (sha256 equal). The Rust host re-run in #53 gave identical hashes for modes 0 and 2 (F2).
- **Hostile read/write arguments (F10)**: a naive host differs per runtime. Rust panics on a negative length (`capacity overflow`), wasmtime-py silently wraps negative pointers and truncates lengths, V8 throws `RangeError` out of the import. A host that checks `ptr + len <= memory size` in u64 *before* any allocation, copy or input consumption is refused the same way by all three runtimes: all three return the same value for all 20 cases (`-1` when refused, else the byte count). That shows the three implementations agree, not that the rule is sound.
- **Option C hostile `cabi_realloc` (F6)**: wasmtime returns `Err` (a trap whose backtrace names a `wit-component:shim` frame; the checking code was not identified), jco throws `RuntimeError: realloc return: beyond end of memory`. No out-of-range write was observed on either host.
- **Metering (F4b)**: wasmtime 51.0.1 charges bulk memory at 1 unit per byte, but *after* the operation: a 1 GiB `memory.fill` with a 1,000-unit budget runs to completion, then traps. Work done inside a host import is not charged (3 units for 512 MiB). Fuel bounds cumulative bytes, not one operation's size. V8 has no fuel. Time bound (inferred, not measured): a guest loop that calls `read`/`write` pays a few units per call, while the host copies up to the memory maximum each time, so fuel bounds neither host work per call nor in total. The host must debit fuel per byte copied, or cap frame and output size (proposal, F4b). Fuel-to-seconds is measured on the Rust host (wasmtime 51.0.1) in `node-cpu-budget.md` N2–N4: ratio-derived, from a machine that was not quiet, and a single operation runs to completion past its budget.
- **WASI (F5)**: wasip1 core is refused without WASI (`unknown import`); its `_initialize` made no `environ_get` or `clock_time_get` call. The wasip2 command is refused naming the instance (`wasi:cli/environment@0.2.12`). On Node, the default jco transpile binds WASI to preview2-shim (real env, stdio, clocks; `exit` calls `process.exit`) and gave the same IR bytes. With `--no-wasi-shim`, instantiation with no imports throws `TypeError`.
- **Lean wasmtime (F11)**: `default-features = false` with the requested set fails to compile the probe host unless `anyhow` is also enabled. With `anyhow`, binaries are 19.9% (`host_rs`) smaller than default; without `wat`, 27.4%. On Linux x86_64, neither contains ittapi, option-ext or `directories` (symbols, strings, `cargo tree`). Only mode 0 was run on the lean binaries (guests A and C, identical bytes).
- **Licence (F8, F11)**: the default-feature Rust host and the wasmtime-py wheel both contain ittapi C code (the wheel's `libwasmtime` is byte-identical to upstream's release build, which enables `profiling`). Lean Linux x86_64 builds contain none. The election rule for dual licences still needs the owner.
- **Still open**: NaN determinism, host re-entrancy, wasmtime-py component model, hostile list lifting in `write` (option C), caps for B and C, feature parity (memory64, threads, EH). See Unverified.

## Owner decisions (not decided here)
One line each. The researcher decides none of them; each is also listed where it arises.
- **Dual-licence election (ittapi, BSD-3-Clause)**: ittapi is in the default Rust binary and the wasmtime-py wheel. Elect BSD-3-Clause, or treat ittapi as UNAVAILABLE (F8).
- **wasi-libc CC0 part (dlmalloc)**: allowed or not on the shipped option-B path (F8).
- **Python wheel**: ship the upstream `libwasmtime` (contains ittapi, cache, WASI and WASI-HTTP code; dependency audit pending), or build our own lean `libwasmtime` (no build recipe yet) (F8, F11).
- **Refusal semantics after `-1`**: the document ends as a typed `Rejected`, or the guest may continue (F10, proposed step 6).
- **Max IR frame size and total output cap**: policy key names and defaults; not probed (F10 step 5, F4b).
- **Fuel debit for host copies**: debit fuel per byte copied on `read`/`write` as an ABI requirement, cap frames and output only, or both. Wall-clock bounding by wasmtime epoch interruption is measured in `node-cpu-budget.md` N5: latency is at least the longest uninterruptible operation, and it is not a hard bound.
- **Node B2 default grant**: keep the default jco transpile (preview2-shim grants environment, stdio and clocks), or require `--no-wasi-shim` plus stubs for deny-by-default (F5).
- **`anyhow` policy and feature pin**: whether the Rust host returns `anyhow::Result` (needs the `anyhow` feature) or `wasmtime::Result`, and whether the lean feature set is pinned (F11).

## Developer Experience Implications
- **Target (not a finding)**: the ABI should disappear from the developer's view. A Rust guest author writes `process(mode)` plus two thin wrappers around `read`/`write` (option A); the host author writes `disarm(input, policy)`. Option B lets a guest use `std::io` directly, but the author then depends on which WASI imports the host grants or denies. Option C gives typed `list<u8>` frames, at the cost of a copy per call and a JS transpile on Node.
- **Per-option host cost (what was run and what was not)**:
  - **A**: Rust (`Linker::func_wrap`), Python (`define_func` closures) and Node (plain functions over `WebAssembly.Memory`) ran the same contract. Every host needs the same bounds check (F10). Missing imports are refused at instantiation on Rust and V8 (F1; not run on wasmtime-py).
  - **B**: Node needs the preview2-shim (default jco output) or stubs (`--no-wasi-shim`, which throws until every `wasi:*` import is supplied). Rust refuses the wasip2 component until `wasmtime-wasi` is linked (wasmtime-wasi not built here; its tree is unaudited). Python refuses wasip1 with `unknown import` unless WASI is linked.
  - **C**: Node needs a jco transpile and a Promise-based `instantiate` (probed). Rust needs a `bindgen!` host (probed). Python was not run for components (unverified).
- **Safest default observed**: a guest whose imports the host does not provide is refused at instantiation, and the refusal names the import on wasmtime. Observed for WASI on wasmtime-py and Rust, for option A on Rust and V8, and for the Node `--no-wasi-shim` output (`TypeError` naming `wasi:cli/environment`). On Node, the default jco transpile of the wasip2 command is **not** a refusal: it binds WASI to preview2-shim, which grants environment, stdio and clocks (F5). Deny-by-default on Node needs `--no-wasi-shim` plus stubs for every `wasi:*` import; the stubs were not built (owner item above).
- **Refusal is the DX contract**: the host check for hostile pointers must return one defined code (`-1` in the probe) with no side effects. A naive check that depends on the language (Rust panic, Python slice, JS exception) makes the same `Rejected` require three different error paths. The one-line rule is in F10.
- **Budgets follow from the host, not the guest, for option A only**: the probe guest imports its memory, so the host's `maximum` (or a store limit) is the cap. Fuel exists on wasmtime only: it bounds cumulative bulk-memory bytes and instructions (F4b), but a single bulk operation completes before it is charged, so, inferred and not measured, the largest single operation is bounded by the memory maximum, not by fuel. V8 has no fuel (F4).
- **Frame and output caps (proposal, not probed)**: the host sets a maximum IR frame size and a total output cap. The frame cap is checked on `write` in the same place as the bounds check (F10, step 5). The policy key is TBD. Fuel does not substitute for either cap (F4b).
- **One output shape across hosts, option A and C**: the same guest and input gave the same IR bytes on Rust, Python and Node for A, and for C on wasmtime and Node (jco), and for the wasip2 command on Node (shim). The cross-host check can compare bytes.
- **Feature choice is a DX decision too**: the lean Rust host builds without wasmtime's `profiling` and `cache` features and without the WASI crate (F11). The requested lean set does not compile for an `anyhow::Result` host, so `anyhow` has to be added. Dropping `wat` saves a further 1.72 MB if only binary `.wasm` is loaded (`host_rs`, 18.40 → 16.68 MB unstripped; 6.28 MB against the default build). Proposal: the host crate pins its wasmtime features and says so in its docs.
- **CLI users**: no ABI-visible difference is expected, but this was not separately assessed.

## Technical Findings

### F0. Probe record and how to rerun
The probe code is not committed, by design. It lives in a session scratch directory (not committed) from the #53 session. The first probe tree was in an earlier session scratch directory; the #53 session copied it and rebuilt every artifact (the copy had no `.wasm` or host binary). The same pins were used, so no version changed. Baseline hashes reproduced in the new session: mode 0 IR `a65abccac069...b914`, mode 2 IR `2b2c5d9a8539...080beb`.

| Item | Version used | Source of version |
|---|---|---|
| rustc / cargo | 1.100.1 (20ddd0171 2026-11-25), stable | `rustc --version` |
| targets | `wasm32-unknown-unknown`, `wasm32-wasip1`, `wasm32-wasip2` | `rustup target list --installed` |
| wasmtime crate (Rust host) | `=51.0.1` (latest stable; 52.0.0-rc.1 is a pre-release) | crates.io index (`cargo info`) |
| wasmtime-py | `wasmtime==51.0.0` | PEP 723 pin in `host-py.py` and `hostile-py.py`; `https://pypi.org/pypi/wasmtime/json` |
| wasmtime C API (release asset, used only to compare the wheel's `libwasmtime.so` and read `conf.h`) | v51.0.0, `wasmtime-v51.0.0-x86_64-linux-c-api.tar.xz` (15,973,308 bytes) | `https://github.com/bytecodealliance/wasmtime/releases/download/v51.0.0/...`; `ci/download-wasmtime.py` (`WASMTIME_VERSION = "v51.0.0"`) |
| V8 / Node | Node v26.14.0, V8 14.6.202.34-node.58 | `node -p 'process.version + process.versions.v8'` |
| jco / preview2-shim | `@bytecodealliance/jco` 1.43.0; `@bytecodealliance/preview2-shim` 0.32.0 (installed under jco; the earlier note's "not re-checked" is now checked) | `npm install @bytecodealliance/jco@latest` in `jco/`; installed `package.json` |
| wasm-tools | 1.264.0 | `cargo install wasm-tools --locked --root tools` |

**Directories** (all under the scratch path above):
- `guest-a/`: option A guest (`.cargo/config.toml` with `--import-memory`, `--initial-memory=262144`, `--max-memory=16777216`, `-zstack-size=65536`).
- `guest-b/`: option B guest (std, `cdylib`, wasip1 and wasip2 builds). **Its wasip2 build exports nothing**, so it cannot be called; see F5.
- `guest-b2/`: option B as a wasip2 **command** (`[[bin]]`, exports `wasi:cli/run@0.2.12`): reads stdin, writes frames to stdout.
- `guest-c/`: option C guest (`wit/world.wit`, `src/lib.rs`, `wit-bindgen 0.64.0`).
- `hostile/`: option A hostile guest `hostile.wat` (exports `read_case(n)` and `write_case(n)`, each making one hostile call; 10 cases each), with drivers `hostile-node.mjs` and `hostile-py.py`; the Rust driver is `host-rs/src/bin/hostile.rs`.
- `hostile-c/`: option C core module printed with `wasm-tools print` (`guest_c_core.wat`), `cabi_realloc` body replaced (`hc-oob`, `hc-wrap`, `hc-tail`), jco transpiles (`jco-*`), and `run-jco-hostile.mjs`.
- `fuel/`: `bulk.wat` (1 GiB memory, fill and copy, loop, spin) and `hostcall.wat` (one host call doing 512 MiB of host work).
- `host-rs/` (`wasmtime =51.0.1`, default features): `src/main.rs` (option A), `src/bin/host_c.rs` (option C), `src/bin/hostile.rs` (F10), `src/bin/wasi_deny.rs` (F6 refusal and trace), `src/bin/fuel.rs` (F4b).
- `lean-host/` (requested features plus `anyhow`; `wat` on) and `lean-nowat/` (`anyhow`, no `wat`): same `main.rs` and `host_c.rs` as `host-rs`.
- `jco/`: `node_modules` of jco 1.43.0; `out-b2cmd/` (default JS transpile of the wasip2 command, shim imports), `out-b2cmd-async/` (`--instantiation async --no-wasi-shim`), `out-b2-js/` (cdylib, default JS).
- Scripts: `dump.mjs`, `host-node.mjs`, `host-node-loop.mjs`, `wasi-deny-node.mjs`, `host-py.py`, `wasi-deny-py.py`, `jco-run-c.mjs`, `licence-audit.mjs`, `wasip2-node.mjs`.
- Inputs and outputs: `input.bin` (10,000 bytes, `seq 1 4000 | head -c 10000`); `out-*.bin`; logs `lean-build-exact-set-FAILED.log`, `lean-build-wat.log`, `lean-build-nowat.log`.
- Release C API: `capi/` holds `capi.tar.xz` and the extracted `conf.h` and `libwasmtime.so` only; the archive was listed and read, never executed.

**Build commands**. Run each one inside the named directory with `CARGO_TARGET_DIR` set as shown:
```text
rustup target add wasm32-unknown-unknown wasm32-wasip1 wasm32-wasip2
guest-a:   cargo build --release --target wasm32-unknown-unknown          # target/
guest-b:   cargo build --release --target wasm32-wasip1                    # target-b/
guest-b:   cargo build --release --target wasm32-wasip2                    # target-b/
guest-b2:  cargo build --release --target wasm32-wasip2                    # target-b2/
guest-c:   cargo build --release --target wasm32-unknown-unknown          # target-c/
           wasm-tools component new target-c/.../guest_c.wasm -o guest_c.component.wasm
host-rs:   cargo build --release       # host_rs, host_c, hostile, wasi_deny, fuel (target-host/)
lean-host: cargo build --release       # target-lean/; features: runtime, cranelift, component-model, std, wat, anyhow
lean-nowat: cargo build --release      # target-lean-nowat/; features: runtime, cranelift, component-model, std, anyhow
jco:       jco transpile <component> --instantiation async -o <dir> --name <name>
hostile-c: wasm-tools print <core>.wasm -o guest_c_core.wat
           sed '511,515c\    i32.const <VALUE>' guest_c_core.wat > hc-<v>.wat          # replaces func 17 (cabi_realloc) body
           wasm-tools parse hc-<v>.wat -o hc-<v>.core.wasm
           wasm-tools component embed guest-c/wit --world guest hc-<v>.core.wasm -o hc-<v>.embedded.wasm
           wasm-tools component new hc-<v>.embedded.wasm -o hc-<v>.component.wasm
hostile:   wasm-tools parse hostile.wat -o hostile.wasm
fuel:      wasm-tools parse bulk.wat -o bulk.wasm ; wasm-tools parse hostcall.wat -o hostcall.wasm
```

**Run commands** (the first batch is `run-all.sh` from the first probe tree; the second batch is new for #53):
```text
node dump.mjs W                                                    # V8 imports/exports
node host-node.mjs W <mode> input.bin out-node-<mode>.bin [max]    # modes 0,2,3
uv run --no-project host-py.py W <mode> input.bin out-py-<mode>.bin [max]
host-rs/target-host/release/host_rs W <mode> input.bin out-rs-<mode>.bin [store_limit_pages]
host-rs/target-host/release/host_c guest_c.component.wasm 0 input.bin out-rs-c-0.bin
node jco-run-c.mjs input.bin out-jco-0.bin 0
# #53 batch
target-host/release/host_rs / target-lean/release/host_rs / target-lean-nowat/release/host_rs  W 0 input.bin out.bin
target-host/release/host_c   / target-lean/... / target-lean-nowat/...   guest_c.component.wasm 0 input.bin out.bin
node hostile/hostile-node.mjs hostile/hostile.wasm <naive|checked> <r|w> 1 2 ... 10
uv run --no-project hostile/hostile-py.py hostile/hostile.wasm <naive|checked> <r|w> 1 2 ... 10
target-host/release/hostile hostile/hostile.wasm <naive|checked> <r|w> <n>   # one process per case (panics isolated)
target-host/release/host_c hostile-c/hc-<oob|wrap|tail>.component.wasm 0 input.bin out.bin
node hostile-c/run-jco-hostile.mjs <oob|wrap|tail> input.bin
target-host/release/wasi_deny core|component|trace <wasm>
target-host/release/fuel fuel/bulk.wasm
node wasip2-node.mjs noshim ; node wasip2-node.mjs shim < input.bin > out-b2-node.bin
jco transpile target-b2/.../guest_b2.wasm -o jco/out-b2cmd --name guest_b2 -q           # default (shim imports)
jco transpile target-b2/.../guest_b2.wasm --instantiation async --no-wasi-shim -o jco/out-b2cmd-async --name guest_b2 -q
cargo metadata --format-version 1 --manifest-path <crate>/Cargo.toml | node licence-audit.mjs
cargo tree --manifest-path <crate>/Cargo.toml -e normal,build -i <crate> --prefix none
```
Numbers are from the #53 session unless marked first-session (the mode 1 fuel and worker runs, the r-efi tree check and the ENOSYS run).

### F1. Option A: capabilities and exact import list
The guest is a `cdylib` for `wasm32-unknown-unknown` (release, `opt-level = "s"`, 18,302 bytes). It imports its memory and two functions, and exports one function:

```text
(import "env" "memory" (memory (;0;) 4 256))          # min 4, module-declared max 256 pages
(import "opencdr" "write" (func (param i32 i32) (result i32)))   # push IR: (ptr, len) -> status
(import "opencdr" "read"  (func (param i32 i32) (result i32)))   # pull input: (ptr, cap) -> bytes read, 0 = EOF
(export "process" (func))                              # process(mode: i32) -> i32
```
V8 reflection (`WebAssembly.Module.imports/exports`) reports the same three imports and one export. Granted capabilities: linear memory (created by the host, `maximum` chosen by the host) and the two host functions. No WASI, filesystem, clock, environment or randomness import exists in the module. The host-side memory maximum is 16 pages, below the module's declared 256, and both runtimes accepted that import (import subtyping; V8 and wasmtime both linked it).

**Missing-import refusal (closed in #53)**: a host that leaves out `opencdr.write` (or `env.memory`) is refused at instantiation on every runtime:
- wasmtime (Rust), no `env.memory` defined: `unknown import: env::memory has not been defined`.
- V8, no `opencdr` object: `TypeError: WebAssembly.Instance(): Import #1 "opencdr": module is not an object or function`.
- V8, `opencdr.read` defined and `write` missing: `LinkError: WebAssembly.Instance(): Import #1 "opencdr" "write": function import requires a callable`.
wasmtime-py was not run for this case (the import rule is the same JS-API and wasmtime rule as above; unverified on Python).

### F2. Option A: same guest, three hosts
| Test | wasmtime 51.0.1 (Rust) | wasmtime-py 51.0.0 | V8 (Node v26.14.0) |
|---|---|---|---|
| mode 0: stream 10,000 B | `Ok(3)`, 10,015 IR bytes | `{'ok': 3}`, 10,015 | `{"ok":3}`, 10,015 |
| mode 0 IR sha256 | `a65abccac069...b914` | same | same |
| mode 2: grow until refused | `Ok(12)`, 16 pages | `{'ok': 12}`, 16 pages | `{"ok":12}`, 16 pages |
| mode 2 IR sha256 (5 bytes) | `2b2c5d9a8539...080beb` | same | same |
| mode 3: frame then `unreachable` | `Err(Trap::UnreachableCodeReached)`, 5 IR bytes kept | `wasmtime.Trap`, "wasm `unreachable` instruction executed", 5 IR bytes kept | `WebAssembly.RuntimeError: unreachable`, 5 IR bytes kept |

Mode 0 emits 3 frames for 10,000 bytes (chunks of 4,096, 4,096 and 1,808), each with a 5-byte header: 10,015 bytes in total. The output is byte-identical across the three runtimes and equal to the option-C outputs (F6) and to the wasip2 command on Node (F5). Fuel was tested on wasmtime only (F4), so it is not part of the cross-host identity claim.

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
- **wasmtime**: `Config::consume_fuel(true)` plus `Store::set_fuel(2_000_000_000)`. Mode 1 (loop forever after one frame) returned `Err(OutOfFuel)` ("all fuel consumed by WebAssembly") in Rust and as `wasmtime.Trap` in Python (first session only; #53 did not re-run mode 1, but its bulk-memory fuel traps in F4b show the same trap text).
- **V8**: the JS API spec defines no metering or interrupt hook, and the jco transpile options checked in F6 expose none either. A worker thread running mode 1 emitted 1 frame, was stopped by the host after 2 s with `worker.terminate()`, and exited with code 1. A synchronous loop on the main thread cannot be interrupted from JS; that case was not run, and the worker run was the only mode-1 test on Node.

### F4b. Fuel and bulk memory (wasmtime 51.0.1; `fuel/bulk.wat`, `host-rs/src/bin/fuel.rs`)
Functional check only, not a benchmark. One 1 GiB linear memory; costs are the fuel consumed by each call (budget minus remaining).

| Call | Fuel units | Notes |
|---|---|---|
| `spin(0)` (control: loop entry) | 6 | |
| `spin(1000)` (control: arithmetic loop, no bulk op) | 9,006 | about 9 units per iteration |
| `fill_1gib`: one `memory.fill` of 1 GiB | 1,073,741,830 | 1 unit per byte, plus 6 per call (this probe's export; the +1 against the 1 MiB `fill` export in `node-cpu-budget.md` N2, which gives len + 5, is the difference between the two export bodies, not identified) |
| `copy_512mib`: one `memory.copy` of 512 MiB | 536,870,918 | 1 unit per byte, plus 6 per call (this probe's export; `node-cpu-budget.md` N2 gives len + 5 for its copy export) |
| `fill_loop_64k(100)`: 100 fills of 64 KiB | 6,554,906 | 65,549 per fill (65,536 bytes plus loop overhead) |
| host call doing 512 MiB of host-side work (`hostcall.wat`) | 3 | host work is **not** charged |

Budget behaviour:
- Budget 1,000 and `fill_loop_64k(1e6)`: trap `all fuel consumed by WebAssembly`. Budget 100,000: same trap. A fill loop is bounded by fuel, with at most one operation's overshoot.
- Budget 1,000 and `fill_1gib`: trap `all fuel consumed by WebAssembly`, **but the last byte of the 1 GiB memory is 171 (the fill value), so the whole fill ran before the trap**. Budget 1,000,000: same trap, same full fill.

Reading: wasmtime 51.0.1 charges bulk memory operations after they run. Fuel therefore bounds the *cumulative* bulk bytes a guest can cause, but not the size of one operation. Inferred, not measured: the largest single operation is bounded by the host's memory maximum (16 MiB in the A probe, so a single fill would be at most 16 MiB there). Host imports that copy large lists are not metered at all. V8 has no fuel (F4).

**Time bound (inferred from the measurements above; no time was measured).**
- A guest loop that calls `read` or `write` pays a few units per call (the `spin` control shows about 9 units per iteration of plain loop code), while the host copies up to the memory maximum each time. Fuel therefore bounds neither the host work per call nor the total host work, because host copies are not charged (3 units for 512 MiB).
- Options that would bound it, none implemented or probed: (a) the host debits fuel per byte it copies on the guest's behalf, which is an ABI requirement and a proposal; (b) the host enforces a per-frame cap and a total output cap (F10 step 5 and the owner item).
- Fuel-to-seconds was measured on the Rust host (wasmtime 51.0.1) in `node-cpu-budget.md` N2–N4: ratio-derived, from a machine that was not quiet. A fuel unit is not a time unit in this note, and no ratio is claimed here.
- Not tested: the cost of `memory.grow` zeroing, `memory.init`, `table.*` and `data.drop`. Each may cost host or guest time that fuel does or does not charge.
- Wall-clock bounding is the alternative: wasmtime epoch interruption is measured in `node-cpu-budget.md` N5 (latency is at least the longest uninterruptible operation; not a hard bound). V8 offers only `worker.terminate()` from outside the worker (F4).

### F5. Option B: WASI reactor, wasip1 imports and refusal
Same contract, but the guest is a std-using `cdylib` that reads stdin and writes stdout (`process(mode)` exported, `_initialize` present).

**wasip1 (`wasm32-wasip1`, 50,594 bytes)**: imports
- `wasi_snapshot_preview1`: `environ_get`, `environ_sizes_get`, `clock_time_get`, `fd_read`, `fd_write`, `proc_exit` (6 functions);
- exports: `memory`, `_initialize`, `process`.

**Deny and stub results**:
- wasmtime 51.0.1 (Rust), no WASI linked: `unknown import: wasi_snapshot_preview1::environ_get has not been defined`. **Probed in #53.**
- V8, no WASI object: `TypeError: WebAssembly.Instance(): Import #0 "wasi_snapshot_preview1": module is not an object or function`. **Probed.**
- wasmtime-py, no WASI linked: `WasmtimeError: unknown import: wasi_snapshot_preview1::environ_get has not been defined`. **Probed.**
- V8, all six stubbed to return ENOSYS (52): `_initialize` succeeded, `process(0)` returned -1 (stdin read failed). **Probed.**
- **Start-up trace (wasmtime, #53)**: the six functions were stubbed with logging and ENOSYS. `_initialize` returned ok with **no** call to `environ_get`, `environ_sizes_get` or `clock_time_get`. `process(0)` called only `fd_read` (ENOSYS, so it returned -1). The probe path does not reach the environment or the clock; a Rust `std::env::var` or a `SystemTime::now()` in a guest would call them (not probed).

**wasip2, cdylib build (`wasm32-wasip2`, 67,563 bytes)**: a component that exports nothing (`wasm-tools component wit` shows only imports), so `process` cannot be reached. It was used for refusal only: wasmtime refuses it with `component imports instance wasi:io/poll@0.2.12, but a matching implementation was not found in the linker` (caused by `instance export pollable has the wrong type` / `resource implementation is missing`). The import list is 15 `wasi:*@0.2.12` interfaces.

**wasip2 command (`guest-b2`, 71,178 bytes stripped)**: `wasm-tools component wit` shows the same 15 imports and an export `wasi:cli/run@0.2.12`. It reads stdin, writes frames, exits.
- **wasmtime 51.0.1 without WASI**: the same refusal, `component imports instance wasi:cli/environment@0.2.12, but a matching implementation was not found in the linker` (the probe prints the full error chain; the import is named). **Probed.**
- **Node, default `jco transpile` (JS mode)**: the output imports `@bytecodealliance/preview2-shim/{cli,clocks,io}`. Run with stdin = `input.bin`: `run.run()` returned ok and the output is 10,015 bytes with sha256 `a65abccac069...b914`, identical to the wasip1 and option-C outputs (F2, F6). **Probed.**
- **Node, `--instantiation async --no-wasi-shim`**: `instantiate(getCoreModule, {})` throws `TypeError: Cannot destructure property 'getEnvironment' of 'imports.wasi:cli/environment' as it is undefined`. The host must supply every `wasi:*` import. **Probed.**
- **What the preview2-shim does on Node** (read from the installed `dist/nodejs/cli.js` and `clocks.js`): `environment.getEnvironment()` returns the real `process.env` entries and `getArguments()` the real argv; `exit.exit(status)` calls `process.exit(...)`, so a guest exit ends the Node process; `monotonicClock` uses `process.hrtime.bigint()` and `wallClock` uses `Date.now()`; stdio is a real worker-backed stream. The shim is therefore **the host**, not a stub: using it grants environment, stdio and clocks. For a deny-by-default host, stubs are needed (not built here).

**Other WASI notes**: the wasip2 path is WASI 0.2.12. The WASI 0.3 status is in F7 (sub-researcher citation from the first session, not re-opened).

### F6. Option C: component model with WIT
WIT used (`guest-c/wit/world.wit`): `import read: func(cap: u32) -> list<u8>`, `import write: func(frame: list<u8>) -> s32`, `export process: func(mode: s32) -> s32`. Built as a core module with `wit-bindgen 0.64.0`, then wrapped with `wasm-tools component new` (no WASI adapter needed, since the core module has no WASI imports). `wasm-tools component wit` prints the world as `root`; the cause is unverified and has no effect on the probe. The component is 17,650 bytes.

Data crosses as copied lists, not shared memory: each `read` call returns a fresh `list<u8>` and each `write` copies its frame. The core view imports `read`/`write` through a `$root` module and exports `memory`, `process` and `cabi_realloc` (plus a versioned `cabi_realloc_wit_bindgen_0_64_0` alias). Because the canonical ABI lifts `list<u8>` results through the guest's `cabi_realloc`, the host calls into guest code to obtain the buffer address it then writes to.

**wasmtime 51.0.1 component**: `Guest::instantiate` with the component model enabled (`Config::consume_fuel(true)` and `set_fuel`): `Ok(3)`, 10,015 bytes, identical bytes to the core-module run (sha256 `a65abccac069...b914`). Re-run in #53 with the same result, and with the lean builds (F11).

**V8 (Node v26.14.0)**: `typeof WebAssembly.Component` is `undefined`. The component runs only through `jco transpile` (jco 1.43.0). With `--instantiation async` the transpiler exports `instantiate(getCoreModule, imports)`, which returns a Promise (`await` needed). With that output, mode 0 returned `{"ok":3}` and the same 10,015 IR bytes. Mode 3 returns -3 (the guest implements only mode 0). The memory of the jco-produced core module was not capped by the host in this probe.

**Hostile `cabi_realloc` (#53)**: the core module of `guest-c` was printed to WAT, the body of `cabi_realloc` (func 17, which forwards to the real allocator) was replaced by a constant, and the module was re-embedded with the same WIT. Three variants:

| Variant | `cabi_realloc` returns | Host (wasmtime 51.0.1, `host_c`) | jco 1.43.0 on Node |
|---|---|---|---|
| `oob` | `0xFFFFFF00` (beyond the 17-page memory) | `Err`: wasm trap in `wit-component:shim!indirect-$root-read` | `RuntimeError: realloc return: beyond end of memory` |
| `wrap` | `0xFFFFFFF0` (`ptr + len` wraps u32) | same trap, same shim frame | same `RuntimeError` |
| `tail` | `0x10FFFF` (the last byte; the 4,096-byte chunk crosses the end) | same trap | same `RuntimeError` |

Reading: on wasmtime the call ends in a trap whose backtrace names a `wit-component:shim` frame. The checking code was not identified, and guest memory was not inspected afterwards, so this note does not say where the check sits or that no raw write happened. On jco the call throws `RuntimeError: realloc return: beyond end of memory`; the throwing code was not identified and memory was not inspected afterwards either. The reverse direction (a hostile pointer and length in the guest's `write(frame)` lifting) was not probed (unverified).

### F7. Known gaps (only where sourced; otherwise unverified)
- Component-model in V8: not native in v26.14.0 (verified). jco is the path; its transpile options: [jco transpiling guide](https://bytecodealliance.github.io/jco/transpiling.html) (sub-researcher citation, not re-opened). `jco transpile --help` in 1.43.0 lists `--no-wasi-shim`, `--instantiation`, `--async-mode`.
- Component model in wasmtime: enabled by default in 51.0.1 (the default feature list was read from `crates/wasmtime/Cargo.toml` and `cargo tree -e features`). The stability matrix lists `component-model` as not yet Phase 4 but "still enabled-by-default"; component `memory64` is not finished ([wasmtime stability matrix](https://docs.wasmtime.dev/stability-wasm-proposals.html), sub-researcher citation, not re-opened).
- WASI status: 0.2 is "stable, superseded by 0.3"; 0.3 is "stable, current" with 0.3.1 adopted 2026-08-06 ([wasi.dev/releases](https://wasi.dev/releases), sub-researcher citation). The probes used WASI 0.2.12 (from the `wasm32-wasip2` std import list).
- Core feature parity (memory64, multi-memory, threads, exception handling, SIMD, bulk memory): **unverified** beyond bulk memory (F4b); no probe exercised the rest. The wasmtime matrix marks several as Tier 1 for core and threads as not well integrated with store limits (sub-researcher citation, unverified here).
- NaN and float determinism: **unverified**; not probed.
- Host re-entrancy (a host import calling back into the guest): **unverified**; not probed.
- Memory64 in the JS API: `address: "i64"` exists (MDN, cited above) but not probed.

### F8. Licence audit (owner update on #18: every runtime and tool on the A/B/C paths)
**Scope.** Audited: the Rust host dependency tree (165 packages, default features) and the reduced lean trees (125 packages with `wat`; 120 without; `lean-host` and `lean-nowat`, see F11), all for the Linux x86_64 target, with `cargo metadata`; the guest trees (guest A: std only; guest C: wit-bindgen family); the npm and PyPI licence metadata; the shipped LICENSE files listed below; and the wasmtime-py wheel's bundled `libwasmtime.so` (identified in #53, F8 wheel row). **Not audited**: other target triples, the wasmtime-wasi and wasmtime-wasi-http dependency trees, generated code.

**Election rule (proposed by the researcher; the owner must confirm it).** When a crate's licence is an OR-expression that offers a permissive licence (Apache-2.0, MIT, BSD-*, ISC, Zlib, Unicode-3.0, unmodified MPL-2.0), we elect the permissive option and treat the copyleft option as not taken. Applied consistently: `ittapi` → BSD-3-Clause; `r-efi` → MIT. A licence with no permissive option (for example `option-ext`, MPL-2.0 only) is flagged rather than elected. Excluding a dependency with a feature flag needs no election and was verified for wasmtime's `profiling`, `cache` and `wasi` features (F11). Under the owner's copyleft rule, the election is what makes `ittapi` and `r-efi` usable; without owner confirmation of the rule, both stay UNAVAILABLE.

**Feature chain (#53, `cargo tree -e normal,build -i`)**:
- `ittapi` ← `wasmtime` feature `profiling` (x86_64 Linux, `crates/wasmtime/Cargo.toml` `[target.'cfg(all(target_arch = "x86_64", target_os = "linux"))'.dependencies]`).
- `option-ext` ← `dirs-sys` ← `directories 6.0.0` ← `wasmtime-internal-cache` ← `wasmtime` feature `cache`. (The first note wrote "`directories` → `option-ext`", which is the same chain.)
- `r-efi`: not in the Linux x86_64 host tree (first-session `cargo tree`; #53 did not re-check).

**Feature set of the reduced `lean-host` tree** (`lean-host/Cargo.toml`): `wasmtime = { version = "=51.0.1", default-features = false, features = ["runtime", "cranelift", "component-model", "std", "wat", "anyhow"] }`. `anyhow` was added to the requested set (F11). Without `anyhow` the probe host does not compile. `lean-nowat` drops `wat`.

| Component | Version | SPDX (how verified) | Shipped in | Status |
|---|---|---|---|---|
| wasmtime (crate, default features) | 51.0.1 | Apache-2.0 WITH LLVM-exception (`cargo info`, crates.io) | Rust host binary | Available |
| `ittapi`, `ittapi-sys` (pulled by wasmtime default feature `profiling`) | 0.4.0 | `license = "GPL-2.0-only OR BSD-3-Clause"` (crate `Cargo.toml`). The crate ships `LICENSES/GPL-2.0-only.txt` and `LICENSES/BSD-3-Clause.txt`, a `build.rs`, and C sources under `c-library/src/` (`ittnotify_static.c`, `jitprofiling.c`, `itt_refcol_impl.c`). **Present in the default Rust host binary**: 71 `iJIT_*`/`__itt_`/`ittapi` symbols, including `T iJIT_NotifyEvent`, and the string `jitprofiling.c` (#53, `nm`/`strings`). **Absent from both lean binaries** (Linux x86_64 builds; 0 symbols, 0 strings) | Rust host binary (default); Python wheel (F8 wheel row) | Copyleft option present: UNAVAILABLE unless the election rule is confirmed; under it, elect BSD-3-Clause. Excluded by `default-features = false` (verified: absent from both lean trees and binaries). Note: `ittapi-sys` carries C code and a build script |
| `option-ext` (pulled by `dirs-sys`, from wasmtime feature `cache`) | 0.2.0 | MPL-2.0 (`cargo metadata`) | not in default host binary (no `option_ext`/`option-ext` symbols or strings, and no `ProjectDirs` symbol); not in lean trees (`cargo tree -i` reports no package) | Flag: MPL-2.0, unmodified only. No permissive option, so not elected. Excluded with `default-features = false` (verified in the lean trees). The default host binary links `wasmtime_internal_cache` code but not `ProjectDirs` |
| `r-efi` | 6.0.0 | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` (`cargo metadata`) | Not in the Linux x86_64 host tree (`cargo tree` shows no path); other targets unverified | Under the election rule, elect MIT (owner confirms). Owner review needed for non-Linux targets |
| wasmtime-wasi (only if B hosts link WASI) | 51.0.1 | Apache-2.0 WITH LLVM-exception (`cargo info`) | Rust host binary (if linked) | Available; its dependency tree not audited (**UNVERIFIED**) |
| wasmtime-py (PyPI wheel, bundles `_libwasmtime.so`) | 51.0.0 | `License-Expression: Apache-2.0 WITH LLVM-exception` (wheel METADATA) | Python wheel | Wheel-level licence verified. **`_libwasmtime.so` is byte-identical** (sha256 `e3b6f82a…de51e00`) to the upstream release asset `wasmtime-v51.0.0-x86_64-linux-c-api.tar.xz`, which `ci/download-wasmtime.py` downloads. That build's `include/wasmtime/conf.h` defines `WASMTIME_FEATURE_PROFILING`, `CACHE`, `WASI`, `WASI_HTTP`, `COMPONENT_MODEL`, `GC`, `CRANELIFT`, `WINCH`, `PULLEY` and others (so the features are the CMake defaults in `crates/c-api/cmake/features.cmake`). The `.so` contains `t iJIT_NotifyEvent`, `t iJIT_GetNewMethodID`, `t loadiJIT_Funcs` and 48 `ittapi` symbols, so **ittapi C code is linked into the shipped wheel**. It also contains `directories::ProjectDirs` (cache), and wasmtime-wasi and wasi-http code (features enabled). Dependency licences beyond the symbol scan: **UNVERIFIED** (wasi-http's tree is large) |
| V8 (inside Node) | 14.6.202.34-node.58 | BSD-style; Node's LICENSE carries V8's block (lines 1709–1773, "Redistribution and use" at 1747) | Node binary (a runtime we do not ship) | Available |
| Node.js | v26.14.0 | MIT (Node's LICENSE lines 6 and 30, "Permission is hereby granted") | Node binary (runtime) | Available. **UNVERIFIED**: the same LICENSE file attaches GNU GPL text to ICU4C's build macro `aclocal.m4` (around lines 830–890). It is a build-time file; whether any GPL object is linked into the shipped binary is unverified |
| jco / jco-transpile | 1.43.0 | Apache-2.0 WITH LLVM-exception (npm `license`) | Build time (transpile) | Available |
| @bytecodealliance/preview2-shim | 0.32.0 (installed under jco; checked in #53) | Apache-2.0 WITH LLVM-exception (installed `package.json`) | Imported by transpiled output with the default JS mode (F5) | Available. It exposes the real environment, stdio and clocks (F5) |
| componentize-js (JS → component) | as installed with jco 1.43.0 (directory `componentize-js-0-19-3`) | Package LICENSE is Apache-2.0 (verified file). It embeds SpiderMonkey (package README) | Output component embeds the JS engine | Not needed for Rust guests. If used, SpiderMonkey is MPL-2.0 (verified header of `js/src/jsapi.h`): **flag, unmodified only** |
| StarlingMonkey (engine behind componentize-js) | n/a | Apache-2.0 (LICENSE fetched) | Inside JS-authored components | Available |
| wasm-tools, wasmparser, wasm-encoder, wasm-metadata, wit-parser, wit-component | 1.264.0 / 0.264.0 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT (`cargo metadata`) | Build time. `wasmparser` would ship if the host or the verifier links it | Available |
| wit-bindgen, wit-bindgen-core, wit-bindgen-rust, wit-bindgen-rust-macro | 0.64.0 | Same triple (`cargo metadata`); the guest tree has no separate runtime crate | Build time | Available. **UNVERIFIED**: licence header of generated bindings (not located in the target directory; grep for `Apache`, `SPDX` and `license` in the build outputs found nothing, but the search was not exhaustive) |
| Rust std / core / alloc | rustc 1.100.1 | MIT OR Apache-2.0 (toolchain `share/doc/rust/COPYRIGHT.html`) | Inside every std-using guest `.wasm` (A and B) | Available |
| compiler_builtins | (as built) | MIT AND Apache-2.0 WITH LLVM-exception AND (MIT OR Apache-2.0) (`cargo info`) | Inside every Rust guest `.wasm` | Available |
| dlmalloc | (as built) | MIT/Apache-2.0 (`cargo info`) | Inside guest A `.wasm` (wasm32-unknown-unknown allocator) | Available |
| wasi-libc | (via wasip1/wasip2 target) | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT; parts: CC0 (dlmalloc), MIT (emmalloc, musl), BSD-2-Clause (cloudlibc), BSD-3-Clause (musl-fts) (LICENSE fetched from the repo) | Inside B `.wasm` (linking by the target crt assumed; symbol scan unverified) | Available, **except the CC0 part (dlmalloc), which is not on the owner's permissive list: owner to confirm** |
| wasi crate | n/a (not used) | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | not used by the probes | n/a |

Copyleft and MPL scan: `cargo metadata | licence-audit.mjs` on the three trees (#53): default host, 165 packages, flags `ittapi`, `ittapi-sys` (GPL-2.0-only OR BSD-3-Clause), `r-efi` (LGPL option) and `option-ext` (MPL-2.0). `lean-host`, 125 packages: no flags except the probe's own root crate (`NONE`). `lean-nowat`, 120 packages: same. The guest trees contain no copyleft licence.

Per option, what the shipped artifact contains: **A** = guest `.wasm` (Rust std, compiler_builtins, dlmalloc) + wasmtime (default features off) or V8. **B** = A's list + wasi-libc + WASI host (`wasmtime-wasi`, or the preview2-shim on Node). **C** = component `.wasm` (wit-bindgen output, no WASI) + wasmtime (component-model feature) or, on Node, the jco output with its preview2-shim only if it imports WASI.

### F9. Other findings
- Store and instance limits in wasmtime: documented as store-level, so all instances, tables and memories created in one `Store` are limited ([docs.rs ResourceLimiter](https://docs.rs/wasmtime/51.0.1/wasmtime/trait.ResourceLimiter.html)). Component instances live in the same `Store` type (sub-researcher citation of `Store` docs; component-specific limiting not probed).
- Guest artifact sizes (release, stripped): A 18,302 bytes; B wasip1 50,594; B wasip2 cdylib 67,563; B2 wasip2 command 71,178; C component 17,650. These are the first datapoints for the resource model, not a measurement of resident memory.

### F10. Hostile read/write arguments on option A (#53)
**Setup.** `hostile/hostile.wat` imports the same memory (4 pages initial, 16 maximum) and `read(ptr, cap)` / `write(ptr, len)`. `read_case(n)` and `write_case(n)` each make one hostile call, selected by `n`, with arguments written in the guest. Each case runs in a fresh store and instance (one process per case in Rust, so a panic is isolated). `input.bin` is 10,000 bytes. Ten read cases and ten write cases, run against a **naive** host (trusts ptr, len and cap, clamps cap with `max(0)`, allocates `len` before checking) and a **checked** host (the rule below). "−1" is a host refusal rule, not a recovery path (see proposed step 6).

| Case | Args (ptr, cap or len) | wasmtime Rust, naive | wasmtime-py, naive | V8, naive | checked (same on all three) |
|---|---|---|---|---|---|
| r1 | 0x0FFFFFF0, cap 16 | -1 | `IndexError` raised out of `process` | `RangeError` thrown out of `process` | -1 |
| r2 | -16 (0xFFFFFFF0 as u32), cap 32 | -1 | `IndexError` (the negative start is taken from the end, and the 32-byte write then runs past it) | `RangeError` | -1 |
| r3 | 0, cap -1 (0xFFFFFFFF) | 0 (cap clamped to 0, reads as EOF) | 0 (same) | 0 (same) | 10000 (u32 cap, min with the input) |
| r4 | 0, cap -2^31 | 0 (clamped to EOF) | 0 | 0 | 10000 |
| r5 | 262143 (last byte), cap 2 (one byte past end) | -1 | `IndexError` | `RangeError` | -1 (refused whole, no partial copy) |
| r6 | 262143, cap 1 (valid control) | 1 | 1 | 1 | 1 |
| r7 | -1 (0xFFFFFFFF), cap 1 | -1 | 1 (wrapped to the last byte, silently) | `RangeError` | -1 |
| r8 | 0x7FFFFFFF, cap 1 | -1 | `IndexError` | `RangeError` | -1 |
| r9 | 0, cap 0x7FFFFFFF | 10000 | 10000 | 10000 | 10000 (min with input) |
| r10 | 0, cap 0 (valid control) | 0 | 0 | 0 | 0 |
| w1 | -1, len 1 | -1 | 0 bytes (silent) | `RangeError` | -1 |
| w2 | -16, len 32 | -1 | 0 bytes (silent) | `RangeError` | -1 |
| w3 | 0, len -1 (0xFFFFFFFF) | **panic: `capacity overflow`** (exit 101) | 262143 bytes (silent truncation) | `RangeError` | -1 |
| w4 | 0, len -2^31 | **panic: `capacity overflow`** | 0 bytes (silent) | `RangeError` | -1 |
| w5 | 262143, len 2 (one byte past end) | -1 | 1 byte (silent clamp) | `RangeError` | -1 |
| w6 | 262143, len 1 (valid control) | 0, 1 byte | 0, 1 byte | 0, 1 byte | 0, 1 byte |
| w7 | 0, len 0 (valid control) | 0, 0 bytes | 0, 0 bytes | 0, 0 bytes | 0, 0 bytes |
| w8 | 0x0FFFFFF0, len 32 | -1 | 0 bytes (silent) | `RangeError` | -1 |
| w9 | 0, len 0x7FFFFFFF | -1 (2 GiB zeroed buffer, then refused) | 262144 bytes (silent clamp) | `RangeError` | -1 |
| w10 | 0, len 4 (valid control) | 0, 4 bytes | 0, 4 bytes | 0, 4 bytes | 0, 4 bytes |

**What the naive hosts do, by runtime**
- **wasmtime (Rust)**: a bad pointer or length is `Err` from `Memory::read`/`write` and becomes -1, so the common case is handled. Two things are not: a negative length cast to `usize` makes `vec![0u8; len]` panic with `capacity overflow` (the panic is not converted into a trap: the probe process exited 101 with `capacity overflow`); and the read path advances the input position before its write can fail, so a refused read consumes input (by code reading of the naive host; not separately traced). `cap.max(0)` turns a negative cap into EOF. Allocate-before-check can also abort on allocation failure, not only panic: w9 allocates a 2 GiB zeroed buffer before the range check. The probe host (32 GB RAM, overcommit) did not fail, but a host under a memory limit could abort the process.
- **wasmtime-py**: `Memory.write` and `Memory.read` use Python slice rules (the docstring in `wasmtime/_memory.py` says a negative start is allowed, as in list slicing). A negative pointer is taken as an offset from the end of memory (`size + ptr`). If the write then fits, it lands silently (r7 returns 1); if it runs past the end, `IndexError` is raised (r2). Positive pointers past the end raise `IndexError` (r1, r5, r8). On `read`, a length past the end is silently truncated (w3, w5, w9). The guest is never told.
- **V8**: `new Uint8Array(memory.buffer, ptr, n)` throws `RangeError` for any out-of-range offset or length. The exception passes out of the import and out of `instance.exports.process` as the host's JS exception, not as a wasm trap. Negative caps are clamped to 0 by `Math.max`.

**Proposed rule (not a finding; owner to confirm):**
1. Wasm32 only (proposal, pending #217): reinterpret every guest argument as `u32` (`ptr as u32`, `len as u32`, `cap as u32`), never as a signed `i32` or a platform `usize` from a negative value. An i64 (memory64) memory is to be refused at instantiation (measured: on an i64 memory this step accepts pointer `2^32` as offset 0; see `2026-12-06-guest-abi-hostile-args.md`, BUG-1). If i64 memory is ever admitted, the check is u64 `checked_add`, never this step.
2. Compute the range in 64 bits: `end = ptr as u64 + n as u64`, with `n` the number of bytes that will move (`min(remaining input, cap)` for `read`, `len` for `write`). Refuse with `-1` if `end > memory_size` (`memory_size` is the host's own memory length, not a guest value).
3. Refuse **before** any allocation, copy, input-position change or output append. This is what makes the refusal side-effect free.
4. Only then copy, and return the count (or 0). The probe refuses a read that would cross the end instead of copying the in-range part; that is one choice, not a requirement, and a partial read would need its own defined code.
5. Policy adds a frame-size cap on `write` (for example a maximum IR frame) checked in the same place; not probed.
6. What the caller sees after `-1` (proposal, flagged for the ADR and the owner): the host records a typed `Rejected` with the limit value and the call site, discards the output produced so far, and does not treat a guest that keeps calling as recovered. `-1` is a refusal rule, not a recovery path. A guest that probes with `-1` learns which pointers are in range, so whether the document ends as a typed `Rejected` or lets the guest continue is an ADR decision.

All three runtimes return the same value for all 20 cases (table, last column; checked Rust, checked Python and checked Node compared case by case): `-1` when refused, else the byte count. That shows the three implementations of this rule agree; it does not show the rule is sound. No host panicked or threw on a checked call.

**OPEN: not covered by the 20 cases (no probe run in the fix pass). For the shared-memory and memory64 bullets: refusal is measured on Rust (`is_shared`, `is_64`, `resources_required`) and V8 (section scan); wasmtime-py defined memory is unmeasured; the rule is a proposal pending #217.**
- Memory read at call time: V8's `memory.buffer` is detached and replaced by `memory.grow`, so a cached `Uint8Array`, or a pointer and size taken before a grow, is stale. A re-entrant Rust host that holds a `Memory` slice or its size across a call is stale in the same way. The rule must re-read the size and the buffer at each call.
- Shared or threaded memory: the rule (read the size, then copy) is sound only for non-shared memory. With shared memory another thread can grow or write between the check and the copy. Proposal (pending #217): require non-shared memory for this ABI. Refusal is measured on Rust (`shared_memory(false)`, `wasm_threads(false)`, `resources_required`) and V8 (section scan); wasmtime-py defined memory is unmeasured. The wait32 interruption result (V8 `Worker.terminate()` and `vm` timeout stop it; epoch and fuel, the two wasmtime mechanisms tried, do not) is in `2026-12-06-guest-abi-hostile-args.md`, Follow-up 2.
- memory64: the rule is scoped to wasm32. With i64 addresses the sum `ptr + n` must use checked addition, and the `u32` reinterpretation in step 1 does not apply. Refusal proposed (pending #217): an i64 memory is refused at instantiation. Measured on Rust (`is_64()`, #99) and V8 (the scan, `flags 0x5`, #197); wasmtime-py's `is_64` import refusal was measured in #99 with the probe's refuse flag, and its defined memory was not. If the owner admits i64 memory, the check is `checked_add` on u64 (see `2026-12-06-guest-abi-hostile-args.md`, BUG-1).
- Zero length with `ptr > memory_size`: only (0, 0) was tested (r10, w7). The rule as written refuses a zero-length call whose `ptr` is past the end (`end = ptr > size`). The naive hosts' behaviour for that case was not probed: from the source, Python would raise `IndexError` and V8 would throw `RangeError`, but neither was observed.

### F11. Lean wasmtime feature set: build, size and what is left out (#53)
Same probe code in three Rust crates; only `Cargo.toml` features differ. Sizes are unstripped release binaries (default Cargo release profile), so they include symbols and compare only these builds with each other.

| Build | Features | Result | `host_rs` bytes | `host_c` bytes | ittapi symbols | `cache` / option-ext | packages in `cargo metadata` |
|---|---|---|---|---|---|---|---|
| default (F0) | wasmtime defaults (`profiling`, `cache`, `wasi`/`wat`, `gc`, `winch`, `pulley`, `threads` ...) | builds | 22,965,216 | 26,306,680 | 71 | present (`wasmtime_internal_cache` linked, `ProjectDirs` not) | 165 |
| requested set | `runtime, cranelift, component-model, std, wat` | **does not compile**: 16 errors in the probe, all `?` from `wasmtime::Error` into `anyhow::Result` (`wasmtime::Error: std::error::Error` not satisfied; `lean-build-exact-set-FAILED.log`) | — | — | — | — | — |
| requested set + `anyhow` (`lean-host`) | `runtime, cranelift, component-model, std, wat, anyhow` | builds (`lean-build-wat.log`); guest A and guest C give IR sha `a65abccac069...b914` | 18,402,728 (−19.9%) | 21,573,856 (−18.0%) | 0 | absent (`cargo tree -i`: no package) | 125 |
| no `wat` (`lean-nowat`) | `runtime, cranelift, component-model, std, anyhow` | builds (`lean-build-nowat.log`); guest A and C identical | 16,682,296 (−27.4%) | 19,848,520 (−24.6%) | 0 | absent | 120 |

Findings:
- `default-features = false` with the requested set is not enough for this probe: `anyhow` has to be enabled to convert `wasmtime::Error` (the probe host returns `anyhow::Result`). Whether a host that returns `wasmtime::Result` needs `anyhow` was not tested.
- `wat` adds the `wat` crate (`wat v1.264.0`; it appears in `cargo tree` for `lean-host` only). Without it, the host loads only binary `.wasm` (`Module::from_file` works, and the probes use nothing else). The `wat` feature alone accounts for the 1.72 MB difference between `lean-host` and `lean-nowat` (what inside the binary it adds was not analysed).
- On Linux x86_64 (no other target was built), the lean builds do not contain `ittapi` (0 symbols, 0 `jitprofiling` strings), `directories::ProjectDirs` or `wasmtime_internal_cache` code (0 symbols), and no `option-ext` string. The cache crates are not compiled at all in the lean builds (the `cache` feature is off). In the default binary `wasmtime_internal_cache` is linked but `ProjectDirs` is not, because the probe never configures a cache and the linker drops the unreferenced code.
- Only mode 0 (guests A and C) was run on the lean binaries. The fuel, limiter, hostile-argument and WASI probes ran on the default-feature binaries only, so their results are not claimed for the lean builds.
- The wasmtime-py wheel is **not** a lean build: its `libwasmtime` is the upstream C API with the CMake default features (F8).

## Comparison Table
| Option | Capabilities granted | Exact imports (guest) | Exports | wasmtime 51.0.1 (Rust) | wasmtime-py 51.0.0 | V8 / Node v26.14.0 | Licence (shipped) | Gaps / probe status |
|---|---|---|---|---|---|---|---|---|
| A: bare core WASM | Host memory + two host functions | `env.memory` (4–256 pages), `opencdr.read`, `opencdr.write` | `process` | Runs; identical bytes; caps, trap, fuel and hostile arguments verified (default-feature build); lean builds ran mode 0 only | Runs; identical bytes; caps, trap, fuel and hostile arguments verified (naive hostile results differ from Rust and V8, F10) | Runs; identical bytes; caps, trap and hostile arguments verified; no fuel (worker kill only) | Apache-2.0 WITH LLVM-exception (wasmtime, default features off) or V8 BSD; guest Rust std/dlmalloc permissive; ittapi/option-ext excluded with `default-features = false` | Feature parity (memory64, threads, EH, NaN) unverified; missing-import refusal verified on Rust and V8 (not Python) |
| B1: WASI reactor, wasip1 core | Everything the host provides for `wasi_snapshot_preview1`; std imports include env and clock | 6 functions: `environ_get`, `environ_sizes_get`, `clock_time_get`, `fd_read`, `fd_write`, `proc_exit`; exports `memory`, `_initialize`, `process` | as listed | Refused without WASI (`unknown import`, probed); `_initialize` makes no environ/clock call (traced with stubs) | Refused without WASI (`unknown import`, probed); not run with WASI | Refused without WASI (`TypeError`, probed); ENOSYS stubs accepted; `process(0)` ran | wasi-libc (incl. CC0 part, owner to confirm); wasmtime-wasi Apache-2.0 WITH LLVM-exception (deps unaudited) | Caps not probed; WASI stub semantics beyond ENOSYS not probed |
| B2: WASI 0.2 command, wasip2 | 15 `wasi:*@0.2.12` interfaces (stdio, env, clocks, exit, terminal) | as listed in F5 | `wasi:cli/run@0.2.12` | Refused without WASI, naming `wasi:cli/environment@0.2.12` (probed); not run with WASI | Not run | Default jco output imports the preview2-shim: real env, stdio, clocks, `exit` = `process.exit`; output identical (sha `a65abccac069...b914`); `--no-wasi-shim` throws `TypeError` (probed) | Apache-2.0 WITH LLVM-exception (preview2-shim 0.32.0, jco) | Caps not probed; a deny-by-default Node host with stubs not built |
| C: component model (WIT) | Two copied-list functions (`read`, `write`) | `read(cap: u32) -> list<u8>`, `write(frame: list<u8>) -> s32` | `process(mode: s32) -> s32` | Runs (component-model feature), identical bytes; lean builds identical; hostile `cabi_realloc` → `Err` (trap; checking code not identified) | Documented, not run | Not native (`WebAssembly.Component` undefined); jco 1.43.0 transpile runs; identical bytes; hostile `cabi_realloc` → `RuntimeError`; jco memory not host-capped | Apache-2.0 WITH LLVM-exception (jco, preview2-shim); triple-licensed wit-bindgen/wasm-tools (build time) | Component memory64, async, wasmtime-py component run unverified; list lifting in `write` on hostile pointers unprobed |

## Evidence Summary (no recommendation)
On the same bare core-WASM guest (option A: one imported memory, `read`, `write`, `process`), wasmtime 51.0.1 (Rust), wasmtime-py 51.0.0 and V8 in Node v26.14.0 produced byte-identical IR for streaming (10,015 bytes) and for a trap after partial output (5 bytes kept on all three). Growth was refused with -1 at the host limit on all three. Only wasmtime has fuel, and fuel charges bulk memory at one unit per byte after the operation (a 1 GiB fill completes, then traps); host-side work inside an import is not charged. With hostile `read`/`write` arguments, the three runtimes differ for a naive host (Rust panic on a negative length, Python silent wrap and truncation, V8 exceptions); with a host that checks `ptr + len` in u64 before any side effect, all three runtimes return the same value for 20 cases (`-1` when refused, else the byte count). That shows agreement between three implementations, not soundness of the rule. For option B, a std-using Rust guest targeting wasip1 imports six preview1 functions, and it is refused without WASI on wasmtime and wasmtime-py and on V8 (V8 accepts ENOSYS stubs). Its `_initialize` did not call the environment or clock functions. The wasip2 command is refused on wasmtime naming the instance, and on Node runs identically through the jco default shim, which provides the real environment, stdio and clocks. For option C, the component ran identically on wasmtime 51.0.1 and through a jco 1.43.0 transpile on V8; a hostile `cabi_realloc` ended in a trap on wasmtime and a `RuntimeError` on jco; the checking code was not identified on either. Licence-wise, on the audited Linux x86_64 trees, every component on the three paths carries an Apache-2.0, MIT, BSD, CC0, MPL-2.0 or GPL-2.0-only OR BSD-3-Clause expression (the CC0 part is in wasi-libc, not on the owner's list). The copyleft or MPL items are wasmtime's default-feature `ittapi` (dual GPL-2.0-only OR BSD-3-Clause), `option-ext` (MPL-2.0), and `r-efi` (LGPL option, non-Linux targets). The default Rust host and the upstream wasmtime-py wheel both contain ittapi code; the lean Linux x86_64 builds (`anyhow`, with or without `wat`) contain none and do not carry `option-ext` or `directories`. The election rule for dual licences needs owner confirmation. SpiderMonkey (MPL-2.0) is embedded only by componentize-js.

## Unverified / Open Questions
- **Closed in #53** (kept here for the record): the lean wasmtime build and binary/symbol check (F11, Linux x86_64, mode 0 only); host-side bounds on hostile pointers and lengths for option A on all three runtimes (F10, 20 cases, agreement only); option C pointer trust on hostile `cabi_realloc` on wasmtime and jco (F6); how fuel relates to bulk-memory and host-import cost (F4b: bulk charged per byte after the op; host imports not charged; no time measured); whether `_initialize` (B1) calls `environ_*` or `clock_time_get` (F5: no, on this guest); the wasip2 refusal and shim behaviour (F5); the origin of the wasmtime-py `iJIT_*` strings (F8: linked ittapi, from the upstream release build); missing-import refusal for option A on Rust and V8 (F1).
- wasmtime-py component model: not probed; its presence and API are from the sub-researcher's reading of the package source.
- wasmtime-py: missing-import refusal for option A and the wasip1 refusal's exact message are from the Rust and V8 runs only.
- Hostile list lifting in option C's `write(frame)` (guest-chosen pointer and length read by the host): not probed; only `cabi_realloc` was made hostile.
- Hostile arguments on the Node jco and wasip2 paths: not run (the option-C jco run used hostile `cabi_realloc` only).
- Fuel-to-seconds: measured on the Rust host in `node-cpu-budget.md` N2–N4 (ratio-derived). Cost of `memory.grow` zeroing and of `table.fill`/`table.copy`: measured there (N3); `memory.init` and `data.drop`: not tested. Wall-clock bounding by wasmtime epoch interruption: measured in `node-cpu-budget.md` N5 (not a hard bound). V8 offers only `worker.terminate()`.
- F10 OPEN cases: memory read at call time (stale buffer after `memory.grow`, re-entrant Rust host); shared or threaded memory; memory64 (u64 sum needs checked addition); zero length with `ptr > memory_size` (only (0, 0) tested). Listed with the rule in F10. Shared memory and memory64: refusal measured on Rust and V8, a proposal pending #217 (see `2026-12-06-guest-abi-hostile-args.md`, Follow-up 1 and 2).
- Naive Rust host: allocate-before-check can abort on allocation failure as well as panic; not observed on the 32 GB probe host.
- V8 native component model in later Node versions: only v26.14.0 checked (`undefined`).
- Core feature parity (memory64, multi-memory, threads, exception handling, SIMD, GC) in each runtime: not probed; the feature matrix cited is a sub-researcher citation.
- NaN and float determinism across wasmtime and V8 for the same module: not probed.
- Host re-entrancy (host import calling the guest): not probed.
- Caps for B and C: not probed. For B the memory is guest-exported; for C the component's memory is created by the component or the jco output.
- Whether V8 reserves address space or RSS at `maximum`: MDN says it may; not measured.
- Whether the wasip2 command calls `environment` or the clocks at run time: the probe's `process` path reads stdin and writes stdout only, and was not traced with stubs.
- Whether wasmtime's lean set without `anyhow` builds for a host that returns `wasmtime::Result` (the probe host returns `anyhow::Result`; not tested).
- Why `wasm-tools component wit` names the world `root` for the option-C component (expected `guest`): not investigated.
- Licence: generated-code licence header of wit-bindgen output; the wasmtime-py wheel's dependency licences beyond the symbol scan (wasmtime-wasi and wasi-http trees, `directories`/`option-ext` symbols absent by name but not proven absent from code); wasmtime-wasi's dependency tree; r-efi on non-Linux targets; whether any GPL object is linked into the Node binary (Node LICENSE's ICU build macro); whether the componentize-js SpiderMonkey copy is unmodified; whether the owner accepts the election rule and the CC0 part of wasi-libc.
- Resource numbers (peak RSS, time per MB) on hostile dimensions are not in this note; the probes used small inputs only, and the 1 GiB fuel probe was a functional check, not a measurement.

## Sources
- Repository: `docs/VISION.md` §7 Q1 (guest ABI options A/B/C); `ARCHITECTURE.md` §2 (trust zones), §3 (security argument), §8 (hosts); `.opencode/skills/ir-contract/SKILL.md` (IR rules, hostile guest); owner licence list in `AGENTS.md` §8 (permissive set: Apache-2.0, MIT, BSD-*, ISC, Zlib, Unicode-3.0, unmodified MPL-2.0).
- wasmtime `ResourceLimiter` 51.0.1: https://docs.rs/wasmtime/51.0.1/wasmtime/trait.ResourceLimiter.html (fetched).
- wasmtime v51.0.0 crate features: `crates/wasmtime/Cargo.toml` (default list, `profiling` → `dep:ittapi`, `cache` → `dep:wasmtime-cache`) and workspace `Cargo.toml` (`wasmtime` workspace dependency with `default-features = false`); fetched from `https://raw.githubusercontent.com/bytecodealliance/wasmtime/v51.0.0/` in #53.
- wasmtime C API v51.0.0: `crates/c-api/cmake/features.cmake` (CMake defaults: profiling, cache, wasi, wasi-http, component-model, … ON) and the release asset `wasmtime-v51.0.0-x86_64-linux-c-api.tar.xz` (`include/wasmtime/conf.h`, `lib/libwasmtime.so`), downloaded to scratch in #53.
- wasmtime-py: `ci/download-wasmtime.py` (`WASMTIME_VERSION = "v51.0.0"`, downloads the release C API tarball into `wasmtime/linux-x86_64/_libwasmtime.so`), `pyproject.toml` (build backend), and the installed package source `wasmtime/_memory.py` (`Memory.read`/`write` slice semantics; fetched through `uv run --no-project --with wasmtime==51.0.0` in #53).
- wasmtime crate versions and features: https://crates.io/api/v1/crates/wasmtime (sub-researcher, not re-opened); `cargo info` and `cargo metadata` run on the probe trees (F8, F11).
- wasmtime stability matrix: https://docs.wasmtime.dev/stability-wasm-proposals.html (sub-researcher, not re-opened).
- wasmtime-py 51.0.0: https://pypi.org/pypi/wasmtime/json (`license_expression`, `version`; fetched); installed wheel METADATA and `_libwasmtime.so` (local; F8).
- ittapi-sys 0.4.0 crate tarball: https://static.crates.io/crates/ittapi-sys/ittapi-sys-0.4.0.crate (downloaded and listed locally; `Cargo.toml` line 40 licence, `LICENSES/` directory, `c-library/src/`).
- MDN, `WebAssembly.Memory()` constructor: https://developer.mozilla.org/en-US/docs/WebAssembly/Reference/JavaScript_interface/Memory/Memory (fetched).
- WebAssembly JavaScript Interface (editor's draft): https://webassembly.github.io/spec/js-api/index.html (fetched; §5.3 memories, §5.2 instances, import reading).
- Component model explainer: https://github.com/WebAssembly/component-model/blob/main/design/mvp/Explainer.md (sub-researcher, not re-opened).
- jco transpile guide: https://bytecodealliance.github.io/jco/transpiling.html (sub-researcher, not re-opened); jco npm metadata: `npm view @bytecodealliance/jco` (Apache-2.0 WITH LLVM-exception) and the installed package set (1.43.0); `jco transpile --help` (1.43.0).
- preview2-shim 0.32.0 installed: `dist/nodejs/cli.js` (`environment`, `exit`), `dist/nodejs/clocks.js` (`monotonicClock`, `wallClock`).
- WASI releases: https://wasi.dev/releases (sub-researcher, not re-opened).
- Rust wasm32-wasip2 platform page: https://doc.rust-lang.org/rustc/platform-support/wasm32-wasip2.html (sub-researcher; dated 2024, unverified for current rustc).
- wasi-libc LICENSE: https://raw.githubusercontent.com/WebAssembly/wasi-libc/main/LICENSE (fetched).
- SpiderMonkey MPL header: https://raw.githubusercontent.com/mozilla-firefox/firefox/main/js/src/jsapi.h (fetched).
- StarlingMonkey LICENSE: https://raw.githubusercontent.com/bytecodealliance/StarlingMonkey/main/LICENSE (fetched; Apache-2.0).
- Node.js v26.14.0 installed LICENSE and `process.versions` (local install; lines cited in F8).
- Rust toolchain licence: `~/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/share/doc/rust/COPYRIGHT.html` (local; "MIT OR Apache-2.0").
- Crate licence metadata: `cargo info` and `cargo metadata` against the crates.io index (ittapi 0.4.0, option-ext 0.2.0, r-efi 6.0.0, wit-bindgen 0.64.0, wasm-tools/wasmparser/wasm-encoder/wit-* 0.264.0, dlmalloc, compiler_builtins, wasmtime-wasi 51.0.1).
