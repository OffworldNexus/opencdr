# CPU and memory bounds on native wasmtime (Rust host); Node background (VISION §7 Q3)
- Issues: #17 (original Node question), #69 (gap closure; Node runs guests on native wasmtime by owner decision) - Author: researcher - Date: 2026-12-05

## TL;DR
- **Owner decision (recorded here, not made by this note):** Node runs guests on native wasmtime =51.0.1 through a Node native addon (option C). Build-time fuel (B) and worker-thread deadlines (A) are rejected; their measurements are kept under "Background: rejected Node options".
- **Question:** what bounds CPU and memory on native wasmtime, in units and in seconds, and what each bound can and cannot stop. The measured host is the Rust host (`wasmtime =51.0.1`, lean features `runtime, cranelift, std, anyhow, wat`) unless a bullet says otherwise.
- **Timing caveat:** the machine was not quiet (other users' builds and a database; 1-minute load 4–35; CPU pressure up to 1.5% at batch starts and 16% at the end of the last batch). Ratios are the claim; absolute ns and ms are this machine's (N0).
- **Fuel is deterministic** for a fixed module, input, wasmtime version, x86_64 and host-import behaviour (N1). The jpeg 1/8-scale decode consumed 383,753,269 units in 5 of 5 processes; the Python binding (wasmtime-py 51.0.0) gave the same count. Only the same exact wasmtime version on both hosts is a valid comparison.
- **The trap threshold is not an exact count** (N1b). On a 1 MiB fill (unlimited total C = 1,048,581): budgets C−2, C−1 and C trap after the whole fill has run (last byte written); C+1 succeeds. On `arith(1000)` (unlimited total 15,006): budgets ≤15,001 trap, budgets ≥15,002 complete, so the last few units are charged without a check.
- **Bulk bytes are charged after the op** (N2): a 1 GiB `memory.fill` under a 1000-unit budget runs to completion (117 ms in its batch) before `OutOfFuel`. One operation can overrun its budget by its whole length.
- **Ns per unit, warm, by op kind (N3):** from 0.003 (grow without touch) to 838 (host-import copy). Fill 0.10–0.37 (0.37 at 1 MiB, cause unexplained); arithmetic 0.08–0.14; `memory.copy` 0.06–0.07; grow-then-touch about 260; `table.fill` about 0.7; `table.copy` about 16.
- **At the note's illustrative budget of 3·10^8 units, the measured ratios allow about 4.8 s of `table.copy` and about 250 s of host-import copies, against 0.02–0.11 s for fill and copy** (ratio-derived, non-quiet machine; N3b).
- **Epoch interruption is inside wasmtime and is not a hard time bound** (N5). Its latency is at least the duration of the longest uninterruptible operation (one 1 GiB fill: 114 ms), and the worst case was not established (a 256 MiB copy loop trapped at 111 ms, about six copies). It depends on a live ticker thread, and it is not deterministic.
- **So a time bound across op kinds needs a mechanism beyond fuel** (N5, N7, N8). A compromised decoder can reach table and host-import costs that fuel prices at 200–10,000× too little, so `Rejected(time)` is required by the security argument. Which mechanism (epoch, per-operation caps, a host-side byte debit or per-call cap) is an owner/architect decision (Decision 1).
- **Overhead on jpeg (N5):** 1/8 scale: fuel +17%, epoch +17%, fuel+epoch +31%. Full size: fuel +14%, epoch +27%, fuel+epoch +33%. A fixed-order run differed by up to 28 points from the rotated run, so read each as a range of about ±10 points.
- **Memory cap (`StoreLimits`)** bounds the size of each memory, so one fill, copy or touch cannot exceed it; a `memory.grow` past it returns −1 in about 10 µs (N7).
- **Licence:** the lean wasmtime tree on Linux x86_64 passes `cargo deny check licenses`. Other shipped triples and the npm addon build are not checked (N9).

## Developer Experience Implications
- **What the developer says:** one number, a budget in **units**. A unit is one per wasm operator (wasmtime's default cost table; `nop`, `drop` and some control-flow operators cost nothing: source comment in `wasmtime-environ-51.0.1/src/tunables.rs`, not measured here), one per byte moved by `memory.fill` or `memory.copy` (measured), one per element of `table.fill` or `table.copy` (measured), and one per page of `memory.grow` (measured). `memory.init` and `table.init` are charged per byte or element by `wasmtime-internal-cranelift-51.0.1/src/func_environ.rs`; **UNVERIFIED** here (not measured). A unit is not a byte of input and it is not a second.
- **Budgets are a formula per format** from the format's resource model (skill `resource-budgets`), measured against coded input and output size, not a magic number. The example `cpu_units = 300000000` below is illustrative only.
- **Work, not time.** Measured cost per unit ranges from 0.003 to 838 ns (N3). A budget bounds work; the time it allows is the budget times the cost of the operation mix the guest chooses (N3b).
- **Proposed rejection texts (shape only; wording and fields are an owner/architect decision):**
  - `Rejected(fuel): cpu budget used up; limit cpu_units = 300000000; raise cpu_units (or cap the per-operation size)`. The trap reports the budget as consumed, so `consumed` in the record is the budget and not a measured overshoot, and units are not seconds (N1b, N2).
  - `Rejected(time): wall-clock limit reached; limit time_ms = <n>; raise time_ms (or lower the per-operation size)`. This is wall time: it is not reproducible and must never back a record that claims a reproducible number (N5).
  - A host-side refusal of growth is a separate rejection (proposed name `Rejected(memory)`); the guest sees −1 from `memory.grow` (N7).
- **Safest default (proposal, owner/architect decide):** fuel on for every guest, memory and table caps set, a time mechanism on (Decision 1), and a per-operation size cap considered (Decision 2).
- **Same vocabulary everywhere:** the trap kinds are wasmtime's own, so two hosts agree only when both run the same exact wasmtime version. The Rust host is pinned to 51.0.1 and the Python binding to 51.0.0; they gave the same fuel count for the jpeg guest (N1), which is not a same-version comparison. The Node addon has not been measured, so its traps are expected to match, not shown to match.

## Technical Findings (native wasmtime, Rust host)

### N0. Protocol, machine, probes and timing caveat
- Runtime: wasmtime `=51.0.1` (lean features `runtime, cranelift, std, anyhow, wat`) on rustc/cargo 1.100.1 stable; guests and WAT test modules for `wasm32-unknown-unknown`. Probe binary `ops` (modes `op`, `loop`, `jpeg`) and the earlier `host_rs` binary (`jpeg`, `synth`, `fill`), in a scratch crate `host-rs`; not committed. Scratch root: `/tmp/claude-1000/-home-remy-offworld-nexus-opencdr/8db36c79-fc2c-47ba-b611-2dcaea36840a/scratchpad/cpu/v2`.
- Machine: 8 cores, 32 GB RAM, Linux 6.12, x86_64. **The machine was not quiet for the session**: other users' builds and a database ran alongside. The 1-minute load average was between 4 and 35; CPU pressure (PSI `some avg10`) was 0.1–1.5% at the start of each timed batch (gate: `< 3.0` and no process above 20% CPU) and 16% at the end of the last R batch. Timing rows are therefore noisy. Each row gives the median with the min–max over processes; the ratios are the claim.
- Protocol: `op` rows run one fresh instance per process with `reps` calls (call 0 cold: pages not yet committed; calls ≥1 warm). `loop` rows are one call per process. `jpeg` rows use a fresh instance per call (5 processes × 5 calls at 1/8 scale; 5 × 3 at full size; configuration order rotated over 10 rounds for N5).
- Consumed units are the budget minus the remaining fuel after the call. For a call that succeeds they include the call's own framing (about five units for the probe exports).
- Probe IDs used below: **R1** unlimited-budget op timing sweep; **R1b** grow then touch; **R2** overshoot at budget 1000; **R3** time to `OutOfFuel` per budget; **R4** and **R4b** epoch latency (R4b is the rerun with the fixed prep and tick ordering); **R5r** jpeg overhead with rotated order; **R6** both fuel and epoch enabled; **R7** jpeg determinism; **R-fuelx** `operator_cost` run (4 units per byte for fill and copy, 255 per page for grow); **boundary** = N1b; **copy_host** = the host-import export of the probe (N8).

### N1. Determinism of native fuel: scope and evidence (R7)
- **Scope of the claim.** The consumed count is a function of the module, the input bytes, the wasmtime version, the architecture (x86_64 measured only) and the host-import behaviour. Host-import behaviour is part of the input: the jpeg guest reads through `opencdr.read` in 64 KiB chunks, and a host that chunks differently changes the call sequence and hence the count. Two hosts can share a count only when both pin the exact same wasmtime version. The Rust host pins 51.0.1; the Python binding pins 51.0.0.
- Jpeg guest (`jpeg-decoder 0.3.2`, 1/8 scale, `process(512)`), budget 2^61: consumed **383,753,269** in 5 of 5 processes (Rust). wasmtime-py 51.0.0 gave the same count (note F1). This agreement was observed across two versions and is not a same-version test.
- Budget 3·10^8: `OutOfFuel` in 5 of 5 processes; consumed reported **300,000,000** (the budget; the trap point is not recoverable from the trap).
- Full decode, budget 2^61: consumed **6,035,745,557**. This is native fuel, not the walrus units of background F1 (7,895,119,862); the two are not comparable.

### N1b. Boundary test: budget = consumed − 1, = consumed, = consumed + 1 (deterministic, no timing)
- One module, one input each; the unlimited run gives the reference total C; then budgets C−2, C−1, C, C+1 (fill, 3 processes each for C−1, C, C+1; one process for C−2) and an `arith(1000)` sweep (one process per budget; 15,002 repeated 3 times).
- Fill of 1 MiB (`memory.fill`, dst 0, len 1,048,576), reference C = **1,048,581**:

| Budget | Result | Consumed reported | Last byte (171 = op ran) |
|---|---|---|---|
| C−2 = 1,048,579 | `OutOfFuel` | 1,048,579 | 171 |
| C−1 = 1,048,580 | `OutOfFuel` (3 of 3) | 1,048,580 | 171 |
| C = 1,048,581 | `OutOfFuel` (3 of 3) | 1,048,581 | 171 |
| C+1 = 1,048,582 | succeeds (3 of 3), returns 0 | 1,048,581 | 171 |

- `arith(1000)` (a dependent multiply-xor loop, no bulk op), reference C = **15,006**:

| Budget | Result | Consumed reported |
|---|---|---|
| ≤ 15,000 (tested 1, 1000, 14,000, 15,000) | `OutOfFuel` | the budget |
| 15,001 | `OutOfFuel` | 15,001 |
| 15,002 (3 of 3) | succeeds, same return value | 15,002 |
| 15,003, 15,004, 15,005 | succeeds | the budget |
| 15,006, 15,007 | succeeds | 15,006 |

- **Where the trap fires.** For the fill the trap comes after the whole operation (the bytes are written); the charge is taken after success (N2). For `arith` there is no trap at budgets 15,002–15,005, although the unlimited run charges 15,006: the last four units were charged without a check before the function returned.
- **Reading.** Wasmtime does not check every charge (the docs say accounting is imprecise at traps). The threshold is therefore the budget compared with a checked prefix, not an exact equality, and the unchecked tail differs by operation kind (here 4 units for `arith`, 0 for the fill). The exact checking rule is **not established** (Open Questions). What is established for these two modules: the outcome is the same across processes, and the reported `consumed` on a trap equals the budget.

### N2. Bulk ops are charged per byte after success; overshoot is one whole operation (R1, R2)
- Consumed units (native fuel, one call, `len` in bytes or elements): `memory.fill(len)` = len + 5; `memory.copy(len)` = len + 5; `table.fill(n)` = n + 5; `table.copy(n)` = n + 5; `memory.grow(p)` = p + 3 (one unit per page, measured for p = 1, 16, 256, 4096); arithmetic loop 15 units per iteration (1.5·10^9 units for 10^8 iterations). The "+5" and "+3" are the probe exports' own framing per call.
- The charge is after success. `wasmtime-internal-cranelift-51.0.1/src/func_environ.rs` (`pre_translate_bulk_op` / `post_translate_bulk_op`) defers the per-unit charge until the operation has succeeded, "to prevent turning OOB traps or grow failures into out-of-fuel traps". Constant operations of at most 128 units are charged before the operation (source; not measured).
- Overshoot measured with budget 1000 (R2; 5 processes × 3 calls for the copies and fills; 5 × 1 for grow and grow-then-touch):

| Op (budget 1000) | Ran to completion? | Time (cold / warm median, ms, min–max) |
|---|---|---|
| `memory.fill` 1 GiB | yes (last byte 171, written) | 117.3 (112.0–119.3) / 119.2 (111.5–126.7) |
| `memory.copy` 256 MiB | yes (last byte 171) | 17.6 (16.4–22.8) / 17.6 (16.3–23.0) |
| `table.copy` 10^6 | yes (time matches a full copy; no byte check for tables) | 17.5 (16.9–17.7) / 16.7 (13.8–28.9) |
| `table.fill` 10^6 | yes (time matches a full fill; no byte check for tables) | 1.03 (1.00–1.05) / 0.96 (0.49–1.48) |
| `memory.grow` 4096 pages (cap 0) | yes (4097 pages) | 0.017 (0.016–0.021) |
| grow then touch, 16383 pages | grow yes (16384 pages); touch not reached (byte 0 unchanged) | 0.018 (0.015–0.018) |

- Consequence: fuel bounds the cumulative bytes a guest can move, but a single operation runs to its end whatever its length (117 ms for 1 GiB in this batch). The size of one operation is therefore bounded only by the memory and table sizes (N7), not by fuel.
- **Batch disagreement (unexplained).** The same 1 GiB fill took 274 ms (258–325) in the unlimited-budget batch R1, against 117 ms here. Both batches show cold and warm medians that agree within each batch, so this is not a cold/warm page effect. The two were run at different machine states (R1 ran at CPU pressure 0.3–0.6%, R2 at 1.1%), and the cause was not isolated. N3 therefore gives the 1 GiB fill both ways and does not use the slower figure as an upper bound.

### N3. Units versus seconds, by operation kind (R1, R1b, R3, R2; ns per unit = warm median ms × 10^6 / units)
| Operation | Size | Units | Time (warm ms, min–max) | ns per unit |
|---|---|---|---|---|
| arithmetic loop | 10^8 iterations | 1.5·10^9 | 120 (117–124) | 0.080 |
| arithmetic loop (budget run) | 10^9 units | 10^9 | 136 (134–147) | 0.136 |
| `memory.fill` | 1 MiB | 1.05·10^6 | 0.39 (0.38–0.41) | 0.37 (cause unexplained: a per-call cost of microseconds cannot produce 0.39 ms) |
| `memory.fill` | 16 MiB | 1.7·10^7 | 1.75 (1.72–1.85) | 0.104 |
| `memory.fill` | 256 MiB | 2.7·10^8 | 28.7 (28.0–31.8) | 0.107 |
| `memory.fill` | 1 GiB | 1.07·10^9 | 117 (R2 batch, budget 1000) / 274 (258–325, R1) | 0.11 / 0.26 (N2 disagreement) |
| `memory.fill` loop, 64 KiB (cache-resident) | 10^9 units | 10^9 | 16.2 (14.5–16.4) | 0.016 |
| `memory.copy` | 16 MiB | 1.7·10^7 | 1.02 (0.95–1.73) | 0.061 |
| `memory.copy` | 256 MiB | 2.7·10^8 | 17.5 (16.6–18.9) | 0.065 |
| `memory.copy` loop, 64 KiB (cache-resident) | 10^9 units | 10^9 | 14.9 (14.0–15.9) | 0.015 |
| `table.fill` | 10^6 elements | 10^6 | 0.71 (0.49–1.48) | 0.71 |
| `table.copy` | 10^6 elements | 10^6 | 16.0 (13.8–18.3) | 16.0 |
| `memory.grow`, no touch | 4096 pages | 4099 | 0.012 (0.011–0.012) | 0.003 |
| grow then touch (one store per page), cold | 16383 pages (1 GiB) | 278,528 | 72.0 (71.6–72.3) | ≈259 |
| grow then touch, cold | 4096 pages (256 MiB) | 69,649 | 18.1 (17.8–18.8) | ≈260 |
| grow then touch, cold | 1024 pages (64 MiB) | 17,425 | 4.55 (4.36–7.02) | ≈261 |
| host import copies 64 KiB per call | 10^6 units (3 per call) | 10^6 | 838 (823–846) | 838 |

- **Reading.** A byte of `memory.fill` costs 0.10–0.37 ns against 0.08–0.14 ns for an arithmetic unit, so fills are at par to about 2× **under-charged** relative to arithmetic (the 1 GiB figure gives the upper end, and that figure is the one disputed in N2). `memory.copy` (0.06–0.07 ns) and cache-resident fills (0.016 ns) are **over-charged**. Per-unit costs depend on the working set, not only on the operation: cache-resident fills run about 7–16× faster per unit than DRAM-bound ones.
- `table.copy` costs about 200× an arithmetic unit and `table.fill` about 5–9×. A host-import copy costs about 10,000× an arithmetic unit, because its work is host-side and not charged (N8).
- **Growth.** `memory.grow` is almost free (0.012 ms for 256 MiB) because pages commit lazily. The commit shows up at the first touch: the grow-then-touch loop is charged about 17 units per 64 KiB page but takes about 4.4 µs per page (≈260 ns per unit). A grow that is never touched costs one unit per page and no time.

### N3b. Worst-case seconds per budget, by operation (ratio-derived from N3; non-quiet machine)
The ns-per-unit ratios from N3 multiplied by the illustrative budget of 3·10^8 units. These are derived from the ratios, not measured at this budget. The host-import figure was also measured directly at 10^6 units (0.84 s, N4).

| Operation | ns per unit (N3) | Seconds at 3·10^8 units |
|---|---|---|
| `memory.grow` without touch | 0.003 | 0.001 |
| `memory.copy` (16–256 MiB) | 0.06–0.07 | 0.02 |
| `memory.fill` (16 MiB–1 GiB; 1 MiB at 0.37) | 0.10–0.37 | 0.03–0.11 |
| arithmetic loop | 0.08–0.14 | 0.02–0.04 |
| `table.fill` | 0.71 | 0.21 |
| `table.copy` | 16.0 | 4.8 |
| grow then touch (cold) | ≈260 | 78 |
| host-import copy (64 KiB per call) | 838 | 251 |

- Correction to the earlier draft: 10^6 units of arithmetic take 0.15 ms (R3), and 10^6 units of host-import copies take 0.84 s; the 0.84 s figure is the host import, not the arithmetic.
- The table is ratio-derived from a machine that was not quiet (N0). Host-import figures come from one size (64 KiB per call) and one budget (10^6, R3).

### N4. Time to `OutOfFuel` for endless loops (R3; 5 processes per row, one call each)
| Loop, budget | 10^3 | 10^4 | 10^5 | 10^6 | 10^7 | 10^8 | 10^9 |
|---|---|---|---|---|---|---|---|
| `fill` 64 KiB, ms | 0.047 | 0.047 | 0.044 | 0.058 | 0.21 | 1.70 | 16.2 (14.5–16.4) |
| `copy` 64 KiB, ms | 0.059 | 0.054 | 0.052 | 0.063 | 0.21 | 1.63 | 14.9 (14.0–15.9) |
| arithmetic, ms | 0.015 | 0.020 | 0.027 | 0.146 | 1.36 | 13.4 | 136 (134–147) |
| host copy 64 KiB, ms | 0.86 | 8.3 | 82 | 838 (823–846) | — | — | — |
| `memory.grow` (cap 0), ms | 0.24 | 2.3 | 15.4 | 20.2 | — | — | — |
| `memory.grow` (cap 256 MiB), ms | 0.25 | 2.4 | 4.3 | 9.6 | — | — | — |

- Fuel bounds units; the time to trap is roughly linear in the budget with the slope of N3 for the measured points. Points used: host copy at 10^3–10^6 (four points); `table.copy` only at 10^6 (one point; its 10^9 figure below is a single-point extrapolation).
- Extrapolations (**unverified**, linear from the points above): a 10^9-unit host-copy budget would take about 14 minutes; a 10^9-unit `table.copy` budget about 16 s.
- A grow loop under a 256 MiB cap reaches 4096 pages and then refuses each grow at once, so it stops with the budget like any other loop.

### N5. Epoch interruption: latency, determinism, overhead and the ticker (R4, R4b, R6, R5r)
- Mechanism: `Config::epoch_interruption(true)`, `Store::set_epoch_deadline(ticks)` (relative to the store's epoch at the call), and a host thread calling `Engine::increment_epoch()` every 1 ms. The sleep granularity on this machine gave 1.07–1.15 ms per tick. Trap: `Trap::Interrupt`.
- **Epoch is not a hard bound.** It is checked inside wasmtime at loop back-edges and at host-call returns, and it does not interrupt an operation in progress. A call's latency is therefore at least the duration of the longest uninterruptible operation it contains. The worst-case latency was not established: the probes reached only the cases below.
- Latency from the first tick to the trap (median, min–max, 5 processes; deadline of 1 tick unless stated):

| Loop | Trap | Latency after first tick, ms | What it shows |
|---|---|---|---|
| arithmetic (`arith_forever`) | Interrupt | ≈0 (trap at 1.16 ms; the first-tick record is missing for these rows, see Open Questions) | checks at the loop back-edge |
| `memory.grow` loop, cap 0 | Interrupt | ≈0 (trap at 1.12 ms; first tick ≈1.15 ms) | a host-side grow per iteration |
| host copy 64 MiB per call | Interrupt | 16.3 (16.2–17.1) | one host call of 64 MiB host work |
| `memory.fill` 1 GiB loop | Interrupt | 114.1 (113.5–114.3) | one whole fill: not interruptible inside the operation |
| `memory.copy` 256 MiB loop | Interrupt | 111.1 (108.1–111.6) | about six copies; mechanism not explained |
| host copy 64 KiB, deadline 20 ticks | Interrupt | 20.4 (20.1–20.5) after first tick (≈ the 20-tick deadline) | host call granularity |

- **Ticker liveness.** The epoch is advanced by a host thread. If that thread is starved, the epoch does not advance and the bound never fires: no trap, no bound. The probe's ticker kept its 1.07–1.15 ms period while the load average was between 4 and 35, but this was not measured under starvation, and the probe did not test a starved ticker.
- **Not deterministic.** At one deadline (20 ticks) on the host-copy loop, epoch-only runs (5 processes) gave **7,907–8,279 host calls**. With fuel and epoch both on (R6, budget 10^12 unused, 3 processes), the same host loop trapped with **24,036–25,326 consumed units**. Epoch traps record time; they cannot back a reproducible `consumed` value.
- Both enabled (R6): fuel first (budget 10^6, deadline 10^5 ticks) trapped `OutOfFuel` in 0.055 ms (3 of 3); epoch first (budget 10^15, deadline 5 ticks) trapped `Interrupt` after one 1 GiB fill (117 ms, 3 of 3). The two traps are typed and distinct.
- Overhead on the jpeg guest (R5r, rotated configuration order, 10 rounds; 50 calls per configuration at 1/8 scale, 30 at full size; median with min–max):

| Configuration | 1/8 scale ms (min–max) | vs none | Full size ms (min–max) | vs none |
|---|---|---|---|---|
| none | 26.8 (25.8–29.0) | — | 240.2 (235.9–250.8) | — |
| fuel (budget 2^61) | 31.3 (30.5–54.9) | +16.9% | 273.0 (267.7–285.7) | +13.7% |
| epoch (deadline never fires) | 31.5 (30.2–50.9) | +17.3% | 303.9 (294.7–366.1) | +26.5% |
| fuel + epoch | 35.1 (34.0–40.6) | +31.1% | 319.4 (312.9–553.9) | +33.0% |

- **Spread.** A fixed-order run (not reported as the result; CPU pressure rose during it) gave fuel +19% (1/8) and +20% (full), epoch +20% (1/8) and +34% (full), fuel+epoch +30% (1/8) and +61% (full). Against the rotated run that is up to 28 points, at the full-size fuel+epoch row. Treat each overhead as a range of about ±10 points until a quiet repeat exists.

### N6. `Config::operator_cost`: present, applied, whole-number weights only (R-fuelx)
- `wasmtime::OperatorCost` (with `variable: VariableOperatorCost`) and `Config::operator_cost` are public in 51.0.1 (`wasmtime/src/lib.rs` re-exports them; `config.rs` documents them as relevant only with `consume_fuel`). Not dev-only.
- Applied and verified (R-fuelx, the `fuelx` configuration: `memory_fill_per_byte = 4`, `memory_copy_per_byte = 4`, `memory_grow_per_page = 255`; everything else default): `fill(1 MiB)` consumed 4,194,309 (= 4 × 1,048,576 + 5); `copy(1 MiB)` 4,194,309; `grow(256)` 65,283 (= 255 × 256 + 3).
- **Whole-number weights only.** The costs are `u8`, so a byte costs 0 or a whole number of units (0–255). A fractional weight below one unit per byte is impossible; the default of 1 unit per byte is the smallest non-zero byte weight. Table elements and grow pages can be priced up to 255 units each. The host-import call has no per-byte hook: its work is outside the operator cost.
- **Byte volume in the jpeg guest (derived; assumptions stated).** The `fuelx` run of the 1/8-scale decode (budget 2^61) gave 546,095,023 units against 383,753,269 with the default, a difference of 162,341,754 = 3 × **54,113,918** bulk bytes moved by `memory.fill` and `memory.copy`. This attribution assumes (a) the decode performs no `memory.grow` (not checked; a grow would also be charged at 255 per page in this run), and (b) fill and copy are the only bulk ops that change between the two runs (the `fuelx` configuration sets both to 4). Under these assumptions about 14% of the 1/8-scale decode's units are bulk bytes. The full-size byte volume was not measured with `fuelx`.
- Whether weights track time: with the default 1 unit per byte, fills are at par to about 2× under-charged, and copies and cache-resident fills are over-charged (N3). Table elements are under-charged by about 200× and host-import work by about 10,000× (N3). `operator_cost` can raise table elements to about 200 units (within the 255 limit); it cannot price host-import work.

### N7. Memory and table caps (`StoreLimitsBuilder::memory_size`, `table_elements`) (R1, R1b, R2, R3)
- **What a cap bounds.** The cap limits the size of each memory. A single `memory.fill`, `memory.copy` or touch therefore cannot address past the cap, and a table operation cannot exceed `table_elements` (the probe set 2^20, equal to the module's initial table). The cap is thus the **coarse per-operation latency bound**: a fill or copy is at most as long as the memory, and the measured latencies scale with it (1 GiB ≈ 117 ms in N2; 256 MiB ≈ 17 ms). 1 GiB is only the probed maximum (the memory maximum of the probe module), not a limit of wasmtime.
- **What a cap does not bound.** It bounds the size of memory, not the number of operations (fuel and time do that), and it does not bound host-side work (N8). A tighter per-operation length cap is a refinement of the same bound (Decision 2).
- A `memory.grow` past the cap returns −1 in about 0.01 ms and charges 9 units (R1b; 16383 pages under a 256 MiB cap); the store's memory stays at its size (1 page = 64 KiB).
- **Commit cost.** Committing a page is priced at about 17 units in the grow-then-touch loop, but takes about 4.4 µs per page (N3). A cap bounds the committed size once; the time to commit it depends on the host environment and is larger under memory pressure (not measured under pressure).
- Not measured: a memory cap with the full-size jpeg decode; `table.grow` charging and growth limits; `memory.init` / `table.init` / `data.drop` (the WAT probe has no passive segments).

### N8. Host imports and host-side allocation (copy_host probe; R3; N3)
- A guest loop calling a host import that writes `n` bytes into guest memory: the import's work is host-side. Fuel charges the call a constant (3 units per call in the probe, the same for 64 KiB and 64 MiB). A 64 KiB call costs about 2.5 µs of host time (N3: 838 ns per unit). A 64 MiB call costs about 16 ms.
- **Host heap allocation is outside StoreLimits.** The probe's host import allocates the n-byte buffer on the host heap before writing it. A 64 MiB call allocates 64 MiB of host memory that no store limit sees, and fuel does not charge it. A host that copies on the guest's behalf must budget this allocation itself (Decision 4).
- Epoch interrupts a host-import loop at the next check after the call returns (N5), so its latency is one call's host time.
- Whether the host should debit fuel per byte it copies is an ABI decision (Decision 4). The store-level API for a host-side debit was not tested.

### N9. Licence and gate scope (lean wasmtime tree; deny.toml)
- **Scope: the Linux x86_64 graph only.** The lean `host-rs` tree (`runtime, cranelift, std, anyhow, wat`; 110 packages in `cargo metadata`) passes `cargo deny --config <worktree>/deny.toml check licenses` with exit 0. Its licences: `MIT OR Apache-2.0` (55), `Apache-2.0 WITH LLVM-exception` (27), `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` (9), `Apache-2.0 OR MIT` (6), `MIT` (4), `Unlicense OR MIT` (3), `MIT/Apache-2.0` (2), `Zlib` (1), `BSD-2-Clause OR MIT OR Apache-2.0` (1), `(MIT OR Apache-2.0) AND Unicode-3.0` (1), `Apache-2.0 / MIT` (1). No `ittapi`, `option-ext`, `r-efi` or MPL crate is in this graph.
- **Not done:** `cargo deny --target <triple>` for each shipped triple (the npm addon's prebuilt platforms are other triples). The Linux graph does not prove the other triples are clean.
- **r-efi (other triples only).** The sibling audit records `r-efi` 6.0.0 as `MIT OR Apache-2.0 OR LGPL-2.1-or-later` (on Windows and other non-Linux targets; absent from this graph). The MIT or Apache-2.0 election is an **owner decision** (the election rule needs the owner; not decided here), and the LGPL option is not used.
- The probe crate had no licence field; cargo-deny reported it as unlicensed, so the scratch copy got `license = "MIT"` (never shipped). The repo's allow list is unchanged.
- `make deny` in this worktree prints `[no crates yet] deny: nothing to do` and exits 0, so it checks nothing until crates exist.
- `deny.toml` allows `MPL-2.0` unconditionally (no crate here matches it). That does not enforce "unmodified MPL-2.0 only". Options (not decided): (a) remove MPL-2.0 from `allow` and add per-crate `[[licenses.exceptions]]` entries (checks the declared licence, not modification); (b) cargo-vet audits that record each MPL crate version and checksum with an "unmodified" statement made by a human; (c) keep MPL out of the shipped tree and treat any MPL dependency as an owner decision.

## Decisions for the owner and architect (not decided here; seven)
1. **Time bound for `Rejected(time)`.** The security argument requires a time bound for an untrusted decoder, because fuel alone allows about 4.8 s (`table.copy`) to 251 s (host-import copies) at 3·10^8 units (N3b). The candidate mechanisms are: epoch interruption (inside wasmtime, not a hard bound, latency at least the longest op, not deterministic, depends on a live ticker: N5); memory and table caps (bound each operation's size: N7); a per-operation length cap (a refinement: Decision 2); a host-side byte debit or per-call cap for host work (N8). Which combination, and whether epoch is part of it, is the owner/architect choice.
2. **Per-operation length cap.** The memory and table caps are the coarse bound (1 GiB ≈ 117 ms, 256 MiB ≈ 17 ms, measured on this machine). A tighter per-operation cap (value; enforced in the guest ABI, the IR limits or the host) is a refinement. Not decided.
3. **Unit weights.** Keep one unit per byte and per element, or set `operator_cost` weights (whole numbers 0–255 only). Fills are at par to about 2× under-charged against arithmetic; copies and cache-resident fills are over-charged; table elements are about 200× under-charged; host work has no weight. Choose against the N3 ratios.
4. **Host-import accounting.** Whether the host debits fuel per byte it copies (store-level debit: not tested), or the ABI caps bytes per call, and how host-side allocation (N8) is bounded (it is outside StoreLimits).
5. **Memory and table caps.** Values (256 MiB and 1 GiB were probed; 1 GiB is the probe maximum) and whether `table.grow` or a grow-count limit is needed (not measured).
6. **Record shape for `Rejected(fuel)` and `Rejected(time)`.** Whether the record carries the limit only (the proposed texts in the DX section), given that the trap reports the budget as consumed (N1b, N2).
7. **Licence elections and gate.** The MPL-2.0 options in N9 (a, b or c); the r-efi MIT or Apache-2.0 election for non-Linux triples (N9); and whether `cargo deny --target` runs for each shipped triple (not done).

## Comparison Table (native wasmtime options, measured on the Rust host)
| Mechanism | Deterministic | Bounds | Does not bound | Overhead (jpeg, measured) | Trap |
|---|---|---|---|---|---|
| Native fuel (`consume_fuel`) | **Yes** for fixed module, input, wasmtime version and host-import behaviour (N1) | units: one per operator, per byte of fill and copy, per element of table ops, per page of grow | seconds (N3); a single operation's run (N2); host-import work (N8: 3 units per call regardless of bytes); the exact threshold is not an exact count (N1b) | +14% full size, +17% at 1/8 scale (N5) | `OutOfFuel` (budget reported as consumed) |
| `operator_cost` on top of fuel | Yes (same as fuel) | per-byte, per-element and per-page weights (whole numbers, `u8`) | fractional weights; host work; seconds | not separately measured (N6) | `OutOfFuel` |
| Epoch interruption (`epoch_interruption`, `Engine::increment_epoch`) | **No** (N5: 7,907–8,279 host calls; 24,036–25,326 units in runs with fuel) | seconds, between checks at loop back-edges and host-call returns; latency at least the longest uninterruptible op | a single operation in progress (1 GiB fill: 114 ms); host work inside a call (16 ms per 64 MiB call); the worst case (not established); any bound when the ticker thread is starved | +17% at 1/8 scale, +27% at full size (N5) | `Interrupt` |
| Fuel + epoch | Fuel part only | units; seconds between checks | as above | +31% at 1/8 scale, +33% at full size | `OutOfFuel` or `Interrupt` (distinct) |
| Memory cap (`StoreLimits::memory_size`) | Yes (a refused grow returns −1) | size of each memory, so the coarse latency of one memory operation (1 GiB ≈ 117 ms; 256 MiB ≈ 17 ms) | the number of operations; host work; commit time under memory pressure | not measured (no cost in the probes) | −1 from `grow`; OOB trap for an access |
| Table cap (`table_elements`) | Yes | size of table operations | the number of operations; host work | not measured | `table.grow` refusal (not measured) |
| Host-import accounting (not implemented) | not measured | none in the probe; the probe's host import is charged 3 units per call whatever its byte count | all host-side work and host allocation (N8) | not measured | none |

Probe IDs are defined in N0.

## Background: rejected Node options (measured before the owner decision)
The owner decision rejects B and A for Node. The measurements are kept as they were, with their original IDs (F0–F9), and are not extended. The walrus injector, the worker-thread stop tests and the child-process guard are not part of the decision. The text below was measured on Node v26.14.0 and wasmtime-py 51.0.0 in an earlier measurement (superseded).

### Background: earlier question and short conclusions (superseded)
- The earlier measurement recommended "B only once the bulk-op gap is closed and the owner accepts the overhead", and "A cannot give identical `Rejected(fuel)`" on worker threads. Both conclusions depended on options that are now rejected; their evidence stands as recorded below.
- Node hang (earlier measurement, superseded, and reproduced in the later measurement with the no-tick export `bulkloop`): `worker.terminate()` did not resolve for a worker in a 1 GiB `memory.fill` loop, the process could not exit, and the stuck thread was inside V8's `memory_fill_wrapper` (gdb, 7 minutes). The main thread stayed responsive (14 ms max gap). Under `--liftoff-only` and `--no-liftoff` the same loop terminated every time (3 of 3 each, 49–402 ms); under the default flags it did not (3 of 3). Node v22.23.5, v24.23.0 and v26.13.1 with default flags did not resolve either (2 runs each). This is consistent with a V8 tier-up effect (Liftoff to TurboFan while the loop runs) and is not verified: the mechanism is UNVERIFIED. It is recorded because it rules out worker deadlines as a Node backstop.

### F0. What was built and how it was measured (earlier measurement, superseded)
- Runtimes: Node v26.14.0 (V8 14.6.202.34-node.58); wasmtime-py 51.0.0 (the sibling note `guest-abi.md` used wasmtime 51.0.1 for Rust). Machine: 8 cores, 32 GB RAM, Linux 6.12. Earlier measurement, timed under other conditions (see N0); runs were sequential.
- Guests (Rust 1.100.1 stable, `wasm32-unknown-unknown`, `opt-level=3`, `panic=abort`, imported or exported memory):
  - `synth` (no_std): `process(n)` runs `n` outer × 16,384 inner iterations of a load, an out-of-line call (`mix`), a store and an add, and calls host `tick` once per outer iteration. `spin()` is an infinite loop with a volatile store. `bulk(len)` does one `memory.fill` of `len` bytes at 2 MiB.
  - `synth-nb`: the same `process` built with `-bulk-memory,-nontrapping-fptoint` (needed for `wasm-instrument`, F6). **Correction:** the `synth-nb` build exports only `process` (no `bulk`, no `spin`), so its zero bulk-op count shows nothing about the flag. In this revision `-C target-feature=-bulk-memory` alone did not remove `memory.fill`/`memory.copy` from rustc 1.100 output (a minimal crate kept 1 fill and 1 copy); `-C target-cpu=mvp` did (the jpeg guest went from 29 fills and 61 copies to 2 and 4, the rest in std-derived code; build flags cannot exclude bulk ops, so any no-bulk assumption must be validated at module load, which is not implemented). The earlier F6 explanation (0xFC prefix) concerns the saturating conversions that `-nontrapping-fptoint` removes.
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

### F1. Option B: overhead and code size (background)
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

### F2. Option B: determinism of `Rejected(fuel)` (background)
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
- **Sample size.** Determinism rests on 2 processes per host per budget, and the full-run consumed values in F1 agree across hosts for every row. That is a weak sample. It is acceptable here because the charge arithmetic is static, so the consumed count is a pure function of module and input; this is an argument, not a many-run test. The native-fuel determinism of N1 is the stronger sample (5 processes).

### F3. Option A: worker deadline and stop point (background)
Node `worker_threads`, `worker.terminate()` after the deadline. The guest's `tick` import increments a `SharedArrayBuffer` counter (progress). Each row is one call per process unless stated.

| Guest / deadline | Invocations | Terminate latency (ms) | Exit code | Progress (outer iterations) | Main-thread max gap (ms) |
|---|---|---|---|---|---|
| `process(100000)`, 200 ms | 5 | 5.6, 8.2, 19.2, 35.9, 48.9 | 1 | **73, 329 (median), 335, 479, 593** | 5.7–34.0 |
| `spin()`, 100 ms | 5 | 6.8, 9.3, 9.4, 9.9, 26.4 | 1 | no ticks | 4.1–23.9 |
| `bulk(1 GiB-2 MiB)`, 5 ms deadline (first fill call ≈ 200 ms) | 5 | 22.8, 32.5, 35.8, 44.4, 75.0 | 0 | no ticks | 1.6–14.0 |
| `bulkloop` (repeated 1 GiB fills), 100 ms | 3; 2 returned | 50.6, 89.6 (the third did not return; killed at 30 min) | 0 | no ticks | 7.1–8.5 |

- **The stop point is nondeterministic**: 73 to 593 outer iterations over five identical 200 ms deadlines (8×). This is the evidence against worker-thread A.
- **Terminate latency for spin** was 5–26 ms (5 runs). **For a single 1 GiB fill** it was 23–75 ms. The spread and exit code 0 (fill) versus 1 (spin) are unexplained. The observation does not show that the in-flight op finished before termination (unverified). Exit code 0 with no ticks may mean the worker finished or never ran (unverified).
- **Bulk-loop non-return (earlier measurement, superseded):** `timeout 60` around `a-deadline.mjs` with `bulkloop`, 3 invocations at 1 GiB and 3 at 16 MiB. **All 6 were killed at 60 s (exit 124)**; `worker.terminate()` did not resolve. The earlier run of the same script returned in 2 of 3 invocations, so the cause is **not root-caused** and the behaviour is intermittent. Whether the main thread stayed responsive during the hang was not recorded (UNVERIFIED).
- **Later measurement (background, not extended):** the same loop, with the deadline armed only after the worker reports it has started, gave: `bulkloop_t` (with a per-iteration tick call) terminated in all runs at 16 MiB and 1 GiB; the no-tick `bulkloop` did not resolve under default flags (3 of 3, plus earlier runs), resolved under `--liftoff-only` and `--no-liftoff` (3 of 3 each), and the process could not exit while the worker was stuck (`timeout` killed it at 40 s, 3 of 3 default-flag runs). gdb on the stuck process put the worker in `v8::internal::wasm::memory_fill_wrapper`, with the main thread idle.
- **Main thread**: a synchronous `spin()` on the main thread never returned and was killed by `timeout 5` (exit 124). A worker thread is therefore the only way to keep the host responsive under option A. The worker's `terminate()` is documented as stopping execution "at any point" ([Node worker_threads](https://nodejs.org/api/worker_threads.html), fetched 2026-12-05). It did so for spin, and not reliably for the bulk loop.
- **A separate process was not evaluated** (option A′, rejected with A under the owner's decision).

### F4. Time-to-stop for option B (fuel exhausted; background)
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
- Wasmtime native fuel on the same fill (uninstrumented module, budget 1000) reported the trap only after the fill had run: 113–473 ms per call, `consumed = 1000` (F5). **Confirmed in the later measurement** with the Rust host (N2): a 1 GiB fill under budget 1000 completes before `OutOfFuel`.

### F5. Native wasmtime fuel (reference; now superseded by N1–N2)
- `consume_fuel` on the uninstrumented module: +20% (jpeg 512) to +84% (synthetic) over plain on wasmtime (F1). Its consumed value is exact for the synthetic trap (5,000,000) and deterministic within wasmtime, but it is not comparable with B's units.
- wasmtime's docs (fetched 2026-12-05 from the unversioned `Config::consume_fuel` page, which shows the 53.0.0-dev header; **UNVERIFIED** for 51.0.0): "Fuel accounting is not precise when WebAssembly traps… may not accurately reflect the exact amount." They also describe `Config::operator_cost`, with per-byte, per-element and per-page costs for operators whose work depends on a runtime operand. **Now tested on 51.0.1 (N6).** The same docs say epoch interruption and bulk data-transfer ops (`memory.copy`) check only once at the start of the operation; N5 is consistent with that for a single fill.

### F6. Injector tooling (background; walrus rejected)
- `wasm-instrument` 0.4.0 (`mutable_global` backend): **fails to parse rustc 1.100 wasm32 output** (`UnknownOpcode(252)`, the 0xFC prefix of bulk-memory and saturating-conversion ops). It parses only a build with `-bulk-memory,-nontrapping-fptoint`, which is the no-bulk variant measured in F1 (see the correction in F0). It depends on `parity-wasm` 0.45 (licence MIT/Apache-2.0 verified in `Cargo.toml`), which RUSTSEC-2022-0061 marks as deprecated by its author and unmaintained (INFO, issued 2022-10-23; advisory fetched 2026-12-05; recommends `wasm-tools`). On an `inject` failure, the fuel remainder is lost: the backend writes `-1` (`u64::MAX`) to the global and traps (`wasm-instrument-0.4.0/src/gas_metering/backend.rs`), so the exact consumed amount cannot be read.
- `walrus` 0.29.0 (licence MIT/Apache-2.0 verified in `Cargo.toml`): used for the injector. It supports bulk-memory and needed no special build. The inline charge (no call per block) is what the F1 numbers use. Region merging and a before-the-op charge for bulk ops (length spilled with `local.tee`) were also implemented in the later measurement. `merge:1` reproduced the earlier injector byte-for-byte (SHA-256 of the jpeg and synthetic outputs matched). `count` on the jpeg guest: 29 `memory.fill` and 61 `memory.copy` static sites. The before-op charge gives 1 GiB fills budget 1000 → `Trap` with 0 bytes written (control: 10 units and a full fill without it), 17 × 16 MiB fills then `Trap` under budget 3·10^8 (byte 187 = 17 fills), identical units on Node, wasmtime-py and the Rust host (301,990,143 for the 16 MiB loop; 300,945,333 for the 1 MiB loop). Region merging was not measured for overhead (coarse charging stopped by the owner's decision).
- No Binaryen/`wasm-opt` pass was evaluated (**not checked**).

### F7. Option C (native wasmtime addon for Node) (background, now the owner's choice)
Not measured here, as requested. The wasmtime side is Apache-2.0 WITH LLVM-exception (F8). The owner has chosen this runtime for Node. The addon's own cost (Node-API build step, per-document marshalling, and whether the runtime is built once per process) is **not measured** and is not part of this note's findings. The no-compiler and no-network rules for npm packages apply to the addon build, not to the probes here.

### F8. Licence audit (every tool and runtime considered; background)
Scope: the components named in the rows below, as checked. **Not audited:** the transitive dependencies of the wasmtime-py wheel beyond the sibling note's symbol scan; Pillow. **No copyleft licence was found in the components checked**; the copyleft and MPL rows below are the ones that were found in the sibling note's audit of the Rust host tree. The lean Rust tree is checked by `cargo deny` on the Linux x86_64 graph only (N9).

| Component | Version | SPDX (how verified) | Shipped? | Status |
|---|---|---|---|---|
| Node.js | v26.14.0 | MIT (Node's LICENSE, as cited in sibling note `guest-abi.md` F8; not re-read here) | runtime (not shipped by us) | Available |
| V8 (inside Node) | 14.6.202.34-node.58 | BSD-style (cited from sibling note F8, not re-read here) | runtime | Available |
| wasmtime (Python wheel) | 51.0.0 | Apache-2.0 WITH LLVM-exception (wheel METADATA, sibling note F8) | Python host binding | Available. **UNVERIFIED**: the wheel's bundled `libwasmtime` dependencies; sibling note found `iJIT_*` strings in the bundled `.so`, so whether `ittapi` C code is linked is unknown |
| wasmtime (Rust crate, lean features) | 51.0.1 | Apache-2.0 WITH LLVM-exception (sibling note F8); tree checked by `cargo deny` in N9 | Rust host | Available. `ittapi` and `option-ext` excluded with `default-features = false` (sibling note F8, lean tree) |
| `ittapi` (only via wasmtime default feature `profiling`) | 0.4.0 | `GPL-2.0-only OR BSD-3-Clause` (sibling note F8, crate `Cargo.toml`) | would be in a default-feature Rust host | **Unavailable** under the owner's copyleft rule unless the election rule is confirmed (elect BSD-3-Clause). Owner to confirm. Excluded from the lean tree (N9) |
| `option-ext` (via wasmtime default feature `cache` → `directories`) | 0.2.0 | MPL-2.0 (sibling note F8, `cargo metadata`) | would be in a default-feature Rust host | **Flag: MPL-2.0, unmodified only.** Excluded with `default-features = false` (N9) |
| `r-efi` (non-Linux targets only) | 6.0.0 | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` (sibling note F8) | not in the Linux x86_64 graph (N9) | Election MIT or Apache-2.0 is an owner decision (not made here; N9). The LGPL option is not used |
| walrus 0.29.0 and its tree (29 packages) | 0.29.0 | MIT/Apache-2.0; tree checked by `cargo deny check licenses` (exit 0) | build-time injector only; rejected (B) | Moot under the owner's decision |
| wasm-instrument | 0.4.0 | MIT OR Apache-2.0 | rejected (B′) | Moot |
| parity-wasm | 0.45.0 | MIT/Apache-2.0 | rejected (B′) | RUSTSEC-2022-0061 (deprecated, unmaintained) |
| jpeg-decoder | 0.3.2 | MIT OR Apache-2.0 (`cargo info`) | inside the jpeg guest `.wasm` | Available |
| Rust std / core / compiler_builtins | rustc 1.100.1 | as recorded in sibling note F8 | inside the guest `.wasm` (std guests only) | Available |
| `deny.toml` (repo gate) | - | Allow list includes `Apache-2.0 WITH LLVM-exception`, MIT, BSD-2/3, ISC, Zlib, Unicode-3.0 and **MPL-2.0 unconditionally**. It does not enforce "MPL-2.0 unmodified only" (N9). `make deny` checks nothing until crates exist | - | Policy gap noted for the owner |
| Pillow | version resolved by uv at run time (not recorded) | not checked | test-input generator only, not shipped | **UNVERIFIED** |

## Background: earlier Node recommendations (superseded by the owner's decision)
1. The earlier measurement recommended not answering VISION §7 Q3 with "B" yet, because of the overhead and the bulk-op gap. Superseded: the owner rejected B and A for Node.
2. The earlier measurement proposed charging bulk ops by length (in the injector or by forbidding bulk ops in guests). The measurements now in N2–N3 are for native fuel, which already charges bulk bytes per byte after the operation; the question for native wasmtime is the one-operation overshoot (N2) and the host-import gap (N8).
3. The earlier measurement proposed a Node wall-clock guard on worker threads, with a separate-process kill as the outer guard. Both are rejected under the owner's decision.
4. The earlier measurement said not to use `wasm-instrument` 0.4.0 (cannot parse current rustc wasm32 output, depends on a deprecated crate, sentinel loses the trap point). That stands for any option that uses it.
5. The earlier trap rule (`unreachable` with `gas < 0` is `Rejected(fuel)`) is superseded by the native trap rule: `Trap::OutOfFuel` → `Rejected(fuel)`, `Trap::Interrupt` → a separate time rejection (DX section).

## F9. What fuel does not bound (background; now measured for native fuel in N2, N3, N8)
Fuel charges guest instructions as they enter each instruction sequence. It bounds the number of instructions executed, not the time they take. Not bounded by fuel:
- **Host imports.** `opencdr.read` copies bytes into guest memory and `tick` is a host call; each call costs one unit no matter how long the host takes. Measured for `copy_host` (N8): 3 units per 64 KiB call, 2.5 µs of host time per call.
- **`memory.grow`.** One unit per page (N2, N3); the OS page commit and zeroing happen at first touch, which fuel charges per store (N3).
- **`memory.fill` and `memory.copy` by length.** Measured: native fuel charges one unit per byte after the operation (N2). One operation can run to completion past the budget (117 ms for 1 GiB).
- **`memory.init`, `table.fill`, `table.copy`, `table.init`.** Measured for fill and copy on tables (N3): `table.copy` is about 200× the arithmetic unit cost. `memory.init` and `table.init` not measured (no passive segments in the probe).
- **Host-side compile and instantiate** happen outside the guest and are not counted. (Not measured.)

## Unverified / Open Questions
- **Trap threshold rule (N1b).** Which charges are checked and when. The fill traps at budgets up to C and completes at C+1; `arith` completes at budgets 15,002 and above with a 4-unit unchecked tail. Not established.
- **Epoch worst case.** The 256 MiB copy loop trapped 111 ms after the first tick (about six copies), while the 1 GiB fill loop trapped after one fill. The mechanism is not explained (the 51.0.1 libcall `memory_copy` is a single `copy_to`), and the worst-case latency is not established.
- **Ticker liveness.** Epoch depends on a host thread advancing it. No starved-ticker test was run; under a load average of 35 the tick period was not measured.
- **Not measured:** `table.grow` charging and growth limits; `memory.init`, `table.init` and `data.drop` (no passive segments in the probe); stack depth (`max_wasm_stack` and the `StackOverflow` trap mapping); instantiation and data-segment initialisation cost; teardown time of a touched 1 GiB memory; pooling-allocator zeroing cost.
- **Grow-then-touch.** About 72 ms per GiB cold (N3). Bounded once by the memory cap; environment-dependent under memory pressure (not measured under pressure).
- **1 GiB fill batch disagreement** (117 ms in R2 against 274 ms in R1; N2): cause not isolated.
- **1 MiB fill at 0.37 ns per unit** against 0.10 at 16 MiB (N3): cause not isolated.
- **Determinism scope (N1).** Only Rust `=51.0.1` and wasmtime-py `51.0.0` were compared, and they differ in version. A same-version test on both hosts is not run. Other CPUs and operating systems are not tested (x86_64 Linux only). The jpeg count assumes the probe's 64 KiB read chunking.
- **Overhead spread (N5).** Fixed and rotated runs differ by up to 28 points at full size. No quiet repeat exists.
- **fuelx byte attribution (N6).** The 54,113,918 bulk bytes assume no `memory.grow` in the decode (not checked) and equal weights for fill and copy.
- **Build flags do not remove bulk ops.** `-C target-cpu=mvp` leaves 2 `memory.fill` and 4 `memory.copy` in the jpeg guest (background F0). Any "no bulk ops" assumption must be validated at module load; the load-time check is not implemented.
- **Licence beyond Linux x86_64.** `cargo deny --target <triple>` for each shipped triple is not run. The r-efi election (MIT or Apache-2.0 for non-Linux triples) needs the owner (N9).
- **Option C addon.** Build step, per-document marshalling, runtime reuse and the addon's own traps are not measured.
- **C-language guests.** Not measured. A C libc `memcpy` or `memset` would hit the same charges.
- **Probe memory maximum.** 1 GiB; larger operations are not measured.
- **Cache residency.** The per-unit curve for fills and copies is sampled at 1 MiB, 16 MiB, 256 MiB and 1 GiB (plus cache-resident 64 KiB loops).
- **Background open items** (walrus and worker stop tests, the Liftoff and TurboFan mechanism, the earlier F-section questions) are not extended after the owner decision.
- **Sibling note.** `guest-abi.md` lines 185 and 187 repeat the "no fuel-to-seconds mapping" and "epoch not probed" statements. They were outside this fix pass's scope and are a follow-up.

## How to rerun (not reproducible from the repository)
**Probe code is outside the repo by design and is not committed.** The probe lives in a session scratch directory that may be cleared: `/tmp/claude-1000/-home-remy-offworld-nexus-opencdr/8db36c79-fc2c-47ba-b611-2dcaea36840a/scratchpad/cpu` (background, earlier measurements) and `.../scratchpad/cpu/v2` (native probe: `host-rs`, `inj2`, `guest-loop2`, `guest-jpeg-nb`, `node/`, `wait-quiet.sh`, `run-R.sh`, `run-R4b.sh`, `op_summary.py`, `loop_summary.py`, `licences.py`, `results-R`, `results-R4b`, `results-boundary`). Anyone rerunning must recover those files first.

Version pins (exact where stated):
- rustc / cargo 1.100.1 stable (`cargo 1.100.1 (3acc79c0c 2026-11-05)`, `rustc 1.100.1 (20ddd0171 2026-11-25)`), target `wasm32-unknown-unknown` for guests.
- Rust host `host-rs/Cargo.toml`: `wasmtime = { version = "=51.0.1", default-features = false, features = ["runtime", "cranelift", "std", "anyhow", "wat"] }`, `anyhow = "1"`. `Cargo.lock` sha256 `1033a20b74a3e720...` (first 16 hex digits shown).
- `cargo-deny` 0.22.3 (installed into the scratch root with `cargo install --locked --root <scratch>/tools cargo-deny`).
- Python binding `wasmtime==51.0.0` (PEP 723 in `wt/bench_wt.py`, background). Node v26.14.0 (V8 14.6.202.34-node.58) for the background measurements only.
- Machine: 8 cores, 32 GB RAM, Linux 6.12, x86_64; gdb and strace present; clang and wasm-ld present (not used for guests here).

SHA-256 (first 16 hex digits; full digests in the scratch directory):
- `input/bench-4096.jpg` (372,227 bytes): `48f5305592345f7f...`
- `wasm/jpeg-plain.wasm` (122,920 bytes; Rust host and wasmtime-py native fuel): `1b811226eb12d28a...`
- `host-rs/src/bin/ops.rs` (the probe binary's source, final): `0307a2372cf5b53e...`
- `run-R.sh`: `a2d7a0968606b940...`; `run-R4b.sh`: `27c9604138c48e3f...`
- Background modules: `wasm/loop-plain.wasm` `4885e54c8f1c9d65...`; `wasm/jpeg-gas.wasm` `10bf9d43d85c8fb6...`; `wasm/synth-gas.wasm` `250c78ed32b84926...`.

Commands (run from the scratch directory `cpu/v2`):

```text
# native probe (Rust host); build once
cd host-rs && cargo build --release --bin ops      # binary: host-rs/target/release/ops

# boundary test (N1b), deterministic
ops op fill 1048576 fuel 4611686018427387904 0 1   # reference C = 1048581 (unlimited)
ops op fill 1048576 fuel 1048580 0 1               # C-1: OutOfFuel, last byte 171
ops op fill 1048576 fuel 1048582 0 1               # C+1: succeeds
ops op arith 1000 fuel 4611686018427387904 0 1     # reference C = 15006 (unlimited)
ops op arith 1000 fuel 15001 0 1                   # OutOfFuel
ops op arith 1000 fuel 15002 0 1                   # succeeds

# quiet gate, then the timed batches (each prints its load and CPU pressure)
./wait-quiet.sh
./run-R.sh          # R1b grow-touch, R2 overshoot, R3 time to OutOfFuel, R4 epoch (first run), R5 jpeg (fixed order), R6, R7
./run-R4b.sh        # R4 epoch (fixed prep order), R6 both, R5 jpeg with rotated order (the reported overhead)
uv run --no-project op_summary.py results-R
uv run --no-project loop_summary.py results-R4b

# single calls
ops op fill 1073741824 fuel 1000 0 2                # one 1 GiB fill, budget 1000 (bytelast shows completion)
ops op fill 1048576 fuelx 4611686018427387904 0 1   # operator_cost: 4 units per byte
ops loop fill_forever 65536 fuel 1000000 0 0        # endless fill loop, OutOfFuel
ops loop host_copy_forever 65536 epoch 0 0 20       # endless host-import loop, Interrupt after 20 ticks
ops jpeg ../wasm/jpeg-plain.wasm ../input/bench-4096.jpg 512 fuel 2305843009213693952 1
```

Ops modes: `op <kind> <arg> <cfg> <budget> <cap> <reps>` (kinds: fill, copy, tfill, tcopy, arith, grow, growtouch); `loop <kind> <arg> <cfg> <budget> <cap> <deadline_ticks>` (kinds: fill_forever, copy_forever, grow_forever, host_copy_forever, arith_forever); `jpeg <wasm> <input> <target> <cfg> <budget> <reps>`. `cfg` is `none`, `fuel`, `fuelx` (operator_cost: 4 per byte, 255 per page), `epoch`, or `both`. `cap` is the `StoreLimits` memory size in bytes (0 = unlimited).

Background commands (Node, earlier measurements): `node node/bench.mjs ...`, `node node/hang.mjs ...` (worker terminate, cap per run), `node --liftoff-only ...`, and the walrus injector `inj2` (`merge:<T>|count`, optional `bulk`). Earlier commands: `bash run-bench.sh`, `bash run-stop.sh`, `bash repro-hang.sh` as listed in the background section.

## Sources
- `docs/VISION.md` §7 Q3: "CPU budget on Node (V8 has no fuel)…". Owner decision (2026-12-05): Node runs guests on native wasmtime through a Node native addon (option C); B and A are rejected.
- `docs/research/guest-abi.md` (sibling; wasmtime 51.0.1 / wasmtime-py 51.0.0 / Node v26.14.0 versions; F4b: fuel on bulk memory is charged per byte after the op; F10: host-side copies are not charged; F8: licence audit incl. the ittapi, option-ext and r-efi rows; F11: lean feature set).
- `docs/research/image-codecs.md` (sibling; jpeg-decoder 0.3.2 `scale()` at 1/8).
- `deny.toml` in the worktree (`make deny` allow list).
- wasmtime 51.0.1 source, read from the cargo registry: `wasmtime-internal-cranelift-51.0.1/src/func_environ.rs` (`pre_translate_bulk_op` / `post_translate_bulk_op`, `translate_memory_fill`, `translate_memory_copy`, `memory_grow` charges; `memory_init` per byte); `wasmtime-environ-51.0.1/src/tunables.rs` (`OperatorCost` and `VariableOperatorCost` defaults: 1 per byte, 1 per page; comment: each cost defaults to 1 unit except `Nop`, `Drop` and a few control-flow operators); `wasmtime-51.0.1/src/config.rs` (`consume_fuel`, `operator_cost`, `epoch_interruption` docs); `wasmtime-51.0.1/src/engine.rs` (`increment_epoch`); `wasmtime-51.0.1/src/runtime/limits.rs` (`StoreLimitsBuilder`); `wasmtime-51.0.1/src/runtime/vm/libcalls.rs` (`memory_copy`, `memory_fill`, `new_epoch`); `wasmtime-environ-51.0.1/src/trap_encoding.rs` (`Interrupt`, `OutOfFuel` trap text).
- RUSTSEC-2022-0061 (parity-wasm deprecated; background): https://rustsec.org/advisories/RUSTSEC-2022-0061.html (fetched 2026-12-05).
- Node.js `worker_threads` documentation, `worker.terminate()` (background): https://nodejs.org/api/worker_threads.html (fetched 2026-12-05).
- Measurements: `results-R/*.jsonl`, `results-R4b/*.jsonl`, `results-boundary/*.jsonl` (N1b), `results-bulk/*.jsonl` and `results-hang/*.jsonl` (background); `deny-*.log` and `licences-*.txt` (N9) in the scratch directory.
