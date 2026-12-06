# ADR-0003: Resource model, size caps, fuel and time

- Status: Accepted (amended by #128, #152, #126 and #209; strategist, 2026-12-06)
- Date: 2026-12-05 (accepted); amended 2026-12-05 (#128, #152, #126), 2026-12-06 (#209, accepted)
- Issue: #23 (epic #9); amendments #128 (owner answers #125), #152 (TIFF camera RAW pre-scan), #126 (policy kinds) and #209 (encoder rows from the encoder trust gate, the TIFF output ceiling); supersedes the open decisions D1–D9 of [image-resources-draft.md](../design/image-resources-draft.md)
- Design: [images-ir.md](../design/images-ir.md) §6
- Inputs: [node-cpu-budget.md](../research/node-cpu-budget.md), [guest-abi.md](../research/guest-abi.md) F4b/F10, [2026-12-05-c-codecs-wasm.md](../research/2026-12-05-c-codecs-wasm.md) "Inputs for ADR #22 and #23", [image-codecs.md](../research/image-codecs.md) §4.1; owner decisions OD-6, OD-7, OD-10, OD-11

## Decision

**1. A model is plain data in `opencdr-policy`:** for each format and variant, one term per quantity — `decoder_memory`, `verifier_memory`, `encoder_memory`, `host_buffer`, `host_output`, `host_result`, `ir_bytes`, `fuel_decode`, `fuel_verify`, `fuel_encode` — each with a formula, a tag and a reason. Features: `B` input bytes; `N` pages; for page `p`: `W_in,p`, `H_in,p`, `P_in,p = W_in,p × H_in,p` (oriented input), `W_p`, `H_p`, `P_p = W_p × H_p` (fitted output), `F_p` frames; `C` IR bytes per pixel `= channels × bytes per sample` (1, 2, 3, 4, 6 or 8; ADR-0002 decision 2), evaluated at the alpha twin under `channels = "auto"` (RGBA: 4 or 8), since the decoder may choose it; `b_in` input bytes per pixel; format-declared `r` (TIFF rows per strip or tile height). A formula without a page index applies to each page, and `W`, `H`, `P`, `F` then name that page's values. Constants `c_*` (bytes), `k_*` (bytes per pixel, row or column), `f_*` (units) are filled by the measurement test only; numbers quoted below are research references, provisional.

**2. Tags** say what a term scales with: `band` — widths only, never a height; `page` — one page or frame resident on top of a band; `frame` — a pixel area, and the formula names which (`P_in` or `P`). Totals (`ir_bytes`, fuel) are `frame` and sum over pages and frames. Pages are decoded and encoded one after another, so a memory term is the largest page's, never a sum over pages.

**3. Formulas.** Every decoder adds `c_g + k_acc × C × W` (glue, resampler accumulators at the output depth) and at most `BAND_BYTES` (524,288; ADR-0002 decision 2) of band buffer; orientations 3–8 add `C × P` (1 and 2 stream) (`page`, output).

| Format, variant | `decoder_memory` beyond the common terms | Tag | Reason |
|---|---|---|---|
| PNG (8 or 16 bit) | `c_png + 2 × b_in × W_in` | band | unfilter needs two rows |
| PNG Adam7 | `+ b_in × P_in` | frame (in) | passes arrive out of row order |
| JPEG baseline | `c_jpg + k_mcu × W_in / s` (`s` = DCT scale) | band | one scaled MCU row (ref. 0.88–1.00 MiB at 4096²) |
| JPEG progressive | `+ k_coef × P_in`, `k_coef` = 3 at 4:2:0, 6 at 4:4:4, 2 grey | frame (in) | coefficients of every scan, at any scale |
| GIF still | `c_gif + W_in` | band | LZW rows in order |
| GIF interlaced | `+ P_in` | frame (in) | index canvas |
| WebP lossy | `c_vp8 + B + k_col × W_in + 4 × P` | frame (out) | libwebp keeps the bitstream and writes one scaled buffer (ref. 127 B per column) |
| WebP lossy + alpha | `+ 6 × P_in` | frame (in) | alpha decoded at full size |
| WebP lossless | `+ 4 × P_in` | frame (in) | ARGB at full size, whatever the output |
| Animation (GIF, APNG, WebP) | `+ 2 × c_in × P_in`, `c_in` = 4 (8 bit) or 8 (16-bit APNG) | frame (in) | canvas and the "previous" copy for disposal |
| BMP (top-down or bottom-up) | `c_bmp + b_in × W_in` | band | positional reads, any row order |
| BMP RLE4/RLE8 | `+ P_in` | frame (in) | delta records move the cursor |
| TIFF strips or tiles, any page | `c_tiff + k_strip × r × W_in` | band | one strip or tile row; `r = H_in` makes it a frame |
| TIFF pre-scan | `c_ifd` | band | walks the IFD chain once to count pages, read alpha and look for camera RAW markers (also in at most 8 `SubIFDs` of IFD0, entry headers only; status `11`, ADR-0001 decision 3); keeps a count and two cursors (Floyd cycle detection: a loop is `malformed-input`), not the offsets |

| Quantity | Formula | Tag | Reason |
|---|---|---|---|
| `encoder_memory`, lossy WebP (`webp-lossy`) | `c_wl + k_wl × P + output` | frame (out) | whole-picture encoder; RIFF sizes need the buffered output (ref. working `k_wl` ≈ 7.3 B/px, RGB8 and RGBA8, at 512² and 1024²; output 0.23–0.43 × `C × P` on noise) |
| `encoder_memory`, animated WebP muxer | the lossy or lossless WebP row `+ k_fr × F` (its `+ output` holds every encoded frame) | frame (out) | per-frame `ANMF` bookkeeping, linear in frames read, never in the declared count (expected `k_fr = 0` once measured); every encoded frame is held until `End`, since the RIFF size comes first |
| `encoder_memory`, lossless WebP (`image-webp`) | `c_ll + k_ll × P + output` | frame (out) | whole-picture encoder (ref. working `k_ll` ≈ 7 B/px RGB8, 8 B/px RGBA8; output ≈ `C × P` on noise) |
| `encoder_memory`, PNG and APNG | `c_pe + 3 × C × W` | band | the in-house writer streams rows to `write` through about three row buffers (the previous row for the filters, the current one, the chosen filtered one) and one zlib stream (`opencdr-zlib`, level 6); the frame count is declared up front (ref., from the `png` stream writer at level 6: `c_pe` ≈ 0.4 MB, 1.93 MB flat in `H` at 65,535-wide RGBA16; the in-house writer is measured anew) |
| `encoder_memory`, TIFF (in-house writer) | `c_te + k_te × C × W + k_z × C × P + 8 × ceil(H / band_rows)` | frame (out) | strips of one IR band, each compressed on its own (Deflate state ≈ 0.35 MB in `c_te`). The encoder's `write` cannot seek, so each page's IFD, which holds its strip byte counts, is written before its strips, and the page's compressed strips and 8 bytes per strip are held until the page ends. `k_z` is the compressed fraction: at most 1 plus Deflate's stored-block overhead on incompressible pixels. Uncompressed strips stream (`k_z = 0`). Nothing is kept across pages, so the #128 term `k_pg × N` is dropped, and the measurement test asserts the term is flat when `N` doubles. A pixel budget applies (decision 4) |
| `encoder_memory`, JPEG baseline (`jpeg-encoder`) | `c_je + k_je × W` | band | one MCU row of 16 rows at 4:2:0, written as it is encoded (ref. 3.67 MB at 65,535 wide, flat in `H`, about 56 B per column; at 1024² about 0.4 MB working, since the gate note's 1.10 MB total, "≈ 1.1 B/px", includes 0.70 MB of output that the probe's sink kept and the guest streams out). Optimised Huffman tables and progressive mode (≈ 9 B/px, whole picture) are not offered |
| `verifier_memory` | constant, `<= 1 MiB` | band | fixed window (24 + 64 + 4096 bytes) and state |
| `host_buffer` | `8 + BAND_BYTES` = 524,296 | band | lockstep: one host copy read by the verifier and the encoder (ADR-0001) |
| `host_output` | `<= max_output_bytes` | frame (out) | released only on `Disarmed` |
| `host_result` | `12 × N` | frame (out) | `Disarmed.pages`: width, height and frames per verified page; each page costs more output bytes than its record, so it stays under `max_output_bytes` |
| `ir_bytes` | `24 + M + Σ_p (36 + F_p × (12 + 8 × ceil(H_p / band_rows_p) + C × P_p))`, `band_rows_p = max(1, floor(BAND_BYTES / (W_p × C)))` | frame (out) | `Begin` 16 + `End` 8; one `ImageHeader` (36) per page; `FrameStart` 12; `M` = metadata frame bytes |
| colour conversion (decoders) | `c_cms + k_cms × W_in` | band | per-row transform; the component is a follow-up survey |
| channel, depth and alpha conversion (decoders) | `k_cv × C × W` | band | per output row, after resampling |
| `fuel_decode` | `f0 + f_b × B + Σ_p (f_in × P_in,p + (f_out + f_cv) × F_p × P_p) + f_ifd × (N + 8) × E_max` | frame | ref. 13.6 per input pixel, JPEG at 1/8; `f_cv` covers gray/RGB, depth, compositing and colour space at the output size; `f_ifd` is the TIFF pre-scan per IFD entry read: the `N` chain IFDs plus at most 8 `SubIFDs` of IFD0, at most `E_max = 65_535` entries each; Floyd's second cursor reads only entry counts and next offsets (at most `2N` hops, inside `f_ifd`'s constant). Measured on 9 IFDs (IFD0 and 8 SubIFDs) of 65,535 entries each |
| `fuel_verify` | `v0 + v_f × frames + v_b × control bytes` | frame | a `Rows` frame costs its header: samples are never parsed |
| `fuel_encode` | `e0 + e_px(C) × Σ_p F_p × P_p` | frame | measured per layout |

Any `unsupported-format` row (ADR-0001 decision 7) is refused after identification and needs no model, except TIFF-based camera RAW (`raw`): it is identified as TIFF and refused by the TIFF pre-scan (status `11`), so the `c_ifd` and `f_ifd` terms apply.

**4. Whole-frame exceptions are pixel budgets** (OD-6): the generated page states, per variant, `max input pixels = (max_memory − fixed terms) / k_px` at the configured `max_memory` (WebP references from #60: 4.6, 7 and 10.5 B/px for the pure-Rust decoder; libwebp coefficients replace them once measured). Exceeding it is `memory-exceeded`, never a dimension rejection: input dimensions are never a reject reason by themselves.

**5. Size caps** (OD-11):

| Key | Unit | Zone | Checked |
|---|---|---|---|
| `max_input_bytes` | bytes | host core | before identification |
| `max_ir_bytes` | bytes | host core, decoder `write` | cumulative, before the copy; the only bound on declared page and frame counts (ADR-0002 decision 4) |
| `max_ir_frame_bytes` | bytes; a limit fixed by the IR version (`8 + BAND_BYTES`), not a policy key | host core, decoder `write` | per call, before the copy; reported as `invalid-ir` |
| `max_output_bytes` | bytes | host core, encoder `write` | cumulative, before the copy; for a TIFF target the value applied is `min(max_output_bytes, 4 GiB − 1 MiB)` (classic 32-bit offsets; #209, design §11 Q16), also checked by the writer before each IFD, whose offsets point forward (encoder status `2`, same code) |
| `max_memory` | bytes, per VM | wasmtime store limit | at instantiation; growth refused |
| `max_dimensions`, `max_pixels` | pixels, per page | verifier (the decoder fits to them) | each page's `ImageHeader` |

There is no page, frame or animation-wide pixel cap: `frames × canvas` appears on the generated page as a documentation formula, not a limit.

**6. Fuel is the enforced CPU number** (OD-11), on every host the same mechanism, because every host runs the same Rust core on the same pinned wasmtime: `consume_fuel` per VM under `max_fuel` (units, per VM, like `max_memory`); `operator_cost` weights chosen so units track arithmetic time per operator kind (table elements and grow pages are the under-priced kinds); the host debits `fuel_per_import_call + fuel_per_import_byte × len` before every import copy (host work is otherwise uncharged). Committing memory is bounded in total by `max_memory / 64 KiB` pages per VM. The verifier and identify VMs get constant budgets of their own. **Per-operation length cap**: the verifier and identify modules contain no bulk-memory or table-bulk instruction (refused at load), and C-backed decoders avoid them where the toolchain allows; in every other module one operation is capped structurally by `max_memory` and `table_elements = 65_536`, and the generated page states that worst single-operation latency, which is also the floor of `time-exceeded` latency. A tighter cap for those modules is pending Q6 of the design. Units are not seconds (measured 0.003–838 ns per unit); seconds appear only as a measured estimate on the generated page. Weights and debits are provisional until a quiet-machine measurement.

**7. Time is a backstop**: epoch interruption, a 1 ms ticker thread owned by the engine at the composition root, deadline `max_time` per attempt (decision 11). Not deterministic; latency at least the longest single operation; no bound if the ticker starves (documented).

**8. Identical records on every host**: `Rejected(fuel-exceeded)` = `{code, key: "max_fuel", limit}`; `Rejected(time-exceeded)` = `{code, key: "max_time", limit}`. Neither carries a consumed count (a trap reports the budget as consumed) nor a time measurement.

**9. Determinism**: all hosts run the same modules with NaN canonicalisation on. A cross-host test requires byte-identical output (or the identical rejection) on Rust, Python, Node and the CLI, and identical fuel counts per VM.

**10. Defaults** (`max_dimensions`, `max_pixels`, `max_memory`, `max_fuel`, `max_time`, byte caps) are generated from the models for a documented reference workload; nothing is typed into an ADR or a page. The measurement contract of the draft stands: `measured <= model <= 1.25 × measured`, band terms flat when `H` doubles and when `N` doubles, each limit a typed stop with a healthy host, the three hosts within one 64 KiB page.

**11. Alternatives do not share budgets** (#125). Each attempt runs under its own alternative's `max_memory`, `max_fuel`, byte caps and `max_time`, and the deadline restarts per attempt. A run attempt's rejection then depends only on its own alternative's keys, so its `reasons[]` entry names a key that really changes that outcome, and fuel counts per attempt stay deterministic. (An alternative skipped from an earlier attempt's refusal status, ADR-0001 decision 11 (c), carries a derived reason; for an honest decoder a skip never changes the winner, and a lying one can only steer among the developer's own later alternatives, discarding those of the other kinds, or with status `11` every later one (amended by #126).) A shared fuel pool or deadline would let alternative 1's spend refuse alternative 2 under a key alternative 2 does not own. Cost: attempts run one after another and their VMs are dropped in between, so peak memory per document is the largest alternative's; worst-case CPU and wall time are the sums over the alternatives tried plus one identify run, and a list holds at most 8 alternatives (ADR-0001 decision 11, owner decision Q10), so the multiplier an input can trigger is the developer's and bounded. The generated page and `opencdr budget` state both, and the policy page advises putting the cheapest alternative first.

## Amendments

**2026-12-05, #128** (owner answers #125):

- Decision 1: `C` covers eight layouts (1 to 8 bytes per pixel); pages `N` and per-page features join.
- Decision 2: totals sum over pages and frames; memory is the largest page's.
- Decision 3: `BAND_BYTES` 524,288 replaces 262,144 in the band term, `host_buffer` (524,296, was 262,152) and `band_rows`; `ir_bytes` sums one 36-byte `ImageHeader` per page (supersedes `56 + F × (…)`); conversion and TIFF pre-scan terms, a TIFF encoder row, 16-bit animation canvases; fuel sums over pages.
- Decision 5: `max_pixels` bounds each page, not frames in total; `max_ir_bytes` in the host is the only bound on declared counts; no page or frame cap.
- Decision 7: the deadline is per attempt.
- Decision 11 is new: budgets per alternative, at most 8 alternatives.
- Decisions 1 and 3 also gain per-page and per-frame encoder bookkeeping terms (`k_pg`, `k_fr`), the `host_result` term, and `C` at the alpha twin under `channels = "auto"`.

**2026-12-05, #152** (conductor decision on Q12, owner may override):

- Decision 3: the TIFF pre-scan also reads up to 8 `SubIFDs` of IFD0 for camera RAW markers (status `11`); `fuel_decode`'s pre-scan term becomes `f_ifd × (N + 8) × E_max`; TIFF-based RAW is the one `unsupported-format` case with a model.
- Q12/Q13 default applied by conductor decision, owner may override; accepted by strategist, 2026-12-05.

**2026-12-05, #126** (owner decision: policy kinds; ADR-0001 decision 11). No formula, term, cap or budget changes. Decision 11: the parenthesis on a lying refusal status now says it can discard later alternatives of the other kinds, not only refuse its own attempt; the worst case (one identify run plus N attempts) is unchanged, since a skip only removes attempts. The #152 terms (TIFF pre-scan over 8 `SubIFDs`, `f_ifd × (N + 8) × E_max`) stand.

**2026-12-06, #209** (the encoder trust gate notes of #123 and #147, and ADR-0002 decision 7 as amended by #209; conductor decisions, which the owner may override; accepted by the strategist, 2026-12-06). No feature, tag, key, fuel term or cap mechanism changes. The numbers below are research references from the notes' counting allocator; the measurement test fills the constants (documented = enforced = measured).

- Decision 3, encoder rows: reference figures for lossy WebP (`webp-lossy`) and lossless WebP (`image-webp`), and the muxer's row stated on top of theirs, with its `output` term. PNG goes from two row buffers to three for the in-house writer, plus the `opencdr-zlib` state, measured anew. The TIFF row drops `k_pg × N`. The TIFF row is rewritten for the in-house writer: the `+ output` term and "the candidate writes through `Seek`" are replaced, because the encoder's `write` cannot seek, so a page's compressed strips are held until the page ends (`k_z × C × P`, the largest page, never the whole output). This corrects the TIFF note's TC6, "no page buffer", which holds only for uncompressed strips. A new JPEG baseline row, bounded by width. Optimised and progressive JPEG are not modelled, because they are not offered.
- Decision 4: the whole-picture WebP encoders, and the TIFF writer's Deflate page buffer, get pixel budgets like the decoders, stated in output pixels `P` per page: `(max_memory − fixed terms) / (k_wl or k_ll + output per pixel)` for WebP, and `(max_memory − c_te − k_te × C × W) / (k_z × C + 8 / W)` for TIFF (`8 / W` charges the 8 bytes per strip to every row, an upper bound since a strip holds at least one row). Exceeding one is `memory-exceeded` (the gate notes' OD-5: generated, never typed in). At the WebP side cap, 16,383², lossy WebP needs about 2.0 GB of working memory. An incompressible 65,535² RGBA16 TIFF page would hold about 34 GB. Both are out of reach under any `max_memory` the wasm32 VM admits, so the budget, not the side, bounds them.
- Decision 5: for a TIFF target, `max_output_bytes` applies at most 4 GiB − 1 MiB, the classic ceiling. Its refusal is `output-bytes-exceeded`, which the notes call `output-too-large`. The usage-error form is design §11 Q16.

## Rejected alternatives

- **One fuel pool across all VMs**: cross-VM accounting inside nested calls for no user benefit; per VM matches `max_memory`.
- **A fixed fuel number per format**: refuses legal large images; a default from a reference workload plus a documented formula is honest.
- **Epoch as the primary bound**: not deterministic and not a hard bound (N5).
- **`max_input_width` / `max_input_pixels` keys** (the pre-ADR proposal in `VISION.md` M1): whole-frame cost is already bounded by `max_memory` and stated as a pixel budget (decision 4); a second key would duplicate it.
- **`max_ir_frame_bytes` as a user key**: the IR version fixes the largest legal frame; a smaller value only breaks wide images.
- **Refusing bulk instructions in every module now**: Rust `std` codecs carry them, and removing them needs `std` rebuilt (nightly-only today) or `no_std` codecs (Q6).
- **A document deadline shared by all alternatives**: a later alternative's refusal would depend on earlier ones' consumption and name a key it does not own.
- **`max_pixels` over all frames or pages, or a `max_frames`/`max_pages` key**: removed by the owner (#125); fuel and the byte caps bound the total.
