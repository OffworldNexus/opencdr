# Resources

What memory, fuel and intermediate data an image needs, as formulas of its width and height.

=== "CLI"

    ```console
    $ uv tool install opencdr
    $ opencdr budget image 4000x3000
    $ opencdr disarm upload.bin -o clean.webp --allow image --max-memory 256MiB
    ```

=== "Python"

    ```console
    $ uv add opencdr
    ```

    ```python
    from pathlib import Path
    from opencdr import Policy, disarm
    clean = disarm(Path("upload.bin").read_bytes(), Policy(allow={"image"}, max_memory="256MiB"))
    ```

=== "Node"

    ```console
    $ npm install opencdr
    ```

    ```js
    import { disarm } from "opencdr";
    import { readFile } from "node:fs/promises";
    const clean = await disarm(await readFile("upload.bin"), { allow: ["image"], maxMemory: "256MiB" });
    ```

=== "Rust"

    ```console
    $ cargo add opencdr
    ```

    ```rust
    use opencdr::{disarm, Kind, Policy};
    let policy = Policy::new().allow(Kind::Image).max_memory(256 << 20);
    let clean = disarm(&std::fs::read("upload.bin")?, &policy)?;
    ```

!!! warning "Draft, hand-written and unmeasured"
    No figure on this page has been measured yet. The page is written by hand from the resource model; `make budgets` will generate it once that generator exists. Commands and keys are the design target.

## How memory scales

Memory is a sum of terms, each tagged by what it grows with. `band` terms follow the width and never the height. `frame` terms follow the pixel area: `frame (in)` the input, `frame (out)` the fitted output. The verifier and the host buffer are `band` terms of fixed size, so they are constant. IR bytes and fuel are totals that grow with the picture for every format, so streaming bounds memory, not those totals.

## Decoder memory

Every decoder also pays `c_g + k_acc × W` and one band buffer of at most 262,144 bytes. The rows below add to that. `P_in = W_in × H_in` is the oriented input; `P = W × H` is the fitted output.

| Variant | Decoder memory (beyond the common terms) | Tag | Reason |
|---|---|---|---|
| PNG | `c_png + 2 × b_in × W_in` | band | unfiltering keeps two rows |
| PNG, Adam7 | `+ b_in × P_in` | frame (in) | passes arrive out of row order |
| JPEG, baseline | `c_jpg + k_mcu × W_in / s` | band | one scaled MCU row; `s` is the DCT scale |
| JPEG, progressive | `+ k_coef × P_in` | frame (in) | coefficients of every scan |
| GIF, still | `c_gif + W_in` | band | LZW rows in order |
| GIF, interlaced | `+ P_in` | frame (in) | index canvas |
| WebP, lossy | `c_vp8 + B + k_col × W_in + 4 × P` | frame (out) | bitstream plus one scaled buffer |
| WebP, lossy with alpha | `+ 6 × P_in` | frame (in) | alpha decoded at full size |
| WebP, lossless | `+ 4 × P_in` | frame (in) | ARGB at full size |
| GIF, APNG or animated WebP | `+ 8 × P_in` | frame (in) | canvas and the disposal copy |
| BMP | `c_bmp + b_in × W_in` | band | positional reads, any row order |
| BMP, RLE4 or RLE8 | `+ P_in` | frame (in) | delta records move the cursor |
| TIFF, strips or tiles | `c_tiff + k_strip × r × W_in` | band | one strip or tile row |
| Orientations 3 to 8 | `+ C × P` | frame (out) | the fitted frame is needed before the first row |

## Encoder and other terms

| Term | Formula | Tag | Reason |
|---|---|---|---|
| Verifier | at most 1 MiB | band (constant) | fixed window and state |
| Host buffer | `8 + 262,144` | band (constant) | one frame, read by the verifier and the encoder |
| Encoder, lossy WebP (default) | `c_wl + k_wl × P + output` | frame (out) | whole-picture encoder; the RIFF size needs the buffered output |
| Encoder, lossless WebP | `c_ll + k_ll × P + output` | frame (out) | whole-picture encoder |
| Encoder, PNG | `c_pe + 2 × C × W` | band | rows stream out; the frame count is known up front |
| IR bytes | `F × (C × P + 8 × ceil(H / band_rows) + 12) + 56 + metadata` | frame (out) | grows with the picture; capped by `max_ir_bytes` |
| Colour conversion | `c_cms + k_cms × W_in` | band | per-row transform |
| Fuel, decode | `f0 + f_b × B + f_in × P_in + f_out × F × P` | frame | CPU units, not seconds |
| Fuel, verify | `v0 + v_f × frames + v_b × control bytes` | frame | a `Rows` frame costs its header; samples are never parsed |
| Fuel, encode | `e0 + e_px × F × P` | frame | CPU units, not seconds |

Symbols: `W`, `H` are the fitted output size in pixels; `W_in`, `H_in` the oriented input size; `F` the frame count (pages under `pages = all`); `C` the bytes per pixel in the IR (3 or 4 at 8 bits); `b_in` the bytes per source sample; `B` the input bytes; `r` the rows per strip or tile; `band_rows = max(1, floor(262,144 / (W × C)))`. A 16-bit `bit_depth` doubles the sample bytes, so `C` becomes 6 or 8 (pending #128). Keys: `max_memory` and `max_fuel` apply per VM; `max_time` is a wall-clock backstop. The `c_`, `k_`, `f_`, `v_` and `e_` constants come only from the measurement test. The examples here use one policy; `disarm` also takes a list of policies ([Policy](../policy.md)).

## Pixel budgets and animation

A `frame (in)` variant holds the whole input picture, so its limit is a pixel budget: `max input pixels = (max_memory − fixed terms) ÷ k_px`. Going over it is `memory-exceeded`, never a dimension rejection. For an animation, `F × P` (frames times canvas) is a planning total, not a limit: every frame is fitted to the box, and the animation is bounded by `max_fuel`, `max_output_bytes` and `max_ir_bytes`.

Each VM has its own `max_memory`. A document in flight needs at most `4 × max_memory + max_input_bytes + max_output_bytes + 8 + 262,144` bytes across the identify, decoder, verifier and encoder VMs.

## How the figures are meant to be checked

```mermaid
flowchart LR
  model["resource model per format<br/>formulas, tags, reasons"] --> page["this page<br/>hand-written draft"]
  model --> cli["opencdr budget image WxH"]
  test["measurement test<br/>real VMs, size ladder"] -->|"model ≥ measured, model ≤ 1.25 × measured"| model
```

One model is meant to feed this page, `opencdr budget` and the default limits. A measurement test over a size ladder (very wide, very tall, hostile headers) fails when the model is below what was measured or far above it. That test has not run yet, so no figure here is measured.

The figures make no promise about content. The output depends only on the verified IR and your policy; OpenCDR does not classify the picture or the file.

## Pending

- The TIFF encoder and the per-page (`page`-tagged) terms have no figures yet, so multi-page output memory is undocumented until #128 adds them.
- 16-bit and greyscale layouts change the bytes per pixel `C`; their terms are likewise added with #128.

## Where next

- [Policy](../policy.md): `max_memory`, `max_fuel`, `max_time` and their rejection codes.
- [Images guide](../guides/images.md): what fit or reject does to a photo.
- [Quickstart](../quickstart.md): the three commands on every surface.
