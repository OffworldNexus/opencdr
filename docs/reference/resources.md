# Resources

What memory, fuel and intermediate data an image needs, as formulas of its width, height, pages and frames.

=== "CLI"

    ```console
    $ uv tool install opencdr
    $ opencdr budget image 4000x3000
    $ opencdr disarm upload.bin -o clean.png --kind image --max-memory 256MiB --output-format png
    ```

=== "Python"

    ```console
    $ uv add opencdr
    ```

    ```python
    from pathlib import Path
    from opencdr import Policy, disarm
    clean = disarm(Path("upload.bin").read_bytes(), Policy(kind="image", max_memory="256MiB"))
    ```

=== "Node"

    ```console
    $ npm install opencdr
    ```

    ```js
    import { disarm } from "opencdr";
    import { readFile } from "node:fs/promises";
    const clean = await disarm(await readFile("upload.bin"), { kind: "image", maxMemory: "256MiB" });
    ```

=== "Rust"

    ```console
    $ cargo add opencdr
    ```

    ```rust
    // inside fn main() -> Result<(), Box<dyn std::error::Error>>
    use opencdr::{disarm, Kind, Policy};
    let policy = Policy::builder().kind(Kind::Image).max_memory(256 << 20).build()?;
    let clean = disarm(&std::fs::read("upload.bin")?, &policy)?;
    ```

!!! warning "Draft, hand-written and unmeasured"
    No figure on this page has been measured yet. The page is written by hand from the resource model; `make budgets` will generate it once that generator exists. Commands and keys are the design target.

## How memory scales

Memory is a sum of terms, each tagged by what it grows with. `band` terms follow the width and never the height. `page` terms hold one page or frame on top of a band. `frame` terms follow the pixel area: `frame (in)` the input, `frame (out)` the fitted output. Pages are decoded and encoded one after another, so a memory term is the largest page's, never a sum over pages. IR bytes and fuel are totals over every page and frame, so streaming bounds memory, not those totals.

## Decoder memory

Every decoder also pays `c_g + k_acc × C × W` and one band buffer of at most 524,288 bytes. The rows below add to that. `P_in = W_in × H_in` is the oriented input, `P = W × H` the fitted output, and `C` the bytes per pixel of the layout.

| Variant | Decoder memory (beyond the common terms) | Tag | Reason |
|---|---|---|---|
| PNG, 8 or 16 bit | `c_png + 2 × b_in × W_in` | band | unfiltering keeps two rows |
| PNG, Adam7 | `+ b_in × P_in` | frame (in) | passes arrive out of row order |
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
| Verifier | at most 1 MiB | band (constant) | fixed window and state |
| Host buffer | `8 + 524,288` | band (constant) | one frame, read by the verifier and the encoder |
| Host result | `12 × N` | frame (out) | `pages`: width, height and frames per page |
| Encoder, lossy WebP (default) | `c_wl + k_wl × P + output` | frame (out) | whole-picture encoder |
| Encoder, lossless WebP | `c_ll + k_ll × P + output` | frame (out) | whole-picture encoder |
| Encoder, animated WebP | `+ k_fr × F` | frame (out) | per-frame bookkeeping, linear in frames read |
| Encoder, PNG and APNG | `c_pe + 2 × C × W` | band | rows stream out |
| Encoder, TIFF | `c_te + k_te × C × W + k_pg × N + output` | frame (out) | output held until `End`, since IFD offsets need it |
| IR bytes | `24 + M + Σ_p (36 + F_p × (12 + 8 × ceil(H_p / band_rows_p) + C × P_p))` | frame (out) | capped by `max_ir_bytes`; `M` is the metadata bytes |
| Colour and depth conversion | `c_cms + k_cms × W_in`, `k_cv × C × W` | band | per output row, after resampling |
| Fuel, decode | `f0 + f_b × B + Σ_p (f_in × P_in,p + (f_out + f_cv) × F_p × P_p) + f_ifd × N` | frame | CPU units, not seconds |
| Fuel, verify | `v0 + v_f × frames + v_b × control bytes` | frame | a `Rows` frame costs its header |
| Fuel, encode | `e0 + e_px(C) × Σ_p F_p × P_p` | frame | CPU units, not seconds |

Symbols: `W`, `H` are a page's fitted output size in pixels, `W_in`, `H_in` its oriented input size; `P = W × H`, `P_in = W_in × H_in`; `N` is the page count and `F_p` the frames of page `p`; `B` the input bytes; `r` the rows per strip or tile; `band_rows_p = max(1, floor(524,288 / (W_p × C)))`. `C` is the layout's bytes per pixel: 1 (GRAY8), 2 (GRAYA8, GRAY16), 3 (RGB8), 4 (RGBA8, GRAYA16), 6 (RGB16) or 8 (RGBA16); under `channels = auto` the model uses the alpha twin. `max_memory` and `max_fuel` apply per VM; `max_time` is a per-attempt backstop. The `c_`, `k_`, `f_`, `v_` and `e_` constants come only from the measurement test.

## Pixel budgets, pages and animation

A `frame (in)` variant holds the whole input picture, so its limit is a pixel budget: `max input pixels = (max_memory − fixed terms) ÷ k_px`. Going over it is `memory-exceeded`, never a dimension rejection. `max_pixels` bounds one page and `max_dimensions` each page; no total over pages or frames exists. An animation's `F × P` is a planning total, not a limit: every frame is fitted to the box, and pages and frames are bounded by fuel, `max_ir_bytes` and `max_output_bytes`.

Each VM has its own `max_memory`. A document in flight needs at most `4 × max_memory + max_input_bytes + max_output_bytes + 8 + 524,288` bytes across the identify, decoder, verifier and encoder VMs, with the largest alternative's values. Attempts run one after another, so only one alternative's VMs are alive at a time, and each attempt has its own `max_time`.

## How the figures are meant to be checked

```mermaid
flowchart LR
  model["resource model per format<br/>formulas, tags, reasons"] --> page["this page<br/>hand-written draft"]
  model --> cli["opencdr budget image WxH"]
  test["measurement test<br/>real VMs, size ladder"] -->|"model ≥ measured, model ≤ 1.25 × measured"| model
```

One model is meant to feed this page, `opencdr budget` and the default limits. A measurement test over a size ladder (very wide, very tall, hostile headers) fails when the model is below what was measured or far above it. That test has not run yet, so no figure here is measured.

The figures make no promise about content. The output depends only on the verified IR and your policy; OpenCDR does not classify the picture or the file.

## Not yet measured

The formulas are complete, including the TIFF encoder and per-page terms (`k_te`, `k_pg`), but no constant has a measured figure yet. Multi-page output memory therefore has formulas and no numbers until the measurement test runs.

## Where next

- [Policy](../policy.md): `max_memory`, `max_fuel`, `max_time` and their rejection codes.
- [Rejections](rejections.md): every code and exit status.
- [Images guide](../guides/images.md): what fit, reject, kinds and pages do to a photo.
- [Quickstart](../quickstart.md): the three commands on every surface.
