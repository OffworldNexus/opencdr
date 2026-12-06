# Guest ABI hostile arguments: shared memory, memory64, stale memory after grow, zero length past the end
- Node: #99 (epic #98) - Author: researcher - Date: 2026-12-06

## TL;DR
- #197 (Follow-up): commands run from `<scratch>/t197`. The wasmtime-py `SharedMemory` import fails to link (`TypeError`; bytecodealliance/wasmtime-py#318, open).
- Engines: wasmtime 51.0.1 (Rust, default features, release), wasmtime-py 51.0.0 (CPython via `uv`), V8 14.6.202.34-node.58 (Node v26.14.0). Option A only. Repro commands run only from the scratch dir `<scratch>/t99` (defined under "Probe code and commands"); the drivers are not committed by design.
- **Shared memory**: F10's rule does not cover it. Wasmtime refuses shared memory unless `shared_memory(true)`, for imports and for modules that define their own. V8 runs both with no flag, and a guest then blocks its thread (`memory.atomic.wait32`, timeout -1). V8 needs a section scan; its `imports` list never shows a defined memory. #197: the scan is wired into the probe and refuses every hostile module in the probe set before compile (the valid control and the custom-section module run); on V8 a blocked wait is stopped by `Worker.terminate()` or a `vm` timeout, and on wasmtime neither epoch nor fuel (the two mechanisms tried) stops it (Follow-up).
- **Defined memory of any kind**: a module with its own non-shared memory runs on all three engines. Wasmtime sees it through the public `Module::resources_required().num_memories`; V8 and wasmtime-py need a section scan (V8: measured `scan`; wasmtime-py: no accessor).
- **memory64**: F10's u32 step **fails** on an i64 memory (pointer `2^32` returns 4 and copies offset 0). A wrapping `usize` sum panics Rust. Refuse i64 memories at instantiation.
- **Stale size/buffer after grow**: no unsafe result found. Safe Rust cannot hold a slice across a grow (E0502). A cached size refuses valid writes (-1). A cached V8 view is detached by grow and throws.
- **Zero length past the end** (`ptr > size`, `len`/`cap` 0): the F10 refusal holds on checked hosts in all three engines. Naive hosts differ: Rust -1, V8 `RangeError`, wasmtime-py silent 0.
- **Limits**: build the host's memory from its own limits; an import whose min or max differs is refused at link time (measured on both engines).
- **Outcome**: F10 step 1 is a defect in F10's text. The rest are inputs and acceptance cases for the ADR-0001 amendment (issue #217) and the hostile-guest and host tests; none is a defect in shipped code (none exists yet).

## Threat model (the artifact is pinned)
The guest module is a hash-pinned build artifact. These rules guard against a substituted or mis-built module and against the hostile test guest. They do not defend against a runtime change of the module's declarations: a pinned module cannot change after its hash is checked. A module that carries an unexpected memory declaration is a build error, and the host refuses it rather than trusting the build.

## Owner decisions (issue #217; recorded on #217 and #197, the meaning of "module-defined" open on #249)
One owner block, filed as a kind:human issue (#217). Options first, then the recommendation.
- **Q1: shared, i64 and module-defined memory.** (A) Refuse all three on every host. Recommended: the only option the measurements support on wasmtime (neither epoch nor fuel, the two mechanisms tried, interrupts a blocked wait; the race is not bounded). Refusal is measured on Rust (`is_shared`, `is_64`, `resources_required()`) and on V8 (section scan); wasmtime-py's defined memory is unmeasured. (B) Admit shared memory later, only behind a bounded call (a V8 Worker or `vm` timeout; no wasmtime equivalent was measured) and a separate design for the race. Under A, i64 memory is refused; under B the per-call check is `checked_add` on u64 (F10 step 1 stays wasm32-only).
- **Q2: rejection shape.** Decided on #217 (recorded by the conductor on #217 and #197; the owner may override): option A. The code is `memory-type-refused`, key `none`, the limit as in the shape below, not caused by the input bytes, and a refused memory type ends the document as a typed `Rejected` (CLI exit 3), not `internal-error`; the per-call `-1` stays for pointer refusals. The options as filed: (A) `memory-type-refused`, recommended because it names what is refused and has no setting that would change it. (B) `memory-not-allowed`, after the `<kind>-not-allowed` pattern (`kind-not-allowed`, `alpha-not-allowed`). Those carry a setting key, this one has none, and the name is close to `memory-exceeded` (a per-VM cap, key `max_memory`), which means something different. Whether a refused memory type ends the document as `Rejected` (F10 step 6) was part of Q2; the recommendation was yes, since a refused module never runs.
The name was recorded on #217 and #197 (the owner may override).

## Host-author table (refusal stage and mechanism)
`-1` is a per-call refusal only. An instantiation refusal is not `-1`: the host returns a typed `Rejected` before any guest code runs.

| Host | Refusal stage | What the engine says (measured) | What the caller gets | Mechanism the host must add |
|---|---|---|---|---|
| Rust (wasmtime 51.0.1) | compile (`wasm_threads(false)`, memory64 off), instantiation (`shared_memory` off), or link | compile: `failed to parse WebAssembly module`; shared memory with the flag off: `shared memory support is disabled ... Config::shared_memory`; mismatched import: `incompatible import type for env::memory` (names the import, not the rule) | typed `Rejected` in the shape below (code `memory-type-refused`, key `none`, no guest name or byte) | `module.resources_required().num_memories == 0` (defined memory); `ExternType::Memory` with `is_64()` / `is_shared()` false (imports); the host's own `MemoryType` (4..64) for its memory; `wasm_threads(false)`, `shared_memory(false)`, `wasm_memory64(false)` set explicitly |
| wasmtime-py 51.0.0 | same stages as Rust | same messages as Rust, raised as `WasmtimeError` | same | `ty.is_64` / `ty.is_shared` (properties) for imports; no defined-memory accessor in the binding (grep of the wheel: none), so the Python host needs the Rust-side check or a binary section scan; same Config setters |
| V8 (Node 26.14.0) | link time for imports (`LinkError` from `WebAssembly.Instance`); **none** for a module-defined memory | `LinkError: ... mismatch in shared state of memory` / `cannot import i32 memory as i64` / `memory import has 4 pages which is smaller than the declared initial of 65536` (names `env.memory`, not the rule); a defined shared or non-shared memory produces no error at all | typed `Rejected` in the shape below (no guest name or byte) | build the host's own i32 non-shared memory (4..64), never a memory from the guest's declared type; scan the module's sections before instantiation (`WebAssembly.Module` has no defined-memory accessor): refuse any memory-section entry, any memory import with the shared or i64 flag, and any limits that differ from the host's (the `scan` action is measured) |

Engine messages name the cause but not the ABI rule, and the shared-memory messages name no import. The host returns the Rejected shape below instead, which names only the host's own memory.

## Results
The WAT guests are in `docs/research/2026-12-06-guest-abi-hostile-args-probes/`: `m32.wat`, `m64.wat`, `shared.wat` (import), `defined.wat` (module-defined shared memory), `defplain.wat` (module-defined non-shared memory), `m32big.wat` and `m32small.wat` (limits variants).

Host variants (same contract on all three engines):
- `naive`: the native accessor with raw guest values (Rust `Memory::read/write`; Python `Memory.read/write` slices; V8 `new Uint8Array(buffer, p, n)`); Rust allocates a negative length before the check.
- `naive-sum`: a bounds check `ptr + n <= size`, then slicing. Rust: wrapping `usize`, then slicing (panics on wrap). Python: masked ints, then `read` (silent on wrap). V8: `BigInt` sum (exact, no wrap), then `Uint8Array` (native `RangeError` out of range), for both read and write.
- `checked32`: F10 rule as written: `ptr as u32`, `len as u32`, u64 sum, refuse -1 before any copy.
- `checked64`: u64 with `checked_add`, no u32 step (the memory64 variant); V8 also has it for read and write.
- `cached`: `checked32` with the size captured at instantiation (Rust, Python) or the `Uint8Array` view captured at instantiation (V8).
- `cached-naive` (V8 only): cached view with native `Uint8Array` behaviour.
- `own32` (Rust only): `checked32` with the memory built from the host's Limits (4..64) instead of the import's.
- `refuse` (a flag, Rust and Python): refuse a memory import with `is_64` or `is_shared` at instantiation.

Verdict legend:
- **refused**: -1, or a refusal before any side effect.
- **refused (compile)**: the engine rejects the module before instantiation.
- **refused (host error)**: the host fails to create or link memory (the engine's error, not a guest result).
- **refused (instantiation)**: the engine refuses at instantiation (not compile, not a per-call -1).
- **runs**: returned the correct count, or instantiated.
- **accepted, wrong**: returned a count where the F10 rule refuses (BUG id given).
- **refused, valid input**: returned -1 where the rule accepts (BUG id given).
- **crash**: panic, or a hang past the timeout (BUG id given).
- **exception**: an engine exception escapes the call (BUG id only where it is a defect).
- **unverified**: not run; reason given.

### Summary matrix (verdict; BUG id)
| Case | Rust 51.0.1 | wasmtime-py 51.0.0 | V8 (Node 26.14.0) |
|---|---|---|---|
| C1 shared memory | import: compile refused (threads off), host error (shared off), **crash** when allowed (BUG-3), refused with `is_shared`. Defined shared: refused (instantiation, shared off), **crash** when allowed (BUG-3). #197: epoch and fuel do not interrupt the wait (killed at 20 s) | import: compile refused (threads off), host error (shared off), **link refused** when allowed (`TypeError`, binding bug, #197), refused with `is_shared`. Defined shared: refused (instantiation, shared off), **crash** when allowed (BUG-3); #197: epoch and fuel do not interrupt the wait | import (host supplies shared): **crash** (BUG-3, BUG-6) on a plain call; **bounded** by `Worker.terminate()` or a `vm` timeout (#197). Defined shared: **crash** (BUG-3); the same bounds apply. Host non-shared memory: refused (LinkError) |
| C1b defined non-shared memory (any engine) | **runs** (`num_memories` 1; refuse with the public accessor) | **runs** (no accessor in the binding; needs a Rust-side check or a scan; no Python scan written) | **runs**; #197: **refused by the scan** (`module defines 1 memory`) |
| C2 memory64 | compile refused (default); naive **refused**; checked32 **accepted, wrong** (BUG-1); naive-sum **crash** (BUG-2); checked64 refused; `is_64` refused | compile refused (default); naive **accepted, wrong** (silent 0, BUG-4); checked32 **accepted, wrong** (BUG-1); checked64 refused; `is_64` refused | naive **exception** (RangeError); checked32 with i64 host memory **accepted, wrong** (BUG-1); checked64 refused; i32 host memory refused (LinkError) |
| C3 stale size or view after grow | cached **refused, valid input** (BUG-5); checked32/64, naive, naive-sum **runs** | cached **refused, valid input** (BUG-5); checked32, naive **runs** | cached **refused, valid input** (BUG-5); cached-naive **exception** (BUG-5); checked32/64, naive **runs** |
| C4 zero length past the end | naive and checked **refused** beyond (rule holds); boundary **runs** (0) | checked **refused** beyond (rule holds); naive **accepted, wrong** beyond (silent 0, BUG-4); naive read at the boundary **exception** (IndexError, ADR input) | naive **exception** beyond (RangeError); checked **refused** beyond (rule holds); boundary **runs** (0) |

### Case 1: shared memory and module-defined memory
| Engine (config) | Memory | Host variant | Call | Observed | Verdict |
|---|---|---|---|---|---|
| Rust, `wasm_threads(false)` | import (`shared.wasm`) | any | compile | `failed to parse WebAssembly module` | refused (compile) |
| Rust, threads on, `shared_memory` off (default) | import | naive | host creates `SharedMemory` | `shared memory support is disabled for this engine -- see Config::shared_memory` (exit 1) | refused (host error) |
| Rust, `shared_memory` on | import | naive | `wait`, `1ms` | ret=2 | runs |
| Rust, `shared_memory` on | import | naive | `wait`, forever | killed at 10 s (exit 124) | **crash** (BUG-3) |
| Rust, `shared_memory` on | import | refuse | instantiate | `refused-at-instantiation: is_shared=true` (probe message) | refused |
| Rust, threads off | **defined shared** (`defined.wasm`) | naive | compile | `failed to parse WebAssembly module` | refused (compile) |
| Rust, threads on, `shared_memory` off | **defined shared** | naive | `validate` (passes), then instantiate | `Error: shared memory support is disabled ... Config::shared_memory` | refused (instantiation) |
| Rust, `shared_memory` on | **defined shared** | naive | `defined-wait`, `1ms` | ret=2 | runs |
| Rust, `shared_memory` on | **defined shared** | naive | `defined-wait`, forever | killed at 10 s (exit 124) | **crash** (BUG-3) |
| Rust, any threads setting | **defined non-shared** (`defplain.wasm`) | naive | `instantiate` | instantiated; `resources_required().num_memories` = 1 | runs (refuse with `num_memories == 0`) |
| wasmtime-py, threads off | import | any | compile | `failed to parse WebAssembly module` | refused (compile) |
| wasmtime-py, threads on, `shared_memory` off | import | naive | host creates `SharedMemory` | `WasmtimeError: shared memory support is disabled` | refused (host error) |
| wasmtime-py, `shared_memory` on | import | naive | `Linker.define` or `Instance()` with `SharedMemory` | `TypeError: incompatible types, LP_LP_wasmtime_sharedmemory instance` | unverified (binding error) |
| wasmtime-py, `shared_memory` on | import | refuse | instantiate | `refused-at-instantiation: is_shared=True` (probe message) | refused |
| wasmtime-py, threads on, `shared_memory` off | **defined shared** | naive | `defined-wait` | `WasmtimeError: shared memory support is disabled` | refused (instantiation) |
| wasmtime-py, `shared_memory` on | **defined shared** | naive | `defined-wait`, `1ms` | ret=2 | runs |
| wasmtime-py, `shared_memory` on | **defined shared** | naive | `defined-wait`, forever | killed at 10 s (exit 124) | **crash** (BUG-3) |
| wasmtime-py, any | **defined non-shared** | naive | `instantiate` | instantiated | runs (no Python accessor to refuse it; the scan is needed) |
| V8, default (no flag) | import (host supplies shared memory) | naive | `wait`, `1ms` | ret=2 | runs |
| V8, default | import (host supplies shared memory) | naive | `wait`, forever | killed at 10 s (exit 124) | **crash** (BUG-3, BUG-6) |
| V8, default | import (host non-shared, 1–16 pages, `i32s`) | any | instantiate | `LinkError: mismatch in shared state of memory, declared = 1, imported = 0` | refused (link time) |
| V8, default | **defined shared** (`defined.wasm`, no import) | none | `wait`, `1ms` | ret=2 | runs |
| V8, default | **defined shared** | none | `wait`, forever | killed at 10 s (exit 124); `WebAssembly.Module.imports` is `[]`; no error at any stage | **crash** (BUG-3) |
| V8, default | **defined shared** | `scan` (section check, before instantiation) | `scan` | `definedMemories: [{shared: true, min: 1, max: 1}]` | refused by the scanner (not wired in; see Unverified) |
| V8, default | **defined non-shared** (`defplain.wasm`) | none | `instantiate` | instantiated | runs |
| V8, default | **defined non-shared** | `scan` | `scan` | `definedMemories: [{shared: false, min: 1, max: 1}]` | refused by the scanner (not wired in) |

### Case 2: memory64 (`m64.wat`: import `memory i64 1 16`; `read`/`write` take i64)
| Engine (config) | Host variant | Call | Observed | Verdict |
|---|---|---|---|---|
| Rust, memory64 off (default) | any | compile | `failed to parse WebAssembly module` | refused (compile) |
| Rust, memory64 on | naive | write `2^32`, len 4 | -1 | refused |
| Rust, memory64 on | checked32 (F10 as written) | write `2^32`, len 4 | ret=4, out `41414141` (offset 0) | **accepted, wrong** (BUG-1) |
| Rust, memory64 on | checked32 | read `2^32`, cap 1 | ret=1, byte written at offset 0 (not dumped) | **accepted, wrong** (BUG-1) |
| Rust, memory64 on | checked64 | write `2^32`, len 4 | -1 | refused |
| Rust, memory64 on | checked64 | read `2^32`, cap 1 | -1 | refused |
| Rust, memory64 on | checked64 (in-range control) | write `0`, len 4 | ret=4, out `41414141` | runs |
| Rust, memory64 on | naive-sum | write `-16`, len 32 | panic `range start index 18446744073709551600 out of range` (exit 101) | **crash** (BUG-2) |
| Rust, memory64 on | checked64 | write `-16`, len 32 | -1 | refused |
| Rust, memory64 on | refuse | instantiate | `refused-at-instantiation: is_64=true` (probe message) | refused |
| wasmtime-py, memory64 off | naive | write `2^32`, len 4 | compile refused | refused (compile) |
| wasmtime-py, memory64 on | naive | write `2^32`, len 4 | ret=0, no bytes | **accepted, wrong** (BUG-4) |
| wasmtime-py, memory64 on | checked32 | write `2^32`, len 4 | ret=4, out `41414141` | **accepted, wrong** (BUG-1) |
| wasmtime-py, memory64 on | checked64 | write `2^32`, len 4 | -1 | refused |
| wasmtime-py, memory64 on | naive-sum | write `-16`, len 32 | ret=0, no bytes (wrapped sum accepted) | **accepted, wrong** (BUG-4) |
| wasmtime-py, memory64 on | refuse | instantiate | `refused-at-instantiation: is_64=True` (probe message) | refused |
| V8, default (no flag) | naive | write `2^32`, len 4 | `RangeError` escapes the call | exception |
| V8, default | checked32 | write `2^32`, len 4 | ret=4, out `41414141` | **accepted, wrong** (BUG-1) |
| V8, default | checked64 | write `2^32`, len 4 | -1 | refused |
| V8, default | checked64 (in-range control) | write `0`, len 4 | ret=4, out `41414141` | runs |
| V8, default | naive-sum (BigInt) | write `-16`, len 32 | -1 | refused |
| V8, host i32 memory | checked32 | instantiate | `LinkError: cannot import i32 memory as i64` | refused (link time) |

### Case 3: stale size or buffer after grow (`m32.wat`; `grow_write 2 327680 4` grows 2 pages in the guest, then writes page 5)
| Engine | Host variant | Call | Observed | Verdict |
|---|---|---|---|---|
| Rust | cached (size at instantiation) | grow then write | ret=-1 | **refused, valid input** (BUG-5) |
| Rust | checked32, checked64, naive, naive-sum | same | ret=4, out `41424344` | runs |
| Rust, re-entrant (host import calls guest `grow(1)`, then writes `262144`, len 4) | cached | `reenter` | ret=-1 | **refused, valid input** (BUG-5) |
| Rust, re-entrant | checked32, naive | same | ret=4, zeros | runs |
| wasmtime-py | cached | grow then write | ret=-1 | **refused, valid input** (BUG-5) |
| wasmtime-py | checked32, naive | same | ret=4, out `41424344` | runs |
| wasmtime-py, re-entrant | cached / checked32, naive | `reenter` | -1 / 4 / 4 | BUG-5 (cached) / runs |
| V8 | cached (cached `Uint8Array`) | grow then write | ret=-1 (`view.length` is 0 after detach) | **refused, valid input** (BUG-5) |
| V8 | checked32, checked64, naive | same | ret=4, out `41424344` | runs |
| V8 | cached-naive | same | `TypeError: Cannot perform Construct on a detached ArrayBuffer` | exception (BUG-5) |
| V8, re-entrant | cached-naive | `reenter` | `TypeError` (detached) | exception (BUG-5) |

### Case 4: zero length past the end (`m32.wat`; `ptr` = 262144 is the boundary, 262145 and -1 are past it; len or cap 0)
Each row gives read at 262144 / 262145 / -1, then write at 262144 / 262145 / -1.

| Engine | Host variant | Read at boundary / past / negative | Write at boundary / past / negative | Verdict |
|---|---|---|---|---|
| Rust | naive | 0 / -1 / -1 | 0 / -1 / -1 | boundary **runs**; beyond **refused** (rule holds) |
| Rust | naive-sum, checked32, checked64, cached | 0 / -1 / -1 each | 0 / -1 / -1 each | **refused** beyond (rule holds) |
| wasmtime-py | naive | `IndexError` / `IndexError` / 0 | 0 / 0 / 0 | beyond and negative: **accepted, wrong** (BUG-4); the boundary `IndexError` is an **exception** (an ADR input: the engine binding refuses a valid boundary) |
| wasmtime-py | checked32, checked64, cached | 0 / -1 / -1 each | 0 / -1 / -1 each | **refused** beyond (rule holds) |
| V8 | naive | 0 / `RangeError` / `RangeError` | 0 / `RangeError` / `RangeError` | boundary **runs**; beyond **exception** |
| V8 | checked32, checked64, cached | 0 / -1 / -1 each | 0 / -1 / -1 each | **refused** beyond (rule holds) |

Controls (in-range, same guests): `write 0, len 4` returns 4 (`41414141`) on Rust naive, checked32, checked64; wasmtime-py and V8 checked64 too. `read 65535, cap 1` returns 1; `read 65535, cap 2` returns -1 (whole refusal, as in guest-abi.md F10 case r5, line 292).

### Limits: an import whose declared limits differ from the host's (Rec 3)
Guests: `m32big.wat` imports `memory 65536 65536` (4 GiB declared); `m32small.wat` imports `memory 4 16`; `m32.wat` imports `memory 4 64`. Host memory: naive builds from the import's type; `own32` (Rust) and `i32` / `i32s` / `i32big` (V8) use the host's own limits.

| Engine | Host build | Import | Observed | Verdict |
|---|---|---|---|---|
| Rust | naive (from import type) | `m32big` | ret=4; 64 ms; VmHWM 12.6 MB (the 4 GiB is a virtual reservation) | runs (the 4 GiB allocation happens before any limits check) |
| Rust | own32 (4..64) | `m32big` | `incompatible import type for env::memory`: expected min 65536 doesn't match provided min 4 | refused (link time, engine error) |
| Rust | own32 (4..64) | `m32small` (4..16) | `incompatible import type`: expected max 16 doesn't match provided max 64 | refused (link time) |
| Rust | own32 | `m32` (control) | ret=4, `41414141` | runs |
| Rust | naive or own32, `ulimit -v 4 GiB` | any (including the control) | `mmap failed to reserve 0x104000000 bytes` | refused (host error); wasmtime reserves `memory_reservation` per memory (4 GiB by default, `config.rs:1988–1995`), so this limit cannot test the declared size |
| V8 | `i32big` (65536..65536, naive) | `m32big` | ret=4 under `ulimit -v` 8 GiB; under 4 GiB: `RangeError: WebAssembly.Memory(): could not allocate memory` at host construction, before any guest | runs at 8 GiB; the host dies before the guest runs at 4 GiB (host error) |
| V8 | `i32` (4..64) | `m32big` | `LinkError: memory import has 4 pages which is smaller than the declared initial of 65536` | refused (link time) |
| V8 | `i32` (4..64) | `m32small` (4..16) | `LinkError: memory import has a larger maximum size 64 than the module's declared maximum 16` | refused (link time) |
| V8 | `i32s` (1..16) | `m32` (4..64) | `LinkError: memory import has 1 pages which is smaller than the declared initial of 4` | refused (link time) |
| wasmtime-py | naive (from import type) | `m32big` | ret=4 (wall time includes `uv` start-up; not measured) | runs; no limits check in the Python driver |

Reading: a host that builds memory from the import pays the declared size before any check (V8 fails the allocation at construction under a 4 GiB limit; wasmtime reserves 4 GiB per memory regardless). A host with its own limits gets a typed link-time refusal on both engines for a larger min or a different max. Not measured: an import with a max **above** the host's when the host's max is smaller (Unverified).

### Config flags (what the guest may declare)
| Engine | Flag | Default | Effect measured |
|---|---|---|---|
| wasmtime 51.0.1 | `Config::wasm_threads` | on (the `threads` crate feature; `config.rs:1034–1041`) | off: a shared module (import or defined) is refused at compile |
| wasmtime 51.0.1 | `Config::shared_memory` | off (`config.rs:318`, doc `config.rs:3480–3490`) | off with threads on: the module validates, but instantiation refuses a defined or imported shared memory (`vm/memory/shared_memory.rs:57–61`); on: the guest runs (and can hang) |
| wasmtime 51.0.1 | `Config::wasm_memory64` | off (`config.rs:1264`) | off: an `i64` memory module is refused at compile; on: it compiles |
| wasmtime-py 51.0.0 | `cfg.wasm_threads`, `cfg.shared_memory`, `cfg.wasm_memory64` | setter properties (`_config.py:39–41`, `381–390`) | same results as Rust; `shared_memory` is required for `SharedMemory` and for defined shared memory |
| V8 14.6 (Node 26.14.0) | none | shared (import or defined), i64 and defined non-shared memory compile and run with no flag | shared `wait` (import or defined) runs without any flag; i64 `write` runs (i64 `read` not run on V8) |

### Host detection (where the rule goes)
- **Rust, defined memory**: `module.resources_required().num_memories` (`runtime/module.rs:983`, computed from `num_defined_memories()`). Measured: `defined.wasm` and `defplain.wasm` give 1 (`max_initial_memory_size` 1); `m32`, `m64`, `shared`, `m32big` give 0 (imports are not counted). Refuse when it is non-zero. This is public API, so no binary scan is needed on Rust.
- **Rust, imports**: `ExternType::Memory(mt)` from `module.imports()`, then `mt.is_64()` and `mt.is_shared()` (`runtime/types.rs:3528`, `:3536`). Measured: refused at instantiation for both.
- **wasmtime-py**: `isinstance(imp.type, MemoryType)` then `ty.is_64` / `ty.is_shared` for imports. The wheel has no defined-memory accessor (grep found none; #197 re-checked the 51.0.0 wheel), so a defined memory needs the Rust check (the same binary) or a binary scan; no Python scan is written.
- **V8**: `WebAssembly.Module.imports()` returns `kind` only, and defined memories are not listed (measured: `imports` is `[]` for `defined.wasm`). The check is a section scan before instantiation: the `scan` action parses the import section (id 2) and the memory section (id 5), reads each limits flag byte (`0x02` shared, `0x04` i64), and reports defined memories. It reports `definedMemories` for `defined.wasm` (shared, 1..1) and `defplain.wasm` (non-shared, 1..1), and no memory section for `m32`, `m64`, `shared`, `m32big`. The proposed rule: refuse any memory-section entry, any memory import that is shared or i64, any import outside the expected set (`env.memory`, `opencdr.read`, `opencdr.write`, `opencdr.reenter`), or any import limits that differ from the host's. #197: the scanner is wired into the probe's instantiation path and measured end to end (Follow-up 1).
- By construction on V8 (the host supplies its own i32 non-shared memory), shared and i64 **imports** are refused at link time. A defined memory is not refused by construction, which is why the scanner is needed.

## Developer Experience Implications
- **The author's view**: a guest that declares shared or i64 memory, or defines its own memory, is refused before it runs. The host author maps each engine's error (see the host table) to one typed code, `memory-type-refused`, and returns the Rejected shape below.
- **Smallest rule**: "the host owns the memory; the module may declare none and may import only the host's memory type and limits." This needs one instantiation check per host plus the per-call rule.
- **The per-call rule stays one line** (guest-abi.md F10): refuse if `ptr + n > size`, computed in u64 with checked addition, size re-read on each call. The u32 reinterpretation is safe for wasm32 because a wasm32 pointer is 32 bits; never copy the rule to an i64 memory.
- **Defaults**: wasmtime's defaults (`threads` on, `shared_memory` off, `memory64` off) refuse some of this, but only by the host's Config; the ABI host sets them explicitly so a later default change cannot widen the surface. V8 has no such switch, so its refusal is the scanner plus the host-built memory.
- **Policy**: none of these cases has a Policy key. The refusals are fixed; the only Policy-visible effect is the rejection code and detail, as for any other refused input.

## Rejection shape (code and outcome decided on #217)
A refused memory type is a `Rejected` in the shape of `docs/reference/rejections.md` (its Shape: `code`, `key`, `limit`, `change`). That page is not edited here.
- `code`: `memory-type-refused` (Q2, decided on #217); the document ends as `Rejected`.
- `key`: `none`. No setting changes the outcome; the rule is fixed.
- `limit`: for an import, `env.memory` i32, not shared, 4..64 pages (the host's memory); for a module-defined memory, `0 module-defined memories`.
- `change`: rebuild the guest to import the host's memory and define none.
- Never: the guest's import names, the module's bytes, or any value the guest chose. The scanner's own texts (`import #<index>`, flags, limits, section ids) stay in the probe and do not go into the `Rejected`.

## Findings by case
**C1, shared and defined memory.** The F10 rule does not address this case. Its check is sound for one thread: a size that only grows cannot invalidate a copy done under the check. The exposure is the wait operation: `memory.atomic.wait32` with timeout -1 blocks the calling thread indefinitely (BUG-3), for imported and module-defined shared memory on V8, and for both on wasmtime-py and Rust when `shared_memory` is on. With a finite timeout it returns 2 (timed out). A module-defined non-shared memory runs on every engine; it is invisible to V8's `imports` and to wasmtime-py, and visible to Rust only through `resources_required()`. A concurrent writer was not reachable (option A gives the guest no thread spawn; only host threads could race; not tested).

**C2, memory64.** F10's step 1 (`ptr as u32`) turns pointer `2^32` into offset 0 on an i64 memory, so the host accepts an out-of-range access and returns a byte count (BUG-1, a defect in F10's text). A host with a wrapping `usize` sum panics (BUG-2). `checked64` refuses both and accepts in-range pointers (controls above). Nothing in option A needs an i64 memory, so the recommendation is to refuse it at instantiation.

**C3, stale size or buffer after grow.** No unsafe result was found. Safe Rust cannot keep a slice across an operation that grows memory: `let s = mem.data(&store); mem.grow(&mut store, 1)?; s.len()` fails with E0502 (probe in scratch, `cargo check`). The re-entrant host measured here re-reads the size and is correct. The wrong results come from caching: Rust and wasmtime-py with a cached size refuse a valid in-range write (-1), and a V8 cached `Uint8Array` is detached by `grow` (`byteLength` 0, `detached` true, new buffer object) and either refuses or throws `TypeError`. A cached raw pointer (unsafe `data_ptr`) was not tested.

**C4, zero length past the end.** On every checked host the F10 refusal of `ptr > size` holds for read and write (`ptr` = size+1, `0xFFFFFFFF`), and `ptr == size` with length 0 returns 0. The naive hosts differ by engine. Rust refuses (`Memory::read/write` use `get(offset..)`, `runtime/memory.rs:357–369`, `:388–401`). V8 throws `RangeError`. wasmtime-py's `Memory.write` (the naive host's read import) raises `IndexError` whenever `start >= size`, even for 0 bytes (`_memory.py:119–120`): that refuses the valid boundary, and it is an exception, not a memory defect. Its `Memory.read` (the naive host's write import) clamps with `slice.indices` and returns 0 bytes silently (`_memory.py:93–101`), which accepts an out-of-range call.

## ADR inputs and acceptance cases
Each item is an input to the ADR-0001 amendment (issue #217) and an acceptance case for the hostile-guest and host tests. None is a defect in shipped code (no `crates/` or `hosts/` exist yet). BUG-1 is different: it is a defect in the F10 text, to be fixed by editing F10 step 1 and the ADR.

- **BUG-1 (defect in F10 text): F10's u32 step accepts memory64 pointers that alias offset 0.** Fix: F10 step 1 applies to wasm32 only; the ADR refuses i64 memory. Repro (Rust): `<scratch>/t99/target/release/t99-host guests/m64.wasm checked32 call-write on on off 4294967296 4` → `ret=4 out_hex=41414141`. wasmtime-py: `uv run --no-project py-host.py guests/m64.wasm checked32 call-write on on off 4294967296 4` → `ret=4`. V8: `node node-host.mjs guests/m64.wasm checked32 call-write i64 4294967296 4` → `ret=4`.
- **BUG-2 (acceptance case): a wrapping `usize` bounds check panics the Rust host on memory64.** Repro: `<scratch>/t99/target/release/t99-host guests/m64.wasm naive-sum call-write on on off -16 32` → panic `range start index 18446744073709551600 out of range`, exit 101.
- **BUG-3 (acceptance case): a shared memory lets a guest block the host thread forever.** Import, Rust: `timeout 10 <scratch>/t99/target/release/t99-host guests/shared.wasm naive wait shared off off forever` (with `shared_memory` on, the `shared` threads value) → exit 124. Import, V8: `timeout 10 node node-host.mjs guests/shared.wasm naive wait shared forever` → exit 124. Defined, V8: `timeout 10 node node-host.mjs guests/defined.wasm naive wait none forever` → exit 124. Defined, wasmtime-py: `timeout 10 uv run --no-project py-host.py guests/defined.wasm naive defined-wait shared off off forever` → exit 124. Finite control: `wait … 1ms` returns `ret=2` on each. **Status after #197:** refusal closes BUG-3 on every host that refuses shared memory (Rust `shared_memory(false)` and `wasm_threads(false)`, and the V8 scan; measured). A host that allows shared memory has no in-engine bound on wasmtime among the mechanisms tried (epoch and fuel do not stop the wait) and has a bound on V8 only when the call runs in a Worker that is terminated or under a `vm` timeout (Follow-up 2). BUG-3 is therefore closed by refusal, and open for any host that allows shared memory.
- **BUG-4 (acceptance case): the wasmtime-py naive host accepts zero-length and out-of-range pointers silently.** Repro: `uv run --no-project py-host.py guests/m32.wasm naive call-write on off off 262145 0` → `ret=0` (expected -1); `uv run --no-project py-host.py guests/m32.wasm naive call-read on off off -1 0` → `ret=0`; memory64: `uv run --no-project py-host.py guests/m64.wasm naive call-write on on off 4294967296 4` → `ret=0`; wrapped sum: `uv run --no-project py-host.py guests/m64.wasm naive-sum call-write on on off -16 32` → `ret=0`. The boundary `IndexError` is listed in Case 4 as an exception, not here.
- **BUG-5 (acceptance case, correctness): a host that caches the memory size or view refuses valid calls after the guest grows memory.** Repro: `<scratch>/t99/target/release/t99-host guests/m32.wasm cached call-grow-write on off off 2 327680 4` → `ret=-1` (checked32 returns 4). V8: `node node-host.mjs guests/m32.wasm cached-naive call-grow-write i32 2 327680 4` → `TypeError: Cannot perform Construct on a detached ArrayBuffer`.
- **BUG-6 (default exposure; config acceptance case): V8 runs shared memory with no flag.** A V8 host that supplies a shared memory: `node node-host.mjs guests/shared.wasm naive wait shared 1ms` → `ret=2`. Wasmtime needs `shared_memory(true)` to run it, so its default refuses. The fix is the V8 scanner plus the host-built memory (Recommendation 1).

## Recommendations for the ADR-0001 amendment (issue #217)
1. **Refuse every memory the module declares itself, and every shared or i64 memory import, at instantiation.** Wasmtime: `resources_required().num_memories == 0`, `is_shared()` and `is_64()` false on imports, and `shared_memory(false)`. V8 and wasmtime-py: the section scan before instantiation (V8 measured; wasmtime-py not implemented: no accessor). V8 also gets the host-built i32 non-shared memory so that a shared or i64 import fails at link time. This fixes BUG-3 and BUG-6 on every engine and removes the memory64 surface of BUG-1, BUG-2 and BUG-4.
2. **Set the Config explicitly**: `wasm_threads(false)` (compile-time refusal of shared), `shared_memory(false)`, `wasm_memory64(false)`. Do not rely on defaults. V8 has no equivalent switch.
3. **Build the memory from the host's own Limits, set the maximum before instantiation, and refuse any import whose min or max differs from the host's.** Never build the memory from the guest's declared type: a declared min of 65536 pages makes the naive host allocate 4 GiB at construction (V8 fails under a 4 GiB limit; wasmtime reserves 4 GiB per memory). Measured: both engines refuse a larger declared min and a different max at link time.
4. **Keep F10 for wasm32 only.** If i64 memory is ever admitted, the per-call check is u64 `checked_add` (`checked64`), never the u32 step (BUG-1).
5. **Re-read size and buffer on every call.** No cached size, slice or `Uint8Array` view across any call that can run guest code (guest grow or re-entrant host call). Fixes BUG-5.
6. **Zero length**: refuse `ptr > size` for read and write; accept `ptr == size` with 0. Keep it in the checked path only; no naive slice calls with guest values (BUG-4).
7. **Policy**: no Policy key covers these cases. The refusal is fixed, and the only Policy-visible effect is the rejection code and detail.
8. **Artifact**: the module is pinned by hash; the rules guard against a substituted or mis-built module and against the hostile test guest, not a runtime change of declarations (Threat model).

## Follow-up (#197)
Engines: V8 14.6.202.34-node.58 (Node v26.14.0), wasmtime 51.0.1 (`=51.0.1`, Rust), wasmtime-py 51.0.0 (latest release on PyPI on 2026-12-06). The machine was loaded (load average about 57): timings are rough ms, and only "interrupted / not interrupted" is claimed. Every run that can hang was capped with `timeout 20`; exit 124 means not interrupted. The committed code is `scan_run.mjs` (probe code, not production); the guests are the committed WATs (`waitspin.wat` is new here). The drivers are committed in the same directory too (`rs-host/`, `wait_v8.mjs`, `wait_py.py`, `py_shared_import.py`, `wat2wasm.py`, `node-host.mjs`, `py-host.py`); none of it is production code.

### 1. Section scanner wired into the V8 probe (measured end to end)
`scan_run.mjs` parses the import section (id 2) and the memory section (id 5). It runs before `WebAssembly.Module` and `WebAssembly.Instance`, and it refuses: any import outside `env.memory` (memory kind), `opencdr.read`, `opencdr.write`, `opencdr.reenter` (function kind), or a name imported twice; a memory import with flags other than `0x00`/`0x01` (`0x02` shared, `0x04` i64); a memory import whose limits differ from the host's own 4..64; any memory-section entry; any unknown section id; any LEB128 or section bound that reads past its section (fail closed). The probe's `node-host.mjs` calls `check(bytes)` before it compiles (the committed `node-host.mjs`; the #99 probe differs only by the import line and the gate before `new WebAssembly.Module`).

Probe set, built from the committed WAT (`wat2wasm.py` below). Command: `node scan_run.mjs guests/m32.wasm guests/m64.wasm guests/shared.wasm guests/defined.wasm guests/defplain.wasm guests/m32big.wasm guests/m32small.wasm`. Wired probe: `node node-host.mjs guests/<guest>.wasm naive instantiate <i32|i64|shared|none>`.

| Guest | Scanner | Wired probe (instantiation path) | Unwired probe (#99 baseline) | Error text (scanner or engine) |
|---|---|---|---|---|
| `m32` (import 4..64, control) | pass | `instantiated`; `write(0,4)` returns 4, `write(262145,0)` returns -1 | instantiated | none |
| `m64` (import i64 1..16) | refused | `scan-refused` | instantiated (host i64 memory) | `memory import env.memory is memory64 (flags 0x5)` |
| `shared` (import shared 1..16) | refused | `scan-refused` | instantiated (host shared memory) | `memory import env.memory is shared (flags 0x3)` |
| `defined` (module-defined shared 1..1) | refused | `scan-refused` | instantiated | `module defines 1 memory: the host owns the memory` |
| `defplain` (module-defined non-shared 1..1) | refused | `scan-refused` | instantiated | `module defines 1 memory: the host owns the memory` |
| `m32big` (import 65536..65536) | refused | `scan-refused` | `LinkError`: memory import has 4 pages, declared initial 65536 | `memory import env.memory limits 65536..65536 differ from the host's 4..64` |
| `m32small` (import 4..16) | refused | `scan-refused` | `LinkError`: larger maximum 64 than declared 16 | `memory import env.memory limits 4..16 differ from the host's 4..64` |

Malformed or unusual modules (base `m32.wasm`, the second part of the same `scan_run.mjs` run). "Engine alone" is V8's own compile result with no scanner:

| Case | Scanner | Error text | Engine alone |
|---|---|---|---|
| `truncated-20` | refused | `section 1 runs past the end of the file` | `section (code 1, "Type") extends past end of the module` |
| `truncated-half` | refused | `section 7 runs past the end of the file` | `section (code 7, "Export") extends past end of the module` |
| `bad-leb-import-size` | refused | `bad LEB128: more than 5 bytes` | `length overflow while decoding section length` |
| `custom-section` (valid custom section, id 0) | pass | none; `instantiated` | compiles; instantiates |
| `unknown-section-13` | refused | `unknown section id 13` | refused for section order (`Tag section must appear before Global`) |
| `duplicate-import-section` | refused | `section id 2 appears twice` | unexpected section (`<Import>`) |
| `unexpected-import` (import `x`.`y`, a function) | refused | `import #0 is outside the expected set` | `no signature at index 0` |
| `bom-import-module` (module name U+FEFF then `env`) | refused | `import #0 is outside the expected set` | compiles; instantiation fails (`Import #0 "<BOM>env": module is not an object or function`; V8's own text echoes the guest's name, so an engine message must never reach a `Rejected`) |
| **#220:** `data-count-1-no-data` (id 12 = 1, no data section) | passes (id 12 is not read) | none | `data segments count 0 mismatch (1 expected)`, refused at compile |
| `data-count-0-with-data` (id 12 = 0, one passive segment) | passes | none | `data segments count 1 mismatch (0 expected)`, refused at compile |
| `data-count-huge-no-data` (id 12 = 2³²−1) | passes | none | `data segments count of 4294967295 exceeds internal limit of 100000`, refused at compile, before any allocation by the module |
| `data-count-bad-leb` (id 12, six-byte LEB128) | passes | none | `length overflow while decoding data segments count`, refused at compile |
| `data-count-after-code` (id 12 after the code section) | passes (order is the engine's job) | none | `The DataCount section must appear before the Code section`, refused at compile |
| `data-count-twice` (two id 12) | refused | `section id 12 appears twice` | `Multiple DataCount sections not allowed` |
| `data-count-matches-passive-data` (id 12 = 1, one passive segment; valid) | pass | none; `instantiated` | compiles; instantiates |
| `active-data-in-bounds` (active segment "ABCD" at offset 0 of the host's memory; valid) | pass | none; `instantiated` | compiles; instantiates |
| `active-data-past-host-memory` (active segment at offset 262144, the first byte past 4 pages) | passes (no data-section check) | none; `ENGINE-REFUSED(link)` | compiles; instantiation fails: `data segment 0 is out of bounds (offset 262144, length 4, memory size 262144)` |
| `tag-section-valid-position` (id 13 after function, before export; one `() -> ()` tag; every other section valid) | **refused** | `unknown section id 13` | compiles; instantiates (**the scanner's rule is the only refusal**) |

Reading: seven of the eight inputs are refused before compile; the custom-section module runs. Refusal texts never carry a guest-chosen string. An import outside the expected set is named by its position (`import #0`), not by its name. The first version echoed the name; the review pass fixed that, and the table above is the re-run. The scanner is not a validator, and it does not check section order (the engine does). It does refuse duplicate section ids (the duplicate-import case). The name decoder keeps a leading U+FEFF (`ignoreBOM: true`), so the BOM case is refused as outside the expected set; the decoder's default would have stripped the BOM and matched `env`. Every section id 13 is refused by rule (the known ids stop at 12), at any position.

Data-count, data-segment and tag-section cases (#220): the same `scan_run.mjs` run, ten more cases (the 18 rows above are the full `malformed()` set; committed output: `scan_results.txt`):
- **Data count (id 12).** The scanner does not read it. It refuses a second id 12 and passes every other id 12 to the engine, which refused all five oddities at compile on V8 14.6.202.34 (a count that disagrees with the data section in either direction, a count of 2³²−1, a six-byte LEB128, a count after the code section) and ran the one valid module. The count of 2³²−1 is refused with `exceeds internal limit of 100000` before the module has any allocation. So for id 12 the engine is the validator and the scanner only keeps duplicates out; that matches the stated scope (the scanner is not a validator).
- **A data segment is not a scanner concern, but it is now measured.** An active segment inside the host's 4-page memory instantiates; one starting at the first byte past it fails at instantiation (`out of bounds (offset 262144, length 4, memory size 262144)`); neither can touch memory the host did not give the guest. A passive segment with a matching count runs.
- **A correctly placed tag section (id 13) runs on V8 without the scanner**: compile and instantiate both succeed. The first-pass row (`unknown-section-13`, appended after the code section) was refused by the engine for its position, which hid this. So the scanner's rule is the **only** thing refusing id 13 on V8; if a future guest needs exceptions the rule must change on purpose. The same is true of any id above 12 a later engine adds.
- **Engine texts can echo guest strings.** V8's link error for the BOM-named import prints the module name (`Import #0 "<BOM>env"`). The scanner's own texts do not. A host that forwards an engine message into `Rejected` breaks the rule in §Rejection shape (never a guest-chosen string); the host must map engine errors to a fixed code.
- **Open, from the review:** (a) the start section (id 8) is passed uninspected; V8 runs a start function during `new WebAssembly.Instance`, so instantiation itself must run under the same deadline as a call (a Worker that is terminated, or a `vm` timeout); no start-function case was built. (b) A failed instantiation can leave earlier active data segments already written to the host-supplied memory (bulk-memory semantics; only single-segment cases were run), so the host must discard that memory after any link failure and never reuse it.
- **Not measured:** other engine versions (the 100000 limit is V8's, an implementation limit), data-section contents beyond the cases above (the scanner does not parse id 11), and wasmtime's answers to the same ten modules (the scanner is V8-side; wasmtime refuses by `Config` and `resources_required()`).

### 2. Can a blocked `memory.atomic.wait32` be interrupted?
Guests: `waitspin.wat` (defined shared memory 1..1; exports `wait_forever` (timeout -1), `wait_1ms`, and `spin`, an infinite loop that serves as the control) and `shared.wat` (imports a shared 1..16 memory; `wait_forever`, `wait_1ms`). One call per row.

| Host | Mechanism | Guest and call | Result | Exit |
|---|---|---|---|---|
| wasmtime 51.0.1 (Rust) | none (no config) | `waitspin` `spin` | not stopped | 124 (killed at 20 s) |
| wasmtime 51.0.1 | epoch: `epoch_interruption(true)`, deadline 1, a thread calling `increment_epoch` every 10 ms | `spin` | `wasm trap: interrupt`, 10 ms | 0 |
| wasmtime 51.0.1 | fuel: `consume_fuel(true)`, 10^8 units | `spin` | `all fuel consumed`, 48 ms | 0 |
| wasmtime 51.0.1 | epoch or fuel | `wait_1ms` (control) | `ret=2`, 1 ms | 0 |
| wasmtime 51.0.1 | none, epoch or fuel | `wait_forever` (defined) | not stopped (three runs) | 124 |
| wasmtime 51.0.1 | epoch or fuel (one run each) | `wait_forever` (imported shared memory) | not stopped | 124 |
| wasmtime-py 51.0.0 | epoch (same settings) | `spin` | `wasm trap: interrupt`, 0 ms | 0 |
| wasmtime-py 51.0.0 | fuel | `spin` | `wasm trap: all fuel consumed`, 190 ms | 0 |
| wasmtime-py 51.0.0 | epoch or fuel | `wait_1ms` (control) | `ret=2` | 0 |
| wasmtime-py 51.0.0 | none, epoch or fuel | `wait_forever` (defined) | not stopped (three runs) | 124 |
| V8 (Node v26.14.0) | `worker.terminate()` from the main thread, 500 ms after the worker starts the call | `wait_forever` (defined) | terminate resolves, code 1, latency 1–2 ms in two runs and 362 ms in a third run under load (interrupted each time); main thread kept ticking | 0 (three runs) |
| V8 | `worker.terminate()`, 500 ms | `wait_forever` (imported shared memory) | terminate resolves, code 1, latency 2 ms | 0 |
| V8 | `worker.terminate()`, 500 ms (control) | `spin` | terminate resolves, code 1, latency 2 ms | 0 |
| V8 | `worker.terminate()` | `wait_1ms` (control) | `ret=2`, no interruption needed | 0 |
| V8 main thread | `vm` `timeout` 1000 ms around the call | `wait_forever` (defined) | throws `Script execution timed out after 1000ms` after 1005 ms (3000 ms: after 3013 ms) | 0 |
| V8 main thread | `vm` `timeout` 1000 ms | `wait_forever` (imported shared memory) | same message, after 1004 ms | 0 |
| V8 main thread | `vm` `timeout` 1000 ms (control) | `spin` | same message, after 1005 ms | 0 |
| V8 main thread | `vm` `timeout` 1000 ms | `wait_1ms` (control) | `ret=2` | 0 |
| V8 main thread | no timeout (#99 rows) | `wait_forever` | not stopped (killed at 10 s in #99) | 124 |

Per host:
- **wasmtime (Rust and Python)**: neither epoch nor fuel (the two mechanisms tried) interrupts a blocked wait32. Both stop an ordinary loop. For defined memory neither stopped the wait in any mode (none, epoch, fuel; three runs each on Rust and on wasmtime-py). For imported memory, epoch and fuel were each run once on Rust. Nothing else was tried, so as far as measured the host can only kill the process. The in-engine refusals are: `wasm_threads(false)` (refused at compile), `shared_memory(false)` (refused at instantiation), and `resources_required()` for a defined memory.
- **V8**: a blocked wait32 can be stopped, but only in two places: a call that runs in a Worker which the host terminates, or a main-thread call wrapped in a `vm` timeout. A plain main-thread call has no bound.
- **Is refusing shared memory the only defence?** It is the primary defence on every host. On wasmtime it is the only in-engine defence among the mechanisms tried, because neither epoch nor fuel interrupts the wait. On V8 the bounded wait is a second line. An interrupt stops the wait but does not make a concurrent writer safe: F10's read-check-copy is not sound when another thread can grow or write the memory (the race itself was not tested). So a host that admits shared memory needs both the refusal rule and, on V8, the bounded call.

Caveats: the earlier F3 note saw `Worker.terminate()` not resolve on a 1 GiB fill loop. That is a different operation, not re-run here, so the V8 result above covers `memory.atomic.wait32` only. Not measured: a starved epoch ticker, `call_async` or dropped-future cancellation on wasmtime, a concurrent writer during an interrupted wait, Node versions other than v26.14.0, and latency under load beyond the rough values above.

### 3. wasmtime-py: SharedMemory import fails to link (finding)
Command: `uv run --no-project py_shared_import.py guests/shared.wasm` (scratch reproducer, PEP 723, `wasmtime==51.0.0`). Output:

```
wasmtime-py 51.0.0
import env memory MemoryType is_shared= True is_64= False
SharedMemory created: SharedMemory
FAIL Linker.define(SharedMemory) -> builtins.TypeError: incompatible types, LP_LP_wasmtime_sharedmemory instance instead of LP_wasmtime_sharedmemory instance
FAIL Instance(store, module, [SharedMemory]) -> builtins.TypeError: incompatible types, LP_LP_wasmtime_sharedmemory instance instead of LP_wasmtime_sharedmemory instance
```

- **Cause (source)**: `wasmtime/_sharedmemory.py:78` builds the extern as `ffi.wasmtime_extern_union(sharedmemory=ctypes.pointer(self.ptr()))`. `self.ptr()` is already a pointer, so `ctypes.pointer` makes a double pointer. `Memory._as_extern` (`_memory.py:162`) passes its object without wrapping.
- **Known upstream**: `bytecodealliance/wasmtime-py#318` (opened 2025-11-18). The maintainer called it "probably just a bug in the bindings" and asked for a PR. It was reopened and is open as of this check. The only workaround posted monkeypatches `_as_extern`, which the maintainer declined.
- **Newer release**: none. The PyPI JSON lists 51.0.0 as the latest release on 2026-12-06, so no release fixes it.
- **No defined-memory accessor**: `Module` exposes `imports` (`_module.py:115`) and `exports` (`:128`) only. `Memory` and `SharedMemory` have no accessor that says whether a module defines its memory. `resources_required` (the Rust API) appears only in the native library, not in the Python sources.
- **Context, not a re-decision**: ADR-0001 makes the Python host a native extension that embeds the Rust host core, and wasmtime-py is not used. The gate and the refusal therefore live on the Rust side, where `resources_required()` and `shared_memory(false)` apply. The binding bug matters only to a host that uses wasmtime-py directly.

### 4. Owner questions
One block, with options and a recommendation, under "Owner decisions (issue #217)" at the top of this note.

### Commands
```
# <probes-dir> = docs/research/2026-12-06-guest-abi-hostile-args-probes ; <scratch> = the session scratch directory
cd <scratch>/t197 && mkdir -p guests && cp <probes-dir>/*.wat guests/ && cp <probes-dir>/*.mjs <probes-dir>/*.py .
uv run --no-project wat2wasm.py guests/*.wat        # wat2wasm.py: PEP 723, wasmtime==51.0.0, writes each .wasm next to its .wat
node scan_run.mjs guests/m32.wasm guests/m64.wasm guests/shared.wasm guests/defined.wasm guests/defplain.wasm guests/m32big.wasm guests/m32small.wasm   # 7 guests + 18 malformed cases; output committed as scan_results.txt (#220)
timeout 20 node wait_v8.mjs worker guests/waitspin.wasm wait_forever 500    # also: main <wasm> <fn> <vm-timeout-ms>
timeout 20 <scratch>/t197/target/release/wait guests/waitspin.wasm epoch spin defined      # modes none|epoch|fuel; src defined|import
timeout 20 uv run --no-project wait_py.py guests/waitspin.wasm epoch wait_forever
uv run --no-project py_shared_import.py guests/shared.wasm
```
`wat2wasm.py` (committed): calls `wasmtime.wat2wasm(src.read_text())` per file, written with `.with_suffix(".wasm")`. `wait.rs` is `rs-host/src/bin/wait.rs`, built standalone with `cargo build --release --offline --bins` (the crate declares its own `[workspace]`) (`wasmtime = "=51.0.1"`, `shared_memory(true)`, `wasm_threads(true)`).

## Unverified
- **wasmtime-py SharedMemory import (allowed case)**: the Python allowed-shared rows (run, wait) cannot run, because the link fails (Follow-up 3). The bytecodealliance/wasmtime-py#318 workaround (a monkeypatch) was not tested.
- **Defined memory detection in wasmtime-py**: the binding has no defined-memory accessor (grep of the wheel, #197). No Python check or scan exists, and none is measured.
- **Interruption of a blocked `wait32` under load**: measured once per mechanism on a loaded machine (Follow-up 2); the two wasmtime mechanisms tried were epoch and fuel only. Not tested: a starved epoch ticker, `call_async` or dropped-future cancellation on wasmtime, a concurrent writer during an interrupted wait, Node versions other than v26.14.0, and whether `Worker.terminate()` stops a fill loop (the earlier F3 hang, not re-run).
- **Scanner coverage**: the malformed set has eighteen cases (Follow-up 1; ten added in #220: data-count oddities, active data segments and a tag section at a valid position). The data-count cases are passed to the engine uninspected by design; the engine refused them on V8 14.6 only. Not built: other engines' answers to those modules.
- **Shared-memory race**: a host thread writing or growing a shared memory while the host copies it. Not tested; option A gives the guest no way to start threads.
- **Cached raw pointer** (`unsafe` `data_ptr` kept across grow): not tested.
- **Silent V8 cached-naive path**: the detached view threw `TypeError` in every run; the case that returns a count with no bytes was not observed.
- **Memory dump after the wrong reads** (BUG-1 read rows): the byte at offset 0 was not dumped; the claim is the return value only.
- **Import max above the host's max** when the host's max is smaller (for example an import of 4..64 with a host of 4..16): not measured. The recommendation refuses it anyway.
- **wasmtime-py with own limits**: not implemented in the Python driver; only the naive build was run.
- **Other engines**: jco transpile (option C), the wasmtime C API, and any other engine were not covered.
- **Node versions**: only v26.14.0 checked; whether V8 keeps shared, i64 and defined memory enabled by default in later releases is unverified.

## Probe code and commands
The WAT guests are committed (`docs/research/2026-12-06-guest-abi-hostile-args-probes/`: `m32.wat`, `m64.wat`, `shared.wat`, `defined.wat`, `defplain.wat`, `m32big.wat`, `m32small.wat`). The drivers are committed in this directory (`rs-host/` for the Rust host; `py-host.py` for wasmtime-py; `node-host.mjs` for V8, with the #197 gate). Run them from a copy: `<scratch>/t99` for #99 and `<scratch>/t197` for #197. The built binaries are not committed, and neither is `Cargo.lock` (no neighbour probe commits one; `cargo build --release --offline --bins` resolves against the registry cache). Every command below runs from the copy:

Copy this directory to `<scratch>/t99` and `cd <scratch>/t99`.

- **Guest conversion** (once): `uv run --no-project wat2wasm.py guests/*.wat` (committed; it calls `wasmtime.wat2wasm` on each file; `wasm-tools` was not installed). Each WAT parses.
- **Rust host** (`<scratch>/t99/rs-host/`, `wasmtime = "=51.0.1"`, default features, `src/main.rs` 368 lines). Build: `CARGO_TARGET_DIR=<scratch>/t99/target cargo build --release -j2` in `<scratch>/t99/rs-host`. Usage: `<scratch>/t99/target/release/t99-host <wasm> <variant> <action> <threads off|on|shared> <memory64 on|off> <refuse on|off> <args>`. Variants: `naive`, `naive-sum`, `checked32`, `checked64`, `cached`, `own32`. Actions: `call-read <ptr> <cap>`, `call-write <ptr> <len>`, `call-grow-write <pages> <ptr> <len>`, `call-reenter <ptr> <len>`, `wait <forever|1ms>` (import), `defined-wait <forever|1ms>` (module-defined memory), `instantiate`, `validate` (imports, exports and `resources_required`).
- **wasmtime-py host** (`<scratch>/t99/py-host.py`, PEP 723, `wasmtime==51.0.0`, 183 lines): `uv run --no-project py-host.py <wasm> <variant> <action> <threads off|on|shared> <memory64 on|off> <refuse on|off> <args>`. Variants: `naive`, `naive-sum`, `checked32`, `checked64`, `cached`. Actions: `call-*`, `wait`, `defined-wait`, `instantiate`, `validate`.
- **V8 host** (`node-host.mjs` in this directory, 177 lines with the #197 gate; the #99 copy had 172; Node 26.14.0): `node node-host.mjs <wasm> <variant> <action> <i32|i32s|i32big|i64|shared|none> <args>`. Variants: `naive`, `naive-sum`, `checked32`, `checked64`, `cached`, `cached-naive`. Actions: `call-read <ptr> <cap>`, `call-write <ptr> <len>`, `call-grow-write <pages> <ptr> <len>`, `call-reenter <ptr> <len>`, `wait <forever|1ms>`, `instantiate`, `scan` (its own section report, no instantiation; the #197 gate is `check` in `scan_run.mjs`, called before compile). Memory types: `i32` (4..64), `i32s` (1..16), `i32big` (65536..65536), `i64`, `shared` (1..16), `none` (the module defines its own memory).
- **#197 drivers** (committed): `rs-host/src/bin/wait.rs` (`wait <wasm> <none|epoch|fuel> <export> <defined|import>`, wasmtime 51.0.1); `wait_v8.mjs` (`worker <wasm> <fn> <deadline_ms>` or `main <wasm> <fn> <vm_timeout_ms>`); `wait_py.py` (`<wasm> <none|epoch|fuel> <fn>`, wasmtime-py 51.0.0); `py_shared_import.py` (the SharedMemory reproducer); `scan_run.mjs` (the scanner; `--report` for the declarations). Checked from a fresh copy of this directory: the Rust crate builds with `cargo build --release --offline --bins`, and one control per driver ran (wasmtime epoch spin 10 ms; V8 worker terminate 362 ms under load; wasmtime-py epoch spin 126 ms).
- **Borrow probe**: a 9-line `src/bin/borrow.rs` in `<scratch>/t99/rs-host` (removed after the check).

## Sources
- Repository: `docs/research/guest-abi.md` F0 (versions), F10 (20 cases at lines 286–307, case r5 at line 292, the rule at lines 314–321, OPEN list at lines 324–328), F11 (lean features); `docs/decisions/ADR-0001-guest-abi.md`; `docs/knowledge/LESSONS.md`.
- wasmtime 51.0.1 source (crates.io tarball, in the cargo registry): `src/config.rs:318` (`shared_memory` default false), `:1034–1041` (`wasm_threads` default), `:1264` (`wasm_memory64`, default false), `:1988–1995` (`memory_reservation`, 4 GiB default on 64-bit), `:3480–3491` (`shared_memory`); `src/runtime/module.rs:983` (`resources_required`, `num_memories` from `num_defined_memories`); `src/runtime/memory.rs:357–369` (`read`), `:388–401` (`write`), `:509–511` (`data_ptr`); `src/runtime/types.rs:3528` (`MemoryType::is_64`), `:3536` (`MemoryType::is_shared`); `src/runtime/vm/memory/shared_memory.rs:57–61` (`shared memory support is disabled`).
- wasmtime-py 51.0.0 (PyPI wheel, `uv` cache): `wasmtime/_config.py:39–41, 381–390` (setter properties), `wasmtime/_memory.py:93–101, 116–126` (`read` slices, `write` `IndexError` before the zero-length check), `wasmtime/_sharedmemory.py:9–22`, `wasmtime/_types.py` (`is_64`, `is_shared` properties).
- Engine behaviour: all V8 and wasmtime results above were measured in the scratch probes; no claim about V8 internals is made beyond the messages observed.
