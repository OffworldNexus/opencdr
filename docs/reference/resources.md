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
    policy = Policy(allow={"image"}, max_memory="256MiB")
    clean = disarm(Path("upload.bin").read_bytes(), policy)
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
    No figure on this page has been measured yet. This page is a draft, to be replaced by `make budgets` output once the generator exists. Commands, keys and figures are the design target.

## How memory scales

A **band** format keeps a few rows of the picture at a time, so its memory follows the width and does not grow with the height. A **frame** format keeps the whole picture, or its canvas, so its memory follows width times height. The intermediate data and the instruction count grow with the picture for every format: streaming bounds memory, not those totals.

## Decoder memory

| Variant | Decoder memory | Tag | Reason |
|---|---|---|---|
| PNG | `c_png + 2·b·W` | band | the DEFLATE window sits in `c_png`; unfiltering keeps two rows |
| PNG, Adam7 interlaced | `c_png + b·W·H` | frame | passes arrive out of row order |
| JPEG, baseline | `c_jpg + k_mcu·W` | band | one MCU row at a time |
| JPEG, progressive | `c_jpg + k_coef·W·H` | frame | every scan refines the whole image |
| GIF | `c_gif + W·H` | frame | index canvas for disposal and transparency |
| WebP, lossy | `c_vp8 + k_mb·W` | band | one macroblock row, plus a one-row loop-filter lag |
| WebP, lossy with lossless alpha | `+ c_alph + W·H` | frame | the alpha plane is decoded whole |
| WebP, lossless | `c_vp8l + 4·W·H` | frame | backward references reach any earlier pixel |
| WebP, animated | `+ 4·W·H` canvas | frame | frames are composed on a canvas |
| BMP | `c_bmp + k_row·W` | band | rows in file order; bottom-up files need reads at an input offset |
| BMP, RLE | `c_bmp + W·H` | frame | delta records move the cursor |
| TIFF, strips or tiles | `c_tiff + k_strip·r·W` | band | one strip or tile row at a time |
| TIFF, multi-page | `+ k_ifd·F` | page | the page directory; one page is resident at a time |

## Other terms

| Term | Formula | Tag | Reason |
|---|---|---|---|
| Host buffer | `r·W·C` per band; `W·H·C` for whole-frame variants | band (frame for whole-frame variants) | one band of intermediate data in flight |
| IR bytes | `W·H·C` per frame | frame | the total grows with the picture; capped by `max_ir_bytes` |
| Fuel | `f_*·W·H` per frame | frame | work grows with the pixels; how each host meters it is pending |
| Encoder, lossy WebP (default) | `c_vp8e + k_enc·r·W·C` | band | rows are written as they arrive; frame count adds no memory |
| Encoder, lossless WebP | `c_vp8le + k_enc·W·H` | frame | the backward-reference search sees the whole picture |

Symbols: `W`, `H` are width and height in pixels; `F` is the frame count (TIFF: pages); `C` is bytes per pixel in the intermediate data (planning value 4, pending the intermediate-data design); `b` is bytes per source sample; `r` is rows per band. The `c_`, `k_` and `f_` constants are to be fixed by measurement.

## How the figures are meant to be checked

```mermaid
flowchart LR
  model["resource model per format<br/>formulas, tags, reasons"] --> page["this page<br/>draft"]
  model --> cli["opencdr budget image WxH<br/>once shipped"]
  test["planned measurement test<br/>real VMs, size ladder"] -->|"model ≥ measured, model ≤ 1.25 × measured"| model
```

The design is that one model feeds this page, the `budget` command and the default limits, and that a measurement test over a ladder of sizes, including very wide, very tall and hostile headers, fails the check when the model is below what was measured or far above it. That test has not run yet. The design also checks a declared size against your limits before memory is reserved, and sets memory as a ceiling for each VM. The host buffer and the input and output bytes sit outside the VM ceiling, with their own caps.

The figures make no promise about content. The output depends only on the verified IR and your policy. OpenCDR does not classify the picture or the file.

## Pending

- Whole-frame variants (interlaced PNG, progressive JPEG, RLE BMP) are to be accepted as documented exceptions. Owner review is pending.
- Animated input: refusal or a `max_frames` cap is pending. The figures above assume a cap.
- Whether the default WebP output is lossy or lossless, and which other targets can be chosen, is pending.
- How each host meters `max_time` is pending.

## Where next

- [Policy](../policy.md): `max_memory`, `max_time` and their rejection codes.
- [Images guide](../guides/images.md): what fit or reject does to a photo.
- [Quickstart](../quickstart.md): the three commands on every surface.
