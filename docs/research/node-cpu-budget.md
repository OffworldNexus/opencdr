# Node CPU budget: build-time fuel metering vs worker deadline (VISION §7 Q3)
- Node: #17 - Author: researcher - Date: 2026-12-05

## TL;DR
- **The evidence supports B (build-time fuel) on determinism. B is not adopted yet; it is conditional on two things:** (i) the owner accepting +24–59% overhead on real decodes (no threshold exists; raising it is a `kind:human` decision), and (ii) bulk ops charged by length (not done).
- **Until (ii) is done, a hostile guest bypasses both guards on Node.** B: a 1000-unit budget on a 1 GiB `memory.fill` loop took 2.3 s; larger budgets extrapolate to proportionally longer runs (unverified). A: `worker.terminate()` did not return on that loop (below). A separate-process kill (child process + SIGKILL) was not evaluated, so "A cannot" below applies to worker threads only.
- **Determinism (B):** the same instrumented module gave identical consumed units and trap point on Node v26.14.0 (V8) and wasmtime-py 51.0.0 (F1, F2). The Rust host was not measured.
- **Overhead:** full 4096² JPEG decode +24% (V8) / +32% (wasmtime); 1/8-scale decode +51% (V8) / +59% (wasmtime); synthetic loop +1% (V8) / +18% (wasmtime).
- **A (worker thread + deadline):** the stop point is nondeterministic (73–593 outer iterations over five 200 ms runs), so worker-thread A cannot give identical `Rejected(fuel)`.
- **Bulk loop:** `worker.terminate()` did not return in 6 of 6 reproduction runs (3 at 16 MiB, 3 at 1 GiB) within a 60 s cap. An earlier run of the same script returned in 2 of 3 runs (50.6 and 89.6 ms). Cause unknown. Because B has the same gap, this hang is not evidence against A alone.
- Code size +31% (jpeg guest). No copyleft licence found in the components checked; the components not audited are listed in F8.

## Developer Experience Implications
- **What the developer says:** one number, a budget in **units**. A unit is one static guest WebAssembly instruction, charged once on entry to the instruction sequence that contains it. It is not an IR instruction (the IR is not metered here), not a second, and not a byte. Illustration only (the Policy surface is an architect decision): TOML `cpu_units = 300000000`, CLI `--cpu-units 300000000`.
- **Example rejection (exact format is illustrative; the numbers are measured):** `Rejected(fuel): consumed 300,000,009 units; limit cpu_units = 300000000; raise cpu_units`. The consumed count is the value at the trap (the limit plus the overshoot of the failing charge), not the total the decode would need. For reference, the same benign image needs 653,505,422 units at 1/8 scale and 7,895,119,862 at full size.
- **The budget must be a formula, measured per format.** The cost depends on coded input, not only on output dimensions (12× between the two scales above). Budgets must come from the resource model, measured against coded input size and output size together.
- **Safest default:** metering is on for every guest, and the instance starts with `gas = 0` (fail closed), so a host that forgets to set the budget traps on the first block. A host must also **refuse** a module that lacks the `gas` export, so an uninstrumented module never runs unbounded.
- **Same vocabulary everywhere:** the trap rule is "trap `unreachable` and `gas < 0`", measured on Node and wasmtime-py only. Mapping it to `Rejected(fuel)` in the Rust host is **unverified** (not measured).
- **Trap-remainder design:** the injector keeps the negative remainder in `gas`, so the exact consumed amount is recoverable. `wasm-instrument` 0.4.0 overwrites `gas` with a sentinel instead, which loses that number (F6).

## Technical Findings

### F0. What was built and how it was measured
- Runtimes: Node v26.14.0 (V8 14.6.202.34-node.58); wasmtime-py 51.0.0 (the sibling note `guest-abi.md` used wasmtime 51.0.1 for Rust). Machine: 8 cores, 32 GB RAM, Linux 6.12. Runs were strictly sequential; no other agent or build ran during timing.
- Guests (Rust 1.100.1 stable, `wasm32-unknown-unknown`, `opt-level=3`, `panic=abort`, imported or exported memory):
  - `synth` (no_std): `process(n)` runs `n` outer × 16,384 inner iterations of a load, an out-of-line call (`mix`), a store and an add, and calls host `tick` once per outer iteration. `spin()` is an infinite loop with a volatile store. `bulk(len)` does one `memory.fill` of `len` bytes at 2 MiB.
  - `synth-nb`: the same `process` built with `-bulk-memory,-nontrapping-fptoint` (needed for `wasm-instrument`, F6).
  - `loop`: `spin()` and `bulkloop(len)` (infinite loop whose body is one `memory.fill` of `len` bytes; the probe used `len` = 1 GiB − 2 MiB and 16 MiB).
  - `jpeg`: `jpeg-decoder 0.3.2` (`default-features = false`), input via host import `opencdr.read(ptr, cap)` through a 64 KiB `BufReader`; `process(target)` decodes at the largest DCT scale still ≥ target (512), or full size (target 0).
- Input: a benign 4096×4096 baseline JPEG (q=90, 4:2:0, 372,227 bytes), generated with Pillow (test-input generator only; not shipped). SHA-256 and all module hashes are in "How to rerun".
- Metering (B), built with our own injector (`walrus 0.29.0`): every instruction sequence (function body, `block`, `loop` body, `if`/`else` arm) starts with `gas -= n; if gas < 0 { unreachable }`, where `n` is the static count of that sequence's own **guest WebAssembly** instructions. `gas` is an exported mutable `i64` global initialised to 0.
  - Granularity: **per structured instruction sequence (≈ per basic block), charging static instruction count on entry; a loop body is re-charged on every iteration (back-edge), and a call is charged in the callee on entry.** A close approximation of per-basic-block metering; it over-charges the tail of a block left early by `br`.
  - Exposure: the host writes the budget to `gas` before each export call and reads it after. The guest has no other access. No import is added.
  - Code: 2,407 metered sequences and 45,090 charged static instructions in the jpeg guest.
- Timing protocol (process counts are per row; "call" = one export invocation):
  - Synthetic rows: 5 processes × 5 calls. jpeg 512: 5 processes × 5 instantiations. jpeg full: 5 processes × 3 instantiations.
  - Stop rows (F3, F4): spin 1e8 and option-A rows: 5 processes; spin 1e9, bulkloop and 1 GiB bulk rows: **3 processes** × 5 calls; determinism rows: 2 processes × 1 call; the bulk-loop reproduction: 3 invocations per variant; option-A bulkloop: 3 invocations (2 returned).
  - "Warm" is the median of calls 2..n in a process; a row value is the median of those per-process medians, with the min–max of the per-process medians in brackets. "Cold" is the first call per process.

### F1. Option B: overhead and code size
Warm medians, milliseconds, 5 processes per row. Consumed is the fuel units per call; every call in a row gave the same consumed value (25 calls per synthetic and jpeg-512 row, 15 per jpeg-full row).

| Workload | Runtime | Plain | Metered (walrus) | Overhead | Other metered / native | Consumed (units) |
|---|---|---|---|---|---|---|
| Synthetic, `process(8000)` | V8 | 184.19 [184.10–184.61] | 186.15 [185.86–186.55] | **+1.1%** | - | 4,063,336,013 |
| Synthetic, no-bulk build | V8 | 184.20 [184.02–184.29] | 184.92 [184.59–185.88] | +0.4% | wasm-instrument 185.33 [184.61–185.54] (+0.6%) | walrus 4,063,336,013; wasm-instrument 6,947,008,037 |
| jpeg 4096² → 512² (1/8 DCT scale) | V8 | 21.28 [20.95–21.35] | 32.11 [31.38–32.44] | **+50.9%** | - | 653,505,422 |
| jpeg full 4096² decode | V8 | 210.97 [208.90–214.92] | 261.97 [258.26–263.47] | **+24.2%** | - | 7,895,119,862 |
| Synthetic, `process(8000)` | wasmtime-py 51.0.0 | 304.99 [304.66–312.59] | 359.51 [352.86–367.24] | **+17.9%** | native fuel 560.23 [550.32–591.01] (+83.7%) | walrus 4,063,336,013 |
| Synthetic, no-bulk build | wasmtime-py | 301.55 [298.18–313.89] | 355.36 [349.45–360.19] | +17.8% | native fuel 556.58 (+84.6%); wasm-instrument 615.81 [613.37–618.78] (+104.2%) | walrus 4,063,336,013; wasm-instrument 6,947,008,037; native fuel 4,194,400,008 |
| jpeg 512 | wasmtime-py | 25.86 [25.63–26.54] | 41.22 [39.98–41.52] | **+59.4%** | native fuel 31.10 [30.67–32.43] (+20.3%) | walrus 653,505,422; native fuel 383,753,269 |
| jpeg full | wasmtime-py | 239.34 [237.54–245.37] | 315.41 [312.75–320.30] | **+31.8%** | - | 7,895,119,862 |

- **Cold start (first call per process) is worse on V8**, because the metered module tiers up later: synthetic 522.27 → 656.74 ms (+25.7%); jpeg 512 36.39 → 65.96 ms (+81%). On wasmtime (Cranelift, compiled at load) cold ≈ warm: jpeg 512 25.92 → 40.73 ms (+57%).
- **Granularity may explain the spread (hypothesis, not tested).** The synthetic hot loop is one long sequence, so charges are rare. The decoder has many small sequences per iteration, so charges are frequent. The measured ratios are consistent with this, but no experiment isolated it.
- **Code size** (release, stripped, bytes): jpeg 122,920 → 161,042 (+31.0%); synthetic 304 → 538 (+77%, 10 sequences); no-bulk 220 → 380 (+73%); loop 141 → 290 (+106%). `wasm-instrument` on the no-bulk build: 277 (+26%), but its call-per-block form charges different units (F6).
- **Results are identical across variants**: all synthetic variants (plain, metered by either tool, both hosts) returned checksum `1977975147` for `n=20`, and all jpeg variants returned the same decoded-pixel checksum on both hosts (`-2011284133` for 512, `-813163584` full).

### F2. Option B: determinism of `Rejected(fuel)`
Each row is a metered module at a fixed budget; the rule is "trap and `gas < 0`".

| Module / budget | Host | Processes × calls | Trap | `gas` after trap | Consumed (units) |
|---|---|---|---|---|---|
| Synthetic, `n=20`, budget 5,000,000 | V8 | 2 × 1 | `RuntimeError: unreachable` | -2 | 5,000,002 (both processes) |
| Synthetic, `n=20`, budget 5,000,000 | wasmtime-py | 2 × 1 | `Trap: wasm unreachable` | -2 | 5,000,002 (both processes) |
| jpeg 512, budget 300,000,000 | V8 | 2 × 1 | `RuntimeError: unreachable` | -9 | 300,000,009 (both processes) |
| jpeg 512, budget 300,000,000 | wasmtime-py | 2 × 1 | `Trap: wasm unreachable` | -9 | 300,000,009 (both processes) |
| jpeg 512, budget 300,000,000 | wasmtime-py native fuel (uninstrumented) | 2 × 1 | `all fuel consumed` | - | 300,000,000 (reported) |

- The trap point (the remainder at trap) is identical across hosts because the module, input and charge arithmetic are identical. The consumed value for B is the budget minus `gas` after trap, so it includes the failing charge (+2 and +9 overshoot).
- The native wasmtime fuel row is deterministic within wasmtime, but wasmtime's docs say its consumed value at a trap "may not accurately reflect the exact amount" (F5). It is a different accounting and is not comparable with B.
- **Sample size.** Determinism rests on 2 processes per host per budget, and the full-run consumed values in F1 agree across hosts for every row. That is a weak sample. It is acceptable here because the charge arithmetic is static, so the consumed count is a pure function of module and input; this is an argument, not a many-run test.

### F3. Option A: worker deadline and stop point
Node `worker_threads`, `worker.terminate()` after the deadline. The guest's `tick` import increments a `SharedArrayBuffer` counter (progress). Each row is one call per process unless stated.

| Guest / deadline | Invocations | Terminate latency (ms) | Exit code | Progress (outer iterations) | Main-thread max gap (ms) |
|---|---|---|---|---|---|
| `process(100000)`, 200 ms | 5 | 5.6, 8.2, 19.2, 35.9, 48.9 | 1 | **73, 329 (median), 335, 479, 593** | 5.7–34.0 |
| `spin()`, 100 ms | 5 | 6.8, 9.3, 9.4, 9.9, 26.4 | 1 | no ticks | 4.1–23.9 |
| `bulk(1 GiB-2 MiB)`, 5 ms deadline (first fill call ≈ 200 ms) | 5 | 22.8, 32.5, 35.8, 44.4, 75.0 | 0 | no ticks | 1.6–14.0 |
| `bulkloop` (repeated 1 GiB fills), 100 ms | 3; 2 returned | 50.6, 89.6 (the third did not return; killed at 30 min) | 0 | no ticks | 7.1–8.5 |

- **The stop point is nondeterministic**: 73 to 593 outer iterations over five identical 200 ms deadlines (8×). This is the evidence against worker-thread A.
- **Terminate latency for spin** was 5–26 ms (5 runs). **For a single 1 GiB fill** it was 23–75 ms. The spread and exit code 0 (fill) versus 1 (spin) are unexplained. The observation does not show that the in-flight op finished before termination (unverified). Exit code 0 with no ticks may mean the worker finished or never ran (unverified).
- **Bulk-loop non-return (the only evidence of a stop failure):** `timeout 60` around `a-deadline.mjs` with `bulkloop`, 3 invocations at 1 GiB and 3 at 16 MiB. **All 6 were killed at 60 s (exit 124)**; `worker.terminate()` did not resolve. The earlier run of the same script returned in 2 of 3 invocations, so the cause is **not root-caused** and the behaviour is intermittent. Whether the main thread stayed responsive during the hang was not recorded (UNVERIFIED).
- **Main thread**: a synchronous `spin()` on the main thread never returned and was killed by `timeout 5` (exit 124). A worker thread is therefore the only way to keep the host responsive under option A. The worker's `terminate()` is documented as stopping execution "at any point" ([Node worker_threads](https://nodejs.org/api/worker_threads.html), fetched 2026-12-05). It did so for spin, and not reliably for the bulk loop.
- **A separate process was not evaluated.** A child process killed with SIGKILL would be a stronger outer guard, but it was not measured. "A cannot" in this note applies to worker threads only.

### F4. Time-to-stop for option B (fuel exhausted)
Each row is a fresh instance per call. In every call the consumed value was the budget plus the overshoot of the failing charge (+3 for spin, +2 for bulkloop); no call completed. Process counts are 5 unless marked.

| Guest, budget | Runtime | Per-process warm medians (ms) | Units consumed |
|---|---|---|---|
| `spin`, 1e8 | V8 | 31.7, 32.0, 39.7, 55.8, 84.6 (median 39.7) | 100,000,003 (all calls) |
| `spin`, 1e8 | wasmtime-py | 13.0, 13.0, 13.0, 13.1, 13.0 | 100,000,003 |
| `spin`, 1e9 (3 processes) | V8 | 378.4, 444.3, 525.7 | 1,000,000,003 |
| `spin`, 1e9 (3 processes) | wasmtime-py | 128.0 (127.9–128.2) | 1,000,000,003 |
| `bulkloop`, budget 300 (3 processes) | V8 | 716.2, 734.5, 4136.8 (one slow process) | 302 |
| `bulkloop`, budget 300 (3 processes) | wasmtime-py | 1056.5, 1063.2, 1053.8 | 302 |
| `bulkloop`, budget 1000 (3 processes) | V8 | 2288.3, 2288.2, 2306.0 | 1,004 |
| `bulkloop`, budget 1000 (3 processes) | wasmtime-py | 2611.6, 2647.2, 2685.0 | 1,004 |
| `bulk` 1 GiB (one `memory.fill`), budget 1000 (3 processes) | V8 | 136.5, 150.8, 153.7 | **10 (completed, no trap)** |
| `bulk` 1 GiB (one `memory.fill`), budget 1000 (3 processes) | wasmtime-py | 114.3, 115.4, 114.6 | **10 (completed, no trap)** |

- **Fuel bounds units, not time.** On `spin`, B stops in tens of ms for 1e8 units. On the 1 GiB fill loop, 1000 units took about 2.3 s on V8 and 2.6 s on wasmtime.
- **Time per unit on fill loops is not constant.** It scales with the fill length, which the guest chooses and which is bounded only by the memory ceiling. The ≈2.3–2.6 ms/unit figure is for 1 GiB fills only. Extrapolating linearly to a 1e6-unit budget gives about 40 minutes (**unverified**, not measured at that budget or at other fill lengths).
- **A single bulk op is not charged by length**: a 1 GiB `memory.fill` cost 10 units and completed. Wall time is ≈30 ms on warm, already-committed memory (plain runs: V8 27–31 ms, wasmtime 29–33 ms) and ≈115–150 ms in a fresh instance. Attributing the fresh-instance extra time to page commit is an inference (unverified).
- Wasmtime native fuel on the same fill (uninstrumented module, budget 1000) reported the trap only after the fill had run: 113–473 ms per call, `consumed = 1000` (F5).

### F5. Native wasmtime fuel (reference only)
- `consume_fuel` on the uninstrumented module: +20% (jpeg 512) to +84% (synthetic) over plain on wasmtime (F1). Its consumed value is exact for the synthetic trap (5,000,000) and deterministic within wasmtime, but it is not comparable with B's units.
- wasmtime's docs (fetched 2026-12-05 from the unversioned `Config::consume_fuel` page, which shows the 53.0.0-dev header; **UNVERIFIED** for 51.0.0): "Fuel accounting is not precise when WebAssembly traps… may not accurately reflect the exact amount." They also describe `Config::operator_cost`, with per-byte, per-element and per-page costs for operators whose work depends on a runtime operand. **Not tested here.** This is the one route in wasmtime that could charge bulk ops by length. V8 has no equivalent (V8 has no metering).
- The same docs say epoch interruption and bulk data-transfer ops (`memory.copy`) check only once at the start of the operation.

### F6. Injector tooling (what was tried)
- `wasm-instrument` 0.4.0 (`mutable_global` backend): **fails to parse rustc 1.100 wasm32 output** (`UnknownOpcode(252)`, the 0xFC prefix of bulk-memory and saturating-conversion ops). It parses only a build with `-bulk-memory,-nontrapping-fptoint`, which is the no-bulk variant measured in F1. It depends on `parity-wasm` 0.45 (licence MIT/Apache-2.0 verified in `Cargo.toml`), which RUSTSEC-2022-0061 marks as deprecated by its author and unmaintained (INFO, issued 2022-10-23; advisory fetched 2026-12-05; recommends `wasm-tools`). On an `inject` failure, the fuel remainder is lost: the backend writes `-1` (`u64::MAX`) to the global and traps (`wasm-instrument-0.4.0/src/gas_metering/backend.rs`), so the exact consumed amount cannot be read.
- `walrus` 0.29.0 (licence MIT/Apache-2.0 verified in `Cargo.toml`): used for the injector. It supports bulk-memory and needed no special build. The inline charge (no call per block) is what the F1 numbers use. The injector source is a scratch file, not committed; its size is not a claim of this note.
- No Binaryen/`wasm-opt` pass was evaluated (**not checked**).

### F7. Option C (native wasmtime addon for Node)
Not measured, as requested. The wasmtime side is Apache-2.0 WITH LLVM-exception (F8). A native addon would add a Node-API build step and a second runtime on Node, against the principle of no compiler and no network at runtime for npm packages.

### F8. Licence audit (every tool and runtime considered)
Scope: the components named in the rows below, as checked. **Not audited:** the transitive dependencies of the wasmtime-py wheel beyond the sibling note's symbol scan; walrus's transitive dependencies (listed as UNAUDITED below); Pillow. **No copyleft licence was found in the components checked**; the copyleft and MPL rows below are the ones that were found in the sibling note's audit of the Rust host tree.

| Component | Version | SPDX (how verified) | Shipped? | Status |
|---|---|---|---|---|
| Node.js | v26.14.0 | MIT (Node's LICENSE, as cited in sibling note `guest-abi.md` F8; not re-read here) | runtime (not shipped by us) | Available |
| V8 (inside Node) | 14.6.202.34-node.58 | BSD-style (cited from sibling note F8, not re-read here) | runtime | Available |
| wasmtime (Python wheel) | 51.0.0 | Apache-2.0 WITH LLVM-exception (wheel METADATA, sibling note F8) | Python host binding | Available. **UNVERIFIED**: the wheel's bundled `libwasmtime` dependencies; sibling note found `iJIT_*` strings in the bundled `.so`, so whether `ittapi` C code is linked is unknown |
| wasmtime (Rust crate, `default-features = false`) | 51.0.1 | Apache-2.0 WITH LLVM-exception (sibling note F8) | Rust host (not built here) | Available. `ittapi` and `option-ext` excluded with `default-features = false` (sibling note F8, lean tree) |
| `ittapi` (only via wasmtime default feature `profiling`) | 0.4.0 | `GPL-2.0-only OR BSD-3-Clause` (sibling note F8, crate `Cargo.toml`) | would be in a default-feature Rust host | **Unavailable** under the owner's copyleft rule unless the election rule is confirmed (elect BSD-3-Clause). Owner to confirm (the election rule is in `guest-abi.md` F8). Excluded from the lean tree |
| `option-ext` (via wasmtime default feature `cache` → `directories`) | 0.2.0 | MPL-2.0 (sibling note F8, `cargo metadata`) | would be in a default-feature Rust host | **Flag: MPL-2.0, unmodified only.** Excluded with `default-features = false` |
| `r-efi` (non-Linux targets only) | 6.0.0 | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` (sibling note F8) | not in the Linux tree | Elect MIT under the owner's election rule (to confirm). The LGPL option is **unavailable** |
| walrus | 0.29.0 | MIT/Apache-2.0 (`Cargo.toml`) | build-time injector only; no `.wasm` shipped by this probe contains it | Available |
| walrus-macro | 0.26.1 | MIT/Apache-2.0 (`Cargo.toml`) | build-time | Available |
| walrus transitive deps (from the injector's `Cargo.lock`): anyhow 1.0.105, gimli 0.34.0, id-arena 2.3.0, log 0.4.35, rustc-demangle 0.1.28 | as listed | **UNAUDITED**: licences not checked here | build-time | **UNVERIFIED**. `rayon` is not in the lock (optional walrus feature, not enabled) |
| wasm-encoder 0.245.1, wasmparser 0.245.1 (build-time deps of walrus 0.29.0) | 0.245.1 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` (`Cargo.toml`) | build-time | Available |
| wasm-instrument | 0.4.0 | MIT OR Apache-2.0 (`Cargo.toml`) | measured baseline, build-time | Available, but a deprecated transitive dependency (F6) |
| parity-wasm | 0.45.0 | MIT/Apache-2.0 (`Cargo.toml`) | build-time | RUSTSEC-2022-0061 (deprecated, unmaintained) |
| jpeg-decoder | 0.3.2 | MIT OR Apache-2.0 (`cargo info`) | inside the jpeg guest `.wasm` | Available |
| Rust std / core / compiler_builtins | rustc 1.100.1 | as recorded in sibling note F8 (MIT OR Apache-2.0 for the toolchain; `compiler_builtins` expression as in the sibling note) | inside the jpeg guest `.wasm` (std guest only) | Available |
| `deny.toml` (repo gate) | - | Allow list includes `Apache-2.0 WITH LLVM-exception`, MIT, BSD-2/3, ISC, Zlib, Unicode-3.0 and **MPL-2.0 unconditionally**. It does not enforce "MPL-2.0 unmodified only". `make deny` was **not run** for this probe (UNVERIFIED that these components pass it) | - | Policy gap noted for the owner |
| Pillow | version resolved by uv at run time (not recorded) | not checked | test-input generator only, not shipped | **UNVERIFIED** |

## Comparison Table

| Option | Licence | Mechanism | Deterministic `Rejected(fuel)` | Overhead (measured) | Stop bound (measured) | Not bounded (what the guard does not cover) | unsafe | Streams? | WASM target support | Security / CVE history | Maintenance / risk |
|---|---|---|---|---|---|---|---|---|---|---|---|
| **A: worker thread + deadline + terminate** (Node only) | Node MIT (sibling note) | wall clock; guest unchanged | **No** (worker thread): stop point 73–593 outer iterations over five runs | 0% in guest; worker start cost not measured | spin 5–26 ms; 1 GiB fill 23–75 ms; `bulkloop` 6 of 6 did not return in 60 s | Bulk loops (intermittent terminate); CPU time of any op not stopped mid-op (unverified); not covered: any host-side work between terminate calls | n/a (Node runtime) | n/a | Any module on Node | not searched | Node-only; a second host gets a different policy |
| **A′: separate process + SIGKILL** (Node) | n/a | OS kill of a child process | not evaluated | not evaluated | not evaluated | not evaluated | n/a | n/a | n/a | n/a | Unmeasured candidate outer guard |
| **B: build-time fuel (walrus, scratch injector)** (every host) | walrus MIT/Apache-2.0 (build tool only) | per instruction sequence, static guest instruction count, inline `gas` global | **Yes** on Node and wasmtime-py: identical consumed units and trap point (2 processes each); Rust not measured | +1% to +59% warm (V8 +1 to +51%, wasmtime +18 to +59%); code +31% (jpeg) | spin 1e8 units ≈ 13 ms (wasmtime) to ≈40 ms (V8); the 1 GiB fill loop ≈2.3 ms per unit | Bulk ops by length (a 1 GiB fill = 10 units); host imports; `memory.grow` commit; `memory.init`, `table.*` (see F9) | not counted (injector and walrus) | n/a (static rewrite) | Any module walrus parses (tested: rustc 1.100 wasm32, bulk-memory on) | not searched | Needs bulk-op weighting and its own tests before use |
| B′: `wasm-instrument` 0.4.0 (mutable global) | MIT OR Apache-2.0 | call per block into an injected function; sentinel on exhaustion | Trap identical, but the remainder is lost (no exact trap point) | +0.6% V8, +104% wasmtime (no-bulk build) | same as B | as B | not counted | n/a | Parses only no-bulk output (0xFC fails) | RUSTSEC-2022-0061 (deprecation, not a CVE) | Deprecated `parity-wasm` dependency |
| C: native wasmtime addon for Node | Apache-2.0 WITH LLVM-exception (wasmtime) | host runtime | not measured | not measured | not measured | not measured | n/a | n/a | not measured | not searched | New native build on Node, against the no-compiler rule |
| Reference: wasmtime native fuel (uninstrumented) | Apache-2.0 WITH LLVM-exception | runtime per-operator accounting | deterministic within wasmtime; not comparable with B units; V8 has none | +20% (jpeg 512), +84% (synthetic) | exact at budget (synthetic) | 1 GiB fill ran to completion before the trap (F4); `operator_cost` not tested | n/a | n/a | wasmtime only | not searched | Available on wasmtime only |

## Concrete Recommendations for OpenCDR
1. **Do not answer VISION §7 Q3 with "B" yet.** The evidence supports B on determinism. Adoption is conditional on (i) the owner accepting +24–59% overhead on real decodes (no threshold exists; raising it is a `kind:human` decision, with the numbers in F1), and (ii) bulk ops charged by length (not done). Until (ii), a hostile guest bypasses both guards on Node: B's budget does not bound time on a fill loop (F4), and A's terminate did not return on the same loop (F3). A separate-process kill (A′) was not evaluated, so "A cannot" applies to worker threads only.
2. **Charge bulk ops by length before B's budgets are trusted for memory ops.** Options, none measured: (a) in the injector, add `gas -= len` for `memory.fill` and `memory.copy`, where `len` is the third operand on the operand stack; the injector must spill it to a local first, a `local.tee`-style rewrite; (b) forbid bulk ops in guests and lower them to loops, charged per sequence. Option (b) matches the zero-capability guest rule. Other unbounded sources in F9 need the same decision.
3. **Measure and publish the overhead per format, and make the trade explicit.** Real decodes cost +24% to +59% in this probe. Options to reduce it, **none measured**: charge only at loop headers and function entries (fewer charges, weaker accounting), or bigger blocks. The resource-budget page must state the unit count per format, not a time.
4. **Keep a Node wall-clock guard only as a second line, on worker threads.** Its stop point is not deterministic, and its terminate did not return on bulk loops (F3). It must never produce a `Rejected(fuel)` record. A separate-process kill (A′) is the candidate outer guard and is unmeasured.
5. **Do not use `wasm-instrument` 0.4.0.** It cannot parse current rustc wasm32 output, it depends on a deprecated crate, and its sentinel loses the trap point. The walrus injector is the measured candidate. Any committed tool needs its own story-bound tests. The host must **refuse** a module that lacks the `gas` export, so an uninstrumented module never runs unbounded.
6. **Keep the trap rule shared**: `unreachable` with `gas < 0` is `Rejected(fuel)`, with `consumed = budget - gas`. Put the exact remainder in the rejection's fuel field, never input bytes. Measured on Node and wasmtime-py only; the Rust host is unverified.

## F9. What fuel does not bound
Fuel charges guest instructions as they enter each instruction sequence. It bounds the number of instructions executed, not the time they take. Not bounded by fuel:
- **Host imports.** `opencdr.read` copies bytes into guest memory and `tick` is a host call; each call costs one unit no matter how long the host takes. (Not measured.)
- **`memory.grow`.** One unit per instruction, but the OS page commit and zeroing scale with the pages granted, up to the host memory ceiling. (Not measured.)
- **`memory.fill` and `memory.copy` by length.** Measured: a 1 GiB fill costs 10 units and completes (F4); a fill loop costs ≈2.3 ms per unit at 1 GiB (F4).
- **`memory.init`, `table.fill`, `table.copy`, `table.init`.** Same mechanism as the bulk ops (cost per call, not per element). (Not measured.)
- **Host-side compile and instantiate** happen outside the guest and are not counted. (Not measured.)
Option A has the same gaps (wall clock covers them, but terminate did not return reliably on bulk loops; F3).

## Unverified / Open Questions
- **Hang root cause**: why `worker.terminate()` returned in 2 of 3 earlier runs (51–90 ms) and in 0 of 6 reproduction runs (60 s cap) for a loop of `memory.fill`. Not traced. Whether the main thread stayed responsive during the hang was not recorded.
- **Exit code 0 vs 1** on terminate (spin 1, bulk op 0): observed only, not explained.
- **Time per unit on fill loops** (≈2.3–2.6 ms per unit at 1 GiB): one budget per runtime (300 and 1000); the 1e6-unit extrapolation (about 40 minutes) and other fill lengths are not measured.
- **wasmtime `operator_cost`** (per-byte costs for bulk ops) and the `consume_fuel` precision statement (docs at the 53.0.0-dev header): not configured or tested for 51.0.0.
- **Overhead reduction options** (coarser charges, bigger blocks): not measured.
- **Granularity explanation of the overhead spread** (F1): a hypothesis, not isolated by an experiment.
- **Units vs time**: units are static guest instruction counts, not cycles. Observed time per unit: ≈0.13 ns on wasmtime spin, ≈0.45 ns on V8 spin, ≈2.3 ms on the 1 GiB fill loop. A budget is a bound, not a time.
- **Determinism sample**: 2 processes per host per budget; the argument for static charges is not a many-run test.
- **Licences**: walrus transitive deps (anyhow, gimli, id-arena, log, rustc-demangle); wasmtime-py wheel's bundled deps; Pillow; `make deny` not run for the probe components; whether the owner confirms the election rule (ittapi → BSD-3-Clause, r-efi → MIT) and accepts `MPL-2.0` in `deny.toml` as unconditional.
- Not measured: SIMD, threads, memory64, NaN determinism for the instrumented module, the Rust host (Python only), other Node versions, png (only jpeg-decoder), option C, option A′ (separate process), wasm-opt/Binaryen.
- Cold-start tier-up on V8 was measured for the first call only.

## How to rerun (not reproducible from the repo)
**Probe code is outside the repo by design and is not committed.** The repo does not contain it, and nothing in this note can be rerun from the repository alone. The probe lives in a session scratch directory that may be cleared: `/tmp/claude-1000/-home-remy-offworld-nexus-opencdr/8db36c79-fc2c-47ba-b611-2dcaea36840a/scratchpad/cpu`. Anyone rerunning must recover those files first.

Version pins (exact where stated):
- rustc / cargo 1.100.1 stable, target `wasm32-unknown-unknown`.
- Injector `Cargo.toml`: `walrus = "=0.29.0"`, `wasm-instrument = "=0.4.0"`, `parity-wasm = "=0.45.0"`; `Cargo.lock` sha256 `3f21af67611bb533ac0ed0df16d31a3165f5b7663b2d71fb64e4e5410c7f5116`.
- Jpeg guest: `jpeg-decoder = "=0.3.2"` with `default-features = false`.
- Node v26.14.0 (V8 14.6.202.34-node.58); uv 0.13.13; Python `wasmtime==51.0.0` (PEP 723 in `wt/bench_wt.py`).
- Pillow: unpinned in `input/make_input.py`; the version uv resolved was not recorded (**UNVERIFIED** that a rerun gets the same input bytes).

SHA-256 of the inputs and modules used for the reported numbers:
- `input/bench-4096.jpg` (372,227 bytes): `48f5305592345f7f0ef33ed5fe3588964a9b3c41e0aa9bf33275cdb43993de60`
- `wasm/jpeg-plain.wasm`: `1b811226eb12d28a4ae3e11067b6a566720f6ccf88f164b8ffb925a5b3859e0f`
- `wasm/jpeg-gas.wasm`: `10bf9d43d85c8fb649bf1786eb686e42cc8468dc634cc5436ab8a2cd4699dcec`
- `wasm/synth-plain.wasm`: `88d765f15a80f313e5dacbd0b25cfd97ae29bd17a1fcfda6f16a7c208415e397`
- `wasm/synth-gas.wasm`: `250c78ed32b84926e70bab144dacdaaa472c0446ada1ce5cfbe3a14ff59ec75d`
- `wasm/loop-plain.wasm`: `4885e54c8f1c9d65105f52f2f6c5ed64582779055c690502e2bc68d165cd9d79`
- `wasm/loop-gas.wasm`: `889ae1265282cb25cf183d2887bef45655ba7d0b1dfb0c5c4338d48175310bfd`
- `wasm/synth-nb-plain.wasm`: `2abb0617b2c2f34e4f86989b8b3adfd167efc15a2333d1d728186823b536f5bf`
- `wasm/synth-nb-gas.wasm`: `ec01139ff7b42bacd298db046dfaba5a779ffeeba6d51c136ed8fbd87f186569`
- `wasm/synth-nb-wi.wasm`: `dd7fdc0199931e0695274d9c00f68944dac5a0082353a5b3c4c4424fb57a03cf`
- Injector binary `gas-walrus`: `92be9f616762631d22ace73da1ff67378d1e8e82b586ab7868dfa45a94a024ba`

Commands (run from the scratch directory; each builds with its own `Cargo.toml` target from `.cargo/config.toml`):

```text
cd guest-synth      && cargo build --release
cd guest-synth-nb   && cargo build --release      # -bulk-memory variant
cd guest-jpeg       && cargo build --release
cd guest-loop       && cargo build --release
cd injector         && cargo build --release      # bins: gas-walrus, gas-wasm-instrument

# copy the release .wasm files to wasm/ and name them <x>-plain.wasm
injector/target/release/gas-walrus wasm/<x>-plain.wasm wasm/<x>-gas.wasm
injector/target/release/gas-wasm-instrument wasm/synth-nb-plain.wasm wasm/synth-nb-wi.wasm

uv run --no-project input/make_input.py input/bench-4096.jpg

bash run-bench.sh            # F1 rows: 9 Node + 13 wasmtime rows -> results/
uv run --no-project summarize.py results
bash run-stop.sh             # F3, F4, F2 rows -> results-stop/ (the three wasmtime spin rows in it were wrong; see run-stop-fix.sh)
bash run-stop-fix.sh         # reruns the three wasmtime spin rows (harness fix: spin takes no argument)
bash repro-hang.sh           # F3 bulk-loop reproduction, 60 s cap per invocation (exit 124 = did not return)
uv run --no-project summarize_stop.py results-stop
```

Single invocations: `node node/bench.mjs synth|jpeg|bulk|call|spin ...`; `uv run --no-project wt/bench_wt.py ...` (key=value arguments; see each file's header); `node node/a-deadline.mjs wasm=... fn=... arg=... deadline=...`; `timeout 5 node node/spin-main.mjs loop-plain.wasm`.

## Sources
- `docs/VISION.md` §7 Q3 (line 71): "CPU budget on Node (V8 has no fuel). (A)… (B)… (C)… Recommendation: B if a research probe shows acceptable overhead (deterministic, identical `Rejected(fuel)` on all hosts), otherwise A." `ARCHITECTURE.md` §8 (Node CPU budget open).
- `docs/research/guest-abi.md` (sibling; wasmtime 51.0.1 / wasmtime-py 51.0.0 / Node v26.14.0 versions; licence audit F8 incl. the ittapi, option-ext and r-efi rows and the election rule; the core-WASM guest design).
- `docs/research/image-codecs.md` (sibling; jpeg-decoder 0.3.2 `scale()` at 1/8, 1.23 MiB; 4096² probe).
- `deny.toml` in the worktree (`make deny` allow list).
- RUSTSEC-2022-0061 (parity-wasm deprecated): https://rustsec.org/advisories/RUSTSEC-2022-0061.html (fetched 2026-12-05).
- wasmtime `Config::consume_fuel` and `operator_cost` documentation: https://docs.wasmtime.dev/api/wasmtime/struct.Config.html (fetched 2026-12-05; header 53.0.0-dev).
- Node.js `worker_threads` documentation, `worker.terminate()`: https://nodejs.org/api/worker_threads.html (fetched 2026-12-05).
- Crate metadata: `cargo info walrus`, `cargo info wasm-instrument`, `cargo info jpeg-decoder` (2026-12-05); `Cargo.toml` of `parity-wasm-0.45.0`, `walrus-0.29.0`, `walrus-macro-0.26.1`, `wasm-encoder-0.245.1`, `wasmparser-0.245.1` in the local cargo registry; the injector's `Cargo.lock` for the transitive list.
- Walrus source (`walrus-0.29.0/src/ir/mod.rs`, `function_builder.rs`) for the `Block`/`Loop`/`IfElse` representation used by the injector.
- `wasm-instrument-0.4.0/src/gas_metering/backend.rs` (the mutable-global sentinel behaviour cited in F6).
- All measurements: `results/*.jsonl`, `results-stop/*.jsonl` and the `summarize*.py` output in the scratch directory (F1–F4).
