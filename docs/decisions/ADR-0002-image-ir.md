# ADR-0002: Image IR v1, output encodings and encoders

- Status: Accepted
- Date: 2026-12-05
- Issue: #22 (epic #9); gives #86 (Lean spec) its stable hook
- Design: [images-ir.md](../design/images-ir.md) §4.4–§4.8, §5, §11
- Inputs: [image-codecs.md](../research/image-codecs.md) §7, [2026-12-05-c-codecs-wasm.md](../research/2026-12-05-c-codecs-wasm.md), `lean-ir-proofs.md` (branch `83-lean-ir-proofs`); owner decisions OD-1 and OD-4 to OD-9, OD-12, OD-13

## Decision

**1. A closed frame set, version 1.** Frame = `tag u32`, `body_len u32`, body; little-endian; one decoder `write` per frame.

```text
stream = Begin ImageHeader Meta{meta_count} (FrameStart Rows{ceil(H / band_rows)}){frame_count} End
```

| Tag | Frame | Body (fixed width) |
|---|---|---|
| `0x0001` | `Begin` | `magic u32 = "OCIR"`, `ir_version u16 = 1`, `kind u16 = 1` |
| `0x0101` | `ImageHeader` | `width u32`, `height u32`, `layout u16`, `color_space u16`, `frame_count u32`, `loop_count u32`, `meta_count u32` |
| `0x0102` | `Meta` | `field u16` + the field's typed value; text = `byte_len u16` + bytes |
| `0x0103` | `FrameStart` | `delay_ms u32` (`<= 655_350`; `0` for a still) |
| `0x0104` | `Rows` | samples only; length derived from the header |
| `0x0002` | `End` | empty |

Unknown tags, versions, layouts, fields, trailing frames and unmet counts are refusals; there is no extension mechanism. Every frame other than `Rows` is at most 4096 bytes and is verified whole; a `Rows` frame is verified by tag and derived length, since any byte is a valid sample, and the encoder reads the same host copy.

**2. Only what WebP and PNG output need.** Layouts `RGB8` and `RGBA8` (straight alpha); no palette, no 16-bit (pending Q2, default: none), no ICC, no orientation (applied by the decoder), no sub-rectangles. Width and height `1..=65_535` are the **already-fitted output size**: the decoder scales while decoding (OD-6), and the header never carries input dimensions. Band height is derived, `band_rows = max(1, floor(262_144 / (W × C)))`, so one picture has exactly one IR encoding and every `Rows` frame is at most 256 KiB.

**3. Colour** (OD-8): `color_space` is a row of the closed, generated `ColorSpace` table (`1` sRGB, `2` Display P3), equal to the policy's target. The decoder converts (component chosen by a follow-up survey: permissive licence, runs in the decoder VM); the encoder writes a description generated in-repo from the table. HEIC/AVIF colour variants and auxiliary images (alpha planes, gain maps) are new rows or frames by ADR, never format-specific frames.

**4. Animation** (OD-7): opt-in (`animation = "keep"`), else `animation-not-allowed`. Frames are full canvases composed by the decoder at the fitted size; animated decoders count frames in a pre-scan so `frame_count` is declared first. No `max_frames`: `frame_count × width × height <= max_pixels` is a verifier rule; IR bytes, output bytes and fuel bound the rest. How `fit` shares `max_pixels` among frames is pending Q3 (default: frames shrink to fit the total). A multi-page TIFF decodes its first page only, documented (pending Q5, default).

**5. Metadata** (OD-9): `Meta` frames only when opted in; 14 typed fields from a closed table (camera, lens, author, capture time and offset, exposure, ISO, focal length, GPS position and altitude); keys are ids, numbers stay numeric, rationals are reduced, fields ascend and appear once. Text is shortest-form UTF-8 from a pinned set of generated literal ranges (assigned, `NFC_Quick_Check = Yes`, no `Cc`, `Cf`, `Cs`, `Co`, `Cn`, `Zl`, `Zp`, noncharacters or default-ignorables), NFC by canonical ordering, plus a context set: LRM/RLM/ALM (placement pending Q4, default: anywhere); LRI/RLI/FSI closed by PDI in the same string, depth `<= 4`; ZWJ after a virama; ZWNJ after a virama or between joining contexts (RFC 5892 A.1); variation selectors only after a base listed in the pinned variation-sequence files (narrowed by the proposed amendment in decision 8). Embeddings and overrides are refused; confusables pass (#61); length is declared first. Honest decoders apply the same predicate and drop a failing field rather than repair it. The same verified frames feed the file (`keep`) and the typed return (`external`).

**6. Output encodings** (OD-5, OD-12): `output_format = "webp"` (default; lossy, `quality = 70`) or `"png"`; `lossless = true` selects lossless WebP. Same key and flag on every host. JPEG, GIF, BMP and TIFF output are later additions.

**7. Encoders are memory-safe Rust only** (OD-4). Attacker-chosen pixels reach the encoder, and its output leaves the sandbox with nothing after it: a memory-safety bug there writes attacker-influenced bytes into the product. The verifier bounds what the encoder is fed, not what it writes (CVE-2023-1999, a use-after-free in libwebp's lossless encoder, is the class). Before an encoder ships: a `cargo geiger` inventory of its whole tree, a vendored review of the pinned versions, no code-generating `build.rs`, a recorded maintainer, and an ADR for each `unsafe`-bearing dependency kept.

| Role | Component | Licence | Language |
|---|---|---|---|
| WebP lossy encode (default) | `webp-lossy` 0.2.0, exact pin | MIT OR Apache-2.0 | Rust; own code `forbid(unsafe)`, tree to inventory |
| WebP lossless encode; lossy fallback | `image-webp` 0.2.5 | MIT OR Apache-2.0 | Rust; own code `forbid(unsafe)` |
| Animated WebP container | in-house RIFF `ANIM`/`ANMF` muxer | Apache-2.0 | Rust |
| PNG and APNG encode, PNG decode | `png` 0.18.1 (+ `fdeflate`, `flate2`, `miniz_oxide`, `crc32fast`, `adler2`, `simd-adler32`) | MIT OR Apache-2.0 (deps add Zlib, 0BSD, MIT options) | Rust; `crc32fast` and `simd-adler32` contain `unsafe` |
| JPEG decode | libjpeg-turbo 3.2.1, `WITH_SIMD=0` | IJG AND BSD-3-Clause (IJG notice and README sentence shipped) | C, decoder VM |
| WebP decode | libwebp 1.6.0 | BSD-3-Clause + WebM patent grant | C, decoder VM |
| GIF decode | `gif` 0.14.2 + `weezl` 0.2.1 | MIT OR Apache-2.0 | Rust |
| BMP decode | in-house, positional reads | Apache-2.0 | Rust |
| TIFF decode (baseline, LZW, Deflate) | `tiff` 0.11.3, `jpeg` feature off | MIT (+ `weezl`) | Rust; no libtiff (BSD-4-Clause LZW file) |
| C guest support | wasi-libc string and math parts; compiler-rt builtins | MIT; Apache-2.0 WITH LLVM-exception | C; wasi-libc's CC0 `dlmalloc` is not linked (the Rust allocator supplies `malloc`) |
| Colour conversion | follow-up survey | permissive only | decoder VM |

`webp-lossy` is the default only after its IR-fed fuzz target, the cross-host byte-identity test, the resource measurement and the trust gate pass; otherwise `image-webp` lossy is the default. Either way `Disarmed` names the encoder, since `quality` scales differ between encoders and a fallback changes output bytes.

**8. Proof hook for #86.** The verifier accepts exactly `ir_version = 1`. Any change to a frame, field, constant (`BAND_BYTES = 262_144`, `CONTROL_WINDOW = 4096`), table (`ColorSpace`, `MetaField`, predicate ranges) or the pinned Unicode version is a new IR version and an ADR. The acceptance predicate is named **`SafeIR_v1(params, stream)`**: grammar ∧ bounds ∧ derived lengths ∧ canonical encoding ∧ typed metadata ∧ text predicate. A stream is **accepted** when, with the state threaded from 64 zero bytes, every `opencdr_verify_step` returns `0` and `opencdr_verify_end` returns `0` (ADR-0001 decision 6).

| Property | Statement (sketch) | Proof, kernel cases or test ([ADR-0004](ADR-0004-ir-proofs.md) decision 3) |
|---|---|---|
| P1 totality | every `verify_step` and `verify_end` call terminates without a trap on any window contents, with work `O(min(len, 4096))` | termination by Lean totality; work: T3, the verifier-subset audit plus measured worst-case fuel; no trap: runtime rules, hostile `u32` cases, bignum-trapping differential |
| P2 soundness | accepted stream ⇒ `SafeIR_v1(params, stream)` | T1 `Sound`: proof planned at #87, plus the Rust reference differential |
| P3 completeness | `SafeIR_v1(params, stream)` ⇒ accepted (a verifier that accepts nothing fails this) | T2 `Complete`: proof planned at #87, plus kernel cases |
| P4 canonicity | accepted ⇒ re-serialising the parsed stream gives the same bytes | part of `SafeIR` by definition; T4 `canonical`, stated, proof open |
| P5 text | every accepted text satisfies decision 5 | corollary of T1; T5 `text_bidi_contained` proved; exhaustive table tests |
| P6 bounded state | the step function's state is the fixed 64-byte record | by type (`State` = 8 × `u64`) |

Guardrail: no vacuous theorem. Every soundness statement is paired with P3 or with kernel-evaluated positive cases, and `SafeIR_v1` is reviewed by someone other than the verifier's author. The spec, statements and cases are in `proofs/`; the theorems quantify over pages and layouts (channels × depth) as slots of the ADR amendment for #125/#128 (pending). `BAND_BYTES` becomes `524_288` (2¹⁹) with little-endian 16-bit samples in that amendment (ADR-0004 decision 8).

**Amendment to decision 5 (proposed by ADR-0004 decision 9; governs once accepted).** Variation selectors are only U+FE0E and U+FE0F, directly after a base listed in the pinned `emoji-variation-sequences.txt`. Every other selector, the IVS range and the Mongolian FVS are refused. Every `Cc`, `Cf`, `Zl`, `Zp` and `Default_Ignorable_Code_Point` of the pinned UCD outside the context set is refused by the spec itself, whatever the generated tables say. The other context rules stand.

**9. Reserved, not implemented** (OD-13; design §4.8): nested content as a separate bounded child pipeline named by position in the parent, never inlined bytes or offsets; font outline frames (fixed width, counts first); a `ToUnicode` map as per-glyph, position-ordered `u32` scalars under the same code-point rules. Each is a future ADR.

## Rejected alternatives

- **Pass the input's ICC profile, EXIF block or palette through**: input-chosen structure parsed by every viewer.
- **Declared band heights**: two encodings of one picture.
- **Sub-rectangle animation frames with disposal codes**: moves composition into the encoder.
- **The U2 text list of `lean-ir-proofs.md`** (no marks, no bidi controls): simpler to prove, but refuses the isolates and joiners OD-9 allows and most Indic text.
- **libwebp as the WebP encoder** (best measured C option): C in the zone whose output leaves the sandbox (OD-4).
- **Lossless WebP default**: about 14× larger output on photos.
