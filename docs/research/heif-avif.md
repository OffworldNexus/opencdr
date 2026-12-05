# HEIC/HEIF and AVIF decoder choice (issue #91)
- Node: #91 - Author: researcher - Date: 2026-12-05
- Builds on: [c-codecs-wasm](2026-12-05-c-codecs-wasm.md) (zero-import wasm32 method, pins, libm caveats) and [image-codecs](image-codecs.md) (measurement style, lying-header method).
- Tags: (V) = verified by the researcher from the primary source or a run. (S) = reported by a sub-researcher from a primary source, not re-opened here. Treat (S) as a lead until checked.

> Deferred past M1 by owner decision #116 (no HEVC decoder, AVIF off, no LGPL module). Kept as research; revisit when the owner reopens the question.

Units and terms: memory in MiB (2^20 B) and GiB (2^30 B); GB (10^9 B) only where a source states it; B/px = bytes per coded luma pixel; file sizes in B. CICP values are numeric code points, not characters. HEVC = H.265; AV1 = AOMedia Video 1; AVIF = AV1 in HEIF; HEIC = HEVC in HEIF; ISOBMFF = ISO base media file format; IR = the verified intermediate representation between the decoder and encoder VMs; Exif = the TIFF-structured camera metadata block (EXIF 2.32); XMP = Extensible Metadata Platform (RDF/XML metadata); ICC = colour profile format (ICC.1); grid = HEIF derived item that tiles independent items into one image; tmap = the ISO 21496-1 tone-map (gain map) derived item; SDR/HDR = standard vs high dynamic range (HDR here means a PQ or HLG transfer); ispe = image spatial extents property; iloc = item location box; irot/imir = HEIF rotation/mirror transforms; CICP = coding-independent code points (ITU-T H.273); PQ/HLG = HDR transfer functions; ERANGE/EAGAIN/EINVAL = errno codes (wasi numbering in the guest).

Vocabulary: existing codes are `unknown-format`, `malformed-input`, `kind-not-allowed`, `pixels-exceeded`, `memory-exceeded` (docs/policy.md). Anything marked PROPOSAL is for the architect: `unsupported-colour`, `orientation.conflict`, the `hdr` and `apply_grain` keys, and enablement as `allow` tokens (`image/avif`, `image/heic`) rather than new `formats.*` keys. `max_pixels` is the Policy key; `frame_size_limit`, `all_layers` and `strict_std_compliance` are dav1d settings, internal to the guest.

## TL;DR
- **HEIC/HEIF has no patent-acceptable HEVC path without an owner decision. Say so first:** code-licence-clean HEVC decoders exist (libhevc, Apache-2.0 C; several MIT/Apache/BSD Rust crates), but every HEVC decoder practises the same pooled patents, and the licence does not clear them. The pools license device and software makers, not open-source libraries. HEIC stays rejected with the existing code `unknown-format` until owner decision O1 is taken.
- **AVIF has a code-licence-clean path (BSD-2-Clause; patent status open, O2), measured:** dav1d 1.5.5 (C, asm off) built as a zero-import `wasm32-wasip1` guest. It decodes synthetic 8-bit 4:2:0 stills to 4096² with output identical to a native build of the same code, peaking at 34.4 MiB of linear memory including the input copy, for that one case (a fit, not a bound). A frame header over the size limit was refused before any picture buffer in one measured case (ERANGE at the header). A complete hostile frame is untested (section 12).
- **AV1 is not royalty-free in practice.** AOM PL 1.0 grants only the claims of its licensors; the Sisvel AV1 pool (21 owners, over 1,900 patents) publishes rates; and two 2025–26 infringement suits against AV1 products are reported (section 4). AVIF therefore also needs owner decision O2. The Sisvel rates were read from search-result excerpts, not a full fetch.
- **The container is ours.** No surveyed crate enforces the item, extent, grid, reference and size caps we need, and libheif (LGPL-3.0-or-later) cannot be shipped in WASM. We write a strict ISOBMFF/HEIF reader inside the decoder VM (section 7). The reader is compromised with the VM; the IR verifier is the real guarantee.
- **Scaled decode does not exist for AV1 or HEVC.** The memory cost scales with the full coded picture. The per-picture cost is about 2 B/px for 8-bit 4:2:0 AVIF. For one 8-bit 4:2:0 4096² still, memory was measured at 34.38 MiB including the input copy: a fit, not a bound. `max_pixels` is the policy input to that fit, measured for that single case (section 6).
- **Colour and orientation:** a closed set (sRGB, BT.709, Display P3, BT.2020 SDR) converted in the decoder VM; PQ/HLG rejected by default; EXIF orientation applied exactly once; metadata off by default (`metadata = none`), and an allow-list under `keep` (sections 8–9).

## Recommendation

| Path | Pick | Fallback | Reason | Status |
|---|---|---|---|---|
| **AVIF decode** | dav1d 1.5.5, C, zero-import wasm32, single thread; Policy key `max_pixels` is passed to the guest as its internal setting `frame_size_limit` | rav1d (Rust port, BSD-2-Clause, about 350 `unsafe` sites, no wasm32 build yet) | Code-licence-clean (BSD-2-Clause). A BSD-2 decoder gives no patent right. Built and run here; native and wasm fingerprints equal; a frame header over the size limit was refused before any picture buffer (one measured case; the EAGAIN and EINVAL rows are not limit refusals); a complete hostile frame is untested (section 12); CVE-2024-1580 is fixed in 1.4.0 | Ready to build behind decision **O2** (AV1 patent status, open) and the container reader |
| **AVIF container** | own strict ISOBMFF reader in the decoder VM | `heifer-isobmff` 0.13.0 (MIT OR Apache-2.0, zero `unsafe`) with the caps added in front of it | No surveyed parser enforces our caps; a reader for `iloc`/`iinf`/`iprp`/`iref`/`grid`/`idat` is a few hundred lines | Decision for the architect; the caps are in section 7 |
| **HEIC decode** | Pick if O1 accepts: `rusty_h265` 1.0.0 (Apache-2.0, `forbid(unsafe)`, non-SIMD build) inside our container reader. Today: none acceptable | `libhevc` (Apache-2.0 C, Android HEVC decoder) in WASM under the owner's C-codec decision (#3; C allowed) | Pure-Rust, code-licence-clean, but conformance and streaming are unmeasured; the choice needs a conformance run; patents are open (O1) | **Blocked on O1.** Until then HEIC/HEIF is rejected |
| **Not usable** | libheif (LGPL-3.0-or-later core), libde265 (LGPL-3.0), FFmpeg hevc (LGPL-2.1+), openHEVC (LGPL-2.1), x265 (GPL), `heic` crate (AGPL-3.0 OR commercial), zenavif and rav1d-safe (AGPL-3.0 OR commercial), libheif's `libheif-sys` bindings, Apple ImageIO and Windows WIC (platform APIs, not in WASM) | | Licence rule (AGENTS principle 8) | Excluded |

The decode path for both formats is: container reader (caps first) → codec guest (Policy limit before decode) → verified IR → encoder. The codec guest never sees the container.

## 1. Method and scope
- Candidate sources: crates.io metadata and the `.crate` tarballs (licence, `unsafe` count by `grep`, non-test `src/`); GitHub `LICENSE` and `COPYING` files; NVD (`services.nvd.nist.gov/rest/json/cves/2.0`) and GitHub security advisories; the AV1-AVIF specification (`https://aomediacodec.github.io/av1-avif/`, v1.2.0); the H.273 text (`https://www.itu.int/rec/T-REC-H.273`, 07/2024); libheif and libavif sources at the tags named below.
- Four parallel sub-researchers covered HEVC licences and patents, AV1 and AVIF decoders, the container layer, and colour and metadata. Their reports are merged here with the (S) and (V) flags above.
- One run, measured here: dav1d (section 6). No HEVC decoder was built or run. Its candidates are assessed on licence, patent, source structure and `cargo check` only (not measured: section 12).
- Sample inputs: none were opened. Test streams were synthetic: a Pillow AVIF writer generated stills under scratchpad (encoder backend not recorded), and their sequence headers were rewritten by a script for the hostile tests. Nothing was committed.

## 2. AVIF decoder candidates

| Candidate | SPDX (verified) | Patent exposure | `unsafe` or C note | Streams? | Header-controlled allocation? | wasm32 | CVE history (ID, link) | Maintenance |
|---|---|---|---|---|---|---|---|---|
| **dav1d 1.5.5** | BSD-2-Clause (COPYING) (S) | AV1 pools (section 4); BSD-2 has no patent clause | C plus asm; asm gated off for wasm (`meson.build`, S). Measured here | No: whole picture; output at coded size | Yes, but checkable: dav1d's `frame_size_limit` (`dav1d.h`, S; our Policy key is `max_pixels`) is checked as a 64-bit product of upscaled width and height right after the frame header, before allocation (`obu.c:1300-1301`, V); on 32-bit builds the default becomes 8192×8192 (`lib.c:208-210`, V) | **Built and run (V, section 6)**; zero imports | CVE-2024-1580, integer overflow with large frame size, CWE-190, fixed in 1.4.0 (`https://nvd.nist.gov/vuln/detail/CVE-2024-1580`, V); CVE-2023-32570, race (S) | Tag 1.5.5; pushed 2026-12-04 (S) |
| rav1d 1.1.0 | BSD-2-Clause (S) | As dav1d | Rust port: 298 `unsafe {` + 28 `unsafe fn` + 23 `unsafe impl` in 70 non-test files (S) | No | Yes, `frame_size_limit` (`dav1d.rs:141`, S) | Not built (S) | None found in NVD by keyword "rav1d" (S) | v1.1.0 2025-05-06; main pushed 2026-10-27 (S) |
| libavif 1.4.2 | BSD-2-Clause for its own code; LICENSE also carries dav1d `obu.c` BSD-2 and IJG notices (S) | As dav1d | C; its own ISOBMFF parser (`read.c`) (S) | No | `imageSizeLimit` default 16384² (`avif.h:95`, S), passed to dav1d (`codec_dav1d.c:79`, S) | Not verified | CVE-2020-36407 (grid OOB write), CVE-2025-48174 (`makeRoom` overflow, 9.1, fixed 1.3.0), CVE-2025-48175 (RGB→YUV, 6.5), CVE-2023-6351 (S, all) | Published 2026-05-26 (S) |
| libaom | BSD-2-Clause plus AOM PL 1.0 (`PATENTS`, S) | As AV1 | C | No | `AOMD_SET_FRAME_SIZE_LIMIT` (S) | Not verified | CVE-2021-30473 (9.8), CVE-2021-30474 (UAF, film-grain table), CVE-2021-30475 (9.8) (S) | Not checked |
| avif-parse 2.1.0 | MPL-2.0: flag, unmodified only (S) | As AV1 | 2 `unsafe` (S) | `read_avif<T: Read>` | Fallible `Vec`, but no policy cap; `BUF_SIZE_LIMIT` commented out (`lib.rs:30`, S) | Pure Rust (not built) | None in RustSec or GHSA (S) | 2026-03-27 (S) |
| zenavif-parse 0.6.2 | MPL-2.0: flag (S) | As AV1 | 2 `unsafe` (S) | Zero-copy slice API | Pre-allocation capped at 4096 entries and 256 MB (`lib.rs:2822,4045,5405`, S) | Not built | None found (S) | 2026-04-17 (S) |
| avif-decode 3.0.0 | BSD-3-Clause (S) | As AV1 | 9 `unsafe` (S) | No | Inherits avif-parse | Depends on rav1d on all targets (S) | None found (S) | 2026-09-20 (S) |
| av1oxide 0.6.2 | BSD-2-Clause (S) | As AV1 | 415 `unsafe` in 219 files (S) | Not verified | Not verified | Not verified | None found (S) | Created 2026-11-25: unproven |
| gamut-avif 2.0.0, oxideav-avif 0.0.18 | MIT OR Apache-2.0; MIT (S) | As AV1 | n/a | n/a | n/a | Decoder incomplete (tile parsing and reconstruction open, #259, S); oxideav-avif depends on a scaffold with no decoder (S) | n/a | 2026 (S) |
| zenavif 0.1.6, rav1d-safe 0.6.0 | **AGPL-3.0-only OR commercial** (S) | n/a | n/a | n/a | n/a | n/a | n/a | **Excluded** |

Pick: dav1d. Fallback: rav1d, which has the same frame-size model but about 350 `unsafe` sites and no wasm32 evidence. libavif is not used as a codec wrapper: its container code is useful as a reference, not as a dependency, because we need the caps ourselves.

## 3. HEVC (HEIC) decoder candidates

Every row below carries the same HEVC patent exposure (section 4); the licence column is the only thing that differs.

| Candidate | SPDX (verified) | Patent exposure | `unsafe` or C note | Streams? | Header-controlled allocation? | wasm32 | CVE history | Maintenance |
|---|---|---|---|---|---|---|---|---|
| libhevc (Ittiam, Android) | Apache-2.0 (GitHub licence field and repo LICENSE, S) | HEVC pools (section 4) | C; `fuzzer/` directory in the tree (S) | Not measured | Not measured | Not built | 18 NVD keyword hits, e.g. CVE-2017-0391 (DoS), CVE-2019-9315 (uninitialised variable) (S) | Repo pushed 2026-12-04 (S) |
| **rusty_h265 1.0.0** (candidate) | Apache-2.0 (S) | HEVC pools | `forbid(unsafe)` in the main crate; the `rusty_h265-accel` SIMD crate (Apache-2.0) has 741 `unsafe` sites in 6 files and is excluded (S) | Not measured | Not measured | `cargo check --target wasm32-unknown-unknown` passes (S, not run) | 0 advisories (S) | Updated 2026-12-05 (S) |
| rust_h265 0.4.1 | MIT OR Apache-2.0 (S) | HEVC pools | 38 `unsafe` sites in 4 files (S) | Not measured | Not measured | `cargo check` passes (S) | 0 RUSTSEC or OSV (S) | 2026-11-03; 858k downloads (S) |
| heic-rs 0.1.5 | MIT OR Apache-2.0 (S) | HEVC pools | `forbid(unsafe)`; `no_std` core; `DEFAULT_MAX_PIXELS` 256 Mpx (S); HEIF container and HEVC in one crate | Not measured | Not measured | `cargo check` passes (S) | 0 (S) | 2026-11-21 (S); conformance claims not verified |
| heic-decoder 0.1.1 | MIT OR Apache-2.0 (S) | HEVC pools | `forbid(unsafe)` (S) | Not measured | Not measured | `cargo check` passes (S) | 0 (S) | 2026-10-20 (S) |
| nanocodec-hevc 0.12.0 | BSD-3-Clause (S) | HEVC pools | `forbid(unsafe)` (S) | Not measured | Not measured | `cargo check` passes (S) | 0 (S) | Created 2026-11-15; 301 downloads: too new |
| heifer-hevc-dec 0.13.0 | MIT OR Apache-2.0 (S) | HEVC pools | 0 `unsafe` (S) | Not measured | Not measured | `cargo check` passes (S) | 2 RUSTSEC panics: RUSTSEC-2026-0456 (tile layout vs SPS), RUSTSEC-2026-0460 (chroma QP offsets) (S) | 2026-12-04 (S) |
| zune-heic 0.5.1 | MIT OR Apache-2.0 OR Zlib (S) | HEVC pools | 49 `unsafe` sites in 6 files (S) | Not measured | Not measured | Not checked | 0 (S) | 2026-11-29 (S) |
| libde265 | LGPL-3.0 (COPYING, S) | HEVC pools | C | Not measured | Not measured | LGPL WASM builds exist (S) | 68 NVD keyword hits; CVE-2025-29482, SAO buffer overflow, 6.2 (`https://nvd.nist.gov/vuln/detail/CVE-2025-29482`, S) | **Excluded: LGPL in shipped WASM** |
| FFmpeg hevc | LGPL-2.1+ for the default build (S) | HEVC pools | C | n/a | n/a | n/a | 19 NVD keyword hits, not HEVC-specific (S) | **Excluded: LGPL** |
| openHEVC | LGPL-2.1 (S) | HEVC pools | C | n/a | n/a | n/a | n/a | **Excluded: LGPL**; last push 2023-06-19 (S) |
| HM (reference software) | BSD-style; no patent licence granted (its COPYING says so, S, from a mirror) | HEVC pools | C++ reference; not a production decoder | n/a | n/a | Not built | n/a | Reference only |
| libheif 1.23.7 | LGPL-3.0-or-later core (`COPYING`, `box.cc`, `heif.h` headers, V) | HEVC pools | C++; plugins also LGPL; codecs separate (section 7) | Whole file in memory | Caps present (section 7) | Not permitted in WASM | 63 NVD keyword hits (S); the 2026 items are in section 10 | v1.23.7 2026-10-26 (S) |

**Reading:** Under the owner's licence rule, libhevc and the Rust crates are candidates. libde265, FFmpeg, openHEVC and libheif are out. HM is a reference, not a route. Between candidates, `rusty_h265` (no `unsafe` in the main crate) is the Rust pick, and libhevc is the C fallback. Neither is measured. Choosing between them needs a conformance run on public test bitstreams (lab work; not run here) and a streaming and allocation probe like section 6.

## 4. Patent exposure (first-class; facts with sources, not legal advice)

**HEVC (HEIC).** Three things are live as of 2026-12-05.
- **VCL Advance (ex-Via LA HEVC/VVC programme).** Access Advance acquired the programme on 15 Dec 2025 (`https://www.via-la.com/licensing-2/hevc/`, V). The published rate is $0.00 for the first 100,000 units, then $0.30 per unit (Region 1) or $0.20 (Region 2), with an enterprise annual cap of $30M. Its scope is stated as "devices implementing the technology" (V). Software is not addressed on that page.
- **Access Advance HEVC Advance (S).** Its pages describe licences for "HEVC Decoders … in devices, software, or through Cloud Based Services", with royalties on "HEVC Software Sold separately from a device" and cloud decoders "per authorized user" (`https://accessadvance.com/topic-what-do-we-license/`, S). No free-software exemption was found (S). The rate table did not render (S).
- **Velos Media (S).** It no longer runs a pool; it licenses bilaterally and is enforcing (reported against ByteDance, Disney and DAZN). An ex parte reexamination request on US 11,786,596 (sign-bit hiding, a coefficient-decoding feature every HEVC decoder needs) was filed on 2026-09-18 (S). Individual holders outside pools (for example Sharp, Huawei, Dolby, InterDigital) are reported by secondary press only (S).
- **Who is exposed (S, from the pool terms):** the licences are granted to parties that sell devices or software which incorporate an HEVC decoder. The party that ships the closed-source binary is exposed, and so are device makers and cloud operators. Whether publishing source counts as a "Sale" is not stated in the retrieved terms.
- **Apache-2.0 section 3 does not reach third-party pool patents (V).** It licenses "those patent claims licensable by such Contributor that are necessarily infringed by their Contribution(s)" (`https://www.apache.org/licenses/LICENSE-2.0.txt`). The same exposure applies to any H.265 implementation, whatever its code licence.

**AV1 (AVIF).**
- **AOM Patent License 1.0 (V, `https://aomedia.org/license/patent-license/`).** §1.1 grants "a non-sublicensable, perpetual, worldwide, non-exclusive, no-charge, royalty-free, irrevocable … patent license to its Necessary Claims to make, use, sell, offer for sale, import or distribute any Implementation". §2.9 defines a Licensor as a Licensee that makes, sells, imports or distributes an Implementation, or an AOM participant. §2.10 limits Necessary Claims to patents "owned or controlled by the Licensor". §1.3 terminates the licence if the licensee sues over an Implementation. §1.2.1 requires the licence text to ship with any distributed Implementation. **So the grant covers only each licensor's own claims. It clears no third-party patent.**
- **Sisvel AV1 pool (S, `https://sisvel.com/licensing-programmes/audio-and-video-coding-decoding/video-coding-platform-av1`; rates from its published sublicence agreement).** 21 patent owners, over 1,900 patents (S). Standard rate EUR 0.32 per unit for consumer devices and EUR 0.11 for non-display devices, compliant rates EUR 0.24 and EUR 0.08 (S: the rate text was read from search-result excerpts of the published agreement, not from a full fetch; scope S). Whether a software decoder inside an app is a "consumer device" under those terms is not stated (S, unknown).
- **Reported suits (S, not re-opened):** Dolby v. Snap, D. Del. 1:26-cv-00317, filed 2026-03-23, seeking an AV1 injunction on US 10,404,272 (`https://courtlistener.com/docket/72582162`, S). InterDigital v. Amazon, D. Del. 1:25-cv-01365, filed 2025-11-07, alleges that Amazon devices which "decode AV1 or VP9 streams" infringe five US patents (S). Access Advance's press release calls the Dolby suit "the first assertion of a patent accusing an AV1 implementation by an Access Advance licensor" (S). No ruling on validity or essentiality was found.
- **Who is exposed:** a BSD-2 decoder gives no patent right. Shipping the decoder makes OpenCDR a distributor of an Implementation (AOM PL §2.9), but it holds no necessary claims of its own, so the grant gives its users nothing from third parties. The exposure sits with the product that decodes AV1 and with the licensors' own claims.

**Consequence for the owner.** AVIF and HEIC both carry patent exposure that the code licence cannot remove. The decisions are O1 and O2. We give facts, not an opinion on infringement.

## 5. Decode at target size; allocation

- **AV1 and HEVC have no DCT-domain scaling.** A picture decodes at its coded size. Superres upscales within the frame (dav1d sizes buffers on the upscaled width, `picture.c:189`, S). `Dav1dSettings` has no target-size field (S). "Target size" therefore means full-size decode, then host downscaling of the output into bands.
- **The memory cost is the coded picture.** dav1d's picture allocation is `aligned_w = ceil128(w)`, `aligned_h = ceil128(h)`, `y_stride = aligned_w << hbd`, with the chroma planes added (`picture.c:46-71`, S). For one 8-bit 4:2:0 picture that is about 1.5 B per aligned pixel; 10- and 12-bit double it (S). The measured total in section 6 is about 2 B/px, which includes decoder working state.
- **Tiles and grids.** An AVIF `grid` item composes independent AV1 items (`read.c:2206-2250`, S). Each tile can be decoded in its own guest instance and downscaled into an output band, so the peak is one tile's picture, not the grid. Design intent, unmeasured: N tiles = N instances, each with its own fuel budget. The brief says iPhone HEIC is a 512-px tile grid; that is not verified here (no sample was opened, and no grid HEIC was inspected). Plain HEVC or AV1 stills are not tiled.
- **Allocation follows header values, but checkably.** The sequence header's `max_frame_width/height` are stored (`obu.c:170-171`, S) and bound later frames. The frame header's upscaled width × height (a 64-bit product, `obu.c:1300-1301`, V) is checked against `frame_size_limit`, the guest's internal copy of `max_pixels`, immediately after the header is parsed, and that check comes before any picture buffer is requested. The picture is allocated in `dav1d_submit_frame` (`decode.c:3573`, V), which runs once the frame's tile data is parsed (`obu.c:1672`, V). A lying header with **no complete tile data** did not allocate in the probe (EAGAIN and EINVAL rows, section 6; these are incomplete-frame and bad-tile-layout results, not limit refusals). A lying header with complete tile data is untested here; it is expected to reach allocation (unmeasured), which is why the limit must come from Policy, not from the file.
- **Time.** Not bounded by memory. AV1 decode at 4096² took about 0.6 s in Node (V8, one run; section 6, indicative). A time bound (fuel or deadline) is still required, as for the JPEG guest in the C-codec note. The high-ratio case is the worst one: a constant-colour 8192² frame could be a few hundred bytes (expected, unmeasured), so a small file can cost a full picture's decode time and memory. Fuel unit: open. The probe measured no fuel for dav1d; the C-codec note's unit was wasmtime instructions, and the dav1d default budget is open.
- **AV1 item-stream rules (required; the probe did not enforce them).** The final guest must set `all_layers = 0`, `operating_point = 0`, `strict_std_compliance = 1` and `output_invisible_frames = 0`. The probe set `n_threads = 1`, `max_frame_delay = 1`, `apply_grain` (a host argument, 1 in the runs), `frame_size_limit` (a host argument) and a NULL logger. It left `all_layers` at dav1d's default of 1 and `strict_std_compliance` at 0; `operating_point` and `output_invisible_frames` were at their defaults of 0 (`dav1d_default_settings` in `lib.c`, V). The rules: exactly one shown frame; reject a second frame OBU, `show_existing_frame`, `spatial_id > 0`, and any OBU after the frame. The probe returned the first picture and stopped, and it enforces none of these (unmeasured). The build is `buildtype=release` with `-DNDEBUG`, so `assert` is compiled out, and dav1d's input validation returns an error code without aborting (`validate.h`, V). On the final build, a wasm trap, abort or assert must map to the existing code `malformed-input` on a healthy host, with no trap text echoed. Not tested: no trap was provoked in the probe.

## 6. Measurement: dav1d 1.5.5 as a zero-import wasm32 guest (run here)

**Build** (scratchpad, not committed; recipe is a follow-up):
- Source: `https://github.com/videolan/dav1d/archive/refs/tags/1.5.5.tar.gz`, sha256 `76ad07ab121d68407b64a6f50f540c90ca0b066d178bdc9adbea14acf4ce25a9` (tag archive, not a commit pin; GitHub may regenerate archives, so pin the commit before shipping). (V)
- Toolchain: wasi-sdk 34.0 (clang 23.1.0-wasi-sdk), archive sha256 `b761e3a0721dbae9c09a0059e5fdb2bf917d1b4a8a7b430fb3b5aafb0984b2c4` (matches the pin in the C-codec note, V); meson 1.12.1 (V).
- meson: `-Ddefault_library=static -Denable_asm=false -Denable_tools=false -Denable_tests=false -Denable_examples=false -Dlogging=false`, release, `c_args` with `--target=wasm32-wasip1 --sysroot=<sdk>` and `-D_POSIX_C_SOURCE=200112L`. The last flag is needed because meson's `clock_gettime` probe does not see the declaration under `-std=c99` (V, observed as a `has_function` failure).
- Guest (`guest_dav1d.c`, ours): `n_threads = 1`, `max_frame_delay = 1`, `frame_size_limit` (the internal name for `max_pixels`) from the host, `logger.callback = NULL`, exports `opencdr_alloc`, `opencdr_run`, `opencdr_stats` (fixed 10 × u32 struct). `dav1d_data_wrap` needs a non-NULL free callback (`data.c:63-65`, V); we pass a no-op because the input stays in linear memory.
- **Imports (V).** The first link pulled four WASI imports: `clock_time_get`, `args_get`, `args_sizes_get`, `proc_exit`. The linker pulled in libc's `clock_gettime` (which reads `__wasi_clock_time_get`) and the reactor init (which reads the args); the full reference chain from dav1d's sources was not traced. We link four tiny shims (`wasi_stub.c`) that return ENOSYS or zero counts for those symbols, use `crt1-reactor.o`, `--no-entry`, `--gc-sections`, and cap memory with `--max-memory`. `WebAssembly.Module.imports(...)` then returns `[]` on Node v26.14.0. dav1d never reaches the shims on the decode path (single thread, no logging, no clock reads in its own sources). The shims are part of the recipe and must be reviewed as such.
- Variants: `--max-memory=268435456` (256 MiB) and `4294967296` (4 GiB). Exports: `memory`, `_initialize`, `opencdr_alloc`, `opencdr_run`, `opencdr_stats`.

**Host:** Node v26.14.0 (V8). The module is instantiated with an empty import object. The peak is the linear-memory high-water (`memory.buffer` pages, which never shrink), so it includes the input copy and the instance. Fresh instance per run. Native reference: the same `guest_dav1d.c` compiled with gcc against a native libdav1d (also C path, asm off).

**Input:** synthetic stills written by Pillow's AVIF encoder (`quality=60`, `speed=10`; backend not recorded), 8-bit 4:2:0. The AV1 payload was taken from the `mdat` box by a test script (`extract_av1.py`); the container was not in the guest for these runs.

**Valid stills** (both builds identical):

| Size | Input (B) | Linear memory (MiB) | Wasm time (ms, one run, indicative) | Output fingerprint = native |
|---|---|---|---|---|
| 64 × 64 | 605 | 0.75 | 6 | yes (`f1a8aa781f2fee69`) |
| 512 × 512 | 13,957 | 1.25 | 24 | yes (`e929945e3ea98f6a`) |
| 1024 × 1024 | 50,962 | 2.88 | 48 | yes (`83a3399959a0bfa9`) |
| 2048 × 2048 | 197,541 | 9.38 | 160 | yes (`4f0a7be02836ed0b`) |
| 4096 × 4096 | 783,497 | 34.38 | 600 | yes (`1ad6965d1cccdad9`) |

The fingerprint is FNV-1a 64 over the decoded luma and chroma rows (8-bit). Native and wasm agree on all five. This shows that the wasm build computes the same output as the native build of the same C code. It does not show that the output is correct against a reference decoder (not run). The linear-memory column includes each input copy (783,497 B = 0.75 MiB at 4096²), so the decoder's own share at 4096² is about 33.6 MiB.

**Memory fit.** Using the 1024²–4096² points, `linear MiB ≈ 1 + input MiB + 2.0 × W × H / 2^20` (B/px over coded pixels), within 0.7 MiB at 2048² and 4096². This is a fit on four 8-bit points, not a bound: **measured 34.38 MiB of linear memory, including the 0.75 MiB input, for one 8-bit 4:2:0 4096² still.** Unmeasured: 10-bit (about double, per the picture allocation formula), 4:4:4, 12-bit, film grain (a second picture copy), dav1d's eight reference pictures in `refs[]`, complete hostile frames and multi-frame items. The claim that `max_pixels` bounds memory holds only for this one measured case. The 8192² row is an extrapolation: about 130 MiB, under a 256 MiB cap, and it is not measured. The wasm32 build has a built-in 8192×8192 frame limit (`lib.c:208`, V), so that is the largest picture dav1d will decode on wasm32 anyway.

**Hostile sequence headers** (`lie_seqhdr.py` rewrites only the sequence header's maximum dimensions; the frame OBU and its tile data are unchanged; inert, never committed):

| Claim | Build | Limit argument | Result | Linear MiB |
|---|---|---|---|---|
| 65536 × 65536 | 256 MiB and 4 GiB | 0 | `ERANGE` (-68 wasi, -34 native) from the built-in 8192² limit (`lib.c:208`, `obu.c:1300-1306`) | 0.69 |
| 8192 × 8192 | 256 MiB and 4 GiB | 0 | `EAGAIN` (-6): frame incomplete, no picture allocated | 0.69 |
| 8192 × 8192 | 4 GiB | 16,777,216 (4096²) | `ERANGE` at the frame header, before allocation (native `ERANGE` as well) | 0.69 |
| 4096 × 4096 | 256 MiB and 4 GiB | 0 | `EINVAL` (-28): tile layout does not match the data | 0.69 |

Limit refusals are the 65536² row (built-in limit) and the 8192²-with-4096²-limit row (explicit `frame_size_limit`, the internal name for `max_pixels`). The EAGAIN and EINVAL rows are incomplete-frame and bad-tile-layout results, not limit refusals. No row of this table allocated a picture buffer; linear memory stayed at 0.69 MiB. A complete hostile frame (tile data that satisfies the claimed size) was not constructed; it is the real allocation test and is listed in section 12.

**Not measured:** 10- and 12-bit AV1; 4:4:4 and 4:2:2; film grain on and off; `n_threads > 1` (frame threading memory); real grid items; multi-frame sequences; allocation under a complete hostile frame; time bounds (fuel, any unit) at 4096² and above; dav1d's own test vectors; any comparison of dav1d output with a reference decoder. Also not measured: `all_layers = 0`, `strict_std_compliance = 1`, the item-stream rejection rules, the trap-to-`malformed-input` mapping, and the high-ratio complete frame at `max_pixels`.

## 7. Container layer (ISOBMFF/HEIF): what we check before any codec call

**libheif** (1.23.7, `https://github.com/strukturag/libheif`): core licence LGPL-3.0-or-later (per-file headers in `box.cc`, `file.cc`, `heif.h`, and every plugin, V). Its plugins (`decoder_libde265.cc`, `encoder_x265.cc`, `decoder_dav1d.cc`, `decoder_aom.cc`) carry the same header; the codecs they call have their own licences (libde265 LGPL-3.0; x265 GPL-2.0; dav1d BSD-2; libaom BSD plus AOM PL; SVT-AV1 BSD-3-Clause-Clear; rav1e BSD-2, S). Its `WITH_*` options drop codec plugins but leave the LGPL core, so no configuration of libheif is shippable in WASM. It is useful as a test oracle, never as a linked dependency. Its defaults are: 32768² pixel cap (about 1.07×10⁹ px), 1000 items, 100 children per box, 32 extents per item, 4 GB (10⁹ B) total (`security_limits.cc:29-51`, S). libheif is in OSS-Fuzz (S).

**Item-model rules (every count and size checked before allocation, against Limits and the bytes remaining):**
1. **Box sizes:** every `largesize` stays inside its parent. Reject `size < header`, and reject overflow of `offset + size` in checked u64.
2. **Counts:** items (`iinf`/`infe`), properties (`ipco`/`ipma`), references (`iref`), extents (`iloc`), overlay inputs (`iovl`), tile counts and children: each ≤ min(Limits, remaining bytes ÷ minimum entry size) before any `Vec` is sized. The zero-field extent trick (allocation with no bytes) is the case `iloc` must refuse (RUSTSEC-2026-0458 for heifer, S).
3. **`iloc`:** offset/length sizes of 0, 4 or 8 bytes; every extent inside the file; ≤ 32 extents per item; construction method 1 (`idat`) reads stay inside the `idat` box (`box.cc:1822-1832`, S).
4. **`iinf`:** u16 or u32 count capped by Limits (GHSA-vg7w-rp49-4fc2: libheif did not enforce it on children, S; CVE-2026-142495 below).
5. **`grid`:** version 0; rows and columns 1–256 each; tile count ≤ the tile cap (value open; proposal: 256 tiles, unmeasured); each tile is its own guest instance with its own fuel budget, so N tiles = N instances; tiles of one size and format; total pixels across tiles summed in checked u64 before any tile decodes; the coverage must reach the output size (`grid.cc:45-90, 364-365, 379, 709-741`, S). Output width and height are checked in checked arithmetic before any tile is decoded.
6. **`iovl`:** signed offsets (the 2-byte sign bug is documented in libheif, `overlay.cc:44-46`, S); input count and nesting depth bounded; canvas size checked.
7. **`iref` and derived items:** libheif states that reference cycles are legal (`prem`/`auxl` point at each other, `box.cc:4023-4026`, S). We walk references iteratively with a visited set, a depth bound and a per-item decode budget, and reject a cycle at decode time, not at load.
8. **`ispe`:** width and height are u32 each. Compare `width × height` with Limits in u64 before decode, and compare the codec's decoded size with `ispe` after decode. AVIF §2.2.2 requires them to be equal (S).
9. **`clap`, `irot`, `imir`:** checked i64 arithmetic (libheif CVE-2026-84450 and CVE-2026-62289 are `clap` crop arithmetic, S). `irot` feeds grid tile coordinates (CVE-2026-48029, S).
10. **Auxiliary and transform properties** are read only as far as section 8 needs. Alpha is the only auxiliary item decoded: it uses the same `max_pixels`, must match the primary's size, and follows the same item-stream rules (section 5). All other auxiliary items are ignored, and their bytes are never read.
11. **`iloc` extents:** extents of one item do not overlap each other; the sum of an item's extent lengths is checked against its item size and Limits in checked u64; `base_offset + extent_offset` is computed in checked u64, and an overflow rejects.
12. **Shared bytes:** items whose extents point at the same bytes are allowed only inside a total-bytes budget, because each reference can cost a full decode (amplification). The budget is open (no number measured).
13. **Construction methods:** method 0 (file offset) and method 1 (`idat`, rule 3) are handled. Method 2 (offset into another item's data) is recursive, so it needs a depth bound and cycle rejection. Its handling is a rule, not measured.
14. **`ipma` and properties:** property indices are 1-based, and index 0 means none; an index outside the `ipco` count rejects; an essential property the reader does not understand rejects; each item's association count is capped by Limits (value open).
15. **`pitm`, `iref`, `infe`:** `pitm` missing, duplicated, or naming a non-image item rejects; the total `iref` reference count and each entry's `reference_count` are capped by Limits (values open); `infe` `item_type`, `item_name` and `content_type` are length-bounded (value open) and never echoed in errors; `meta` inside `meta`, and more than one top-level `meta`, reject.
16. **Derived-item graph:** cost is bounded by the sum of all item decodes in the graph, not per item, so many small `grid`, `iden` or `auxl` items cannot multiply the cost; the walk is iterative with a visited set.

The container reader runs inside the decoder VM and is compromised with it. Its caps are policy for the honest case; the real guarantee is the IR verifier. The reader and the codec guest share the same Limits, and the host re-checks the declared output size against Policy before the encoder runs.

**Pure-Rust containers surveyed.** The licence came from the tarball; `unsafe` is non-test `src/`.

| Crate | SPDX (verified) | `unsafe` | Streams? | Header-controlled allocation | CVE or advisory | Note |
|---|---|---|---|---|---|---|
| **Own reader (recommended)** | ours | 0 (`forbid`) | slice | caps from Limits | n/a | Only option with the caps in place |
| heifer-isobmff 0.13.0 / heifer 0.13.0 | MIT OR Apache-2.0 (S) | 0 (S) | slice | counts bounded by remaining bytes (`boxes.rs:190,224`, S) | RUSTSEC-2026-0458 = GHSA-3243-948x-x627, fixed in ≥ 0.3.27; 0.13.0 checked (S) | tmap and the Apple gain-map URN are present (S) |
| avif-parse 2.1.0 | MPL-2.0: flag (S) | 4, all FFI (`c_api.rs`, S) | `read_avif<T: Read>` | fallible, no cap (`BUF_SIZE_LIMIT` commented out, S) | none in RustSec (S) | no `ispe`, `irot`, `imir`, `clap` parsing (S) |
| zenavif-parse 0.6.2 | MPL-2.0: flag (S) | 4, all FFI (S) | slice | `max_grid_tiles` 1000; animation 10,000 (S) | none (S) | caps exist, unused by us |
| heic-rs 0.1.5 | MIT OR Apache-2.0 (S) | 0 (`forbid`, S) | slice | 256 Mpx default (S) | none (S) | no tmap (S) |
| heif-oxide 0.2.0 | MIT OR Apache-2.0 (S) | 0 (S) | slice | `parse_with_limits(max_item_payload_bytes)` (`boxes.rs:253`, S) | none (S) | |
| oxideav-heif 0.0.15 | MIT (S) | 0 (`forbid`, S) | slice | not reviewed | none (S) | |
| mp4parse 0.17.0 | MPL-2.0: flag (S) | 0 (S) | `read_mp4<T: Read>` | not audited | none (S) | last release 2023-05-29 (stale) |
| isobmff 0.1.1, gamut-isobmff 3.0.0, gamut-heic 0.2.2, zune-isobmff 0.5.0 | MIT OR Apache-2.0 (isobmff and gamut ship no LICENSE file, S) | 0 in src (S) | box syntax only or slice | not reviewed | none (S) | no item model in zune-isobmff |
| heic 0.1.6 | AGPL-3.0-only OR commercial (S) | n/a | n/a | n/a | n/a | **Excluded** |

**CVEs in the container layer (2026 items dominate; verified IDs marked V).**
- **CVE-2026-142495 (V)**, `https://nvd.nist.gov/vuln/detail/CVE-2026-142495`: libheif 1.19.0 before 1.23.4, unbounded `infe` items (`Box_iinf::parse`, `Box::read_children`): quadratic CPU and gigabytes of heap; "overflow the WebAssembly stack in Emscripten builds". CWE-770; NVD status Deferred; CVSS 3.1 6.5 (vulncheck); GHSA-vg7w-rp49-4fc2 (V via NVD references).
- **CVE-2026-142504 (S):** decoded depth differs from the `av1C`/`hvcC` and handle depth, out-of-bounds reads. Our rule: a mismatch is a reject.
- **CVE-2026-84383 (S, 9.8):** heap overflow, nested `iden`/`auxl`. **CVE-2026-84447 (S, 7.5):** repeated decode of derived items (CPU). **CVE-2026-32740 (S, 8.8):** grid tile heap overflow. **CVE-2026-48029 (S, 7.1):** `irot` in grid tile placement. **CVE-2026-47709 (S, 5.5):** NULL dereference when `ispe` is missing. **CVE-2024-41311 (S, 8.1):** overlay offset. **CVE-2026-84384 (S, 7.5):** `mime` metadata and `unci` decompression without an output bound. **CVE-2026-84450 and CVE-2026-62289 (S):** `clap` arithmetic. **CVE-2026-84449 (S):** RGB→YCbCr stride overflow. **CVE-2023-49462 and CVE-2023-49463 (S):** segfaults in the EXIF reader.
- **Box-size overflow** appears only as GHSAs in this window (GHSA-95jx-g5vf-cpp8, SampleAuxInfo integer overflow; GHSA-9h96-c44j-jpq9, stride overflow, S). No CVE in the feed (S).
- **RUSTSEC-2026-0458 (S)** (heifer: zero-field extents allocate nothing and count against nothing).

**Multi-picture and sequence items.** `msf1` brand routes to the sequence path (`brands.cc:141,162`, S). Most of the 2026 CVEs sit on that path (S). Policy: a typed rejection in the still path.

## 8. Colour, bit depth and orientation

**Colour signalling.** `colr` with `nclx` (7 bytes: primaries u16, transfer u16, matrix u16, full-range bit) or `nclc` (6 bytes), or `colr` with an ICC profile (`prof`/`rICC`, raw ICC bytes) (libheif `nclx.cc:224-257`, S). Neither libheif nor libavif converts with the ICC profile; libavif's `ignoreICC` only stops surfacing it (`avif.h:1396`, S).

**Rules (proposals; for the architect).** ICC bytes never reach the output. An oversize `colr prof` is rejected as a size breach before any byte is copied (ICC-bomb corpus entry, section 12). `matrix_coefficients`: 1 (BT.709) and 9 (BT.2020 non-constant) are accepted with matching primaries; 0 (identity), 8 (YCgCo) and 2 (unspecified) are rejected in this version, because the closed set has no conversion for them. When `nclx` and the `av1C`/sequence-header CICP disagree, reject on mismatch (recommended, as for bit depth).

**H.273 code points** (Tables 2–3 of ITU-T H.273, 07/2024; read from the PDF by a sub-researcher, S):

| Field | Code | Meaning |
|---|---|---|
| primaries | 1 | BT.709 (sRGB primaries) |
| primaries | 9 | BT.2020 / BT.2100 |
| primaries | 12 | SMPTE EG 432-1: **Display P3, D65 white** |
| primaries | 11 | SMPTE RP 431-2: DCI-P3 with DCI white (not Display P3) |
| transfer | 13 | IEC 61966-2-1 sRGB |
| transfer | 1, 6, 14, 15 | BT.709 / BT.2020 OETF |
| transfer | 16 | PQ (SMPTE ST 2084) |
| transfer | 18 | HLG (ARIB STD-B67) |
| either | 2 | unspecified |

libavif's `AVIF_COLOR_PRIMARIES_DCI_P3 = 12` (`avif.h:354`, S) is a misnomer: code 12 is Display P3, as libheif's table agrees (S).

**Closed colour set (the decoder VM converts; the output is 8-bit sRGB):**

| Input (primaries / transfer) | Closed class | Decoder action |
|---|---|---|
| 1 / 13 | sRGB | YUV→RGB with the input matrix and range; no gamut step |
| 1 / 1 | BT.709 SDR | inverse BT.709 OETF → linear → sRGB OETF |
| 12 / 13 | Display P3 | linear P3→sRGB matrix, clip |
| 9 / 1, 6, 14, 15 | BT.2020 SDR | inverse OETF → linear BT.2020→sRGB matrix, clip |
| 9 / 16 or 9 / 18 | PQ or HLG | **reject by default** (O5); tone mapping out of scope |
| 2 / 2 or no `colr` | unspecified | assume sRGB with a diagnostic on stderr (O6) |

Linear matrices derived by the sub-researcher from the H.273 primaries (D65, six decimals; a sRGB identity check passed, S; **verify with a unit test before use**):
- Display P3 → sRGB: [1.224940, −0.224940, 0; −0.042057, 1.042057, 0; −0.019638, −0.078636, 1.098274]
- BT.2020 → sRGB: [1.660491, −0.587641, −0.072850; −0.124550, 1.132900, −0.008349; −0.018151, −0.100579, 1.118730]

Gamut clipping is a choice; the matrices are the facts.

**HDR.** PQ code 1.0 is 10,000 cd/m². In 10-bit studio range, code 509 is about 100 cd/m² and code 573 about 203 cd/m² (checked numerically from the H.273 constants, S). HLG inverse OETF constants: a = 0.17883277, b = 0.28466892, c = 0.55991073 (S). Reading PQ codes as sRGB is wrong by orders of magnitude; clipping at SDR white flattens all highlights. The only honest outputs are a typed rejection (PROPOSAL code `unsupported-colour`) or an explicit tone map. Tone mapping is out of scope until specified (the BT.2390 curve and the BT.2100 HLG OOTF were not fetched, so no tone-map parameters are recorded here).

**Bit depth.** AV1 `av1C` carries `high_bitdepth` and `twelve_bit` (`libavif read.c:448-458`, S): 8 = (0,0), 10 = (1,0), 12 = (1,1). AVIF profiles cover 8 and 10 bits; 12 is outside all AVIF profiles (AVIF §8.1, S). `av1C`, the sequence header and `pixi` must agree (AVIF §2.2.1, S); a mismatch is a reject (CVE-2026-142504, S). Rounding: integer round to nearest, `out = (v × 255 + max/2) / max`, applied after the matrix, with fixed integer tables and no libm (so output is bit-identical across hosts). libavif rounds in float (`avifRoundf`, S); libheif's 10→8 default is not verified. 12-bit input is rejected by default until measured (O11).

**Orientation.** HEIF `irot` (anticlockwise, multiples of 90°) is applied before `imir` (`avif.h:521-541`, S). `imir` axis 0 swaps top and bottom, axis 1 swaps left and right (`exif.c:14,24`, S). EXIF Orientation (tag 0x0112) maps to transforms as: 1 none; 2 imir 1; 3 irot 2; 4 imir 0; 5 irot 1 + imir 0; 6 irot 3; 7 irot 3 + imir 0; 8 irot 1 (libavif `exif.c:78-198`, S).
- libheif applies `irot`/`imir` at decode unless `ignore_transformations` (`heif_decoding.cc:57`, S), and its decode path does not read EXIF Orientation (S). libavif sets transform flags and leaves application to the caller (S).
- **Double application is a real pitfall.** Orientation 6 is `irot` 3. Applying both an `irot` and the EXIF Orientation gives 180°, which is upside down. PhotoPrism's developer documentation describes a sample HEIC with both `Orientation: 6` and `Rotation: 270` (S; the file itself was not inspected).
- **Rule:** effective orientation = container transforms if present, else the mapped EXIF Orientation. Apply it exactly once. If both exist and disagree, the container wins and the decoder emits `orientation.conflict` (PROPOSAL code; a diagnostic on stderr only; O8). The output never carries the input's Orientation value; if any EXIF survives, write Orientation = 1.
- Apple ImageIO and Chrome behaviour: not verified (section 12).

## 9. Metadata (EXIF and XMP)

**Policy default: `metadata = none` (docs/policy.md).** Nothing is written: no Exif, XMP, GPS, thumbnails or trailing data. Everything in this section applies only under `metadata = keep`, and the XMP rules only under `keep` with the opt-in (O9). `external` mode writes the same allow-listed fields as typed data in a sidecar (`--metadata-out`, illustrative in the policy), never into the image.

**Exif item (ISO/IEC 23008-12 Annex A, S):** `u32 exif_tiff_header_offset`, then the Exif bytes. libavif counts the offset from the byte after the u32 and requires it to point at the first TIFF header (`II*\0` or `MM\0*`), otherwise `AVIF_RESULT_INVALID_EXIF_PAYLOAD` (`read.c:2009-2019`, S). libheif's Exif reader assumes TIFF at byte 0 (`heifio/exif.cc:184-197`, S) while its decoder keeps the 4-byte prefix (`decoder_heif.cc:91-93`, S). The two disagree and the call sites were not read. We follow libavif's rule: the offset must land on a TIFF header inside the item.

**Bounds (proposed, not sourced; O10):** Exif ≤ 64 KiB and XMP ≤ 64 KiB (the JPEG APP1 convention, XMP Part 3 §1.1.3, S). Larger metadata is dropped with a diagnostic, not a reject. IFD depth ≤ 3; ≤ 256 entries per IFD; a visited-offset set; every offset and count in checked arithmetic. MakerNote is never followed.

**Allow-list, under `metadata = keep` only** (tag numbers from exiftool's EXIF table, which mirrors EXIF 2.32; the CIPA DC-008 PDF was not reachable, S):

| Tag | Name | Type | Text? | Policy |
|---|---|---|---|---|
| 0x0112 | Orientation | SHORT | n/a | consumed; the output writes 1 |
| 0x010E | ImageDescription | ASCII | UTF-8 candidate | keep |
| 0x010F / 0x0110 | Make / Model | ASCII | UTF-8 candidate | keep |
| 0x0132 | ModifyDate | ASCII, 20 B | n/a | keep, syntax-check |
| 0x9003 / 0x9004 | DateTimeOriginal / Digitized | ASCII, 20 B | n/a | keep, syntax-check |
| 0x9010–0x9012 | OffsetTime* | ASCII | n/a | keep, ±HH:MM |
| 0x013B / 0x8298 | Artist / Copyright | ASCII | UTF-8 candidate | opt-in |
| 0xA001 | ColorSpace | SHORT | n/a | drop (the closed colour set decides) |
| 0x0100/0x0101, 0xA002/0xA003 | dimensions | LONG/SHORT | n/a | drop (must match the output) |
| 0x0131 | Software | ASCII | n/a | drop by default |
| 0x9286 | UserComment | UNDEFINED, charset prefix | n/a | drop |
| 0x9C9B–0x9C9F | XP* | BYTE, UTF-16LE | n/a | drop |
| 0x927C, 0x8825 | MakerNote, GPS pointer | n/a | n/a | drop always in this note (differs from docs/guides/images.md under `keep`; see below) |

**GPS and exposure: where this note differs from the guide today (docs follow-up; docs/guides not edited here).** `docs/guides/images.md` (lines ~102 and ~116) says `keep` writes "the allow-listed fields (camera, lens, exposure, capture time, GPS)", and that whoever receives the file receives the location. This note drops the GPS pointer always, and its table has no exposure or lens tags (ExposureTime 0x829A, FNumber 0x829D, ISOSpeedRatings 0x8827, LensModel 0xA434, as commonly tabulated; not re-verified here). Recommendation: GPS needs its own opt-in under `keep`, and the exposure and lens tags are added to the allow-list, or the guide is changed. Either way the difference is a docs follow-up and an owner call.

EXIF ASCII is 7-bit by declaration, but real files hold UTF-8 or Latin-1. Rule: the value must be valid UTF-8, then NFC, then C0/C1 controls stripped, then capped at 1024 characters; otherwise drop the field. Never guess the encoding.

**XMP (`mime` item, `application/rdf+xml`):** libavif matches the content type exactly and reads it with no size cap (`read.c:2026-2034`, S). We cap at 64 KiB, reject any DOCTYPE or ENTITY, require a single `rdf:RDF` (XMP Part 1 §7.4, S), and scan streaming for allow-listed properties only (`dc:title`, `dc:description`, `dc:creator`, `dc:rights`, `xmp:CreateDate`), each value valid UTF-8 and ≤ 1024 characters. XMP is off by default (O9). Exif and XMP share one total-bytes cap (open; proposal: the sum of the two caps, 128 KiB). The output Exif is rebuilt from typed values and never copied from the input.

**`uri ` items:** libheif parses them (`Box_uri`); libavif does not (S). We never dereference or emit them; drop.

**Metadata CVE classes behind the bounds:** libheif CVE-2023-49462 and -49463 (EXIF segfaults, S); libexif CVE-2020-0093 and CVE-2017-7544 (per-entry OOB reads, S), CVE-2016-6328 (integer overflow in MakerNote, S), CVE-2020-13112 (MakerNote over-reads, S); exiv2 CVE-2021-29457, CVE-2021-34334 (infinite loop on crafted metadata), CVE-2023-44398 (OOB write in `brotliUncompress`, S). The rules above (no MakerNote, per-entry bounds, loop bounds, decompression bounds) answer each class.

## 10. CVE history of the chosen codecs and the shared bug classes

| ID | Component | Class | Score / status | Status in our pick | Link |
|---|---|---|---|---|---|
| CVE-2024-1580 (V) | dav1d | integer overflow with large frame size, memory corruption | 8.8 NVD primary; fixed in 1.4.0 | fixed (we use 1.5.5); corpus class | `https://nvd.nist.gov/vuln/detail/CVE-2024-1580` |
| CVE-2023-32570 (S) | dav1d | race condition | 5.9 | fixed; corpus not needed | NVD |
| CVE-2020-36407 (S) | libavif | grid out-of-bounds write | 8.8 | not in our path (own container); class | NVD |
| CVE-2025-48174 (S) | libavif | integer overflow in `makeRoom` | 9.1; fixed 1.3.0 | class for our colour and buffer maths | NVD |
| CVE-2025-48175 (S) | libavif | RGB→YUV multiplication | 6.5 | class for our colour converter | NVD |
| CVE-2021-30473, -30474, -30475 (S) | libaom | type confusion, UAF, 9.8 | not in our path (dav1d) | class only | NVD |
| CVE-2026-142495 (V) | libheif | unbounded `infe` items, quadratic CPU, GB heap | CWE-770; Deferred | item cap | `https://nvd.nist.gov/vuln/detail/CVE-2026-142495` |
| CVE-2026-142504 (S) | libheif | depth mismatch, OOB read | < 1.23.6 | depth-equality reject | NVD |
| CVE-2026-84383, CVE-2026-84447, CVE-2026-32740, CVE-2024-41311 (S) | libheif | derived-item graphs, grid, overlay | 9.8 to 7.5 | reference, grid and overlay caps | NVD |
| CVE-2025-29482 (S) | libde265 | SAO buffer overflow | 6.2 | class for any HEVC decoder | `https://nvd.nist.gov/vuln/detail/CVE-2025-29482` |
| RUSTSEC-2026-0458 (S) | heifer | zero-field extents | fixed in ≥ 0.3.27 | the extent rule | GHSA-3243-948x-x627 |

**Shared bug classes (the policy must answer each):** frame-size bombs and integer overflow (dav1d 2024-1580, libavif 2025-48174); grid and item-count bombs (libavif 2020-36407, libheif 2026-142495, 32740); reference cycles and derived-item amplification (libheif 2026-84383, 84447); overlay offsets (libheif 2024-41311); size lies (a container `ispe` that differs from the decoded size, libheif 2026-47709); depth mismatch (libheif 2026-142504). Tile-count overflow: none verified in the surveyed set.

**Fuzzing.** libheif is in OSS-Fuzz (S). The OSS-Fuzz and upstream-fuzzer status of dav1d, libavif and libaom was not checked here. None of the Rust crates surveyed ships a `fuzz/` directory in its tarball (S). Our fuzzing is ours regardless (section 12).

## 11. Developer experience implications
- **Fewest words.** For AVIF, one number sets the memory budget: `max_pixels`. AV1 cannot scale, so the fit is `input + 1 MiB + 2 B × pixels` (section 6, 8-bit, one measured case: a fit, not a bound). A caller who says `max_pixels = 16777216` should expect about 34 MiB of linear memory including the input, for that one 8-bit 4:2:0 case; 10-bit and other cases are unmeasured. The decoder refuses a frame header over the limit before a picture buffer (one measured case), and the error should name the key (design intent).
- **Defaults that make "any file in, something that fits out" true:**
  1. Read the container first, under the caps in section 7. A file with no codec-decodable item is `Rejected` with the key that caps it.
  2. Compare the declared size with `max_pixels` before any codec call; the host passes the same value to the guest as its internal `frame_size_limit`, never a value from the file.
  3. One thread; no logging; no clock; no environment (the guest has no imports at all).
  4. Animation and sequences (`msf1`, `moov`) are rejected unless opt-in. Alpha is kept only if the output carries alpha.
  5. PQ and HLG are rejected with `unsupported-colour` (PROPOSAL code), naming `hdr`. `hdr` (PROPOSAL key) accepts only `reject` until a tone map is specified; tone mapping is out of scope.
  6. Metadata is off by default (`metadata = none`). Under `keep`, only the allow-list tags in section 9 are written; XMP is off.
  7. Time bound: a fuel or deadline budget, because a hostile complete frame can run long before any memory limit is hit.
- **What a developer does not have to know.** That dav1d refuses 65536² on wasm32 by itself; that libheif is LGPL; that EXIF and `irot` can both rotate the picture; that a PQ file read as sRGB looks flat.
- **What to say about HEIC.** Until O1 is decided, HEIC/HEIF is rejected with the existing code `unknown-format`. `image/heic` (an `allow` token, PROPOSAL) would enable it, and is inert until a module exists. Do not offer a "try anyway" switch.

### What you see (iPhone HEIC, and three example rejections)

An iPhone photo is HEIC by default. The iOS setting that picks the format is named "High Efficiency" under Settings > Camera > Formats; that name is from memory and not verified here. With a default policy that allows images, a HEIC file gets:

```console
$ opencdr disarm IMG_0001.HEIC -o clean.webp --allow image
error[unknown-format]: input is HEIF (HEIC); this version decodes no HEIF
  change: send a JPEG or PNG copy, or convert with another tool first (see below)
$ echo $?
3
```

- **What:** the file is refused; no bytes are written to `clean.webp`.
- **Why:** `unknown-format` is the existing code for a file that is not a supported kind (docs/policy.md). `--allow image` passes the kind check; the format itself is not one the decoder has.
- **Escape hatch, honestly:** OpenCDR does not convert HEIC today. Convert on the device (share a JPEG or PNG copy, or choose the camera's "Most Compatible" format; unverified name) or with another tool, then disarm the copy. `image/heic` (PROPOSAL) would enable HEIC only after O1 and a module exist, and is inert until then.

Three example rejections, in the docs/policy.md format. Each exits `3`, the class for a key code or an unsupported file.

```console
$ opencdr disarm hero.avif -o clean.webp --allow image
error[unknown-format]: input is AVIF; this policy does not enable AVIF
  change: add --allow image/avif (PROPOSAL token; AVIF is opt-in pending O2)
```

```console
$ opencdr disarm hdr.avif -o clean.webp --allow image/avif
error[unsupported-colour]: input is HDR (CICP primaries 9, transfer 16 = PQ); this version converts only SDR colour (PROPOSAL code)
  change: none in this version; hdr accepts only reject until a tone map is specified
```

```console
$ opencdr disarm big.avif -o clean.webp --allow image/avif --max-pixels 4194304
error[pixels-exceeded]: image is 8192x8192 (67108864 px), the policy allows at most 4194304 px
  change: raise --max-pixels to 67108864 or more, or add --oversize fit (fit still decodes the full picture first; AV1 cannot scale, section 5)
```

Diagnostics go to stderr, never stdout. `orientation.conflict` (PROPOSAL, a diagnostic that does not reject) and the unspecified-colour note (O6) are written to stderr; stdout carries only image bytes, as docs/policy.md states for `external` mode.

## 12. Corpus, fuzz and test needs per chosen path
Corpus entries are inert: a structure plus a canary, never a working exploit. Opened only by `make cve` and the fuzz targets (AGENTS rule 9). Expected outcomes are `Rejected` or `Disarmed`, with budgets held and no input bytes in the error text.

**AVIF (dav1d path):**
- Corpus (`corpus/avif/...`, each with `cve.toml` and `gen.py`):
  - Frame-size bomb after CVE-2024-1580: a sequence header claiming 8192² with `max_pixels = 4096²` → `Rejected` with `pixels-exceeded`, refused at the frame header (one measured case in section 6; the complete-frame variant is open).
  - Built-in limit: claim 65536² → `Rejected` (`pixels-exceeded`, mapping proposed) before a picture buffer (measured, section 6; the wasm32 built-in limit is 8192²).
  - Lying `ispe` (container says 512², codec decodes 1024²) → `Rejected` (size mismatch).
  - Bit-depth mismatch (`av1C` says 8, sequence header says 10, `pixi` says 8) → `Rejected`.
  - Complete hostile frame (tile data that satisfies a claimed 4096² frame, decoded at a 1-picture budget) → budget held or `Rejected`; **this is the case the section-6 probe did not cover**.
  - High-ratio complete frame at exactly `max_pixels` (constant colour, tiny file): pass = fuel and memory held; the fuel unit and budget are open (section 5).
  - Multi-frame item; scalable item (`spatial_id > 0`); `show_existing_frame`; trailing OBU after the frame (polyglot: a second valid file appended as OBUs) → `Rejected` (`malformed-input`).
  - HDR PQ and HLG (CICP 9/16, 9/18) → rejected (`unsupported-colour`, PROPOSAL). Unspecified colour (2/2) → sRGB with a diagnostic on stderr. 10/12-bit mismatch (above). 12-bit input → rejected by default (O11).
  - Grain-heavy frame: film grain at maximum; pass = memory and time held with the second picture copy (unmeasured).
  - ICC bomb: oversized `colr prof` → size rejection before any byte is copied.
  - `matrix_coefficients` 0 (identity), 8 (YCgCo) or 2 (unspecified) → rejected; `nclx` and `av1C`/sequence CICP disagreement → rejected.
  - Canary in a thumbnail or aux item: the canary is absent from the output and from error text.
  - Grid bombs: many tiles (≥ 65 536 claimed), overlapping coverage, tile of a different format, and an `ispe` absent or inconsistent.
  - Animation or `msf1` input → `Rejected` in the still path.
  - Canary checks: no input bytes in error text; no panic on untrusted data (`unwrap`/`expect` banned on the decode path).
- Container corpus (AVIF and HEIC; one entry per section 7 rule 11–16): `iloc` extent overlap; extent sum over item size; `base_offset + extent_offset` u64 overflow; overlapping items (amplification); construction method 2 cycle and depth; `idat` out of range; `ipma` index 0 and out-of-range index; unknown essential property; per-item association cap; `iref` total count and `reference_count` cap; `pitm` missing, duplicated, non-image; `infe` bomb (type, name, content type; canary not echoed); `meta` inside `meta`, and two top-level `meta` boxes; derived graph sum-of-decodes. Expected outcome: `Rejected` (`malformed-input`), or `Disarmed` where the rule is a cap, with budgets held.
- Fuzz targets: the container reader (first, since it is ours); the item-stream parser (one frame, no trailing OBUs); the `iref` graph walker; the dav1d guest through the host (libFuzzer or cargo-fuzz harness calling the guest's `opencdr_run` with mutated sequence and frame headers); the colour converter as a pure function (fuzz the matrix and the rounding rule on all 8-bit inputs and sampled 10-bit inputs).
- Budgets: the memory formula (section 6) as a generated reference row; the measurement test checks it at 512², 2048² and 4096² against `linear MiB` within the stated tolerance; a 256 MiB cap run at 8192² (open; section 6 extrapolates it).
- Time: a fuel or deadline bound test at 4096² and at a hostile complete frame.
- Determinism: wasm output equal to a native build of the same C code at the pinned sizes (section 6 is one instance; add a corpus of 10 sizes and the 10-bit path when measured).

**HEIC (only after O1; for the rusty_h265 candidate, with libhevc as the fallback):**
- Conformance: a JCT-VC or equivalent public HEVC conformance set, run in the lab (not in the repo); pass/fail per profile (Main, Main 10). Not run here.
- Corpus: the container classes in section 7 (CVE-2026-142495 item bomb; CVE-2026-142504 depth mismatch; CVE-2026-84383 and CVE-2026-84447 derived-item graphs; CVE-2026-32740 grid tile; CVE-2024-41311 overlay offset; CVE-2026-47709 missing `ispe`); the HEVC classes (CVE-2025-29482 SAO overflow as the SAO and deblocking class for any HEVC decoder; RUSTSEC-2026-0456 and -0460 if heifer is ever used, S).
- Fuzz: the HEVC parameter sets (VPS/SPS/PPS), the slice header and the CTU parse; the container reader again.
- Streaming and allocation probe: as section 6, on rusty_h265 and libhevc, for `ispe`-sized pictures and the hostile SPS dimension claims; not run.

## 13. Owner decisions

One row per decision. Items marked PROPOSAL are for the architect.

| # | Question | Options | Consequence | Recommendation | Waits on |
|---|---|---|---|---|---|
| O1 | HEVC patent acceptance (blocks HEIC): do we ship an HEVC decoder, and on what basis? | (a) no HEVC decoder; (b) a separately enabled module after risk acceptance; (c) in the default build | (a) HEIC rejected with `unknown-format`; (b) HEIC possible only after review; (c) pool exposure on every shipper | (a) now; (b) only after review with VCL Advance (Access Advance) and Velos. Pools are device-focused, software coverage unclear, Velos enforcing (sections 3–4) | Licence review; owner |
| O2 | AV1 patent acceptance (AVIF): do we ship AVIF decoding, and on what basis? | (a) opt-in via the `image/avif` allow token (PROPOSAL); (b) on by default; (c) off | (a) risk borne by products that opt in; (b) exposure in default builds; (c) no AVIF | (a) opt-in; review the Sisvel AV1 pool and the reported suits before any change to the default. The AOM grant clears nothing for third parties (section 4) | Licence review; Sisvel full agreement text |
| O3 | Optional LGPL module (libde265 or libheif): evaluate and decide | (a) none; (b) a separately shipped `.wasm`, loaded by the host at run time, never linked into any guest | (b): workable technically. Costs the closed-source user the LGPL notices, a source (or written offer) for that one module, the right to replace the file with a rebuilt one, and, if the product is distributed to consumers, the LGPL-3 Installation Information duty (LGPL-3 §4; legal review). It clears no patent: O1 still applies. libheif's core is LGPL in every build, so a libheif module would replace our container reader, not the codec | Do not adopt by default. If pursued: only after O1, labelled as an owner option, never the default | O1; legal review |
| O4 | Auxiliary-image scope | (a) alpha kept or composited, rest dropped (recommended); (b) keep depth or gain map | (b) larger budgets; ISO 21496-1 interpretation risk (the base of a gain map may be SDR or HDR) | Alpha only (composite on white; the colour is a policy key). Drop depth, thumbnails, `tmap`, HDR metadata (`clli`, `mdcv`, `cclv`, `amve`, `reve`). Reject `msf1` and `moov` in the still path. Never read the Live Photo MOV. Drop MPF in HEIC as opaque metadata | ISO 21496-1 text (paywalled; S via Adobe's page) |
| O5 | PQ and HLG input | (a) reject with `unsupported-colour` (PROPOSAL); (b) tone map with `hdr = "tone_map"` | (b) is out of scope until specified; a silent perceptual change is the worse failure | Reject. `hdr` accepts only `reject` until a tone map is specified | BT.2390 and BT.2408 text (not fetched) |
| O6 | Unspecified colour (primaries 2, or no `colr`) | (a) assume sRGB with a diagnostic on stderr; (b) reject | (a) a silent assumption, flagged; (b) strict | (a) assume sRGB, diagnostic on stderr | none |
| O7 | ICC profiles | (a) accept the three canonical profiles, matched by hash; (b) reject all ICC | (a) more code; (b) some Display P3 photos rejected | (a) three canonical sRGB, Display P3 and Rec.2020 profiles by hash; never convert by ICC | none |
| O8 | Orientation conflict (EXIF vs container transforms) | (a) container wins with `orientation.conflict` (PROPOSAL, stderr); (b) reject | (a) one diagnostic; (b) benign files rejected | (a) container wins; output Orientation = 1 whenever EXIF survives | Device-captured test set (Apple ImageIO, Chrome); owner approval |
| O9 | XMP | (a) off by default, allow-list opt-in under `keep`; (b) on | (b) more parsed bytes and more attack surface | (a) off by default | none |
| O10 | Metadata caps | (a) 64 KiB each for Exif and XMP, dropped with a diagnostic; (b) reject over the cap | (b) stricter | (a), with a total-bytes cap across both (proposal 128 KiB, open). Values are proposals, not sourced | Measurement of real file sizes |
| O11 | 12-bit input | (a) accept when `av1C` and the sequence header agree; (b) reject | (a) an unmeasured path; (b) 12-bit files rejected | Reject by default until measured (12-bit is outside AVIF profiles and unmeasured here) | Measurement (open) |
| O12 | Film grain (`apply_grain`, PROPOSAL key) | (a) apply grain; (b) drop grain | (a) a second picture copy in memory (unmeasured); (b) output differs from what a viewer shows | (a) apply, pending a grain-heavy measurement | Measurement (open) |

Already decided, applied here: C and C++ codecs are allowed in the sandboxed WASM guests (owner decision on #3). dav1d and libhevc rely on it. No new decision needed.

## 14. Not measured, and unknown
- **AVIF:** 10- and 12-bit; 4:4:4 and 4:2:2; film grain; frame threading (`n_threads > 1`); multi-frame; real grid items; a complete hostile frame; fuel units and time bounds; `all_layers` and `strict_std_compliance` settings; the item-stream rejection rules; the trap-to-`malformed-input` mapping; dav1d's test vectors; a reference-decoder comparison of the output.
- **HEVC:** every candidate's wasm build and run; streaming; allocation; conformance; any sample. Only `cargo check` results are reported (S).
- **Container:** the Rust crates' allocation behaviour under hostile input (only the source cap check, S); the libheif plugin build options (only the `WITH_*` names read, S).
- **Colour:** Apple ImageIO and Chrome behaviour when `irot` and EXIF Orientation both exist (not found; needs a device-captured test set the owner approves); the H.273 PDF was read by a sub-researcher; the ISO/IEC 23008-12 Annex A and 21496-1 texts are paywalled; the BT.2390 and BT.2100 HDR constants were not fetched.
- **Metadata:** CIPA DC-008 (EXIF 2.32) PDF was not reachable (404 at the URL tried); the tag table is from exiftool. GPS and exposure handling differs from docs/guides/images.md (section 9; docs follow-up).
- **Licences:** the MPL-2.0 flag (avif-parse, zenavif-parse, mp4parse) is unchecked against upstream diffs; the libaom LICENSE body was read only in part (S); the libhevc Apache-2.0 claim rests on the GitHub licence field (S).
- **Advisories:** only the NVD and GHSA entries named here were checked; libaom's maintenance metadata was not retrieved (API call failed, S).

## Sources
- AOM Patent License 1.0: `https://aomedia.org/license/patent-license/` (V).
- Via LA / VCL Advance HEVC/VVC page, acquisition 2025-12-15 and rates: `https://www.via-la.com/licensing-2/hevc/` (V).
- Access Advance HEVC scope: `https://accessadvance.com/topic-what-do-we-license/` (S).
- Sisvel AV1 pool sublicence rates: `https://sisvel.com/...AV1_Sublicense_Agreement_running.pdf`, reached through the Sisvel AV1 programme page (rates from search-result excerpts, S; scope S).
- Apache-2.0 section 3: `https://www.apache.org/licenses/LICENSE-2.0.txt` (V).
- NVD records: `https://nvd.nist.gov/vuln/detail/CVE-2024-1580` (V); `https://nvd.nist.gov/vuln/detail/CVE-2026-142495` (V); `https://nvd.nist.gov/vuln/detail/CVE-2025-29482` (S).
- AV1-AVIF specification v1.2.0: `https://aomediacodec.github.io/av1-avif/` (S).
- ITU-T H.273 (07/2024): `https://www.itu.int/rec/T-REC-H.273` (S).
- dav1d 1.5.5 source (tag archive) and our build: `https://github.com/videolan/dav1d` (V for the lines cited as V; S otherwise).
- libheif 1.23.7: `https://github.com/strukturag/libheif` (S for most lines; V for the licence headers).
- libavif and libaom: `https://github.com/AOMediaCodec/libavif`, `https://aomedia.googlesource.com/aom` (S).
- XMP specifications: `https://github.com/adobe/xmp-docs` (S).
- exiftool EXIF tag names: `https://exiftool.org/TagNames/EXIF.html` (S).
- Apple HDR gain map (Adobe and Apple pages named by the sub-researchers): `https://developer.apple.com/documentation/appkit/applying-apple-hdr-effect-to-your-photos` (S).
- Policy keys, codes and exit status: `docs/policy.md` (this repository); metadata modes and GPS wording: `docs/guides/images.md` (this repository).

## Developer Experience Implications
See section 11. Summary: for AVIF the fewest words are one `max_pixels` number, which sets a measured-for-one-case memory fit (AV1 cannot scale, so memory follows pixels); the defaults are caps first, one thread, no imports, animation rejected, PQ and HLG rejected, metadata off unless `keep`, and a time bound.
