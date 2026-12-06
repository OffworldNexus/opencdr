# 32-bit panics in jpeg-decoder and tinybmp: wasm32 traps, 32-bit and 64-bit native (#100)
- Node: #100 (epic #98) - Author: researcher - Date: 2026-12-06

## TL;DR
- **JPEG (`jpeg-decoder` 0.3.2) wraps on 32-bit.** The MCU-rounded block buffer per component is 2³² bytes for 65535² at 4:4:4, and wraps to 0 (`src/worker/immediate.rs:34`). Checks off: index panic (`immediate.rs:54`) once a row is read, which needs about 8 KiB of scan for 3 components (4 and 6 KiB return `Err`; 1 component measured at 8 KiB). Checks on: `attempt to multiply with overflow` at `immediate.rs:34:41`, for **any** scan length, before any scan byte is read.
- **BMP (`tinybmp` 0.7.0):** wrap confirmed for 16 and 24 bpp at width 2³¹−1. 8 bpp also wraps, but the colour-table check returns `Err` first. 32 bpp does not wrap, yet still panics with checks on (P7).
- **The guest profile (overflow checks on) turns each wrap into a trap at the size computation**, for operator arithmetic in these crates, for the cases probed, one version, one target. `as`, `wrapping_*` and `unsafe` are not covered. `panic = "abort"` makes a panic and an allocation refusal the same `unreachable` trap; fuel exhaustion is a distinct `OutOfFuel` trap.
- **64-bit native does not predict wasm32.** 32-bit native with the scalar immediate worker does (apart from cap-limited rows).
- **Guard (Rec 1):** MCU-rounded formula plus a sampling-free upper bound, budgets in canonical keys. Hostile tests need both a 4-byte scan and one MCU row (Rec 2).
- **Fuel (Rec 6):** the 5.1 conflict is settled: an EOI marker in the scan makes the decoder run to the fuel bound. A guard-admitted 6656² full decode uses 1.50×10¹⁰ fuel and 255 MiB.
- **#75:** keep `jpeg-decoder`, conditional on Recs 1 to 6.

## Developer Experience Implications
- **What a developer says:** a pixel budget (`max_pixels`, pixels) and a memory budget (`max_decoder_memory`, bytes). The guest derives block buffers, coefficient planes and output sizes from the header in u64. A developer never writes "block", "32-bit" or "MCU".
- **Refusals name the key and the value.** A legitimate 16384² JPEG needs about 1538 MiB for a full decode: block buffers 768 MiB, and the output 768 MiB too. The 768 MiB figure counts the block buffers alone. Under a 256 MiB cap the request surfaces as a trap with no key to change. The guard predicts it and returns `Rejected(limit)`, naming `max_decoder_memory` and the value needed. WebP 16383² is the same case (about 1.75 GiB, `image-codecs.md` 4.1).
- **Target sizes do not bound memory.** `scale(512, 512)` returns 8192² for a 65535² input, because 1/8 is the largest reduction jpeg-decoder supports. The output is still 192 MiB. The policy must budget the decoder's output size, not the requested target.
- **Fuel scales with pixels:** about 340 per pixel for a full 4:4:4 decode, and about 36 per pixel at 1/8 (measured). `max_fuel` (instructions) is derived from `max_pixels`.

## Technical Findings

### 1. Method and probes
- **Toolchain and pins:** rustc/cargo 1.100.1. Targets: `x86_64-unknown-linux-gnu`, `i686-unknown-linux-musl` (the gnu i686 link failed for lack of 32-bit crt and libgcc), `wasm32-unknown-unknown`. Crates: `jpeg-decoder =0.3.2` (`default-features = false`), `tinybmp =0.7.0`, `png =0.18.1`, `gif =0.14.2` (`default-features = false`, `std`), `tiff =0.11.3` (`default-features = false`, `fax`), `image-webp =0.2.5`.
- **Profiles** (probe workspace `Cargo.toml`):
  ```toml
  [profile.rel-off]
  inherits = "release"
  debug = 1

  [profile.rel-on]          # rel-off with overflow checks on: the only difference
  inherits = "release"
  debug = 1
  overflow-checks = true

  [profile.proj-on]         # the repository [profile.release] (Cargo.toml:39-43) plus debug = 1
  inherits = "release"
  debug = 1
  lto = "thin"
  codegen-units = 1
  overflow-checks = true
  panic = "abort"
  ```
- **Scalar i686 build (`i686-imm`):** a copy of jpeg-decoder 0.3.2 with two edits: `return PreferWorkerKind::Immediate` at the top of `select_worker` (`decoder.rs:247`), and `if is_x86_feature_detected!("ssse3")` → `if false && …` (`arch/mod.rs:18,42`). Built in a separate workspace with `[patch.crates-io] jpeg-decoder = { path = "../jd-imm" }`.
- **wasm32 host:** wasmtime 51.0.1 (`default-features = false`; `runtime`, `cranelift`, `std`, `anyhow`, `wat`), `consume_fuel` 2·10¹⁰, 256 MiB `StoreLimits`, zero imports, `wasm_backtrace_details(Enable)`. Names but no file:line, so sites come from the native backtraces of the same crate versions.
- **Native runs:** one process per run under `ulimit -v 3 GiB`, `RUST_BACKTRACE=1`. The cap protects the shared machine, so an ABORT on 64-bit is a refused request under that cap; uncapped is unverified.
- **Inputs:** 44 inert files, 56 (file, codec) pairs. Headers plus zero or truncated scan bytes; no canary, no payload; controls are benign 8×8 images. No file was opened with a viewer.
- **Commands:** `cargo build -j2 -p probe --bin probe --target {x86_64-unknown-linux-gnu,i686-unknown-linux-musl} --profile {rel-off,rel-on}`; `cargo build -j2 -p probe --lib --target wasm32-unknown-unknown --profile {rel-off,rel-on,proj-on}`; `cargo build -j2 -p host --release`. Native: `ulimit -v 3145728; RUST_BACKTRACE=1 nice -n 15 probe <codec> <file>`. wasm: `nice -n 15 host probe.wasm <codec> <file>`. Matrix: `uv run --no-project run_matrix.py`, then `table.py`. **Probe check (scan-length threshold):** `uv run --no-project exp_scan.py` writes the 65535² 3c header with 4096, 6144, 8192 and 65536 zero scan bytes and runs wasm32-off and i686-imm-off.
- **Sources not committed:** about 1,150 lines (`probe/`, `host/`, `gen_inputs.py`, `run_matrix.py`, `table.py`), over the ~400-line limit. Absolute path: `/tmp/claude-1000/-home-remy-offworld-nexus-opencdr/efb168de-4374-40f2-8dc6-c956e58b4c9f/scratchpad/t100`. The full 56-row matrix is committed as data: [`2026-12-06-codec-32bit-panics-probes/matrix.txt`](2026-12-06-codec-32bit-panics-probes/matrix.txt).

### 2. Results (condensed; generated from the run data)
Columns: x86-64 off/on; i686 threaded (default build) off/on; wasm32 off/on/proj-on; i686 scalar-immediate off/on. Cell = `Err`, `OK`, `TRAP` (`unreachable`: a panic, an allocation refusal or a cap refusal), `OutOfFuel` (wasmtime fuel trap), `PANIC` (native panic), `ABORT` (native allocation abort under the 3 GiB cap), `Err+t` (`Err` from the main thread while a worker thread panicked). `A / B` = 4-byte or 8 KiB and 16 KiB scan (variant order as in the row label).

| Input | x86 off | x86 on | i686 off | i686 on | wasm off | wasm on | proj | imm off | imm on |
|---|---|---|---|---|---|---|---|---|---|
| 65535² 3c 4:4:4 baseline, 4 B scan | ABORT (racy) | Err (racy) | Err | Err+t | Err | TRAP | TRAP | Err | PANIC |
| 65535² 3c 4:4:4 baseline, 8 KiB scan | ABORT | ABORT | Err+t | Err+t | TRAP | TRAP | TRAP | PANIC | PANIC |
| 65535² 1c, 4 B / 8 KiB | Err / Err | Err / Err | Err / Err+t | Err+t | Err / TRAP | TRAP | TRAP | Err / PANIC | PANIC |
| 65535² 4:2:0, 4 B / 16 KiB | Err | Err | Err / Err+t | Err+t | TRAP | TRAP | TRAP | Err / PANIC | PANIC |
| 65535² 4:1:1, 4 B / 16 KiB | Err | Err | Err / Err+t | Err+t | TRAP | TRAP | TRAP | Err / PANIC | PANIC |
| 65535² 4 comp (CMYK class), 4 B / 16 KiB | ABORT | ABORT | Err / Err+t | Err+t | Err / TRAP | TRAP | TRAP | Err / PANIC | PANIC |
| 65535² progressive SOF2, 4 B / 16 KiB | ABORT | ABORT | PANIC | PANIC | TRAP | TRAP | TRAP | PANIC | PANIC |
| 65535×32768, 4 B / 8 KiB | Err / ABORT | Err / ABORT | Err+t / Err+t | Err / Err+t | TRAP | TRAP | TRAP | PANIC | PANIC |
| 16384², 4 B / 8 KiB | Err | Err | Err | Err | TRAP | TRAP | TRAP | Err | Err |
| 12-bit SOF1, 65535², 4 B / 16 KiB | Err | Err | Err | Err | Err | Err | Err | Err | Err |
| two SOF0 (8×8, then 65535²) | Err | Err | Err | Err | Err | Err | Err | Err | Err |
| 65535² scale 1/8, 4 B / 8 KiB (no EOI) | Err | Err | Err | Err | Err | Err | Err | Err | Err |
| 151 B: header + 1 zero byte + EOI (5.1 class), full | ABORT | ABORT | PANIC | PANIC | TRAP | TRAP | TRAP | PANIC | PANIC |
| 151 B, scale 1/8 | OK | OK | OK | OK | OutOfFuel | OutOfFuel | OutOfFuel | OK | OK |
| 65535² 4 B + EOI, scale 1/8 | OK | OK | OK | OK | OutOfFuel | OutOfFuel | OutOfFuel | OK | OK |
| 4096² flat + EOI, full (control) | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| 6144² flat + EOI, full / 1/8 | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| **6656² flat + EOI, full / 1/8 (guard maximum)** | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| 8192² flat + EOI, full / 1/8 | OK | OK | OK | OK | TRAP / OK | TRAP / OK | TRAP / OK | OK | OK |
| BMP 16 or 24 bpp, width or height 2³¹−1 | Err | Err | PANIC | PANIC | TRAP | TRAP | TRAP | PANIC | PANIC |
| BMP 32 bpp, width 2³¹−1 | Err | Err | Err | PANIC | Err | TRAP | TRAP | Err | PANIC |
| BMP 1 or 8 bpp, width 2³¹−1 / BMP 24 bpp 65535² | Err | Err | Err | Err | Err | Err | Err | Err | Err |
| PNG 65535² stream / frame | Err / ABORT | Err / ABORT | Err | Err | Err | Err | Err | Err | Err |
| GIF 65535² whole / chunks | Err | Err | Err | Err | Err | Err | Err | Err | Err |
| TIFF 65535² gray8 | Err | Err | Err | Err | Err | Err | Err | Err | Err |
| WebP VP8L 16383² | Err | Err | Err | Err | TRAP | TRAP | TRAP | Err | Err |
| Controls (8×8 JPEG/GIF/TIFF/WebP, BMP 1×1, PNG 8×8) | OK | OK | OK | OK | OK | OK | OK | OK | OK |

Notes. **Racy:** the first row's x86 cells, over 10 runs per cell and two 64-bit configurations: ABORT in 5 to 8, `Err` in 2 to 5. All other cells are single runs. The i686 threaded 4-byte row gave `Err` in 10 of 10. **Cap-dependent:** the 16384² and WebP cells are `Err` natively under the 3 GiB test cap and a trap under the wasm 256 MiB cap. The 8192² and 6656² rows show the memory boundary (Section 6).

### 3. Panic sites and classes
Classes: (a) wrapped or overflow-checked arithmetic; (b) allocation failure or capacity overflow; (c) index out of bounds; (d) explicit assert or std check. Native sites from `RUST_BACKTRACE=1`.

| # | Input class | Target and checks | Site (file:line) | Message | Class | 64-bit native |
|---|---|---|---|---|---|---|
| P1 | 65535² 3 or 1 component, scan ≥ one MCU row | wasm off; imm off | `immediate.rs:54:50` (`append_row_immediate`) | `range start index 8 … slice of length 0` | (a) wrap to 0 at `immediate.rs:34`, then (c) | no wrap; ABORT |
| P2 | same header, any scan length | wasm on, proj; imm on | `immediate.rs:34:41` (`start_immediate`) | `attempt to multiply with overflow` | (a) checked | no overflow |
| P3 | same header, threaded worker (i686 default) | i686 off and on | worker thread: `arch/ssse3.rs:133:5` (off, wrapped buffer); `immediate.rs:34:41` (on, the 4-byte case) | assert; multiply overflow | (d) or (a) in a thread; main thread returns `Err` | native only |
| P4 | 65535×32768 3c (2³¹ bytes per component) | wasm (all); imm | `alloc/raw_vec` (`reserve`) | `capacity overflow` | (b): above `isize::MAX`, no wrap | ABORT (2 GiB under cap) |
| P5 | progressive SOF2 65535² | i686 off/on; wasm; imm | `decoder.rs:967` (off, `range end index 64`); `decoder.rs:409` (on, `block_count*64`) | index; multiply | (a) then (c); (a) with checks | ABORT: 8 GiB request at `decoder.rs:409` |
| P6 | BMP 16/24 bpp, width or height 2³¹−1 | i686 off; wasm off | `tinybmp/src/raw_iter.rs:37:40` (`RawPixels::new` via `pixels()`) | `chunk size must be non-zero` | (a) `bytes_per_row` = 0, then (d) | `Err` (EOF) |
| P7 | BMP 16, 24 or 32 bpp, width or height 2³¹−1 | i686 on; wasm on, proj | `tinybmp/src/header/mod.rs:165` (inside `from_slice`) | `attempt to multiply with overflow` | (a) | `Err` |
| P8 | 4:2:0 or 4:1:1 65535², wasm off | wasm off | Cb/Cr request of 2³⁰ bytes each (backtrace: `rust_oom`) | allocation refused by the cap | (b): masks the Y-plane wrap | wrap shown on i686 only |
| P9 | 8192² full decode, wasm | wasm | `compute_image_parallel` output allocation (backtrace: `rust_oom`) | allocation refused by the cap | (b): block buffers and output total 384 MiB | OK |

Not reached: `decoder.rs:1331` (`decoded.resize(size)`, single component) uses the un-rounded `width·height ≤ 65535² < 2³²`, so it cannot wrap on 32-bit. It can exceed `isize::MAX`, but the block buffer for the same header is allocated first, at `start_immediate`, and no measured input reached it.

### 4. Hypotheses, decided
- **JPEG (5.1: "usize overflow, index panic in the row writer"): confirmed, with a refined site.** The overflowing product is the MCU-rounded block buffer (`immediate.rs:34`), not the output. Checks off: index panic once a row is read (P1, 8 KiB for 3 components). Checks on: multiply trap for any scan length (P2). Progressive frames wrap at the coefficient allocation (`decoder.rs:409`), independent of the scan (P5).
- **BMP (5.1: "`bytes_per_row` wraps to 0"): confirmed for 16 and 24 bpp.** 8 bpp also wraps, but its colour table is larger than the file, so `from_slice` returns `Err` first (`dib_header.rs:86-92`). The `checked_mul(height)` in `from_slice` accepts the 0, so the header is accepted on 32-bit and the trap comes later, in `pixels()` (P6).
- **Does the profile turn the wrap into an arithmetic trap? Yes, for the cases probed.** JPEG traps at the size computation, before the scan, for any scan length, instead of only after a row. BMP 32 bpp moves from `Err` to trap. On wasm32 the host sees the same `unreachable`. No wrapped case returned `OK`.
- **The cap can mask a wrap.** In P8 the 2³⁰-byte chroma request fails before the Y-plane wrap is reached, so the wasm trap hides a defect native (no cap) shows.

### 5. Does 64-bit native predict wasm32? No. Scalar 32-bit native does.
- **64-bit native:** no wrap. The threaded worker makes the 4 GiB request in a thread, racing the main thread's EOF error. It never reproduces the wasm32 panic classes.
- **32-bit default (threaded):** wraps, but the failure is inside a worker thread (P3), and the main thread returns `Err`. The scan threshold is not the wasm one.
- **32-bit scalar immediate (`i686-imm`):** reproduces every JPEG and BMP panic site of wasm32, the 8 KiB threshold, and the `Err`/trap split for the 4-byte scan. The rows that differ are the cap rows. It needs the patched crate, so the repository's hostile tests run in the wasm guest.

### 6. Fuel and memory (wasm32)
- **The 5.1 conflict is settled.** `image-codecs.md` 5.1 reports a 151 B file (65535² 3c, scaled, out of fuel at 2·10¹⁰, 197.56 MiB). The reconstructed class is header + one zero scan byte + EOI (`FF D9`), which is 151 bytes. Here it ends `OutOfFuel` at 1.99999995·10¹⁰ and 197 MiB, the same result. Without the EOI (4 B or 8 KiB, no marker) the same header returns `Err` at EOF after about 2·10⁸ fuel. The EOI makes the Huffman reader pad with zeros and keep decoding. The 5.1 bytes were not kept, so this is a class reconstruction, not a byte-identical proof. **5.1's "scaled to 512²" is wrong:** the output is 8192².
- **Guard-admitted full decode (Rec 6 measurement):** 6656² 3c 4:4:4, flat scan plus EOI. wasm32: OK, 255 MiB high-water, fuel 1.50·10¹⁰ (rel-off), 1.52·10¹⁰ (rel-on and proj). That is 75% of the 2·10¹⁰ default and about 340 fuel per pixel. At 1/8: 1.6·10⁹ fuel, 6 MiB.
- **Boundary:** 6680² traps at 129 MiB with 6.3·10⁹ fuel. The 127.6 MiB output allocation cannot fit once the fixed overhead is counted. 8192² traps after 9.5·10⁹ fuel at 194 MiB, after the block buffers have been zero-filled.
- **Memory model (measured):** full high-water ≈ `input` (the file bytes, `max_input_bytes`) + Σ block buffers + output + 1.6–2 MiB fixed overhead. 6144² predicts 217.6 MiB (measured 218); 6656² predicts 255.0 MiB (measured 255). Progressive adds 2 × block buffers for coefficients at full size whatever the scale.
- **Cost before the trap:** an allocation under the ceiling is zero-filled before the trap, and the whole entropy decode runs before the output is requested. Only the 256 MiB ceiling was tried; 1 to 2 GiB is unmeasured.

## Comparison (decoders tested here; maintenance and CVE columns skipped)

| Crate (version) | Licence (`Cargo.toml`) | `unsafe` | Streams? | wasm32 on hostile headers |
|---|---|---|---|---|
| `jpeg-decoder` 0.3.2 | MIT OR Apache-2.0 | `deny(unsafe_code)`; 16 sites in `arch/` (SSSE3, NEON, wasm SIMD) and two in `decoder.rs`/`idct.rs` | no (whole output) | traps (P1, P2, P5, P8, P9); 1/8 scale `Err`; EOI runs to fuel |
| `tinybmp` 0.7.0 | MIT OR Apache-2.0 | `deny(unsafe_code)` (`lib.rs:169`) | pixel iterator over resident input | traps in `pixels()` (P6, P7) |
| `png` 0.18.1 | MIT OR Apache-2.0 | `forbid` | rows | `Err` |
| `gif` 0.14.2 | MIT OR Apache-2.0 | `forbid` | chunks | `Err` |
| `tiff` 0.11.3 | MIT | 2 files (3 sites) | per strip | `Err` |
| `image-webp` 0.2.5 | MIT OR Apache-2.0 | `forbid` | whole frame | trap (cap) on the caller buffer |

## Recommendations for OpenCDR
1. **Pre-decode guard (every JPEG and BMP guest), computed in u64 from the guest's own SOF or BMP header.** Accept one SOF only. Refuse SOF2 (progressive), 12-bit and hierarchical unless the class is measured. Refuse DNL (`decoder.rs:569-581`). For each component `i` with sampling `(h_i, v_i)`: `mcu_w = ⌈W/(8·h_max)⌉`, `mcu_h = ⌈H/(8·v_max)⌉` (`parser.rs:296-306`), block buffer `B_i = mcu_w·h_i · mcu_h·v_i · 64` bytes for full decode, or `· d²` at scale 1/d. Progressive adds `2·B_i` of coefficients (`decoder.rs:409`). **Sampling-free upper bound** when the guest cannot prove the sampling: `B_i ≤ (⌈W/8⌉+4)·(⌈H/8⌉+4)·64` for `h_i, v_i ≤ 4`, because `mcu_w·h_i ≤ W/8 + h_i`. `read_info` does not expose the sampling factors (`ImageInfo` carries width, height and pixel format), so the guest's own parse decides; a second SOF is refused by the decoder anyway (`decoder.rs:343`, measured `Err`). **Warning:** the guest's parser may still disagree with the decoder's on sampling, SOF count or DNL, so the guard refuses any header it cannot parse unambiguously. Refuse when any `B_i > 2³¹−1` (`isize::MAX` on wasm32, P4), or when `input + ΣB_i + output + 1.6 MiB` exceeds `max_decoder_memory` (bytes), where output = `W·H·C` for full decode and `⌈W/8⌉·⌈H/8⌉·C` at 1/8, or when `W·H` exceeds `max_pixels` (pixels). Set `max_fuel` (instructions) from `max_pixels` at about 340 per pixel for full decode.
2. **Two scan lengths in every hostile test:** 4 bytes (passes by accident on checks-off builds) and one MCU row (about 8 KiB for 3 components; 16 KiB covers 4 components and 4:2:0). Both must end in `Rejected`. A 64-bit native run is not evidence for these classes.
3. **Trap and fuel policy.** A trap or fuel exhaustion discards the instance and any IR already forwarded. The encoder is never finalised on a partial stream. Mapping (one fixed code each): a trap (panic, allocation refusal or `unreachable`) → `Rejected(trap)` with constant text and no trap kind or backtrace; `OutOfFuel` → `Rejected(fuel)`, which the host knows; a memory-limit rejection → `Rejected(limit)` from the pre-decode guard, naming the budget key and the value. A runtime allocation refusal inside the guest is `Rejected(trap)`, because the host cannot tell it from a panic. Hostile-path test to add (**specified, not run**: this probe has no IR pipeline): a guest emits one complete frame of IR and then traps or runs out of fuel; assert no output file, no finalised encoder, and `Rejected(trap)` or `Rejected(fuel)`.
4. **Wrong-reason test:** a separate hostile test guest with the bare codec and no guard, built from the same crate versions. It must trap on the classes above, which shows the guard is the reason for `Rejected`. Do not add a runtime switch or env hook to the guarded guest.
5. **Corpus entries** (inert, per `cve-corpus`): 65535² at 3, 1 and 4 components, and at 4:2:0 and 4:1:1 (4 B and one MCU row); progressive 65535²; 65535×32768; 16384²; 12-bit; two SOF; the 151 B EOI class; BMP 16, 24 and 32 bpp at width 2³¹−1; BMP 24 bpp 65535². Each entry carries the inert canary the skill defines; the probe files have none. Expected after the guard: `Rejected`.
6. **#75 (keep or replace `jpeg-decoder`): keep, conditional on Recs 1 to 5.** The failures are contained traps in the per-document instance, not memory corruption, for the cases probed, one version, one target. The measured fuel bound is the 6656² full decode (1.50·10¹⁰ fuel, 255 MiB), which the guard admits. Keep only while `max_fuel` is derived from `max_pixels` and the guard admits no image whose full decode exceeds it. The "aborts inside `decode()`" reason in the C-codec note is a native-host effect, and the project does not run this decoder natively.
7. **Upstream report (suggested, not filed):** the block-buffer product is unchecked (`immediate.rs:34`); the progressive coefficient allocation has the same shape (`decoder.rs:409`); the decoding buffer limit is checked only after the allocation (`decoder.rs:636`).
8. **Image guests #28 and #30:** not read (no tracker access in this run). The rules above apply to any guest built on these crates. PNG, GIF and TIFF need no 32-bit guard in this matrix. WebP needs a pixel budget before the caller buffer is allocated (`image-codecs.md` 4.1).

## Unverified / Open Questions
- **Guarded-path claim, scope:** covered only for the classes in the table (JPEG baseline 1, 3 and 4 components; 4:4:4, 4:2:0, 4:1:1; progressive SOF2; 12-bit; two SOF; BMP 1 to 32 bpp at width or height 2³¹−1; PNG, GIF, TIFF, WebP). Other sampling factors, hierarchical and lossless JPEG, and other crate versions are not covered.
- **64-bit native uncapped:** not run.
- **Wasm line numbers:** not obtained (function names only).
- **1 to 2 GiB ceilings:** not run; zero-fill cost measured at 256 MiB only.
- **`decoder.rs:1331`:** not reached (argued from the arithmetic in Section 3).
- **Silent wrong output after a wrap:** not searched for.
- **Scratch sources** (`probe/`, `host/`, generator, driver, `exp_scan.py`) are not committed; the absolute path is in Section 1.
- **Licences** are read from each crate's `Cargo.toml` (MIT, or MIT OR Apache-2.0). `unsafe` counts are approximate (grep).

## Sources
- `jpeg-decoder` 0.3.2 (local crate source): `src/worker/immediate.rs:34-35,54` (block buffer `resize`), `:34:41` (multiply); `src/decoder.rs:245-257` (`select_worker`: the threshold compares `output_size.width` with itself, so frames wider than 128 use the worker thread; `:252`), `:343` (second SOF), `:409` (progressive coefficients), `:569-581` (DNL), `:636` (decoding limit checked after allocation), `:967` (coefficient slice), `:1331` (`decoded.resize`); `src/worker/mod.rs:70-81` (wasm32 always immediate); `src/parser.rs:296-306` (`update_component_sizes`), `:186-197` (precision); `src/arch/mod.rs:18,42`; `src/arch/ssse3.rs:133`; `Cargo.toml` (`default = ["rayon"]`).
- `tinybmp` 0.7.0: `src/header/mod.rs:164-166` (`bytes_per_row`), `:165` (multiply); `src/raw_bmp.rs:42-68` (`from_slice`, `checked_mul` at :58), `:102-103`; `src/raw_iter.rs:31-37`; `src/header/dib_header.rs:86-92`; `src/lib.rs:169`.
- `png` 0.18.1: `src/decoder/mod.rs:216-226` (`LimitsExceeded` on checked row and output sizes), `:66-78` (64 MiB default).
- `tiff` 0.11.3: `src/decoder/mod.rs:468-501` (256 MiB default decoding buffer).
- `image-webp` 0.2.5: `src/decoder.rs:659-664` (`output_buffer_size`, checked).
- Earlier notes: `image-codecs.md` (5.1 class and fuel at line 221; 4.1 WebP memory); `2026-12-05-c-codecs-wasm.md` (#75).
- Data: [`matrix.txt`](2026-12-06-codec-32bit-panics-probes/matrix.txt) (56 rows, this run); wasmtime 51.0.1 `StoreLimits`, `Config::consume_fuel`, `Trap::OutOfFuel`.
