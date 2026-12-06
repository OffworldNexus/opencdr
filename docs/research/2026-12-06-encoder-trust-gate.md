# Encoder trust gate: unsafe inventory, source review and verdicts

- Issue #123 (encoder trust gate). Parent: [ADR-0002](../decisions/ADR-0002-image-ir.md) decision 7 and its encoder table; the TIFF row is in a separate note (#147).
- Earlier inputs: [image-codecs](image-codecs.md) §4.1, §7, §8, §9; [2026-12-05-c-codecs-wasm](2026-12-05-c-codecs-wasm.md).
- Measurements and queries: 2026-12-06. Verdicts are findings for the owner and strategist. Nothing here changes an ADR or ships code.
- **Rule in force.** ADR-0002 §7 is the current rule: encoders are memory-safe Rust only. The AGENTS charter (rule 8, owner decision on #3) allows C codecs on merit. This note keeps the Rust-only rule for encoders. The owner confirms there is no change for encoders at TIFF note **OD-T3** (its numbering is separate from the OD-1..8 below).

## Verdicts

- `webp-lossy` 0.2.0: **go-with-conditions**.
- `image-webp` 0.2.5, lossless: **go-with-conditions**.
- `image-webp` 0.2.5, lossy (ADR-0002 fallback): **no-go as shipped**; go-with-conditions only behind C3 (OD-2).
- `jpeg-encoder` 0.7.1, baseline only: **go-with-conditions**.
- `png` 0.18.1, 8-bit: **go-with-conditions**, blocked on OD-8 (flate2's unsafe on the Balanced path).
- `png` 0.18.1, 16-bit: **no-go** until C15 (big-endian conversion) passes: the output is byte-swapped.
- APNG (`png`): **go-with-conditions**, same blocks as `png`, plus the exact-frame-count rule (C3).
- `webp-lossy` `AnimationEncoder`: **no-go** as the animation path.
- In-house RIFF muxer (prototype): **go-with-conditions** (ADR-0002 plan; OD-1).

Decisions OD-1..8 are at §OWNER_DECISIONS; each lists what it blocks.

## Summary

| Encoder (version) | Own unsafe | Transitive unsafe, wasm32 artefact | Licence | Hostile-input aborts (matrix) | Peak heap per encode, 1024², excl. input | Determinism (x86_64 native vs V8) | wasm32 | Verdict |
|---|---|---|---|---|---|---|---|---|
| `webp-lossy` 0.2.0 | 0 (`forbid`, `src/lib.rs:27`) | 0 (no default dependencies) | MIT OR Apache-2.0 | 0 of 178 | working ≈7.3 B/px (RGB and RGBA); total 7.9 (RGB8), 8.9 (RGBA8) | identical, 3 of 3 fixtures | builds; 0 imports; no `simd128` | go-with-conditions |
| `image-webp` 0.2.5, lossless | 0 (`forbid`) | 0 (`byteorder-lite`, `quick-error`) | MIT OR Apache-2.0 | 22 of 286 (length `assert_eq!`, `src/lossless/encoder/mod.rs:167`) | 10 B/px (RGB8), 12 B/px (RGBA8) | identical, 2 of 2 | builds; 0 imports | go-with-conditions |
| `image-webp` 0.2.5, lossy | 0 | 0 | MIT OR Apache-2.0 | 48 of 178 (see §image-webp) | 3.4 B/px (RGB8), 7.9 B/px (RGBA8) | identical, 1 of 1 | builds; 0 imports | no-go as shipped |
| `jpeg-encoder` 0.7.1 | 0 (`forbid` unless `simd`, `src/lib.rs:26`) | 0 (no dependencies) | (MIT OR Apache-2.0) AND IJG | 0 of 232 | baseline 1.05 B/px (streams MCU rows); optimised or progressive 9.0 B/px | identical, 1 of 1 | builds; 0 imports | go-with-conditions (baseline only) |
| `png` 0.18.1, 8/16-bit | 0 (`forbid`, `src/lib.rs:62`) | 3 unsafe sites reached on png's Balanced write path, all in `flate2` (`mem.rs:388`, `mem.rs:647`/`:655`, `ffi/mod.rs:9`; chain in §png); SIMD unsafe native-only | MIT OR Apache-2.0 (tree: MIT, Zlib, 0BSD) | 0 of 1,100 (550 whole, 550 stream) | whole-frame 3.3–3.9 × N (9.9–31.5 B/px), ∝ compressed size; stream 1.06 × N incl. output, working 3 rows + ≈0.37 MB | identical, 3 of 3 | builds; 0 imports | go-with-conditions; 16-bit output no-go (byte order) |
| APNG (`png`) | as `png` | as `png` | as `png` | 0 of 66 | as `png` per frame; declared count never pre-sized | identical, 3 frames | builds | go-with-conditions |
| `webp-lossy` `AnimationEncoder` | 0 | 0 | MIT OR Apache-2.0 | 0 of 78 | one previous canvas (w·h·4) plus all encoded frame bytes | same bytes as the in-house muxer on fully changing frames | builds | no-go |
| In-house RIFF muxer (prototype, 92 lines) | 0 (ours, `forbid`) | 0 | Apache-2.0 (ours) | 0 of 66 | encoded frame bytes only (∝ output) | byte-identical to the reference | no dependencies | go-with-conditions |

N = input size in bytes (pixels × channels × bytes per sample). Peaks come from a counting global allocator around the encode call. They include output growth and exclude the caller's input. One run per point at 128², 256², 512² and 1024².

Run counts (all rows of `matrix.tsv`, total 2,250): webp-lossy 178 (80 OK, 64 `InvalidDimensions`, 16 `BufferSize`, 16 `InvalidConfig`, 2 usage); image-webp lossless 286 (192 OK, 72 `InvalidDimensions`, 22 aborts); image-webp lossy 178 (110 OK, 6 `InvalidDimensions`, 2 usage, 12 harness quality refusals, 48 aborts); jpeg 232 (208 OK, 18 `BadImageData`, 6 harness quality refusals); png 550 (528 OK, 22 `ParameterError`); png-stream 550 (528 OK, 22 `FormatError`); apng 66 OK; webp-anim 78 (40 OK, 8 `InvalidConfig`, 30 `InvalidDimensions`); muxer 66 (36 OK, 30 `InvalidDimensions`); muxer-ll 66 (48 OK, 18 `InvalidDimensions`). Total aborts 70 (22 + 48), all in `image-webp`.

The matrix is a fixed set of inputs, not fuzzing. "No aborts" means no panic and no allocation failure on those inputs. It does not show that no panic exists.

## Method

- **Pinned versions.** `cargo generate-lockfile` in a scratch workspace resolves 16 registry packages (the four candidates and their tree; list in §Shared dependencies). `cargo vendor` puts the sources in scratch; the `checksum` fields of `Cargo.lock` are the `.crate` hashes.
- **Unsafe census.** cargo-geiger 0.14.0 (the version used in [image-codecs](image-codecs.md) §9) was installed with `--locked` and `-j1`. The install was not completed: after about 50 minutes at load 60 it had compiled 136 crates, and it was then stopped. The census below is therefore a grep of production source (`tools/scan.py`: text after the first `#[cfg(test)]` removed, comment lines skipped) plus reading of the `cfg` gates and the call graph, plus the artefact's import section and `target_features` section parsed without running it. It is not geiger's count.
- **Advisories.** OSV `POST /v1/query` for all 16 packages returned no entries on 2026-12-06. Positive control on the same endpoint: `time` 0.2.22 returns RUSTSEC-2020-0071 and GHSA-wcg3-cvx6-7396. CVE identifiers in this note are as cited in ADR-0002; they were not re-queried.
- **Owners and repositories.** crates.io owners API (public logins only) and the GitHub pages (`fuzz/`, `oracle/`, `ci/`, benches).
- **Behaviour.** One probe process per case; a panic (`panic = "abort"`) shows as an exit code. Release profile (`--release`) with overflow checks on. `assert_eq!` is not a `debug_assert!`, so it stays in release; the lossless abort above was measured under the release build. The wasm32 guest was run under V8 (Node 26.14.0). **wasmtime was not run** (it is not installed, and a wasmtime build in another session was using the same machine).

## webp-lossy 0.2.0

**a. Unsafe.** `#![forbid(unsafe_code)]` at `src/lib.rs:27`; grep: 0 `unsafe` in production source. Default features are empty; `simd` (`wide`, `src/simd.rs`, gated at `src/lib.rs:132–133`) and `vp8l` (`image-webp`) are off and absent from the artefact.

**b. Tree, licence, owner, tests.**
- `cargo tree --target wasm32-unknown-unknown -p webp-lossy`: the crate alone. Licence `MIT OR Apache-2.0`. No build script or proc-macro.
- Owner: crates.io `z3thon` (one owner). Repository `AlakazamLabs/webp`: 2 commits and 0 stars on 2026-12-06; `fuzz/`, `oracle/`, `ci/`, `deny.toml` and `SECURITY.md` present, not run here. Published 2026-12-02 ([image-codecs](image-codecs.md) §7.2), so 3–4 days old at this gate.
- Advisories: none (OSV). CVE class: VP8 encoders have libwebp's encoder use-after-free, cited as CVE-2023-1999 in ADR-0002 §7 (identifier as cited; not re-verified).
- Tests: 41 `#[test]` in `src`.
- Provenance (`PROVENANCE.md`): written from RFC 9649 and RFC 6386 prose; RFC 6386 §20 (BSD-3 reference source) cut before use; libwebp and dwebp used as separate-process oracles; two files reused from a sibling crate by the same author. The document was read; the clean-room process was not audited.

**c. Panics and hostile inputs.**
- Entry checks: `Config::validate` (`src/lib.rs:223–248`) rejects quality outside 0–100, NaN included (`InvalidConfig`); `check_size` (`:531–536`) rejects 0 and sides above `MAX_DIMENSION` = 16383 (`:145`) (`InvalidDimensions`); `check_len` (`:538–544`) rejects wrong buffer lengths (`BufferSize`).
- Production `expect` sites (grep): `alpha.rs:126`, `cost.rs:185`, `vp8.rs:429, 535, 541, 624, 631, 733, 738`, `bool_encoder.rs:158`, `lib.rs:489, 641` (the last two only with PSNR or reconstruction requests). No `unwrap`, `panic!`, `unreachable!` or `todo!`. Read as internal invariants; reachability not proved; none fired in 178 runs.
- Fixtures: sizes 1×1 to 1×16384, 3×5, 17×9, 16383×1, 65535×1, 65535×2; six patterns (zero, max, per-pixel checker, xorshift noise, gradient, per-row checker); RGB and RGBA; quality 0, 1, 50, 100, 100.5, 101, 255, −1, −0.5, 1000, NaN, ±inf; declared-length lies. Zero aborts.

**d. Allocation.**
- Planes, reconstruction and RDO scratch are sized from the picture (`vp8.rs`), not from a declared count. The animation encoder keeps one canvas copy (`src/anim.rs:86`, `:176–179`) and each frame's encoded chunks until `finish` (`:53–62`, `:183–214`).
- Measured at 1024² (q75, noise): RGB8 peak 8.33 MB including 0.73 MB output; RGBA8 peak 9.38 MB including 1.78 MB. Working is 7.25 B/px in both, so **working ≈ 7.3 × w × h bytes, plus output** (output 0.23–0.43 N). At 512²: 7.27 B/px.
- At the WebP side cap (16383², RGB lossy) that is about 2.0 GB of working memory. A pixel budget is required (C10); 16 Mpx is about 120 MB.
- Allocation is `Vec`-based and infallible (no `try_reserve`). Failure aborts natively and traps on wasm32.

**e. Determinism.**
- The encode path uses no `HashMap`, threads, SIMD detection, clock or randomness (grep; `rand` is test-only).
- Float transcendentals on the default path: `f64::ln` at `src/vp8.rs:385` (segment activity), `f64::exp2` at `src/vp8.rs:422` (spatial noise shaping), `f64::log2` at `src/cost.rs:316` (cost table), `round()` in the quantiser. The `log10` at `src/lib.rs:735` belongs to the PSNR helper (target-PSNR searches; not used here). On wasm32 these functions are compiled into the module, so the output depends on the module bytes. Native libm may differ; native is not shipped.
- Defaults: `segments: 4`, `sns_strength: 50` (`src/lib.rs:193–199`). Both float paths ran on the three fixtures: 97×61 RGB q75 (28 macroblocks), 64×48 RGBA q30, 128×96 RGB q50. Identical SHA-256 on x86_64 native (two runs) and on V8 (table in §Commands run). Wasmtime: not run (C9).

**f. wasm32.** `cargo build --release --target wasm32-unknown-unknown -p guest` builds. The artefact (all four encoders plus harness) is 613 KB and has 0 imports; its `target_features` lists no `simd128`, `atomics` or threads. webp-lossy's share is not separated.

**g. Verdict: go-with-conditions.** Conditions: C1, C2, C3, C4, C5, C6, C7, C8, C9, C10, C11, C12, C13, C16, C17. Quality is why it is the candidate ([image-codecs](image-codecs.md) §7.5: 32.0 dB at 0.5 bpp against 27.5 for `image-webp` lossy, three photographs). PSNR on this matrix's synthetic patterns (12.6–23.3 dB) is not a quality measure. The matrix's decode check covers **dimensions** (16383×1 decodes at 16383×1) and **not pixels at odd sizes**: a height of 1, 3×5 and 17×9 are odd, and an aggregate check cannot see one wrong row or column. Odd-size edge pixels of `webp-lossy` were measured afterwards (#219, [webp-lossy-odd-size](2026-12-06-webp-lossy-odd-size.md)): correct at 17×17, 16×17, 1×2 and every other one of the 70 files (14 sizes × 5 combinations), on two decoders.

## image-webp 0.2.5

**a. Unsafe.** `forbid(unsafe_code)` in `src/lib.rs`; grep 0. Dependencies: `byteorder-lite` 0.1.0 (`#![forbid(unsafe_code)]`, `src/lib.rs:69`; other hits are doc comments) and `quick-error` 2.0.1 (0). Transitive unsafe in the artefact: 0.

**b. Tree, licence, owner, tests.** `byteorder-lite` 0.1.0 (Unlicense OR MIT), `quick-error` 2.0.1 (MIT/Apache-2.0). No build script or proc-macro. Owner: crates.io `fintelia` (one owner). Repository `image-rs/image-webp`: `fuzz/` present (not run). Advisories: none (OSV). Tests: 32.

**c. Panics. Host guards are required before any call.**
- **Buffer length is asserted.** `src/lossy/encoder.rs:631` and `src/lossless/encoder/mod.rs:167` panic on any length other than width × height × bytes-per-pixel. Lossless: 22 aborts; lossy: 18. These assertions stay in release builds, as measured.
- **Quality above 100 panics**: `src/lossy/encoder.rs:755`. `EncoderParams::lossy_quality` is `u8`, so 101–255 abort (4 aborts).
- **Dimension refusals.** RGB and RGBA lossless frames above 16384 are refused at `src/lossless/encoder/mod.rs:172–173` (`InvalidDimensions`), which accounts for the 72 lossless refusals. The alpha path refuses above 16384 at `src/encoder.rs:71` (lossy RGBA, 6 refusals at 1×65535), **so it accepts exactly 16384** (#220, run `d1r_rgba 16384`): RGBA 16384×1 returns `Ok` (702 bytes), the VP8 width field is 0, and the file does not decode (`read_image`: `InconsistentImageSizes`); 16385 returns `InvalidDimensions`. The RGBA bound is therefore 16383, as for RGB. The lossy RGB path has no WebP-size check: `encode_frame_lossy` converts width and height to `u16` (`src/lossy/encoder.rs:1284–1289`), and the VP8 frame header stores the width modulo 2¹⁴. Measured with libwebp via Pillow:

  | Input (RGB8, lossy q75) | VP8 width field | Pillow decode |
  |---|---|---|
  | 16384×1 | 0 | refused (`could not create decoder object`) |
  | 16385×1 | 1 | decoded 1×1 |
  | 20000×1 | 3616 | decoded 3616×1 |
  | 1×65535 | 16383 (height) | decoded 1×16383 |

  The encoder returns `Ok` each time: silent wrong output.
- **Overflow at 65535 wide (D4, run).** `src/lossy/encoder.rs:827` computes `usize::from(self.macroblock_width * 16)` in `u16`. With overflow checks on it panics (24 aborts in the matrix, both channel counts, all patterns). The no-overflow-check build **was run** (#220; probe `d1_width`, results in `2026-12-06-image-webp-lossy-upstream-probes/results.txt`, note [image-webp-lossy-upstream](2026-12-06-image-webp-lossy-upstream.md) §D4): with overflow checks on, width 65520 returns `Ok` (VP8 width field 16368) and 65521 and 65535 panic at `:827:33` (`attempt to multiply with overflow`), so the boundary is **65521**; in Cargo's default release profile (overflow checks off) no width panics: 65521 returns `Ok` with field 16369, 65535 returns `Ok` with field 16383, and both decode as that width. D4 is therefore a panic only with overflow checks, and in the default release profile it is the silent D1 truncation again. The host guard (w, h ≤ 16383, C3) stops both.
- **Allocation before validation.** At declared 65535×65535 with a zero-length buffer the lossy path requests 1 GiB and aborts under the 6 GiB cap (2 aborts). At 16384² with a zero buffer it reaches the assertion after allocating.
- `todo!()` at `src/lossy/encoder.rs:235, 240, 276` run only when `segments_enabled`, which is only set to `false` (`:118`, `:761`; no `= true`). Unreachable from the public API by reading.
- `src/lossy/arithmetic_encoder.rs:101` (`unwrap`) and `:130` (`panic!`) were not reached in 66 lossy runs; reachability not proved. Lossless Huffman `unwrap`s (`src/lossless/encoder/huffman.rs:124–136`) are guarded by the early return for at most one used symbol (`:95–98`).
- Lossy outcomes: 110 OK, 6 `InvalidDimensions`, 2 usage, 12 harness quality refusals (rejected before the crate is called), 48 aborts. Lossless: 192 OK, 72 `InvalidDimensions`, 22 aborts.

**d. Allocation.** Lossless: one output `Vec`, input borrowed. Peak 3.0 × N (RGBA8, 12 B/px) and 3.33 × N (RGB8, 10 B/px), including output (noise output ≈ N). Working excluding output is about 8 B/px (RGBA) and 7 B/px (RGB). Lossy: RGB8 peak 3.4 B/px; RGBA8 7.9 B/px (the alpha path is lossless). Allocation is infallible.

**e. Determinism.** Lossless (33×17 RGBA and RGB) and lossy (97×61 q60) give identical SHA-256 on x86_64 native and V8. The encode path has no transcendental float; `f32` in prediction (`src/lossy/prediction.rs:614, 647`, including `mul_add`) matched. `HashMap` is decoder-only (`src/decoder.rs:4, 328`).

**f. wasm32.** Builds; 0 imports; same artefact as above.

**g. Verdict.** **Lossless: go-with-conditions** (C1, C2, C3 with the exact-length rule, C4, C5, C6, C9, C10, C11, C12, C13, C16, C17). **Lossy: no-go as shipped.** The quality panic, the silent width truncation above 16383, the 65535-wide overflow and the length assertion each need a host guard; with C3 enforced it is usable as a fallback, but it is the lowest-quality pure-Rust encoder swept ([image-codecs](image-codecs.md) §7.5). Recommendation: do not fall back to it (OD-2).

## jpeg-encoder 0.7.1

**a. Unsafe.** `#![cfg_attr(not(feature = "simd"), forbid(unsafe_code))]` (`src/lib.rs:26`). Feature `simd` (AVX2) adds five unsafe items (`src/avx2/fdct.rs`: 3; `src/avx2/ycbcr.rs`: 2 plus one `get_unchecked`/`transmute`-class site). Not compiled here (`default-features = false`). No normal dependencies.

**b. Tree, licence, owner, tests.** Licence `(MIT OR Apache-2.0) AND IJG` (`Cargo.toml`; `LICENSE-IJG` in the repository). The owner accepts IJG; the IJG executable-distribution statement ("based in part on the work of the Independent JPEG Group") goes in shipped documentation ([image-codecs](image-codecs.md) §8; OD-3). Owner: crates.io `vstroebel` (one). Repository: `fuzz/`, criterion benches, 242 commits, 37 stars; README MSRV 1.89. No build script or proc-macro. Advisories: none. Tests: 33.

**c. Panics.** 232 runs, zero aborts: sizes 1×1 to 65535×2, all patterns, Luma/RGB/RGBA, quality 0–255 and out-of-range values. Typed: `BadImageData` on short buffers (18); quality refusals (6) from the harness. Remaining sites are unreachable from our input: `unreachable!` on component counts of a closed `ColorType` (`src/encoder.rs:723, 1126`); `panic!` for invalid custom quantisation tables (`src/quantization.rs:56, 255`), which default tables never reach. Dimensions are `u16` (the IR's 65535 limit). Zero dimensions return `ZeroImageDimensions` (`src/encoder.rs:553`).

**d. Allocation.** Default (interleaved, 4:2:0) streams MCU rows: `buffer_size = buffer_width × 8 × max_v` (`src/encoder.rs:748`, `init_rows` `:700–720`); memory ∝ width. Measured: 1024² RGB8 peak 1.10 MB (0.35 × N, of which 0.70 MB output); 65535×1 peak 3.67 MB; 65535×2 peak 3.67 MB (height-independent). Optimised Huffman tables take the sequential path, which encodes every block before writing (`src/encoder.rs:853–863`); progressive keeps the whole coefficient image (`:912`, `:1037`). Both measure 3.0 × N (9.0 B/px); neither is allowed by default (C14).

**e. Determinism.** No `f32`/`f64` in the crate (grep). AVX2 detection exists only under `feature = "simd"` (`src/encoder.rs:489, 540`). Identical SHA-256 on x86_64 native and V8 (97×61 q75).

**f. wasm32.** Builds; 0 imports.

**g. Verdict: go-with-conditions**, baseline only (OD-3). Conditions: C1, C2, C3, C4, C5, C6, C7, C8, C9, C10, C11, C12, C13, C14, C16, C17.

## png 0.18.1 (8- and 16-bit), with its tree

**a. Unsafe.** Own: `#![forbid(unsafe_code)]` (`src/lib.rs:62`); grep 0.

Transitive, on the Balanced write path (read from the vendored flate2 1.1.11 source; not instrumented). The chain, from png's `write::ZlibEncoder` to the unsafe sites:
1. `zio::Writer::write_with_status` (`zio.rs:303`) → `Ops::run_vec` for `Compress` (`zio.rs:66–72`) → `compress_vec` (`mem.rs:381`).
2. `compress_vec` opens an unsafe block (`mem.rs:388`) around `write_to_spare_capacity_of_vec`; its closure calls `Compress::compress_uninit` (`mem.rs:364–370`, safe wrapper). **Unsafe site 1: `mem.rs:388`.**
3. `Compress::compress_uninit` calls `self.inner.compress_uninit`. The miniz_oxide backend implements `DeflateBackend` for `Deflate` (`ffi/miniz_oxide.rs:149`), overrides `compress` (`:166`) and `reset`, and does not override `compress_uninit`. So the trait default runs (`ffi/mod.rs:51–58`; line 57 calls `initialize_buffer`).
4. `initialize_buffer` (`ffi/mod.rs:7–13`, unsafe block at `:9–12`) zero-initialises the spare capacity. **Unsafe site 3: `ffi/mod.rs:9`.**
5. `write_to_spare_capacity_of_vec` (`mem.rs:647`, an `unsafe fn`) calls `output.set_len(...)` at `mem.rs:655`. **Unsafe site 2: `mem.rs:647`/`:655`.**

So **three unsafe sites are reached on the Deflate write path**, all in flate2 1.1.11. The `miniz_oxide` crate itself is `forbid(unsafe_code)`. An earlier reading that treated `ffi/mod.rs:9` as compiled but unreached was wrong: its callers are the read-side wrappers and the `InflateBackend` default (`ffi/mod.rs:32–38`), and the write path reaches it through the `DeflateBackend` default above. The TIFF note (Q2) reaches the same count.
- The other flate2 unsafe (`ffi/c.rs`, `mem.rs:276–333`, `:529–556`) sits behind `any_zlib`, `any_c_zlib` or `zlib-rs` gates, none enabled (`mem.rs:270`, `:315`, `:322`; `lib.rs`).
- `simd-adler32` 0.3.10: 36 unsafe items in `src/imp/{sse2,ssse3,avx2,avx512,neon}.rs`, gated on x86, x86_64 and aarch64 (`src/imp/sse2.rs:9`). On wasm32 the `simd128` module (`src/imp/wasm.rs:9`) is absent from the artefact, so the scalar path runs. Native test builds compile this unsafe; the shipped module does not.
- `crc32fast` 1.5.6: `#![deny(unsafe_code)]` (`src/lib.rs:44`); 21 unsafe items in `src/specialized/{pclmulqdq,aarch64}.rs`, selected for x86 and aarch64 only (`src/specialized/mod.rs:3–10`); wasm32 uses `src/baseline.rs`. Its `build.rs` emits cfgs only (`build.rs:1–20`).
- `fdeflate` 0.3.7, `miniz_oxide` 0.8.9 and 0.9.1, `adler2` 2.0.1: `forbid(unsafe_code)`. `bitflags` 2.13.2: 2 unsafe items behind `feature = "bytemuck"` (`src/external.rs:75`), not enabled.
- Result: **three unsafe sites reached on png's Balanced write path, all in flate2 (`mem.rs:388`, `mem.rs:647`/`:655`, `ffi/mod.rs:9`).** The SIMD unsafe is native-only. OD-8 decides this.

**b. Tree, licence, owner, advisories, tests.**
- Tree on wasm32 (normal edges): `bitflags`; `crc32fast` (`cfg-if`); `fdeflate` (`simd-adler32`); `flate2` (`crc32fast`, `miniz_oxide` 0.9.1 (`adler2`, `simd-adler32`)); `miniz_oxide` 0.8.9 (`adler2`, `simd-adler32`). `zlib-rs` is in the lock only; `libz-sys` absent.
- **Which miniz_oxide is linked.** Both versions are in the tree. The png encoder never references `miniz_oxide` (its only reference is the decoder, `src/decoder/zlib.rs:58`), so the encoder artefact should link **0.9.1** (via flate2) and carry 0.8.9 only as a feature edge (`simd`). Not confirmed by symbol check; C16 requires that check.
- Licences: `png`, `fdeflate`, `flate2`, `crc32fast`, `bitflags` MIT OR Apache-2.0; `miniz_oxide` MIT OR Zlib OR Apache-2.0; `simd-adler32` MIT; `adler2` 0BSD OR MIT OR Apache-2.0; `cfg-if` MIT OR Apache-2.0. MIT is elected where offered ([image-codecs](image-codecs.md) §8).
- Owners (crates.io): `png` `fintelia`, `197g`, team `github:image-rs:publish`; `fdeflate` `fintelia`, same team; `flate2` `rust-lang-owner`; `miniz_oxide` `oyvindln`, `Frommi`; `simd-adler32` `mcountryman` (one); `crc32fast` `srijs` (one); `adler2` `oyvindln`; `bitflags` `KodrAus`; `cfg-if` `rust-lang-owner`.
- Repository `image-rs/image-png`: `fuzz/` and benches present; its README states "fuzzed on OSS-fuzz" (upstream claim, not verified here).
- Advisories: none (OSV, 16 packages). Tests: `png` 85 (+5 bench files), `fdeflate` 15, `miniz_oxide` 29 each, `flate2` 75, `simd-adler32` 32, `crc32fast` 9, `adler2` 6.

**c. Panics and defects.**
- **16-bit byte order (defect, MAJOR).** The IR stores 16-bit samples little-endian (ADR-0002 §2); PNG stores them big-endian, and the encoder writes the bytes it is given. Harness check: a 33×17 16-bit gray PNG written from little-endian samples decodes with Pillow to exactly the byte-swapped samples (561 of 561 match after swapping, 0 as written). The matrix did not catch this, because it checks only for aborts. Fix: C15 (the wrapper swaps). Not checked for 16-bit gray-alpha, RGB or RGBA (Pillow converts those to 8-bit).
- `write_image_data` (`src/encoder.rs:742`) and the stream writer (`:1066–1075`) report length mismatches as typed errors: `ParameterError::ImageBufferSize` (22) and `FormatError::MissingData` (22); no aborts, including 65535-wide RGBA16 and 65535×2.
- `unreachable!` in the `Wrapper` state machine (`src/encoder.rs:1629, 1651, 1653, 1677, 1712, 1713, 1742`) is reached only if a writer is used after an error. The host drops a writer after any error (C3).
- `panic!("This function must be called on an animated PNG")` (`src/encoder.rs:1254`): API misuse, not input.
- `unwrap`s on the filter path (`src/filter/mod.rs:135, 147, …`): `try_into` on fixed-size chunks.

**d. Allocation.**
- Whole-frame `write_image_data`: the compressed stream is built in `zlib_encoded` (`src/encoder.rs`, around `:777–860`) and copied to the output. Working is ∝ compressed size. At 1024² with noise: RGB8 3.29 × N, RGBA8 3.94 × N, RGBA16 3.94 × N (9.9, 15.8 and 31.5 B/px), including output. A 16384² RGBA16 zero image (2 GiB input, 2.1 MB compressed) encodes natively with a 7 MB peak, because rows are read as they are compressed.
- Stream writer: default 4 KB chunk buffer (`DEFAULT_BUFFER_LENGTH`, `src/encoder.rs:1066–1069`, `:1179–1187`), three row buffers (`:1415–1417`), and ≈0.37 MB of zlib state, constant from 128² to 512². Measured at 65535×1 RGBA16: peak 1.93 MB (three 524 KB rows plus state); 65535×2: the same. At 1024² RGBA16: 1.06 × N including output.
- Default compression: `Compression::Balanced` maps to `DeflateCompression::Level(6)` (`src/common.rs:404–416`), which runs `flate2` (`src/encoder.rs:1348–1358`). `fdeflate` runs only for Fast and Fastest (`:1351–1354`). The default path therefore runs flate2, not fdeflate.
- Fallible allocation: `try_reserve_exact` only in the text-chunk writer (`src/encoder.rs:687–688`). The pixel path is infallible: OOM aborts natively and traps on wasm32.
- Declared counts: `num_frames` appears only in `acTL` and as a stop condition (`src/encoder.rs:203–209`, `:871`), so nothing is pre-sized.

**e. Determinism.** Integer-only path. The `f32` at `src/common.rs:432` belongs to the `ScaledFloat` helper (struct at `:425`), used for gAMA and cHRM values, not on the pixel path. Identical SHA-256 on x86_64 native and V8 for 8-bit RGBA, 16-bit RGBA and 8-bit RGB (stream). Repeats identical.

**f. wasm32.** Builds; 0 imports; `simd128` absent.

**g. Verdict: go-with-conditions (8-bit); 16-bit no-go until C15.** Conditions: C1, C2, C3, C4, C5, C6, C7, C8, C9, C10, C11, C12, C13, C15, C16, C17 and OD-8. The 8-bit gray and gray-alpha fixtures (33×17) decode exactly with Pillow (`png-g8`, `png-ga8`); the 16-bit gray fixture fails for the byte-order reason above.

### APNG (same crate)

`set_animated` rejects zero frames (`src/encoder.rs:203–209`). The declared count goes into `acTL` and stops fcTL emission after that many frames (`:871`). Frames past the declared count are written as plain IDAT: a host bug yields an invalid APNG, not a memory fault. Measured: 3 frames, 16×16 RGBA16 (matrix); Pillow decodes three exact frames of RGBA8 at 100 ms each (`apng-rgba-16x16-3f`, 8-bit). Verdict: go-with-conditions, same blocks as `png`, plus C3's exact-frame-count rule.

## Animated WebP

**a. `webp-lossy` `AnimationEncoder` (0.2.0).** `add_frame` (`src/anim.rs:135–181`) compares the whole canvas with the previous one (`changed_rect`, `:277–303`) and encodes only the changed rectangle, aligned to even offsets. It holds one canvas copy (`:86`, `:176–179`) and each frame's encoded chunks until `finish` (`:53–62`, `:183–214`). `finish_at` (`:229`) writes VP8X, ICCP, ANIM and one ANMF per frame, then EXIF and XMP. Limits: canvas ≤ 2²⁴ per side and ≤ 2³² pixels (`:12–15`, `:92–101`); frames ≤ 16383 (`:157–159`). Production size: 231 lines (`anim.rs`) plus 113 (`riff.rs`, `MAX_RIFF` at `:7`). Lossless frames need `vp8l` (`:102–104`).

**b. In-house RIFF muxer (prototype, ADR-0002 §7 plan).** `ws/core/src/mux.rs`, 92 lines (79 of code). `chunk` writes RIFF padding; `frame_from_still` copies ALPH, VP8 or VP8L from a still this process has just encoded (no parsing of untrusted bytes); `animation` writes VP8X (flags 0x02 | 0x10, canvas − 1 in 24 bits), ANIM (background BGRA, loop u16) and an ANMF per frame (x/2, y/2, w − 1, h − 1, duration in 24 bits, flags 0b10: no blend, no dispose). No dependencies; no unsafe by construction.

**c. Comparison.**
- Three fully changing 32×32 RGBA frames: the prototype's bytes equal `webp-lossy`'s `AnimationEncoder` output (SHA-256 `6c0545f9…` both, x86_64 and V8).
- Pillow (libwebp) decodes three frames at 100 ms each: lossless frames exact; lossy frames at 22 dB (synthetic, not a quality claim).
- Size where frames share pixels: not measured. That is the only thing `AnimationEncoder` adds for about 100 lines of container code and a second frame-level encoder.
- Verdict: **prototype go-with-conditions** (the in-house muxer over webp-lossy stills; OD-1). Conditions: C1, C2, C3, C4 (odd sizes, padding, alpha frames and offsets are not yet tested against libwebp; only even 32×32 was), C5, C9, C12, C13 (RIFF 2³²−10 as a typed error), C16. **`AnimationEncoder`: no-go**; keep it as the oracle.

## Shared dependencies (for the TIFF note, #147)

| Crate (version) | Licence | Own unsafe | In the wasm32 artefact | Notes |
|---|---|---|---|---|
| `fdeflate` 0.3.7 | MIT OR Apache-2.0 | `forbid` | yes | Fast/Fastest png only; uses `simd-adler32` |
| `miniz_oxide` 0.9.1 | MIT OR Zlib OR Apache-2.0 | `forbid` | yes (flate2 backend) | linked by the encoder path |
| `miniz_oxide` 0.8.9 | same | `forbid` | feature edge (`simd`); decoder-only code use | `src/decoder/zlib.rs:58` |
| `simd-adler32` 0.3.10 | MIT | 36, x86/aarch64/neon | no (scalar on wasm32) | native test builds only |
| `crc32fast` 1.5.6 | MIT OR Apache-2.0 | `deny`; 21 in x86/aarch64 `specialized` | no (baseline) | `build.rs` emits cfgs only |
| `flate2` 1.1.11 | MIT OR Apache-2.0 | 3 reached on the Deflate write path (`mem.rs:388`, `mem.rs:647`/`:655`, `ffi/mod.rs:9`) | yes | rust backend; C backends absent |
| `adler2` 2.0.1 | 0BSD OR MIT OR Apache-2.0 | `forbid` | yes | |
| `zlib-rs` 0.6.9 | Zlib | 360 lines | no | lock only; optional flate2 feature |

A TIFF encoder using the flate2 path inherits the three write-path sites in `flate2`. The TIFF note cites this table and its §png.

## Conditions

- **C1. Pin and vendor.** Exact versions (Method and §Shared dependencies); vendored sources; `.crate` checksums from `Cargo.lock` checked by `cargo deny` (sources and licences). Licence allowlist: MIT, Apache-2.0, BSD-*, ISC, Zlib, 0BSD, Unlicense, and IJG for `jpeg-encoder` only. `build.rs` may emit cfgs but not generate code.
- **C2. Artefact gate** (in `make wasm`): zero imports; `target_features` with no `simd128` and no `atomics`; `default-features = false` where a crate offers it.
- **C3. Host preconditions**, enforced before every encoder call (violations are typed rejections, never traps):
  - WebP lossy (webp-lossy, or the image-webp fallback): 1 ≤ w, h ≤ 16383; 3 or 4 channels; 8-bit; quality finite in [0, 100].
  - image-webp lossless: 1 ≤ w, h ≤ 16384; buffer length exactly w × h × C; 8-bit.
  - image-webp lossy (if ever used): as WebP lossy, quality in [0, 100] (not [0, 255]), and w, h ≤ 16383 for RGBA as well (the encoder's own RGBA check accepts 16384, and that output does not decode with image-webp's decoder; libwebp not run).
  - **Odd dimensions (#219).** `webp-lossy` and lossless `image-webp`: an odd width or height is **admitted**, with no padding or rounding; the C4 edge-pixel test is the evidence (native x86_64, quality 75, method 4, smooth generated patterns; not a proof), run on every pinned version (C7). `image-webp` lossy (if ever used): an odd width or height is **refused** with a typed rejection, because its last odd row and column decode as green (upstream note, D5) and a pad would change the output size. Measured in [webp-lossy-odd-size](2026-12-06-webp-lossy-odd-size.md).
  - jpeg: 1 ≤ w, h ≤ 65535; buffer length exactly w × h × C; baseline only (C14); quality 1–100.
  - png and APNG: buffer length exactly; stream writer only (C15); `num_frames` equal to the frames written; writer dropped after any error.
- **C4. Independent decode in tests** (never on corpus files): decode every shipped output with Pillow (libwebp, libjpeg-turbo, libpng). Exact pixels for lossless and PNG at 8 and 16 bits (the 16-bit check is what caught the byte-order defect); lossy: exact dimensions and a PSNR floor (regression only), **plus an edge-pixel test at odd and even sizes on each axis** (the last column, last row and corner against the source; a PSNR floor cannot see one wrong row; committed as the probe crate `2026-12-06-webp-lossy-odd-size-probes`, 4 tests passing; sizes include 17×17, 16×17 and 1×2); animation: frame count, durations, pixels.
- **C5. IR-shaped fuzz target per encoder** (`fuzz/encode_<name>`): inputs from the verifier's accepted shapes (layouts, bands, dimensions within C3; quality from the policy grammar). Run under `make fuzz`; not run here.
- **C6. Upstream fuzz suites.** `png`, `image-webp`, `jpeg-encoder` and `webp-lossy` repositories contain `fuzz/`. Run their pinned targets before shipping and record the result.
- **C7. Maintainer risk.** `webp-lossy` has one owner and was published 3–4 days ago: vendor and mirror it; re-run this gate on every version change. Single owners also apply to `image-webp`, `jpeg-encoder` and `simd-adler32`.
- **C8. SIMD off.** `webp-lossy/simd`, `jpeg-encoder/simd` and `simd128` stay off in the artefact. For png, the `simd` feature of `miniz_oxide` 0.8.9 (which pulls `simd-adler32`) stays off in the artefact. Any change needs an ADR.
- **C9. Runtime identity: a GO condition for every encoder.** Run the same bytes under wasmtime (Rust host) and wasmtime-py and compare SHA-256 with the V8 results in §Commands run before any cross-runtime claim. Not run yet.
- **C10. Memory budget per encoder**, measured working bytes per pixel, in the resource model: webp-lossy 7.3 B/px; image-webp lossless 8 (RGBA) and 7 (RGB) B/px plus output; image-webp lossy 7.9 (RGBA) and 3.4 (RGB) B/px; jpeg baseline ≈1.1 B/px total (width-bounded); jpeg optimised or progressive 9.0 B/px (disallowed, C14); png whole-frame ≈2 × compressed plus output (disallowed above a cap); png stream ≈3 rows plus ≈0.4 MB. Example: 16 Mpx is about 120 MB for webp-lossy and about 150 MB for jpeg optimised.
- **C11. OOM policy: UNTESTED.** No encoder-internal allocation failure in wasm32 was reproduced (see §Open questions). Until it is, a trap is treated as a rejection by the host, and the caps in C10 must keep admitted inputs below wasm32's 4 GiB linear memory.
- **C12. Metadata allowlist.** Per encoder, the chunks and markers it may emit (below). A differential test parses every shipped output and fails on anything outside the list.
  - `webp-lossy` (still and animation): RIFF, VP8X, ALPH, VP8 , ANIM, ANMF. Allowed: these. Host-settable and forbidden: ICCP, EXIF, XMP (`src/lib.rs:447–457`).
  - `image-webp`: VP8X, VP8 , VP8L, ALPH; ICCP, EXIF, XMP only when set (`src/encoder.rs:150–161`). Allowed: VP8X, VP8 , VP8L, ALPH.
  - `jpeg-encoder`: SOI, APP0 JFIF (always, `src/writer.rs:217`), DQT, SOF0, DHT, SOS, EOI. Forbidden: SOF2 (`src/writer.rs:398`), DRI (`:303`), APP14 (`src/encoder.rs:575, 580`), any other APPn, COM. Host-settable and forbidden: `add_app_segment` (`:405`), `add_icc_profile` (`:423`), `add_exif_metadata` (`:457`).
  - `png`: IHDR, IDAT, IEND; fdAT, acTL, fcTL only for APNG. The colour chunk (sRGB, or gAMA and cHRM for the table's rows) is the only other allowed chunk, generated in-repo from the colour table (ADR-0002 §3). Forbidden: pHYs (`src/encoder.rs:583–592`), eXIf, iCCP (`:696`), tEXt/zTXt/iTXt (`add_text_chunk`, `:416`), PLTE and tRNS unless indexed or alpha-keyed, and any gAMA/cHRM/sRGB not generated in-repo (`:595–599`).
  - Muxer prototype: RIFF, VP8X, ANIM, ANMF, ALPH, VP8 , VP8L. Nothing else.
- **C13. Output size ceiling.** Every encoder writes through a `Write`; the host wraps the sink in a counting writer that refuses before writing beyond `max_output_bytes`. Refusal names code, key, limit and value, never input bytes. Limits as implemented: WebP RIFF payload ≤ 2³²−10 (`webp-lossy` `MAX_RIFF`, `src/riff.rs:7`, typed `TooLarge`); image-webp: no explicit RIFF refusal found (`src/encoder.rs:108`, `chunk_size`), so the host cap is the only bound; jpeg: APP segment data refused above the crate's limit (`AppSegmentTooLarge`, `src/encoder.rs:409`), ICC split into 65,533-byte chunks (`:428`) and refused when it needs more than 255 (`IccTooLarge`, `:434`), no file-size limit otherwise; png: IDAT and fdAT chunks ≤ 2³¹−1 bytes (`src/encoder.rs:737, 739`), each `write_image_data` call ≤ i32::MAX (`:662`), no total limit.
- **C14. JPEG fixed configuration.** Baseline, no progressive, no optimised Huffman, no restart interval, no application segments, no ICC or EXIF; the host cannot change these. A test fails if the output contains SOF2 or DRI.
- **C15. PNG wrapper.** An in-house type wraps `png` and exposes only the stream writer (no `write_image_data`, no public `Info`). It converts 16-bit samples from the IR's little-endian to PNG's big-endian (the defect in §png), enforces C3 and C12, and is the unit of the fuzz target (C5). Test: Pillow exact decode for gray, gray-alpha, RGB and RGBA at 16 bits.
- **C16. Artefact tree allowlist.** A committed allowlist of `cargo tree --target wasm32-unknown-unknown -e normal` lines (the four candidates and their tree). A change fails the gate. It also records which `miniz_oxide` the artefact links (0.9.1 expected, §png) and is confirmed by a symbol check on the artefact.
- **C17. CVE corpus entries.** See §CVE corpus coverage; entries are for `cve-lab` and are not part of this change (FOLLOWUP).

Per-encoder applicability (every condition the verdict depends on):
- `webp-lossy`: C1, C2, C3, C4, C5, C6, C7, C8, C9, C10, C11, C12, C13, C16, C17.
- `image-webp` lossless: C1, C2, C3, C4, C5, C6, C7, C9, C10, C11, C12, C13, C16, C17.
- `image-webp` lossy: as lossless, plus the fallback condition in OD-2 (no-go until it applies).
- `jpeg-encoder`: C1, C2, C3, C4, C5, C6, C7, C8, C9, C10, C11, C12, C13, C14, C16, C17.
- `png` and APNG: C1, C2, C3, C4, C5, C6, C7, C8, C9, C10, C11, C12, C13, C15, C16, C17, plus OD-8.
- Animated WebP muxer: C1, C2, C3, C4, C5, C7, C9, C12, C13, C16, C17.

## CVE corpus coverage

Identifiers as cited in ADR-0002 (not re-verified 2026-12-06). Corpus layout: `corpus/<class>/<id>/{cve.toml,gen.py}`. Inert entries only (AGENTS rule 9); expected result for each is `Rejected` or `Disarmed`. Status: all missing.

| Class | Needed entry (under `corpus/`) | Expected | Status |
|---|---|---|---|
| CVE-2023-1999 (libwebp lossless encoder use-after-free, cited in ADR-0002 §7) | `webp/cve-2023-1999-lossless-geometry/`: IR-shaped document whose page geometry drives the lossless encoder to the width and band edges | Rejected or Disarmed (the lossless encoder never sees a bad geometry) | missing |
| image-webp VP8 width truncation (16385×1; 20000×1) | `webp/width-above-16383-truncation/`: 16385×1 page, WebP target | Rejected (`max_dimensions` for WebP is 16383) | missing |
| image-webp 65535-wide overflow (`src/lossy/encoder.rs:827`) | `webp/width-65535-overflow/`: 65535×1 page, WebP target | Rejected (panic only with overflow checks, boundary 65521; silent width truncation otherwise, so the host guard is what rejects it) | missing |
| odd width or height at the lossy WebP encoder (image-webp D5; not a CVE) | proposal in [webp-lossy-odd-size](2026-12-06-webp-lossy-odd-size.md) §Corpus: `class-webp-odd-dimension-edge`, a 17×17 positive-path entry (`disarmed`); edge pixels are proved by the encoder test, since the corpus oracle has no pixel check | Disarmed (not Rejected, no crash) | planned (proposal; cve-lab) |
| image-webp length assert, quality above 100 | Not an input class: the IR fixes the length, and quality comes from policy. Host contract tests under C3 | refusal before the call | missing (host tests) |
| png 16-bit byte order | Not a CVE class: a round-trip test under C15 | exact decode | missing |
| APNG declared frame count (decoder-side class in [2026-12-05-image-cve-sources](2026-12-05-image-cve-sources.md)) | encoder side is C3's count rule; the decoder entry is cve-lab's | Rejected (decoder); count rule (encoder) | missing (encoder side); decoder entry out of scope |
| JPEG progressive or optimised memory (no CVE; class-* in image-cve-sources) | Resource-budget test (C10/C14), not a corpus entry | refusal by configuration | missing |

## OWNER_DECISIONS

- **OD-1 Animated WebP path.** Adopt the in-house muxer over webp-lossy stills (ADR-0002 §7 as written) rather than `AnimationEncoder`. Recommendation: yes. **Blocks:** the animated WebP row only (APNG is unaffected).
- **OD-2 WebP lossy fallback.** ADR-0002 §7 names `image-webp` lossy as the fallback. Recommendation: withdraw it; if webp-lossy fails its gate, WebP lossy stays `output-not-available`. **Blocks:** the WebP lossy fallback and the policy row for WebP lossy when webp-lossy is not admitted.
- **OD-3 IJG notice for `jpeg-encoder`.** Confirm the attribution wording for shipped documentation and notices. **Blocks:** `jpeg-encoder` shipping (its notice in the artefact docs).
- **OD-4 PNG compression level.** `Balanced` (flate2, the default path) or `Fastest` (fdeflate). Superseded by OD-8 if OD-8 chooses option B. Recommendation: set the level explicitly after OD-8. **Blocks:** the png default setting.
- **OD-5 Pixel budgets** (C10). Owner sets them; they feed `max_pixels` and the resource model. **Blocks:** the resource model of every encoder (C10), and the `max_pixels` default for WebP and JPEG.
- **OD-6 `crc32fast` cfg-only `build.rs`.** Accept (it emits cfgs and no code), or require a patched copy. **Blocks:** C1 for the png tree.
- **OD-7 SIMD unsafe in native test builds** (`simd-adler32`, `crc32fast`): accept for tests only, or disable SIMD for native builds too. **Blocks:** nothing shipped; affects the test-build wording in C8.
- **OD-8 flate2's unsafe on png's Balanced path** (three reached sites: `mem.rs:388`, `mem.rs:647`/`:655`, `ffi/mod.rs:9`; chain in §png). Options and consequences:
  - **A. Accept flate2 under an ADR for flate2.** Consequence: an unsafe dependency in the shipped module on the default png and APNG path. The soundness argument (the `set_len` is clamped to `bytes_written`, `mem.rs:655`) must be fuzzed and audited, and kept current on each flate2 release. No size or speed change.
  - **B. Move png's Deflate to `Fastest` (fdeflate).** Consequence: flate2 leaves the encoder artefact; fdeflate and its `simd-adler32` (scalar on wasm32) are `forbid`-clean. Output size is larger than Balanced; not measured here, so the cost is unknown.
  - **C. Own zlib framing over `miniz_oxide` 0.9.1 directly** (forbid-clean, with `adler2`). Consequence: about 100 lines of zlib framing we own; Balanced ratio kept; requires a Pillow round trip and a fuzz target on the framing.
  - **Recommendation: B**, if the size measurement on the 1024² fixtures is acceptable to the owner; otherwise C. Not A: it adds an unsafe dependency to every png and APNG output for no benefit. **Blocks:** the go verdict of `png` and APNG at 8 bits, and the TIFF Deflate path (its note cites this decision).

## Open questions and not measured

- wasmtime not run (C9); V8 only.
- cargo-geiger was stopped before it finished. Re-run `cargo geiger --target wasm32-unknown-unknown -p guest` on an idle machine; the census here is grep and call-graph reading.
- The unsafe call graph is by reading the vendored source, not by instrumentation or a trace.
- Release builds without overflow checks: `image-webp`'s 65535-wide wrap **now run** (#220; see §image-webp c, D4). Other targets (wasm32), MSRV and other profiles were not run for it.
- **Odd sizes of `webp-lossy`:** measured natively, x86_64, on two decoders (#219). Not run on the wasm32 artefact, for qualities other than 75, for `method` other than 4, for the `target_size` and `target_psnr` searches, or for hostile (noisy) edges.
- **Carried from the guest-ABI note (#197), untested, recorded as open and not as passing:** a starved epoch ticker (the thread that increments the epoch gets no CPU); `call_async` or dropped-future cancellation on wasmtime; a concurrent writer on a shared memory during a copy or an interrupted wait; Node versions other than v26.14.0. Also not built: defined-memory detection in wasmtime-py. See [guest-abi-hostile-args](2026-12-06-guest-abi-hostile-args.md) §Unverified.
- C11 untested: no encoder-internal allocation failure in wasm32 was reproduced. The one wasm trap was a harness `Vec::with_capacity(2³¹)`, which exceeds `isize::MAX` on wasm32.
- png gray and gray-alpha: 8-bit gray and gray-alpha decode exactly (33×17). 16-bit gray fails on byte order (defect). 16-bit gray-alpha, RGB and RGBA are not decode-verified (Pillow converts to 8-bit).
- jpeg: gray (Luma) and RGB decoded in the probe; RGBA (alpha dropped by the crate) not decoded; 16-bit is refused by the crate's API and the harness.
- webp-lossy `expect` sites: reachability by reading only.
- Animation size benefit of changed rectangles: not measured.
- Upstream fuzz suites not run; OSS-Fuzz claims unverified.
- Quality curves and PSNR on synthetic patterns are not quality claims ([image-codecs](image-codecs.md) §7.5 covers photographs).
- Whether `quality` with `output_format = "png"` should be a usage error: ADR-0002 line 125 makes `quality` with `kind = "pages"` a usage error and is silent on png (see DX).

## Developer Experience Implications

- **Fewest words.** The encoder side needs no size or quality word beyond the policy's `output_format` and `quality`. The host derives C3 from the verified IR (dimensions, channels, depth, exact buffer length), so a developer does not see an `assert_eq!` or a quality panic.
- **Targets carry their own limits.** WebP lossy stops at 16383 pixels per side; lossless WebP at 16384; JPEG at 65535. The resource model records each target's maximum side and sets `max_dimensions` for it. A larger `max_dimensions` for WebP is a usage error naming the key and the limit.
- **(a) Provenance in the result.** ADR-0002 line 87 says `Disarmed` names the encoder. Proposal: it also carries the encoder's pinned version, because outputs change when a pin changes (C1). Owner to confirm.
- **(b) Quality is not calibrated across encoders.** Scales as implemented: `webp-lossy` `quality` is `f32`, 0–100, NaN and infinity refused (`src/lib.rs:223–225`), mapped to the VP8 quantiser by a piecewise table (`src/lib.rs:258–281`). `image-webp` lossy `lossy_quality` is `u8`, 0–100 (101–255 panic). `jpeg-encoder` quality is `u8` and clamped to 1–100 by the crate (`src/quantization.rs:262`). Lossless WebP and PNG have no quality. ADR-0002 line ~125 makes `quality` with `kind = "pages"` a usage error; the same rule for `output_format = "png"` is a proposal (ADR silent; owner to confirm). The policy never mixes a quality word across encoders: the same number means different sizes (7.3–7.5 of [image-codecs](image-codecs.md)).
- **(c) Per-target layout support** (ADR-0002 §2 and §6). "Encoder" is what the crate accepts; "target" is what the policy offers.

  | Layout (code) | Channels × depth | WebP target (lossy or lossless) | PNG target (whole or stream) | JPEG (encoder only; not an M1 target) |
  |---|---|---|---|---|
  | RGB8 (1) | 3 × 8 | offered; lossy and lossless decoded | offered; exact (RGB stream) | offered; PSNR 29.9 dB at q90, decoded |
  | RGBA8 (2) | 4 × 8 | offered; decoded | offered; exact (RGBA) | encoder drops alpha; not an output |
  | GRAY8 (3) | 1 × 8 | `output-not-available`, `key: channels` | offered; exact | Luma: no abort; not decoded |
  | GRAYA8 (4) | 2 × 8 | `output-not-available`, `key: channels` | offered; exact | not applicable |
  | RGB16 (5) | 3 × 16 | `output-not-available`, `key: bit_depth`, `allowed: [png]` | **byte-order defect**; no abort | not applicable |
  | RGBA16 (6) | 4 × 16 | `output-not-available`, `key: bit_depth`, `allowed: [png]` | **byte-order defect** (not decode-verified) | not applicable |
  | GRAY16 (7) | 1 × 16 | `output-not-available` (`bit_depth`, then `channels`) | **byte-order defect**, confirmed (561/561) | not applicable |
  | GRAYA16 (8) | 2 × 16 | `output-not-available` (`bit_depth`, then `channels`) | **byte-order defect** (not decode-verified) | not applicable |

  Other `output-not-available` shapes from ADR-0002 §6: `output_format` `webp` or `png` with `kind = "pages"` (`key: output_format`, `allowed: [tiff]` once gated); `tiff` with `kind = "animation"` (`allowed: [webp, png]`). The WebP refusals are decided from the policy alone, before any decode. Lossless image-webp encodes all four 8-bit layouts (matrix: 192 OK), but the WebP target offers only RGB8 and RGBA8.
- **What a developer should not have to know.** That `image-webp` panics on a wrong-length buffer or a quality above 100; that its lossy path writes a wrong width above 16383; that PNG's default compression runs `flate2`; that PNG wants big-endian 16-bit samples; that `jpeg-encoder`'s optimised mode stores the whole picture. The host hides these by guarding (C3, C15) and by the budget (C10).
- **Defaults that make "any file in, something that fits out" true.** WebP lossy within a 16 Mpx budget; PNG streamed by rows (8-bit now, 16-bit after C15); JPEG baseline only (C14). Optimised or progressive JPEG and whole-frame PNG are not offered by default, because they scale with the whole picture.
- **Honest claims.** The gate supports: encoders are memory-safe Rust on the listed fixtures, with no known advisories on 2026-12-06, and the output bytes are identical on x86_64 and V8. It does not support: "the encoder cannot fail", "the output is free of defects", or any statement about wasmtime until C9 runs.

## Corrections applied (fix pass, 2026-12-06)

- **flate2 (applied, final):** earlier text counted one unsafe block in flate2 on the artefact, then two reached plus one compiled. The lead's source check, re-read here, gives **three sites reached** on the Deflate write path, via the chain in §png: `mem.rs:388` → `compress_uninit` → the `DeflateBackend` default (`ffi/mod.rs:57`, because the miniz backend overrides only `compress`) → `initialize_buffer` (`ffi/mod.rs:9`); and `mem.rs:647`/`:655` (`set_len`). Table, shared-dependency row, §png, C8, C16 and OD-8 use this count. The TIFF note (Q2) cites this section.
- **16-bit PNG byte order (applied):** the defect was not previously recorded. It is now in §png, C15 and the DX layout table.
- **image-webp RGB lossless refusal (applied):** it is at `src/lossless/encoder/mod.rs:172–173`; `src/encoder.rs:71` is the alpha path.
- **Determinism wording (applied):** "identical on x86_64 native and on V8 for the listed fixtures". Wasmtime is a go condition (C9) for every encoder.
- **Run counts (applied):** reconciled in §Summary against `matrix.tsv` (2,250).

## Commands run

Scratch root: the session scratchpad, outside the repository (`enc123/`). Cargo calls: `CARGO_BUILD_JOBS=1 nice -n 19 cargo … -j1`, one writer at a time.

- Resolve and vendor: `cargo generate-lockfile`; `cargo vendor --versioned-dirs` (16 packages).
- Probe and guest: `cargo build --release -p probe` (native; overflow checks on; `panic = "abort"`); `cargo build --release -p guest --target wasm32-unknown-unknown` (`cdylib`). Harness crates: `enccore` (one `run` entry point and the deterministic pixel generator), `mux` (muxer prototype), `probe` (counting allocator), `guest` (exports `enc_run`, `enc_out_ptr`, `enc_out_len`).
- Trees and licences: `cargo tree -p guest -e normal --target wasm32-unknown-unknown --prefix none --format '{p} | {l}'`; `cargo tree -p png --target wasm32-unknown-unknown -e normal --prefix indent`; `cargo tree -i simd-adler32`, `-i bitflags`, `-i quick-error`.
- Source census: `uv run --no-project tools/scan.py <crate dirs>`; `grep -n cfg` and call-graph reading on the files named above.
- Advisories: `curl -X POST https://api.osv.dev/v1/query` for the 16 packages (empty), and for `time` 0.2.22 (control: two hits).
- Owners: `GET https://crates.io/api/v1/crates/<name>/owners`.
- Hostile matrix: `run_matrix.sh <probe> matrix.tsv` (2,250 process runs; 6 GiB virtual cap; exit codes and panic text recorded).
- Determinism: `native_det.sh` (14 fixtures, each twice; `sha256sum`); `node wasm_run.mjs guest.wasm det_cases.txt` (V8; fresh instance per case). Results (first 8 hex digits, identical on both sides):

  | Fixture | Native (run 1 = run 2) | V8 wasm32 |
  |---|---|---|
  | webp-lossy RGB 97×61 q75 | 45e0cd6b | 45e0cd6b |
  | webp-lossy RGBA 64×48 q30 | 8cbf7a86 | 8cbf7a86 |
  | webp-lossy RGB 128×96 q50 | 8f675806 | 8f675806 |
  | image-webp lossless RGBA 33×17 | 10c37916 | 10c37916 |
  | image-webp lossless RGB 33×17 | 3e33f64c | 3e33f64c |
  | image-webp lossy RGB 97×61 q60 | 10ac2959 | 10ac2959 |
  | jpeg RGB 97×61 q75 | 64d7899f | 64d7899f |
  | png RGBA8 33×17 | 21590385 | 21590385 |
  | png RGBA16 33×17 | 9ac0ea64 | 9ac0ea64 |
  | png stream RGB 33×17 | 82fc7e5b | 82fc7e5b |
  | apng RGBA 16×16 ×3 | 3d10b4ec | 3d10b4ec |
  | muxer RGBA 32×32 ×3 | 6c0545f9 | 6c0545f9 |
  | muxer-ll RGBA 32×32 ×3 | 58379ad8 | 58379ad8 |
  | webp-anim RGBA 32×32 ×3 | 6c0545f9 | 6c0545f9 |

- Artefact: `uv run --no-project wasm_sections.py guest.wasm` (imports 0; `target_features` without `simd128`).
- Memory: `mem_scale.sh` (peak per encode at 128², 256², 512², 1024²); input size is side × side × channels × depth.
- Independent decode: `gen_diff_outputs.sh`, then `uv run --no-project diff_check.py <dir>` (Pillow, numpy). Lossless exact; PNG and APNG exact; webp-lossy 16383×1 at 16383×1; `image-webp` widths 16384, 16385, 20000 and 1×65535 refused, decoded 1×1, 3616×1 and 1×16383.
- Gray PNG: `probe encode png 3 33 17 {1,2} {1,2} 0 --out …`, then `uv run --no-project gray_check.py` (8-bit exact; 16-bit mismatch) and `gray16_check.py` (16-bit: 561/561 match after byte swap, 0 as written).
- Gates: `make docs-check` (run once, after this note and the INDEX and LESSONS edits).
- #219 and #220: `cargo test` and `bash run.sh` in a scratch copy of `2026-12-06-webp-lossy-odd-size-probes/` (4 tests passed; 70 files, two decoders agree on every row); `node scan_run.mjs` for the scanner cases. Commands in [webp-lossy-odd-size](2026-12-06-webp-lossy-odd-size.md) §Commands and the guest-abi note §Commands.

## Sources

- `webp-lossy` 0.2.0, `image-webp` 0.2.5, `jpeg-encoder` 0.7.1, `png` 0.18.1, `flate2` 1.1.11 and their dependencies, as vendored from crates.io on 2026-12-06 (checksums in the scratch `Cargo.lock`); `PROVENANCE.md` and `README.md` of `webp-lossy`.
- Repositories (GitHub, 2026-12-06): `image-rs/image-png`, `image-rs/image-webp`, `vstroebel/jpeg-encoder`, `AlakazamLabs/webp`.
- OSV `https://api.osv.dev/v1/query` and the crates.io owners API (2026-12-06).
- [ADR-0002](../decisions/ADR-0002-image-ir.md) §2, §3, §4, §6, §7 (line 87 and line ~125 amendment); [image-codecs](image-codecs.md) §4.1, §7, §8, §9; [2026-12-05-c-codecs-wasm](2026-12-05-c-codecs-wasm.md); [2026-12-05-image-cve-sources](2026-12-05-image-cve-sources.md).
- Sibling (TIFF, #147; `docs/research/2026-12-06-tiff-encoder-trust-gate.md` on its own worktree, not in this one): OD-T3 and Q2 on flate2.
