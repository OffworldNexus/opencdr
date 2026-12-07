# Colour conversion for the decoder VM (issue #121)

> HDR deferred past 0.1.x (#258).

- Node: #121; owner scope #137; tone-mapping default and wide-gamut conversion validated as TESTING_PLAN 2b COL-1, COL-5 and COL-6 on #139 (decision in its comments); ADR amendment #189; policy keys follow-up under #137 (#26 is closed)
- Author: researcher - Date: 2026-12-06 (fix pass 1)
- Supersedes: [heif-avif](heif-avif.md) key `hdr` and its PQ/HLG reject; ADR-0002 decision 3's default `tone_mapping = none` (section 8, F1).
- Builds on: [c-codecs-wasm](2026-12-05-c-codecs-wasm.md) (zero-import wasm32 method, pins, libm caveat). The PNG guest is #25; ADR-0002 decisions 3, 6, 8 and ADR-0003 (colour row) are the cited rules.
- Tags: (V) = checked from a primary source or a result run here. (S) = from a secondary read or the standard as remembered; not re-opened here.

Units and terms: MiB = 2^20 B, KiB = 2^10 B, KB = 10^3 B. nits = cd/m^2. Code points are ITU-T H.273 values. PQ = SMPTE ST 2084 (transfer 16). HLG = ARIB STD-B67 / BT.2100 (transfer 18). EOTF / OETF / OOTF as usual; EETF = BT.2408 Annex 5 tone curve. SDR white = 100 nits. HDR reference white = 203 nits. Q30 / Q16 = fixed point with 30 / 16 fractional bits. Y = luminance in nits.

## TL;DR
- **Engine:** our integer colour module in the decoder VM, with tables generated offline and pinned. lcms2 2.20 (MIT, C) and moxcms 0.9.2 (BSD-3-Clause OR Apache-2.0) are test oracles only. Both built to wasm32 with zero imports in this run; the lcms2 build needed 13 no-op stubs (recipe not shipped). The guest does not exist yet.
- **Inputs:** a closed accept table of (primaries, transfer, matrix, full-range) tuples (section 1). Anything else is `unsupported-colour`. The source colour is never a policy input.
- **Wide-gamut input is converted to the chosen target by default** (COL-1, #139). The tone-mapping default is `bt2408` (COL-5). Every result reports source and target colour space, the tone mapping applied (or none), and the gamut-mapping rule used (COL-6; section 3.6).
- **ICC:** no ICC parser exists in M1. PNG chunk parsing remains (#25). An embedded profile is accepted only if it is byte-identical to the canonical sRGB profile (60,960 B, section 4.1). Other ICC is refused `unsupported-colour`. There are 18 lcms2 NVD IDs, not all in the ICC path (section 4.3).
- **Accuracy (measured here, vs a double-precision float reference, 8-bit output codes):** PQ 12-bit grey, PQ 16-bit grey (all 65,536 codes), HLG grey and random RGB, and linear sRGB to Display P3 all stay within **1 code**. Between 2.5% and 8.4% of values are off by one. Table generation is double precision here, so this is not yet a bound for the shipped tables (section 5.3).
- **HDR output** is PNG 16-bit with `cICP` only (section 7).

## Recommendation

| Area | Pick | Alternative compared | Reason | Status |
|---|---|---|---|---|
| Engine | Own integer colour module, tables generated offline | lcms2 2.20 (C); moxcms 0.9.2 (Rust) | Both build zero-import on wasm32 here, but neither is needed for matrix/TRC and curve work, and each adds a dependency to review. C is allowed (owner #3); the choice is about scope (section 6) | Recommended; owner question 10 |
| M1 targets | sRGB and Display P3 enabled (ADR-0002 decision 3) | Enable Rec.2020 SDR now | Rec.2020 and the HDR rows need 16-bit PNG (section 7) | Recommended |
| Input profile | `cICP` / sRGB / no info; canonical sRGB ICC byte match; else `unsupported-colour` | Bounded ICC parser | No ICC parser in M1 (section 4) | Recommended; owner question 1 |
| HDR to SDR | `tone_mapping = "bt2408"`, one pipeline for PQ and HLG | `reinhard`, `clip`, `none` (refuse) | Standard roll-off; measured within 1 code of float (section 3) | Owner validated COL-5 (#139); ADR-0002 amendment #189 |
| Peaks | `source_peak_nits` = 1000 and `sdr_white_nits` = 100 only | Per-peak tables | Tables are measured only at these values (section 3.5) | Recommended; owner question 4 |
| Out of gamut | Luminance-preserving desaturation, clip last | Clip per channel | Keeps luminance and the ratio of channels (section 3.4) | Recommended; owner question 7 |
| HDR output | PNG 16-bit `cICP` | TIFF 16-bit with an ICC TRC | No CICP code point in TIFF 6.0 (V) | Recommended; owner question 11 |

## 1. Target set and input acceptance

**Output rows (closed, extensible enum; default sRGB).** ADR-0002 decision 3, codes 1 to 8, stable. A row is enabled or reserved by ADR. H.273 values from the 07/2024 text (V for codes quoted in PNG 3rd ed. or confirmed in the H.273 text read here; (S) otherwise):

| ADR code | Row | Primaries | Transfer | Matrix | Min. depth | M1 |
|---|---|---|---|---|---|---|
| 1 | sRGB | 1 | 13 (IEC 61966-2-1) | 0 | 8 | enabled |
| 2 | Display P3 | 12 (SMPTE EG 432-1) | 13 | 0 | 8 | enabled |
| 3 | Adobe RGB (1998) | **no H.273 code** (S) | none | - | 8 | reserved; cannot be written as `cICP` |
| 4 | Rec.2020 (SDR) | 9 | 14 (10-bit) or 15 (12-bit) | 0 | 16 | reserved |
| 5 | Rec.2100 PQ | 9 | 16 | 0 | 16 | reserved |
| 6 | Rec.2100 HLG | 9 | 18 | 0 | 16 | reserved |
| 7 | linear sRGB | 1 | 8 (linear) | 0 | 16 | reserved |
| 8 | linear Rec.2020 | 9 | 8 | 0 | 16 | reserved |

**Input accept table.** A PNG `cICP` (or the implied tuple of the other carriers, section 4.2) is accepted only when it matches one of these tuples. Every other tuple is `unsupported-colour`. All tuples have matrix 0 (RGB) and full-range flag 1.

| Tuple (primaries, transfer, matrix, full range) | Source row | Conversion |
|---|---|---|
| (1, 13, 0, 1) | sRGB (1) | none beyond the target's |
| (12, 13, 0, 1) | Display P3 (2) | matrix to target |
| (9, 14, 0, 1) and (9, 15, 0, 1) | Rec.2020 SDR (4) | matrix to target |
| (9, 16, 0, 1) | Rec.2100 PQ (5) | EOTF, tone mapping, matrix |
| (9, 18, 0, 1) | Rec.2100 HLG (6) | inverse OETF, OOTF, tone mapping, matrix |
| (2, 2, 0, 1), or no colour information | sRGB, **assumed** | none; result reports `source_color_space = "assumed-srgb"` |

**Code 2 (unspecified), stated once:** H.273 says code 2 means "determined by the application". The only accepted tuple containing 2 is (2, 2, 0, 1) and files with no colour information, which the decoder treats as sRGB and reports as assumed. A 2 in only one field is `unsupported-colour`.

**Refused as `unsupported-colour`:** any other tuple, including: transfer 0, 3 and 19 to 255 (reserved, S); transfer 1, 6, 14 and 15 with primaries 1 (BT.709 OETF; not in M1); primaries 11 (DCI-P3, not Display P3, V); primaries 0, 3, 22 and 23 to 255 (no row or reserved, S); matrix other than 0 (YCbCr and similar, S); matrix 2 (unspecified); narrow range (full-range flag 0). PNG 3rd ed. defines a narrow-range `cICP` for non-RGB use and recommends a sign-symmetric rule for narrow RGB (V, section 11.3.2.6); M1 does not implement that rule, so a narrow RGB file is refused. The PNG example `01 01 00 00` (BT.709, narrow) is refused for this reason.

**Matrix names (H.273 Table 4, S, read from the 07/2024 text):** 0 identity (GBR); 1 BT.709; 2 unspecified; 5 BT.470BG / BT.601-625; 6 BT.601-525; 8 YCgCo; 9 BT.2020 NCL; 10 BT.2020 CL; 12 and 13 chromaticity-derived NCL and CL; 14 ICtCp; 15 IPT-C2; 16 YCgCo-Re; 17 YCgCo-Ro.

## 2. Linear light: when, order, precision

**When.** Linear light is needed for any operation that mixes channels or changes primaries (the 3x3 matrix, the HLG OOTF, the tone map). Matrices take linear light, not encoded values. SDR to SDR with the same primaries and transfer needs none.

**Order (HDR path; a decoder courtesy, not a wall property).**
1. Decode at target size where the codec scales (c-codecs note); otherwise decode full.
2. **Per input pixel:** EOTF (PQ table) or inverse OETF and OOTF (HLG table); Y; the EETF (`bt2408`); RGB scaled by the luminance ratio. This is the step that needs `W_in` memory and `P_in` fuel (section 5.4).
3. Resample the tone-mapped linear values in light (16-bit Q16, not codes), so the mean is taken in light.
4. Per output pixel: matrix to target primaries; gamut map (section 3.4); target OETF (sRGB encode, table); composite on `background` after encoding (ADR-0002 decision 3).

SDR to SDR (sRGB to Display P3): decode, linearise per pixel (table), matrix, gamut map, encode, resample in encoded values as the M1 resampler does. This is a stated approximation; its error is not measured (section 8.4).

**Precision.** 16-bit linear (Q16 per channel, from a 256-entry sRGB table) with a Q14 matrix and a 4096-entry encode table gives at most 1 code against the float reference (section 5.3). 8-bit linear steps visibly in the sRGB shadows (analysis: the shadow segment has slope 12.92; not measured). For HDR, display light is Q16 nits.

**Error budget.** At most 1 output code against the double-precision reference on the tested grids. A path above 1 code is a `kind:bug` (AGENTS.md, corpus rule 3, applies to the tables too), not a tolerance change.

## 3. HDR: formulas, the default, its ranges and reports

### 3.1 Formulas and references (V unless marked)
- **PQ EOTF** (BT.2100-3 Table 4): `Y = (max(E'^(1/m2) - c1, 0) / (c2 - c3 E'^(1/m2)))^(1/m1)`, nits = 10000 Y. m1 = 2610/16384, m2 = 2523/32, c1 = 3424/4096, c2 = 2413/128, c3 = 2392/128. PQ code of 0 nits is 7.3e-7, not 0; the black level stays in the formulas.
- **HLG inverse OETF** (BT.2100-3 Table 5): `E = E'^2/3` for E' <= 1/2, `E = (exp((E' - c)/a) + b)/12` otherwise; a = 0.17883277, b = 1 - 4a, c = 0.5 - a ln(4a) = 0.55991073.
- **HLG OOTF** (BT.2100-3 Table 5): per component `F_D = alpha Ys^(gamma-1) E`, `Ys = 0.2627 R + 0.6780 G + 0.0593 B`, alpha = 1000 nits, gamma = 1.2. Only the 1000-nit case is in M1 (section 3.5), so the gamma extension for other peaks is not implemented; the BT.2100 note that gives it is read by us as `gamma = 1.2 + 0.42 log10(LW/1000)` (S, the printed text is garbled).
- **Matrices from primaries (checked here):** RGB to XYZ from H.273 primaries and D65, composed, gives P3 to sRGB and BT.2020 to sRGB matching the quoted matrices to 4.8e-7. Quoted values: P3 to sRGB `[1.224940 -0.224940 0; -0.042057 1.042057 0; -0.019638 -0.078636 1.098274]`; BT.2020 to sRGB `[1.660491 -0.587641 -0.072850; -0.124550 1.132900 -0.008349; -0.018151 -0.100579 1.118730]`.
- **sRGB OETF** (IEC 61966-2-1): `12.92 v` for v <= 0.0031308, else `1.055 v^(1/2.4) - 0.055`. Constants from W3C CSS Color 4 section 19, which is non-normative (S); the IEC text was not reached.
- **Reference levels** (BT.2408-8, V): HDR reference white 203 nits = 58% PQ (code 0.580689) = 75% HLG on a 1000-nit display (section 2.1, Table 1); SDR white 100 nits (section 5.1.2); grading peak 1000 nits (section 2.2, 6.2).
- **EETF.** The Hermite-spline EETF is printed in BT.2408-8 Annex 5 (V). BT.2390-10 as read here does not print it (section 5.4 refers to BT.814 and BT.2408); BT.2390-11 was not reached (F3).

### 3.2 Candidate operators (SDR-relative output, 1.0 = 100 nits; source 1000 nits; measured by the float reference)

| Input nits | `clip` | `linear` (scale 1000 to 100) | `reinhard` (extended, L_white = 1000) | `bt2408` |
|---|---|---|---|---|
| 50 | 0.500 | 0.050 | 0.335 | 0.461 |
| 100 | 1.000 | 0.100 | 0.505 | 0.695 |
| 203 | 1.000 | 0.203 | 0.684 | 0.882 |
| 400 | 1.000 | 0.400 | 0.832 | 0.976 |
| 1000 | 1.000 | 1.000 | 1.000 | 1.000 |

- `clip` keeps values up to 100 nits and flattens everything above.
- `linear` is exposure, not tone mapping (a 100-nit input becomes 10 nits). Not offered.
- `reinhard`: `L_out = L (1 + L / L_w^2) / (1 + L)`, L in SDR-relative units, L_w = 10. Rational; integer division is exact. Offered.
- `bt2408`: linear below a knee, a Hermite cubic above it, meeting the target peak exactly. Default.

### 3.3 The default: one pipeline for PQ and HLG
1. Input to display nits: PQ by the PQ EOTF table; HLG by the inverse OETF table, then the OOTF with 1000 nits (gain `1000 Ys^0.2` tabled on Ys).
2. Y = `0.2627 R + 0.6780 G + 0.0593 B` in nits.
3. EETF on Y (BT.2408 Annex 5; source LW = 1000, LB = 0, target Lmax = `sdr_white_nits` = 100, Lmin = 0): `E1 = (E'(Y) - E'(LB)) / (E'(LW) - E'(LB))`, clipped to [0, 1]; `maxLum = (E'(Lmax) - E'(LB)) / (E'(LW) - E'(LB))`; knee `KS = 1.5 maxLum - 0.5`; for E1 >= KS, `T = (E1 - KS) / (1 - KS)` and `P = (2T^3 - 3T^2 + 1) KS + (T^3 - 2T^2 + T)(1 - KS) + (-2T^3 + 3T^2) maxLum`; `E4 = E2 (E'(LW) - E'(LB)) + E'(LB)`; nits_out = PQ EOTF(E4). With Lmin = 0 the black-lift term of Annex 5 is zero and is not implemented.
4. Ratio: `k = Y_out / Y`, applied to R, G, B (when Y > 0). Then gamut mapping (3.4).
5. Encode: nits / 100 to sRGB OETF; composite on `background`.

Measured with the float reference (section 5.3): 100 nits gives 69.5 nits out (SDR-relative 0.695); 203 gives 88.2; 400 gives 97.6; 1000 gives 100. The knee is at PQ code 0.3862, which is 27.9 nits on this source (computed). Mid-tones are darker than `clip` (100 nits stays 100) and far brighter than a straight 1000-to-100 scale (100 nits becomes 10).

**Zero and range guards (fixed-point path):**
- `1 - KS` is zero only when `maxLum = 1`, that is `sdr_white_nits = source_peak_nits`. The policy rejects equal or inverted values (section 3.5), and the guest checks `maxLum < 1` before the division.
- The knee and every division use checked integer arithmetic. A failed check in the guest returns decoder status `6` (`internal-error`, ADR-0002 status table) before any IR; no trap text is echoed.
- Division by `Y` in step 4 runs only when `Y > 0`; otherwise `k = 0`.

### 3.4 Luminance or per channel; out of gamut
- **Per channel** (the EETF on each of R, G, B) was measured: for 20,000 random HLG triples, **17,447** differ by more than 2 codes from the luminance-ratio result (maximum 123 codes). Dark channels shift because the spline is the identity below the knee. **Rejected as default.**
- **Luminance ratio** (step 4) keeps each channel's ratio to luminance before gamut mapping, so the roll-off is the same for all channels. **Recommended.** Hue is not preserved in general: the gamut step (below) can change it; the claim is about the ratio.
- **Gamut mapping** (default `desaturate`): for a pixel with luminance Y (SDR-relative, clamped to [0, 1]) and extremes `c_min`, `c_max`, scale chroma toward Y by `s`: `s = min(s_low, s_high)` where `s_low = Y / (Y - c_min)` is computed only when `c_min < 0` (then `Y - c_min > 0`), and `s_high = (1 - Y) / (c_max - Y)` only when `c_max > 1` (then `c_max - Y > 0` because `Y <= 1`). No division runs when the side is in range, so no divisor can be zero. Results are clamped to [0, 1]. Other option: `clip` (per channel, last). Reported as `gamut_mapped` (3.6). Not measured on 8-bit codes (section 8.4).
- **Rendering intent:** every accepted tuple is matrix/TRC, so relative colorimetric is the only operation; the decoder records `relative-colorimetric`.

### 3.5 Keys, spellings and ranges
Spellings follow docs/policy.md ("One key, one name everywhere": CLI flag, `policy.toml` key, Python keyword, Node camelCase, Rust builder method ending in `.build()`).

| Key | CLI | policy.toml / Python | Node | Rust | Values (M1) | Out of range |
|---|---|---|---|---|---|---|
| `tone_mapping` | `--tone-mapping` | `tone_mapping` | `toneMapping` | `.tone_mapping()` | `bt2408` (default), `reinhard`, `clip`, `none` | usage error, exit 2, naming the list |
| `source_peak_nits` (renamed from `peak_nits`) | `--source-peak-nits` | `source_peak_nits` | `sourcePeakNits` | `.source_peak_nits()` | `1000` only | usage error, exit 2: "accepted value: 1000 (later ADR)" |
| `sdr_white_nits` | `--sdr-white-nits` | `sdr_white_nits` | `sdrWhiteNits` | `.sdr_white_nits()` | `100` only | usage error, exit 2: "accepted value: 100 (later ADR)" |
| `color_space` | `--color-space` | `color_space` | `colorSpace` | `.color_space()` | `srgb`, `display-p3` (M1 enabled); the reserved names | reserved names: usage error until enabled (section 7) |

Usage errors on the policy side: `source_peak_nits` or `sdr_white_nits` with `tone_mapping = "none"` (no conversion runs). The ranges and their values are enforced in `opencdr-policy` before the ABI; the guest does not re-validate the policy. The tables cover only the measured values; widening `source_peak_nits` or `sdr_white_nits` needs per-peak tables and a new measurement (owner question 4). A later per-peak design must also replace the HLG-gamma-for-other-peaks note (3.1), which is not implemented.

**16-bit PQ input.** The input code is converted to Q30 directly, so no input table is needed and no index loses precision. Only the output EOTF is tabled, indexed by the top 12 bits of the Q30 PQ value (bin centre). Measured on all 65,536 codes: 61,686 exact, 3,850 off by 1, maximum 1 code (`pq16.py`, section 5.3).

**Refusal, `tone_mapping = "none"` on HDR to SDR** (exit 3, `Rejected`; section 7.2 gives the other shapes):
```text
error[output-not-available]: HDR input (transfer 16, PQ) to an SDR target needs tone mapping; tone_mapping = "none" refuses it
  key: tone_mapping    allowed: [bt2408, reinhard, clip]
  change: set tone_mapping to bt2408, reinhard or clip (default bt2408), or choose a PQ/HLG target once enabled
```

### 3.6 Reports (typed result fields; the library prints nothing)
Every result (decoder report, ADR-0002 status block; owner: "decoder reports" in images-ir.md) carries:
- `source_color_space` (the accepted tuple's row, or `assumed-srgb`), `target_color_space`;
- `tone_mapping_applied`: `"bt2408"`, `"reinhard"`, `"clip"` or `"none"` (`"none"` also for SDR sources, where no mapping is needed);
- `gamut_mapped`: `"desaturate"`, `"clip"` or `"none"`.

The CLI prints them on stderr as `note[tone-mapped]: HDR (PQ) to SDR with bt2408, peak 1000 nits, white 100 nits` and `note[gamut-mapped]: desaturate`, and never on stdout. Library hosts (Python, Node, Rust) receive the typed fields only. This is the mechanism for COL-6 (source and target, tone mapping applied or not, the out-of-range rule used); it is not silent.

Decoder courtesy, not wall property: the samples are opaque to the verifier (ADR-0002 decision 3), so the choice of tone mapping and gamut mapping is enforced by an honest decoder and reported. The verifier checks layout, colour space and sides, not the colour arithmetic.

## 4. ICC and carriers: decision, reads, risk

> Superseded for ICC acceptance by ADR-0002 decision 3 as amended by #189 and #228: an off-list profile is `unsupported-color`, the allow-list is the pinned list of [2026-12-06-icc-allow-list.md](2026-12-06-icc-allow-list.md) (a length in the list, hashed once), and 60,960 B is the read cap, not the only length.

### 4.1 Decision for M1
- **No ICC parser in M1.** PNG chunk parsing remains (#25). Other carriers are read as bounded fields only.
- **Canonical sRGB profile:** `sRGB_v4_ICC_preference.icc`, **60,960 B**, sha256 `83174717332326ddc198d9df188a4daec27b8979ba152cebbfc470c793d0bb11` (V: file in `tests/inputs/wild/icc/`, byte-identical to Pillow's copy; color.org ICC no-change grant, V in test-inputs). It is the only canonical profile in M1. `sRGB_IEC61966-2-1_black_scaled.icc` (3,048 B) is a different file and is not canonical.
- **Byte match:** an embedded profile is canonical only if its length is 60,960 B and its bytes equal the file; the read stops at 60,961 B (section 4.2). Canonical maps to row 1 (sRGB).
- **Other ICC** is `unsupported-colour`. The result names the profile class ("embedded ICC profile, not the canonical sRGB profile") and the later options (owner question 1). There is no key for it: the input's colour profile is never a policy input.
- **Output profiles** are generated from the table and never copied from input (ADR-0002 decision 3). WebP, TIFF and JPEG need an ICC profile for Display P3. A generated profile zeroes the header creation date and the profile ID field, so the bytes are reproducible (ICC.1 header fields, S). Needs owner approval (question 3).

### 4.2 Carrier reads: capped before buffering (all refusals are streamed early exits)
A declared or inflated length is checked before any byte is buffered. Anything over 60,961 B, or any length other than 60,960 B where a whole profile is expected, is refused as `malformed-input` (unless the rule below names a different code). No input bytes appear in text.

| Carrier | Rule | Refusal |
|---|---|---|
| PNG `iCCP` | compression method byte must be 0; inflate with an output cap of 60,961 B; stop at the cap; compare to canonical | bad method; any inflated length other than 60,960 B; inflate past the cap |
| PNG `cICP` | length exactly 4; at most one; before `PLTE` and `IDAT` (PNG 3rd ed.) | length != 4; duplicate; after `IDAT` |
| PNG priority (Table 1: `cICP` 1, `iCCP` 2, `sRGB` 3, `cHRM`/`gAMA` 4) | the highest-priority chunk decides; lower ones are read for the conflict report only | conflicting tuples are reported in `source_color_space` (no silent choice) |
| PNG `mDCV`, `cLLI` | integers read for diagnostics only; not used for conversion; if ever used, clamped to the policy range; `0` and `0xFFFFFFFF` are "unknown" (PNG 3rd ed. convention for cLLI zero, S) | never an error by themselves |
| JPEG APP2 `ICC_PROFILE` | every chunk: sequence number in 1..count, count identical in all chunks, total bytes <= 60,961; a missing or duplicate sequence number refused | count or sequence lies; total over the cap |
| WebP `ICCP` | chunk size must be exactly 60,960; streamed compare | size != 60,960 |
| TIFF tag 34675 | count must be 60,960 with type UNDEFINED (7) before the bytes are read | count != 60,960 or type != 7 |
| GIF `ICCRGBG1012` | sub-block lengths summed while streaming; stop at 60,961 B | total != 60,960 |
| BMP `bV5CSType` | `LCS_sRGB` and `LCS_WINDOWS_COLOR_SPACE`: row 1; `PROFILE_LINKED` (a file name) is never read | `PROFILE_LINKED`; `PROFILE_EMBEDDED` (canonical check as above); `LCS_CALIBRATED_RGB` (endpoints and gamma) |

Carrier semantics (V unless marked): PNG `cICP` byte 0 primaries, byte 1 transfer, byte 2 matrix, byte 3 full-range flag (PNG 3rd ed. 11.3.2.6); PNG `iCCP` zlib, method 0 only (11.3.2.3); WebP `ICCP` "MUST appear before the image data" (RIFF container page); JPEG APP2 multi-chunk with `ICC_PROFILE` identifier (ICC.1:2010 Annex B, S for the 2022 replacement); TIFF 34675 (`tiff.h`); GIF `ICCRGBG1012` (ImageMagick reads it, de-facto); BMP V5 enums (Microsoft Learn).

### 4.3 CVE history (NVD keyword searches, 2026-12-05 and 2026-12-06; V unless marked)
- **lcms2: 18 NVD IDs, not all in the ICC path.** CVE-2007-2741 (9.3, CWE-119, before 1.15): a stack overflow from a crafted ICC profile in a JPEG (the tag-count class is CVE-2005-2304). CVE-2008-5316 (10.0, CWE-119, before 1.16); CVE-2008-5317 (10.0, CWE-189, before 1.17); CVE-2009-0581 (4.3, CWE-401); CVE-2009-0723 (9.3, CWE-190); **CVE-2009-0733 (9.3, CWE-787): a stack overflow in `ReadSetOfCurves` from a large channel count**; CVE-2009-0793 (4.3, CWE-20, no fixed version in NVD); CVE-2013-4160 (5.0); CVE-2013-4276 (4.3, tools); CVE-2013-7455 (9.8, double free on a malformed ICC profile, before 2.6); CVE-2016-10165 (7.1, `Type_MLU_Read` out-of-bounds read, a text tag); CVE-2018-11555 and CVE-2018-11556 (7.8, `tificc`, 2.9); CVE-2018-16435 (5.5, `AllocateDataSet`, a CGATS/IT8 parser, not an ICC tag); CVE-2025-29069 (7.3) and CVE-2025-29070 (7.5, `smooth2` CLUT, CWE-122, lcms2 2.16, Deferred and disputed in NVD); CVE-2026-41254 (4.0, `.cube` CubeSize); CVE-2026-42798 (4.0, `ParseCube`, fixed 2.19).
- **Not lcms:** CVE-2023-39502 (PDF-XChange, per NVD).
- **qcms (Firefox engine), 4 IDs:** CVE-2012-1960, CVE-2015-0811, CVE-2015-4504 (`lut_inverse_interp16`, crafted ICC4 attributes), CVE-2018-12366 (CWE-125, invalid grid size). qcms's CICP path panics on the reserved transfer value (`iccread.rs:1262`, V in source).
- **ICC parsing elsewhere:** CVE-2005-0126, CVE-2005-1219 (Windows CMM, 7.5), CVE-2005-2304, CVE-2007-2788, CVE-2008-3608, CVE-2009-0583, -0584, -0792, CVE-2012-1616, CVE-2014-8137, CVE-2016-1577, CVE-2016-2116, CVE-2021-30917, -30926, -30942, CVE-2022-26730, CVE-2025-55304 (Exiv2, quadratic ICC parse), CVE-2025-5992 (Qt).
- **iccDEV** (C++ ICC reference): 105 IDs, published 2026-01-06 to 2026-08-21, highest CVE-2026-21675 (9.8, use after free in `CIccXform::Create`). Fixed versions from NVD text (regex extraction, spot-checked).
- Keyword searches miss entries. skcms, moxcms and tintbox returned 0 NVD hits.

### 4.4 Corpus rows for #141 (inert; expected outcomes)
Carrier rows: `iccp-inflate-bomb` (inflates past 60,961 B: `Rejected`, no bytes read past the cap); `jpeg-app2-multichunk-lies` (sequence and count lies: `Rejected`); `webp-iccp-size-lie` (size != 60,960: `Rejected`); `tiff-34675-size-lie` (count lie: `Rejected`); `gif-iccrgbg1012-size-lie` (`Rejected`); `png-iccp-bad-compression-method` (`Rejected`); `png-cicp-length-not-4`, `png-cicp-duplicate`, `png-cicp-after-idat` (`Rejected`); `png-priority-conflict` (sRGB + iCCP + cICP: cICP decides, conflict reported, `Disarmed`); `png-mdcv-cll-zero-and-max` (0 and 0xFFFFFFFF: diagnostics only, `Disarmed`); `icc-desc-canary` (canary in the `desc` tag of an otherwise canonical-size profile: absent from output and errors); `bmp-profile-linked` (reuse `corpus/image/_lib/bmp_more.py`, `LINK = 0x4C494E4B` (PROFILE_LINKED): never read, `Rejected`).

Range and colour rows (section 5.5): `tone-none-refused`, `source-peak-not-1000`, `sdr-white-not-100`, `sdr-white-equals-peak` (usage error, no `1 - KS` division reached), `ymin-zero-no-divide` and `gamut-desaturate-corners` (all-zero, all-one, achromatic at the boundary), `pq16-all-codes`.

## 5. Determinism, error budget, resource terms

### 5.1 Determinism: the design, and what must be verified
- Core-spec float ops (add, sub, mul, div, sqrt, min, max, floor, ceil, trunc, nearest, abs, neg, copysign) follow IEEE 754 (S, core spec, not re-opened). NaN payloads are not fixed by the spec, so no NaN may reach an output. Core wasm has no fused multiply-add (S).
- `pow`, `exp`, `log`, `log10` are not wasm instructions; they come from the guest's libm. The c-codec note measured glibc against wasi-libc: `pow` differs by 1 ULP on 0.04-0.06% of grid points; `log10` by 2 ULP on 28.8% (V, c-codec note).
- **Design:** the run-time colour code is integer only (add, multiply, shift, compare, truncating divide on non-negative operands). Tables are generated offline. Rounding is round-half-up: `(x + 2^(s-1)) >> s` with an arithmetic shift. The design is intended to give identical output on native, wasmtime and V8. **This is to be verified by the section 5.5 hash test; the shipped guest does not exist yet.**

### 5.2 Tables, widths and budget
- **Tables** (generated, pinned, `const`): PQ code to nits (4096 entries, u32 Q16); nits to PQ code for HLG, 65536 entries over [0, 1000] nits (u32 Q30) (1000 is the HLG display-light bound: E <= 1, Ys^0.2 <= 1, analysis); HLG inverse OETF (4096, u32 Q30); HLG gain `1000 Ys^0.2` (4096, u32 Q16 nits); sRGB encode (4096, u8); sRGB decode (256, u16 linear); the canonical sRGB ICC profile (60,960 B, constant, for byte match).
- **Total:** 256 KiB (nits-to-PQ) + 48 KiB (three 4096-entry u32 tables) + 4 KiB (encode) + 0.5 KiB (decode) + 59.5 KiB (canonical profile) = **about 368 KiB** of constant data. A u16 PQ-code variant of the 65536-entry table would halve its size; not measured.
- **Widths:** Q30 spline terms `h00 KS`, `h10 (1-KS)`, `h01 maxLum` are each at most 2^31 x 2^30; their sum is at most 5 x 2^60 < 2^63 (analysis from the basis bounds), so i64 suffices, with checked arithmetic and a unit test at the bounds.
- **Table generation:** an offline generator in `tools/` (`uv run --no-project`, stdlib `decimal` at 50 digits, no libm). It must fail if any entry lies within 1e-12 of a rounding boundary. The scratch study used double precision; the shipped tables are not yet built this way (section 8.4).

### 5.3 Measured error against the float reference (scratch scripts run here; no timing)
Float reference: double precision with the section 3 formulas. Fixed path: section 5.2 tables (built in double here) and integer steps. Output: 8-bit sRGB codes.

| Test | Inputs | Exact | Off by 1 | Max code diff | Mean |
|---|---|---|---|---|---|
| PQ 12-bit grey, `bt2408` | 4096 codes | 3865 | 231 | 1 | 0.056 |
| PQ 16-bit grey, `bt2408` | all 65536 codes | 61686 | 3850 | 1 | 0.059 |
| HLG grey 12-bit | 4096 codes x 3 channels | 11253 | 1035 | 1 | 0.084 |
| HLG random RGB 12-bit | 20000 triples (60000 values) | 55116 | 4884 | 1 | 0.081 |
| sRGB to Display P3, Q16 linear, Q14 matrix, 12-bit encode | 50000 random triples (150000 values) | 146185 | 3815 | 1 | 0.025 |
| same, grey ramp | 256 codes | 768 | 0 | 0 | 0 |

An earlier HLG run with a 4096-entry nits-to-PQ table over [0, 10000] nits (2.4 nits per bin) gave **43 codes** of error near black, which is why the table is now 65536 entries over [0, 1000] nits. Only `bt2408` is measured on the fixed path; `reinhard` and `clip` are not.

### 5.4 Resource-model terms (for ADR-0003's colour row; generated-page terms)
- **Memory:** constant tables about 368 KiB (section 5.2). HDR input band: `k_in x W_in`, Q16 RGB per input column (12 B) for the EOTF, the tone map and the luminance ratio. Output band: `k_out x W_out`, u16 linear RGB (6 B) for SDR, Q16 (12 B) for HDR after the resample. Replaces the ADR-0003 row `c_cms + k_cms x W_in` for HDR input; SDR to SDR keeps the output-band term.
- **Fuel:** HDR input per input pixel: `f_eotf x P_in + f_tm x P_in` (decode of the EOTF and the tone map run on input pixels). Output per output pixel: `f_cv x P_out` (matrix, gamut map, encode, composite). Terms unmeasured.
- **Alpha:** straight alpha is not converted and adds no term.
- **Status:** `k_in`, `k_out`, `f_eotf`, `f_tm`, `f_cv` are generated-page terms (skill `resource-budgets`). **The colour row cannot ship without the measurement test that holds it true** (documented = enforced = measured). F4 is a gate, not an optional check.

### 5.5 Test rows (for #141 and the colour stories)
- Determinism (section 5.1): the generated tables and a fixed 256x256 gradient give equal hashes on native Rust, wasmtime and V8. The lcms2 and moxcms runs in section 6 show the same kind of equality for their own engines; they do not test this design.
- Accuracy: PQ 12- and 16-bit grids, HLG grids and random triples within 1 code (section 5.3); generator boundary check.
- Policy and ranges: `tone-none-refused` (section 3.5 shape); `source-peak-not-1000` and `sdr-white-not-100` (usage errors, exit 2); `sdr-white-equals-peak` (usage error; the `1 - KS` division is never reached); `ymin-zero-no-divide` (Y = 0 and black with out-of-range neighbours: no division runs); `gamut-desaturate-corners` (all-zero, all-one, achromatic at the boundary).
- Reports: `tone_mapping_applied`, `gamut_mapped`, `source_color_space` and `target_color_space` present and correct on every result.
- Hostile carriers: section 4.4.

## 6. Engines: build results and why an own module

**Build environment (V):** wasi-sdk 34.0 from the project's verifier cache (`clang 23.1.0-wasi-sdk`, the toolchain pinned in the c-codec note). Rust 1.100.1 with `wasm32-unknown-unknown` and `wasm32-wasip1`. Node v26.14.0 (V8) for the runs. Hash: FNV-1a 32 over 8-bit output of a 256x256 gradient, sRGB to Display P3.

| Engine (pin) | Licence (V) | Build | Size raw / gzip -9 (B) | Imports | Hash: wasm vs native | Role |
|---|---|---|---|---|---|---|
| lcms2 2.20 (C; tag `lcms2.20`, 2026-10-31) | MIT (`LICENSE`; GitHub `spdx_id` MIT) | wasm32-wasip1, reactor; `cmsio0` and `cmsio1` compiled; 13 `__imported_wasi_snapshot_preview1_*` symbols defined as no-op stubs returning `ENOSYS`; `time()` returns 0 | 621,782 / 210,234 | 0 after stubs (13 before) | `68d570e9` both (native uses glibc libm); linear memory 786,432 B | oracle only |
| moxcms 0.9.2 (Rust, default features off) | BSD-3-Clause OR Apache-2.0 (crate metadata) | wasm32-unknown-unknown, release | 185,805 / 84,540 | 0 | `43fde24b` wasm and native scalar | oracle only |
| pxfm 0.1.30 (moxcms dependency) | BSD-3-Clause OR Apache-2.0 | via moxcms | | | | 224 `unsafe` tokens, no `forbid` (V, count) |
| qcms 0.3.0 | MIT (S) | not built | | | | rejected: last release 2024-01-09; reserved-transfer panic |
| skcms (C++) | BSD-3-Clause (V) | not built | | | | ICC reference (bounds) |
| tintbox 0.5.0 | MIT (S) | not built | | | | watch: `forbid(unsafe_code)` (V), 8,470 downloads |
| Own integer module | Apache-2.0 (repo) | not built yet | about 368 KiB tables + code | 0 by design | not yet | recommended |

**Why an own module, not a C engine.** C is allowed in the decoder VM (owner decision #3; AGENTS.md, Core Principles 8). The choice is one of scope: M1 needs only matrices, four curve families and one tone curve, which fit in a few hundred lines of integer code that can be audited against this note. Shipping lcms2 would bring its ICC parser (section 4.3) for profiles M1 refuses, and moxcms would bring `pxfm` with 224 `unsafe` tokens and no `forbid`. Both stay as test oracles. The runs show zero imports and native equality for one gradient; they are not conformance tests. lcms2's stubs (the 13 WASI symbols, `time()`) are not shipped and would need review if the engine were chosen.

## 7. Output carriage and error shapes

### 7.1 Target x format (TIFF column is gated, not M1)

| Target (`color_space`) | PNG 8-bit | PNG 16-bit | WebP (8-bit) | TIFF (gated, not M1) | JPEG (later) |
|---|---|---|---|---|---|
| sRGB (1) | yes (`sRGB` chunk; `cICP` `01 0D 00 01` optional) | yes | yes (no `ICCP`; sRGB assumed, V) | yes | yes |
| Display P3 (2) | yes (`cICP` `0C 0D 00 01`, V) | yes | needs a generated `ICCP` (question 3) | needs a generated tag 34675 | needs generated APP2 |
| Adobe RGB (3) | no (no H.273 code) | no | no | ICC only | ICC only |
| Rec.2020 SDR (4) | no (below min depth 16) | yes (`09 0E 00 01` or `09 0F 00 01`) | no | no | no |
| Rec.2100 PQ (5) | no | yes (`09 10 00 01`, V) | no | no code point (TIFF 6.0, V) | no |
| Rec.2100 HLG (6) | no | yes (`09 12 00 01`, V) | no | no code point | no |
| linear sRGB (7) | no | yes (`01 08 00 01`) | no | no | no |
| linear Rec.2020 (8) | no | yes (`09 08 00 01`) | no | no | no |

The `cICP` values are the code-point bytes from PNG 3rd ed. 11.3.2.6 (V) with full-range flag 1.

### 7.2 Errors (exact shapes)
- `color_space = "rec2100-pq"` with `output_format = "webp"` (after the ADR enables the row; before that the reserved-row rule below applies):
  ```text
  error[output-not-available]: HDR output (color_space = "rec2100-pq") needs 16-bit PNG; output_format = "webp" cannot carry it
    key: output_format  allowed: [png]
    change: set output_format = "png" and bit_depth = 16
  ```
- PQ target with `bit_depth = 8`: `error[output-not-available]` with `key: bit_depth  allowed: [16]`.
- Reserved rows (`adobe-rgb`, `rec2100-pq`, `rec2100-hlg`, and the other reserved names): **usage errors, exit 2**, until the ADR enables them; afterwards `output-not-available` as above.
- Empty `allowed` (no enabled target can carry the request): `change: use color_space = "srgb" or "display-p3"`.
- `tone_mapping = "none"` on HDR to SDR: section 3.5 (exit 3).

## 8. Licences, recommendation, owner questions, follow-ups

### 8.1 Licences

| Component | Licence | Checked | Shipped? |
|---|---|---|---|
| Own integer colour module and generated tables | Apache-2.0 (repo) | n/a | yes |
| Canonical sRGB ICC profile (60,960 B) | ICC no-change grant (color.org; file not altered, copyright tag kept) | V (test-inputs note) | yes, as a byte constant |
| ITU-R BT.2100-3, BT.2408-8, BT.2390-10, BT.2446-1; ITU-T H.273 | ITU copyright on the texts; formulas and constants are used, not the text | licence for implementation **not read** | formulas implemented; text not shipped |
| SMPTE ST 2084, ARIB STD-B67, IEC 61966-2-1 | standards; IEC text not reached | (S) | formulas implemented |
| PQ, HLG, BT.2408 spline and luminance-ratio tone mapping | legal review pending, tracked in #203 | **not checked** (question 9) | - |
| lcms2 2.20 | MIT (V) | V | oracle only |
| moxcms 0.9.2; pxfm 0.1.30 | BSD-3-Clause OR Apache-2.0 (V) | V | oracle only; not shipped |
| qcms 0.3.0 | MIT (S) | S | no |
| skcms | BSD-3-Clause (V) | V | reference only |
| tintbox 0.5.0 | MIT (S) | S | no |
| libplacebo | LGPL (S) | S | never (LGPL excluded from shipped WASM) |
| libultrahdr, zimg, OpenColorIO, ACES | not checked | **not checked** | not considered |

### 8.2 Recommendation
1. **Engine:** own integer module; lcms2 and moxcms as oracles only.
2. **Targets:** sRGB and Display P3 (ADR-0002); PNG 16-bit for HDR and wide-gamut targets once enabled.
3. **Input:** accept table (section 1); canonical sRGB byte match only (section 4.1); carriers capped before buffering (section 4.2).
4. **Default:** wide-gamut input converted to the target (COL-1); `tone_mapping = "bt2408"` (COL-5); luminance-ratio step; `desaturate` gamut mapping; every result reports source and target, tone mapping and gamut rule (COL-6).
5. **Ranges:** `source_peak_nits` = 1000 and `sdr_white_nits` = 100 in M1; enforced in `opencdr-policy`.
6. **Resources:** section 5.4 terms; the measurement test is a gate.

### 8.3 Owner questions
1. **ICC inputs.** (a) Canonical sRGB match only; other ICC refused `unsupported-colour`, naming the profile class and the later options (**Recommendation: (a)**). (b) A bounded matrix/TRC parser later, which would accept Display P3 and Adobe RGB photos and adds the attack surface of section 4.3. (c) A key to accept or assume ICC: conflicts with "the input's colour profile is never a policy input", so not offered.
2. **Adobe RGB (row 3).** Keep reserved, ICC-only, with no output path in M1, or remove it. **Recommendation:** keep it reserved; no `cICP` code exists, so it has no PNG output and is refused as input.
3. **Display P3 in WebP, TIFF and JPEG.** Approve build-time generated ICC profiles (pinned tool, committed as data, creation date and profile ID zeroed). Wide-gamut conversion itself is validated (COL-1); this question is only about the output profile. Refusing Display P3 for WebP and TIFF would block those outputs only, not inputs. **Recommendation:** approve generated profiles in the colour epic; until then WebP and TIFF Display P3 is `output-not-available` with `allowed: [png]`.
4. **`source_peak_nits` and `sdr_white_nits` ranges.** Accept only the measured values in M1. **Recommendation:** 1000 and 100 only; widen later with per-peak tables and a new measurement. Metadata (`cLLI`, `mDCV`) is not used for conversion.
5. **Reference white.** BT.2408 as printed (203 nits gives 88.2 nits SDR) or pre-scale 203 to 100 first. **Recommendation:** as printed; no extra exposure key in M1.
6. **Luminance ratio or per-channel EETF.** **Recommendation:** luminance ratio (measured: per channel shifts saturated shadows by up to 123 codes).
7. **Out of gamut.** **Recommendation:** `desaturate`, `clip` last; reported as `gamut_mapped`.
8. **HDR resample order.** Tone map on input pixels, then resample in light (section 2). Memory is `W_in`-bound and fuel is `P_in`-bound. **Recommendation:** as specified; it is the cheaper order for memory and it resamples light, not codes.
9. **Legal review** of the ITU and SMPTE formulas and of PQ, HLG, the BT.2408 spline and luminance-ratio tone mapping, tracked in #203. **Recommendation:** approve the review before the colour epic ships any code.
10. **Engine.** **Recommendation:** own integer module; C and Rust engines are allowed (owner #3) but not needed for M1 targets.
11. **HDR output.** PNG 16-bit `cICP` only, or also TIFF with a PQ/HLG ICC TRC (unverified to be read by viewers). **Recommendation:** PNG only.
12. **ADR-0002 amendment (#189).** Approve decision 3 as amended: `tone_mapping` default `bt2408` (COL-5), `none` refuses, `reinhard` and `clip` named, `source_peak_nits` and `sdr_white_nits` with M1 values, the reports of section 3.6, and `unsupported-colour`. **Recommendation:** approve in #189.

### 8.4 Follow-ups for the lead
- **F1. ADR and doc supersession (complete list).** ADR-0002 (under #189): line ~54 (decision 3 default `none` and the refusal text), line ~112 (the #128 bullet), line ~139 (rejected alternative "silent tone mapping ... until #121"), decision 6 capability table (WebP and TIFF Display P3 cells), a new Amendments entry. ADR-0003: colour row (~46): `c_cms x W_in` becomes the HDR input/output split of section 5.4. `images-ir.md`: status-10 text and every line that mentions `tone_mapping = none` (the reports of 3.6). The reject-code table (in `images-ir.md`'s status table and `docs/policy.md`; there is no `rejections.md` file in the repository): new `unsupported-colour`, and `allowed` for `tone_mapping` lists operators. `heif-avif.md`: key `hdr` superseded. `docs/policy.md`: the `tone_mapping`, `source_peak_nits`, `sdr_white_nits` rows and the `color_space` reserved-name rule.
- **F2.** Policy keys task under #137 (new issue; #26 is closed) for the four keys and their spellings (section 3.5).
- **F3.** Read BT.2390-11 (not reached) to confirm where the EETF is printed.
- **F4. Gate.** Measure memory and fuel per section 5.4 with the resource-budgets test; the colour row does not ship without it.
- **F5.** Run moxcms with SIMD features; not run here.
- **F6.** Add the rows of section 4.4 and section 5.5 to #141.
- **F7.** Re-check the lcms2 fixed versions against upstream (NVD has none for some IDs); the iccDEV mapping is regex-extracted.
- **F8.** Commit the table generator and the study scripts as tests in the colour epic (the recipe is part of the reproducibility claim).
- **F9.** PNG guest (#25): `cICP` and `iCCP` input, 16-bit PNG output, and the carrier caps of section 4.2.
- **F10.** Measure the 8-bit path of gamut desaturation and the SDR-to-SDR resample error (section 2), both not measured.

## Developer Experience Implications
- **Fewest words:** a PQ or HLG file converts to SDR with no key at all (`tone_mapping` defaults to `bt2408`). A wide-gamut PNG converts to sRGB with no key. Two values are fixed in M1 (`source_peak_nits = 1000`, `sdr_white_nits = 100`).
- **Defaults that make "any file in, something that fits out" true:**
  1. Only the accepted colour tuples convert; anything else is a typed `unsupported-colour` naming the field.
  2. HDR to SDR converts by default; `tone_mapping = "none"` refuses with the operators that would work.
  3. HDR output is PNG 16-bit only; WebP HDR returns `output-not-available` with `allowed: [png]`.
  4. Every result reports what happened: source, target, tone mapping, gamut rule.
- **What a developer does not have to know:** the spline, the OOTF, the H.273 numbers, the `cICP` bytes.
- **What a developer must know:** a 100-nit source value becomes 69.5 nits with `bt2408`, 50.5 with `reinhard`, and stays 100 with `clip`, which flattens everything above 100. With `bt2408` the picture is darker than `clip` in the mid-tones and far brighter than a straight 1000-to-100 scale.

## Not measured, and unknown
- Time, fuel and memory of the colour path (no timing run; F4 is the gate).
- The `reinhard` and `clip` operators on the fixed-point path.
- Gamut desaturation on 8-bit codes; SDR-to-SDR resample error (section 2).
- moxcms with SIMD features; lcms2 stubs under a fuzzer; any hostile ICC profile.
- BT.2390-11; the IEC 61966-2-1 text; the ICC.1:2022 Annex B replacement; the TIFF 6.0 part 2 16-bit clause.
- Legal review of PQ, HLG, the BT.2408 spline and luminance-ratio tone mapping (tracked in #203); licence of the ITU texts for implementation.
- The core-spec float rules and the NaN rule (cited as (S)).
- libplacebo, libultrahdr, zimg, OpenColorIO and ACES (not checked).
- HDR TIFF in practice; WebP and JPEG HDR signalling beyond the container specs.

## Sources
All accessed 2026-12-06 unless marked (S) for a secondary read.
- ITU-T H.273 (07/2024), code points: https://www.itu.int/rec/T-REC-H.273-202407-I/en (S for transfer and matrix lists not quoted in PNG 3rd ed.).
- ITU-R BT.2100-3 (02/2025), Tables 4 and 5 (PQ, HLG): https://www.itu.int/dms_pubrec/itu-r/rec/bt/R-REC-BT.2100-3-202502-I!!PDF-E.pdf (text extracted from the PDF; some glyphs garbled, S).
- ITU-R BT.2408-8 (2024), section 2.1, 5.1.2, 6.2, Annex 5 (EETF): https://www.itu.int/dms_pub/itu-r/opb/rep/R-REP-BT.2408-8-2024-PDF-E.pdf
- ITU-R BT.2390-10 (2021), section 5.4: https://www.itu.int/dms_pub/itu-r/opb/rep/R-REP-BT.2390-10-2021-PDF-E.pdf
- ITU-R BT.2446-1 (2021), section 4.1 and 6.1 (Methods A and C): https://www.itu.int/dms_pub/itu-r/opb/rep/R-REP-BT.2446-1-2021-PDF-E.pdf (S for the equations as read).
- ICC.1 (2010 text read; 2022 text not readable): https://www.color.org/specification/ICC1v43_2010-12.pdf and https://www.color.org/specification/ICC.1-2022-05.pdf.
- W3C PNG Third Edition, sections 4.3, 11.3.2 (Table 1; cICP, iCCP, sRGB, mDCV, cLLI): https://www.w3.org/TR/png-3/
- WebP RIFF container: https://developers.google.com/speed/webp/docs/riff_container
- TIFF 6.0 (Adobe), section 20: https://www.itu.int/itudoc/itu-t/com16/tiff-fx/docs/tiff6.pdf
- libtiff `tiff.h` (tag numbers): https://gitlab.com/libtiff/libtiff/-/raw/master/libtiff/tiff.h
- Microsoft BITMAPV5HEADER: https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-bitmapv5header
- W3C CSS Color 4, section 19 (sRGB sample code, non-normative): https://www.w3.org/TR/css-color-4/
- Canonical sRGB profile: repository file `tests/inputs/wild/icc/sRGB_v4_ICC_preference.icc` (60,960 B); color.org grant text in Pillow's `Tests/icc/LICENSE.txt` (fetched 2026-12-06).
- lcms2 2.20 release and licence: https://github.com/mm2/Little-CMS/releases/tag/lcms2.20 (asset sha256 `18ff5504...`).
- moxcms 0.9.2 and pxfm 0.1.30 metadata: https://crates.io/crates/moxcms and https://crates.io/crates/pxfm
- NVD CVE API 2.0: https://services.nvd.nist.gov/rest/json/cves/2.0 (keyword searches as in section 4.3).
- ExifTool EXIF tag names (ColorSpace 0xA001, S for the standard): https://exiftool.org/TagNames/EXIF.html
- Project files: `docs/policy.md` (One key, one name everywhere), `docs/decisions/ADR-0002-image-ir.md`, `docs/decisions/ADR-0003-resource-model.md`, `corpus/image/_lib/bmp_more.py` (`LINK`).
