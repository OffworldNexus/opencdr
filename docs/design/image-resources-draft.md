# Image resource model (draft)

Status: DRAFT for `architect` and `review-dx`. Internal: `exclude_docs` keeps `/design/` out of the site. Input for `ARCHITECTURE.md` §5, skill `resource-budgets` and the public page `docs/reference/resources.md`. Output format: WebP by default (owner decision, #2 Q4).

!!! note "Draft rule"
    No measured number appears here. Constants are `c_*` (fixed codec state, bytes), `k_*` (bytes per row or block) and `f_*` (instructions per pixel). The measurement test fills each one, and the PR that fixes it records the value.

## 1. Pipeline and terms

```mermaid
flowchart LR
  in["input bytes"] --> dec["decoder VM<br/>memory ceiling, fuel"]
  dec -- "IR bands or frames" --> host["host buffer<br/>one IR frame in flight"]
  host --> ver{{"verifier"}}
  ver --> enc["encoder VM"]
  enc --> out["output bytes"]
```

| Symbol | Meaning |
|---|---|
| `W`, `H` | width and height in pixels, read from the header and checked against `Limits` before any reservation |
| `F` | frames: animation frames, or TIFF pages |
| `C` | bytes per pixel in the IR (planning value 4; pending the IR design) |
| `b` | bytes per source sample |
| `r` | rows per band: PNG 1, BMP 1, JPEG 16, lossy WebP 16, TIFF strip or tile height |
| `c_*`, `k_*`, `f_*` | fixed codec state, bytes per row or block, instructions per pixel: all measured |

Tags name the unit a term scales with:

- `band`: O(r × W). Doubling H adds no memory.
- `page`: one entry per page or frame, on top of a band. One page is resident at a time.
- `frame`: O(W × H). The whole picture or its canvas is resident.

`ir_bytes` and `fuel` are totals, so they are always tagged `frame`: they grow with the whole picture whatever memory does. Memory is bounded by the band; the totals are bounded by `max_ir_bytes` and `max_fuel`.

## 2. Streaming summary

| Format | Variant | Decoder | Whole-frame reason |
|---|---|---|---|
| PNG | non-interlaced | band | none |
| PNG | Adam7 interlaced | frame | passes arrive out of row order |
| JPEG | baseline | band | none |
| JPEG | progressive | frame | every scan refines the whole image |
| GIF | all | frame | disposal and transparency compose on a canvas |
| WebP | lossy | band | a lossless ALPH chunk adds a frame term |
| WebP | lossless (VP8L) | frame | backward references reach any earlier pixel; emission is band |
| BMP | uncompressed | band | bottom-up storage needs reads at an input offset (ABI, #2) |
| BMP | RLE4 / RLE8 | frame | delta records move the cursor |
| TIFF | baseline strip or tile | band | none |
| TIFF | multi-page | band, one page at a time | the page directory is O(F) |

Whole-frame variants are documented exceptions, shown as `frame` on the public page. Recommendation: accept them under `max_pixels` (decision D1).

## 3. Encoder

The encoder reads only verified IR, so its memory does not depend on the input format. The default output is WebP. Whether that default is lossy or lossless is pending (architect ADR), so both rows stay until it is decided. Other target encoders are pending and have no rows yet.

| Quantity | Formula | Tag | Reason |
|---|---|---|---|
| encoder_memory, lossy WebP (default) | c_vp8e + k_enc · r · W · C | band | draft: macroblock rows are written as they arrive; F adds no memory because frames are written in order |
| encoder_memory, lossless WebP | c_vp8le + k_enc · W · H | frame | draft: the backward-reference search sees the whole picture (pending measurement) |

## 4. Per-format models

### PNG

| Quantity | Formula | Tag | Reason |
|---|---|---|---|
| decoder_memory | c_png + 2 · b · W | band | the DEFLATE window is fixed inside c_png; unfiltering needs the previous and current row |
| decoder_memory, Adam7 | c_png + b · W · H | frame | passes deliver pixels out of row order, so the image is assembled first |
| encoder_memory | §3 | band | WebP default; lossless WebP would be `frame` |
| host_buffer | r · W · C, r = 1 | band | one scanline of IR in flight |
| ir_bytes | W · H · C | frame | the picture's pixels; capped by `max_ir_bytes` |
| fuel | f_png · W · H | frame | inflate and unfilter once per pixel |

### JPEG

| Quantity | Formula | Tag | Reason |
|---|---|---|---|
| decoder_memory | c_jpg + k_mcu · W | band | one MCU row (16 lines at 4:2:0) is decoded, upsampled and emitted; k_mcu covers those lines |
| decoder_memory, progressive | c_jpg + k_coef · W · H | frame | coefficients from every scan are kept until the last scan makes the image final |
| encoder_memory | §3 | band | WebP default; lossless WebP would be `frame` |
| host_buffer | r · W · C, r = 16 | band | one MCU row of IR |
| ir_bytes | W · H · C | frame | |
| fuel | f_jpg · W · H | frame | IDCT and colour conversion per block |

### GIF

| Quantity | Formula | Tag | Reason |
|---|---|---|---|
| decoder_memory | c_gif + W · H | frame | index canvas, one byte per pixel: disposal and transparency compose each frame on it; LZW and palette sit in c_gif |
| encoder_memory | §3 | band | WebP default; a palette-quantised target would be `frame` |
| host_buffer | W · H · C | frame | each frame is sent as a full canvas, so the encoder never composes (draft choice) |
| ir_bytes | F · W · H · C | frame | F is capped by `max_frames` |
| fuel | f_gif · F · W · H | frame | |

### WebP

| Quantity | Formula | Tag | Reason |
|---|---|---|---|
| decoder_memory, lossy | c_vp8 + k_mb · W | band | intra prediction reads the macroblock row above; the loop filter lags one row |
| decoder_memory, lossless | c_vp8l + 4 · W · H | frame | backward references copy from any earlier pixel, so the ARGB array stays resident until complete |
| decoder_memory, lossy with lossless ALPH | + c_alph + W · H | frame | the alpha plane is decoded whole by the lossless path |
| decoder_memory, animated | + 4 · W · H | frame | canvas composition, as GIF |
| encoder_memory | §3 | band | WebP default; lossless WebP is `frame` |
| host_buffer | r · W · C, r = 16 lossy, r = 1 lossless | band | lossless rows are emitted one at a time after the array completes |
| ir_bytes | F · W · H · C | frame | |
| fuel | f_webp · F · W · H | frame | |

### BMP

| Quantity | Formula | Tag | Reason |
|---|---|---|---|
| decoder_memory | c_bmp + k_row · W | band | rows are read in file order; bottom-up files need reads at an input offset, which the guest ABI must allow (open, #2) |
| decoder_memory, RLE4/RLE8 | c_bmp + W · H | frame | delta records move the cursor, so rows finish out of order; an index canvas |
| encoder_memory | §3 | band | WebP default; lossless WebP would be `frame` |
| host_buffer | r · W · C, r = 1 | band | one row of IR |
| ir_bytes | W · H · C | frame | |
| fuel | f_bmp · W · H | frame | |

### TIFF (baseline, no BigTIFF)

| Quantity | Formula | Tag | Reason |
|---|---|---|---|
| decoder_memory | c_tiff + k_strip · r · W | band | a strip or tile row is an independent block of r rows; LZW and Deflate state sit in c_tiff; r is read from the header and checked before allocation |
| decoder_memory, multi-page | + k_ifd · F | page | the directory is walked once; each page is decoded and emitted before the next |
| encoder_memory | §3 | band | WebP default; lossless WebP would be `frame` |
| host_buffer | r · W · C | band | |
| ir_bytes | Σ W · H · C over pages | frame | |
| fuel | f_tiff · W · H per page | frame | |

## 5. Open decisions

Each blocks only the figures it sets.

| # | Decision | Draft recommendation |
|---|---|---|
| D1 | Accept whole-frame variants (interlaced PNG, progressive JPEG, RLE BMP) or reject them | accept as `frame`, under `max_pixels` |
| D2 | Default WebP mode, lossy or lossless (architect ADR) | keep both §3 rows until decided |
| D3 | Fuel on Node (Q3) | metering pass if a probe shows acceptable overhead; otherwise a worker deadline |
| D4 | Offset reads from the input (BMP bottom-up, ABI #2) | allow them; if not, bottom-up BMP becomes `frame` |
| D5 | Single-frame GIF and lossless WebP could stream | follow-up; keep `frame` for one code path now |
| D6 | Constants and default `Limits` | measured; defaults derived from the models for a reference workload, never typed in here |
| D7 | Target formats beyond WebP (#2 Q5) | pending; no rows drafted, each needs its own §3 row when chosen |
| D8 | Animated input (GIF, animated WebP, TIFF pages): refuse, cap by `max_frames`, or first frame only | pending owner; figures assume a `max_frames` cap |
| D9 | How each host meters `max_time` (public page says pending) | pending; one key and one code on every host |

## 6. Measurement contract

- `measured ≤ model ≤ 1.25 × measured` above a small floor, per term, over a ladder that includes very wide, very tall and hostile headers.
- `band` terms: doubling H keeps decoder memory flat within one 64 KiB linear-memory page.
- `frame` terms: memory follows W × H, and the model says so.
- Rust, Python and Node report the same numbers within one 64 KiB page for the same input.
- `make budgets` regenerates `docs/reference/resources.md`; `make budgets --check` fails on drift. The page is never edited by hand.
- A reached limit is a typed rejection that names the limit, and the host stays healthy.

## Where next

- `ARCHITECTURE.md` §5: the principle. Skill `resource-budgets`: the process.
- `docs/reference/resources.md`: the public page this draft feeds once the generator exists.
