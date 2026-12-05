# C codecs in WASM: re-survey of image codecs (issue #75)
- Node: #75 - Author: researcher - Date: 2026-12-05
- Overlaps #60: the WebP items of #60 (libwebp CVE status, WebP memory model, a wasm runtime run, rate-distortion) are settled here. This note supersedes the "owner decision: C code" rows of [image-codecs](image-codecs.md).

Units and terms: memory in MiB (2^20 B); file sizes in B or KB (1 KB = 1000 B) and MB (10^6 B); GB only where a source records it. bpp = bits per pixel. ULP = unit in the last place (the smallest step of a float). PSNR = peak signal-to-noise ratio in dB; SSIM = structural similarity index (1 = identical). RD = rate-distortion (quality at a given bpp). IR = intermediate representation. exnref = WebAssembly exception-reference handling. JERR = libjpeg error code. NVD = US National Vulnerability Database.

## TL;DR
- The C candidates that [image-codecs](image-codecs.md) left as "owner decision: C code" are built as zero-import `wasm32-wasip1` guests and run under wasmtime (Python) and V8 (Node): libjpeg-turbo 3.2.1, mozjpeg v4.1.5, zlib 1.4, zlib-ng 2.3.3, libwebp 1.6.0, libpng 1.6.59, giflib 6.1.3 and 5.2.2, libtiff 4.7.2. Every module has 0 imports (mozjpeg only with the research-only stdio stubs; libtiff and giflib with their stub sets).
- Determinism is tested at the stated sizes, not proven: decode 21/21 cases equal native, wasmtime and V8; libwebp encode 48/48 photo configurations and 101/101 quality values equal native and wasmtime. The libjpeg-turbo encoder traps on wasm (open item).
- **Where C wins on measurement:**
  - **WebP decode (libwebp 1.6.0):** a lossy RGB 4096² decode peaks at 48.83 MiB on wasm. The image-webp figure of 73.6 MiB is a native count from [image-codecs](image-codecs.md) 4.1, so the two are not like-for-like. Scaled 512² lossy RGBA output peaks at 1.74 MiB; image-webp cannot scale. Under a 256 MiB cap the tested lossy 16383² input returned a typed status, where image-webp trapped.
  - **Target size bounds memory only for lossy RGB without alpha.** Alpha and lossless decode at full resolution (lossless RGBA about 135 MiB at 4096² full), so the policy needs a memory bound for those modes.
  - **JPEG decode (libjpeg-turbo 3.2.1):** rows stream; 1/8 scale peaks at 0.88 MiB, against 3.75 MiB for jpeg-decoder (survey, wasm32, different file).
  - **WebP lossy encode (libwebp 1.6.0 method 4):** 31.78 / 35.15 dB at 0.5 / 1.0 bpp, against 27.51 / 30.12 dB for image-webp lossy; within 0.2 dB of webp-lossy 0.2.0.
  - **TIFF single uncompressed strip (libtiff):** streams at 0.10 MiB, against 48 MiB for tiff 0.11.3 (cited, not streamed).
- **Where C does not win enough to switch:** PNG (libpng is smaller in wasm, 185.1 KB against 237.0 KB for png, and streams at 0.08 MiB against 0.28 MiB; png encodes 1.7x faster and libpng's output is 7.6% smaller; libpng needs the exnref build and has 82 NVD hits, so png is kept); GIF (giflib is 30.6 KB in wasm, but its library paths carry CVEs, see the GIF decision row); DEFLATE (zlib and zlib-ng give no size gain); JPEG encode (mozjpeg is +0.7 to +1.2 dB at matched rate, but 149.1 MiB RSS at 4096²); libwebp lossless (12-19% smaller, 50-90x slower); BMP (no permissive streaming C codec found).
- **Format level:** C codecs are allowed (owner decision on #3). The open choice is which codec each format uses, on merit (licence, scaled decode, memory, determinism) and on risk. For WebP lossy encode the residual risk is stated in decision 2.
- The two most consequential choices: C decoders inside the decoder VM (decisions 1 and 3) and the WebP lossy encoder after the verifier (decision 2).

## Recommendation per format and direction

| Format / direction | Pick | Alternative compared | Reason in numbers | Status |
|---|---|---|---|---|
| JPEG decode | libjpeg-turbo 3.2.1 | jpeg-decoder 0.3.2 | Rows stream; 1/8 scale 0.88 MiB against 3.75 MiB (survey, other file). Header refused above 65500 before allocation (JERR 41) | owner decision 3 |
| JPEG encode | keep jpeg-encoder 0.7.1 | mozjpeg v4.1.5 | mozjpeg +0.7 to +1.2 dB at matched rate; 149.1 MiB RSS against 50.5 MiB at 4096²; four stdio stubs | recommended; revisit mozjpeg |
| JPEG encode, libjpeg-turbo | not recommended | jpeg-encoder 0.7.1 | wasm trap inside `jpeg_start_compress`; native output correct | open item |
| PNG decode | keep png 0.18.1 | libpng 1.6.59 | Stream heap 0.08 MiB (libpng) against 0.28 MiB (png); libpng needs the exnref build; 82 NVD hits | recommended |
| PNG encode | keep png 0.18.1 | libpng 1.6.59 | libpng output 7.6% smaller; 10.8 s against 6.2 s native (1.7x) | recommended |
| GIF decode | keep gif 0.14.2 | giflib 6.1.3 | Stream heap 0.03 MiB; giflib 15 NVD hits, including CVE-2018-11489, CVE-2018-11490, CVE-2019-15133, CVE-2026-23868 (library paths) | recommended |
| GIF encode | keep gif 0.14.2 | giflib 6.1.3 | giflib streams rows (`EGifPutLine`); gif writes whole frames; both round-trip exactly | recommended; owner trade-off |
| WebP decode | libwebp 1.6.0 | image-webp 0.2.5 | Lossy RGB 4096² 48.83 MiB (wasm) against 73.6 MiB (native count); scaled 512² 1.74 MiB; typed status where image-webp traps | owner decision 1 |
| WebP encode, lossy | libwebp 1.6.0 method 4 | image-webp 0.2.5 lossy; webp-lossy 0.2.0 | 31.78 / 35.15 dB at 0.5 / 1.0 bpp against 27.51 / 30.12 (image-webp) and 31.96 / 35.25 (webp-lossy) | owner decision 2 |
| WebP encode, lossless | image-webp 0.2.5 lossless | libwebp 1.6.0 `-z 6` | libwebp 12-19% smaller; 50-90x slower (143-179 ms against 2-3 ms at 512²) | recommended; both stated |
| BMP decode and encode | keep tinybmp and in-house writer | stb_image (MIT or public domain) | No permissive streaming C BMP codec found; stb_image is whole-frame | recommended |
| TIFF decode | keep tiff 0.11.3 | libtiff 4.7.2 | Raw single strip streams at 0.10 MiB against 48 MiB (cited); libtiff carries the BSD-4-Clause LZW file and 286 NVD hits | owner decision 5 if libtiff |
| TIFF encode | keep tiff 0.11.3 | libtiff 4.7.2 | libtiff output sha256 equal on three hosts; whole-buffer output reached the 256 MiB cap before the 1.5x growth fix | recommended |
| DEFLATE under PNG and TIFF | keep miniz_oxide (via flate2) and fdeflate | zlib 1.4, zlib-ng 2.3.3 | L6 output: zlib 25,258,709 B; miniz_oxide 25,287,450 B (+0.11%); zlib-ng 26,491,474 B. State 0.26-0.34 MiB for all three | recommended; no C gain |

## Owner decisions

Each decision states its question first. C codecs are allowed (owner decision on #3); these are the per-format choices on merit and risk.

**1. libwebp (C, 1.6.0) for WebP decode.**
Question: adopt libwebp C in the decoder VM for WebP decode, or keep image-webp?
- Options: (a) libwebp 1.6.0 in the decoder VM; (b) image-webp 0.2.5 (pure Rust, `forbid(unsafe)` per the libwebp survey; lossy needs 2.5x the internal memory and has no scaling).
- Consequence: the C decoder runs in the decoder VM, and the verifier checks what crosses it. libwebp has no dimension check (a VP8L width of 16384 decodes), so the policy bounds dimensions before decode.
- Corpus and fuzz: a decoder fuzz target (libwebp ships `tests/fuzzer/dec_fuzzer.cc`, `animdecoder_fuzzer.cc`, `huffman_fuzzer.cc`; not run here). Inert corpus entries via `cve-lab`, with expected outcome: CVE-2023-4863 (Huffman-table overflow class); the pre-1.0.1 CVEs (CVE-2016-9085, CVE-2016-9969, CVE-2018-25009 to 25014, CVE-2020-36328 to 36332); the 28-byte zero-bit VP8L file at 16383² (2 GiB, 8 B/px); a VP8L header of width 16384; 16383² and 65535² headers; an animation canvas of 2 x W x H x 4 B.
- **Recommendation: (a),** with those entries and bounds.

**2. WebP lossy encoder: libwebp C, or a pure-Rust encoder.**
Question: which encoder runs after the verifier, given that its output file is the product?
- Residual risk, plainly: the verified IR carries attacker-chosen pixel values. CVE-2023-1999 is a use-after-free in libwebp's lossless encoder path (`ApplyFiltersAndEncode`, fixed in 1.3.1, `NEWS:55-58`); this note makes no claim about which input triggers it. The sandbox contains a compromised encoder VM. The output file is the product, and no later stage inspects it, so the wall does not make that file trustworthy. It bounds what the encoder is fed, not what the encoder writes.
- Options:
  - (a) libwebp 1.6.0 lossy and lossless encoder in the encoder VM, conditional on the corpus and fuzz conditions below. The WebP lossless row recommends image-webp lossless, which avoids the libwebp lossless path; option (a) as written includes that path.
  - (b) A pure-Rust encoder: webp-lossy 0.2.0 or image-webp 0.2.5. image-webp is `forbid(unsafe)` per the libwebp survey; webp-lossy's unsafe status is unverified.
  - (c) A C encoder plus a post-encode check: decode the output with an independent pure-Rust decoder (image-webp) and compare with the IR; or use C for lossless only.
- Consequence: the default libwebp settings fail at 16383² (status 6, `PARTITION0_OVERFLOW`) after 162 s native CPU for the smooth photo and 203 s for the synthetic input (measurement table). The policy needs a `segments` setting and a time bound above 15872². `segments=1` encodes 16383² in 9.5 s native.
- Quality: libwebp is 31.78 / 35.15 dB at 0.5 / 1.0 bpp; webp-lossy is 31.96 / 35.25 dB, within 0.2 dB.
- Why libwebp is the only candidate measured at 16383²: that is a performance-of-measurement reason, not a quality reason. webp-lossy's 16383² behaviour was not measured.
- Corpus and fuzz: an IR-fed encoder fuzz target; a CVE-2023-1999-class corpus entry (inert, via `cve-lab`); a 16383² IR with default segments (expected status 6), and a time-bound test.
- **Recommendation: (a) with those conditions.** (c) is the stronger variant: it adds an independent check of the output file, which (a) lacks. Choose (c) if the owner accepts the extra decode cost.

**3. libjpeg-turbo 3.2.1 for JPEG decode.**
Question: adopt libjpeg-turbo (C) in the decoder VM, or keep jpeg-decoder?
- Options: (a) libjpeg-turbo 3.2.1; (b) jpeg-decoder 0.3.2 (pure Rust, scales; aborts inside `decode()` on a 65535² header; no row streaming; 74.56 MiB at full scale).
- Consequence: fuel must scale with pixels. A valid 65500² image at 1/8 costs 5.82·10^10 fuel (about 13.6 per input pixel) and 4.6 s on wasmtime; a fixed 2·10^10 refuses a legal image. Progressive coefficient planes take 48.8 MiB at every scale, so the policy refuses progressive above a pixel count or sizes its cap for 3 B/px. libjpeg's error path traps by design; the host reads the error code after the trap and maps trap plus code to a typed `Rejected`. The shipped licence text must carry the IJG notice and the README sentence.
- Corpus and fuzz: a decoder fuzz target (the tarball ships OSS-Fuzz harnesses under `fuzz/`; not run here). Inert corpus entries via `cve-lab`: 65500 and 65535 headers; a progressive image with its 48.8 MiB coefficient planes; CVE-2023-2804 (merged upsampling in `jdmrgext.c`; off this path only while the guest keeps `do_fancy_upsampling` TRUE); CVE-2020-35538 (`jcopy_sample_rows` null dereference on crafted input; not analysed for this build).
- **Recommendation: (a).**

**4. WebP output default: lossy or lossless.**
Question: what WebP output does the policy produce when it names no mode?
- Options: (a) lossy, q70 method 4, by default, with lossless on explicit request. Measured at astronaut 512²: 24.5 KB, 0.75 bpp, 34.4 dB. (b) lossless by default: 340,938 B for the same image, about 14x larger.
- Consequence: a lossy default changes output bytes relative to the decoded pixels. Generational loss (re-encoding lossy output repeatedly) was not measured. The IR carries no input-mode flag, so "match the input" would be an IR change (skill `ir-contract`), not a policy default.
- **Recommendation: (a).**

**5. libtiff's LZW clause, only if libtiff is adopted.**
Question: adopt libtiff at all, and if so with LZW?
- Options: (a) keep tiff 0.11.3 (LZW through `weezl`, MIT OR Apache-2.0); (b) libtiff with `-Dlzw=OFF`; (c) libtiff with LZW and its BSD-4-Clause advertising clause.
- Consequence of (b): LZW is removed, saving 8,276 B raw and 3,848 B gzip; an LZW file fails with the typed `strip read failed`. Whether the advertising clause requires an acknowledgement is a legal reading not made here.
- **Recommendation: (a).** Choose (b) only if single-strip uncompressed streaming is required.

**6. Determinism oracle and libm.**
Question: which reference can the golden hashes be compared with?
- Sample sizes behind the determinism claim: decode 21 cases, native against wasmtime and V8; libwebp encode 48 photo configurations and 101 quality values, native against wasmtime; 3 encode cases, native against V8; mozjpeg encode on one 512² image; about 150 encodes in total. Not tested: `target_PSNR` and `target_size`.
- Measured libm difference (glibc 2.41 against wasi-libc): `pow` differs by 1 ULP on 0.037-0.061% of grid points; `log10` by 2 ULP on 28.8%.
- **Correction on `log10`:** it is not only PSNR statistics. `webp_enc.c:118` sets `do_search` when `target_PSNR > 0` or `target_size > 0`. With `do_search` and no size search (`do_size_search` is `target_size != 0`, `frame_enc.c:55`), `frame_enc.c:614` and `:865` take the else branch and set the search value by `GetPSNR`, whose `log10` is at `frame_enc.c:560`; that value drives the quantiser search (`frame_enc.c:665-670`). So with `target_PSNR` set and `target_size` 0, a 2 ULP `log10` difference can change output. With `target_size` set, `frame_enc.c:612` and `:863` take the value from the size, and `log10` is not on that path. `webp_enc.c:272` (`GetPSNR` for stats) is statistics only. The battery's recorded knobs (quality, method, lossless presets, segments, sns, filter, sharp, sharpyuv, alpha, exact, pass, alphaq, partition limit) do not include `target_PSNR` or `target_size`. Either forbid those knobs, or add them to the battery before relying on the result.
- `pow` also feeds the RGB-to-YUV gamma tables (`picture_csp_enc.c:36`, `:116`) and sharp-YUV (`sharpyuv_gamma.c:51,68`).
- Reading, not proven: every host runs the same wasm bytes, and wasm float operations follow IEEE 754. The core spec allows NaN-payload nondeterminism; this was not re-checked here. So the libm difference matters for a native reference oracle, not for cross-host output.
- Options: (a) a native reference built against the same libm (wasi-libc's musl libm, MIT); (b) wasm-vs-wasm (wasmtime against V8) plus golden hashes; (c) a libwebp-owned `pow` (a fork; changes output).
- **Recommendation: (b),** with golden hashes that pin wasi-sdk 34.0 (libm comes from wasi-libc), and a CI failure on drift. Never ship a native libwebp.

Options recorded but not decided: mozjpeg (revisit), libpng, giflib, and the libjpeg-turbo encoder (after its trap is fixed).

## Inputs for ADR #22 and #23
Only what was measured in this survey. Policy keys are the architect's; where a bound is needed it is written as "a policy bound on <thing>".
- **Pixel formats emitted:** libwebp RGB (lossy without alpha) or RGBA; libpng RGBA (4096² full output 64 MiB); libtiff RGBA; giflib indices (4096² indices 16 MiB); libjpeg channel count not recorded (row buffer); png and gif stream rows.
- **Working-set formulas:**
  - libwebp lossy RGB(A) without alpha: output + input + 127 B per column (lossy RGB 4096² 48.83 MiB; 127 B x 16383 columns = 2.08 MB).
  - Alpha: +6.0 B/px at full resolution, whatever the output size.
  - Lossless: +4 B/px at full frame, whatever the output size; decoded RGBA costs 8 B/px (the 28-byte zero-bit VP8L file at 16383² peaks at 2,048.82 MiB).
  - Animation: canvas 2 x W x H x 4 B, plus about 60-76 B per frame of demux state.
  - libwebp lossy encode: about 4 B/px beyond the RGB input, about 7 B/px with it.
  - libpng: streamed heap about 0.08 MiB; full frame W x H x 4 B.
  - giflib: streamed heap about 0.03 MiB; full frame W x H (16.02 MiB at 4096²).
  - libtiff: a raw single strip streams at 0.10 MiB; compressed strips 0.14-0.20 MiB; a full LZW single strip 64.14 MiB.
  - libjpeg: baseline is input plus a constant (1.00 MiB full, 0.88 MiB at 1/8 at 4096² with the input copy included); progressive coefficient planes 48.8 MiB at 4096² at any scale, 3 B/px.
- **Time and fuel scaling:** 13.6 fuel per input pixel for a valid 65500² JPEG at 1/8 (wasmtime, 5.82·10^10 fuel, 4.6 s); libwebp encode at 16383² with default segments exceeds 162 s native CPU before failing, with `segments=1` 9.5 s native.
- **Metadata handling:** not measured.

## Developer Experience Implications
- **Fewest words:** a target size bounds memory for lossy RGB without alpha: libwebp scaled 512² RGBA peaks at 1.74 MiB, libjpeg at 1/8 at 0.88 MiB. Alpha and lossless decode at full resolution (lossless RGBA about 135 MiB at 4096² full), so for those modes the policy needs a memory bound. For PNG and GIF row streaming, a dimension bound plus a streamed read fixes memory; a full-frame read does not.
- **Defaults that make "any file in, something that fits out" true:**
  1. A dimension check before any decode, since libwebp has none.
  2. A fuel budget that scales with pixel count, never a fixed number (decision 3).
  3. WebP output lossy at q70 method 4 by default, lossless on request (decision 4).
  4. Progressive JPEG refused above a pixel count (decision 3).
  5. libwebp status 1 (out of memory under the cap) and libjpeg JERR 49 (memory limit exceeded) map to a typed `Rejected` that names the cap key and its value. They never echo the library's message text.
- **What a developer must know:** a lossy default changes output bytes. Quality numbers are not comparable across encoders ([image-codecs](image-codecs.md) 7.3).

## Licence table

| Component (pin) | SPDX / licence | Evidence | In shipped WASM | Note |
|---|---|---|---|---|
| libjpeg-turbo 3.2.1 | IJG (SPDX IJG; accepted #70) and BSD-3-Clause; zlib for SIMD files (not built) | `LICENSE.md:4-13` (IJG, modified 3-clause BSD); `LICENSE.md:37-39` (SIMD, zlib); BSD text `LICENSE.md:119-122` | yes (decoder, encoder) | `WITH_SIMD=0`; `jna/README.md` has a GPL mention, `jna/` not built |
| mozjpeg v4.1.5 | IJG, modified BSD, zlib | `LICENSE.md:4-19`; copyright `LICENSE.md:94-95`; zlib note `LICENSE.md:125` | yes | grep found 0 `*.c`/`*.h` files with MPL, Apache or GPL headers |
| zlib 1.4 | Zlib | `LICENSE` line 3 (1995-2026 Gailly and Adler) | yes | `gz*.c` excluded (stdio); `-DZ_SOLO` in the build |
| zlib-ng 2.3.3 | Zlib | `LICENSE.md:1-19` | yes | `arch/generic` only; `arch/arm` and `arch/power` files not compiled |
| libwebp 1.6.0 (`src/{dec,dsp,enc,utils,demux}`) | BSD-3-Clause, plus WebM "Additional IP Rights Grant (Patents)" | `COPYING:1-22`; `PATENTS:1-` (patent grant ends on patent litigation against the implementation) | yes | no third-party copyright line in 176 `.c`/`.h` files (grep) |
| libwebp `sharpyuv/` | BSD-3-Clause and PATENTS | `sharpyuv/sharpyuv.c:1-8` | yes | encoder `use_sharp_yuv` path |
| libpng 1.6.59 | libpng-2.0 (PNG Reference Library License v2) | `src/libpng-1.6.59/LICENSE:4` | yes | SIMD directories not compiled; Category A under the ASF policy |
| giflib 6.1.3 (and 5.2.2) | MIT | `giflib-6.1.3/COPYING:1`; SPDX on library files, e.g. `dgif_lib.c:10`, `egif_lib.c:10` | yes | tools not built |
| libtiff 4.7.2 core | libtiff (HPND-style notice) | `src/tiff-4.7.2/LICENSE.md:3-12` | yes | Category A |
| libtiff `tif_lzw.c` | BSD-4-Clause (University of California advertising clause) | `libtiff/tif_lzw.c:1463-1475`; `LICENSE.md:40-44` | yes unless `-Dlzw=OFF` | Apache category X; the only file with the advertising clause |
| wasi-libc | Apache-2.0 WITH LLVM-exception, Apache-2.0, MIT; dlmalloc CC0; musl MIT; cloudlibc BSD-2 | upstream `LICENSE` (URL on `main`: `https://raw.githubusercontent.com/WebAssembly/wasi-libc/main/LICENSE`) | yes (`malloc`, `pow`, `log10`) | notices needed when shipped |
| compiler-rt builtins (wasi-sdk 34.0) | Apache-2.0 WITH LLVM-exception | unverified: the pinned SDK tarball carries no LICENSE files | yes (small) | exact files linked not listed |
| IJG terms in jpeg-encoder 0.7.1 | (MIT OR Apache-2.0) AND IJG | survey 8 (tarball) | only if chosen | accepted in #70 |
| flate2 1.1.11 / miniz_oxide 0.9.1 / fdeflate 0.3.7 | MIT OR Apache-2.0 / MIT OR Zlib OR Apache-2.0 / MIT OR Apache-2.0 | survey 8 (tarball) | yes | pure Rust |
| png 0.18.1 | MIT OR Apache-2.0 | [image-codecs](image-codecs.md) survey table | yes | pure Rust |
| stb_image.h (reference, not built) | MIT or public domain | `stb_image.h:7776` (sha256 `dfc2aadd…2e020`) | no | BMP reference only |

**Third-party notices (open).** A shipped build needs: the IJG notice and the README sentence "based in part on the work of the Independent JPEG Group" (`README.ijg`); the libwebp BSD-3 text and PATENTS grant; the libpng licence; the giflib MIT notice; the zlib notice; the libtiff notice (plus the BSD-4-Clause acknowledgement if LZW is kept); the wasi-libc notices. The generated third-party notices file is not written yet.

## Measurement

Sizes: wasm raw and gzip -9, in KB. "Hostile" means an inert header or file that claims a 65535² or 16383² image. Peaks are guest-allocator high-water (wasm, input copy included where stated).

### Candidates

| Candidate (pin) | Role | Raw / gzip-9 (KB) | Imports | Hostile header peak | Scaled / streaming | Determinism and reproducibility |
|---|---|---|---|---|---|---|
| libjpeg-turbo 3.2.1 | decode | 366.3 / 103.3 | 0 | 65535² refused at header (JERR 41), 0.12 MiB | 1/8 at 0.88 MiB; rows streamed | equal at 4 scales, baseline and progressive (native, wasmtime, V8); `libjpeg.a` identical on two builds |
| mozjpeg v4.1.5 | encode | 449.6 / 73.2 (4 stdio stubs) | 0 with stubs (4 WASI imports without) | n/a | default 149.1 MiB RSS native (1.16 s); base 146.3 MiB RSS native (0.28 s) | equal on one 512² image, modes 3 and 4 (native, wasmtime, V8); reproducibility unverified: not run |
| libjpeg-turbo 3.2.1 | encode | 369.4 / 74.9 | 0 | n/a | base 50.0 MiB RSS native (streams), optimise 97.9 MiB, progressive 97.9 MiB | not equal: wasm trap (open); reproducibility unverified: not run |
| zlib 1.4 | DEFLATE | 86.4 / 37.6 | 0 | n/a | n/a | equal at L1, L6, L9; reproducibility unverified: not run |
| zlib-ng 2.3.3 | DEFLATE | 100.7 / 42.8 | 0 | n/a | n/a | equal at L1, L6, L9; reproducibility unverified: not run |
| libwebp 1.6.0 decode | decode | 151.2 / 56.2 (decode only) | 0 | lossy 16383² at 256 MiB cap: status 1; input 1.9 MB | scaled 512² (lossy, no alpha); output is one buffer, rows not released | 21/21 cases equal (native, wasmtime, V8) |
| libwebp 1.6.0 encode (with demux) | encode | 369.0 / 148.7 (full) | 0 | n/a | n/a | 48/48 photo configurations and 101/101 quality values equal native and wasmtime; 3 cases equal V8; the 5 modules identical on rebuild |
| libpng 1.6.59 + zlib 1.4 | decode and encode | 185.1 / 70.1 | 0 | 65535² stream 0.54 MiB; full `frame allocation failed` | rows streamed, 0.08 MiB | equal in every successful case; rebuilt identical |
| giflib 6.1.3 | decode and encode | 30.6 / 11.2 | 0 | 65535² stream 0.09 MiB; full 0.02 MiB | rows streamed, 0.03 MiB | byte-identical; rebuilt identical |
| giflib 5.2.2 | decode and encode | 30.7 / 11.2 | 0 | as 6.1.3 | as 6.1.3 | equal (matrix); rebuilt identical |
| libtiff 4.7.2 (LZW on) | decode and encode | 400.5 / 103.2 | 0 | 65535² stream 1.50 MiB; full 1.00 MiB | raw single strip 0.10 MiB (chopped to rows) | equal (matrix); encode equal on three hosts; rebuilt identical |
| libtiff 4.7.2, `-Dlzw=OFF` | decode and encode | 392.2 / 99.4 | 0 | not in matrix | not run | not run; reproducibility unverified: built once |
| png 0.18.1 (Rust, opt 3) | decode and encode | 237.0 / 95.7 | 0 | typed error; 65535² truncated 0.14 MiB | stream heap 0.28 MiB | FNV equal to libpng at 512²; reproducibility unverified: not run |
| jpeg-decoder 0.3.2 | decode (cited) | n/a in this run | n/a | aborts inside `decode()` (4 GiB request) | 1/8 at 3.75 MiB (wasm32, survey) | n/a |

### libwebp decode peaks (wasm, MiB)
Lossy 4096² photo, file 345,924 B.

| Case | Peak (MiB) |
|---|---|
| Full RGBA, lossy | 64.83 |
| Full RGB, lossy | 48.83 |
| Scaled 512² RGBA, lossy, no alpha | 1.74 |
| Scaled 1024² / 2048² RGBA | 4.76 / 16.80 |
| Crop 1024² at (1536,1536) | 4.82 |
| Incremental, 4 KiB / 64 KiB chunks | 65.05 / 65.12 |
| Lossless 4096² RGBA, full / scaled 512² | 135.20 / 72.21 |
| Lossy + alpha 4096² RGBA, full / scaled 512² | 161.09 / 98.00 |
| Lossy 16383² RGBA, full / scaled 512² | 1,027.67 / 4.41 |
| VP8L 16383² zero-bit stream, RGBA (28-byte file), status 0 | 2,048.82 |
| Lossy 16383² at 256 MiB cap | status 1 (out of memory); no trap; input 1.9 MB |
| Animation, 8 frames, 4096² canvas | 128.20 |
| Animation, 8 frames, 512² canvas | 2.20 |
| Animation, 1 frame, 16383² canvas, 256 MiB cap | requested 2,047.76; status -111; no trap |

Typed status without a trap was observed for these tested inputs only: the lossy 16383² at 256 MiB; the zero-bit VP8L 16383² at 256 MiB (status 1); a truncated VP8L 16383² (status 3); a truncated VP8 16383² (status 3); a VP8 16383² with a random first partition (status 7); the 8-frame animation; the 1-frame 16383² animation canvas at the cap. This is not a general claim.

Model fitted to these: lossy RGB(A) peak is about output + input + 127 B per column. Alpha adds 6.0 B/px at full resolution whatever the output size. Lossless adds 4 B/px at full frame. Incremental decode keeps the whole bitstream and the full output.

### libwebp encode (lossy q75 method 4 unless stated)

| Input | Native ms (CPU) | Wasm ms | Output | Peak (MiB) | Result |
|---|---|---|---|---|---|
| 4096² synthetic, lossy | 1,425 | 4,915 | 1,513,068 B | 109.66 | equal to native sha |
| 4096² synthetic, lossless (method 4) | 9,986 | 19,545 | 11,053,124 B | 516.89 | equal to native sha |
| 15872² lossy | 183,484 | not run | 40.1 MB | about 1,678 (recorded as 1.76 GB) | native only |
| 16383² smooth, `segments=4` (default) | 162,072 | not run | fails, status 6 (`PARTITION0_OVERFLOW`) | about 2,070 (recorded as 2.17 GB) | native only |
| 16383² synthetic, `segments=4` (default) | 203,422 | not run | fails, status 6 | about 1,793 (recorded as 1.88 GB) | native only |
| 16383² synthetic, `segments=1`, `partition_limit=100` | 9,516 | 32,001 | 32,164,464 B | 1,753.94 (linear memory 1,755.6) | equal to native sha |
| 16383² synthetic, `segments=1`, method 0 | 5,710 | not run | 38,828,444 B | 1,283.03 | native only |

Lossy encode working set: about 4 B/px beyond the RGB input, about 7 B/px with it. Encode timing is single runs on a loaded machine; the native-to-wasm ratio across these encodes was 2.0-3.5x, and the wasm times are indicative only.

Lossless 512² files (image-webp at `use_lossy=false`). Timing: libwebp `-z 6` takes 143-179 ms native CPU (402-494 ms wasm) against 2-3 ms for image-webp, in the same lossless run:

| Encoder | astronaut 512² | chelsea 451x300 | coffee 600x400 |
|---|---|---|---|
| libwebp `-z 6` (method 4, q75) | 340,938 B | 153,628 B | 339,206 B |
| libwebp `-z 9` (method 6, q100) | 326,438 B | 153,422 B | 336,030 B |
| image-webp 0.2.5 lossless | 388,458 B (3 ms) | 189,484 B (2 ms) | 412,780 B (3 ms) |

Libwebp lossy at 512² astronaut: q70 method 4 is 24.5 KB at 0.75 bpp and 34.4 dB.

### libwebp rate-distortion (matched bpp, three photos, mean; PSNR dB / SSIM)

| Encoder | 0.5 bpp | 1.0 bpp | 2.0 bpp |
|---|---|---|---|
| libwebp 1.6.0 wasm, method 4 | 31.78 / 0.8869 | 35.15 / 0.9378 | 38.30 / 0.9650 |
| libwebp 1.6.0 wasm, method 6 | 31.93 / 0.8877 | 35.25 / 0.9380 | 38.45 / 0.9655 |
| webp-lossy 0.2.0 | 31.96 / 0.8889 | 35.25 / 0.9400 | 38.42 / 0.9672 |
| webpkit 0.1.0 | 30.05 / 0.8460 | 33.26 / 0.9140 | 35.84 / 0.9499 |
| jpeg-encoder 0.7.1 | 29.24 / 0.8308 | 32.76 / 0.9131 | 36.17 / 0.9501 |
| image-webp 0.2.5 lossy | 27.51 / 0.7929 | 30.12 / 0.8652 | 32.67 / 0.9194 |

The libwebp 0.9.6 snapshot is identical to the method-4 row, so the lossy output did not change between those versions at method 4 on these photos. Sample size: three photos of 300-600 px.

### JPEG decode scales (4096² photo; wasmtime, input copy included)

| Scale | Baseline (MiB) | Progressive (MiB) |
|---|---|---|
| Full | 1.00 | 49.0 |
| 1/2 | 0.94 | 48.88 |
| 1/4 | 0.88 | 48.81 |
| 1/8 | 0.88 | 48.81 |

Survey, jpeg-decoder (wasm32, other file, cited): full 74.56 MiB; 1/8 3.75 MiB. Hostile valid 65500² at 1/8 (inert zero scan): 24.19 MiB; fuel 5.82·10^10 (wasmtime); 3.0 s V8, 4.0 s native, 4.6 s wasmtime. Native full 65500² decode: 38.9 s; wasm full 65500² not run. Progressive cap: `max_memory_to_use` at 16 MiB refused (JERR 49, 0.81 MiB); 64 MiB accepted (48.81 MiB).

### JPEG encode rate-distortion (matched bpp, three photos, mean; PSNR dB / SSIM)

| Encoder | 0.5 bpp | 1.0 bpp | 2.0 bpp |
|---|---|---|---|
| mozjpeg v4.1.5 default | 30.42 / 0.861 | 33.49 / 0.920 | 36.88 / 0.957 |
| mozjpeg v4.1.5 base (trellis and scan optimisation off) | 30.33 / 0.857 | 33.47 / 0.917 | 36.75 / 0.955 |
| libjpeg-turbo 3.2.1 encoder, base | 29.30 / 0.832 | 32.90 / 0.913 | 36.41 / 0.953 |
| jpeg-encoder 0.7.1 | 29.24 / 0.831 | 32.76 / 0.913 | 36.17 / 0.950 |

Encode cost at 4096², q75, native: mozjpeg default 1.16 s and 149.1 MiB (585,157 B); mozjpeg base (trellis and scan optimisation off) 0.28 s and 146.3 MiB (658,426 B); jpeg-encoder 0.15 s and 50.5 MiB (788,823 B). libjpeg-turbo 3.2.1 encoder, native only (its wasm build traps, open item 3): base 0.20 s and 50.0 MiB (streams, 788,131 B); optimise 0.22 s and 97.9 MiB (720,514 B); progressive 0.39 s and 97.9 MiB (736,855 B).

### DEFLATE (one `deflate(Z_FINISH)` over 64 MiB RGBA; zlib wrapper, windowBits 15, memLevel 8)

| Library | Level | Output (B) | Native s | V8 / wasmtime ms | Compressor state (MiB) |
|---|---|---|---|---|---|
| zlib 1.4 | 6 | 25,258,709 | 1.564 | 2164 / 2189 | 0.26 |
| zlib 1.4 | 9 | 25,239,218 | 1.692 | 2486 / 2483 | 0.26 |
| zlib-ng 2.3.3 | 6 | 26,491,474 | 0.823 | 1279 / 1429 | 0.33 |
| zlib-ng 2.3.3 | 9 | 25,062,776 | 1.613 | 2116 / 2669 | 0.33 |
| flate2 1.1.11 (miniz_oxide 0.9.1), level 6 (png Balanced) | 6 | 25,287,450 | 1.340 | n/a (native Rust) | 0.34 |
| flate2, level 9 (png High) | 9 | 25,278,542 | 1.418 | n/a (native Rust) | 0.34 |
| fdeflate 0.3.7 (png Fast) | UltraFast | 68,691,282 | 0.097 | n/a | unseparated (output exceeds the 64 MiB pre-size) |

zlib makes 5 `zalloc` calls and zlib-ng 1. Level 1 is omitted: zlib-ng is fastest there (0.397 s) but largest (37,380,829 B). The Rust state is counted with a counting global allocator. Each timing is one run on a shared machine.

### PNG (4096² photo proxy; PNG 31,449,374 B; raw RGBA 64 MiB)

| Case | libpng 1.6.59 | png 0.18.1 |
|---|---|---|
| Stream rows, heap | 0.08 MiB (native 82,490 B) | 0.28 MiB (native 298,272 B) |
| Stream, over input | 0.20 MiB | 1.63 MiB |
| Full decode, heap / output | 0.08 MiB / 64.00 MiB | 64.27 MiB |
| Encode default, output (B) | 30,247,748 | 32,743,239 |
| Encode default, time native / wasmtime / V8 | 10.8 / 18.1 / 12.3 s | 6.2 / 9.3 / 7.3 s |
| Encode level 1 (Fastest), output, native time | 35,481,078 B, 1.3 s | 31,713,391 B, 0.48 s |
| Zero bomb, 8192² (261 KB file, 256 MiB inflated), stream heap | 0.11 MiB | 0.30 MiB |

Hostile 65535² with truncated IDAT: libpng `input ends before the chunk data` after 0 rows (0.54 MiB heap); png `png decoding error` (0.14 MiB). 2³¹-1 x 1: both reject. A complete 9,000,000 B `tEXt`: libpng skips it (0.001 MiB heap); png accepts it (24.6 MiB heap).

### GIF (photo quantised to 256 colours; Pillow non-interlaced GIF 10,081,704 B; output indices 16 MiB)

| Case | giflib 6.1.3 | gif 0.14.2 (cited, not re-run) |
|---|---|---|
| Stream rows, heap | 0.03 MiB | 0.10 MiB, chunked |
| Full frame, heap | 16.02 MiB | 16.0 MiB, whole frame |
| Encode 4096² indexed, output | 10,081,926 B (round trip exact) | 10,081,926 B (round trip exact) |
| Encode time, native / wasm | 1.7 s / 4.0 s | 0.25 s / 0.43 s; runs disagree by 6-7x, so timing is unverified |
| Hostile 65535², stream / full (native) | `gif decoding error`; heap 0.09 / 0.02 MiB | `Err` "Out of Memory" (cited) |

Pillow's default GIF is interlaced: giflib's stream decode rejects it; full decode deinterlaces correctly.

### TIFF (4096² RGBA; Pillow raw, LZW, Deflate and PackBits)

| Case | libtiff 4.7.2 | tiff 0.11.3 (cited) |
|---|---|---|
| Decode stream, raw single strip, heap | 0.10 MiB (wasm); 4096 strips chopped to rows | 48 MiB (single strip, not streamed) |
| Decode stream, LZW / Deflate / PackBits (1024 strips of 4 rows), heap | 0.20 / 0.14 / 0.14 MiB | 0.19 MiB (16-row strips) |
| Decode full, LZW single strip, heap | 64.14 MiB | n/a |
| Encode RGBA, 1 strip, output (B): none / LZW / Deflate / PackBits | 67,109,030 / 56,340,384 / 47,360,312 / 67,534,582 | n/a |
| Encode wasm high-water, none, 1 strip | 227.06 MiB (module cap 256 MiB) | n/a |
| Hostile 65535², stream / full | `strip read failed` (1.50 MiB) / `frame allocation failed` (1.00 MiB) | n/a |
| 150-byte LZW file, `StripByteCounts` 2³¹-1, 4096² | `strip read failed`; 65.00 MiB heap (native) | n/a |

Encode round trips are exact for 1-strip none, LZW, Deflate and PackBits, and for 16-row LZW and Deflate.

### libm: `pow` and `log10`, glibc 2.41 against wasi-libc (200,000-point grid)

| Call (site) | Mismatched | Max ULP |
|---|---|---|
| `pow(x, 1/3)` (`quant_enc.c:338`) | 122 (0.061%) | 1 |
| `pow(2x/3, 0.4+0.5x)` (`quant_enc.c:357` class) | 114 (0.057%) | 1 |
| `pow(2x-1, 0.9)` (`quant_enc.c:419` class) | 74 (0.037%) | 1 |
| `log10(x+0.5)` (`frame_enc.c:560`, reached through `GetPSNR` when `target_PSNR` is set and `target_size` is 0; also `webp_enc.c:272`, stats only) | 57,628 (28.8%) | 2 |

Forcing glibc's non-FMA path changed nothing, so the difference is in the libraries, not glibc's FMA dispatch. No encode output differed in about 150 encodes, including a 101-point quality sweep; those are test results, not proofs. Scope: the battery did not use `target_PSNR` or `target_size` (decision 6).

## How a zero-import C guest is built here

The build scripts and host harnesses are not committed. A reader cannot reproduce these builds from the repository; the commit of the build recipe is a follow-up (open items). The pins and commands below are what the rebuild needs.

**Pins**

| Artifact | Pin | sha256 | Source |
|---|---|---|---|
| wasi-sdk | 34.0 (clang 23.1.0-wasi-sdk) | `b761e3a0721dbae9c09a0059e5fdb2bf917d1b4a8a7b430fb3b5aafb0984b2c4` | build time only |
| libjpeg-turbo | 3.2.1 | `6f5819c51649bce2571a23b1b0cd41eae2f57fc3f8908c7ec9e7047efb65ca13` | `https://github.com/libjpeg-turbo/libjpeg-turbo/archive/refs/tags/3.2.1.tar.gz` |
| mozjpeg | v4.1.5 (newest tag; the release page still shows v4.1.1) | `9fcbb7171f6ac383f5b391175d6fb3acde5e64c4c4727274eade84ed0998fcc1` | `https://github.com/mozilla/mozjpeg/archive/refs/tags/v4.1.5.tar.gz` |
| zlib | 1.4 (GitHub tag archive) | `4331355048e286908260fdbeaa0b8cf75ceaf2907c75855a093a6487c7032aaa` | `https://github.com/madler/zlib/archive/refs/tags/v1.4.tar.gz` |
| zlib | 1.4 (`zlib-1.4.tar.gz`, release tarball) | `02dd159783677a749c04adbdd02b55b8a2bcc7e054f51b76b549199a916ad584` | zlib.net |
| zlib-ng | 2.3.3 | `f9c65aa9c852eb8255b636fd9f07ce1c406f061ec19a2e7d508b318ca0c907d1` | `https://github.com/zlib-ng/zlib-ng/archive/refs/tags/2.3.3.tar.gz` |
| libwebp | 1.6.0 (fetched 2026-12-05) | `93a852c2b3efafee3723efd4636de855b46f9fe1efddd607e1f42f60fc8f2136` | `https://github.com/webmproject/libwebp/archive/refs/tags/v1.6.0.tar.gz` |
| libpng | 1.6.59 | `d80dd2a38a37f803cb9b6ac7b14bd6e74ddc3b654780a8380bdf93523fdb4389` (no upstream hash published here: unverified) | `https://download.sourceforge.net/libpng/libpng-1.6.59.tar.xz` |
| giflib | 6.1.3 (5.2.2 also built: `be7ffbd057cadebe2aa144542fd90c6838c6a083b5e8a9048b8ee3b66b29d5fb`) | `b65b66b99f0424b93525f987386f22fc5efb9da2bfc92ad4a532249aaffbab0e` | sourceforge |
| libtiff | 4.7.2 | `672bd7d10aee4606171afb864f3570b83340f6a33e2c186dc0512f7145ffdf6a` | `https://download.osgeo.org/libtiff/tiff-4.7.2.tar.gz` (OSGeo publishes `.sig` only) |
| wasi-libc | unpinned: URL on `main` only | not recorded | `https://raw.githubusercontent.com/WebAssembly/wasi-libc/main/LICENSE` |

**Toolchain and link.** Target `wasm32-wasip1`; `-O2 -DNDEBUG`; `-ffunction-sections -fdata-sections`; `-fdebug-prefix-map`. Link with `-mexec-model=reactor -Wl,--no-entry -Wl,--gc-sections`, and `--max-memory=268435456` (256 MiB, the capped variant) or `4294967296` (4 GiB, the uncapped variant used for the 16383² libwebp cases). Exports by `--export-if-defined`.

**Per-library settings**
- libjpeg-turbo: `-DWITH_SIMD=0 -DENABLE_STATIC=1 -DWITH_TURBOJPEG=0 -DWITH_TOOLS=0 -DWITH_TESTS=0 -DWITH_ARITH_DEC=1 -DWITH_ARITH_ENC=1`; `-DNO_GETENV` (disables `getenv` in `jmemmgr.c:1262-1270`). `jmemnobs.c` allows unlimited memory when `max_memory_to_use` is 0 (`jmemnobs.c:69-75`, `:103`), so the guest sets the cap after `jpeg_create_decompress`. Guest exports: `guest_alloc guest_free guest_decode guest_results guest_results_len`.
- mozjpeg: `-DPNG_SUPPORTED=0`; `jmemmgr.c` unmodified. The encode guest uses `-DMOZ` and `-lm` (`pow`).
- zlib 1.4: core files only (`adler32 compress crc32 deflate infback inffast inflate inftrees trees uncompr zutil`), `-DZ_SOLO`. zlib-ng: CMake with `-DBUILD_SHARED_LIBS=OFF -DZLIB_COMPAT=ON -DWITH_OPTIM=OFF -DWITH_NATIVE_INSTRUCTIONS=OFF -DWITH_GZFILEOP=OFF`.
- libwebp: `-ffp-contract=off`. No SIMD: no `__SSE2__`, no `__wasm_simd128__`, no `WEBP_USE_THREAD`; `VP8GetCPUInfo = NULL` (`cpu.c:250`). Sources: `src/dec`, `src/utils`, `src/enc`, `src/demux`, `sharpyuv/*`, and `src/dsp/*.c` minus the SIMD files. Counting allocator: `-Wl,--wrap=malloc,calloc,realloc,free`, 16-byte header.
- libpng 1.6.59: `pnglibconf.h` edited: `PNG_STDIO_SUPPORTED` off (`:124`), `PNG_CONSOLE_IO` off (else `pngerror.c` calls `fprintf`), progressive reader off (`:53`). Kept: `PNG_SETJMP_SUPPORTED` (`:113`), user limits, `png_set_chunk_malloc_max` (default 8,000,000, `:222`), chunk cache (1000, `:221`). No SIMD.
- giflib: `fclose`, `fread`, `fwrite`, `fputc` defined to fail (`guest_gif.c`). Without them wasi-libc's stdio lock pulls `__wasi_clock_time_get`. The guest never creates a FILE. Allocation counted with `--wrap`.
- libtiff: stubs for `stderr`, `fprintf`, `vfprintf`, `fwrite`, `fputs`, `fputc` (`guests/wasm_stdio_stub.c`), plus `getenv` in `guest_tiff.c`. Without stubs wasi-libc brings 6-7 WASI imports. Diagnostics are dropped; the CCITT "Bad EOFB" message (`tif_fax3.c:1693`) is silent here. LZW off: `cmake/InternalCodecs.cmake:33` (`-Dlzw=OFF`).
- mozjpeg (research only): stubs for `fprintf`, `fwrite`, `fflush`, `stderr`. Patching `jmemmgr.c` alone left the imports.

**Error and EH paths.** libjpeg has no `setjmp` on wasm32 without an embedder runtime, so `error_exit` records `msg_code` in linear memory and traps; the host reads the code after the trap and maps trap plus code to a typed `Rejected`. libpng needs exnref: `-mllvm -wasm-enable-sjlj -mllvm -wasm-use-legacy-eh=false -fwasm-exceptions -lsetjmp`. Without `-wasm-use-legacy-eh=false` the module uses the legacy `try` opcode, which wasmtime 51 refuses ("legacy_exceptions feature required"). The probe returns `run(5,10)=15` (longjmp path) and `run(2,10)=-2`, with 0 imports, on wasmtime and V8.

**Hosts.** wasmtime-py 51.0.0 (Python); the Rust crate pin is 51.0.1, and the Python package has no 51.0.1. Node v26.14.0 (V8 14.6.202.34-node.58). Zero imports are checked with `WebAssembly.Module.imports`; wasmtime refuses any module with imports. Python scripts run with `uv run --no-project`; Node runs with `node`.

**Reproducibility.** libjpeg-turbo: `libjpeg.a` identical across two directories; `jpeg_guest.wasm` identical when the output name is the same, because the module name embeds the file name, so pin it. libwebp: 5/5 modules identical on rebuild. libpng, zlib, giflib 6.1.3 and 5.2.2, libtiff: rebuilt in full, identical (same machine only). mozjpeg and zlib-ng: unverified: not run.

**Stream ABI for libpng, giflib and libtiff.** `opencdr_alloc(n) -> ptr`; `opencdr_run(in_ptr, in_len, a0, a1) -> i32` returns 0 or -1 (rejected, no detail); `opencdr_out_ptr` and `opencdr_out_len` give the output after 0; `opencdr_stats` gives a fixed 80-byte little-endian struct (five u64: `peak_heap, live_heap_end, alloc_calls, out_len, fnv`; ten u32: `width, height, bit_depth, color_type, interlace, rows_out, warnings, error_code, passes, status`); `opencdr_errmsg` gives fixed NUL-terminated text. Any trap maps to a typed rejection.

## Open items and caveats

**JPEG (libjpeg-turbo, mozjpeg)**
1. Code 41 is "Maximum supported image dimension" (`jdinput.c:57`). The real limit is `JPEG_MAX_DIMENSION` 65500 (`jmorecfg.h:158`); the truncated and valid 65535² files both stop at the header.
2. `max_memory_to_use` defaults to unlimited with `jmemnobs`; 0 means no cap, so the guest sets it.
3. libjpeg-turbo encoder trap (open): "function signature mismatch" in `jpeg_start_compress` (V8 stack `wasm-function[14]`, offset 0xb68) on both hosts; native output correct. A `-Wincompatible-function-pointer-types` build shows no mismatched prototypes; the likely cause is an unset function pointer (table slot 0). Not isolated. Next step: a wasm build with a per-pointer null check, or a `-O0` build.
4. mozjpeg reaches stdio on ordinary paths (`jcmaster.c`, `jdatadst.c`, `jerror.c`, and the `free_pool` debug print in `jmemmgr.c:203`).
5. Pillow CVE-2026-112403 (JPEG draft-scale output width not verified; fixed in Pillow 13.0.0). The RD decodes used Pillow 13.0.0.
6. The 24.5 KB astronaut figure is measured at q70, method 4, not q75; this note uses q70.

**libwebp**
7. libm is not bit-identical (table above). Decision 6 gives the scope of the determinism claim and its mitigations.
8. Lossy encode fails at 16383² with `PARTITION0_OVERFLOW` (status 6) under the default `segments=4`, with or without `partition_limit=100`. Partition 0 is capped at 512 KB (`syntax_enc.c:126`, `encode.h:289`). 15872² still encodes (183 s native CPU).
9. The decoder accepts 16384-pixel VP8L widths: there is no `WEBP_MAX_DIMENSION` check in `src/dec`.
10. Scaling does not bound alpha or lossless memory. Both decode at full resolution: 98.00 MiB and 72.21 MiB at 512² output, from 4096² inputs.
11. Incremental decode keeps the whole bitstream and the full output (`idec_dec.c:177-200`); there is no row-release API.
12. A valid 28-byte VP8L file decodes to 2,048.82 MiB (zero-bit bomb). The policy budgets 8 B/px for lossless RGBA, not the file size.
13. `WEBP_MAX_ALLOCABLE_MEMORY` is 2³¹-2¹⁶ on 32-bit (`utils.h:34-41`); larger requests return `OUT_OF_MEMORY`, not a trap.
14. Animation canvases are 2 x W x H x 4 B, independent of frame size. A 16383² canvas needs 2,047.76 MiB even for 1-pixel frames. Demux has no frame-count limit (20,000 one-pixel frames: 2.08 MiB).
15. CVE-2023-4863 is fixed in 1.3.2 (`NEWS:51-53`). 1.6.0 is a later release, so it contains the fix by version order (not independently verified here).
16. The libwebp CVE history comes from an NVD keyword search for `libwebp`: 19 records, queried 2026-12-05. Core: CVE-2016-9085, CVE-2016-9969, CVE-2018-25009 to 25014, CVE-2020-36328 to 36332 (all in "before 1.0.1" ranges), CVE-2023-1999 (lossless encoder use-after-free, fixed 1.3.1, `NEWS:55-58`), CVE-2023-4863. Wrappers, not libwebp core: CVE-2017-17913, CVE-2026-58586, CVE-2026-110635, CVE-2026-125204. Not done: 1.6.0-specific CVE status, fuzzing history and OSS-Fuzz results.

**PNG, GIF, TIFF**
17. libtiff output growth: doubling the output buffer exceeded the 256 MiB module cap on wasm. Growth is now 1.5x (`guest_tiff.c` `io_write`). PNG and GIF guests still double; their outputs (30 MB and 10 MB) stayed under the cap.
18. libtiff strip chopping: uncompressed single strips are read a row at a time (`cmake/LibraryFeatures.cmake:27`), so a 4096² raw file streams at 0.10 MiB. Compressed strips are not chopped.
19. Lying `StripByteCounts`: libtiff ignores the count for uncompressed strips (a 1x1 file with 2³¹-1 is accepted) and clamps it for compressed ones. A 150-byte LZW file still costs 65.00 MiB.
20. giflib `PixelCount` on wasm32: `dgif_lib.c:418-419` computes `(long)W * (long)H`, and `long` is 32-bit here; 65535² exceeds 2³¹. Not exercised (the hostile file failed on data first). Effect unverified.
21. giflib full decode allocates W·H (`dgif_lib.c:1215-1222`); stream decode uses `DGifGetLine` (`dgif_lib.c:483`) and never allocates the frame.
22. libpng's chunk limit is benign: an oversize chunk is skipped with a warning (`pngrutil.c:380`), but a 4 MB complete `tEXt` still costs 8 MB of heap.
23. Native and wasm allocation diverge: overcommit lets native `malloc(17 GB)` succeed, while wasm refuses it. Native is not an oracle for hostile allocation paths.
24. EH: the exnref build is required for wasmtime 51. An owner runtime pinned to an older wasmtime would fail on the legacy build.

**CVE lists (NVD keyword search; fix status in the pinned versions not verified against upstream diffs; keyword search can miss entries)**
25. NVD hit counts: libwebp 19 records; giflib 15; libtiff 286; libpng 82. libjpeg-turbo, mozjpeg and zlib: count not recorded.
26. libjpeg-turbo: CVE-2023-2804 (`jdmrgext.c` merged upsampling; off this path while the guest keeps `do_fancy_upsampling` TRUE); CVE-2020-35538 (`jcopy_sample_rows` null dereference on crafted input; not analysed for this build); CVE-2020-13790 (`rdppm.c`) and CVE-2026-75466 (PNG loader) are tool readers, not built with `WITH_TOOLS=0`.
27. mozjpeg: keyword hits CVE-2018-14498 and CVE-2020-13790 (tool-side; not read).
28. zlib: CVE-2018-25032 (deflate memory corruption; reported fixed in 1.2.12; 1.4 contains the fix by version order, not independently verified here). CVE-2022-37434: lookup returned nothing; unverified. zlib-ng: no verified entries. OSV queries returned no results and were not used.
29. giflib (15 hits): CVE-2018-11489 and CVE-2018-11490 (`DGifDecompressLine` heap overflow); CVE-2019-15133 (`DGifSlurp` divide by zero, before 2019-02-16); CVE-2026-23868 (double free in `GifMakeSavedImage`); CVE-2026-26740 (`EGifGCBToExtension` overflow, 5.2.2 only; not called by the guest). The rest are in tools not built here.
30. libtiff (286 hits). In scope for this subset (LZW, PackBits, CCITT, read path): CVE-2008-2327, CVE-2009-2285, CVE-2017-5563, CVE-2018-8905 (LZWDecodeCompat heap overflow, CVSS 8.8), CVE-2018-18661, CVE-2023-2731 (LZWDecode NULL dereference), CVE-2016-5319 and CVE-2017-17942 (PackBits), CVE-2010-1411 and CVE-2011-0192 (Fax4Decode overflow, 9.3), CVE-2016-5323, CVE-2023-3618 (Fax3Encode, not in the decode matrix), CVE-2018-15209 and CVE-2018-16335 (`ChopUpSingleUncompressedStrip`; fix status in 4.7.2 unverified), CVE-2019-14973 (overflow checks rely on compiler behaviour; relevant to wasm), CVE-2023-6277 and CVE-2023-52355 (out-of-memory from a file under 379 KB, the amplification in the TIFF table), CVE-2025-9900 (write-what-where from a large height; deferred).
31. libpng (82 hits). The 2025-2026 entries have ranges ending at or before 1.6.57: CVE-2025-64505, CVE-2025-64506, CVE-2025-64720, CVE-2025-65018 (simplified API), CVE-2025-66293, CVE-2026-22695, CVE-2026-22801, CVE-2026-25646 (`png_set_quantize`), CVE-2026-33416 (tRNS/PLTE aliasing), CVE-2026-33636 (Neon palette), CVE-2026-34757 (setter after `get`). None of these APIs is used by the guest, and no stated range includes 1.6.59. CVE-2026-40930 names 1.8.0 only. CVE-2017-12652 (chunk length against user limit) was fixed in 1.6.32.

**Process and sample sizes**
32. Sample size limits every RD claim: three small photos. Quality numbers are not calibrated across encoders. Timings are single runs on a shared machine and are indicative only.
33. The libwebp `libwebp-sys` check (#60, 6.1) was not repeated; its 0.14.5 `src/` is identical to v1.6.0, and this tarball matches the 6.1 reference.
34. Follow-up: commit the C build recipe (scripts, pins, flags) once ADR #21 and #22 place C guest sources in the repository; reproducible builds need it in-repo.
35. Follow-up: a generated third-party notices file (licence section).
36. Follow-up: corpus and fuzz entries for decisions 1-3, via `cve-lab`; the inert fixtures go under `corpus/` with an expected outcome, opened only by `make cve` and the fuzzers.

## Not measured
- libjpeg-turbo: wasm full 65500² decode (time); progressive 65500² worst case; arithmetic decode (compiled, never exercised); SIMD (native on, wasm off: `WITH_SIMD=0`).
- libjpeg-turbo encoder on wasm: the trap is open; no encoded output from wasm.
- mozjpeg and zlib-ng reproducible builds; miniz_oxide executed in wasm (the Rust output was not run in wasm).
- libwebp: fuzzing (the tarball's targets are not run here); lossless encode at 16383²; animated encode; truncated valid 4096² files; incremental decode with an `external` output buffer (one-shot only); `target_PSNR` and `target_size` encodes.
- webp-lossy 0.2.0: memory, 16383² behaviour and determinism (the RD row only).
- libpng: interlaced stream decode via the pass API (rejected only; full interlaced decode measured); `png_set_user_limits` at the wasm ceiling beyond the 65535² header.
- giflib `PixelCount` overflow on wasm32; giflib encode timing (runs disagree).
- libtiff: tiled reads (`TIFFReadEncodedTile`, no fixture); CCITT, JPEG-in-TIFF and PixarLog; LZW encode with `lzw=OFF` (expected failure, not run); the `lzw=OFF` build was built once, not reproduced.
- `gif` 0.14.2 and `tiff` 0.11.3: cited figures only; not built in this harness.
- Memory-cap trip test (`--cap-mib` below the working set).
- Cross-machine determinism and native reproducibility.
- Licence: SPDX id `IJG` checked against the SPDX list (spdx.org page, this review); `libpng-2.0` and `libtiff` taken from naming convention, not checked against the SPDX list; compiler-rt files linked not listed.
- Metadata handling in any codec.
- BMP alternatives beyond stb_image.
- OSV; the 1.6.0 CVE status of libwebp.
