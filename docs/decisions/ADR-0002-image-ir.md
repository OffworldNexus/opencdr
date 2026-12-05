# ADR-0002: Image IR v1, output encodings and encoders

- Status: Accepted (amended by #128, #153 and #126; strategist, 2026-12-05; amended by #181, strategist, 2026-12-06)
- Date: 2026-12-05 (accepted); amended 2026-12-05 (#128, #153, #126), 2026-12-06 (#181)
- Issue: #22 (epic #9); amendments #128 (owner answers #125, #116), #153 (wording aligned with the Lean spec), #126 (policy kinds) and #181 (owner decision on #180: metadata groups enforced by the verifier); gives #86 (Lean spec, ADR-0004 on PR #130, lands with #86) its stable hook
- Design: [images-ir.md](../design/images-ir.md) §4.4–§4.8, §5, §11
- Inputs: [image-codecs.md](../research/image-codecs.md) §7, [2026-12-05-c-codecs-wasm.md](../research/2026-12-05-c-codecs-wasm.md), `lean-ir-proofs.md` (branch `83-lean-ir-proofs`); owner decisions OD-1 and OD-4 to OD-9, OD-12, OD-13; owner answers on #125 (pixel layout, pages, alternatives, animation) and #116 (HEIC/HEIF/AVIF); ADR-0004 decision 8 (`BAND_BYTES`)

## Decision

**1. A closed frame set, version 1.** Frame = `tag u32`, `body_len u32`, body; little-endian; one decoder `write` per frame. Every page opens with its own `ImageHeader`; the document's counts are declared in the first one, before any payload:

```text
stream    = Begin FirstPage Page{page_count − 1} End
FirstPage = ImageHeader Meta{meta_count} Frame{frame_count}       page_count >= 1, meta_count declared here
Page      = ImageHeader Frame{frame_count}                        page_count = 0, meta_count = 0
Frame     = FrameStart Rows{ceil(height / band_rows)}
band_rows = max(1, floor(BAND_BYTES / (width × C)))               per page; C = bytes per pixel of the layout
```

| Tag | Frame | Body (fixed width) |
|---|---|---|
| `0x0001` | `Begin` | `magic u32 = "OCIR"`, `ir_version u16 = 1`, `kind u16 = 1` |
| `0x0101` | `ImageHeader` | `width u32`, `height u32`, `layout u16`, `color_space u16`, `frame_count u32`, `loop_count u32`, `meta_count u32`, `page_count u32` (28 bytes) |
| `0x0102` | `Meta` | `field u16` + the field's typed value; text = `byte_len u16` + bytes |
| `0x0103` | `FrameStart` | `delay_ms u32` (`<= 655_350`; `0` when the page has one frame) |
| `0x0104` | `Rows` | samples only; length derived from the page's header |
| `0x0002` | `End` | empty |

Unknown tags, versions, layouts, fields, trailing frames and unmet counts are refusals; there is no extension mechanism. Every frame other than `Rows` is at most 4096 bytes and is verified whole; a `Rows` frame is verified by tag and derived length, since any byte is a valid sample, and the encoder reads the same host copy. **Width, height, frame and loop counts belong to the page; layout, colour space and metadata to the document**: every header's `layout` and `color_space` must equal the policy's (for `layout`, or its alpha twin under `channels = auto`, decision 8) and the first header's, so they cannot vary between pages (the source page's own colour is converted by the decoder; owner decision Q9: one layout per document). `page_count` is `>= 1` in the first header and `> 1` only when `VerifierParams` permits pages; it and `meta_count` are `0` in every later header.

**2. Only what WebP, PNG and TIFF output need.** `layout` is a row of the closed `Layout` table, channels × sample depth:

| Code | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| Layout | RGB8 | RGBA8 | GRAY8 | GRAYA8 | RGB16 | RGBA16 | GRAY16 | GRAYA16 |
| `C` (bytes per pixel) | 3 | 4 | 1 | 2 | 6 | 8 | 2 | 4 |

Alpha is straight. 16-bit samples are little-endian, like every other IR field, and stay opaque to the verifier: a `Rows` length is `band_rows × width × C`, so it is a multiple of the sample size by construction. No palette, no ICC, no orientation (applied by the decoder), no sub-rectangles, no input dimensions: `width` and `height` (`1..=65_535`) are the **already-fitted output size of that page** (OD-6). **`BAND_BYTES = 524_288` (2¹⁹)** (ADR-0004 decision 8): the smallest power of two that holds one row of the widest page in the deepest layout, `65_535 × 4 × 2 = 524_280` bytes. So `band_rows >= 1` for every layout, a kernel-checked fact of the spec (a wider layout row fails to elaborate), and every `Rows` frame is at most 512 KiB. Band height is derived, so one picture has exactly one IR encoding.

**3. Colour and pixel conversions happen in the decoder** (OD-8, #125). `color_space` is a row of the closed, generated `ColorSpace` table, equal to the policy's. The table is **data the spec is parameterised over** (`Profile.colorSpaces`): each row fixes primaries, white point and transfer function by constants, never by a free-form field, and carries the minimum sample depth it needs. New primaries or a new transfer function are a new row by ADR; enabling a reserved row is an ADR and a new IR version (decision 8, ADR-0004 decision 1) whose spec change is data only (a `Profile.colorSpaces` row) with `make proofs` re-run. Wire codes are stable:

| Code | Row | Min. depth | M1 |
|---|---|---|---|
| 1 | sRGB | 8 | enabled |
| 2 | Display P3 | 8 | enabled |
| 3 | Adobe RGB (1998) | 8 | reserved |
| 4 | Rec.2020 (SDR) | 16 | reserved |
| 5 | Rec.2100 PQ | 16 | reserved |
| 6 | Rec.2100 HLG | 16 | reserved |
| 7 | linear sRGB | 16 | reserved |
| 8 | linear Rec.2020 | 16 | reserved |

A reserved or unassigned code is refused like any unknown code (policy usage error; `invalid-ir` in a stream) until its ADR enables it. Rec.2020 and Rec.2100 (PQ, HLG) are defined at 10 or 12 bits, so they pair only with 16-bit layouts; the linear rows do too, since 8-bit linear samples band visibly. The pair (colour space, layout) is valid when the layout's depth is at least the row's minimum; `Params.ok` checks it, so it is part of `SafeIR_v1` (decision 8). Conversion math and tone mapping are not specified here (research #121, a later epic with its own `TESTING_PLAN.md` validation). **An honest decoder never tone-maps silently** (a decoder courtesy, not a wall property: the samples stay opaque to the verifier): `tone_mapping` is a reserved policy key whose only value is `none` (default), so a source with an HDR transfer and an SDR target is refused (decoder status `10`, `output-not-available` with `key: tone_mapping`), and a target that cannot carry the requested `color_space` is `output-not-available` with `key: color_space` and the targets that can. The decoder converts colour space, channels (gray ↔ RGB with the table row's integer luma weights), depth (`v × 257` up, `(v × 255 + 32_767) / 65_535` down) and, when the policy's channels have no alpha and the source declares alpha, composites onto `background` in the encoded values; all integer-only, identical on every host. The encoder writes a colour description generated in-repo from the table. HEIC/AVIF colour variants and auxiliary images are new rows or frames by ADR, never format-specific frames.

**4. Pages and animation are accepted whole or refused, never cut** (OD-7, #125). A page is a sequence of frames with its own size. Each alternative's required `kind` names the shape of result it accepts (#126): `image`, exactly one still image; `pages`, one or more pages, each fitted separately, into a multi-page target; `animation`, one or more frames, into a target that animates. A multi-page input is accepted only under `kind = "pages"` and an animated input only under `kind = "animation"`; otherwise the decoder's pre-scan refuses it from the header, before any pixel is decoded (`pages-not-allowed` or `animation-not-allowed`, `key: kind`). A still fits all three kinds and goes to the first alternative that can hold it, so lists run from the most specific kind to the least. The verifier's pages flag is set exactly when `kind = "pages"` and its animation flag exactly when `kind = "animation"`; they are derived, not policy keys. No first page or first frame is ever chosen silently. Each page is fitted on its own to `max_dimensions` and `max_pixels` (`width × height <= max_pixels` per page; every frame of a page has its size); frames are full canvases composed by the decoder. Decoders count pages and frames in a pre-scan so both counts are declared first. There is no page cap, frame cap or animation-wide pixel budget: fuel, `max_output_bytes` and `max_ir_bytes` bound them, and the verifier only checks that the declared counts are met. **Encoders never pre-size from a declared count**: they may write it into the output (APNG `acTL`), but their memory grows only with frames they have read, so a lying `page_count` or `frame_count` of 2³²−1 costs what the host's cumulative `max_ir_bytes` check lets through, the same as an honest document at the cap.

**5. Metadata** (OD-9): `Meta` frames only when opted in, after the first header, one set per document; 14 typed fields from a closed table (camera, lens, author, capture time and offset, exposure, ISO, focal length, GPS position and altitude); keys are ids, numbers stay numeric, rationals are reduced, fields ascend and appear once. Text is shortest-form UTF-8 from a pinned set of generated literal ranges (assigned; no `Cs`, `Co`, `Cn`, noncharacters; every `Cc`, `Cf`, `Zl`, `Zp` and `Default_Ignorable_Code_Point` of the pinned UCD denied by the spec itself outside the context set), NFC by canonical ordering plus `NFC_Quick_Check`: `Yes` passes, and a `Maybe` code point passes only when it cannot compose with what precedes it (the exact rule of ADR-0004 decision 9), plus a context set: LRM/RLM/ALM anywhere (Q4 default); LRI/RLI/FSI closed by PDI in the same string, depth `<= 4`; ZWJ after a virama; ZWNJ after a virama or between joining contexts (RFC 5892 A.1); variation selectors only U+FE0E and U+FE0F, directly after a base listed in the pinned `emoji-variation-sequences.txt` (every other selector, the IVS range and the Mongolian FVS refused). Embeddings and overrides are refused; confusables pass (#61); length is declared first. **The verifier refuses the whole stream when any field fails**; only an honest decoder, applying the same predicate before it writes, drops a failing field instead of repairing it. The policy names, by group, the fields it may keep (`metadata_groups`: `camera`, `lens`, `author`, `capture-time`, `exposure`, `gps`; owner decision on #180), and `VerifierParams.meta_fields` carries their union as a mask: **a field outside it is refused like a failing field** (`invalid-ir`), whoever wrote it (#181). The same verified frames feed the file (`keep`) and the typed return (`external`).

**6. Output encodings** (OD-5, OD-12, #125, #126): `output_format = "webp"` (lossy, `quality = 70`), `"png"` or `"tiff"` (lossless, Deflate); `lossless = true` selects lossless WebP. The default follows the alternative's `kind`: `image` → `webp` (lossy), `pages` → `tiff`, `animation` → `webp` (animated). The encoder chooses the container from the verified counts alone (it is not told the kind, and its options do not change): a still accepted under `animation` is written as a still WebP or PNG, one under `pages` as a one-page TIFF. Same key and flag on every host. What each target holds is a generated table in `opencdr-policy`:

| Target | `bit_depth` | `channels` | `color_space` (M1) | Animation | Pages |
|---|---|---|---|---|---|
| `webp` | 8 | `rgb`, `rgba` | sRGB, Display P3 | yes | no |
| `png` | 8, 16 | all four | sRGB, Display P3 | yes (APNG) | no |
| `tiff` | 8, 16 | all four | sRGB, Display P3 | no | yes |

The `color_space` column grows with the reserved rows only by ADR; an HDR row could only pair with the 16-bit targets (PNG, TIFF), and WebP never carries one. A request the target cannot represent is **`output-not-available`**, with `key` = the policy key and `allowed` = the targets enabled in this build that can (empty before a target's trust gate passes). **`bit_depth = 16` with WebP** (`key: bit_depth`, `allowed: [png]`, plus `tiff` once its gate passes) and `channels = gray | gray-alpha` with WebP (`key: channels`) are found from the policy alone, without a decoder; since #126 they are reported after the identification refusals, so a recognised-unsupported input is still named (ADR-0001 decision 11). So is **an `output_format` that cannot hold the alternative's `kind`** (`key: output_format`): `webp` or `png` with `kind = "pages"` (`allowed: [tiff]` once its gate passes, empty before), `tiff` with `kind = "animation"` (`allowed: [webp, png]`), whatever the input. `channels = "auto"` (default) keeps the source's alpha if it declares one, else RGB. JPEG, GIF and BMP output are later additions.

**7. Encoders are memory-safe Rust only** (OD-4). Attacker-chosen pixels reach the encoder, and its output leaves the sandbox with nothing after it: a memory-safety bug there writes attacker-influenced bytes into the product. The verifier bounds what the encoder is fed, not what it writes (CVE-2023-1999, a use-after-free in libwebp's lossless encoder, is the class). Before an encoder ships: a `cargo geiger` inventory of its whole tree, a vendored review of the pinned versions, no code-generating `build.rs`, a recorded maintainer, and an ADR for each `unsafe`-bearing dependency kept.

| Role | Component | Licence | Language |
|---|---|---|---|
| WebP lossy encode (default) | `webp-lossy` 0.2.0, exact pin | MIT OR Apache-2.0 | Rust; own code `forbid(unsafe)`, tree to inventory |
| WebP lossless encode; lossy fallback | `image-webp` 0.2.5 | MIT OR Apache-2.0 | Rust; own code `forbid(unsafe)` |
| Animated WebP container | in-house RIFF `ANIM`/`ANMF` muxer | Apache-2.0 | Rust |
| PNG and APNG encode (8 and 16 bit), PNG decode | `png` 0.18.1 (+ `fdeflate`, `flate2`, `miniz_oxide`, `crc32fast`, `adler2`, `simd-adler32`) | MIT OR Apache-2.0 (deps add Zlib, 0BSD, MIT options) | Rust; `crc32fast` and `simd-adler32` contain `unsafe` |
| TIFF encode, multi-page, Deflate (**trust gate pending**) | candidate `tiff` 0.11.3 encoder, `default-features = false` (research pick); fallback an in-house baseline writer (`forbid(unsafe)`, Deflate from the PNG row's gated crates) | MIT; Apache-2.0 | Rust; `tiff` has 2 own `unsafe` blocks (`bytecast.rs`); transitive inventory not measured |
| JPEG decode | libjpeg-turbo 3.2.1, `WITH_SIMD=0` | IJG AND BSD-3-Clause (IJG notice and README sentence shipped) | C, decoder VM |
| WebP decode | libwebp 1.6.0 | BSD-3-Clause + WebM patent grant | C, decoder VM |
| GIF decode | `gif` 0.14.2 + `weezl` 0.2.1 | MIT OR Apache-2.0 | Rust |
| BMP decode | in-house, positional reads | Apache-2.0 | Rust |
| TIFF decode (baseline, LZW, Deflate), every page | `tiff` 0.11.3, `jpeg` feature off | MIT (+ `weezl`) | Rust; no libtiff (BSD-4-Clause LZW file) |
| C guest support | wasi-libc string and math parts; compiler-rt builtins | MIT; Apache-2.0 WITH LLVM-exception | C; wasi-libc's CC0 `dlmalloc` is not linked (the Rust allocator supplies `malloc`) |
| Colour conversion | follow-up survey | permissive only | decoder VM |

`webp-lossy` is the default only after its IR-fed fuzz target, the cross-host byte-identity test, the resource measurement and the trust gate pass; otherwise `image-webp` lossy is the default. Either way `Disarmed` names the encoder, since `quality` scales differ between encoders and a fallback changes output bytes. **TIFF output ships only when one TIFF candidate passes the same gates** (`cargo geiger` over the whole `tiff` tree and the deflate crates, the `unsafe` ADR if `tiff` is kept, an IR-fed fuzz target, and a round-trip of every layout and a multi-page document through an independent reader in tests); until then `output_format = "tiff"` is `output-not-available`, so every `kind = "pages"` alternative, and with it every multi-page input, is refused.

**8. Proof hook for #86** (ADR-0004, accepted on PR #130; lands with #86). The verifier accepts exactly `ir_version = 1` as amended here. This amendment **defines** v1: no v1 stream has been produced or consumed, and T1, T2 and T4 are not yet proved (#87), so the page slot that `ir-proofs.md` §2 expected to need a new version enters v1 now. From the amendment's acceptance any change to a frame, field, constant (`BAND_BYTES = 524_288`, `CONTROL_WINDOW = 4096`), table (`Layout`, `ColorSpace`, `MetaField`, predicate ranges) or the pinned Unicode version is a new IR version and an ADR. The acceptance predicate is **`SafeIR_v1(params, stream)`**, parametric over the layout table and the page structure: grammar (decision 1) ∧ bounds (sides; `width × height <= max_pixels` per page; layout and colour space equal to the params', or the layout's alpha twin under `channels = auto`; `page_count > 1` only with the pages flag; `frame_count > 1` only with the animation flag) ∧ derived lengths ∧ canonical encoding ∧ typed metadata (every field's bit set in `meta_fields`, #181) ∧ text predicate. `VerifierParams` is 32 bytes since #181 (ADR-0001 decision 6); its `flags` gain bit 3 (pages permitted) and bit 4 (alpha optional), bits 8–15 carry the policy's layout code, and `meta_fields` (offset 24) the kept field ids. Stream totals (pages, frames, IR and output bytes) are bounded by the host's byte caps and fuel, never by the verifier (ADR-0004 decision 3). The spec delta #128 required (`proofs/OpenCDR/IR/Spec.lean`; `Wire.lean` and `Abi.lean` unchanged; #181's delta is in its amendment below): `Params` gains `pages` and `alphaTwin` (`flags += 8·pages + 16·alphaTwin`; `Params.ok` admits `alphaTwin` only on a layout that has an alpha twin, which the spec derives from the layout table, an RGB layout whose code + 1 is RGBA at the same depth, kernel-checked to be exactly codes 1 and 5); `Profile.colorSpaces` becomes a list of (code, minimum depth) rows, v1 `[(1, d8), (2, d8)]`, and `Params.ok` requires the layout's depth to meet the row's; `headerFrame` gains `pageCount` (28-byte body, at offset 24; `serialise` writes `pages.length` in the first header and `0` in later ones), and the lax `parsePages` reads only the page fields (offsets 0–19), leaving the count slots at offsets 20 and 24, `meta_count` and `page_count`, to `serialise` and the byte comparison of `SafeIR`; `Profile.pagesOk` becomes `1 ≤ n ∧ n < 2³²`, and `docOk` adds `n = 1 ∨ p.pages` and one layout for every page; `pageOk` accepts `p.layout` or, under `alphaTwin`, `p.layout + 1`; kernel cases gain two-page and twin cases under `Profile.v1`. A stream is **accepted** when, with the state threaded from 64 zero bytes, every `opencdr_verify_step` returns `0` and `opencdr_verify_end` returns `0`.

| Property | Statement (sketch) | Proof, kernel cases or test ([ADR-0004](ADR-0004-ir-proofs.md) decision 3) |
|---|---|---|
| P1 totality | every `verify_step` and `verify_end` call terminates without a trap on any window contents, with work `O(min(len, 4096))` | termination by Lean totality; work: T3, the verifier-subset audit plus measured worst-case fuel; no trap: runtime rules, hostile `u32` cases, bignum-trapping differential |
| P2 soundness | accepted stream ⇒ `SafeIR_v1(params, stream)`, for every layout, page count and flag | T1 `Sound`: proof planned at #87, plus the Rust reference differential |
| P3 completeness | `SafeIR_v1(params, stream)` ⇒ accepted (a verifier that accepts nothing fails this) | T2 `Complete`: proof planned at #87, plus kernel cases |
| P4 canonicity | accepted ⇒ re-serialising the parsed stream gives the same bytes | part of `SafeIR` by definition; T4 `canonical`, stated, proof open |
| P5 text | every accepted text satisfies decision 5 | corollary of T1; T5 `text_bidi_contained` proved; exhaustive table tests |
| P6 bounded state | the step function's state is the fixed 64-byte record | by type (`State` = 8 × `u64`) |

Guardrail: no vacuous theorem. Every soundness statement is paired with P3 or with kernel-evaluated positive cases, and `SafeIR_v1` is reviewed by someone other than the verifier's author. The spec, statements and cases are in `proofs/`; the theorems quantify over pages and layouts (channels × depth) as slots of the #125/#128 amendment, now part of this ADR. `BAND_BYTES = 524_288` (2¹⁹) with little-endian 16-bit samples (ADR-0004 decision 8).

**Amendment to decision 5 (proposed by ADR-0004 decision 9; governs once accepted).** Variation selectors are only U+FE0E and U+FE0F, directly after a base listed in the pinned `emoji-variation-sequences.txt`. Every other selector, the IVS range and the Mongolian FVS are refused. Every `Cc`, `Cf`, `Zl`, `Zp` and `Default_Ignorable_Code_Point` of the pinned UCD outside the context set is refused by the spec itself, whatever the generated tables say. The other context rules stand.

**9. Reserved, not implemented** (OD-13; design §4.8): nested content as a separate bounded child pipeline named by position in the parent, never inlined bytes or offsets; font outline frames (fixed width, counts first); a `ToUnicode` map as per-glyph, position-ordered `u32` scalars under the same code-point rules. Each is a future ADR.

## Amendments

**2026-12-05, #128** (owner answers on #125 and #116; ADR-0004 decision 8):

- Decision 1: pages. Each page opens with an `ImageHeader`; the header gains `page_count u32` (28-byte body), declared in the first header, `0` in later ones, like `meta_count`. Supersedes the one-picture grammar.
- Decision 2: eight layouts (channels × 8 or 16 bit; codes 1–8) replace "`RGB8` and `RGBA8` only, no 16-bit" and close Q2. `BAND_BYTES` goes from 262,144 to 524,288; 16-bit samples are little-endian.
- Decision 3: channel, depth and alpha conversions join colour conversion in the decoder. The `ColorSpace` table becomes an extensible closed enum with stable codes (1 sRGB, 2 Display P3 enabled; 3–8 reserved for Adobe RGB, Rec.2020, Rec.2100 PQ and HLG, linear sRGB and linear Rec.2020), a minimum depth per row, and the reserved `tone_mapping` key (`none` only). Supersedes "`1` sRGB, `2` Display P3" as the whole table.
- Decision 4: pages are refused or kept whole, each fitted separately, replacing "a multi-page TIFF decodes its first page only" (closes Q5). The verifier rule `frame_count × width × height <= max_pixels` and the Q3 text ("frames shrink to fit the total") are deleted: `max_pixels` bounds each page, and nothing caps frames or pages but fuel and the byte caps. Encoders never pre-size from a declared count.
- Decision 5: the verifier refuses the whole stream on any failing field (stated; same effect). ADR-0004 decision 9 is folded in: variation selectors only U+FE0E/FE0F after the emoji bases (supersedes the three-file selector rule), `NFC_Quick_Check = Maybe` admitted when it cannot compose (supersedes "`Yes` only"), and the spec's own hard deny.
- Decision 6: TIFF output, the capability table (with `color_space`) and the `output-not-available` cases, whose `allowed` field lists the targets that can.
- Decision 7: the TIFF encoder row and its trust gate; PNG encode covers 16 bit.
- Decision 8: `SafeIR_v1` parametric over layouts, colour-space rows and pages; the new flag bits, the new constant, the Lean delta; P1–P6 mapped to ADR-0004.

**2026-12-05, #153:** decision 8 wording aligned with the applied Lean spec (#146); no semantic change.

**2026-12-05, #126** (owner decision: policy kinds). No frame, field, constant, table, flag bit or `SafeIR_v1` rule changes; the IR's `kind u16` in `Begin` and `VerifierParams` stays the IR family (`1`, image IR) and is not the policy key.

- Decision 4: the `pages` and `animation` keys are replaced by the per-alternative `kind` (`image`, `pages`, `animation`); multi-page and animated inputs are refused with `key: kind`; the pages and animation flags are derived from the kind.
- Decision 6: the `output_format` default follows the kind; an output that cannot hold the kind is `output-not-available` with `key: output_format`, from the policy alone (supersedes the pre-scan cases keyed `pages` and `animation`); a still accepted under `animation` or `pages` is written as a still or one-page file, the container chosen from the verified counts; the policy-only `output-not-available` checks are reported after the identification refusals (ADR-0001 decision 11); `allowed` examples list only gated targets.
- Derived by the architect from the owner's decision and accepted by the strategist (2026-12-05): `quality` or `lossless` with `kind = "pages"` is a usage error (the usage criterion applies to the effective `output_format`, and the one a kind implies counts as explicit); an empty `input_formats`, or one naming a format not decoded for that kind (HEIC included), is a usage error; `kind-not-allowed` is checked before `format-not-allowed` (a format that cannot be read as the kind can never be listed, so only the `kind` remedy is actionable); a still is read as all three kinds, so every M1 raster format belongs to every kind, and is written as a still or one-page file (a one-frame animated container would need the encoder to be told the kind, an ABI change); `5` or `7` returned while the attempt's own flag permits that shape is `invalid-ir` (ADR-0001 decision 8).

**2026-12-06, #181** (owner decision on #180, option A; accepted by the strategist, 2026-12-06). An **amendment of v1**, not a new version: no v1 stream has been produced or consumed, and T1 and T2 are not proved (#87), so nothing proved is invalidated. No frame, field, tag, constant or table changes; the closed `MetaField` table stays 14 ids.

- Decision 5: `metadata_groups` is verifier-enforced for the field set. Groups stay policy vocabulary (`opencdr-policy`); the IR sees only the mask. Map: `camera` = 1, 2; `lens` = 3; `author` = 4, 5, 6; `capture-time` = 7, 8; `exposure` = 9, 10, 11, 12; `gps` = 13, 14. `metadata = keep | external` without `metadata_groups`, and `metadata_groups` with `metadata = none`, are usage errors.
- Decision 8, `Params.ok`: `meta_fields < 2¹⁴` (bits 14–15 and bytes 26–31 zero) and `meta_fields = 0` exactly when the metadata mode is `none`. `SafeIR_v1`'s metadata conjunct: every `Meta` field `id` has bit `id − 1` of `meta_fields` set. A `meta_count` above the mask's population is not a separate rule: strictly ascending in-mask ids cannot meet it, so the stream is refused at the first frame that cannot. From this amendment's acceptance, the `VerifierParams` layout joins the list of decision 8: changing it is a new IR version and an ADR.
- Spec delta (detail and kernel cases in `ir-proofs.md` §2.1): `Spec.lean` `Params` gains `metaMask` (the wire's `meta_fields`), `Params.bytes` appends `u16 metaMask ++ u16 0 ++ u32 0`, `metaOk` requires each field's bit; `Abi.lean` `RawParams` gains a fourth word `w3` and `PARAMS_BYTES = 32`; `Theorems.lean` `Sound` quantifies over 32 parameter bytes. The verifier state does not change: the rule is a per-`Meta` check against the params.
- The mask is an upper bound: an in-mask field may be absent, and `keep` with no `Meta` frame is accepted.
- Evidence: first, crafted frames through the real verifier module (the smoke script and the kernel cases: an out-of-mask `Meta` is refused, the state untouched); then, once the host core and the hostile decoder guest exist, a critical WALL-1 test on every host (an out-of-mask `Meta` is `invalid-ir` under `keep` and `external`, beside its in-mask twin `Disarmed`). The corpus is input-driven and runs honest decoders, so its IMG-4 entry shows the decoder courtesy, not the wall; this evidence replaces #181's "corpus entry … gets `invalid-ir`" (strategist, on acceptance).
- Not affected: P1–P6, the wire grammar, `BAND_BYTES`, the encoder (it writes what the verified frames say).

## Rejected alternatives

- **Pass the input's ICC profile, EXIF block or palette through**: input-chosen structure parsed by every viewer.
- **Declared band heights**: two encodings of one picture.
- **Sub-rectangle animation frames with disposal codes**: moves composition into the encoder.
- **The U2 text list of `lean-ir-proofs.md`** (no marks, no bidi controls): simpler to prove, but refuses the isolates and joiners OD-9 allows and most Indic text.
- **libwebp as the WebP encoder** (best measured C option): C in the zone whose output leaves the sandbox (OD-4).
- **Lossless WebP default**: about 14× larger output on photos.
- **A separate document header plus a `PageStart` frame**: no repeated `layout` and `color_space`, but a new tag and a second header shape; the repeated fields are forced equal to the params, so they cost 4 bytes a page and no freedom.
- **Pages as frames of one canvas**: one size for every page forces padding or a shared fit, and loses the distinction between pages and animation that the owner set.
- **A verifier-side IR-byte total** (`max_ir_bytes` in `VerifierParams`, declared counts checked against it): it would only move a refusal the host's checked import already makes to an earlier frame, and it would cost wider params, a cumulative `u64` in the state, a second verifier code and a stream total inside `SafeIR` (ADR-0004 decision 3 keeps totals on the host).
- **A free-form colour description in the IR** (CICP numbers, an ICC profile, primaries as floats): a field a compromised decoder could fill with any value every viewer must interpret; closed rows enabled by ADR give the same reach.
- **Silent tone mapping of HDR sources to SDR targets**: a lossy, unspecified change of the picture; refused until #121 specifies `tone_mapping`.
- **`BAND_BYTES = 1_048_576`**: twice the host buffer and every band buffer, for no verifier benefit (ADR-0004 decision 8).
- **`metadata_groups` applied by the decoder only** (#180 option B): a compromised decoder could add GPS to a `camera`-only policy; the key would be the only metadata rule below the wall.
- **Groups as IR vocabulary** (group ids in `VerifierParams` or the frames): a policy grouping would become an IR table, changed only by a new version; the field mask says the same with no new concept.
