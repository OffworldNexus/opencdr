# TIFF encoder trust gate: `tiff` 0.11.3 versus an in-house baseline writer

- Issue #147 (TIFF output trust gate), under [ADR-0002](../decisions/ADR-0002-image-ir.md) decision 7 (encoders are memory-safe Rust only, owner decision #112) and its encoder table (TIFF row). Date of every measurement and query: 2026-12-06.
- Sibling note for the shared Deflate tree (png, flate2, miniz_oxide, simd-adler32, crc32fast): [2026-12-06-encoder-trust-gate](2026-12-06-encoder-trust-gate.md), section "Shared dependencies". Its fix pass reports two `flate2` sites reached and `ffi/mod.rs:9` only compiled; Q2 re-verifies from the source and finds all three reached.
- Nothing here edits an ADR or ships code. Proposed ADR text is in Q8 for the lead to apply.
- Scratch: `<session scratchpad>/tiff147/` (probe, guest, prototype, scripts, out, logs). Not committed.

## Verdict

| Option | Verdict | Decisive evidence |
|---|---|---|
| `tiff` 0.11.3, `default-features = false`, feature `deflate` | **no-go** as the M1 TIFF writer | Deflate only works for whole pages: `write_strip` never applies it, so the per-strip path writes uncompressed bytes under a Deflate tag, and tifffile, Pillow and libtiff all reject those files. Short pixel buffers panic. The compiled encoder tree contains unsafe code in six crates; keeping `tiff` would need six ADRs. |
| In-house baseline writer: classic TIFF, Deflate per strip through `miniz_oxide` 0.9.1 and `adler2` 2.0.1 | **go-with-conditions** (prototype checked on fixtures and three readers; small hostile matrix run; fuzz not run) | 16 layout files (48 pages) checked by tifffile, 48/48 pages pixel-exact through libtiff; a 5000-page file checked by tifffile and Pillow. Every crate of its tree declares `forbid(unsafe_code)`: gate PASS, and the same gate FAILs on the `tiff` tree. |

VERDICT: `tiff` 0.11.3 encoder **no-go**; in-house baseline writer **go-with-conditions** (TC1–TC10 and GO-1/GO-2, Q8). Until a TIFF writer passes its gate, `output_format = "tiff"` stays `output-not-available`.

## Summary

- **Deflate is whole-page with `tiff`.** `ImageEncoder::write_strip` writes through whatever compressor the writer holds; only `write_data` sets it (`tiff-0.11.3/src/encoder/mod.rs:811`; `write_strip` at `:753`, the write at `:768`). A stream of Deflate strips is written uncompressed under `Compression = 8`. Readers reject it: tifffile `incorrect header check`, Pillow `decoder error -2`, libtiff `Decoding error at scanline 0` (scratch `out/readers.log`).
- **Short buffers panic.** `write_data` checks `data.len() < width*height` (`mod.rs:801`), not samples. An RGB8 page given `w*h` elements panics inside the strip slice (`mod.rs:816`). Two of three cases in the probe's matrix.
- **Classic offsets fail loudly.** At the 4 GiB boundary `tiff` returns a format error (`mod.rs:1068-1069`, `try_from`); it does not wrap. BigTIFF (`new_big`, `mod.rs:129`) wrote 5,898,230,312 bytes.
- **The compiled encoder tree contains unsafe** in six crates (Q2): two blocks in a macro in `tiff` (20 after expansion), three sites in `flate2` on the Deflate path, and `simd-adler32` (native SIMD), `crc32fast` (arch SIMD), and `half` plus `zerocopy`, which `tiff` always depends on and the encoder never calls.
- **Byte order follows the target in `tiff`.** It writes `II` or `MM` from the target endianness and writes numbers with `to_ne_bytes` (`writer.rs:5-12`). Little-endian builds are the only ones tested; big-endian output is valid TIFF with different bytes.
- **The in-house writer is checked by independent readers.** Its dependency tree is `miniz_oxide` 0.9.1 and `adler2` 2.0.1, both declaring `forbid(unsafe_code)`; the Q7 gate checks every crate in the tree. Its first output had a spec bug (a value that fits in four bytes must be stored inline); the readers caught it and LESSONS records it.
- **Pixel checks.** All eight layouts (gray, gray-alpha, RGB, RGBA at 8 and 16 bits), single and multi-page, are checked exact in tifffile and libtiff. Pillow cannot be the exactness oracle for 16-bit RGB or RGBA (it reads 8-bit values) or for 16-bit gray-alpha (it cannot open the file).
- **Advisories.** OSV returned no entries for the tree's crates on 2026-12-06. The web search for image-tiff CVEs returned none. The CVE identifiers below are unverified identifiers as returned by queries on 2026-12-06.

## Method

- Crates resolved from crates.io (`tiff` 0.11.3, `flate2` 1.1.11, `miniz_oxide` 0.9.1, `adler2` 2.0.1, `half` 2.7.1, `zerocopy` 0.8.66, `simd-adler32` 0.3.10, `crc32fast` 1.5.6, `quick-error` 2.0.1). Sources are read from `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/` and cited as `crate-version/path:line`.
- Probe: scratch crate `tiffprobe` with `tiff = { version = "=0.11.3", default-features = false, features = ["deflate"] }`, `overflow-checks = true`, one process per case, a counting global allocator around the encode call only.
- Prototype: scratch crates `tiffwriter` (the library alone, the file the gate checks) and `inhouse` (the driver), both with `overflow-checks = true` in the release profile.
- Geiger: `cargo-geiger` 0.14.0, installed with `--locked` at `-j 1` under `nice -n 19`. Geiger is cfg-blind and does not expand `macro_rules!` (Q2). The `--forbid-only` mode is used for the gate.
- No timing is reported. The machine ran at load 40–65 throughout.

## Q1. Dependencies, features, licences, advisories, maintainers

`cargo tree -e normal --prefix none --format '{p} | {l}'` on scratch crates with each feature set; the wasm32 tree is the same set (no dependency is target-gated):

| Feature set | Packages (version, licence) |
|---|---|
| none | `tiff` 0.11.3 (MIT), `half` 2.7.1 (MIT OR Apache-2.0), `zerocopy` 0.8.66 and `zerocopy-derive` 0.8.66 (BSD-2-Clause OR Apache-2.0 OR MIT; derive is a proc-macro), `quick-error` 2.0.1 (MIT/Apache-2.0), `cfg-if` 1.0.5, `proc-macro2` 1.0.107, `quote` 1.0.47, `syn` 2.0.119, `unicode-ident` 1.0.27 ((MIT OR Apache-2.0) AND Unicode-3.0) |
| `deflate` (candidate) | the none set, plus `flate2` 1.1.11 (MIT OR Apache-2.0), `miniz_oxide` 0.9.1 (MIT OR Zlib OR Apache-2.0), `simd-adler32` 0.3.10 (MIT), `adler2` 2.0.1 (0BSD OR MIT OR Apache-2.0), `crc32fast` 1.5.6 (MIT OR Apache-2.0) |
| default (`deflate`, `fax`, `jpeg`, `lzw`) | the deflate set, plus `fax` 0.2.7 (MIT), `weezl` 0.1.12 (MIT OR Apache-2.0), `zune-jpeg` 0.5.15 and `zune-core` 0.5.4 (MIT OR Apache-2.0 OR Zlib) |

- **Can the encoder be built without the decoder?** Partly. Feature gates remove the decoder's optional dependencies (`jpeg` → zune-jpeg; `fax` → fax; `lzw` → weezl; `webp` → image-webp; `zstd` → a C binding, not built here). They do not remove the decoder code or `half`: `half` is non-optional (`tiff-0.11.3/Cargo.toml:119`; `half-2.7.1/Cargo.toml:113-119`, `zerocopy` with `derive` and `simd`). The encoder never uses `half` (`grep -rn half src/encoder` is empty). The `none` tree is therefore the encoder's floor, and it already includes `zerocopy`.
- **Build scripts and proc-macros:** `tiff` and `half` have `build = false` (`tiff-0.11.3/Cargo.toml:18`; `half-2.7.1/Cargo.toml:18`); `flate2`, `miniz_oxide`, `simd-adler32`, `adler2` have none. `crc32fast/build.rs` emits `rustc-cfg` lines only (`:3-17`). `zerocopy/build.rs` emits cfgs (15 `rustc-cfg` lines, no file writes). `zerocopy-derive` is a proc-macro: it runs at build time on the host and is not shipped.
- **Advisories:** OSV `POST https://api.osv.dev/v1/query` returned `{}` for the 11 packages queried (`tiff`, `flate2`, `miniz_oxide`, `simd-adler32`, `crc32fast`, `adler2`, `half`, `zerocopy`, `weezl`, `quick-error`, `fax`; 2026-12-06). A web search for image-tiff CVEs returned none. Context, unverified identifiers as returned on 2026-12-06: CVE-2026-128067 (Pillow applications saving compressed TIFF through libtiff; attacker-controlled geometry tags reach the encoder's row buffer; NVD status "Awaiting Analysis", CWE-787), and CVE-2026-61872 (ImageMagick TIFF encoder memory leak with invalid tile geometry). Both are save-path issues of the class ADR-0002 decision 7 excludes.
- **Owners and maintenance (crates.io owner API and `updated_at`):** `tiff`: `fintelia`, `197g`, the image-rs publish team; repository `github.com/image-rs/image-tiff`; last published 2026-02-10. `miniz_oxide`: `oyvindln`, `Frommi`; 2026-03-13. `adler2`: `oyvindln`; 2025-06-09. `half`: 2025-10-14. `flate2`: rust-lang; 2026-11-06.
- **Upstream fuzzing:** the `tiff` tarball has no `fuzz/` directory; `tests/fuzz_tests.rs` runs the decoder over `tests/fuzz_images` (`:22-46`). `CHANGES.md:261` mentions fuzzing in an older release. OSS-Fuzz was not checked (not in the tarball; repository not inspected).
- **Licences:** all permissive; no copyleft in any tree above.

## Q2. Unsafe inventory

**`tiff` 0.11.3 (own code).** The only `unsafe` is in `src/bytecast.rs`: one macro, `integral_slice_as_bytes` (`:20-29`), with two unsafe blocks, `slice::from_raw_parts` (`:23`) and `from_raw_parts_mut` (`:27`). The macro is instantiated ten times (`:31-40`), so the binary contains twenty unsafe blocks, ten shared and ten mutable. The encoder uses the shared ones through `TiffValue` impls: `u16` strip data (`src/encoder/tiff_value.rs:77`), `u32` tag arrays (`:103`, `:260`), `u64` offsets (`:129`, `:368`); the `i8`/`i16`/`i32`/`i64`/`f32`/`f64` variants serve colour types that our layouts never use.

- **Soundness argument:** each block casts a live `&[T]` to `&[u8]` with `size_of_val`, for a fixed-size integer `T`. Alignment is at most the size of `T` (the macro asserts it, `:22`). Every bit pattern is a valid `u8`. Pixel values cannot reach any precondition: the only input is the slice's length, which is our own data length. The blocks are sound for any pixel values.
- **16-bit byte order (prototype):** the header declares little-endian (`II`, bytes `49 49`) for all 16-bit layouts (checked on the four `*16-*.tif` files; tifffile reports `<` in 32 of 32 reader results, `out/readers.log`); samples are copied from little-endian rows, so header and data agree. The PNG big-endian swap in the encoder note (§png) does not arise here. A big-endian TIFF would need the `MM` header plus a swap, which is not built (GO-2).
- **Endianness:** the byte-order mark is chosen from `target_endian` (`src/encoder/writer.rs:5-9`, `:22-26`), and numbers are written with `to_ne_bytes` (`writer.rs:12`, `:31`). Output is correct on both endiannesses but differs in bytes. Only little-endian targets are tested (GO-2).

**Census.** cargo-geiger 0.14.0 on `feat-deflate` (host build; the wasm32 run returned identical rows, so geiger does not separate targets; its counts are upper bounds):

| Crate | On the encode path | Geiger functions | Geiger expressions | Grep (non-comment) | `forbid` |
|---|---|---|---|---|---|
| `tiff` 0.11.3 | yes | 0/0 | 0/0 (macro body not expanded) | 2 blocks, 20 after expansion | none |
| `flate2` 1.1.11 | yes (`zio.rs:72`) | 1/3 | 68/330 (cfg-blind) | `ffi/mod.rs:9`, `mem.rs:388`, `mem.rs:647` (below) | none |
| `miniz_oxide` 0.9.1 | yes | 0/0 | 0/0 | 0 | `lib.rs:25` |
| `adler2` 2.0.1 | yes | 0/0 | 0/0 | 0 | `lib.rs:16` |
| `simd-adler32` 0.3.10 | only with `simd` (flate2 requests it) | 28/28 | 482/482 | 36 (x86, aarch64, neon, wasm simd128) | none |
| `crc32fast` 1.5.6 | compiled (flate2 dependency), not on the zlib path | 9/18 | 299/511 | 25 (`pclmulqdq`, `aarch64`, `specialized`) | `deny`, `lib.rs:44` |
| `half` 2.7.1 | compiled (tiff dependency), unused by the encoder | 10/28 | 133/221 | 84 (`binary16/arch*`, `vec.rs:134,170,210`) | none |
| `zerocopy` 0.8.66 | compiled (half dependency), unused | 8/12 | 505/509 | 744 lines containing the token (comments included) | none |
| `zerocopy-derive` 0.8.66 | proc-macro, build time only | 1/1 | 5/116 | | none |
| `tiff`'s full tree | | 57/90 | 1597/2274 | | |

**Three `flate2` sites are reached on the Deflate write path** (re-verified by reading flate2 1.1.11 source, no build). `ZlibEncoder` is `zlib/write.rs:32` (`Writer<W, Compress>`); its `run_vec` calls `compress_vec` (`zio.rs:66-72`). Its body is `unsafe { write_to_spare_capacity_of_vec(...) }` (`flate2-1.1.11/src/mem.rs:381-389`, block at `:388`). The unsafe function (`mem.rs:647-657`) sets the length of a `Vec` over spare capacity with `set_len` (`:655`). The third is `ffi/mod.rs:9` (`initialize_buffer`, a zeroing write and a pointer cast, `:7-13`): the miniz backend implements only `compress` (`ffi/miniz_oxide.rs:166`), so the trait's default `compress_uninit` (`ffi/mod.rs:32-38`) calls `initialize_buffer` on every write. The encoder note's fix pass says `ffi/mod.rs:9` is compiled but not on the write path. That does not match this call chain; the encoder note should be checked against `ffi/mod.rs:32-38` and `ffi/miniz_oxide.rs:166`. Only `ffi/c.rs` is gated (`ffi/mod.rs:63`, `any_c_zlib`).

**Which unsafe is compiled on the encode path for `tiff` + `deflate`:** `bytecast` (2 blocks, 20 expansions), `flate2` (3 sites above), `half` and `zerocopy` (compiled, not called by the encoder), `simd-adler32` and `crc32fast` (native SIMD; scalar on wasm32, where `simd-adler32`'s SIMD bodies are gated per file: `simd-adler32-0.3.10/src/imp/sse2.rs:9`, while the module declarations in `imp/mod.rs:1-7` are unconditional). Half's x86 and aarch64 arms are `cfg`-gated (`half-2.7.1/src/binary16/arch.rs:5,8`).

## Q3. Panics and hostile pixel inputs (`tiff`)

**Source audit of the encode path (non-test code):**

- `mod.rs:142` and `:560`: `expect` on a header and chain offset that is non-zero by construction. Invariant.
- `mod.rs:517-518`: `unwrap` on fixed-size slices. Invariant.
- `mod.rs:776`: `unimplemented!()` for predictors other than `None` and `Horizontal`. Unreachable: `sanity_check` rejects FloatingPoint (`:636-641`), and we never set a predictor.
- `mod.rs:829-850`: `unwrap` in the resolution setters. Not called by us.
- `mod.rs:816`: `&data[idx..idx+sample_count]` panics when `data` is shorter than `w*h*channels` but at least `w*h` (the check at `:801` counts pixels). Confirmed (group D).
- `mod.rs:655`: zero width or height returns `InvalidDimensions`. Confirmed on 0×5 and 4×0.
- `mod.rs:577-583` and `:932-938`: `Drop` for `DirectoryEncoder` and `ImageEncoder` calls `finish_internal` and discards its error, so a failed page can still leave a directory behind. Callers discard the output on any error.

**Matrix (probe, `overflow-checks = true`):**

| Case group | Cases | Result |
|---|---|---|
| A: 8 layouts × 8 sizes (1×1, 1×65535, 65535×1, 7×1, 1×7, 3×5, 257×3, 2×2) × 4 patterns × {uncompressed, Deflate}, classic, stream, counting sink | 512 | all `ok`. The Deflate ones are the invalid stream-plus-Deflate output (Q4), so `ok` means no error, not a valid file |
| B: 1, 2, 100, 5000 pages of 3×2 (gray8, rgba16), classic and BigTIFF | 16 | all `ok` |
| C: whole-page versus stream, 8 layouts, Deflate | 16 | ran; the stream output differs from whole (Q4) |
| D: short buffer, `w*h` elements: RGB8, RGBA16 | 2 | **panic**: `range end index 36 out of range for slice of length 12`; `range end index 48 ... length 12` |
| D: short buffer, gray8 (one channel, valid) | 1 | ok |
| E: RGB8 65535×30000 (5,898,230,312 bytes), counting sink | 2 | classic **err** (size limit, `reached_bytes = 4,296,212,612`); BigTIFF ok |
| F: memory points | 18 | ok (Q4) |

- Zero-size pages: `invalid dimensions` error, no panic (0×5, 4×0).
- No arithmetic panic in any run. `w*h` uses `checked_mul` (`mod.rs:793-799`); on wasm32 (32-bit `usize`) 65535×65535 fails with a typed error instead of wrapping.
- Allocation: `tiff`'s encoder allocates `Vec`s (strip tables, directory maps, Deflate state), none fallible. On wasm32 an out-of-memory is an abort, which the host sees as a trap. The host's memory cap must sit below the abort, as for the image decoders (image-codecs §5.1).
- 65535×65535 was not allocated (4.3 G pixels). The uncompressed stream path does not allocate a page buffer, so E streamed 5.9 GB through a counting sink instead.

## Q4. Multi-page API, streaming, memory

**How pages are written.** `new_image` chains a directory onto the previous `next` field (`mod.rs:195-204`); each page's IFD is written at `finish` and the previous field is patched, so memory does not depend on the page count. Strip offsets and counts stay in memory until `finish` (`mod.rs:627-628`). Pages of different sizes are accepted.

**Streaming and Deflate.** `write_strip` (`mod.rs:753-786`) calls `self.encoder.write_data(value)` (`:768`), which uses the writer's current compressor (`writer.rs:60-66`, default `Uncompressed`). Only `write_data` (`mod.rs:789-822`) calls `set_compression` (`:811`). `write_strip` therefore never compresses, while the Deflate tag still says 8 (`tags.rs:277`). Measured: a two-page RGB8 document (37×23 and 5×9) is 3101 bytes as stream-plus-Deflate and 3000 as whole-page (scratch `out/c-rgb8-stream.tif`, `out/c-rgb8-whole.tif`). The stream file is the uncompressed size plus its directory.

Consequence: with `tiff`, Deflate output needs the whole page in memory (`write_data`), so encoder memory is the page's raw size. Uncompressed output can stream, with strips of about 1 MB (`mod.rs:670-671`, `1_000_000` bytes per strip).

**Measured memory** (counting allocator around the encode call; counting sink, so output is not stored; the prototype figures are from the fixed build):

| Page (RGB8 unless noted) | `tiff` stream, uncompressed | `tiff` whole, uncompressed | `tiff` whole, Deflate | in-house, uncompressed | in-house, Deflate |
|---|---|---|---|---|---|
| 1000×10 | 63,104 | 33,818 | 385,166 | 60,032 | 373,614 |
| 1000×1000 | 2,050,912 | 4,195,362 | 4,546,734 | 1,044,064 | 2,341,646 |
| 1000×10000 | 2,051,136 | 33,555,822 | 33,907,086 | 1,044,512 | 2,342,126 |
| 100×20, Deflate | — | — | — | — | 277,614 |
| 1000×20, Deflate | — | — | — | — | 493,614 |
| 10000×20, Deflate | — | — | — | — | 2,293,614 |
| 3×3, 1 / 100 / 5000 pages, Deflate | 1050 flat (stream-plus-Deflate, invalid output) | — | — | 253,720 flat | — |
| RGBA16 65535×2, Deflate | — | — | — | 2,350,766 | — |

- `tiff`'s uncompressed stream figure (2 MB) includes the probe's two strip buffers (raw and a typed copy). The encoder copies nothing for `u8` and `u16` slices, which are borrowed (`tiff_value.rs:50-51`, `:68-77`). Its Deflate compressor state is about 0.35 MB (1000×10 whole: 385,166 − 33,818).
- The prototype's formula: about two strips of `STRIP_TARGET` (512 KiB, the IR band size), plus compressor state (about 0.35 MB, Deflate only), plus the output and 8 bytes per strip. The driver holds one copy of the strip; a production writer can reach about one strip.
- Maximum layout: 65535×65535×4 channels×2 bytes = 34.36 GB per page, never allocated. With `tiff` Deflate it would be the whole page, so the policy's pixel cap must bound `w*h*C*bytes` per page for TIFF. The prototype needs about two rows at 65535 wide (one RGBA16 row is 524,280 bytes) plus 8 bytes per strip: 65535 strips of one row each, 512 KiB of tables.

## Q5. Determinism, endianness, tags

- **Native versus wasm32 (`tiff` probe):** the 18-document fixture (8 layouts × {uncompressed, Deflate}, 3 pages each; two 3000×400 RGB8 documents over several strips) is byte-identical between the native x86_64 probe and the `wasm32-unknown-unknown` guest run under V8 (Node 26.14.0) with an empty import object (`IMPORTS 0`): 18 of 18 files, `cmp` 0 differing. Hashes: scratch `out/fixture-native.sha`, `out/fixture-wasm.sha`. This is little-endian only. wasmtime was not run (no CLI; GO-1).
- **Deflate determinism:** `miniz_oxide` is pure Rust; its adler32 is exact integer arithmetic whether SIMD or scalar. The Deflate fixtures match across both hosts.
- **Tags `tiff` writes by default** (`mod.rs:677-698` and `:875-909`): 256 ImageWidth, 257 ImageLength, 258 BitsPerSample, 259 Compression, 262 PhotometricInterpretation, 273 StripOffsets, 277 SamplesPerPixel, 278 RowsPerStrip, 279 StripByteCounts, 282 XResolution (1/1), 283 YResolution (1/1), 296 ResolutionUnit (none), 317 Predictor (1), 339 SampleFormat; plus 338 ExtraSamples when alpha is declared. None is suppressible through the API. No Software, DateTime or Artist tag is written (`Artist` appears only in a doc example, `mod.rs:603`). Values are constants, so output carries no source metadata.
- libtiff prints `Unknown field with tag 317` on uncompressed `tiff`-crate files (`out/readers.log`). Harmless, but the writer cannot omit Predictor.
- **16-bit byte order:** the IR is little-endian (ADR-0002 decision 2). `tiff` reinterprets the sample slice as bytes (bytecast), so big-endian builds would need its BE path, which is not tested.

## Q6. Independent-reader checks

Readers: tifffile 2026.11.26 (pure Python, no C TIFF library); Pillow 13.0.0 (its wheels bundle libtiff 4.7.2); numpy 2.5.5 (scripts run with `uv run --no-project`); ImageMagick 7.1.1-43 Q16 with LIBTIFF 4.7.0 (system). `tiffinfo`, `tiffcp` and `tiffdump` are not installed; ImageMagick stands in for the libtiff command line. ImageMagick has no raw map for gray-alpha, so those pages are exported as RGBA with gray replicated, and compared with the same transform of the expected samples.

The probe and the prototype write the exact little-endian sample bytes they encoded (`expected_raw`) and a manifest; the readers compare every page.

| Fixture | tifffile (pages exact) | Pillow | libtiff (ImageMagick) |
|---|---|---|---|
| `tiff` uncompressed (8 layouts, 24 pages) | 24/24 | gray8, gray-alpha8, RGB8, RGBA8, gray16 exact; RGB16 and RGBA16 **not exact** (8-bit values); gray-alpha16 **cannot be opened** | 24/24 |
| `tiff` whole-page Deflate | 24/24 | same as uncompressed | 24/24 |
| `tiff` BigTIFF uncompressed | 24/24 | same as uncompressed | 24/24 |
| `tiff` stream-plus-Deflate | **fails** (`incorrect header check`) | **fails** (`decoder error -2`) | **fails** (`Decoding error at scanline 0`) |
| Prototype: 16 layout files (8 layouts × uncompressed, Deflate), **48 pages** | 48/48 pages (16 of 16 files) | exact on 10 files (8-bit and gray16); RGB16 and RGBA16 (4 files) not exact; gray-alpha16 (2 files) cannot be opened | 48/48 pages |
| Prototype: 2 multi-strip files (`strips-rgb8`, 2 pages; `strips-rgba16`, 1 page) | 3/3 pages | RGB8 2/2; RGBA16 0/1 | not run |
| Prototype: 5000-page files (`many-gray8`, `many-rgba8-defl`) | 10000/10000 pages | 10000/10000 pages | 5000 pages counted (`identify`) |

Pillow's 16-bit RGB and RGBA results do not reflect the writer: tifffile and libtiff are exact for the same bytes. Pillow is not an exactness oracle for those layouts and must not be one in tests.

- **Alpha:** both writers declare unassociated (straight) alpha with ExtraSamples = 2 (`tiff`: `extra_samples`, `mod.rs:718-733`; prototype: tag 338). ADR-0002 decision 2 says alpha is straight. Do not use `tiff`'s `RGBA8` colour type for alpha: it declares four samples with no ExtraSamples tag (`colortype.rs:210-213`). Use `RGB8` plus `extra_samples`, as the probe does.
- **Photometric:** gray = 1 (MinIsBlack), RGB = 2, both writers. `tiff` has no gray-alpha colour type; `Gray8` plus `extra_samples` is the route.

## Q7. In-house baseline writer

**What was built (scratch, not committed):** `tiffwriter` (the library alone, `src/lib.rs`, 291 lines with docs; `#![forbid(unsafe_code)]` at line 5) and `inhouse` (driver with the probe's sample generator, a counting allocator, the fixture writers and the hostile `case` mode). The writer:

- classic TIFF, little-endian (`II`, 42), header patched once; one IFD per page, chained by patching the previous next-field;
- strips of `STRIP_TARGET` = 512 KiB (whole rows, at least one row); each strip compressed on its own with `miniz_oxide::deflate::compress_to_vec_zlib(&buf, 6)` (`miniz_oxide-0.9.1/src/deflate/mod.rs:143`) for Adobe Deflate (tag value 8), or written raw;
- tags 256, 257, 258 (one value per channel), 259, 262, 273, 277, 278, 279, and 338 for alpha (unassociated). No Predictor, resolution, SampleFormat or metadata tags;
- byte order: every integer is written with `to_le_bytes`; row bytes are copied unchanged. The writer has no `to_ne_bytes`, no `transmute` and no raw-pointer cast (`grep`). The caller supplies little-endian samples (the IR contract), which is the big-endian argument (GO-2);
- typed refusals before any write: `Spec` for sides outside 1..=65535 or a layout outside 1–4 channels of 8 or 16 bits; `Rows` for a row slice that is not whole rows or a page short of its height; `TooLarge` for an offset or count above 32 bits.

**Zero-height fix.** Before the fix, `begin_page` accepted a zero side, and `end_page` wrote an IFD with no strips (an invalid file). The writer now refuses it with `Spec` at `begin_page`. Which layer owns the invariant: the IR verifier (sides `1..=65_535` and the closed layout table, ADR-0002 decisions 2 and 8). The writer's check is a second refusal, not a second policy. The fixtures were regenerated and re-checked (Q6: unchanged results).

**Bug found and fixed earlier:** the first version stored any two-value SHORT array out of line. A value that fits in four bytes must be stored inline (count × size ≤ 4), packed (`524296` = `0x00080008` in the `tiff` file for BitsPerSample [8,8]). The first version gave tifffile `BitsPerSample = (1710, 0)`; libtiff said `Cannot handle different values per sample`. Fixed.

**Small hostile matrix** (`inhouse case`, release profile, `overflow-checks = true`, one process per case, counting sink):

| Group | Cases | Result |
|---|---|---|
| A: sizes 1×65535, 65535×1, 3×5, 257×3, 1×1, 2×2 × 8 layouts × {uncompressed, Deflate}, one page | 96 | 96 ok |
| B: 2, 100, 5000 pages (3×5 gray8 Deflate; 3×5 RGBA16 uncompressed) | 6 | 6 ok |
| C: short buffers, 3 layouts × sizes 3×5 and 1×65535 × {last row missing, one byte short in the first push} | 12 | 12 typed `Rows` errors |
| D: zero sides (0×5, 5×0, 0×0), out of range (65536×1, 1×65536), layouts (0 channels, 5 channels, 4 bits, 32 bits) | 9 | 9 typed `Spec` errors |
| **Total** | **123** | **102 ok, 21 typed errors, 0 panics** |

Output of the matrix: scratch `out/hostile-inhouse.tsv`. This is the only hostile run of the prototype. It is not a fuzz run; "no panic path" is also a claim from reading the write path, and the matrix agrees with it.

**Forbid gate.** `cargo-geiger 0.14.0 geiger --forbid-only` checks the entry point of every crate in the tree without building. The gate script exits 1 on any crate that lacks `forbid(unsafe_code)`:
- `tiffwriter` tree: `tiffwriter` (`:)`), `miniz_oxide` 0.9.1 (`:)`), `adler2` 2.0.1 (`:)`). PASS.
- `tiff` deflate tree (negative control): `tiff`, `flate2`, `crc32fast`, `half`, `zerocopy`, `zerocopy-derive`, `simd-adler32`, `quick-error` are `?`. FAIL.
This is a tool check, not yet wired into `make`; it is TC3's proposed gate.

**Dependency tree:** `miniz_oxide` 0.9.1 (MIT OR Zlib OR Apache-2.0; `miniz_oxide-0.9.1/src/lib.rs:25`) and `adler2` 2.0.1 (0BSD OR MIT OR Apache-2.0; `adler2-2.0.1/src/lib.rs:16`). `miniz_oxide`'s default features do not enable `simd`, so `simd-adler32` is absent. `cargo build --release --lib --target wasm32-unknown-unknown` succeeds for `tiffwriter` (not executed under any wasm runtime).

**Size estimate (production):** the writer about 300 lines with docs, plus its validation about 40; tests in the story-bound style about 200. The `tiff` encoder itself is about 2,900 lines including its tests (`encoder/mod.rs` 1,150; `tiff_value.rs` 687; `colortype.rs` 353; `writer.rs` 253; compression modules about 430).

**Simpler and safer than `tiff`?** For this policy, yes. It needs only the tags the output needs, streams per strip (the path `tiff` cannot compress), has no unsafe in its tree, and needs one compression call. It gives up BigTIFF, tiles, predictors, LZW, PackBits, floating point and other colour types, none of which ADR-0002 uses. Its risk is the format code, which the readers check.

**Minimal tag list for the production writer:** 256 ImageWidth LONG; 257 ImageLength LONG; 258 BitsPerSample SHORT × channels (`8` or `16` repeated); 259 Compression SHORT (1 or 8); 262 PhotometricInterpretation SHORT (1 gray, 2 RGB); 273 StripOffsets LONG × strips; 277 SamplesPerPixel SHORT; 278 RowsPerStrip LONG; 279 StripByteCounts LONG × strips; 338 ExtraSamples SHORT = 2, alpha only. Stored inline when the value fits in four bytes, packed; out of line behind a 2-byte-aligned offset otherwise.

## Q8. Verdict, conditions, amendments

### Conditions for the in-house writer (go-with-conditions)

- **TC1 Scope.** Classic TIFF only (no BigTIFF, tiles, predictor, LZW or PackBits); little-endian; strips; uncompressed or Adobe Deflate (tag 8); one layout per document (ADR-0002 decision 1).
- **TC2 Dependencies.** `miniz_oxide` =0.9.1 with default features (no `simd`) and its transitive `adler2` =2.0.1, vendored, with the `.crate` SHA-256 from the lock: `miniz_oxide` 0.9.1 `b63fbc4a50860e98e7b2aa7804ded1db5cbc3aff9193adaff57a6931bf7c4b4c`; `adler2` 2.0.1 `320119579fcad9c21884f5c4861d16174d0e06250625266f50fe6898340abefa`. `cargo deny` licence and source check.
- **TC3 Forbid gate.** `#![forbid(unsafe_code)]` in the writer crate and every crate of its tree, checked by the compiler for each crate that declares it, and by the gate (`cargo-geiger --forbid-only`, fails on any crate without it; PASS on the writer tree, FAIL on the `tiff` tree). Wire it as a `make` target. No `build.rs` and no proc-macro in the tree.
- **TC4 Output rules.** The tag set of Q7 and nothing else; little-endian by construction (`to_le_bytes`, no transmute); no timestamps, Software, Artist or other metadata; offsets and counts above 32 bits refused as in TC5.
- **TC5 Size ceiling.** Two numbers the owner sets: `max_pixels` (per page, OD-5) and `max_output_bytes` (at most 4 GiB minus 1 MiB, checked when the policy is loaded, before any encoding). A refusal the host returns when the writer reports `TooLarge` or the total passes the limit: stable code `output-too-large`, key `max_output_bytes`, the limit (the configured value) and the value (bytes written when refused). The upstream text (`file offset exceeds 4 GiB`, `size limits exceeded`) is never surfaced. No input bytes appear in the message. The `TooLarge` check is the backstop, not the rule.
- **TC6 Streaming and memory.** Each strip compressed on its own; no page buffer; strip target equal to the IR band size (512 KiB). Memory: about two strips plus compressor state (about 0.35 MB, Deflate only), measured with the counting allocator on small sizes.
- **TC7 Input checks.** Zero or out-of-range sides and layouts outside the table refused before any write (`Spec`, implemented and matrix-tested in the prototype). The IR verifier owns the invariant; the writer's check is the second layer. Never panic on IR-derived values; the production writer keeps every path typed.
- **TC8 Tests (story-bound, real pipeline).** Round trip of every layout × {uncompressed, Deflate} × {1, several} pages, checked by tifffile and libtiff (ImageMagick, or a dev-only libtiff harness); Pillow is not an oracle for 16-bit RGB or RGBA. Required: the 5000-page chain and a multi-strip page. **Metadata-allowlist differential test:** the allowlist is the TC4 tag set (`256, 257, 258, 259, 262, 273, 277, 278, 279`, plus `338` with alpha). The test parses every IFD of every output and fails on any other tag ID, any missing listed tag, or any Software, DateTime or Artist entry. Byte identity of the fixture between native and wasm32 runs in the same suite.
- **TC9 Fuzz.** One cargo-fuzz target that drives the writer with IR-shaped input (band frames, page headers, layouts, page counts). Assert: no panic, only typed errors, and every accepted document reads back in tifffile. Run once at the epic gate (AGENTS rule 2).
- **TC10 Policy.** `output_format = "tiff"` stays `output-not-available` (with `allowed` empty for TIFF) until TC1 to TC9 and GO-1 and GO-2 pass; `kind = "pages"` is refused with it, as ADR-0002 decision 6 says.

**GO conditions (required before the verdict becomes go):**
- **GO-1:** wasmtime run of the writer's wasm32 build, with the Rust host and with wasmtime-py: the 18-document (or the same) fixture hashes equal the native ones. The prototype was run under V8 only for the `tiff` guest; the prototype's wasm was not run.
- **GO-2:** big-endian run (cross target, for example `powerpc64-unknown-linux-gnu` under QEMU) with output bytes identical to little-endian output. The argument: integers are written with `to_le_bytes`, row bytes are copied unchanged, and there is no transmute or native-endian write; the caller must pass little-endian samples (ADR-0002 decision 2). Not run.

### CVE corpus coverage (for cve-lab; FOLLOWUP, not in this PR)

Entries are inert (structure and an inert canary, AGENTS rule 9), opened only by `make cve`, and the outcome is `Rejected` or `Disarmed`. None exists today.

| Class | Entry needed (`corpus/tiff-encoder/<id>/`) | Expected outcome | Status |
|---|---|---|---|
| Stream-plus-Deflate written raw under the Deflate tag | `raw-under-deflate/`: IR-driven multi-strip page through the strip API | `Disarmed`: the writer never emits it; read-back exact | missing |
| Short pixel buffer (pixels, not samples) | `short-buffer/`: band frames one byte short | `Rejected` (verifier: derived `Rows` length, `invalid-ir`); writer `Rows` as second layer | missing |
| Classic 4 GiB offset overflow | `offset-4gib/`: declared sizes above the cap | `Rejected` (`output-too-large`, TC5) | missing |
| Zero-size page | `zero-side/`: width 0 and height 0 frames | `Rejected` (verifier, `invalid-ir`); writer `Spec` as backstop | missing |
| Multi-page IFD chain | `pages-5000/`: 5000 one-strip pages | `Disarmed`: read-back exact in two readers | missing |
| Tag or metadata outside the allowlist | `extra-tag/`: a request for a tag outside the TC4 list | `Disarmed`: the writer has no such API; TC8 fails on any extra tag | missing |

### Conditions if the owner keeps `tiff` (not recommended)

It needs: a fork or wrapper that compresses per strip (because `write_strip` does not); a pixel-length check before `write_data` (`mod.rs:801`); a decision on `half` and `zerocopy` (they cannot be removed without a fork); ADRs for `tiff` bytecast, `flate2`, `simd-adler32`, `crc32fast`, `half` and `zerocopy`; a byte-order rule for big-endian hosts; and the Deflate memory of the whole page under the pixel cap.

### Proposed amendment to ADR-0002 (for the lead to apply; not edited here)

**Encoder table, TIFF row** (replaces the row at ADR-0002 line 78):

```text
| TIFF encode, multi-page, uncompressed or Adobe Deflate (**trust gate pending**) | in-house baseline writer (classic TIFF, little-endian, strips, Adobe Deflate 8), `forbid(unsafe_code)`; Deflate through `miniz_oxide` 0.9.1 (default features) and `adler2` 2.0.1, both `forbid(unsafe_code)`; candidate `tiff` 0.11.3 rejected (note 2026-12-06-tiff-encoder-trust-gate) | MIT (own); MIT OR Zlib OR Apache-2.0; 0BSD OR MIT OR Apache-2.0 | Rust; `forbid(unsafe_code)` in every crate of the tree |
```

**Closing sentence of decision 7** (replaces the sentence that begins "**TIFF output ships only when one TIFF candidate passes"):

```text
**TIFF output ships only when the in-house baseline writer passes the same gates**: the forbid gate over its whole tree (every crate declares `forbid(unsafe_code)`), a vendored review of `miniz_oxide` 0.9.1 and `adler2` 2.0.1, an IR-fed fuzz target that feeds multi-page and every-layout input, the metadata-allowlist and cross-host byte-identity tests (little-endian and big-endian), and a round-trip of every layout (uncompressed and Deflate) and a multi-page document through two independent readers in tests; `tiff` 0.11.3 is rejected. Until then `output_format = "tiff"` is `output-not-available`, so every `kind = "pages"` alternative, and with it every multi-page input, is refused.
```

### Proposed ADRs for unsafe-bearing dependencies

None. The recommended tree contains no unsafe-bearing dependency, so no ADR is kept. Under the owner's alternative (`tiff`), the ADRs required would be: `tiff` (bytecast, 20 expansions on the encode path), `flate2` (`ffi/mod.rs:9`, `mem.rs:388`, `mem.rs:647`), `simd-adler32` (native SIMD), `crc32fast` (arch SIMD), `half` (`vec.rs:134,170,210`) and `zerocopy` (compiled; not on the encode path).

## OWNER_DECISIONS

- **OD-T1 (recommend yes).** Replace the `tiff` 0.11.3 candidate with the in-house baseline writer. The alternative is `tiff` with the conditions in Q8, which needs six unsafe ADRs and a patched Deflate path.
- **OD-T2 (recommend classic, 4 GiB ceiling).** The owner sets two numbers: `max_pixels` (per page, OD-5) and `max_output_bytes` (at most 4 GiB minus 1 MiB, TC5). BigTIFF would add reader variance, eight-byte offsets and a second test matrix; not recommended now.
- **OD-T3 (recommend no).** Whether a C TIFF encoder (libtiff) may be considered. ADR-0002 §7 (Rust-only encoders, owner decision #112) is the current rule, and this note assumes it. The worktree charter now allows C codecs in WASM "on merit" (owner decision on #3); the owner confirms which rule governs encoders. CVE-2026-128067 (libtiff save path, awaiting analysis) is the attack class at issue.
- **OD-T4 (informational).** Pillow is not an exactness oracle for 16-bit RGB or RGBA TIFF, and cannot open 16-bit gray-alpha. Tests use tifffile and libtiff. No owner action unless Pillow is wanted as a user-facing reader.

## Open questions and not measured

- **wasmtime:** not run (no CLI; crate build not done). GO-1.
- **Prototype under wasm:** `tiffwriter` built as an rlib only; not executed, so its import section is not checked.
- **Big-endian:** not built or tested for either writer. GO-2.
- **Fuzzing:** not run for either writer (no cargo-fuzz build). TC9 is specified, not executed.
- **Hostile matrix:** the prototype's 123-case matrix is small (Q7) and the `tiff` matrix was run once. Neither is a fuzz run.
- **Geiger:** cfg-blind and macro-blind; the wasm32 run gave host numbers. The `--forbid-only` gate does not depend on those counts.
- **libtiff:** via ImageMagick 7.1.1 (LIBTIFF 4.7.0); the libtiff command-line tools are not installed.
- **OSS-Fuzz** for `tiff` was not checked.

## Developer Experience Implications

- **Few words.** A developer asks for a multi-page output with `output_format = "tiff"`, or takes the default for `kind = "pages"`. Pages stream, so the writer needs no size word.
- **The numbers.** Two numbers may need setting: `max_pixels` (per page) and `max_output_bytes` (at most 4 GiB minus 1 MiB for TIFF, TC5). A refusal names the code `output-too-large`, the key `max_output_bytes`, the limit and the value, and never the input bytes or the upstream text.
- **Disarmed names its encoder.** A `Disarmed` result carries the encoder id and its pinned version (for TIFF: the writer crate version, `miniz_oxide` 0.9.1, `adler2` 2.0.1), because a fallback or a version change alters output bytes.
- **Defaults that make "any file in, a TIFF out" true.** Deflate per strip (zlib level 6); no metadata; constant tags; little-endian output, identical on x86_64 native and V8 for the 18-document fixture (big-endian pending GO-2); straight alpha declared (ADR-0002 decision 2) and never guessed.
- **What developers should not need to know.** Classic versus BigTIFF, Predictor, ExtraSamples, the 4 GiB offset rule and the strip size. They appear only in the refusal's limit, if at all.
- **Traps the API hides.** Pixel-count versus sample-count buffer checks, Deflate with strips, and Pillow's 16-bit limits. The writer takes the page's layout and rows, not a raw buffer, so these cannot be passed wrongly.

## Files

- This note; `docs/research/INDEX.md` (one line appended); `docs/knowledge/LESSONS.md` (section appended).
- Scratch (not committed): `<session scratchpad>/tiff147/` with `probe/`, `guest/`, `inhouse/`, `tiffwriter/`, `scripts/`, `out/`, `logs/`.

## Commands run (reproducibility)

`S=<session scratchpad>/tiff147`

```text
# resolution, sources, advisories
cargo fetch; cargo tree -e normal --prefix none --format '{p} | {l}' (probe, feat-none, feat-deflate, feat-default)
cargo tree -e normal --target wasm32-unknown-unknown --prefix none --format '{p} | {l}' (probe)
curl https://crates.io/api/v1/crates/<name>[/owners]           (generic User-Agent)
curl -X POST https://api.osv.dev/v1/query                      (11 packages, pinned versions)
curl https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2026-128067 (and CVE-2026-52491)
# builds (one at a time, -j 1, nice -n 19)
CARGO_BUILD_JOBS=1 cargo install cargo-geiger --version 0.14.0 --locked --root $S/tools -j 1
cargo build --release -j 1                                     (probe; inhouse; tiffwriter)
cargo build --release --target wasm32-unknown-unknown -j 1     (guest; tiffwriter)
# geiger
cargo-geiger geiger --output-format Ascii                      (feat-deflate; host and --target wasm32)
cargo-geiger geiger --forbid-only --output-format Ascii        (tiffwriter; feat-deflate negative control)
scripts/forbid_gate.sh <crate dir>                             (exit 1 on any ? row)
# runs
probe write --out count|mem|<file> --kind classic|big --deflate 0|1 --mode whole|stream|short --page WxH:layout:pattern [--repeat N]
scripts/run_matrix.sh                    -> out/matrix.tsv (567 cases)
scripts/run_readers.sh                   -> out/readers.log (tifffile, Pillow, identify)
scripts/libtiff_check.py                 -> out/libtiff-r.log (72/72), out/libtiff-ih.log (48/48)
scripts/read_check.py                    (tifffile + Pillow per file, uv run --no-project)
scripts/dump_tags.py                     (tifffile tag dump)
probe fixture --dir out/fixture-native; node scripts/wasm_fixture.mjs <guest.wasm> out/fixture-wasm
inhouse fixtures out/ih; inhouse mem <w> <h> <ch> <bits> <defl> <pages>; inhouse case <w> <h> <ch> <bits> <defl> <pages> <mode>
scripts/hostile_inhouse.sh               -> out/hostile-inhouse.tsv (123 cases)
scripts/recheck_ih.sh                    -> out/recheck-ih.tsv, out/libtiff-ih.log, out/mem-inhouse.tsv
uv run --no-project scripts/versions.py  (tifffile 2026.11.26, Pillow 13.0.0, numpy 2.5.5)
magick -version                          (ImageMagick 7.1.1-43 Q16, LIBTIFF 4.7.0)
```

## Sources

- `tiff-0.11.3`: `Cargo.toml:18,39-51,115-119`; `src/bytecast.rs:20-40`; `src/encoder/mod.rs:118-150,195-204,548-583,617-705,718-733,753-822,857-871,873-938,1057-1089`; `src/encoder/writer.rs:5-37,60-66,102-110`; `src/encoder/tiff_value.rs:42-51,68-77,103,260,368`; `src/encoder/colortype.rs:44-47,148-151,210-213`; `src/encoder/compression/deflate.rs:49-50`; `src/tags.rs:277,347-354`; `tests/fuzz_tests.rs:22-46`; `CHANGES.md:261`.
- `flate2-1.1.11`: `src/zio.rs:72,292-304`; `src/mem.rs:381-389,647-657`; `src/ffi/mod.rs:9-13,63-82`.
- `miniz_oxide-0.9.1`: `src/lib.rs:25`; `src/deflate/mod.rs:137-145`. `adler2-2.0.1`: `src/lib.rs:16`.
- `simd-adler32-0.3.10`: `src/imp/mod.rs:1-7`; `src/imp/sse2.rs:9`. `crc32fast-1.5.6`: `src/lib.rs:44`; `build.rs:1-17`. `half-2.7.1`: `src/binary16/arch.rs:5-8`; `src/vec.rs:134,170,210`; `Cargo.toml:113-119`. `zerocopy-0.8.66`: `build.rs`.
- Scratch outputs: `out/matrix.tsv`, `out/readers.log`, `out/libtiff-r.log`, `out/libtiff-ih.log`, `out/recheck-ih.tsv`, `out/hostile-inhouse.tsv`, `out/mem-inhouse.tsv`, `out/fixture-native.sha`, `out/fixture-wasm.sha`, `out/forbid-gate-tiff-negative.txt`.
- Context: [image-codecs](image-codecs.md) §5.1 (wasm32 execution method), §8; [2026-12-05-c-codecs-wasm](2026-12-05-c-codecs-wasm.md) (libtiff exclusion); [2026-12-06-encoder-trust-gate](2026-12-06-encoder-trust-gate.md) (shared table).
