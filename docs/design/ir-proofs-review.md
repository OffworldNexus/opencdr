---
status: Review notes (#131; epic #83); the owner signed off the three spec files (#269, §8)
owner: architect
issue: "#131"
---
# Independent review of the Lean spec against `images-ir.md` §4.4–§4.7

The Lean spec (`proofs/OpenCDR/IR/Spec.lean`, `Text.lean`, `Wire.lean`) is the reference reading of IR v1: `SafeIR` is what T1 and T2 (#87) bind the shipped verifier to. A spec that misreads the design makes a proved verifier wrong. This page maps every rule of `images-ir.md` §4.4–§4.7 (and the ADR-0002, ADR-0001 and #181 decisions they cite) to the Lean that states it.

**How to use it.** For each row, read the rule, then the Lean at the cited lines. **Verdict** is `matches`, `differs` or `unclear`, with one line of evidence. An agent reviewer that wrote neither the spec nor the verifier (`review-sec`) filled it on 2026-12-06 (§7). The owner then signed off the three files (`Spec.lean` 398 lines, `Text.lean` 323, `Wire.lean` 61) on this table (#269, §8); that sign-off is a person's, not an agent's. `SafeIR P p frames := ∃ d, docOk P p d ∧ serialise d = frames` (`Spec.lean:329`): every byte rule below is a property of `serialise`, every bound one of `docOk`.

```mermaid
flowchart LR
  doc["images-ir.md §4.4–4.7<br/>ADR-0002, ADR-0001 d6, #181"] --> rows["this table:<br/>rule → Lean line"]
  rows --> sec["review-sec<br/>(independent)"] --> fill["verdict + evidence"]
  fill --> owner["owner sign-off<br/>(kind:human)"]
  owner --> t12["T1/T2 bind the verifier<br/>to this reading (#87)"]
```

## 1. Wire format (§4.4, ADR-0002 decisions 1–2)

| # | Rule | Lean | Verdict | Evidence |
|---|---|---|---|---|
| W1 | Every field little-endian; fixed widths `u8`…`u64`, `i16`, `i32` | `Wire.lean:40-49` (`le`, `u16`, `u32`, `i16`, `i32`) | matches | every serialised value is bounded by `docOk` first, so `le` never truncates |
| W2 | Frame = `tag u32`, `body_len u32`, body | `Wire.lean:53` (`frame`) | matches | `u32 tag ++ u32 body.length ++ body`; largest body 524,280 bytes |
| W3 | `stream = Begin FirstPage Page{page_count − 1} End` | `Spec.lean:256-260` (`serialise`) | matches | empty page list refused by `docOk` (`!d.pages.isEmpty`) |
| W4 | `FirstPage = ImageHeader Meta{meta_count} Frame{frame_count}`; `Page` has no `Meta` | `Spec.lean:251-252`, `259-260` | matches | later pages are `pageFrames q 0 0 []`: no `Meta` |
| W5 | `Frame = FrameStart Rows{ceil(height / band_rows)}` | `Spec.lean:52-57` (`bandCount`, `bandLengths`), `248-249` (`animFrames`), `297-299` | matches | `bandCount` is the ceiling; `pageOk` compares band lengths |
| W6 | `band_rows = max(1, floor(BAND_BYTES / (width × C)))`, per page | `Spec.lean:48-51` | matches | `max 1 (BAND_BYTES / rowBytes …)`, per page via `pg.width` |
| W7 | `Begin` body: `"OCIR"`, `ir_version = 1`, `kind = 1` | `Spec.lean:237`; `Wire.lean:14-15`, `36` | matches | bytes `4F 43 49 52`, as in `opencdr-ir` and the smoke script; design wording ambiguous (F3) |
| W8 | `ImageHeader`: 28 bytes, field order and widths of the table | `Spec.lean:242-244` | matches | 4+4+2+2+4+4+4+4 = 28; a `Cases` example proves the length for every page |
| W9 | `Meta`: `field u16` + typed value; only after the first header | `Spec.lean:246`, `259` | matches | `Meta` frames only after the first header |
| W10 | `FrameStart`: `delay_ms u32`, `0` for one frame, else `≤ 655,350` | `Spec.lean:248`, `298`; `Wire.lean:25` | matches | zero allowed for animations, as "else ≤" allows |
| W11 | `Rows`: exactly `band_rows_i × width × C` bytes, any byte value | `Spec.lean:55-57`, `207`, `299` | matches | bands are `List (List UInt8)`: any byte value |
| W12 | `End`: empty, last | `Spec.lean:238`, `260` | matches | `serialise` ends with the empty `End` |
| W13 | Tags `0x0001`, `0x0002`, `0x0101`–`0x0104`; unknown tags, versions, trailing frames, unmet counts refused | `Wire.lean:28-33`; `Spec.lean:329-330` (only `serialise` output is safe) | matches | only `serialise` output is safe; with T4, every `safeIRb … = false` case is a proof of refusal |
| W14 | `Layout` codes 1–8 and their `C` | `Spec.lean:29-48`, `83-85` | matches | identical to ADR-0002 decision 2 |
| W15 | `BAND_BYTES = 524,288`; every band holds a row (`65,535 × C ≤ BAND_BYTES`) | `Wire.lean:19`; `Spec.lean:60-66`, `73` | matches | 65,535 × 8 = 524,280 ≤ 524,288, checked by `decide` |
| W16 | Every non-`Rows` frame ≤ `CONTROL_WINDOW` (4096) | not stated: implied by the bounded bodies `serialise` writes (largest: a 1,024-byte text, a 1,028-byte body) | matches | by implication only: largest control frame 1,036 bytes (body 1,028); lemma proposed (F4) |

## 2. Header rules (§4.4)

| # | Rule | Lean | Verdict | Evidence |
|---|---|---|---|---|
| H1 | `1 ≤ width ≤ max_width ≤ 65,535`; same for height | `Spec.lean:310`; `150` | matches | `pageOk` and `Params.ok` (`MAX_SIDE = 65,535`) |
| H2 | `width × height ≤ max_pixels` (`u64`), per page, no total | `Spec.lean:311`; `150` | matches | per page; `maxPixels < 2⁶⁴` |
| H3 | `layout` = params' code, or its alpha twin (code + 1) under flag bit 4 | `Spec.lean:104-112`, `154`, `302-303`, `309` | matches | twins only for codes 1 and 5 (kernel example) |
| H4 | Every later header repeats the first header's `layout` | `Spec.lean:318-320`, `324` | matches | `oneLayout`; mixed layouts pinned refused in `Cases` |
| H5 | `color_space` = params'; an enabled row; the layout's depth meets the row's minimum | `Spec.lean:92`, `115-118`, `152`, `309` | matches | `colorFits`; the twin has the same depth |
| H6 | `frame_count ≥ 1`, `> 1` only with flag bit 0 | `Spec.lean:312` | matches | `1 ≤ frameCount < 2³²` and `(== 1 ∨ animation)` |
| H7 | `loop_count = 0` when `frame_count = 1`, else `≤ 65,535` | `Spec.lean:313`; `Wire.lean:26` | matches | `MAX_LOOP = 65,535` |
| H8 | First header: `page_count ≥ 1`, `> 1` only with flag bit 3 | `Spec.lean:99`, `323` | matches | `pagesOk`: `1 ≤ n < 2³²`, `> 1` only with the pages flag |
| H9 | First header: `meta_count = 0` under `none`, else `≤ 14` | `Spec.lean:259`, `294` (ids 1–14, strictly ascending) | matches | `≤ 14` follows from strictly ascending ids of the closed table |
| H10 | Later headers: `page_count = 0`, `meta_count = 0` | `Spec.lean:260` | matches | pinned refused in `Cases` ("later header") |
| H11 | Counts are `u32`, counted against, never allocated from | `Spec.lean:99`, `312`; `max_ir_bytes` is the host's, not in the spec | matches | only compared; no allocation; `max_ir_bytes` is the host's |

## 3. Parameters (ADR-0001 decision 6, ADR-0002 decision 8, #181)

| # | Rule | Lean | Verdict | Evidence |
|---|---|---|---|---|
| P1 | 32 bytes: version, kind, `max_width`, `max_height`, `color_space`, `flags`, `max_pixels u64`, `meta_fields u16`, six zero bytes | `Spec.lean:168-170` | matches | 2+2+4+4+2+2+8+2+2+4 = 32; offsets match `opencdr-ir` `params.rs` |
| P2 | `flags`: bit 0 animation, bits 1–2 metadata mode, bit 3 pages, bit 4 alpha twin, bits 5–7 zero, bits 8–15 layout | `Spec.lean:162-164` | matches | mode codes match `flags.rs`; bits 5–7 zero by construction |
| P3 | Valid params: sides ≤ 65,535, codes fit their fields, twin only on a layout that has one | `Spec.lean:149-156` | matches | valid twin params pinned at [1, 5], layouts at 1–8 |
| P4 | `meta_fields`: 14 bits, zero exactly under `none`; field `id` allowed by bit `id − 1` | `Spec.lean:158`, `173-174`, `295` | matches | `metaMask < 2¹⁴`, mode `none` ⇔ mask 0, bit `id − 1` |

## 4. Metadata frames (§4.6)

| # | Rule | Lean | Verdict | Evidence |
|---|---|---|---|---|
| M1 | Closed table ids 1–14, kinds and text caps 64/64/64/256/256/1024 | `Spec.lean:189-197` | matches | equal to the design table |
| M2 | Text: `byte_len u16`, 1 to the cap, then bytes passing §4.7 | `Spec.lean:229`, `273` | matches | cap in bytes; body at most 1,028 |
| M3 | `capture_time`: year 1–9999, month 1–12, day valid for the month (Gregorian leap rule), h/m/s ranges | `Spec.lean:230`, `264-268`, `274-276` | matches | Gregorian leap rule; no leap second |
| M4 | UTC offset `i16`, −720 to 840, multiple of 15 | `Spec.lean:231`, `277` | matches | `Int.emod`: −15 % 15 = 0 |
| M5 | Rationals `u32/u32`, both ≥ 1, reduced | `Spec.lean:232`, `278` | matches | `Nat.gcd n d == 1` |
| M6 | ISO `u32`, 1 to 16,777,215 | `Spec.lean:233`, `279` | matches | 1 to 16,777,215; EXIF encoder note (F7) |
| M7 | GPS `i32` ±900,000,000 / ±1,800,000,000; altitude `i32` ±1,000,000,000 | `Spec.lean:234-235`, `280-281` | matches | all bounds inclusive |
| M8 | Opt-in only; ids strictly ascending, each once; a field outside the mask refuses the stream | `Spec.lean:293-295` | matches | opt-in, strictly ascending, in the mask, in the closed table |

## 5. Text predicate (§4.7, ADR-0004 decision 9 and the #178 amendment)

| # | Rule | Lean | Verdict | Evidence |
|---|---|---|---|---|
| X1 | UTF-8: shortest form, no surrogates, ≤ U+10FFFF, no truncated sequence | `Text.lean:46-77` | matches | Table 3-7 row by row; C0, C1, F5+ refused |
| X2 | Allowed: `NFC_QC = Yes` set (`allowed`, data), except the context set | `Text.lean:198-206` | matches | context dispatch first, then `!hardDeny && (allowed ∨ maybe ∧ maybeOk)` |
| X3 | Canonical ordering: `ccc(b) ≠ 0 ⇒ ccc(a) ≤ ccc(b)` | `Text.lean:213-215` | matches | `ccc(c) = 0 ∨ prev ≤ ccc(c)`, carried forward |
| X4 | `Maybe`, `ccc = 0`: the previous code point does not compose with it (Hangul, decomposition-led pairs) | `Text.lean:157-164`, `186-190` | matches | 33,792 pairs vs `unicodedata`: 0 non-NFC accepted |
| X5 | `Maybe`, `ccc > 0`: no starter before, or the last starter is not decomposable and (no composite, or a blocking mark of the same class) | `Text.lean:168-173`, `191-195` | matches | partial triple check (540,572 accepted strings): 0 non-NFC; refusals only after decomposable starters (F1) |
| X6 | LRM, RLM, ALM anywhere | `Text.lean:110`, `205` | matches | dispatched before `hardDeny` |
| X7 | LRI/RLI/FSI closed by PDI in the field, depth ≤ 4; stray PDI or open isolate refused | `Text.lean:107-109`, `205`, `219-224` | matches | depth + 1 ≤ 4 on open, PDI needs depth > 0, end depth 0 |
| X8 | ZWJ only directly after a virama (`ccc = 9`) | `Text.lean:105`, `148-151`, `199` | matches | emoji ZWJ sequences refused by design |
| X9 | ZWNJ after a virama, or `(L|D) T* ZWNJ T* (R|D)` | `Text.lean:137-146`, `200` | matches | literal RFC 5892 A.1; Joining_Type C excluded, as in the RFC |
| X10 | Only U+FE0E/U+FE0F, directly after a listed emoji base; every other selector refused | `Text.lean:201-204`; `hardDenyRanges` `0xFE00-0xFE0F`, `0x180B-0x180F`, `0xE0000-0xE0FFF` | matches | leading selector refused; others in `hardDenyRanges` |
| X11 | LRE, RLE, PDF, LRO, RLO refused | `Text.lean:125` (`0x2028-0x202E`) | matches | `(0x2028, 0x202E)` covers LS, PS, LRE, RLE, PDF, LRO, RLO |
| X12 | Hard deny, whatever the tables: `Cc`, `Cf`, `Zl`, `Zp`, `Default_Ignorable_Code_Point` outside the context set, surrogates, noncharacters | `Text.lean:112`, `122-132`, `206` | matches | all Cc, Cf, Zl, Zp of Unicode 17.0 inside; DI list not diffed against 18.0 (files not in the repo) |
| X13 | Length declared first, ≥ 1, ≤ cap | `Spec.lean:229`, `273` | matches | length written before the bytes; `1 ≤ len ≤ cap` |
| X14 | T5's model: `Bidi.xRun` follows UAX #9 X1–X8 | `Text.lean:237-321` | matches | X1–X8 read against UAX #9; `fsiRtl` abstract (the theorem quantifies over it) |

## 6. Questions the reviewer answers

1. **Too much admitted.** Does `SafeIR` admit any stream that the `ir-contract` rules forbid: a string in the pixel path, an offset or reference, an opaque blob, a count not declared before what it counts, a second byte form of one document, a field whose value the encoder cannot represent? T4 (`canonical`, now proved) rules out the second byte form and truncated fields; say whether anything else gets through.
2. **Too much refused.** Does it refuse anything an honest decoder following `images-ir.md` emits? Known and documented: a `Maybe` mark after a decomposable starter. Decided (#270, option A): the over-refusal stays in v1 as documented (§7 F1). Its natural cases are Yoruba, Igbo, Navajo and Lithuanian tone and accent text (U+1ECD U+0300, U+1EB9 U+0301, U+01EB U+0301, U+0105 U+0301: NFC, refused; F1). Look for others (boundary values of `max_pixels`, `loop_count` with one frame, the alpha twin across pages, a metadata-only mask).
3. **Text scope.** The predicate is per field (`textOk` on one value). Is that the scope §4.7 and the consumers need (concatenated fields, LRM/RLM beside an unisolated field, NFC across a field boundary)? Is `hardDenyRanges` the right fixed list, given `tables_exhaustive.py` checks it against UCD 18.0.0? Decided (#270, option A): the per-field scope stays in v1 as documented (§7 F6).
4. **Gaps both ways.** Name any rule of §4.4–§4.7 with no Lean (W16 is one by design), and any Lean rule the design does not state.
5. **Data rows.** Are `layoutsV1`, `colorSpacesV1`, `Profile.v1.pagesOk`, the `metaFields` table and `Params.bytes` identical to ADR-0002 and ADR-0001 decision 6?

## 7. Findings (review-sec, 2026-12-06) and resolutions

**Outcome: all 53 rows `matches`; no blocker or major finding.** Method: reading against the design, ADRs and `opencdr-ir` constants; kernel evaluation of `textOk Tables.v1` on scratch files; 33,792 (starter, `Maybe`) pairs against Python `unicodedata` (0 accepted non-NFC; 340 NFC pairs refused, all after a decomposable starter); a partial triple run (540,572 accepted strings, 0 non-NFC; stopped early, so evidence, not an enumeration). `unicodedata` is Unicode 17.0, the tables 18.0.0; the `Default_Ignorable_Code_Point` list was not diffed against 18.0.0 (the pinned files are not in the repository; `make tables-check` does that diff).

| # | Finding | Resolution |
|---|---|---|
| F1 | the documented over-refusal (`Maybe` mark after a decomposable starter) hits real NFC text: Yoruba, Igbo, Navajo, Lithuanian | Q2 above names them. Admitting them needs a new table and changes the accepted set. **Decided by the owner (#270, option A):** kept in v1 as documented; admitting them is an IR v2 change |
| F2 | "no invisible character" overclaims: U+3000, U+2800, runs of U+0020 pass | `Text.lean`'s `hardDenyRanges` comment now says "no default-ignorable or format character" and names the blank-looking characters that pass. Comment only |
| F3 | `magic u32 = "OCIR"` under "every field little-endian" reads as bytes `52 49 43 4F`; Lean, Rust and the smoke use `4F 43 49 52` | follow-up: say "the four bytes `4F 43 49 52`" in `images-ir.md` §4.4 and ADR-0002 decision 1 (outside #131's paths) |
| F4 | W16 has no Lean statement; T2 needs it, or a verifier's 4,096-byte bound could refuse a valid document | follow-up for #87: lemma `docOk P p d → ∀ f ∈ serialise d, tagOf f = TAG_ROWS ∨ f.length ≤ CONTROL_WINDOW`. The W16 byte count is corrected |
| F5 | T5 reads broader than it is: strong characters at a field's edge still affect neutrals | `Text.lean` header and T5's docstring now say X1–X8 only, and that consumers isolate each field. Declined: an append lemma for `xRun`, since FSI resolution reads the text after it and the lemma would need a side condition |
| F6 | NFC does not hold across fields: a field may start with a `Maybe` mark | already documented (ADR-0004, #178 amendment, "Per field"). Refusing a leading mark changes the accepted set. **Decided by the owner (#270, option A):** the per-field scope stays in v1 as documented; refusing a leading mark is an IR v2 change |
| F7 | encoder limits: APNG `fcTL` cannot carry every `delay_ms` above 65,535; EXIF `ISOSpeedRatings` is a SHORT | follow-up for the encoders: a rounding rule or `output-not-available` for delays; `ISOSpeed` (LONG) for ISO above 65,535. No spec change |

## 8. Owner sign-off (#269)

The owner signed off `Spec.lean`, `Text.lean` and `Wire.lean` as the reference reading of `images-ir.md` §4.4–§4.7, on the filled table in §§1–5 and the findings in §7. That sign-off is the person's. It covers these three files and no other pinned file. T1 is claimed for the shipped verifier on that reading. T1 covers whole accepted streams (the host's accepted run, including `opencdr_verify_end`), not an accepted prefix; the prefix lemma and an early refusal of unfinishable headers are #333.
