# Resource formulas for formats not yet measured (design draft)

The formulas each format's model will use, and the terms every format shares. Measured for PNG only; the others follow (#283). The PNG model, its constants and its defaults are on [Resources](../reference/resources.md).

## How memory scales

Memory is a sum of terms, each tagged by what it grows with. `band` terms follow the width and never the height. `page` terms hold one page or frame on top of a band. `frame` terms follow the pixel area: `frame (in)` the input, `frame (out)` the fitted output. Pages are decoded and encoded one after another, so a memory term is the largest page's, never a sum over pages. IR bytes and fuel are totals over every page and frame, so streaming bounds memory, not those totals.

## Decoder memory

Every decoder also pays `c_g + k_acc × C × W` and one band buffer of at most 524,288 bytes. The rows below add to that. `P_in = W_in × H_in` is the oriented input, `P = W × H` the fitted output, and `C` the bytes per pixel of the layout.

| Variant | Decoder memory (beyond the common terms) | Tag | Reason |
|---|---|---|---|
| JPEG, baseline | `c_jpg + k_mcu × W_in / s` | band | one scaled MCU row; `s` is the DCT scale |
| JPEG, progressive | `+ k_coef × P_in` | frame (in) | coefficients of every scan |
| GIF, still | `c_gif + W_in` | band | LZW rows in order |
| GIF, interlaced | `+ P_in` | frame (in) | index canvas |
| WebP, lossy | `c_vp8 + B + k_col × W_in + 4 × P` | frame (out) | bitstream plus one scaled buffer |
| WebP, lossy with alpha | `+ 6 × P_in` | frame (in) | alpha decoded at full size |
| WebP, lossless | `+ 4 × P_in` | frame (in) | ARGB at full size |
| GIF, APNG or animated WebP | `+ 2 × c_in × P_in` | frame (in) | canvas and disposal copy; `c_in` is 4, or 8 for 16-bit APNG |
| BMP | `c_bmp + b_in × W_in` | band | positional reads, any row order |
| BMP, RLE4 or RLE8 | `+ P_in` | frame (in) | delta records move the cursor |
| TIFF strips or tiles, any page | `c_tiff + k_strip × r × W_in` | band | one strip or tile row |
| TIFF pre-scan | `c_ifd` | band | walks the IFD chain with two cursors; a loop is `malformed-input` |
| Orientations 3 to 8 | `+ C × P` | page (out) | the fitted page is needed before the first row |

## Encoder and other terms

| Term | Formula | Tag | Reason |
|---|---|---|---|
| Lossy WebP (default) | `c_wl + k_wl × P + output` | frame (out) | whole-picture encoder |
| Lossless WebP | `c_ll + k_ll × P + output` | frame (out) | whole-picture encoder |
| Animated WebP | `+ k_fr × F` | frame (out) | per-frame bookkeeping, linear in frames read |
| TIFF | `c_te + k_te × C × W + k_z × C × P + 8 × ceil(H / band_rows)` | frame (out) | a page's strips are held until the page ends |
| JPEG, baseline | `c_je + k_je × W` | band | one MCU row at a time |
| Colour and depth conversion | `c_col`, `σ × k_lin × W`, `k_cv × C × W` | band | per output row, after resampling |
| Fuel, decode | `f0 + f_b × B + Σ_p (f_in × P_in,p + (f_out + f_cv) × F_p × P_p) + f_ifd × N` | frame | CPU units, not seconds |

Symbols: `W`, `H` are a page's fitted output size in pixels, `W_in`, `H_in` its oriented input size; `P = W × H`, `P_in = W_in × H_in`; `N` is the page count and `F_p` the frames of page `p`; `B` the input bytes; `r` the rows per strip or tile. `C` is the layout's bytes per pixel: 1 (GRAY8), 2 (GRAYA8, GRAY16), 3 (RGB8), 4 (RGBA8, GRAYA16), 6 (RGB16) or 8 (RGBA16); under `channels = auto` the model uses the alpha twin. `max_memory` and `max_fuel` apply per VM; `max_time` is a per-attempt backstop. The `c_`, `k_`, `f_` and `v_` constants come only from the measurement test.

## Pixel budgets, pages and animation

A `frame (in)` variant holds the whole input picture, so its limit is a pixel budget: `max input pixels = (max_memory − fixed terms) ÷ k_px`. Going over it is `memory-exceeded`, never a dimension rejection. `max_pixels` bounds one page and `max_dimensions` each page; no total over pages or frames exists. An animation's `F × P` is a planning total, not a limit: every frame is fitted to the box, and pages and frames are bounded by fuel, `max_ir_bytes` and `max_output_bytes`.

Each VM has its own `max_memory`. A document in flight needs at most `4 × max_memory + max_input_bytes + max_output_bytes + 8 + 524,288` bytes across the identify, decoder, verifier and encoder VMs, with the largest alternative's values. Attempts run one after another, so only one alternative's VMs are alive at a time, and each attempt has its own `max_time`.

## Where next

- [Resources](../reference/resources.md): the PNG model, its constants, its defaults and how they are checked.
- [Policy](../policy.md): `max_memory`, `max_fuel`, `max_time` and their rejection codes.
