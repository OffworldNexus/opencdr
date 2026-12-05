# ADR-0003: Resource model, size caps, fuel and time

- Status: Accepted
- Date: 2026-12-05
- Issue: #23 (epic #9); supersedes the open decisions D1–D9 of [image-resources-draft.md](../design/image-resources-draft.md)
- Design: [images-ir.md](../design/images-ir.md) §6
- Inputs: [node-cpu-budget.md](../research/node-cpu-budget.md), [guest-abi.md](../research/guest-abi.md) F4b/F10, [2026-12-05-c-codecs-wasm.md](../research/2026-12-05-c-codecs-wasm.md) "Inputs for ADR #22 and #23", [image-codecs.md](../research/image-codecs.md) §4.1; owner decisions OD-6, OD-7, OD-10, OD-11

## Decision

**1. A model is plain data in `opencdr-policy`:** for each format and variant, one term per quantity — `decoder_memory`, `verifier_memory`, `encoder_memory`, `host_buffer`, `host_output`, `ir_bytes`, `fuel_decode`, `fuel_verify`, `fuel_encode` — each with a formula, a tag and a reason. Features: `B` input bytes; `W_in`, `H_in`, `P_in = W_in × H_in` (oriented input); `W`, `H`, `P = W × H` (fitted output); `F` frames; `C` IR bytes per pixel (3 or 4); `b_in` input bytes per pixel; format-declared `r` (TIFF rows per strip or tile height). Constants `c_*` (bytes), `k_*` (bytes per pixel, row or column), `f_*` (units) are filled by the measurement test only; numbers quoted below are research references, provisional.

**2. Tags** say what a term scales with: `band` — widths only, never a height; `page` — one page or frame resident on top of a band; `frame` — a pixel area, and the formula names which (`P_in` or `P`). Totals (`ir_bytes`, fuel) are always `frame`.

**3. Formulas.** Every decoder adds `c_g + k_acc × W` (glue, resampler accumulators) and at most `BAND_BYTES` (262,144) of band buffer; orientations 3–8 add `C × P` (1 and 2 stream) (`frame`, output).

| Format, variant | `decoder_memory` beyond the common terms | Tag | Reason |
|---|---|---|---|
| PNG | `c_png + 2 × b_in × W_in` | band | unfilter needs two rows |
| PNG Adam7 | `+ b_in × P_in` | frame (in) | passes arrive out of row order |
| JPEG baseline | `c_jpg + k_mcu × W_in / s` (`s` = DCT scale) | band | one scaled MCU row (ref. 0.88–1.00 MiB at 4096²) |
| JPEG progressive | `+ k_coef × P_in`, `k_coef` = 3 at 4:2:0, 6 at 4:4:4, 2 grey | frame (in) | coefficients of every scan, at any scale |
| GIF still | `c_gif + W_in` | band | LZW rows in order |
| GIF interlaced | `+ P_in` | frame (in) | index canvas |
| WebP lossy | `c_vp8 + B + k_col × W_in + 4 × P` | frame (out) | libwebp keeps the bitstream and writes one scaled buffer (ref. 127 B per column) |
| WebP lossy + alpha | `+ 6 × P_in` | frame (in) | alpha decoded at full size |
| WebP lossless | `+ 4 × P_in` | frame (in) | ARGB at full size, whatever the output |
| Animation (GIF, APNG, WebP) | `+ 8 × P_in` | frame (in) | canvas and the "previous" copy for disposal |
| BMP (top-down or bottom-up) | `c_bmp + b_in × W_in` | band | positional reads, any row order |
| BMP RLE4/RLE8 | `+ P_in` | frame (in) | delta records move the cursor |
| TIFF strips or tiles | `c_tiff + k_strip × r × W_in` | band | one strip or tile row; `r = H_in` makes it a frame |

| Quantity | Formula | Tag | Reason |
|---|---|---|---|
| `encoder_memory`, lossy WebP | `c_wl + k_wl × P + output` | frame (out) | whole-picture encoder; RIFF sizes need the buffered output |
| `encoder_memory`, lossless WebP | `c_ll + k_ll × P + output` | frame (out) | whole-picture encoder |
| `encoder_memory`, PNG and APNG | `c_pe + 2 × C × W` | band | rows stream to `write`; `frame_count` is known up front |
| `verifier_memory` | constant, `<= 1 MiB` | band | fixed window and state |
| `host_buffer` | `8 + BAND_BYTES` | band | lockstep: one host copy read by the verifier and the encoder (ADR-0001) |
| `host_output` | `<= max_output_bytes` | frame (out) | released only on `Disarmed` |
| `ir_bytes` | `F × (C × P + 8 × ceil(H / band_rows) + 12) + 56 + metadata frames`, `band_rows = max(1, floor(262_144 / (W × C)))` | frame (out) | `Begin` 16 + `ImageHeader` 32 + `End` 8 |
| colour conversion (decoders) | `c_cms + k_cms × W_in` | band | per-row transform; the component is a follow-up survey |
| `fuel_decode` | `f0 + f_b × B + f_in × P_in + f_out × F × P` | frame | ref. 13.6 per input pixel, JPEG at 1/8 |
| `fuel_verify` | `v0 + v_f × frames + v_b × control bytes` | frame | a `Rows` frame costs its header: samples are never parsed |
| `fuel_encode` | `e0 + e_px × F × P` | frame | |

**4. Whole-frame exceptions are pixel budgets** (OD-6): the generated page states, per variant, `max input pixels = (max_memory − fixed terms) / k_px` at the configured `max_memory` (WebP references from #60: 4.6, 7 and 10.5 B/px for the pure-Rust decoder; libwebp coefficients replace them once measured). Exceeding it is `memory-exceeded`, never a dimension rejection: input dimensions are never a reject reason by themselves.

**5. Size caps** (OD-11):

| Key | Unit | Zone | Checked |
|---|---|---|---|
| `max_input_bytes` | bytes | host core | before identification |
| `max_ir_bytes` | bytes | host core, decoder `write` | cumulative, before the copy |
| `max_ir_frame_bytes` | bytes; a limit fixed by the IR version (`8 + BAND_BYTES`), not a policy key | host core, decoder `write` | per call, before the copy; reported as `invalid-ir` |
| `max_output_bytes` | bytes | host core, encoder `write` | cumulative, before the copy |
| `max_memory` | bytes, per VM | wasmtime store limit | at instantiation; growth refused |
| `max_dimensions`, `max_pixels` | pixels | verifier (the decoder fits to them) | `ImageHeader` |

**6. Fuel is the enforced CPU number** (OD-11), on every host the same mechanism, because every host runs the same Rust core on the same pinned wasmtime: `consume_fuel` per VM under `max_fuel` (units, per VM, like `max_memory`); `operator_cost` weights chosen so units track arithmetic time per operator kind (table elements and grow pages are the under-priced kinds); the host debits `fuel_per_import_call + fuel_per_import_byte × len` before every import copy (host work is otherwise uncharged). Committing memory is bounded in total by `max_memory / 64 KiB` pages per VM. The verifier and identify VMs get constant budgets of their own. **Per-operation length cap**: the verifier and identify modules contain no bulk-memory or table-bulk instruction (refused at load), and C-backed decoders avoid them where the toolchain allows; in every other module one operation is capped structurally by `max_memory` and `table_elements = 65_536`, and the generated page states that worst single-operation latency, which is also the floor of `time-exceeded` latency. A tighter cap for those modules is pending Q6 of the design. Units are not seconds (measured 0.003–838 ns per unit); seconds appear only as a measured estimate on the generated page. Weights and debits are provisional until a quiet-machine measurement.

**7. Time is a backstop**: epoch interruption, a 1 ms ticker thread owned by the engine at the composition root, deadline `max_time` per document. Not deterministic; latency at least the longest single operation; no bound if the ticker starves (documented).

**8. Identical records on every host**: `Rejected(fuel-exceeded)` = `{code, key: "max_fuel", limit}`; `Rejected(time-exceeded)` = `{code, key: "max_time", limit}`. Neither carries a consumed count (a trap reports the budget as consumed) nor a time measurement.

**9. Determinism**: all hosts run the same modules with NaN canonicalisation on. A cross-host test requires byte-identical output (or the identical rejection) on Rust, Python, Node and the CLI, and identical fuel counts per VM.

**10. Defaults** (`max_dimensions`, `max_pixels`, `max_memory`, `max_fuel`, `max_time`, byte caps) are generated from the models for a documented reference workload; nothing is typed into an ADR or a page. The measurement contract of the draft stands: `measured <= model <= 1.25 × measured`, band terms flat when `H` doubles, each limit a typed stop with a healthy host, the three hosts within one 64 KiB page.

## Rejected alternatives

- **One fuel pool across all VMs**: cross-VM accounting inside nested calls for no user benefit; per VM matches `max_memory`.
- **A fixed fuel number per format**: refuses legal large images; a default from a reference workload plus a documented formula is honest.
- **Epoch as the primary bound**: not deterministic and not a hard bound (N5).
- **`max_input_width` / `max_input_pixels` keys** (the pre-ADR proposal in `VISION.md` M1): whole-frame cost is already bounded by `max_memory` and stated as a pixel budget (decision 4); a second key would duplicate it.
- **`max_ir_frame_bytes` as a user key**: the IR version fixes the largest legal frame; a smaller value only breaks wide images.
- **Refusing bulk instructions in every module now**: Rust `std` codecs carry them, and removing them needs `std` rebuilt (nightly-only today) or `no_std` codecs (Q6).
