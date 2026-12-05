# Camera RAW decoders: licence-clean pure-Rust options and the 100 MB memory strategy
- Node: #37 - Author: researcher - Date: 2026-12-05

> **Status:** camera RAW input is dropped from M1 by owner decision (#66). This note is kept as research for a later milestone; nothing here is a commitment.

## TL;DR
- **NO LICENCE-CLEAN DECODER for camera-native RAW** (CR2, CR3, NEF, ARW, ORF, RW2, RAF, PEF, SRW). Every candidate is copyleft (LibRaw, rawler, rawloader, imagepipe, quickraw, libopenraw, zenraw, dng-rs), MPL-2.0 (rawshift-image, flagged), or permissive but unsafe-heavy with undeclared provenance (flashraw, 96 `unsafe` keyword lines).
- **One licence-clean, pure-Rust, unsafe-free RAW decoder exists, for DNG only:** `irradiance` 0.2.7 (MIT OR Apache-2.0, `#![forbid(unsafe_code)]`, zero dependencies, wasm32 `cargo check` passes). It decodes uncompressed and lossless-JPEG (SOF-3, DNG `Compression 7`) sensor planes and nothing else.
- **Memory:** a whole-frame lossless-JPEG decode costs **6 bytes per sensor sample** with `jpeg-decoder` (measured 6.0 B/px); one `irradiance` LJPEG strip costs 2 B/px. A 45.4 MP sensor (8256 x 5504) needs 91 MB to 273 MB of sensor buffer. `irradiance` also takes the whole input file as a slice, so the decoder VM holds the file too (term F).
- **Ceiling scope:** the 100 MB is a **per-VM ceiling applied to the decoder VM and the encoder VM separately**. Host memory (verifier, reader) is outside both and is not bounded here.
- **Fix:** decode at the fit box, bind to bands, and count F. A 100 MB DNG needs a decoder VM of 100.1 MB with `irradiance` (uncompressed bands), 104.3 MB (tiled LJPEG) and 190.9 MB (single-strip LJPEG). Only an OpenCDR-owned sequential decoder (about 0.2 MB, not built) fits a 100 MB decoder VM for single-strip LJPEG. The encoder VM needs 22–28 MB at the 2048 x 1365 target.
- **Restart intervals are not a route:** `irradiance` does not split a strip at restart markers (section 2). Only uncompressed DNG and tiled LJPEG are admitted from surveyed crates.
- **Metadata:** no surveyed crate normalises legacy text (EXIF ASCII/Latin-1, UCS-2, UserComment charsets). OpenCDR must write that normaliser. **RAW output needs no new encoder:** the same pure-Rust lossy WebP path serves every input (`image-webp` 0.2.5, see `image-codecs.md` section 7).
- **Owner decisions:** section 9 (filed by the lead as #66).

## Developer Experience Implications
- **Fewest words:** `opencdr disarm scan.dng -o out.webp --max-dimensions 2048x2048`. The size cap is the only size word. The decoder derives the fit box from it (2048 x 1365 for an 8256 x 5504 sensor), and the binning factor and resample stage follow from the box (section 4), so the decoder never builds the full frame.
- **Safest default:** select the decoder by declared container and tag (TIFF with a `DNGVersion` tag), not by sniffing. A vendor RAW file is a typed `Rejected` naming the supported list. A truncated or zero-filled scan must be a `Rejected`, not a silent `Disarmed`.
- **Budget words:** `max_pixels` is a policy cap on the sensor plane. `irradiance::plane::validate` refuses `W · H > max_pixels` before any allocation (`plane.rs:470`). The policy sets it at or above `W · H` of every sensor it admits; it is not a memory bound. Memory is a separate pre-decode check, `M_dec <= ceiling_dec` and `M_enc <= ceiling_enc` (section 4), so banded layouts (uncompressed, tiled) are admitted whenever their bands and the file fit. Only a whole-strip LJPEG holds the full plane, so the policy caps it at `max_pixels <= (ceiling_dec - F - R_rs - I_d) / 2`, with the terms of section 4. For F = 100 MB and a 100 MB ceiling the right-hand side is negative, so the policy rejects that file before any allocation.
- **Not the developer's problem, and not left to chance:** `jpeg-decoder` zero-fills past the end of a scan (`huffman.rs:125`), `zune-jpeg` rejects SOF-3 outright, `irradiance` `develop` is full-resolution only, and `flashraw` defaults to 1.2 billion samples (`image.rs:18`). The OpenCDR decoder wraps all four.

## Method and scope
- **Units:** MB means 10^6 bytes throughout, and MiB is used only where a measured figure says so. The comparison depends on it: case A is 100,094,912 B (100.1 MB) against a ceiling of 100,000,000 B (100 MB).
- **Discovery:** crates.io search for `raw decoder`, `camera raw`, `dng`, `lossless jpeg`, `exif`, `bayer demosaic`, `ljpeg`, `raw image format`, `cr2`, `nef`, `arw sony` (2026-12-05). Each candidate's registry metadata came from `https://crates.io/api/v1/crates/<name>`.
- **Licence:** read from each `.crate` tarball's `Cargo.toml` **and** its shipped LICENSE files. A tarball with no LICENSE file is flagged, because the Apache-2.0 and MIT notices must still ship.
- **Unsafe:** `grep` for the `unsafe` keyword in every `.rs` file (comment lines excluded, tests included). `cargo-geiger` was not run in this pass; transitive unsafe is covered only for the dependency trees named in section 6.
- **Build:** `cargo tree --target wasm32-unknown-unknown -e normal` (resolves only, runs no build script), and `cargo check --target wasm32-unknown-unknown` in a scratch workspace for the crates marked "built" in section 6. Proc-macro dependencies (`syn`, `thiserror`, `quote`) compiled as part of the check; the candidate crates themselves are compiled, not executed.
- **Probe:** a native `probe-ljpeg` binary (`jpeg-decoder` 0.3.2) on synthetic inert SOF-3 headers (65 bytes each, no pixel content; the scan is zero bits). Memory was capped with `ulimit -v 4194304` (4 GiB), an address-space emulation of a 4 GiB ceiling. It is not a wasm runtime. Peak RSS read from `/proc/self/status` (`VmHWM`). Source and inputs live in the researcher's scratch directory, outside the repository.
- **No RAW sample was downloaded or opened.** Format coverage claims are read from README and source; they are not tested on camera files.

## Technical Findings

### 1. Licence screen (tarball Cargo.toml and LICENSE files, 2026-12-05)

| Crate (version) | Cargo SPDX | LICENSE files in tarball | Verdict |
|---|---|---|---|
| `irradiance` 0.2.7 | MIT OR Apache-2.0 | LICENSE-MIT, LICENSE-APACHE | **available** |
| `flashraw` 0.6.0, `-core` / `-codecs` / `-formats` 0.6.0 | MIT OR Apache-2.0 | LICENSE-MIT, LICENSE-APACHE (all four) | available licence; **unsafe fails** the guest rule (section 2) |
| `raw-files` 0.10.0 | MIT OR Apache-2.0 | LICENSE-MIT, LICENSE-APACHE | **available** (previews and metadata only) |
| `rawkit` 0.1.0 | MIT OR Apache-2.0 | LICENSE-MIT, LICENSE-APACHE | available licence; ARW only, panics on malformed input (section 2) |
| `filmcraft-dng` 0.9.0 | MIT OR Apache-2.0 | **none shipped** | available licence, flag: texts missing |
| `rust-motion-dng` 1.1.0 | MIT OR Apache-2.0 | **none shipped** | available licence, flag: texts missing; a near-copy of `filmcraft-dng` |
| `rawbit` 0.1.18 | MIT | none shipped | **unavailable** (depends on `rawler`, LGPL-2.1) |
| `rawshift-image` 0.1.1, `rawshift-core` 0.1.1 | MPL-2.0 | **none shipped** | **flag: MPL-2.0**, usable only unmodified |
| `dng` 1.6.0 (dng-rs) | AGPL-3.0 | none shipped | **unavailable** |
| `zenraw` 0.2.0 | AGPL-3.0-only OR LicenseRef-Imazen-Commercial | LICENSE-AGPL3, LICENSE-COMMERCIAL | **unavailable** (commercial terms = owner purchase) |
| `rawler` 0.8.0 | LGPL-2.1 | LICENSE | **unavailable** |
| `rawloader` 0.37.2 | LGPL-2.1 | LICENSE | **unavailable** |
| `imagepipe` 0.5.1 | LGPL-3.0-only | LICENSE | **unavailable** |
| `quickraw` 0.2.1-alpha.1 | LGPL-2.1 | LICENSE | **unavailable** |
| `ljpeg` 0.1.2 | LGPL-2.1 | LICENSE | **unavailable** |
| `libopenraw` 0.4.0-alpha.13 | LGPL-3.0-or-later | COPYING, COPYING.LESSER, MPL-2.0 | **unavailable** |
| `rsraw` 0.1.1 (and `rsraw-sys` 0.1.1) | MIT (wrapper) | `rsraw-sys` vendors `LibRaw/LICENSE.LGPL` and `LICENSE.CDDL` | **unavailable** (statically compiled LibRaw) |
| `exif` 0.0.1 | MIT | repo `gitlab.com/dcuddeback/exif` | **fails pure Rust**: "Rust wrapper for libexif" (C) |
| `demosaic` 0.3.0 | MIT OR Apache-2.0 | LICENSE-MIT, LICENSE-APACHE | available (CFA algorithms, not a file decoder) |
| `bayer` 0.1.5 | MIT | none shipped | available licence, flag; 2017 release, 19 `unsafe` lines |
| `kamadak-exif` 0.6.2 | BSD-2-Clause | LICENSE | **available** |
| `nom-exif` 3.8.0 | `license-file = LICENSE` (MIT text, "Copyright (c) 2024 Min Deng") | LICENSE | **available** (licence read from the text) |
| `rexif` 0.7.6 | MIT | LICENSE | **available** |
| `little_exif` 0.6.23 | MIT OR Apache-2.0 | LICENSE-MIT, LICENSE-APACHE | **available** |
| `gufo-exif` 0.5.5 | MPL-2.0 OR LGPL-2.1-or-later | LICENSE, LICENSE-MPL-2.0, LICENSE-LGPL-2.1 | available only by electing **MPL-2.0 (flag)** |
| `tiff` 0.11.3 | MIT | LICENSE | **available** |
| `jpeg-decoder` 0.3.2 | MIT OR Apache-2.0 | LICENSE-MIT, LICENSE-APACHE | **available** |
| `libjpeg-turbo-rs` 0.10.1 | MIT OR Apache-2.0 | LICENSE-MIT, LICENSE-APACHE | **available** |
| `zune-jpeg` 0.5.16-rc3 | MIT OR Apache-2.0 OR Zlib | LICENSE-* (three) | **available** |

Sources: registry metadata and tarballs (section 10, `[S1]`, `[S2]`).

### 2. RAW decoder candidates (formats, streaming, allocation, unsafe)

**`irradiance` 0.2.7 (MIT OR Apache-2.0; DNG only; the one licence-clean candidate).**
- *Formats:* DNG sensor planes: uncompressed (`Compression 1`), and lossless JPEG SOF-3 (`Compression 7`, Annex H predictors 1 to 7), in strips or tiles. Other compressions are a typed `UnsupportedCompression` (`ifd.rs:580`, `plane.rs` `plane_kind`). It is not a multi-vendor decoder.
- *Input model:* every entry point takes the whole file as a slice: `validate(sensor, bo, file: &[u8], max_pixels)` (`plane.rs:470`) and `units(sensor, file: &[u8], max_band_rows)` (`plane.rs:995`). A decoder VM running it must therefore hold the whole file (section 4, term F). There is no streamed-input entry point.
- *Streaming:* the API exposes **units** (`plane.rs:56-61`, `plane.rs:995`). An uncompressed plane yields bands of at most `max_band_rows` rows inside one strip; a tile yields one tile row; a Compression-7 strip yields **the whole strip** (`plane.rs:61`; decoded from `entropy_at` in one call, `plane.rs:1758-1784`). `Plan::new` sets `whole_byte_rows = false` for `PlaneKind::Jpeg` (`plane.rs:734`) and carries no restart information, so the unit layout does not depend on `DRI`.
- *Restart intervals do not split a strip.* The restart handling runs inside the one decode call from the scan start: `reconstruct_window` (`ljpeg.rs:1500`, restart check at `:1536`) and `reconstruct_two_component_window` (`:1701`, check at `:1742`). `decode_parsed_into` (`ljpeg.rs:1846`) takes one entry point with no start row. The table comment at `plane.rs:978` ("a scan without restart markers cannot be entered mid-way") describes a limit; no code path enters a restart-marker scan mid-way. Read from the code; not probed.
- *Allocation on hostile headers:* `validate` checks `width x height > max_pixels` **first** (`plane.rs:470-495`), before any allocation or strip read, and says the budget is the only pre-allocation number a caller needs. The decode writes into a caller-owned `&mut [u16]` of exactly `row_count x width` samples (2 B per sample); the LJPEG path is "allocation-free, except the small Huffman-table parse" (`plane.rs`, `unpack_unit_into`). Not probed: a hostile DNG container was not built for this pass.
- *Errors:* the LJPEG module states that "EOF reuses `Error::Truncated`" (`ljpeg.rs` module doc). A truncated scan is therefore an error here, unlike `jpeg-decoder` (section 3). Not probed.
- *Unsafe:* 0 keyword lines; `#![forbid(unsafe_code)]` at `lib.rs:123`. Five panic-related clippy lints are `deny` (`unwrap_used`, `expect_used`, `indexing_slicing`, `panic`, `arithmetic_side_effects`), per the crate docs.
- *Size and LOC:* `ljpeg.rs` is 4,747 lines, tests included; `ifd.rs` 4,526; `plane.rs` 2,390. The `<500` LOC rule would force a split before vendoring.
- *Develop:* `develop` and `develop_color_into` are full resolution. The banded develop (`demosaic.rs:572`, `develop_rows_banded`) is `pub(crate)`, so OpenCDR binning sits on top of `units`.
- *Provenance:* the README says the LJPEG decoder is "clean-room" and was checked bit-exact against `dnglab` (LGPL-2.1) on two held files (README, `PROJ-003`). `dnglab` is a test oracle only, not linked. This claim is self-declared and unaudited.
- *Maintenance:* created 2026-10-29, latest 0.2.7 on 2026-11-25; 322 downloads (`crates.io` metadata). No `fuzz/` directory in the tarball, though the README mentions fuzz targets; upstream fuzz status unverified.
- *wasm32:* `cargo check --target wasm32-unknown-unknown` exit 0.

**`flashraw` 0.6.0 (+ `-core`, `-codecs`, `-formats` 0.6.0; MIT OR Apache-2.0).**
- *Claims:* about 40 formats incl. DNG, CR2, CR3, NEF, ARW, RAF, RW2, ORF, PEF, X3F; "2,008 of 2,016" files of the raw.pixls.us corpus decode (README, `lib.rs` header). **Unverified:** no sample was opened.
- *Streaming:* whole frame. Sensor data is "decoded in parallel into sensor-domain samples" (`lib.rs` header); no band API found.
- *Allocation on hostile headers:* each format calls `opts.limits.check_dims(w, h, cpp)` before decode (`dng.rs:475`, `cr2.rs:341`, `cr3/mod.rs:175`, `nikon/mod.rs:514`, and 19 more). `Limits::default()` allows `max_samples = 1_200_000_000` and `max_dimension = 65_535` (`image.rs:18`). That is 2.4 GB of `u16`, so the policy must lower it. Allocation sites after the check were not traced individually, and none was probed.
- *Unsafe:* **96 keyword lines** (flashraw 46, codecs 37, core 13, formats 0). They are SIMD intrinsics (`predict.rs`, `packed.rs`), `image.rs:71` and `:97` (`unsafe` block and `unsafe trait Zeroable`), `denoise/lanes.rs` (20). `lib.rs:100` denies `unsafe_op_in_unsafe_fn`; nothing forbids `unsafe` at crate level. **Fails the guest rule (no unsafe in guests).**
- *Default features:* `rayon`, `simd`, `mmap`, `icc` (`flashraw/Cargo.toml`). `default-features = false` on the top crate still pulls `rayon` through the sub-crates' defaults (section 6 tree).
- *Provenance:* no clean-room statement and no reference to LibRaw or dcraw in the crate text (a grep for `libraw`, `dcraw`, `rawspeed`, `darktable`, `clean-room` returned nothing). Vendor keystreams (Sony `crypt.rs`) and CRX (`canon_crx`, 2,776 lines) are present, and their origin is not stated. **Provenance undeclared.**
- *Maintenance:* created 2026-10-25, updated 2026-12-04, 7,667 downloads.
- *wasm32:* `cargo check --target wasm32-unknown-unknown` (default features off at the top) exit 0.

**`rawshift-image` 0.1.1 (MPL-2.0; RAW features arw, cr2, cr3, crw, nef, raf, dng).**
- *Formats:* the author groups `raw-incomplete` (cr2, cr3, crw, nef, raf) and `raw-stabilizing` (arw, dng) in `Cargo.toml`. The author's own labels say the vendor decoders are not finished.
- *Unsafe:* 0 in the raw codecs (`src/codecs/arw.rs`, `ljpeg.rs`, `formats/*.rs`). The 17 keyword lines are FFI for libjxl (6, `jxl_libjxl.rs`), libwebp (7, `webp.rs`) and SIMD transforms (4).
- *Streaming and allocation:* not traced in this pass.
- *Licence:* MPL-2.0 in Cargo, no LICENSE text in the crate. The owner rule permits MPL-2.0 **unmodified, flagged**. `rawshift-core` 0.1.1 (MPL-2.0, 8,797 downloads, 0 unsafe) is also needed.
- *wasm32:* `cargo check` with `arw,cr2,cr3,nef,raf,dng` features (default off) exit 0. The resolved tree (119 lines) has no GPL, LGPL, AGPL or CDDL entry; its only non-permissive entries are the two MPL-2.0 rawshift crates (section 6).
- *Maintenance:* created 2026-05-29, updated 2026-05-30; OSV: no entry (2026-12-05).

**`filmcraft-dng` 0.9.0 and `rust-motion-dng` 1.1.0 (MIT OR Apache-2.0; DNG and CinemaDNG).**
- *Formats:* uncompressed 1 to 16 bit, and lossless JPEG SOF-3 with all predictors, strips or tiles, parallel tile decode (README "What it decodes"). The README declares "clean-room" from T.81 and the DNG specification, and checks against LibRaw as an external program, not linked.
- *Streaming:* `Dng::raw()` returns the whole plane as `Vec<u16>`; `develop()` returns `f32` RGBA. Whole frame.
- *Unsafe:* 0 (both). `#![cfg_attr(not(test), deny(clippy::unwrap_used, expect_used, panic, ...))]` in `lib.rs`.
- *Flags:* neither tarball ships a LICENSE file. The two crates share an identical README and differ in 8 `src` files, with no stated relation. `filmcraft-dng` has no repository; `rust-motion-dng` links `github.com/sjkim1127/rust-motion`. Created 2026-10-23 (2,462 downloads) and 2026-11-23 (54 downloads).
- *wasm32:* `cargo check` exit 0 (`filmcraft-dng`, default-features off).

**`raw-files` 0.10.0 (MIT OR Apache-2.0; NEF and ARW metadata and previews only).**
- *Formats:* NEF and ARW previews, metadata and focus point; JPEG files. It "does not decode the raw sensor data yet" (`lib.rs` header, README "Not yet").
- *Unsafe:* 0. Dependencies: none. `Options` opens a file "under other `Limits`" (`lib.rs`).
- *Use:* the preview and metadata path for NEF and ARW, not a sensor decoder.
- *Maintenance:* created 2026-10-14, updated 2026-11-11, 441 downloads. wasm32 `cargo check` exit 0.

**`rawkit` 0.1.0 (MIT OR Apache-2.0; ARW only).**
- *Formats:* "currently only works with the `.arw` files from Sony's cameras" (README). Uncompressed and `Compression 32767` (`arw2.rs`).
- *Malformed input:* `arw2.rs:26` `get_value::<Arw2Ifd, _>(file).unwrap()`, and `arw2.rs:28-30` `assert!(strip_offsets.len() == 1)` and `assert!(compression == 32767)`. These fire on file data. The `uncompressed.rs:26` `.unwrap()` does the same. **Violates zero `unwrap`/`expect` on untrusted data.** ARW2 strips are single-strip by assertion, so a multi-strip ARW2 is a panic.
- *Unsafe:* 0. Optional `libraw-rs` (LibRaw) and `reqwest` features are off by default.
- *Maintenance:* last update 2024-11-03.

**`demosaic` 0.3.0 (MIT OR Apache-2.0; CFA algorithms; not a file decoder).**
- Bilinear, MHC, PPG, VNG, AHD for Bayer; Quad-Bayer binning; X-Trans. Input and output are whole-frame `f32` slices (`demosaic(&input, width, height, ...)`, README). At 45.4 MP that is 182 MB of input plus 545 MB of planar RGB output: **incompatible with the budget**. Use only on a small band at the fit box.
- 1 `unsafe` keyword line; `no_std`. wasm32 `cargo check` exit 0.

**`libjpeg-turbo-rs` 0.10.1 (MIT OR Apache-2.0; JPEG; lossless decode present).**
- `decode/lossless.rs` (178 lines, 0 `unsafe`) and `api/precision.rs` `decompress_lossless_arbitrary(data) -> Image16` (line 2127) implement SOF-3 (`marker.rs:1563`). The API is whole-frame (`Image16`). Header-driven allocation: `frame.width` and `frame.height` (lines 2143-2200); cap and peak not measured.
- The crate has 396 `unsafe` keyword lines, all in SIMD and colour paths; the lossless decode file has none.
- wasm32 `cargo check` (default-features off) exit 0.

**`zune-jpeg` 0.5.16-rc3 (MIT OR Apache-2.0 OR Zlib).** SOF-3 is rejected: `UnsupportedSchemes::LosslessHuffman` (`decoder.rs:2674`). Not usable for DNG LJPEG.

**`jpeg-decoder` 0.3.2 (MIT OR Apache-2.0).** Supports SOF-3 in `decoder/lossless.rs`, whole frame, and is generic over `Read` (`impl<R: Read> Decoder<R>`, `decoder/lossless.rs:9`; `Decoder::new(reader: R)`, `decoder.rs:134`), so its input can be streamed; not probed. Measured in section 3. 16 `unsafe` keyword lines in `arch/*`, `decoder.rs:1414` and `idct.rs:250`. Maintenance: 2025-06-21, 102.7 M downloads.

**Excluded (copyleft):** `rawler` (LGPL-2.1, 55 `unsafe` lines), `rawloader` (LGPL-2.1, 0 `unsafe`), `imagepipe` (LGPL-3.0-only), `quickraw` (LGPL-2.1, 7 `unsafe`), `libopenraw` (LGPL-3.0-or-later, 158 `unsafe`), `ljpeg` (LGPL-2.1), `zenraw` (AGPL-3.0 OR commercial, 0 own `unsafe`), `dng-rs` (AGPL-3.0, 0 own `unsafe`), `rsraw` (MIT wrapper of LibRaw LGPL/CDDL), `libraw` and LibRaw itself (LGPL-2.1 OR CDDL-1.0).

### 3. Hostile-header probe: `jpeg-decoder` lossless path (measured)

Synthetic SOF-3 headers, 65 bytes each: SOI, DHT (one 1-bit code, symbol 0), SOF3 with `Y x X`, one component, SOS with `Ss = 1` (predictor 1), then 16 zero bytes, EOI. Commands: `cargo build --release` in the probe crate, then `./target/release/probe-ljpeg <file>` with and without `ulimit -v 4194304`.

```text
ctrl_8x8.jpg            no cap      OK bytes=64          VmHWM 2,280 kB            exit 0
ctrl_8192x8192.jpg      no cap      OK bytes=67108864    VmHWM 395,392 kB         (6.0 B/px)  exit 0
hostile_16384x16384.jpg no cap      OK bytes=268435456   VmHWM 1,574,464 kB      (6.0 B/px)  exit 0
hostile_16384x16384.jpg 4 GiB cap   OK bytes=268435456   VmHWM 1,574,556 kB      exit 0
hostile_65535x65535.jpg no cap      no output within the 60 s timeout              exit 124
hostile_65535x65535.jpg 4 GiB cap   "memory allocation of 8589672450 bytes failed"   exit 134 (abort)
```

Reading:
- **Peak is 6 bytes per sample** on the 8-bit path. `results` is `vec![vec![0u16; npixel]; ncomp]` (2 B/px, `lossless.rs:19`); `differences` is `Vec::with_capacity(npixel)` of `i32` (4 B/px, `lossless.rs:49`; `diff` is `i32`, lines 91-103). The abort's request size, `8,589,672,450` bytes, equals 65535² x 2, the `results` allocation, which is the first allocation to fail.
- **No check precedes the allocation.** `npixel` comes straight from the header (`lossless.rs:17`). The only size check, `decoding_buffer_size_limit` (`decoder.rs:636`, inside `decode_planes`), runs after the scan decode, and its default is `usize::MAX` (`decoder.rs:152`). The lossless allocation therefore happens first and unconditionally.
- **Zero-fill, not an error:** a 65-byte file decodes to 268 MB of `OK` output. `huffman.rs:125` reads "Fill with zero bits if we have reached the end". A truncated lossless scan therefore produces zero-filled samples with no error. OpenCDR must count consumed bits itself.
- **Time (measured):** the 65535² header with no cap did not finish within the 60 s timeout (exit 124). The probe did not attribute the time. The likely cause is the decode loop over the header-declared 4.29 x 10^9 samples (code reading, not traced).
- **Failure under the 4 GiB cap:** an allocator abort (exit 134), not an `Err`. The probe emulates a 4 GiB ceiling with `ulimit -v`; it did not run a wasm runtime, so what a wasm guest does at that point (trap or other) was not measured. The guest must check the header before calling the decoder.

### 4. Memory strategy: decoder-VM and encoder-VM budgets

**Ceiling scope.** The 100 MB figure is a **per-VM ceiling, applied to the decoder VM and the encoder VM separately**. Each VM is a fresh instance with its own linear memory and a host-set maximum (`guest-abi.md` F1, F3, option A). The host-side verifier and the host's reader buffers are outside both VMs and are not bounded here. If both VMs are alive at once (IR streamed while the decoder still runs), the process holds decoder + encoder + host together: 100.1 + 22.4 = 122.5 MB in the worked case below. Section 9 (item 4) records the decision: serialise the two VMs (buffer the verified IR in host memory, about 3 B per output pixel, and drop the decoder VM first), or budget the sum.

**Input model (term F).** Option A exposes only `read(ptr, cap)`, which is sequential and returns 0 at EOF; it has no seek and no mapping (`guest-abi.md` F1, F2). The guest copies the input into its own memory. `irradiance` takes the whole file as a slice (section 2), so **F is the whole file** for it. `jpeg-decoder` is generic over `Read` (section 2), so its F is one read chunk. Options B and C also copy (`guest-abi.md` F5, F6). No option gives a mapped input. A sequential OpenCDR decoder needs only a read chunk (64 KiB assumed here) and its own state.

**Symbols.** `W x H` sensor samples (`u16`, 2 B). **Fit box** `T_w x T_h`: the largest box inside `--max-dimensions` with the sensor's aspect ratio (8256 x 5504 under 2048 x 2048 gives 2048 x 1365). **k**: the largest power of two such that the binned size `(W/k, H/k)` is at least the fit box in both dimensions, so every resample factor is in [1, 2). **Resample stage**: an integer, deterministic stage from the binned size to the fit box. **r**: output rows per band. **R** = `k·r` source rows per output band (tile rows or strip rows for LJPEG units; `H` for a whole-strip LJPEG). `Nc` components (1 for CFA).

**Decoder VM (per VM):**
```text
M_dec ≈ F + S + R_rs + D + I_d
F     input in guest memory: whole file (irradiance); one read chunk (jpeg-decoder, own sequential decoder)
S     = 2 · W · R                  sensor band, u16 (R = k·r; tile rows; H for a whole strip)
R_rs  = 2 · (W/k) · 3 · 2          resample window: two binned RGB rows (u16); small
D     = 0                          uncompressed bands, or irradiance units
      = 6 · W · H                  whole-frame lossless decode (jpeg-decoder, measured 6.0 B/px)
      = 4 · W · Nc                 own sequential LJPEG decoder: predictor rows (design target)
I_d   ≈ 4 KB                       IR frame buffer (5-byte header, 4,096-byte payload; guest-abi.md F2)
```

**Encoder VM (per VM):**
```text
M_enc ≈ I_e + O + E
I_e   ≈ 4 KB                       IR input frame buffer
O     = 3 · T_w · T_h              target image held for a whole-frame encoder (RGB8)
E     ≈ 5 · T_w · T_h              lossy WebP encoder working set (image-webp 0.2.5; 80.1 MiB peak at 4096² ≈ 5 B/px, image-codecs.md section 7.3); 7 B/px as a conservative bound
```
`O` and `E` are sized from the **fit box** (`T_w x T_h`), the dimensions the encoder actually receives, never from the binned size. A streaming encoder (PNG) needs only a few rows for `O` and `E`.

**Worked example (100 MB).** Sensor `W = 8256`, `H = 5504` (45.44 MP; the uncompressed plane is 90.9 MB), owner's file example `F = 100 MB`, cap `--max-dimensions 2048x2048`, so the fit box is `2048 x 1365` (2,795,520 px). `k = 4` (binned `2064 x 1376` is at least the fit box in both dimensions), then an integer resample stage `2064 -> 2048` and `1376 -> 1365` (factor 1.008 on each axis). `r = 1`.

*Consequence of the rule.* The binned size `2064 x 1376` (2.84 MP) is wider than the cap, so the resample stage is needed. Without it, `k = 8` gives `1032 x 688` (0.71 MP), a quarter of the pixels and half the linear resolution of `2048 x 1365` (2.80 MP). The resample stage keeps the cap and the resolution.

*Encoder VM.* `O = 3 · 2,795,520 = 8.39 MB`; `E = 5 · 2,795,520 = 13.98 MB` (7 B/px bound: 19.57 MB). Total **22.4 MB** (28.0 MB at the bound). Under a 100 MB ceiling this always fits.

*Decoder VM, by case* (`F = 100 MB` for every case; a smaller LJPEG file lowers F):

| Case | Layout / decoder | F | S + R_rs | D | Decoder VM | Fits a 100 MB decoder ceiling? |
|---|---|---|---|---|---|---|
| A | Uncompressed DNG, `irradiance` bands (`R = 4`) | 100.0 | 0.09 MB | 0 | **100.1 MB** | **No** (over by 0.1 MB); yes at a 101 MB ceiling |
| A′ | As A, sensor-only file (about 91 MB with headers) | 91.0 | 0.09 MB | 0 | 91.1 MB | yes |
| B | LJPEG tiles of 256 rows, `irradiance` tile row | 100.0 | 4.25 MB | 0 | **104.3 MB** | **No**; yes at a 105 MB ceiling |
| C | LJPEG single strip, `irradiance` whole-strip unit | 100.0 | 90.91 MB | 0 | **190.9 MB** | **No** (before any ceiling below 191 MB) |
| D | LJPEG single strip, `jpeg-decoder` whole frame | ~0 (`Read` chunk) | 0 | 272.65 MB | **272.7 MB** | **No** |
| E | LJPEG single strip, OpenCDR sequential decoder (not built) | 0.07 | 0.09 MB | 0.03 MB | **0.2 MB** | **Yes** (design target) |

Encoder VM for every case: 22.4 MB (28.0 MB bound), fits 100 MB. Combined with decoder A, both VMs alive: 122.5 MB (128.1 MB at the bound).

**Reading the table.** With the file counted, no `irradiance` path accepts a 100 MB DNG inside a 100 MB decoder VM. Uncompressed bands need 100.1 MB (a 101 MB ceiling), tiled LJPEG 104.3 MB (105 MB), and single-strip LJPEG 190.9 MB (`irradiance`) or 272.7 MB (`jpeg-decoder`). Only the OpenCDR sequential decoder (case E) fits 100 MB for a single-strip LJPEG.

**The owner's example, read carefully.** A 100 MB compressed input on 45.44 MP is **17.6 bits per pixel** (`100e6 · 8 / 45.44e6`). That is above the 14-bit depth, so a lossless-JPEG encoding of 14-bit data would normally be far smaller. A 100 MB file is consistent only with 16-bit storage or noisy data. Treat it as the worst case, not a typical sensor. The table uses F = 100 MB throughout, so the LJPEG rows are upper bounds.

**Which formats can stream and which cannot.**

| Format / compression | Unit a permissive candidate exposes | Streams? |
|---|---|---|
| DNG uncompressed strips or tiles (`Compression 1`) | bands within a strip (`irradiance`); tile rows | **yes** (the file is still resident for `irradiance`, F) |
| DNG LJPEG tiles (`Compression 7`) | one tile row (`irradiance`) | yes, at tile-row granularity (file still resident, F) |
| DNG LJPEG single strip (`Compression 7`), with or without restart markers | whole strip (`irradiance`, `plane.rs:61`) or whole frame (`jpeg-decoder`, `filmcraft-dng`) | **no** (restart intervals do not split a strip in `irradiance`, section 2) |
| CR2 (Canon, LJPEG slices) | whole frame (`flashraw`, `Slices` parsed at `canon_cr2`) | **no** (surveyed crates; unverified) |
| CR3 (Canon CRX, wavelet) | whole frame (`flashraw-codecs` `canon_crx`, 2,776 lines) | **no** (unverified) |
| NEF (Nikon, compressed) | whole frame (`flashraw`); `raw-files` previews only | **no** (unverified) |
| ARW2 (Sony, compression 32767) | whole frame, asserts a single strip (`rawkit` `arw2.rs:29`) | **no** |
| ARW uncompressed | bands possible; no permissive decoder that exposes bands | not verified |

**Consequence.** Among surveyed crates, no path accepts a single-strip LJPEG DNG inside a 100 MB decoder VM. The admitted layouts are uncompressed DNG and tiled LJPEG DNG, at a decoder ceiling of at least 101 MB and 105 MB for a 100 MB file. A single-strip LJPEG needs either a typed rejection that names the budget, or an OpenCDR-owned sequential decoder (case E). Both are section 9 decisions.

### 5. Metadata paths

Owner principle 3 requires valid normalised UTF-8, legacy encodings converted by the decoder, and only allow-listed typed fields. No surveyed crate does the conversion.

| Crate (version, licence) | What it returns | Legacy text | Unsafe / deps | Advisories |
|---|---|---|---|---|
| `kamadak-exif` 0.6.2 (BSD-2-Clause) | typed `Value`; ASCII as `Vec<Vec<u8>>` (`value.rs:41`) | returns raw bytes; no charset conversion; `UserComment` only named (`tag.rs:477`) | 1 keyword line; `mutate_once` (BSD-2) | RUSTSEC-2021-0143 (PNG DoS) is for 0.5.2 up to 0.5.3; 0.6.2 is outside the range (OSV) |
| `nom-exif` 3.8.0 (MIT) | typed EXIF and container metadata (JPEG, HEIF, TIFF, video) | strict `String::from_utf8` in atom parsers (`ilst.rs:93`, `keys.rs:56`); Latin-1 becomes an error | 1 keyword line; `tokio` optional | none (OSV) |
| `rexif` 0.7.6 (MIT) | typed EXIF; string tags | `from_utf8_lossy` (`exifreadable.rs:337`, `ifdformat.rs:44`): Latin-1 becomes U+FFFD | 0 | none (OSV) |
| `little_exif` 0.6.23 (MIT OR Apache-2.0) | read and write | no conversion; `UserComment` charset prefix noted in a comment (`exif_tag/mod.rs:632`) | 1 keyword line; brotli, quick-xml | none (OSV) |
| `raw-files` 0.10.0 (MIT OR Apache-2.0) | typed camera, lens, GPS, focus, exposure; `Metadata` | `from_utf8_lossy` (`container/tiff/ifd.rs:567`, `datetime.rs:585`) | 0; 0 deps | none (OSV) |
| `gufo-exif` 0.5.5 (MPL-2.0 OR LGPL-2.1-or-later) | read and edit EXIF | not traced | 0 | none (OSV); electing MPL-2.0 is a flag |
| `exif` 0.0.1 | libexif wrapper | — | **C** | — |

**Implication.** OpenCDR needs its own normaliser (estimated ~150 LOC: ASCII-7 pass-through, Latin-1 and Windows-1252 to UTF-8, UTF-16LE (UCS-2) for `XP*` tags, and the 8-byte charset prefix of `UserComment`). The normaliser must sit in `opencdr-metadata` and must not allocate from header counts without a check. Estimate, not measured.

### 6. wasm32 build matrix (`cargo check --target wasm32-unknown-unknown`, scratch workspace)

- **Built (exit 0):** `irradiance` 0.2.7 (default features); `raw-files` 0.10.0; `demosaic` 0.3.0 (default-features off); `filmcraft-dng` 0.9.0 (default-features off); `rawkit` 0.1.0 (default features); `flashraw` 0.6.0 (default-features off at top; `rayon` still in the tree through sub-crate defaults); `libjpeg-turbo-rs` 0.10.1 (default-features off); `rawshift-image` 0.1.1 with `arw,cr2,cr3,nef,raf,dng` (default features off).
- **Built in the earlier survey (`image-codecs.md` section 5):** `jpeg-decoder` 0.3.2, `tiff` 0.11.3, `image-webp` 0.2.5.
- **Trees (`cargo tree -e normal --target wasm32-unknown-unknown`):** `irradiance` has no dependencies. `flashraw` pulls `zune-jpeg` 0.4.21, `zlib-rs` 0.6.9, `zune-inflate` 0.2.54, `rayon` 1.12.0, `simd-adler32` (all MIT, Apache-2.0, Zlib, or dual). `rawshift-image` (raw features, 119 lines) resolves to MIT, Apache-2.0, BSD-3-Clause, Zlib and Unicode-3.0 dependencies, plus the two MPL-2.0 crates `rawshift-image` and `rawshift-core`; no GPL, LGPL, AGPL or CDDL entry. `kamadak-exif` pulls `mutate_once` (BSD-2-Clause). `nom-exif` pulls 59 crates, all MIT, Apache-2.0, or Unlicense. `little_exif` pulls `brotli` (BSD-3-Clause AND MIT).
- **Not built:** `flashraw` (not executed); `rawkit` with `libraw-rs` (C, not enabled); `rawshift-image` with libjxl or libwebp features (C, not enabled).
- **Not run:** no wasm runtime was executed for any candidate. "Built" means `cargo check`.

### 7. Advisories (OSV, queried 2026-12-05)

OSV `POST https://api.osv.dev/v1/query` (ecosystem `crates.io`) returned **no entry** for: `irradiance`, `flashraw`, `flashraw-core`, `flashraw-codecs`, `flashraw-formats`, `rawshift-image`, `rawshift-core`, `raw-files`, `rawkit`, `filmcraft-dng`, `rust-motion-dng`, `demosaic`, `nom-exif`, `rexif`, `little_exif`, `libjpeg-turbo-rs`, `jpeg-decoder`, `tiff`, `rawler`, `rawloader`, `zune-jpeg`, `rsraw`, `rawbit`.

- `kamadak-exif`: **RUSTSEC-2021-0143 / CVE-2021-21235 / GHSA-px9g-8hgv-jvg2** (DoS, untrusted PNG; affected `0.5.2` to before `0.5.3`, `https://api.osv.dev/v1/vulns/RUSTSEC-2021-0143`, published 2021-01-04). Version 0.6.2 is outside the range.
- LibRaw: **CVE-2026-111272** (NVD status Deferred, published 2026-10-15; heap out-of-bounds read in `LibRaw::parseNikonMakernote()`, through 0.22.2; `https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2026-111272`). Relevant because `rsraw` statically compiles LibRaw.
- Fuzzing: no `fuzz/` directory in any tarball read; upstream fuzz status unverified.

### 8. Output encoding for RAW

RAW output is not a special case. It goes through the same IR, verifier and encoder as every other input. The default WebP path is the pure-Rust lossy encoder that `image-codecs.md` section 7.1 establishes: `image-webp` 0.2.5 (MIT OR Apache-2.0, `forbid(unsafe_code)`), with `use_lossy = true` (lossy path published 2026-12-02; the lossy default is an owner decision, section 7.4 there). No RAW-specific encoder is needed. The encoder's memory is set by the **fit box** (section 4), not by the sensor size.

### 9. Owner decisions (filed by the lead as #66)

The lead filed these as the `kind:human`, `human:decision` issue **#66**. This note states the options and recommendations only.

1. **DNG sensor decoder.** Option A (recommended): adopt `irradiance` 0.2.7, pinned `=0.2.7`, with LICENSE-MIT and LICENSE-APACHE shipped in the WASM distribution, and the decoder ceiling set to at least 101 MB for a 100 MB file (the whole file is resident, F). Consequences: a young crate (created 2026-10-29, 322 downloads); a 4,747-line LJPEG file that must be split before vendoring; whole-strip LJPEG units. Option B: `filmcraft-dng` 0.9.0 (MIT OR Apache-2.0; LJPEG with tiles; whole-frame `raw()`; no LICENSE text; clean-room claim unaudited). Option C: an OpenCDR-owned sequential SOF-3 decoder (about 500 LOC, estimate) on `tiff` 0.11.3 (MIT) for the container. It is the only option that reaches case E.
2. **Single-strip LJPEG over budget.** Option A (recommended): reject with a typed `Rejected` that names the budget and the values (file bytes F, `max_pixels`, strip rows, the decoder ceiling), and admit only uncompressed DNG and tiled LJPEG DNG. Restart-interval LJPEG is not admitted: no surveyed crate splits on restart intervals (section 2). Option B: fund the OpenCDR sequential decoder (case E) so that single-strip LJPEG fits a 100 MB decoder ceiling.
3. **Vendor RAW (CR2, CR3, NEF, ARW, ORF, RW2, RAF, PEF, SRW).** Option A (recommended): defer. Consequence: DNG only at M1. Option B: accept `rawshift-image` unmodified as MPL-2.0 (flagged): 0 unsafe in the raw codecs and a wasm32 check passes, but the author labels the vendor decoders "incomplete" and there is no measurement. Option C (listed for completeness; contradicts the trust model): run `flashraw` in the host process. That puts an unsandboxed native decoder, with 96 `unsafe` keyword lines, parsing hostile bytes inside the host process. It voids the two-VM wall for those formats and contradicts `ARCHITECTURE.md` §2 (Z1: the decoder VM is assumed compromised) and §3 (a compromised decoder is contained only inside its VM); AGENTS.md principle 2 states the same rule. It would also need a provenance review, which is undeclared. Option D: clean-room vendor decoders from public documentation; the vendor formats are not public, so this needs legal review and is large.
4. **Ceiling scope and VM lifetime.** Option A (recommended): each VM has its own ceiling; the decoder VM is dropped before the encoder VM starts, with the verified IR buffered in host memory (about 3 B per output pixel, 8.4 MB at 2048 x 1365), so the two ceilings never coexist. Option B: budget the sum (decoder + encoder + host) against one ceiling, which for a 100 MB file exceeds 100 MB (section 4: 122.5 MB at the 2048 x 1365 target).
5. **Metadata normaliser.** Option A (recommended): OpenCDR-owned normaliser (section 5), no crate chosen. Option B: `kamadak-exif` (BSD-2-Clause) for parsing, with the normaliser on top.

### 10. Verdict on the owner's question: "any licence-clean pure-Rust RAW decoder?"

- **For camera-native RAW: NO LICENCE-CLEAN DECODER.** The vendor-RAW candidates are all excluded: copyleft (LibRaw, `rawler`, `rawloader`, `imagepipe`, `quickraw`, `libopenraw`, `zenraw`, `dng-rs`), MPL-2.0 (`rawshift-image`, flagged), or permissive but unsafe with undeclared provenance (`flashraw`).
- **For DNG: yes.** `irradiance` 0.2.7 is licence-clean, pure Rust, `forbid(unsafe_code)`, zero dependencies, and builds for wasm32 with `cargo check`.

## Comparison Table

Columns: candidate (version); SPDX (verified); availability; unsafe (keyword lines); streams (unit); scaled; allocation on hostile header; wasm32; advisories (OSV 2026-12-05); last update (created).

| Candidate (version) | SPDX | Availability | Unsafe | Streams | Scale at target | Hostile-header allocation | wasm32 | Advisories | Last update (created) |
|---|---|---|---|---|---|---|---|---|---|
| `irradiance` 0.2.7 | MIT OR Apache-2.0 | **available** (DNG) | 0 (`forbid`) | bands (uncompressed), tile rows, whole LJPEG strip; whole file resident (F) | no (bin in own code) | `validate` budget first; caller buffer; not probed | built | none | 2026-11-25 (2026-10-29) |
| `flashraw` 0.6.0 | MIT OR Apache-2.0 | unsafe fails guest rule; provenance undeclared | 96 | whole frame | no | `check_dims` before decode; default 1.2e9 samples; not probed | built (default-features off) | none | 2026-12-04 (2026-10-25) |
| `rawshift-image` 0.1.1 | MPL-2.0 | flag: MPL-2.0 unmodified; raw features labelled incomplete | 0 in raw codecs (17 FFI/SIMD elsewhere) | not traced | no | not traced | built | none | 2026-05-30 (2026-05-29) |
| `filmcraft-dng` 0.9.0 | MIT OR Apache-2.0 | available; flag: no LICENSE text | 0 | whole plane; tiles parallel | no | `raw()` whole frame; allocations capped by `MAX_SAMPLES` (self-declared); not probed | built | none | 2026-10-23 (2026-10-23) |
| `rust-motion-dng` 1.1.0 | MIT OR Apache-2.0 | available; flag: no LICENSE text, near-copy | 0 | whole plane | no | as above | not built | none | 2026-11-23 (2026-11-23) |
| `raw-files` 0.10.0 | MIT OR Apache-2.0 | available (previews and metadata) | 0 | n/a (no sensor) | n/a | `Options` with `Limits` | built | none | 2026-11-11 (2026-10-14) |
| `rawkit` 0.1.0 | MIT OR Apache-2.0 | available (ARW only) | 0 | whole frame | no | `unwrap()`/`assert!` on file data (`arw2.rs:26-30`) | built | none | 2024-11-03 (2024-11-03) |
| `demosaic` 0.3.0 | MIT OR Apache-2.0 | available (not a file decoder) | 1 | whole frame (`f32`) | n/a | n/a | built | none | 2026-02-18 (2026-02-14) |
| `libjpeg-turbo-rs` 0.10.1 | MIT OR Apache-2.0 | available (JPEG; SOF-3 decode) | 0 in lossless file; 396 crate-wide | whole frame (`Image16`) | no | header dims; not probed | built (default-features off) | none | 2026-12-04 (2026-03-29) |
| `jpeg-decoder` 0.3.2 | MIT OR Apache-2.0 | available; **zero-fills truncated scans** | 16 | whole frame; input streamed via `Read` | no | **no pre-check; 6 B/px; abort at 65535²** (measured) | built | none | 2025-06-21 (2016-02-13) |
| `zune-jpeg` 0.5.16-rc3 | MIT OR Apache-2.0 OR Zlib | SOF-3 rejected | 83 | whole output | no | n/a | built | none | 2026-10-19 (2022-05-09) |
| `tiff` 0.11.3 | MIT | available (container) | 2 | per strip or tile | no | `Err` before allocation (earlier survey) | built | none | 2026-02-10 (2018-06-18) |
| `kamadak-exif` 0.6.2 | BSD-2-Clause | available (metadata) | 1 | n/a | n/a | n/a | tree resolves; check not run | RUSTSEC-2021-0143 (0.5.2–0.5.3 only) | 2026-11-05 (2016-12-31) |
| `nom-exif` 3.8.0 | MIT | available (metadata) | 1 | n/a | n/a | n/a | not built | none | 2026-09-07 (2024-02-15) |
| `rexif` 0.7.6 | MIT | available (metadata) | 0 | n/a | n/a | n/a | not built | none | 2026-10-13 (2015-11-05) |
| `little_exif` 0.6.23 | MIT OR Apache-2.0 | available (read and write) | 1 | n/a | n/a | n/a | not built | none | 2026-01-13 (2022-10-07) |
| `gufo-exif` 0.5.5 | MPL-2.0 OR LGPL-2.1-or-later | flag: elect MPL-2.0 | 0 | n/a | n/a | n/a | not built | none | 2026-10-26 (2024-06-27) |
| `rawler` 0.8.0 | LGPL-2.1 | **unavailable** | 55 | — | — | — | — | — | 2026-08-30 |
| `rawloader` 0.37.2 | LGPL-2.1 | **unavailable** | 0 | — | — | — | — | — | 2026-08-15 |
| `imagepipe` 0.5.1 | LGPL-3.0-only | **unavailable** | 0 | — | — | — | — | — | 2026-08-15 |
| `quickraw` 0.2.1-alpha.1 | LGPL-2.1 | **unavailable** | 7 | — | — | — | — | — | 2023-06-19 |
| `ljpeg` 0.1.2 | LGPL-2.1 | **unavailable** | 4 | — | — | — | — | — | 2024-12-02 |
| `libopenraw` 0.4.0-alpha.13 | LGPL-3.0-or-later | **unavailable** | 158 | — | — | — | — | — | 2026-09-18 |
| `zenraw` 0.2.0 | AGPL-3.0-only OR commercial | **unavailable** | 0 own | — | — | — | — | — | 2026-04-17 |
| `dng` 1.6.0 (dng-rs) | AGPL-3.0 | **unavailable** | 0 own | — | — | — | — | — | 2026-07-28 |
| `rsraw` 0.1.1 | MIT (wrapper) | **unavailable** (LibRaw LGPL/CDDL) | 44 + C | — | — | — | — | — | 2026-03-21 |
| `rawbit` 0.1.18 | MIT | **unavailable** (depends on `rawler`) | 0 | — | — | — | — | — | 2026-06-03 |
| `exif` 0.0.1 | MIT | fails pure Rust (libexif C) | C | — | — | — | — | — | 2016-09-06 |

## Concrete Recommendations for OpenCDR
1. **Format scope:** DNG first. Admit uncompressed DNG and tiled LJPEG-SOF-3 DNG. Reject a single-strip LJPEG over budget with a typed reason (section 9.2). Restart-interval LJPEG is not an admitted layout, because no surveyed crate splits a strip on restart intervals (section 2). Vendor RAW is deferred (section 9.3); `raw-files` may serve NEF and ARW previews and metadata.
2. **Decoder:** adopt `irradiance` `=0.2.7` for the DNG container and sensor planes (section 9.1), or decide for `filmcraft-dng`. The decoder-VM ceiling must count the whole file F (at least 101 MB for a 100 MB file). Either way the guest must not depend on `flashraw` or any copyleft crate. Check the LJPEG LOC split before vendoring (`ljpeg.rs` is 4,747 lines).
3. **Memory strategy:** the fit box comes from `--max-dimensions` (aspect preserved). `k` is the largest power of two whose binned size is still at least the fit box; an integer resample stage (factor in [1, 2) per axis) reaches the box exactly. Decoder VM: `F + S + R_rs + D + I_d <= ceiling_dec`, with `S = 2 · W · k · r`. Encoder VM: `I_e + O + E <= ceiling_enc`, sized from the fit box. Check both before decoding and reject a plan that exceeds either. Never compute the full frame.
4. **Hostile headers and the memory plan:** call `validate` (or the equivalent check) before any allocation, with `max_pixels` set to the policy cap, at or above `W · H` of the admitted sensors. Separately, before decoding, compute `M_dec` and `M_enc` (section 4) and reject any plan where `M_dec > ceiling_dec` or `M_enc > ceiling_enc`. For a whole-strip LJPEG the policy cap is the section 4 bound `max_pixels <= (ceiling_dec - F - R_rs - I_d) / 2`. Count consumed scan bits and reject a scan that ends early. Do not use `flashraw` `Limits::default()`.
5. **Metadata:** an OpenCDR-owned normaliser (section 5), on top of `kamadak-exif` (BSD-2-Clause) or `raw-files` (MIT OR Apache-2.0), never on the guest's own parser of untrusted text.
6. **Output:** the existing M1 encoders; default webp (lossy, pure Rust, `image-webp` 0.2.5). No RAW-specific encoder.
7. **Gate:** no RAW decoder enters a guest until a hostile-header test (probe in section 3's pattern) runs on the real module under the per-VM ceiling, with F counted.

## Unverified / Open Questions
- **Not probed:** `irradiance` hostile headers and truncated scans (code reading only); `libjpeg-turbo-rs` lossless allocation caps; `filmcraft-dng` and `rust-motion-dng` hostile headers; `rawshift-image` raw modules (streaming and allocation not traced).
- **Input streaming:** whether an OpenCDR sequential decoder can read a TIFF file in order through option A's `read(ptr, cap)` without a seek (strip offsets may not be in file order), and whether `jpeg-decoder` consumes a host `read()` chunk by chunk; neither was probed. Option A has no seek (`guest-abi.md` F1).
- **Encoder working set at 2048 x 1365 RGB8:** the 5 B/px factor is measured at 4096² RGBA (`image-codecs.md` section 7.3); the RGB8 fit-box figures are extrapolated by pixel count, not measured.
- **`flashraw` format claims** (40 formats, 2,008 of 2,016 corpus files) are the author's; no sample was opened, by rule. CR3 streaming is unverified (`canon_crx`, 2,776 lines, not read).
- **`irradiance` LJPEG correctness** is attested by its own tests and a `dnglab` comparison the README cites. Not re-run here.
- **Provenance** of `flashraw` (undeclared), `filmcraft-dng` and `rust-motion-dng` (clean-room claims, unaudited), and `irradiance` (clean-room claim, `dnglab` used as an oracle). A human review of any adopted crate is needed before shipping.
- **wasm runtime:** no candidate was executed under wasmtime or V8; "built" means `cargo check`.
- **`cargo-geiger`** was not run in this pass; unsafe counts are keyword `grep` counts on each crate's own source.
- **The `exif` crate** is a libexif wrapper; its own libexif licence (LGPL) is not checked in this pass, because the crate already fails pure Rust.
- **Owner's 100 MB example** (section 4) implies 17.6 bits per pixel; the intended sensor and compression are not specified.

## Sources
- `[S1]` crates.io registry metadata (`https://crates.io/api/v1/crates/<name>`), queried 2026-12-05, for every candidate named above. Versions and dates as in the tables.
- `[S2]` `.crate` tarballs, `https://static.crates.io/crates/<name>/<name>-<version>.crate` (e.g. `irradiance-0.2.7`, `flashraw-0.6.0`, `flashraw-core-0.6.0`, `flashraw-codecs-0.6.0`, `flashraw-formats-0.6.0`, `raw-files-0.10.0`, `rawkit-0.1.0`, `filmcraft-dng-0.9.0`, `rust-motion-dng-1.1.0`, `rawshift-image-0.1.1`, `rawshift-core-0.1.1`, `jpeg-decoder-0.3.2`, `libjpeg-turbo-rs-0.10.1`, `zune-jpeg-0.5.16-rc3`, `kamadak-exif-0.6.2`, `nom-exif-3.8.0`, `rexif-0.7.6`, `little_exif-0.6.23`, `gufo-exif-0.5.5`, `tiff-0.11.3`, `demosaic-0.3.0`, `bayer-0.1.5`, `rsraw-sys-0.1.1`, `rawler-0.8.0`, `rawloader-0.37.2`, `imagepipe-0.5.1`, `quickraw-0.2.1-alpha.1`, `ljpeg-0.1.2`, `libopenraw-0.4.0-alpha.13`, `zenraw-0.2.0`, `dng-1.6.0`).
- `[S3]` OSV: `POST https://api.osv.dev/v1/query` (crates.io), 2026-12-05; `https://api.osv.dev/v1/vulns/RUSTSEC-2021-0143` (published 2021-01-04).
- `[S4]` NVD: `https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2026-111272` (status Deferred, published 2026-10-15), 2026-12-05.
- `[S5]` Repositories named in the registry metadata: `https://github.com/jysf/irradiance`, `https://github.com/ybouane/flashraw`, `https://github.com/kuolas/raw-files`, `https://github.com/GraphiteEditor/Graphite/tree/master/libraries/rawkit`, `https://github.com/justin13888/rawshift`, `https://github.com/sjkim1127/rust-motion`, `https://github.com/imazen/zenraw`, `https://github.com/apertus-open-source-cinema/dng-rs`, `https://github.com/dnglab/dnglab` (rawler), `https://github.com/pedrocr/rawloader`, `https://gitlab.com/dcuddeback/exif`, `https://github.com/image-rs/jpeg-decoder`, `https://github.com/image-rs/image-tiff`, `https://github.com/mindeng/nom-exif`.
- `[S6]` Local survey `docs/research/image-codecs.md` (issue #16, 2026-12-05, worktree `7-research-evidence`): section 4 (WebP working-set formula), section 5 (wasm32 matrix), section 7.1 and 7.4 (pure-Rust lossy WebP), section 7.3 (encoder peak measurements), section 10 (RAW pointer).
- `[S7]` Probe: `probe-ljpeg` (`jpeg-decoder` 0.3.2, native `cargo build --release`), inputs and outputs in the researcher's scratch directory, not committed; commands in section 3.
- `[S8]` `irradiance` README `## Scope and roadmap` (`PROJ-003`, `PROJ-004`), in `irradiance-0.2.7`.
- `[S9]` `filmcraft-dng` README "Specifications" and "What it decodes", in `filmcraft-dng-0.9.0`, and the ITU-T T.81 / ISO/IEC 10918-1 and Adobe DNG specifications it cites (1.4.0.0 to 1.7.1.0).
- `[S10]` `flashraw` README and `lib.rs` header, `flashraw-0.6.0` (claims unverified).
- `[S11]` `irradiance-0.2.7` source (`[S2]` tarball): `src/plane.rs` (56-61 unit rules; 470 `validate`; 723-734 `Plan::new`; 978 units table; 995 `units`; 1758-1784 Compression-7 strip decode) and `src/ljpeg.rs` (1500, 1536 `reconstruct_window` restart check; 1701, 1742 two-component restart check; 1846 `decode_parsed_into`).
- `[S12]` `jpeg-decoder-0.3.2` source (`[S2]` tarball): `src/decoder/lossless.rs` (`:9` `impl<R: Read> Decoder<R>`, `:17` `npixel`, `:19` `results`, `:49` `differences`), `src/decoder.rs` (`:134` `Decoder::new`, `:152` default limit, `:636` size check), `src/huffman.rs:125`.
- `[S13]` `docs/research/guest-abi.md` (issue #18, 2026-12-05, worktree `7-research-evidence`): F1 (imports: memory, `read`, `write`; no seek), F2 (4,096-byte frames with a 5-byte header), F3 (host-set memory maximum), F5 and F6 (copied lists).
- `[S14]` `ARCHITECTURE.md` in this worktree: §2 (trust zones, Z1 decoder VM assumed compromised) and §3 (security argument; denial of service bounded by the memory ceiling and a fresh VM per document). AGENTS.md, Core Principles §2 (decoder VM assumed compromised; zero capabilities).
