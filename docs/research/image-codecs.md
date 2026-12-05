# Pure-Rust image codec survey (PNG, JPEG, GIF, WebP, BMP, baseline TIFF)
- Node: #16 - Author: researcher - Date: 2026-12-05
- Issue #60 (verification gaps): libwebp CVE status (6.1), the WebP memory model and `set_memory_limit` (4.1, 4.2), a wasm runtime run (5.1), and a rate-distortion sweep on real photos (7.5).
- Superseded in part by: [2026-12-05-c-codecs-wasm](2026-12-05-c-codecs-wasm.md) (C codecs in WASM; the 'owner decision: C code' rows no longer apply).

## TL;DR
- **Recommended (available, permissive, pure Rust):** PNG `png` 0.18.1; JPEG decode `jpeg-decoder` 0.3.2 (the only surveyed pure-Rust decoder with DCT scaling); GIF `gif` 0.14.2; BMP decode `tinybmp` 0.7.0 with an in-house writer; TIFF `tiff` 0.11.3 (baseline 1, 2, 32773); WebP decode `image-webp` 0.2.5 and its lossless encode (the lossy encoder choice is open, 7.4 and 7.5). JPEG encode `jpeg-encoder` 0.7.1 is an **owner decision** (IJG terms).
- **WebP lossy: YES, a pure-Rust lossy encoder exists today.** Seven permissive crates produced decodable lossy WebP in our probe (section 7). `image-webp` 0.2.5 is published from the image-rs GitHub organisation (`https://github.com/image-rs/image-webp`; individual maintainers unverified), and its lossy path shipped 2026-12-02. Its default is **lossless** (`use_lossy = false`, `image-webp-0.2.5/src/lossless/encoder/mod.rs:134`).
- **Lossy quality is open. The 7.4 recommendation of `image-webp` lossy is not supported by the measured curve (7.5).** On three real photos, at matched bitrate, `image-webp` 0.2.5 lossy gives 27.5 dB at 0.5 bpp and 30.1 dB at 1.0 bpp. `webp-lossy` 0.2.0 gives 32.0 and 35.3 dB, `webpkit` 0.1.0 30.1 and 33.3 dB, and libwebp C (reference) 31.8 and 35.2 dB. The owner decision on the WebP lossy encoder is open (OWNER_DECISIONS).
- **Scaled decode:** only JPEG, in pure Rust (`jpeg-decoder` `scale()`: native probe, 1.23 MiB at 1/8 vs 72.5 MiB full at 4096²; wasm32 figures are in 5.1). None of the three surveyed pure-Rust WebP decoders scales, and libwebp's scaling is applied after decoding (`decode.h:455`).
- **Lying headers (measured):** `zune-png`, `zune-jpeg` and `tiff` return `Err` on 65535² headers. `png` fails on truncated data (65535²) and hits its own limit (2^31−1×1). `jpeg-decoder` and `bmp` 0.5.0 **abort** the process (4 GiB and 6 GiB requests), as does `image` with `no_limits`. Guests must check dimensions after the header and before any decode.
   Under wasmtime with a 256 MiB memory cap and a fuel bound (5.1), the nine hostile headers give 5 `Err`, 2 panics (JPEG full decode of 65535²; BMP on wasm32), 1 allocation refused by the cap (WebP 16383² caller buffer) and 1 run to the fuel bound (JPEG scaled decode of 65535²). V8 ran four of the nine, with no memory cap and no fuel or deadline. The shared host layer must map any trap, panic or fuel exhaustion to a typed `Rejected` without echoing trap messages or backtrace text.
- **Copyleft (unavailable):** every LGPL/AGPL/CDDL crate found, including LibRaw and `zenwebp`. **C codecs (owner decision):** libwebp (`webp`, `libwebp-sys`) and mozjpeg. Both fail the `wasm32-unknown-unknown` build here.
- **CVE-2023-4863 is fixed in both vendored libwebp lines, as far as the fix goes** (6.1): `libwebp-sys` 0.14.5 `src/` is identical to upstream v1.6.0; `libwebp-sys` 0.9.6 contains all 16 fix hunks, and its other differences from v1.3.2 are not classified. Other libwebp CVEs were not surveyed.
- **Executed (5.1):** the six recommended decoders run as `wasm32-unknown-unknown` guests with no imports under wasmtime 51.0.1 and under V8 (Node v26.14.0), on real 4096² files. Linear-memory high-water: PNG 9.6 MiB (rows), JPEG 74.6 MiB full or 3.8 MiB at 1/8 scale, GIF 5.8 MiB (chunks), WebP 76 to 120 MiB, TIFF 97 MiB (one strip), BMP 49 MiB (input copy). The outputs of the PNG, lossless WebP and uncompressed TIFF decodes of the same pixels have the same fingerprint.
- **Owner decisions** (also listed in the report's `OWNER_DECISIONS` line): which WebP lossy encoder (`image-webp`'s lossy path is the weakest of the three pure-Rust WebP encoders swept, 7.5; the choice is among `webp-lossy`, `webpkit`, `image-webp` and C libwebp); lossy vs lossless WebP default; IJG terms for the JPEG encoder; RAW (no available decoder found).

## Survey summary (per format; decoder and encoder)

Availability key: **available** = permissive licence, no C, builds for wasm32; **flag: MPL-2.0 unmodified** (none encountered); **unavailable-copyleft**; **owner decision: C code**; **owner decision: IJG (non-copyleft, not on the allow-list)**.

| Format / role | Recommended | Licence (verified) | Availability | Scaled / streaming decode | Lying header (measured) | Alternatives (availability) |
|---|---|---|---|---|---|---|
| PNG decode | `png` 0.18.1 | MIT OR Apache-2.0 | available | streams rows (`next_row`): 0.28 MiB vs 64.3 MiB for a full `next_frame` at 4096²; no scaling | `Err` on truncated IDAT (65535², after 0 rows); `Err` limit on 2^31−1×1 | `zune-png` 0.5.2 (MIT OR Apache-2.0 OR Zlib; whole frame) |
| PNG encode | `png` 0.18.1 | MIT OR Apache-2.0 | available | streaming writer (`stream_writer`, `png-0.18.1/src/encoder.rs:1066`) | n/a | `lodepng` 3.12.2 (Zlib, C-port unsafe) |
| JPEG decode | `jpeg-decoder` 0.3.2 | MIT OR Apache-2.0 | available | **scales** 1/2, 1/4, 1/8 (`scale()`), native: 18.2 / 4.6 / 1.2 MiB vs 72.5 MiB full (wasm32 figures in 5.1); no row streaming; progressive keeps the whole coefficient image (49 MiB even at 1/8) | **abort** inside `decode()` (4 GiB request); the header was parsed first | `zune-jpeg` 0.5.15 (MIT OR Apache-2.0 OR Zlib; **no scaling**; `Err` at width > 16384) |
| JPEG encode | `jpeg-encoder` 0.7.1 | (MIT OR Apache-2.0) AND IJG | **owner decision: IJG** | whole image | n/a | `mozjpeg` 0.10.13 (IJG + C): owner decision: C code |
| GIF decode | `gif` 0.14.2 | MIT OR Apache-2.0 | available | **chunked** via `fill_buffer`: 0.10 MiB vs 16.0 MiB for `read_next_frame` (whole frame); no scaling | `Err` "Out of Memory" (fallible allocation; refused by our 4 GiB cap) | none |
| GIF encode | `gif` 0.14.2 | MIT OR Apache-2.0 | available | whole frame (`write_frame`) | n/a | none |
| WebP decode | `image-webp` 0.2.5 | MIT OR Apache-2.0 | available | **whole frame only** (no row API, no scaling); memory bound in section 4 | `Err` "Corrupt bitstream" after allocating a 1023.88 MiB decoder-internal buffer (w×h×4) at 16383² | `webpkit` 0.1.0 (lossless rows stream, lossy buffered); libwebp: owner decision: C code |
| WebP encode (lossy and lossless) | Recommended: `image-webp` 0.2.5 lossless; lossy encoder open (7.4, 7.5) | MIT OR Apache-2.0 | available (flag: lossy path is 3 days old) | whole frame | n/a | `webp-lossy` 0.2.0, `webpkit` 0.1.0, `tola-webp` 0.8.1, `oxideav-webp` 0.3.2 (flag: scaffold dependency); C libwebp: owner decision |
| BMP decode | `tinybmp` 0.7.0 | MIT OR Apache-2.0 | available | pixel iterator over the **whole input, resident in memory**; no scaling | `Err` UnexpectedEndOfFile, 28 B allocated (one hostile file tested; wasm32: trap, 5.1) | `bmp` 0.5.0 (MIT; **aborts** at a 6 GiB request); `image` BMP (soft limit 65535) |
| BMP encode | in-house writer (about 60 lines, no crate) | n/a | available | row at a time by design | n/a | `bmp` 0.5.0 (MIT; last release 2019-08-16) |
| TIFF decode (baseline 1, 2, 32773) | `tiff` 0.11.3 | MIT | available | **per strip** (`read_chunk`): 0.19 MiB vs 48.0 MiB for `read_image`, for multi-strip files only (a Pillow-written TIFF is one strip, 5.1); tiles via `chunk_dimensions` | `Err` "decoder limits exceeded" before allocation | none |
| TIFF encode (baseline 1, 32773) | `tiff` 0.11.3 | MIT | available | per strip (`write_strip`) | n/a | none |

Note: `tiff`'s CCITT support (compression 2) comes through a `fax` 0.2.x dependency (`tiff-0.11.3/Cargo.toml:110-113`, `fax34` = package `fax`, requirement `0.2.6`). The standalone `fax` 0.3.0 crate is listed separately in section 9. `tiff`'s default feature `jpeg` pulls `zune-jpeg` into the guest; the recommended build disables it (section 8).

## Developer Experience Implications
- **Fewest words per format.** PNG, TIFF and BMP need no size word: they stream, and cost is bounded by one row, strip or the input resident in memory. GIF needs no size word only on the chunked `fill_buffer` path; on the `read_next_frame` path it allocates width × height bytes per frame and the policy must supply a memory limit (`gif`'s default is `MemoryLimit::Unlimited`). JPEG needs one word, the target size: `--max-dimensions 512x512` lets `jpeg-decoder` pick 1/8 DCT scaling, which costs 3.75 MiB against 74.6 MiB in wasm32 (5.1; native probe: 1.2 against 72.5 MiB). WebP needs a size bound, because it decodes whole frames. Its cap is in pixels: at the 10.5 B/px worst case (lossy with alpha), a 256 MiB guest ceiling admits about 25.6 Mpx (about 5000²); a 4096² lossy RGB file needs 73.6 MiB counted (section 4.1 gives the per-case coefficients and their checks).
- **Safest defaults that make "any file in, something that fits out" true.** (1) Read the header, check dimensions and bytes against policy, and only then decode. (2) Never call `image` with `Limits::no_limits()`: it aborts on a 65535² PNG (measured). (3) Select the decoder by declared format, not by sniffing content. (4) Pass the **target** size, not the cap, to the JPEG scaler. (5) Bound time as well as memory: a 1/8-scaled JPEG of a lying 65535² header ran to the fuel bound at 197 MiB (5.1). Set fuel or a wall-clock limit, and map a trap to a typed rejection.
- **What a developer should not have to know.** That `image-webp` encodes lossless unless `use_lossy` is set, that `zune-jpeg` cannot scale, that `tiff` decodes JPEG-in-TIFF by default, and that the lossy WebP quality number is not calibrated across encoders (7.3, 7.5). At nominal quality 10, the same quality word gives about 22 dB from `image-webp` and about 29 dB from `webp-lossy`.
- **Output format default.** Lossy WebP was the only WebP default measured in the earlier survey (126 KB for the 4096² synthetic input, against 23.7 MB lossless). On real photos (7.5), `image-webp`'s lossy path gives 27.5 dB at 0.5 bpp, where `webp-lossy` gives 32.0 dB. The lossy-or-lossless question and the choice of lossy encoder are both open (owner decisions, 7.4 and OWNER_DECISIONS). JPEG output is measured on the 7.5 curve; PNG output size is not measured.

## Technical Findings

### 1. Method, scope and reproducibility
- **Reproducibility:** the probe (`codec-probe`) and its helper crates are **not committed**. A reader cannot reproduce the numbers below from the repository. They were produced in the researcher's scratch directory (`scratchpad/codecs/`, outside the repo), with the commands listed below. Each run is one process; the probe's source, pinned versions and outputs stay in that directory. Commands run: `cargo build --release` (probe crate; pinned versions in its `Cargo.toml`); `codec-probe hostile <case> <file>` (30 cases, one per process); `codec-probe encode <case>` (10 cases) and `probe-tola` (separate crate, pins `image-webp` 0.2.4); `codec-probe gen <png|jpeg|jpeg-progressive|gif|tiff|webp-lossy> <out>`; `codec-probe decode <case> <file>` (png-stream, png-full, jpeg-full, jpeg-scale2/4/8, jpeg-prog variants, zune-jpeg-full, tiff-full, tiff-strips, gif-full, gif-chunks) and `codec-probe decode webp-internal <file>`; `cargo build --target wasm32-unknown-unknown --workspace` (`--keep-going` or with `--exclude` for the C members) in the two WASM probe workspaces; `cargo geiger --output-format Ascii` per member (cargo-geiger 0.14.0); `cargo tree -e normal --target wasm32-unknown-unknown --prefix none --format '{p} | {l}'` for the licence trees; the inert hostile inputs from a `uv run` generator script and its control fix-up; `make docs-check`.
- Crate metadata: crates.io API (`https://crates.io/api/v1/crates/<name>`, queried 2026-12-05). Sources: the `.crate` tarballs from `https://static.crates.io/crates/<name>/<name>-<ver>.crate`, read directly. Licences are taken from each tarball's `Cargo.toml` unless marked otherwise.
- Advisories: RustSec `advisory-db` at commit `7720381ba9643c278c87f0a39c94c5e129d1522d` (2026-12-05), cross-checked with OSV (`https://api.osv.dev/v1/query`, ecosystem `crates.io`).
- Unsafe counts: own-crate counts by `grep` on non-comment, non-test source (method stated per row). Transitive counts by `cargo-geiger` 0.14.0 on each `wasm32` member (`cargo geiger --output-format Ascii`).
- Probe inputs: a 4096×4096 RGBA synthetic image (deterministic gradients plus ±8 texture noise; smooth, so sizes are optimistic). Hostile files are inert headers with a truncated body, generated by a `uv run` script. Each case runs in its own process; a counting global allocator refuses any allocation that takes live bytes past 4 GiB, which emulates wasm32's linear-memory ceiling. This emulation is not a wasm runtime.
- WASM: `cargo build --target wasm32-unknown-unknown` on one member per candidate (build only). Execution in a real runtime is in section 5.1.
- **Scratch reproduction (issue #60), not committed.** Root: the researcher's session scratch directory (`scratchpad/`, outside the repository; the absolute path is not recorded). Workspace `ws/` (pins as in section 5, plus `wasmtime = "=51.0.1"`, `anyhow`, `tinybmp`, `embedded-graphics = "=0.8.2"`): member `wprobe` (image-webp 0.2.5 memory probe: `encode-lossy`, `decode <file> [limit] [meta]`, `bmp`), `encsweep` (lossy encoders at q=10,25,40,55,70,85,95: `encsweep <raw_rgb> <w> <h> <outdir> <stem> <qs>`), `host` (wasmtime runner: `host <guest.wasm> <input> <tw> <th> <cap_mib>`), `guest` (one decoder per module via `--no-default-features --features {png,jpeg,gif,webp,bmp,tiff}`, built with `cargo build --release --target wasm32-unknown-unknown`). `CARGO_TARGET_DIR=<root>/target`, release profile. Scripts (uv, PEP 723): `scripts/get_photos.py`, `make_inputs.py`, `make_big.py`, `measure_rd.py` (Pillow decode, PSNR, SSIM via scikit-image), `matched_rate.py`, `wasm_node.mjs` (V8). Outputs: `rd/` (RD sweep), `big/` (16383² and 4096² WebP), `wasm-run.log`, `inputs/`, `hostile/` (copied from the earlier probe's inert headers).
- **Changes from the earlier survey** (kept so a reader can see what moved):
  - The 1.07 GB allocation first reported as the WebP **caller** buffer is the decoder's own working buffer. The caller buffer at 16383² is 3 bytes per pixel (767.91 MiB), because the file has no alpha flag (section 4).
  - The `libwebp-sys` 0.9.6 tree is a post-1.3.1 snapshot, not v1.3.1 as its README and `configure.ac` say (6.1).
  - `gif` 0.14.2 with `default-features = false` does not compile its decoder API; `features = ["std"]` is required. No dependency is added: the tree is still `weezl` only.
  - The WebP memory formula is no longer "two points". It now has one lossy fit point, one lossless and one alpha point, and one out-of-sample lossy total (4.1).
  - The WebP lossy recommendation of 7.4 is not supported by the 7.5 curve.
  - The libwebp status is "CVE-2023-4863 fix present" (6.1), not "patched" without qualification. The 0.9.6 tree was not compared hunk by hunk beyond the fix.
  - The 4.1 model columns use one consistent base (caller plus internal, file excluded). The first version mixed bases.

### 2. Licence and availability rules applied
- Owner rule: copyleft (GPL, LGPL, AGPL, CDDL, including static LGPL) is **unavailable**; MPL-2.0 is flagged as unmodified only; C code is an owner decision.
- Licence expressions were read from tarballs. Dependency licences are the normal-edge trees for `wasm32-unknown-unknown` with the recommended feature sets (section 8).

### 3. Hostile-header probe (allocation on lying headers)
Commands (`codec-probe hostile <case> <file>`, one process per line; inputs are the inert files from the generator):

```text
png  png_hostile_65535x65535.png   -> Err "IDAT or fDAT chunk does not have enough data" after 0 rows; peak_extra 0.39 MiB; max request 0.25 MiB
png  png_hostile_2pow31m1x1.png    -> Err "limits are exceeded" (png's 64 MiB default Limits); peak_extra 0.14 MiB
zune-png  png_hostile_65535x65535  -> Err "Image width 65535, larger than maximum configured width 16384"
image (default Limits) png 65535   -> Err "Memory limit exceeded" (default max_alloc 512 MiB)
image (no_limits) png 65535        -> ABORT (exit 134): "memory allocation of 17179344900 bytes failed"
gif  gif_hostile_65535x65535.gif   -> Err "Out of Memory"; peak_extra 0.04 MiB (17.2 GB frame refused by our cap; gif allocates fallibly)
bmp  bmp_hostile_2pow31m1.bmp      -> ABORT (exit 134): "memory allocation of 6442450944 bytes failed"
tinybmp  same file                 -> Err UnexpectedEndOfFile; peak_extra 28 B
image bmp same file                -> Err "Image too large ... soft limit of 65535"
tiff tiff_hostile_65535x65535.tif  -> Err "decoder limits exceeded" (read_image and read_chunk); peak_extra 1.6 KB
tiff strip bytecount 2^31-1        -> Err "decoder limits exceeded"; peak_extra 1.9 KB
webp webp_hostile_16383x16383.webp -> Err "Corrupt bitstream"; total peak_extra 1.88 GB (see the split in section 4)
image bmp / webp default limits    -> Err "Memory limit exceeded" before allocation
jpeg-decoder jpeg_hostile_65535x65535.jpg -> phase=header OK; ABORT (exit 134) inside decode(): "memory allocation of 4294967296 bytes failed"
zune-jpeg jpeg_hostile_65535x65535.jpg    -> Err "Image width 65535 greater than width limit 16384"
controls (valid tiny files): png 8x8 ok rows=8; gif 1x1 ok; bmp 1x1 ok; tiff 4x4 ok; jpeg 8x8 ok bytes=192
```

Reading: what was measured is that **the 65535² PNG failed on truncated data after 0 rows** (no frame-sized request was made, because `next_row` streams), and only the 2^31−1×1 PNG hit a limit. png's 64 MiB default does **not** bound a frame-sized buffer: `next_frame` needs a caller buffer of width × height × bytes per pixel (not run at 65535²; 64 MiB at 4096² measured). The guest must still check dimensions before any decode. The process abort is the failure mode to design around: a wasm32 guest would trap, and the host would see the failure only after the allocation attempt.

### 4. Scaled and streaming decode; WebP memory bound (measured on 4096×4096 unless marked)
Commands (`codec-probe gen <png|jpeg|jpeg-progressive|gif|tiff|webp-lossy> <out>` then `codec-probe decode <case> <file>`; `codec-probe decode webp-internal <file>` allocates the caller buffer before the stats reset):

```text
png-stream        ok rows=4096                          peak_extra 0.28 MiB  max_request 0.12 MiB  VmHWM 23.7 MB
png-full          ok 4096x4096  (next_frame, caller buf) peak_extra 64.27 MiB max_request 64.00 MiB VmHWM 89.3 MB
jpeg-full         ok full bytes=50331648  (jpeg-decoder)  peak_extra 72.50 MiB max_request 48.00 MiB
jpeg-scale2       ok 2048x2048 bytes=12582912            peak_extra 18.15 MiB max_request 12.00 MiB
jpeg-scale4       ok 1024x1024 bytes=3145728             peak_extra 4.63 MiB  max_request 3.00 MiB
jpeg-scale8       ok 512x512   bytes=786432              peak_extra 1.23 MiB  max_request 0.75 MiB  32 ms
zune-jpeg-full    ok full bytes=50331648                 peak_extra 48.66 MiB max_request 48.00 MiB (no scale API)
jpeg-prog-full    ok full bytes=50331648  (progressive)   peak_extra 120.37 MiB max_request 48.00 MiB
jpeg-prog-scale8  ok 512x512 bytes=786432 (progressive)    peak_extra 49.22 MiB max_request 32.00 MiB  (32 MiB = one i16 luma coefficient plane)
tiff-full         ok full-frame                          peak_extra 48.01 MiB max_request 48.00 MiB
tiff-strips       ok strips=256 chunks_read=256 (16-row) peak_extra 0.19 MiB max_request 0.19 MiB
gif-full          ok whole-frame bytes=16777216          peak_extra 16.04 MiB max_request 16.00 MiB
gif-chunks        ok frame_bytes=16777216 full_chunks=256 peak_extra 0.10 MiB max_request 0.06 MiB
webp-internal (valid lossy, RGBA input → VP8 with ALPH)  caller_buffer 64.00 MiB  decoder_internal_peak 104.00 MiB (822 allocs)  394 ms
webp-internal (hostile 16383² VP8L, no alpha flag)       caller_buffer 767.91 MiB (3 B/px)  decoder_internal_peak 1023.88 MiB (4 allocs; = 16383²×4 exactly)  Err "Corrupt bitstream"
```

**WebP working memory.** `image-webp` needs a caller buffer of `output_buffer_size()` = width × height × 3 (no alpha flag) or × 4 (alpha) (`decoder.rs:659-665`), and `read_image` allocates its own working buffer as well. Measured: the decoder-internal peak was 1.6× the caller buffer on a valid 4096² lossy file with alpha (104 MiB over 64 MiB), and exactly w × h × 4 before the error on the 16383² hostile VP8L file. Working memory is therefore **at least w × h × bytes-per-pixel plus decoder state**, measured at about 1.75× w × h × 4 at 16383² (1.88 GB total over 1.07 GB). Section 4.1 gives measured per-case values and states what they are checked against.

#### 4.1 WebP memory model (`image-webp` 0.2.5, native, fresh process per run)
Commands: `wprobe encode-lossy <raw> <w> <h> <q|ll> <out>` (RGB input gives no alpha, RGBA input gives alpha), then `wprobe decode <file>`. The probe's counting allocator counts requests from after the caller buffer is allocated (`internal`), and `total` is the caller buffer plus internal. VmHWM is the process RSS high-water mark, which is lower than the counted total for untouched zero pages and is not used for the fit.

| Case (file) | W×H | Mode | Caller buffer | Internal peak (allocs) | Counted total: caller + internal, file excluded | Model (P = W×H, bytes) | Error of model vs counted total |
|---|---|---|---|---|---|---|---|
| Lossy RGB q75, 4096² (`big/lossy4096.webp`, 0.30 MiB file) | 4096² | VP8 | 48.00 MiB (3 B/px) | 25.63 MiB (813; max request 16.00) | 73.63 MiB | 4.602 P = 73.63 MiB (coefficient taken from this point) | 0.0% (in sample) |
| Lossy RGB q75, 16383² (`big/lossy16383.webp`, 1.82 MiB file, encode 88 s) | 16383² | VP8 | 767.91 MiB | 406.87 MiB (3123; max 256.00) | 1174.78 MiB | 4.602 P = 1177.82 MiB (4096² coefficient, not refitted) | +0.3% (the only out-of-sample total) |
| Lossless RGB, 4096² (`big/ll4096.webp`, 6.92 MiB file) | 4096² | VP8L | 48.00 MiB | 64.01 MiB (38; max 64.00) | 112.01 MiB | 7 P = 112.00 MiB (internal 4 B/px) | 0.0% (in sample) |
| Lossy RGBA with an alpha ramp, 4096² (`big/lossy4096_alpha.webp`, 0.31 MiB file) | 4096² | VP8 + ALPH | 64.00 MiB (4 B/px) | 104.00 MiB (825; max 64.00) | 168.00 MiB | 10.5 P = 168.00 MiB (alpha 6.5 B/px) | 0.0% (in sample) |
| Lossless VP8L hostile header, 16383² (`hostile/webp_hostile_16383x16383.webp`, 26 B) | 16383² | VP8L | 767.91 MiB | 1023.88 MiB (2), then `Corrupt bitstream` | 1791.78 MiB (before the error) | 7 P = 1791.8 MiB | 0.0%; the 1023.88 MiB internal is 4 B/px, an out-of-sample check of the lossless internal coefficient |

The file column is excluded from every counted total. The probe's `total_peak_mib` field includes the file; the lossy rows here were recomputed without it.

- **What the model is fitted and checked on.** The lossy internal coefficient (1.59 to 1.60 B/px) comes from the 4096² point. The 16383² point is the only out-of-sample total check, and it agrees within 0.3%. The lossless internal coefficient (4 B/px) is confirmed by an allocation the hostile 16383² header makes before it fails, which is out of sample for the internal peak. The alpha coefficient (6.5 B/px) rests on one decode. All checks use one encoder (`image-webp`), one smooth synthetic image, and the default decode path.
- **Not covered by the model.** A hostile VP8L header can add Huffman group and colour-cache tables beyond the pixel buffers. These are not in the fit and were not measured separately. The model therefore bounds the honest cases only.
- **Dimension cap and enforced bound.** The memory cap in pixels is necessary but not sufficient. The bound that is actually enforced is the guest's memory ceiling: an allocation past it traps in the guest (5.1). The model is the sizing input for that ceiling.
- **Area-proportional, no target term.** `image-webp` has no scaled decode, so no target size reduces the peak. A policy in pixels N gives a memory budget of about `k·N` bytes, with k = 4.6 (lossy RGB), 7 (lossless RGB) and 10.5 (lossy alpha) as fitted above.
- Lossless RGBA (8 B/px predicted) and the animation path (`read_frame`) were not measured.
- Encode side (`encode-lossy` output, same host): lossy RGB 4096² peaked at 72.8 MiB counted, 16383² at 1156.3 MiB counted (VmHWM 1185040 kB); lossless 4096² at 120.0 MiB counted.

#### 4.2 Does `set_memory_limit` bound anything? (measured)
`image-webp` 0.2.5 stores the limit in one field (`decoder.rs:314`, `:554-556`); the only readers are the metadata chunk reads (`decoder.rs:644`, `:649`, `:654`, which call `read_chunk(…, self.memory_limit)`). The doc's "some allocations currently ignore this limit" is accurate and understates it: the pixel path ignores it.
- **Enforced (EXIF):** `wprobe decode lossy4096_exif2m.webp 1048576 meta` (2 MiB EXIF chunk): `exif_metadata` → `Err(Memory limit exceeded)`. Without a limit: `OK 2097152 bytes`.
- **Not enforced, measured with a 1 MiB limit:** lossy 4096² OK (25.63 MiB internal), lossy 16383² OK (406.87 MiB internal), lossless 4096² OK (64.01 MiB internal), hostile VP8L 16383² allocates 1023.88 MiB internal before `Err(Corrupt bitstream)`.
- The caller's output buffer is allocated by the caller, so no decoder limit applies to it. A host that sets `set_memory_limit` as its memory cap will be wrong by the full pixel working set.
- Consequence: the cap for WebP must be a dimension (or pixel) bound checked before `read_image`, and the policy must count the caller buffer and the internal working set (the 4.1 formula).

#### 4.3 Working sets and streaming by codec
Why the working sets differ (the guest's "minimum working set"):
- **PNG**: one decoded row plus inflate state. The measured peak barely depends on height; width sets the row size (16 KB per row at 4096 RGBA).
- **JPEG baseline**: the scaled output plus MCU-row state. At 1/8 the output is 768 KB and the peak 1.23 MiB.
- **JPEG progressive**: the whole coefficient image is kept (`jpeg-decoder` `decoder.rs:124`, `coefficients: Vec<Vec<i16>>`). Scaling does not reduce it: 49.2 MiB at 1/8 against 1.2 MiB for baseline (both native). This is the documented exception.
- **GIF**: one caller chunk (64 KiB here) plus the LZW dictionary; a whole-frame read costs width × height bytes at indexed depth.
- **TIFF**: one strip (rows per strip × width × samples) plus IFD state.
- **WebP (image-webp)**: caller buffer (3 or 4 B/px × w × h) plus decoder-internal working memory (measured above).
- **BMP (tinybmp)**: no pixel buffer; the whole input file is resident, so input size belongs in the resource model.

Which crates allocate width × height up front (evidence per crate):
- `image-webp` 0.2.5: caller buffer of the whole frame (`decoder.rs:659, 669`); internal 4 B/px for VP8L (measured, hostile file) and 1.59 B/px for VP8 lossy (section 4.1).
- `jpeg-decoder` 0.3.2: `decode()` returns `Vec<u8>` of the whole output (`decoder.rs:293`). Measured: 48 MiB at 4096²; the 65535² header aborts inside `decode()`.
- `zune-jpeg` 0.5.15: `decode()` returns `Vec<u8>` (`decoder.rs:215`). Measured 48 MiB at 4096².
- `tiff` 0.11.3: `read_image()` (`decoder/mod.rs:1409`) allocates the whole frame. Measured 48 MiB at 4096².
- `gif` 0.14.2: `read_next_frame()` allocates the whole frame. Measured 16 MiB at 4096² (indexed).
- `png` 0.18.1: `next_frame(buf)` needs a caller buffer of the whole frame (measured 64 MiB at 4096²). `next_row` does not.
- `zune-png` 0.5.2: `decode_raw()` (`decoder.rs:683`) and `decode_into()` (`decoder.rs:588`) are whole-frame by API. Not measured at 4096²; hostile header fails at width > 16384.
- `bmp` 0.5.0: header-driven allocation with no fallible path (measured abort at 6 GiB).
- `tinybmp` 0.7.0: none beyond the resident input.

Per-codec streaming and scaled decode (what the guest can do):

| Codec | Stream unit in the API | Scaled decode | Guest can emit reduced-size IR bands? |
|---|---|---|---|
| PNG (`png`) | row (`next_row`, `Row::interlace()` at `decoder/mod.rs:96-108`) | none | yes, resampling rows as they arrive (guest box filter) |
| PNG interlaced (Adam7) | rows arrive per pass; raster order needs the whole frame | none | **exception**: a raster-order IR needs the full frame (unverified; not measured) |
| JPEG baseline (`jpeg-decoder`) | whole output only (no row callback) | 1/2, 1/4, 1/8 (`scale()`, `idct.rs:15`) | yes: the reduced output is the band source (native 1.2 MiB at 1/8; wasm32 3.75 MiB at 512², 5.1) |
| JPEG progressive | whole coefficient image | same scale, same memory | **exception**: coefficient plane is the cost (49 MiB at 1/8) |
| JPEG (`zune-jpeg`) | whole output | none | no scaling, so bands are full resolution |
| GIF (`gif`) | `fill_buffer` chunks of the frame | none | yes: chunks; interlacing is handled inside the decoder (memory unverified) |
| TIFF (`tiff`) | strip (`read_chunk`), tile (`chunk_dimensions`) | none | yes: per strip or tile |
| BMP (`tinybmp`) | pixel iterator over the resident input | none | yes: row by row (input already resident) |
| WebP lossy (`image-webp`) | whole frame | none | no without the full frame |
| WebP lossless (`webpkit`) | row stream (`Vp8lStream`, `lossless/decoder.rs:368`) | none | yes for lossless stills (documentation, not measured) |
| WebP lossy (`webpkit`) | buffered until the one-shot decode (`lib.rs:380-390`) | none | no |
| libwebp (C) | whole frame; `use_scaling` is applied after decode (`decode.h:455`) | in API, no memory saving | not applicable (C; owner decision) |

Animated formats:
- GIF: frame by frame via `next_frame_info` and `fill_buffer` (measured per frame).
- Animated WebP: `image-webp` `read_frame(buf)` (`decoder.rs:752`) is whole-frame per call.
- APNG: `png` `next_frame_info` and `next_frame` (whole frame per call; not measured).

### 5. WASM32 build matrix (`cargo build --target wasm32-unknown-unknown`, build only)
- **Built (decoders):** `png` 0.18.1, `zune-png` 0.5.2, `zune-jpeg` 0.5.15, `zune-bmp` 0.5.2, `jpeg-decoder` 0.3.2 (default-features off), `jpeg-encoder` 0.7.1, `gif` 0.14.2, `weezl` 0.2.1, `image-webp` 0.2.5, `bmp` 0.5.0, `tinybmp` 0.7.0, `tiff` 0.11.3 (default features), `fax` 0.3.0, `fdeflate` 0.3.7, `miniz_oxide` 0.9.1, `flate2` 1.1.11 (`rust_backend`), `zlib-rs` 0.6.9, `lodepng` 3.12.2, `image` 0.25.10 (png, jpeg, gif, webp, bmp, tiff). Log: `wasm-build2.log`, exit 0.
- **Built (WebP encoders):** `oxideav-webp` 0.3.2 (default-features off), `webpkit` 0.1.0, `webp-lossy` 0.2.0, `vaam-image-webp` 0.1.0, `tola-webp` 0.8.1, `tiny-webp` 0.1.1, `gamut-webp` 0.3.1, `webp-rust` 0.5.0, `rusty_webp` 0.4.0, `vp8-encoder` 0.1.3. Log: `wasm-enc-build.log`.
- **Failed (C build scripts; the host clang has no wasm32 libc headers):** `webp` 0.3.1 via `libwebp-sys` 0.9.6 (`'assert.h' file not found`), `mozjpeg` 0.10.13 via `mozjpeg-sys` 2.2.3 (`'stdlib.h' not found`), `webp-anim` 0.1.3 via `libwebp-sys` 0.14.5 (`'assert.h' file not found`). A wasm32 sysroot (for example wasi-sdk) would be needed; not tried.
- **Not built (n.m.):** `webpx`, `webp-rs`, `webp-animation`, `libwebp-sys2` (C wrappers); `fast-webp`, `otf-pixels-codec-webp`, `ai-image-webp`, `wml2` (not in any workspace).
- Executed: section 5.1 (wasmtime 51.0.1 and V8). "Built" above means "compiles to rlib".

#### 5.1 Wasm runtime execution (wasmtime 51.0.1, V8)
**Setup.** One guest module per decoder (`guest` crate, `--release --target wasm32-unknown-unknown`, one feature each). Pins: `png` =0.18.1, `jpeg-decoder` =0.3.2 (`default-features = false`), `gif` =0.14.2 (`default-features = false`, `features = ["std"]`), `image-webp` =0.2.5, `tinybmp` =0.7.0, `tiff` =0.11.3 (`default-features = false`, `features = ["fax"]`). The guest exports `guest_alloc`, `guest_decode(ptr, len, tw, th)` and `guest_checksum`, and **imports nothing**: instantiation with an empty linker succeeds, and the host writes the input into the exported memory. Each run is one fresh instance. Host: `host <guest.wasm> <input> <tw> <th> 256`, which sets `StoreLimits::memory_size(256 MiB)`, consumes fuel (bound 2·10¹⁰ instructions) and reports the linear-memory high-water mark as `memory.size` after the call (pages never shrink). Node: `node wasm_node.mjs <guest.wasm> <input>` (V8 v26.14.0). This run set no memory cap on the exported memory and applied no fuel or deadline; whether a JavaScript host can set a cap is unverified (Open questions). The high-water includes the input copy (the host writes the whole file into linear memory), so the "input" column is part of the figure. Fingerprints are the guest's fold of the decoded bytes (multiplier 31 for bytes, 131 over raw pixel values for BMP); they compare only within a format.

**Real files, 4096² photo** (sources and licences in 7.5; upscaled for size only):

| Decoder (guest) | Input | Result | Wasmtime high-water (pages / MiB) | V8 high-water (pages / MiB) | Fuel (wasmtime) | Wasmtime ms (indicative) |
|---|---|---|---|---|---|---|
| PNG (`png`, `next_row`) | 8.38 MB PNG | OK 4096² | 154 / 9.62 | 154 / 9.63 | 5.4·10⁹ | 578 |
| JPEG full (`decode`) | 1.03 MB JPEG | OK 4096² | 1193 / 74.56 | 1193 / 74.56 | 6.3·10⁹ | 686 |
| JPEG 1/8 (`scale(512,512)`) | 1.03 MB JPEG | OK 512² | 60 / 3.75 | 60 / 3.75 | 5.0·10⁸ | 76 |
| GIF (`fill_buffer`, 64 KiB chunks) | 4.79 MB GIF | OK 4096² | 93 / 5.81 | 93 / 5.81 | 3.3·10⁹ | 483 |
| WebP (Pillow, lossy) | 0.35 MB WebP | OK 4096² | 1227 / 76.69 | 1227 / 76.69 | 1.1·10¹⁰ | 945 |
| WebP (ours, lossy q75) | 0.32 MB WebP | OK 4096² | 1214 / 75.88 | not run | 1.0·10¹⁰ | 752 |
| WebP (ours, lossless) | 7.25 MB WebP | OK 4096² | 1922 / 120.12 | not run | 6.5·10⁹ | 468 |
| BMP 24-bit (`tinybmp`, pixel iterator) | 50.3 MB BMP | OK 4096² | 786 / 49.12 | 786 / 49.13 | 2.8·10⁹ | 233 |
| TIFF uncompressed (`read_chunk`) | 50.3 MB TIFF | OK 4096² | 1555 / 97.19 | 1555 / 97.19 | 5.0·10⁸ | 65 |

- The "ms" column is indicative only: one run under concurrent load, and the second run of the same matrix was 2 to 8 times slower on the same rows. It is not a benchmark. Pages and fuel reproduced exactly across the two runs.
- The PNG, lossless WebP and uncompressed TIFF decodes have the same fingerprint (`39b67bdc8810c631`): the same pixels, three decoders.
- **TIFF is one strip.** Pillow wrote the file with `RowsPerStrip = 4096` (tag 278), so the single strip is the whole 48 MB frame and the "per strip" path is whole-frame here. The 0.19 MiB result of section 4 is a 16-row-strip file.
- **GIF chunk loop.** The loop must run until `fill_buffer` returns `false`. A version that stopped at the first full chunk decoded 64 KiB (1.06·10⁷ fuel, 7 ms). All numbers in this table come from the corrected loop.

**Hostile headers, cap 256 MiB** (inert files from the generator; `Err` = the guest returned 0, `TRAP` = wasm trap):

| Input (size) | Outcome in wasmtime | High-water (MiB) | V8 (no cap) |
|---|---|---|---|
| PNG 65535² truncated IDAT (65 B) | `Err` | 1.31 | `Err` |
| PNG 2³¹−1 × 1 (65 B) | `Err` | 1.31 | not run |
| JPEG 65535², full decode (151 B) | TRAP: panic, `slice index` out of range in `jpeg_decoder::worker::immediate::ImmediateWorker::append_row_immediate` | 5.38 | not run |
| JPEG 65535², scaled to 512² (151 B) | TRAP: out of fuel at 2·10¹⁰ (indicative 1.4 to 2.2 s under concurrent load), no `Err` | 197.56 | not run |
| GIF 65535² (32 B) | `Err` | 1.25 | not run |
| WebP 16383² VP8L (26 B) | TRAP: `rust_oom`, the 767.91 MiB caller buffer refused by the cap | 1.12 | `Err` after 1793 MiB (the V8 limit is 4 GiB) |
| BMP 2³¹−1 header (54 B) | TRAP: panic in `tinybmp::raw_iter::RawPixels::new` (`chunks_exact(0)`) | 1.12 | TRAP (same) |
| TIFF 65535² (138 B) | `Err` | 1.12 | `Err` |
| TIFF strip byte count 2³¹−1 (378 B) | `Err` | 1.12 | not run |

- Controls (valid tiny files) all return OK: PNG 8×8, JPEG 8×8, GIF 1×1 (corrected loop), BMP 1×1, TIFF 4×4.
- **Trap causes (from wasm backtraces; not reproduced on a 32-bit native target).** JPEG: the full decode panics in an index in the row writer, consistent with 32-bit `usize` overflow in the output size, where native 64-bit tries a 4 GiB allocation and aborts (section 3). BMP: `RawBmp::pixels()` calls `chunks_exact(bytes_per_row)`, and the probable cause is that `bytes_per_row` (`tinybmp-0.7.0/src/header/mod.rs:164-167`, `usize` arithmetic) wraps to 0 on wasm32. This is a hypothesis from the backtrace, not a reproduced fact. The native 64-bit host returns `Err(UnexpectedEndOfFile)` from `from_slice`. The guests were built with the plain `release` profile, which has overflow checks off. The project's guest profile, with overflow checks on, was not measured; with checks on, an overflow would panic at the arithmetic, which is also a trap, but that was not run.
- **Consequences.** The memory cap decides between `Err` and trap (WebP: `Err` in V8 with no cap, trap at 256 MiB). A trap in a per-document instance is contained. Panics and allocation failures are the normal failure mode of these crates on hostile headers, so the host must treat any trap as a typed rejection and must not echo trap or backtrace text. JPEG scaled decode of a lying 65535² header is CPU-bound until the fuel limit, so memory caps do not bound time. A wasmtime host needs a fuel or time bound and a dimension check before decode. Node needs its own time and memory bound, which this run did not apply.
- The wasm32 rows measure the recommended feature sets only. V8 agrees with wasmtime on every row it ran, in trap or `Err` class and in high-water pages (column above), except the uncapped WebP case. Output correctness is shown only by the lossless fingerprint match above; a native-versus-wasm checksum comparison was not run.

### 6. Advisories and CVEs (checked 2026-12-05 against RustSec `7720381…`)
- **No RustSec entry and no OSV entry** for: `png`, `zune-png`, `zune-core`, `zune-jpeg`, `jpeg-decoder`, `jpeg-encoder`, `gif`, `weezl`, `image-webp`, `bmp`, `tinybmp`, `zune-bmp`, `tiff`, `fax`, `fdeflate`, `miniz_oxide`, `flate2`, `zune-inflate`, `lodepng`, `otf-pixels-codec-webp`, `ai-image-webp`, `wml2`, and every WebP encoder listed in 7.2 except the C wrappers below. Query: OSV `POST https://api.osv.dev/v1/query` and `grep -l 'package = "<name>"' advisory-db/crates/<name>/*.md`.
- `mozjpeg` 0.10.13: RUSTSEC-2020-0165 (2020-07-04; type confusion; patched `>= 0.8.19`, so 0.10.13 is patched).
- `webp` 0.3.1: RUSTSEC-2024-0443 (2024-09-06; memory exposure when encoding; patched `>= 0.3.1`).
- `libwebp-sys` 0.14.5: RUSTSEC-2023-0061 (2023-09-12; CVE-2023-4863 alias; patched `>= 0.9.3`). Its bundled libwebp is **v1.6.0** (`libwebp-sys-0.14.5/vendor/README.md`), under BSD-3-Clause (`vendor/COPYING`).
- `libwebp-sys` 0.9.6 (used by `webp` 0.3.1 and by our C measurements): RustSec says patched `>= 0.9.3`. Its README and `configure.ac` say **v1.3.1**, but the tree is a later snapshot, and its huffman table-allocation code (`VP8LHuffmanTablesAllocate`, `HuffmanTablesSegment`, `VP8LBuildHuffmanTable`) is the fix's code (6.1). NVD's description names "libwebp 1.3.2" among the affected versions, while the fix commit is in the v1.3.2 tag. We follow the tag contents (6.1). **Fix present (6.1).**
- `libwebp-sys2` 0.2.0: RUSTSEC-2023-0060 (2023-09-12; CVE-2023-4863 alias; patched `>= 0.1.8`; also GHSA-j7hp-h8jx-5ppr).
- `image` 0.25.10: RUSTSEC-2019-0014 (2019-08-21) and RUSTSEC-2020-0073 (2020-11-12); patched `>= 0.21.3` and `>= 0.23.12`.
- `zlib-rs` 0.6.9: RUSTSEC-2024-0401 (2024-11-14; stack-overflow DoS; patched `>= 0.4.0`).
- `rusty_webp`, `webpx`, `webp-rs`, `webp-animation`, `fast-webp`: none in OSV (queried 2026-12-05).
- **CVE-2023-4863** (libwebp heap overflow): NVD status "Analyzed"; description names libwebp 1.3.2 and Chrome before 116.0.5845.187 (`services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2023-4863`). **CVE-2023-5129** is an alias in RustSec, but NVD marks it **Rejected** as a duplicate of CVE-2023-4863; we cite it only as that rejection.
- **CVE-2026-111272** (LibRaw, context for section 10): NVD status **Deferred**; heap out-of-bounds read in `LibRaw::parseNikonMakernote()` through 0.22.2 (`services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2026-111272`).
- Fuzzing: none of the 15 crates checked ships a `fuzz/` directory in its tarball. Upstream fuzzing (repository, OSS-Fuzz) was not checked, so this is not evidence either way.

#### 6.1 CVE-2023-4863 in the vendored libwebp
Upstream references: fix commit `902bc919` ("Fix OOB write in BuildHuffmanTable", Vincent Rabaud, 2023-09-07; patch `https://github.com/webmproject/libwebp/commit/902bc919.patch`; touches `src/dec/vp8l_dec.c`, `src/dec/vp8li_dec.h`, `src/utils/huffman_utils.c` and `.h`; 16 hunks in total: 11, 1, 2 and 2). Upstream tarballs `v1.3.1`, `v1.3.2` and `v1.6.0` from `https://github.com/webmproject/libwebp/archive/refs/tags/v<ver>.tar.gz`, extracted in the scratch `libwebp-dl/`. Vendored trees from the crates' `vendor/` directories (`libwebp-sys-0.9.6` and `libwebp-sys-0.14.5`, crates.io).

- **Vulnerable form (upstream v1.3.1):** `huffman_utils.c` line 180 has `if (root_table == NULL) continue;` in the second-level loop, which writes into the caller's fixed `HuffmanCode table[1 << LENGTHS_TABLE_BITS]` (`vp8l_dec.c:256`). `VP8LHuffmanTablesAllocate` does not exist in v1.3.1 (count 0).
- **Fixed form (upstream v1.3.2):** `VP8LHuffmanTablesAllocate` (`huffman_utils.c:266`), the segment chain, and the guard `if (root_table != NULL) table += table_size;` (`huffman_utils.c:183`), with the second-level writes guarded by `root_table != NULL`.
- **libwebp-sys 0.9.6 (`vendor/`; README and `configure.ac` say 1.3.1, but the tree is a later snapshot):**
  - `src/utils/huffman_utils.c`, `src/utils/huffman_utils.h` and `src/dec/vp8li_dec.h` are **byte-identical to v1.3.2**.
  - `src/dec/vp8l_dec.c` differs from v1.3.2 in 31 hunks. All 11 hunks of the fix commit for that file apply in reverse to the vendored file with GNU `patch -R --dry-run -p1` (exact context; offsets only, no fuzz). So the fix's added lines are present and its removed lines are absent. The forward dry run reports the patch as already applied. The 31 other hunks were read in full. They are error-status plumbing (`VP8LSetError`), asserts, comments, incremental-decoder asserts, and an equivalent `max_alphabet_size` expression (`kAlphabetSize[0]` is the largest entry). None changes the table sizes (`VP8LHuffmanTablesAllocate(num_htree_groups * table_size, …)` is the same in both). None of them was classified against any other libwebp fix.
  - Other files differ as well, for example `palette.c` is present and `ChangeLog` begins with commits made after the v1.3.1 tag. The tree may contain or lack fixes made between 1.3.2 and 1.6.0; those were not listed.
  - Verdict: **the CVE-2023-4863 fix is present** (all 16 fix hunks). This is not a full hunk-by-hunk comparison of `vp8l_dec.c` against v1.3.2.
- **libwebp-sys 0.14.5 (`vendor/src/`):** `diff -rq` against upstream v1.6.0 `src/` reports **no differences**. Verdict: the CVE-2023-4863 fix is present. Verified for this CVE only.
- Consequence: `webp` 0.3.1 stays blocked, on the C-code owner decision and the wasm32 build failure (section 5). Its libwebp is not cleared beyond CVE-2023-4863: other libwebp CVEs were not surveyed, and the 0.9.6 differences from v1.3.2 are classified only as above. RUSTSEC-2023-0061 (patched `>= 0.9.3`) is consistent with the bytes.
- The C rows in 7.2 and 7.3 come from the 0.9.6 snapshot, which contains the CVE fix. They are neither v1.3.1 nor v1.6.0.

### 7. WebP encoding (owner priority)

#### 7.1 Answer: does a pure-Rust lossy encoder exist?
**Yes.** Seven permissive, pure-Rust crates produced lossy WebP (VP8 key frames inside a RIFF/WEBP container) in the probe: `image-webp`, `webp-lossy`, `webpkit`, `tola-webp`, `oxideav-webp`, `tiny-webp` (DC-prediction only) and `vaam-image-webp` (its lossy encoder has an unreached `todo!()`, section 7.2). Decoded output matched the source within 35 to 38 dB PSNR on our synthetic input (7.3). `image-webp` 0.2.5 is published from `https://github.com/image-rs/image-webp`. Its lossy path was published 2026-12-02; `image-webp` 0.2.4 (2025-08-27) has no lossy encoder (the probe failed to build against it with `no field use_lossy`).

#### 7.2 Candidate table (encoders and WebP decoders with encode support)

| Crate (version) | Licence (verified) | Lossy | Lossless | Animated encode | Unsafe (own; deps) | wasm32 | Maturity (downloads; last update; tests; last advisory) | Availability |
|---|---|---|---|---|---|---|---|---|
| `image-webp` 0.2.5 | MIT OR Apache-2.0 | yes (`use_lossy`, opt-in; `lossy_quality` default 95, `lossless/encoder/mod.rs:135`) | yes (default) | no (decode only) | 0 (`forbid`) | built | 127.8 M; 2026-12-02; 32 tests; none | **available (flag: lossy 3 days old)** |
| `webp-lossy` 0.2.0 | MIT OR Apache-2.0 | yes (RDO, own VP8) | optional `vp8l` feature (`image-webp`) | yes (`AnimationEncoder`) | 0 (`forbid`) | built | 324; 2026-12-02; 41 tests; none | available (young, low adoption) |
| `webpkit` 0.1.0 | MIT OR Apache-2.0 | yes (own VP8) | yes | yes (`AnimationEncoder`) | 0 (`forbid`); deps 0/29 expr | built | 5,783; 2026-07-15; 777 tests; none | available (`oracle` feature pulls C `libwebp-sys`, off by default) |
| `tola-webp` 0.8.1 | MIT | yes (own VP8, trellis, intra-mode search) | via `image-webp` 0.2.4 | no | 0 (`forbid`); deps `fearless_simd` 49/100 expr, 51/51 impl | built | 108; 2026-11-04; 71 tests; none | available (young; pins `image-webp` 0.2.4) |
| `oxideav-webp` 0.3.2 | MIT | yes, via `oxideav-vp8` 0.2.10 | yes | yes (`build_animated_webp`) | 1 line own; deps 5/5 expr | built (default-features off) | 40,113; 2026-11-07; 513 tests; none (OSV) | **available, flag: `oxideav-vp8` describes itself as "orphan-rebuild scaffold pending clean-room re-implementation"** |
| `vaam-image-webp` 0.1.0 | MIT OR Apache-2.0 | yes; `todo!()` at `src/lossy/encoder.rs:930` in `encode_loop_filter_adjustments` | yes | no | 0 (`forbid`) | built | 6,898; 2026-09-22; 35 tests; none | not recommended (see note) |
| `tiny-webp` 0.1.1 | MIT OR Apache-2.0 | yes, DC-prediction key frame only (README) | no | no | 0 (`forbid`); default features pull the CLI (`png`, `jpeg-decoder`, `image-webp`, `lexopt`) | built | 618; 2026-09-29; 98 tests; none | available, low quality by its own description |
| `gamut-webp` 0.3.1 | MIT OR Apache-2.0 | yes (`WebpEncoder::lossy(q)`) | yes | yes (`encode_frame`, n.m.) | 0 own; deps 8/10 fn, 230/435 expr | built | 4,239; 2026-08-05; 279 tests; none | available (**not measured at runtime**: `EncodeImage` trait API) |
| `webp-rust` 0.5.0 | MIT | **no** (lossy decode only) | yes (`encode_lossless`) | no | 0 | built | 61,458; 2026-11-11; n.m.; none | available for lossless only |
| `rusty_webp` 0.4.0 | MIT OR Apache-2.0 | no (fork of `image-webp` 0.2.4 decoder, per description) | no | no | 0 (`forbid`) | built | 25,942; 2026-12-05; n.m.; none | no encoder |
| `vp8-encoder` 0.1.3 | (MIT OR Apache-2.0) AND BSD-3-Clause (VP8 bitstream, not a WebP container) | yes (VP8 key frames; RIFF wrap is ours) | no | temporal layers (not WebP animation) | 0 own; deps 20/34 fn, 512/904 expr | built | 103,875; 2026-11-23; n.m.; none | available only with our own RIFF wrapper; not measured |
| `zenwebp` 0.4.6 | **AGPL-3.0-only OR LicenseRef-Imazen-Commercial** | yes | yes | yes | 0 own | not built (excluded) | 63,624; 2026-10-24; n.m.; none (OSV) | **unavailable-copyleft** (a commercial dual licence would be an owner purchase) |
| `webp` 0.3.1 (libwebp) | MIT OR Apache-2.0 wrapper; **C** libwebp via `libwebp-sys` 0.9.6 | yes | yes | no | 17 own lines; C | **fails** (`assert.h` not found) | 6,468,608; 2025-08-29; n.m.; RUSTSEC-2024-0443 (2024-09-06, patched) | **owner decision: C code** (see section 6 on the 0.9.6 bundled libwebp) |
| `libwebp-sys` 0.14.5 | MIT crate; **C** libwebp v1.6.0 (BSD-3-Clause) | yes | yes | n/a | 150 own lines; C | **fails** | 9,601,196; 2026-11-28; n.m.; RUSTSEC-2023-0061 (2023-09-12, patched) | **owner decision: C code** (not probed) |
| `webp-anim` 0.1.3 | MIT (depends on C `libwebp-sys` 0.14.5) | n.m. | n.m. | yes (`add_frame`) | 32 own lines; C | **fails** | 696; 2026-11-23; n.m.; none (OSV) | owner decision: C code (C is a dependency) |
| `webpx` 0.4.1 | MIT OR Apache-2.0; **C** FFI to libwebp (crate description) | n.m. (C) | n.m. (C) | n.m. | n.m. (C) | n.m. | 1,375,349; 2026-10-25; n.m.; none (OSV, 2026-12-05). Its description points new users to `zenwebp` (AGPL) | owner decision: C code |
| `webp-rs` 26.10.3 | Apache-2.0; **C**, statically linked libwebp (crate description) | n.m. (C) | n.m. (C) | n.m. | n.m. (C) | n.m. | 937; 2026-10-24; n.m.; none (OSV) | owner decision: C code |
| `webp-animation` 0.10.0 | MIT OR Apache-2.0; **C** libwebp (crate description: animated decode and encode) | n.m. (C) | n.m. (C) | yes (C) | n.m. (C) | n.m. | 217,179; 2026-04-04; n.m.; none (OSV) | owner decision: C code |
| `libwebp-sys2` 0.2.0 | BSD-3-Clause; **C** raw FFI | n.m. | n.m. | n.m. | n.m. (C) | n.m. | 4,470,540; 2025-02-22; n.m.; RUSTSEC-2023-0060 (2023-09-12, patched `>= 0.1.8`) | owner decision: C code |
| `fast-webp` 0.1.1 | MIT | n.m. (description: "Fast WebP encoder") | n.m. | n.m. | 11 own lines (grep) | n.m. (not built) | 1,037; 2026-06-16; n.m.; none (OSV) | not evaluated beyond metadata |
| `otf-pixels-codec-webp` 0.6.0 | Apache-2.0 | n.m. (description: "lossy and lossless, implemented from scratch") | n.m. | n.m. | 0 own (grep) | n.m. (not built) | 979; 2026-11-25; n.m.; none (OSV, RustSec: no crate entry) | not evaluated beyond metadata |
| `ai-image-webp` 0.2.4 | MIT OR Apache-2.0 | n.m. (description: no_std fork of `image-webp`) | n.m. | n.m. | 0 (`forbid`) | n.m. (not built) | 574; 2026-03-29; n.m.; none (OSV, RustSec: no crate entry) | not evaluated beyond metadata |
| `wml2` 0.1.0 | MIT | n.m. (description: JPEG, PNG, GIF, WebP, TIFF encode and decode) | n.m. | n.m. | 3 own lines (grep) | n.m. (not built) | 1,056; 2026-12-05; n.m.; none (OSV, RustSec: no crate entry) | not evaluated beyond metadata |

Note on `vaam-image-webp`: the `todo!()` (`encode_loop_filter_adjustments`, line 930) is called only from the frame header path guarded by `self.loop_filter_adjustments` (line 837). The encoder initialises that flag to `false` (line 769), and grep finds no assignment to `true`. So the branch appears unreachable through the public API; this is a static reading, not a test. Our probe did not exercise it, and the crate is not recommended because it carries a dead `todo!()` on its loop-filter path.

Licence notes for the encoder dependencies (normal edges, `wasm32`): see section 8.

#### 7.3 Measured encode probe (4096×4096 RGBA, synthetic)
Command: `codec-probe encode <case>` (one process per case; nominal "quality 75" where the API has one). `probe-tola` covers `tola-webp` (it pins `image-webp` 0.2.4). Decoded back with `image-webp` 0.2.5 (0.2.4 for `tola-webp`) to measure PSNR on RGB.

| Encoder (case) | Bytes | bits/px | Time (ms) | Peak extra (Rust allocator) | Process VmHWM | PSNR (dB) |
|---|---|---|---|---|---|---|
| `image-webp` lossless | 23,699,732 | 11.30 | 143 | 96.0 MiB | 158 MB | inf |
| `image-webp` lossy q75 | 126,418 | 0.060 | 456 | 80.1 MiB | 242 MB | 35.37 |
| `vaam-image-webp` lossy q75 | 134,232 | 0.064 | 3,476 | 80.2 MiB | 243 MB | 36.08 |
| `tiny-webp` q75 (DC only; default features) | 239,216 | 0.114 | 489 | 64.5 MiB | 211 MB | 37.65 |
| `webpkit` lossless | 44,427,350 | 21.19 | 12,615 | **896.0 MiB** | 947 MB | inf |
| `webpkit` lossy q75 | 82,962 | 0.040 | 2,390 | 234.1 MiB | 309 MB | 36.45 |
| `oxideav-webp` lossy q75 | 128,146 | 0.061 | 1,899 | 136.0 MiB | 219 MB | 37.31 |
| `webp-lossy` q75 | 154,308 | 0.074 | 5,328 | 123.4 MiB | 235 MB | 38.12 |
| `tola-webp` q75 (`probe-tola`) | 92,396 | 0.044 | 1,611 | not measured (default allocator) | 151 MB | 37.74 |
| libwebp lossless, via `webp` 0.3.1 = `libwebp-sys` 0.9.6 (**post-1.3.1 snapshot with the 1.3.2 CVE fix, 6.1**) | 12,844,578 | 6.13 | 12,749 | not counted (C `malloc`) | 537 MB | inf |
| libwebp lossy q75, via `webp` 0.3.1 = `libwebp-sys` 0.9.6 (**post-1.3.1 snapshot with the 1.3.2 CVE fix, 6.1**) | 192,380 | 0.092 | 1,203 | not counted (C `malloc`) | 211 MB | 38.13 |

Reading the table:
- The input is 64 MiB of RGBA, so every VmHWM includes at least that. The synthetic image is smooth, so **absolute sizes are optimistic**; compare encoders relative to each other only.
- The C rows used `libwebp-sys` 0.9.6 (a post-1.3.1 snapshot that contains the 1.3.2 CVE fix, section 6.1), **not** the 0.14.5 line (v1.6.0, identical to upstream `src/`). They are a measurement of a patched libwebp snapshot, not of current libwebp.
- Nominal "quality 75" is **not calibrated** across encoders: PSNR spans 35.4 to 38.1 dB. The rate-distortion sweep on real photographs is in 7.5. At matched bitrate there, `image-webp` and `webp-lossy` differ by 4.5 to 5 dB.
- Lossless outputs are 0.19× (libwebp) to 0.66× (webpkit) of the 64 MiB RGBA input in bytes (12,844,578 and 44,427,350 over 67,108,864). The probe does not measure a budget on real photos, so no conclusion about a budget is drawn.

Command for the lossless memory check: `codec-probe encode image-webp-lossless` (23.7 MB, 143 ms, 96 MiB peak).

#### 7.4 Options for the owner (no choice made here)
1. **Pure-Rust lossy, `image-webp` 0.2.5:** `use_lossy = true`. 35.4 dB at 126 KB on the synthetic input, 80 MiB peak. On real photos it is 2.5 to 5.8 dB below `webpkit` and `webp-lossy` at 0.5 to 2 bpp (7.5).
   1b. **`webp-lossy` 0.2.0 as the lossy candidate:** within 0.2 dB of libwebp C at matched bitrate on the three photos (0.1 to 0.2 dB above it at 0.5, 1 and 2 bpp; small sample). Its test count is 41, it has 324 downloads, and it was published 2026-12-02 (7.2).
2. **Pure-Rust lossy with animation:** `webpkit` 0.1.0 (animated; 83 KB at 36.5 dB, but 234 MiB peak) or `webp-lossy` 0.2.0 (38.1 dB, 154 KB, 123 MiB peak, 5.3 s).
3. **C libwebp (`webp` 0.3.1 or `libwebp-sys` 0.14.5):** owner decision. In our probe (libwebp-sys 0.9.6) it gave 38.13 dB at 192 KB in 1.2 s native, level with `webp-lossy` (38.12 dB at 154 KB). It is C code in WASM, which AGENTS rule 8 makes an owner decision, and it fails `wasm32-unknown-unknown` with the host toolchain. The 0.9.6 bundled libwebp contains the CVE-2023-4863 fix (section 6.1). On the real photos (7.5) the same C encoder is the reference curve.
4. **Lossless-only default:** `image-webp` lossless (23.7 MB, 143 ms, 96 MiB peak on the synthetic input) is the fastest option, but its output is about 190 times the lossy size (126 KB). Consequence: lossless output on photos is unmeasured, and the libwebp lossless path (12.8 MB) takes 12.7 s.
5. **Non-WebP default** (PNG lossless or JPEG lossy): changes the owner's Q4 decision, so not recommended here. JPEG output is measured on the 7.5 curve; PNG output size is not measured. JPEG output also depends on the IJG terms (owner decision).

Consequence for the design: for still RGB and RGBA VP8 and VP8L decodes, a dimension cap in pixels is the memory cap in the sense of section 4.1. That claim rests on the measured cases only. The animation path and lossless RGBA are unmeasured. A hostile VP8L header can add Huffman-group and colour-cache tables that the fit does not cover, so the enforced bound is the guest's memory ceiling (a trap, 5.1), not the model.

#### 7.5 Rate-distortion on real photographs
**Inputs (real photographs, no network; from the `scikit-image` 0.26.0 wheel's bundled data, licence per its documentation fetched 2026-12-05):** `astronaut` (512×512, NASA photograph, public domain); `chelsea` (451×300, CC0, Stefan van der Walt); `coffee` (600×400, CC0, Rachel Michetti). They are three small images, which limits the conclusions (see Unverified). Lossless PNG source, converted to raw RGB with Pillow 13.0.0.

**Encoders and qualities.** Qualities 10, 25, 40, 55, 70, 85, 95 on each photo, one process per encoder call via `encsweep`: `image-webp` 0.2.5 lossy (`lossy_quality`), `webp-lossy` 0.2.0 (`Config::new(q)`), `webpkit` 0.1.0 (`encode_lossy_rgba`, RGBA input), `jpeg-encoder` 0.7.1 (IJG terms; measured for the curve only), and libwebp C (`webp` 0.3.1 = `libwebp-sys` 0.9.6, native reference, post-1.3.1 snapshot with the CVE fix). The pure-Rust WebP encoders swept are `image-webp`, `webp-lossy` and `webpkit`. `tola-webp`, `oxideav-webp`, `tiny-webp` and `vaam-image-webp` were not swept. **Decode** of every output with Pillow 13.0.0 (its bundled libwebp and libjpeg-turbo, so the decoder is independent of every encoder). **Metrics** on 8-bit RGB: PSNR over all samples; SSIM from `scikit-image` 0.26.0 (`structural_similarity`, channel-wise, data range 255). **bpp** = file bytes × 8 / (W·H). Per-quality CSVs: `scratchpad/rd/<photo>.csv`.

**Matched-rate comparison** (PSNR dB / SSIM, linear interpolation of the three photos' curves; no extrapolation outside the measured range):

| Encoder | 0.25 bpp | 0.5 bpp | 1.0 bpp | 2.0 bpp |
|---|---|---|---|---|
| `webp-lossy` 0.2.0 | out of range | 31.96 / 0.889 | 35.25 / 0.940 | 38.42 / 0.967 |
| libwebp C (reference) | out of range | 31.78 / 0.887 | 35.15 / 0.938 | 38.30 / 0.965 |
| `webpkit` 0.1.0 | out of range | 30.05 / 0.846 | 33.26 / 0.914 | 35.84 / 0.950 |
| `jpeg-encoder` 0.7.1 (IJG) | out of range | 29.24 / 0.831 | 32.76 / 0.913 | 36.17 / 0.950 |
| `image-webp` 0.2.5 (lossy) | 25.08 / 0.713 | 27.51 / 0.793 | 30.12 / 0.865 | 32.67 / 0.919 |

- **Quality numbers do not compare across encoders.** At nominal quality 10, `image-webp` gives 21.9 to 22.8 dB at 0.10 to 0.13 bpp, and `webp-lossy` gives 28.1 to 30.1 dB at 0.22 to 0.28 bpp. The 7.3 figure "35.4 dB at q75" was on the synthetic input and is not comparable with these.
- **`image-webp` lossy is the weakest of the three pure-Rust WebP encoders swept** (`image-webp`, `webp-lossy`, `webpkit`) at every matched rate measured here. It is 4.5 to 5.1 dB below `webp-lossy` at 0.5 and 1 bpp (means over the three photos), and 2.5 to 3.2 dB below `webpkit`. The 7.4 option 1 is not supported by this curve.
- `webp-lossy` 0.2.0 and libwebp C are within 0.2 dB of each other at every matched rate; `webpkit` sits 1.9 to 2.6 dB below `webp-lossy`. `jpeg-encoder` is 2.5 to 2.7 dB below `webp-lossy` at 0.5 and 1 bpp, and at 2 bpp it is 0.3 dB above `webpkit` in PSNR (SSIM equal).
- Output sizes (`astronaut`, 512²): `webp-lossy` q55 20.4 KB (0.62 bpp, 33.5 dB); `image-webp` q85 44.5 KB (1.36 bpp, 32.7 dB); `jpeg-encoder` q70 36.9 KB (1.13 bpp, 33.3 dB).
- Timings from `encsweep` were taken while other builds ran and are not reported.

**What a defensible lossy-quality default has to be measured against (not chosen here).** (1) A corpus of real photographs with recorded licences, large enough to cover content and sizes (the three images here cannot support a default), including the target sizes the policy will decode at. (2) The same reference decoder for every encoder, with the bitrate fixed and quality varied, so the comparison is at matched bpp (done here for three photos only). (3) A perceptual metric beside PSNR and SSIM (for example SSIMULACRA2 or butteraugli). PSNR and SSIM agree in rank at every matched rate here except one SSIM tie at 2 bpp (`jpeg-encoder` vs `webpkit`), which is not evidence that either agrees with perception. (4) A per-encoder map from the policy's quality word to a measured target (PSNR, SSIM or perceptual score), because the nominal quality is not a shared scale. (5) A size budget per output format, since the lossless and lossy WebP sizes differ by 20× (section 7.3).

### 8. Licences of the recommended feature sets
Verified SPDX expressions from tarballs: `png` 0.18.1 MIT OR Apache-2.0; `zune-png` 0.5.2 MIT OR Apache-2.0 OR Zlib; `zune-jpeg` 0.5.15 MIT OR Apache-2.0 OR Zlib; `zune-core` 0.5.4 MIT OR Apache-2.0 OR Zlib; `jpeg-decoder` 0.3.2 MIT OR Apache-2.0; **`jpeg-encoder` 0.7.1 (MIT OR Apache-2.0) AND IJG**; `mozjpeg` 0.10.13 IJG; `mozjpeg-sys` 2.2.3 IJG AND Zlib AND BSD-3-Clause; `gif` 0.14.2 MIT OR Apache-2.0; `weezl` 0.2.1 MIT OR Apache-2.0; `image-webp` 0.2.5 MIT OR Apache-2.0; `webp` 0.3.1 MIT OR Apache-2.0; `libwebp-sys` 0.14.5 MIT (bundled libwebp BSD-3-Clause); `libwebp-sys` 0.9.6 MIT (tarball; bundled libwebp licence BSD-3-Clause per its COPYING, same family); `bmp` 0.5.0 MIT; `tinybmp` 0.7.0 MIT OR Apache-2.0; `zune-bmp` 0.5.2 MIT OR Apache-2.0 OR Zlib; `tiff` 0.11.3 MIT; `fax` 0.3.0 MIT; `image` 0.25.10 MIT OR Apache-2.0; `fdeflate` 0.3.7 MIT OR Apache-2.0; `miniz_oxide` 0.9.1 MIT OR Zlib OR Apache-2.0; `flate2` 1.1.11 MIT OR Apache-2.0; `zlib-rs` 0.6.9 Zlib; `lodepng` 3.12.2 Zlib; `zune-inflate` 0.2.54 MIT OR Apache-2.0 OR Zlib; `rawkit` 0.1.0 MIT OR Apache-2.0; `gamut-core` 3.0.0, `gamut-dsp` 2.0.1, `gamut-color` 3.0.0, `gamut-codec-abi` 0.1.2, `gamut-riff` 0.1.3, `gamut-webp` 0.3.1 MIT OR Apache-2.0; `fearless_simd` 1.3.0 Apache-2.0 OR MIT; `tola-webp` 0.8.1 MIT; `webpkit` 0.1.0 MIT OR Apache-2.0; `webp-lossy` 0.2.0 MIT OR Apache-2.0; `oxideav-webp` 0.3.2 MIT; `oxideav-vp8` 0.2.10 MIT; `vaam-image-webp` 0.1.0 MIT OR Apache-2.0; `tiny-webp` 0.1.1 MIT OR Apache-2.0; `webp-rust` 0.5.0 MIT; `vp8-encoder` 0.1.3 (MIT OR Apache-2.0) AND BSD-3-Clause; `webp-anim` 0.1.3 MIT; `zenwebp` 0.4.6 AGPL-3.0-only OR LicenseRef-Imazen-Commercial; `rusty_webp` 0.4.0 MIT OR Apache-2.0; `webpx` 0.4.1 MIT OR Apache-2.0 (metadata only); `webp-rs` 26.10.3 Apache-2.0 (metadata only); `webp-animation` 0.10.0 MIT OR Apache-2.0 (metadata only); `libwebp-sys2` 0.2.0 BSD-3-Clause (metadata only); `fast-webp` 0.1.1 MIT; `otf-pixels-codec-webp` 0.6.0 Apache-2.0; `ai-image-webp` 0.2.4 MIT OR Apache-2.0; `wml2` 0.1.0 MIT (all tarball-verified unless "metadata only"); `rawloader` 0.37.2 LGPL-2.1; `rawler` 0.8.0 LGPL-2.1; `imagepipe` 0.5.1 LGPL-3.0-only; `quickraw` 0.1.6 LGPL-2.1; LibRaw LGPL-2.1 OR CDDL-1.0.

Recommended feature sets, `cargo tree -e normal --target wasm32-unknown-unknown` (fresh lockfile in a scratch workspace; transitive versions are those resolved then, not the earlier probe lock):

```text
png 0.18.1 (default features)
  adler2 2.0.1 | 0BSD OR MIT OR Apache-2.0
  bitflags 2.13.2 | MIT OR Apache-2.0
  cfg-if 1.0.5 | MIT OR Apache-2.0
  crc32fast 1.5.6 | MIT OR Apache-2.0
  fdeflate 0.3.7 | MIT OR Apache-2.0
  flate2 1.1.11 | MIT OR Apache-2.0
  miniz_oxide 0.8.9 | MIT OR Zlib OR Apache-2.0
  miniz_oxide 0.9.1 | MIT OR Zlib OR Apache-2.0
  simd-adler32 0.3.10 | MIT
jpeg-decoder 0.3.2 (default-features = false)
  (no normal dependencies)
jpeg-encoder 0.7.1 (default-features = false)
  (no normal dependencies)   | (MIT OR Apache-2.0) AND IJG
gif 0.14.2 (default-features = false)
  weezl 0.1.12 | MIT OR Apache-2.0
tinybmp 0.7.0 (default features)
  az 1.2.1 | MIT/Apache-2.0
  byteorder 1.5.1 | Unlicense OR MIT
  embedded-graphics 0.8.2 | MIT OR Apache-2.0
  embedded-graphics-core 0.4.1 | MIT OR Apache-2.0
  float-cmp 0.9.0 | MIT
  micromath 2.2.0 | Apache-2.0 OR MIT
  num-traits 0.2.19 | MIT OR Apache-2.0
tiff 0.11.3 (default-features = false, features = ["fax"])
  cfg-if 1.0.5 | MIT OR Apache-2.0
  fax 0.2.7 | MIT
  half 2.7.1 | MIT OR Apache-2.0
  quick-error 2.0.1 | MIT/Apache-2.0
  unicode-ident 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0
  zerocopy 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT
  (proc-macro crates for zerocopy/half: MIT OR Apache-2.0)
  (not pulled: weezl, flate2, zune-core, zune-jpeg; these need the lzw, deflate and jpeg features)
image-webp 0.2.5 (default features)
  byteorder-lite 0.1.0 | Unlicense OR MIT
  quick-error 2.0.1 | MIT/Apache-2.0
```

Notes: the `tinybmp` tree is the default-feature set; whether a smaller set exists is unverified. The `tinybmp` unsafe dependency (section 9) is not identified among these crates. The `jpeg-encoder` IJG term is an AND, so both the MIT/Apache and the IJG notices apply.

Dual-licence election: for `X OR Y` the user may elect either. We elect the option with the simpler notice obligation: MIT over Apache-2.0 where both are offered, and MIT for `Unlicense OR MIT` (only the MIT notice text is then needed). For `X AND Y` (`(MIT OR Apache-2.0) AND IJG`, `(MIT OR Apache-2.0) AND BSD-3-Clause`) both terms apply.

Attribution under closed-source shipping: a shipped binary or WASM module that contains MIT, BSD-3, Zlib or IJG code must carry those licence texts or notices in its distribution. IJG condition (2) for executable-only distribution requires the documentation to state that the software is "based in part on the work of the Independent JPEG Group" (`jpeg-encoder` `LICENSE-IJG`). Apache-2.0 crates require their licence and any NOTICE. OpenCDR needs a generated third-party-notices file from these trees; no such file exists yet.

CC0: no CC0-1.0 crate appears in the recommended trees above. Unlicense (`byteorder`) needs no notice when MIT is elected.

### 9. Unsafe census

| Crate (version) | Own unsafe (method) | Transitive (geiger 0.14.0, fn / expr) |
|---|---|---|
| `png` 0.18.1 | 0 (`forbid(unsafe_code)`, grep) | 38/49 fn, 849/1323 expr; `simd-adler32` 28/28 fn (all unsafe), `crc32fast` 9/18 fn |
| `zune-png` 0.5.2 | 12 lines (6 unsafe fn, 6 blocks; grep) | 34/34 fn, 647/647 expr |
| `zune-jpeg` 0.5.15 | 79 lines (56 blocks, 23 fn; grep) | 8/22 fn, 495/1276 expr |
| `jpeg-decoder` 0.3.2 | 16 lines (6 blocks, 10 fn; `deny(unsafe_code)` with SIMD allow) | **unknown**: cargo-geiger failed on the host compile (cause unknown) |
| `jpeg-encoder` 0.7.1 | 0 default (`forbid(unsafe_code)` unless feature `simd`) | 0/7 expr |
| `gif` 0.14.2 | 0 (`forbid`, `no_std`) | 0 |
| `image-webp` 0.2.5 | 0 (`forbid`) | 0 |
| `bmp` 0.5.0 | 0 | 1/1 fn, 131/131 expr (only dependency in the tree: `byteorder`) |
| `tinybmp` 0.7.0 | 0 (`deny`) | 0/1 fn, 114/131 expr (dependency not identified; candidates in the tree: `embedded-graphics`, `embedded-graphics-core`, `micromath`, `az`, `float-cmp`, `num-traits`, `byteorder`) |
| `tiff` 0.11.3 | 2 blocks (`bytecast.rs` `from_raw_parts`) | 76/112 fn, 2696/3550 expr with default features (includes `zune-jpeg`, `flate2`); not measured for the recommended feature set |
| `fax` 0.3.0 | 0 (`deny`) | 0 |
| `fdeflate` 0.3.7 | 0 (`forbid`) | 28/28 expr (`simd-adler32`) |
| `miniz_oxide` 0.9.1 | 0 (`forbid`) | 0 default features |
| `flate2` 1.1.11 | 36 lines (26 blocks, 8 fn) on other backends; `rust_backend` used in our build | not measured |
| `zlib-rs` 0.6.9 | 462 lines (358 blocks, 95 fn); several modules `forbid` | 38/53 fn, 2871/3916 expr |
| `lodepng` 3.12.2 | 97 lines (86 fn) | not measured |
| `image` 0.25.10 | 6 lines (4 fn, 2 blocks) | 147/184 fn, 10150/15572 expr (default-formats tree) |
| `webpkit` 0.1.0 | 0 (`forbid`) | 0/29 expr |
| `webp-lossy` 0.2.0 | 0 (`forbid`) | 0 |
| `tola-webp` 0.8.1 | 0 (`forbid`) | 49/100 expr, 51/51 impl (`fearless_simd`) |
| `oxideav-webp` 0.3.2 | 1 line | 5/5 expr |
| `tiny-webp` 0.1.1 | 0 (`forbid`) | not run (default `cli` deps break geiger's build) |
| `gamut-webp` 0.3.1 | 0 own | 8/10 fn, 230/435 expr |
| `vp8-encoder` 0.1.3 | 0 (`forbid`) | 20/34 fn, 512/904 expr |
| `webp` 0.3.1 / `libwebp-sys` 0.9.6 | 17 lines (FFI) + C | C (not counted) |
| `libwebp-sys` 0.14.5 | 150 lines (FFI) + C | C (not counted) |
| `mozjpeg` 0.10.13 | 64 lines + C (`mozjpeg-sys` 29 blocks) | C |
| `rawkit` 0.1.0 | 0 (grep) | not run |

### 10. RAW (pointer only; separate survey)
RAW camera input is outside this note. A separate survey owns it. This section records only the licence screen, so that no copyleft RAW code is selected by accident.
- LibRaw (C++) is LGPL-2.1 OR CDDL-1.0 (verified on `libraw.org/about` and in the LibRaw repository's `LICENSE.LGPL` and `LICENSE.CDDL`). Both are copyleft under the owner's rule, so LibRaw is unavailable. NVD lists CVE-2026-111272 (Deferred) against LibRaw through 0.22.2.
- The pure-Rust RAW crates found are LGPL and therefore unavailable. `rawkit` is permissive; its camera breadth is unverified.
- Result: no available RAW decoder with known camera breadth in this survey.

| Crate (version) | SPDX (verified) | Availability | Last update; unsafe (grep) |
|---|---|---|---|
| `rawloader` 0.37.2 | LGPL-2.1 | unavailable-copyleft | 2026-08-15; 0 unsafe lines |
| `rawler` 0.8.0 | LGPL-2.1 | unavailable-copyleft | 2026-08-30; 55 unsafe lines |
| `imagepipe` 0.5.1 | LGPL-3.0-only | unavailable-copyleft | 2026-08-15; 0 unsafe lines (processing pipeline) |
| `quickraw` 0.1.6 | LGPL-2.1 | unavailable-copyleft | 2023-06-19; 3 unsafe lines |
| `libraw` 0.1.1 / `libraw-rs` 0.0.4 | FFI to LibRaw (C++) | unavailable-copyleft (via LibRaw) | 2015-12-16 / 2021-02-02 |
| `rawkit` 0.1.0 | MIT OR Apache-2.0 | available (breadth unverified) | 2024-11-03; 0 unsafe lines in its own source |
| LibRaw (C++) | LGPL-2.1 OR CDDL-1.0 | unavailable-copyleft | CVE-2026-111272 (NVD: Deferred) |

### 11. Deferred formats (one line each)
- **HEIC/AVIF:** deferred per VISION §7 Q5; AV1 and HEVC decoders are large and were not surveyed here.
- **JPEG 2000:** deferred per VISION §7 Q5; no pure-Rust decoder with a usable safety record was surveyed.
- **SVG:** deferred per VISION §7 Q5; scripted XML, so it belongs with the M2 vector IR or is rejected.

## Comparison Table (one row per candidate crate per format)

Columns: format and role; crate (version); SPDX (verified); availability; unsafe own / transitive; **Streams** (Y/N); **Scaled** (Y/N); header-driven allocation (probe); wasm32; last advisory (date; source, RustSec commit `7720381`, OSV 2026-12-05); maintenance (last update; downloads). `n.m.` = not measured.

| Format · role | Crate (version) | SPDX | Availability | Unsafe own / transitive | Streams | Scaled | Header allocation (probe) | wasm32 | Last advisory | Maintenance |
|---|---|---|---|---|---|---|---|---|---|---|
| PNG · decode | `png` 0.18.1 | MIT OR Apache-2.0 | available | 0 / 849 expr (38/49 fn) | Y | N | `Err` on truncated IDAT (65535², after 0 rows); limit `Err` on 2^31−1×1 | built | none (RustSec and OSV, 2026-12-05) | 2026-02-14; 353.6 M |
| PNG · encode | `png` 0.18.1 | MIT OR Apache-2.0 | available | as above | Y (`stream_writer`) | N | n/a | built | none | as above |
| PNG · decode | `zune-png` 0.5.2 | MIT OR Apache-2.0 OR Zlib | available | 12 lines / 647 expr (34/34 fn) | N (whole `decode_raw`) | N | `Err` at width > 16384 | built | none | 2026-03-11; 357 k |
| PNG · decode/encode | `lodepng` 3.12.2 | Zlib | available (C-port unsafe: 97 lines, 86 fn) | 97 lines / n.m. | n.m. | n.m. | n.m. | built | none | 2026-02-16; 3.3 M |
| JPEG · decode | `jpeg-decoder` 0.3.2 | MIT OR Apache-2.0 | available | 16 own lines (6 blocks, 10 fn) / **unknown** (geiger failed) | N | Y (1/2, 1/4, 1/8) | **abort** inside `decode()` (4 GiB) after header OK | built (default-features off) | none | 2025-06-21; 102.7 M |
| JPEG · decode | `zune-jpeg` 0.5.15 | MIT OR Apache-2.0 OR Zlib | available | 79 lines / 495 expr (8/22 fn) | N | N | `Err` at width > 16384 | built | none | 2026-10-19; 189 M |
| JPEG · decode, encode (C) | `mozjpeg` 0.10.13 / `mozjpeg-sys` 2.2.3 | IJG (AND Zlib, BSD-3-Clause for sys) | owner decision: C code | 64 lines + C | n.m. | Y (C `scale_num`, `decompress.rs:435`) | n.m. | **fails** (`stdlib.h` not found) | RUSTSEC-2020-0165 (2020-07-04; patched) | 2025-02-18; 5.4 M |
| JPEG · encode | `jpeg-encoder` 0.7.1 | (MIT OR Apache-2.0) AND IJG | owner decision: IJG | 0 default / 0 fn, 0/7 expr | N | n/a | n/a | built (default-features off) | none | 2026-07-27; 11.9 M |
| GIF · decode | `gif` 0.14.2 | MIT OR Apache-2.0 | available | 0 / 0 | Y (`fill_buffer` chunks) | N | `Err` "Out of Memory" (fallible; our cap refused) | built (default-features off) | none | 2026-04-09; 198 M |
| GIF · encode | `gif` 0.14.2 | MIT OR Apache-2.0 | available | 0 / 0 | N (`write_frame` whole) | n/a | n/a | built | none | 2026-04-09; 198 M |
| WebP · decode | `image-webp` 0.2.5 | MIT OR Apache-2.0 | available | 0 / 0 | N | N | `Err` after 1023.88 MiB decoder-internal (w×h×4) at 16383²; 3/4 B/px caller buffer | built | none | 2026-12-02; 127.8 M |
| WebP · decode | `webpkit` 0.1.0 | MIT OR Apache-2.0 | available | 0 / 0 (0/29 expr deps) | Y | N | n.m. | built | none | 2026-07-15; 5.8 k |
| WebP · decode | `oxideav-webp` 0.3.2 | MIT | available (flag: scaffold dependency) | 1 / 5 expr | n.m. | N | n.m. | built (default-features off) | none | 2026-11-07; 40.1 k |
| WebP · decode, encode (lossless) | `webp-rust` 0.5.0 | MIT | available (lossless encode only) | 0 / 0 | n.m. | N | n.m. | built | none | 2026-11-11; 61.5 k |
| WebP · decode | `rusty_webp` 0.4.0 | MIT OR Apache-2.0 | available (decoder-side fork of `image-webp` 0.2.4, per description) | 0 (`forbid`) / n.m. | n.m. | N | n.m. | built | none | 2026-12-05; 25.9 k |
| WebP · decode | `webp` 0.3.1 | MIT OR Apache-2.0 wrapper; C libwebp | owner decision: C code | 17 own lines / C | n.m. | N (libwebp scales after decode, `decode.h:455`) | n.m. | **fails** | RUSTSEC-2024-0443 (2024-09-06; patched) | 2025-08-29; 6.5 M |
| WebP · encode | `image-webp` 0.2.5 | MIT OR Apache-2.0 | available (flag: lossy 3 days old) | 0 / 0 | N | N | n.m. (probe: 96 MiB peak, lossless 4096²) | built | none | 2026-12-02; 127.8 M |
| WebP · encode | `webp-lossy` 0.2.0 | MIT OR Apache-2.0 | available | 0 / 0 | N | N | 123.4 MiB peak (4096²) | built | none | 2026-12-02; 324 |
| WebP · encode | `webpkit` 0.1.0 | MIT OR Apache-2.0 | available | 0 / 0 | N | N | 896 MiB lossless / 234 MiB lossy (4096²) | built | none | 2026-07-15; 5.8 k |
| WebP · encode | `tola-webp` 0.8.1 | MIT | available | 0 / 49 expr, 51 impl (`fearless_simd`) | N | N | n.m. (VmHWM 151 MB) | built | none | 2026-11-04; 108 |
| WebP · encode | `oxideav-webp` 0.3.2 | MIT | available (flag: scaffold dependency) | 1 / 5 expr | N | N | 136.0 MiB peak (4096²) | built | none | 2026-11-07; 40.1 k |
| WebP · encode | `vaam-image-webp` 0.1.0 | MIT OR Apache-2.0 | not recommended (dead `todo!()` on loop-filter path) | 0 | N | N | 80.2 MiB peak (4096²) | built | none | 2026-09-22; 6.9 k |
| WebP · encode | `tiny-webp` 0.1.1 | MIT OR Apache-2.0 | available (DC-only) | 0 / n.m. (default CLI deps) | N | N | 64.5 MiB peak (4096²) | built | none | 2026-09-29; 618 |
| WebP · encode | `gamut-webp` 0.3.1 | MIT OR Apache-2.0 | available (not measured at runtime) | 0 / 230 expr | n.m. | n.m. | n.m. | built | none | 2026-08-05; 4.2 k |
| WebP · encode | `vp8-encoder` 0.1.3 | (MIT OR Apache-2.0) AND BSD-3-Clause | available (VP8 bitstream only) | 0 / 512 expr | n/a | n/a | n.m. | built | none | 2026-11-23; 103.9 k |
| WebP · encode | `zenwebp` 0.4.6 | AGPL-3.0-only OR LicenseRef-Imazen-Commercial | **unavailable-copyleft** | 0 own | n.m. | n.m. | n.m. | not built | none (OSV, 2026-12-05) | 2026-10-24; 63.6 k |
| WebP · encode | `libwebp-sys` 0.14.5 | MIT crate; libwebp BSD-3-Clause | owner decision: C code | 150 own lines / C | n.m. | n.m. | n.m. | **fails** | RUSTSEC-2023-0061 (2023-09-12; patched) | 2026-11-28; 9.6 M |
| WebP · encode | `webp-anim` 0.1.3 | MIT (C `libwebp-sys` 0.14.5 dependency) | owner decision: C code | 32 own lines / C | Y (per frame) | n.m. | n.m. | **fails** | none (OSV, 2026-12-05) | 2026-11-23; 696 |
| WebP · encode, decode | `webpx` 0.4.1 | MIT OR Apache-2.0 (C FFI) | owner decision: C code | n.m. | n.m. | n.m. | n.m. | n.m. (not built) | none (OSV, 2026-12-05) | 2026-10-25; 1.38 M |
| WebP · encode, decode | `webp-rs` 26.10.3 | Apache-2.0 (C, statically linked libwebp) | owner decision: C code | n.m. | n.m. | n.m. | n.m. | n.m. (not built) | none (OSV, 2026-12-05) | 2026-10-24; 937 |
| WebP · encode, decode (animated) | `webp-animation` 0.10.0 | MIT OR Apache-2.0 (C libwebp) | owner decision: C code | n.m. | n.m. | n.m. | n.m. | n.m. (not built) | none (OSV, 2026-12-05) | 2026-04-04; 217 k |
| WebP · FFI | `libwebp-sys2` 0.2.0 | BSD-3-Clause (C raw FFI) | owner decision: C code | n.m. | n.m. | n.m. | n.m. | n.m. (not built) | RUSTSEC-2023-0060 (2023-09-12; patched `>= 0.1.8`) | 2025-02-22; 4.47 M |
| WebP · encode | `fast-webp` 0.1.1 | MIT | not evaluated beyond metadata | 11 own lines (grep) / n.m. | n.m. | n.m. | n.m. | n.m. (not built) | none (OSV, 2026-12-05) | 2026-06-16; 1,037 |
| WebP · encode | `otf-pixels-codec-webp` 0.6.0 | Apache-2.0 | not evaluated beyond metadata | 0 own (grep) / n.m. | n.m. | n.m. | n.m. | n.m. (not built) | none (OSV and RustSec, 2026-12-05) | 2026-11-25; 979 |
| WebP · decode, encode (fork) | `ai-image-webp` 0.2.4 | MIT OR Apache-2.0 | not evaluated beyond metadata | 0 (`forbid`) / n.m. | n.m. | n.m. | n.m. | n.m. (not built) | none (OSV and RustSec, 2026-12-05) | 2026-03-29; 574 |
| WebP · decode, encode (multi-format) | `wml2` 0.1.0 | MIT | not evaluated beyond metadata | 3 own lines (grep) / n.m. | n.m. | n.m. | n.m. | n.m. (not built) | none (OSV and RustSec, 2026-12-05) | 2026-12-05; 1,056 |
| BMP · decode | `tinybmp` 0.7.0 | MIT OR Apache-2.0 | available | 0 own / 114 expr (dependency unidentified) | Y | N | `Err` UnexpectedEndOfFile, 28 B (one hostile file) | built | none | 2026-01-14; 679 k |
| BMP · decode | `bmp` 0.5.0 | MIT | available (stale: 2019) | 0 / 131 expr (`byteorder`) | N | N | **abort** at 6 GiB | built | none | 2019-08-16; 400 k |
| BMP · decode | `zune-bmp` 0.5.2 | MIT OR Apache-2.0 OR Zlib | available | 0 / 18 expr | n.m. | n.m. | n.m. | built | none | 2026-01-24; 170 k |
| BMP · encode | in-house writer | n/a | available (ours) | n/a | Y (row by row) | n/a | n/a | n/a | n/a | n/a |
| TIFF · decode, encode | `tiff` 0.11.3 | MIT | available | 2 blocks / 2696 expr (defaults; recommended set not measured) | Y (strips, tiles) | N | `Err` "decoder limits exceeded" | built (default features) | none | 2026-02-10; 174 M |
| TIFF · CCITT decode | `fax` 0.3.0 (standalone; `tiff` uses `fax` 0.2.x) | MIT | available | 0 (`deny`) | n.m. | n/a | n/a | built | none | 2026-07-13; 98.6 M |
| Support · deflate | `miniz_oxide` 0.9.1 | MIT OR Zlib OR Apache-2.0 | available | 0 / 0 | n/a | n/a | n/a | built | none | 2026-03-13; 1.2 B |
| Support · deflate | `fdeflate` 0.3.7 | MIT OR Apache-2.0 | available | 0 / 28 expr | n/a | n/a | n/a | built | none | 2024-12-06; 260 M |
| Support · deflate | `flate2` 1.1.11 | MIT OR Apache-2.0 | available | 36 / n.m. (other backends) | n/a | n/a | n/a | built | none | 2026-11-06; 934 M |
| Support · deflate | `zlib-rs` 0.6.9 | Zlib | available (C-port unsafe) | 462 / 2871 expr | n/a | n/a | n/a | built | RUSTSEC-2024-0401 (2024-11-14; patched) | 2026-11-24; 304 M |
| Support · LZW | `weezl` 0.2.1 | MIT OR Apache-2.0 | available | 0 | n/a | n/a | n/a | built | none | 2026-05-15; 214 M |
| Umbrella | `image` 0.25.10 | MIT OR Apache-2.0 | available (147 unsafe fn in the full tree; not for guests) | 6 / 10150 expr | N | N | `Memory limit` (512 MiB) or abort with `no_limits` | built | RUSTSEC-2020-0073 (2020-11-12; patched) | 2026-03-10; 280 M |
| C libwebp (decode/encode, C) | `libwebp-sys` 0.9.6 (post-1.3.1 snapshot, CVE fix present, 6.1) | MIT crate; BSD-3-Clause (bundled) | owner decision: C code | 17 own lines / C | n.m. | N | n.m. | **fails** | RUSTSEC-2023-0061 (2023-09-12; patched `>= 0.9.3`, conflicting bundled version, section 6) | 2026-11-28 (0.14.5 line); 9.6 M |

Unsafe counts: "own" by grep on non-comment source; "transitive" by cargo-geiger (expressions unless stated). Advisories: RustSec commit `7720381ba9643c278c87f0a39c94c5e129d1522d`; OSV queried 2026-12-05. RAW crates are in section 10 only.

## Concrete Recommendations for OpenCDR

One row per format, recommended from available options only. Each format has exactly one open risk; other concerns are in 'Unverified / Open Questions' below.

| Format | Decoder | Encoder | Open risk (one) |
|---|---|---|---|
| PNG | `png` 0.18.1 (MIT OR Apache-2.0): streams rows (0.28 MiB at 4096²); `Err` on hostile data; 0 own unsafe | `png` 0.18.1, streaming writer | Transitive unsafe in the deflate path: `simd-adler32` (28/28 fn unsafe) and `crc32fast`; geiger total 38/49 fn for the crate tree. |
| JPEG | `jpeg-decoder` 0.3.2 (MIT OR Apache-2.0), `default-features = false`: DCT scaling 1/2, 1/4, 1/8 (native 1.2 MiB at 1/8; wasm32 3.75 MiB, 5.1); 16 own unsafe lines; cargo-geiger failed, so transitive unsafe is unknown | `jpeg-encoder` 0.7.1: **owner decision** (IJG terms; default build has 0 unsafe) | `decode()` aborts on a 65535² header (4 GiB request), so the guest must check dimensions between `read_info` and `decode`. In wasm32 the same full decode panics (5.1), and the 1/8-scaled decode of that header runs to the fuel bound, so a time budget is needed as well as a memory cap. A 4096² photo scaled to 512² needs 3.75 MiB of linear memory in wasm (5.1). |
| GIF | `gif` 0.14.2 (MIT OR Apache-2.0), chunked `fill_buffer` path (0.10 MiB at 4096²); `forbid(unsafe_code)`, `no_std` | `gif` 0.14.2, whole-frame `write_frame` | `read_next_frame` allocates whole frames and `MemoryLimit` defaults to `Unlimited`; the guest must use the chunked path or the policy must set a limit. |
| WebP | `image-webp` 0.2.5 (MIT OR Apache-2.0), `forbid(unsafe_code)`, lossy, lossless and animated decode, no C | `image-webp` 0.2.5 lossless (its default). The lossy encoder is open (7.5: 4.5 to 5.8 dB below `webp-lossy` 0.2.0 at 0.5 to 2 bpp). **Owner decision**: which lossy encoder, and lossy vs lossless default. | Whole-frame decode, no scaling. Peak memory, checked on the measured still RGB and RGBA VP8 and VP8L cases only (4.1): ≈ 4.6 B/px (lossy RGB), 7 B/px (lossless RGB), 10.5 B/px (lossy with alpha) of W×H. The dimension cap in pixels is necessary but not sufficient; the enforced bound is the guest memory ceiling, which traps (5.1). `set_memory_limit` does not bound pixel buffers (4.2). |
| BMP | `tinybmp` 0.7.0 (MIT OR Apache-2.0), `deny(unsafe_code)` on its own code | in-house writer (no crate; about 60 lines; needs its own fuzz target); architect decision | The whole input must be resident (its size belongs in the resource model), and one unidentified dependency carries 114/131 unsafe expressions. |
| TIFF | `tiff` 0.11.3 (MIT) with `default-features = false` and `features = ["fax"]` (CCITT), per-strip streaming (0.19 MiB at 4096²) | `tiff` 0.11.3, Uncompressed and PackBits only | `tiff` has 2 own `unsafe` blocks (`bytecast.rs`) and its default `jpeg` feature pulls in `zune-jpeg`; the recommended feature set's transitive unsafe count is not measured. Per-strip reads only help if the file has several strips: a Pillow-written TIFF is one strip (5.1). |

## Unverified / Open Questions
- **Extra risks moved here** (the recommendation table lists one per format):
  - PNG: no scaled decode, so the guest must resample rows itself (unverified design cost).
  - PNG interlaced (Adam7): raster-order output probably needs the whole frame (not measured).
  - JPEG: progressive files keep a full coefficient plane even when scaled (measured at 1/8 only); 1/2 and 1/4 not measured for progressive.
  - JPEG: `jpeg-decoder` last released 2025-06-21; its maintenance status is not assessed.
  - GIF: `gif`'s interlaced frames ("deinterlaces the result") may need an internal full-frame buffer (unverified).
  - WebP: `webpkit` lossless row streaming is documented but not measured.
  - WebP: lossless RGBA (8 B/px predicted), the animation path (`read_frame`), and the Huffman-group and colour-cache cost of hostile VP8L headers are not measured (4.1).
  - WebP quality: a rate-distortion sweep on three small real photographs (7.5). Open: a corpus of at least 30 photographs, a perceptual metric, and a per-encoder map from quality to a measured target.
  - WebP: the lossy path of `image-webp` 0.2.5 has 32 tests; no `fuzz/` directory is shipped in its tarball, and upstream fuzzing was not checked.
  - BMP: `tinybmp` coverage of BMP variants is unverified beyond the uncompressed case the probe used; the 114/131 unsafe dependency is unidentified; hostile tested on one file only.
  - TIFF: the baseline feature set's transitive unsafe count is not measured; `fax` 0.2.x vs 0.3.0 difference not analysed.
- **`zune-png` streaming**: no row API found; `decode_raw` and `decode_into` are whole-frame by name only; not measured at 4096².
- **`webpkit` lossless row streaming** is documented (`lossless/decoder.rs:368`) but not measured.
- **Progressive JPEG at 1/2 and 1/4** not measured (only 1/8).
- **wasm32 panics:** the `jpeg-decoder` panic on a 65535² full decode and the `tinybmp` `chunks_exact(0)` panic have backtrace-based causes. Neither is reproduced on a 32-bit native target, and the guests were built without overflow checks. A 32-bit build, with and without overflow checks, is needed before either is reported upstream.
- **Scaled JPEG on a lying header:** measured only to the 2·10¹⁰-instruction fuel bound (indicative 1.4 to 2.2 s under concurrent load). The time for a real truncated 65535² scaled decode to finish, if it does, is not known.
- **TIFF strips:** only Pillow's single strip and the probe's 16-row strips were measured. Intermediate `RowsPerStrip` values were not.
- **GIF fingerprint:** the guest's checksum folds the final 64 KiB chunk, including stale bytes. It is a deterministic fingerprint, not a pixel hash.
- **Memory cap on a JavaScript host:** this run set no memory cap on V8's exported memory, and the uncapped WebP hostile case returned `Err` after 1793 MiB. Whether a JavaScript host can cap a guest's exported memory is unverified. Node also needs a time bound, which this run did not apply.
- **Photographs:** three photographs of 300 to 600 px. A default needs a larger and more varied set.
- **Timings:** no timing claim is made from the probes, because builds ran concurrently.
- **libwebp:** other libwebp CVEs were not surveyed. `libwebp-sys` 0.9.6's 31 non-fix hunks in `vp8l_dec.c` and its other differences from v1.3.2 are not classified (6.1). `libwebp-sys` 0.14.5 was verified for CVE-2023-4863 only.
- **libwebp C numbers (7.3, 7.5)** are for libwebp-sys 0.9.6, a post-1.3.1 snapshot that contains the fix (6.1). The 0.14.5 line was not probed for the curve.
- **oxideav-vp8's real status:** the crate describes itself as a scaffold; 120 `.rs` files and 2 unimplemented/todo markers were found. Whether its encoder is complete is unverified.
- **`vaam-image-webp`'s `todo!()`:** unreached by grep (flag set to `false` at line 769, never set `true`); not exercised by any test.
- **Maintainers** of each crate (count, activity): unverified (no GitHub API used). `image-webp`'s organisation is established from the repository URL only.
- **Unmeasured encoders:** `gamut-webp` (trait API), `webp-rust` (lossless only), `vp8-encoder`, `webp-anim` (C), `fast-webp`, `otf-pixels-codec-webp`, `ai-image-webp`, `wml2`: source or metadata checks only.
- **`tiny-webp` geiger** failed because default features pull the CLI; re-check with `default-features = false`.
- **`jpeg-decoder` geiger** failed to build on the host (cause unknown); our own grep count is used instead.
- **`fax` 0.3.0 vs 0.2.x:** `tiff` resolves `fax` 0.2.7; the standalone `fax` 0.3.0 was built for wasm32 but not used by `tiff`.
- **RAW breadth** of `rawkit`: not checked (section 10).

## Sources
- crates.io API, queried 2026-12-05: `https://crates.io/api/v1/crates/<name>` for all names above (metadata: `updated_at`, `downloads`, `max_stable_version`, `repository`, `license` where present).
- Crate tarballs: `https://static.crates.io/crates/<name>/<name>-<version>.crate` (the crates named in sections 2, 5, 7.2 and 8).
- RustSec advisory database: `https://github.com/rustsec/advisory-db`, commit `7720381ba9643c278c87f0a39c94c5e129d1522d`. Advisories cited: RUSTSEC-2019-0014, RUSTSEC-2020-0073, RUSTSEC-2020-0165, RUSTSEC-2023-0060, RUSTSEC-2023-0061, RUSTSEC-2024-0401, RUSTSEC-2024-0443.
- OSV: `https://api.osv.dev/v1/query` (ecosystem `crates.io`), 2026-12-05.
- NVD: `https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2023-4863`, `…cveId=CVE-2023-5129`, `…cveId=CVE-2026-111272`.
- TIFF 6.0: `https://www.itu.int/itudoc/itu-t/com16/tiff-fx/docs/tiff6.pdf` (Part 1 Baseline TIFF; compression values 1, 2, 32773; LZW moved out of Part 1 for licensing).
- LibRaw: `https://www.libraw.org/about` and `https://github.com/LibRaw/LibRaw` (LICENSE.LGPL, LICENSE.CDDL).
- Repositories named in the tables (from crates.io `repository` fields): `image-rs/image-png`, `image-rs/image-webp`, `image-rs/image-tiff`, `image-rs/image-gif`, `image-rs/jpeg-decoder`, `vstroebel/jpeg-encoder`, `etemesi254/zune-image`, `embedded-graphics/tinybmp`, `sondrele/rust-bmp`, `P4suta/webpkit`, `AlakazamLabs/webp`, `tola-rs/tola-ssg`, `OxideAV/oxideav-webp`, `OxideAV/oxideav-vp8`, `vaam-apps/vaam-image-webp`, `hey-jj/tiny-webp`, `justin13888/gamut`, `mith-mmk/webp-rust`, `imazen/zenwebp`, `jaredforth/webp`, `NoXF/libwebp-sys`, `pedrocr/rawloader`, `dnglab/dnglab`, `pedrocr/imagepipe`, `qdwang/quickraw`, `GraphiteEditor/Graphite` (rawkit).
- Source paths (crate tarballs, read-only): `png-0.18.1/src/decoder/mod.rs:66,84,96-108,516`; `png-0.18.1/src/encoder.rs:1066`; `jpeg-decoder-0.3.2/src/decoder.rs:124,278,293`; `jpeg-decoder-0.3.2/src/idct.rs:10-25`; `zune-jpeg-0.5.15/src/decoder.rs:215`; `zune-png-0.5.2/src/decoder.rs:588,683`; `gif-0.14.2/src/reader/mod.rs:469,519,549,554-560`; `image-webp-0.2.5/src/decoder.rs:551-553,659-665,669,752`; `image-webp-0.2.5/src/lossless/encoder/mod.rs:121-135`; `tiff-0.11.3/src/decoder/mod.rs:1245,1360,1409`; `tiff-0.11.3/src/encoder/mod.rs:195,753,857`; `tiff-0.11.3/Cargo.toml:47,110-113`; `tinybmp-0.7.0/src/raw_bmp.rs:102`; `libwebp-sys-0.14.5/vendor/src/webp/decode.h:455` and `vendor/README.md` (v1.6.0); `libwebp-sys-0.9.6/vendor/README.md` (v1.3.1), `vendor/src/dec/vp8l_dec.c`, `vendor/src/utils/huffman_utils.c:80,217`; `webpkit-0.1.0/src/lib.rs:350,380-390`; `webpkit-0.1.0/src/lossless/decoder.rs:368`; `jpeg-encoder-0.7.1/LICENSE-IJG`; `mozjpeg-0.10.13/src/decompress.rs:435`; `vaam-image-webp-0.1.0/src/lossy/encoder.rs:769,837,928-930`.
- Local probe evidence (scratch, not committed; see section 1 for reproduction limits): `scratchpad/codecs/` holds the `codec-probe` crate, `probe-tola`, the generators, the cargo-geiger per-member outputs (`geiger-<member>.txt`, `geiger-summary.txt`), the WASM build logs (`wasm-build2.log`, `wasm-enc-build.log`), and the licence-tree workspace.
- Scratch inputs and outputs, not committed: `scratchpad/ws/` (members `wprobe`, `encsweep`, `host`, `guest`), `scratchpad/scripts/` (`get_photos.py`, `make_inputs.py`, `make_big.py`, `make_rgba.py`, `rgb_to_png.py`, `tiff_tags.py`, `measure_rd.py`, `matched_rate.py`, `wasm_node.mjs`), `scratchpad/rd/` (7.5 CSVs), `scratchpad/big/` (WebP inputs and outputs), `scratchpad/wasm-run.log` (5.1), `scratchpad/libwebp-dl/` (6.1 tarballs). Versions: wasmtime 51.0.1 (crates.io), Node v26.14.0, Pillow 13.0.0, numpy 2.5.5, scikit-image 0.26.0 (resolved by `uv run --no-project`).
- libwebp upstream tarballs `v1.3.1`, `v1.3.2`, `v1.6.0` (`https://github.com/webmproject/libwebp/archive/refs/tags/v<ver>.tar.gz`) and the fix patch `https://github.com/webmproject/libwebp/commit/902bc919.patch` (fetched 2026-12-05).
- Photograph licences: `https://scikit-image.org/docs/stable/api/skimage.data.html` (`astronaut`: NASA, public domain; `chelsea`: CC0; `coffee`: CC0), fetched 2026-12-05.
