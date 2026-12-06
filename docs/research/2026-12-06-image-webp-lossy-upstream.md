# image-webp 0.2.5 lossy encoder: upstream status of the four defects, plus an odd-size defect
- Node: #207 (OD-2 context: #209) - Author: researcher - Date: 2026-12-06

## TL;DR
- **Confirmed on 0.2.5**, the newest published version (crates.io, published 2026-12-02). Upstream `main` `src/` is byte-identical to 0.2.5 (`diff -r`, empty), so the result holds on `main`.
- **Four defects** from the trust note, all reproduced: silent width truncation above 16383 (D1); quality above 100 panics (D2); length `assert_eq!` panics (D3); the 65535-wide overflow (D4). D4 is a panic only with overflow checks; in Cargo's default release profile it silently gives the same wrong width as D1.
- **A fifth defect, found by this probe (D5):** when the width or the height is odd, `convert_image_yuv` leaves the last column or row zero, so it decodes as green. The encode returns `Ok`. A 16×16 control is correct.
- **Upstream status:** no defect is fixed in any release or on `main`. None has an open issue. D2 has a fix proposed in **closed, unmerged** PR #187 (a fork; closed by its author after the upstream LLM-policy review). D5 is described in the same PR. D1, D3 and D4 are **not found by our searches**.
- **Recommendation: report-only.** Post three issues (drafts below): A = D1 + D4 (one root cause: the unchecked `u16` width), B = D2 + D3 (two caller-input panics; can be split), C = D5. Do not vendor or patch a copy. OpenCDR has no consumer of image-webp lossy once #209 lands, if #209 lands as decided (it is still open).
- **Test obligations, unchanged by any upstream outcome:** the trust note's corpus row `webp/width-above-16383-truncation/` (16385×1, WebP target, `Rejected`) stays required for webp-lossy. The C4 PSNR floor cannot see a zeroed row, so webp-lossy needs an odd-size edge-pixel test and a D5 corpus or story entry. The webp-lossy odd-edge probe is a FOLLOWUP, not run here.
- **OD-2 does not need an owner decision to close.** The fallback withdrawal is already a conductor decision in #209 (owner may override). **Owner decisions, the only ones this note needs:** (1) whether to post the three drafts; (2) how to meet upstream's LLM policy before posting: rewrite them in your own words (recommended), or declare the LLM use. Nothing else blocks.

## Developer Experience Implications
- **What the developer says:** "encode this image, lossy, at quality q". The encoder should either return bytes that decode to the same width, height and pixels, or a typed error. Today the lossy path returns `Ok` for two wrong outputs (D1, D5) and panics on two caller mistakes (D2, D3). Neither is what a library user can recover from.
- **Fewest words for OpenCDR:** nothing changes, because the lossy path is not offered (#209). If it returns, the policy's `max_dimensions` for WebP lossy stays 16383 (C3), and any lossy encoder needs an **odd-size rule and edge test** that C3 does not have today.
- **Safest default:** a dimension guard before the encoder, a quality guard, and an exact length guard (all three already in C3 for OpenCDR's paths). D5 has no guard in C3, which is a gap for any future lossy encoder (see Unverified / Open Questions).

## Method
- **Versions.** crates.io API (`GET /api/v1/crates/image-webp`): `max_version` 0.2.5, 10 versions, no newer. Upstream `main` HEAD `a822378849` ("Release 0.2.5 (#217)", pushed 2026-12-02); no commits after it. `git clone --depth 1` of `main`, then `diff -r` of `src/` against the 0.2.5 registry source: no output (identical).
- **Build.** The probe crate is committed at `docs/research/2026-12-06-image-webp-lossy-upstream-probes/` (`Cargo.toml`, `src/bin/*.rs`, `run.sh`, `results.txt`). Its `Cargo.toml` pins `image-webp = "=0.2.5"` and its two dependencies exactly (`byteorder-lite = "=0.1.0"`, `quick-error = "=2.0.1"`). **No `Cargo.lock` is committed**, as in the neighbouring probe directories; the exact pins keep the resolution fixed. The build runs in a copy under scratch, because a build in the repository tree would create `Cargo.lock` and `target/` beside the sources. The copy resolved to the same three crates. `rustc`/`cargo` 1.100.1. Two release builds, one at a time with `nice -n 19 cargo build --release -j2`: the **default** profile (overflow checks off, as downstream users get it) and `CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true` in a separate target directory (for the panic case). Load was about 55–65.
- **Probes.** One binary per defect; the sources are the committed files in `src/bin/` (`d1_width`, `d1r_rgba`, `d2_quality`, `d3_buffer_len`, `d5_odd_edge`). D4 is `d1_width` at 65520–65535 in the overflow-checked build, so it has no separate binary. `results.txt` is the output of `run.sh` on these sources; every number in Results is taken from it. Inputs are constant-colour buffers, so no payload comes from anywhere else. Oracles: (a) the VP8 frame's width field, read from the output bytes; (b) image-webp's own decoder (`WebPDecoder::dimensions`, `read_image`). The trust note's Pillow/libwebp results (16384 refused, 16385 decoded 1×1, 20000 decoded 3616×1, 1×65535 decoded 1×16383) agree with (a)/(b); those Pillow runs were not repeated here.
- **Upstream (read-only).** `gh` GET and `gh search issues --include-prs` on `image-rs/image-webp` with the terms `16383`, `width`, `dimensions`, `truncat`, `lossy`, `lossy_quality`, `quality`, `panic`, `overflow`, `buffer`, `assert_eq`, `65535`, `encode_frame_lossy`, `odd`; the full issue and PR title list (open and closed); `CHANGES.md`; the commit list; the release list (none); the bodies and comments of #187, #190, #191, #192, #223; the upstream CONTRIBUTING LLM policy (`image-rs/organization`, via webfetch). No comment, issue, PR or fork was created or written.
- **Path redaction.** Panic lines show the crate-relative path (`src/…`). The registry prefix appears as `~/.cargo/registry/src/*/` (as `run.sh` prints it).

## Results

### Defect table (image-webp 0.2.5; present on `main`, whose `src/` is identical)
| ID | Defect | Where | Observed | Upstream |
|---|---|---|---|---|
| D1 | Lossy RGB/RGBA: width or height above 16383 is written as `& 0x3FFF`; `encode` returns `Ok` | `src/lossy/encoder.rs:161–162`, `src/lossy/mod.rs:536–537`, `encode_frame_lossy` `:1284–1289` (no check) | Silent: `Ok`, header keeps 14 bits; 16384 undecodable | **not found by our searches** |
| D2 | `lossy_quality` above 100 panics | `src/lossy/encoder.rs:755` | panic, exit 101 | fix proposed only in closed, unmerged **#187** (fork); #190 (quality curve) also closed, unmerged |
| D3 | buffer length ≠ w·h·bpp panics (lossy and lossless) | `src/lossy/encoder.rs:631`, `src/lossless/encoder/mod.rs:167` | panic, exit 101 | **not found by our searches**; the `encode` doc comment documents the panic |
| D4 | `usize::from(self.macroblock_width * 16)` multiplies in `u16` | `src/lossy/encoder.rs:827` | overflow checks on: panic for width ≥ 65521; default release: silent (same wrong width as D1) | **not found by our searches** |
| D5 | Lossy RGB/RGBA: odd width or height leaves the last column or row zero (green) | `src/lossy/yuv.rs:390–440` (`chunks_exact` at `:410`, `:418–420`; zero buffers `:403–405`) | silent: `Ok`, wrong edge pixels | described in closed, unmerged **#187** (one bullet); **no open issue** |

### D1: width truncation
Lossy RGB8, W×1, quality 75, default release. Each line is one run.
```
W=16383 encode=Ok(()) vp8_width_field=16383
decoded=Ok((16383, 1))
W=16384 encode=Ok(()) vp8_width_field=0
decoded=Err(InconsistentImageSizes)
W=16385 encode=Ok(()) vp8_width_field=1
decoded=Ok((1, 1))
W=20000 encode=Ok(()) vp8_width_field=3616
decoded=Ok((3616, 1))
W=65535 encode=Ok(()) vp8_width_field=16383
decoded=Ok((16383, 1))
```
RGBA (VP8X + ALPH container): W=16384 `Ok`, bytes 702, width field 0, `dimensions=(16384, 1)` from the VP8X canvas, `read_image=Err(InconsistentImageSizes)`. W=16385 `Err(InvalidDimensions)` with 0 bytes. So the RGBA alpha check (`src/encoder.rs:71`, limit 16384) is one too permissive for the VP8 frame, which is limited to 16383.

Height-1 images are odd, so D5 also zeroes their only row; the pixel values in these width runs are not meaningful and only the header and dimensions are used.

### D2: quality above 100
```
quality 100: Ok(()) bytes=42
quality 101:
thread 'main' panicked at src/lossy/encoder.rs:755:13:
lossy quality must be between 0 and 100          (exit 101)
quality 255: same panic                          (exit 101)
```

### D3: buffer length
```
lossy 4x4 RGB8 (quality 75), 48 bytes:  Ok(122)  (control; the earlier 154-byte figure used the default quality 95)
lossy 4x4 RGB8, 47 bytes:      panicked at src/lossy/encoder.rs:631:9
                               assertion `left == right` failed: width/height doesn't match data length of 47 ...
                               left: 48  right: 47                                  (exit 101)
lossless 4x4 RGB8, 48 bytes:   Ok(78)            (control)
lossless 4x4 RGB8, 47 bytes:   panicked at src/lossless/encoder/mod.rs:167:5
                               assertion `left == right` failed  left: 48  right: 47 (exit 101)
```

### D4: 65535 overflow
Overflow checks **on** (`target-ovf`): W=65520 `Ok`, width field 16368, decoded 16368×1. W=65521 `panicked at src/lossy/encoder.rs:827:33: attempt to multiply with overflow` (exit 101). W=65535 same panic (exit 101). Boundary: macroblock width 4096 at W > 65520.

Default release: W=65521 `Ok`, bytes 2264, field 16369, decoded 16369×1; W=65535 `Ok`, field 16383, decoded 16383×1. So in the default profile D4 is D1 again, and it is silent.

### D5: odd width or height (new)
Solid red (255,0,0), lossy q75, decoded corners (`[r,g,b]`):
```
16x16 (control)  (0,0)=[252,4,5]  (w-1,0)=[252,4,5]  (0,h-1)=[252,4,5]  (w-1,h-1)=[252,4,5]
17x17            (0,0)=[252,4,5]  (w-1,0)=[0,79,0]   (0,h-1)=[0,79,0]   (w-1,h-1)=[0,120,0]
33x17            (0,0)=[252,4,5]  (w-1,0)=[0,77,0]   (0,h-1)=[0,79,0]   (w-1,h-1)=[0,119,0]
16x17 (odd h)    (0,0)=[252,4,5]  (w-1,0)=[252,4,5]  (0,h-1)=[0,79,0]   (w-1,h-1)=[0,79,0]
17x16 (odd w)    (0,0)=[252,4,5]  (w-1,0)=[0,79,0]   (0,h-1)=[252,4,5]  (w-1,h-1)=[0,79,0]
1x2   (odd w)    all pixels [0,134,0]
```
Mechanism: a zero Y/U/V decodes as green. `convert_image_yuv` builds its row pairs and 2×2 blocks with `chunks_exact`, which drops the unpaired last row (`yuv.rs:410`) and last column (`:418–420`); those samples stay zero (`:403–405`). Each encode returned `Ok(())`. The 16×16 control is correct.

### Upstream status, per defect
- **D1:** searches for `16383`, `width`, `dimensions`, `truncat`, `lossy`: no issue or PR describes it. #187's "first-partition size ≥ 2¹⁹" change concerns a different assertion. **Not found by our searches.**
- **D2:** PR **#187** (closed 2026-08-20, `merged_at` null, fork `taucad/image-webp`) changes `lossy_quality > 100` from a panic to a new `EncodingError::InvalidQuality`. A maintainer asked for a human-written PR description under the upstream LLM policy and closed three sibling PRs for size; the author then closed #187 "for the time being" to resubmit smaller, human-written PRs. **#190** (quality curve, same fork) is closed and unmerged. Neither change is in 0.2.5 or `main`.
- **D3:** no issue or PR. The `encode` doc comment already says "# Panics … if the image data is not of the indicated dimensions" (`src/encoder.rs`), so upstream may treat it as intended; the request is for an error variant.
- **D4:** searches `65535`, `overflow` and `assert_eq` return no encoder report. `65535` matches #184 (a closed decoder review) and #148 (a loop-filter fix); `overflow` matches decoder items (#10, #14, #44, #45, #47, #118, #208). **Not found by our searches.**
- **D5:** #187 (closed, unmerged) lists "lossy YUV conversion dropped the trailing odd row and column" and describes a solid red 17×17 decoding with green edges, the same symptom. No open issue. **Described only in a closed PR.**

### Adjacent open lossy-encoder items (not reproduced here)
- **#191** (open issue, 2026-09-20): "silent bitstream corruption" at one quality value (kodim02, q85); not root-caused. Its reporter notes that image-webp's decoder and libwebp agree on the wrong pixels.
- **#192** (open PR) and **#223** (open PR, "de-slopped" copy of #192): bool-encoder carry propagation drops bytes instead of zeroing them. #187 says the same unit was wrong by inspection; no end-to-end corruption was shown.
- **#193** (open PR): "Add fuzzer for image encoding". Abort-only fuzzing would miss D5 (no abort, wrong pixels). The trust note makes the same point.
- None of these is one of D1–D5, and none is fixed on `main` (checked by the `diff` above).

## Drafts (upstream issue text, NOT posted)
**LLM policy (must be handled before posting).** The upstream CONTRIBUTING "LLM Policy" (`image-rs/organization`, fetched 2026-12-06) says: *PR descriptions as well as comments on issues/PRs must be human written*; LLM output must be quoted and explained; substantially LLM-generated pull requests must be declared. It names PRs and comments, not new issues, and the closed PR #187 was closed under the same review. **The drafts below were written with an AI assistant.** The owner should rewrite them in their own words (keep the repro and the lines) or declare the LLM use before posting.

Each draft names only `image-webp` and uses no OpenCDR, company, local-path or personal name. Repros are the committed probe files (default release profile); `results.txt` is their output.

### Draft A: width above 16383 is silently truncated in the lossy VP8 header (D1, D4)
- **Title:** `Lossy encoder writes a wrong VP8 width for widths above 16383 and returns Ok`
- **Version:** image-webp 0.2.5 (also `main` at a822378849).
- **Repro** (committed as `src/bin/d1_width.rs` in the probe crate, run `d1_width 16385`):
```rust
use image_webp::{ColorType, EncoderParams, WebPDecoder, WebPEncoder};
use std::io::Cursor;

fn main() {
    let w: u32 = std::env::args().nth(1).map_or(16385, |s| s.parse().unwrap());
    let data = vec![128u8; w as usize * 3]; // W x 1, RGB8
    let mut p = EncoderParams::default();
    p.use_lossy = true;
    p.lossy_quality = 75;
    let mut out = Vec::new();
    let mut enc = WebPEncoder::new(Cursor::new(&mut out));
    enc.set_params(p);
    let r = enc.encode(&data, w, 1, ColorType::Rgb8); // Ok(()) for every W
    let field = u16::from_le_bytes([out[26], out[27]]) & 0x3fff; // VP8 width field
    println!("W={w} encode={r:?} vp8_width_field={field}");
    let d = WebPDecoder::new(Cursor::new(out.as_slice())).map(|d| d.dimensions());
    println!("decoded={d:?}");
}
```
- **Expected:** `Err(EncodingError::InvalidDimensions)` for width or height above 16383: the same error variant the lossless path returns at `src/lossless/encoder/mod.rs:172` (that path's limit is 16384, the VP8 limit is 16383).
- **Actual:** `Ok(())`. The VP8 frame stores `width & 0x3fff` (`src/lossy/encoder.rs:161–162`). 16385 decodes as 1×1, 20000 as 3616×1, and 16384 is undecodable (`InconsistentImageSizes`). RGBA 16384 also encodes and then fails to decode; the alpha check at `src/encoder.rs:71` allows 16384.
- **Also:** from width 65521, `usize::from(self.macroblock_width * 16)` (`src/lossy/encoder.rs:827`) overflows `u16`: a panic with overflow checks, silent with them off.
- **Suggested fix:** in `encode_frame_lossy` (`src/lossy/encoder.rs:1284`), return `InvalidDimensions` when `width > 16383 || height > 16383` before the `u16` conversion. With that bound, `macroblock_width * 16` cannot overflow, so the `:827` multiply is safe. Use the same bound for RGBA.

### Draft B: lossy quality above 100 and a wrong buffer length panic instead of returning an error (D2, D3)
- **Title:** `Lossy quality above 100 and buffer-length mismatches panic instead of returning EncodingError`
- **Version:** image-webp 0.2.5.
- **Repro** (committed in the probe crate: `src/bin/d2_quality.rs`, run `d2_quality 101`; `src/bin/d3_buffer_len.rs`, run `d3_buffer_len lossy 47` and `d3_buffer_len lossless 47`):
```rust
use image_webp::{ColorType, EncoderParams, WebPEncoder};
use std::io::Cursor;

fn main() {
    let q: u8 = std::env::args().nth(1).map_or(101, |s| s.parse().unwrap());
    let data = vec![128u8; 16 * 16 * 3]; // 16 x 16 RGB8
    let mut p = EncoderParams::default();
    p.use_lossy = true;
    p.lossy_quality = q; // documented 0..=100; 101..=255 panics at encoder.rs:755
    let mut out = Vec::new();
    let mut enc = WebPEncoder::new(Cursor::new(&mut out));
    enc.set_params(p);
    let r = enc.encode(&data, 16, 16, ColorType::Rgb8);
    println!("q={q} result={:?} bytes={}", r, out.len());
}
```
- **Expected:** `Err(...)` for quality outside 0–100 and for a buffer whose length is not w·h·bpp. The encoder already returns `Err` for dimensions, and `EncoderParams::lossy_quality` documents 0–100 (`src/lossless/encoder/mod.rs:124–127`).
- **Actual:** `panic!("lossy quality must be between 0 and 100")` at `src/lossy/encoder.rs:755`; `assert_eq!` on length at `src/lossy/encoder.rs:631` and `src/lossless/encoder/mod.rs:167` (`left: 48, right: 47` for a 4×4 RGB8 image given 47 bytes).
- **Suggested fix:** add variants to the `#[non_exhaustive]` `EncodingError` (for example `InvalidQuality` and `InvalidBufferLength`), return them at the three sites, and change the `encode` documentation. This is additive. Closed PR #187 has a version of the quality change that you may want to start from.

### Draft C: odd width or height leaves the last row or column of lossy RGB/RGBA output zero (D5)
- **Title:** `Lossy RGB/RGBA: the last row or column decodes as green when the width or height is odd`
- **Version:** image-webp 0.2.5.
- **Repro** (committed in the probe crate: `src/bin/d5_odd_edge.rs`, run `d5_odd_edge 17 17` and `d5_odd_edge 16 17`):
```rust
use image_webp::{ColorType, EncoderParams, WebPDecoder, WebPEncoder};
use std::io::Cursor;

fn main() {
    let mut a = std::env::args().skip(1).map(|s| s.parse::<usize>().unwrap());
    let (w, h) = (a.next().unwrap_or(17), a.next().unwrap_or(17));
    let data: Vec<u8> = (0..w * h).flat_map(|_| [255u8, 0, 0]).collect(); // solid red
    let mut p = EncoderParams::default();
    p.use_lossy = true;
    p.lossy_quality = 75;
    let mut out = Vec::new();
    let mut enc = WebPEncoder::new(Cursor::new(&mut out));
    enc.set_params(p);
    enc.encode(&data, w as u32, h as u32, ColorType::Rgb8).unwrap(); // Ok
    let mut dec = WebPDecoder::new(Cursor::new(out.as_slice())).unwrap();
    let mut buf = vec![0u8; dec.output_buffer_size().unwrap()];
    dec.read_image(&mut buf).unwrap();
    let px = |x: usize, y: usize| buf[(y * w + x) * 3..][..3].to_vec();
    println!("{w}x{h} (0,0)={:?} (w-1,0)={:?} (0,h-1)={:?} (w-1,h-1)={:?}", px(0, 0), px(w - 1, 0), px(0, h - 1), px(w - 1, h - 1));
}
```
- **Expected:** the last row and column encoded from their own samples (for example by repeating the last row and column before the 2×2 loop), or an error. A solid-colour image decodes to that colour, within lossy error, everywhere.
- **Actual:** `Ok(())`, and the last column or row decodes as green `[0,79,0]`/`[0,120,0]` instead of red. A 16×16 image is correct. Only one axis being odd is enough.
- **Cause:** `convert_image_yuv` (`src/lossy/yuv.rs:390–440`) uses `chunks_exact` for row pairs (`:410`) and column pairs (`:418–420`), so the unpaired row and column are dropped and their Y/U/V samples stay zero (`:403–405`).
- **Suggested test:** a round trip at odd and even sizes in each axis, checking the edge pixels, not only the PSNR.

## Recommendation
1. **Report-only. Do not patch-and-vendor.** Vendoring a patched image-webp costs: a fork to pin and maintain (C1, C7), the checksum and tree allowlists (C1, C16), a new CVE-corpus and fuzz obligation for a forked encoder (C5, C6), and an AGENTS encoder-rule review, all for a lossy path that #209 withdraws (#209 is still open; this holds if it lands as decided). Its only benefit would come if the owner later revived image-webp lossy, which the trust note already recommends against. The lossless path, which OpenCDR uses, is not affected by D1, D2, D4 or D5; D3 is already covered by the exact-length host guard (C3).
2. **Post three issues (A, B, C), not one.** A and C are silent wrong output and should not be buried under a panic report; B is the panic class, with one proposed fix in #187. A shares one root cause (the unchecked `u16` width), so D1 and D4 go in one issue. B groups two caller-input panics (quality and length) that can be split into two issues if the maintainer prefers. Posting is outward-facing and needs the owner's go-ahead.
3. **Do not open a PR** until a human has rewritten the fix (upstream policy). #187's history shows the maintainer requires human-written PR descriptions.
4. **Status after posting:** check the three issues before OD-2 is closed in #209. Nothing in OpenCDR depends on the answer.
5. **OpenCDR-side obligations, whatever upstream does:** the trust note's corpus row `webp/width-above-16383-truncation/` (16385×1, WebP target, `Rejected`) stays required for webp-lossy. Because the C4 PSNR floor cannot see a zeroed row, webp-lossy also needs an odd-size edge-pixel test (a round trip at odd and even sizes in each axis) and a D5 corpus or story entry. The webp-lossy odd-edge probe is a FOLLOWUP, not run here.

### OD-2 (owner decision?)
- OD-2 is **not an open tracker issue**. The decision it names (withdraw the image-webp lossy fallback) is already a conductor decision in **#209** ("owner can override"), which is still open pending the ADR amendment.
- **No owner decision is needed to close OD-2.** These findings strengthen the withdrawal: there is a silent-output defect (D5) that no host guard in C3 covers.
- **Owner decisions (non-blocking; for `kind:human`, `human:decision`):**
  1. Whether to post the three image-webp upstream issues (A, B, C). Posting is outward-facing, so it needs the owner's go-ahead.
  2. How to meet upstream's LLM policy before posting:
     - (a) post as drafted, declaring the LLM use;
     - (b) rewrite in your own words, then post (**recommended**);
     - (c) do not post.

  No OpenCDR task depends on the answer, so it should not block #207 or #209.

## Corrections to the trust note (`2026-12-06-encoder-trust-gate.md`)
- **§image-webp c, D4:** "Without overflow checks it wraps; a no-overflow-check build was not run." Now run: the default release profile does not panic; it writes the D1 result (`vp8_width_field` 16383, `Ok`).
- **§image-webp b, RGBA:** "The alpha path refuses above 16384 at `src/encoder.rs:71`." The check is accepted at exactly 16384, and that output is undecodable (read_image: `InconsistentImageSizes`). C3's rule (≤ 16383 for RGBA too) is right; the alpha check itself is one too permissive.
- **C3 (host preconditions):** no odd-dimension rule, and D5 is not covered by any host guard. Any lossy encoder needs one (see Unverified / Open Questions).
- **§webp-lossy and C4:** the note says the decode check covers "dimensions and pixels" (for 16383×1). A height-1 image is odd, and a PSNR floor cannot see one zeroed row. The webp-lossy gate needs an odd-edge pixel check. Not run here (see Unverified / Open Questions).

## Unverified / Open Questions
- **webp-lossy 0.2.0 odd-edge check: run in #219** ([webp-lossy-odd-size](2026-12-06-webp-lossy-odd-size.md)): correct at 17×17, 16×17, 1×2 and the rest of 70 files, RGB and RGBA, two decoders. The edge-pixel test is committed.
- **D5 for RGBA (`image-webp`): not run;** the same `convert_image_yuv<BPP>` path serves RGBA by reading the code. (`webp-lossy` RGBA was run in #219.)
- **D1 pixels at even sizes: not measured.** D1 is shown from the header and the dimensions, which do not depend on pixels.
- **libwebp as a second decoder for D5 on `image-webp` lossy: not run.** Only image-webp's decoder was used here; the trust note's Pillow runs cover dimensions only. (libwebp was the second decoder for `webp-lossy` in #219.)
- **#187's proposed fixes: not built or tested.** We did not check out the fork; we only read its description and the closed state.
- **#191, #192/#223: not reproduced.** Listed as adjacent.
- **#184: only its visible body was read.** Its findings attachments (linked, not fetched) may list encoder items; the visible body lists decoder items only.
- **Upstream LLM policy scope:** the text names PRs and comments; whether a new issue counts is a judgment for the owner.
- **Not checked:** other targets (wasm32), MSRV, and the no-overflow-check build for D4 beyond the default release profile.

## Commands
`<scratch>` is the only scratch placeholder. The probe crate is committed; build it from a fresh copy so that no `Cargo.lock` or `target/` is written into the repository. One cargo writer at a time.
```
# from the repository root
cp -r docs/research/2026-12-06-image-webp-lossy-upstream-probes <scratch>/probes-build        # fresh copy
cd <scratch>/probes-build && CARGO_TARGET_DIR=<scratch>/target nice -n 19 cargo build --release -j2
cd <scratch>/probes-build && env CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true CARGO_TARGET_DIR=<scratch>/target-ovf nice -n 19 cargo build --release -j2
# from the repository root: runs every case and writes the committed results file
bash docs/research/2026-12-06-image-webp-lossy-upstream-probes/run.sh <scratch>/target/release <scratch>/target-ovf/release > docs/research/2026-12-06-image-webp-lossy-upstream-probes/results.txt
# upstream source check
git clone --depth 1 https://github.com/image-rs/image-webp <scratch>/upstream-main
diff -r <scratch>/upstream-main/src ~/.cargo/registry/src/*/image-webp-0.2.5/src   # empty
```
Building the committed directory in place also works with `CARGO_TARGET_DIR` set, but it leaves a `Cargo.lock` beside the sources; delete it afterwards.

Read-only upstream queries: `curl https://crates.io/api/v1/crates/image-webp`; `gh api repos/image-rs/image-webp/{issues,pulls/187,pulls/190,issues/187/comments,commits,releases,contents}`; `gh search issues --repo image-rs/image-webp --include-prs --limit 100 -- <term>` for the terms above. The OpenCDR tracker was read with `gh issue view 207|209` and `gh issue list --search OD-2`.

## Sources
- crates.io API, `image-webp` (versions, owner, `max_version`): https://crates.io/api/v1/crates/image-webp
- Upstream repository and PRs/issues, read-only: https://github.com/image-rs/image-webp (#187, #190, #191, #192, #193, #223, #184; `CHANGES.md`; commit `a822378849`, "Release 0.2.5 (#217)")
- Upstream contributing policy (LLM policy): https://github.com/image-rs/organization/blob/main/CONTRIBUTING.md
- image-webp 0.2.5 source, read from the crate: `src/lossy/encoder.rs` (`:161–162`, `:631`, `:755`, `:827`, `:1284–1289`), `src/lossy/mod.rs` (`:536–537`), `src/lossy/yuv.rs` (`:390–440`), `src/lossless/encoder/mod.rs` (`:124–127`, `:167`, `:172–173`), `src/encoder.rs` (`:71`, the `encode` panics doc)
- Trust note: `docs/research/2026-12-06-encoder-trust-gate.md` (§image-webp, C3, C4, OD-2)
- OpenCDR tracker (read-only): #207 (this task), #209 (ADR amendment; fallback withdrawal decided by conductor)
